//! Os amigos, as conversas e os convites da Steam, falando direto com o servidor de amigos dela.
//!
//! ENTRAR É PELO QR CODE OFICIAL: a Steam gera o código, a pessoa o lê com o app da Steam no celular
//! e aprova lá. O Tungsten nunca vê a senha nem o Steam Guard; recebe uma chave de renovação só
//! desta entrada, guardada cifrada pelo Windows, e que a pessoa pode cancelar no app quando quiser.
//!
//! A LIGAÇÃO É UM WEBSOCKET ABERTO, como o do Discord: a mensagem chega na hora, sem perguntar de
//! tempos em tempos. Os números das mensagens são os das definições que a comunidade publica em
//! domínio público (github.com/SteamDatabase/Protobufs); os que usamos estão logo abaixo.
//!
//! CONVIVE COM O PROGRAMA DA STEAM: cada entrada leva um número próprio, e uma não derruba a outra.
//! O "aparecer offline" ou "invisível" escolhido na Steam deste PC vale aqui também: abrir o Tungsten
//! não mostra ninguém online (ver `estado_escolhido`).
use crate::{
    discord::{Estado, Retrato},
    protomini::{campo, Escreve, Le, Valor},
    redes::{self, limpo, Aviso, Pedido, Rede, Social},
    xbox_social::{Convite, Mensagem, Pessoa},
};
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::{protocol::WebSocketConfig, Message};

pub const PREFIXO: &str = "steam:";
/// A Steam aceita mais; além disto já não é conversa.
pub const LIMITE_MENSAGEM: usize = 2000;
const API: &str = "https://api.steampowered.com";
const PROTOCOLO: u64 = 65580;
/// A conta de uma pessoa: universo público, tipo pessoal, instância do computador.
const BASE_ID: u64 = 0x0110_0001_0000_0000;
/// Nome, estado, jogo, "visto por último" e a sala em que se está.
const O_QUE_SABER: u64 = 1 | 2 | 16 | 64 | 256 | 4096;
const SEM_FOTO: &str = "fef49e7fa7e1997310d705b2a6158ff8dc1cdfeb";
/// Uma mensagem maior que isto não é da conversa: a ligação cai em vez de encher a memória.
const MAIOR: usize = 16 << 20;
const GUARDA: usize = 200;

mod msg {
    pub const MULTI: u32 = 1;
    pub const RESPOSTA: u32 = 147;
    pub const PEDIDO: u32 = 151;
    pub const DO_SERVIDOR: u32 = 152;
    pub const BATIDA: u32 = 703;
    pub const SAIR: u32 = 706;
    pub const TIRAR_AMIGO: u32 = 714;
    pub const MEU_ESTADO: u32 = 716;
    pub const ENTROU: u32 = 751;
    pub const CAIU: u32 = 757;
    pub const ESTADOS: u32 = 766;
    pub const AMIGOS: u32 = 767;
    pub const POR_AMIGO: u32 = 791;
    pub const POR_AMIGO_RESPOSTA: u32 = 792;
    pub const PEDIR_ESTADOS: u32 = 815;
    pub const ENTRAR: u32 = 5514;
    pub const CONVIDAR_SALA: u32 = 6621;
    pub const CONVIDAR: u32 = 7005;
    pub const OI: u32 = 9805;
}

/* ------------------------------------------------------------------------ */
/* A conta guardada                                                          */
/* ------------------------------------------------------------------------ */

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Conta {
    id: u64,
    chave: String,
    #[serde(default)]
    nome: String,
}

fn arquivo() -> std::path::PathBuf { crate::emulators::directory().join("steam-amigos.dpapi") }

fn ler_conta() -> Option<Conta> {
    serde_json::from_str::<Conta>(&crate::secrets::load(&arquivo()).ok()?).ok().filter(|c| pessoa_mesmo(c.id) && !c.chave.is_empty())
}

fn guardar_conta(c: &Conta) -> Result<(), String> {
    crate::secrets::save_account(&arquivo(), &serde_json::to_string(c).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// De quem é a chave, e até quando vale: o miolo do JWT (não é segredo e não é conferido aqui).
fn dono_da_chave(jwt: &str) -> Option<(u64, u64)> {
    let miolo = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1)?.trim_end_matches('=')).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&miolo).ok()?;
    Some((v["sub"].as_str()?.parse().ok()?, v["exp"].as_u64().unwrap_or(u64::MAX)))
}

/// O que a pessoa escolheu mostrar na Steam deste PC: 1 online, 7 invisível. Sem saber, invisível:
/// melhor não aparecer do que mostrar quem não queria.
fn estado_escolhido(id: u64) -> u64 {
    let Some(raiz) = crate::installed::steam_root() else { return 7 };
    let p = raiz.join("userdata").join((id as u32).to_string()).join("config").join("localconfig.vdf");
    crate::update_store::read_bounded(&p, 32 << 20).ok().map_or(7, |b| estado_no_arquivo(&String::from_utf8_lossy(&b)))
}

fn estado_no_arquivo(texto: &str) -> u64 {
    let Some(i) = texto.find("ePersonaState") else { return 7 };
    match texto[i + 13..].trim_start_matches(['\\', '"', ':', ' ']).chars().next() {
        // Ocupado, ausente e "dormindo" são de quem aparece; offline e invisível, de quem não.
        Some(c @ '1'..='6') => c as u64 - '0' as u64,
        _ => 7,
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
        // Uma captura de tela nunca lê os amigos de verdade (ver `discord.rs`).
        if crate::discord::em_captura() || cfg!(test) { return s; }
        let _ = std::thread::Builder::new().name("vitrine-steam-amigos".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            rt.block_on(laco(entrada, partilha, avisa));
        });
        s
    }
}

/// O que as tarefas da rede contam ao laço. O primeiro número é a vez: o de uma tarefa velha é ignorado.
enum Ev {
    Ligou(u64, mpsc::UnboundedSender<Vec<u8>>),
    /// A mensagem, o cabeçalho e o corpo.
    Veio(u64, u32, Vec<u8>, Vec<u8>),
    Caiu(u64),
    Qr(u64, String),
    Leu(u64),
    /// A chave de renovação e o nome da conta.
    Aprovou(u64, String, String),
    QrFim(u64, String),
    Jogo(u32, String),
}

impl Ev {
    fn vez(&self) -> Option<u64> {
        match self {
            Ev::Ligou(v, _) | Ev::Veio(v, ..) | Ev::Caiu(v) | Ev::Qr(v, _) | Ev::Leu(v) | Ev::Aprovou(v, ..) | Ev::QrFim(v, _) => Some(*v),
            Ev::Jogo(..) => None,
        }
    }
}

/// O que fazer com a resposta de um pedido.
enum Espera { Conversa(u64), Envio(u64, String), NaoLidas }

#[derive(Clone, Default)]
struct Amigo { nome: String, estado: u64, app: u32, jogo: String, sala: u64, conectar: String, foto: String, visto: u64 }

