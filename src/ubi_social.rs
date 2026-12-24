//! Os amigos, as conversas e os convites da Ubisoft.
//!
//! ENTRAR É NA PÁGINA DA PRÓPRIA UBISOFT, numa janela de navegador comum: a pessoa digita a senha e
//! o código lá, e daqui só se lê o que a página guarda para si depois que ela entrou. Se a Ubisoft
//! mostrar uma verificação, é a pessoa que a responde; nada aqui tenta passar por ela.
//!
//! TRÊS PORTAS, documentadas por projetos de licença MIT (UplayDB: UbiServices, UplayKit, ChannelKit;
//! FriendsOfGalaxy: galaxy-integration-uplay):
//! - a web, para a sessão, a lista de amigos e a busca por nome;
//! - os canais, para as conversas, com um websocket que diz quando chegou mensagem;
//! - o "demux", a ligação do próprio Ubisoft Connect, para quem está online, os pedidos e os
//!   convites. ELA SÓ É USADA COM O UBISOFT CONNECT FECHADO: duas ligações iguais da mesma conta
//!   podem derrubar uma à outra, e quem não pode cair é a do jogo.
//!
//! A pessoa entra como INVISÍVEL: abrir o Tungsten não mostra ninguém online.
use crate::{
    discord::{Estado, Retrato},
    protomini::{campo, Escreve, Le},
    redes::{self, limpo, Aviso, Pedido, Rede, Social},
    xbox_social::{Convite, Mensagem, Pessoa},
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

pub const PREFIXO: &str = "ubi:";
pub const LIMITE_MENSAGEM: usize = 500;
const WEB: &str = "https://public-ubiservices.ubi.com";
const CANAIS: &str = "https://channel-service.upc.ubi.com/v1";
/// O espaço das conversas do Ubisoft Connect.
const ESPACO: &str = "c0539e9c-90ab-4af8-a2d6-ef7b3883f430";
/// O programa que a página de entrada conhece; a sessão sai para ele.
const PROGRAMA: &str = "b8fde481-327d-4031-85ce-7c10a202a700";
const GENOMA: &str = "fbd6791c-a6c6-4206-a75e-77234080b87b";
const DEMUX: &str = "dmx.upc.ubisoft.com";
const RENOVA_EM: u64 = 2 * 3600;
const MAIOR: usize = 8 << 20;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Conta {
    id: String,
    nome: String,
    ticket: String,
    sessao: String,
    /// O bilhete do "continuar conectado": renova a sessão sem a pessoa.
    lembrar: String,
    pego_em: u64,
}

fn arquivo() -> PathBuf { crate::emulators::directory().join("ubisoft-amigos.dpapi") }
fn ler_conta() -> Option<Conta> {
    serde_json::from_str::<Conta>(&crate::secrets::load(&arquivo()).ok()?).ok().filter(|c| um_id(&c.id) && !c.ticket.is_empty())
}
fn guardar_conta(c: &Conta) -> Result<(), String> {
    crate::secrets::save_account(&arquivo(), &serde_json::to_string(c).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// O número de uma conta da Ubisoft: vai em endereços, então só entra o que tem essa cara.
fn um_id(t: &str) -> bool { t.len() == 36 && t.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') }

/// O programa da Ubisoft está aberto?
fn connect_aberto() -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return true };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let (mut mais, mut achou) = (Process32FirstW(foto, &mut e).is_ok(), false);
        while mais && !achou {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let nome = String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase();
            achou = matches!(nome.as_str(), "upc.exe" | "ubisoftconnect.exe" | "uplay.exe");
            mais = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
        achou
    }
}

/* ------------------------------------------------------------------------ */
/* O serviço                                                                 */
/* ------------------------------------------------------------------------ */

pub struct Servico {
    pedidos: mpsc::UnboundedSender<Pedido>,
    partilha: Arc<Mutex<(u64, Social)>>,
    avisos: std_mpsc::Receiver<Aviso>,
}

impl Rede for Servico {
    fn send(&self, p: Pedido) { let _ = self.pedidos.send(p); }
    fn versao(&self) -> u64 { self.partilha.lock().unwrap_or_else(|e| e.into_inner()).0 }
    fn social(&self) -> Social { self.partilha.lock().unwrap_or_else(|e| e.into_inner()).1.clone() }
    fn aviso(&self) -> Option<Aviso> { self.avisos.try_recv().ok() }
}

impl Servico {
    pub fn start() -> Self {
        let (pedidos, entrada) = mpsc::unbounded_channel();
        let (avisa, avisos) = std_mpsc::channel();
        let partilha: Arc<Mutex<(u64, Social)>> = Arc::default();
        let s = Self { pedidos, partilha: partilha.clone(), avisos };
        if crate::discord::em_captura() || cfg!(test) { return s; }
        let _ = std::thread::Builder::new().name("vitrine-ubisoft-amigos".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            rt.block_on(laco(entrada, partilha, avisa));
        });
        s
    }
}

enum Ev {
    /// A janela de entrar fechou.
    Entrada(Result<bool, String>),
    Renovou(Result<Conta, bool>),
    Amigos(Vec<(String, u64, bool)>),
    Nomes(Vec<(String, String)>),
    Achados(Vec<(String, String)>),
    Canais(Vec<Canal>),
    Mensagens(String, Option<Vec<Msg>>),
    Enviada(String, Result<Option<Msg>, String>),
    /// O websocket falou: há algo novo nos canais.
    Novidade,
    AvisosCairam(u64),
    Ligou(u64, mpsc::UnboundedSender<Vec<u8>>),
    Veio(u64, Vec<u8>),
    Caiu(u64),
}

#[derive(Clone, Debug, PartialEq)]
struct Canal { id: String, com: String, ultima: String }
#[derive(Clone, Debug, PartialEq)]
struct Msg { id: String, de: String, texto: String, quando: String, convite: bool }

#[derive(Clone, Default)]
struct Amigo { nome: String, relacao: u64, favorito: bool, estado: u64, jogo: String }

struct Mundo {
    partilha: Arc<Mutex<(u64, Social)>>,
    avisa: std_mpsc::Sender<Aviso>,
    fotos: std_mpsc::Sender<Vec<String>>,
    fotos_pedidas: HashSet<String>,
    http: reqwest::Client,
    ev: mpsc::UnboundedSender<Ev>,
    r: Social,
    conta: Option<Conta>,
    entrando: Option<tokio::task::JoinHandle<()>>,
    renovando: bool,
    gente: HashMap<String, Amigo>,
    /// pessoa → a conversa com ela.
    canais: HashMap<String, Canal>,
    /// A primeira leitura dos canais só aprende o que já existia.
    canais_lidos: bool,
    conversas: HashMap<String, Vec<Msg>>,
    nao_lidas: HashSet<String>,
    ultimas: HashMap<String, String>,
    /// Chegou depois de o Tungsten abrir: quem ainda falta ler para avisar.
    a_avisar: HashSet<String>,
    aberta: Option<String>,
    convites: Vec<(String, Convite)>,
    vez: u64,
    demux: Option<tokio::task::JoinHandle<()>>,
    saida: Option<mpsc::UnboundedSender<Vec<u8>>>,
    conexao: u64,
    resto: Vec<u8>,
    pedido_n: u64,
    /// Esperando a próxima tentativa do demux, em verificações.
    pausa: u32,
    quedas: u32,
    sino: Option<tokio::task::JoinHandle<()>>,
    sino_vez: u64,
}

pub fn chave(id: &str) -> String { format!("{PREFIXO}{id}") }
fn id_da(chave: &str) -> Option<String> { chave.strip_prefix(PREFIXO).filter(|i| um_id(i)).map(str::to_string) }

const PASSO: Duration = Duration::from_secs(5);

async fn laco(mut entrada: mpsc::UnboundedReceiver<Pedido>, partilha: Arc<Mutex<(u64, Social)>>, avisa: std_mpsc::Sender<Aviso>) {
    let (ev, mut eventos) = mpsc::unbounded_channel();
    let mut m = Mundo::novo(partilha, avisa, ev);
    if let Some(c) = ler_conta() { m.entrou(c); }
    let mut passos = 0u64;
    let mut relogio = tokio::time::interval(PASSO);
    relogio.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            p = entrada.recv() => match p { Some(p) => m.pedido(p), None => return },
            Some(e) = eventos.recv() => m.evento(e),
            _ = relogio.tick(), if m.conta.is_some() => { passos += 1; m.passo(passos, connect_aberto()); }
        }
    }
}

