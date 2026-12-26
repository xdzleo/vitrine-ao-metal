//! Os jogos do Matrix na biblioteca da Steam, com a página completa que o plugin Steam
//! Cartridges dá a jogos de fora dela (Configurações > Aplicativos; desligado de fábrica).
//!
//! AS PARTES: `cartuchos_preparo` monta a ficha de cada jogo, `cartuchos_plano` decide o que
//! muda na Steam e sabe desfazer, `cartuchos_plugin` cuida do plugin e `cartuchos_abrir` abre o
//! jogo pelo atalho. Aqui fica o serviço: uma thread que recebe a biblioteca e os pedidos da
//! tela, e o que a tela mostra.
//!
//! A STEAM SÓ É TOCADA FECHADA. O serviço prepara tudo com ela aberta e espera a pessoa
//! fechá-la. Ele só a fecha (do jeito normal, e abre de novo) quando a pessoa pede em
//! "Atualizar agora" e confirma.
//!
//! COM UM JOGO ABERTO, NADA: nem ficha, nem imagem, nem disco.

use crate::cartuchos_ficha::Edicao;
use crate::cartuchos_plano::{self as plano, Livro, Lugar, Pronto};
use crate::cartuchos_plugin::{self as plugin, Deteccao, Versao};
use crate::cartuchos_preparo::{self as preparo, Achado, Fontes, Jogo, Preparado};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

static LIGADO: AtomicBool = AtomicBool::new(false);

/// Com isto ligado, os atalhos na Steam são deste serviço: o antigo (`atalhos`) cuida só da
/// área de trabalho.
pub fn ligado() -> bool { LIGADO.load(Ordering::Relaxed) }

/// O que a tela mostra. Publicado inteiro a cada mudança; a tela só lê.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    pub ligado: bool,
    pub deteccao: Deteccao,
    /// O que o serviço está fazendo agora.
    pub ocupado: Option<String>,
    /// Jogos com atalho na Steam, e quantos têm a ficha completa.
    pub levados: usize,
    pub completos: usize,
    /// Quantos esperam a Steam fechar.
    pub pendentes: usize,
    /// Desligado, mas ainda falta tirar o que está lá.
    pub falta_tirar: bool,
    /// A versão do plugin já baixada, à espera de a Steam fechar.
    pub plugin_pronto: Option<String>,
    pub problema: Option<String>,
    /// As fichas montadas, pelo número do jogo.
    pub fichas: HashMap<String, Arc<Preparado>>,
    pub edicoes: BTreeMap<String, Edicao>,
    /// A última procura na loja: o jogo, o que foi perguntado e o que veio (`None`: sem resposta).
    pub achados: Option<(String, String, Option<Vec<Achado>>)>,
}

fn quantos(n: usize) -> String { if n == 1 { "1 jogo".into() } else { format!("{n} jogos") } }

impl Estado {
    /// O que ainda falta para a página ficar completa na Steam, em ordem.
    pub fn falta(&self) -> Option<&'static str> {
        let d = &self.deteccao;
        if d.steam.is_none() { Some("não achei a Steam neste PC") }
        else if !d.millennium { Some("falta o Millennium; sem ele vão só o nome, as artes e o Jogar") }
        else if d.plugin.is_none() { Some("falta instalar o Steam Cartridges; sem ele vão só o nome, as artes e o Jogar") }
        else if !d.ligado { Some("falta ligar o Steam Cartridges nos plugins do Millennium, dentro da Steam") }
        else if !d.boas_vindas { Some("falta terminar as boas-vindas do Steam Cartridges, dentro da Steam") }
        else { None }
    }

    /// A linha "Jogos do Matrix na Steam".
    pub fn frase(&self) -> String {
        if !self.ligado {
            return if self.falta_tirar { "Desligado. Os jogos saem da Steam quando ela fechar".into() } else { "Põe na Steam os jogos que não são dela, com a página completa".into() };
        }
        if let Some(o) = &self.ocupado { return o.clone(); }
        let mut partes = Vec::new();
        if self.pendentes > 0 { partes.push(format!("{} {} a Steam fechar", quantos(self.pendentes), if self.pendentes == 1 { "espera" } else { "esperam" })); }
        else if self.levados > 0 { partes.push(format!("{} na Steam", quantos(self.levados))); }
        if let Some(p) = &self.problema { partes.push(p.clone()); }
        else if let Some(f) = self.falta() { partes.push(f.into()); }
        if partes.is_empty() { partes.push("Ligado. Nenhum jogo de fora da Steam por enquanto".into()); }
        let mut t = partes.join("; ");
        if let Some(c) = t.get_mut(..1) { c.make_ascii_uppercase(); }
        t
    }

    /// A linha do plugin.
    pub fn frase_do_plugin(&self) -> String {
        let d = &self.deteccao;
        if d.steam.is_none() { return "Não achei a Steam neste PC".into(); }
        if !d.millennium { return "Precisa do Millennium, que não está neste PC. Abre a página oficial dele".into(); }
        if let Some(v) = &self.plugin_pronto { return format!("Versão {v} baixada. Entra quando a Steam fechar"); }
        match &d.plugin {
            Some(v) => format!("Versão {v} instalada. Procura uma mais nova"),
            None => "Baixa a versão oficial do GitHub e confere o SHA-256".into(),
        }
    }

    pub fn nome_do_botao_do_plugin(&self) -> &'static str {
        match (&self.deteccao.plugin, self.deteccao.millennium) {
            (_, false) => "Instalar o Millennium",
            (Some(_), _) => "Atualizar o Steam Cartridges",
            (None, _) => "Instalar o Steam Cartridges",
        }
    }
}