struct Mundo {
    partilha: Arc<Mutex<(u64, Social)>>,
    avisa: std_mpsc::Sender<Aviso>,
    fotos: std_mpsc::Sender<Vec<String>>,
    fotos_pedidas: HashSet<String>,
    http: reqwest::Client,
    ev: mpsc::UnboundedSender<Ev>,
    r: Social,
    conta: Option<Conta>,
    vez: u64,
    tarefa: Option<tokio::task::JoinHandle<()>>,
    saida: Option<mpsc::UnboundedSender<Vec<u8>>>,
    sessao: u64,
    batida: Duration,
    dentro: bool,
    tentativas: u32,
    de_novo: Option<tokio::time::Instant>,
    trabalho: u64,
    esperas: HashMap<u64, Espera>,
    /// id → relação (2 pediu amizade, 3 amigo, 4 pedido meu).
    relacoes: HashMap<u64, u64>,
    gente: HashMap<u64, Amigo>,
    conversas: HashMap<u64, Vec<Mensagem>>,
    /// id → (quantas não lidas, começo da última).
    caixa: HashMap<u64, (u64, String)>,
    /// A conversa aberta de verdade (espiar não marca como lida).
    aberta: Option<u64>,
    jogos: HashMap<u32, String>,
    jogos_pedidos: HashSet<u32>,
    convites: Vec<(u64, u32, Convite)>,
}

pub fn chave(id: u64) -> String { format!("{PREFIXO}{id}") }
fn id_da(chave: &str) -> Option<u64> { chave.strip_prefix(PREFIXO)?.parse().ok().filter(|i| pessoa_mesmo(*i)) }
/// Grupos e servidores também têm número: só contas de pessoas são amigos.
fn pessoa_mesmo(id: u64) -> bool { id >> 52 == BASE_ID >> 52 }

async fn laco(mut entrada: mpsc::UnboundedReceiver<Pedido>, partilha: Arc<Mutex<(u64, Social)>>, avisa: std_mpsc::Sender<Aviso>) {
    let (ev, mut eventos) = mpsc::unbounded_channel();
    let mut m = Mundo::novo(partilha, avisa, ev);
    m.conta = ler_conta();
    // Com conta guardada, liga já: a mensagem precisa chegar com a tela de amigos fechada.
    m.ligar();
    let longe = Duration::from_secs(3600);
    let mut batida = tokio::time::Instant::now() + longe;
    loop {
        let quando = m.de_novo.unwrap_or_else(|| tokio::time::Instant::now() + longe);
        tokio::select! {
            p = entrada.recv() => match p { Some(p) => m.pedido(p), None => return },
            Some(e) = eventos.recv() => {
                let antes = m.dentro;
                m.evento(e);
                if m.dentro && !antes { batida = tokio::time::Instant::now() + m.batida; }
            }
            _ = tokio::time::sleep_until(quando) => { m.de_novo = None; m.ligar(); }
            _ = tokio::time::sleep_until(batida) => {
                batida = tokio::time::Instant::now() + if m.dentro { m.batida } else { longe };
                if m.dentro { m.mandar(msg::BATIDA, Escreve::new()); }
            }
        }
    }
}

impl Mundo {
    fn novo(partilha: Arc<Mutex<(u64, Social)>>, avisa: std_mpsc::Sender<Aviso>, ev: mpsc::UnboundedSender<Ev>) -> Self {
        Self {
            fotos: redes::linha_das_fotos(partilha.clone()), partilha, avisa, ev, fotos_pedidas: HashSet::new(),
            http: reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_default(),
            r: Social::default(), conta: None, vez: 0, tarefa: None, saida: None, sessao: 0, batida: Duration::from_secs(9), dentro: false,
            tentativas: 0, de_novo: None, trabalho: 0, esperas: HashMap::new(), relacoes: HashMap::new(), gente: HashMap::new(),
            conversas: HashMap::new(), caixa: HashMap::new(), aberta: None, jogos: HashMap::new(), jogos_pedidos: HashSet::new(),
            convites: Vec::new(),
        }
    }

    fn eu(&self) -> u64 { self.conta.as_ref().map_or(0, |c| c.id) }

    fn publicar(&mut self) { redes::publicar(&self.partilha, &mut self.r); }

    fn avisar(&mut self, texto: &str) { self.r.r.aviso = texto.into(); self.publicar(); }

    /// O que estava em curso acaba; uma vez nova começa.
    fn outra_vez(&mut self) {
        self.vez += 1;
        self.saida = None;
        self.dentro = false;
        self.esperas.clear();
        if let Some(t) = self.tarefa.take() { t.abort(); }
    }

    /* ---------------- a ligação ---------------- */

    fn ligar(&mut self) {
        let Some(conta) = self.conta.clone() else { return };
        if dono_da_chave(&conta.chave).is_some_and(|(_, ate)| ate <= redes::agora()) {
            return self.esquecer("a entrada da Steam venceu: leia o QR code de novo");
        }
        self.outra_vez();
        self.r.r.estado = Estado::Conectando;
        self.r.r.eu = conta.nome;
        self.publicar();
        self.tarefa = Some(tokio::spawn(ligacao(self.http.clone(), self.vez, self.ev.clone())));
    }

    fn entrar_na_conta(&mut self) {
        let Some(c) = self.conta.clone() else { return };
        self.sessao = 0;
        self.mandar(msg::OI, Escreve::new().num(1, PROTOCOLO));
        // O número do aparelho na rede é inventado: é ele que separa esta entrada da do programa da Steam.
        let corpo = Escreve::new().num(1, PROTOCOLO).bytes(6, "brazilian").num(7, 20).num(8, 1)
            .msg(11, Escreve::new().f32(1, rand::random::<u32>() | 1)).num(33, 2).bytes(96, "Tungsten").num(102, 1).bytes(108, &c.chave);
        self.mandar(msg::ENTRAR, corpo);
    }

    fn mandar(&self, tipo: u32, corpo: Escreve) { self.mandar_com(tipo, Escreve::new(), corpo) }

    fn mandar_com(&self, tipo: u32, extra: Escreve, corpo: Escreve) {
        let Some(saida) = &self.saida else { return };
        let mut cab = Escreve::new().f64(1, self.eu()).num(2, self.sessao);
        cab.0.extend(extra.0);
        let mut b = Vec::with_capacity(8 + cab.0.len() + corpo.0.len());
        b.extend((tipo | 0x8000_0000).to_le_bytes());
        b.extend((cab.0.len() as u32).to_le_bytes());
        b.extend(cab.0);
        b.extend(corpo.0);
        let _ = saida.send(b);
    }

    fn chamar(&mut self, metodo: &str, corpo: Escreve, espera: Option<Espera>) {
        self.trabalho += 1;
        if let Some(e) = espera { self.esperas.insert(self.trabalho, e); }
        self.mandar_com(msg::PEDIDO, Escreve::new().f64(10, self.trabalho).bytes(12, metodo), corpo);
    }

    /// A conta não vale mais, ou a pessoa saiu.
    fn esquecer(&mut self, aviso: &str) {
        if !cfg!(test) { let _ = std::fs::remove_file(arquivo()); }
        self.outra_vez();
        self.de_novo = None;
        self.conta = None;
        self.relacoes.clear();
        self.gente.clear();
        self.conversas.clear();
        self.caixa.clear();
        self.convites.clear();
        self.aberta = None;
        self.r = Social::default();
        self.avisar(aviso);
    }

    /* ---------------- o que a tela pede ---------------- */

