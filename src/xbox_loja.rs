//! Os jogos da Microsoft Store e do Game Pass, baixados pela Vitrine.
//!
//! O DOWNLOAD É DO WINDOWS. O jogo é pedido à Loja do Windows, que o baixa e instala como o app
//! Xbox: o pacote chega cifrado, fica cifrado no disco e abre com a licença da conta (ver
//! `loja_windows`). O `xodus-cli` (portado para Windows em `native/nexus-backend`) cuida do
//! resto: as contas Microsoft e a lista de direitos delas (comprados e Game Pass).
//!
//! SEM A CONTA NO WINDOWS há a reserva, só quando a Loja recusa e a pessoa a escolhe: o mesmo
//! `xodus-cli` baixa com o login do Tungsten e deixa o jogo descriptografado numa pasta comum (ver
//! `baixar_direto`). Não serve para jogo com anti-cheat. Os baixados assim, agora ou em versões
//! antigas, abrem por ele até a instalação oficial tomar o lugar.
//!
//! UM PROCESSO POR PEDIDO, escondido, falando JSON. Os tokens ficam no Gerenciador de
//! Credenciais do Windows, do lado do `xodus-cli`: a Vitrine nunca os vê.

use std::collections::HashMap;
use std::io::{BufRead, Write};
pub use crate::loja_windows::Pedido;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};

/// O alvo de um jogo da Microsoft Store que ainda não está neste PC.
pub const PREFIXO: &str = "xbox-loja:";
/// O alvo de sessão de um jogo da conta já preparado: o executável descriptografado,
/// aberto pelo `xodus-service --jogar`, que liga a ponte do `xgameruntime.dll`.
pub const JOGAR: &str = "xbox-jogar:";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MERCADO: &str = "BR";

/// Um jogo da conta: comprado ou do Game Pass.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Produto {
    pub id: String,
    pub titulo: String,
    /// A arte em retrato do catálogo, que é também a chave da capa.
    pub capa: String,
    pub game_pass: bool,
    /// A conta da loja que tem o jogo (a biblioteca junta todas).
    pub conta: String,
    /// A família do pacote de PC (`Microsoft.Fairlightbasegame_8wekyb3d8bbwe`): é por ela
    /// que se sabe se a Loja do Windows já instalou o jogo (ver `loja_windows`).
    pub familia: String,
}

/// Onde um download está.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Andamento {
    pub pct: f32,
    pub etapa: String,
    pub bytes_por_segundo: u64,
    pub pausado: bool,
    /// `Some(Ok(pasta))` no disco; `Some(Err(motivo))`; `None` andando.
    pub fim: Option<Result<PathBuf, String>>,
    /// Pelo caminho sem a conta no Windows, e não pela Loja.
    pub direto: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    /// A conta da Microsoft Store, quando entrou.
    pub conta: Option<String>,
    /// As contas da loja guardadas para alternar (inclui a ativa).
    pub contas: Vec<String>,
    pub ocupado: bool,
    pub aviso: String,
    pub produtos: Vec<Produto>,
    pub downloads: HashMap<String, Andamento>,
    /// O último jogo pronto para abrir: (pedido, id do produto, executável). A tela
    /// entrega à sessão de jogo, que cuida da janela, da presença e do fim.
    pub jogar: Option<(u64, String, PathBuf)>,
    /// Os jogos instalados que têm versão mais nova na loja: id → (instalada, nova).
    pub atualizacoes: HashMap<String, (String, String)>,
    /// Os que a Loja do Windows recusou pela conta: id → dá para baixar sem ela.
    pub sem_conta: HashMap<String, bool>,
}

pub enum Comando {
    Estado,
    Entrar,
    /// Tira uma conta da loja; os jogos dela saem da biblioteca. As contas entram na loja
    /// sozinhas: toda conta Xbox guardada (Ajustes › Xbox › Adicionar conta Xbox) vale também
    /// como conta da loja (ver `estado`).
    RemoverConta(String),
    Biblioteca,
    /// Confere, para cada (id, pasta) instalado, se a loja tem versão mais nova.
    Atualizacoes(Vec<(String, PathBuf)>),
    /// Pede o jogo (ou a versão nova dele) à Loja do Windows, como o app Xbox: o pacote chega
    /// cifrado e fica cifrado no disco (ver `loja_windows`). É sempre o primeiro caminho.
    Baixar { id: String, familia: String, pedido: Pedido },
    /// Baixa (ou atualiza) sem a conta na Loja do Windows (ver `baixar_direto`).
    BaixarDireto { id: String, titulo: String, pasta: PathBuf },
    Pausar(String, bool),
    /// Para o download e esquece a linha (o que já baixou fica, e retoma depois).
    Cancelar(String),
    /// Some com a linha de um download que terminou ou falhou.
    Esquecer(String),
    /// Para o download, se houver, e apaga a pasta do jogo.
    Apagar { id: String, titulo: String },
    /// Descriptografa e prepara o jogo baixado; o resultado volta em `Retrato::jogar`.
    Jogar { id: String, titulo: String },
}

/// A pasta onde a Vitrine põe os jogos (a mesma dos downloads).
pub fn pasta_de_jogos() -> PathBuf {
    let raiz = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Vitrine");
    let prefs = crate::download::Prefs::ler(&raiz);
    if prefs.pasta.trim().is_empty() { raiz.join("Jogos") } else { PathBuf::from(prefs.pasta.trim()) }
}

/// A pasta de um jogo da conta: na pasta de jogos de agora ou, se ele foi baixado antes de
/// uma troca de pasta, na de antes. Sem isto, trocar C: por D: em Downloads fazia todo jogo
/// da conta já baixado voltar a dizer "Baixar", inteiro no disco.
pub fn pasta_do_jogo(titulo: &str) -> PathBuf {
    let raiz = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Vitrine");
    escolher_pasta(&crate::download::Prefs::ler(&raiz).pastas_de_jogos(&raiz), &nome_de_pasta(titulo))
}

/// Nas pastas de antes só vale a que tem o pacote do jogo (`PACOTE`).
fn escolher_pasta(raizes: &[PathBuf], nome: &str) -> PathBuf {
    let agora = raizes.first().cloned().unwrap_or_default().join(nome);
    if agora.join(PACOTE).is_file() { return agora; }
    raizes.iter().skip(1).map(|r| r.join(nome)).find(|p| p.join(PACOTE).is_file()).unwrap_or(agora)
}

/// O pacote que o `xodus-cli` deixa na pasta do jogo, no caminho sem a conta no Windows.
pub(crate) const PACOTE: &str = ".xodus-streaming.msixvc";

/// Terminou de baixar: o pacote final existe e nenhuma atualização ficou pela metade.
pub fn instalado(titulo: &str) -> bool {
    let pasta = pasta_do_jogo(titulo);
    pasta.join(PACOTE).is_file() && !pasta.join(".nexus-update-incomplete-v1").exists()
}

/// O anti-cheat que o jogo baixado traz, se trouxer.
///
/// JOGO COM ANTI-CHEAT NÃO ABRE PELA VITRINE: o caminho dela descriptografa o executável
/// e troca o `xgameruntime.dll` da Microsoft pelo aberto, e o anti-cheat do Windows
/// (com razão) recusa isso. Esses jogos vão para o app Xbox, que os instala e abre com o
/// Gaming Services, o runtime e o anti-cheat originais: online funciona e a conta não
/// corre risco. Basta olhar a raiz e o `MicrosoftGame.Config` (Gears of War: E-Day declara
/// `start_protected_game.exe` e tem a pasta `EasyAntiCheat` ao lado).
pub fn anti_cheat(pasta: &Path) -> Option<&'static str> {
    const MARCAS: [(&str, &str); 4] = [
        ("easyanticheat", "Easy Anti-Cheat"),
        ("start_protected_game", "Easy Anti-Cheat"),
        ("battleye", "BattlEye"),
        ("eaanticheat", "EA Anti-Cheat"),
    ];
    let achar = |texto: &str| {
        let texto = texto.to_ascii_lowercase();
        MARCAS.iter().find(|(marca, _)| texto.contains(marca)).map(|(_, nome)| *nome)
    };
    if let Some(nome) = std::fs::read_to_string(pasta.join("MicrosoftGame.Config")).ok().as_deref().and_then(achar) {
        return Some(nome);
    }
    std::fs::read_dir(pasta).ok()?.flatten().find_map(|e| achar(&e.file_name().to_string_lossy()))
}

/// O pacote baixado é só o marcador do jogo, e não o jogo.
///
/// PACOTE MARCADOR: nos jogos de outra loja que vêm no Game Pass (Ubisoft+, EA Play), o
/// pacote de PC da Microsoft tem 10 MB e traz só um `GDKStubGame.exe` gerado pelo
/// "PRPOStubCreator"; o jogo de verdade (Watch Dogs 2: 29 GB) quem instala é o Ubisoft
/// Connect ou o EA app, chamado pelo app Xbox. A Vitrine baixava o marcador, dava o jogo
/// como instalado e abria um executável que não faz nada. Devolve quem publica o jogo
/// (o `PublisherDisplayName`), para dizer de onde ele vem.
pub fn marcador(pasta: &Path) -> Option<String> {
    let config = std::fs::read_to_string(pasta.join("MicrosoftGame.Config")).unwrap_or_default();
    let minusculo = config.to_ascii_lowercase();
    let e_marcador = minusculo.contains("gdkstubgame.exe") || minusculo.contains("stubcreator")
        || pasta.join("GDKStubGame.exe").is_file() || pasta.join("media").join("stubcontent.txt").is_file();
    if !e_marcador { return None; }
    let editora = config.find("PublisherDisplayName=\"").map(|i| &config[i + 22..])
        .and_then(|r| r.find('"').map(|f| r[..f].trim().to_string()))
        .filter(|e| !e.is_empty());
    Some(editora.unwrap_or_default())
}

