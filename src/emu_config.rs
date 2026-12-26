//! Cada emulador já configurado quando o jogo abre: controle, tela cheia, resolução da
//! tela deste PC e a conta do RetroAchievements, sem assistente de primeira vez.
//!
//! SÓ O QUE O TUNGSTEN INSTALOU (`Emuladores\<nome>`). Um emulador que a pessoa já tinha
//! e só apontou na tela é dela, com a configuração dela: nada aqui encosta nele.
//!
//! A ESCOLHA DA PESSOA GANHA. O que foi escrito fica anotado em `tungsten-config.json`, ao
//! lado do executável. Uma chave só é escrita de novo se ainda vale o que o Tungsten pôs
//! (e aí pode acompanhar uma troca de tela); mudou no emulador, fica como está. As poucas
//! exceções (`Sempre`) são as que, erradas, param a abertura: o assistente, e o log de
//! onde saem os avisos de conquista.
//!
//! QUANDO RODA: ao instalar, ANTES da primeira abertura (o RPCS3 grava os padrões dele já
//! ao instalar o firmware), e antes de cada jogo, que é quando a conta pode ter mudado.
//!
//! De onde vêm os nomes das chaves: do código de cada projeto (`Settings::Serialize` do
//! DuckStation, `Pcsx2Config::LoadSave`, `system_config.h` e `pad_config.h` do RPCS3, os
//! `DEFINE_*` do Xenia), não de memória.
use crate::conquistas_extra::RaSession;
use crate::emulators::System;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/* ------------------------------------------------------------------ */
/* A máquina                                                          */
/* ------------------------------------------------------------------ */

/// O que decide a resolução interna: a altura da tela e a memória da placa de vídeo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Maquina {
    pub altura: u32,
    pub vram_mb: u32,
    pub portugues: bool,
    /// Os controles ligados agora que o XInput enxerga, na ordem dele.
    pads: [Option<PadX>; 4],
}

impl Maquina {
    pub fn desta() -> Self {
        static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN};
        // A altura da tela do console, onde o jogo abre; a principal do Windows pode ser outro
        // monitor (uma TV 4K com um monitor 1080p principal configurava tudo para 1080p).
        let altura = crate::display_mode::current().map_or_else(|_| unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(0) as u32, |m| m.height).max(480);
        let portugues = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff == 0x16;
        Self { altura, vram_mb: *M.get_or_init(vram), portugues, pads: std::array::from_fn(|n| PadX::ligado(n as u32)) }
    }

    /// Quantas vezes a altura original cabe na tela, arredondando para cima, com o teto
    /// que a placa aguenta.
    fn vezes(self, original: u32, teto: u32) -> u32 {
        self.altura.div_ceil(original).clamp(1, teto.max(1))
    }
    fn ps2(self) -> u32 {
        // 1080 pede 3x, 1440 pede 4x, 2160 pede 6x (448 linhas, com folga).
        let pedido = match self.altura { 0..=800 => 2, 801..=1200 => 3, 1201..=1600 => 4, _ => 6 };
        pedido.min(match self.vram_mb { 0..=1500 => 2, 1501..=3500 => 3, 3501..=6500 => 4, _ => 6 })
    }
    /// Em porcento de 720p.
    fn ps3(self) -> u32 {
        let pedido = match self.altura { 0..=800 => 100, 801..=1200 => 150, 1201..=1600 => 200, _ => 300 };
        pedido.min(match self.vram_mb { 0..=3500 => 100, 3501..=7500 => 150, 7501..=11500 => 200, _ => 300 })
    }
    fn psp(self) -> String {
        let vezes = self.vezes(272, if self.vram_mb > 3500 { 8 } else if self.vram_mb > 1500 { 4 } else { 2 });
        format!("{}x{}", 480 * vezes, 272 * vezes)
    }
    fn dreamcast(self) -> &'static str {
        match (self.altura, self.vram_mb) {
            (_, 0..=1500) | (0..=800, _) => "1280x960",
            (801..=1200, _) => "1440x1080",
            (1201..=1600, _) => "1920x1440",
            _ => "2880x2160",
        }
    }
}

/// A maior memória dedicada entre as placas deste PC, em MB.
fn vram() -> u32 {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let Ok(fabrica) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return 0 };
    let mut maior = 0usize;
    for n in 0..16 {
        let Ok(placa) = (unsafe { fabrica.EnumAdapters1(n) }) else { break };
        if let Ok(d) = unsafe { placa.GetDesc1() } {
            maior = maior.max(d.DedicatedVideoMemory);
        }
    }
    (maior / (1024 * 1024)) as u32
}