impl Mundo {
    fn novo(partilha: Arc<Mutex<(u64, Social)>>, avisa: std_mpsc::Sender<Aviso>, ev: mpsc::UnboundedSender<Ev>) -> Self {
        Self {
            fotos: redes::linha_das_fotos(partilha.clone()), partilha, avisa, ev, fotos_pedidas: HashSet::new(),
            http: reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_default(),
            r: Social::default(), conta: None, entrando: None, renovando: false, gente: HashMap::new(), canais: HashMap::new(), canais_lidos: false,
            conversas: HashMap::new(), nao_lidas: HashSet::new(), ultimas: HashMap::new(), a_avisar: HashSet::new(), aberta: None, convites: Vec::new(),
            vez: 0, demux: None, saida: None, conexao: 0, resto: Vec::new(), pedido_n: 0, pausa: 0, quedas: 0, sino: None, sino_vez: 0,
        }
    }

    fn eu(&self) -> &str { self.conta.as_ref().map_or("", |c| &c.id) }
    fn publicar(&mut self) { redes::publicar(&self.partilha, &mut self.r); }
    fn avisar(&mut self, t: &str) { self.r.r.aviso = t.into(); self.publicar(); }

    fn entrou(&mut self, c: Conta) {
        self.r.r = Retrato { estado: Estado::Conectando, eu: c.nome.clone(), ..Default::default() };
        let velha = redes::agora().saturating_sub(c.pego_em) >= RENOVA_EM;
        self.conta = Some(c);
        self.publicar();
        if velha { self.renovar(); } else { self.comecar(); }
    }

    fn comecar(&mut self) {
        self.ler_amigos();
        self.ler_canais();
        self.ligar_sino();
    }

    fn renovar(&mut self) {
        let Some(c) = self.conta.clone().filter(|_| !self.renovando) else { return };
        self.renovando = true;
        let (http, ev) = (self.http.clone(), self.ev.clone());
        tokio::spawn(async move { let _ = ev.send(Ev::Renovou(renovar(&http, c).await)); });
    }

    fn esquecer(&mut self, aviso: &str) {
        if !cfg!(test) { let _ = std::fs::remove_file(arquivo()); }
        self.desligar();
        for t in [self.sino.take(), self.entrando.take()].into_iter().flatten() { t.abort(); }
        self.sino_vez += 1;
        let (partilha, avisa, ev) = (self.partilha.clone(), self.avisa.clone(), self.ev.clone());
        let (vez, sino_vez) = (self.vez, self.sino_vez);
        *self = Self { vez, sino_vez, ..Self::novo(partilha, avisa, ev) };
        self.avisar(aviso);
    }

    /* ---------------- o que a tela pede ---------------- */