/// Por que o jogo só roda pelo app Xbox (anti-cheat ou pacote marcador), se for o caso.
pub fn so_pelo_app_xbox(pasta: &Path) -> Option<String> {
    if let Some(ac) = anti_cheat(pasta) { return Some(format!("usa {ac}")); }
    marcador(pasta).map(|editora| match editora.as_str() {
        "" => "é instalado por outra loja".to_string(),
        "Ubisoft" => "é instalado pelo Ubisoft Connect".to_string(),
        e if e.starts_with("Electronic Arts") || e == "EA" => "é instalado pelo EA app".to_string(),
        e => format!("é instalado pela loja da {e}"),
    })
}

/// A página do jogo no app Xbox, de onde ele instala e abre do jeito oficial.
pub fn pagina_no_app_xbox(id: &str) -> String {
    format!("msxbox://game/?productId={id}")
}

/// Onde baixar o app Xbox, quando ele não está no PC.
pub const BAIXAR_APP_XBOX: &str = "https://www.xbox.com/pt-BR/apps/xbox-app-for-pc";

/// O app Xbox está instalado: alguém responde pelo protocolo `msxbox:`.
pub fn tem_app_xbox() -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ};
    unsafe {
        RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(r"msxbox\shell\open\command"), PCWSTR::null(), RRF_RT_REG_SZ, None, None, None).is_ok()
            || RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from("msxbox"), &HSTRING::from("URL Protocol"), RRF_RT_REG_SZ, None, None, None).is_ok()
    }
}

/// Abre o jogo preparado pelo `xodus-service --jogar` e devolve o processo DO JOGO.
///
/// POR QUE O JOGO E NÃO O SERVIÇO: a sessão de jogo só adota filhos que moram na pasta
/// do pai, e o serviço mora em `media\`. Acompanhando o serviço, o jogo nunca era
/// confirmado, e sem confirmação não havia presença online nem conquistas. O serviço
/// diz o PID do jogo numa linha e sai sozinho quando o jogo sai.
pub fn abrir(exe: &str) -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
    let servico = ferramenta()?.with_file_name("xodus-service.exe");
    let mut c = std::process::Command::new(servico);
    let conta = EXE_DONO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(Path::new(exe)).cloned());
    if let Some(conta) = conta { c.env(CONTA_ENV, conta); }
    let mut filho = c
        .arg("--jogar").arg(exe)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .spawn().ok()?;
    let saida = std::io::BufReader::new(filho.stdout.take()?);
    let pid = saida.split(b'\n').map_while(Result::ok).map(|b| String::from_utf8_lossy(&b).into_owned())
        .find_map(|l| serde_json::from_str::<serde_json::Value>(&l).ok().and_then(|v| v["pid"].as_u64()))? as u32;
    unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok() }
}

/// O título do Xbox que o pacote declara (`<TitleId>` hexadecimal em
/// `MicrosoftGame.Config`): é o número da presença online e das conquistas.
///
/// O `MicrosoftGame.Config` fica na raiz do pacote, mas o executável pode morar numa
/// subpasta (os jogos da Unreal declaram `Jogo\Binaries\WinGDK\Jogo-WinGDK-Shipping.exe`):
/// lendo só a pasta do executável, esses jogos abriam sem presença online e sem conquistas.
/// Sobe de pasta em pasta até achá-lo.
pub fn title_id(exe: &Path) -> Option<u64> {
    let texto = exe.ancestors().skip(1).take(8).find_map(|p| std::fs::read_to_string(p.join("MicrosoftGame.Config")).ok())?;
    let depois = &texto[texto.find("<TitleId>")? + 9..];
    u64::from_str_radix(depois[..depois.find('<')?].trim(), 16).ok().filter(|id| *id != 0)
}

/// Descriptografa o executável com a licença da conta e monta a pasta de execução.
fn preparar(cli: &Path, id: &str, titulo: &str) -> Result<PathBuf, String> {
    let pasta = pasta_do_jogo(titulo);
    let runtime = cli.with_file_name("xbox-runtime");
    let v = json_cmd(comando_de(cli, id), &["prepare-launch", &pasta.to_string_lossy(), "--market", MERCADO, "--runtime", &runtime.to_string_lossy()])?;
    let exe = v["exe"].as_str().ok_or("o jogo não declara um executável")?;
    let exe = PathBuf::from(exe.strip_prefix(r"\\?\").unwrap_or(exe));
    if let Some(conta) = dono(id) {
        EXE_DONO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(exe.clone(), conta);
    }
    Ok(exe)
}

pub struct Servico {
    comandos: mpsc::Sender<Comando>,
    retrato: Arc<Mutex<(u64, Retrato)>>,
}

/// O `xodus-cli.exe` ao lado da Vitrine, em `media/`.
pub(crate) fn ferramenta() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let pasta = exe.parent()?;
    [pasta.join("media/xodus-cli.exe"), pasta.join("xodus-cli.exe")].into_iter().find(|p| p.is_file())
}

fn comando(ferramenta: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(ferramenta);
    c.creation_flags(CREATE_NO_WINDOW).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    c
}

/* A BIBLIOTECA É UMA SÓ, com os jogos de todas as contas da loja guardadas. Cada jogo
 * lembra a conta que o tem, e tudo o que precisa da licença dele (pacote, download,
 * descriptografar, abrir) roda com `XODUS_STORE_ACCOUNT=<essa conta>`: a conta ativa do
 * `xodus-cli` nunca é trocada para isso. */
const CONTA_ENV: &str = "XODUS_STORE_ACCOUNT";
static DONOS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static EXE_DONO: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

fn dono(id: &str) -> Option<String> {
    DONOS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(id).cloned())
}

/// O comando já com a conta dona do produto, quando se sabe qual é.
fn comando_de(ferramenta: &Path, id: &str) -> std::process::Command {
    let mut c = comando(ferramenta);
    if let Some(conta) = dono(id) { c.env(CONTA_ENV, conta); }
    c
}

/// Roda um comando que responde JSON numa linha e espera ele terminar.
fn json(ferramenta: &Path, args: &[&str]) -> Result<serde_json::Value, String> {
    json_cmd(comando(ferramenta), args)
}

fn json_cmd(mut c: std::process::Command, args: &[&str]) -> Result<serde_json::Value, String> {
    let saida = c.args(args).output().map_err(|e| e.to_string())?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    let linha = texto.lines().rev().find(|l| l.trim_start().starts_with('{'));
    match linha.and_then(|l| serde_json::from_str(l).ok()) {
        Some(v) if saida.status.success() => Ok(v),
        _ => {
            let erro = String::from_utf8_lossy(&saida.stderr);
            Err(erro.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("a Microsoft não respondeu").trim().to_string())
        }
    }
}

