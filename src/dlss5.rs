//! O submenu "DLSS 5" do menu rápido: os ajustes do DLSS 5 (NVIDIA Neural Rendering) do jogo
//! aberto, pelo controle.
//!
//! O DLSS 5 chega aos jogos por mods, e cada um guarda os ajustes do seu jeito: três famílias de
//! add-on do ReShade (no `ReShade.ini`) e o OptiScaler (no `OptiScaler.ini`). Todos leem o arquivo
//! só quando o jogo abre. Por isso cada mudança vai para dois lugares: o arquivo do mod, para as
//! próximas vezes, e o jogo aberto, por uma DLL nossa (`native/dlss5`) que fica na pasta dele e
//! troca os valores na conversa do mod com a DLL da NVIDIA. Sem ela (a primeira partida depois de
//! instalar o mod), só o arquivo: a linha diz que vale quando o jogo abrir de novo.
//!
//! Tudo que toca o disco ou o jogo mora numa thread: a pasta pode estar noutro PC da rede.
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

/// A nossa DLL, como add-on do ReShade e como plugin do OptiScaler.
pub const ADDON: &str = "matrix-dlss5.addon64";
/// A mesma para o jogo de 32 bits, que só liga e desliga: os valores passam pelo ajudante.
const ADDON32: &str = "matrix-dlss5.addon32";
pub const NOSSAS: [&str; 2] = [ADDON, ADDON32];
/// O programa de 64 bits em que o Uplift roda o DLSS 5 de um jogo que não pode rodá-lo (o de 32
/// bits, e às vezes um de Vulkan). Vive enquanto o DLSS 5 está ligado.
pub const AJUDANTE: &str = "gitc-uplift-helper64.exe";
const ASI: &str = "matrix-dlss5.asi";
/// A marca de um arquivo que conversa com o DLSS 5 (e não só o acompanha).
const MARCA: &[u8] = b"DLSSNR.Intensity";

/* ------------------------------------------------------------------ */
/* Os mods e os ajustes                                                */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Familia {
    /// `renodx-dlss5` e `renodx-neural`.
    RenoDx,
    /// `renodx-dlss`.
    RenoDxDlss,
    /// `gitc-uplift`.
    Uplift,
    OptiScaler,
    /// Um mod que não se conhece: dá para ajustar o jogo aberto, mas não o arquivo dele.
    Outro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id { Ligado, Intensidade, Estilo, Detalhe, Pele, Contraste, Luz, Mascara, Interface, Cor, Mistura, Modelo, Resolucao, Passadas, Antes, Menu, Padrao }

/// Na ordem da tela.
const TODOS: [Id; 15] = [Id::Ligado, Id::Intensidade, Id::Estilo, Id::Detalhe, Id::Pele, Id::Contraste, Id::Luz, Id::Mascara, Id::Interface, Id::Cor, Id::Mistura, Id::Modelo, Id::Resolucao, Id::Passadas, Id::Antes];

/// Os que mudam com o jogo aberto, na ordem de `NOMES` em `native/dlss5/matrix_dlss5.cpp`.
const VIVOS: [Id; 9] = [Id::Intensidade, Id::Detalhe, Id::Pele, Id::Contraste, Id::Luz, Id::Mascara, Id::Estilo, Id::Interface, Id::Modelo];

/// O que uma linha aceita. As forças são 0 a 1 aqui, qualquer que seja a conta do arquivo.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tipo { Chave, Forca { min: f32, max: f32 }, Escolha(&'static [&'static str]), Conta { min: f32, max: f32 } }

const PASSO: f32 = 0.05;
const ESTILOS: &[&str] = &["Padrão", "Natural", "Cinema"];
const TRES: &[&str] = &["Automática", "Desligada", "Ligada"];

impl Familia {
    fn secao(self, id: Id) -> &'static str {
        match self {
            Self::RenoDx => "RenoDX.DLSS5",
            Self::RenoDxDlss if matches!(id, Id::Ligado | Id::Interface) => "RENODX-DLSS",
            Self::RenoDxDlss => "RENODX-DLSS-preset1",
            Self::Uplift => "Uplift",
            Self::OptiScaler => "DlssNr",
            Self::Outro => "",
        }
    }

    /// O nome do ajuste no arquivo do mod. `None`: ele não tem esse.
    fn chave(self, id: Id) -> Option<&'static str> {
        use Id::*;
        Some(match (self, id) {
            (_, Menu | Padrao) | (Self::Outro, _) => return None,
            (Self::RenoDx, i) => match i {
                Ligado => "NeuralUplift", Intensidade => "NRIntensity", Estilo => "NRStyle", Detalhe => "NRLocalStructure", Pele => "NRSkinStructure",
                Contraste => "NRLocalTone", Luz => "NRGlobalTone", Mascara => "NRAutoMask", Interface => "NRUICorrection", Cor => "NRColorStrength",
                Mistura => "NRTransferStrength", Modelo => "NRPreset", Resolucao => "NRResolutionScale", Passadas => "NRPasses", _ => "NRPreUpscale",
            },
            (Self::RenoDxDlss, i) => match i {
                Ligado => "DirectNeuralRenderingHookStage", Intensidade => "DirectNeuralRenderingIntensity", Estilo => "DirectNeuralRenderingStyle",
                Detalhe => "DirectNeuralRenderingLocalStructureStrength", Pele => "DirectNeuralRenderingSkinStructureStrength",
                Contraste => "DirectNeuralRenderingLocalToneStrength", Mascara => "DirectNeuralRenderingAutoMask", Interface => "DirectNeuralRenderingUiCorrectionMode",
                Modelo => "DirectNeuralRenderingPreset", Resolucao => "DirectNeuralRenderingProcessingScale", Passadas => "DirectNeuralRenderingPassCount",
                _ => return None,
            },
            (Self::Uplift, i) => match i {
                Ligado => "MatrixLigado", Intensidade => "Intensity", Estilo => "Style", Detalhe => "LocalStructure", Pele => "SkinStructure", Contraste => "LocalTone",
                Luz => "GlobalTone", Mascara => "AutoMask", Interface => "UICorrection", Cor => "ColorStrength", Mistura => "TransferStrength", Modelo => "Preset",
                Resolucao => "ResolutionScale", Passadas => "PassCount", _ => "PreUpscale",
            },
            (Self::OptiScaler, i) => match i {
                Ligado => "Enabled", Intensidade => "Intensity", Estilo => "Style", Detalhe => "LocalStructure", Pele => "SkinStructure", Contraste => "LocalTone",
                Mascara => "AutoMask", Cor => "ColourStrength", Mistura => "TransferStrength", Modelo => "Preset", Resolucao => "WorkingScale", Passadas => "Passes",
                Antes => "RunBeforeSR",
                _ => return None,
            },
        })
    }

    /// No arquivo, em porcentagem ("90"), e não em fração ("0.9").
    fn em_cem(self, id: Id) -> bool { id == Id::Resolucao && matches!(self, Self::RenoDxDlss | Self::Uplift) }

    /// O -1 da pele, "segue o detalhe geral".
    fn pele_segue(self) -> bool { matches!(self, Self::RenoDx | Self::OptiScaler) }

    fn tipo(self, id: Id) -> Tipo {
        match id {
            Id::Ligado | Id::Mascara | Id::Antes => Tipo::Chave,
            Id::Interface if self == Self::RenoDxDlss => Tipo::Escolha(TRES),
            Id::Interface => Tipo::Chave,
            Id::Estilo => Tipo::Escolha(ESTILOS),
            Id::Modelo => Tipo::Conta { min: 0.0, max: if self == Self::RenoDx { 5.0 } else { 3.0 } },
            Id::Passadas => Tipo::Conta { min: 1.0, max: if self == Self::OptiScaler { 3.0 } else { 4.0 } },
            Id::Resolucao => Tipo::Forca { min: 0.35, max: 1.0 },
            _ => Tipo::Forca { min: 0.0, max: 1.0 },
        }
    }

    fn padrao(self, id: Id) -> f32 {
        match id {
            Id::Pele if self.pele_segue() => -1.0,
            Id::Ligado => if matches!(self, Self::OptiScaler | Self::Uplift) { 0.0 } else { 1.0 },
            Id::Estilo | Id::Modelo | Id::Antes | Id::Interface => 0.0,
            _ => 1.0,
        }
    }

    /// O texto do arquivo para um valor.
    fn escreve(self, id: Id, v: f32) -> String {
        match (self, id) {
            // O estágio: 0 desligado, 2 depois do DLSS (o de fábrica do mod).
            (Self::RenoDxDlss, Id::Ligado) => if v > 0.5 { "2" } else { "0" }.into(),
            (Self::OptiScaler, Id::Ligado | Id::Mascara | Id::Antes) => if v > 0.5 { "true" } else { "false" }.into(),
            _ if self.em_cem(id) => format!("{:.0}", v * 100.0),
            _ if matches!(self.tipo(id), Tipo::Forca { .. }) => format!("{}", (v * 1000.0).round() / 1000.0),
            _ => format!("{v:.0}"),
        }
    }

    fn entende(self, id: Id, texto: &str) -> Option<f32> {
        let t = texto.trim();
        if t.eq_ignore_ascii_case("true") { return Some(1.0); }
        if t.eq_ignore_ascii_case("false") { return Some(0.0); }
        // "auto" (OptiScaler) não é número: vale o de fábrica.
        let v: f32 = t.parse().ok().filter(|v: &f32| v.is_finite())?;
        Some(match self.tipo(id) {
            Tipo::Chave => (v > 0.0) as u8 as f32,
            _ if self.em_cem(id) => v / 100.0,
            _ => v,
        })
    }
}