    fn pedido(&mut self, p: Pedido) {
        match p {
            Pedido::Abrir => if self.conta.is_some() { if self.saida.is_none() { self.ler_amigos(); } self.ler_canais(); },
            Pedido::Fechar => self.aberta = None,
            Pedido::Entrar => if self.conta.is_none() && self.entrando.as_ref().is_none_or(|t| t.is_finished()) {
                self.r.r = Retrato { estado: Estado::Confirme(String::new()), ..Default::default() };
                self.publicar();
                let ev = self.ev.clone();
                self.entrando = Some(tokio::spawn(async move { let _ = ev.send(Ev::Entrada(janela().await)); }));
            },
            Pedido::Sair => self.esquecer(""),
            Pedido::Conversa(c) => self.abrir_conversa(&c, true),
            Pedido::Espiar(c) => self.abrir_conversa(&c, false),
            Pedido::Enviar { chave, texto } => {
                let (Some(id), Some(conta)) = (id_da(&chave), self.conta.clone()) else { return };
                let texto: String = texto.trim().chars().take(LIMITE_MENSAGEM).collect();
                if texto.is_empty() { return; }
                self.r.r.enviando = true;
                self.publicar();
                let (http, ev, canal) = (self.http.clone(), self.ev.clone(), self.canais.get(&id).map(|c| c.id.clone()));
                tokio::spawn(async move { let r = enviar(&http, &conta, canal, &id, &texto).await; let _ = ev.send(Ev::Enviada(id, r)); });
            }
            Pedido::Buscar(t) => {
                self.r.busca.clear();
                self.publicar();
                let (t, Some(conta)) = (t.trim().to_string(), self.conta.clone()) else { return };
                // Os nomes da Ubisoft: de 3 a 15 letras, números, ponto, traço.
                if !(3..=15).contains(&t.len()) || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) { return; }
                let (http, ev) = (self.http.clone(), self.ev.clone());
                tokio::spawn(async move {
                    let v = pegar(&http, &conta, &format!("{WEB}/v3/profiles?nameOnPlatform={t}&platformType=uplay")).await.map(|v| nomes_de(&v)).unwrap_or_default();
                    let _ = ev.send(Ev::Achados(v));
                });
            }
            Pedido::Pedir(c) => self.relacao(&c, 17, "pedido de amizade enviado"),
            Pedido::Aceitar(c) => self.relacao(&c, 4, "agora vocês são amigos na Ubisoft"),
            Pedido::Recusar(c) => if id_da(&c).and_then(|i| self.gente.get(&i)).is_some_and(|a| a.relacao == 2) { self.relacao(&c, 7, "pedido recusado"); },
            // O convite leva a sala que o jogo abriu, e o jogo só a conta ao Ubisoft Connect.
            Pedido::Convidar(_) => self.avisar("o convite da Ubisoft só sai de dentro do jogo"),
        }
    }

    fn relacao(&mut self, c: &str, qual: u32, feito: &str) {
        let Some(id) = id_da(c) else { return };
        if self.conexao == 0 { return self.avisar("com o Ubisoft Connect aberto, isso é feito nele"); }
        self.pedir(qual, Escreve::new().msg(1, Escreve::new().bytes(1, &id)));
        if qual != 17 { if let Some(a) = self.gente.get_mut(&id) { a.relacao = if qual == 4 { 3 } else { 0 }; } }
        self.r.r.aviso = feito.into();
        self.montar();
    }

    fn abrir_conversa(&mut self, c: &str, de_verdade: bool) {
        let Some(id) = id_da(c) else {
            self.aberta = None;
            self.r.r.conversa_com.clear();
            self.r.r.mensagens.clear();
            self.r.r.conversa_carregando = false;
            return self.publicar();
        };
        if de_verdade { self.nao_lidas.remove(&id); }
        self.aberta = de_verdade.then(|| id.clone());
        self.r.r.conversa_com = c.into();
        self.r.r.conversa_carregando = !self.conversas.contains_key(&id) && self.canais.contains_key(&id);
        self.r.r.aviso.clear();
        self.mostrar(&id);
        self.montar();
        self.ler_mensagens(&id);
    }

    fn mostrar(&mut self, id: &str) {
        if id_da(&self.r.r.conversa_com).as_deref() != Some(id) { return; }
        let eu = self.eu().to_string();
        self.r.r.mensagens = self.conversas.get(id).into_iter().flatten().map(|m| Mensagem {
            texto: m.texto.clone(), minha: m.de == eu, hora: crate::xbox_social::hora_local(&m.quando), ..Default::default()
        }).collect();
    }

    /* ---------------- as leituras ---------------- */

    fn ler_amigos(&self) {
        let Some(conta) = self.conta.clone().filter(|_| !cfg!(test)) else { return };
        let (http, ev) = (self.http.clone(), self.ev.clone());
        tokio::spawn(async move {
            if let Ok(v) = pegar(&http, &conta, &format!("{WEB}/v3/profiles/me/friends?locale=pt-BR")).await { let _ = ev.send(Ev::Amigos(amigos_de(&v))); }
        });
    }

    fn ler_nomes(&self) {
        let faltam: Vec<String> = self.gente.iter().filter(|(_, a)| a.nome.is_empty()).map(|(i, _)| i.clone()).collect();
        let Some(conta) = self.conta.clone().filter(|_| !faltam.is_empty() && !cfg!(test)) else { return };
        let (http, ev) = (self.http.clone(), self.ev.clone());
        tokio::spawn(async move {
            for lote in faltam.chunks(40) {
                if let Ok(v) = pegar(&http, &conta, &format!("{WEB}/v3/profiles?profileIds={}", lote.join(","))).await { let _ = ev.send(Ev::Nomes(nomes_de(&v))); }
            }
        });
    }

    fn ler_canais(&self) {
        let Some(conta) = self.conta.clone().filter(|_| !cfg!(test)) else { return };
        let (http, ev) = (self.http.clone(), self.ev.clone());
        tokio::spawn(async move {
            if let Ok(v) = pegar(&http, &conta, &format!("{CANAIS}/profiles/me/channels?membershipType=ACTIVE&spaceId={ESPACO}")).await { let _ = ev.send(Ev::Canais(canais_de(&v, &conta.id))); }
        });
    }

    fn ler_mensagens(&self, id: &str) {
        let (Some(conta), Some(canal)) = (self.conta.clone().filter(|_| !cfg!(test)), self.canais.get(id).map(|c| c.id.clone())) else { return };
        let (http, ev, id) = (self.http.clone(), self.ev.clone(), id.to_string());
        tokio::spawn(async move {
            let v = pegar(&http, &conta, &format!("{CANAIS}/spaces/{ESPACO}/channels/{canal}/messages?limit=50")).await;
            let _ = ev.send(Ev::Mensagens(id, v.ok().map(|v| mensagens_de(&v))));
        });
    }

    fn ligar_sino(&mut self) {
        let Some(conta) = self.conta.clone().filter(|_| !cfg!(test)) else { return };
        if let Some(t) = self.sino.take() { t.abort(); }
        self.sino_vez += 1;
        self.sino = Some(tokio::spawn(sino(conta, self.sino_vez, self.ev.clone())));
    }

    /// De cinco em cinco segundos: a sessão, o Ubisoft Connect, e a leitura de reserva.
    fn passo(&mut self, n: u64, connect: bool) {
        let Some(c) = &self.conta else { return };
        if redes::agora().saturating_sub(c.pego_em) >= RENOVA_EM && n % 12 == 0 { return self.renovar(); }
        if self.renovando { return; }
        if connect {
            // O programa abriu: a vez é dele. Quem estava online passa a ser só a lista.
            if self.demux.is_some() {
                self.desligar();
                for a in self.gente.values_mut() { a.estado = 0; a.jogo.clear(); }
                self.montar();
            }
            (self.pausa, self.quedas) = (0, 0);
        } else if self.demux.is_none() {
            if self.pausa > 0 { self.pausa -= 1; } else { self.ligar_demux(); }
        }
        // Sem o websocket, a mensagem nova é achada aqui.
        if n % if self.sino.is_some() { 60 } else { 12 } == 0 { self.ler_canais(); }
        if n % 24 == 0 && self.sino.is_none() { self.ligar_sino(); }
        if n % 60 == 0 && self.conexao == 0 { self.ler_amigos(); }
    }

    /* ---------------- o demux ---------------- */

    fn ligar_demux(&mut self) {
        if self.conta.is_none() || cfg!(test) { return; }
        self.vez += 1;
        self.demux = Some(tokio::spawn(ligacao(self.vez, self.ev.clone())));
    }

    fn desligar(&mut self) {
        self.vez += 1;
        self.saida = None;
        self.conexao = 0;
        self.resto.clear();
        if let Some(t) = self.demux.take() { t.abort(); }
    }

    fn mandar(&self, m: Escreve) { if let Some(s) = &self.saida { let _ = s.send(com_tamanho(&m.0)); } }

    /// Um pedido ao serviço de amigos, dentro da ligação dele.
    fn pedir(&mut self, campo_do_pedido: u32, corpo: Escreve) {
        self.pedido_n += 1;
        let dentro = Escreve::new().msg(1, Escreve::new().num(1, self.pedido_n).msg(campo_do_pedido, corpo));
        self.mandar(Escreve::new().msg(2, Escreve::new().msg(1, Escreve::new().num(1, self.conexao).bytes(2, com_tamanho(&dentro.0)))));
    }

    fn receber(&mut self, b: &[u8]) {
        for (n, v) in Le(b) {
            let v = v.bytes();
            if n == 1 {
                // A versão, a conta, e a porta dos amigos: um pedido depois do outro.
                if let Some(r) = campo(v, 5) {
                    let Some(versao) = campo(r.bytes(), 5).map(|v| v.num()) else { continue };
                    self.mandar(Escreve::new().msg(2, Escreve::new().msg(4, Escreve::new().num(1, versao))));
                    let Some(c) = &self.conta else { continue };
                    let entra = Escreve::new().msg(1, Escreve::new().bytes(3, &c.ticket)).bytes(2, "uplay_pc").num(4, 1);
                    self.mandar(Escreve::new().msg(1, Escreve::new().num(1, 2).msg(2, entra)));
                } else if let Some(r) = campo(v, 2) {
                    if campo(r.bytes(), 1).is_some_and(|v| v.sim()) {
                        self.mandar(Escreve::new().msg(1, Escreve::new().num(1, 3).msg(3, Escreve::new().bytes(2, "friends_service"))));
                    } else {
                        // Vencida: renova, e a ligação volta com a nova.
                        if campo(r.bytes(), 2).is_some_and(|v| v.sim()) { self.renovar(); }
                        self.caiu();
                    }
                } else if let Some(r) = campo(v, 3).filter(|r| campo(r.bytes(), 2).is_some_and(|v| v.sim())) {
                    self.conexao = campo(r.bytes(), 1).map_or(0, |v| v.num());
                    let Some(c) = self.conta.clone() else { continue };
                    let invisivel = 3;
                    self.pedir(22, Escreve::new().num(1, 1).num(4, invisivel).bytes(5, &c.ticket).bytes(6, "pt-BR").num(7, 0).bytes(8, &c.sessao));
                }
            } else if n == 2 {
                if let Some(d) = campo(v, 1).filter(|d| campo(d.bytes(), 1).is_some_and(|c| c.num() == self.conexao)) {
                    self.resto.extend_from_slice(campo(d.bytes(), 2).map_or(&[][..], |v| v.bytes()));
                    while let Some(b) = tirar(&mut self.resto) { self.dos_amigos(&b); }
                    if self.resto.len() > MAIOR { self.caiu(); }
                } else if campo(v, 2).is_some() || campo(v, 5).is_some() {
                    self.caiu();
                } else if campo(v, 3).is_some() {
                    self.mandar(Escreve::new().msg(2, Escreve::new().msg(3, Escreve::new())));
                }
            }
        }
    }

    fn dos_amigos(&mut self, b: &[u8]) {
        for (n, v) in Le(b) {
            let v = v.bytes();
            if n == 1 {
                let Some(r) = campo(v, 22) else { continue };
                if !campo(r.bytes(), 1).is_some_and(|v| v.sim()) { return self.caiu(); }
                self.quedas = 0;
                self.gente.clear();
                for (_, rel) in Le(r.bytes()).filter(|(n, _)| *n == 2) { self.relacionado(rel.bytes()); }
                self.r.r.estado = Estado::Pronto;
                self.ler_nomes();
                self.montar();
            } else if n == 2 {
                if let Some(r) = campo(v, 1).and_then(|r| campo(r.bytes(), 1)) {
                    self.relacionado(r.bytes());
                    self.ler_nomes();
                } else if let Some(s) = campo(v, 2).and_then(|s| campo(s.bytes(), 1)) {
                    let s = s.bytes();
                    let Some(a) = campo(s, 1).and_then(|u| campo(u.bytes(), 1)).and_then(|i| self.gente.get_mut(&i.texto())) else { continue };
                    a.estado = campo(s, 2).map_or(0, |v| v.num());
                    a.jogo = campo(s, 3).and_then(|j| campo(j.bytes(), 3)).map(|v| limpo(&v.texto())).filter(|_| a.estado == 2).unwrap_or_default();
                } else if let Some(c) = campo(v, 3).and_then(|c| campo(c.bytes(), 1)) {
                    let jogo = campo(c.bytes(), 3).map_or(&[][..], |v| v.bytes());
                    let de = campo(c.bytes(), 1).map(|v| v.texto()).unwrap_or_default();
                    self.convite(&de, campo(jogo, 1).map_or(0, |v| v.num()), &campo(jogo, 3).map(|v| limpo(&v.texto())).unwrap_or_default());
                }
                self.montar();
            }
        }
    }

    fn relacionado(&mut self, r: &[u8]) {
        let Some(quem) = campo(r, 2) else { return };
        let id = campo(quem.bytes(), 1).map(|v| v.texto()).unwrap_or_default();
        if !um_id(&id) { return; }
        let relacao = campo(r, 3).map_or(0, |v| v.num());
        if relacao == 0 || campo(r, 1).is_some_and(|v| v.sim()) { self.gente.remove(&id); return; }
        let a = self.gente.entry(id).or_default();
        a.relacao = relacao;
        a.favorito = campo(quem.bytes(), 4).is_some_and(|v| v.sim());
        if let Some(n) = campo(quem.bytes(), 2).map(|v| limpo(&v.texto())).filter(|n| !n.is_empty()) { a.nome = n; }
    }

    fn convite(&mut self, de: &str, jogo: u64, nome: &str) {
        // Só de amigo: aceitar abre um jogo neste PC.
        let Some(quem) = self.gente.get(de).filter(|a| a.relacao == 3).map(|a| a.nome.clone()) else { return };
        self.convites.retain(|(d, _)| d != de);
        if self.convites.len() >= 20 { self.convites.remove(0); }
        let abre = if jogo == 0 { String::new() } else { format!("uplay://launch/{jogo}/0") };
        self.convites.push((de.into(), Convite { de: quem.clone(), jogo: nome.into(), abre, ..Default::default() }));
        let texto = if nome.is_empty() { "Convidou você para jogar".into() } else { format!("Convidou você para {nome}") };
        let _ = self.avisa.send(Aviso { rede: "Ubisoft", chave: chave(de), quem, texto, convite: true });
    }

    fn caiu(&mut self) {
        self.desligar();
        self.quedas += 1;
        // Derrubada em seguida quer dizer que outro lugar está com a vez: esperar cada vez mais.
        self.pausa = (3u32 << self.quedas.min(8)).min(360);
        self.ler_amigos();
    }

    /* ---------------- o que chega ---------------- */

    fn evento(&mut self, e: Ev) {
        match e {
            Ev::Entrada(r) => {
                if self.conta.is_some() { return; }
                self.r.r = Retrato::default();
                match r {
                    Ok(true) => match ler_conta() { Some(c) => self.entrou(c), None => self.avisar("não guardei a entrada da Ubisoft: tente de novo") },
                    Ok(false) => self.avisar("a janela foi fechada antes de entrar"),
                    Err(e) => self.avisar(&e),
                }
            }
            Ev::Renovou(r) => {
                self.renovando = false;
                if self.conta.is_none() { return; }
                match r {
                    Ok(c) => {
                        if !cfg!(test) { let _ = guardar_conta(&c); }
                        self.conta = Some(c.clone());
                        if self.conexao != 0 { self.pedir(21, Escreve::new().bytes(1, &c.ticket)); }
                        self.comecar();
                    }
                    Err(true) => self.esquecer("a entrada da Ubisoft venceu: entre de novo"),
                    // Sem rede: tenta no próximo minuto.
                    Err(false) => self.publicar(),
                }
            }
            Ev::Amigos(v) => {
                if self.conta.is_none() { return; }
                let ficam: HashSet<String> = v.iter().map(|(i, ..)| i.clone()).collect();
                self.gente.retain(|i, _| ficam.contains(i));
                for (id, relacao, favorito) in v { let a = self.gente.entry(id).or_default(); (a.relacao, a.favorito) = (relacao, favorito); }
                self.r.r.estado = Estado::Pronto;
                self.ler_nomes();
                self.montar();
            }
            Ev::Nomes(v) => { for (id, nome) in v { if let Some(a) = self.gente.get_mut(&id) { a.nome = nome; } } self.montar(); }
            Ev::Achados(v) => {
                let eu = self.eu().to_string();
                self.r.busca = v.into_iter().filter(|(i, _)| *i != eu).map(|(id, nome)| Pessoa { foto: foto(&id), xuid: chave(&id), gamertag: nome, presenca: "Ubisoft".into(), ..Default::default() }).collect();
                self.montar();
            }
            Ev::Canais(v) => {
                for c in v {
                    let antes = self.canais.insert(c.com.clone(), c.clone());
                    let nova = antes.map_or(self.canais_lidos, |a| a.ultima < c.ultima);
                    if nova { self.a_avisar.insert(c.com.clone()); self.ler_mensagens(&c.com); }
                }
                self.canais_lidos = true;
            }
            Ev::Mensagens(id, v) => {
                if let Some(v) = v { self.mensagens(&id, v); } else if id_da(&self.r.r.conversa_com).as_deref() == Some(&id) { self.r.r.aviso = "a Ubisoft não devolveu esta conversa".into(); }
                if id_da(&self.r.r.conversa_com).as_deref() == Some(&id) { self.r.r.conversa_carregando = false; }
                self.mostrar(&id);
                self.montar();
            }
            Ev::Enviada(id, r) => {
                self.r.r.enviando = false;
                match r {
                    Ok(m) => {
                        self.r.r.aviso.clear();
                        if let Some(m) = m { let v = self.conversas.entry(id.clone()).or_default(); if !v.iter().any(|x| x.id == m.id) { v.push(m); } }
                        self.mostrar(&id);
                        self.ler_canais();
                        self.ler_mensagens(&id);
                    }
                    Err(e) => self.r.r.aviso = format!("a mensagem não foi: {e}"),
                }
                self.publicar();
            }
            Ev::Novidade => self.ler_canais(),
            Ev::AvisosCairam(v) => if v == self.sino_vez { self.sino = None; },
            Ev::Ligou(v, saida) if v == self.vez => {
                self.saida = Some(saida);
                // A versão que o servidor quer ouvir é ele mesmo que diz.
                self.mandar(Escreve::new().msg(1, Escreve::new().num(1, 1).msg(5, Escreve::new().bytes(1, "DEFAULT").num(2, 0).num(3, 0))));
            }
            Ev::Veio(v, b) if v == self.vez => self.receber(&b),
            Ev::Caiu(v) if v == self.vez => self.caiu(),
            Ev::Ligou(..) | Ev::Veio(..) | Ev::Caiu(_) => {}
        }
    }

    fn mensagens(&mut self, id: &str, v: Vec<Msg>) {
        let Some(u) = v.last().cloned() else { return };
        let minha = u.de == self.eu();
        let comeco: String = u.texto.chars().take(80).collect();
        self.ultimas.insert(id.into(), if minha { format!("Você: {comeco}") } else { comeco });
        let conhecida = self.conversas.get(id).is_some_and(|a| a.iter().any(|m| m.id == u.id));
        self.conversas.insert(id.into(), v);
        if !self.a_avisar.remove(id) || minha || conhecida { return; }
        if self.aberta.as_deref() != Some(id) { self.nao_lidas.insert(id.into()); }
        let quem = self.gente.get(id).map(|a| a.nome.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Amigo da Ubisoft".into());
        let _ = self.avisa.send(Aviso { rede: "Ubisoft", chave: chave(id), quem, texto: u.texto, convite: u.convite });
    }

    fn montar(&mut self) {
        let pessoa = |(id, a): (&String, &Amigo)| Pessoa {
            xuid: chave(id),
            gamertag: if a.nome.is_empty() { "Amigo da Ubisoft".into() } else { a.nome.clone() },
            online: a.estado != 0,
            presenca: match a.estado {
                2 if !a.jogo.is_empty() => format!("Ubisoft · Jogando {}", a.jogo),
                2 => "Ubisoft · Jogando".into(),
                1 => "Ubisoft · Online".into(),
                // Com o programa dela aberto não se sabe quem está online: melhor não afirmar.
                _ if self.conexao == 0 => "Ubisoft".into(),
                _ => "Ubisoft · Offline".into(),
            },
            foto: foto(id),
            favorito: a.favorito,
            nao_lida: self.nao_lidas.contains(id),
            ultima: self.ultimas.get(id).cloned().unwrap_or_default(),
        };
        let mut lista: Vec<Pessoa> = self.gente.iter().filter(|(_, a)| a.relacao == 3).map(pessoa).collect();
        let mut pedidos: Vec<Pessoa> = self.gente.iter().filter(|(_, a)| a.relacao == 2).map(pessoa).collect();
        redes::ordenar(&mut lista);
        redes::ordenar(&mut pedidos);
        for p in &mut pedidos { p.presenca = "Quer ser seu amigo na Ubisoft".into(); }
        let novas: Vec<String> = lista.iter().chain(&pedidos).chain(&self.r.busca).map(|p| p.foto.clone()).filter(|f| self.fotos_pedidas.insert(f.clone())).collect();
        if !novas.is_empty() { let _ = self.fotos.send(novas); }
        self.r.convites = self.convites.iter().map(|(_, c)| c.clone()).collect();
        self.r.r.lista = lista;
        self.r.pedidos = pedidos;
        self.publicar();
    }
}

