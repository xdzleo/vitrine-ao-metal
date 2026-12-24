//! As redes de amigos que não são a do Xbox (Steam, Ubisoft) e a junção delas com ele.
//!
//! UMA LISTA SÓ: os amigos, os pedidos, a busca e os convites das redes entram no mesmo retrato
//! dos do Xbox, e com isso os cinco temas, a conversa e os guias os mostram sem saber de onde
//! vieram. Quem é de fora leva o nome da rede no começo do id (`steam:`, `ubi:`), e é por ele que
//! cada pedido da tela vai para a rede certa.
use crate::{
    discord,
    xbox_social::{self, Comando, Convite, Pessoa},
};
use std::cell::RefCell;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub enum Pedido {
    /// A tela abriu.
    Abrir,
    /// A tela fechou: o que chegar volta a contar como não lido.
    Fechar,
    Entrar,
    Sair,
    /// Abre a conversa (marca como lida); vazio fecha a aberta.
    Conversa(String),
    /// Mostra a conversa sem marcar como lida.
    Espiar(String),
    Enviar { chave: String, texto: String },
    Buscar(String),
    Pedir(String),
    Aceitar(String),
    Recusar(String),
    /// Convida para o jogo aberto.
    Convidar(String),
}

/// O que uma rede mostra: o retrato da aba dela, e o que vai para as abas do Xbox.
#[derive(Clone, Default)]
pub struct Social {
    pub r: discord::Retrato,
    pub pedidos: Vec<Pessoa>,
    pub busca: Vec<Pessoa>,
    pub convites: Vec<Convite>,
}

/// Mensagem ou convite que acabou de chegar.
#[derive(Clone, Debug, PartialEq)]
pub struct Aviso {
    pub rede: &'static str,
    pub chave: String,
    pub quem: String,
    pub texto: String,
    pub convite: bool,
}

pub trait Rede {
    fn send(&self, p: Pedido);
    fn versao(&self) -> u64;
    fn social(&self) -> Social;
    fn aviso(&self) -> Option<Aviso>;
}

/// De que rede é um id de pessoa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qual { Xbox, Steam, Ubisoft }

pub fn qual(id: &str) -> Qual {
    if id.starts_with(crate::steam_amigos::PREFIXO) { Qual::Steam } else if id.starts_with(crate::ubi_social::PREFIXO) { Qual::Ubisoft } else { Qual::Xbox }
}

/// Só quem é do Xbox entra numa party e tem o cartão do perfil.
pub fn do_xbox(id: &str) -> bool { qual(id) == Qual::Xbox }

/// Uma mensagem maior que isto a rede da pessoa não aceita.
pub fn limite(id: &str) -> usize {
    match qual(id) { Qual::Steam => crate::steam_amigos::LIMITE_MENSAGEM, Qual::Ubisoft => crate::ubi_social::LIMITE_MENSAGEM, Qual::Xbox => xbox_social::LIMITE_MENSAGEM }
}

/* ------------------------------------------------------------------------ */
/* A junção                                                                  */
/* ------------------------------------------------------------------------ */

struct Dentro {
    xbox: xbox_social::Retrato,
    visto_xbox: u64,
    /// De quem é a conversa aberta, e a rede do último pedido: o recado dela vem primeiro.
    aberta: Qual,
    ultima: Qual,
}

/// O serviço de amigos inteiro, com a mesma porta do do Xbox (`send`, `poll`).
pub struct Redes {
    xbox: xbox_social::Servico,
    pub steam: Box<dyn Rede>,
    pub ubi: Box<dyn Rede>,
    dentro: RefCell<Dentro>,
}

impl Redes {
    pub fn start() -> Self {
        Self::com(xbox_social::Servico::start(), Box::new(crate::steam_amigos::Servico::start()), Box::new(crate::ubi_social::Servico::start()))
    }

    fn com(xbox: xbox_social::Servico, steam: Box<dyn Rede>, ubi: Box<dyn Rede>) -> Self {
        Self { xbox, steam, ubi, dentro: RefCell::new(Dentro { xbox: Default::default(), visto_xbox: 0, aberta: Qual::Xbox, ultima: Qual::Xbox }) }
    }