impl Id {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Ligado => "DLSS 5",
            Self::Intensidade => "Intensidade",
            Self::Estilo => "Estilo",
            Self::Detalhe => "Detalhe geral",
            Self::Pele => "Pele e rosto",
            Self::Contraste => "Contraste local",
            Self::Luz => "Luz geral",
            Self::Mascara => "Máscara automática",
            Self::Interface => "Proteger a interface",
            Self::Cor => "Cor do modelo",
            Self::Mistura => "Força da mistura",
            Self::Modelo => "Modelo",
            Self::Resolucao => "Resolução do modelo",
            Self::Passadas => "Passadas",
            Self::Antes => "Rodar antes do DLSS",
            Self::Menu => "Menu completo do mod",
            Self::Padrao => "Voltar ao padrão",
        }
    }

    pub fn explica(self) -> &'static str {
        match self {
            Self::Ligado => "Liga ou desliga o DLSS 5 neste jogo.",
            Self::Intensidade => "O quanto a imagem do DLSS 5 aparece. Em 0% fica a imagem original do jogo.",
            Self::Estilo => "O jeito da imagem: o padrão da NVIDIA, um mais natural ou um de cinema.",
            Self::Detalhe => "O quanto ele refaz texturas, roupas e cenário. Menos deixa a imagem mais fiel ao jogo.",
            Self::Pele => "O quanto ele refaz a pele e o rosto dos personagens. No automático, segue o detalhe geral.",
            Self::Contraste => "A força das luzes e sombras que ele refaz em cada canto da cena.",
            Self::Luz => "O quanto ele muda a luz da cena inteira.",
            Self::Mascara => "Deixa o DLSS 5 achar sozinho as pessoas da cena e cuidar melhor delas.",
            Self::Interface => "Evita que ele mexa na vida, no mapa e nos textos do jogo.",
            Self::Cor => "O quanto das cores dele entra na imagem. Em 0% ficam as cores do jogo.",
            Self::Mistura => "O quanto da luz e do detalhe dele entra na imagem final.",
            Self::Modelo => "Qual modelo da NVIDIA usar. O 0 é o de fábrica.",
            Self::Resolucao => "Em que tamanho ele trabalha. Menos pesa menos na placa de vídeo e perde nitidez.",
            Self::Passadas => "Quantas vezes ele roda em cada quadro. Cada uma a mais pesa o mesmo que a primeira.",
            Self::Antes => "Roda antes do aumento de resolução. Pesa menos e muda o resultado.",
            Self::Menu => "Volta ao jogo e abre o menu do próprio mod, com o resto dos ajustes.",
            Self::Padrao => "Põe os ajustes desta lista como vieram de fábrica. Ligado ou desligado fica como está.",
        }
    }
}

/* ------------------------------------------------------------------ */
/* O arquivo do mod                                                    */
/* ------------------------------------------------------------------ */

/// O valor de uma chave, se estiver lá.
pub(crate) fn ini_ler<'a>(texto: &'a str, secao: &str, chave: &str) -> Option<&'a str> {
    let mut dentro = false;
    for l in texto.lines() {
        let l = l.trim().trim_start_matches('\u{feff}');
        if let Some(c) = l.strip_prefix('[') { dentro = c.strip_suffix(']').is_some_and(|c| c.trim().eq_ignore_ascii_case(secao)); continue; }
        if !dentro || l.starts_with(';') || l.starts_with('#') { continue; }
        if let Some((n, v)) = l.split_once('=') { if n.trim().eq_ignore_ascii_case(chave) { return Some(v.trim()); } }
    }
    None
}

/// O texto sem a chave: o mod volta a usar o de fábrica dele.
pub(crate) fn ini_sem(texto: &str, secao: &str, chave: &str) -> String {
    let mut dentro = false;
    let mut saida = String::with_capacity(texto.len());
    for l in texto.split_inclusive('\n') {
        let t = l.trim();
        if let Some(c) = t.strip_prefix('[') { dentro = c.strip_suffix(']').is_some_and(|c| c.trim().eq_ignore_ascii_case(secao)); }
        else if dentro && t.split('=').next().is_some_and(|n| n.trim().eq_ignore_ascii_case(chave)) { continue; }
        saida.push_str(l);
    }
    saida
}

/// Onde está o DLSS 5 de um jogo.
#[derive(Clone, Debug)]
pub struct Achado {
    pub familia: Familia,
    /// A pasta do executável que roda o DLSS 5.
    dir: PathBuf,
    ini: PathBuf,
    /// Onde a nossa DLL fica para o mod carregá-la.
    nossa: PathBuf,
    /// Os ajustes que este mod conhece (cada versão tem os seus).
    tem: BTreeSet<Id>,
    /// A tecla que liga e desliga no próprio mod.
    tecla: Option<u32>,
    /// Há um menu do ReShade para abrir.
    menu: bool,
    /// O jogo é de 32 bits: o DLSS 5 roda no ajudante.
    x32: bool,
}

fn contem(dados: &[u8], o_que: &[u8]) -> bool { memchr::memmem::find(dados, o_que).is_some() }

fn arquivos(dir: &Path) -> Vec<PathBuf> { std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect() }
fn nome_de(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default() }
fn texto_de(p: &Path) -> String { String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned() }

fn familia_de(dados: &[u8]) -> Option<Familia> {
    if !contem(dados, MARCA) { return None; }
    Some(if contem(dados, b"RenoDX.DLSS5") { Familia::RenoDx }
        else if contem(dados, b"DirectNeuralRendering") { Familia::RenoDxDlss }
        else if contem(dados, b"StartEnabled") && contem(dados, b"Uplift") { Familia::Uplift }
        else { Familia::Outro })
}

fn conhece(familia: Familia, dados: &[u8]) -> BTreeSet<Id> {
    if familia == Familia::Outro { return VIVOS.into_iter().filter(|i| *i != Id::Modelo).collect(); }
    TODOS.into_iter().filter(|&i| familia.chave(i).is_some_and(|c| contem(dados, c.as_bytes())) || familia == Familia::Uplift && i == Id::Ligado).collect()
}

impl Familia {
    /// O nome por que o mod é conhecido.
    pub fn nome(self) -> &'static str {
        match self {
            Self::RenoDx => "RenoDX DLSS 5",
            Self::RenoDxDlss => "RenoDX DLSS",
            Self::Uplift => "GITC Uplift",
            Self::OptiScaler => "OptiScaler",
            Self::Outro => "Outro mod",
        }
    }
}

/// O Uplift acabou de entrar ou de sair pela ficha: a nossa DLL já fica para a primeira partida (ou
/// sai com ele). Ele abre sempre desligado; aqui passa a ligar sozinho, que quem instalou quer ver.
pub fn mudou_pela_ficha(dir: &Path) {
    let achado = preparar(dir);
    let Some(ini) = achado.map(|a| a.ini).or_else(|| Some(dir.join("ReShade.ini")).filter(|i| i.is_file())) else { return };
    let tem = achar(dir).is_some_and(|a| a.familia == Familia::Uplift);
    crate::renodx::ini_mexer(&ini, |t| Some(if tem { crate::renodx::ini_com(t, "Uplift", "MatrixLigado", "1") } else { ini_sem(t, "Uplift", "MatrixLigado") }));
}

/// A pasta dos add-ons: o ReShade aceita outra que não a do jogo.
pub(crate) fn pasta_dos_addons(dir: &Path) -> PathBuf {
    ini_ler(&texto_de(&dir.join("ReShade.ini")), "ADDON", "AddonPath").filter(|v| !v.is_empty()).map(|v| dir.join(v)).filter(|p| p.is_dir()).unwrap_or_else(|| dir.to_path_buf())
}