impl Servico {
    pub fn start() -> Self {
        let (comandos, entrada) = mpsc::channel::<Comando>();
        let retrato: Arc<Mutex<(u64, Retrato)>> = Arc::default();
        let compartilhado = retrato.clone();
        let processos: Arc<Mutex<HashMap<String, (std::process::ChildStdin, u32)>>> = Arc::default();
        // Os downloads que estão com a Loja do Windows (os outros são processos do xodus).
        let pela_loja = Pedidos::default();
        let diretos = Pedidos::default();
        let _ = std::thread::Builder::new().name("vitrine-loja".into()).spawn(move || {
            let publicar = |muda: &dyn Fn(&mut Retrato)| {
                let mut r = compartilhado.lock().unwrap_or_else(|e| e.into_inner());
                muda(&mut r.1);
                r.0 += 1;
                drop(r);
                crate::wake::notify();
            };
            let Some(cli) = ferramenta() else {
                publicar(&|r| r.aviso = "falta o media\\xodus-cli.exe; reinstale o Matrix".into());
                return;
            };
            for pedido in entrada {
                match pedido {
                    Comando::Estado => estado(&cli, &publicar),
                    Comando::Entrar => {
                        // Com a conta de PC Windows da Vitrine, nem precisa de janela.
                        if importar_conta_do_pc(&cli) {
                            estado(&cli, &publicar);
                            continue;
                        }
                        login_na_janela(&cli, &publicar);
                        estado(&cli, &publicar);
                    }
                    Comando::RemoverConta(nome) => {
                        let ok = comando(&cli).args(["saved-accounts", "--forget", &nome]).output().is_ok_and(|s| s.status.success());
                        if ok {
                            // Tirada à mão: a conta Xbox dela não a traz de volta para a loja.
                            lembrar_removida(&nome, true);
                            // Tirada à mão: a conta do Windows não volta sozinha.
                            marcar_conta_manual();
                            // Se era a ativa, outra guardada assume esse lugar.
                            let (contas, ativa) = contas_guardadas(&cli);
                            if ativa.is_none() {
                                if let Some(outra) = contas.first() {
                                    let _ = comando(&cli).args(["saved-accounts", "--use", outra]).output();
                                }
                            }
                        }
                        publicar(&|r| r.aviso = if ok { format!("{nome} removida das contas da loja") } else { format!("não consegui remover {nome}") });
                        estado(&cli, &publicar);
                    }
                    Comando::Biblioteca => {
                        biblioteca(&cli, &publicar);
                        // O que a Loja já está baixando: pedido antes de o Tungsten fechar, ou pelo app Xbox.
                        let na_fila = crate::loja_windows::fila();
                        let meus: Vec<(String, String)> = {
                            let r = compartilhado.lock().unwrap_or_else(|e| e.into_inner());
                            na_fila.iter().filter(|(_, atualiza, parado)| !(*atualiza && *parado))
                                .filter_map(|(id, ..)| r.1.produtos.iter().find(|p| p.id == *id).map(|p| (p.id.clone(), p.familia.clone()))).collect()
                        };
                        for (id, familia) in meus {
                            let Some(vez) = pela_loja.comecar(&id) else { continue };
                            let compartilhado = compartilhado.clone();
                            let _ = std::thread::Builder::new().name("vitrine-loja-windows".into())
                                .spawn(move || baixar(&id, &familia, Pedido::Acompanhar, &compartilhado, &vez));
                        }
                    }
                    // Numa linha própria: são dois pedidos à Microsoft por jogo instalado.
                    Comando::Atualizacoes(jogos) => {
                        let (cli, compartilhado) = (cli.clone(), compartilhado.clone());
                        let _ = std::thread::Builder::new().name("vitrine-loja-versoes".into()).spawn(move || {
                            for (id, pasta) in jogos {
                                let achada = atualizacao(&cli, &id, &pasta);
                                let mut r = compartilhado.lock().unwrap_or_else(|e| e.into_inner());
                                if r.1.atualizacoes.get(&id) == achada.as_ref() {
                                    continue;
                                }
                                match achada {
                                    Some(v) => { r.1.atualizacoes.insert(id, v); }
                                    None => { r.1.atualizacoes.remove(&id); }
                                }
                                r.0 += 1;
                                drop(r);
                                crate::wake::notify();
                            }
                        });
                    }
                    // NUMA LINHA PRÓPRIA: baixando aqui, o laço parava e nem o pausar
                    // nem o cancelar chegavam enquanto o download andava.
                    Comando::BaixarDireto { id, titulo, pasta } => {
                        if pela_loja.andando(&id) { continue; }
                        let Some(vez) = diretos.comecar(&id) else { continue };
                        let (cli, compartilhado, processos) = (cli.clone(), compartilhado.clone(), processos.clone());
                        let _ = std::thread::Builder::new().name("vitrine-loja-download".into())
                            .spawn(move || baixar_direto(&cli, &id, &titulo, &pasta, &compartilhado, &processos, &vez));
                    }
                    Comando::Baixar { id, familia, pedido } => {
                        if diretos.andando(&id) { continue; }
                        let Some(vez) = pela_loja.comecar(&id) else { continue };
                        let compartilhado = compartilhado.clone();
                        let _ = std::thread::Builder::new().name("vitrine-loja-windows".into())
                            .spawn(move || baixar(&id, &familia, pedido, &compartilhado, &vez));
                    }
                    Comando::Cancelar(id) if pela_loja.cancelar(&id) => {
                        publicar(&|r| { r.downloads.remove(&id); });
                        crate::loja_windows::cancelar(&id);
                    }
                    Comando::Cancelar(id) => {
                        // Antes do processo: cancelado enquanto ainda se procurava o pacote, não
                        // havia processo para matar, e o download começava assim mesmo.
                        diretos.cancelar(&id);
                        let pid = processos.lock().unwrap_or_else(|e| e.into_inner()).remove(&id).map(|p| p.1);
                        publicar(&|r| { r.downloads.remove(&id); });
                        if let Some(pid) = pid { matar(pid); }
                    }
                    Comando::Esquecer(id) => publicar(&|r| { r.downloads.remove(&id); }),
                    Comando::Apagar { id, titulo } => {
                        diretos.cancelar(&id);
                        let pid = processos.lock().unwrap_or_else(|e| e.into_inner()).remove(&id).map(|p| p.1);
                        publicar(&|r| { r.downloads.remove(&id); });
                        if let Some(pid) = pid {
                            matar(pid);
                            // O processo solta os arquivos logo depois de morrer.
                            std::thread::sleep(std::time::Duration::from_millis(800));
                        }
                        let aviso = match apagar(&titulo) {
                            Ok(()) => format!("{titulo} apagado do disco"),
                            Err(e) => format!("não consegui apagar {titulo}: {e}"),
                        };
                        publicar(&|r| r.aviso = aviso.clone());
                    }
                    Comando::Jogar { id, titulo } => {
                        publicar(&|r| r.aviso = format!("preparando {titulo}…"));
                        match preparar(&cli, &id, &titulo) {
                            Ok(exe) => publicar(&|r| {
                                let n = r.jogar.as_ref().map_or(1, |j| j.0 + 1);
                                r.aviso = String::new();
                                r.jogar = Some((n, id.clone(), exe.clone()));
                            }),
                            Err(motivo) => publicar(&|r| r.aviso = format!("{titulo}: {motivo}")),
                        }
                    }
                    Comando::Pausar(id, pausar) if pela_loja.andando(&id) => {
                        crate::loja_windows::pausar(&id, pausar);
                    }
                    Comando::Pausar(id, pausar) => {
                        if let Some((stdin, _)) = processos.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&id) {
                            let linha = serde_json::json!({ "schema": 1, "command": if pausar { "pause" } else { "resume" } });
                            let _ = writeln!(stdin, "{linha}");
                        }
                    }
                }
            }
        });
        let servico = Self { comandos, retrato };
        servico.send(Comando::Estado);
        servico
    }

    pub fn send(&self, c: Comando) {
        let _ = self.comandos.send(c);
    }

    /// O retrato, quando mudou desde `visto`.
    pub fn poll(&self, visto: &mut u64) -> Option<Retrato> {
        let r = self.retrato.lock().unwrap_or_else(|e| e.into_inner());
        (r.0 != *visto).then(|| {
            *visto = r.0;
            r.1.clone()
        })
    }
}

/// Os downloads pedidos, cada um com o seu número. Um download que já foi cancelado não
/// mexe mais na tela nem no pedido seguinte do mesmo jogo, mesmo que a thread dele ainda
/// esteja terminando; e o mesmo jogo não é baixado duas vezes ao mesmo tempo na mesma pasta.
#[derive(Clone, Default)]
struct Pedidos(Arc<Mutex<(u64, HashMap<String, u64>)>>);

/// A vez de um download.
struct Vez {
    pedidos: Pedidos,
    id: String,
    numero: u64,
}

impl Pedidos {
    fn dentro(&self) -> std::sync::MutexGuard<'_, (u64, HashMap<String, u64>)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// `None`: este jogo já está sendo baixado.
    fn comecar(&self, id: &str) -> Option<Vez> {
        let mut p = self.dentro();
        if p.1.contains_key(id) { return None; }
        p.0 += 1;
        let numero = p.0;
        p.1.insert(id.to_string(), numero);
        Some(Vez { pedidos: self.clone(), id: id.to_string(), numero })
    }
    fn andando(&self, id: &str) -> bool {
        self.dentro().1.contains_key(id)
    }
    /// `true`: havia um download deste jogo.
    fn cancelar(&self, id: &str) -> bool {
        self.dentro().1.remove(id).is_some()
    }
}

impl Vez {
    /// Ainda é este pedido que a pessoa quer.
    fn vale(&self) -> bool {
        self.pedidos.dentro().1.get(&self.id) == Some(&self.numero)
    }
}

impl Drop for Vez {
    fn drop(&mut self) {
        let mut p = self.pedidos.dentro();
        if p.1.get(&self.id) == Some(&self.numero) { p.1.remove(&self.id); }
    }
}

fn conta_guardada(cli: &Path) -> Option<String> {
    json(cli, &["account", "--json"]).ok().and_then(|v| {
        v["stored"].as_bool().filter(|s| *s).map(|_| v["username"].as_str().unwrap_or("conta Microsoft").to_string())
    })
}

/// A janela de login do próprio `xodus-cli` (WebView2), para qualquer conta Microsoft.
fn login_na_janela(cli: &Path, publicar: &dyn Fn(&dyn Fn(&mut Retrato))) -> bool {
    publicar(&|r| { r.ocupado = true; r.aviso = "entre na sua conta Microsoft na janela que abriu (não precisa da Microsoft Store)".into(); });
    // A janela precisa aparecer: sem CREATE_NO_WINDOW.
    let ok = std::process::Command::new(cli).arg("login").status().is_ok_and(|s| s.success());
    publicar(&|r| { r.ocupado = false; r.aviso = if ok { String::new() } else { "o login na conta Microsoft não terminou".into() }; });
    ok
}

