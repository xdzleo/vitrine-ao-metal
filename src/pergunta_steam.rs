//! A PERGUNTA DA STEAM ANTES DO JOGO: "como você quer iniciar?", o contrato de uso, o save da nuvem em
//! conflito. A Steam para e espera, numa janela dela, sem pedir a frente. A tela "Abrindo" cobria essa
//! janela, e quem estava no controle esperava para sempre (visto com o Dying Light, que tem o jogo e o
//! "Custom Game").
//!
//! COMO SE SABE. A Steam escreve cada passo da abertura em `logs/console_log.txt`: "waiting for user
//! response to X" quando para, e "continues" ou o passo seguinte quando anda. A janela sozinha não basta:
//! a do "Iniciando…" aparece em toda abertura e não pergunta nada. Dois desses passos (`CreatingProcess`,
//! `ShowInterstitials`) a Steam responde sozinha no mesmo segundo: só conta a espera que dura.
//!
//! O JEITO DE INICIAR O MATRIX JÁ PERGUNTOU antes, na tela dele (ver `inicio_steam`). Isto é para o que
//! sobra: o contrato de uso, o save em conflito, e o jogo cuja ficha não se leu.
//!
//! O QUE SE FAZ: a janela dela vem para a tela do console, com o controle de mouse, como qualquer
//! janela que aparece por cima. Quem responde é a pessoa.
use crate::bridge_model::Target;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// A espera mais curta que é mesmo da pessoa.
const DURA: Duration = Duration::from_millis(1200);
const A_CADA: Duration = Duration::from_millis(500);
/// Um pouco do que já estava escrito: a Steam pode ter andado antes de o vigia nascer.
const ANTES: u64 = 4096;
/// O bastante por leitura; o resto fica para a próxima.
const TANTO: u64 = 256 * 1024;

pub struct Vigia {
    appid: u32,
    nome: String,
    arquivo: PathBuf,
    lido: u64,
    /// O fim de uma linha que ainda não chegou inteira.
    resto: Vec<u8>,
    esperando: Option<Instant>,
    passos: u32,
    conferido: Option<Instant>,
    /// As janelas já trazidas: a que a pessoa minimizou não volta sozinha.
    trazidas: Vec<u64>,
}

/// O que esta linha diz da abertura deste jogo. `Some(true)`: a Steam parou para perguntar.
fn passo(linha: &str, appid: u32) -> Option<bool> {
    let resto = linha.split_once("GameAction [AppID ")?.1;
    let (id, resto) = resto.split_once(',')?;
    if id.trim().parse() != Ok(appid) { return None; }
    Some(resto.contains(" waiting for user response to "))
}

impl Vigia {
    pub fn novo(appid: u32, nome: &str, steam: &Path) -> Self {
        let arquivo = steam.join("logs").join("console_log.txt");
        let lido = std::fs::metadata(&arquivo).map_or(0, |m| m.len()).saturating_sub(ANTES);
        Self { appid, nome: nome.into(), arquivo, lido, resto: Vec::new(), esperando: None, passos: 0, conferido: None, trazidas: Vec::new() }
    }

    pub fn e_de(&self, appid: u32) -> bool { self.appid == appid }

    fn ler(&mut self) {
        let Ok(mut f) = std::fs::File::open(&self.arquivo) else { return };
        let tem = f.metadata().map_or(0, |m| m.len());
        // A Steam recomeçou o arquivo.
        if tem < self.lido { self.lido = 0; self.resto.clear(); }
        if tem == self.lido || f.seek(SeekFrom::Start(self.lido)).is_err() { return; }
        let mut novo = Vec::new();
        let Ok(n) = f.take(TANTO).read_to_end(&mut novo) else { return };
        self.lido += n as u64;
        self.resto.append(&mut novo);
        let Some(fim) = self.resto.iter().rposition(|b| *b == b'\n') else { return };
        let inteiras: Vec<u8> = self.resto.drain(..=fim).collect();
        for l in String::from_utf8_lossy(&inteiras).lines() {
            let p = passo(l, self.appid);
            self.passos += p.is_some() as u32;
            match p {
                Some(true) => { self.esperando.get_or_insert_with(Instant::now); }
                Some(false) => self.esperando = None,
                None => {}
            }
        }
    }

    /// Só o que for escrito a partir de agora.
    pub fn daqui(&mut self) { self.lido = std::fs::metadata(&self.arquivo).map_or(0, |m| m.len()); }

    /// A Steam já deu algum passo deste jogo desde a última olhada.
    pub fn andou(&mut self) -> bool { self.ler(); self.passos > 0 }

    /// A Steam está parada esperando a pessoa.
    pub fn perguntando(&self) -> bool { self.esperando.is_some_and(|t| t.elapsed() >= DURA) }