fn achar_em(dir: &Path) -> Option<Achado> {
    let reshade_ini = dir.join("ReShade.ini");
    let texto = texto_de(&reshade_ini);
    let addons = pasta_dos_addons(dir);
    let todos = arquivos(dir);
    let doutra = if addons == dir { Vec::new() } else { arquivos(&addons) };
    // Dois mods na pasta: fica o que se conhece melhor.
    let ordem = |f: Familia| match f { Familia::RenoDx => 0, Familia::RenoDxDlss => 1, Familia::Uplift => 2, _ => 3 };
    let mut achado: Option<(Familia, BTreeSet<Id>, bool)> = None;
    for p in todos.iter().chain(&doutra) {
        let n = nome_de(p);
        let x32 = n.ends_with(".addon32");
        if !x32 && !n.ends_with(".addon64") || NOSSAS.contains(&n.as_str()) { continue; }
        let Ok(dados) = std::fs::read(p) else { continue };
        // O de 32 bits não fala com a NVIDIA, só com o ajudante. Dos outros mods, nenhum tem um assim.
        let f = if x32 { contem(&dados, AJUDANTE.as_bytes()).then_some(Familia::Uplift) } else { familia_de(&dados) };
        let Some(f) = f else { continue };
        if achado.as_ref().is_none_or(|(a, ..)| ordem(f) < ordem(*a)) { achado = Some((f, conhece(f, &dados), x32)); }
    }
    if let Some((familia, tem, x32)) = achado {
        let tecla = if familia == Familia::Uplift { Some(PEDE_UPLIFT) } else { (familia == Familia::RenoDx).then(|| ini_ler(&texto, "RenoDX.DLSS5", "NRToggleKey").and_then(|v| v.parse().ok()).unwrap_or(117)).filter(|t| (1..255).contains(t)) };
        return Some(Achado { familia, dir: dir.into(), ini: reshade_ini, nossa: addons.join(if x32 { ADDON32 } else { ADDON }), tem, tecla, menu: crate::renodx::na_pasta(dir).reshade.is_some(), x32 });
    }
    // O OptiScaler: há versões sem o DLSS 5 com a seção dele sobrando no arquivo, então quem diz é a DLL.
    let ini = dir.join("OptiScaler.ini");
    if !ini.is_file() { return None; }
    let opti = todos.iter().filter(|p| {
        let n = nome_de(p);
        (n.ends_with(".dll") || n.ends_with(".asi")) && !n.starts_with("nvngx") && p.metadata().is_ok_and(|m| (8 << 20..64 << 20).contains(&m.len()))
    }).filter_map(|p| std::fs::read(p).ok()).find(|d| contem(d, MARCA) && contem(d, b"OptiScaler"))?;
    let texto = texto_de(&ini);
    let plugins = match ini_ler(&texto, "Plugins", "Path").filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("auto")) {
        Some(v) => dir.join(v),
        None if dir.join("OptiScaler").is_dir() => dir.join("OptiScaler").join("plugins"),
        None => dir.join("plugins"),
    };
    Some(Achado { familia: Familia::OptiScaler, dir: dir.into(), ini, nossa: plugins.join(ASI), tem: conhece(Familia::OptiScaler, &opti), tecla: None, menu: false, x32: false })
}

/// O DLSS 5 de um jogo, pela pasta do executável. Há mod que, num jogo de 32 bits, o roda num
/// programa à parte dentro de `host64`.
pub fn achar(dir: &Path) -> Option<Achado> {
    achar_em(dir).or_else(|| Some(dir.join("host64")).filter(|d| d.is_dir()).and_then(|d| achar_em(&d)))
}

/* ------------------------------------------------------------------ */
/* A nossa DLL na pasta do jogo                                        */
/* ------------------------------------------------------------------ */

fn dll_de_fabrica(nome: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // Nos testes o executável fica em `deps/`, um nível abaixo de `media/`.
    exe.ancestors().skip(1).take(2).map(|d| d.join("media").join("dlss5").join(nome)).find(|p| p.is_file())
}

/// Põe a DLL onde o mod a carrega. Com o jogo aberto, ela vale da próxima vez.
fn por(a: &Achado, dll: &Path) -> std::io::Result<()> {
    let dados = std::fs::read(dll)?;
    if std::fs::read(&a.nossa).ok().as_deref() != Some(&dados[..]) {
        if let Some(d) = a.nossa.parent() { std::fs::create_dir_all(d)?; }
        std::fs::write(&a.nossa, &dados)?;
    }
    if a.familia == Familia::OptiScaler {
        /* O OPTISCALER SÓ CARREGA PLUGINS COM A CHAVE LIGADA. Se ela está desligada e há outro
         * plugin na pasta, alguém o quis parado: fica como está. */
        let outro = a.nossa.parent().is_some_and(|d| arquivos(d).iter().any(|p| nome_de(p).ends_with(".asi") && nome_de(p) != ASI));
        crate::renodx::ini_mexer(&a.ini, |t| {
            let ligado = ini_ler(t, "Plugins", "LoadAsiPlugins").is_some_and(|v| v.eq_ignore_ascii_case("true"));
            (!ligado && !outro).then(|| crate::renodx::ini_com(t, "Plugins", "LoadAsiPlugins", "true"))
        });
    }
    Ok(())
}

/// Procura o DLSS 5 e deixa a DLL no lugar; se o mod saiu da pasta, a DLL sai também.
fn preparar(dir: &Path) -> Option<Achado> {
    let achado = achar(dir);
    match &achado {
        Some(a) => {
            if let Some(dll) = dll_de_fabrica(if a.x32 { ADDON32 } else { ADDON }) {
                if let Err(e) = por(a, &dll) { eprintln!("dlss5: a DLL não entrou em {}: {e}", a.nossa.display()); }
            }
            // A de 64 bits vai junto: é a que entra no ajudante. O ReShade de 32 não a carrega.
            if let Some(dll) = dll_de_fabrica(ADDON).filter(|_| a.x32) {
                let _ = por(&Achado { nossa: a.nossa.with_file_name(ADDON), ..a.clone() }, &dll);
            }
        }
        None => for d in [dir.to_path_buf(), dir.join("host64")] {
            for p in [d.join(ADDON), d.join(ADDON32), d.join("OptiScaler").join("plugins").join(ASI), d.join("plugins").join(ASI)] {
                if p.is_file() { let _ = std::fs::remove_file(p); }
            }
        },
    }
    achado
}

fn dir_do_jogo(nome: &str, alvo: &str, steam: u32) -> Option<PathBuf> {
    let exe = if steam != 0 {
        let pasta = crate::installed::steam_games().into_iter().find(|j| j.app_id == steam)?.install_dir;
        crate::renodx::executavel_do_jogo(&pasta, nome, None)?
    } else { Some(PathBuf::from(alvo)).filter(|p| p.is_file())? };
    exe.parent().map(Path::to_path_buf)
}

/// Antes de abrir: os mods só carregam a DLL na partida que começa com ela lá. Um disco lento da
/// rede não segura o jogo: passado o prazo, ela termina de entrar sozinha.
pub fn antes_de_abrir(nome: &str, alvo: &str, steam: u32) {
    let (nome, alvo) = (nome.to_string(), alvo.to_string());
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("matrix-dlss5-antes".into()).spawn(move || {
        if let Some(d) = dir_do_jogo(&nome, &alvo, steam) { let _ = preparar(&d); }
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_secs(2));
}

/* ------------------------------------------------------------------ */
/* O jogo aberto                                                       */
/* ------------------------------------------------------------------ */

/// O quadro de avisos que a DLL cria dentro do jogo. A conta é a de `native/dlss5/placa.h`.
struct Placa { mapa: windows::Win32::Foundation::HANDLE, evento: windows::Win32::Foundation::HANDLE, base: *mut u8 }
const TAMANHO: usize = 232;
const MAGIA: u32 = 0x354C_444D;
const ARMAR: usize = 8;
const ESTADO: usize = 12;
const QUADROS: usize = 16;
const TECLA: usize = 32;
const TECLA_SEQ: usize = 36;
const TECLA_FEITA: usize = 40;
const MOD_LIGADO: usize = 44;
/// O Uplift não tem tecla de fábrica: a DLL o liga pela configuração do ReShade (este número + 0 ou 1).
const PEDE_UPLIFT: u32 = 0x10000;

impl Placa {
    fn abrir(pid: u32) -> Option<Self> {
        use windows::{core::HSTRING, Win32::{Foundation::CloseHandle, System::{Memory::*, Threading::{OpenEventW, EVENT_MODIFY_STATE}}}};
        unsafe {
            let mapa = OpenFileMappingW((FILE_MAP_READ | FILE_MAP_WRITE).0, false, &HSTRING::from(format!("Local\\MatrixDlss5-{pid}"))).ok()?;
            let Ok(evento) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(format!("Local\\MatrixDlss5-{pid}-ev"))) else { let _ = CloseHandle(mapa); return None };
            let base = MapViewOfFile(mapa, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, TAMANHO).Value as *mut u8;
            let p = Self { mapa, evento, base };
            (!base.is_null() && p.le(0) == MAGIA && p.le(4) == 1).then_some(p)
        }
    }
    fn le(&self, em: usize) -> u32 { unsafe { (self.base.add(em) as *const u32).read_volatile() } }
    fn poe(&self, em: usize, v: u32) { unsafe { (self.base.add(em) as *mut u32).write_volatile(v) } }
    fn quadros(&self) -> u64 { unsafe { (self.base.add(QUADROS) as *const u64).read_volatile() } }
    fn chama(&self) { unsafe { let _ = windows::Win32::System::Threading::SetEvent(self.evento); } }
    /// O tipo (0: o mod ainda não mandou nenhum) e o último valor dele.
    fn visto(&self, i: usize) -> (u32, f32) { (self.le(48 + 20 * i), f32::from_bits(self.le(52 + 20 * i))) }
    /// Troca `base` (o valor do mod; NaN é o primeiro que vier) por `v`.
    fn pede(&self, i: usize, base: f32, v: f32) {
        let o = 48 + 20 * i;
        self.poe(o + 12, v.to_bits());
        self.poe(o + 8, base.to_bits());
        std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
        self.poe(o + 16, 1);
    }
}
impl Drop for Placa {
    fn drop(&mut self) {
        use windows::Win32::{Foundation::CloseHandle, System::Memory::{UnmapViewOfFile, MEMORY_MAPPED_VIEW_ADDRESS}};
        unsafe {
            if !self.base.is_null() { let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.base as *mut _ }); }
            let _ = CloseHandle(self.evento);
            let _ = CloseHandle(self.mapa);
        }
    }
}