/// As contas da loja no cofre do `xodus-cli` e a ativa.
fn contas_guardadas(cli: &Path) -> (Vec<String>, Option<String>) {
    let Ok(v) = json(cli, &["saved-accounts", "--json"]) else { return (Vec::new(), None) };
    let contas = v["accounts"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
    (contas, v["active"].as_str().map(str::to_string))
}

/// Marca de que a conta da loja foi escolhida à mão ("Trocar conta Microsoft"). Com ela,
/// a Vitrine para de importar sozinha a conta do Windows, que desfaria a troca.
fn marca_conta_manual() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Vitrine").join("loja-conta-manual")
}

/// As contas tiradas da loja à mão, uma por linha.
fn arquivo_removidas() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Vitrine").join("loja-removidas.txt")
}

fn removidas() -> Vec<String> {
    std::fs::read_to_string(arquivo_removidas()).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// Marca (ou desmarca) uma conta como tirada da loja à mão. Adicionar a conta Xbox de novo
/// desmarca: aí ela volta para a loja.
pub fn lembrar_removida(nome: &str, removida: bool) {
    let mut lista = removidas();
    lista.retain(|n| n != nome);
    if removida { lista.push(nome.to_string()); }
    let arquivo = arquivo_removidas();
    if let Some(p) = arquivo.parent() { let _ = std::fs::create_dir_all(p); }
    let _ = std::fs::write(arquivo, lista.join("\n"));
}

fn marcar_conta_manual() {
    let marca = marca_conta_manual();
    if let Some(pasta) = marca.parent() { let _ = std::fs::create_dir_all(pasta); }
    let _ = std::fs::write(marca, b"1");
}

/// A conta de PC Windows que a Vitrine já tem (`xbox_windows::conta_json`) entregue ao
/// `xodus-cli` pelo stdin: o dispositivo registrado e o STS do usuário. É o mesmo
/// protocolo dos dois lados, e assim não há um segundo login. Não guarda nada além do que
/// o próprio `xodus-cli` guardaria. Como conta da loja só sem a marca de escolha manual.
fn importar_conta_do_pc(cli: &Path) -> bool {
    if marca_conta_manual().exists() { return false; }
    importar(cli, false)
}

/// A conta Xbox ativa da Vitrine vira a conta de jogador do `xodus-cli` (saves na nuvem,
/// amigos, conversas), sem tocar nas contas da loja.
pub fn importar_jogador() -> bool {
    ferramenta().is_some_and(|cli| importar(&cli, true))
}

fn importar(cli: &Path, so_jogador: bool) -> bool {
    let Some(json) = crate::xbox_windows::conta_json() else { return false };
    importar_json(cli, &json, if so_jogador { "--player" } else { "" })
}

/// `xodus-cli import-account [papel]` com a conta pelo stdin.
fn importar_json(cli: &Path, json: &[u8], papel: &str) -> bool {
    let mut c = comando(cli);
    c.arg("import-account");
    if !papel.is_empty() { c.arg(papel); }
    // Ninguém lê o stderr aqui: num cano, um erro comprido travava o `wait` abaixo.
    let filho = c
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let Ok(mut filho) = filho else { return false };
    if let Some(mut stdin) = filho.stdin.take() {
        let _ = stdin.write_all(&json);
    }
    filho.wait().is_ok_and(|s| s.success())
}

fn estado(cli: &Path, publicar: &dyn Fn(&dyn Fn(&mut Retrato))) {
    let mut conta = conta_guardada(cli);
    if conta.is_none() && importar_conta_do_pc(cli) {
        conta = conta_guardada(cli);
    }
    // UMA CONTA SÓ VALE PARA AS DUAS COISAS: toda conta Xbox guardada na Vitrine entra
    // também como conta da loja, menos as que a pessoa tirou da loja de propósito.
    let guardadas = contas_guardadas(cli).0;
    let removidas = removidas();
    for nome in crate::xbox_windows::contas().0 {
        if guardadas.contains(&nome) || removidas.contains(&nome) { continue; }
        if let Some(json) = crate::xbox_windows::conta_json_de(&nome) {
            let _ = importar_json(cli, &json, "--store");
        }
    }
    if conta.is_none() { conta = conta_guardada(cli); }
    let tem = conta.is_some();
    // Com uma conta da loja, o cofre fica ligado: ela e as próximas ficam guardadas.
    if tem { let _ = comando(cli).args(["saved-accounts", "--enable"]).output(); }
    let contas = contas_guardadas(cli).0;
    publicar(&move |r| { r.conta = conta.clone(); r.contas = contas.clone(); if conta.is_none() { r.produtos.clear(); } });
    if tem {
        biblioteca(cli, publicar);
    }
}

/// Os jogos de TODAS as contas da loja guardadas, numa lista só, cada um com a conta que o
/// tem. Nome e capa vêm do catálogo da Microsoft.
fn biblioteca(cli: &Path, publicar: &dyn Fn(&dyn Fn(&mut Retrato))) {
    publicar(&|r| { r.ocupado = true; r.aviso = "lendo seus jogos de PC das contas Microsoft".into(); });
    let (mut contas, ativa) = contas_guardadas(cli);
    // Fora do cofre (ainda não guardada), a conta é lida como a ativa, sem escolher por nome.
    let no_cofre = !contas.is_empty();
    if contas.is_empty() { contas.extend(ativa.clone()); }
    // A ativa primeiro: um jogo que duas contas têm fica com ela.
    contas.sort_by_key(|c| Some(c) != ativa.as_ref());
    let do_windows = crate::xbox_windows::contas().1;
    let mut ids: Vec<(String, bool)> = Vec::new();
    let mut donos: HashMap<String, String> = HashMap::new();
    let mut falhas = Vec::new();
    for conta in &contas {
        let ler = || { let mut c = comando(cli); if no_cofre { c.env(CONTA_ENV, conta); } json_cmd(c, &["library", "--json", "--market", MERCADO]) };
        let mut lido = ler();
        /* A VITRINE RENOVA O STS da conta de PC a cada quatro horas, e a cópia no `xodus-cli`
         * fica com o antigo. Costuma continuar valendo; recusado, essa conta é importada de
         * novo e a leitura tenta mais uma vez. */
        if lido.is_err() && do_windows.as_ref() == Some(conta) && importar(cli, false) {
            lido = ler();
        }
        match lido {
            Ok(v) => for (id, gp) in direitos_ativos(&v) {
                if !donos.contains_key(&id) {
                    donos.insert(id.clone(), conta.clone());
                    ids.push((id, gp));
                }
            },
            Err(e) => falhas.push(format!("{conta}: {e}")),
        }
    }
    /* O GAME PASS NÃO ESTÁ NA LISTA DE DIREITOS: ela só traz o que a conta comprou ou já
     * resgatou. Com a assinatura ativa (Ultimate ou PC Game Pass), o catálogo inteiro do PC
     * Game Pass entra, ligado à conta assinante: é a licença dela que o download usa. */
    if let Some(assinante) = contas.iter().find(|c| assinatura_ativa(cli, c, no_cofre)) {
        let catalogo_gp = catalogo_game_pass();
        let antes = ids.len();
        for id in catalogo_gp {
            if !donos.contains_key(&id) {
                donos.insert(id.clone(), assinante.clone());
                ids.push((id, true));
            }
        }
        println!("Game Pass de {assinante}: {} jogos do catálogo", ids.len() - antes);
    }
    if ids.is_empty() && !falhas.is_empty() {
        let aviso = format!("conta Microsoft: {}", falhas.join("; "));
        publicar(&move |r| { r.ocupado = false; r.aviso = aviso.clone(); });
        return;
    }
    let mut produtos = catalogo(&ids);
    for p in &mut produtos { p.conta = donos.get(&p.id).cloned().unwrap_or_default(); }
    *DONOS.lock().unwrap_or_else(|e| e.into_inner()) = no_cofre.then_some(donos);
    let n = produtos.len();
    let aviso = match (contas.len(), falhas.is_empty()) {
        (1, true) => format!("{n} jogos de PC na sua conta Microsoft"),
        (k, true) => format!("{n} jogos de PC em {k} contas Microsoft"),
        (_, false) => format!("{n} jogos de PC; não li {}", falhas.join("; ")),
    };
    publicar(&move |r| { r.ocupado = false; r.aviso = aviso.clone(); r.produtos = produtos.clone(); });
}

/// A conta da loja tem Game Pass (Ultimate ou PC) ativo? `xodus-cli profile --license`
/// consulta a assinatura com a licença da conta.
fn assinatura_ativa(cli: &Path, conta: &str, por_nome: bool) -> bool {
    let mut c = comando(cli);
    if por_nome { c.env(CONTA_ENV, conta); }
    json_cmd(c, &["profile", "--license", "--json"]).is_ok_and(|v| v["subscription"]["status"] == "active")
}

/// Os produtos do catálogo "Todos os jogos para PC" do PC Game Pass.
const GAME_PASS_PC: &str = "fdd9e2a7-0fee-49f6-ad69-4354098401ff";

fn catalogo_game_pass() -> Vec<String> {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return Vec::new() };
    let url = format!("https://catalog.gamepass.com/sigls/v2?id={GAME_PASS_PC}&language=pt-br&market={MERCADO}");
    let lista = rt.block_on(async {
        let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build().ok()?;
        c.get(&url).send().await.ok()?.json::<serde_json::Value>().await.ok()
    });
    lista.and_then(|v| v.as_array().cloned()).into_iter().flatten()
        .filter_map(|i| i["id"].as_str().map(str::to_string))
        .filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric()))
        .collect()
}

