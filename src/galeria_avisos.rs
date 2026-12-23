//! Configurações → Notificações: todos os estilos à vista, cada um tocando no próprio cartão.
//!
//! Antes era uma lista de nomes, e só dava para ver um estilo escolhendo ele. Agora a seção
//! é uma vitrine de três colunas, e escolher só serve para escolher.
//!
//! OS NATIVOS são o desenho de verdade (`achievement_overlay::desenhar`), no tamanho que
//! cabe e aparados no cartão pelo vertex shader (`QuadList::na_celula`).
//!
//! OS DO RUNE rodam noutro processo, com outro motor: aqui eles são um vídeo mudo, em laço,
//! gravado do próprio ajudante por `scripts/gravar-galeria.py`. Um arquivo só, com os oito
//! lado a lado; cada cartão mostra o pedaço dele na textura da mídia (t9).
use std::path::PathBuf;

use crate::{
    achievement_overlay,
    achievement_watch::Earned,
    glass,
    layout::{Fonts, Quad, QuadList, Screen, SettingsSection as Section, UiState},
    settings_screen::Focus,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, rgb, Color},
    toast_estilos::Estilo,
};

pub const COLUNAS: usize = 3;
/// Linhas inteiras à vista.
pub const LINHAS: usize = 3;
/// Os estilos e, na última casa, o aviso na tela de verdade.
pub const CASAS: usize = Estilo::TODOS.len() + 1;

/* Na régua de 1600×900 das Configurações. */
const X: f32 = 462.0;
const Y: f32 = 290.0;
pub(crate) const PALCO: [f32; 2] = [346.0, 126.0];
const PASSO: [f32; 2] = [364.0, 174.0];
const LEGENDA: f32 = 34.0;
/// O fundo do palco: um fim de tarde qualquer, para o vidro ter o que mostrar.
const FUNDO: [Color; 2] = [rgb_de(0x2f4763), rgb_de(0x6d5361)];

const fn rgb_de(hex: u32) -> Color {
    [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0]
}

/// A pausa entre uma volta e a outra.
const PAUSA: f32 = 0.6;
/// O instante em que qualquer estilo está inteiro na tela: a pose de quem não anima.
const POSE: f32 = 2.9;
/// Depois disso sem um botão, a vitrine para na pose: uma TV esquecida aqui não segura a placa.
pub const DESCANSO: std::time::Duration = std::time::Duration::from_secs(300);

#[derive(Clone, Debug, Default)]
pub struct Galeria {
    /// Segundos de vitrine à vista.
    relogio: f32,
    /// Em que instante do relógio cada casa começou a volta dela.
    inicio: [f32; CASAS],
    /// A lente, em coluna e linha.
    lente: [f32; 2],
    aberta: bool,
    foco: Option<usize>,
    /// Animando agora.
    pub viva: bool,
    /// O vídeo dos estilos do Rune, quando está no disco.
    video: Option<PathBuf>,
}

pub fn visivel(ui: &UiState) -> bool {
    ui.screen == Screen::Settings && Section::ALL.get(ui.settings_section) == Some(&Section::Notificacoes)
}

fn linhas() -> usize {
    CASAS.div_ceil(COLUNAS)
}

/// A primeira linha à vista: a do foco fica no meio, com vizinhas em cima e embaixo.
pub fn rolagem(acao: usize) -> usize {
    (acao / COLUNAS).saturating_sub(1).min(linhas().saturating_sub(LINHAS))
}

/// A casa para onde o direcional leva; `None`: saiu pela esquerda, para as categorias.
pub fn navegar(acao: usize, cima: u32, baixo: u32, esquerda: u32, direita: u32) -> Option<usize> {
    let (mut linha, mut coluna) = (acao / COLUNAS, acao % COLUNAS);
    if esquerda > 0 && coluna == 0 {
        return None;
    }
    coluna = (coluna + direita as usize).saturating_sub(esquerda as usize).min(COLUNAS - 1);
    linha = (linha + baixo as usize).saturating_sub(cima as usize).min(linhas() - 1);
    Some((linha * COLUNAS + coluna).min(CASAS - 1))
}