    /// Só nos testes: ninguém do outro lado do Xbox, os pedidos ficam em quem recebe.
    #[cfg(test)]
    pub fn mudo() -> (Self, mpsc::Receiver<Comando>) {
        let (xbox, fim) = xbox_social::Servico::mudo();
        (Self::com(xbox, Box::new(Muda), Box::new(Muda)), fim)
    }

    fn rede(&self, q: Qual) -> Option<&dyn Rede> {
        match q { Qual::Steam => Some(&*self.steam), Qual::Ubisoft => Some(&*self.ubi), Qual::Xbox => None }
    }

    /// A rede que mora numa aba da tela de amigos.
    pub fn da_aba(&self, aba: usize) -> Option<&dyn Rede> {
        match aba { xbox_social::ABA_STEAM => Some(&*self.steam), xbox_social::ABA_UBISOFT => Some(&*self.ubi), _ => None }
    }

    pub fn send(&self, comando: Comando) {
        let alvo = match &comando {
            Comando::Conversa(x) | Comando::Pedir(x) | Comando::Aceitar(x) | Comando::Recusar(x) | Comando::Enviar { xuid: x, .. } => Some(qual(x)),
            _ => None,
        };
        let mut d = self.dentro.borrow_mut();
        if let Some(q) = alvo { d.ultima = q; }
        match comando {
            Comando::Abrir | Comando::Fechar => {
                let abre = matches!(comando, Comando::Abrir);
                for r in [&self.steam, &self.ubi] {
                    if !abre { r.send(Pedido::Conversa(String::new())); }
                    r.send(if abre { Pedido::Abrir } else { Pedido::Fechar });
                }
                self.xbox.send(comando);
            }
            // A conversa é uma só: abrir numa rede fecha a que estava aberta na outra.
            Comando::Conversa(x) => {
                let q = qual(&x);
                let antes = std::mem::replace(&mut d.aberta, q);
                if antes != q { match self.rede(antes) { Some(r) => r.send(Pedido::Conversa(String::new())), None => self.xbox.send(Comando::Conversa(String::new())) } }
                match self.rede(q) { Some(r) => r.send(Pedido::Conversa(x)), None => self.xbox.send(Comando::Conversa(x)) }
            }
            // Um número é um código de amigo da Steam (gamertag nenhum começa por número).
            Comando::Buscar(t) => {
                let codigo = crate::steam_amigos::codigo_de_amigo(&t).is_some();
                d.ultima = if codigo { Qual::Steam } else { Qual::Xbox };
                self.steam.send(Pedido::Buscar(if codigo { t.clone() } else { String::new() }));
                self.ubi.send(Pedido::Buscar(if codigo { String::new() } else { t.clone() }));
                if !codigo { self.xbox.send(Comando::Buscar(t)); }
            }
            Comando::Enviar { xuid, texto } => match self.rede(qual(&xuid)) {
                Some(r) => r.send(Pedido::Enviar { chave: xuid, texto }),
                None => self.xbox.send(Comando::Enviar { xuid, texto }),
            },
            Comando::Pedir(x) => match self.rede(qual(&x)) { Some(r) => r.send(Pedido::Pedir(x)), None => self.xbox.send(Comando::Pedir(x)) },
            Comando::Aceitar(x) => match self.rede(qual(&x)) { Some(r) => r.send(Pedido::Aceitar(x)), None => self.xbox.send(Comando::Aceitar(x)) },
            Comando::Recusar(x) => match self.rede(qual(&x)) { Some(r) => r.send(Pedido::Recusar(x)), None => self.xbox.send(Comando::Recusar(x)) },
        }
    }

    /// Convida a pessoa para o jogo aberto, na rede dela.
    pub fn convidar(&self, id: &str) {
        self.dentro.borrow_mut().ultima = qual(id);
        if let Some(r) = self.rede(qual(id)) { r.send(Pedido::Convidar(id.into())); }
    }

