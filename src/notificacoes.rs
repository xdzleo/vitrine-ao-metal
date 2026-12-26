//! As notificações do Windows: mensagem (WhatsApp, Xbox, Steam, Ubisoft) e chamada quando a Vitrine
//! não está na frente (num jogo, por exemplo).
//!
//! UM APP SEM PACOTE PRECISA DE UM AUMID REGISTRADO para o Windows aceitar a
//! notificação: a chave `HKCU\Software\Classes\AppUserModelId\<id>` com o nome e o
//! ícone. Nada de atalho no Menu Iniciar, nada de administrador.
//!
//! OS BOTÕES ("Atender", "Recusar") voltam pelo evento `Activated` da própria
//! notificação, enquanto a Vitrine está aberta — sem protocolo nem ativador COM.
//! A notificação de chamada fica guardada para sumir quando a chamada é atendida
//! ou acaba por outro caminho.
use std::sync::mpsc;
use windows::core::{Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager, ToastNotifier};

const AUMID: &str = "Vitrine.Console";

/// Um aviso de jogo: o fim (ou a falha) de um download, de uma extração, de uma instalação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeJogo {
    pub titulo: String,
    pub texto: String,
}

/// Os que ainda não foram mostrados. Quem termina o trabalho é outra thread; quem mostra é o
/// laço da janela, também com ela escondida.
static DE_JOGOS: std::sync::Mutex<Vec<DeJogo>> = std::sync::Mutex::new(Vec::new());

/// Pede um aviso de jogo, de qualquer thread.
pub fn de_jogo(titulo: &str, texto: &str) {
    #[cfg(test)]
    PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).push(DeJogo { titulo: titulo.into(), texto: texto.into() });
    DE_JOGOS.lock().unwrap_or_else(|e| e.into_inner()).push(DeJogo { titulo: titulo.into(), texto: texto.into() });
    crate::wake::notify();
}

/// Tudo o que já foi pedido, para os testes: a lista de cima é uma só e quem lê a esvazia.
#[cfg(test)]
static PEDIDOS: std::sync::Mutex<Vec<DeJogo>> = std::sync::Mutex::new(Vec::new());

/// Os títulos dos avisos que falaram de `jogo`, na ordem.
#[cfg(test)]
pub fn pedidos_de(jogo: &str) -> Vec<String> {
    PEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|a| a.texto.starts_with(jogo)).map(|a| a.titulo.clone()).collect()
}

/// Os avisos pedidos desde a última vez, na ordem.
pub fn dos_jogos() -> Vec<DeJogo> {
    std::mem::take(&mut *DE_JOGOS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// O que a pessoa apertou numa notificação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clique {
    /// O corpo da notificação (de mensagem, a conversa).
    Abrir(String),
    Atender,
    Recusar,
    /// Um aviso sem conversa: só traz a Vitrine para a frente.
    Vitrine,
    /// Um pedido de acesso a este PC: abre a página do jogo remoto.
    JogoRemoto,
    /// Um aviso de download ou instalação: abre Downloads.
    Downloads,
}

pub struct Avisos {
    notificador: std::cell::OnceCell<Option<ToastNotifier>>,
    tx: mpsc::Sender<Clique>,
    rx: mpsc::Receiver<Clique>,
    chamada: Option<ToastNotification>,
}

/// `&`, `<`, `>`, `"` e `'` fora do XML; controles viram espaço.
fn xml(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&apos;"),
            c if c.is_control() && c != '\n' => s.push(' '),
            c => s.push(c),
        }
    }
    s
}

fn registrar() -> bool {
    use windows::Win32::System::Registry::*;
    let icone = crate::emulators::directory().join("notificacao.ico");
    if !icone.exists() {
        let _ = std::fs::create_dir_all(crate::emulators::directory());
        let _ = std::fs::write(&icone, include_bytes!("../assets/console/app.ico"));
    }
    unsafe {
        let mut chave = HKEY::default();
        let caminho = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{AUMID}"));
        if RegCreateKeyExW(HKEY_CURRENT_USER, &caminho, 0, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut chave, None).is_err() {
            return false;
        }
        let gravar = |nome: &str, valor: &str| {
            let v: Vec<u16> = valor.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
            let _ = RegSetValueExW(chave, &HSTRING::from(nome), 0, REG_SZ, Some(bytes));
        };
        gravar("DisplayName", "Matrix");
        gravar("IconUri", &icone.to_string_lossy());
        let _ = RegCloseKey(chave);
    }
    true
}