    fn pedido(&mut self, p: Pedido) {
        match p {
            Pedido::Abrir => if self.dentro { self.pedir_estados(); } else if self.de_novo.take().is_some() { self.ligar(); },
            Pedido::Fechar => self.aberta = None,
            Pedido::Entrar if self.conta.is_none() && self.r.r.estado == Estado::Desconectado => {
                self.outra_vez();
                self.r.r = Retrato { estado: Estado::Gerando, ..Default::default() };
                self.publicar();
                self.tarefa = Some(tokio::spawn(pelo_qr(self.http.clone(), self.vez, self.ev.clone())));
            }
            Pedido::Entrar => {}
            // Enquanto só havia o QR, sair é desistir dele.
            Pedido::Sair => {
                // A despedida sai antes de a ligação ser cortada.
                self.mandar(msg::SAIR, Escreve::new());
                self.saida = None;
                self.tarefa = None;
                self.esquecer("");
            }
            Pedido::Conversa(c) => self.abrir_conversa(&c, true),
            Pedido::Espiar(c) => self.abrir_conversa(&c, false),
            Pedido::Enviar { chave, texto } => {
                let Some(id) = id_da(&chave) else { return };
                let texto: String = texto.trim().chars().take(LIMITE_MENSAGEM).collect();
                if texto.is_empty() { return; }
                if !self.dentro { return self.avisar("a mensagem não foi: sem conexão com a Steam"); }
                self.r.r.enviando = true;
                self.publicar();
                self.chamar("FriendMessages.SendMessage#1", Escreve::new().f64(1, id).num(2, 1).bytes(3, &texto), Some(Espera::Envio(id, texto)));
            }
            Pedido::Buscar(texto) => self.buscar(&texto),
            Pedido::Pedir(c) | Pedido::Aceitar(c) => if let Some(id) = id_da(&c) { self.mandar(msg::POR_AMIGO, Escreve::new().f64(1, id)); },
            Pedido::Recusar(c) => if let Some(id) = id_da(&c) {
                // Só um pedido pode ser recusado por aqui: amigo de verdade não sai por engano.
                if self.relacoes.get(&id) != Some(&2) { return; }
                self.mandar(msg::TIRAR_AMIGO, Escreve::new().f64(1, id));
                self.relacoes.remove(&id);
                self.montar();
            },
            Pedido::Convidar(c) => self.convidar(&c),
        }
    }

    fn abrir_conversa(&mut self, c: &str, de_verdade: bool) {
        let Some(id) = id_da(c) else {
            self.aberta = None;
            self.r.r.conversa_com.clear();
            self.r.r.mensagens.clear();
            self.r.r.conversa_carregando = false;
            return self.publicar();
        };
        self.aberta = de_verdade.then_some(id);
        let tem = self.conversas.get(&id).cloned();
        self.r.r.conversa_com = c.into();
        self.r.r.conversa_carregando = tem.is_none() && self.dentro;
        self.r.r.mensagens = tem.unwrap_or_default();
        self.r.r.aviso.clear();
        if de_verdade { self.li(id); }
        self.montar();
        self.chamar("FriendMessages.GetRecentMessages#1", Escreve::new().f64(1, self.eu()).f64(2, id).num(3, 50), Some(Espera::Conversa(id)));
    }

    /// Lida aqui, lida na Steam também.
    fn li(&mut self, id: u64) {
        let Some(c) = self.caixa.get_mut(&id).filter(|c| c.0 != 0) else { return };
        c.0 = 0;
        self.chamar("FriendMessages.AckMessage#1", Escreve::new().f64(1, id).num(2, redes::agora()), None);
    }

