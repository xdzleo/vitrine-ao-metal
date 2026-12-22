//! Os sons do console no tema Xbox Series, tocados dos arquivos que a própria Microsoft pôs no
//! Windows da pessoa. NENHUM DELES VEM COM O TUNGSTEN: são lidos na hora, como as letras.
//!
//! DE ONDE VÊM, em ordem:
//! 1. o app Xbox (`Assets\Sounds`): os sons de navegação do Series X|S, que chegaram ao app e
//!    ao Xbox Ally em fevereiro de 2026, e os de mensagem, grupo e conquista;
//! 2. o Windows (`C:\Windows\Media\*_48000Hz.raw`): os sons do XAML, de quando o Xbox One
//!    passou a usá-lo. Daqui saem os de trocar de aba, que o app não traz, e o resto quando
//!    o app Xbox não está instalado;
//! 3. sem nenhum dos dois, os cliques da casa (`sound::Cue`).
//!
//! QUANDO TOCAM: a regra é a do `ElementSoundPlayerService` do XAML, cujo código é público: um
//! som por gesto, e o que diz mais ganha. Foco perde de confirmar, que perde de abrir e
//! fechar. O foco só soa quando muda de lugar; o confirmar soa sempre. E os sons de foco do
//! Windows são cinco, em rodízio.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Once, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Som {
    Foco,
    Confirmar,
    Voltar,
    /// Um painel, um menu ou o teclado abriu por cima.
    Abrir,
    Fechar,
    /// A aba da direita e a da esquerda.
    Proxima,
    Anterior,
    Mensagem,
    EntreiNoGrupo,
    SaiDoGrupo,
    AlguemEntrou,
    AlguemSaiu,
    Conquista,
    ConquistaRara,
}

const TODOS: [Som; 14] = [Som::Foco, Som::Confirmar, Som::Voltar, Som::Abrir, Som::Fechar, Som::Proxima, Som::Anterior, Som::Mensagem,
    Som::EntreiNoGrupo, Som::SaiDoGrupo, Som::AlguemEntrou, Som::AlguemSaiu, Som::Conquista, Som::ConquistaRara];

/// O volume dos sons de navegação. Os do app estão gravados no máximo (quem baixa é o volume
/// dele); este os deixa na altura dos cliques da casa. Entre si, ficam como foram gravados.
const NAVEGACAO: f32 = 0.30;
/// Os do Windows vêm baixinhos (o pico é 0,07): isto os põe na altura dos do app.
const DO_WINDOWS: f32 = 12.0;
const AVISO: f32 = 0.5;

impl Som {
    /// O arquivo na pasta do app Xbox.
    fn no_app(self) -> Option<&'static str> {
        Some(match self {
            Som::Foco => r"Assets\Sounds\Focus.wav",
            Som::Confirmar => r"Assets\Sounds\Invoke.wav",
            Som::Voltar => r"Assets\Sounds\Back.wav",
            Som::Abrir => r"Assets\Sounds\OverlayIn.wav",
            Som::Fechar => r"Assets\Sounds\OverlayOut.wav",
            Som::Proxima | Som::Anterior => return None,
            Som::Mensagem => r"Assets\Sounds\Message.wav",
            Som::EntreiNoGrupo => r"Assets\Sounds\Group_Voice_Entry_Me_SetA_v1.mp3",
            Som::SaiDoGrupo => r"Assets\Sounds\Group_Voice_Exit_Me_SetA_v1.mp3",
            Som::AlguemEntrou => r"Assets\Sounds\Group_Voice_Entry_Others_SetA_v1.mp3",
            Som::AlguemSaiu => r"Assets\Sounds\Group_Voice_Exit_Others_SetA_v1.mp3",
            Som::Conquista => r"SocialPublicAssets\Notifications\AchievementUnlocked.mp3",
            Som::ConquistaRara => r"SocialPublicAssets\Notifications\RareAchievementUnlocked.mp3",
        })
    }
    /// Os arquivos em `C:\Windows\Media`, sem o `_48000Hz.raw`.
    fn no_windows(self) -> &'static [&'static str] {
        match self {
            Som::Foco => &["Focus0", "Focus1", "Focus2", "Focus3", "Focus4"],
            Som::Confirmar => &["Invoke"],
            Som::Voltar => &["GoBack"],
            Som::Abrir => &["Show"],
            Som::Fechar => &["Hide"],
            Som::Proxima => &["MoveNext"],
            Som::Anterior => &["MovePrevious"],
            _ => &[],
        }
    }
    fn volume(self) -> f32 {
        match self {
            Som::Conquista | Som::ConquistaRara => 1.0,
            Som::Mensagem | Som::EntreiNoGrupo | Som::SaiDoGrupo | Som::AlguemEntrou | Som::AlguemSaiu => AVISO,
            _ => NAVEGACAO,
        }
    }
}