/// Os processos dos executáveis desta pasta, menos o ajudante do Uplift.
fn processos_da(dir: &Path) -> Vec<u32> {
    let nomes: BTreeSet<String> = arquivos(dir).iter().map(|p| nome_de(p)).filter(|n| n.ends_with(".exe") && n != AJUDANTE).collect();
    processos(|n| nomes.contains(n))
}

/// Os processos com um destes nomes (em minúsculas).
fn processos(serve: impl Fn(&str) -> bool) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut v = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ha = Process32FirstW(snap, &mut e).is_ok();
        while ha {
            let fim = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if serve(&String::from_utf16_lossy(&e.szExeFile[..fim]).to_lowercase()) { v.push(e.th32ProcessID); }
            ha = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    v
}

/// O ajudante do Uplift com a nossa DLL dentro. O jogo o abre e fecha com o DLSS 5.
struct Ajudante { processo: windows::Win32::Foundation::HANDLE, placa: Placa }

impl Ajudante {
    /// O ajudante aberto a partir desta pasta. A DLL entra nele na primeira vez que se olha.
    fn achar(pasta: &Path) -> Option<Self> {
        use windows::Win32::{Foundation::CloseHandle, System::Threading::*};
        let exe = pasta.join(AJUDANTE);
        processos(|n| n == AJUDANTE).into_iter().find_map(|pid| unsafe {
            let direitos = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_CREATE_THREAD | PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
            let processo = OpenProcess(direitos, false, pid).ok()?;
            // O nome não basta: só o desta pasta recebe a DLL.
            let placa = Some(()).filter(|()| caminho_do(processo).is_some_and(|c| mesmo_arquivo(&c, &exe)))
                .and_then(|()| Placa::abrir(pid).or_else(|| { carregar(processo, pid, &pasta.join(ADDON))?; Placa::abrir(pid) }));
            if placa.is_none() { let _ = CloseHandle(processo); }
            placa.map(|placa| Self { processo, placa })
        })
    }
    fn aberto(&self) -> bool {
        unsafe { windows::Win32::System::Threading::WaitForSingleObject(self.processo, 0) == windows::Win32::Foundation::WAIT_TIMEOUT }
    }
}
impl Drop for Ajudante {
    fn drop(&mut self) { unsafe { let _ = windows::Win32::Foundation::CloseHandle(self.processo); } }
}

fn caminho_do(processo: windows::Win32::Foundation::HANDLE) -> Option<PathBuf> {
    use windows::{core::PWSTR, Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32}};
    let mut b = vec![0u16; 32768];
    let mut n = b.len() as u32;
    unsafe { QueryFullProcessImageNameW(processo, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) }.ok()?;
    Some(String::from_utf16_lossy(&b[..n as usize]).into())
}

fn mesmo_arquivo(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Carrega uma DLL num processo de 64 bits. O endereço da `LoadLibraryW` sai do kernel32 DELE.
fn carregar(processo: windows::Win32::Foundation::HANDLE, pid: u32, dll: &Path) -> Option<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{core::{s, w}, Win32::{Foundation::*, System::{Diagnostics::{Debug::WriteProcessMemory, ToolHelp::*}, LibraryLoader::*, Memory::*, Threading::*}}};
    if !dll.is_file() { return None; }
    let texto: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let daqui = GetModuleHandleW(w!("kernel32.dll")).ok()?;
        let funcao = GetProcAddress(daqui, s!("LoadLibraryW"))? as usize;
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid).ok()?;
        let mut m = MODULEENTRY32W { dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut la = None;
        let mut ha = Module32FirstW(foto, &mut m).is_ok();
        while ha && la.is_none() {
            let fim = m.szModule.iter().position(|&c| c == 0).unwrap_or(m.szModule.len());
            if String::from_utf16_lossy(&m.szModule[..fim]).eq_ignore_ascii_case("kernel32.dll") { la = Some(m.modBaseAddr as usize); }
            ha = Module32NextW(foto, &mut m).is_ok();
        }
        let _ = CloseHandle(foto);
        let funcao = la? + funcao.checked_sub(daqui.0 as usize)?;
        let onde = VirtualAllocEx(processo, None, texto.len() * 2, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if onde.is_null() { return None; }
        let entrou = WriteProcessMemory(processo, onde, texto.as_ptr().cast(), texto.len() * 2, None).is_ok();
        let funcao: LPTHREAD_START_ROUTINE = Some(std::mem::transmute::<usize, unsafe extern "system" fn(*mut core::ffi::c_void) -> u32>(funcao));
        let linha = entrou.then(|| CreateRemoteThread(processo, None, 0, funcao, Some(onde), 0, None).ok()).flatten();
        let acabou = linha.map(|t| { let a = WaitForSingleObject(t, 3000) == WAIT_OBJECT_0; let _ = CloseHandle(t); a });
        // Se ela ainda está lendo o nome, o pedaço fica até o ajudante fechar.
        if acabou != Some(false) { let _ = VirtualFreeEx(processo, onde, 0, MEM_RELEASE); }
        acabou.filter(|a| *a).map(|_| ())
    }
}

/* ------------------------------------------------------------------ */
/* A partida                                                           */
/* ------------------------------------------------------------------ */

/// Uma linha pronta para qualquer tema.
#[derive(Clone, Debug, PartialEq)]
pub struct Linha {
    pub id: Id,
    pub valor: String,
    /// A barra das forças.
    pub fracao: Option<f32>,
    /// As de ligar e desligar.
    pub ligada: Option<bool>,
    pub na_hora: bool,
    /// Desligado só na imagem: o modelo continua rodando até o jogo fechar.
    pub pesa: bool,
    /// A linha de outra página com o mesmo desenho (a do quick resume): o que ela diz.
    pub textos: Option<Textos>,
}
/// O que uma linha diz quando não é do DLSS 5.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Textos {
    pub nome: String,
    pub explica: String,
    pub no_a: &'static str,
    /// O que o X faz nela. Vazio: nada.
    pub no_x: &'static str,
    /// A quem o aperto se refere, para o laço principal.
    pub chave: String,
}
impl Linha {
    /// Uma linha de outra página.
    pub fn de_fora(valor: String, textos: Textos) -> Self {
        Linha { id: Id::Padrao, valor, fracao: None, ligada: None, na_hora: false, pesa: false, textos: Some(textos) }
    }
    pub fn nome(&self) -> &str { self.textos.as_ref().map_or(self.id.nome(), |t| &t.nome) }
    pub fn explica(&self) -> &str { self.textos.as_ref().map_or(self.id.explica(), |t| &t.explica) }
    pub fn no_x(&self) -> &'static str { self.textos.as_ref().map_or("", |t| t.no_x) }
    /// As dicas do pé: "[A] Padrão   [B] Voltar".
    pub fn dicas(&self) -> String {
        let lados = if self.quando().is_empty() { "" } else { "[DPAD] Mudar   " };
        let a = if self.no_a().is_empty() { String::new() } else { format!("[A] {}   ", self.no_a()) };
        let x = if self.no_x().is_empty() { String::new() } else { format!("[X] {}   ", self.no_x()) };
        format!("{lados}{a}{x}[B] Voltar")
    }
    /// Quando a mudança vale. Vazio nas ações.
    pub fn quando(&self) -> &'static str {
        if matches!(self.id, Id::Menu | Id::Padrao) { "" } else if self.pesa { "Saiu da imagem. Reabra o jogo para aliviar a placa" } else if self.na_hora { "Muda na hora" } else { "Vale quando o jogo abrir de novo" }
    }
    /// O que o A faz nela.
    pub fn no_a(&self) -> &'static str {
        if let Some(t) = &self.textos { return t.no_a; }
        match self.id {
            Id::Menu => "Abrir",
            Id::Padrao => "Voltar tudo ao padrão",
            _ if self.ligada.is_some() => "Ligar ou desligar",
            Id::Estilo => "Próximo",
            _ => "Padrão",
        }
    }
}

/// O que a tela mostra. Sem ela em `UiState`, o jogo não tem DLSS 5 e o item não aparece.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vista {
    pub linhas: Vec<Linha>,
    pub aviso: String,
}
impl Vista {
    /// "Ligado" ou "Desligado", para o item do menu rápido.
    pub fn resumo(&self) -> &str { self.linhas.iter().find(|l| l.id == Id::Ligado).map_or("", |l| l.valor.as_str()) }
    pub fn e_menu(&self, linha: usize) -> bool { self.linhas.get(linha).is_some_and(|l| l.id == Id::Menu) }

    /// Para as fotos e os testes da tela.
    pub fn exemplo() -> Self {
        let mut p = Partida::nova(Achado {
            familia: Familia::RenoDx, dir: PathBuf::new(), ini: PathBuf::new(), nossa: PathBuf::new(),
            tem: TODOS.into_iter().filter(|i| *i != Id::Luz).collect(), tecla: Some(117), menu: true, x32: false,
        }, "[RenoDX.DLSS5]\nNRIntensity=0.85\nNRStyle=1\n");
        p.exemplo = true;
        p.vista()
    }
}