    /// Pelo código de amigo (o número que a Steam mostra em "Adicionar amigo") ou o endereço do perfil.
    fn buscar(&mut self, texto: &str) {
        self.r.busca.clear();
        if !texto.is_empty() && !self.dentro { return self.avisar("entre na Steam, na aba dela, para adicionar pelo código de amigo"); }
        if let Some(id) = codigo_de_amigo(texto).filter(|_| self.dentro) {
            let nome = self.gente.get(&id).map(|a| a.nome.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Código de amigo {}", id as u32));
            self.r.busca.push(Pessoa { xuid: chave(id), gamertag: nome, presenca: "Steam".into(), ..Default::default() });
            self.mandar(msg::PEDIR_ESTADOS, Escreve::new().num(1, O_QUE_SABER).f64(2, id));
        }
        self.publicar();
    }

    /// CONVIDAR É PARA A SALA EM QUE SE ESTÁ. Quem abre a sala é o jogo; sem uma, não há para onde
    /// chamar, e dizer isso é melhor do que um convite que não abre nada.
    fn convidar(&mut self, c: &str) {
        let Some(id) = id_da(c) else { return };
        if !self.dentro { return self.avisar("o convite não foi: sem conexão com a Steam"); }
        let eu = self.gente.get(&self.eu()).cloned().unwrap_or_default();
        let nome = self.gente.get(&id).map(|a| a.nome.clone()).unwrap_or_default();
        if eu.app != 0 && eu.sala != 0 {
            self.mandar_com(msg::CONVIDAR_SALA, Escreve::new().num(3, eu.app as u64), Escreve::new().num(1, eu.app as u64).f64(2, eu.sala).f64(3, id));
        } else if eu.app != 0 && !eu.conectar.is_empty() {
            self.mandar(msg::CONVIDAR, Escreve::new().f64(1, id).f64(2, self.eu()).bytes(3, &eu.conectar));
        } else {
            return self.avisar(if eu.app == 0 { "abra um jogo da Steam para convidar" } else { "este jogo não tem uma sala aberta agora: crie uma nele e convide de novo" });
        }
        self.avisar(&format!("convite enviado para {nome}"));
    }

    fn pedir_estados(&mut self) {
        let ids: Vec<u64> = self.relacoes.keys().copied().chain([self.eu()]).collect();
        for lote in ids.chunks(200) {
            self.mandar(msg::PEDIR_ESTADOS, lote.iter().fold(Escreve::new().num(1, O_QUE_SABER), |e, id| e.f64(2, *id)));
        }
    }

    /* ---------------- o que a rede conta ---------------- */

    fn evento(&mut self, e: Ev) {
        if e.vez().is_some_and(|v| v != self.vez) { return; }
        match e {
            Ev::Ligou(_, saida) => { self.saida = Some(saida); self.entrar_na_conta(); }
            Ev::Veio(_, tipo, cab, corpo) => self.receber(tipo, &cab, &corpo),
            Ev::Caiu(_) => self.cair(None),
            Ev::Qr(_, url) => if let Some((qr, lado)) = redes::qr(&url) {
                self.r.r = Retrato { estado: Estado::Qr, qr, qr_lado: lado, ..Default::default() };
                self.publicar();
            },
            Ev::Leu(_) => if self.r.r.estado == Estado::Qr { self.r.r.estado = Estado::Confirme(String::new()); self.publicar(); },
            Ev::QrFim(_, motivo) => { self.r.r = Retrato::default(); self.avisar(&motivo); }
            Ev::Aprovou(_, chave, nome) => {
                self.r.r = Retrato::default();
                let Some((id, _)) = dono_da_chave(&chave).filter(|(id, _)| pessoa_mesmo(*id)) else {
                    return self.avisar("a Steam respondeu algo ilegível: tente de novo");
                };
                let c = Conta { id, chave, nome };
                if let Err(e) = guardar_conta(&c) { self.r.r.aviso = format!("não guardei a entrada: {e}"); }
                self.conta = Some(c);
                self.tentativas = 0;
                self.ligar();
            }
            Ev::Jogo(app, nome) => if !nome.is_empty() { self.jogos.insert(app, nome); self.montar(); },
        }
    }

    fn cair(&mut self, espera: Option<Duration>) {
        self.outra_vez();
        if self.conta.is_none() { return; }
        let s = (2u64 << self.tentativas.min(6)).min(120) * 1000 + rand::random::<u64>() % 1500;
        self.tentativas += 1;
        self.de_novo = Some(tokio::time::Instant::now() + espera.unwrap_or(Duration::from_millis(s)));
        self.r.r.enviando = false;
        self.r.r.conversa_carregando = false;
        self.r.r.estado = Estado::Conectando;
        self.publicar();
    }

    fn receber(&mut self, tipo: u32, cab: &[u8], corpo: &[u8]) {
        let resultado = || campo(corpo, 1).map_or(2, |v| v.num());
        match tipo {
            msg::MULTI => self.varias(corpo),
            msg::ENTROU => match resultado() {
                1 => {
                    self.sessao = campo(cab, 2).map_or(0, |v| v.num());
                    self.batida = Duration::from_secs(campo(corpo, 3).or_else(|| campo(corpo, 2)).map_or(9, |v| v.num()).clamp(5, 120));
                    self.dentro = true;
                    self.tentativas = 0;
                    self.r.r.estado = Estado::Pronto;
                    self.mandar(msg::MEU_ESTADO, Escreve::new().num(1, estado_escolhido(self.eu())).num(5, 1));
                    self.chamar("FriendMessages.GetActiveMessageSessions#1", Escreve::new().num(2, 1), Some(Espera::NaoLidas));
                    self.publicar();
                }
                // A chave foi cancelada, venceu, ou a conta não pode entrar.
                5 | 15 | 17 | 18 | 26 | 27 | 43 | 73 => self.esquecer("a Steam não aceitou mais esta entrada: leia o QR code de novo"),
                // Tentativas demais: esperar de verdade.
                84 | 87 => self.cair(Some(Duration::from_secs(300))),
                // Servidor cheio, em manutenção, ou pedindo outro: é só tentar de novo.
                _ => self.cair(None),
            },
            msg::CAIU => match resultado() {
                5 | 15 | 26 | 27 | 43 => self.esquecer("esta entrada foi encerrada na Steam: leia o QR code de novo"),
                _ => self.cair(None),
            },
            msg::AMIGOS => {
                if !campo(corpo, 1).is_some_and(|v| v.sim()) { self.relacoes.clear(); }
                let mut novos = false;
                for (_, f) in Le(corpo).filter(|(c, _)| *c == 2) {
                    let (id, rel) = (campo(f.bytes(), 1).map_or(0, |v| v.num()), campo(f.bytes(), 2).map_or(0, |v| v.num()));
                    if !pessoa_mesmo(id) { continue; }
                    if matches!(rel, 2..=4) { self.relacoes.insert(id, rel); novos = true; } else { self.relacoes.remove(&id); }
                }
                if novos { self.pedir_estados(); }
                self.montar();
            }
            msg::ESTADOS => {
                for (_, f) in Le(corpo).filter(|(c, _)| *c == 2) { self.estado_de(f.bytes()); }
                self.montar();
            }
            msg::POR_AMIGO_RESPOSTA => {
                let nome = campo(corpo, 3).map(|v| limpo(&v.texto())).filter(|n| !n.is_empty()).unwrap_or_else(|| "a pessoa".into());
                let frase = match resultado() {
                    1 => format!("pedido de amizade enviado para {nome}"),
                    15 | 40 => "a Steam não deixou: há um bloqueio entre as contas".into(),
                    25 => "a lista de amigos de um de vocês está cheia".into(),
                    29 => "vocês já são amigos, ou o pedido já foi".into(),
                    112 => "a Steam não deixa contas limitadas adicionarem amigos".into(),
                    _ => "a Steam recusou o pedido".into(),
                };
                self.avisar(&frase);
            }
            msg::CONVIDAR => {
                let de = campo(corpo, 2).map_or(0, |v| v.num());
                let onde = campo(corpo, 3).map(|v| v.texto()).unwrap_or_default();
                let app = self.gente.get(&de).map_or(0, |a| a.app);
                self.convite(de, app, 0, &onde);
            }
            msg::RESPOSTA => {
                let Some(e) = campo(cab, 11).and_then(|v| self.esperas.remove(&v.num())) else { return };
                self.resposta(e, campo(cab, 13).map_or(1, |v| v.num()), corpo);
            }
            msg::DO_SERVIDOR if campo(cab, 12).is_some_and(|v| v.bytes() == b"FriendMessagesClient.IncomingMessage#1") => self.chegou(corpo),
            _ => {}
        }
    }

    /// Várias mensagens num pacote, quase sempre comprimido.
    fn varias(&mut self, corpo: &[u8]) {
        let tamanho = campo(corpo, 1).map_or(0, |v| v.num());
        let dentro = campo(corpo, 2).map(|v| v.bytes()).unwrap_or_default();
        let mut solto = Vec::new();
        let mut b = dentro;
        if tamanho > 0 {
            if tamanho > MAIOR as u64 || flate2::read::GzDecoder::new(dentro).take(MAIOR as u64).read_to_end(&mut solto).is_err() { return; }
            b = &solto;
        }
        while b.len() >= 4 {
            let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
            if n > b.len() - 4 { return; }
            let uma = &b[4..4 + n];
            // Um pacote dentro do outro não existe: não se entra nele. E quem caiu no meio não ouve o resto.
            if let Some((tipo, cab, corpo)) = partir(uma).filter(|(t, ..)| *t != msg::MULTI) { self.receber(tipo, cab, corpo); }
            b = &b[4 + n..];
        }
    }

    fn estado_de(&mut self, f: &[u8]) {
        let id = campo(f, 1).map_or(0, |v| v.num());
        if !pessoa_mesmo(id) { return; }
        let a = self.gente.entry(id).or_default();
        // O estado vem inteiro: sem jogo no pacote, a pessoa saiu dele.
        if campo(f, 2).is_some() { (a.app, a.sala) = (0, 0); a.jogo.clear(); a.conectar.clear(); }
        for (c, v) in Le(f) {
            match (c, v) {
                (2, v) => a.estado = v.num(),
                (3, v) => a.app = v.num() as u32,
                (15, v) => a.nome = limpo(&v.texto()),
                (31, v) => a.foto = v.bytes().iter().take(20).map(|b| format!("{b:02x}")).collect(),
                (45 | 47, v) => a.visto = a.visto.max(v.num()),
                (55, v) => a.jogo = limpo(&v.texto()),
                (71, Valor::Bytes(kv)) if campo(kv, 1).is_some_and(|k| k.bytes() == b"connect") => a.conectar = campo(kv, 2).map(|v| v.texto()).unwrap_or_default(),
                (73, v) => a.sala = v.num(),
                _ => {}
            }
        }
        let (app, sem_nome, nome) = (a.app, a.jogo.is_empty(), a.nome.clone());
        if sem_nome { self.nome_do(app); }
        if id == self.eu() && !nome.is_empty() {
            self.r.r.eu = nome.clone();
            if let Some(c) = self.conta.as_mut().filter(|c| c.nome != nome) {
                c.nome = nome;
                if !cfg!(test) { let _ = guardar_conta(c); }
            }
        }
    }

    /// O nome de um jogo que ainda não se sabe, da ficha dele na loja. Uma vez por jogo.
    fn nome_do(&mut self, app: u32) {
        if app == 0 || self.jogos.contains_key(&app) || !self.jogos_pedidos.insert(app) || cfg!(test) { return; }
        tokio::spawn(nome_do_jogo(self.http.clone(), app, self.ev.clone()));
    }

    fn resposta(&mut self, e: Espera, resultado: u64, corpo: &[u8]) {
        match e {
            Espera::Conversa(id) => {
                if resultado == 1 {
                    let minha = self.eu() as u32 as u64;
                    let mut v: Vec<((u64, u64), Mensagem)> = Le(corpo).filter(|(n, _)| *n == 1).map(|(_, m)| {
                        let n = |c| campo(m.bytes(), c).map_or(0, |v| v.num());
                        ((n(2), n(4)), Mensagem {
                            texto: legivel(&campo(m.bytes(), 3).map(|v| v.texto()).unwrap_or_default()),
                            minha: n(1) == minha,
                            hora: redes::hora(n(2)),
                            ..Default::default()
                        })
                    }).collect();
                    v.sort_by_key(|(q, _)| *q);
                    self.conversas.insert(id, v.into_iter().map(|(_, m)| m).collect());
                } else {
                    self.r.r.aviso = "a Steam não devolveu esta conversa".into();
                }
                if id_da(&self.r.r.conversa_com) == Some(id) {
                    self.r.r.conversa_carregando = false;
                    self.r.r.mensagens = self.conversas.get(&id).cloned().unwrap_or_default();
                }
                self.publicar();
            }
            Espera::Envio(id, texto) => {
                self.r.r.enviando = false;
                if resultado == 1 {
                    let foi = campo(corpo, 4).map(|v| v.texto()).filter(|t| !t.is_empty()).unwrap_or(texto);
                    self.guardar_mensagem(id, Mensagem { texto: legivel(&foi), minha: true, hora: redes::hora(campo(corpo, 2).map_or_else(redes::agora, |v| v.num())), ..Default::default() });
                    self.r.r.aviso.clear();
                    self.montar();
                } else {
                    let porque = match resultado { 15 | 40 => "vocês não são amigos, ou há um bloqueio", 25 | 84 => "a Steam pediu para esperar um pouco", _ => "a Steam recusou" };
                    self.avisar(&format!("a mensagem não foi: {porque}"));
                }
            }
            Espera::NaoLidas => {
                for (_, s) in Le(corpo).filter(|(n, _)| *n == 1) {
                    let n = |c| campo(s.bytes(), c).map_or(0, |v| v.num());
                    if n(1) != 0 { self.caixa.entry(BASE_ID + n(1) as u32 as u64).or_default().0 = n(4); }
                }
                self.montar();
            }
        }
    }

    fn guardar_mensagem(&mut self, id: u64, m: Mensagem) {
        let comeco: String = m.texto.chars().take(80).collect();
        self.caixa.entry(id).or_default().1 = if m.minha { format!("Você: {comeco}") } else { comeco };
        // Sem o histórico lido, a conversa espera por ele: só a última enganaria.
        let Some(v) = self.conversas.get_mut(&id) else { return };
        v.push(m);
        if v.len() > GUARDA { v.drain(..v.len() - GUARDA); }
        if id_da(&self.r.r.conversa_com) == Some(id) { self.r.r.mensagens = v.clone(); }
    }

    /// Uma mensagem nova. As que a própria pessoa manda por outro aparelho também chegam aqui.
    fn chegou(&mut self, corpo: &[u8]) {
        let n = |c| campo(corpo, c).map_or(0, |v| v.num());
        let (id, tipo, minha) = (n(1), n(2), n(7) != 0);
        // 1 é texto e 3 convite; o resto é "digitando", saiu da conversa...
        if !pessoa_mesmo(id) || !matches!(tipo, 1 | 3) { return; }
        let bruto = campo(corpo, 4).map(|v| v.texto()).unwrap_or_default();
        if let Some((app, sala, onde)) = convite_no_texto(&bruto).filter(|_| !minha) { return self.convite(id, app, sala, &onde); }
        let texto = legivel(&campo(corpo, 8).map(|v| v.texto()).filter(|t| !t.is_empty()).unwrap_or(bruto));
        if texto.is_empty() { return; }
        self.guardar_mensagem(id, Mensagem { texto: texto.clone(), minha, hora: redes::hora(if n(5) == 0 { redes::agora() } else { n(5) }), ..Default::default() });
        if minha {
            // Respondida de outro aparelho: já foi lida.
            if let Some(c) = self.caixa.get_mut(&id) { c.0 = 0; }
        } else {
            self.caixa.entry(id).or_default().0 += 1;
            if self.aberta == Some(id) { self.li(id); }
            let quem = self.gente.get(&id).map(|a| a.nome.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Amigo da Steam".into());
            let _ = self.avisa.send(Aviso { rede: "Steam", chave: chave(id), quem, texto, convite: false });
        }
        self.montar();
    }

    fn convite(&mut self, de: u64, app: u32, sala: u64, onde: &str) {
        // Só de quem é amigo mesmo: o convite abre um jogo neste PC.
        if self.relacoes.get(&de) != Some(&3) { return; }
        self.nome_do(app);
        let amigo = self.gente.get(&de).cloned().unwrap_or_default();
        let jogo = self.jogos.get(&app).cloned().unwrap_or_else(|| if amigo.app == app { amigo.jogo.clone() } else { String::new() });
        self.convites.retain(|(d, ..)| *d != de);
        if self.convites.len() >= 20 { self.convites.remove(0); }
        self.convites.push((de, app, Convite { de: amigo.nome.clone(), jogo: jogo.clone(), abre: endereco_do_convite(app, sala, de, onde), ..Default::default() }));
        let texto = if jogo.is_empty() { "Convidou você para jogar".into() } else { format!("Convidou você para {jogo}") };
        let _ = self.avisa.send(Aviso { rede: "Steam", chave: chave(de), quem: amigo.nome, texto, convite: true });
        self.montar();
    }

    /// As listas da tela, a partir do que se sabe.
    fn montar(&mut self) {
        let pessoa = |id: u64| -> Pessoa {
            let a = self.gente.get(&id).cloned().unwrap_or_default();
            let jogo = if a.jogo.is_empty() { self.jogos.get(&a.app).cloned().unwrap_or_default() } else { a.jogo.clone() };
            let (nao, ultima) = self.caixa.get(&id).cloned().unwrap_or_default();
            let foto = if a.foto.len() != 40 || a.foto.bytes().all(|b| b == b'0') { SEM_FOTO } else { &a.foto };
            Pessoa {
                xuid: chave(id),
                gamertag: if a.nome.is_empty() { "Amigo da Steam".into() } else { a.nome.clone() },
                online: !matches!(a.estado, 0 | 7),
                presenca: presenca(&a, &jogo),
                foto: format!("https://avatars.steamstatic.com/{foto}_medium.jpg"),
                favorito: false,
                nao_lida: nao > 0,
                ultima,
            }
        };
        let de = |r: u64| -> Vec<Pessoa> { self.relacoes.iter().filter(|(_, v)| **v == r).map(|(id, _)| pessoa(*id)).collect() };
        let (mut lista, mut pedidos) = (de(3), de(2));
        redes::ordenar(&mut lista);
        redes::ordenar(&mut pedidos);
        for p in &mut pedidos { p.presenca = "Quer ser seu amigo na Steam".into(); }
        for b in &mut self.r.busca {
            if let Some(p) = id_da(&b.xuid).filter(|i| self.gente.get(i).is_some_and(|a| !a.nome.is_empty())).map(&pessoa) { *b = Pessoa { ultima: String::new(), nao_lida: false, ..p }; }
        }
        let novas: Vec<String> = lista.iter().chain(&pedidos).chain(&self.r.busca).map(|p| p.foto.clone()).filter(|f| !f.is_empty() && self.fotos_pedidas.insert(f.clone())).collect();
        for (_, app, c) in self.convites.iter_mut().filter(|(.., c)| c.jogo.is_empty()) { c.jogo = self.jogos.get(app).cloned().unwrap_or_default(); }
        self.r.convites = self.convites.iter().map(|(.., c)| c.clone()).collect();
        self.r.r.lista = lista;
        self.r.pedidos = pedidos;
        if !novas.is_empty() { let _ = self.fotos.send(novas); }
        self.publicar();
    }
}

fn presenca(a: &Amigo, jogo: &str) -> String {
    let que = if !jogo.is_empty() { format!("Jogando {jogo}") } else if a.app != 0 { "Jogando".into() } else {
        match a.estado {
            1 | 5 | 6 => "Online".into(),
            2 => "Ocupado".into(),
            3 | 4 => "Ausente".into(),
            _ if a.visto > 0 => format!("Visto {}", redes::ha_quanto(a.visto)),
            _ => "Offline".into(),
        }
    };
    format!("Steam · {que}")
}

/// O texto sem as marcas da Steam: figurinha, foto e endereço viram palavras.
fn legivel(t: &str) -> String {
    let t = t.trim();
    for (marca, vira) in [("[sticker", "(figurinha)"), ("[img", "(imagem)"), ("[video", "(vídeo)"), ("[tradeoffer", "(proposta de troca)"),
        ("[lobbyinvite", "(convite para jogar)"), ("[gameinvite", "(convite para jogar)"), ("[remoteplay", "(convite do Remote Play)")] {
        if t.starts_with(marca) { return vira.into(); }
    }
    let mut s: String = t.chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    for (a, b) in [("[emoticon]", ":"), ("[/emoticon]", ":"), ("[url]", ""), ("[/url]", ""), ("[noparse]", ""), ("[/noparse]", ""), ("[code]", ""), ("[/code]", ""), ("[quote]", ""), ("[/quote]", ""), ("\\[", "[")] {
        if s.contains(a) { s = s.replace(a, b); }
    }
    s
}

/// `[lobbyinvite appid=570 lobbyid=109...]` e `[gameinvite appid=... connect=...]`: (jogo, sala, como entrar).
fn convite_no_texto(t: &str) -> Option<(u32, u64, String)> {
    let (nome, atributos) = t.trim().strip_prefix('[')?.split(']').next()?.split_once(' ')?;
    if !matches!(nome, "lobbyinvite" | "gameinvite") { return None; }
    let le = |c: &str| -> Option<String> {
        let inicio = atributos.match_indices(c).map(|(i, _)| i).find(|&i| (i == 0 || atributos.as_bytes()[i - 1] == b' ') && atributos[i + c.len()..].starts_with('='))?;
        let v = &atributos[inicio + c.len() + 1..];
        Some(match v.strip_prefix('"') { Some(v) => v.split('"').next()?, None => v.split(' ').next()? }.to_string())
    };
    Some((le("appid")?.parse().ok()?, le("lobbyid").and_then(|l| l.parse().ok()).unwrap_or(0), le("connect").unwrap_or_default()))
}

/// O endereço que o programa da Steam entende. O que veio do convite vai sempre escapado, e é a
/// própria Steam que pergunta antes de abrir um jogo com parâmetros de outra pessoa.
fn endereco_do_convite(app: u32, sala: u64, de: u64, onde: &str) -> String {
    if app == 0 { return String::new(); }
    if sala != 0 { return format!("steam://joinlobby/{app}/{sala}/{de}"); }
    if onde.is_empty() || onde.len() > 1024 { return format!("steam://rungameid/{app}"); }
    format!("steam://run/{app}//{}", redes::escapar(onde))
}

/// "123456789", "7656119...", ou ".../profiles/7656119...".
pub fn codigo_de_amigo(texto: &str) -> Option<u64> {
    let n: u64 = texto.trim().trim_end_matches('/').rsplit('/').next()?.parse().ok()?;
    let id = if n <= u32::MAX as u64 { BASE_ID + n } else { n };
    (n > 9999 && pessoa_mesmo(id)).then_some(id)
}

fn partir(b: &[u8]) -> Option<(u32, &[u8], &[u8])> {
    let tipo = u32::from_le_bytes(b.get(..4)?.try_into().ok()?);
    // Sem a marca, é do formato antigo: nada do que se usa aqui vem nele.
    if tipo & 0x8000_0000 == 0 { return None; }
    let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
    let resto = &b[8..];
    (n <= resto.len()).then(|| (tipo & 0x7fff_ffff, &resto[..n], &resto[n..]))
}

/* ------------------------------------------------------------------------ */
/* As tarefas da rede                                                        */
/* ------------------------------------------------------------------------ */

async fn servidor(http: &reqwest::Client) -> Option<String> {
    let v: serde_json::Value = http.get(format!("{API}/ISteamDirectory/GetCMListForConnect/v1/?cellid=0&format=json")).send().await.ok()?.json().await.ok()?;
    let bons: Vec<&str> = v["response"]["serverlist"].as_array()?.iter()
        .filter(|s| s["type"] == "websockets" && s["realm"] == "steamglobal").filter_map(|s| s["endpoint"].as_str())
        // A ligação leva a chave da conta: só para os servidores da própria Steam.
        .filter(|e| e.split(':').next().is_some_and(|h| h.ends_with(".steamserver.net"))).take(8).collect();
    bons.get(rand::random::<usize>() % bons.len().max(1)).map(|s| s.to_string())
}

async fn ligacao(http: reqwest::Client, vez: u64, ev: mpsc::UnboundedSender<Ev>) {
    let caiu = || { let _ = ev.send(Ev::Caiu(vez)); };
    let Some(onde) = servidor(&http).await else { return caiu() };
    let limites = WebSocketConfig { max_message_size: Some(MAIOR), max_frame_size: Some(MAIOR), ..Default::default() };
    let pedido = tokio_tungstenite::connect_async_with_config(format!("wss://{onde}/cmsocket/"), Some(limites), false);
    let Ok(Ok((ws, _))) = tokio::time::timeout(Duration::from_secs(20), pedido).await else { return caiu() };
    let (mut tx, mut rx) = ws.split();
    let (saida, mut mandar) = mpsc::unbounded_channel::<Vec<u8>>();
    let _ = ev.send(Ev::Ligou(vez, saida));
    loop {
        tokio::select! {
            m = rx.next() => match m {
                Some(Ok(Message::Binary(b))) => if let Some((t, cab, corpo)) = partir(&b) { let _ = ev.send(Ev::Veio(vez, t, cab.to_vec(), corpo.to_vec())); },
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return caiu(),
                Some(Ok(_)) => {}
            },
            m = mandar.recv() => match m {
                Some(b) => if tx.send(Message::Binary(b)).await.is_err() { return caiu(); },
                None => { let _ = tx.close().await; return; }
            }
        }
    }
}

async fn servico_web(http: &reqwest::Client, metodo: &str, corpo: Escreve) -> Option<(u64, Vec<u8>)> {
    let dado = base64::engine::general_purpose::STANDARD.encode(corpo.0);
    let r = http.post(format!("{API}/IAuthenticationService/{metodo}/v1")).form(&[("input_protobuf_encoded", dado)]).send().await.ok()?;
    let ok = r.headers().get("x-eresult").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(2);
    Some((ok, r.bytes().await.ok()?.to_vec()))
}

/// O QR e a espera pelo celular. O código troca sozinho de tempos em tempos.
async fn pelo_qr(http: reqwest::Client, vez: u64, ev: mpsc::UnboundedSender<Ev>) {
    let fim = |m: &str| { let _ = ev.send(Ev::QrFim(vez, m.into())); };
    let aparelho = Escreve::new().bytes(1, "Tungsten").num(2, 1).num(3, 20);
    let Some((1, b)) = servico_web(&http, "BeginAuthSessionViaQR", Escreve::new().bytes(1, "Tungsten").num(2, 1).msg(3, aparelho).bytes(4, "Unknown")).await
        else { return fim("a Steam não gerou o código: tente de novo em instantes") };
    let url = |v: Option<Valor>| v.map(|v| v.texto()).filter(|u| u.starts_with("https://s.team/"));
    let (Some(mut cliente), Some(numero), Some(u)) = (campo(&b, 1).map(|v| v.num()), campo(&b, 3).map(|v| v.bytes().to_vec()), url(campo(&b, 2)))
        else { return fim("a Steam respondeu algo ilegível") };
    let _ = ev.send(Ev::Qr(vez, u));
    let passo = Duration::from_secs_f32(campo(&b, 4).map_or(5.0, |v| f32::from_bits(v.num() as u32)).clamp(2.0, 15.0));
    let (inicio, mut falhas) = (tokio::time::Instant::now(), 0);
    while inicio.elapsed() < Duration::from_secs(600) {
        tokio::time::sleep(passo).await;
        let b = match servico_web(&http, "PollAuthSessionStatus", Escreve::new().num(1, cliente).bytes(2, &numero)).await {
            Some((1, b)) => { falhas = 0; b }
            Some((9 | 27, _)) => break,
            Some((15, _)) => return fim("a entrada foi recusada no celular"),
            _ if falhas >= 5 => return fim("sem conexão com a Steam"),
            _ => { falhas += 1; continue; }
        };
        if let Some(c) = campo(&b, 1) { cliente = c.num(); }
        if let Some(chave) = campo(&b, 3).map(|v| v.texto()).filter(|c| !c.is_empty()) {
            let _ = ev.send(Ev::Aprovou(vez, chave, campo(&b, 6).map(|v| limpo(&v.texto())).unwrap_or_default()));
            return;
        }
        if let Some(u) = url(campo(&b, 2)) { let _ = ev.send(Ev::Qr(vez, u)); }
        if campo(&b, 5).is_some_and(|v| v.sim()) { let _ = ev.send(Ev::Leu(vez)); }
    }
    fim("o código venceu: peça outro");
}

async fn nome_do_jogo(http: reqwest::Client, app: u32, ev: mpsc::UnboundedSender<Ev>) {
    let nome = async {
        let v: serde_json::Value = http.get(format!("https://store.steampowered.com/api/appdetails?appids={app}&filters=basic&l=brazilian")).send().await.ok()?.json().await.ok()?;
        v[app.to_string()]["data"]["name"].as_str().map(limpo)
    }.await;
    let _ = ev.send(Ev::Jogo(app, nome.unwrap_or_default()));
}

#[cfg(test)]
mod tests {
    use super::*;

    const EU: u64 = BASE_ID + 100_001;
    const ANA: u64 = BASE_ID + 200_002;

    fn mundo() -> (Mundo, std_mpsc::Receiver<Aviso>, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (avisa, avisos) = std_mpsc::channel();
        let (ev, _) = mpsc::unbounded_channel();
        let mut m = Mundo::novo(Arc::default(), avisa, ev);
        m.conta = Some(Conta { id: EU, chave: "x".into(), nome: "Eu".into() });
        let (saida, sai) = mpsc::unbounded_channel();
        m.saida = Some(saida);
        m.receber(msg::ENTROU, &Escreve::new().num(2, 77).0, &Escreve::new().num(1, 1).num(3, 9).0);
        m.receber(msg::AMIGOS, &[], &Escreve::new().num(1, 0)
            .msg(2, Escreve::new().f64(1, ANA).num(2, 3)).msg(2, Escreve::new().f64(1, ANA + 1).num(2, 2))
            .msg(2, Escreve::new().f64(1, 0x0170_0000_0000_0005).num(2, 3)).0);
        m.receber(msg::ESTADOS, &[], &Escreve::new().msg(2, Escreve::new().f64(1, ANA).num(2, 1).num(3, 570).bytes(15, "Ana\u{202e}").bytes(55, "Dota 2").f64(73, 99)).0);
        (m, avisos, sai)
    }
    /// As mensagens mandadas: (número, cabeçalho, corpo).
    fn mandadas(sai: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<(u32, Vec<u8>, Vec<u8>)> {
        std::iter::from_fn(|| sai.try_recv().ok()).filter_map(|b| partir(&b).map(|(t, a, c)| (t, a.to_vec(), c.to_vec()))).collect()
    }

    #[test]
    fn a_lista_tem_so_gente() {
        let (m, ..) = mundo();
        assert_eq!(m.r.r.estado, Estado::Pronto);
        assert_eq!(m.r.r.lista.len(), 1, "o grupo não é amigo");
        let p = &m.r.r.lista[0];
        assert_eq!((p.gamertag.as_str(), p.presenca.as_str(), p.online), ("Ana", "Steam · Jogando Dota 2", true));
        assert_eq!(m.r.pedidos.len(), 1);
    }

    #[test]
    fn saiu_do_jogo_sai_da_lista() {
        let (mut m, ..) = mundo();
        m.receber(msg::ESTADOS, &[], &Escreve::new().msg(2, Escreve::new().f64(1, ANA).num(2, 3)).0);
        assert_eq!(m.r.r.lista[0].presenca, "Steam · Ausente");
        assert_eq!(m.gente[&ANA].sala, 0);
    }

    #[test]
    fn a_mensagem_que_chega_avisa_e_marca() {
        let (mut m, avisos, mut sai) = mundo();
        let cab = Escreve::new().bytes(12, "FriendMessagesClient.IncomingMessage#1").0;
        let corpo = Escreve::new().f64(1, ANA).num(2, 1).bytes(4, "[emoticon]oi[/emoticon] bora?").f32(5, 1_700_000_000).0;
        m.receber(msg::DO_SERVIDOR, &cab, &corpo);
        let a = avisos.try_recv().unwrap();
        assert_eq!((a.quem.as_str(), a.texto.as_str(), a.convite, a.chave), ("Ana", ":oi: bora?", false, chave(ANA)));
        assert!(m.r.r.lista[0].nao_lida);
        // Espiar não marca como lida; abrir, sim, e avisa a Steam.
        mandadas(&mut sai);
        m.pedido(Pedido::Espiar(chave(ANA)));
        assert!(m.r.r.lista[0].nao_lida);
        m.pedido(Pedido::Conversa(chave(ANA)));
        assert!(!m.r.r.lista[0].nao_lida);
        assert!(mandadas(&mut sai).iter().any(|(_, c, _)| campo(c, 12).unwrap().bytes() == b"FriendMessages.AckMessage#1"));
        // Digitando não é mensagem, e a minha de outro aparelho não avisa.
        m.receber(msg::DO_SERVIDOR, &cab, &Escreve::new().f64(1, ANA).num(2, 2).0);
        m.receber(msg::DO_SERVIDOR, &cab, &Escreve::new().f64(1, ANA).num(2, 1).bytes(4, "eu").num(7, 1).0);
        assert!(avisos.try_recv().is_err());
    }

    #[test]
    fn a_conversa_vem_em_ordem_e_o_envio_entra_nela() {
        let (mut m, _a, mut sai) = mundo();
        mandadas(&mut sai);
        m.pedido(Pedido::Conversa(chave(ANA)));
        let responder = |m: &mut Mundo, sai: &mut mpsc::UnboundedReceiver<Vec<u8>>, metodo: &str, corpo: Escreve| {
            let (_, cab, _) = mandadas(sai).into_iter().find(|(_, c, _)| campo(c, 12).is_some_and(|v| v.bytes() == metodo.as_bytes())).expect(metodo);
            let n = campo(&cab, 10).unwrap().num();
            m.receber(msg::RESPOSTA, &Escreve::new().f64(11, n).num(13, 1).0, &corpo.0);
        };
        let uma = |de: u64, quando: u64, t: &str| Escreve::new().num(1, de as u32 as u64).num(2, quando).bytes(3, t);
        responder(&mut m, &mut sai, "FriendMessages.GetRecentMessages#1", Escreve::new().msg(1, uma(ANA, 20, "segunda")).msg(1, uma(EU, 10, "primeira")));
        let v: Vec<_> = m.r.r.mensagens.iter().map(|m| (m.texto.as_str(), m.minha)).collect();
        assert_eq!(v, [("primeira", true), ("segunda", false)]);
        m.pedido(Pedido::Enviar { chave: chave(ANA), texto: " terceira ".into() });
        assert!(m.r.r.enviando);
        responder(&mut m, &mut sai, "FriendMessages.SendMessage#1", Escreve::new().num(2, 30));
        assert!(!m.r.r.enviando);
        assert_eq!(m.r.r.mensagens.last().map(|m| m.texto.as_str()), Some("terceira"));
    }

    #[test]
    fn convidar_precisa_de_uma_sala() {
        let (mut m, _a, mut sai) = mundo();
        mandadas(&mut sai);
        m.pedido(Pedido::Convidar(chave(ANA)));
        assert!(mandadas(&mut sai).is_empty() && m.r.r.aviso.contains("abra um jogo"));
        m.receber(msg::ESTADOS, &[], &Escreve::new().msg(2, Escreve::new().f64(1, EU).num(2, 1).num(3, 570).f64(73, 1234)).0);
        m.pedido(Pedido::Convidar(chave(ANA)));
        let v = mandadas(&mut sai);
        assert_eq!(v[0].0, msg::CONVIDAR_SALA);
        assert_eq!((campo(&v[0].2, 2).unwrap().num(), campo(&v[0].2, 3).unwrap().num()), (1234, ANA));
    }

    #[test]
    fn o_convite_so_vale_de_amigo_e_vai_escapado() {
        let (mut m, avisos, _s) = mundo();
        let cab = Escreve::new().bytes(12, "FriendMessagesClient.IncomingMessage#1").0;
        let de = |id: u64, t: &str| Escreve::new().f64(1, id).num(2, 1).bytes(4, t).0;
        m.receber(msg::DO_SERVIDOR, &cab, &de(ANA + 1, "[lobbyinvite appid=570 lobbyid=109]"));
        assert!(m.r.convites.is_empty() && avisos.try_recv().is_err(), "quem só pediu amizade não abre jogo aqui");
        m.receber(msg::DO_SERVIDOR, &cab, &de(ANA, "[lobbyinvite appid=\"570\" lobbyid=\"109\"][/lobbyinvite]"));
        assert_eq!(m.r.convites[0].abre, format!("steam://joinlobby/570/109/{ANA}"));
        assert!(avisos.try_recv().unwrap().convite);
        assert_eq!(endereco_do_convite(570, 0, ANA, "+connect 1.2.3.4 \"&x"), "steam://run/570//+connect%201.2.3.4%20%22%26x");
        assert_eq!(endereco_do_convite(0, 0, ANA, "x"), "");
    }

    #[test]
    fn os_pacotes_juntos_e_os_tortos() {
        let (mut m, avisos, _s) = mundo();
        let uma = |tipo: u32, cab: &[u8], corpo: &[u8]| {
            let mut b = (tipo | 0x8000_0000).to_le_bytes().to_vec();
            b.extend((cab.len() as u32).to_le_bytes());
            b.extend(cab);
            b.extend(corpo);
            let mut v = (b.len() as u32).to_le_bytes().to_vec();
            v.extend(b);
            v
        };
        let cab = Escreve::new().bytes(12, "FriendMessagesClient.IncomingMessage#1").0;
        let duas: Vec<u8> = ["a", "b"].iter().flat_map(|t| uma(msg::DO_SERVIDOR, &cab, &Escreve::new().f64(1, ANA).num(2, 1).bytes(4, t).0)).collect();
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut z, &duas).unwrap();
        m.receber(msg::MULTI, &[], &Escreve::new().num(1, duas.len() as u64).bytes(2, z.finish().unwrap()).0);
        assert_eq!(avisos.try_iter().count(), 2);
        for torto in [&[1u8, 2, 3][..], &[0xff, 0xff, 0xff, 0xff, 1], &[4, 0, 0, 0, 1, 0, 0, 0x80]] { m.receber(msg::MULTI, &[], &Escreve::new().bytes(2, torto).0); }
        m.receber(msg::MULTI, &[], &Escreve::new().num(1, 9).bytes(2, b"nao e gzip").0);
        assert!(partir(&[1, 0, 0, 0x80, 9, 0, 0, 0, 1]).is_none());
    }

    #[test]
    fn respeita_quem_esta_invisivel() {
        assert_eq!(estado_no_arquivo(r#""FriendStoreLocalPrefs_1" "{\"ePersonaState\":7,\"x\":1}""#), 7);
        assert_eq!(estado_no_arquivo(r#""{\"ePersonaState\":1}""#), 1);
        assert_eq!(estado_no_arquivo(r#""{\"ePersonaState\":0}""#), 7);
        assert_eq!(estado_no_arquivo("nada"), 7);
    }

    #[test]
    fn a_chave_diz_de_quem_e() {
        let miolo = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!(r#"{{"sub":"{EU}","exp":5}}"#));
        assert_eq!(dono_da_chave(&format!("a.{miolo}.b")), Some((EU, 5)));
        assert_eq!(dono_da_chave("lixo"), None);
        assert_eq!(codigo_de_amigo("https://steamcommunity.com/profiles/76561197960465730/"), Some(BASE_ID + 200_002));
        assert_eq!(codigo_de_amigo("200002"), Some(ANA));
        assert_eq!((codigo_de_amigo("joao"), codigo_de_amigo("12")), (None, None));
    }

    /// Pela rede, sem conta nenhuma: a Steam gera o QR e o servidor de amigos atende e recusa a chave falsa.
    #[test]
    #[ignore]
    fn a_steam_gera_o_codigo_e_atende() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let http = reqwest::Client::new();
            let (ev, mut eventos) = mpsc::unbounded_channel();
            let t = tokio::spawn(pelo_qr(http.clone(), 1, ev.clone()));
            let Some(Ev::Qr(1, url)) = eventos.recv().await else { panic!("sem QR") };
            assert!(redes::qr(&url).is_some());
            t.abort();
            tokio::spawn(ligacao(http, 2, ev));
            let (avisa, _a) = std_mpsc::channel();
            let (ev2, _e) = mpsc::unbounded_channel();
            let mut m = Mundo::novo(Arc::default(), avisa, ev2);
            m.conta = Some(Conta { id: EU, chave: "falsa".into(), nome: String::new() });
            m.vez = 2;
            while m.conta.is_some() && m.de_novo.is_none() {
                let e = tokio::time::timeout(Duration::from_secs(30), eventos.recv()).await.expect("sem resposta").unwrap();
                m.evento(e);
            }
            eprintln!("aviso: {}", m.r.r.aviso);
        });
    }
}