/* ------------------------------------------------------------------ */
/* Os arquivos                                                         */
/* ------------------------------------------------------------------ */

/// As amostras de um som (dois canais, 48 kHz) e o volume delas. Mais de uma: um rodízio.
#[derive(Default)]
struct Gravado { vezes: Vec<Vec<i16>>, volume: f32 }

static ACERVO: OnceLock<Vec<Gravado>> = OnceLock::new();
static RODIZIO: AtomicUsize = AtomicUsize::new(0);

/// Lê os arquivos, uma vez, fora da linha do desenho.
pub fn carregar() {
    static UMA: Once = Once::new();
    UMA.call_once(|| {
        let _ = std::thread::Builder::new().name("sons-xbox".into()).spawn(|| {
            let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("Media");
            let app = crate::installed_package::pasta("Microsoft.GamingApp_8wekyb3d8bbwe");
            let _ = ACERVO.set(ler(app.as_deref(), &windows));
        });
    });
}

fn ler(app: Option<&Path>, windows: &Path) -> Vec<Gravado> {
    TODOS.iter().map(|s| {
        let do_app = s.no_app().zip(app).and_then(|(nome, pasta)| crate::pacote_tema::ler_som_estereo(&pasta.join(nome), 14).ok());
        if let Some(som) = do_app.map(sem_espera).filter(|v| !v.is_empty()) {
            return Gravado { vezes: vec![som], volume: s.volume() };
        }
        let vezes: Vec<_> = s.no_windows().iter().filter_map(|n| cru(&std::fs::read(windows.join(format!("{n}_48000Hz.raw"))).ok()?)).collect();
        Gravado { vezes, volume: s.volume() * DO_WINDOWS }
    }).collect()
}

/// O `.raw` do Windows (16 bits, um canal, 48 kHz, sem cabeçalho) nos dois canais.
fn cru(bytes: &[u8]) -> Option<Vec<i16>> {
    // Um som destes tem menos de um segundo: outra coisa com esse nome não é um deles.
    if bytes.len() < 512 || bytes.len() > 48_000 * 2 * 4 { return None; }
    Some(bytes.chunks_exact(2).flat_map(|b| { let v = i16::from_le_bytes([b[0], b[1]]); [v, v] }).collect())
}

/// Sem o silêncio do começo (quase 40 ms no do foco): o som sai junto do dedo. Ficam 3 ms.
pub fn sem_espera(som: Vec<i16>) -> Vec<i16> {
    let pico = som.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    let limiar = (pico / 200).max(4);
    let Some(k) = som.iter().position(|v| v.unsigned_abs() > limiar) else { return Vec::new() };
    let de = (k / 2).saturating_sub(144) * 2;
    som[de..].to_vec()
}

/// As amostras para tocar agora, e o volume. `None`: não há esse som neste PC (ou ainda não foi lido).
pub fn amostras(s: Som) -> Option<(&'static [i16], f32)> {
    let g = &ACERVO.get()?[TODOS.iter().position(|x| *x == s)?];
    if g.vezes.is_empty() { return None; }
    let vez = if g.vezes.len() > 1 { RODIZIO.fetch_add(1, Ordering::Relaxed) % g.vezes.len() } else { 0 };
    Some((&g.vezes[vez], g.volume))
}

/// Há com que tocar a navegação inteira. Faltando um, valem os da casa: misturados soariam errado.
pub fn completo() -> bool {
    ACERVO.get().is_some_and(|a| a[..7].iter().all(|g| !g.vezes.is_empty()))
}

/* ------------------------------------------------------------------ */
/* Quando toca                                                         */
/* ------------------------------------------------------------------ */

/// O que a tela é num instante, para ouvir o que mudou (`xboxish::ouvido`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Retrato {
    pub foco: u64,
    pub pagina: u64,
    /// Quantos painéis, menus e teclados há por cima da página.
    pub camadas: u8,
    /// De que fileira de abas, e qual delas está aberta.
    pub aba: Option<(u8, usize)>,
}