    /// O retrato das três redes juntas, se alguma mudou desde `visto`.
    pub fn poll(&self, visto: &mut u64) -> Option<xbox_social::Retrato> {
        let mut d = self.dentro.borrow_mut();
        let mut v = d.visto_xbox;
        if let Some(r) = self.xbox.poll(&mut v) { d.xbox = r; d.visto_xbox = v; }
        // Cada número só sobe: a soma muda quando qualquer uma muda.
        let agora = d.visto_xbox + self.steam.versao() + self.ubi.versao();
        if agora == *visto { return None; }
        *visto = agora;
        Some(juntar(d.xbox.clone(), [(Qual::Steam, self.steam.social()), (Qual::Ubisoft, self.ubi.social())], d.aberta, d.ultima))
    }

    /// A próxima mensagem ou convite que chegou, de qualquer rede.
    pub fn aviso(&self) -> Option<Aviso> {
        self.xbox.aviso().or_else(|| self.steam.aviso()).or_else(|| self.ubi.aviso())
    }
}

fn juntar(mut r: xbox_social::Retrato, redes: [(Qual, Social); 2], aberta: Qual, ultima: Qual) -> xbox_social::Retrato {
    let mut avisos = vec![(Qual::Xbox, r.aviso.clone())];
    for (q, s) in redes {
        avisos.push((q, s.r.aviso.clone()));
        r.fotos += s.r.fotos;
        r.amigos.extend(s.r.lista);
        r.pedidos.extend(s.pedidos);
        r.busca.extend(s.busca);
        r.convites.extend(s.convites);
        if aberta == q {
            r.conversa_com = s.r.conversa_com;
            r.mensagens = s.r.mensagens;
            r.conversa_carregando = s.r.conversa_carregando;
            r.enviando = s.r.enviando;
        }
    }
    ordenar(&mut r.amigos);
    avisos.sort_by_key(|(q, _)| *q != ultima);
    r.aviso = avisos.into_iter().map(|(_, a)| a).find(|a| !a.is_empty()).unwrap_or_default();
    r
}

/* ------------------------------------------------------------------------ */
/* O que as redes dividem                                                    */
/* ------------------------------------------------------------------------ */

/// Um nome vindo de fora: sem controle nem marcas de direção (que viram o resto da linha), e curto.
pub fn limpo(t: &str) -> String {
    let marca = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    t.chars().filter(|c| !c.is_control() && !marca(*c)).take(120).collect::<String>().trim().to_string()
}

pub fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Segundos desde 1970 → "14:32" no fuso deste PC; de outro dia, "05/11 14:32".
pub fn hora(unix: u64) -> String {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::FileTimeToSystemTime};
    let t = unix.saturating_add(11_644_473_600).saturating_mul(10_000_000);
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let mut s = SYSTEMTIME::default();
    if unix == 0 || unsafe { FileTimeToSystemTime(&ft, &mut s) }.is_err() { return String::new(); }
    xbox_social::hora_local(&format!("{:04}-{:02}-{:02}T{:02}:{:02}", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute))
}

/// "agora há pouco", "há 5 min", "há 2 h", "há 3 dias".
pub fn ha_quanto(unix: u64) -> String {
    match agora().saturating_sub(unix) / 60 {
        0..=1 => "agora há pouco".into(),
        m @ 2..=59 => format!("há {m} min"),
        m @ 60..=1439 => format!("há {} h", m / 60),
        m if m < 2880 => "há 1 dia".into(),
        m => format!("há {} dias", m / 1440),
    }
}

/// Quem mandou mensagem primeiro, depois quem está online, os favoritos, e o nome.
pub fn ordenar(v: &mut [Pessoa]) {
    v.sort_by_cached_key(|p| (!p.nao_lida, !p.online, !p.favorito, p.gamertag.to_lowercase(), p.xuid.clone()));
}

