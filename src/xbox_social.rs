//! Amigos, conversas e pedidos de amizade da conta Xbox, pelo `xodus-cli`
//! (o backend do Xodus Nexus) — a mesma conta de PC Windows que a loja usa.
//!
//! TUDO NUMA LINHA PRÓPRIA: cada leitura é um processo e uma ida à Microsoft, e o
//! laço do quadro só lê o retrato. Enquanto a tela de amigos está aberta, a lista
//! e a caixa de entrada voltam a cada meio minuto e a conversa aberta a cada
//! poucos segundos; fechada, só a caixa e os convites, uma vez por minuto, para
//! avisar de mensagem nova.
//!
//! O TEXTO DA MENSAGEM NUNCA VAI NA LINHA DE COMANDO: o `xodus-cli` o lê da entrada
//! padrão, como o Nexus faz, para não aparecer na lista de processos.
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use crate::redes::Aviso;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// O Xbox recusa mensagens maiores que isto.
pub const LIMITE_MENSAGEM: usize = 256;
const LISTA_A_CADA: Duration = Duration::from_secs(30);
const CONVERSA_A_CADA: Duration = Duration::from_secs(4);
/// Com a tela fechada, só a caixa de entrada e os convites, para avisar de mensagem nova.
const CAIXA_A_CADA: Duration = Duration::from_secs(60);

/// Uma pessoa: amigo, pedido de amizade ou resultado de busca.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pessoa {
    pub xuid: String,
    pub gamertag: String,
    pub online: bool,
    /// "Online", "Offline" ou o que a pessoa está jogando.
    pub presenca: String,
    pub foto: String,
    pub favorito: bool,
    /// Há mensagem dela que ainda não foi aberta aqui.
    pub nao_lida: bool,
    /// O começo da última mensagem trocada, para a lista.
    pub ultima: String,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Mensagem {
    pub texto: String,
    pub minha: bool,
    /// "14:32", na hora deste PC.
    pub hora: String,
    /// Quem escreveu, nos grupos e canais do Discord. Vazio numa conversa a dois.
    pub autor: String,
    /// A chave de uma imagem no cache de ícones (a figurinha ou a foto do WhatsApp), ou vazio.
    pub imagem: String,
    /// A imagem é uma foto mandada (vai num balão, com a legenda), não figurinha.
    pub foto: bool,
    /// A legenda da foto, sem o "[Foto]".
    pub legenda: String,
    /// A chave da foto de perfil de quem escreveu (grupos), ou vazio.
    pub foto_autor: String,
    /// Vídeo mandado: `imagem` é a miniatura e `arquivo` o vídeo.
    pub video: bool,
    /// Onde o original (foto ou vídeo) fica no disco depois de baixado; vazio
    /// para o que não abre.
    pub arquivo: String,
    /// O id da mensagem no serviço (para responder citando).
    pub id: String,
    /// Nas minhas, no WhatsApp: 1 enviada, 2 entregue, 3 lida (0: não mostra).
    pub estado: u8,
    /// A mensagem que esta responde: quem escreveu e o começo do texto.
    pub cita_autor: String,
    pub cita_texto: String,
}

/// O que o Xbox diz de uma pessoa além do nome e da presença: o cartão do perfil dela.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ficha {
    pub xuid: String,
    pub gamerscore: u64,
    /// A reputação, de 0 a 5.
    pub estrelas: usize,
    /// "Gold", "Silver".
    pub conta: String,
    pub local: String,
    pub bio: String,
    /// Há quantos anos a conta assina.
    pub anos: u32,
    /// O último jogo aberto, a arte dele e as das últimas conquistas nele.
    pub jogo: String,
    pub jogo_arte: String,
    pub conquistas: Vec<String>,
}

impl Ficha {
    /// A conta paga (Gold; hoje, qualquer Game Pass com o jogo em rede): o cartão dela é laranja.
    pub fn gold(&self) -> bool { self.conta.eq_ignore_ascii_case("gold") }
}

/// Um convite para jogo ou para party que chegou.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Convite {
    pub de: String,
    pub party: bool,
    pub jogo: String,
    /// O `handle` (mpsd) do convite de party: é o que se aceita.
    pub handle: String,
    /// O endereço que abre o jogo na sala de quem convidou (Steam, Ubisoft), ou vazio.
    pub abre: String,
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    pub amigos: Vec<Pessoa>,
    pub pedidos: Vec<Pessoa>,
    pub convites: Vec<Convite>,
    pub busca: Vec<Pessoa>,
    pub buscando: bool,
    /// O xuid da conversa aberta e as mensagens dela, da mais velha para a mais nova.
    pub conversa_com: String,
    pub mensagens: Vec<Mensagem>,
    pub conversa_carregando: bool,
    pub enviando: bool,
    pub carregando: bool,
    pub aviso: String,
    /// Sobe quando um lote de fotos termina de baixar: a tela pede as fatias de novo.
    pub fotos: u64,
}

pub enum Comando {
    /// A tela abriu: lê tudo agora e passa a atualizar.
    Abrir,
    /// A tela fechou: para de atualizar.
    Fechar,
    /// Abre a conversa com a pessoa; vazio fecha a que estava aberta.
    Conversa(String),
    Enviar { xuid: String, texto: String },
    Buscar(String),
    /// Manda pedido de amizade.
    Pedir(String),
    Aceitar(String),
    Recusar(String),
}

pub struct Servico {
    comandos: mpsc::Sender<Comando>,
    retrato: Arc<Mutex<(u64, Retrato)>>,
    avisos: mpsc::Receiver<Aviso>,
}

impl Servico {
    pub fn start() -> Self {
        let (comandos, entrada) = mpsc::channel::<Comando>();
        let retrato: Arc<Mutex<(u64, Retrato)>> = Arc::default();
        let compartilhado = retrato.clone();
        let (avisa, avisos) = mpsc::channel();
        // Uma captura de tela nunca lê os amigos e as mensagens de verdade (ver `discord.rs`).
        if crate::discord::em_captura() { return Self { comandos, retrato, avisos }; }
        let _ = std::thread::Builder::new().name("vitrine-amigos".into()).spawn(move || laco(entrada, compartilhado, avisa));
        Self { comandos, retrato, avisos }
    }

    /// Só nos testes: ninguém do outro lado, os pedidos ficam em quem recebe.
    #[cfg(test)]
    pub fn mudo() -> (Self, mpsc::Receiver<Comando>) {
        let (comandos, fim) = mpsc::channel();
        (Self { comandos, retrato: Arc::default(), avisos: mpsc::channel().1 }, fim)
    }

    pub fn send(&self, comando: Comando) {
        let _ = self.comandos.send(comando);
    }

    /// A próxima mensagem ou convite que chegou.
    pub fn aviso(&self) -> Option<Aviso> {
        self.avisos.try_recv().ok()
    }

    /// O retrato, se mudou desde `visto`.
    pub fn poll(&self, visto: &mut u64) -> Option<Retrato> {
        let r = self.retrato.lock().unwrap_or_else(|e| e.into_inner());
        if r.0 == *visto {
            return None;
        }
        *visto = r.0;
        Some(r.1.clone())
    }
}

/// Um `xodus-cli native-social listen` aberto. A sessão do Xbox fica viva dentro
/// dele: o primeiro pedido custa ~2,4 s (entrar), os seguintes ~0,7 s. Um processo
/// novo por pedido pagava os 2,4 s toda vez, e era isso que fazia a conversa demorar.
struct Canal {
    cli: PathBuf,
    vivo: Option<(std::process::Child, std::process::ChildStdin, std::io::BufReader<std::process::ChildStdout>)>,
    id: u64,
    usado: Instant,
}

impl Canal {
    fn new(cli: &Path) -> Self {
        Self { cli: cli.to_path_buf(), vivo: None, id: 0, usado: Instant::now() }
    }