enum Pedido {
    Jogos(Vec<Jogo>, bool),
    Ligar(bool),
    InstalarPlugin,
    /// Gravar já; `true`: pode fechar a Steam e abrir de novo.
    Agora(bool),
    Editar(String, Edicao),
    Procurar(String, String),
    Detectar,
}

pub struct Servico {
    tx: mpsc::Sender<Pedido>,
    estado: Arc<Mutex<Arc<Estado>>>,
    aviso: Arc<Mutex<Option<String>>>,
}

impl Servico {
    /// `raiz`: a pasta do Matrix. `shell`: o programa que os atalhos chamam.
    pub fn start(raiz: PathBuf, shell: PathBuf, ligado: bool) -> Self {
        LIGADO.store(ligado, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        let estado = Arc::new(Mutex::new(Arc::new(Estado { ligado, edicoes: ler_edicoes(&raiz), ..Default::default() })));
        let aviso = Arc::new(Mutex::new(None));
        let (e, a) = (estado.clone(), aviso.clone());
        let _ = std::thread::Builder::new().name("matrix-cartuchos".into()).spawn(move || {
            crate::prioridade::abaixo_da_tela();
            let Some(baixador) = Baixador::novo() else { return };
            Trabalho { raiz, shell, rx, estado: e, aviso: a, baixador, somas: Default::default(), jogos: None, em_jogo: false, sujo: true, fechar: None, prontos: Vec::new(), ausentes: HashMap::new(), zip: None }.laco();
        });
        Self { tx, estado, aviso }
    }

    pub fn estado(&self) -> Arc<Estado> { self.estado.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn aviso(&self) -> Option<String> { self.aviso.lock().unwrap_or_else(|e| e.into_inner()).take() }
    fn pedir(&self, p: Pedido) { let _ = self.tx.send(p); }

    /// A biblioteca de agora. Só com ela inteira: um jogo que falta aqui sai da Steam.
    pub fn jogos(&self, jogos: Vec<Jogo>, em_jogo: bool) { self.pedir(Pedido::Jogos(jogos, em_jogo)); }
    pub fn ligar(&self, sim: bool) { LIGADO.store(sim, Ordering::Relaxed); self.pedir(Pedido::Ligar(sim)); }
    pub fn instalar_plugin(&self) { self.pedir(Pedido::InstalarPlugin); }
    pub fn agora(&self, pode_fechar: bool) { self.pedir(Pedido::Agora(pode_fechar)); }
    pub fn editar(&self, id: &str, e: Edicao) { self.pedir(Pedido::Editar(id.into(), e)); }
    pub fn procurar(&self, id: &str, texto: &str) { self.pedir(Pedido::Procurar(id.into(), texto.into())); }
    pub fn detectar(&self) { self.pedir(Pedido::Detectar); }
}

/* ------------------------------ o que a pessoa editou ------------------------------ */

fn arquivo_das_edicoes(raiz: &Path) -> PathBuf { raiz.join("cartuchos-fichas.json") }

pub fn ler_edicoes(raiz: &Path) -> BTreeMap<String, Edicao> {
    std::fs::read(arquivo_das_edicoes(raiz)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn gravar_edicoes(raiz: &Path, e: &BTreeMap<String, Edicao>) -> std::io::Result<()> {
    let p = arquivo_das_edicoes(raiz);
    // Um arquivo que não abriu (e por isso veio vazio) não é apagado por cima.
    if std::fs::read(&p).is_ok_and(|b| serde_json::from_slice::<BTreeMap<String, Edicao>>(&b).is_err()) { std::fs::copy(&p, p.with_extension("json.antigo"))?; }
    let temp = p.with_extension("json.novo");
    std::fs::write(&temp, serde_json::to_vec_pretty(e).unwrap_or_default())?;
    std::fs::rename(temp, p)
}

/* ------------------------------ a rede ------------------------------ */

/// Pega um endereço público. NENHUMA CHAVE E NENHUM NOME: só o endereço vai.
pub struct Baixador { rt: tokio::runtime::Runtime, cliente: reqwest::Client }

impl Baixador {
    pub fn novo() -> Option<Self> {
        Some(Self {
            rt: tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?,
            cliente: reqwest::Client::builder().user_agent("Mozilla/5.0").connect_timeout(Duration::from_secs(10)).timeout(Duration::from_secs(40)).build().ok()?,
        })
    }
    pub fn pegar(&self, url: &str) -> Option<Vec<u8>> {
        const MAX: u64 = 32 * 1024 * 1024;
        self.rt.block_on(async {
            for tentativa in 0..3u64 {
                match self.cliente.get(url).send().await {
                    Ok(r) if r.status().is_success() && r.content_length().is_none_or(|n| n <= MAX) => return r.bytes().await.ok().map(|b| b.to_vec()),
                    // A loja pede calma: espera um pouco em vez de desistir da ficha.
                    Ok(r) if r.status().as_u16() == 429 || r.status().is_server_error() => tokio::time::sleep(Duration::from_secs(2 + 4 * tentativa)).await,
                    Ok(_) => return None,
                    Err(_) if tentativa == 0 => tokio::time::sleep(Duration::from_secs(1)).await,
                    Err(_) => return None,
                }
            }
            None
        })
    }
}

/* ------------------------------ o trabalho ------------------------------ */

/// O tempo de jogo do Xbox nos jogos que ele também tem (ver `preparo::com_tempo_do_xbox`).
fn com_xbox(raiz: &Path, prontos: &mut [Pronto]) {
    let mut v: Vec<(&mut Jogo, String)> = prontos.iter_mut().map(|p| { let n = p.ficha.ficha.nome.clone(); (&mut p.jogo, n) }).collect();
    preparo::com_tempo_do_xbox(raiz, &mut v);
}

/// A biblioteca e mais os jogos que só estão na Steam, por um atalho antigo do Matrix (a pasta
/// deles deixou de ser uma das nossas): para a pessoa são jogos do Matrix como os outros, e ficavam
/// lá sem página. O tempo de jogo deles vem do histórico.
fn com_os_antigos(raiz: &Path, steam: Option<&Path>, jogos: &mut Vec<Jogo>) {
    let aqui: BTreeSet<String> = jogos.iter().map(|j| j.id.clone()).collect();
    let livro = Livro::ler(raiz);
    let (na_biblioteca, antigos): (Vec<Jogo>, Vec<Jogo>) = steam.map(|s| plano::dos_atalhos_antigos(s, &livro)).unwrap_or_default().into_iter().partition(|j| aqui.contains(&j.id));
    /* PORT QUE SAIU DO CATÁLOGO: a biblioteca pode só ter o nome do arquivo dele ("Hookshot"), e o
     * atalho de antes diz que jogo é ("The Legend of Zelda: Ocarina of Time (Hookshot)"). */
    for j in jogos.iter_mut().filter(|j| j.port) {
        if let Some(t) = na_biblioteca.iter().find(|a| a.id == j.id).map(|a| a.titulo.clone()).or_else(|| livro.nome_antigo(&j.id)) { j.titulo = t; }
    }
    if !antigos.is_empty() {
        let sessao: serde_json::Value = std::fs::read(raiz.join("session.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        jogos.extend(antigos.into_iter().map(|mut j| {
            let n = |k: &str| sessao["history"][&j.alvo][k].as_u64().unwrap_or(0);
            (j.minutos, j.ultimo, j.vezes) = ((n("seconds") / 60) as u32, n("last_played"), n("sessions"));
            j
        }));
    }
    for j in jogos.iter_mut() { *j = preparo::com_o_jogo_do_port(std::mem::take(j)); }
}

struct Trabalho {
    raiz: PathBuf,
    shell: PathBuf,
    rx: mpsc::Receiver<Pedido>,
    estado: Arc<Mutex<Arc<Estado>>>,
    aviso: Arc<Mutex<Option<String>>>,
    baixador: Baixador,
    somas: plano::Somas,
    /// `None`: a biblioteca ainda não chegou, e sem ela nada sai da Steam.
    jogos: Option<Vec<Jogo>>,
    em_jogo: bool,
    /// Há ficha para refazer.
    sujo: bool,
    /// "Atualizar agora" foi pedido; `true`: pode fechar a Steam.
    fechar: Option<bool>,
    prontos: Vec<Pronto>,
    /// Jogos na Steam que não vieram na biblioteca, e desde quando.
    ausentes: HashMap<String, Instant>,
    zip: Option<(Versao, Vec<u8>)>,
}

impl Trabalho {
    fn laco(mut self) {
        self.publicar(|_| {});
        loop {
            let e = self.estado.lock().unwrap_or_else(|e| e.into_inner()).clone();
            // Algo esperando a Steam fechar: olha de perto. Senão, só acorda para um pedido (e
            // de hora em hora, para a ficha que saiu pela metade por falta de internet).
            let espera = if !self.em_jogo && (e.pendentes > 0 || e.falta_tirar || self.zip.is_some()) { 5 } else { 3600 };
            // A montagem parou no meio por causa de um pedido: continua sem esperar.
            // Um jogo ausente é olhado de novo quando a carência dele acaba.
            let espera = if self.ausentes.is_empty() { espera } else { espera.min(CARENCIA.as_secs()) };
            let espera = if self.sujo && !self.em_jogo && (self.jogos.is_some() || !e.ligado) { 0 } else { espera };
            match self.rx.recv_timeout(Duration::from_secs(espera)) {
                Ok(p) => { self.atender(p); while let Ok(p) = self.rx.try_recv() { self.atender(p); } }
                Err(mpsc::RecvTimeoutError::Timeout) => { if espera >= CARENCIA.as_secs() { self.sujo |= !self.ausentes.is_empty() || self.prontos.iter().any(|p| p.ficha.parcial); } }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            if self.em_jogo {
                if self.fechar.take() == Some(true) { self.dizer("Feche o jogo antes: a Steam não é fechada com um jogo aberto".into()); }
                continue;
            }
            crate::prioridade::ceder();
            if self.sujo && !self.preparar() { continue; }
            self.aplicar();
        }
    }

    fn publicar(&self, f: impl FnOnce(&mut Estado)) {
        let mut g = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        f(Arc::make_mut(&mut g));
        drop(g);
        crate::wake::notify();
    }
    fn dizer(&self, frase: String) {
        *self.aviso.lock().unwrap_or_else(|e| e.into_inner()) = Some(frase);
        crate::wake::notify();
    }
    fn ligado(&self) -> bool { self.estado.lock().unwrap_or_else(|e| e.into_inner()).ligado }
    fn detectar(&self) -> Option<PathBuf> {
        let d = plugin::detectar(crate::installed::steam_root());
        let steam = d.steam.clone();
        self.publicar(|e| if e.deteccao != d { e.deteccao = d; });
        steam
    }

    fn atender(&mut self, p: Pedido) {
        match p {
            Pedido::Jogos(j, em_jogo) => {
                self.sujo |= self.jogos.as_ref() != Some(&j);
                (self.jogos, self.em_jogo) = (Some(j), em_jogo);
            }
            Pedido::Ligar(sim) => { self.publicar(|e| e.ligado = sim); self.sujo = true; }
            Pedido::Agora(f) => self.fechar = Some(f || self.fechar == Some(true)),
            Pedido::Detectar => { self.detectar(); }
            Pedido::Editar(id, e) => {
                let mut todas = self.estado.lock().unwrap_or_else(|e| e.into_inner()).edicoes.clone();
                if e.vazia() { todas.remove(&id); } else { todas.insert(id, e); }
                if let Err(e) = gravar_edicoes(&self.raiz, &todas) { self.dizer(format!("Não consegui guardar a ficha: {e}")); }
                self.publicar(|x| x.edicoes = todas);
                self.sujo = true;
            }
            Pedido::Procurar(id, texto) => {
                let pegar = |u: &str| self.baixador.pegar(u);
                let achados = Fontes::leve(&self.raiz, &pegar).achados(&texto);
                self.publicar(|e| e.achados = Some((id, texto, achados)));
            }
            Pedido::InstalarPlugin => self.baixar_plugin(),
        }
    }

    fn baixar_plugin(&mut self) {
        self.detectar();
        let d = self.estado.lock().unwrap_or_else(|e| e.into_inner()).deteccao.clone();
        if d.steam.is_none() { return self.dizer("Não achei a Steam neste PC".into()); }
        if !d.millennium { return; }
        self.publicar(|e| e.ocupado = Some("Procurando a versão mais nova do Steam Cartridges".into()));
        let r = plugin::ultima().and_then(|v| {
            if d.plugin.as_deref() == Some(v.nome.as_str()) { return Ok(None); }
            let b = plugin::baixar(&v)?;
            Ok(Some((v, b)))
        });
        self.publicar(|e| e.ocupado = None);
        match r {
            Ok(None) => self.dizer(format!("O Steam Cartridges já está na versão mais nova ({})", d.plugin.unwrap_or_default())),
            Ok(Some((v, b))) => {
                self.dizer(format!("Steam Cartridges {} baixado e conferido. Entra quando a Steam fechar", v.nome));
                self.publicar(|e| e.plugin_pronto = Some(v.nome.clone()));
                self.zip = Some((v, b));
            }
            Err(e) => self.dizer(format!("Steam Cartridges: {e}")),
        }
    }

    /// Monta as fichas do que mudou. `false`: chegou outro pedido no meio, e ele vem antes.
    fn preparar(&mut self) -> bool {
        if !self.ligado() {
            self.sujo = false;
            self.prontos.clear();
            self.publicar(|e| e.fichas.clear());
            return true;
        }
        let Some(mut jogos) = self.jogos.clone() else { return true };
        // Um executável tem de existir e ser o jogo (não o instalador dele).
        jogos.retain(|j| j.exe().is_none_or(|_| crate::installed::is_playable_local_target(&j.alvo)));
        let edicoes = self.estado.lock().unwrap_or_else(|e| e.into_inner()).edicoes.clone();
        let steam = self.detectar();
        com_os_antigos(&self.raiz, steam.as_deref(), &mut jogos);
        let vazia = Edicao::default();
        let edicao = |id: &str| edicoes.get(id).unwrap_or(&vazia);
        let todas_valem = jogos.iter().all(|j| preparo::em_dia(&self.raiz, j, edicao(&j.id)));
        if !todas_valem && crate::launchbox::stale(&self.raiz) {
            self.publicar(|e| e.ocupado = Some("Atualizando a base de informações dos jogos".into()));
            self.baixador.rt.block_on(crate::launchbox::refresh(&self.raiz, |_| {}));
        }
        let pegar = |u: &str| self.baixador.pegar(u);
        let fontes = if todas_valem { Fontes::leve(&self.raiz, &pegar) } else { Fontes::abrir(&self.raiz, steam.as_deref(), &pegar) };
        let mut prontos = Vec::with_capacity(jogos.len());
        for (n, j) in jogos.iter().enumerate() {
            if !todas_valem { self.publicar(|e| e.ocupado = Some(format!("Montando as fichas: {} de {}", n + 1, jogos.len()))); }
            let e = edicao(&j.id);
            let ficha = Arc::new(preparo::preparar(j, e, &fontes));
            self.publicar(|x| { x.fichas.insert(j.id.clone(), ficha.clone()); });
            prontos.push(Pronto { jogo: j.clone(), ficha, escolhidas: e.artes.keys().cloned().collect() });
            crate::prioridade::ceder();
            /* UM PEDIDO NOVO PASSA NA FRENTE (abrir um jogo, desligar): o que já foi montado está
             * guardado no disco, e a volta seguinte continua de onde parou. */
            if let Ok(p) = self.rx.try_recv() {
                drop(fontes);
                self.publicar(|e| e.ocupado = None);
                self.atender(p);
                return false;
            }
        }
        drop(fontes);
        com_xbox(&self.raiz, &mut prontos);
        self.publicar(|e| e.ocupado = None);
        /* SUMIR DA BIBLIOTECA NÃO É SER APAGADO. Um HD externo desligado tira o jogo dela, e
         * os do Xbox e os ports chegam depois dos outros a cada abertura. Só sai da Steam o que
         * não está mais no disco, ou o que ficou dez minutos sem aparecer. */
        let aqui: BTreeSet<&str> = jogos.iter().map(|j| j.id.as_str()).collect();
        let faltando: Vec<String> = ids_do_livro(&Livro::ler(&self.raiz)).into_iter().filter(|id| !aqui.contains(id.as_str())).collect();
        self.ausentes.retain(|id, _| faltando.contains(id));
        for id in &faltando {
            let desde = *self.ausentes.entry(id.clone()).or_insert_with(Instant::now);
            let Some(p) = preparo::ler(&self.raiz, id).filter(|p| saiu(&p.jogo) == Some(false) || saiu(&p.jogo).is_none() && desde.elapsed() < CARENCIA) else { continue };
            prontos.push(Pronto { jogo: p.jogo.clone(), escolhidas: edicao(id).artes.keys().cloned().collect(), ficha: Arc::new(p) });
        }
        for p in &prontos { plano::gravar_obtidas(&self.raiz, p); }
        self.publicar(|e| {
            e.completos = prontos.iter().filter(|p| preparo::falta(&p.ficha).is_empty()).count();
            e.fichas = prontos.iter().map(|p| (p.jogo.id.clone(), p.ficha.clone())).collect();
        });
        self.prontos = prontos;
        self.sujo = false;
        true
    }

    /// Põe na Steam o que falta, se ela estiver fechada (ou se a pessoa deixou fechar).
    fn aplicar(&mut self) {
        let fechar = self.fechar.take();
        let ligado = self.ligado();
        let livro = Livro::ler(&self.raiz);
        if !ligado && livro.vazio() && self.zip.is_none() {
            self.publicar(|e| { e.falta_tirar = false; e.pendentes = 0; e.levados = 0; });
            if !livro.contas.is_empty() || self.raiz.join("cartuchos.json").is_file() { limpar(&self.raiz); }
            return;
        }
        // Sem a biblioteca, um plano tiraria todos os jogos da Steam.
        let com_jogos = !ligado || self.jogos.is_some();
        let Some(steam) = self.detectar() else {
            if fechar.is_some() { self.dizer("Não achei a Steam neste PC".into()); }
            return;
        };
        if ligado && !self.shell.is_file() {
            return self.publicar(|e| e.problema = Some("falta o vitrine_shell.exe na pasta do Matrix, e os atalhos não abririam".into()));
        }
        let lugar = Lugar { steam: &steam, raiz: &self.raiz, shell: &self.shell };
        let previsto = com_jogos.then(|| plano::planejar(&lugar, &self.prontos, &livro, &mut self.somas, !ligado));
        let ha_trabalho = previsto.as_ref().is_some_and(|p| !p.nada(&livro)) || self.zip.is_some();
        let mut feito = previsto;
        let mut esperando = false;
        if ha_trabalho {
            if fechar == Some(true) && crate::steam_loja::jogo_aberto_na_steam() {
                self.dizer("Feche antes o jogo que está aberto na Steam".into());
                return;
            }
            let zip = self.zip.take();
            // O plano é refeito com ela fechada: ao fechar, a Steam regrava os atalhos.
            let (raiz, shell, prontos, somas) = (&self.raiz, &self.shell, &self.prontos, &mut self.somas);
            let fez = crate::steam_overlay::com_steam_fechada(fechar == Some(true), || {
                let plugin = zip.as_ref().map(|(_, b)| plugin::instalar(&steam, b));
                let livro = Livro::ler(raiz);
                let p = com_jogos.then(|| plano::planejar(&Lugar { steam: &steam, raiz, shell }, prontos, &livro, somas, !ligado));
                let r = p.as_ref().map_or(Ok(()), |p| if p.nada(&livro) { Ok(()) } else { plano::executar(raiz, p, &livro) });
                (plugin, p, r)
            });
            match fez {
                None => { self.zip = zip; esperando = true; }
                Some((instalado, p, r)) => {
                    self.publicar(|e| e.plugin_pronto = None);
                    match instalado {
                        Some(Ok(v)) => self.dizer(format!("Steam Cartridges {v} instalado. Ligue-o nos plugins do Millennium, dentro da Steam")),
                        Some(Err(e)) => self.dizer(format!("Steam Cartridges: {e}")),
                        None => {}
                    }
                    if let Err(e) = &r { eprintln!("cartuchos: {e}"); }
                    if let (Ok(()), Some(p)) = (&r, &p) {
                        let n = p.mudaram.len();
                        if ligado && n > 0 { self.dizer(format!("{} {} na Steam", quantos(p.levados.len()), if p.levados.len() == 1 { "pronto" } else { "prontos" })); }
                        if !ligado { limpar(&self.raiz); self.dizer("Os jogos do Matrix saíram da Steam. O que era seu ficou como estava".into()); }
                    }
                    let problema = r.err().map(|e| format!("não consegui gravar ({e})"));
                    feito = p;
                    if let (Some(e), Some(p)) = (problema, &mut feito) { p.problemas.insert(0, e); }
                    self.detectar();
                }
            }
        }
        if let (Some(true | false), true) = (fechar, ha_trabalho && esperando) { self.dizer("A Steam está aberta. Isto entra quando ela fechar".into()); }
        else if fechar.is_some() && !ha_trabalho { self.dizer("A Steam já está em dia com o Matrix".into()); }
        self.publicar(|e| {
            e.falta_tirar = !ligado && esperando;
            if let Some(p) = feito {
                e.levados = p.levados.len();
                e.pendentes = if esperando && ligado { p.mudaram.len() } else { 0 };
                e.problema = p.problemas.into_iter().next();
            }
        });
    }
}

/// Quanto um jogo pode faltar na biblioteca antes de sair da Steam.
const CARENCIA: Duration = Duration::from_secs(600);

/// O jogo foi embora do disco? `None`: não dá para saber pelo alvo (outra loja, Xbox).
fn saiu(j: &Jogo) -> Option<bool> {
    if disco_fora(&j.alvo) { return Some(false); }
    crate::emulators::rom_of(&j.alvo).or_else(|| j.exe().map(Path::to_path_buf)).map(|e| !e.is_file()).filter(|foi| *foi)
}

fn ids_do_livro(l: &Livro) -> BTreeSet<String> { l.contas.values().flat_map(|c| c.atalhos.iter().filter(|(_, a)| !a.dispensado).map(|(id, _)| id.clone())).collect() }

/// O Matrix pôs jogos na Steam e ainda não os tirou?
pub fn ha_jogos_na_steam(raiz: &Path) -> bool { !ids_do_livro(&Livro::ler(raiz)).is_empty() }

/// O alvo fica num disco que não está ligado agora?
fn disco_fora(alvo: &str) -> bool {
    // O alvo de emulador é um código: quem fica no disco é o arquivo do jogo.
    let rom = crate::emulators::rom_of(alvo).map(|r| r.display().to_string());
    let alvo = rom.as_deref().unwrap_or(alvo);
    let b = alvo.as_bytes();
    // O alvo pode ter um prefixo antes do caminho ("xbox-jogar:C:\\…").
    let Some(i) = (0..b.len().saturating_sub(2)).find(|&i| b[i].is_ascii_alphabetic() && b[i + 1] == b':' && (b[i + 2] == b'\\' || b[i + 2] == b'/') && (i == 0 || !b[i - 1].is_ascii_alphanumeric())) else { return false };
    !Path::new(&format!("{}:\\", b[i] as char)).exists()
}

/// Depois de desfazer: as fichas montadas e as artes guardadas saem do disco. As cópias de
/// segurança e o que a pessoa editou ficam.
fn limpar(raiz: &Path) {
    let _ = std::fs::remove_file(raiz.join("cartuchos.json"));
    for e in std::fs::read_dir(raiz.join("cartuchos")).into_iter().flatten().flatten() {
        let nome = e.file_name().to_string_lossy().into_owned();
        if crate::cartuchos_abrir::id_valido(&nome) || nome == "originais" { let _ = std::fs::remove_dir_all(e.path()); }
    }
}

/// Um estado para as capturas de tela: ligado, com o plugin no lugar.
pub fn exemplo() -> Estado {
    Estado {
        ligado: true, levados: 24, completos: 22,
        deteccao: Deteccao { steam: Some("C:/Steam".into()), millennium: true, plugin: Some("0.8.9.2-beta".into()), ligado: true, boas_vindas: true },
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "cartuchos_testes.rs"]
mod testes;