/// O texto dentro de um endereço: o que não é letra, número ou `-_.+` vira `%XX`.
pub fn escapar(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.+".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Os módulos do QR, linha a linha, e o lado.
pub fn qr(texto: &str) -> Option<(Vec<bool>, usize)> {
    let q = qrcodegen::QrCode::encode_text(texto, qrcodegen::QrCodeEcc::Medium).ok()?;
    let n = q.size();
    Some(((0..n).flat_map(|y| (0..n).map(move |x| (x, y))).map(|(x, y)| q.get_module(x, y)).collect(), n as usize))
}

/// Põe o retrato à vista da tela. A conta das fotos é da linha que as baixa.
pub fn publicar(partilha: &Arc<Mutex<(u64, Social)>>, r: &mut Social) {
    let mut p = partilha.lock().unwrap_or_else(|e| e.into_inner());
    r.r.fotos = p.1.r.fotos;
    p.1 = r.clone();
    p.0 += 1;
    drop(p);
    crate::wake::notify();
}

/// As fotos vão para o cache dos ícones, numa linha à parte.
pub fn linha_das_fotos(partilha: Arc<Mutex<(u64, Social)>>) -> mpsc::Sender<Vec<String>> {
    let (tx, rx) = mpsc::channel::<Vec<String>>();
    let _ = std::thread::Builder::new().name("vitrine-redes-fotos".into()).spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        let raiz = crate::covers::Cache::icons().root().to_path_buf();
        while let Ok(mut lote) = rx.recv() {
            while let Ok(mais) = rx.try_recv() { lote.extend(mais); }
            for parte in lote.chunks(24) {
                rt.block_on(crate::covers::fetch_and_store(parte, raiz.clone(), crate::covers::ICON_SIDE, crate::covers::ICON_SIDE, |_, _| {}));
                let mut p = partilha.lock().unwrap_or_else(|e| e.into_inner());
                p.1.r.fotos += 1;
                p.0 += 1;
                drop(p);
                crate::wake::notify();
            }
        }
    });
    tx
}

