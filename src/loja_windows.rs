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

/// Pede (se ainda não está na fila) e escreve o andamento até o fim.
const ACOMPANHAR: &str = r#"
# O motivo da recusa vem na língua do Windows ("não"): em UTF-8 (sem BOM), e não na página do console.
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch {}
function Linha($o) { [Console]::Out.WriteLine(($o | ConvertTo-Json -Compress)); [Console]::Out.Flush() }
try {
    $item = Item
    if (-not $item) {
        if (-not (Await ($m.GetIsAppAllowedToInstallAsync($p)) ([bool]))) { Linha @{ estado = 'NaoPermitido' }; exit }
        $item = Await ($m.StartAppInstallAsync($p, '', $false, $false)) ([Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem])
    }
    while ($true) {
        $s = $item.GetCurrentStatus()
        Linha @{ estado = [string]$s.InstallState; pct = [double]$s.PercentComplete; feito = [uint64]$s.BytesDownloaded; total = [uint64]$s.DownloadSizeInBytes; erro = $(if ($s.ErrorCode) { [int]$s.ErrorCode.HResult } else { 0 }) }
        if ([string]$s.InstallState -in 'Completed', 'Canceled', 'Error') { exit }
        if (-not (Item)) { Linha @{ estado = 'SaiuDaFila' }; exit }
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
        if let Some((_, pasta)) = instalado(familia) { return Some(pasta); }
        std::thread::sleep(Duration::from_secs(2));
    }
    None
}

/// Pede o jogo à Loja e acompanha até o fim. `passo` recebe o andamento; `ativo` diz se
/// a pessoa ainda quer o download (cancelado, volta logo). Devolve a pasta instalada.
pub fn baixar(produto: &str, familia: &str, passo: &dyn Fn(Passo), ativo: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    if let Some((_, pasta)) = instalado(familia) {
        return Ok(pasta);
    }
    if !produto_valido(produto) {
        return Err("produto inválido".into());
    }
    let mut filho = powershell(produto, ACOMPANHAR).stdout(std::process::Stdio::piped()).spawn()
        .map_err(|e| format!("não consegui falar com a Loja do Windows: {e}"))?;
    let saida = filho.stdout.take().ok_or("a Loja do Windows não respondeu")?;
    let mut anterior: Option<(Instant, u64)> = None;
    let mut taxa = 0u64;
    let mut ultimo: Option<serde_json::Value> = None;
    for linha in std::io::BufReader::new(saida).split(b'\n').map_while(Result::ok).map(|b| String::from_utf8_lossy(&b).into_owned()) {
        if !ativo() {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err(String::new());
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(linha.trim()) else { continue };
        let estado = v["estado"].as_str().unwrap_or_default().to_string();
        if !matches!(estado.as_str(), "Completed" | "Canceled" | "Error" | "SaiuDaFila" | "Recusado" | "NaoPermitido") {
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
        return Err(String::new());
    }
    let fim = ultimo.unwrap_or_default();
    match fim["estado"].as_str().unwrap_or_default() {
        "Completed" | "SaiuDaFila" => esperar_registro(familia)
            .ok_or_else(|| "a Loja do Windows terminou, mas o jogo não apareceu instalado".to_string()),
        "Error" => Err(motivo(fim["erro"].as_i64().unwrap_or(0) as i32)),
        "Canceled" => Err("cancelado na Loja do Windows".into()),
        "NaoPermitido" => Err("a Loja do Windows não deixa instalar este jogo neste PC".into()),
        "Recusado" => {
            let codigo = fim["erro"].as_i64().unwrap_or(0) as i32;
            let texto = fim["motivo"].as_str().unwrap_or_default().trim();
            Err(match codigo as u32 {
                0x803F_8001 | 0x803F_6107 | 0x8007_0070 | 0x8019_0194 | 0x8024_0438 | 0x8024_402C | 0x8007_2EE7 => motivo(codigo),
                _ if !texto.is_empty() => format!("a Loja do Windows recusou o pedido: {texto} (0x{:08X})", codigo as u32),
                _ => motivo(codigo),
            })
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
        assert_eq!(baixar("9N4PT8HGCDHQ", "Microsoft.Fairlightbasegame_8wekyb3d8bbwe", &|_| {}, &|| true), Ok(pasta));
    }

    /// Lê, só de leitura, o que a fila da Loja tem agora (sem pedir nada).
    #[test]
    #[ignore = "fala com a Loja do Windows deste PC"]
    fn a_fila_da_loja_responde() {
        let saida = powershell("9N4PT8HGCDHQ", "'itens: ' + @($m.AppInstallItems).Count")
            .stdout(std::process::Stdio::piped()).output().unwrap();
        let texto = String::from_utf8_lossy(&saida.stdout);
        println!("{texto}");
        assert!(texto.contains("itens: "), "{texto}");
    }

    /// Um produto que não existe: a Loja recusa e o motivo chega em palavras (nada instala).
    #[test]
    #[ignore = "fala com a Loja do Windows deste PC"]
    fn produto_que_nao_existe_e_recusado() {
        let passos = std::cell::RefCell::new(Vec::new());
        let fim = baixar("9ZZZZZZZZZZZ", "Vitrine.NaoExiste_0000000000000", &|p| passos.borrow_mut().push(p), &|| true);
        println!("{fim:?} | passos: {:?}", passos.borrow());
        let erro = fim.expect_err("produto inexistente não pode instalar");
        assert!(!erro.is_empty() && erro != "a Loja do Windows parou de responder", "{erro}");
    }
}