fn foto(id: &str) -> String { format!("https://ubisoft-avatars.akamaized.net/{id}/default_146_146.png") }

/* ------------------------------------------------------------------------ */
/* O que as respostas dizem                                                  */
/* ------------------------------------------------------------------------ */

/// Um campo com o nome de qualquer dos dois jeitos: `createTime` ou `create_time`.
fn le<'a>(v: &'a Value, a: &str, b: &str) -> &'a Value { if v[a].is_null() { &v[b] } else { &v[a] } }

fn amigos_de(v: &Value) -> Vec<(String, u64, bool)> {
    v["friends"].as_array().into_iter().flatten().filter_map(|f| {
        let id = f["pid"].as_str().or(f["profileId"].as_str()).filter(|i| um_id(i))?;
        let e = f["state"].as_str().unwrap_or("Friends").to_lowercase();
        let relacao = if e.contains("receiv") { 2 } else if e.contains("sent") || e.contains("pending") { 1 } else if e.contains("block") || e.contains("black") { return None } else { 3 };
        Some((id.to_string(), relacao, f["isFavorite"].as_bool().unwrap_or(false)))
    }).collect()
}

fn nomes_de(v: &Value) -> Vec<(String, String)> {
    v["profiles"].as_array().into_iter().flatten().filter_map(|p| {
        // A mesma pessoa vem uma vez por plataforma; o nome é o do PC.
        if p["platformType"].as_str().is_some_and(|t| t != "uplay") { return None; }
        let nome = limpo(p["nameOnPlatform"].as_str()?);
        Some((p["profileId"].as_str().filter(|i| um_id(i))?.to_string(), nome)).filter(|(_, n)| !n.is_empty())
    }).collect()
}