/// O que a pessoa apertou desde o último som decidido.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gestos {
    pub andou: bool,
    /// Para os lados (ou os gatilhos): o que troca de aba numa fileira delas.
    pub lado: bool,
    pub confirmou: bool,
    pub voltou: bool,
    /// LB (-1) ou RB (1).
    pub aba: i8,
}

impl Gestos {
    pub fn somar(&mut self, g: Gestos) {
        self.andou |= g.andou;
        self.lado |= g.lado;
        self.confirmou |= g.confirmou;
        self.voltou |= g.voltou;
        if g.aba != 0 { self.aba = g.aba; }
    }
}

pub fn decidir(antes: &Retrato, agora: &Retrato, g: Gestos) -> Option<Som> {
    // Um painel que abre ou fecha soa mesmo sem gesto: o botão Xbox não é um deles.
    if agora.camadas != antes.camadas {
        return Some(if agora.camadas > antes.camadas { Som::Abrir } else { Som::Fechar });
    }
    let mudou = agora.foco != antes.foco || agora.pagina != antes.pagina;
    let para = |direita: bool| Some(if direita { Som::Proxima } else { Som::Anterior });
    if g.aba != 0 && (mudou || agora.aba != antes.aba) { return para(g.aba > 0); }
    if let (Some((fa, a)), Some((fb, b))) = (antes.aba, agora.aba) {
        if fa == fb && a != b && g.lado && !g.confirmou { return para(b > a); }
    }
    if g.voltou && agora.pagina != antes.pagina { return Some(Som::Voltar); }
    if g.confirmou { return Some(Som::Confirmar); }
    ((g.andou || g.voltou) && mudou).then_some(Som::Foco)
}

