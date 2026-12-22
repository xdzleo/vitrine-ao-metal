//! Monitores presentes no cabo, inclusive os desativados por Win+P / "Somente 1",
//! e os que o Windows já viu e não enxerga agora (desligados no botão, em repouso
//! profundo, cabo solto): esses entram na lista só para a pessoa saber deles.
use crate::monitors::Monitor;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW,
                SetupDiGetDevicePropertyW, SetupDiOpenDevRegKey, DICS_FLAG_GLOBAL, DIREG_DEV, GUID_DEVCLASS_MONITOR,
                SETUP_DI_GET_CLASS_DEVS_FLAGS, SP_DEVINFO_DATA,
            },
            Display::*,
            Properties::{
                DEVPKEY_Device_FriendlyName, DEVPKEY_Device_IsPresent, DEVPKEY_Device_LastArrivalDate,
                DEVPKEY_Device_LastRemovalDate, DEVPROPKEY, DEVPROPTYPE,
            },
        },
        Foundation::*,
        Graphics::Gdi::*,
        System::Registry::{RegCloseKey, RegQueryValueExW, KEY_READ},
    },
};

fn text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len())])
}
fn query(which: QUERY_DISPLAY_CONFIG_FLAGS) -> Result<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>), String> {
    unsafe {
        for _ in 0..4 {
            let (mut pc, mut mc) = (0, 0);
            let result = GetDisplayConfigBufferSizes(which, &mut pc, &mut mc);
            if result != ERROR_SUCCESS { return Err(format!("Não foi possível consultar as saídas de vídeo ({})", result.0)); }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); pc as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mc as usize];
            let result = QueryDisplayConfig(which, &mut pc, paths.as_mut_ptr(), &mut mc, modes.as_mut_ptr(), None);
            if result == ERROR_INSUFFICIENT_BUFFER { continue; }
            if result != ERROR_SUCCESS { return Err(format!("Não foi possível ler as saídas de vídeo ({})", result.0)); }
            paths.truncate(pc as usize); modes.truncate(mc as usize);
            return Ok((paths, modes));
        }
    }
    Err("As telas mudaram durante a consulta; tente novamente".into())
}
fn name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(String, String)> {
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    target.header.size = std::mem::size_of_val(&target) as u32;
    target.header.adapterId = path.targetInfo.adapterId;
    target.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0 { return None; }
    let id = text(&target.monitorDevicePath);
    (!id.is_empty()).then(|| (id, text(&target.monitorFriendlyDeviceName)))
}

/// Lista para Configurações > Tela. As telas ativas vêm primeiro; depois as
/// conectadas que o Windows desativou (área zero: só integram a lista de
/// aparelhos depois de ativadas); por fim as que ele não enxerga agora (`ausente`).
pub fn available(active: &[Monitor]) -> Vec<Monitor> {
    let mut out = active.to_vec();
    if let Ok((paths, _)) = query(QDC_ALL_PATHS) {
        for path in paths.iter().filter(|p| p.targetInfo.targetAvailable.as_bool()) {
            if let Some((id, name)) = name(path) {
                if !out.iter().any(|m| m.e_a(&id)) {
                    out.push(Monitor { name: if name.is_empty() { "Tela conectada".into() } else { name }, id, ..Default::default() });
                }
            }
        }
    }
    let agora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64 / 100 + ENTRE_1601_E_1970);
    let ausentes = escolher_ausentes(vistos_pelo_windows(), &out, agora);
    out.extend(ausentes);
    out
}
fn source_key(path: &DISPLAYCONFIG_PATH_INFO) -> (i32, u32, u32) {
    (path.sourceInfo.adapterId.HighPart, path.sourceInfo.adapterId.LowPart, path.sourceInfo.id)
}
fn free_source<'a>(paths: &'a [DISPLAYCONFIG_PATH_INFO], id: &str) -> Option<&'a DISPLAYCONFIG_PATH_INFO> {
    let used: Vec<_> = paths.iter().filter(|p| p.flags & DISPLAYCONFIG_PATH_ACTIVE != 0).map(source_key).collect();
    paths.iter().find(|p| p.targetInfo.targetAvailable.as_bool() && !used.contains(&source_key(p))
        && name(p).is_some_and(|(target, _)| target.eq_ignore_ascii_case(id)))
}