/// As conversas a dois, com quem são.
fn canais_de(v: &Value, eu: &str) -> Vec<Canal> {
    v["channels"].as_array().into_iter().flatten().filter_map(|c| {
        if c["type"].as_str().is_some_and(|t| t != "DM") { return None; }
        let id = c["id"].as_str().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))?;
        let com = c["memberships"].as_array()?.iter().filter_map(|m| le(m, "profileId", "profile_id").as_str()).find(|p| *p != eu && um_id(p))?;
        Some(Canal { id: id.into(), com: com.into(), ultima: le(c, "lastMessageTime", "last_message_time").as_str().unwrap_or("").into() })
    }).collect()
}

fn mensagem_de(m: &Value) -> Option<Msg> {
    let tipo = m["type"].as_str().unwrap_or("TEXT_MESSAGE");
    let convite = tipo == "GAME_INVITE";
    let texto: String = le(m, "textMessage", "text_message").as_str().unwrap_or("").chars().filter(|c| *c == '\n' || !c.is_control()).take(4000).collect();
    let texto = if convite { "(convite para jogar)".into() } else if tipo == "TEXT_MESSAGE" && !texto.is_empty() { texto } else { return None };
    Some(Msg { id: m["id"].as_str()?.into(), de: le(m, "authorId", "author_id").as_str().unwrap_or("").into(), texto, quando: le(m, "createTime", "create_time").as_str().unwrap_or("").into(), convite })
}

fn mensagens_de(v: &Value) -> Vec<Msg> {
    let mut m: Vec<Msg> = v["messages"].as_array().into_iter().flatten().filter_map(mensagem_de).collect();
    m.sort_by(|a, b| a.quando.cmp(&b.quando));
    m
}