/* ------------------------------------------------------------------ */
/* O arquivo de configuração                                          */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq)]
enum Regra {
    Sempre,
    /// Escrita se falta, se ainda vale o padrão do emulador, ou se quem pôs foi o Tungsten.
    Padrao(&'static str),
}

#[derive(Clone, Debug)]
struct Ajuste {
    secao: &'static str,
    chave: String,
    valor: String,
    regra: Regra,
}

fn sempre(secao: &'static str, chave: &str, valor: impl ToString) -> Ajuste {
    Ajuste { secao, chave: chave.into(), valor: valor.to_string(), regra: Regra::Sempre }
}
fn padrao(secao: &'static str, chave: &str, de: &'static str, valor: impl ToString) -> Ajuste {
    Ajuste { secao, chave: chave.into(), valor: valor.to_string(), regra: Regra::Padrao(de) }
}

#[derive(Clone, Copy, PartialEq)]
enum Formato {
    /// `[Seção]` e `chave = valor`. Serve ao TOML do Xenia, que só tem esse nível.
    Ini,
    /// `Seção:` e `  chave: valor`, o YAML de dois níveis do RPCS3.
    Yaml,
    /// `chave = "valor"`, sem seção (`.cfg` e `.opt` do RetroArch).
    Plano,
}

impl Formato {
    fn cabecalho(self, linha: &str) -> Option<&str> {
        match self {
            Self::Ini => linha.trim().strip_prefix('[')?.split(']').next(),
            Self::Yaml if linha.starts_with([' ', '\t', '#']) => None,
            Self::Yaml => linha.split_once(':').map(|(s, _)| s.trim()),
            Self::Plano => None,
        }
    }
    fn chave(self, linha: &str) -> Option<(&str, &str)> {
        if linha.trim_start().starts_with(['#', ';', '[']) {
            return None;
        }
        match self {
            Self::Ini | Self::Plano => linha.split_once('=').map(|(k, v)| (k.trim(), v.trim())),
            // Só o segundo nível; o que está mais fundo é de outra chave.
            Self::Yaml => linha
                .strip_prefix("  ")
                .filter(|l| !l.starts_with([' ', '-']))
                .and_then(|l| l.split_once(':'))
                .map(|(k, v)| (k.trim(), v.trim())),
        }
    }
    fn linha(self, chave: &str, valor: &str) -> String {
        match self {
            Self::Ini => format!("{chave} = {valor}"),
            Self::Yaml => format!("  {chave}: {valor}"),
            Self::Plano => format!("{chave} = \"{valor}\""),
        }
    }
    fn secao(self, nome: &str) -> String {
        if self == Self::Yaml { format!("{nome}:") } else { format!("[{nome}]") }
    }
}

/// O valor sem aspas nem o comentário que o Xenia escreve depois dele.
fn limpo(valor: &str) -> &str {
    let v = valor.trim();
    match v.strip_prefix('"') {
        Some(resto) => resto.split('"').next().unwrap_or(resto),
        None => v.split(" #").next().and_then(|v| v.split("\t#").next()).unwrap_or(v).trim(),
    }
}

struct Arquivo {
    formato: Formato,
    linhas: Vec<String>,
}

impl Arquivo {
    fn de(formato: Formato, texto: &str) -> Self {
        let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
        Self { formato, linhas: texto.lines().map(str::to_string).collect() }
    }
    fn texto(&self) -> String {
        let mut t = self.linhas.join("\n");
        if !t.is_empty() {
            t.push('\n');
        }
        t
    }
    /// As linhas do corpo de uma seção (sem o cabeçalho). Sem seção, o arquivo todo.
    fn corpo(&self, secao: &str) -> Option<std::ops::Range<usize>> {
        if self.formato == Formato::Plano {
            return Some(0..self.linhas.len());
        }
        let inicio = self.linhas.iter().position(|l| self.formato.cabecalho(l) == Some(secao))? + 1;
        let fim = self.linhas[inicio..]
            .iter()
            .position(|l| self.formato.cabecalho(l).is_some())
            .map_or(self.linhas.len(), |n| inicio + n);
        Some(inicio..fim)
    }
    fn ler(&self, secao: &str, chave: &str) -> Option<&str> {
        self.linhas[self.corpo(secao)?]
            .iter()
            .find_map(|l| self.formato.chave(l).filter(|(k, _)| *k == chave).map(|(_, v)| limpo(v)))
    }
    fn por(&mut self, secao: &str, chave: &str, valor: &str) {
        let nova = self.formato.linha(chave, valor);
        let Some(corpo) = self.corpo(secao) else {
            if self.formato == Formato::Ini && self.linhas.last().is_some_and(|l| !l.trim().is_empty()) {
                self.linhas.push(String::new());
            }
            self.linhas.push(self.formato.secao(secao));
            self.linhas.push(nova);
            return;
        };
        let formato = self.formato;
        if let Some(n) = corpo.clone().find(|&n| formato.chave(&self.linhas[n]).is_some_and(|(k, _)| k == chave)) {
            self.linhas[n] = nova;
            return;
        }
        // No fim da seção, antes das linhas em branco que a separam da próxima.
        let mut em = corpo.end;
        while em > corpo.start && self.linhas[em - 1].trim().is_empty() {
            em -= 1;
        }
        self.linhas.insert(em, nova);
    }
    fn tirar_secao(&mut self, secao: &str) {
        if let Some(corpo) = self.corpo(secao) {
            self.linhas.drain(corpo.start - 1..corpo.end);
        }
    }
}

/// O que o Tungsten escreveu, por arquivo: `"Seção/Chave" → valor`.
type Escritos = BTreeMap<String, String>;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Anotacao {
    arquivos: BTreeMap<String, Escritos>,
}

fn aplicar(arquivo: &mut Arquivo, ajustes: &[Ajuste], escritos: &mut Escritos) {
    for a in ajustes {
        let nome = format!("{}/{}", a.secao, a.chave);
        let atual = arquivo.ler(a.secao, &a.chave).map(str::to_string);
        let nosso = limpo(&a.valor);
        let pode = match (a.regra, &atual, escritos.get(&nome)) {
            (Regra::Sempre, ..) | (_, None, _) => true,
            (_, Some(v), Some(antes)) => v == antes,
            (Regra::Padrao(de), Some(v), None) => v == de,
        };
        if pode {
            if atual.as_deref() != Some(nosso) {
                arquivo.por(a.secao, &a.chave, &a.valor);
            }
            escritos.insert(nome, nosso.to_string());
        }
    }
}

/// Uma pasta de emulador aberta para configurar: lê, junta e grava só o que mudou.
struct Obra {
    dir: PathBuf,
    anotacao: Anotacao,
    antes: Vec<u8>,
}

impl Obra {
    fn abrir(dir: &Path) -> Self {
        let antes = std::fs::read(dir.join("tungsten-config.json")).unwrap_or_default();
        Self { dir: dir.into(), anotacao: serde_json::from_slice(&antes).unwrap_or_default(), antes }
    }
    fn arquivo(&mut self, nome: &str, formato: Formato, faz: impl FnOnce(&mut Arquivo, &mut Escritos)) -> Result<(), String> {
        let caminho = self.dir.join(nome);
        let texto = match std::fs::read(&caminho) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            /* NÃO DEU PARA LER NÃO É "NÃO EXISTE": gravar por cima apagaria a
             * configuração inteira da pessoa. */
            Err(e) => return Err(format!("{}: {e}", caminho.display())),
        };
        let mut a = Arquivo::de(formato, &texto);
        faz(&mut a, self.anotacao.arquivos.entry(nome.into()).or_default());
        let novo = a.texto();
        if novo != texto {
            gravar(&caminho, novo.as_bytes())?;
        }
        Ok(())
    }
    fn fechar(self) -> Result<(), String> {
        let novo = serde_json::to_vec_pretty(&self.anotacao).map_err(|e| e.to_string())?;
        if novo != self.antes {
            gravar(&self.dir.join("tungsten-config.json"), &novo)?;
        }
        Ok(())
    }
}

fn gravar(caminho: &Path, dados: &[u8]) -> Result<(), String> {
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    }
    crate::update_store::atomic(caminho, dados)
}

/* ------------------------------------------------------------------ */
/* O controle                                                         */
/* ------------------------------------------------------------------ */

/// Um controle XInput, com o que forma a identidade dele no SDL. Os dois emuladores de
/// Switch guardam o controle por essa identidade, e não por posição.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadX {
    vid: u16,
    pid: u16,
    versao: u16,
    subtipo: u8,
}

impl PadX {
    fn ligado(n: u32) -> Option<Self> {
        use windows::core::{w, PCSTR};
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        use windows::Win32::UI::Input::XboxController::{XInputGetCapabilities, XINPUT_CAPABILITIES, XINPUT_FLAG};
        type Extra = unsafe extern "system" fn(u32, u32, u32, *mut [u16; 32]) -> u32;
        let mut c = XINPUT_CAPABILITIES::default();
        if unsafe { XInputGetCapabilities(n, XINPUT_FLAG(0), &mut c) } != 0 {
            return None;
        }
        // O mesmo caminho do SDL: a função 108, sem nome, é a única que diz fabricante e modelo.
        let extra = unsafe {
            LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .ok()
                .and_then(|dll| GetProcAddress(dll, PCSTR(108 as *const u8)))
        };
        // XINPUT_CAPABILITIES (20 bytes), fabricante, modelo, versão. O resto é folga.
        let mut d = [0u16; 32];
        let leu = extra.is_some_and(|f| unsafe { std::mem::transmute::<_, Extra>(f)(1, n, 0, &mut d) } == 0);
        let (mut vid, mut pid, versao) = if leu { (d[10], d[11], d[12]) } else { (0x045E, 0x02A1, 0) };
        const SEM_FIO: u16 = 2;
        if pid == 0 && d[1] & SEM_FIO != 0 {
            (vid, pid) = (0x045E, 0x02A1);
        }
        Some(Self { vid, pid, versao, subtipo: c.SubType.0 })
    }
    /// O GUID do SDL, sem o resumo do nome (os dois emuladores o zeram).
    fn guid(self) -> [u8; 16] {
        let mut g = [0u8; 16];
        g[0] = 3; // USB
        g[4..6].copy_from_slice(&self.vid.to_le_bytes());
        g[8..10].copy_from_slice(&self.pid.to_le_bytes());
        g[12..14].copy_from_slice(&self.versao.to_le_bytes());
        g[14] = b'x';
        g[15] = self.subtipo;
        g
    }
}

/// Até dois controles, cada um com o número entre os iguais a ele (dois do mesmo modelo
/// têm a mesma identidade).
fn dois_pads(m: Maquina) -> Vec<(PadX, usize)> {
    let mut out: Vec<(PadX, usize)> = Vec::new();
    for p in m.pads.into_iter().flatten().take(2) {
        let iguais = out.iter().filter(|(o, _)| *o == p).count();
        out.push((p, iguais));
    }
    out
}

/// As portas do SDL que também mostram controles XInput, fechadas.
const SDL_SEM_XINPUT: [(&str, &str); 3] =
    [("SDL_XINPUT_ENABLED", "0"), ("SDL_JOYSTICK_DIRECTINPUT", "0"), ("SDL_JOYSTICK_WGI", "0")];

/// Os dezesseis botões e os dois analógicos do DualShock. `Face*` são os nomes do PCSX2;
/// o DuckStation chama de A/B/X/Y.
const DUALSHOCK: [(&str, &str); 24] = [
    ("Up", "DPadUp"),
    ("Right", "DPadRight"),
    ("Down", "DPadDown"),
    ("Left", "DPadLeft"),
    ("Triangle", "FaceNorth"),
    ("Circle", "FaceEast"),
    ("Cross", "FaceSouth"),
    ("Square", "FaceWest"),
    ("Select", "Back"),
    ("Start", "Start"),
    ("L1", "LeftShoulder"),
    ("L2", "+LeftTrigger"),
    ("R1", "RightShoulder"),
    ("R2", "+RightTrigger"),
    ("L3", "LeftStick"),
    ("R3", "RightStick"),
    ("LUp", "-LeftY"),
    ("LRight", "+LeftX"),
    ("LDown", "+LeftY"),
    ("LLeft", "-LeftX"),
    ("RUp", "-RightY"),
    ("RRight", "+RightX"),
    ("RDown", "+RightY"),
    ("RLeft", "-RightX"),
];