    /// A janela da pergunta, uma vez só. Chamado a cada volta do laço; olha duas vezes por segundo.
    pub fn janela(&mut self) -> Option<Target> {
        if self.conferido.is_some_and(|t| t.elapsed() < A_CADA) { return None; }
        self.conferido = Some(Instant::now());
        self.ler();
        if !self.perguntando() { return None; }
        let achada = escolher(unsafe { janelas_da_steam() }, &self.nome, |t| (t.hwnd, t.title.clone()))?;
        if self.trazidas.contains(&achada.hwnd) { return None; }
        self.trazidas.push(achada.hwnd);
        Some(achada)
    }
}

/// A pergunta leva o nome do jogo no título; sem ele, a de cima, que é a mais nova.
fn escolher<T>(janelas: Vec<T>, nome: &str, dados: impl Fn(&T) -> (u64, String)) -> Option<T> {
    let dela = janelas.iter().position(|j| dados(j).1.trim().eq_ignore_ascii_case(nome.trim())).unwrap_or(0);
    janelas.into_iter().nth(dela)
}

/// As janelas à vista da Steam, da de cima para a de baixo, menos a principal.
unsafe fn janelas_da_steam() -> Vec<Target> {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<Target>);
        let mut r = RECT::default();
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() { return true.into(); }
        if r.right - r.left < 200 || r.bottom - r.top < 120 || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return true.into(); }
        if crate::monitors::encoberta(h) || !crate::console_guard::is_steam_window(h) || crate::console_guard::is_steam_client(h) { return true.into(); }
        v.extend(crate::bridge_win::target(h));
        true.into()
    }
    let mut v: Vec<Target> = Vec::new();
    let _ = EnumWindows(Some(cada), LPARAM(&mut v as *mut _ as isize));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// As linhas são as do registro de verdade, do dia em que o jogo ficou parado.
    const PAROU: &str = "[2026-12-26 04:43:55] GameAction [AppID 239140, ActionID 14] : LaunchApp changed task to ShowLaunchOption with \"\"\r\n[2026-12-26 04:43:55] GameAction [AppID 239140, ActionID 14] : LaunchApp waiting for user response to ShowLaunchOption \"\"\r\n";
    const ANDOU: &str = "[2026-12-26 04:47:32] GameAction [AppID 239140, ActionID 15] : LaunchApp continues with user response \"0\"\r\n";

    #[test]
    fn a_steam_parada_e_so_a_deste_jogo() {
        let l: Vec<&str> = PAROU.lines().collect();
        assert_eq!((passo(l[0], 239140), passo(l[1], 239140)), (Some(false), Some(true)));
        assert_eq!(passo(l[1], 23914), None);
        assert_eq!(passo(ANDOU, 239140), Some(false));
        assert_eq!(passo("[2026-12-26 04:43:55] ExecuteSteamURL: \"steam://rungameid/239140\"", 239140), None);
    }

    #[test]
    fn o_vigia_segue_o_registro_e_ve_a_resposta() {
        let casa = std::env::temp_dir().join(format!("matrix-pergunta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&casa);
        std::fs::create_dir_all(casa.join("logs")).unwrap();
        let arquivo = casa.join("logs").join("console_log.txt");
        std::fs::write(&arquivo, "x".repeat(9000) + "\r\n").unwrap();
        let por = |t: &str| std::fs::OpenOptions::new().append(true).open(&arquivo).unwrap().write_all(t.as_bytes()).unwrap();
        let mut v = Vigia::novo(239140, "Dying Light", &casa);
        v.ler();
        assert!(v.esperando.is_none());
        // Uma linha que chega em dois pedaços.
        let (a, b) = PAROU.split_at(PAROU.len() - 20);
        por(a);
        v.ler();
        assert!(v.esperando.is_none());
        por(b);
        v.ler();
        assert!(v.esperando.is_some() && !v.perguntando(), "a espera ainda é curta");
        v.esperando = Instant::now().checked_sub(DURA);
        assert!(v.perguntando());
        por(ANDOU);
        v.ler();
        assert!(!v.perguntando());
        // O arquivo recomeçado do zero.
        std::fs::write(&arquivo, PAROU).unwrap();
        v.ler();
        assert!(v.esperando.is_some());
        let _ = std::fs::remove_dir_all(&casa);
    }

    #[test]
    fn a_janela_com_o_nome_do_jogo_ganha_da_que_so_diz_iniciando() {
        let j = |v: &[&str]| v.iter().enumerate().map(|(i, t)| (i as u64, t.to_string())).collect::<Vec<_>>();
        assert_eq!(escolher(j(&["Iniciando…", "Dying Light"]), "Dying Light", Clone::clone).unwrap().0, 1);
        assert_eq!(escolher(j(&["Conflito", "Iniciando…"]), "Dying Light", Clone::clone).unwrap().0, 0);
        assert!(escolher(j(&[]), "Dying Light", Clone::clone).is_none());
    }
}