/// Os direitos ativos: uma lista de `{productId, status, sharingSource, ...}`. Sem
/// repetir produto, e com a marca de Game Pass quando a conta tem o jogo por ele.
fn direitos_ativos(lista: &serde_json::Value) -> Vec<(String, bool)> {
    let mut vistos = std::collections::HashSet::new();
    lista["entitlements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["status"].as_str() == Some("Active"))
        .filter_map(|e| {
            let id = e["productId"].as_str()?.to_string();
            let game_pass = e["isPositron"].as_bool().unwrap_or(false)
                || e["sharingSource"].as_str().is_some_and(|s| s.contains("GamePass"));
            vistos.insert(id.clone()).then_some((id, game_pass))
        })
        .collect()
}

/// Nome e arte de cada produto, vinte por pedido. Só o que é jogo para PC.
fn catalogo(ids: &[(String, bool)]) -> Vec<Produto> {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return Vec::new() };
    let Ok(cliente) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build() else { return Vec::new() };
    let game_pass: HashMap<&str, bool> = ids.iter().map(|(id, g)| (id.as_str(), *g)).collect();
    let mut saida = Vec::new();
    for lote in ids.chunks(20) {
        let big: Vec<&str> = lote.iter().map(|(id, _)| id.as_str()).collect();
        let url = format!(
            "https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market={MERCADO}&languages=pt-br&fieldsTemplate=details",
            big.join(",")
        );
        let resposta = rt.block_on(async { cliente.get(&url).send().await.ok()?.json::<serde_json::Value>().await.ok() });
        let Some(raiz) = resposta else { continue };
        saida.extend(produtos_do_catalogo(&raiz, &game_pass));
    }
    saida.sort_by(|a, b| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()));
    saida
}

fn produtos_do_catalogo(raiz: &serde_json::Value, game_pass: &HashMap<&str, bool>) -> Vec<Produto> {
    let mut saida = Vec::new();
    for p in raiz["Products"].as_array().into_iter().flatten() {
        let id = p["ProductId"].as_str().unwrap_or_default();
        if p["ProductType"].as_str() != Some("Game") {
            continue;
        }
        // Só o que tem pacote para Windows de mesa: o resto é jogo de console.
        let no_pc = p["DisplaySkuAvailabilities"].as_array().into_iter().flatten().any(|d| {
            d["Sku"]["Properties"]["Packages"].as_array().into_iter().flatten().any(|pk| {
                pk["PlatformDependencies"].as_array().into_iter().flatten()
                    .any(|pd| pd["PlatformName"].as_str() == Some("Windows.Desktop"))
            })
        });
        if !no_pc {
            continue;
        }
        let local = &p["LocalizedProperties"][0];
        let titulo = local["ProductTitle"].as_str().unwrap_or(id).to_string();
        let imagens: Vec<&serde_json::Value> = local["Images"].as_array().into_iter().flatten().collect();
        let capa = ["Poster", "BoxArt", "Tile"]
            .iter()
            .find_map(|tipo| imagens.iter().find(|i| i["ImagePurpose"].as_str() == Some(tipo)))
            .and_then(|i| i["Uri"].as_str())
            .map(|u| if u.starts_with("//") { format!("https:{u}") } else { u.to_string() })
            .unwrap_or_default();
        // No produto ou, sem ela lá, no pacote de PC dele.
        let familia = p["Properties"]["PackageFamilyName"].as_str().filter(|f| !f.is_empty()).or_else(|| {
            p["DisplaySkuAvailabilities"].as_array()?.iter().filter_map(|d| d["Sku"]["Properties"]["Packages"].as_array()).flatten()
                .filter(|k| k["PlatformDependencies"].as_array().into_iter().flatten().any(|d| d["PlatformName"].as_str() == Some("Windows.Desktop")))
                .find_map(|k| k["PackageFamilyName"].as_str().filter(|f| !f.is_empty()))
        }).unwrap_or_default().to_string();
        saida.push(Produto { id: id.to_string(), titulo, capa, game_pass: game_pass.get(id).copied().unwrap_or(false), conta: String::new(), familia });
    }
    saida
}

/// O jogo pedido à Loja do Windows, com o andamento na mesma linha de download.
fn baixar(id: &str, familia: &str, pedido: Pedido, retrato: &Arc<Mutex<(u64, Retrato)>>, vez: &Vez) {
    let mudar = |muda: &dyn Fn(&mut Andamento)| {
        let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
        if !vez.vale() { return; }
        muda(r.1.downloads.entry(id.to_string()).or_default());
        r.0 += 1;
        drop(r);
        crate::wake::notify();
    };
    retrato.lock().unwrap_or_else(|e| e.into_inner()).1.sem_conta.remove(id);
    mudar(&|a| { *a = Andamento { etapa: "pedindo à Loja do Windows".into(), ..Default::default() }; });
    let ativo = || vez.vale();
    let passo = |p: crate::loja_windows::Passo| mudar(&move |a| {
        a.pct = p.pct; a.etapa = p.etapa.into(); a.bytes_por_segundo = p.bytes_por_segundo; a.pausado = p.pausado;
    });
    let fim = crate::loja_windows::baixar(id, familia, pedido, &pasta_de_jogos(), &passo, &ativo);
    // Cancelado: a linha já sumiu da tela e não deve voltar como erro.
    if !vez.vale() {
        return;
    }
    match fim {
        Ok(pronto) => {
            {
                let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
                r.1.atualizacoes.remove(id);
                // O catálogo não dizia a família: sem ela, o jogo instalado continuaria em "Baixar".
                if let Some(p) = r.1.produtos.iter_mut().find(|p| p.id == id && p.familia.is_empty()) { p.familia = pronto.familia; }
            }
            mudar(&move |a| { a.pct = 100.0; a.etapa = "instalado".into(); a.fim = Some(Ok(pronto.pasta.clone())); })
        }
        Err(falha) => {
            if falha.conta {
                let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
                // Uma cópia antiga já no disco diz se o jogo abriria pelo outro caminho.
                let da = r.1.produtos.iter().find(|p| p.id == id).map(|p| pasta_do_jogo(&p.titulo)).is_none_or(|p| so_pelo_app_xbox(&p).is_none());
                r.1.sem_conta.insert(id.to_string(), da);
            }
            mudar(&move |a| a.fim = Some(Err(falha.motivo.clone())))
        }
    }
}

/// O jogo da conta instalado pela Loja do Windows: o alvo de abrir e a pasta.
pub fn pela_loja(p: &Produto) -> Option<(String, PathBuf)> {
    crate::loja_windows::instalado(&p.familia)
}