/// Liga os dois primeiros controles: `XInput-0` é o mesmo que o Tungsten lê, e `SDL-0`, o
/// primeiro que NÃO é XInput (PlayStation, Switch).
///
/// SÓ O SDL NÃO BASTAVA: o receptor de um controle sem fio (GameSir, 8BitDo) aparece para
/// ele como um, dois ou três joysticks sem botão nenhum, mesmo com o controle desligado, e
/// eles ficavam com o `SDL-0`. O jogador 1 caía num controle que não existe. Por isso o SDL
/// daqui só lê o que ele mesmo conversa por HID (ver `SDL_SEM_XINPUT`).
///
/// Só onde ninguém ligou um controle ainda: o teclado
/// que o emulador grava sozinho na primeira abertura não conta como escolha.
fn controles(a: &mut Arquivo, escritos: &mut Escritos, tipo: &str, duckstation: bool) {
    for (n, secao) in ["Pad1", "Pad2"].into_iter().enumerate() {
        let marca = format!("{secao}/*");
        let ligado = a.corpo(secao).is_some_and(|c| {
            a.linhas[c].iter().any(|l| ["SDL-", "XInput-", "DInput-"].iter().any(|d| l.contains(d)))
        });
        if ligado || escritos.contains_key(&marca) {
            continue;
        }
        a.tirar_secao(secao);
        a.por(secao, "Type", tipo);
        let mut linhas = Vec::new();
        for (botao, sdl) in DUALSHOCK {
            let xinput = match sdl {
                "FaceSouth" => "A",
                "FaceEast" => "B",
                "FaceWest" => "X",
                "FaceNorth" => "Y",
                outro => outro,
            };
            linhas.push(format!("{botao} = XInput-{n}/{xinput}"));
            linhas.push(format!("{botao} = SDL-{n}/{}", if duckstation { xinput } else { sdl }));
        }
        // O PCSX2 só aceita uma ligação por motor; o DuckStation, as duas.
        for motor in ["LargeMotor", "SmallMotor"] {
            linhas.push(format!("{motor} = XInput-{n}/{motor}"));
            if duckstation {
                linhas.push(format!("{motor} = SDL-{n}/{motor}"));
            }
        }
        // Duas linhas com a mesma chave: as duas ligações valem.
        if let Some(corpo) = a.corpo(secao) {
            a.linhas.splice(corpo.end..corpo.end, linhas);
        }
        escritos.insert(marca, "controle".into());
    }
}

/* ------------------------------------------------------------------ */
/* A conta do RetroAchievements                                       */
/* ------------------------------------------------------------------ */

/// O token como o DuckStation portátil o guarda: AES-128-CBC com a chave saída do nome
/// do usuário (no modo portátil ele não mistura a identidade da máquina).
fn token_duckstation(token: &str, usuario: &str) -> String {
    use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
    use base64::Engine as _;
    use sha2::{Digest, Sha256};
    let mut chave: [u8; 32] = Sha256::digest(usuario.as_bytes()).into();
    for _ in 0..100 {
        chave = Sha256::digest(chave).into();
    }
    let cifra = aes::Aes128::new(GenericArray::from_slice(&chave[..16]));
    let mut dados = token.as_bytes().to_vec();
    dados.resize(dados.len().next_multiple_of(16), 0);
    let mut anterior: [u8; 16] = chave[16..].try_into().unwrap();
    for bloco in dados.chunks_exact_mut(16) {
        for (b, a) in bloco.iter_mut().zip(anterior) {
            *b ^= a;
        }
        cifra.encrypt_block(GenericArray::from_mut_slice(bloco));
        anterior.copy_from_slice(bloco);
    }
    base64::engine::general_purpose::STANDARD.encode(&dados)
}

/// Entra com a conta do Tungsten, ou sai se a conta que está lá foi ele quem pôs.
/// `token`: onde fica o segredo, se é neste arquivo (no PCSX2 é em outro).
fn conta(a: &mut Arquivo, escritos: &mut Escritos, secao: &'static str, sessao: Option<&RaSession>, token: Option<String>) {
    let nome = format!("{secao}/Username");
    let la = a.ler(secao, "Username").unwrap_or_default().to_string();
    match sessao {
        Some(s) => {
            let mesma = la == s.user;
            let mut v = vec![
                // Com a mesma conta, desligar as conquistas no emulador é escolha da pessoa.
                if mesma { padrao(secao, "Enabled", "", "true") } else { sempre(secao, "Enabled", "true") },
                sempre(secao, "Username", &s.user),
                // Modo normal: salvar o estado continua valendo. Quem quer o difícil liga lá.
                padrao(secao, "ChallengeMode", "false", "false"),
            ];
            if let Some(t) = token {
                v.push(sempre(secao, "Token", t));
            }
            if !mesma || a.ler(secao, "LoginTimestamp").is_none() {
                let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                v.push(sempre(secao, "LoginTimestamp", agora));
            }
            aplicar(a, &v, escritos);
        }
        None if !la.is_empty() && escritos.get(&nome) == Some(&la) => {
            for (chave, valor) in [("Enabled", "false"), ("Username", ""), ("Token", "")] {
                if a.ler(secao, chave).is_some() {
                    a.por(secao, chave, valor);
                }
                escritos.remove(&format!("{secao}/{chave}"));
            }
        }
        None => {}
    }
}

/* ------------------------------------------------------------------ */
/* Cada emulador                                                      */
/* ------------------------------------------------------------------ */

fn duckstation(o: &mut Obra, m: Maquina, sessao: Option<&RaSession>) -> Result<(), String> {
    let v = [
        sempre("Main", "SetupWizardIncomplete", "false"),
        padrao("Main", "StartFullscreen", "false", "true"),
        padrao("Main", "ConfirmPowerOff", "true", "false"),
        padrao("AutoUpdater", "CheckAtStartup", "true", "false"),
        // 0 é automático: a maior escala que a tela mostra.
        padrao("GPU", "ResolutionScale", "1", if m.vram_mb > 1500 { 0 } else { 3 }),
        // Sem o PGXP, o 3D do PS1 em alta resolução treme e as texturas entortam.
        padrao("GPU", "PGXPEnable", "false", "true"),
        padrao("GPU", "DitheringMode", "", "TrueColor"),
        padrao("InputSources", "SDL", "true", "true"),
        padrao("InputSources", "XInput", "false", "true"),
        sempre("Logging", "LogToFile", "true"),
        padrao("Logging", "LogLevel", "Info", "Info"),
    ];
    o.arquivo("settings.ini", Formato::Ini, |a, e| {
        aplicar(a, &v, e);
        aplicar(a, &SDL_SEM_XINPUT.map(|(k, v)| padrao("SDLHints", k, "", v)), e);
        controles(a, e, "AnalogController", true);
        conta(a, e, "Cheevos", sessao, sessao.map(|s| token_duckstation(&s.token, &s.user)));
    })
}

fn pcsx2(o: &mut Obra, m: Maquina, sessao: Option<&RaSession>) -> Result<(), String> {
    let v = [
        // Sem a versão, ele joga o arquivo fora e pergunta numa janela que o controle não fecha.
        sempre("UI", "SettingsVersion", "1"),
        sempre("UI", "SetupWizardIncomplete", "false"),
        padrao("UI", "ConfirmShutdown", "true", "false"),
        padrao("UI", "StartFullscreen", "false", "true"),
        padrao("UI", "HideMouseCursor", "false", "true"),
        padrao("AutoUpdater", "CheckAtStartup", "true", "false"),
        padrao("EmuCore", "EnableFastBoot", "true", "true"),
        padrao("EmuCore", "EnableGameFixes", "true", "true"),
        // Os dois vêm do banco do próprio PCSX2, por jogo: sem patch para ele, nada muda.
        padrao("EmuCore", "EnableWideScreenPatches", "false", "true"),
        padrao("EmuCore", "EnableNoInterlacingPatches", "false", "true"),
        padrao("EmuCore/GS", "upscale_multiplier", "1", m.ps2()),
        padrao("InputSources", "SDL", "true", "true"),
        padrao("InputSources", "XInput", "false", "true"),
        padrao("InputSources", "Keyboard", "true", "true"),
        padrao("InputSources", "Mouse", "true", "true"),
        sempre("Logging", "EnableFileLogging", "true"),
    ];
    o.arquivo("inis/PCSX2.ini", Formato::Ini, |a, e| {
        aplicar(a, &v, e);
        aplicar(a, &SDL_SEM_XINPUT.map(|(k, v)| padrao("SDLHints", k, "", v)), e);
        controles(a, e, "DualShock2", false);
        conta(a, e, "Achievements", sessao, None);
    })?;
    // O token fica à parte, num arquivo que ele não mostra nem junta em relatório.
    o.arquivo("inis/secrets.ini", Formato::Ini, |a, e| match sessao {
        Some(s) => aplicar(a, &[sempre("Achievements", "Token", &s.token)], e),
        None if e.contains_key("Achievements/Token") => {
            a.por("Achievements", "Token", "");
            e.clear();
        }
        None => {}
    })?;
    // A anotação não guarda segredo: basta saber que foi o Tungsten.
    for e in o.anotacao.arquivos.values_mut() {
        if let Some(t) = e.get_mut("Achievements/Token") {
            *t = "sim".into();
        }
    }
    Ok(())
}

