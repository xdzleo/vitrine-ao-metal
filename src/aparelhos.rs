//! CADA APARELHO NA SUA TELA: teclados, mouses e controles, cada um mandado para um
//! monitor (Configurações › Controle e aparelhos). Duas pessoas no mesmo PC: uma na tela
//! do console com o controle, outra na área de trabalho com o teclado e o mouse.
//!
//! O QUE CADA ESCOLHA FAZ:
//! - Controle na tela do console: comanda a Vitrine e o jogo da TV. Em outra tela: a
//!   Vitrine não obedece a ele (fica livre para quem está lá).
//! - Teclado e mouse em outra tela: o Windows de sempre. Na tela do console: vão só para
//!   a Vitrine e o jogo da TV — isso precisa do driver de entrada (ver `interception`).
//!
//! A IDENTIDADE: controles pelo `deviceId` do GameInput (fixo por aparelho); teclados e
//! mouses pelo caminho do Raw Input (`\\?\HID#VID_046D&PID_C52B&MI_00#...`).

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Controle,
    Teclado,
    Mouse,
}

impl Tipo {
    pub fn nome(self) -> &'static str {
        match self {
            Tipo::Controle => "Controle",
            Tipo::Teclado => "Teclado",
            Tipo::Mouse => "Mouse",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Aparelho {
    pub id: String,
    pub nome: String,
    pub tipo: Tipo,
}

/// Para qual monitor cada aparelho vai (guardado nas preferências).
/// Sem escolha: o controle vai para a tela do console; teclado e mouse, para o Windows
/// (a primeira tela que não é a do console).
pub use crate::settings::Escolhas;

impl Escolhas {
    /// O monitor de um aparelho, entre os ligados.
    pub fn tela_de<'a>(&self, a: &Aparelho, monitores: &'a [crate::monitors::Monitor], console: &str) -> Option<&'a crate::monitors::Monitor> {
        let console_i = crate::monitors::index_of(monitores, console)?;
        if let Some(m) = self.0.get(&a.id).and_then(|id| monitores.iter().find(|m| m.id.eq_ignore_ascii_case(id))) {
            return Some(m);
        }
        Some(match a.tipo {
            Tipo::Controle => &monitores[console_i],
            _ => monitores.iter().enumerate().find(|(i, _)| *i != console_i).map(|(_, m)| m).unwrap_or(&monitores[console_i]),
        })
    }

    /// O aparelho está na tela do console?
    pub fn no_console(&self, a: &Aparelho, monitores: &[crate::monitors::Monitor], console: &str) -> bool {
        let Some(console_i) = crate::monitors::index_of(monitores, console) else { return a.tipo == Tipo::Controle };
        self.tela_de(a, monitores, console).is_some_and(|m| m.id.eq_ignore_ascii_case(&monitores[console_i].id))
    }

    /// Manda o aparelho para o próximo monitor da lista (e volta ao primeiro no fim).
    pub fn trocar(&mut self, a: &Aparelho, monitores: &[crate::monitors::Monitor], console: &str) {
        if monitores.is_empty() {
            return;
        }
        let atual = self.tela_de(a, monitores, console).and_then(|m| monitores.iter().position(|x| x.id == m.id)).unwrap_or(0);
        let proximo = &monitores[(atual + 1) % monitores.len()];
        self.0.insert(a.id.clone(), proximo.id.clone());
    }

    /// Os controles que não comandam a Vitrine (estão em outra tela).
    pub fn controles_fora(&self, aparelhos: &[Aparelho], monitores: &[crate::monitors::Monitor], console: &str) -> Vec<String> {
        if monitores.len() < 2 {
            return Vec::new();
        }
        aparelhos.iter().filter(|a| a.tipo == Tipo::Controle && !self.no_console(a, monitores, console)).map(|a| a.id.clone()).collect()
    }
}

/// Só pelas escolhas guardadas, sem perguntar ao Windows o que está ligado: os controles que a
/// pessoa mandou para outra tela. Controle sem escolha está sempre no console, então ninguém
/// fica de fora. É o que vale na abertura, até a lista de verdade chegar (`Lista`).
impl Escolhas {
    pub fn controles_fora_guardados(&self, monitores: &[crate::monitors::Monitor], console: &str) -> Vec<String> {
        let guardados: Vec<Aparelho> = self.0.keys().filter(|id| id.starts_with("gi:"))
            .map(|id| Aparelho { id: id.clone(), nome: String::new(), tipo: Tipo::Controle }).collect();
        self.controles_fora(&guardados, monitores, console)
    }
}