/// A página de linhas aberta agora: o título, o que vai junto dele e as linhas. A do quick resume
/// (`retomar.rs`) tem o mesmo desenho.
pub fn pagina(ui: &crate::layout::UiState) -> (&'static str, &str, &Vista) {
    static VAZIA: Vista = Vista { linhas: Vec::new(), aviso: String::new() };
    if ui.console.page == crate::console_model::Page::Guardados { return ("Quick resume", "Experimental", &ui.guardados); }
    ("DLSS 5", &ui.running_name, ui.dlss5.as_ref().unwrap_or(&VAZIA))
}

struct Partida {
    a: Achado,
    placa: Option<Placa>,
    /// Onde o DLSS 5 roda à parte: a `placa` só liga e desliga, e os valores passam por aqui.
    ajudante: Option<Ajudante>,
    /// Quando se procurou a DLL no jogo pela última vez.
    procurou: Option<Instant>,
    /// A última mudança. O DLSS 5 leva uns segundos para ligar, e o menu pode já ter fechado.
    mexeu: Option<Instant>,
    /// O que está valendo, na conta daqui.
    mem: BTreeMap<Id, f32>,
    /// O que o mod leu do arquivo dele.
    do_mod: BTreeMap<Id, f32>,
    /// O que a pessoa mudou nesta partida: o texto que havia e o que ficou (`None`: sem a chave).
    mudou: BTreeMap<Id, (Option<String>, Option<String>)>,
    /// Há mudança por gravar, desde quando.
    sujo: Option<Instant>,
    /// O último valor que o mod mandou, para perceber quem mexeu no menu dele.
    vistos: [Option<f32>; VIVOS.len()],
    exemplo: bool,
}

impl Partida {
    fn nova(a: Achado, texto: &str) -> Self {
        let mut p = Self { a, placa: None, ajudante: None, procurou: None, mexeu: None, mem: BTreeMap::new(), do_mod: BTreeMap::new(), mudou: BTreeMap::new(), sujo: None, vistos: Default::default(), exemplo: false };
        p.ler(texto);
        p
    }

    /// Do arquivo para cá, menos o que a pessoa já mudou nesta partida.
    fn ler(&mut self, texto: &str) {
        // Um toque que o mod ainda não leu: o arquivo dele ainda está como antes.
        let tocado = self.placa.as_ref().is_some_and(|p| p.le(TECLA_SEQ) != p.le(TECLA_FEITA));
        for &id in &self.a.tem {
            if self.mudou.contains_key(&id) || id == Id::Ligado && tocado { continue; }
            let f = self.a.familia;
            let v = f.chave(id).and_then(|c| ini_ler(texto, f.secao(id), c))
                .or_else(|| ini_ler(texto, "Uplift", "StartEnabled").filter(|_| (f, id) == (Familia::Uplift, Id::Ligado)))
                .and_then(|t| f.entende(id, t)).unwrap_or_else(|| f.padrao(id));
            self.mem.insert(id, v);
            self.do_mod.insert(id, v);
        }
    }

    fn vale(&self, id: Id) -> f32 { self.mem.get(&id).copied().unwrap_or_else(|| self.a.familia.padrao(id)) }

    /// Onde os valores se trocam: no ajudante, se há um; senão, no próprio jogo.
    fn niveis(&self) -> Option<&Placa> { self.ajudante.as_ref().map(|a| &a.placa).or(self.placa.as_ref().filter(|_| !self.a.x32)) }

    /// A DLL está onde o DLSS 5 roda, e acordada.
    fn vivo(&self) -> bool { self.exemplo || self.niveis().is_some_and(|p| p.le(ESTADO) == 1) }

    fn uplift(&self) -> bool { self.a.tecla == Some(PEDE_UPLIFT) }

    /// Dá para falar com o jogo. O Uplift desligado nem carregou a DLL da NVIDIA, mas já atende.
    fn atende(&self) -> bool { self.vivo() || self.uplift() && self.placa.is_some() }

    /// O lugar deste ajuste na DLL, se ele muda com o jogo aberto.
    fn lugar(&self, id: Id) -> Option<usize> {
        // O modelo só troca quando o DLSS 5 é criado; e o "automático" do `renodx-dlss` não tem número.
        if id == Id::Modelo || id == Id::Interface && self.a.familia == Familia::RenoDxDlss { return None; }
        let i = VIVOS.iter().position(|v| *v == id)?;
        if self.a.x32 && self.placa.is_some() && self.ajudante.is_none() { return Some(i); }
        let Some(p) = self.niveis().filter(|_| self.atende()) else { return self.exemplo.then_some(i) };
        // O jogo parado atrás do menu ainda não mandou nada: o pedido espera por ele.
        (p.visto(i).0 != 0 || p.quadros() == 0).then_some(i)
    }

    /// Pede ao jogo aberto. Com uma passada só, o que se troca é o último valor que o mod mandou;
    /// com mais, cada uma tem o seu, e o da primeira é o do arquivo.
    fn pedir(&self, id: Id, v: f32) {
        let (Some(p), Some(i)) = (self.niveis(), self.lugar(id)) else { return };
        let (tipo, visto) = p.visto(i);
        let base = if tipo == 0 { f32::NAN } else if self.vale(Id::Passadas) > 1.5 { self.do_mod.get(&id).copied().unwrap_or(visto) } else { visto };
        p.pede(i, base, v);
    }

    fn na_hora(&self, id: Id) -> bool {
        if id != Id::Ligado { return self.lugar(id).is_some(); }
        // Pela tecla do mod; sem ela, a intensidade em zero deixa a imagem do jogo. Mas o que não
        // ligou ao abrir não liga assim.
        self.exemplo || self.atende() && (self.a.tecla.is_some() || self.niveis().is_some_and(|p| p.quadros() > 0))
    }

    /// Acha a DLL no jogo e a acorda. Olha a pasta e os processos, então só de tempos em tempos.
    fn acordar(&mut self) {
        if self.ajudante.as_ref().is_some_and(|a| !a.aberto()) { self.ajudante = None; self.vistos = Default::default(); }
        if self.vivo() || self.procurou.is_some_and(|q| q.elapsed() < Duration::from_secs(2)) { return; }
        self.procurou = Some(Instant::now());
        if self.placa.is_none() { self.placa = processos_da(&self.a.dir).into_iter().find_map(Placa::abrir); }
        if let Some(p) = &self.placa { p.poe(ARMAR, 1); p.chama(); }
        if !self.uplift() || self.placa.is_none() { return; }
        if self.ajudante.is_none() {
            let pasta = self.a.nossa.parent().unwrap_or(&self.a.dir);
            self.ajudante = Ajudante::achar(pasta);
            // Ele nasceu com os valores que o jogo leu ao abrir: o que se mudou depois vai de novo.
            if self.ajudante.is_some() { self.vistos = Default::default(); for id in self.mudou.keys().copied().collect::<Vec<_>>() { self.aplicar(id); } }
        }
        if let Some(a) = &self.ajudante { a.placa.poe(ARMAR, 1); a.placa.chama(); }
    }

    /// De quanto em quanto tempo olhar o jogo com o submenu fechado. Só há o que esperar quando algo
    /// foi mudado e o DLSS 5 ainda não o recebeu, ou o ajudante pode fechar e voltar sem ele.
    fn de_olho(&self) -> Option<Duration> {
        if !self.uplift() || self.mudou.is_empty() || self.vivo() && self.ajudante.is_none() { return None; }
        Some(Duration::from_secs(if !self.vivo() && self.mexeu.is_some_and(|m| m.elapsed() < Duration::from_secs(40)) { 2 } else { 10 }))
    }

    /// O que mudou no jogo sem passar por aqui: quem mexe no menu do próprio mod manda.
    fn olhar(&mut self) {
        if let Some(p) = self.placa.as_ref().filter(|_| self.uplift()) {
            p.chama();
            let m = p.le(MOD_LIGADO);
            if m != 0 && p.le(TECLA_SEQ) == p.le(TECLA_FEITA) { self.mem.insert(Id::Ligado, (m == 2) as u8 as f32); }
        }
        if !self.vivo() || self.vale(Id::Passadas) > 1.5 { return; }
        let Some(p) = self.ajudante.as_ref().map(|a| &a.placa).or(self.placa.as_ref()) else { return };
        for (i, id) in VIVOS.into_iter().enumerate() {
            let (tipo, v) = p.visto(i);
            if tipo == 0 { continue; }
            let antes = self.vistos[i].replace(v);
            if antes.is_some_and(|a| (a - v).abs() > 1e-4) && self.lugar(id).is_some() && self.a.tem.contains(&id) && !(id == Id::Pele && self.vale(id) < 0.0) {
                self.mem.insert(id, v);
                self.mudou.remove(&id);
            }
        }
    }

    fn guardar(&mut self, id: Id, v: f32, texto: Option<String>) {
        self.mem.insert(id, v);
        let f = self.a.familia;
        let Some(chave) = f.chave(id) else { return };
        let antes = match self.mudou.get(&id) { Some((a, _)) => a.clone(), None => ini_ler(&texto_de(&self.a.ini), f.secao(id), chave).map(str::to_string) };
        self.mudou.insert(id, (antes, texto));
        self.sujo = Some(Instant::now());
    }