/// O controle do RPCS3, com os nomes do `xinput_pad_handler`. As zonas mortas são as dele.
const PS3_PAD: &str = "    Left Stick Left: LS X-
    Left Stick Down: LS Y-
    Left Stick Right: LS X+
    Left Stick Up: LS Y+
    Right Stick Left: RS X-
    Right Stick Down: RS Y-
    Right Stick Right: RS X+
    Right Stick Up: RS Y+
    Start: Start
    Select: Back
    PS Button: Back&Start
    Square: X
    Cross: A
    Circle: B
    Triangle: Y
    Left: Left
    Down: Down
    Right: Right
    Up: Up
    R1: RB
    R2: RT
    R3: RS
    L1: LB
    L2: LT
    L3: LS
    Left Stick Anti-Deadzone: 4259
    Right Stick Anti-Deadzone: 4259
    Left Stick Deadzone: 7849
    Right Stick Deadzone: 8689
    Left Trigger Threshold: 30
    Right Trigger Threshold: 30
";

fn rpcs3(o: &mut Obra, m: Maquina) -> Result<(), String> {
    let mut v = vec![
        padrao("Video", "Resolution Scale", "100", m.ps3()),
        padrao("Video", "Anisotropic Filter Override", "0", if m.vram_mb > 3500 { 16 } else { 0 }),
        padrao("Miscellaneous", "Start games in fullscreen mode", "false", "true"),
        // Fechou o jogo, volta para o Tungsten em vez de sobrar uma janela vazia.
        padrao("Miscellaneous", "Exit RPCS3 when process finishes", "false", "true"),
        padrao("Miscellaneous", "Show trophy popups", "true", "true"),
    ];
    if m.portugues {
        v.push(padrao("System", "Language", "English (US)", "Portuguese (Brazil)"));
    }
    o.arquivo("config/config.yml", Formato::Yaml, |a, e| aplicar(a, &v, e))?;
    o.arquivo("GuiConfigs/CurrentSettings.ini", Formato::Ini, |a, e| {
        // A boas-vindas aparece mesmo com `--no-gui`, e recusar fecha o emulador.
        aplicar(a, &[
            sempre("main_window", "infoBoxEnabledWelcome", "false"),
            padrao("main_window", "confirmationBoxExitGame", "true", "false"),
            padrao("main_window", "infoBoxEnabledInstallPUP", "true", "false"),
            padrao("Meta", "checkUpdateStart", "true", "false"),
        ], e)
    })?;
    /* O controle só entra onde não há nenhum: sem este arquivo, o RPCS3 liga o teclado. */
    let pad = o.dir.join("config/input_configs/global/Default.yml");
    let atual = std::fs::read_to_string(&pad).unwrap_or_default();
    let so_teclado = !atual.lines().any(|l| {
        l.trim().strip_prefix("Handler:").is_some_and(|h| !matches!(h.trim().trim_matches('"'), "Keyboard" | "Null" | ""))
    });
    let e = o.anotacao.arquivos.entry("controle".into()).or_default();
    if so_teclado && !e.contains_key("global") {
        let texto: String = (1..=2)
            .map(|n| format!("Player {n} Input:\n  Handler: XInput\n  Device: \"XInput Pad #{n}\"\n  Config:\n{PS3_PAD}"))
            .collect();
        gravar(&pad, texto.as_bytes())?;
        e.insert("global".into(), "XInput".into());
    }
    Ok(())
}

/// O perfil local do Xenia. Sem um, ele abre uma pergunta por cima do jogo e nada é salvo.
const XENIA_PERFIL: &str = "B13EBABEBABEBABE";

/// O arquivo `Account` que o "Create Profile" do Xenia gera para um perfil novo, local e
/// sem dados: o nome, e o resto em zero. Mesma conta (`EncryptAccountFile`), com a chave
/// de ofuscação que o código aberto do Xenia usa para o arquivo de perfil.
fn xenia_conta(nome: &str) -> Vec<u8> {
    use hmac::{Hmac, Mac};
    const CHAVE: [u8; 16] = [0xE1, 0xBC, 0x15, 0x9C, 0x73, 0xB1, 0xEA, 0xE9, 0xAB, 0x31, 0x70, 0xF3, 0xAD, 0x47, 0xEB, 0xF3];
    let hash = |dados: &[u8]| -> [u8; 16] {
        let mut h = <Hmac<sha1::Sha1> as Mac>::new_from_slice(&CHAVE).unwrap();
        h.update(dados);
        h.finalize().into_bytes()[..16].try_into().unwrap()
    };
    const CONTA: usize = 0x17C;
    let mut corpo = vec![0u8; 8 + CONTA];
    corpo[..8].fill(0xFD);
    for (n, c) in nome.encode_utf16().take(15).enumerate() {
        corpo[16 + n * 2..18 + n * 2].copy_from_slice(&c.to_be_bytes());
    }
    let selo = hash(&corpo);
    rc4(&hash(&selo), &mut corpo);
    [selo.as_slice(), &corpo].concat()
}

