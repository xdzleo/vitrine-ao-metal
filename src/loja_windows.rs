//! Os jogos da conta baixados pela Loja do Windows, sem abrir o app Xbox.
//!
//! POR QUE A LOJA E NÃO O CAMINHO DIRETO (`xodus-cli streaming`): o caminho direto põe o
//! jogo numa pasta comum e, para abrir, descriptografa o executável e troca o
//! `xgameruntime.dll` da Microsoft pelo aberto. Jogo com anti-cheat (Gears of War: E-Day,
//! com Easy Anti-Cheat) recusa isso, e jogo de outra loja no Game Pass (Ubisoft+, EA Play)
//! chega só como um marcador de 10 MB. A Loja do Windows instala o pacote de verdade,
//! registrado no Gaming Services, como o app Xbox faz: o jogo abre pelo próprio Windows,
//! com o runtime e o anti-cheat originais, e a Loja o mantém atualizado sozinha.
//!
//! É O MESMO PEDIDO DO APP XBOX: `AppInstallManager.StartAppInstallAsync(produto)`. A conta é
//! a que está na Loja do Windows deste PC.
//!
//! CIFRADO DO COMEÇO AO FIM. O Windows baixa o MSIXVC como a Microsoft o serve, os Serviços de
//! Jogos o montam cifrado em `<disco>:\XboxGames`, e a chave vem da licença da conta: o executável
//! não se deixa ler nem copiar, e só roda aberto pelo Windows. Nada aqui o descriptografa. É sempre
//! o primeiro caminho; o direto só entra se a pessoa o escolher, quando a Loja recusa por falta da
//! conta (ver `Falha::conta` e `xbox_loja::baixar_direto`).
//!
//! Como no app Xbox: sem os Serviços de Jogos, eles são instalados antes; e o jogo vai para o disco
//! da pasta de jogos escolhida em Downloads.
//!
//! PELO POWERSHELL DO WINDOWS, ESCONDIDO: o `windows` 0.58 que a Vitrine usa não traz o
//! `Windows.ApplicationModel.Store.Preview.InstallControl`, e o PowerShell 5.1 de todo
//! Windows o projeta sozinho. Um processo acompanha o item na fila da Loja e escreve uma
//! linha JSON por segundo; pausar, retomar e cancelar são outro processo curto, que acha o
//! item de novo pelo produto. Nenhum objeto da Loja fica guardado deste lado.

use std::io::BufRead;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Onde o pedido está, do jeito que a barra mostra.
#[derive(Clone, Debug, PartialEq)]
pub struct Passo {
    pub pct: f32,
    pub etapa: &'static str,
    pub bytes_por_segundo: u64,
    pub pausado: bool,
}

/// Os Serviços de Jogos da Microsoft: sem eles o Windows não monta um jogo do Xbox.
const SERVICOS: (&str, &str) = ("9MWPM2CQNLHN", "Microsoft.GamingServices_8wekyb3d8bbwe");

/// O que se quer da Loja.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pedido {
    Instalar,
    /// A versão nova de um jogo que ela já instalou.
    Atualizar,
    /// Só acompanhar o que já está na fila (pedido antes, ou pelo app Xbox).
    Acompanhar,
}

/// O que terminou: a família do pacote (o catálogo às vezes não a diz) e a pasta.
#[derive(Clone, Debug, PartialEq)]
pub struct Pronto { pub familia: String, pub pasta: PathBuf }

/// Por que não deu. Motivo vazio: a pessoa cancelou.
#[derive(Clone, Debug, PartialEq)]
pub struct Falha {
    pub motivo: String,
    /// A Loja recusou o pedido por causa da conta (nenhuma nela, ou uma sem o jogo).
    pub conta: bool,
}

impl From<String> for Falha { fn from(motivo: String) -> Self { Falha { motivo, conta: false } } }
impl From<&str> for Falha { fn from(motivo: &str) -> Self { motivo.to_string().into() } }

/// A recusa é da conta? Os códigos de "não tem o jogo" são certos; os de quando não há conta
/// nenhuma variam com o Windows, então vale tudo o que não tem outro motivo conhecido: disco,
/// rede, produto, sem código, e os do próprio script (0x8013xxxx, do .NET).
fn por_conta(codigo: i32) -> bool {
    let c = codigo as u32;
    !matches!(c, 0 | 0x8007_0070 | 0x8019_0194 | 0x8024_0438 | 0x8024_402C | 0x8007_2EE7) && c >> 16 != 0x8013
}