/// O som do grupo (a party), quando ela muda. `ha`: há quanto tempo esta conta está nela; quem
/// já estava lá chega na lista logo depois, e não acabou de entrar.
pub fn do_grupo(antes: &crate::party_xbox::Estado, agora: &crate::party_xbox::Estado, ha: std::time::Duration) -> Option<Som> {
    use crate::party_xbox::Fase;
    let dentro = |e: &crate::party_xbox::Estado| e.fase == Fase::Conectada;
    match (dentro(antes), dentro(agora)) {
        (false, true) => return Some(Som::EntreiNoGrupo),
        (true, false) => return Some(Som::SaiDoGrupo),
        (false, false) => return None,
        _ => {}
    }
    if ha < std::time::Duration::from_secs(3) { return None; }
    if agora.membros.iter().any(|m| !antes.membros.contains(m)) { return Some(Som::AlguemEntrou); }
    antes.membros.iter().any(|m| !agora.membros.contains(m)).then_some(Som::AlguemSaiu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::party_xbox::{Estado, Fase};
    use std::time::Duration;

    const R: Retrato = Retrato { foco: 1, pagina: 1, camadas: 0, aba: None };
    const NADA: Gestos = Gestos { andou: false, lado: false, confirmou: false, voltou: false, aba: 0 };

    #[test]
    fn andar_so_soa_quando_o_foco_sai_do_lugar() {
        let g = Gestos { andou: true, ..NADA };
        assert_eq!(decidir(&R, &Retrato { foco: 2, ..R }, g), Some(Som::Foco));
        assert_eq!(decidir(&R, &R, g), None, "a seta no fim da lista é muda");
        assert_eq!(decidir(&R, &Retrato { foco: 2, ..R }, NADA), None, "o foco que mudou sozinho também");
    }

    #[test]
    fn confirmar_voltar_e_os_paineis() {
        let (a, b) = (Gestos { confirmou: true, ..NADA }, Gestos { voltou: true, ..NADA });
        assert_eq!(decidir(&R, &R, a), Some(Som::Confirmar));
        assert_eq!(decidir(&R, &Retrato { pagina: 2, foco: 9, ..R }, a), Some(Som::Confirmar), "abrir uma página é um confirmar");
        assert_eq!(decidir(&R, &Retrato { pagina: 2, foco: 9, ..R }, b), Some(Som::Voltar));
        assert_eq!(decidir(&R, &Retrato { foco: 9, ..R }, b), Some(Som::Foco), "o B que só recua o foco");
        assert_eq!(decidir(&R, &R, b), None, "o B sem para onde voltar");
        let aberto = Retrato { camadas: 1, pagina: 7, foco: 9, ..R };
        for g in [a, b, NADA] {
            assert_eq!(decidir(&R, &aberto, g), Some(Som::Abrir));
            assert_eq!(decidir(&aberto, &R, g), Some(Som::Fechar));
        }
    }

    #[test]
    fn as_abas_tem_lado() {
        let (um, dois) = (Retrato { aba: Some((1, 1)), ..R }, Retrato { aba: Some((1, 2)), foco: 5, ..R });
        let (rb, lb) = (Gestos { aba: 1, ..NADA }, Gestos { aba: -1, ..NADA });
        assert_eq!(decidir(&um, &dois, rb), Some(Som::Proxima));
        assert_eq!(decidir(&dois, &um, lb), Some(Som::Anterior));
        assert_eq!(decidir(&dois, &um, rb), Some(Som::Proxima), "o RB que dá a volta segue para a direita");
        assert_eq!(decidir(&um, &um, rb), None);
        let lado = Gestos { andou: true, lado: true, ..NADA };
        assert_eq!(decidir(&um, &dois, lado), Some(Som::Proxima));
        assert_eq!(decidir(&um, &dois, Gestos { andou: true, ..NADA }), Some(Som::Foco), "numa lista em pé é foco");
        assert_eq!(decidir(&um, &Retrato { aba: Some((2, 4)), foco: 5, ..R }, lado), Some(Som::Foco), "outra fileira de abas");
    }

    #[test]
    fn o_grupo_nao_anuncia_quem_ja_estava() {
        let e = |fase, m: &[&str]| Estado { fase, membros: m.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let (fora, so, dois) = (e(Fase::Conectando, &[]), e(Fase::Conectada, &[]), e(Fase::Conectada, &["a"]));
        let (cedo, tarde) = (Duration::from_secs(1), Duration::from_secs(60));
        assert_eq!(do_grupo(&fora, &dois, cedo), Some(Som::EntreiNoGrupo));
        assert_eq!(do_grupo(&so, &dois, cedo), None);
        assert_eq!(do_grupo(&so, &dois, tarde), Some(Som::AlguemEntrou));
        assert_eq!(do_grupo(&dois, &so, tarde), Some(Som::AlguemSaiu));
        assert_eq!(do_grupo(&dois, &e(Fase::Nenhuma, &[]), tarde), Some(Som::SaiDoGrupo));
        assert_eq!(do_grupo(&dois, &dois, tarde), None);
    }

    #[test]
    fn os_gestos_se_somam_ate_o_som() {
        let mut g = Gestos { confirmou: true, ..NADA };
        g.somar(Gestos { aba: -1, ..NADA });
        g.somar(NADA);
        assert_eq!(g, Gestos { confirmou: true, aba: -1, ..NADA });
    }

    #[test]
    fn os_crus_vao_para_os_dois_canais_e_o_silencio_sai() {
        let bytes: Vec<u8> = (0..400i16).flat_map(|v| v.to_le_bytes()).collect();
        let v = cru(&bytes).unwrap();
        assert_eq!((v.len(), v[2], v[3]), (800, 1, 1));
        assert!(cru(&bytes[..100]).is_none());
        let mut som = vec![0i16; 4000];
        som.extend([9000i16; 20]);
        assert_eq!(sem_espera(som).len(), 288 + 20);
        assert!(sem_espera(vec![0; 50]).is_empty());
    }

    /// Com os arquivos deste PC: `cargo test -- --ignored os_sons_deste_pc`.
    #[test]
    #[ignore]
    fn os_sons_deste_pc() {
        carregar();
        while ACERVO.get().is_none() { std::thread::sleep(Duration::from_millis(20)); }
        for (s, g) in TODOS.iter().zip(ACERVO.get().unwrap()) {
            let pico = g.vezes.iter().flatten().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.0;
            println!("{s:?}: {} vez(es), {:.3} s, pico tocado {:.3}", g.vezes.len(), g.vezes.first().map_or(0, Vec::len) as f32 / 96_000.0, pico * g.volume);
            assert!(!g.vezes.is_empty() && pico * g.volume <= 1.0);
        }
        assert!(completo());
        let so_windows = ler(None, &PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("Media"));
        assert_eq!(so_windows[..7].iter().map(|g| g.vezes.len()).collect::<Vec<_>>(), [5, 1, 1, 1, 1, 1, 1]);
    }
}
