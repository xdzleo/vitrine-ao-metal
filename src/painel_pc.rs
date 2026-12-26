//! O GERENCIADOR DE TAREFAS E OS APPS, na troca de aplicativo (o botão Xbox/PS segurado):
//! as duas telas que faltavam para usar o PC só pelo controle.
//!
//! * GERENCIADOR DE TAREFAS: os programas abertos, agrupados como no do Windows (quarenta
//!   `chrome.exe` são uma linha), com CPU e memória, e encerrar o que travou. Os dados são os
//!   mesmos do gerenciador do celular (`processos`), lidos de novo a cada 2 s enquanto a tela
//!   está aberta. Os do Windows e do Tungsten não se encerram (`processos::protegido`).
//! * APPS: tudo o que o "Todos os aplicativos" do Menu Iniciar mostra (a pasta
//!   `shell:AppsFolder`, que já junta os programas comuns e os da Loja), em ordem
//!   alfabética. O A abre pelo Explorer, sem herdar o administrador do Tungsten.
//!
//! Nada disso roda na thread da tela: ler os processos abre cada um, e o primeiro ícone de
//! um programa custa a extração dele. A tela recebe as listas prontas.
use std::sync::mpsc::{self, Receiver, Sender};

pub use crate::processos::{Programa, Resumo};

/// Um app do Menu Iniciar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub nome: String,
    /// O nome dele dentro de `shell:AppsFolder` (o AUMID de um app da Loja, ou o caminho).
    pub id: String,
    /// A chave do ícone no cache de ícones (a mesma forma da troca de aplicativo).
    pub icone: String,
    /// A fatia do ícone na placa, ou -1 enquanto não subiu.
    pub slot: i32,
}

impl App {
    /// O endereço que o Explorer abre.
    pub fn endereco(&self) -> String {
        format!("shell:AppsFolder\\{}", self.id)
    }
    /// O executável, quando o nome do app é o caminho dele; vazio num app da Loja (ou quando o
    /// caminho vem com a pasta em código), e aí vale a primeira janela que aparecer.
    pub fn exe(&self) -> String {
        let id = self.id.to_lowercase();
        if id.ends_with(".exe") && id.as_bytes().get(1) == Some(&b':') { id } else { String::new() }
    }
}

/// O que a tela pede.
enum Pedido {
    Tarefas,
    Apps,
    Encerrar { nome: String, exe: String, pids: Vec<u32> },
}

/// O que volta para a tela.
pub enum Chegou {
    Tarefas(Resumo),
    Apps(Vec<App>),
    /// Encerrar deu certo (ou não): a frase para a tela.
    Encerrado(String),
    /// Ícones novos no cache: a tela pede as fatias de novo.
    Icones,
}

pub struct Servico {
    tx: Sender<Pedido>,
    rx: Receiver<Chegou>,
}

/// O estado das duas telas.
#[derive(Default)]
pub struct Tela {
    pub resumo: Resumo,
    /// A fatia do ícone de cada programa, pelo caminho (`chave_do_exe`).
    pub icones: std::collections::HashMap<String, i32>,
    pub apps: Vec<App>,
    /// A primeira leitura ainda não chegou.
    pub carregando: bool,
    /// O resultado do último encerrar.
    pub mensagem: String,
    /// Quando os processos foram pedidos pela última vez.
    pub pedido_em: Option<std::time::Instant>,
}

/// Quantas linhas a página do PC aberta agora tem (a navegação para na última).
pub fn linhas(ui: &crate::layout::UiState) -> usize {
    match ui.console.page {
        crate::console_model::Page::Tarefas => ui.pc.resumo.programas.len(),
        crate::console_model::Page::Apps => ui.pc.apps.len(),
        crate::console_model::Page::Dlss5 | crate::console_model::Page::Guardados => crate::dlss5::pagina(ui).2.linhas.len(),
        _ => 0,
    }
}