/// O relógio da vitrine. `acordada`: a tela está à vista e alguém mexeu há pouco.
pub fn andar(ui: &mut UiState, dt: f32, acordada: bool) {
    let dentro = visivel(ui);
    let foco = (dentro && ui.settings_focus == Focus::Actions).then_some(ui.settings_action);
    let alvo = [(ui.settings_action % COLUNAS) as f32, (ui.settings_action / COLUNAS) as f32];
    let viva = dentro && acordada && !ui.motion.reduced;
    let g = &mut ui.galeria;
    g.viva = viva;
    if !dentro {
        g.aberta = false;
        g.foco = None;
        return;
    }
    if !g.aberta {
        g.aberta = true;
        g.lente = alvo;
        g.video = video_no_disco();
        // Cada uma num ponto da volta: a tela nunca fica com todos os cartões vazios.
        for (i, t) in g.inicio.iter_mut().enumerate() {
            *t = g.relogio - 0.9 - (i as f32 * 0.83) % 2.6;
        }
    }
    if g.foco != foco {
        g.foco = foco;
        // O estilo em foco começa do começo.
        if let Some(i) = foco.filter(|i| *i < CASAS) {
            g.inicio[i] = g.relogio;
        }
    }
    if viva {
        let dt = dt.clamp(0.0, 0.1);
        g.relogio += dt;
        let k = 1.0 - (-18.0 * dt).exp();
        for (l, a) in g.lente.iter_mut().zip(alvo) {
            *l += (a - *l) * k;
        }
    } else {
        g.lente = alvo;
    }
}

/// O vídeo que a seção quer tocando, se ela está à vista.
pub fn video(ui: &UiState) -> Option<PathBuf> {
    if visivel(ui) { ui.galeria.video.clone() } else { None }
}

/// O vídeo dentro do executável vai uma vez para o disco: o tocador do Windows lê arquivos.
fn video_no_disco() -> Option<PathBuf> {
    static VIDEO: &[u8] = include_bytes!("../assets/notifications/galeria-rune.mp4");
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Vitrine").join("midia");
    let arquivo = dir.join("galeria-rune-v1.mp4");
    if std::fs::metadata(&arquivo).is_ok_and(|m| m.len() == VIDEO.len() as u64) {
        return Some(arquivo);
    }
    std::fs::create_dir_all(&dir).ok()?;
    let parte = dir.join("galeria-rune-v1.tmp");
    std::fs::write(&parte, VIDEO).and_then(|_| std::fs::rename(&parte, &arquivo)).ok()?;
    Some(arquivo)
}

/// O pedaço do vídeo com este estilo: duas colunas e quatro linhas, na ordem da lista.
fn pedaco(estilo: Estilo) -> Option<[f32; 4]> {
    let n = Estilo::TODOS.iter().filter(|e| e.rune()).position(|e| *e == estilo)?;
    let (c, l) = ((n % 2) as f32, (n / 2) as f32);
    // Dois pixels para dentro: a compressão mistura a borda com a do vizinho.
    let (du, dv) = (2.0 / 1280.0, 2.0 / 720.0);
    Some([c * 0.5 + du, l * 0.25 + dv, (c + 1.0) * 0.5 - du, (l + 1.0) * 0.25 - dv])
}

/// A conquista de exemplo: a mesma em todos os cartões (e no vídeo), para comparar estilos.
pub fn exemplo() -> Earned {
    Earned {
        key: "teste-galeria".into(),
        title: "Primeira vitória".into(),
        description: "Assim o Tungsten avisa uma conquista nova.".into(),
        icon_url: String::new(),
        xbox_title: None,
        xbox_account: String::new(),
        xbox_confirmed: true,
        gamerscore: 25,
    }
}

/// Onde o aviso fica dentro da janela dele, já aberto: [esquerda, topo, direita, base].
fn quadro(estilo: Estilo) -> [f32; 4] {
    match estilo {
        Estilo::XboxSeries | Estilo::XboxDiamante => [29.0, 32.0, 620.0, 154.0],
        Estilo::XboxOne => [40.0, 40.0, 620.0, 140.0],
        Estilo::Xbox360 => [62.0, 58.0, 598.0, 140.0],
        Estilo::Playstation => [150.0, 36.0, 620.0, 136.0],
        Estilo::Steam => [248.0, 92.0, 648.0, 188.0],
        Estilo::Constelacao => [172.0, 58.0, 632.0, 170.0],
        Estilo::Holograma => [133.0, 13.0, 679.0, 186.0],
        Estilo::Festa => [174.0, 66.0, 604.0, 183.0],
        Estilo::OitoBits => [212.0, 32.0, 632.0, 172.0],
        Estilo::Aurora => [268.0, 80.0, 632.0, 170.0],
        Estilo::Anel => [276.0, 64.0, 632.0, 170.0],
        Estilo::Prisma => [276.0, 82.0, 632.0, 170.0],
        Estilo::Hydra => [300.0, 78.0, 620.0, 172.0],
        _ => [260.0, 74.0, 632.0, 170.0],
    }
}