/// A LISTA, LIDA FORA DA TELA. Perguntar ao GameInput quais controles existem leva quase um
/// segundo, sempre (medido: 950 ms, na primeira e nas outras vezes): na abertura isso segurava
/// o primeiro quadro, e abrir as Configurações congelava a tela.
pub struct Lista {
    tx: crate::wake::Sender<Vec<Aparelho>>,
    rx: std::sync::mpsc::Receiver<Vec<Aparelho>>,
    lendo: bool,
    /// Pediram durante uma leitura: o que ela trouxer pode já ter mudado.
    de_novo: bool,
}

impl Lista {
    pub fn nova() -> Self {
        let (tx, rx) = crate::wake::channel();
        Self { tx, rx, lendo: false, de_novo: false }
    }

    pub fn pedir(&mut self) {
        if self.lendo {
            self.de_novo = true;
            return;
        }
        let tx = self.tx.clone();
        self.lendo = std::thread::Builder::new().name("matrix-aparelhos".into()).spawn(move || { let _ = tx.send(listar()); }).is_ok();
    }

    /// A lista nova, quando chega.
    pub fn chegou(&mut self) -> Option<Vec<Aparelho>> {
        let nova = self.rx.try_recv().ok()?;
        self.lendo = false;
        if std::mem::take(&mut self.de_novo) { self.pedir(); }
        Some(nova)
    }
}