/// A ORDEM DA TELA NÃO PULA: a lista do Windows vem pela CPU, e a cada 2 s as linhas
/// trocavam de lugar debaixo do foco. Aplicativos primeiro, depois em segundo plano, cada
/// grupo em ordem alfabética; os números mudam no lugar.
pub fn ordem_da_tela(r: &mut Resumo) {
    let chave = |p: &Programa| (!p.app, p.nome.chars().map(crate::sources::sem_acento).flat_map(char::to_lowercase).collect::<String>());
    r.programas.sort_by_cached_key(chave);
}

/// A chave de cache do ícone de um executável (a da troca de aplicativo).
pub fn chave_do_exe(caminho: &str) -> String {
    if caminho.is_empty() { String::new() } else { format!("app-icone:{}", caminho.to_lowercase()) }
}

impl Servico {
    pub fn iniciar() -> Servico {
        let (tx, pedidos) = mpsc::channel::<Pedido>();
        let (saida, rx) = mpsc::channel::<Chegou>();
        let _ = std::thread::Builder::new().name("vitrine-painel-pc".into()).spawn(move || {
            crate::covers::init_com();
            for pedido in pedidos {
                match pedido {
                    Pedido::Tarefas => {
                        let r = crate::processos::resumo();
                        let chaves: Vec<String> = r.programas.iter().map(|p| chave_do_exe(&p.caminho)).filter(|c| !c.is_empty()).collect();
                        let _ = saida.send(Chegou::Tarefas(r));
                        crate::wake::notify();
                        if crate::alternar::preparar_icones(&chaves) > 0 {
                            let _ = saida.send(Chegou::Icones);
                            crate::wake::notify();
                        }
                    }
                    Pedido::Apps => {
                        let apps = unsafe { listar_apps() };
                        let chaves: Vec<String> = apps.iter().map(|a| a.icone.clone()).collect();
                        let _ = saida.send(Chegou::Apps(apps));
                        crate::wake::notify();
                        if crate::alternar::preparar_icones(&chaves) > 0 {
                            let _ = saida.send(Chegou::Icones);
                            crate::wake::notify();
                        }
                    }
                    Pedido::Encerrar { nome, exe, pids } => {
                        let frase = match crate::processos::encerrar(&exe, &pids) {
                            Ok((n, 0)) => format!("{nome} encerrado{}", if n > 1 { format!(" ({n} processos)") } else { String::new() }),
                            Ok((n, falhas)) => format!("{nome}: {n} encerrados, {falhas} não deixaram"),
                            Err(e) => e,
                        };
                        let _ = saida.send(Chegou::Encerrado(frase));
                        // A lista nova já sem ele (o Windows leva um instante para soltar o processo).
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        let _ = saida.send(Chegou::Tarefas(crate::processos::resumo()));
                        crate::wake::notify();
                    }
                }
            }
        });
        Servico { tx, rx }
    }

    pub fn tarefas(&self) {
        let _ = self.tx.send(Pedido::Tarefas);
    }

    pub fn apps(&self) {
        let _ = self.tx.send(Pedido::Apps);
    }

    pub fn encerrar(&self, p: &Programa) {
        let _ = self.tx.send(Pedido::Encerrar { nome: p.nome.clone(), exe: p.exe.clone(), pids: p.pids.clone() });
    }

    pub fn chegou(&self) -> Vec<Chegou> {
        self.rx.try_iter().collect()
    }
}

/// Não é app de abrir: desinstaladores, manuais, "leia-me" e páginas da web que os
/// instaladores põem no Menu Iniciar.
pub fn e_lixo(nome: &str, id: &str) -> bool {
    let n = nome.to_lowercase();
    let i = id.to_lowercase();
    const PALAVRAS: &[&str] = &["uninstall", "desinstal", "remover ", "readme", "read me", "leia-me", "leiame", "manual", "documentation", "documentação", "help", "ajuda", "license", "licença", "release notes", "changelog", "website", "site da web"];
    PALAVRAS.iter().any(|p| n.contains(p))
        || [".url", ".txt", ".pdf", ".htm", ".html", ".chm", ".rtf", ".ini"].iter().any(|e| i.ends_with(e))
        || i.starts_with("http://") || i.starts_with("https://")
}