    fn abrir(&mut self) -> Result<(), String> {
        let mut filho = std::process::Command::new(&self.cli)
            .args(["native-social", "listen"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn().map_err(|e| e.to_string())?;
        let stdin = filho.stdin.take().ok_or("sem entrada")?;
        let saida = std::io::BufReader::new(filho.stdout.take().ok_or("sem saída")?);
        self.vivo = Some((filho, stdin, saida));
        Ok(())
    }

    /// Um pedido e a resposta dele. O erro é o código curto do Nexus.
    fn pedir(&mut self, args: &[&str], entrada: Option<&str>) -> Result<serde_json::Value, String> {
        use std::io::BufRead;
        self.usado = Instant::now();
        for _ in 0..2 {
            if self.vivo.is_none() {
                self.abrir()?;
            }
            self.id += 1;
            let linha = serde_json::json!({ "id": self.id, "args": args, "input": entrada }).to_string();
            let Some((_, stdin, saida)) = self.vivo.as_mut() else { continue };
            let mut resposta = String::new();
            let foi = writeln!(stdin, "{linha}").and_then(|_| stdin.flush()).is_ok()
                && saida.read_line(&mut resposta).is_ok_and(|n| n > 0);
            if !foi {
                // O processo caiu (conta trocada, rede): um novo, uma vez.
                self.fechar();
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&resposta).map_err(|_| "resposta-invalida".to_string())?;
            return if v["ok"] == true {
                Ok(v["result"].clone())
            } else {
                Err(v["stage"].as_str().unwrap_or("o Xbox recusou").to_string())
            };
        }
        Err("o Xbox não respondeu".into())
    }

    fn fechar(&mut self) {
        if let Some((mut filho, stdin, _)) = self.vivo.take() {
            drop(stdin);
            let _ = filho.kill();
            let _ = filho.wait();
        }
    }

    /// Fechada a tela há muito tempo, o processo não precisa ficar aberto.
    fn dormir_se_parado(&mut self) {
        if self.vivo.is_some() && self.usado.elapsed() > PARADO_FECHA {
            self.fechar();
        }
    }
}

impl Drop for Canal {
    fn drop(&mut self) {
        self.fechar();
    }
}

/// O que as duas linhas do serviço dividem.
struct Comum {
    retrato: Arc<Mutex<(u64, Retrato)>>,
    /// O nome da conta que o `xodus-cli` exige nas ações (vem de qualquer leitura).
    conta: Mutex<String>,
    /// xuid → id da última mensagem já vista aqui. O Xbox não marca como lida por nós.
    vistas: Mutex<HashMap<String, String>>,
    /// xuid → (não lida no servidor, id da última, começo do texto).
    caixa: Mutex<HashMap<String, (bool, String, String)>>,
    aberto: std::sync::atomic::AtomicBool,
    fotos_baixadas: Mutex<HashSet<String>>,
    fotos: Mutex<mpsc::Sender<Vec<String>>>,
    novidades: Mutex<Novidades>,
    avisa: Mutex<mpsc::Sender<Aviso>>,
}

/// O que já se sabia, para só avisar do que chegou depois. `None`: ainda não se leu nada, e o que
/// estava lá quando o Tungsten abriu não é novidade.
#[derive(Default)]
struct Novidades {
    /// xuid → id da última mensagem.
    mensagens: Option<HashMap<String, String>>,
    convites: Option<HashSet<String>>,
}

impl Novidades {
    /// As conversas com mensagem nova de outra pessoa: (xuid, texto).
    fn da_caixa(&mut self, caixa: &HashMap<String, (bool, String, String)>) -> Vec<(String, String)> {
        let agora = caixa.iter().map(|(x, (_, id, _))| (x.clone(), id.clone())).collect();
        let Some(antes) = self.mensagens.replace(agora) else { return Vec::new() };
        // Uma conversa que sumiu da caixa e voltou não é mensagem nova: o que se sabia dela fica.
        let mut v: Vec<(String, String)> = caixa.iter().filter(|(x, (nova, id, _))| *nova && antes.get(*x) != Some(id)).map(|(x, (_, _, t))| (x.clone(), t.clone())).collect();
        if let Some(m) = &mut self.mensagens { for (x, id) in antes { m.entry(x).or_insert(id); } }
        v.sort();
        v
    }

    fn dos_convites(&mut self, convites: &[Convite]) -> Vec<Convite> {
        let nome = |c: &Convite| format!("{}\n{}\n{}", c.de, c.jogo, c.handle);
        let antes = self.convites.replace(convites.iter().map(nome).collect());
        let Some(antes) = antes else { return Vec::new() };
        convites.iter().filter(|c| !antes.contains(&nome(c))).cloned().collect()
    }
}

impl Comum {
    fn publicar(&self, muda: impl FnOnce(&mut Retrato)) {
        let mut r = self.retrato.lock().unwrap_or_else(|e| e.into_inner());
        muda(&mut r.1);
        r.0 += 1;
        drop(r);
        crate::wake::notify();
    }

    fn conta(&self) -> String {
        self.conta.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn lembrar_conta(&self, v: &serde_json::Value) {
        if let Some(c) = v["account"].as_str().filter(|c| !c.is_empty()) {
            *self.conta.lock().unwrap_or_else(|e| e.into_inner()) = c.to_string();
        }
    }

    /// A caixa de entrada que chegou: o que está por ler, e o aviso do que é novo.
    fn guardar_caixa(&self, v: &serde_json::Value) {
        let mut mapa = HashMap::new();
        for c in v["items"].as_array().into_iter().flatten() {
            if c["type"] != "OneToOne" {
                continue;
            }
            let Some(xuid) = c["participants"].as_array().and_then(|p| p.first()).and_then(|x| x.as_str()) else { continue };
            let ultima = &c["lastMessage"];
            let texto: String = ultima["text"].as_str().unwrap_or("").chars().take(80).collect();
            let minha = ultima["mine"].as_bool().unwrap_or(false);
            let unread = c["unread"].as_bool().unwrap_or(false) && !minha;
            mapa.insert(xuid.to_string(), (unread, ultima["id"].as_str().unwrap_or("").to_string(), if minha { format!("Você: {texto}") } else { texto }));
        }
        let novas = self.novidades.lock().unwrap_or_else(|e| e.into_inner()).da_caixa(&mapa);
        *self.caixa.lock().unwrap_or_else(|e| e.into_inner()) = mapa;
        for (xuid, texto) in novas {
            let quem = self.retrato.lock().unwrap_or_else(|e| e.into_inner()).1.amigos.iter().find(|p| p.xuid == xuid).map_or_else(|| "Jogador Xbox".to_string(), |p| p.gamertag.clone());
            self.avisar(Aviso { rede: "Xbox", chave: xuid, quem, texto: if texto.trim().is_empty() { "Mandou uma mensagem".into() } else { texto }, convite: false });
        }
    }

    fn avisar_convites(&self, convites: &[Convite]) {
        let novos = self.novidades.lock().unwrap_or_else(|e| e.into_inner()).dos_convites(convites);
        for c in novos {
            let texto = if c.party { "Convidou você para a party".to_string() } else if c.jogo.is_empty() { "Convidou você para jogar".into() } else { format!("Convidou você para {}", c.jogo) };
            self.avisar(Aviso { rede: "Xbox", chave: String::new(), quem: c.de, texto, convite: true });
        }
    }

    fn avisar(&self, a: Aviso) {
        let _ = self.avisa.lock().unwrap_or_else(|e| e.into_inner()).send(a);
        crate::wake::notify();
    }

    fn aberto(&self) -> bool {
        self.aberto.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// As fotos vão para o mesmo cache dos ícones de conquista, numa linha à parte.
    fn baixar_fotos<'a>(&self, pessoas: impl Iterator<Item = &'a Pessoa>) {
        let mut ja = self.fotos_baixadas.lock().unwrap_or_else(|e| e.into_inner());
        let novas: Vec<String> = pessoas.map(|p| p.foto.clone()).filter(|f| !f.is_empty() && ja.insert(f.clone())).collect();
        drop(ja);
        if !novas.is_empty() {
            let _ = self.fotos.lock().unwrap_or_else(|e| e.into_inner()).send(novas);
        }
    }
}

/* O QUE FICA GUARDADO NESTE PC, cifrado como as conversas do WhatsApp: a lista de
 * amigos, o que já foi visto e as conversas lidas. Abrir a tela mostra tudo na hora;
 * o Xbox atualiza por trás. */
fn arquivo_amigos() -> std::path::PathBuf {
    crate::emulators::directory().join("xbox-amigos.dpapi")
}
fn arquivo_conversas() -> std::path::PathBuf {
    crate::emulators::directory().join("xbox-conversas.dpapi")
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Amigos {
    amigos: Vec<Pessoa>,
    vistas: HashMap<String, String>,
}

fn ler<T: serde::de::DeserializeOwned + Default>(caminho: &std::path::Path) -> T {
    crate::secrets::load_large(caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn gravar<T: serde::Serialize>(caminho: &std::path::Path, valor: &T) {
    if let Ok(json) = serde_json::to_vec(valor) {
        let _ = crate::secrets::save_large(caminho, &json);
    }
}

/// A lista e o que já foi visto, depois de cada volta da lista.
fn guardar_amigos(comum: &Comum) {
    let amigos = comum.retrato.lock().unwrap_or_else(|e| e.into_inner()).1.amigos.clone();
    if amigos.is_empty() {
        return;
    }
    let vistas = comum.vistas.lock().unwrap_or_else(|e| e.into_inner()).clone();
    gravar(&arquivo_amigos(), &Amigos { amigos, vistas });
}

/// O que a linha das conversas recebe.
enum PedidoConversa {
    /// Esquentar a sessão enquanto a lista carrega.
    Aquecer,
    Abrir(String),
    Enviar { xuid: String, texto: String },
    /// Conversas para deixar prontas no cache, sem mostrar.
    PreCarregar(Vec<String>),
}

const PARADO_FECHA: Duration = Duration::from_secs(600);

fn laco(entrada: mpsc::Receiver<Comando>, retrato: Arc<Mutex<(u64, Retrato)>>, avisa: mpsc::Sender<Aviso>) {
    let Some(cli) = crate::xbox_loja::ferramenta() else {
        let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
        r.1.aviso = "falta o media\\xodus-cli.exe; reinstale o Tungsten".into();
        r.0 += 1;
        return;
    };
    let comum = Arc::new(Comum {
        fotos: Mutex::new(linha_das_fotos(retrato.clone())),
        retrato,
        conta: Mutex::new(String::new()),
        vistas: Mutex::new(HashMap::new()),
        caixa: Mutex::new(HashMap::new()),
        aberto: std::sync::atomic::AtomicBool::new(false),
        fotos_baixadas: Mutex::new(HashSet::new()),
        novidades: Mutex::default(),
        avisa: Mutex::new(avisa),
    });
    // O guardado aparece antes de o Xbox responder.
    let guardado: Amigos = ler(&arquivo_amigos());
    if !guardado.amigos.is_empty() {
        *comum.vistas.lock().unwrap_or_else(|e| e.into_inner()) = guardado.vistas;
        comum.publicar(|r| r.amigos = guardado.amigos);
    }
    // A CONVERSA TEM LINHA PRÓPRIA: a volta da lista (quatro leituras) nunca a segura.
    let (para_conversa, conversas) = mpsc::channel::<PedidoConversa>();
    {
        let comum = comum.clone();
        let cli = cli.clone();
        let _ = std::thread::Builder::new().name("vitrine-amigos-chat".into()).spawn(move || laco_conversa(conversas, &comum, &cli));
    }
    // Três sessões para a lista, para as leituras dela correrem juntas.
    let mut canais = [Canal::new(&cli), Canal::new(&cli), Canal::new(&cli)];
    let mut lista_em = Instant::now() - LISTA_A_CADA;
    let (mut caixa_em, mut caixa_cada) = (Instant::now(), CAIXA_A_CADA);
    loop {
        let espera = if comum.aberto() { Duration::from_millis(500) } else { CAIXA_A_CADA.saturating_sub(caixa_em.elapsed()).max(Duration::from_secs(1)) };
        match entrada.recv_timeout(espera) {
            Ok(Comando::Abrir) => {
                comum.aberto.store(true, std::sync::atomic::Ordering::Relaxed);
                let _ = para_conversa.send(PedidoConversa::Aquecer);
                lista_em = Instant::now() - LISTA_A_CADA;
            }
            Ok(Comando::Fechar) => comum.aberto.store(false, std::sync::atomic::Ordering::Relaxed),
            Ok(Comando::Conversa(xuid)) => { let _ = para_conversa.send(PedidoConversa::Abrir(xuid)); }
            Ok(Comando::Enviar { xuid, texto }) => { let _ = para_conversa.send(PedidoConversa::Enviar { xuid, texto }); }
            Ok(Comando::Buscar(texto)) => buscar(&comum, &mut canais[0], &texto),
            Ok(Comando::Pedir(xuid)) => relacao(&comum, &mut canais[0], "send-request", &xuid, "pedido de amizade enviado"),
            Ok(Comando::Aceitar(xuid)) => {
                relacao(&comum, &mut canais[0], "accept-request", &xuid, "agora vocês são amigos");
                lista_em = Instant::now() - LISTA_A_CADA;
            }
            Ok(Comando::Recusar(xuid)) => {
                relacao(&comum, &mut canais[0], "decline-request", &xuid, "pedido recusado");
                lista_em = Instant::now() - LISTA_A_CADA;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if !comum.aberto() {
            canais.iter_mut().for_each(Canal::dormir_se_parado);
            if caixa_em.elapsed() >= caixa_cada {
                // Sem conta (ou sem rede), não adianta insistir de minuto em minuto.
                caixa_cada = if so_a_caixa(&comum, &mut canais[0]) { CAIXA_A_CADA } else { CAIXA_A_CADA * 10 };
                caixa_em = Instant::now();
            }
            continue;
        }
        if lista_em.elapsed() >= LISTA_A_CADA {
            lista_em = Instant::now();
            (caixa_em, caixa_cada) = (Instant::now(), CAIXA_A_CADA);
            let primeiros = atualizar(&comum, &mut canais);
            guardar_amigos(&comum);
            let _ = para_conversa.send(PedidoConversa::PreCarregar(primeiros));
        }
    }
}

/// A linha das conversas: a aberta, o envio, e as dos primeiros amigos já em cache.
fn laco_conversa(entrada: mpsc::Receiver<PedidoConversa>, comum: &Comum, cli: &Path) {
    let mut canal = Canal::new(cli);
    let mut cache: HashMap<String, Vec<Mensagem>> = ler(&arquivo_conversas());
    let mut sujo = false;
    let mut gravado_em = Instant::now();
    let mut aberta = String::new();
    let mut lida_em = Instant::now();
    let mut pre: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    loop {
        // No máximo uma gravação a cada 5 s: andar pela lista lê uma conversa por amigo.
        if sujo && gravado_em.elapsed() >= Duration::from_secs(5) {
            gravar(&arquivo_conversas(), &cache);
            sujo = false;
            gravado_em = Instant::now();
        }
        let espera = if sujo { Duration::from_secs(5) } else if comum.aberto() { Duration::from_millis(300) } else { Duration::from_secs(60) };
        // A pré-carga só anda quando não há pedido esperando.
        let pedido = if pre.is_empty() || !comum.aberto() { entrada.recv_timeout(espera).ok() } else { entrada.try_recv().ok() };
        // Andar pela lista pede uma conversa por amigo: só a última importa.
        let pedido = match pedido {
            Some(PedidoConversa::Abrir(mut xuid)) => {
                let mut resto = Vec::new();
                while let Ok(p) = entrada.try_recv() {
                    match p {
                        PedidoConversa::Abrir(outro) => xuid = outro,
                        outro => resto.push(outro),
                    }
                }
                for p in resto {
                    match p {
                        PedidoConversa::PreCarregar(v) => pre.extend(v),
                        PedidoConversa::Enviar { xuid: x, texto } => enviar(comum, &mut canal, &x, &texto),
                        _ => {}
                    }
                }
                Some(PedidoConversa::Abrir(xuid))
            }
            outro => outro,
        };
        match pedido {
            Some(PedidoConversa::Aquecer) => {
                if canal.vivo.is_none() {
                    if let Ok(v) = canal.pedir(&["profile", "me"], None) {
                        comum.lembrar_conta(&v);
                    }
                }
            }
            // Ninguém à vista: a conversa que estava aberta para de ser lida (e de contar como lida).
            Some(PedidoConversa::Abrir(xuid)) if xuid.is_empty() => {
                aberta.clear();
                comum.publicar(|r| { r.conversa_com.clear(); r.mensagens.clear(); r.conversa_carregando = false; });
            }
            Some(PedidoConversa::Abrir(xuid)) => {
                aberta = xuid.clone();
                // O que já está em cache aparece na hora; a versão nova vem por trás.
                let guardada = cache.get(&xuid).cloned();
                let tem = guardada.is_some();
                comum.publicar(|r| {
                    r.conversa_com = xuid.clone();
                    r.mensagens = guardada.unwrap_or_default();
                    r.conversa_carregando = !tem;
                });
                sujo |= ler_conversa(comum, &mut canal, &mut cache, &xuid, true);
                lida_em = Instant::now();
            }
            Some(PedidoConversa::Enviar { xuid, texto }) => {
                enviar(comum, &mut canal, &xuid, &texto);
                sujo |= ler_conversa(comum, &mut canal, &mut cache, &xuid, xuid == aberta);
                lida_em = Instant::now();
            }
            Some(PedidoConversa::PreCarregar(v)) => {
                pre.clear();
                pre.extend(v);
            }
            None => {
                if !comum.aberto() {
                    canal.dormir_se_parado();
                    continue;
                }
                if !aberta.is_empty() && lida_em.elapsed() >= CONVERSA_A_CADA {
                    lida_em = Instant::now();
                    let x = aberta.clone();
                    sujo |= ler_conversa(comum, &mut canal, &mut cache, &x, true);
                } else if let Some(x) = pre.pop_front() {
                    if !cache.contains_key(&x) {
                        sujo |= ler_conversa(comum, &mut canal, &mut cache, &x, false);
                    }
                }
            }
        }
    }
}

fn frase_de_erro(codigo: &str) -> String {
    match codigo {
        c if c.contains("rate-limited") => "o Xbox pediu para esperar um pouco".into(),
        c if c.contains("permission-denied") => "o Xbox não deixou (privacidade da conta)".into(),
        c if c.contains("account") || c.contains("login") || c.contains("token") => "entre na conta Microsoft pela aba Xbox".into(),
        c => format!("o Xbox recusou ({c})"),
    }
}

fn pessoa(v: &serde_json::Value) -> Option<Pessoa> {
    let xuid = v["xuid"].as_str()?.to_string();
    Some(Pessoa {
        xuid,
        gamertag: v["gamertag"].as_str().unwrap_or("Jogador Xbox").to_string(),
        online: v["online"].as_bool().unwrap_or(false),
        presenca: traduzir_presenca(v["presence"].as_str().unwrap_or("")),
        foto: v["avatarUrl"].as_str().unwrap_or("").to_string(),
        favorito: v["favorite"].as_bool().unwrap_or(false),
        nao_lida: false,
        ultima: String::new(),
    })
}

fn traduzir_presenca(p: &str) -> String {
    match p {
        "Online" => "Online".into(),
        "Offline" | "" => "Offline".into(),
        "Away" => "Ausente".into(),
        "Presence unavailable" | "Profile unavailable" => "Status indisponível".into(),
        // "Last seen 2h ago: Forza Horizon 5" vira "Visto 2h atrás: Forza Horizon 5".
        p if p.starts_with("Last seen ") => p.replacen("Last seen ", "Visto ", 1).replace(" ago", " atrás"),
        p => p.to_string(),
    }
}

/// Os convites de uma resposta do `invites`.
fn convites_de(v: &serde_json::Value) -> Vec<Convite> {
    v["items"].as_array().into_iter().flatten().map(|c| Convite {
        de: c["gamertag"].as_str().unwrap_or("Jogador Xbox").to_string(),
        party: c["kind"] == "party",
        handle: c["handle"].as_str().unwrap_or("").to_string(),
        jogo: c["titleName"].as_str().unwrap_or("").to_string(),
        ..Default::default()
    }).collect()
}

/// A volta curta, com a tela fechada: mensagens e convites novos. Devolve se o Xbox respondeu.
fn so_a_caixa(comum: &Comum, canal: &mut Canal) -> bool {
    let Ok(caixa) = canal.pedir(&["inbox"], None) else { return false };
    comum.lembrar_conta(&caixa);
    comum.guardar_caixa(&caixa);
    if let Ok(v) = canal.pedir(&["invites"], None) {
        let convites = convites_de(&v);
        comum.avisar_convites(&convites);
        if comum.retrato.lock().unwrap_or_else(|e| e.into_inner()).1.convites != convites { comum.publicar(|r| r.convites = convites); }
    }
    true
}

/// Amigos, caixa de entrada, pedidos e convites, numa volta só. Devolve os
/// primeiros da lista, para a linha das conversas deixá-las prontas.
fn atualizar(comum: &Comum, canais: &mut [Canal; 3]) -> Vec<String> {
    comum.publicar(|r| r.carregando = true);
    let conta = comum.conta();
    let [c0, c1, c2] = canais;
    // AS LEITURAS AO MESMO TEMPO, cada uma na sua sessão.
    let (amigos, caixa, (convites, pedidos)) = std::thread::scope(|sc| {
        let a = sc.spawn(|| c0.pedir(&["friends"], None));
        let b = sc.spawn(|| c1.pedir(&["inbox"], None));
        let c = sc.spawn(|| {
            let convites = c2.pedir(&["invites"], None);
            let pedidos = if conta.is_empty() { Err(String::new()) } else {
                let pedido = serde_json::json!({ "account": conta, "operation": "received-requests" }).to_string();
                c2.pedir(&["people"], Some(&pedido))
            };
            (convites, pedidos)
        });
        let falhou = || Err::<serde_json::Value, String>("social-thread".into());
        (a.join().unwrap_or_else(|_| falhou()), b.join().unwrap_or_else(|_| falhou()),
         c.join().unwrap_or_else(|_| (falhou(), falhou())))
    });
    if let Ok(v) = &amigos {
        comum.lembrar_conta(v);
    }
    if let Ok(v) = &caixa {
        comum.guardar_caixa(v);
    }
    let mut lista: Vec<Pessoa> = amigos.as_ref().ok()
        .and_then(|v| v["items"].as_array()).into_iter().flatten().filter_map(pessoa).collect();
    {
        let mapa = comum.caixa.lock().unwrap_or_else(|e| e.into_inner());
        let vistas = comum.vistas.lock().unwrap_or_else(|e| e.into_inner());
        for p in &mut lista {
            if let Some((unread, id, ultima)) = mapa.get(&p.xuid) {
                p.nao_lida = *unread && vistas.get(&p.xuid) != Some(id);
                p.ultima = ultima.clone();
            }
        }
    }
    // Quem mandou mensagem primeiro, depois quem está online, os favoritos, e o nome.
    lista.sort_by(|a, b| b.nao_lida.cmp(&a.nao_lida)
        .then(b.online.cmp(&a.online))
        .then(b.favorito.cmp(&a.favorito))
        .then_with(|| a.gamertag.to_lowercase().cmp(&b.gamertag.to_lowercase())));
    let pedidos: Vec<Pessoa> = pedidos.as_ref().ok()
        .and_then(|v| v["result"]["items"].as_array()).into_iter().flatten().filter_map(pessoa).collect();
    let convites: Vec<Convite> = match &convites { Ok(v) => { let c = convites_de(v); comum.avisar_convites(&c); c } Err(_) => Vec::new() };
    let aviso = amigos.as_ref().err().map(|c| frase_de_erro(c)).unwrap_or_default();
    comum.baixar_fotos(lista.iter().chain(&pedidos));
    // As conversas que a pessoa mais provavelmente vai abrir: quem tem mensagem, e os de cima.
    let primeiros: Vec<String> = lista.iter().take(10).map(|p| p.xuid.clone()).collect();
    let deu_certo = amigos.is_ok();
    comum.publicar(|r| {
        if deu_certo {
            r.amigos = lista;
        }
        r.pedidos = pedidos;
        r.convites = convites;
        r.carregando = false;
        r.aviso = aviso;
    });
    primeiros
}

fn linha_das_fotos(retrato: Arc<Mutex<(u64, Retrato)>>) -> mpsc::Sender<Vec<String>> {
    let (tx, rx) = mpsc::channel::<Vec<String>>();
    let _ = std::thread::Builder::new().name("vitrine-amigos-fotos".into()).spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        let raiz = crate::covers::Cache::icons().root().to_path_buf();
        for fotos in rx {
            // Em lotes, para as primeiras aparecerem logo.
            for lote in fotos.chunks(24) {
                rt.block_on(crate::covers::fetch_and_store(lote, raiz.clone(), crate::covers::ICON_SIDE, crate::covers::ICON_SIDE, |_, _| {}));
                let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
                r.1.fotos += 1;
                r.0 += 1;
                drop(r);
                crate::wake::notify();
            }
        }
    });
    tx
}

/// Lê uma conversa e guarda no cache. `mostrar`: é a aberta (publica e conta como lida).
/// Devolve se o cache mudou (para gravar no disco).
fn ler_conversa(comum: &Comum, canal: &mut Canal, cache: &mut HashMap<String, Vec<Mensagem>>, xuid: &str, mostrar: bool) -> bool {
    let resposta = canal.pedir(&["conversation", xuid], None);
    if let Ok(v) = &resposta {
        comum.lembrar_conta(v);
    }
    let mensagens: Option<Vec<Mensagem>> = resposta.as_ref().ok().map(|v| {
        v["items"].as_array().into_iter().flatten().filter(|m| !m["hidden"].as_bool().unwrap_or(false)).map(|m| Mensagem {
            texto: Some(m["text"].as_str().unwrap_or("").trim()).filter(|t| !t.is_empty())
                .unwrap_or("(conteúdo que o Tungsten ainda não mostra)").to_string(),
            minha: m["mine"].as_bool().unwrap_or(false),
            hora: m["timestamp"].as_str().map(hora_local).unwrap_or_default(),
            autor: String::new(),
            ..Default::default()
        }).collect()
    });
    let mut mudou = false;
    if let Some(m) = &mensagens {
        if cache.get(xuid) != Some(m) {
            cache.insert(xuid.to_string(), m.clone());
            mudou = true;
        }
    }
    if !mostrar {
        return mudou;
    }
    // A conversa aberta conta como lida: a bolinha some da lista.
    if let Some((_, id, _)) = comum.caixa.lock().unwrap_or_else(|e| e.into_inner()).get(xuid) {
        comum.vistas.lock().unwrap_or_else(|e| e.into_inner()).insert(xuid.to_string(), id.clone());
    }
    let aviso = resposta.as_ref().err().map(|c| frase_de_erro(c));
    let xuid = xuid.to_string();
    comum.publicar(|r| {
        if r.conversa_com == xuid {
            if let Some(m) = mensagens {
                if r.mensagens != m {
                    r.mensagens = m;
                }
            }
            r.conversa_carregando = false;
        }
        if let Some(p) = r.amigos.iter_mut().find(|p| p.xuid == xuid) {
            p.nao_lida = false;
        }
        if let Some(a) = aviso {
            r.aviso = a;
        }
    });
    mudou
}

fn enviar(comum: &Comum, canal: &mut Canal, xuid: &str, texto: &str) {
    let texto: String = texto.trim().chars().take(LIMITE_MENSAGEM).collect();
    if texto.is_empty() {
        return;
    }
    if comum.conta().is_empty() {
        if let Ok(v) = canal.pedir(&["profile", "me"], None) {
            comum.lembrar_conta(&v);
        }
    }
    comum.publicar(|r| r.enviando = true);
    let pedido = serde_json::json!({ "account": comum.conta(), "xuid": xuid, "text": texto }).to_string();
    let resultado = canal.pedir(&["send-message"], Some(&pedido));
    let aviso = match &resultado {
        Ok(_) => String::new(),
        Err(c) => format!("a mensagem não foi: {}", frase_de_erro(c)),
    };
    comum.publicar(|r| {
        r.enviando = false;
        r.aviso = aviso;
    });
}

fn garantir_conta(comum: &Comum, canal: &mut Canal) {
    if comum.conta().is_empty() {
        if let Ok(v) = canal.pedir(&["profile", "me"], None) {
            comum.lembrar_conta(&v);
        }
    }
}

fn buscar(comum: &Comum, canal: &mut Canal, texto: &str) {
    let texto = texto.trim();
    if texto.is_empty() {
        return;
    }
    garantir_conta(comum, canal);
    comum.publicar(|r| { r.buscando = true; r.busca.clear(); });
    let pedido = serde_json::json!({ "account": comum.conta(), "operation": "search", "query": texto }).to_string();
    let resultado = canal.pedir(&["people"], Some(&pedido));
    let achados: Vec<Pessoa> = resultado.as_ref().ok()
        .and_then(|v| v["result"]["items"].as_array()).into_iter().flatten().filter_map(pessoa).collect();
    let aviso = match &resultado {
        Ok(_) if achados.is_empty() => format!("ninguém encontrado com \"{texto}\""),
        Ok(_) => String::new(),
        Err(c) => frase_de_erro(c),
    };
    comum.baixar_fotos(achados.iter());
    comum.publicar(|r| { r.buscando = false; r.busca = achados; r.aviso = aviso; });
}

fn relacao(comum: &Comum, canal: &mut Canal, operacao: &str, xuid: &str, ok: &str) {
    garantir_conta(comum, canal);
    let pedido = serde_json::json!({ "account": comum.conta(), "operation": operacao, "xuid": xuid }).to_string();
    let aviso = match canal.pedir(&["people"], Some(&pedido)) {
        Ok(_) => ok.to_string(),
        Err(c) if c.contains("relationship-changed") => "isso já tinha mudado no Xbox".into(),
        Err(c) => frase_de_erro(&c),
    };
    let xuid = xuid.to_string();
    let quem = operacao.to_string();
    comum.publicar(|r| {
        r.aviso = aviso;
        if quem != "send-request" {
            r.pedidos.retain(|p| p.xuid != xuid);
        }
    });
}

/// "2026-11-06T17:32:10.123Z" → "14:32" no fuso deste PC; de outro dia, "05/11 14:32".
pub fn hora_local(ts: &str) -> String {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    let n = |a: usize, b: usize| ts.get(a..b).and_then(|s| s.parse::<u16>().ok());
    let (Some(ano), Some(mes), Some(dia), Some(h), Some(m)) = (n(0, 4), n(5, 7), n(8, 10), n(11, 13), n(14, 16)) else {
        return String::new();
    };
    let utc = SYSTEMTIME { wYear: ano, wMonth: mes, wDay: dia, wHour: h, wMinute: m, ..Default::default() };
    let mut local = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.is_err() {
        return format!("{h:02}:{m:02}");
    }
    let hoje = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if (hoje.wYear, hoje.wMonth, hoje.wDay) == (local.wYear, local.wMonth, local.wDay) {
        format!("{:02}:{:02}", local.wHour, local.wMinute)
    } else {
        format!("{:02}/{:02} {:02}:{:02}", local.wDay, local.wMonth, local.wHour, local.wMinute)
    }
}

/* ------------------------------------------------------------------------ */
/* O estado da tela                                                          */
/* ------------------------------------------------------------------------ */

/// As abas da tela de amigos.
pub const ABAS: [&str; 7] = ["Amigos", "Pedidos e convites", "Adicionar amigo", "Discord", "WhatsApp", "Steam", "Ubisoft"];
/// A aba do Discord: conversas, grupos e servidores, no mesmo desenho.
pub const ABA_DISCORD: usize = 3;
/// A aba do WhatsApp: conversas e grupos, com o mesmo retrato do Discord.
pub const ABA_WHATSAPP: usize = 4;
/// As abas das redes de jogo (`redes.rs`): entrar na conta e os amigos só dela. Os mesmos amigos
/// aparecem também em "Amigos", junto dos do Xbox.
pub const ABA_STEAM: usize = 5;
pub const ABA_UBISOFT: usize = 6;

/// A aba é de uma rede de jogo.
pub fn aba_de_rede(aba: usize) -> bool { aba == ABA_STEAM || aba == ABA_UBISOFT }

/// O que as telas dizem para quem ainda não entrou no serviço de uma aba.
pub struct Convida {
    pub nome: &'static str,
    /// O que é, e o que se ganha.
    pub frase: &'static str,
    /// A letra miúda.
    pub nota: &'static str,
    /// O que o A faz.
    pub botao: &'static str,
    /// Como ler o QR code com o celular.
    pub passos: [&'static str; 3],
    /// Depois de o celular ler o código (ou com a janela aberta).
    pub espera: &'static str,
}

pub fn convida(aba: usize) -> Convida {
    match aba {
        ABA_WHATSAPP => Convida {
            nome: "WhatsApp",
            frase: "Suas conversas e grupos, ao lado dos amigos do Xbox. Este PC entra como um aparelho conectado, lendo um QR code com o WhatsApp do celular.",
            nota: "O Tungsten é um cliente não oficial: usar um pode ir contra os termos do WhatsApp e levar à suspensão da conta.",
            botao: "Mostrar o QR code",
            passos: ["1. Abra o WhatsApp no celular.", "2. Toque em Mais opções (ou Configurações) e em Dispositivos conectados.", "3. Toque em Conectar dispositivo e aponte para o código ao lado."],
            espera: "Toque em Entrar no celular para terminar.",
        },
        ABA_STEAM => Convida {
            nome: "Steam",
            frase: "Seus amigos da Steam junto dos do Xbox: quem está online, as conversas e os convites para jogar. Você entra lendo um QR code com o app da Steam.",
            nota: "Sua senha não passa pelo Tungsten. Quem está invisível na Steam continua invisível.",
            botao: "Mostrar o QR code",
            passos: ["1. Abra o app da Steam no celular.", "2. Toque no escudo do Steam Guard, embaixo, e em \"Ler código QR\".", "3. Aponte para o código ao lado e aprove a entrada."],
            espera: "Aprove a entrada no app da Steam para terminar.",
        },
        ABA_UBISOFT => Convida {
            nome: "Ubisoft",
            frase: "Seus amigos da Ubisoft junto dos do Xbox: quem está online, as conversas e os convites. Você entra na página da própria Ubisoft, numa janela.",
            nota: "Sua senha não passa pelo Tungsten, e ninguém vê você online por causa dele. Não é um programa oficial da Ubisoft.",
            botao: "Abrir a página da Ubisoft",
            passos: ["", "", ""],
            espera: "Entre com a sua conta na janela da Ubisoft, com \"Continuar conectado\" marcado.",
        },
        _ => Convida {
            nome: "Discord",
            frase: "Suas conversas, grupos e servidores, ao lado dos amigos do Xbox. Você entra lendo um QR code com o app do celular.",
            nota: "Sua senha não passa pelo Tungsten.",
            botao: "Mostrar o QR code",
            passos: ["1. Abra o Discord no celular.", "2. Toque na sua foto e em \"Escanear código QR\".", "3. Aponte para o código ao lado e toque em Entrar."],
            espera: "Toque em Entrar no celular para terminar.",
        },
    }
}

/// O que a tela de amigos guarda entre um quadro e outro.
/// A foto ou o vídeo da conversa aberto na tela cheia.
#[derive(Clone, Debug, Default)]
pub struct Visor {
    /// A conversa e a chave da arte: com elas o WhatsApp acha o que baixar.
    pub conversa: String,
    pub arte: String,
    /// Onde o original fica no disco.
    pub arquivo: String,
    pub video: bool,
    pub legenda: String,
    pub autor: String,
    pub hora: String,
    /// O download já foi pedido.
    pub pedido: bool,
    /// O arquivo está no disco.
    pub no_disco: bool,
    /// O estado do tocador (`midia::Status`) e se está pausado.
    pub status: u8,
    pub pausado: bool,
    /// A pessoa apertou A: pausar, continuar ou ver de novo.
    pub alternar: bool,
}

/// O que o menu de ações (X) oferece. Cada linha da tela diz as suas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Abrir,
    Escrever,
    Ligar,
    Responder,
    AbrirMidia,
    PartyCriar,
    PartyConvidar,
    PartyMudo,
    PartySair,
    PartyEntrar,
    /// Aceita o convite para jogar: abre o jogo na sala de quem chamou.
    EntrarNoJogo,
    /// Convida para o jogo que está aberto (Steam).
    ConvidarJogo,
    BuscarAmigo,
    Aceitar,
    Recusar,
    PedirAmizade,
    Desconectar,
    /// Uma das mensagens prontas do tema PS5ish (`ps5_social::RAPIDAS`).
    Rapida(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemMenu {
    pub acao: Acao,
    pub rotulo: String,
    pub icone: char,
    /// Não tem volta (recusar, desconectar): pede um segundo A.
    pub perigo: bool,
}

/// O MENU DE AÇÕES: tudo o que dá para fazer com a linha (ou a mensagem) em foco,
/// escrito por extenso. Antes cada botão fazia uma coisa diferente em cada aba
/// (Y ligava no WhatsApp e buscava no Xbox; X desconectava, recusava, abria foto
/// ou convidava para a party), e só o rodapé dizia qual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    pub titulo: String,
    pub itens: Vec<ItemMenu>,
    pub sel: usize,
    /// O item perigoso em foco já levou o primeiro A.
    pub armado: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Tela {
    /// A tela é o painel empilhado do guia do Xbox, e qual lista dele. `None`: a tela inteira.
    pub no_guia: Option<DoGuia>,
    /// Na conversa do guia, o foco está em "Mais", embaixo da caixa de escrever.
    pub no_mais: bool,
    /// O que o guia pediu para a party (criar, sair ou o microfone), para o laço fazer.
    pub pedido_da_party: Option<Acao>,
    /// O foco está na trilha das abas (à esquerda da lista).
    pub na_trilha: bool,
    /// O menu de ações aberto por cima da tela.
    pub menu: Option<Menu>,
    /// A foto ou o vídeo aberto por cima de tudo.
    pub visor: Option<Visor>,
    /// A vídeo-chamada (ou a transmissão assistida) do Discord em tela cheia.
    pub tela_cheia: bool,
    pub aba: usize,
    pub sel: usize,
    /// O foco está no painel da conversa (à direita) e não na lista.
    pub no_chat: bool,
    pub retrato: Retrato,
    /// A fatia da foto de cada linha da aba aberta no vetor de ícones, ou -1.
    pub fotos: Vec<i32>,
    /// A fatia de cada imagem da conversa aberta (figurinhas), pela chave.
    pub imagens: HashMap<String, i32>,
    pub rascunho: String,
    pub busca_texto: String,
    /// Quantas mensagens acima da última a conversa rolou.
    pub rolagem: usize,
    /// No chat, o seletor está numa mensagem (a `rolagem` diz qual, contando do pé).
    pub selecionando: bool,
    /// Respondendo a uma mensagem: (id, quem escreveu, texto).
    pub respondendo: Option<(String, String, String)>,
    /// O pedido de recusa armado (dois apertos).
    pub recusar_armado: String,
    /// O que o teclado confirmou, para o laço mandar ao serviço.
    pub enviar: Option<String>,
    pub buscar: Option<String>,
    /// Para onde o B volta.
    pub voltar: Option<(crate::layout::Screen, crate::console_model::Page)>,
    /// A última conversa pedida ao serviço, para não pedir de novo a cada quadro.
    pub pedida: String,
    /// O Discord, que mora na quarta aba.
    pub discord: crate::discord::Retrato,
    /// O WhatsApp, na quinta.
    pub whatsapp: crate::discord::Retrato,
    /// A Steam e a Ubisoft, nas duas últimas.
    pub steam: crate::discord::Retrato,
    pub ubisoft: crate::discord::Retrato,
    /// A chamada do WhatsApp: desenhada por cima de qualquer tela.
    pub chamada: crate::whatsapp::Chamada,
    /// Mensagem nova com a Vitrine na frente: (título, texto, desde quando).
    pub banner: Option<(String, String, std::time::Instant)>,
}

/// As listas do guia do tema Xbox (`xbox_conversas.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoGuia { Conversas, Nova, Amigos, Outra }

impl Tela {
    /// As posições à vista na lista, na ordem dela. No guia, "Conversas" só tem quem já trocou
    /// mensagem, e os amigos vêm com os online antes.
    pub fn na_lista(&self) -> Vec<usize> {
        let todas = 0..self.total();
        match self.no_guia.filter(|_| self.aba == 0) {
            Some(DoGuia::Conversas) => todas.filter(|&i| self.retrato.amigos.get(i).is_some_and(|p| p.nao_lida || !p.ultima.is_empty())).collect(),
            Some(DoGuia::Nova | DoGuia::Amigos) => {
                let (mut v, fora): (Vec<usize>, Vec<usize>) = todas.partition(|&i| self.retrato.amigos.get(i).is_some_and(|p| p.online));
                v.extend(fora);
                v
            }
            _ => todas.collect(),
        }
    }

    /// Anda pela lista à vista, parando nas pontas.
    pub fn andar(&mut self, sobe: usize, desce: usize) {
        let v = self.na_lista();
        let aqui = v.iter().position(|&i| i == self.sel).map_or(0, |k| (k + desce).saturating_sub(sobe).min(v.len() - 1));
        self.sel = v.get(aqui).copied().unwrap_or(0);
    }

    /// As pessoas da aba aberta, na ordem da tela.
    pub fn linhas(&self) -> &[Pessoa] {
        match self.aba {
            0 => &self.retrato.amigos,
            1 => &self.retrato.pedidos,
            ABA_DISCORD => &self.discord.lista,
            ABA_WHATSAPP => &self.whatsapp.lista,
            ABA_STEAM => &self.steam.lista,
            ABA_UBISOFT => &self.ubisoft.lista,
            _ => &self.retrato.busca,
        }
    }

    /// As mensagens da conversa aberta na aba atual: (com quem, mensagens, carregando, enviando).
    pub fn conversa(&self) -> (&str, &[Mensagem], bool, bool) {
        if let Some(d) = self.servico() {
            (&d.conversa_com, &d.mensagens, d.conversa_carregando, d.enviando)
        } else {
            let r = &self.retrato;
            (&r.conversa_com, &r.mensagens, r.conversa_carregando, r.enviando)
        }
    }

    /// O retrato do serviço de conversa da aba aberta (Discord, WhatsApp, Steam ou Ubisoft).
    pub fn servico(&self) -> Option<&crate::discord::Retrato> {
        match self.aba {
            ABA_DISCORD => Some(&self.discord),
            ABA_WHATSAPP => Some(&self.whatsapp),
            ABA_STEAM => Some(&self.steam),
            ABA_UBISOFT => Some(&self.ubisoft),
            _ => None,
        }
    }

    /// O retrato de uma aba de serviço, qualquer que seja a aberta.
    pub fn da_aba(&self, aba: usize) -> Option<&crate::discord::Retrato> {
        match aba {
            ABA_DISCORD => Some(&self.discord),
            ABA_WHATSAPP => Some(&self.whatsapp),
            ABA_STEAM => Some(&self.steam),
            ABA_UBISOFT => Some(&self.ubisoft),
            _ => None,
        }
    }

    /// Quantas conversas com mensagem por ler tem uma aba de serviço.
    pub fn nao_lidas(&self, aba: usize) -> usize {
        self.da_aba(aba).map_or(0, |d| d.lista.iter().filter(|p| p.nao_lida).count())
    }

    /// O que o A faz com o convite em foco: abrir o jogo de quem chamou, ou entrar na party.
    pub fn do_convite(&self) -> Acao {
        if self.convite_em_foco().is_some_and(|c| !c.abre.is_empty()) { Acao::EntrarNoJogo } else { Acao::PartyEntrar }
    }

    /// O convite em foco na aba dos pedidos.
    pub fn convite_em_foco(&self) -> Option<&Convite> {
        if self.aba != 1 { return None; }
        self.retrato.convites.get(self.sel.checked_sub(self.linhas().len())?)
    }

    /// Troca o retrato do Discord mantendo a seleção. Devolve se as fotos mudaram.
    pub fn trocar_discord(&mut self, novo: crate::discord::Retrato) -> bool {
        self.trocar_servico(ABA_DISCORD, novo)
    }

    /// Troca o retrato do WhatsApp mantendo a seleção. Devolve se as fotos mudaram.
    pub fn trocar_whatsapp(&mut self, novo: crate::discord::Retrato) -> bool {
        self.trocar_servico(ABA_WHATSAPP, novo)
    }

    pub fn trocar_servico(&mut self, aba: usize, novo: crate::discord::Retrato) -> bool {
        let nesta = self.aba == aba;
        let antes = nesta.then(|| self.selecionada().map(|p| p.xuid.clone())).flatten();
        let atual = match aba { ABA_WHATSAPP => &mut self.whatsapp, ABA_STEAM => &mut self.steam, ABA_UBISOFT => &mut self.ubisoft, _ => &mut self.discord };
        let fotos_novas = novo.fotos != atual.fotos;
        // Outra conversa na tela, ou mensagem nova nela: as imagens e as fotos de quem
        // escreveu precisam ser pedidas (antes só subiam depois de um A).
        let conversa_nova = novo.conversa_com != atual.conversa_com
            || novo.mensagens.iter().map(|m| (&m.imagem, &m.foto_autor)).ne(atual.mensagens.iter().map(|m| (&m.imagem, &m.foto_autor)));
        let mudou = atual.lista.iter().map(|p| &p.xuid).ne(novo.lista.iter().map(|p| &p.xuid));
        let entrou_ou_saiu = atual.no_servidor != novo.no_servidor;
        *atual = novo;
        if !nesta {
            return false;
        }
        if entrou_ou_saiu {
            self.sel = 0;
        } else if let Some(x) = antes {
            if let Some(i) = self.linhas().iter().position(|p| p.xuid == x) {
                self.sel = i;
            }
        }
        self.sel = self.sel.min(self.total().saturating_sub(1));
        if mudou || fotos_novas || self.fotos.len() != self.linhas().len() {
            self.fotos = vec![-1; self.linhas().len()];
            return true;
        }
        conversa_nova
    }

    /// Quantas linhas a aba tem, contando os convites (só leitura) depois dos pedidos.
    pub fn total(&self) -> usize {
        self.linhas().len() + if self.aba == 1 { self.retrato.convites.len() } else { 0 }
    }

    pub fn selecionada(&self) -> Option<&Pessoa> {
        self.linhas().get(self.sel)
    }

    /// Troca o retrato mantendo a seleção na mesma pessoa. Devolve se as fotos
    /// precisam ser pedidas de novo.
    pub fn trocar(&mut self, novo: Retrato) -> bool {
        if self.servico().is_some() {
            self.retrato = novo;
            return false;
        }
        let antes = self.selecionada().map(|p| p.xuid.clone());
        let fotos_novas = novo.fotos != self.retrato.fotos;
        let mudou_lista = self.linhas().iter().map(|p| &p.xuid).ne(match self.aba {
            0 => novo.amigos.iter(),
            1 => novo.pedidos.iter(),
            _ => novo.busca.iter(),
        }.map(|p| &p.xuid));
        self.retrato = novo;
        if let Some(x) = antes {
            if let Some(i) = self.linhas().iter().position(|p| p.xuid == x) {
                self.sel = i;
            }
        }
        self.sel = self.sel.min(self.total().saturating_sub(1));
        if mudou_lista || fotos_novas || self.fotos.len() != self.linhas().len() {
            self.fotos = vec![-1; self.linhas().len()];
            return true;
        }
        false
    }

    pub fn trocar_aba(&mut self, aba: usize) {
        self.aba = aba % ABAS.len();
        self.sel = 0;
        self.pedida.clear();
        self.no_chat = false;
        self.no_mais = false;
        self.menu = None;
        self.selecionando = false;
        self.rolagem = 0;
        self.respondendo = None;
        self.recusar_armado.clear();
        self.fotos = vec![-1; self.linhas().len()];
    }

    /// A mensagem em foco na conversa (a `rolagem` conta do pé), se o seletor está nelas.
    pub fn mensagem_em_foco(&self) -> Option<&Mensagem> {
        if !self.no_chat || !self.selecionando {
            return None;
        }
        let m = self.conversa().1;
        m.len().checked_sub(1 + self.rolagem).and_then(|i| m.get(i))
    }
}

/// Gente e conversa inventadas, para as capturas (`--amigos-exemplo`) e os testes.
pub fn retrato_de_exemplo() -> Retrato {
    let p = |x: &str, n: &str, faz: &str, on: bool| Pessoa { xuid: x.into(), gamertag: n.into(), presenca: faz.into(), online: on, ..Default::default() };
    let m = |t: &str, eu: bool, h: &str| Mensagem { texto: t.into(), minha: eu, hora: h.into(), ..Default::default() };
    Retrato {
        amigos: vec![
            Pessoa { nao_lida: true, ultima: "Bora aquela partida?".into(), ..p("1", "Ana Turbo", "Forza Horizon 5", true) },
            Pessoa { favorito: true, ..p("2", "BrunoGG", "Halo Infinite", true) }, p("3", "Carla Pixel", "Online", true),
            p("4", "Davi 88", "Visto há 2 horas", false), p("5", "Elis", "Visto há 3 dias", false), p("6", "Fe Rocha", "Offline", false), p("7", "Guga", "Offline", false),
        ],
        pedidos: vec![p("8", "Hugo Speed", "", false), p("9", "Iris", "", true)],
        convites: vec![Convite { de: "BrunoGG".into(), party: true, handle: "x".into(), ..Default::default() }, Convite { de: "Ana Turbo".into(), jogo: "Forza Horizon 5".into(), ..Default::default() }],
        busca: ["Tre2500", "trey six", "Trey Fame", "syahiran AR", "jacob tres"].iter().enumerate().map(|(n, g)| p(&format!("b{n}"), g, "Xbox", false)).collect(),
        conversa_com: "1".into(),
        mensagens: vec![m("Zerou o jogo novo?", false, "05/11 19:02"), m("Ainda não, parei no chefe do castelo. Ele tem três fases e eu só passo da segunda", true, "05/11 19:04"), m("Hoje eu te ajudo", false, "20:50"), m("Bora aquela partida?", false, "20:50"), m("Bora, já tô entrando", true, "20:52")],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn so_a_mensagem_que_chega_depois_avisa() {
        let caixa = |v: &[(&str, bool, &str)]| -> HashMap<String, (bool, String, String)> { v.iter().map(|(x, nova, id)| (x.to_string(), (*nova, id.to_string(), format!("texto {id}")))).collect() };
        let mut n = Novidades::default();
        assert!(n.da_caixa(&caixa(&[("1", true, "a")])).is_empty(), "o que já estava lá ao abrir");
        assert!(n.da_caixa(&caixa(&[("1", true, "a")])).is_empty());
        assert_eq!(n.da_caixa(&caixa(&[("1", true, "b"), ("2", true, "c")])), [("1".to_string(), "texto b".to_string()), ("2".into(), "texto c".into())]);
        // A minha resposta não avisa, e uma conversa que some da caixa e volta também não.
        assert!(n.da_caixa(&caixa(&[("1", false, "d")])).is_empty());
        assert!(n.da_caixa(&caixa(&[("2", true, "c")])).is_empty());
        let c = |de: &str| Convite { de: de.into(), party: true, handle: "h".into(), ..Default::default() };
        assert!(n.dos_convites(&[c("Ana")]).is_empty());
        assert_eq!(n.dos_convites(&[c("Ana"), c("Bia")]), [c("Bia")]);
        assert!(n.dos_convites(&[c("Ana"), c("Bia")]).is_empty());
    }

    #[test]
    fn amigos_e_conversas_voltam_do_guardado() {
        let guardado = Amigos { amigos: vec![amigo("1")], vistas: [("1".to_string(), "m9".to_string())].into() };
        let volta: Amigos = serde_json::from_slice(&serde_json::to_vec(&guardado).unwrap()).unwrap();
        assert_eq!(volta.amigos, guardado.amigos);
        assert_eq!(volta.vistas["1"], "m9");
        let conversas: HashMap<String, Vec<Mensagem>> = [("1".to_string(), vec![Mensagem { texto: "oi".into(), minha: true, ..Default::default() }])].into();
        let volta: HashMap<String, Vec<Mensagem>> = serde_json::from_slice(&serde_json::to_vec(&conversas).unwrap()).unwrap();
        assert_eq!(volta, conversas);
    }

    #[test]
    fn conversa_nova_na_tela_pede_as_imagens() {
        let mut t = Tela::default();
        t.trocar_aba(ABA_WHATSAPP);
        let lista = vec![amigo("a"), amigo("b")];
        let base = crate::discord::Retrato { lista: lista.clone(), ..Default::default() };
        t.trocar_whatsapp(base.clone());
        assert!(!t.trocar_whatsapp(base.clone()), "nada mudou");
        let espiada = crate::discord::Retrato { conversa_com: "a".into(), mensagens: vec![Mensagem { imagem: "whatsapp-foto:1".into(), ..Default::default() }], ..base.clone() };
        assert!(t.trocar_whatsapp(espiada.clone()), "outra conversa na tela: as imagens dela sobem sem o A");
        let mut nova = espiada.clone();
        nova.mensagens.push(Mensagem { foto_autor: "whatsapp-perfil:2".into(), ..Default::default() });
        assert!(t.trocar_whatsapp(nova), "mensagem nova com foto");
    }

    #[test]
    fn trocar_de_aba_pede_a_conversa_de_novo() {
        let mut t = Tela::default();
        t.pedida = "dm:1".into();
        t.trocar_aba(ABA_DISCORD);
        assert!(t.pedida.is_empty());
    }
    use super::*;

    fn amigo(x: &str) -> Pessoa {
        Pessoa { xuid: x.into(), gamertag: x.into(), ..Default::default() }
    }

    #[test]
    fn a_selecao_segue_a_pessoa_quando_a_lista_reordena() {
        let mut t = Tela::default();
        t.trocar(Retrato { amigos: vec![amigo("1"), amigo("2"), amigo("3")], ..Default::default() });
        t.sel = 2;
        t.trocar(Retrato { amigos: vec![amigo("3"), amigo("1"), amigo("2")], ..Default::default() });
        assert_eq!(t.selecionada().unwrap().xuid, "3");
        t.trocar(Retrato { amigos: vec![amigo("1")], ..Default::default() });
        assert_eq!(t.sel, 0, "a seleção não passa do fim da lista");
    }

    #[test]
    fn a_selecao_do_whatsapp_segue_a_conversa() {
        let mut t = Tela::default();
        t.trocar_aba(ABA_WHATSAPP);
        let lista = |ids: &[&str]| crate::discord::Retrato { lista: ids.iter().map(|x| amigo(x)).collect(), ..Default::default() };
        t.trocar_whatsapp(lista(&["a", "b", "c"]));
        t.sel = 1;
        // Mensagem nova em "c": ela sobe para o topo, e a seleção fica em "b".
        t.trocar_whatsapp(lista(&["c", "a", "b"]));
        assert_eq!(t.selecionada().unwrap().xuid, "b");
        // O Discord muda por trás sem mexer na aba do WhatsApp.
        t.trocar_discord(lista(&["x"]));
        assert_eq!(t.selecionada().unwrap().xuid, "b");
    }

    #[test]
    fn convites_contam_na_aba_de_pedidos() {
        let mut t = Tela::default();
        t.trocar(Retrato { pedidos: vec![amigo("1")], convites: vec![Convite::default(); 2], ..Default::default() });
        t.trocar_aba(1);
        assert_eq!(t.total(), 3);
        t.trocar_aba(0);
        assert_eq!(t.total(), 0);
    }

    #[test]
    fn presenca_em_portugues() {
        assert_eq!(traduzir_presenca("Last seen 2h ago: Halo"), "Visto 2h atrás: Halo");
        assert_eq!(traduzir_presenca("Offline"), "Offline");
        assert_eq!(traduzir_presenca("Playing Forza"), "Playing Forza");
    }
}