/// Todos os aparelhos ligados agora: controles, teclados e mouses. Demora: ver `Lista`.
pub fn listar() -> Vec<Aparelho> {
    let mut out: Vec<Aparelho> = crate::input::controles()
        .into_iter()
        .map(|c| Aparelho { id: format!("gi:{}", c.id), nome: if c.nome.is_empty() { "Controle".into() } else { c.nome }, tipo: Tipo::Controle })
        .collect();
    out.extend(listar_entradas());
    // Mesmo nome duas vezes (dois controles iguais): numera.
    let mut vistos: HashMap<(String, &'static str), u32> = HashMap::new();
    for a in out.iter_mut() {
        let n = vistos.entry((a.nome.clone(), a.tipo.nome())).or_insert(0);
        *n += 1;
        if *n > 1 {
            a.nome = format!("{} ({})", a.nome, n);
        }
    }
    out
}

/// Só os teclados e os mouses, sem numerar os repetidos.
pub fn listar_entradas() -> Vec<Aparelho> {
    unsafe { teclados_e_mouses() }
}

/// O caminho do Raw Input vira o id: minúsculo e sem o prefixo `\\?\`. Fora os
/// aparelhos virtuais (área de trabalho remota, teclado da tela).
pub fn id_do_caminho(caminho: &str) -> Option<String> {
    let c = caminho.trim_start_matches(r"\\?\").to_ascii_lowercase();
    if c.is_empty() || c.starts_with("root#") || c.contains("rdp_") || c.contains("termdd") {
        return None;
    }
    Some(c)
}

/// "VID_046D&PID_C52B" do caminho, para nomear quando o aparelho não diz o nome.
fn vid_pid(caminho: &str) -> Option<String> {
    let c = caminho.to_ascii_uppercase();
    // `get`: um caractere fora do ASCII logo depois do "VID_" não pode virar corte no meio dele.
    let quatro = |i: usize| c.get(i + 4..(i + 8).min(c.len()));
    let v = c.find("VID_").and_then(quatro)?;
    let p = c.find("PID_").and_then(quatro).unwrap_or("????");
    Some(format!("{v}:{p}"))
}

unsafe fn teclados_e_mouses() -> Vec<Aparelho> {
    use windows::Win32::UI::Input::*;
    let mut n = 0u32;
    let tamanho = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
    if GetRawInputDeviceList(None, &mut n, tamanho) == u32::MAX || n == 0 {
        return Vec::new();
    }
    let mut lista = vec![RAWINPUTDEVICELIST::default(); n as usize];
    let lidos = GetRawInputDeviceList(Some(lista.as_mut_ptr()), &mut n, tamanho);
    if lidos == u32::MAX {
        return Vec::new();
    }
    lista.truncate(lidos as usize);
    let mut out = Vec::new();
    for d in lista {
        let tipo = match d.dwType {
            RIM_TYPEKEYBOARD => Tipo::Teclado,
            RIM_TYPEMOUSE => Tipo::Mouse,
            _ => continue,
        };
        let mut chars = 0u32;
        GetRawInputDeviceInfoW(d.hDevice, RIDI_DEVICENAME, None, &mut chars);
        if chars == 0 {
            continue;
        }
        let mut nome = vec![0u16; chars as usize + 1];
        let r = GetRawInputDeviceInfoW(d.hDevice, RIDI_DEVICENAME, Some(nome.as_mut_ptr() as *mut _), &mut chars);
        if r == u32::MAX {
            continue;
        }
        let fim = nome.iter().position(|c| *c == 0).unwrap_or(nome.len());
        let caminho = String::from_utf16_lossy(&nome[..fim]);
        let Some(id) = id_do_caminho(&caminho) else { continue };
        let produto = nome_hid(&caminho).or_else(|| vid_pid(&caminho).map(|v| format!("{} {v}", tipo.nome()))).unwrap_or_else(|| tipo.nome().to_owned());
        out.push(Aparelho { id: format!("ri:{id}"), nome: produto, tipo });
    }
    out.sort_by(|a, b| (a.tipo as u8, &a.nome).cmp(&(b.tipo as u8, &b.nome)));
    out
}

/// O nome que o próprio aparelho dá (USB/Bluetooth).
unsafe fn nome_hid(caminho: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetProductString;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::*;
    let h = CreateFileW(&HSTRING::from(caminho), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
    let mut buf = [0u16; 128];
    let ok = HidD_GetProductString(h, buf.as_mut_ptr() as *mut _, (buf.len() * 2) as u32);
    let _ = CloseHandle(h);
    if !bool::from(ok) {
        return None;
    }
    let fim = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..fim]).trim().to_owned();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitors::Monitor;

    fn tela(id: &str, primaria: bool) -> Monitor {
        Monitor { id: id.into(), name: id.into(), primary: primaria, ..Default::default() }
    }

    #[test]
    fn so_o_controle_mandado_para_outra_tela_fica_de_fora_na_abertura() {
        let telas = [tela("tv", false), tela("pc", true)];
        let mut e = Escolhas::default();
        assert!(e.controles_fora_guardados(&telas, "tv").is_empty());
        e.0.insert("gi:1".into(), "pc".into());
        e.0.insert("gi:2".into(), "tv".into());
        e.0.insert("ri:teclado".into(), "pc".into());
        assert_eq!(e.controles_fora_guardados(&telas, "tv"), ["gi:1"]);
        // Com uma tela só, todos comandam.
        assert!(e.controles_fora_guardados(&telas[..1], "tv").is_empty());
    }

    #[test]
    fn padrao_controle_no_console_teclado_no_windows() {
        let telas = [tela("tv", false), tela("pc", true)];
        let e = Escolhas::default();
        let controle = Aparelho { id: "gi:1".into(), nome: "X".into(), tipo: Tipo::Controle };
        let teclado = Aparelho { id: "ri:k".into(), nome: "K".into(), tipo: Tipo::Teclado };
        assert!(e.no_console(&controle, &telas, "tv"));
        assert!(!e.no_console(&teclado, &telas, "tv"));
        assert_eq!(e.tela_de(&teclado, &telas, "tv").unwrap().id, "pc");
    }

    #[test]
    fn trocar_passa_por_cada_tela_e_volta() {
        let telas = [tela("tv", false), tela("pc", true)];
        let mut e = Escolhas::default();
        let controle = Aparelho { id: "gi:1".into(), nome: "X".into(), tipo: Tipo::Controle };
        e.trocar(&controle, &telas, "tv");
        assert!(!e.no_console(&controle, &telas, "tv"));
        assert_eq!(e.controles_fora(&[controle.clone()], &telas, "tv"), vec!["gi:1".to_string()]);
        e.trocar(&controle, &telas, "tv");
        assert!(e.no_console(&controle, &telas, "tv"));
        // Gravar e ler de volta.
        let mut lido = Escolhas::default();
        for l in e.linhas().lines() {
            lido.ler_linha(l.trim_start_matches("aparelho="));
        }
        assert_eq!(lido, e);
    }

    #[test]
    fn com_uma_tela_nenhum_controle_fica_fora() {
        let telas = [tela("tv", true)];
        let mut e = Escolhas::default();
        e.0.insert("gi:1".into(), "outra".into());
        let controle = Aparelho { id: "gi:1".into(), nome: "X".into(), tipo: Tipo::Controle };
        assert!(e.controles_fora(&[controle], &telas, "tv").is_empty());
    }

    #[test]
    fn caminhos_virtuais_ficam_fora() {
        assert_eq!(id_do_caminho(r"\\?\HID#VID_046D&PID_C52B&MI_00#7&1&0&0000#{884b96c3}").as_deref(), Some("hid#vid_046d&pid_c52b&mi_00#7&1&0&0000#{884b96c3}"));
        assert!(id_do_caminho(r"\\?\Root#RDP_KBD#0000#{884b96c3}").is_none());
        assert_eq!(vid_pid(r"\\?\HID#VID_046D&PID_C52B&MI_00#x").as_deref(), Some("046D:C52B"));
    }
}

#[cfg(test)]
mod real {
    /// `cargo test lista_de_verdade -- --ignored --nocapture`: os aparelhos deste PC.
    #[test]
    #[ignore]
    fn lista_de_verdade() {
        for a in super::listar() {
            println!("{:<9} {:<40} {}", a.tipo.nome(), a.nome, a.id);
        }
    }
}