/// `y0` e `opacidade` são da entrada da seção; `acesa`, do foco na coluna das opções.
#[allow(clippy::too_many_arguments)]
pub fn desenhar(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32, rolado: f32, sobe: f32, opacidade: f32, acesa: f32) {
    let escala = (width / 1600.0).min(height / 900.0);
    let s = |v: f32| v * escala;
    let ox = (width - s(1600.0)) * 0.5;
    let bold = atlas.font(fonts.chip_bold);
    let icones = atlas.font(fonts.system_icons);
    let g = &ui.galeria;
    let topo = s(Y - rolado * PASSO[1]) + sobe;
    let casa = |i: usize| (ox + s(X + (i % COLUNAS) as f32 * PASSO[0]), topo + s((i / COLUNAS) as f32 * PASSO[1]));
    list.set_celulas([ox + s(X), topo, s(PASSO[0]), s(PASSO[1]), s(PALCO[0]), s(PALCO[1])]);
    list.set_clip_band(s(Y - 12.0), s(Y + LINHAS as f32 * PASSO[1] - 2.0));
    let primeira = (rolado.floor() as usize).saturating_sub(1) * COLUNAS;
    let ultima = ((rolado.ceil() as usize + LINHAS + 1) * COLUNAS).min(CASAS);
    let exemplo = exemplo();
    list.clipped(|list| {
        let inicio = list.mark();
        let margem = s(9.0);
        let (lx, ly) = (ox + s(X + g.lente[0] * PASSO[0]), topo + s(g.lente[1] * PASSO[1]));
        glass::lens(list, lx - margem, ly - margem, s(PALCO[0]) + margem * 2.0, s(PALCO[1] + LEGENDA) + margem, s(16.0), acesa);
        for i in primeira..ultima {
            let (x, y) = casa(i);
            list.alvo_clique(x, y, s(PALCO[0]), s(PALCO[1] + LEGENDA), acesa > 0.5 && i == ui.settings_action,
                |ui, i| { ui.settings_focus = Focus::Actions; ui.settings_action = i; }, i);
            let perto = |a: f32, b: f32| (1.0 - (a - b).abs()).clamp(0.0, 1.0);
            let e = acesa * perto((i % COLUNAS) as f32, g.lente[0]) * perto((i / COLUNAS) as f32, g.lente[1]);
            let estilo = Estilo::TODOS.get(i).copied();
            let em_uso = estilo == Some(ui.notificacao);

            list.na_celula(i, |list| palco(list, atlas, fonts, ui, &exemplo, i, estilo, [x, y], escala));

            /* ---------------- a legenda ---------------- */
            let ink = glass::letra(if em_uso { glass::TEXT } else { glass::SOFT }, e);
            let ly = y + s(PALCO[1]);
            let mut tx = x + s(4.0);
            if em_uso {
                let cor = crate::motion::mix_color(glass::BRASA, glass::TINTA, (e * 2.0 - 1.0).clamp(0.0, 1.0));
                crate::settings_screen::symbol(list, icones, icon::CHECK, tx, ly + s(LEGENDA - 18.0) * 0.5, s(18.0), cor);
                tx += s(26.0);
            }
            list.text_centered_y(bold, tx, ly, s(LEGENDA), estilo.map_or("Testar na tela", |e| e.nome()), ink);
        }
        list.shift_fade(inicio, 0.0, 0.0, opacidade);
    });

    let (track, total) = (s(LINHAS as f32 * PASSO[1] - 14.0), linhas() as f32);
    let thumb = track * LINHAS as f32 / total;
    let offset = (track - thumb) * (rolado / (total - LINHAS as f32)).clamp(0.0, 1.0);
    list.rect(ox + s(1550.0), s(Y), s(4.0), track, alpha(glass::WHITE, 0.10), s(2.0));
    list.rect(ox + s(1550.0), s(Y) + offset, s(4.0), thumb, alpha(glass::WHITE, 0.45), s(2.0));
}

/// Um cartão só, no retângulo `r`: a prévia ao lado de uma lista.
pub(crate) fn um(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, i: usize, r: [f32; 4]) {
    if i >= CASAS { return; }
    list.set_celulas([r[0], r[1], r[2], r[3], r[2], r[3]]);
    list.na_celula(0, |list| palco(list, atlas, fonts, ui, &exemplo(), i, Estilo::TODOS.get(i).copied(), [r[0], r[1]], r[2] / PALCO[0]));
}