fn rc4(chave: &[u8], dados: &mut [u8]) {
    let mut s: [u8; 256] = std::array::from_fn(|n| n as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(chave[i % chave.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    for b in dados {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        *b ^= s[s[i as usize].wrapping_add(s[j as usize]) as usize];
    }
}

fn xenia(o: &mut Obra) -> Result<(), String> {
    let conteudo = o.dir.join("content");
    let tem_perfil = std::fs::read_dir(&conteudo).is_ok_and(|e| {
        e.flatten().any(|p| {
            let x = p.file_name();
            p.path().join("FFFE07D1/00010000").join(&x).join("Account").is_file()
        })
    });
    let mut v = vec![
        padrao("Display", "fullscreen", "false", "true"),
        padrao("UI", "show_achievement_notification", "false", "true"),
        padrao("General", "discord", "true", "false"),
    ];
    if !tem_perfil {
        let conta = conteudo.join(XENIA_PERFIL).join("FFFE07D1/00010000").join(XENIA_PERFIL).join("Account");
        gravar(&conta, &xenia_conta("Jogador"))?;
        v.push(padrao("Profiles", "logged_profile_slot_0_xuid", "", format!("\"{XENIA_PERFIL}\"")));
    }
    o.arquivo("xenia-canary.config.toml", Formato::Ini, |a, e| aplicar(a, &v, e))
}

/// O lembrete que o Xenia mostra uma vez, numa caixa que o controle não fecha. O Tungsten
/// o mostra na própria tela ao instalar, e só então diz ao Xenia que foi visto.
pub const XENIA_LEMBRETE: &str =
    "O Xenia lembra: é para os jogos do seu Xbox 360, e não há suporte para cópias ilegais.";

pub fn xenia_lembrete_visto() {
    use windows::core::w;
    use windows::Win32::System::Registry::*;
    unsafe {
        let (mut atual, mut tam) = ([0u8; 8], 8u32);
        let (pasta, nome) = (w!("SOFTWARE\\Xenia"), w!("XEFLAGS"));
        let _ = RegGetValueW(HKEY_CURRENT_USER, pasta, nome, RRF_RT_REG_QWORD, None, Some(atual.as_mut_ptr().cast()), Some(&mut tam));
        let novo = u64::from_le_bytes(atual) | 1;
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, pasta, nome, REG_QWORD.0, Some((&novo as *const u64).cast()), 8);
    }
}

/// Ryujinx: um JSON só. Sem a versão certa ele descarta tudo e volta ao teclado, então o
/// ponto de partida é o arquivo que a 1.4.0 gera; as versões mais novas convertem dele.
fn ryujinx(o: &mut Obra, m: Maquina) -> Result<(), String> {
    use serde_json::{json, Value};
    let caminho = o.dir.join("portable/Config.json");
    let texto = match std::fs::read(&caminho) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("{}: {e}", caminho.display())),
    };
    let modelo = include_bytes!("../assets/emuladores/ryujinx-73.json").as_slice();
    let lido: Value = serde_json::from_slice(if texto.is_empty() { modelo } else { &texto })
        .map_err(|e| format!("{}: {e}", caminho.display()))?;
    let mut c = lido.clone();
    let obj = c.as_object_mut().ok_or("Config.json do Ryujinx inesperado")?;
    let e = o.anotacao.arquivos.entry("portable/Config.json".into()).or_default();
    let escala = m.vezes(1080, if m.vram_mb > 7000 { 3 } else if m.vram_mb > 5000 { 2 } else { 1 });
    let mut v = vec![
        ("start_fullscreen", json!(false), json!(true)),
        ("show_console", json!(true), json!(false)),
        ("show_confirm_exit", json!(true), json!(false)),
        ("update_checker_type", json!("PromptAtStartup"), json!("Off")),
        ("enable_discord_integration", json!(true), json!(false)),
        ("res_scale", json!(1), json!(escala)),
    ];
    if m.portugues {
        v.push(("system_language", json!("AmericanEnglish"), json!("BrazilianPortuguese")));
        v.push(("language_code", json!("en_US"), json!("pt_BR")));
    }
    for (chave, de, valor) in v {
        let atual = obj.get(chave);
        let pode = match (atual, e.get(chave)) {
            (None, _) => true,
            (Some(a), Some(antes)) => a.to_string() == *antes,
            (Some(a), None) => *a == de,
        };
        if pode {
            e.insert(chave.into(), valor.to_string());
            obj.insert(chave.into(), valor);
        }
    }
    /* O CONTROLE É O QUE ESTÁ LIGADO AGORA, conferido a cada abertura: a identidade muda
     * de um controle para outro. Só enquanto o que está lá for o teclado de fábrica ou o
     * que o Tungsten pôs. */
    let pads = dois_pads(m);
    let la = obj.get("input_config").cloned().unwrap_or_default();
    let so_teclado = la.as_array().is_none_or(|l| l.iter().all(|c| c["backend"] == "WindowKeyboard"));
    let nosso = e.get("input_config").is_some_and(|antes| *antes == ids_do_ryujinx(&la));
    let livre = if e.contains_key("input_config") { nosso } else { so_teclado };
    if livre && !pads.is_empty() {
        let novos: Vec<Value> = pads.iter().enumerate().map(|(n, (p, iguais))| ryujinx_pad(n, *p, *iguais)).collect();
        let novos = Value::Array(novos);
        let ids = ids_do_ryujinx(&novos);
        if ids != ids_do_ryujinx(&la) {
            let postos: Vec<Value> = novos.as_array().into_iter().flatten().map(|c| json!({
                "player_index": c["player_index"],
                "enable_dynamic_input_swap": false,
                "devices": [{ "type": "Controller", "id": c["id"], "profile_name": null }],
            })).collect();
            obj.insert("player_input_assignments".into(), Value::Array(postos));
            obj.insert("input_config".into(), novos);
        }
        e.insert("input_config".into(), ids);
    }
    if c != lido || texto.is_empty() {
        gravar(&caminho, &serde_json::to_vec_pretty(&c).map_err(|e| e.to_string())?)?;
    }
    Ok(())
}

/// Os controles de um `input_config`, para saber se ainda são os que o Tungsten pôs.
fn ids_do_ryujinx(lista: &serde_json::Value) -> String {
    lista.as_array().into_iter().flatten().filter_map(|c| c["id"].as_str()).collect::<Vec<_>>().join(" ")
}

/// O controle padrão do próprio Ryujinx (`InputConfigDefaults`), com a identidade deste:
/// o GUID do SDL escrito como o .NET escreve, com o número entre os iguais na frente.
fn ryujinx_pad(n: usize, p: PadX, iguais: usize) -> serde_json::Value {
    let g = p.guid();
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let id = format!("{iguais}-0000{:02x}{:02x}-{:02x}{:02x}-{}-{}-{}", g[1], g[0], g[5], g[4], hex(&g[6..8]), hex(&g[8..10]), hex(&g[10..]));
    let vara = |lado: &str| serde_json::json!({
        "joystick": lado, "stick_button": format!("{lado}Stick"),
        "invert_stick_x": false, "invert_stick_y": false, "rotate90_cw": false,
    });
    serde_json::json!({
        "version": 1,
        "backend": "GamepadSDL3",
        "id": id,
        "name": "Xbox Controller",
        "controller_type": "ProController",
        "player_index": format!("Player{}", n + 1),
        "enable_dynamic_gamepad_swap": false,
        "deadzone_left": 0.1, "deadzone_right": 0.1, "range_left": 1, "range_right": 1, "trigger_threshold": 0.5,
        "left_joycon_stick": vara("Left"),
        "right_joycon_stick": vara("Right"),
        "left_joycon": {
            "button_minus": "Minus", "button_l": "LeftShoulder", "button_zl": "LeftTrigger",
            "button_sl": "SingleLeftTrigger0", "button_sr": "SingleRightTrigger0",
            "dpad_up": "DpadUp", "dpad_down": "DpadDown", "dpad_left": "DpadLeft", "dpad_right": "DpadRight",
        },
        // Pela posição, como no Switch: o A dele é o botão da direita.
        "right_joycon": {
            "button_plus": "Plus", "button_r": "RightShoulder", "button_zr": "RightTrigger",
            "button_sl": "SingleLeftTrigger1", "button_sr": "SingleRightTrigger1",
            "button_a": "B", "button_b": "A", "button_x": "Y", "button_y": "X",
        },
        "motion": { "motion_backend": "GamepadDriver", "sensitivity": 100, "gyro_deadzone": 1, "enable_motion": true },
        "rumble": { "strong_rumble": 1, "weak_rumble": 1, "enable_rumble": true, "use_hd_rumble": false },
    })
}

/// As ligações do Lichii para um controle XInput, com a numeração que o SDL dá a ele.
fn lichii_pad(p: PadX, iguais: usize) -> Vec<(&'static str, String)> {
    let guid: String = p.guid().iter().map(|b| format!("{b:02x}")).collect();
    let base = format!("engine:sdl,port:{iguais},guid:{guid}");
    let mut out: Vec<(&'static str, String)> = [
        ("a", 1), ("b", 0), ("x", 3), ("y", 2), ("l", 4), ("r", 5), ("minus", 6), ("plus", 7), ("lstick", 8), ("rstick", 9), ("home", 10),
        ("slleft", 4), ("srleft", 5), ("slright", 4), ("srright", 5),
    ].map(|(b, n)| (b, format!("{base},button:{n}"))).to_vec();
    out.extend([("dup", "up"), ("ddown", "down"), ("dleft", "left"), ("dright", "right")].map(|(b, d)| (b, format!("{base},hat:0,direction:{d}"))));
    out.extend([("zl", 2), ("zr", 5)].map(|(b, n)| (b, format!("{base},axis:{n},threshold:0.5,invert:+"))));
    out
}

/// Lichii (família do yuzu): o `qt-config.ini` dele marca cada chave com `\default`.
fn lichii(o: &mut Obra, m: Maquina) -> Result<(), String> {
    o.arquivo("user/config/qt-config.ini", Formato::Ini, |a, e| {
        aplicar(a, &[
            padrao("UI", "fullscreen", "false", "true"),
            padrao("UI", "fullscreen\\default", "true", "false"),
            padrao("UI", "confirmStop", "0", "2"),
            padrao("UI", "confirmStop\\default", "true", "false"),
            padrao("UI", "firstStart", "true", "false"),
            padrao("UI", "firstStart\\default", "true", "false"),
            padrao("UI", "check_for_updates", "true", "false"),
            padrao("UI", "check_for_updates\\default", "true", "false"),
        ], e);
        /* Com mais de um controle (ou um receptor que se mostra como três), o Lichii deixa a
         * escolha para a pessoa e fica no teclado. Só entra no lugar dele ou do que o
         * Tungsten pôs antes, e acompanha o controle que está ligado. */
        for (n, (pad, iguais)) in dois_pads(m).into_iter().enumerate() {
            let j = format!("player_{n}");
            let marca = format!("{j}/*");
            let la = a.ler("Controls", &format!("{j}_button_a")).unwrap_or_default().to_string();
            let livre = match e.get(&marca) {
                Some(antes) => *antes == la,
                None => la.is_empty() || la.contains("engine:keyboard") || la == "[empty]",
            };
            if !livre {
                continue;
            }
            let mut por = |chave: String, valor: String| {
                a.por("Controls", &format!("{chave}\\default"), "false");
                a.por("Controls", &chave, &valor);
            };
            let ligacoes = lichii_pad(pad, iguais);
            let nova = ligacoes[0].1.clone();
            if nova == la {
                continue;
            }
            let base = nova.rsplit_once(',').map(|(b, _)| b.to_string()).unwrap_or_default();
            for (botao, valor) in ligacoes {
                por(format!("{j}_button_{botao}"), format!("\"{valor}\""));
            }
            for (vara, x, y) in [("lstick", 0, 1), ("rstick", 3, 4)] {
                por(format!("{j}_{vara}"), format!("\"{base},axis_x:{x},axis_y:{y},offset_x:0.000000,offset_y:0.000000,invert_x:+,invert_y:+\""));
            }
            por(format!("{j}_connected"), "true".into());
            e.insert(marca, nova);
        }
    })
}