/// Ativa apenas a saída escolhida, acrescentando-a à direita da área atual.
/// Preserva todas as telas ativas, suas posições, seus modos e a principal.
/// `validate_only` pergunta ao driver sem alterar nenhuma tela.
pub fn enable(id: &str, validate_only: bool) -> Result<bool, String> {
    if id.is_empty() { return Ok(false); }
    let active = crate::monitors::list();
    if active.iter().any(|m| m.e_a(id)) { return Ok(false); }
    let (paths, mut modes) = query(QDC_ALL_PATHS)?;
    let mut added = *free_source(&paths, id).ok_or("A tela escolhida não está disponível em uma saída de vídeo livre")?;
    let mut preferred = DISPLAYCONFIG_TARGET_PREFERRED_MODE::default();
    preferred.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE;
    preferred.header.size = std::mem::size_of_val(&preferred) as u32;
    preferred.header.adapterId = added.targetInfo.adapterId;
    preferred.header.id = added.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut preferred.header) } != 0 || preferred.width == 0 || preferred.height == 0 {
        return Err("A tela conectada não informou um modo de vídeo disponível".into());
    }
    let (x, y) = lugar_da_nova(&active.iter().map(|m| m.rect).collect::<Vec<_>>());
    let mut source = DISPLAYCONFIG_MODE_INFO::default();
    source.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
    source.id = added.sourceInfo.id;
    source.adapterId = added.sourceInfo.adapterId;
    unsafe {
        source.Anonymous.sourceMode.width = preferred.width;
        source.Anonymous.sourceMode.height = preferred.height;
        source.Anonymous.sourceMode.pixelFormat = DISPLAYCONFIG_PIXELFORMAT_32BPP;
        source.Anonymous.sourceMode.position.x = x;
        source.Anonymous.sourceMode.position.y = y;
        added.sourceInfo.Anonymous.modeInfoIdx = modes.len() as u32;
        added.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
    }
    modes.push(source);
    added.flags = DISPLAYCONFIG_PATH_ACTIVE;
    let mut selected: Vec<_> = paths.into_iter().filter(|p| p.flags & DISPLAYCONFIG_PATH_ACTIVE != 0).collect();
    selected.push(added);
    let flags = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
    let result = unsafe { SetDisplayConfig(Some(&selected), Some(&modes), flags | SDC_VALIDATE) };
    if result != 0 { return Err(format!("O Windows recusou ativar a tela escolhida (código {result})")); }
    if validate_only { return Ok(true); }
    let result = unsafe { SetDisplayConfig(Some(&selected), Some(&modes), flags | SDC_APPLY | SDC_SAVE_TO_DATABASE) };
    if result != 0 { return Err(format!("Não foi possível ativar a tela escolhida (código {result})")); }
    for _ in 0..30 {
        if crate::monitors::list().iter().any(|m| m.e_a(id)) { return Ok(true); }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("A tela não respondeu. Se for uma TV em repouso, ligue no controle dela e tente de novo".into())
}

/// Onde a tela nova entra: encostada à direita da última e na altura DELA. Pela altura da tela
/// mais alta do arranjo, com telas desniveladas, as duas só se tocavam numa quina (ou nem
/// isso), e o mouse não passava de uma para a outra.
fn lugar_da_nova(ativas: &[RECT]) -> (i32, i32) {
    ativas.iter().max_by_key(|r| (r.right, -r.top)).map_or((0, 0), |r| (r.right, r.top))
}

/* A REABERTURA PORQUE AS TELAS MUDARAM NÃO RELIGA A TELA DO CONSOLE. Quem escolhe "Somente a
 * tela do PC" (Win+P) desliga a TV; a Tungsten reabre no monitor, que tem outro tamanho, e ao
 * abrir religava a TV na cara da pessoa. A marca vale por um instante e uma vez só. */