/// A sessão que uma resposta (ou a página) traz, por cima da que já havia.
fn conta_de(v: &Value, antes: Conta) -> Option<Conta> {
    let t = |c: &str| v[c].as_str().filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic())).map(str::to_string);
    let c = Conta {
        id: t("profileId").or(t("userId")).filter(|i| um_id(i)).unwrap_or(antes.id),
        nome: v["nameOnPlatform"].as_str().map(limpo).filter(|n| !n.is_empty()).unwrap_or(antes.nome),
        ticket: t("ticket")?,
        sessao: t("sessionId").unwrap_or(antes.sessao),
        lembrar: t("rememberMeTicket").unwrap_or(antes.lembrar),
        pego_em: redes::agora(),
    };
    (um_id(&c.id) && um_id(&c.sessao)).then_some(c)
}

/* ------------------------------------------------------------------------ */
/* A rede                                                                    */
/* ------------------------------------------------------------------------ */

fn com_a_conta(p: reqwest::RequestBuilder, c: &Conta) -> reqwest::RequestBuilder {
    p.header("Ubi-AppId", PROGRAMA).header("Ubi-SessionId", &c.sessao).header("Authorization", format!("Ubi_v1 t={}", c.ticket))
}

async fn pegar(http: &reqwest::Client, c: &Conta, url: &str) -> Result<Value, u16> {
    let r = com_a_conta(http.get(url), c).send().await.map_err(|_| 0u16)?;
    if !r.status().is_success() { return Err(r.status().as_u16()); }
    r.json().await.map_err(|_| 0)
}

/// Renova pela própria sessão; vencida, pelo "continuar conectado". `Err(true)`: só com a pessoa.
async fn renovar(http: &reqwest::Client, c: Conta) -> Result<Conta, bool> {
    let url = format!("{WEB}/v3/profiles/sessions");
    let mut negou = false;
    for lembrar in [false, true] {
        if lembrar && c.lembrar.is_empty() { continue; }
        let p = if lembrar {
            http.post(&url).header("Ubi-AppId", PROGRAMA).header("Ubi-RequestedPlatformType", "uplay").header("Authorization", format!("rm_v1 t={}", c.lembrar)).json(&json!({ "rememberMe": true }))
        } else { com_a_conta(http.put(&url), &c).header("Content-Type", "application/json") };
        let Ok(r) = p.send().await else { return Err(false) };
        negou = matches!(r.status().as_u16(), 400 | 401 | 403);
        if r.status().is_success() { if let Some(n) = r.json::<Value>().await.ok().and_then(|v| conta_de(&v, c.clone())) { return Ok(n); } }
    }
    Err(negou)
}

/// Manda; sem conversa ainda, abre uma antes.
async fn enviar(http: &reqwest::Client, c: &Conta, canal: Option<String>, para: &str, texto: &str) -> Result<Option<Msg>, String> {
    let recusou = |s: u16| match s { 0 => "sem conexão com a Ubisoft".to_string(), 401 => "a sessão da Ubisoft venceu".into(), 403 => "a Ubisoft não deixou (vocês são amigos?)".into(), 429 => "a Ubisoft pediu para esperar um pouco".into(), s => format!("a Ubisoft recusou ({s})") };
    let mandar = |url: String, corpo: Value| async move {
        let r = com_a_conta(http.post(url), c).json(&corpo).send().await.map_err(|_| 0u16)?;
        if r.status().is_success() { Ok(r.json::<Value>().await.unwrap_or_default()) } else { Err(r.status().as_u16()) }
    };
    let canal = match canal {
        Some(c) => c,
        None => {
            let v = mandar(format!("{CANAIS}/spaces/{ESPACO}/channels"), json!({ "channel": { "type": "DM" }, "members": [para] })).await.map_err(recusou)?;
            let c = if v["channel"].is_object() { &v["channel"] } else { &v };
            c["id"].as_str().filter(|i| i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).ok_or("a Ubisoft não abriu a conversa")?.to_string()
        }
    };
    let url = format!("{CANAIS}/spaces/{ESPACO}/channels/{canal}/messages");
    let uma = json!({ "type": "TEXT_MESSAGE", "textMessage": texto });
    // O corpo pode ser a mensagem dentro de `message`, como no abrir a conversa, ou ela solta. O 400
    // é "não entendi": nada foi mandado, e tentar do outro jeito não repete a mensagem.
    let r = match mandar(url.clone(), json!({ "message": uma })).await { Err(400) => mandar(url, uma).await, r => r };
    let v = r.map_err(recusou)?;
    Ok(mensagem_de(if v["message"].is_object() { &v["message"] } else { &v }))
}

/// O websocket dos avisos: qualquer notícia de canal manda ler de novo.
async fn sino(c: Conta, vez: u64, ev: mpsc::UnboundedSender<Ev>) {
    let url = format!("wss://public-ws-ubiservices.ubi.com/v2/websocket?NotificationTypes=upc_channel_created,upc_channel_message_created,upc_channel_memberships_created&SpaceIds={ESPACO}&Ubi-AppId={PROGRAMA}&Ubi-SessionId={}&Authorization=Ubi_v1%20t%3D{}", c.sessao, redes::escapar(&c.ticket).replace('+', "%2B"));
    if let Ok(Ok((mut ws, _))) = tokio::time::timeout(Duration::from_secs(20), tokio_tungstenite::connect_async(url)).await {
        let mut toca = tokio::time::interval(Duration::from_secs(60));
        loop {
            tokio::select! {
                m = ws.next() => match m {
                    Some(Ok(Message::Text(t))) => if t.contains("upc_channel") { let _ = ev.send(Ev::Novidade); },
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    _ => {}
                },
                _ = toca.tick() => if ws.send(Message::Ping(Vec::new())).await.is_err() { break; }
            }
        }
    }
    let _ = ev.send(Ev::AvisosCairam(vez));
}

/// O tamanho na frente, como o demux e o serviço de amigos querem.
fn com_tamanho(b: &[u8]) -> Vec<u8> { [&(b.len() as u32).to_be_bytes()[..], b].concat() }

/// A primeira mensagem inteira do que já chegou.
fn tirar(resto: &mut Vec<u8>) -> Option<Vec<u8>> {
    let n = u32::from_be_bytes(resto.get(..4)?.try_into().ok()?) as usize;
    if resto.len() - 4 < n { return None; }
    let b = resto[4..4 + n].to_vec();
    resto.drain(..4 + n);
    Some(b)
}

async fn ligacao(vez: u64, ev: mpsc::UnboundedSender<Ev>) {
    let _ = conversa(vez, &ev).await;
    let _ = ev.send(Ev::Caiu(vez));
}

async fn conversa(vez: u64, ev: &mpsc::UnboundedSender<Ev>) -> Option<()> {
    use tokio_rustls::rustls;
    let raizes = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().ok()?.with_root_certificates(raizes).with_no_client_auth();
    let abrir = async {
        let tcp = tokio::net::TcpStream::connect((DEMUX, 443)).await.ok()?;
        tokio_rustls::TlsConnector::from(Arc::new(cfg)).connect(DEMUX.try_into().ok()?, tcp).await.ok()
    };
    let (mut entra, mut sai) = tokio::io::split(tokio::time::timeout(Duration::from_secs(20), abrir).await.ok()??);
    let (saida, mut mandar) = mpsc::unbounded_channel::<Vec<u8>>();
    ev.send(Ev::Ligou(vez, saida)).ok()?;
    let (mut resto, mut b) = (Vec::new(), vec![0u8; 16 << 10]);
    loop {
        tokio::select! {
            n = entra.read(&mut b) => {
                let n = n.ok().filter(|n| *n > 0)?;
                resto.extend_from_slice(&b[..n]);
                while let Some(m) = tirar(&mut resto) { ev.send(Ev::Veio(vez, m)).ok()?; }
                if resto.len() > MAIOR { return None; }
            }
            m = mandar.recv() => { sai.write_all(&m?).await.ok()?; sai.flush().await.ok()?; }
        }
    }
}