#[allow(clippy::too_many_arguments)]
fn palco(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, exemplo: &Earned, i: usize, estilo: Option<Estilo>, [x, y]: [f32; 2], escala: f32) {
    let s = |v: f32| v * escala;
    let (w, h, raio) = (s(PALCO[0]), s(PALCO[1]), s(10.0));
    list.ramp(x, y, w, h, FUNDO[0], FUNDO[1], raio);
    let Some(estilo) = estilo else {
        // A última casa: o aviso de verdade, no canto da tela.
        let d = s(54.0);
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        list.bordered(cx - d * 0.5, cy - d * 0.5, d, d, alpha(rgb(0), 0.35), alpha(glass::WHITE, 0.75), s(2.0), d * 0.5);
        crate::settings_screen::symbol(list, atlas.font(fonts.system_icons), icon::PLAY, cx - s(13.0), cy - s(13.0), s(26.0), glass::WHITE);
        return;
    };
    if let Some(uv) = pedaco(estilo) {
        if ui.media_ready {
            list.push(Quad { rect: [x, y, w, h], fill: [1.0; 4], params: [raio, 0.0, crate::layout::mode::MEDIA, 0.0], uv, ..Default::default() });
        }
        return;
    }
    let g = &ui.galeria;
    let t = if g.viva { (g.relogio - g.inicio[i]).rem_euclid(estilo.duracao() + PAUSA) } else { POSE };
    if t >= estilo.duracao() {
        return;
    }
    let [x0, y0, x1, y1] = quadro(estilo);
    // Do tamanho que ele tem na tela do jogo, ou menor se não cabe.
    let real = escala * 1600.0 / 1920.0;
    let k = real.min((w - s(20.0)) / (x1 - x0)).min((h - s(18.0)) / (y1 - y0));
    let m = list.mark();
    achievement_overlay::desenhar(estilo, list, atlas, fonts, exemplo, -1, t, k);
    list.shift_fade(m, x + w * 0.5 - (x0 + x1) * 0.5 * k, y + h * 0.5 - (y0 + y1) * 0.5 * k, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_direcional_anda_na_grade_e_a_esquerda_sai_na_primeira_coluna() {
        assert_eq!(navegar(0, 0, 0, 1, 0), None);
        assert_eq!(navegar(4, 0, 0, 1, 0), Some(3));
        assert_eq!(navegar(4, 0, 0, 0, 1), Some(5));
        assert_eq!(navegar(5, 0, 0, 0, 9), Some(5));
        assert_eq!(navegar(4, 1, 0, 0, 0), Some(1));
        assert_eq!(navegar(4, 0, 99, 0, 0), Some(CASAS - 2));
        for i in 0..CASAS {
            let r = rolagem(i);
            assert!((r..r + LINHAS).contains(&(i / COLUNAS)), "{i} fora da janela");
        }
    }

    #[test]
    fn cada_estilo_do_rune_tem_um_pedaco_so_dele() {
        let p: Vec<_> = Estilo::TODOS.iter().filter_map(|e| pedaco(*e)).collect();
        assert_eq!(p.len(), 8, "o vídeo tem 8 casas: grave de novo (scripts/gravar-galeria.py)");
        for (i, a) in p.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[3] <= 1.0);
            assert!(p[..i].iter().all(|b| b != a));
        }
    }

    /// O `quadro` de cada nativo é medido do desenho: um aviso que mudar de lugar sairia
    /// torto ou cortado no cartão.
    #[test]
    fn o_quadro_de_cada_estilo_cobre_o_aviso_aberto() {
        let (atlas, fonts) = crate::build_atlas(1920.0).unwrap();
        for e in Estilo::TODOS.into_iter().filter(|e| !e.rune()) {
            let mut slots = vec![Quad::default(); 4096];
            let mut list = QuadList::new(&mut slots);
            achievement_overlay::desenhar(e, &mut list, &atlas, &fonts, &exemplo(), -1, POSE, 1.0);
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for q in list.as_slice() {
                if q.params[2] == crate::layout::mode::GLOW || q.fill[3].max(q.border[3]) < 0.5 || q.rect[2] <= 0.0 { continue; }
                let [x, y, w, h] = q.rect;
                b = [b[0].min(x), b[1].min(y), b[2].max(x + w), b[3].max(y + h)];
            }
            let q = quadro(e);
            for i in 0..4 {
                assert!((q[i] - b[i]).abs() < 12.0, "{e:?}: {q:?} e o desenho ocupa {b:?}");
            }
        }
    }
}