/// RetroArch: o geral no `retroarch.cfg` e a resolução dos núcleos 3D, um arquivo por
/// núcleo (`config\<núcleo>\<núcleo>.opt`). Os 2D já saem certos de fábrica.
fn retroarch(o: &mut Obra, m: Maquina) -> Result<(), String> {
    let mut v = vec![
        padrao("", "video_fullscreen", "false", "true"),
        padrao("", "pause_nonactive", "true", "false"),
        padrao("", "quit_press_twice", "true", "false"),
        padrao("", "rgui_show_start_screen", "true", "false"),
        padrao("", "notification_show_autoconfig", "true", "false"),
        // O analógico também vale de direcional nos consoles que não tinham analógico.
        padrao("", "input_player1_analog_dpad_mode", "0", "1"),
        padrao("", "input_player2_analog_dpad_mode", "0", "1"),
    ];
    if m.portugues {
        v.push(padrao("", "user_language", "0", "7"));
    }
    o.arquivo("retroarch.cfg", Formato::Plano, |a, e| aplicar(a, &v, e))?;
    let teto = if m.vram_mb > 3500 { 8 } else if m.vram_mb > 1500 { 4 } else { 2 };
    let nucleos: [(&str, Vec<Ajuste>); 4] = [
        ("Mupen64Plus-Next", vec![
            padrao("", "mupen64plus-rdp-plugin", "gliden64", "gliden64"),
            padrao("", "mupen64plus-EnableNativeResFactor", "0", m.vezes(240, teto)),
        ]),
        ("Flycast", vec![padrao("", "reicast_internal_resolution", "640x480", m.dreamcast())]),
        ("PPSSPP", vec![padrao("", "ppsspp_internal_resolution", "480x272", m.psp())]),
        ("Opera", vec![padrao("", "opera_high_resolution", "disabled", "enabled")]),
    ];
    for (nome, ajustes) in nucleos {
        o.arquivo(&format!("config/{nome}/{nome}.opt"), Formato::Plano, |a, e| aplicar(a, &ajustes, e))?;
    }
    Ok(())
}

/* ------------------------------------------------------------------ */
/* Porta de entrada                                                   */
/* ------------------------------------------------------------------ */

/// A pessoa apontou, no próprio emulador, outra pasta de BIOS?
pub fn bios_em_outro_lugar(system: System, exe: &Path) -> bool {
    let (arquivo, secao, chave) = match system {
        System::Ps1 => ("settings.ini", "BIOS", "SearchDirectory"),
        System::Ps2 => ("inis/PCSX2.ini", "Folders", "Bios"),
        _ => return false,
    };
    let Some(texto) = exe.parent().and_then(|d| std::fs::read_to_string(d.join(arquivo)).ok()) else { return false };
    Arquivo::de(Formato::Ini, &texto).ler(secao, chave).is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("bios"))
}

/// Foi o Tungsten que instalou este emulador?
pub fn nosso(exe: &Path) -> bool {
    exe.starts_with(crate::emu_baixar::pasta())
}

/// Deixa o emulador deste console pronto para jogar. Um erro aqui não impede abrir.
pub fn preparar(system: System, exe: &Path) -> Result<(), String> {
    if !nosso(exe) {
        return Ok(());
    }
    let dir = exe.parent().ok_or("pasta do emulador")?;
    preparar_em(system, dir, Maquina::desta(), crate::conquistas_extra::ra_session().as_ref())
}

fn preparar_em(system: System, dir: &Path, m: Maquina, sessao: Option<&RaSession>) -> Result<(), String> {
    // Duas aberturas ao mesmo tempo (instalar e jogar) não escrevem por cima uma da outra.
    static UMA: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _uma = UMA.lock().unwrap_or_else(|e| e.into_inner());
    let mut o = Obra::abrir(dir);
    let feito = match system {
        System::Ps1 => duckstation(&mut o, m, sessao),
        System::Ps2 => pcsx2(&mut o, m, sessao),
        System::Ps3 => rpcs3(&mut o, m),
        System::Xbox360 => xenia(&mut o),
        System::Switch2 => lichii(&mut o, m),
        System::Switch => ryujinx(&mut o, m),
        _ => retroarch(&mut o, m),
    };
    o.fechar()?;
    feito
}

/// A conta do RetroAchievements mudou: passa para todos os emuladores instalados.
pub fn repassar_conta(config: &crate::emulators::Config) {
    if config.retroarch.is_file() {
        crate::conquistas_extra::configure_retroarch(&config.retroarch);
    }
    for s in config.setups.iter().filter(|s| matches!(s.system, System::Ps1 | System::Ps2) && s.executable.is_file()) {
        if let Err(e) = preparar(s.system, &s.executable) {
            eprintln!("emulador {}: {e}", s.system.emulator());
        }
    }
}