#[cfg(test)]
pub struct Muda;
#[cfg(test)]
impl Rede for Muda {
    fn send(&self, _: Pedido) {}
    fn versao(&self) -> u64 { 0 }
    fn social(&self) -> Social { Social::default() }
    fn aviso(&self) -> Option<Aviso> { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xbox_social::Mensagem;
    use std::{cell::Cell, rc::Rc};

    fn p(id: &str, nome: &str, online: bool) -> Pessoa { Pessoa { xuid: id.into(), gamertag: nome.into(), online, ..Default::default() } }

    /// Guarda os pedidos, e responde com o que o teste põe.
    #[derive(Default, Clone)]
    struct Falsa { pedidos: Rc<RefCell<Vec<String>>>, social: Rc<RefCell<Social>>, v: Rc<Cell<u64>> }
    impl Rede for Falsa {
        fn send(&self, p: Pedido) {
            self.pedidos.borrow_mut().push(match p {
                Pedido::Conversa(c) => format!("conversa {c}"), Pedido::Enviar { chave, texto } => format!("enviar {chave} {texto}"),
                Pedido::Buscar(t) => format!("buscar {t}"), Pedido::Convidar(c) => format!("convidar {c}"), Pedido::Aceitar(c) => format!("aceitar {c}"),
                Pedido::Abrir => "abrir".into(), Pedido::Fechar => "fechar".into(), _ => "outro".into(),
            });
        }
        fn versao(&self) -> u64 { self.v.get() }
        fn social(&self) -> Social { self.social.borrow().clone() }
        fn aviso(&self) -> Option<Aviso> { None }
    }

    #[test]
    fn cada_pedido_vai_para_a_rede_da_pessoa() {
        let (xbox, fim) = xbox_social::Servico::mudo();
        let (steam, ubi) = (Falsa::default(), Falsa::default());
        let r = Redes::com(xbox, Box::new(steam.clone()), Box::new(ubi.clone()));
        r.send(Comando::Conversa("2533".into()));
        assert!(matches!(fim.try_recv(), Ok(Comando::Conversa(x)) if x == "2533"));
        assert!(steam.pedidos.borrow().is_empty());
        // Abrir na Steam fecha a do Xbox, e voltar fecha a da Steam.
        r.send(Comando::Conversa("steam:7".into()));
        assert!(matches!(fim.try_recv(), Ok(Comando::Conversa(x)) if x.is_empty()));
        r.send(Comando::Enviar { xuid: "steam:7".into(), texto: "oi".into() });
        r.convidar("steam:7");
        r.send(Comando::Conversa("2533".into()));
        assert_eq!(*steam.pedidos.borrow(), ["conversa steam:7", "enviar steam:7 oi", "convidar steam:7", "conversa "]);
        assert!(matches!(fim.try_recv(), Ok(Comando::Conversa(x)) if x == "2533"));
        assert!(fim.try_recv().is_err(), "a mensagem da Steam nunca chega ao Xbox");
        // O código de amigo é só da Steam; um nome, das outras duas.
        steam.pedidos.borrow_mut().clear();
        r.send(Comando::Buscar("123456789".into()));
        assert!(fim.try_recv().is_err());
        assert_eq!(*steam.pedidos.borrow(), ["buscar 123456789"]);
        r.send(Comando::Buscar("Ana Turbo".into()));
        assert!(matches!(fim.try_recv(), Ok(Comando::Buscar(_))));
        assert_eq!(ubi.pedidos.borrow().last().unwrap(), "buscar Ana Turbo");
    }

    #[test]
    fn as_redes_viram_uma_lista_so() {
        let (xbox, _fim) = xbox_social::Servico::mudo();
        let steam = Falsa::default();
        let r = Redes::com(xbox, Box::new(steam.clone()), Box::new(Muda));
        let mut visto = 0;
        assert!(r.poll(&mut visto).is_none());
        *steam.social.borrow_mut() = Social {
            r: discord::Retrato { lista: vec![p("steam:1", "Zé", true), p("steam:2", "Bia", false)], conversa_com: "steam:1".into(), mensagens: vec![Mensagem::default()], aviso: "da steam".into(), ..Default::default() },
            pedidos: vec![p("steam:3", "Caio", false)], ..Default::default()
        };
        steam.v.set(1);
        let v = r.poll(&mut visto).unwrap();
        assert_eq!(v.amigos.iter().map(|a| a.gamertag.as_str()).collect::<Vec<_>>(), ["Zé", "Bia"]);
        assert_eq!(v.pedidos.len(), 1);
        assert!(v.conversa_com.is_empty(), "a conversa espiada na aba da Steam não aparece na dos amigos");
        r.send(Comando::Conversa("steam:1".into()));
        steam.v.set(2);
        let v = r.poll(&mut visto).unwrap();
        assert_eq!((v.conversa_com.as_str(), v.mensagens.len(), v.aviso.as_str()), ("steam:1", 1, "da steam"));
        assert!(r.poll(&mut visto).is_none());
    }

    #[test]
    fn a_lista_poe_quem_chamou_na_frente() {
        let mut v = vec![p("1", "zeca", true), p("2", "Ana", false), Pessoa { nao_lida: true, ..p("3", "Rui", false) }, p("4", "Bia", true)];
        ordenar(&mut v);
        assert_eq!(v.iter().map(|x| x.xuid.as_str()).collect::<Vec<_>>(), ["3", "4", "1", "2"]);
    }

    #[test]
    fn textos_de_fora_nao_estragam_a_tela() {
        assert_eq!(limpo("Ana\u{202e}\n Turbo\u{200b} "), "Ana Turbo");
        assert_eq!(limpo(&"x".repeat(500)).len(), 120);
        assert_eq!(escapar("+connect 1.2.3.4:27015;quit"), "+connect%201.2.3.4%3A27015%3Bquit");
        assert_eq!(ha_quanto(agora() - 7300), "há 2 h");
        assert_eq!(hora(0), "");
        assert!(hora(agora()).contains(':') && hora(1_700_000_000).contains('/'));
        assert!(qr("https://s.team/q/1/2").is_some_and(|(v, n)| v.len() == n * n));
    }
}