    /// Para o jogo aberto.
    fn aplicar(&self, id: Id) {
        let desligado = self.vale(Id::Ligado) < 0.5 && self.a.tecla.is_none() && self.a.tem.contains(&Id::Ligado);
        match id {
            Id::Ligado => self.pedir(Id::Intensidade, if desligado { 0.0 } else { self.vale(Id::Intensidade) }),
            Id::Intensidade if desligado => {}
            _ => self.pedir(id, self.vale(id)),
        }
        // A pele no automático: há mod que manda para ela o número do detalhe geral.
        if id == Id::Detalhe && self.vale(Id::Pele) < 0.0 && self.niveis().is_some_and(|p| p.visto(2).0 != 0 && p.visto(2).1 >= 0.0) {
            self.pedir(Id::Pele, self.vale(id));
        }
    }

    fn por(&mut self, id: Id, v: f32) {
        if v == self.vale(id) { return; }
        self.mexeu = Some(Instant::now());
        if let (Id::Ligado, true, Some(t), Some(p)) = (id, self.atende(), self.a.tecla, &self.placa) {
            // O mod liga, desliga e grava no arquivo sozinho. Um toque que ele ainda não leu é desfeito.
            // No Uplift o pedido já diz qual dos dois.
            p.poe(TECLA, if self.uplift() { t + (v > 0.5) as u32 } else { t });
            let (seq, feita) = (p.le(TECLA_SEQ), p.le(TECLA_FEITA));
            p.poe(TECLA_SEQ, if seq != feita && !self.uplift() { feita } else { seq.wrapping_add(1) });
            p.chama();
            self.mem.insert(id, v);
            return;
        }
        let texto = self.a.familia.escreve(id, v);
        self.guardar(id, v, Some(texto));
        self.aplicar(id);
    }

    fn mudar(&mut self, id: Id, delta: i32) {
        let v = self.vale(id);
        let novo = match self.a.familia.tipo(id) {
            Tipo::Chave => (delta > 0) as u8 as f32,
            Tipo::Escolha(l) => (v + delta as f32).clamp(0.0, l.len() as f32 - 1.0),
            Tipo::Conta { min, max } => (v + delta as f32).clamp(min, max.max(v)),
            Tipo::Forca { .. } if v < 0.0 => if delta > 0 { ((delta - 1) as f32 * PASSO).min(1.0) } else { v },
            Tipo::Forca { .. } if id == Id::Pele && self.a.familia.pele_segue() && delta < 0 && v < 0.001 => -1.0,
            Tipo::Forca { min, max } => {
                // De 98% vai para 95%, e não para 93%.
                let k = v / PASSO;
                let k = if delta > 0 { (k + 0.001).floor() } else { (k - 0.001).ceil() } + delta as f32;
                ((k * PASSO * 1000.0).round() / 1000.0).clamp(min, max.max(v))
            }
        };
        self.por(id, novo);
    }

    fn acionar(&mut self, id: Id) {
        match id {
            Id::Menu => {}
            Id::Padrao => {
                self.mexeu = Some(Instant::now());
                for id in TODOS {
                    if id == Id::Ligado || !self.a.tem.contains(&id) { continue; }
                    let texto = (self.a.familia == Familia::OptiScaler).then(|| "auto".to_string());
                    self.guardar(id, self.a.familia.padrao(id), texto);
                    self.aplicar(id);
                }
            }
            _ => {
                let v = self.vale(id);
                let novo = match self.a.familia.tipo(id) {
                    Tipo::Chave => 1.0 - v,
                    Tipo::Escolha(l) => (v + 1.0) % l.len() as f32,
                    // O A numa barra a devolve ao de fábrica.
                    _ => self.a.familia.padrao(id),
                };
                self.por(id, novo);
            }
        }
    }

    /// O texto do arquivo com as mudanças desta partida.
    fn no_texto(&self, texto: &str, so: impl Fn(Id) -> bool) -> String {
        let f = self.a.familia;
        let mut t = texto.to_string();
        for (&id, (_, novo)) in &self.mudou {
            let Some(chave) = f.chave(id).filter(|_| so(id)) else { continue };
            t = match novo { Some(v) => crate::renodx::ini_com(&t, f.secao(id), chave, v), None => ini_sem(&t, f.secao(id), chave) };
            // Desligado aqui, ele também não abre ligado pela chave dele.
            if (f, id, novo.as_deref()) == (Familia::Uplift, Id::Ligado, Some("0")) && ini_ler(&t, "Uplift", "StartEnabled").is_some() { t = crate::renodx::ini_com(&t, "Uplift", "StartEnabled", "0"); }
        }
        t
    }

    fn gravar(&mut self) {
        if self.sujo.take().is_none() { return; }
        crate::renodx::ini_mexer(&self.a.ini, |t| Some(self.no_texto(t, |_| true)));
    }

    /// O jogo fechou. O mod guarda os ajustes dele na memória e pode ter gravado os antigos por
    /// cima: o que voltou a ser como era antes é posto de novo. O que ficou diferente dos dois foi
    /// a pessoa, no menu do mod, e fica.
    fn refazer(&mut self) {
        let f = self.a.familia;
        // Um ligar ou desligar que o jogo não chegou a ler.
        if self.placa.as_ref().is_some_and(|p| p.le(TECLA_SEQ) != p.le(TECLA_FEITA)) {
            let v = self.vale(Id::Ligado);
            self.guardar(Id::Ligado, v, Some(f.escreve(Id::Ligado, v)));
            self.gravar();
        }
        crate::renodx::ini_mexer(&self.a.ini, |t| {
            Some(self.no_texto(t, |id| self.mudou.get(&id).is_some_and(|(antes, novo)| {
                let agora = f.chave(id).and_then(|c| ini_ler(t, f.secao(id), c));
                agora != novo.as_deref() && agora == antes.as_deref()
            })))
        });
    }

    fn vista(&self) -> Vista {
        let f = self.a.familia;
        let mut linhas: Vec<Linha> = TODOS.into_iter().filter(|i| self.a.tem.contains(i)).map(|id| {
            let v = self.vale(id);
            let (valor, fracao, ligada) = match f.tipo(id) {
                Tipo::Chave => (if v > 0.5 { "Ligado" } else { "Desligado" }.to_string(), None, Some(v > 0.5)),
                Tipo::Escolha(l) => (l.get(v.max(0.0) as usize).map_or_else(|| format!("{v:.0}"), |s| s.to_string()), None, None),
                Tipo::Conta { .. } => (format!("{v:.0}"), None, None),
                Tipo::Forca { .. } if v < 0.0 => ("Automático".to_string(), Some(0.0), None),
                Tipo::Forca { max, .. } => (format!("{:.0}%", v * 100.0), Some((v / max).min(1.0)), None),
            };
            let na_hora = self.na_hora(id);
            Linha { id, valor, fracao, ligada, na_hora, pesa: id == Id::Ligado && v < 0.5 && na_hora && self.a.tecla.is_none(), textos: None }
        }).collect();
        for (id, tem) in [(Id::Menu, self.a.menu), (Id::Padrao, true)] {
            if tem { linhas.push(Linha { id, valor: String::new(), fracao: None, ligada: None, na_hora: true, pesa: false, textos: None }); }
        }
        let aviso = if f == Familia::Outro { "Este mod não deixa guardar por aqui: as mudanças valem até o jogo fechar." }
            else if self.atende() { "" }
            else { "As mudanças ficam guardadas. Feche o jogo e abra pelo Matrix: daí em diante elas aparecem na hora." };
        Vista { linhas, aviso: aviso.into() }
    }
}

/* ------------------------------------------------------------------ */
/* A thread                                                            */
/* ------------------------------------------------------------------ */

pub enum Comando {
    /// Um jogo entrou.
    Abriu { nome: String, alvo: String, steam: u32 },
    /// O submenu abriu ou fechou.
    NaTela(bool),
    Mudar(usize, i32),
    Acionar(usize),
    Fechou,
}

pub struct Servico { tx: Sender<Comando>, rx: Receiver<Option<Vista>> }

/// Espera parar de mexer antes de gravar: segurar o direcional não reescreve o arquivo a cada passo.
const ASSENTA: Duration = Duration::from_millis(400);

impl Servico {
    pub fn start() -> Self {
        let (tx, entrada) = std::sync::mpsc::channel();
        let (saida, rx) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("matrix-dlss5".into()).spawn(move || laco(&entrada, &saida));
        Self { tx, rx }
    }
    pub fn send(&self, c: Comando) { let _ = self.tx.send(c); }
    pub fn poll(&self) -> Option<Option<Vista>> { self.rx.try_recv().ok() }
}