/// O log de onde saem os avisos de conquista deste emulador.
///
/// A PASTA DE DADOS É A QUE O EMULADOR ESCOLHE (`Core::SetCriticalFolders` do DuckStation):
/// - portátil com `portable.txt` OU com o `settings.ini` ao lado do executável;
/// - senão `Documentos\DuckStation`, quando existe (as instalações antigas), e só então
///   `%LOCALAPPDATA%\DuckStation`. Antes o `settings.ini` e o Documentos ficavam de fora, e o
///   DuckStation instalado pela pessoa escrevia o log onde ninguém lia.
/// Documentos é a pasta que o Windows diz (o OneDrive pode tê-la levado), como no PCSX2.
pub fn log_de_conquistas(system: System, exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    log_de_conquistas_em(system, dir, crate::conquistas_emu::documentos(), std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
}

fn log_de_conquistas_em(system: System, dir: &Path, documentos: Option<PathBuf>, local: Option<PathBuf>) -> Option<PathBuf> {
    let portatil = |nomes: &[&str]| nomes.iter().any(|n| dir.join(n).is_file());
    Some(match system {
        System::Ps1 if portatil(&["portable.txt", "settings.ini"]) => dir.join("duckstation.log"),
        System::Ps1 => match documentos.map(|d| d.join("DuckStation")).filter(|d| d.is_dir()) {
            Some(antiga) => antiga.join("duckstation.log"),
            None => local?.join("DuckStation/duckstation.log"),
        },
        System::Ps2 if portatil(&["portable.ini", "portable.txt"]) => dir.join("logs/emulog.txt"),
        System::Ps2 => documentos?.join("PCSX2/logs/emulog.txt"),
        s if s.is_retro() => dir.join("logs/retroarch.log"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O log do DuckStation e do PCSX2 onde cada um de fato escreve.
    #[test]
    fn o_log_de_conquistas_fica_onde_o_emulador_escreve() {
        let raiz = std::env::temp_dir().join(format!("vitrine-logconq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let (exe, docs, local) = (raiz.join("emu"), raiz.join("Docs"), raiz.join("Local"));
        std::fs::create_dir_all(&exe).unwrap();
        std::fs::create_dir_all(&docs).unwrap();
        let log = |s| log_de_conquistas_em(s, &exe, Some(docs.clone()), Some(local.clone()));
        assert_eq!(log(System::Ps1), Some(local.join("DuckStation/duckstation.log")));
        std::fs::create_dir_all(docs.join("DuckStation")).unwrap();
        assert_eq!(log(System::Ps1), Some(docs.join("DuckStation/duckstation.log")), "a instalação antiga, em Documentos");
        std::fs::write(exe.join("settings.ini"), b"").unwrap();
        assert_eq!(log(System::Ps1), Some(exe.join("duckstation.log")), "settings.ini ao lado também é portátil");
        assert_eq!(log(System::Ps2), Some(docs.join("PCSX2/logs/emulog.txt")));
        std::fs::write(exe.join("portable.ini"), b"").unwrap();
        assert_eq!(log(System::Ps2), Some(exe.join("logs/emulog.txt")));
        std::fs::remove_dir_all(&raiz).unwrap();
    }

    const M: Maquina = Maquina { altura: 1080, vram_mb: 8192, portugues: true, pads: [None; 4] };
    const PAD: PadX = PadX { vid: 0x3537, pid: 0x1015, versao: 0x0114, subtipo: 1 };
    const DOIS: Maquina = Maquina { pads: [None, Some(PAD), Some(PAD), None], ..M };

    fn pasta(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-emucfg-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn ler(d: &Path, nome: &str) -> String {
        std::fs::read_to_string(d.join(nome)).unwrap()
    }
    fn valor(d: &Path, nome: &str, f: Formato, s: &str, k: &str) -> Option<String> {
        Arquivo::de(f, &ler(d, nome)).ler(s, k).map(str::to_string)
    }
    fn sessao() -> RaSession {
        RaSession { user: "Fulano".into(), token: "abcDEF1234567890".into() }
    }

    /// O PSP sai na altura da tela, só com um dos tamanhos que o núcleo aceita.
    #[test]
    fn o_psp_sai_na_resolucao_da_tela() {
        let d = std::env::temp_dir().join(format!("vitrine-psp-opt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        preparar_em(System::Psp, &d, M, None).unwrap();
        let opt = std::fs::read_to_string(d.join("config/PPSSPP/PPSSPP.opt")).unwrap();
        assert!(opt.contains("ppsspp_internal_resolution = \"1920x1088\""), "{opt}");
        std::fs::remove_dir_all(&d).unwrap();
        for (altura, vram_mb, certo) in [(720, 1024, "960x544"), (1440, 8192, "2880x1632"), (2160, 24000, "3840x2176")] {
            assert_eq!(Maquina { altura, vram_mb, ..M }.psp(), certo);
        }
    }

    #[test]
    fn a_escolha_da_pessoa_ganha_e_o_que_e_nosso_acompanha_a_tela() {
        let d = pasta("escolha");
        let ini = |k: &str, s: &str| valor(&d, "inis/PCSX2.ini", Formato::Ini, s, k);
        preparar_em(System::Ps2, &d, M, None).unwrap();
        assert_eq!(ini("upscale_multiplier", "EmuCore/GS").as_deref(), Some("3"));
        // Trocou a tela: o que é do Tungsten acompanha.
        preparar_em(System::Ps2, &d, Maquina { altura: 2160, ..M }, None).unwrap();
        assert_eq!(ini("upscale_multiplier", "EmuCore/GS").as_deref(), Some("6"));
        // A pessoa mexeu no emulador: fica.
        let texto = ler(&d, "inis/PCSX2.ini")
            .replace("upscale_multiplier = 6", "upscale_multiplier = 2")
            .replace("EnableWideScreenPatches = true", "EnableWideScreenPatches = false")
            .replace("SetupWizardIncomplete = false", "SetupWizardIncomplete = true");
        std::fs::write(d.join("inis/PCSX2.ini"), texto).unwrap();
        preparar_em(System::Ps2, &d, M, None).unwrap();
        assert_eq!(ini("upscale_multiplier", "EmuCore/GS").as_deref(), Some("2"));
        assert_eq!(ini("EnableWideScreenPatches", "EmuCore").as_deref(), Some("false"));
        // O que trava a abertura volta sempre.
        assert_eq!(ini("SetupWizardIncomplete", "UI").as_deref(), Some("false"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn repetir_nao_muda_um_byte() {
        for (n, system) in [System::Ps1, System::Ps2, System::Ps3, System::Xbox360, System::Switch, System::Switch2, System::Snes].into_iter().enumerate() {
            let d = pasta(&format!("repetir{n}"));
            let tudo = |d: &Path| {
                let mut out = BTreeMap::new();
                let mut fila = vec![d.to_path_buf()];
                while let Some(p) = fila.pop() {
                    for e in std::fs::read_dir(p).unwrap().flatten() {
                        if e.path().is_dir() { fila.push(e.path()) } else { out.insert(e.path(), std::fs::read(e.path()).unwrap()); }
                    }
                }
                out
            };
            preparar_em(system, &d, DOIS, Some(&sessao())).unwrap();
            let antes = tudo(&d);
            assert!(antes.len() >= 2, "{system:?}");
            preparar_em(system, &d, DOIS, Some(&sessao())).unwrap();
            assert_eq!(antes, tudo(&d), "{system:?}");
            std::fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn controle_entra_no_lugar_do_teclado_e_nunca_de_outro_controle() {
        let d = pasta("controle");
        std::fs::write(d.join("settings.ini"), "[Main]\nSetupWizardIncomplete = true\n\n[Pad1]\nType = AnalogController\nUp = Keyboard/UpArrow\n\n[Pad2]\nType = DigitalController\nCross = XInput-1/B\n\n[Audio]\nBackend = Cubeb\n").unwrap();
        preparar_em(System::Ps1, &d, M, None).unwrap();
        let v = |s, k| valor(&d, "settings.ini", Formato::Ini, s, k);
        assert_eq!(v("Pad1", "Cross").as_deref(), Some("XInput-0/A"));
        assert_eq!(v("Pad1", "Up").as_deref(), Some("XInput-0/DPadUp"));
        assert_eq!(v("Pad2", "Cross").as_deref(), Some("XInput-1/B"));
        assert_eq!(v("Pad2", "Type").as_deref(), Some("DigitalController"));
        assert_eq!(v("Audio", "Backend").as_deref(), Some("Cubeb"));
        assert_eq!(v("Main", "SetupWizardIncomplete").as_deref(), Some("false"));
        // As duas ligações do mesmo botão, e nada do SDL que repita um controle XInput.
        let t = ler(&d, "settings.ini");
        assert!(t.contains("Cross = XInput-0/A\nCross = SDL-0/A\n") && t.contains("SDL_JOYSTICK_DIRECTINPUT = 0"));
        // Depois de configurado uma vez, voltar para o teclado é escolha da pessoa.
        let t = ler(&d, "settings.ini").lines().map(|l| if l.contains("SDL-0") || l.contains("XInput-0") { "Up = Keyboard/W" } else { l }).collect::<Vec<_>>().join("\n");
        std::fs::write(d.join("settings.ini"), t).unwrap();
        preparar_em(System::Ps1, &d, M, None).unwrap();
        assert_eq!(v("Pad1", "Up").as_deref(), Some("Keyboard/W"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn switch_recebe_o_controle_que_esta_ligado() {
        use serde_json::Value;
        let d = pasta("ryujinx");
        let c = || serde_json::from_str::<Value>(&ler(&d, "portable/Config.json")).unwrap();
        // Sem controle ligado: o teclado de fábrica continua.
        preparar_em(System::Switch, &d, M, None).unwrap();
        assert_eq!((&c()["version"], &c()["start_fullscreen"], &c()["input_config"][0]["backend"]), (&73.into(), &true.into(), &"WindowKeyboard".into()));
        preparar_em(System::Switch, &d, DOIS, None).unwrap();
        let v = c();
        assert_eq!(v["input_config"][0]["id"], "0-00000003-3537-0000-1510-000014017801");
        assert_eq!(v["input_config"][1]["id"], "1-00000003-3537-0000-1510-000014017801");
        assert_eq!(v["player_input_assignments"][1]["player_index"], "Player2");
        // Outro controle: acompanha. Mexido pela pessoa: fica.
        let outro = Maquina { pads: [Some(PadX { vid: 0x045E, pid: 0x028E, ..PAD }), None, None, None], ..M };
        preparar_em(System::Switch, &d, outro, None).unwrap();
        assert_eq!(c()["input_config"][0]["id"], "0-00000003-045e-0000-8e02-000014017801");
        std::fs::write(d.join("portable/Config.json"), ler(&d, "portable/Config.json").replace("8e02", "dd02")).unwrap();
        preparar_em(System::Switch, &d, DOIS, None).unwrap();
        assert_eq!(c()["input_config"][0]["id"], "0-00000003-045e-0000-dd02-000014017801");
        std::fs::remove_dir_all(&d).unwrap();

        let d = pasta("lichii");
        let v = |k| valor(&d, "user/config/qt-config.ini", Formato::Ini, "Controls", k);
        std::fs::create_dir_all(d.join("user/config")).unwrap();
        std::fs::write(d.join("user/config/qt-config.ini"), "[Controls]\nplayer_0_button_a\\default=false\nplayer_0_button_a=\"engine:keyboard,code:67,toggle:0\"\n").unwrap();
        preparar_em(System::Switch2, &d, DOIS, None).unwrap();
        assert_eq!(v("player_0_button_a").as_deref(), Some("engine:sdl,port:0,guid:03000000373500001510000014017801,button:1"));
        assert_eq!(v("player_1_button_dup").as_deref(), Some("engine:sdl,port:1,guid:03000000373500001510000014017801,hat:0,direction:up"));
        assert_eq!(v("player_1_connected").as_deref(), Some("true"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn o_controle_do_ps3_e_um_yaml_com_recuo_igual() {
        let linhas: Vec<&str> = PS3_PAD.lines().collect();
        assert_eq!(linhas.len(), 31);
        assert!(linhas.iter().all(|l| l.starts_with("    ") && !l.starts_with("     ") && l.contains(": ")), "{PS3_PAD}");
    }

    #[test]
    fn conta_entra_sai_e_respeita_a_de_quem_entrou_pelo_emulador() {
        let d = pasta("conta");
        preparar_em(System::Ps2, &d, M, Some(&sessao())).unwrap();
        let v = |k| valor(&d, "inis/PCSX2.ini", Formato::Ini, "Achievements", k);
        let segredo = || valor(&d, "inis/secrets.ini", Formato::Ini, "Achievements", "Token");
        assert_eq!((v("Enabled").as_deref(), v("Username").as_deref()), (Some("true"), Some("Fulano")));
        assert_eq!(segredo().as_deref(), Some("abcDEF1234567890"));
        // O segredo não vai para o ini principal nem para a anotação.
        assert!(!ler(&d, "inis/PCSX2.ini").contains("abcDEF") && !ler(&d, "tungsten-config.json").contains("abcDEF"));
        // Saiu no Tungsten: sai no emulador.
        preparar_em(System::Ps2, &d, M, None).unwrap();
        assert_eq!((v("Enabled").as_deref(), v("Username").as_deref(), segredo().as_deref()), (Some("false"), Some(""), Some("")));
        std::fs::remove_dir_all(&d).unwrap();
        // Entrou por conta própria no emulador, sem conta no Tungsten: não encosta.
        let d = pasta("conta2");
        std::fs::create_dir_all(d.join("inis")).unwrap();
        std::fs::write(d.join("inis/PCSX2.ini"), "[Achievements]\nEnabled = true\nUsername = Outro\n").unwrap();
        std::fs::write(d.join("inis/secrets.ini"), "[Achievements]\nToken = dele\n").unwrap();
        preparar_em(System::Ps2, &d, M, None).unwrap();
        assert_eq!(valor(&d, "inis/PCSX2.ini", Formato::Ini, "Achievements", "Username").as_deref(), Some("Outro"));
        assert_eq!(valor(&d, "inis/secrets.ini", Formato::Ini, "Achievements", "Token").as_deref(), Some("dele"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// O mesmo cálculo do `DecryptLoginToken`: o que escrevemos, ele lê.
    #[test]
    fn token_do_duckstation_volta_inteiro() {
        use aes::cipher::{generic_array::GenericArray, BlockDecrypt, KeyInit};
        use base64::Engine as _;
        use sha2::{Digest, Sha256};
        for token in ["abcDEF1234567890", "curto", "um token maior do que um bloco só"] {
            let mut chave: [u8; 32] = Sha256::digest(b"Fulano").into();
            for _ in 0..100 { chave = Sha256::digest(chave).into(); }
            let cifrado = base64::engine::general_purpose::STANDARD.decode(token_duckstation(token, "Fulano")).unwrap();
            assert_eq!(cifrado.len() % 16, 0);
            let cifra = aes::Aes128::new(GenericArray::from_slice(&chave[..16]));
            let mut anterior = chave[16..].to_vec();
            let mut claro = Vec::new();
            for bloco in cifrado.chunks(16) {
                let mut b = GenericArray::clone_from_slice(bloco);
                cifra.decrypt_block(&mut b);
                claro.extend(b.iter().zip(&anterior).map(|(a, b)| a ^ b));
                anterior = bloco.to_vec();
            }
            assert_eq!(String::from_utf8(claro).unwrap().trim_end_matches('\0'), token);
        }
    }

    /// O mesmo caminho do `DecryptAccountFile`: selo confere e o nome aparece.
    #[test]
    fn perfil_do_xenia_confere() {
        use hmac::{Hmac, Mac};
        // Vetor conhecido do RC4.
        let mut v = b"Plaintext".to_vec();
        rc4(b"Key", &mut v);
        assert_eq!(v, [0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]);
        let a = xenia_conta("Jogador");
        assert_eq!(a.len(), 0x194);
        let chave = [0xE1u8, 0xBC, 0x15, 0x9C, 0x73, 0xB1, 0xEA, 0xE9, 0xAB, 0x31, 0x70, 0xF3, 0xAD, 0x47, 0xEB, 0xF3];
        let h = |d: &[u8]| { let mut h = <Hmac<sha1::Sha1> as Mac>::new_from_slice(&chave).unwrap(); h.update(d); h.finalize().into_bytes().to_vec() };
        let mut corpo = a[16..].to_vec();
        rc4(&h(&a[..16])[..16], &mut corpo);
        assert_eq!(h(&corpo)[..16], a[..16]);
        let nome: String = corpo[16..48].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|&c| c != 0).map(|c| char::from_u32(c as u32).unwrap()).collect();
        assert_eq!(nome, "Jogador");
    }

    #[test]
    fn rpcs3_completa_o_yaml_que_ja_existe() {
        let d = pasta("ps3");
        std::fs::create_dir_all(d.join("config")).unwrap();
        std::fs::write(d.join("config/config.yml"), "Core:\n  PPU Decoder: Recompiler (LLVM)\nVideo:\n  Renderer: Vulkan\n  Resolution Scale: 100\n  Vulkan:\n    Adapter: X\nSystem:\n  Language: Japanese\n").unwrap();
        preparar_em(System::Ps3, &d, M, None).unwrap();
        let v = |s, k| valor(&d, "config/config.yml", Formato::Yaml, s, k);
        assert_eq!(v("Video", "Resolution Scale").as_deref(), Some("150"));
        assert_eq!(v("System", "Language").as_deref(), Some("Japanese"));
        let t = ler(&d, "config/config.yml");
        assert!(t.contains("  Vulkan:\n    Adapter: X\n  Anisotropic Filter Override: 16\nSystem:"), "{t}");
        assert!(t.contains("Miscellaneous:\n  Start games in fullscreen mode: true\n"), "{t}");
        assert!(ler(&d, "config/input_configs/global/Default.yml").contains("Handler: XInput"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn xenia_le_o_comentario_que_ele_mesmo_escreve() {
        let d = pasta("x360");
        std::fs::write(d.join("xenia-canary.config.toml"), "[Display]\nfullscreen = false\t# Whether\n[General]\ndiscord = true # x\n[UI]\nshow_achievement_notification = true\n").unwrap();
        preparar_em(System::Xbox360, &d, M, None).unwrap();
        let v = |s, k| valor(&d, "xenia-canary.config.toml", Formato::Ini, s, k);
        assert_eq!((v("Display", "fullscreen").as_deref(), v("General", "discord").as_deref()), (Some("true"), Some("false")));
        assert_eq!(v("Profiles", "logged_profile_slot_0_xuid").as_deref(), Some(XENIA_PERFIL));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_resolucao_segue_a_tela_e_a_placa() {
        let m = |altura, vram_mb| Maquina { altura, vram_mb, portugues: false, pads: [None; 4] };
        assert_eq!([m(720, 8192).ps2(), m(1080, 8192).ps2(), m(1440, 8192).ps2(), m(2160, 8192).ps2(), m(2160, 1024).ps2()], [2, 3, 4, 6, 2]);
        assert_eq!([m(1080, 8192).ps3(), m(2160, 12288).ps3(), m(2160, 4096).ps3(), m(1080, 2048).ps3()], [150, 300, 150, 100]);
        assert_eq!([m(1080, 8192).vezes(240, 8), m(2160, 8192).vezes(240, 8), m(2160, 0).vezes(240, 2)], [5, 8, 2]);
    }
}