/// O CAMINHO SEM A CONTA NO WINDOWS, o do Xodus Nexus: o `xodus-cli` pega a licença com o login do
/// próprio Tungsten, baixa o pacote e o deixa extraído e descriptografado numa pasta comum; o jogo
/// abre com o runtime aberto. Só quando a pessoa o escolhe, depois de a Loja recusar a conta. Jogo
/// com anti-cheat ou de outra loja não abriria assim: o `xodus-cli` o recusa pela lista de arquivos,
/// antes do jogo (`XODUS_REFUSE_PROTECTED`; no Gears of War: E-Day, 0,8 GB de índice em vez de 140 GB).
fn baixar_direto(
    cli: &Path,
    id: &str,
    titulo: &str,
    pasta: &Path,
    retrato: &Arc<Mutex<(u64, Retrato)>>,
    processos: &Arc<Mutex<HashMap<String, (std::process::ChildStdin, u32)>>>,
    vez: &Vez,
) {
    let mudar = |muda: &dyn Fn(&mut Andamento)| {
        let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
        if !vez.vale() { return; }
        let a = r.1.downloads.entry(id.to_string()).or_default();
        muda(a);
        a.direto = true;
        r.0 += 1;
        drop(r);
        crate::wake::notify();
    };
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) || id.is_empty() {
        mudar(&|a| a.fim = Some(Err("produto inválido".into())));
        return;
    }
    mudar(&|a| { *a = Andamento { etapa: "achando o pacote para PC".into(), ..Default::default() }; });
    let Some(conteudo) = pacote_para_pc(cli, id) else {
        mudar(&|a| a.fim = Some(Err("a Microsoft não tem pacote para PC desse jogo".into())));
        return;
    };
    if !vez.vale() { return; }
    // O que já está numa pasta de antes é atualizado lá, e não baixado inteiro de novo aqui.
    let atual = pasta_do_jogo(titulo);
    let destino = if atual.join(PACOTE).is_file() { atual } else { pasta.join(nome_de_pasta(titulo)) };
    if let Err(e) = std::fs::create_dir_all(&destino) {
        let motivo = format!("não consegui criar a pasta: {e}");
        mudar(&move |a| a.fim = Some(Err(motivo.clone())));
        return;
    }
    let filho = comando_de(cli, id)
        .env("XODUS_REFUSE_PROTECTED", "1")
        .arg("streaming").arg(id).arg(&destino)
        .args(["--selected-content-id", &conteudo, "--progress-json", "--control-stdin", "--market", MERCADO])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn();
    let mut filho = match filho {
        Ok(f) => f,
        Err(e) => {
            let motivo = e.to_string();
            mudar(&move |a| a.fim = Some(Err(motivo.clone())));
            return;
        }
    };
    let meu = filho.id();
    if let Some(stdin) = filho.stdin.take() {
        let mut p = processos.lock().unwrap_or_else(|e| e.into_inner());
        // Conferido com a lista na mão: o cancelar tira a vez primeiro e olha a lista depois.
        if !vez.vale() {
            drop(p);
            let _ = filho.kill();
            let _ = filho.wait();
            return;
        }
        p.insert(id.to_string(), (stdin, meu));
    }
    /* O STDERR É LIDO ENQUANTO O DOWNLOAD ANDA. Lido só no fim, um backend que reclamasse
     * de cada nova tentativa da rede enchia o cano (4 KB) e o download parava ali, para
     * sempre, esperando alguém ler. Fica só o fim dele, para o motivo do erro. */
    let erro_lido = filho.stderr.take().map(|mut e| std::thread::spawn(move || {
        let (mut cauda, mut buf) = (Vec::new(), [0u8; 4096]);
        while let Ok(n @ 1..) = std::io::Read::read(&mut e, &mut buf) {
            cauda.extend_from_slice(&buf[..n]);
            if cauda.len() > 64 * 1024 {
                cauda.drain(..cauda.len() - 16 * 1024);
            }
        }
        String::from_utf8_lossy(&cauda).into_owned()
    }));
    let mut ultima_fase = String::new();
    if let Some(saida) = filho.stdout.take() {
        for linha in std::io::BufReader::new(saida).split(b'\n').map_while(Result::ok).map(|b| String::from_utf8_lossy(&b).into_owned()) {
            let Some(json) = linha.strip_prefix("NEXUS_PROGRESS ") else { continue };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { continue };
            let (feito, total) = (v["completedBytes"].as_u64().unwrap_or(0), v["totalBytes"].as_u64().unwrap_or(0));
            let fase = v["phase"].as_str().unwrap_or_default().to_string();
            let pct = if total > 0 { feito as f32 / total as f32 * 100.0 } else { 0.0 };
            let (rate, pausado) = (v["bytesPerSecond"].as_u64().unwrap_or(0), v["paused"].as_bool().unwrap_or(false));
            let etapa = etapa(&fase).to_string();
            mudar(&move |a| { a.pct = pct.clamp(0.0, 100.0); a.etapa = etapa.clone(); a.bytes_por_segundo = rate; a.pausado = pausado; });
            ultima_fase = fase;
        }
    }
    // Cancelado: a linha já sumiu da tela e não deve voltar como erro.
    let cancelado = {
        let mut p = processos.lock().unwrap_or_else(|e| e.into_inner());
        // Só o meu: cancelado e pedido de novo, a lista já tem o processo do outro.
        if p.get(id).is_some_and(|(_, pid)| *pid == meu) { p.remove(id); false } else { true }
    };
    if cancelado {
        let _ = filho.wait();
        return;
    }
    let ok = filho.wait().is_ok_and(|s| s.success()) && ultima_fase == "complete";
    if ok {
        // O que baixou é a versão da loja: a oferta de atualização sai, e a recusa da conta também.
        {
            let mut r = retrato.lock().unwrap_or_else(|e| e.into_inner());
            r.1.atualizacoes.remove(id);
            r.1.sem_conta.remove(id);
        }
        mudar(&move |a| { a.pct = 100.0; a.fim = Some(Ok(destino.clone())); });
    } else {
        let erro = erro_lido.and_then(|t| t.join().ok()).unwrap_or_default();
        if let Some(porque) = erro.lines().find_map(|l| l.trim().strip_prefix("NEXUS_REFUSED ")) {
            retrato.lock().unwrap_or_else(|e| e.into_inner()).1.sem_conta.insert(id.to_string(), false);
            let motivo = recusado(porque);
            // Nada do jogo foi baixado: sai só o começo do pacote, e a pasta se ficou vazia.
            for resto in [".xodus-streaming-tmp.msixvc", ".nexus-streaming.lock"] { let _ = std::fs::remove_file(destino.join(resto)); }
            let _ = std::fs::remove_dir(&destino);
            mudar(&move |a| a.fim = Some(Err(motivo.clone())));
            return;
        }
        let motivo = erro.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("o download parou").trim().to_string();
        mudar(&move |a| a.fim = Some(Err(motivo.clone())));
    }
}

/// Por que o `xodus-cli` não baixou um pacote que não abriria.
fn recusado(porque: &str) -> String {
    match porque.trim() {
        "stub" => "este jogo é instalado por outra loja (Ubisoft Connect, EA app), e só com a conta na Loja do Windows".into(),
        ac => format!("este jogo usa {ac} e só abre pela instalação oficial: entre na Loja do Windows com a conta que o tem"),
    }
}

/// O pacote de PC do produto (o `contentId` dele), como a loja o descreve.
fn pacote_para_pc(cli: &Path, id: &str) -> Option<String> {
    json_cmd(comando_de(cli, id), &["resolve-package", id, "--json", "--market", MERCADO]).ok().and_then(|v| {
        v["choices"].as_array()?.iter()
            .find(|c| c["supported"].as_bool() == Some(true) && c["platform"].as_str() == Some("Windows.Desktop"))
            .and_then(|c| c["contentId"].as_str().map(str::to_string))
    })
}

/* ATUALIZAÇÕES DOS JOGOS DA CONTA. Não havia: um jogo baixado ficava na versão do dia
 * do download para sempre, sem a ficha dizer nada. A versão instalada está no
 * `appxmanifest.xml` do próprio jogo; a da loja vem na lista de pacotes do produto
 * (`package-files`), como "2.2.0.0.<guid>". Atualizar é
 * sempre pela Loja do Windows: o que já é dela recebe a versão nova; o baixado pelo caminho antigo é
 * instalado por ela, que daí em diante o mantém em dia sozinha. */

/// A versão do pacote instalado numa pasta de jogo (`Identity Version` do manifesto).
pub fn versao_instalada(pasta: &Path) -> Option<String> {
    versao_do_manifesto(&std::fs::read_to_string(pasta.join("appxmanifest.xml")).ok()?)
}

fn versao_do_manifesto(xml: &str) -> Option<String> {
    let etiqueta = &xml[xml.find("<Identity")?..];
    let etiqueta = &etiqueta[..etiqueta.find('>')?];
    let valor = etiqueta.split(" Version=\"").nth(1)?.split('"').next()?;
    numeros(valor).map(|_| valor.to_string())
}

/// A versão que a loja serve, da resposta do `package-files`: o campo `version`
/// ("1.4.1.0.<guid>") ou, sem ele, o nome do `.msixvc` ("Nome_1.4.1.0_x64__editor").
fn versao_na_loja(pacotes: &serde_json::Value) -> Option<String> {
    let quatro = |texto: &str, separador: char| {
        let partes: Vec<&str> = texto.split(separador).collect();
        partes.windows(4).map(|p| p.join(".")).find(|v| numeros(v).is_some())
    };
    if let Some(v) = pacotes["version"].as_str().and_then(|v| quatro(v, '.').filter(|achada| v.starts_with(achada.as_str()))) {
        return Some(v);
    }
    pacotes["files"].as_array()?.iter().filter_map(|f| f["fileName"].as_str())
        .filter(|n| n.to_ascii_lowercase().ends_with(".msixvc"))
        .find_map(|n| n.split('_').find(|parte| numeros(parte).is_some()).map(str::to_string))
}

/// "1.4.1.0" em números. `None` se não são exatamente quatro.
fn numeros(versao: &str) -> Option<[u64; 4]> {
    let mut partes = versao.split('.');
    let mut n = [0u64; 4];
    for casa in &mut n {
        *casa = partes.next()?.parse().ok()?;
    }
    partes.next().is_none().then_some(n)
}

/// A loja tem versão mais nova do que a instalada?
fn mais_nova(instalada: &str, loja: &str) -> bool {
    matches!((numeros(instalada), numeros(loja)), (Some(a), Some(b)) if b > a)
}

/// (instalada, nova) quando o jogo instalado está atrás da loja.
fn atualizacao(cli: &Path, id: &str, pasta: &Path) -> Option<(String, String)> {
    let instalada = versao_instalada(pasta)?;
    let conteudo = pacote_para_pc(cli, id)?;
    let loja = versao_na_loja(&json_cmd(comando_de(cli, id), &["package-files", &conteudo]).ok()?)?;
    mais_nova(&instalada, &loja).then_some((instalada, loja))
}