impl Avisos {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { notificador: Default::default(), tx, rx, chamada: None }
    }

    /// Registrar o programa e pedir o notificador custa uns 6 ms: na primeira notificação, e não
    /// na abertura.
    fn notificador(&self) -> Option<&ToastNotifier> {
        self.notificador.get_or_init(|| registrar().then(|| ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)).ok()).flatten()).as_ref()
    }

    /// O próximo clique numa notificação, se houve.
    pub fn clique(&self) -> Option<Clique> {
        self.rx.try_recv().ok()
    }

    fn mostrar(&self, corpo: &str, tag: &str) -> Option<ToastNotification> {
        let notificador = self.notificador()?;
        let doc = XmlDocument::new().ok()?;
        doc.LoadXml(&HSTRING::from(corpo)).ok()?;
        let toast = ToastNotification::CreateToastNotification(&doc).ok()?;
        if !tag.is_empty() {
            let _ = toast.SetTag(&HSTRING::from(tag));
            let _ = toast.SetGroup(&HSTRING::from("whatsapp"));
        }
        // O cartão na tela é o da própria Vitrine (ver `jogo`): esta fica só na central.
        if tag.starts_with("jogo") {
            let _ = toast.SetSuppressPopup(true);
        }
        let tx = self.tx.clone();
        let _ = toast.Activated(&TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(move |_, args| {
            let argumento = args
                .as_ref()
                .and_then(|a| a.cast::<ToastActivatedEventArgs>().ok())
                .and_then(|a| a.Arguments().ok())
                .map(|s| s.to_string())
                .unwrap_or_default();
            let clique = match argumento.as_str() {
                "atender" => Clique::Atender,
                "recusar" => Clique::Recusar,
                "vitrine" => Clique::Vitrine,
                "remoto" => Clique::JogoRemoto,
                "downloads" => Clique::Downloads,
                outro => Clique::Abrir(outro.strip_prefix("abrir:").unwrap_or("").to_string()),
            };
            let _ = tx.send(clique);
            crate::wake::notify();
            Ok(())
        }));
        notificador.Show(&toast).ok()?;
        Some(toast)
    }

    /// Mensagem nova: quem e o começo do texto. Uma por conversa (a nova troca a velha).
    /// `rede` é o serviço de onde ela vem, escrito embaixo.
    pub fn mensagem(&self, rede: &str, chave: &str, quem: &str, texto: &str) {
        let tag: String = chave.chars().filter(|c| c.is_ascii_alphanumeric()).take(60).collect();
        let corpo = format!(
            "<toast launch=\"abrir:{}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text><text placement=\"attribution\">{}</text></binding></visual></toast>",
            xml(chave),
            xml(quem),
            xml(&texto.chars().take(200).collect::<String>()),
            xml(rede)
        );
        let _ = self.mostrar(&corpo, &tag);
    }

    /// Bateria fraca de um aparelho sem fio. Uma por vez: a nova troca a velha.
    pub fn bateria(&self, titulo: &str, texto: &str) {
        let corpo = format!(
            "<toast launch=\"vitrine\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
            xml(titulo),
            xml(texto)
        );
        let _ = self.mostrar(&corpo, "bateria");
    }

    /// O fim de um download, de uma extração ou de uma instalação, guardado na central do
    /// Windows. Sem cartão: quem aparece por cima do jogo é a janela da própria Vitrine, que
    /// não depende de as notificações do Windows estarem ligadas.
    pub fn jogo(&self, titulo: &str, texto: &str) {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let corpo = format!(
            "<toast launch=\"downloads\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>",
            xml(titulo),
            xml(texto)
        );
        // Uma tag por aviso: com a mesma, o segundo jogo apagava o primeiro.
        let _ = self.mostrar(&corpo, &format!("jogo{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    }

    /// Alguém quer entrar neste PC, entrou, ou a transmissão caiu. O pedido fica mais tempo na
    /// tela: tem hora para ser respondido.
    pub fn jogo_remoto(&self, titulo: &str, texto: &str, pedido: bool) {
        let corpo = format!(
            "<toast launch=\"remoto\"{}><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
            if pedido { " duration=\"long\"" } else { "" },
            xml(titulo),
            xml(texto)
        );
        let _ = self.mostrar(&corpo, "remoto");
    }

    /// Chamada chegando, com Atender e Recusar. Sem som: o toque é da própria Vitrine.
    pub fn chamada(&mut self, quem: &str, grupo: bool) {
        self.fim_da_chamada();
        let titulo = if grupo { "Chamada de voz em grupo" } else { "Chamada de voz do WhatsApp" };
        let corpo = format!(
            "<toast scenario=\"incomingCall\" launch=\"abrir:\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><actions><action content=\"Atender\" arguments=\"atender\" activationType=\"foreground\"/><action content=\"Recusar\" arguments=\"recusar\" activationType=\"foreground\"/></actions><audio silent=\"true\"/></toast>",
            xml(titulo),
            xml(quem)
        );
        self.chamada = self.mostrar(&corpo, "chamada");
    }

    /// Chamada perdida: fica na central de notificações.
    pub fn perdida(&mut self, quem: &str) {
        self.fim_da_chamada();
        let corpo = format!(
            "<toast launch=\"abrir:\"><visual><binding template=\"ToastGeneric\"><text>Chamada perdida</text><text>{}</text><text placement=\"attribution\">WhatsApp</text></binding></visual></toast>",
            xml(quem)
        );
        let _ = self.mostrar(&corpo, "perdida");
    }

    /// Tira a notificação da chamada (atendida, recusada ou encerrada).
    pub fn fim_da_chamada(&mut self) {
        if let (Some(n), Some(t)) = (self.notificador.get().and_then(|n| n.as_ref()), self.chamada.take()) {
            let _ = n.Hide(&t);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn xml_escapa_o_que_quebraria_a_notificacao() {
        assert_eq!(super::xml("Tom & <Jerry> \"oi\""), "Tom &amp; &lt;Jerry&gt; &quot;oi&quot;");
    }
}