/* ------------------------------------------------------------------------ */
/* A janela de entrar                                                        */
/* ------------------------------------------------------------------------ */

/// Abre a janela num processo à parte, como a da loja da Steam: o navegador some com ele.
async fn janela() -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let s = tokio::process::Command::new(exe).arg("--login-ubisoft").creation_flags(0x0800_0000).kill_on_drop(true).status().await.map_err(|e| e.to_string())?;
    match s.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        Some(3) => Err("o Tungsten precisa do Chrome ou do Edge para mostrar a página da Ubisoft".into()),
        _ => Err("não consegui abrir a página da Ubisoft".into()),
    }
}

pub fn run_login() -> ! {
    let codigo = tokio::runtime::Builder::new_current_thread().enable_all().build().map_or(2, |rt| rt.block_on(login()).unwrap_or(2));
    std::process::exit(codigo)
}

/// O que a página da Ubisoft guarda no navegador depois que a pessoa entra.
const LER_SESSAO: &str = r#"(() => {
  if (location.origin !== 'https://connect.ubisoft.com') return '{}';
  const le = c => { try { return JSON.parse(localStorage.getItem(c)) || {}; } catch (e) { return {}; } };
  return JSON.stringify(Object.assign({}, le('PRODlastProfile'), le('PRODrememberMe'), le('PRODloginData')));
})()"#;