/// Tudo o que o "Todos os aplicativos" do Menu Iniciar mostra, em ordem alfabética.
unsafe fn listar_apps() -> Vec<App> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::*;
    let mut apps = Vec::new();
    let Ok(pasta) = SHGetKnownFolderItem::<_, IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return apps };
    let Ok(lista) = pasta.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return apps };
    let texto = |p: windows::core::PWSTR| -> String {
        if p.is_null() { return String::new(); }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    };
    loop {
        let mut um = [None];
        let mut n = 0u32;
        if lista.Next(&mut um, Some(&mut n)).is_err() || n == 0 { break; }
        let Some(item) = um[0].take() else { break };
        let nome = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(texto).unwrap_or_default();
        let id = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(texto).unwrap_or_default();
        if nome.trim().is_empty() || id.is_empty() || e_lixo(&nome, &id) { continue; }
        apps.push(App { icone: format!("app-icone:shell:AppsFolder\\{id}"), nome: nome.trim().to_string(), id, slot: -1 });
    }
    ordenar(&mut apps);
    apps
}

/// Alfabética sem diferença de maiúsculas e acentos, e sem nomes repetidos (o mesmo app
/// instalado para a conta e para o PC aparece duas vezes na pasta).
pub fn ordenar(apps: &mut Vec<App>) {
    let chave = |a: &App| a.nome.chars().map(crate::sources::sem_acento).flat_map(char::to_lowercase).collect::<String>();
    apps.sort_by_cached_key(chave);
    apps.dedup_by(|a, b| chave(a) == chave(b));
}

/// "1,5 GB", "820 MB".
pub fn memoria(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else {
        format!("{} MB", mb.round() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_menu_iniciar_sem_desinstaladores_nem_manuais() {
        assert!(e_lixo("Uninstall Steam", r"C:\Program Files (x86)\Steam\uninstall.exe"));
        assert!(e_lixo("Desinstalar o Tungsten", "x"));
        assert!(e_lixo("Leia-me", r"C:\jogo\leia-me.txt"));
        assert!(e_lixo("Site do jogo", "https://exemplo.com"));
        assert!(!e_lixo("Steam", r"C:\Program Files (x86)\Steam\steam.exe"));
        assert!(!e_lixo("Spotify", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
        assert!(!e_lixo("Firefox", "308046B0AF4A39CB"));
    }

    #[test]
    fn apps_em_ordem_e_sem_repetidos() {
        let app = |n: &str| App { nome: n.into(), id: n.into(), ..Default::default() };
        let mut v = vec![app("firefox"), app("Árvore"), app("Discord"), app("Firefox"), app("bloco de notas")];
        ordenar(&mut v);
        assert_eq!(v.iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(), ["Árvore", "bloco de notas", "Discord", "firefox"]);
        assert_eq!(App { id: "Spotify!App".into(), ..Default::default() }.endereco(), r"shell:AppsFolder\Spotify!App");
    }

    #[test]
    fn a_lista_de_tarefas_nao_pula() {
        let p = |nome: &str, app: bool, cpu: f32| Programa { nome: nome.into(), exe: format!("{nome}.exe"), app, cpu, ..Default::default() };
        let mut r = Resumo { programas: vec![p("zeta", false, 90.), p("Chrome", true, 1.), p("Árvore", true, 50.), p("bloco", false, 0.)], ..Default::default() };
        ordem_da_tela(&mut r);
        assert_eq!(r.programas.iter().map(|p| p.nome.as_str()).collect::<Vec<_>>(), ["Árvore", "Chrome", "bloco", "zeta"]);
    }

    #[test]
    fn memoria_legivel() {
        assert_eq!(memoria(820 * 1024 * 1024), "820 MB");
        assert_eq!(memoria(1536 * 1024 * 1024), "1,5 GB");
    }

    /// Os apps desta máquina. SÓ LÊ.
    #[test]
    #[ignore = "lê o Menu Iniciar desta máquina"]
    fn apps_desta_maquina() {
        crate::covers::init_com();
        let apps = unsafe { listar_apps() };
        println!("{} apps", apps.len());
        for a in apps.iter().take(60) {
            println!("  {} -> {}", a.nome, a.id);
        }
        assert!(!apps.is_empty());
    }
}