fn laco(entrada: &Receiver<Comando>, saida: &Sender<Option<Vista>>) {
    let mut partida: Option<Partida> = None;
    let mut na_tela = false;
    let mut mostrada: Option<Vista> = None;
    let mut desde = std::time::SystemTime::now();
    loop {
        let espera = partida.as_ref().and_then(|p| if na_tela || p.sujo.is_some() { Some(Duration::from_millis(150)) } else { p.de_olho() });
        let comando = if let Some(espera) = espera {
            match entrada.recv_timeout(espera) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => break }
        } else {
            match entrada.recv() { Ok(c) => Some(c), Err(_) => break }
        };
        match comando {
            Some(Comando::Abriu { nome, alvo, steam }) => {
                if let Some(mut p) = partida.take() { p.gravar(); }
                desde = std::time::SystemTime::now();
                partida = dir_do_jogo(&nome, &alvo, steam).and_then(|d| preparar(&d)).map(|a| { let t = texto_de(&a.ini); Partida::nova(a, &t) });
            }
            Some(Comando::NaTela(sim)) => {
                na_tela = sim;
                if let Some(p) = &mut partida {
                    p.gravar();
                    if sim { let t = texto_de(&p.a.ini); p.ler(&t); p.procurou = None; p.acordar(); }
                }
            }
            Some(Comando::Mudar(i, d)) => if let Some(p) = &mut partida {
                if let Some(id) = p.vista().linhas.get(i).map(|l| l.id).filter(|i| !matches!(i, Id::Menu | Id::Padrao)) { p.mudar(id, d); }
            },
            Some(Comando::Acionar(i)) => if let Some(p) = &mut partida {
                if let Some(id) = p.vista().linhas.get(i).map(|l| l.id) { p.acionar(id); }
            },
            Some(Comando::Fechou) => if let Some(mut p) = partida.take() {
                p.gravar();
                std::thread::sleep(Duration::from_millis(1500));
                p.refazer();
                crate::dlss5_ficha::acertar_o_lado(&p.a.dir, desde);
            },
            None => {}
        }
        if let Some(p) = &mut partida {
            if na_tela { p.acordar(); p.olhar(); } else if p.de_olho().is_some() { p.acordar(); }
            if p.sujo.is_some_and(|q| q.elapsed() >= ASSENTA) { p.gravar(); }
        }
        let agora = partida.as_ref().map(Partida::vista);
        if agora != mostrada {
            mostrada = agora.clone();
            if saida.send(agora).is_err() { break; }
            crate::wake::notify();
        }
    }
    if let Some(mut p) = partida { p.gravar(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partida(f: Familia, texto: &str) -> Partida {
        let tem = TODOS.into_iter().filter(|&i| f.chave(i).is_some()).collect();
        Partida::nova(Achado { familia: f, dir: PathBuf::new(), ini: PathBuf::new(), nossa: PathBuf::new(), tem, tecla: None, menu: false, x32: false }, texto)
    }

    /// O que se muda aqui, cada mod lê de volta no nome e na conta dele, e nada mais do arquivo muda.
    #[test]
    fn cada_mod_recebe_o_valor_do_jeito_dele() {
        let antes = "[INPUT]\r\nKeyOverlay=36,0,0,0\r\n\r\n[Uplift]\r\nIntensity=1\r\n";
        for (f, resolucao, liga) in [
            (Familia::RenoDx, "NRResolutionScale=0.9\r\n", "NeuralUplift=0"),
            (Familia::RenoDxDlss, "DirectNeuralRenderingProcessingScale=90", "DirectNeuralRenderingHookStage=0"),
            (Familia::Uplift, "ResolutionScale=90", "MatrixLigado=0"),
            (Familia::OptiScaler, "WorkingScale=0.9", "Enabled=false"),
        ] {
            let mut p = partida(f, "");
            p.mem.insert(Id::Ligado, 1.0);
            for id in TODOS { if p.a.tem.contains(&id) { p.acionar(id); p.mudar(id, 1); p.mudar(id, -2); } }
            p.por(Id::Ligado, 0.0);
            p.por(Id::Resolucao, 0.9);
            let t = p.no_texto(antes, |_| true);
            assert!(t.contains(resolucao) && t.contains(liga), "{f:?}: {t}");
            assert!(t.starts_with("[INPUT]\r\nKeyOverlay=36,0,0,0\r\n"), "{t}");
            // Ida e volta: o arquivo lido de novo dá os mesmos valores.
            let q = partida(f, &t);
            for &id in p.mudou.keys() { assert!((q.vale(id) - p.vale(id)).abs() < 0.0011, "{f:?} {id:?}: {} e {}", q.vale(id), p.vale(id)); }
        }
    }

    #[test]
    fn as_barras_andam_de_cinco_em_cinco_e_param_nas_pontas() {
        let mut p = partida(Familia::RenoDx, "[RenoDX.DLSS5]\nNRResolutionScale=0.98\nNRSkinStructure=-1\nNRLocalTone=0.02");
        for (delta, fica) in [(-1, 0.95), (5, 1.0), (-20, 0.35)] {
            p.mudar(Id::Resolucao, delta);
            assert_eq!(p.vale(Id::Resolucao), fica);
        }
        p.mudar(Id::Contraste, -1);
        assert_eq!(p.vale(Id::Contraste), 0.0);
        // A pele: abaixo de 0% é o automático, e dele se sai para o 0%.
        for (delta, fica) in [(-1, "Automático"), (1, "0%"), (1, "5%"), (-1, "0%"), (-1, "Automático"), (3, "10%")] {
            p.mudar(Id::Pele, delta);
            assert_eq!(p.vista().linhas.iter().find(|l| l.id == Id::Pele).unwrap().valor, fica);
        }
        for _ in 0..9 { p.mudar(Id::Estilo, 1); p.mudar(Id::Passadas, 1); }
        assert_eq!((p.vale(Id::Estilo), p.vale(Id::Passadas)), (2.0, 4.0));
    }

    /// Voltar ao padrão tira as chaves (o mod usa as dele); no OptiScaler elas viram "auto".
    #[test]
    fn voltar_ao_padrao_nao_deixa_rastro() {
        let antes = "[RenoDX.DLSS5]\nNRIntensity=0.3\nNRToggleKey=117\nNeuralUplift=0\n";
        let mut p = partida(Familia::RenoDx, antes);
        p.acionar(Id::Padrao);
        assert_eq!(p.no_texto(antes, |_| true), "[RenoDX.DLSS5]\nNRToggleKey=117\nNeuralUplift=0\n");
        assert_eq!((p.vale(Id::Intensidade), p.vale(Id::Ligado)), (1.0, 0.0));
        let antes = "[DlssNr]\nIntensity=0.3\nStyle=2\n";
        let mut p = partida(Familia::OptiScaler, antes);
        p.acionar(Id::Padrao);
        assert!(p.no_texto(antes, |_| true).starts_with("[DlssNr]\nIntensity=auto\nStyle=auto\n"));
    }

    /// O mod gravou os valores velhos dele por cima ao fechar: os da pessoa voltam. O que ela
    /// mudou depois no menu do mod fica como ela deixou.
    #[test]
    fn ao_fechar_o_jogo_a_mudanca_nao_se_perde() {
        let dir = std::env::temp_dir().join(format!("matrix-dlss5-fechar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("ReShade.ini");
        let antes = "[RenoDX.DLSS5]\nNRIntensity=1\nNRLocalTone=1\nNRStyle=0\n";
        std::fs::write(&ini, antes).unwrap();
        let mut p = partida(Familia::RenoDx, antes);
        p.a.ini = ini.clone();
        p.por(Id::Intensidade, 0.5);
        p.por(Id::Contraste, 0.2);
        p.por(Id::Estilo, 2.0);
        p.gravar();
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[RenoDX.DLSS5]\nNRIntensity=0.5\nNRLocalTone=0.2\nNRStyle=2\n");
        std::fs::write(&ini, "[RenoDX.DLSS5]\nNRIntensity=1\nNRLocalTone=0.7\nNRStyle=2\n").unwrap();
        p.refazer();
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[RenoDX.DLSS5]\nNRIntensity=0.5\nNRLocalTone=0.7\nNRStyle=2\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn so_o_jogo_com_dlss5_ganha_o_submenu() {
        let dir = std::env::temp_dir().join(format!("matrix-dlss5-achar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let host = dir.join("host64");
        std::fs::create_dir_all(&host).unwrap();
        let dll = host.join("nossa.bin");
        std::fs::write(&dll, b"nossa").unwrap();
        // Um RenoDX comum e o acompanhante do DLSS 5 não são o mod dele.
        std::fs::write(dir.join("renodx-sekiro.addon64"), b"renodx").unwrap();
        std::fs::write(dir.join("dlss5-overlay.addon64"), b"RenoDX.DLSS5 overlay").unwrap();
        assert!(achar(&dir).is_none());
        // Num jogo de 32 bits o mod mora em host64; só as linhas que ele conhece aparecem.
        std::fs::write(host.join("renodx-dlss5.addon64"), b"DLSSNR.Intensity\0RenoDX.DLSS5\0NeuralUplift\0NRIntensity\0NRPasses\0").unwrap();
        let a = achar(&dir).unwrap();
        assert_eq!((a.familia, a.tecla, a.tem.iter().copied().collect::<Vec<_>>()), (Familia::RenoDx, Some(117), vec![Id::Ligado, Id::Intensidade, Id::Passadas]));
        por(&a, &dll).unwrap();
        assert!(host.join(ADDON).is_file());
        // O mod saiu: a nossa DLL sai junto.
        std::fs::remove_file(host.join("renodx-dlss5.addon64")).unwrap();
        assert!(preparar(&dir).is_none() && !host.join(ADDON).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O ajudante aberto desta pasta recebe a DLL e responde; um de mesmo nome noutra pasta, não.
    #[test]
    fn a_dll_entra_so_no_ajudante_deste_jogo() {
        let Some(dll) = dll_de_fabrica(ADDON) else { return };
        let dir = std::env::temp_dir().join(format!("matrix-dlss5-ajudante-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("outra")).unwrap();
        // Um programa do Windows que só espera, com o nome do ajudante.
        let espera = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("ping.exe");
        std::fs::copy(espera, dir.join(AJUDANTE)).unwrap();
        for d in [dir.clone(), dir.join("outra")] { std::fs::copy(&dll, d.join(ADDON)).unwrap(); }
        std::fs::copy(dir.join(AJUDANTE), dir.join("outra").join(AJUDANTE)).unwrap();
        let mut p = std::process::Command::new(dir.join(AJUDANTE)).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let de_outra = Ajudante::achar(&dir.join("outra")).is_some();
        let a = Ajudante::achar(&dir);
        let (achou, mut estado) = (a.is_some(), 0);
        if let Some(a) = &a {
            a.placa.poe(ARMAR, 1);
            a.placa.chama();
            // Sem a DLL da NVIDIA ali, ela responde que não há.
            for _ in 0..40 { estado = a.placa.le(ESTADO); if estado != 0 { break; } std::thread::sleep(Duration::from_millis(50)); }
        }
        let aberto = a.as_ref().is_some_and(Ajudante::aberto);
        let _ = p.kill();
        let _ = p.wait();
        let fechado = a.as_ref().is_some_and(|a| !a.aberto());
        drop(a);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!de_outra && achou && estado == 2 && aberto && fechado, "{de_outra} {achou} {estado} {aberto} {fechado}");
    }

    /// O mod de 32 bits é reconhecido, e as duas DLLs ficam ao lado dele.
    #[test]
    fn o_jogo_de_32_bits_tem_submenu() {
        let dir = std::env::temp_dir().join(format!("matrix-dlss5-32-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("gitc-uplift.addon32"), b"gitc-uplift-helper64.exe\0StartEnabled\0Uplift\0Intensity\0Style\0").unwrap();
        let a = preparar(&dir).unwrap();
        assert!(a.x32 && a.familia == Familia::Uplift && a.tem.contains(&Id::Intensidade) && a.tecla == Some(PEDE_UPLIFT));
        if dll_de_fabrica(ADDON).is_some() { assert!(NOSSAS.iter().all(|n| dir.join(n).is_file())); }
        std::fs::remove_file(dir.join("gitc-uplift.addon32")).unwrap();
        assert!(preparar(&dir).is_none() && NOSSAS.iter().all(|n| !dir.join(n).exists()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O OptiScaler com o DLSS 5 ganha o plugin e a chave que o carrega; o que não o tem, nada.
    #[test]
    fn o_optiscaler_sem_dlss5_nao_conta() {
        let dir = std::env::temp_dir().join(format!("matrix-dlss5-opti-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("OptiScaler")).unwrap();
        std::fs::write(dir.join("OptiScaler.ini"), "[Plugins]\nPath=auto\nLoadAsiPlugins=auto\n[DlssNr]\nEnabled=auto\nIntensity=auto\n").unwrap();
        let mut dados = vec![0u8; 9 << 20];
        dados[..10].copy_from_slice(b"OptiScaler");
        std::fs::write(dir.join("dxgi.dll"), &dados).unwrap();
        assert!(achar(&dir).is_none());
        let nomes = b"DLSSNR.Intensity\0DlssNr\0Enabled\0Intensity\0";
        dados[100..100 + nomes.len()].copy_from_slice(nomes);
        std::fs::write(dir.join("dxgi.dll"), &dados).unwrap();
        let a = achar(&dir).unwrap();
        assert_eq!(a.familia, Familia::OptiScaler);
        por(&a, &dir.join("dxgi.dll")).unwrap();
        let plugins = dir.join("OptiScaler").join("plugins");
        assert!(plugins.join(ASI).is_file());
        assert!(texto_de(&a.ini).contains("LoadAsiPlugins=true"));
        // Desligada com outro plugin na pasta: fica desligada.
        std::fs::write(plugins.join("outro.asi"), b"x").unwrap();
        std::fs::write(&a.ini, "[Plugins]\nLoadAsiPlugins=false\n").unwrap();
        por(&a, &dir.join("dxgi.dll")).unwrap();
        assert!(texto_de(&a.ini).contains("LoadAsiPlugins=false"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Com um jogo de teste e o DLSS 5 de verdade. `DLSS5_JOGO=<pasta com jogo.exe>
    /// cargo test -- --ignored na_partida_de_verdade --nocapture`.
    #[test]
    #[ignore = "abre um jogo de teste com DLSS 5"]
    fn na_partida_de_verdade() {
        let dir = PathBuf::from(std::env::var("DLSS5_JOGO").expect("DLSS5_JOGO"));
        let a = preparar(&dir).expect("sem DLSS 5 na pasta");
        let uplift = a.familia == Familia::Uplift;
        if uplift { crate::renodx::ini_mexer(&a.ini, |t| Some(["StartEnabled", "Enabled", "MatrixLigado"].iter().fold(t.to_string(), |t, c| ini_sem(&t, "Uplift", c)))); }
        assert!(a.nossa.is_file(), "sem a DLL em media/dlss5");
        let saida = dir.join("saida.txt");
        let mut jogo = std::process::Command::new(dir.join("jogo.exe")).args(["60", "foto"]).current_dir(&dir).stdout(std::fs::File::create(&saida).unwrap()).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(10));
        let mut p = Partida::nova(a.clone(), &texto_de(&a.ini));
        p.acordar();
        std::thread::sleep(Duration::from_millis(1500));
        p.olhar();
        println!("{:?} viva: {}", a.familia, p.vivo());
        for l in p.vista().linhas { println!("  {} = {} ({})", l.id.nome(), l.valor, l.quando()); }
        let mede = |p: &mut Partida, o_que: &str| {
            std::thread::sleep(Duration::from_millis(1400));
            p.olhar();
            // A diferença média entre a imagem na tela e a da cena; sem DLSS 5 ela é 0,56.
            let v: f32 = texto_de(&saida).lines().rev().find_map(|l| l.split("diferenca ").nth(1)?.trim().parse().ok()).unwrap_or(f32::NAN);
            println!("{o_que}: {v}");
            v
        };
        let mut erros = Vec::new();
        let mut confere = |ok: bool, o_que: &str| if !ok { erros.push(o_que.to_string()); };
        if uplift {
            confere(p.atende() && !p.vivo(), "o Uplift não atende desligado");
            confere((mede(&mut p, "o Uplift como abre") - 0.56).abs() < 0.02 && p.vale(Id::Ligado) == 0.0, "o Uplift abriu ligado");
            p.por(Id::Ligado, 1.0);
            for _ in 0..4 { p.acordar(); mede(&mut p, "o Uplift ligando"); }
        }
        confere(p.vivo(), "a DLL não acordou");
        // O `renodx-dlss` deixa um resto de 0,08 com a intensidade em zero, também pelo arquivo dele.
        let sem = if a.familia == Familia::RenoDxDlss { 0.636 } else { 0.56 };
        let cheio = mede(&mut p, "como abriu");
        confere(cheio > sem + 0.2, "o DLSS 5 não estava ligado");
        for _ in 0..20 { p.mudar(Id::Intensidade, -1); }
        confere((mede(&mut p, "intensidade 0%") - sem).abs() < 0.02, "intensidade 0");
        p.acionar(Id::Intensidade);
        confere((mede(&mut p, "intensidade no padrão") - cheio).abs() < 0.25, "intensidade de volta");
        p.por(Id::Ligado, 0.0);
        confere((mede(&mut p, "desligado") - sem).abs() < 0.02, "desligado");
        p.por(Id::Ligado, 1.0);
        confere((mede(&mut p, "ligado") - cheio).abs() < 0.25, "ligado de volta");
        p.por(Id::Estilo, 1.0);
        p.por(Id::Intensidade, 0.7);
        confere((mede(&mut p, "natural a 70%") - cheio).abs() > 0.2, "estilo");
        p.gravar();
        std::thread::sleep(Duration::from_secs(3));
        let no_arquivo = || { let q = Partida::nova(a.clone(), &texto_de(&a.ini)); (q.vale(Id::Estilo), q.vale(Id::Intensidade), q.vale(Id::Ligado)) };
        println!("no arquivo, com o jogo aberto: {:?}", no_arquivo());
        let _ = jogo.kill();
        let _ = jogo.wait();
        p.refazer();
        println!("no arquivo, depois: {:?}", no_arquivo());
        confere(no_arquivo() == (1.0, 0.7, 1.0), "o arquivo");
        if uplift {
            let mut jogo = std::process::Command::new(dir.join("jogo.exe")).args(["70", "foto"]).current_dir(&dir).stdout(std::fs::File::create(&saida).unwrap()).spawn().unwrap();
            let desde = Instant::now();
            let mut quando = None;
            while desde.elapsed() < Duration::from_secs(62) && quando.is_none() {
                if mede(&mut p, "a partida seguinte") > 0.76 { quando = Some(desde.elapsed().as_secs()); }
            }
            let _ = jogo.kill();
            let _ = jogo.wait();
            println!("religou sozinho aos {quando:?} s");
            confere(quando.is_some_and(|q| (18..=60).contains(&q)), "não religou sozinho na partida seguinte");
        }
        assert!(erros.is_empty(), "{erros:?}");
    }
}