/// Apaga a pasta de um jogo da conta, e só ela.
///
/// A PASTA TEM QUE SER FILHA DIRETA da pasta de jogos e ter o nome que a própria
/// Vitrine dá: um título estranho nunca vira `..` nem a pasta de jogos inteira.
fn apagar(titulo: &str) -> std::io::Result<()> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Vitrine");
    let raizes = crate::download::Prefs::ler(&base).pastas_de_jogos(&base);
    let pasta = pasta_do_jogo(titulo);
    let filha = pasta.parent().is_some_and(|p| raizes.iter().any(|r| r == p))
        && pasta.file_name().is_some_and(|n| !n.is_empty() && n != "." && n != "..");
    if !filha {
        return Err(std::io::Error::other("pasta fora da pasta de jogos"));
    }
    match std::fs::remove_dir_all(&pasta) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// Encerra o `xodus-cli streaming` de um download cancelado.
fn matar(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 1);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

fn etapa(fase: &str) -> &'static str {
    match fase {
        "initializing" => "preparando",
        "downloading" => "baixando",
        "extracting" | "verifying" => "conferindo e extraindo",
        "complete" => "no disco",
        "failed" => "falhou",
        _ => "baixando",
    }
}

/// Um nome de pasta a partir do título: sem o que o Windows recusa.
fn nome_de_pasta(titulo: &str) -> String {
    let limpo: String = titulo.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let limpo = limpo.trim().trim_end_matches('.').trim().to_string();
    if limpo.is_empty() { "Jogo da Microsoft Store".into() } else { limpo }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A conta Xbox guardada entra como conta da loja (`import-account --store`): fica no
    /// cofre e lê a biblioteca escolhida pelo nome. Com a conta que já é a da loja, não muda nada.
    #[test]
    #[ignore = "usa a conta de PC Windows guardada e o xodus-cli de VITRINE_XODUS_CLI"]
    fn a_conta_entra_como_conta_da_loja() {
        let cli = PathBuf::from(std::env::var("VITRINE_XODUS_CLI").expect("VITRINE_XODUS_CLI"));
        let json = crate::xbox_windows::conta_json().expect("sem conta guardada");
        let nome = serde_json::from_slice::<serde_json::Value>(&json).unwrap()["user"]["username"].as_str().unwrap().to_string();
        assert!(importar_json(&cli, &json, "--store"), "import-account --store falhou");
        let (contas, _) = contas_guardadas(&cli);
        assert!(contas.contains(&nome), "{nome} não ficou no cofre: {contas:?}");
        let mut c = comando(&cli);
        c.env(CONTA_ENV, &nome);
        let v = json_cmd(c, &["library", "--json", "--market", MERCADO]).unwrap();
        println!("{nome}: {} direitos ativos pela conta escolhida", direitos_ativos(&v).len());
    }

    #[test]
    fn so_jogos_de_pc_entram_com_a_capa_em_retrato() {
        let raiz: serde_json::Value = serde_json::from_str(r#"{"Products":[
            {"ProductId":"9NNX1VVR3KNQ","ProductType":"Game",
             "LocalizedProperties":[{"ProductTitle":"Forza Horizon 5","Images":[
                {"ImagePurpose":"Tile","Uri":"//store-images.s-microsoft.com/tile"},
                {"ImagePurpose":"Poster","Uri":"//store-images.s-microsoft.com/poster"}]}],
             "DisplaySkuAvailabilities":[{"Sku":{"Properties":{"Packages":[{"PlatformDependencies":[{"PlatformName":"Windows.Desktop"}]}]}}}]},
            {"ProductId":"9CONSOLE0001","ProductType":"Game","LocalizedProperties":[{"ProductTitle":"Só console"}],
             "DisplaySkuAvailabilities":[{"Sku":{"Properties":{"Packages":[{"PlatformDependencies":[{"PlatformName":"Windows.Xbox"}]}]}}}]},
            {"ProductId":"9APP00000001","ProductType":"Application","LocalizedProperties":[{"ProductTitle":"App"}]}]}"#).unwrap();
        let gp = HashMap::from([("9NNX1VVR3KNQ", true)]);
        let p = produtos_do_catalogo(&raiz, &gp);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].titulo, "Forza Horizon 5");
        assert_eq!(p[0].capa, "https://store-images.s-microsoft.com/poster");
        assert!(p[0].game_pass);
        assert_eq!(p[0].familia, "");
    }

    /// A família é o que diz se o jogo está instalado: vem do produto ou do pacote de PC dele, e
    /// nunca do de console.
    #[test]
    fn a_familia_vem_do_produto_ou_do_pacote_de_pc() {
        let familia = |props: &str| {
            let pacote = |nome: &str, onde: &str| format!(r#"{{"PackageFamilyName":"{nome}","PlatformDependencies":[{{"PlatformName":"{onde}"}}]}}"#);
            let raiz = format!(r#"{{"Products":[{{"ProductId":"9A","ProductType":"Game","Properties":{props},"LocalizedProperties":[{{}}],"DisplaySkuAvailabilities":[{{"Sku":{{"Properties":{{"Packages":[{},{}]}}}}}}]}}]}}"#,
                pacote("Jogo.Console_1", "Windows.Xbox"), pacote("Jogo.PC_1", "Windows.Desktop"));
            produtos_do_catalogo(&serde_json::from_str(&raiz).unwrap(), &HashMap::new()).remove(0).familia
        };
        assert_eq!(familia(r#"{"PackageFamilyName":"Jogo_1"}"#), "Jogo_1");
        assert_eq!(familia(r#"{"PackageFamilyName":""}"#), "Jogo.PC_1");
        assert_eq!(familia("{}"), "Jogo.PC_1");
    }

    #[test]
    fn a_recusa_do_pacote_diz_o_que_fazer() {
        assert!(recusado("Easy Anti-Cheat").contains("usa Easy Anti-Cheat") && recusado("BattlEye").contains("Loja do Windows"));
        assert!(recusado("stub").contains("outra loja"));
    }

    /// Cancelar e pedir de novo: o primeiro não manda mais nada, e o fim dele não derruba o segundo.
    #[test]
    fn o_download_cancelado_nao_mexe_no_seguinte() {
        let p = Pedidos::default();
        let a = p.comecar("X").expect("primeiro");
        assert!(p.comecar("X").is_none(), "o mesmo jogo duas vezes ao mesmo tempo");
        assert!(p.andando("X") && a.vale() && p.cancelar("X") && !a.vale());
        let b = p.comecar("X").expect("de novo");
        drop(a);
        assert!(b.vale() && p.andando("X"));
        drop(b);
        assert!(!p.andando("X") && !p.cancelar("X"));
    }

    #[test]
    fn o_jogo_baixado_antes_da_troca_de_pasta_e_achado() {
        let base = std::env::temp_dir().join(format!("vitrine-loja-pastas-{}", std::process::id()));
        let raizes = [base.join("nova"), base.join("velha")];
        std::fs::create_dir_all(raizes[1].join("Jogo")).unwrap();
        // Uma pasta de mesmo nome sem o pacote não é o jogo da conta.
        assert_eq!(escolher_pasta(&raizes, "Jogo"), raizes[0].join("Jogo"));
        std::fs::write(raizes[1].join("Jogo").join(PACOTE), b"x").unwrap();
        assert_eq!(escolher_pasta(&raizes, "Jogo"), raizes[1].join("Jogo"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O formato de verdade (medido com uma conta de 223 direitos): uma lista.
    #[test]
    fn os_direitos_vem_numa_lista() {
        let v: serde_json::Value = serde_json::from_str(r#"{"schema":1,"entitlements":[
            {"productId":"9NNX1VVR3KNQ","status":"Active","isPositron":false,"sharingSource":"None"},
            {"productId":"9NNX1VVR3KNQ","status":"Active","isPositron":false,"sharingSource":"None"},
            {"productId":"9XXXXXXXXXXX","status":"Revoked","isPositron":false,"sharingSource":"None"},
            {"productId":"9GAMEPASS001","status":"Active","isPositron":true,"sharingSource":"None"}]}"#).unwrap();
        assert_eq!(direitos_ativos(&v), vec![("9NNX1VVR3KNQ".to_string(), false), ("9GAMEPASS001".to_string(), true)]);
    }

    #[test]
    fn o_title_id_sai_do_microsoftgame_config() {
        let pasta = std::env::temp_dir().join(format!("vitrine-titleid-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("MicrosoftGame.Config"), "<Game><TitleId>3F327694</TitleId></Game>").unwrap();
        assert_eq!(title_id(&pasta.join("JOGO.exe")), Some(0x3F32_7694));
        std::fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn o_title_id_vem_da_raiz_do_pacote_com_o_executavel_numa_subpasta() {
        let pasta = std::env::temp_dir().join(format!("vitrine-titleid-sub-{}", std::process::id()));
        let fundo = pasta.join(".vitrine-jogar").join("Jogo").join("Binaries").join("WinGDK");
        std::fs::create_dir_all(&fundo).unwrap();
        std::fs::write(pasta.join(".vitrine-jogar").join("MicrosoftGame.Config"), "<Game><TitleId>1A2B3C4D</TitleId></Game>").unwrap();
        assert_eq!(title_id(&fundo.join("Jogo-WinGDK-Shipping.exe")), Some(0x1A2B_3C4D));
        // A mais perto vale: um MicrosoftGame.Config na própria pasta ganha do da raiz.
        std::fs::write(fundo.join("MicrosoftGame.Config"), "<Game><TitleId>00000042</TitleId></Game>").unwrap();
        assert_eq!(title_id(&fundo.join("Jogo-WinGDK-Shipping.exe")), Some(0x42));
        std::fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn a_pasta_do_jogo_nao_leva_o_que_o_windows_recusa() {
        assert_eq!(nome_de_pasta("Halo: The Master Chief Collection"), "Halo  The Master Chief Collection");
        assert_eq!(nome_de_pasta(" ..."), "Jogo da Microsoft Store");
    }

    #[test]
    fn jogo_com_anti_cheat_vai_para_o_app_xbox() {
        let raiz = std::env::temp_dir().join(format!("vitrine-ac-{}", std::process::id()));
        let (eac, limpo, be) = (raiz.join("eac"), raiz.join("limpo"), raiz.join("be"));
        for p in [&eac, &limpo, &be] { std::fs::create_dir_all(p).unwrap(); }
        std::fs::write(eac.join("MicrosoftGame.Config"), r#"<Executable Name="start_protected_game.exe" />"#).unwrap();
        std::fs::write(limpo.join("MicrosoftGame.Config"), r#"<Executable Name="Game.exe" />"#).unwrap();
        std::fs::create_dir_all(be.join("BattlEye")).unwrap();
        assert_eq!(anti_cheat(&eac), Some("Easy Anti-Cheat"));
        assert_eq!(anti_cheat(&be), Some("BattlEye"));
        assert_eq!(anti_cheat(&limpo), None);
        assert_eq!(pagina_no_app_xbox("9P4X..."), "msxbox://game/?productId=9P4X...");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn pacote_marcador_vai_para_o_app_xbox() {
        let base = std::env::temp_dir().join(format!("vitrine-marcador-{}", std::process::id()));
        let (stub, jogo) = (base.join("stub"), base.join("jogo"));
        std::fs::create_dir_all(&stub).unwrap();
        std::fs::create_dir_all(&jogo).unwrap();
        std::fs::write(stub.join("MicrosoftGame.Config"), r#"<Game><ExecutableList><Executable Name="GDKStubGame.exe" TargetDeviceFamily="PC" /></ExecutableList><ShellVisuals DefaultDisplayName="Watch Dogs 2" PublisherDisplayName="Ubisoft" /></Game>"#).unwrap();
        std::fs::write(jogo.join("MicrosoftGame.Config"), r#"<Game><ExecutableList><Executable Name="Game.exe" /></ExecutableList><ShellVisuals PublisherDisplayName="Xbox Game Studios" /></Game>"#).unwrap();
        assert_eq!(marcador(&stub).as_deref(), Some("Ubisoft"));
        assert_eq!(so_pelo_app_xbox(&stub).as_deref(), Some("é instalado pelo Ubisoft Connect"));
        assert_eq!(marcador(&jogo), None);
        assert_eq!(so_pelo_app_xbox(&jogo), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O Gears of War: E-Day baixado de verdade, e se este PC tem o app Xbox.
    #[test]
    #[ignore = "usa a pasta real do jogo"]
    fn o_e_day_baixado_tem_anti_cheat() {
        println!("anti-cheat: {:?} | app Xbox: {}", anti_cheat(&pasta_do_jogo("Gears of War: E-Day")), tem_app_xbox());
    }
}

#[cfg(test)]
mod conta_do_pc {
    /// Roda a importação da conta de PC Windows e mostra só o erro do `xodus-cli`, nunca
    /// o conteúdo da conta.
    #[test]
    #[ignore = "usa a conta de verdade"]
    fn importa_e_mostra_o_erro() {
        let cli = std::path::PathBuf::from(std::env::var("VITRINE_XODUS_CLI").expect("VITRINE_XODUS_CLI"));
        let json = crate::xbox_windows::conta_json().expect("conta de PC");
        let v: serde_json::Value = serde_json::from_slice(&json).expect("json");
        let chaves = |x: &serde_json::Value| x.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        println!("chaves: raiz {:?} | device {:?} | user {:?} | sts {:?}", chaves(&v), chaves(&v["device"]), chaves(&v["user"]), chaves(&v["user"]["sts"]));
        let mut filho = std::process::Command::new(&cli).arg("import-account")
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
            .spawn().unwrap();
        use std::io::Write;
        filho.stdin.take().unwrap().write_all(&json).unwrap();
        let saida = filho.wait_with_output().unwrap();
        println!("status {:?}\nstdout {}\nstderr {}", saida.status, String::from_utf8_lossy(&saida.stdout), String::from_utf8_lossy(&saida.stderr));
    }
}

#[cfg(test)]
mod biblioteca_real {
    /// A biblioteca de verdade, até os produtos com nome e capa. Imprime só contagens e
    /// três títulos.
    #[test]
    #[ignore = "usa a conta de verdade"]
    fn a_biblioteca_vira_jogos_de_pc() {
        let cli = std::path::PathBuf::from(r"C:\Users\admin\.vt0\release\media\xodus-cli.exe");
        let lista = super::json(&cli, &["library", "--json", "--market", super::MERCADO]).expect("biblioteca");
        let ids = super::direitos_ativos(&lista);
        let produtos = super::catalogo(&ids);
        println!("direitos {} | jogos de PC {} | com capa {}", ids.len(), produtos.len(), produtos.iter().filter(|p| !p.capa.is_empty()).count());
        for p in produtos.iter().take(3) { println!("  {} {}", p.id, p.titulo); }
        assert!(!produtos.is_empty());
    }
}

#[cfg(test)]
mod testes_de_atualizacao {
    use super::*;

    #[test]
    fn le_a_versao_instalada_do_manifesto() {
        let xml = r#"<?xml version="1.0"?><Package IgnorableNamespaces="uap" xmlns="x"><Identity Name="Microsoft.Fairlightbasegame" Publisher="CN=Microsoft Corporation" Version="1.4.1.0" ProcessorArchitecture="x64" /><Dependencies><TargetDeviceFamily MinVersion="10.0.19041.0" /></Dependencies></Package>"#;
        assert_eq!(versao_do_manifesto(xml).as_deref(), Some("1.4.1.0"));
        assert_eq!(versao_do_manifesto("<Package></Package>"), None);
    }

    #[test]
    fn le_a_versao_da_loja_do_campo_ou_do_nome_do_pacote() {
        // As duas respostas são reais (Metal Slug e Gears of War: E-Day, em 12/11/2026).
        let com_campo = serde_json::json!({ "version": "2.2.0.0.e00c69fe-1973-42e3-94e8-3f149a4ff7e4", "files": [] });
        assert_eq!(versao_na_loja(&com_campo).as_deref(), Some("2.2.0.0"));
        let so_arquivos = serde_json::json!({ "files": [
            { "fileName": "update-1.5.12396.0.0178c36c-5011-4e67-99cc-d0eee15238f9.xsp" },
            { "fileName": "Microsoft.Fairlightbasegame_1.4.1.0_x64__8wekyb3d8bbwe.msixvc" },
        ] });
        assert_eq!(versao_na_loja(&so_arquivos).as_deref(), Some("1.4.1.0"));
        assert_eq!(versao_na_loja(&serde_json::json!({ "files": [] })), None);
    }

    #[test]
    fn so_oferece_quando_a_loja_esta_na_frente() {
        assert!(mais_nova("1.4.1.0", "1.4.2.0"));
        assert!(mais_nova("1.5.9.0", "1.5.12620.0"), "compara número, não texto");
        assert!(!mais_nova("1.4.1.0", "1.4.1.0"));
        assert!(!mais_nova("1.4.2.0", "1.4.1.0"), "versão instalada à frente não é atualização");
        assert!(!mais_nova("1.4.1", "1.4.2.0"), "versão ilegível não oferece nada");
    }
}

#[cfg(test)]
mod conferencia_real {
    use super::*;

    /// Com a conta e os jogos deste PC: a versão instalada e a da loja de cada um.
    /// `cargo test --bin vitrine versoes_dos_jogos_instalados -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn versoes_dos_jogos_instalados() {
        let cli = ferramenta().or_else(|| Some(PathBuf::from("vendor/xodus/xodus-cli.exe")).filter(|p| p.is_file())).expect("sem xodus-cli");
        for (id, titulo) in [("C5DB629HCWPK", "ACA NEOGEO METAL SLUG"), ("9N4PT8HGCDHQ", "Gears of War: E-Day")] {
            let instalada = versao_instalada(&pasta_do_jogo(titulo));
            let loja = pacote_para_pc(&cli, id).and_then(|c| json_cmd(comando_de(&cli, id), &["package-files", &c]).ok()).and_then(|v| versao_na_loja(&v));
            println!("{titulo}: instalado={} instalada={instalada:?} loja={loja:?} oferta={:?}", instalado(titulo), atualizacao(&cli, id, &pasta_do_jogo(titulo)));
            assert!(instalada.is_some() && loja.is_some(), "{titulo}");
        }
    }
}