/// O jogo instalado pela Loja: o alvo de abrir (`shell:appsFolder\...`) e a pasta.
pub fn instalado(familia: &str) -> Option<(String, PathBuf)> {
    crate::installed_package::instalado(familia)
}

/// O começo comum: carrega a API da Loja e acha o item do produto `$p` na fila.
const PREAMBULO: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager, Windows.ApplicationModel.Store.Preview, ContentType = WindowsRuntime]
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, $t) { $task = $asTask.MakeGenericMethod($t).Invoke($null, @($op)); if (-not $task.Wait(120000)) { throw 'a Loja do Windows não respondeu em dois minutos' }; $task.Result }
$m = New-Object Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager
function Item { $m.AppInstallItems | Where-Object { $_.ProductId -eq $p } | Select-Object -First 1 }
"#;

/// O volume de pacotes do disco `$disco` ("D:"), criado se o Windows ainda não guarda jogos lá: é o
/// que as Configurações do Windows e o app Xbox fazem quando se escolhe outro disco.
const VOLUME: &str = r#"
function Volume {
    $null = [Windows.Management.Deployment.PackageManager, Windows.Management.Deployment, ContentType = WindowsRuntime]
    $pm = New-Object Windows.Management.Deployment.PackageManager
    $v = $pm.FindPackageVolumes() | Where-Object { $_.MountPoint -and $_.MountPoint.TrimEnd('\') -eq $disco } | Select-Object -First 1
    if (-not $v) {
        try { $v = Await ($pm.AddPackageVolumeAsync($disco + '\')) ([Windows.Management.Deployment.PackageVolume]) }
        catch { throw ('o Windows não aceita jogos no disco ' + $disco + '; escolha a pasta de jogos em outro disco, em Downloads') }
    }
    if ($v.IsOffline) { throw ('o disco ' + $disco + ' está desligado para os jogos do Windows') }
    $v
}
function Pedir {
    if (-not $disco) { return Await ($m.StartAppInstallAsync($p, '', $false, $false)) ([Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem]) }
    $null = [Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallOptions, Windows.ApplicationModel.Store.Preview, ContentType = WindowsRuntime]
    $o = New-Object Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallOptions
    $o.TargetVolume = Volume
    $lista = Await ($m.StartProductInstallAsync($p, '', '', '', $o)) ([System.Collections.Generic.IReadOnlyList[Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem]])
    # O jogo e os extras dele vêm juntos: a barra segue o jogo.
    $i = Item; if ($i) { $i } else { $lista | Select-Object -First 1 }
}
"#;

/// Pede (se ainda não está na fila) e escreve o andamento até o fim.
const ACOMPANHAR: &str = r#"
# O motivo da recusa vem na língua do Windows ("não"): em UTF-8 (sem BOM), e não na página do console.
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch {}
function Linha($o) { [Console]::Out.WriteLine(($o | ConvertTo-Json -Compress)); [Console]::Out.Flush() }
try {
    $item = Item
    # Já na fila e parado (uma atualização à espera, um download pausado ou que falhou): pedir é mandar seguir.
    if ($item -and $modo -ne 'acompanhar' -and [string]$item.GetCurrentStatus().InstallState -match '^(Paused|ReadyToDownload|Error)') { try { $item.Restart(); Start-Sleep -Milliseconds 1500 } catch {} }
    if (-not $item -and $modo -eq 'acompanhar') { Linha @{ estado = 'SaiuDaFila' }; exit }
    if (-not $item -and $modo -eq 'atualizar') {
        $item = Await ($m.UpdateAppByPackageFamilyNameAsync($familia)) ([Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem])
        if (-not $item) { Linha @{ estado = 'SemVersaoNova' }; exit }
    }
    if (-not $item) {
        if (-not (Await ($m.GetIsAppAllowedToInstallAsync($p)) ([bool]))) { Linha @{ estado = 'NaoPermitido' }; exit }
        $item = Pedir
    }
    while ($true) {
        $s = $item.GetCurrentStatus()
        Linha @{ estado = [string]$s.InstallState; familia = [string]$item.PackageFamilyName; pct = [double]$s.PercentComplete; feito = [uint64]$s.BytesDownloaded; total = [uint64]$s.DownloadSizeInBytes; erro = $(if ($s.ErrorCode) { [int]$s.ErrorCode.HResult } else { 0 }) }
        if ([string]$s.InstallState -in 'Completed', 'Canceled', 'Error') { exit }
        if (-not (Item)) { Linha @{ estado = 'SaiuDaFila'; familia = [string]$item.PackageFamilyName }; exit }
        Start-Sleep -Milliseconds 1000
    }
} catch {
    # O erro da Loja vem embrulhado (tarefa → agregado → COM): o de dentro é o que diz algo.
    $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
    Linha @{ estado = 'Recusado'; motivo = $e.Message; erro = [int]$e.HResult }
}
"#;

fn powershell(produto: &str, corpo: &str) -> std::process::Command {
    use base64::Engine;
    let script = format!("$p = '{produto}'\n{PREAMBULO}\n{corpo}");
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let raiz = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let mut c = std::process::Command::new(raiz.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"])
        .arg(base64::engine::general_purpose::STANDARD.encode(utf16))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    c
}

/// Só letras e números: o id vai dentro do script.
fn produto_valido(produto: &str) -> bool {
    !produto.is_empty() && produto.len() <= 32 && produto.chars().all(|c| c.is_ascii_alphanumeric())
}

/// `Nome.Do.Pacote_8wekyb3d8bbwe`, que também vai dentro do script. Vazia: ainda não se sabe.
fn familia_valida(familia: &str) -> bool {
    familia.len() <= 160 && familia.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// O disco da pasta de jogos ("D:"), quando não é o do Windows. Uma pasta de rede não serve.
fn disco_de(pasta: &std::path::Path, do_windows: &str) -> Option<String> {
    let texto = pasta.to_string_lossy();
    let mut c = texto.chars();
    let (letra, dois) = (c.next()?, c.next()?);
    let disco = format!("{}:", letra.to_ascii_uppercase());
    (letra.is_ascii_alphabetic() && dois == ':' && !disco.eq_ignore_ascii_case(do_windows.trim_end_matches('\\'))).then_some(disco)
}

/// Os produtos na fila da Loja agora: (produto, é uma atualização, está parado).
pub fn fila() -> Vec<(String, bool, bool)> {
    let corpo = "try { $m.AppInstallItems | ForEach-Object { '{0}|{1}|{2}' -f $_.ProductId, $_.InstallType, $_.GetCurrentStatus().InstallState } } catch {}";
    let Ok(s) = powershell("0", corpo).stdout(std::process::Stdio::piped()).output() else { return Vec::new() };
    ler_fila(&String::from_utf8_lossy(&s.stdout))
}

fn ler_fila(texto: &str) -> Vec<(String, bool, bool)> {
    texto.lines().filter_map(|l| {
        let mut p = l.trim().split('|');
        let (id, tipo, estado) = (p.next()?, p.next()?, p.next()?);
        if !produto_valido(id) || matches!(estado, "Completed" | "Canceled" | "Error") { return None; }
        Some((id.to_string(), tipo == "Update", estado == "ReadyToDownload" || pausado(estado)))
    }).collect()
}

fn etapa(estado: &str) -> &'static str {
    match estado {
        "Pending" | "Starting" | "ReadyToDownload" => "na fila da Loja do Windows",
        "AcquiringLicense" => "pegando a licença",
        "RestoringData" => "restaurando dados",
        "Installing" => "instalando",
        "Completed" => "instalado",
        "Paused" => "pausado",
        "PausedLowBattery" => "pausado: bateria fraca",
        "PausedWiFiRecommended" | "PausedWiFiRequired" => "pausado: esperando Wi-Fi",
        _ => "baixando pela Loja do Windows",
    }
}

fn pausado(estado: &str) -> bool {
    estado.starts_with("Paused")
}

/// Um erro da Loja em palavras. Os códigos são os que a Loja devolve no item.
fn motivo(codigo: i32) -> String {
    match codigo as u32 {
        0x803F_8001 | 0x803F_6107 => "a conta da Loja do Windows não tem este jogo (entre na Loja com a conta que tem o jogo ou o Game Pass)".into(),
        0x8007_0070 => "falta espaço no disco".into(),
        0x8019_0194 => "a Loja do Windows não achou este jogo".into(),
        0x8024_0438 | 0x8024_402C | 0x8007_2EE7 => "a Loja do Windows ficou sem internet".into(),
        0 => "a Loja do Windows parou sem dizer por quê".into(),
        c => format!("a Loja do Windows recusou (erro 0x{c:08X})"),
    }
}

/// Espera o pacote se registrar depois que a Loja termina (leva uns segundos).
fn esperar_registro(familia: &str) -> Option<PathBuf> {
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(60) {
        if let Some(pasta) = crate::installed_package::pasta(familia) { return Some(pasta); }
        std::thread::sleep(Duration::from_secs(2));
    }
    None
}

/// Pede o jogo à Loja e acompanha até o fim. `passo` recebe o andamento; `ativo` diz se
/// a pessoa ainda quer o download (cancelado, volta logo). `jogos`: a pasta escolhida em
/// Downloads, de que só o disco importa: a pasta quem escolhe é o Windows (`XboxGames`).
pub fn baixar(produto: &str, familia: &str, pedido: Pedido, jogos: &std::path::Path, passo: &dyn Fn(Passo), ativo: &dyn Fn() -> bool) -> Result<Pronto, Falha> {
    if pedido == Pedido::Instalar {
        if let Some((_, pasta)) = instalado(familia) { return Ok(Pronto { familia: familia.into(), pasta }); }
        if produto_valido(produto) && crate::installed_package::pasta(SERVICOS.1).is_none() {
            // Como o app Xbox na primeira vez. Se não der, o motivo é este, e não o do jogo.
            let antes = |p: Passo| passo(Passo { etapa: "instalando os Serviços de Jogos da Microsoft", ..p });
            pedir(SERVICOS.0, SERVICOS.1, Pedido::Instalar, None, &antes, ativo)
                .map_err(|e| if e.motivo.is_empty() { e } else { Falha { motivo: format!("faltam os Serviços de Jogos da Microsoft: {}", e.motivo), ..e } })?;
        }
    }
    let sistema = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let disco = disco_de(jogos, &sistema).filter(|_| pedido == Pedido::Instalar);
    pedir(produto, familia, pedido, disco.as_deref(), passo, ativo)
}

fn pedir(produto: &str, familia: &str, pedido: Pedido, disco: Option<&str>, passo: &dyn Fn(Passo), ativo: &dyn Fn() -> bool) -> Result<Pronto, Falha> {
    if !produto_valido(produto) || !familia_valida(familia) {
        return Err("produto inválido".into());
    }
    let modo = match pedido { Pedido::Instalar => "instalar", Pedido::Atualizar => "atualizar", Pedido::Acompanhar => "acompanhar" };
    let corpo = format!("$familia = '{familia}'\n$disco = '{}'\n$modo = '{modo}'\n{VOLUME}\n{ACOMPANHAR}", disco.unwrap_or_default());
    let mut filho = powershell(produto, &corpo).stdout(std::process::Stdio::piped()).spawn()
        .map_err(|e| format!("não consegui falar com a Loja do Windows: {e}"))?;
    let saida = filho.stdout.take().ok_or("a Loja do Windows não respondeu")?;
    let mut anterior: Option<(Instant, u64)> = None;
    let mut taxa = 0u64;
    let mut ultimo: Option<serde_json::Value> = None;
    let mut achada = familia.to_string();
    for linha in std::io::BufReader::new(saida).split(b'\n').map_while(Result::ok).map(|b| String::from_utf8_lossy(&b).into_owned()) {
        if !ativo() {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err("".into());
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(linha.trim()) else { continue };
        let estado = v["estado"].as_str().unwrap_or_default().to_string();
        if let Some(f) = v["familia"].as_str().filter(|f| achada.is_empty() && !f.is_empty() && familia_valida(f)) { achada = f.into(); }
        if !matches!(estado.as_str(), "Completed" | "Canceled" | "Error" | "SaiuDaFila" | "SemVersaoNova" | "Recusado" | "NaoPermitido") {
            let feito = v["feito"].as_u64().unwrap_or(0);
            let agora = Instant::now();
            if let Some((t, b)) = anterior {
                let dt = agora.duration_since(t).as_secs_f64();
                if dt > 0.0 && feito >= b {
                    // Média curta: a Loja entrega em rajadas.
                    let instante = ((feito - b) as f64 / dt) as u64;
                    taxa = if taxa == 0 { instante } else { (taxa * 2 + instante) / 3 };
                }
            }
            anterior = Some((agora, feito));
            if pausado(&estado) { taxa = 0; }
            let pct = v["pct"].as_f64().unwrap_or(0.0) as f32;
            passo(Passo { pct: pct.clamp(0.0, 100.0), etapa: etapa(&estado), bytes_por_segundo: taxa, pausado: pausado(&estado) });
        }
        ultimo = Some(v);
    }
    let _ = filho.wait();
    if !ativo() {
        return Err("".into());
    }
    let fim = ultimo.unwrap_or_default();
    match fim["estado"].as_str().unwrap_or_default() {
        "Completed" | "SaiuDaFila" | "SemVersaoNova" => esperar_registro(&achada).map(|pasta| Pronto { familia: achada, pasta })
            .ok_or_else(|| "a Loja do Windows terminou, mas o jogo não apareceu instalado".into()),
        "Error" => {
            let codigo = fim["erro"].as_i64().unwrap_or(0) as i32;
            Err(Falha { motivo: motivo(codigo), conta: por_conta(codigo) })
        }
        "Canceled" => Err("cancelado na Loja do Windows".into()),
        "NaoPermitido" => Err("a Loja do Windows não deixa instalar este jogo neste PC".into()),
        "Recusado" => {
            let codigo = fim["erro"].as_i64().unwrap_or(0) as i32;
            let texto = fim["motivo"].as_str().unwrap_or_default().trim();
            // Sem conta, a Loja pode ficar esperando um login que ninguém vê.
            let conta = por_conta(codigo) || texto.contains("não respondeu em dois minutos");
            let motivo = match codigo as u32 {
                0x803F_8001 | 0x803F_6107 | 0x8007_0070 | 0x8019_0194 | 0x8024_0438 | 0x8024_402C | 0x8007_2EE7 => motivo(codigo),
                _ if !texto.is_empty() => format!("a Loja do Windows recusou o pedido: {texto} (0x{:08X})", codigo as u32),
                _ => motivo(codigo),
            };
            Err(Falha { motivo, conta })
        }
        _ => Err("a Loja do Windows parou de responder".into()),
    }
}

fn no_item(produto: &str, acao: &str) -> bool {
    produto_valido(produto)
        && powershell(produto, &format!("try {{ $i = Item; if ($i) {{ $i.{acao}(); 'ok' }} }} catch {{}}"))
            .stdout(std::process::Stdio::piped()).output()
            .is_ok_and(|s| String::from_utf8_lossy(&s.stdout).contains("ok"))
}

/// Pausa ou retoma o download do produto na Loja. `false` quando ele não está lá.
pub fn pausar(produto: &str, pausar: bool) -> bool {
    no_item(produto, if pausar { "Pause" } else { "Restart" })
}

/// Cancela o download do produto na Loja. `false` quando ele não está lá.
pub fn cancelar(produto: &str) -> bool {
    no_item(produto, "Cancel")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_erros_da_loja_viram_frase() {
        assert!(motivo(0x803F_8001u32 as i32).contains("não tem este jogo"));
        assert_eq!(motivo(0x8007_0070u32 as i32), "falta espaço no disco");
        assert_eq!(motivo(0x8000_4005u32 as i32), "a Loja do Windows recusou (erro 0x80004005)");
        // Só a recusa da conta oferece o outro caminho.
        let c = |c: u32| por_conta(c as i32);
        assert!(c(0x803F_8001) && c(0x803F_6107) && c(0x8007_0520));
        assert!(!c(0) && !c(0x8007_0070) && !c(0x8019_0194) && !c(0x8007_2EE7) && !c(0x8013_1501));
    }

    #[test]
    fn estados_da_loja_na_barra() {
        assert!(pausado("Paused") && pausado("PausedWiFiRequired") && !pausado("Downloading"));
        assert_eq!(etapa("Downloading"), "baixando pela Loja do Windows");
        assert_eq!(etapa("AcquiringLicense"), "pegando a licença");
    }

    #[test]
    fn o_produto_vai_limpo_para_o_script() {
        assert!(produto_valido("9N4PT8HGCDHQ"));
        assert!(!produto_valido("9N4'; rm"));
        assert!(!produto_valido(""));
        assert!(familia_valida("Microsoft.Fairlightbasegame_8wekyb3d8bbwe") && familia_valida("") && !familia_valida("a'; rm"));
    }

    #[test]
    fn o_jogo_vai_para_o_disco_da_pasta_de_jogos() {
        let d = |p: &str| disco_de(std::path::Path::new(p), "C:");
        assert_eq!(d("d:\\Jogos").as_deref(), Some("D:"));
        assert_eq!((d("C:\\Vitrine"), d("c:\\"), d("\\\\nas\\jogos"), d("")), (None, None, None, None));
    }

    #[test]
    fn a_fila_da_loja_vira_linhas() {
        let v = ler_fila("9N4PT8HGCDHQ|Install|Downloading\r\n9MV0B5HZVK9Z|Update|ReadyToDownload\n9P5Z076K079H|Install|Completed\nlixo\n9A|Update|Paused");
        assert_eq!(v, [("9N4PT8HGCDHQ".to_string(), false, false), ("9MV0B5HZVK9Z".into(), true, true), ("9A".into(), true, true)]);
    }

    /// O Gears of War: E-Day que a Loja instalou neste PC é achado pela família do pacote,
    /// e pedir de novo volta na hora com a pasta, sem falar com a Loja.
    #[test]
    #[ignore = "precisa do E-Day instalado pela Loja do Windows"]
    fn o_e_day_da_loja_esta_instalado() {
        let (alvo, pasta) = instalado("Microsoft.Fairlightbasegame_8wekyb3d8bbwe").expect("não achei o E-Day");
        println!("{alvo} | {}", pasta.display());
        assert!(alvo.starts_with("shell:appsFolder\\Microsoft.Fairlightbasegame_8wekyb3d8bbwe!"));
        assert!(crate::xbox_loja::title_id(&pasta.join("MicrosoftGame.Config")).is_some());
        let familia = "Microsoft.Fairlightbasegame_8wekyb3d8bbwe";
        assert_eq!(baixar("9N4PT8HGCDHQ", familia, Pedido::Instalar, std::path::Path::new("C:\\Jogos"), &|_| {}, &|| true), Ok(Pronto { familia: familia.into(), pasta: pasta.clone() }));
        // CIFRADO: o executável do jogo instalado assim não se deixa ler, nem por um administrador.
        assert!(std::fs::read(pasta.join("start_protected_game.exe")).is_err());
    }

    /// Lê, só de leitura, o que a fila da Loja tem agora (sem pedir nada).
    #[test]
    #[ignore = "fala com a Loja do Windows deste PC"]
    fn a_fila_da_loja_responde() {
        let saida = powershell("9N4PT8HGCDHQ", "'itens: ' + @($m.AppInstallItems).Count")
            .stdout(std::process::Stdio::piped()).output().unwrap();
        let texto = String::from_utf8_lossy(&saida.stdout);
        println!("{texto} {:?}", fila());
        assert!(texto.contains("itens: "), "{texto}");
    }

    /// Um produto que não existe: a Loja recusa e o motivo chega em palavras (nada instala).
    #[test]
    #[ignore = "fala com a Loja do Windows deste PC"]
    fn produto_que_nao_existe_e_recusado() {
        let passos = std::cell::RefCell::new(Vec::new());
        // Sem disco, e com o disco do Windows dito às claras (o pedido com `AppInstallOptions`).
        for disco in [None, Some("C:")] {
            let fim = pedir("9ZZZZZZZZZZZ", "Vitrine.NaoExiste_0000000000000", Pedido::Instalar, disco, &|p| passos.borrow_mut().push(p), &|| true);
            println!("{disco:?}: {fim:?} | passos: {:?}", passos.borrow());
            let erro = fim.expect_err("produto inexistente não pode instalar");
            assert!(!erro.motivo.is_empty() && !erro.conta && erro.motivo != "a Loja do Windows parou de responder", "{erro:?}");
        }
    }
}