async fn login() -> Option<i32> {
    let Some(exe) = crate::steam_loja::navegador() else { return Some(3) };
    let perfil = crate::emulators::directory().join("ubisoft-chrome");
    let _ = std::fs::create_dir_all(&perfil);
    let porta = perfil.join("DevToolsActivePort");
    let _ = std::fs::remove_file(&porta);
    let url = format!("https://connect.ubisoft.com/login?appId={PROGRAMA}&genomeId={GENOMA}&lang=pt-BR&nextUrl=https:%2F%2Fconnect.ubisoft.com%2Fready");
    let mut filho = tokio::process::Command::new(exe)
        .args(["--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--window-size=520,780"])
        .arg(format!("--user-data-dir={}", perfil.display())).arg(format!("--app={url}"))
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true).spawn().ok()?;
    let mut ws_url = None;
    for _ in 0..600 {
        ws_url = std::fs::read_to_string(&porta).ok().and_then(|t| { let mut l = t.lines(); Some(format!("ws://127.0.0.1:{}{}", l.next()?.trim(), l.next()?.trim())) });
        if ws_url.is_some() { break; }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (mut ws, _) = tokio_tungstenite::connect_async(ws_url?).await.ok()?;
    let mut n = 0u64;
    let mut sessao: Option<String> = None;
    macro_rules! pedir { ($metodo:expr, $params:expr) => {{
        n += 1;
        let mut m = json!({ "id": n, "method": $metodo, "params": $params });
        if let Some(s) = &sessao { m["sessionId"] = json!(s); }
        let mut resposta = None;
        if ws.send(Message::Text(m.to_string())).await.is_ok() {
            while let Some(Ok(m)) = ws.next().await {
                let Message::Text(t) = m else { continue };
                let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                if v["id"].as_u64() == Some(n) { resposta = Some(v); break; }
            }
        }
        resposta
    }}; }
    let alvos = pedir!("Target.getTargets", json!({}))?;
    let alvo = alvos["result"]["targetInfos"].as_array()?.iter().find(|t| t["type"] == "page")?["targetId"].as_str()?.to_string();
    let anexo = pedir!("Target.attachToTarget", json!({ "targetId": alvo, "flatten": true }))?;
    sessao = Some(anexo["result"]["sessionId"].as_str()?.to_string());
    for _ in 0..1500 {
        tokio::time::sleep(Duration::from_millis(800)).await;
        // Sem resposta, a pessoa fechou a janela.
        let Some(v) = pedir!("Runtime.evaluate", json!({ "expression": LER_SESSAO, "returnByValue": true })) else { return Some(1) };
        let v: Value = v["result"]["result"]["value"].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
        let Some(c) = conta_de(&v, Conta::default()) else { continue };
        let codigo = if guardar_conta(&c).is_ok() { 0 } else { 2 };
        /* A SESSÃO SAI DO NAVEGADOR: guardada cifrada aqui, não precisa ficar também no perfil dele. */
        let _ = pedir!("Storage.clearDataForOrigin", json!({ "origin": "https://connect.ubisoft.com", "storageTypes": "local_storage" }));
        let _ = pedir!("Browser.close", json!({}));
        let _ = tokio::time::timeout(Duration::from_secs(8), filho.wait()).await;
        return Some(codigo);
    }
    Some(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EU: &str = "11111111-1111-1111-1111-111111111111";
    const ANA: &str = "22222222-2222-2222-2222-222222222222";
    const BIA: &str = "33333333-3333-3333-3333-333333333333";

    fn mundo() -> (Mundo, std_mpsc::Receiver<Aviso>, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (avisa, avisos) = std_mpsc::channel();
        let (ev, _) = mpsc::unbounded_channel();
        let mut m = Mundo::novo(Arc::default(), avisa, ev);
        m.conta = Some(Conta { id: EU.into(), ticket: "T".into(), sessao: EU.into(), pego_em: redes::agora(), ..Default::default() });
        let (saida, sai) = mpsc::unbounded_channel();
        m.evento(Ev::Ligou(0, saida));
        (m, avisos, sai)
    }
    fn mandada(sai: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<u8> { let mut b = sai.try_recv().unwrap(); tirar(&mut b).unwrap() }
    fn empurra(e: Escreve) -> Vec<u8> { Escreve::new().msg(2, Escreve::new().msg(1, Escreve::new().num(1, 9).bytes(2, com_tamanho(&e.0)))).0 }
    fn amigo(id: &str, nome: &str, rel: u64) -> Escreve { Escreve::new().num(1, 0).msg(2, Escreve::new().bytes(1, id).bytes(2, nome)).num(3, rel) }

    /// A versão, a conta, a porta e a lista, na ordem do servidor.
    fn dentro() -> (Mundo, std_mpsc::Receiver<Aviso>, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (mut m, a, mut sai) = mundo();
        mandada(&mut sai);
        m.receber(&Escreve::new().msg(1, Escreve::new().num(1, 1).msg(5, Escreve::new().num(1, 1).num(5, 13459))).0);
        assert_eq!(campo(campo(campo(&mandada(&mut sai), 2).unwrap().bytes(), 4).unwrap().bytes(), 1).unwrap().num(), 13459);
        mandada(&mut sai);
        m.receber(&Escreve::new().msg(1, Escreve::new().num(1, 2).msg(2, Escreve::new().num(1, 1))).0);
        mandada(&mut sai);
        m.receber(&Escreve::new().msg(1, Escreve::new().num(1, 3).msg(3, Escreve::new().num(1, 9).num(2, 1))).0);
        let b = mandada(&mut sai);
        let mut dados = campo(campo(campo(&b, 2).unwrap().bytes(), 1).unwrap().bytes(), 2).unwrap().bytes().to_vec();
        let b = tirar(&mut dados).unwrap();
        let inicio = campo(campo(&b, 1).unwrap().bytes(), 22).unwrap();
        assert_eq!(campo(inicio.bytes(), 4).unwrap().num(), 3, "entra invisível");
        m.receber(&empurra(Escreve::new().msg(1, Escreve::new().num(1, 1).msg(22, Escreve::new().num(1, 1).msg(2, amigo(ANA, "Ana", 3)).msg(2, amigo(BIA, "Bia", 2))))));
        (m, a, sai)
    }

    #[test]
    fn entra_e_monta_a_lista() {
        let (mut m, ..) = dentro();
        assert_eq!(m.r.r.estado, Estado::Pronto);
        assert_eq!((m.r.r.lista[0].presenca.as_str(), m.r.pedidos[0].gamertag.as_str()), ("Ubisoft · Offline", "Bia"));
        let estado = Escreve::new().msg(1, Escreve::new().bytes(1, ANA)).num(2, 2).msg(3, Escreve::new().num(1, 635).bytes(3, "Rainbow Six Siege"));
        // Partida em dois pacotes: espera o resto.
        let b = com_tamanho(&Escreve::new().msg(2, Escreve::new().msg(2, Escreve::new().msg(1, estado))).0);
        for p in b.chunks(b.len() / 2 + 1) { m.receber(&Escreve::new().msg(2, Escreve::new().msg(1, Escreve::new().num(1, 9).bytes(2, p))).0); }
        assert_eq!((m.r.r.lista[0].presenca.as_str(), m.r.r.lista[0].online), ("Ubisoft · Jogando Rainbow Six Siege", true));
    }

    #[test]
    fn o_ubisoft_connect_tem_a_vez() {
        let (mut m, ..) = dentro();
        m.demux = None;
        m.passo(1, true);
        // Sem tarefa viva não havia o que desligar; com uma, a ligação acaba e ninguém fica "online".
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let _g = rt.enter();
        m.demux = Some(tokio::spawn(async {}));
        m.gente.get_mut(ANA).unwrap().estado = 1;
        m.passo(2, true);
        assert!(m.demux.is_none() && m.saida.is_none() && m.conexao == 0);
        assert_eq!((m.r.r.lista[0].presenca.as_str(), m.r.r.lista[0].online), ("Ubisoft", false));
        m.pedido(Pedido::Aceitar(chave(BIA)));
        assert!(m.r.r.aviso.contains("Ubisoft Connect"));
    }

    #[test]
    fn o_convite_so_vale_de_amigo() {
        let (mut m, avisos, _s) = dentro();
        let c = |de: &str| empurra(Escreve::new().msg(2, Escreve::new().msg(3, Escreve::new().msg(1, Escreve::new().bytes(1, de).msg(3, Escreve::new().num(1, 635).bytes(3, "Siege"))))));
        m.receber(&c(BIA));
        assert!(avisos.try_recv().is_err() && m.r.convites.is_empty());
        m.receber(&c(ANA));
        assert_eq!(m.r.convites[0].abre, "uplay://launch/635/0");
        assert!(avisos.try_recv().unwrap().convite);
    }

    #[test]
    fn a_mensagem_nova_avisa_uma_vez() {
        let (mut m, avisos, _s) = dentro();
        let canal = |t: &str| canais_de(&json!({ "channels": [
            { "id": "c1", "type": "DM", "memberships": [{ "profileId": EU }, { "profileId": ANA }], "lastMessageTime": t },
            { "id": "g1", "type": "GROUP", "memberships": [{ "profileId": BIA }] },
        ] }), EU);
        let msgs = |v: &[(&str, &str, &str)]| mensagens_de(&json!({ "messages": v.iter().map(|(i, de, t)| json!({ "id": i, "authorId": de, "textMessage": t, "createTime": i, "type": "TEXT_MESSAGE" })).collect::<Vec<_>>() }));
        assert_eq!(canal("1").len(), 1, "grupo não é conversa a dois");
        m.evento(Ev::Canais(canal("1")));
        m.evento(Ev::Mensagens(ANA.into(), Some(msgs(&[("1", ANA, "velha")]))));
        assert!(avisos.try_recv().is_err(), "o que já estava lá não avisa");
        m.evento(Ev::Canais(canal("2")));
        m.evento(Ev::Mensagens(ANA.into(), Some(msgs(&[("2", ANA, "bora?"), ("1", ANA, "velha")]))));
        assert_eq!(avisos.try_recv().unwrap().texto, "bora?");
        assert!(m.r.r.lista[0].nao_lida);
        m.evento(Ev::Canais(canal("2")));
        m.evento(Ev::Canais(canal("3")));
        m.evento(Ev::Mensagens(ANA.into(), Some(msgs(&[("1", ANA, "velha"), ("2", ANA, "bora?"), ("3", EU, "bora")]))));
        assert!(avisos.try_recv().is_err(), "a minha não avisa");
        m.pedido(Pedido::Conversa(chave(ANA)));
        assert!(!m.r.r.lista[0].nao_lida);
        assert_eq!(m.r.r.mensagens.iter().map(|m| (m.texto.as_str(), m.minha)).collect::<Vec<_>>(), [("velha", false), ("bora?", false), ("bora", true)]);
    }

    #[test]
    fn le_a_sessao_da_pagina() {
        assert!(conta_de(&json!({}), Conta::default()).is_none());
        let c = conta_de(&json!({ "ticket": "abc", "sessionId": EU, "userId": ANA, "nameOnPlatform": "Ana", "rememberMeTicket": "rm" }), Conta::default()).unwrap();
        assert_eq!((c.id.as_str(), c.lembrar.as_str(), c.nome.as_str()), (ANA, "rm", "Ana"));
        // A renovação não repete tudo: fica o que havia.
        let n = conta_de(&json!({ "ticket": "novo" }), c.clone()).unwrap();
        assert_eq!((n.ticket.as_str(), n.lembrar.as_str(), n.id == c.id), ("novo", "rm", true));
        assert!(conta_de(&json!({ "ticket": "a\r\nX: y", "sessionId": EU, "userId": ANA }), Conta::default()).is_none());
        assert_eq!(amigos_de(&json!({ "friends": [{ "pid": ANA, "state": "Friends" }, { "pid": BIA, "state": "PendingReceivedInvite" }, { "pid": "x" }] })), [(ANA.to_string(), 3, false), (BIA.to_string(), 2, false)]);
    }

    /// Pela rede, sem conta: o servidor diz a versão que quer e recusa a sessão falsa.
    #[test]
    #[ignore]
    fn o_demux_atende() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (ev, mut eventos) = mpsc::unbounded_channel();
            let (mut m, ..) = mundo();
            m.vez = 7;
            tokio::spawn(ligacao(7, ev));
            let mut respostas = 0;
            while m.quedas == 0 {
                let e = tokio::time::timeout(Duration::from_secs(40), eventos.recv()).await.expect("sem resposta").unwrap();
                if let Ev::Veio(_, b) = &e { respostas += 1; eprintln!("{} bytes {:?}", b.len(), &b[..b.len().min(60)]); }
                m.evento(e);
            }
            assert!(respostas >= 2, "a versão e a recusa da conta");
        });
    }
}