fn marca() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("telas-mudaram.txt")
}
fn agora_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// Anota que a próxima abertura é por causa das telas.
pub fn marcar_reabertura() {
    let _ = std::fs::write(marca(), agora_unix().to_string());
}
/// Esta abertura é por causa das telas? Lida uma vez: apaga sempre.
pub fn reaberta_pelas_telas() -> bool {
    tomar_marca(&marca(), agora_unix())
}
fn tomar_marca(caminho: &std::path::Path, agora: u64) -> bool {
    let Ok(texto) = std::fs::read_to_string(caminho) else { return false };
    let _ = std::fs::remove_file(caminho);
    texto.trim().parse::<u64>().is_ok_and(|t| agora.saturating_sub(t) <= 60)
}

/// Desliga só a tela escolhida, como o "Desconectar esta tela" das Configurações
/// do Windows. As outras ficam onde estão e com os mesmos modos; se a desligada
/// era a principal (o canto 0,0), o canto passa para a tela do console.
///
/// A TELA DO CONSOLE E A ÚLTIMA LIGADA NUNCA DESLIGAM: a pessoa ficaria sem
/// imagem para religar. `validate_only` pergunta ao driver sem alterar nada.
pub fn disable(id: &str, console: &str, validate_only: bool) -> Result<bool, String> {
    if id.is_empty() { return Ok(false); }
    let active = crate::monitors::list();
    let Some(alvo) = active.iter().find(|m| m.e_a(id)) else { return Ok(false) };
    if active.len() < 2 { return Err("É a única tela ligada: sem ela o PC fica sem imagem".into()); }
    if alvo.e_a(console) { return Err("É a tela do console: escolha outra com A antes de desligar esta".into()); }
    let (paths, modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let alvos: Vec<String> = paths.iter().map(|p| name(p).map(|(alvo, _)| alvo).unwrap_or_default()).collect();
    let tirar: Vec<bool> = alvos.iter().map(|a| alvo.e_a(a)).collect();
    let principal = alvos.iter().position(|alvo| !console.is_empty() && alvo.eq_ignore_ascii_case(console));
    let (selected, modes) = sem_as_telas(&paths, &modes, &tirar, principal).ok_or("A tela escolhida não está numa saída de vídeo ligada")?;
    let flags = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
    let result = unsafe { SetDisplayConfig(Some(&selected), Some(&modes), flags | SDC_VALIDATE) };
    if result != 0 { return Err(format!("O Windows recusou desligar a tela escolhida (código {result})")); }
    if validate_only { return Ok(true); }
    let result = unsafe { SetDisplayConfig(Some(&selected), Some(&modes), flags | SDC_APPLY | SDC_SAVE_TO_DATABASE) };
    if result != 0 { return Err(format!("Não foi possível desligar a tela escolhida (código {result})")); }
    for _ in 0..30 {
        if !crate::monitors::list().iter().any(|m| m.e_a(id)) { return Ok(true); }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("O Windows aceitou, mas a tela continua ligada. Tente de novo".into())
}

/// O arranjo sem as saídas marcadas em `tirar`. Os modos que só elas usavam
/// saem e os índices das outras são refeitos. Se nenhuma fonte que fica está no
/// canto 0,0 (a principal saiu), todas andam juntas para a fonte da saída
/// `principal` (ou a mais à esquerda) cair nele: o Windows exige uma principal.
fn sem_as_telas(
    paths: &[DISPLAYCONFIG_PATH_INFO],
    modes: &[DISPLAYCONFIG_MODE_INFO],
    tirar: &[bool],
    principal: Option<usize>,
) -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    if !tirar.iter().any(|t| *t) { return None; }
    let mut ficam = Vec::new();
    let mut novos: Vec<DISPLAYCONFIG_MODE_INFO> = Vec::new();
    let mut de_para: Vec<Option<u32>> = vec![None; modes.len()];
    let mut ancora = None;
    for (k, path) in paths.iter().enumerate() {
        if tirar.get(k).copied().unwrap_or(false) { continue; }
        let mut path = *path;
        let mut refaz = |idx: u32| -> u32 {
            match modes.get(idx as usize) {
                _ if idx == DISPLAYCONFIG_PATH_MODE_IDX_INVALID => idx,
                None => DISPLAYCONFIG_PATH_MODE_IDX_INVALID,
                Some(mode) => *de_para[idx as usize].get_or_insert_with(|| {
                    novos.push(*mode);
                    (novos.len() - 1) as u32
                }),
            }
        };
        unsafe {
            path.sourceInfo.Anonymous.modeInfoIdx = refaz(path.sourceInfo.Anonymous.modeInfoIdx);
            path.targetInfo.Anonymous.modeInfoIdx = refaz(path.targetInfo.Anonymous.modeInfoIdx);
            if principal == Some(k) { ancora = Some(path.sourceInfo.Anonymous.modeInfoIdx as usize); }
        }
        ficam.push(path);
    }
    if ficam.is_empty() { return None; }
    let fontes: Vec<usize> = (0..novos.len()).filter(|&i| novos[i].infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE).collect();
    let canto = |i: usize| unsafe { novos[i].Anonymous.sourceMode.position };
    if !fontes.iter().any(|&i| canto(i).x == 0 && canto(i).y == 0) {
        let ancora = ancora.filter(|i| fontes.contains(i)).or_else(|| fontes.iter().copied().min_by_key(|&i| (canto(i).x, canto(i).y)))?;
        let POINTL { x: dx, y: dy } = canto(ancora);
        for i in fontes {
            unsafe {
                novos[i].Anonymous.sourceMode.position.x -= dx;
                novos[i].Anonymous.sourceMode.position.y -= dy;
            }
        }
    }
    Some((ficam, novos))
}

/* ---------------- telas que o Windows já viu e não enxerga agora ---------------- */

/// Unidades de 100 ns entre 1601 (o FILETIME) e 1970 (o relógio do Rust).
const ENTRE_1601_E_1970: u64 = 116_444_736_000_000_000;
/// Uma tela vista há mais tempo que isso não aparece: a TV do hotel de meses atrás não.
const RECENTE: u64 = 30 * 24 * 3600 * 10_000_000;
/// O GUID das interfaces de monitor, o fim de todo `monitorDevicePath`.
const INTERFACE_DE_MONITOR: &str = "{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";

/// Um monitor que o Windows conhece (presente ou não), como o Gerenciador de
/// Dispositivos mostra com "Mostrar dispositivos ocultos".
#[derive(Clone, Debug, Default, PartialEq)]
struct Visto {
    /// `DISPLAY\SAM75CB\5&31DF0DC&0&UID4353`.
    instancia: String,
    presente: bool,
    /// A última chegada ou saída, em FILETIME. Zero se o Windows não sabe.
    quando: u64,
    nome: String,
}

/// "SAM75CB": fabricante e modelo, do caminho do monitor (`\\?\DISPLAY#SAM75CB#…`)
/// ou da instância (`DISPLAY\SAM75CB\…`). O "Monitor Não PnP Genérico" e as
/// telas sem modelo de verdade não têm.
fn modelo(id: &str) -> Option<String> {
    crate::monitors::modelo_de(id).map(str::to_ascii_uppercase)
}

/// O caminho do monitor a partir da instância: a mesma identidade que o
/// DisplayConfig dá com a tela ligada, então a escolha gravada vale quando ela voltar.
fn caminho(instancia: &str) -> String {
    format!("\\\\?\\{}#{INTERFACE_DE_MONITOR}", instancia.replace('\\', "#"))
}

/// "Odyssey G60SD": o nome que o monitor grava no EDID (o descritor 0xFC).
fn nome_no_edid(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 || edid[..8] != [0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0] { return None; }
    let descritor = edid[54..126].chunks_exact(18).find(|d| d[..3] == [0, 0, 0] && d[3] == 0xFC)?;
    let texto = &descritor[5..];
    let fim = texto.iter().position(|&c| c == b'\n' || c == 0).unwrap_or(texto.len());
    let nome: String = texto[..fim].iter().filter(|c| c.is_ascii_graphic() || **c == b' ').map(|&c| c as char).collect();
    Some(nome.trim().to_string()).filter(|n| !n.is_empty())
}

/// "Generic Monitor (Odyssey G60SD)" → "Odyssey G60SD". Sem parênteses, o nome inteiro.
fn nome_amigavel(amigavel: &str) -> String {
    let amigavel = amigavel.trim();
    let dentro = amigavel.strip_suffix(')').and_then(|s| s.rfind('(').map(|i| s[i + 1..].trim()));
    match dentro {
        Some(nome) if !nome.is_empty() => nome.to_string(),
        _ if amigavel.is_empty() => "Tela".into(),
        _ => amigavel.to_string(),
    }
}

/// As telas que o Windows já viu e não enxerga agora: a mais recente de cada
/// modelo, vista nos últimos 30 dias, e só de modelos que não estão na lista.
fn escolher_ausentes(mut vistos: Vec<Visto>, conhecidas: &[Monitor], agora: u64) -> Vec<Monitor> {
    let na_lista: Vec<String> = conhecidas.iter().filter_map(|m| modelo(&m.id)).collect();
    vistos.sort_by(|a, b| b.quando.cmp(&a.quando));
    let mut modelos: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for v in vistos {
        let Some(m) = modelo(&v.instancia) else { continue };
        if v.presente || v.quando == 0 || agora.saturating_sub(v.quando) > RECENTE || na_lista.contains(&m) || modelos.contains(&m) {
            continue;
        }
        modelos.push(m);
        out.push(Monitor { id: caminho(&v.instancia), name: v.nome, ausente: true, ..Default::default() });
    }
    out
}

/// Todos os monitores que o Windows conhece, presentes ou não.
fn vistos_pelo_windows() -> Vec<Visto> {
    let mut out = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_MONITOR), PCWSTR::null(), None, SETUP_DI_GET_CLASS_DEVS_FLAGS(0)) else {
            return out;
        };
        let propriedade = |data: &SP_DEVINFO_DATA, chave: &DEVPROPKEY, buffer: &mut [u8]| -> Option<usize> {
            let (mut tipo, mut tamanho) = (DEVPROPTYPE::default(), 0u32);
            SetupDiGetDevicePropertyW(set, data, chave, &mut tipo, Some(buffer), Some(&mut tamanho), 0).ok()?;
            Some((tamanho as usize).min(buffer.len()))
        };
        let filetime = |data: &SP_DEVINFO_DATA, chave: &DEVPROPKEY| -> u64 {
            let mut b = [0u8; 8];
            propriedade(data, chave, &mut b).filter(|n| *n == 8).map_or(0, |_| u64::from_le_bytes(b))
        };
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, index, &mut data).is_err() { break; }
            let mut instancia = [0u16; 400];
            if SetupDiGetDeviceInstanceIdW(set, &data, Some(&mut instancia), None).is_err() { continue; }
            let mut presente = [0u8; 1];
            let presente = propriedade(&data, &DEVPKEY_Device_IsPresent, &mut presente).is_some_and(|n| n == 1) && presente[0] != 0;
            let quando = filetime(&data, &DEVPKEY_Device_LastArrivalDate).max(filetime(&data, &DEVPKEY_Device_LastRemovalDate));
            let mut edid = [0u8; 256];
            let mut tamanho = edid.len() as u32;
            let nome_edid = SetupDiOpenDevRegKey(set, &data, DICS_FLAG_GLOBAL.0, 0, DIREG_DEV, KEY_READ.0).ok().and_then(|chave| {
                let lido = RegQueryValueExW(chave, w!("EDID"), None, None, Some(edid.as_mut_ptr()), Some(&mut tamanho));
                let _ = RegCloseKey(chave);
                (lido == ERROR_SUCCESS).then(|| nome_no_edid(&edid[..(tamanho as usize).min(edid.len())])).flatten()
            });
            let nome = nome_edid.unwrap_or_else(|| {
                let mut b = [0u8; 512];
                let n = propriedade(&data, &DEVPKEY_Device_FriendlyName, &mut b).unwrap_or(0);
                let largo: Vec<u16> = b[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                nome_amigavel(&text(&largo))
            });
            out.push(Visto { instancia: text(&instancia), presente, quando, nome });
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventario_preserva_telas_ativas_sem_duplicar_identidade() {
        let active = crate::monitors::list();
        let inicio = std::time::Instant::now();
        let available = available(&active);
        eprintln!("available: {} telas em {:?}", available.len(), inicio.elapsed());
        assert!(available.len() >= active.len());
        assert_eq!(&available[..active.len()], &active);
        let mut ids = std::collections::HashSet::new();
        for m in &available { assert!(ids.insert(m.id.to_ascii_lowercase())); }
        // As ausentes vêm por último e não têm área: nada pode tentar pôr a janela nelas.
        let primeira = available.iter().position(|m| m.ausente).unwrap_or(available.len());
        assert!(available[primeira..].iter().all(|m| m.ausente && m.width() == 0 && m.height() == 0));
        assert_eq!(enable("", true), Ok(false));
        if let Some(m) = active.first() { assert_eq!(enable(&m.id, true), Ok(false)); }
        // Nada muda: vazia, não ligada, ou a única/do console.
        assert_eq!(disable("", "", true), Ok(false));
        assert_eq!(disable("\\\\?\\DISPLAY#XXX0000#nenhuma", "", true), Ok(false));
        if let Some(m) = active.first() {
            assert!(disable(&m.id, &m.id, true).is_err(), "a tela do console nunca desliga");
        }
        if active.len() == 1 {
            assert!(disable(&active[0].id, "", true).unwrap_err().contains("única"));
        }
    }

    #[test]
    fn a_tela_nova_encosta_na_ultima_na_altura_dela() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        assert_eq!(lugar_da_nova(&[r(0, 0, 1920, 1080)]), (1920, 0));
        // Uma tela acima da principal: a nova fica ao lado da principal, não na altura da de cima.
        assert_eq!(lugar_da_nova(&[r(0, -1080, 1920, 0), r(0, 0, 2560, 1440)]), (2560, 0));
        assert_eq!(lugar_da_nova(&[r(0, 0, 1920, 1080), r(1920, 600, 3840, 1680)]), (3840, 600));
        assert_eq!(lugar_da_nova(&[]), (0, 0));
    }

    #[test]
    fn a_marca_da_reabertura_vale_uma_vez_e_por_pouco_tempo() {
        let arq = std::env::temp_dir().join(format!("tungsten-telas-{}.txt", std::process::id()));
        assert!(!tomar_marca(&arq, 1000), "sem marca");
        std::fs::write(&arq, "990").unwrap();
        assert!(tomar_marca(&arq, 1000));
        assert!(!tomar_marca(&arq, 1000), "uma vez só");
        std::fs::write(&arq, "100").unwrap();
        assert!(!tomar_marca(&arq, 1000), "velha não conta");
        assert!(!arq.exists());
    }

    fn fonte(x: i32, y: i32, id: u32) -> DISPLAYCONFIG_MODE_INFO {
        let mut m = DISPLAYCONFIG_MODE_INFO { infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, id, ..Default::default() };
        m.Anonymous.sourceMode.width = 1920;
        m.Anonymous.sourceMode.height = 1080;
        m.Anonymous.sourceMode.position = POINTL { x, y };
        m
    }
    fn alvo(id: u32) -> DISPLAYCONFIG_MODE_INFO {
        DISPLAYCONFIG_MODE_INFO { infoType: DISPLAYCONFIG_MODE_INFO_TYPE_TARGET, id, ..Default::default() }
    }
    fn saida(fonte: u32, alvo: u32, idx_fonte: u32, idx_alvo: u32) -> DISPLAYCONFIG_PATH_INFO {
        let mut p = DISPLAYCONFIG_PATH_INFO { flags: DISPLAYCONFIG_PATH_ACTIVE, ..Default::default() };
        p.sourceInfo.id = fonte;
        p.targetInfo.id = alvo;
        p.sourceInfo.Anonymous.modeInfoIdx = idx_fonte;
        p.targetInfo.Anonymous.modeInfoIdx = idx_alvo;
        p
    }
    fn posicoes(modes: &[DISPLAYCONFIG_MODE_INFO]) -> Vec<(u32, i32, i32)> {
        modes
            .iter()
            .filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
            .map(|m| unsafe { (m.id, m.Anonymous.sourceMode.position.x, m.Anonymous.sourceMode.position.y) })
            .collect()
    }

    #[test]
    fn desligar_uma_tela_refaz_os_indices_e_guarda_a_principal() {
        // TV principal em 0,0 (fonte 0) e monitor à direita (fonte 1), modos intercalados.
        let modes = vec![fonte(0, 0, 0), alvo(10), fonte(1920, 0, 1), alvo(11)];
        let paths = vec![saida(0, 10, 0, 1), saida(1, 11, 2, 3)];
        // Sai o monitor: a TV continua em 0,0 e os modos dele somem.
        let (p, m) = sem_as_telas(&paths, &modes, &[false, true], Some(0)).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(m.len(), 2);
        assert_eq!(posicoes(&m), vec![(0, 0, 0)]);
        unsafe {
            assert_eq!(m[p[0].sourceInfo.Anonymous.modeInfoIdx as usize].id, 0);
            assert_eq!(m[p[0].targetInfo.Anonymous.modeInfoIdx as usize].id, 10);
        }
        // Sai a principal: o monitor (a tela do console) anda para 0,0.
        let (p, m) = sem_as_telas(&paths, &modes, &[true, false], Some(1)).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(posicoes(&m), vec![(1, 0, 0)]);
        unsafe {
            assert_eq!(m[p[0].sourceInfo.Anonymous.modeInfoIdx as usize].id, 1);
            assert_eq!(m[p[0].targetInfo.Anonymous.modeInfoIdx as usize].id, 11);
        }
        // Nada a tirar, ou tirar tudo: não há arranjo para pedir.
        assert!(sem_as_telas(&paths, &modes, &[false, false], Some(0)).is_none());
        assert!(sem_as_telas(&paths, &modes, &[true, true], None).is_none());
    }

    #[test]
    fn sem_a_principal_o_arranjo_anda_inteiro_para_a_tela_do_console() {
        // Três telas: esquerda (-1920), principal (0) e direita (2560), com o alvo sem modo.
        let modes = vec![fonte(-1920, 0, 0), fonte(0, 0, 1), fonte(2560, -200, 2)];
        let invalido = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
        let paths = vec![saida(0, 10, 0, invalido), saida(1, 11, 1, invalido), saida(2, 12, 2, invalido)];
        // A do console é a da direita: ela vai para 0,0 e as outras andam junto.
        let (p, m) = sem_as_telas(&paths, &modes, &[false, true, false], Some(2)).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(posicoes(&m), vec![(0, -4480, 200), (2, 0, 0)]);
        unsafe { assert!(p.iter().all(|p| p.targetInfo.Anonymous.modeInfoIdx == invalido)); }
        // Sem a do console entre as que ficam: a mais à esquerda.
        let (_, m) = sem_as_telas(&paths, &modes, &[false, true, false], None).unwrap();
        assert_eq!(posicoes(&m), vec![(0, 0, 0), (2, 4480, -200)]);
        // Clonadas (duas saídas na mesma fonte): tirar uma não tira a fonte da outra.
        let clone = vec![saida(1, 11, 1, invalido), saida(1, 13, 1, invalido), saida(2, 12, 2, invalido)];
        let (p, m) = sem_as_telas(&clone, &modes, &[true, false, false], Some(1)).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(posicoes(&m), vec![(1, 0, 0), (2, 2560, -200)]);
    }

    #[test]
    fn nome_e_modelo_das_telas_que_nao_estao_ligadas() {
        let mut edid = vec![0u8; 128];
        edid[..8].copy_from_slice(&[0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
        // Primeiro descritor: um modo (relógio de pixel diferente de zero). Terceiro: o nome.
        edid[54] = 0x02;
        edid[90..95].copy_from_slice(&[0, 0, 0, 0xFC, 0]);
        edid[95..108].copy_from_slice(b"Odyssey G60SD");
        assert_eq!(nome_no_edid(&edid).as_deref(), Some("Odyssey G60SD"));
        edid[95..108].copy_from_slice(b"S90F\n        ");
        assert_eq!(nome_no_edid(&edid).as_deref(), Some("S90F"));
        edid[93] = 0xFF; // número de série, não nome
        assert_eq!(nome_no_edid(&edid), None);
        assert_eq!(nome_no_edid(&edid[..100]), None);
        assert_eq!(nome_no_edid(&[0u8; 128]), None);

        assert_eq!(nome_amigavel("Generic Monitor (Odyssey G60SD)"), "Odyssey G60SD");
        assert_eq!(nome_amigavel("Monitor PnP Genérico"), "Monitor PnP Genérico");
        assert_eq!(nome_amigavel(" "), "Tela");

        assert_eq!(modelo("\\\\?\\DISPLAY#SAM78B7#5&31df0dc&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}").as_deref(), Some("SAM78B7"));
        assert_eq!(modelo("DISPLAY\\sam75cb\\5&31DF0DC&0&UID4353").as_deref(), Some("SAM75CB"));
        assert_eq!(modelo("DISPLAY\\Default_Monitor\\1&1"), None);
        assert_eq!(modelo("\\\\.\\DISPLAY1"), None);
        assert_eq!(
            caminho("DISPLAY\\SAM75CB\\5&31DF0DC&0&UID4353"),
            "\\\\?\\DISPLAY#SAM75CB#5&31DF0DC&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
        );
    }

    #[test]
    fn ausente_so_a_mais_recente_de_cada_modelo_fora_da_lista() {
        const DIA: u64 = 24 * 3600 * 10_000_000;
        let agora = 1000 * DIA;
        let visto = |instancia: &str, presente: bool, dias: u64, nome: &str| Visto {
            instancia: instancia.into(),
            presente,
            quando: agora - dias * DIA,
            nome: nome.into(),
        };
        let ligada = Monitor { id: caminho("DISPLAY\\SAM78B7\\5&1&0&UID4352"), name: "S90F".into(), ..Default::default() };
        let vistos = vec![
            visto("DISPLAY\\SAM78B7\\5&1&0&UID4352", true, 0, "S90F"),
            visto("DISPLAY\\SAM78B7\\1&2&0&UID0", false, 3, "S90F"),
            visto("DISPLAY\\SAM75CB\\1&2&0&UID0", false, 5, "Odyssey G60SD"),
            visto("DISPLAY\\SAM75CB\\5&1&0&UID4353", false, 1, "Odyssey G60SD"),
            visto("DISPLAY\\GSM5B09\\4&9&0&UID1", false, 45, "LG TV"),
            visto("DISPLAY\\Default_Monitor\\1&1&0&UID0", false, 1, "Monitor Não PnP Genérico"),
        ];
        let ausentes = escolher_ausentes(vistos, &[ligada], agora);
        assert_eq!(ausentes.len(), 1, "{ausentes:?}");
        assert_eq!(ausentes[0].name, "Odyssey G60SD");
        assert_eq!(ausentes[0].id, caminho("DISPLAY\\SAM75CB\\5&1&0&UID4353"));
        assert!(ausentes[0].ausente && ausentes[0].width() == 0);
        // Sem data, ninguém sabe quando foi: fica de fora.
        let sem_data = Visto { instancia: "DISPLAY\\ACR0001\\1".into(), ..Default::default() };
        assert!(escolher_ausentes(vec![sem_data], &[], agora).is_empty());
    }
}
