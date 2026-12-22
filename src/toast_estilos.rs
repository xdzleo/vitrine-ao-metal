//! Os estilos da notificação de conquista, escolhidos em Configurações → Notificações.
//!
//! Os nativos desenham com o motor da Vitrine (a mesma lista de retângulos e o mesmo
//! shader), quadro a quadro a partir do tempo. Os "Rune" rodam no ajudante
//! `vitrine_toast.exe`, feito com o Rune (github.com/anomalyco/rune) e os efeitos de
//! shader do `rune-fx`; ver `achievement_overlay::mostrar_rune`.
use crate::{
    achievement_overlay::{art, clipped_text, entre, liso, mola, ALTURA, LARGURA},
    achievement_watch::Earned,
    glass,
    layout::{Fonts, Quad, QuadList},
    motion::mix_color,
    text::Atlas,
    theme::{alpha, rgb, Color},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Estilo {
    #[default]
    Gota,
    Hydra,
    Aurora,
    Anel,
    Prisma,
    RuneMetal,
    RuneNeon,
    RuneFaiscas,
    RuneLava,
    RuneOuro,
    RuneVitral,
    RuneMare,
    RuneChamas,
    // Os dos consoles e os novos da casa: ver `toast_consoles`.
    Xbox360,
    XboxSeries,
    XboxDiamante,
    XboxOne,
    Playstation,
    Steam,
    Constelacao,
    Holograma,
    Festa,
    OitoBits,
}

/// Onde a notificação aparece na tela do jogo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lugar {
    BaixoDireita,
    BaixoCentro,
    CimaDireita,
}

impl Estilo {
    pub const TODOS: [Estilo; 23] = [
        Estilo::Gota,
        Estilo::XboxSeries,
        Estilo::XboxDiamante,
        Estilo::XboxOne,
        Estilo::Xbox360,
        Estilo::Playstation,
        Estilo::Steam,
        Estilo::Constelacao,
        Estilo::Holograma,
        Estilo::Festa,
        Estilo::OitoBits,
        Estilo::Aurora,
        Estilo::Anel,
        Estilo::Prisma,
        Estilo::Hydra,
        Estilo::RuneMetal,
        Estilo::RuneNeon,
        Estilo::RuneFaiscas,
        Estilo::RuneOuro,
        Estilo::RuneLava,
        Estilo::RuneChamas,
        Estilo::RuneVitral,
        Estilo::RuneMare,
    ];

    pub fn chave(self) -> &'static str {
        match self {
            Estilo::Gota => "gota",
            Estilo::Hydra => "hydra",
            Estilo::Aurora => "aurora",
            Estilo::Anel => "anel",
            Estilo::Prisma => "prisma",
            Estilo::RuneMetal => "rune-metal",
            Estilo::RuneNeon => "rune-neon",
            Estilo::RuneFaiscas => "rune-faiscas",
            Estilo::RuneLava => "rune-lava",
            Estilo::RuneOuro => "rune-ouro",
            Estilo::RuneVitral => "rune-vitral",
            Estilo::RuneMare => "rune-mare",
            Estilo::RuneChamas => "rune-chamas",
            Estilo::Xbox360 => "xbox360",
            Estilo::XboxSeries => "xbox-series",
            Estilo::XboxDiamante => "xbox-diamante",
            Estilo::XboxOne => "xbox-one",
            Estilo::Playstation => "playstation",
            Estilo::Steam => "steam",
            Estilo::Constelacao => "constelacao",
            Estilo::Holograma => "holograma",
            Estilo::Festa => "festa",
            Estilo::OitoBits => "8bits",
        }
    }

    pub fn de_chave(chave: &str) -> Self {
        Self::TODOS.into_iter().find(|e| e.chave() == chave.trim()).unwrap_or_default()
    }

    pub fn nome(self) -> &'static str {
        match self {
            Estilo::Gota => "Gota líquida",
            Estilo::Hydra => "Hydra clássico",
            Estilo::Aurora => "Aurora",
            Estilo::Anel => "Anel de luz",
            Estilo::Prisma => "Prisma",
            Estilo::RuneMetal => "Metal líquido · Rune",
            Estilo::RuneNeon => "Neon elétrico · Rune",
            Estilo::RuneFaiscas => "Faíscas · Rune",
            Estilo::RuneLava => "Lava · Rune",
            Estilo::RuneOuro => "Troféu de ouro · Rune",
            Estilo::RuneVitral => "Vitral · Rune",
            Estilo::RuneMare => "Maré · Rune",
            Estilo::RuneChamas => "Chamas · Rune",
            Estilo::Xbox360 => "Xbox 360",
            Estilo::XboxSeries => "Xbox Series",
            Estilo::XboxDiamante => "Xbox Series · diamante",
            Estilo::XboxOne => "Xbox Series · antiga",
            Estilo::Playstation => "PlayStation 5",
            Estilo::Steam => "Steam",
            Estilo::Constelacao => "Constelação",
            Estilo::Holograma => "Holograma",
            Estilo::Festa => "Festa",
            Estilo::OitoBits => "8 bits",
        }
    }

    pub fn frase(self) -> &'static str {
        match self {
            Estilo::Gota => "Uma gota de vidro que cai, escorre e vira cápsula.",
            Estilo::Hydra => "O cartão do Hydra: nasce quadrado e se abre para o lado.",
            Estilo::Aurora => "Vidro escuro com uma aurora fluindo por dentro.",
            Estilo::Anel => "Um anel de luz se acende em volta do ícone e explode.",
            Estilo::Prisma => "Vira como uma moeda, com borda holográfica.",
            Estilo::RuneMetal => "Cápsula de metal líquido, com os shaders do Rune.",
            Estilo::RuneNeon => "Contorno neon com eletricidade, com os shaders do Rune.",
            Estilo::RuneFaiscas => "Brilho e faíscas que estouram, com os shaders do Rune.",
            Estilo::RuneLava => "Bolhas de lava que se fundem, com brasas subindo.",
            Estilo::RuneOuro => "Uma cápsula de ouro líquido que estoura em faíscas douradas.",
            Estilo::RuneVitral => "Um vitral colorido que se monta do centro para fora.",
            Estilo::RuneMare => "O cartão se enche de água e as ondas assentam embaixo.",
            Estilo::RuneChamas => "Chamas lambendo as bordas, que se apagam na saída.",
            Estilo::Xbox360 => "O anel de luz verde gira, a esfera aparece e a cápsula cinza abre.",
            Estilo::XboxSeries => "A de 2026: a taça com louros e a pílula verde, no centro embaixo.",
            Estilo::XboxDiamante => "A das conquistas raras de 2026: o diamante com louros, em violeta.",
            Estilo::XboxOne => "A do Xbox One e do Series até 2026: o círculo verde vira pílula.",
            Estilo::Playstation => "O troféu dourado no alto à direita, num cartão escuro.",
            Estilo::Steam => "O cartão azul da Steam, que sobe do canto de baixo.",
            Estilo::Constelacao => "Estrelas se ligam no desenho de uma taça, e uma cadente atravessa o céu.",
            Estilo::Holograma => "Um projetor acende e o painel aparece na luz, com falhas de sinal.",
            Estilo::Festa => "Um cartão claro e dois canhões de confete.",
            Estilo::OitoBits => "Caixa de diálogo de videogame antigo, com a moeda pulando.",
        }
    }

    /// Feito com o Rune, no ajudante `vitrine_toast.exe`.
    pub fn rune(self) -> bool {
        self.chave().starts_with("rune-")
    }

    /// As do Xbox de hoje, que têm o som do console (`sons_xbox.rs`). O do 360 era outro.
    pub fn do_xbox(self) -> bool { matches!(self, Estilo::XboxSeries | Estilo::XboxDiamante | Estilo::XboxOne) }

    /// Quanto tempo fica na tela, do primeiro quadro ao último.
    pub fn duracao(self) -> f32 {
        match self {
            Estilo::Gota => 5.30,
            Estilo::Hydra => 4.45,
            Estilo::Aurora => 5.0,
            Estilo::Anel => 5.2,
            Estilo::Prisma => 5.0,
            Estilo::Xbox360 => 6.30,
            Estilo::XboxSeries | Estilo::XboxDiamante | Estilo::XboxOne => 6.90,
            Estilo::Playstation => 5.50,
            Estilo::Steam => 5.20,
            Estilo::Constelacao => 5.80,
            Estilo::Holograma => 5.40,
            Estilo::Festa => 5.20,
            Estilo::OitoBits => 5.40,
            _ => 5.0,
        }
    }

    /// As dos consoles aparecem onde o console as mostra; as outras, no canto de sempre.
    pub fn lugar(self) -> Lugar {
        match self {
            Estilo::Xbox360 | Estilo::XboxSeries | Estilo::XboxDiamante | Estilo::XboxOne => Lugar::BaixoCentro,
            Estilo::Playstation => Lugar::CimaDireita,
            _ => Lugar::BaixoDireita,
        }
    }
}

fn hsv(h: f32, s: f32, v: f32) -> Color {
    let h = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m, 1.0]
}

fn icone(list: &mut QuadList, x: f32, y: f32, d: f32, slot: i32, raio: f32, a: f32) {
    if slot < 0 || d <= 0.0 {
        return;
    }
    list.push(Quad {
        rect: [x, y, d, d],
        fill: [1.0, 1.0, 1.0, a],
        params: [raio, 0.0, crate::layout::mode::ICON, slot as f32],
        uv: [0.0, 0.0, 1.0, 1.0],
        ..Default::default()
    });
}

/// O texto comum: rótulo, nome e descrição, numa coluna com recorte.
#[allow(clippy::too_many_arguments)]
fn bloco_de_texto(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, x: f32, y: f32, largura: f32, clip: [f32; 4], p: [f32; 3], rotulo: Color, scale: f32) {
    let titulo = atlas.font(fonts.notification_bold);
    let corpo = atlas.font(fonts.notification);
    let s = |v: f32| v * scale;
    let k_rot = 10.5 * scale / titulo.px as f32;
    let k_tit = 16.0 * scale / titulo.px as f32;
    let k_cor = 13.5 * scale / corpo.px as f32;
    clipped_text(list, titulo, x, y + s(8.0) * (1.0 - p[0]), "CONQUISTA DESBLOQUEADA", alpha(rotulo, 0.95 * p[0]), clip, k_rot);
    let nome = titulo.elide(&earned.title, largura / k_tit);
    clipped_text(list, titulo, x, y + s(14.0) + s(10.0) * (1.0 - p[1]), &nome, alpha(rgb(0xf4f6fb), p[1]), clip, k_tit);
    let desc = corpo.elide(&earned.description, largura / k_cor);
    clipped_text(list, corpo, x, y + s(36.0) + s(12.0) * (1.0 - p[2]), &desc, alpha(rgb(0xc9d1dc), p[2]), clip, k_cor);
}

fn selo(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, x_direita: f32, y: f32, p: f32, cor: Color, scale: f32) {
    if !earned.xbox_confirmed || p <= 0.0 {
        return;
    }
    let s = |v: f32| v * scale;
    let titulo = atlas.font(fonts.notification_bold);
    let k = 14.0 * scale / titulo.px as f32;
    let rotulo = format!("{}G", earned.gamerscore);
    let cw = s(32.0) + titulo.measure(&rotulo) * k;
    let ch = s(24.0);
    let x = x_direita - cw;
    let marca = list.mark();
    list.glass(x, y, cw, ch, alpha(cor, 0.95), alpha(glass::WHITE, 0.5), s(1.0), ch * 0.5);
    art(list, 2, [x + s(6.0), y + s(4.0), s(16.0), s(16.0)], 1.0);
    list.text_scaled(titulo, x + s(25.0), y + s(2.0), &rotulo, glass::WHITE, k);
    list.scale_from(marca, x + cw * 0.5, y + ch * 0.5, mola(p * 1.6).max(0.0));
    list.shift_fade(marca, 0.0, 0.0, liso(p * 3.0));
}

/* ------------------------------------------------------------------------ */
/* Hydra clássico: o desenho de antes, fiel ao CSS do Hydra                  */
/* ------------------------------------------------------------------------ */

fn ease_css(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..16 {
        let t = (lo + hi) * 0.5;
        let u = 1.0 - t;
        if 3.0 * u * u * t * 0.42 + 3.0 * u * t * t * 0.58 + t * t * t < x { lo = t; } else { hi = t; }
    }
    let t = (lo + hi) * 0.5;
    3.0 * (1.0 - t) * t * t + t * t * t
}

pub fn hydra(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let inicio = list.mark();
    let enter = ease_css(t / 0.45);
    let expand = ease_css((t - 0.9) / 0.45);
    let exit = ease_css((t - 4.0) / 0.45);
    let opacity = enter * (1.0 - exit);
    let width = (80.0 + 240.0 * expand) * scale;
    let x = 320.0 * scale - width;
    let y = (30.0 - 20.0 * exit) * scale;
    for i in (1..=8).rev() {
        let spread = i as f32 * scale;
        list.rect(x - spread, y + 2.0 * scale - spread, width + spread * 2.0, 82.0 * scale + spread * 2.0, alpha(rgb(0), opacity * 0.012), spread);
    }
    list.bordered(x, y, width, 82.0 * scale, alpha(rgb(0x121212), opacity), alpha(rgb(0xffffff), 0.1 * opacity), scale, 0.0);
    icone(list, x + 9.0 * scale, y + 9.0 * scale, 64.0 * scale, icon, 2.0 * scale, opacity);
    // Sem a arte da conquista, o troféu: o quadrado ficava vazio.
    if icon < 0 { art(list, 0, [x + 21.0 * scale, y + 21.0 * scale, 40.0 * scale, 40.0 * scale], opacity); }
    let title_font = atlas.font(fonts.notification_bold);
    let body_font = atlas.font(fonts.notification);
    let text_scale = 14.0 * scale / title_font.px as f32;
    let body_scale = 14.0 * scale / body_font.px as f32;
    let title = title_font.elide(&earned.title, 224.0 * scale / text_scale);
    let desc = body_font.wrap(&earned.description, 224.0 * scale / body_scale, 2);
    let line = 19.0 * scale;
    let block = (1 + desc.len()) as f32 * line + 4.0 * scale;
    let top = y + 9.0 * scale + (64.0 * scale - block) * 0.5;
    let clip = [x + scale, y + scale, x + width - scale, y + 81.0 * scale];
    let text_opacity = expand * opacity;
    clipped_text(list, title_font, x + 81.0 * scale, top + 10.0 * scale * (1.0 - expand), &title, alpha(rgb(0xf0f1f7), text_opacity), clip, text_scale);
    for (i, line_text) in desc.iter().enumerate() {
        clipped_text(list, body_font, x + 81.0 * scale, top + line + 4.0 * scale + 20.0 * scale * (1.0 - expand) + i as f32 * line,
            line_text, alpha(rgb(0xd0d1d7), text_opacity), clip, body_scale);
    }
    let trophy = 1.0 - ease_css((t - 0.45) / 0.45);
    if trophy > 0.001 {
        list.rect(x + 9.0 * scale, y + 9.0 * scale, 64.0 * scale, 64.0 * scale, alpha(rgb(0), 0.7 * trophy * opacity), 0.0);
        art(list, 0, [x + 23.0 * scale, y + 23.0 * scale, 36.0 * scale, 36.0 * scale], trophy * opacity);
        let ring = 64.0 * (1.0 + 0.5 * ease_css(t / 0.9)) * scale;
        art(list, 1, [x + 41.0 * scale - ring / 2.0, y + 41.0 * scale - ring / 2.0, ring, ring], (1.0 - ease_css(t / 0.9)) * opacity);
    }
    if earned.xbox_confirmed {
        let label = format!("{}G", earned.gamerscore);
        let label_w = title_font.measure(&label) * text_scale;
        let w = 36.0 * scale + label_w;
        let chip_x = 312.0 * scale - w;
        let chip_y = (18.0 + 20.0 * (1.0 - expand) - 20.0 * exit) * scale;
        list.rect(chip_x, chip_y, w, 24.0 * scale, alpha(rgb(0x107c10), text_opacity), 12.0 * scale);
        art(list, 2, [chip_x + 8.0 * scale, chip_y + 4.0 * scale, 16.0 * scale, 16.0 * scale], text_opacity);
        list.text_scaled(title_font, chip_x + 28.0 * scale, chip_y + 2.0 * scale, &label, alpha(rgb(0xffffff), text_opacity), text_scale);
    }
    // O cartão do Hydra foi desenhado para uma janela de 360×140; aqui ele mantém
    // as mesmas margens no canto da janela maior.
    list.shift_fade(inicio, (LARGURA - 360.0) * scale, (ALTURA - 140.0) * scale, 1.0);
}

/* ------------------------------------------------------------------------ */
/* Aurora                                                                    */
/* ------------------------------------------------------------------------ */

pub fn aurora(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |v: f32| v * scale;
    let fim = Estilo::Aurora.duracao();
    let (w, h, r) = (s(364.0), s(90.0), s(22.0));
    let direita = s(LARGURA - 28.0);
    let fundo = s(ALTURA - 30.0);
    let entra = mola(t / 0.75);
    let sai = liso(entre(t, fim - 0.55, fim));
    let op = liso(entre(t, 0.0, 0.22)) * (1.0 - sai);
    let x = direita - w + (1.0 - entra) * s(150.0) + sai * s(120.0);
    let y = fundo - h;
    let cores = [crate::layout::HOME_ACCENT, rgb(0x8b5cf6), rgb(0x38bdf8)];
    let inicio = list.mark();
    list.glow(x + w * 0.5, y + h + s(6.0), w * 0.55, s(22.0), alpha(glass::INK, 0.6));
    list.rect(x, y, w, h, alpha(glass::INK, 0.95), r);
    // A aurora: três faixas de luz que fluem devagar pelo vidro.
    for (i, cor) in cores.iter().enumerate() {
        let f = i as f32;
        let fase = (t * (0.16 + 0.05 * f) + f * 0.37).fract();
        let gx = x + w * (0.12 + 0.86 * fase);
        let gy = y + h * (0.45 + 0.25 * (t * 1.3 + f * 2.0).sin());
        let forca = (fase * std::f32::consts::PI).sin();
        list.glow(gx, gy, w * 0.26, h * 0.62, alpha(*cor, 0.30 * forca));
    }
    list.glass(x, y, w, h, glass::INK_CLEAR, alpha(glass::WHITE, 0.24), s(1.2), r);
    // O fio de luz no topo.
    list.ramp(x + r, y + s(1.0), w - 2.0 * r, s(1.4), alpha(glass::WHITE, 0.0), alpha(glass::WHITE, 0.55), s(0.7));
    // O ícone num quadrado de vidro, com luz por trás.
    let di = s(64.0);
    let ix = x + s(13.0);
    let iy = y + (h - di) * 0.5;
    let ki = mola((t - 0.25) / 0.6).max(0.0);
    let marca = list.mark();
    list.glow(ix + di * 0.5, iy + di * 0.5, di * 0.85, di * 0.85, alpha(cores[(t * 0.5) as usize % 3], 0.45));
    list.rect(ix, iy, di, di, alpha(glass::INK, 0.9), s(16.0));
    if icon >= 0 {
        icone(list, ix, iy, di, icon, s(16.0), 1.0);
    } else {
        art(list, 0, [ix + di * 0.22, iy + di * 0.22, di * 0.56, di * 0.56], 1.0);
    }
    list.glass(ix, iy, di, di, glass::INK_CLEAR, alpha(glass::WHITE, 0.4), s(1.0), s(16.0));
    list.scale_from(marca, ix + di * 0.5, iy + di * 0.5, ki);
    // O texto entra por uma cortina que corre para a direita.
    let tx = ix + di + s(14.0);
    let cortina = liso(entre(t, 0.45, 1.15));
    let clip = [tx - s(2.0), y, tx + (x + w - s(12.0) - tx) * cortina, y + h];
    let ty = y + (h - s(54.0)) * 0.5;
    bloco_de_texto(list, atlas, fonts, earned, tx, ty, x + w - s(20.0) - tx - s(40.0), clip, [cortina, cortina, cortina], mix_color(cores[0], glass::WHITE, 0.25), scale);
    selo(list, atlas, fonts, earned, x + w - s(12.0), y + s(10.0), entre(t, 1.05, 1.5), rgb(0x107c10), scale);
    // O tempo restante, como um fio de aurora embaixo.
    if t > 1.4 && sai <= 0.0 {
        let q = entre(t, 1.4, fim - 0.55);
        list.ramp(x + r, y + h - s(3.5), (w - 2.0 * r) * (1.0 - q), s(2.0), alpha(cores[0], 0.8), alpha(cores[1], 0.8), s(1.0));
    }
    list.shift_fade(inicio, 0.0, 0.0, op);
}

/* ------------------------------------------------------------------------ */
/* Anel de luz                                                               */
/* ------------------------------------------------------------------------ */

pub fn anel(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |v: f32| v * scale;
    let fim = Estilo::Anel.duracao();
    let accent = crate::layout::HOME_ACCENT;
    let d = s(92.0);
    let cx = s(LARGURA - 28.0) - d * 0.5;
    let cy = s(ALTURA - 30.0) - d * 0.5;
    let sai = liso(entre(t, fim - 0.7, fim));
    let op = 1.0 - liso(entre(t, fim - 0.3, fim));
    // O painel que se abre para a esquerda, atrás do anel.
    let abre = if t < fim - 0.7 { mola((t - 0.95) / 0.8).max(0.0) } else { 1.0 - liso(entre(t, fim - 0.7, fim - 0.25)) };
    let ph = s(72.0);
    let pw = s(310.0) * abre;
    if pw > s(2.0) {
        let px = cx - pw;
        let py = cy - ph * 0.5;
        list.glow(px + pw * 0.5, py + ph + s(6.0), pw * 0.55, s(18.0), alpha(glass::INK, 0.55 * op));
        list.rect(px, py, pw + d * 0.3, ph, alpha(glass::INK, 0.95 * op), ph * 0.5);
        list.ramp(px, py, pw + d * 0.3, ph, alpha(accent, 0.0), alpha(accent, 0.22 * op), ph * 0.5);
        list.glass(px, py, pw + d * 0.3, ph, glass::INK_CLEAR, alpha(glass::WHITE, 0.26 * op), s(1.2), ph * 0.5);
        let tx = px + s(26.0);
        let p = liso(entre(t, 1.3, 1.8)) * (1.0 - liso(entre(t, fim - 0.75, fim - 0.5)));
        let clip = [px + s(10.0), py, cx - d * 0.45, py + ph];
        bloco_de_texto(list, atlas, fonts, earned, tx, py + (ph - s(54.0)) * 0.5, pw - s(70.0), clip, [p, p, p], mix_color(accent, glass::WHITE, 0.3), scale);
    }
    // O anel: pontos que se acendem em volta, depois giram com um cometa.
    let pontos = 48;
    let acende = liso(entre(t, 0.05, 0.8));
    let giro = t * 0.35;
    let raio = d * 0.5 + s(5.0);
    for i in 0..pontos {
        let f = i as f32 / pontos as f32;
        if f > acende { break; }
        let a = -std::f32::consts::FRAC_PI_2 + (f + if t > 0.8 { giro } else { 0.0 }) * std::f32::consts::TAU;
        let cometa = ((giro.fract() * pontos as f32 - i as f32).rem_euclid(pontos as f32)) / pontos as f32;
        let brilho = if t > 1.0 { 0.35 + 0.65 * (1.0 - cometa).powi(6) } else { 1.0 };
        let apaga = 1.0 - liso(entre(t, fim - 0.7 + f * 0.3, fim - 0.35 + f * 0.3));
        let pd = s(4.2) * (0.7 + 0.5 * brilho);
        list.rect(cx + a.cos() * raio - pd * 0.5, cy + a.sin() * raio - pd * 0.5, pd, pd,
            alpha(mix_color(accent, glass::WHITE, 0.35 * brilho), brilho * apaga * op), pd * 0.5);
    }
    // A explosão quando o anel fecha.
    let estouro = entre(t, 0.8, 1.45);
    if estouro > 0.0 && estouro < 1.0 {
        list.glow(cx, cy, d * (0.6 + 1.0 * estouro), d * (0.6 + 1.0 * estouro), alpha(glass::WHITE, 0.35 * (1.0 - estouro)));
        for k in 0..10 {
            let a = k as f32 / 10.0 * std::f32::consts::TAU + 0.3;
            let dist = d * (0.55 + 0.9 * liso(estouro));
            list.glow(cx + a.cos() * dist, cy + a.sin() * dist, s(9.0), s(9.0), alpha(mix_color(accent, glass::WHITE, 0.4), 0.8 * (1.0 - estouro)));
        }
    }
    // O ícone no centro.
    let ki = mola((t - 0.15) / 0.6).max(0.0) * (1.0 - 0.3 * sai);
    let marca = list.mark();
    list.glow(cx, cy, d * 0.8, d * 0.8, alpha(accent, 0.35));
    list.rect(cx - d * 0.5, cy - d * 0.5, d, d, alpha(glass::INK, 0.92), d * 0.5);
    let di = d - s(16.0);
    if icon >= 0 {
        icone(list, cx - di * 0.5, cy - di * 0.5, di, icon, di * 0.5, 1.0);
    } else {
        art(list, 0, [cx - di * 0.3, cy - di * 0.3, di * 0.6, di * 0.6], 1.0);
    }
    list.glass(cx - d * 0.5, cy - d * 0.5, d, d, glass::INK_CLEAR, alpha(glass::WHITE, 0.45), s(1.3), d * 0.5);
    list.scale_from(marca, cx, cy, ki);
    list.shift_fade(marca, 0.0, 0.0, op);
    selo(list, atlas, fonts, earned, cx + s(10.0), cy - d * 0.5 - s(14.0), entre(t, 1.5, 1.95) * (1.0 - sai), rgb(0x107c10), scale);
}

/* ------------------------------------------------------------------------ */
/* Prisma                                                                    */
/* ------------------------------------------------------------------------ */

pub fn prisma(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |v: f32| v * scale;
    let fim = Estilo::Prisma.duracao();
    let (w, h0, r) = (s(356.0), s(88.0), s(18.0));
    let direita = s(LARGURA - 28.0);
    let fundo = s(ALTURA - 30.0);
    // Vira como uma moeda: a altura nasce do meio, passa um pouco e assenta; na saída, fecha.
    let vira = if t < fim - 0.5 { mola(t / 0.7) } else { 1.0 - liso(entre(t, fim - 0.5, fim - 0.1)) };
    let h = (h0 * vira).max(0.0);
    if h < s(0.5) {
        return;
    }
    let x = direita - w;
    let y = fundo - h0 * 0.5 - h * 0.5;
    let matiz = t * 0.22;
    list.glow(x + w * 0.5, y + h + s(5.0), w * 0.55, s(20.0), alpha(glass::INK, 0.55));
    list.rect(x, y, w, h, alpha(glass::INK, 0.95), r.min(h * 0.5));
    // O furta-cor: um degradê de arco-íris que gira.
    list.ramp(x, y, w, h, alpha(hsv(matiz, 0.6, 1.0), 0.16), alpha(hsv(matiz + 0.5, 0.6, 1.0), 0.16), r.min(h * 0.5));
    // A borda holográfica: três aros, cada um numa cor do arco-íris.
    for k in 0..3 {
        let e = s(1.0) * k as f32;
        list.bordered(x - e, y - e, w + 2.0 * e, h + 2.0 * e, glass::INK_CLEAR,
            alpha(hsv(matiz + k as f32 * 0.18, 0.75, 1.0), 0.55 - 0.15 * k as f32), s(1.4), r.min(h * 0.5) + e);
    }
    // A linha de luz no meio enquanto vira.
    if vira < 0.98 {
        list.glow(x + w * 0.5, y + h * 0.5, w * 0.55, s(3.0) + h * 0.1, alpha(glass::WHITE, 0.6 * (1.0 - vira).min(1.0)));
    }
    // O reflexo diagonal.
    let p = entre(t, 0.9, 1.9);
    if p > 0.0 && p < 1.0 && vira > 0.95 {
        let bx = x + (w + s(80.0)) * p - s(40.0);
        for j in 0..6 {
            let f = j as f32 / 5.0;
            list.glow(bx + f * s(22.0), y + h * (1.0 - f), s(10.0), s(10.0), alpha(glass::WHITE, 0.16 * (p * std::f32::consts::PI).sin()));
        }
    }
    if vira > 0.85 {
        let a = liso((vira - 0.85) / 0.15);
        let di = s(62.0);
        let ix = x + s(14.0);
        let iy = y + (h - di) * 0.5;
        list.bordered(ix - s(3.0), iy - s(3.0), di + s(6.0), di + s(6.0), glass::INK_CLEAR, alpha(hsv(matiz + 0.25, 0.7, 1.0), 0.9 * a), s(2.0), (di + s(6.0)) * 0.5);
        if icon >= 0 {
            icone(list, ix, iy, di, icon, di * 0.5, a);
        } else {
            art(list, 0, [ix + di * 0.2, iy + di * 0.2, di * 0.6, di * 0.6], a);
        }
        let tx = ix + di + s(16.0);
        let pt = [liso(entre(t, 0.6, 1.0)), liso(entre(t, 0.68, 1.08)), liso(entre(t, 0.76, 1.16))];
        let some = 1.0 - liso(entre(t, fim - 0.75, fim - 0.5));
        let clip = [x, y, x + w - s(10.0), y + h];
        bloco_de_texto(list, atlas, fonts, earned, tx, y + (h - s(54.0)) * 0.5, w - (tx - x) - s(56.0), clip,
            [pt[0] * some * a, pt[1] * some * a, pt[2] * some * a], hsv(matiz + 0.1, 0.45, 1.0), scale);
        selo(list, atlas, fonts, earned, x + w - s(12.0), y + s(10.0), entre(t, 1.0, 1.45) * some, rgb(0x107c10), scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_estilo_tem_a_sua_chave_e_volta_por_ela() {
        let mut chaves = std::collections::HashSet::new();
        for e in Estilo::TODOS {
            assert!(chaves.insert(e.chave()), "chave repetida: {}", e.chave());
            assert_eq!(Estilo::de_chave(e.chave()), e);
            assert!(!e.nome().is_empty() && !e.frase().is_empty() && e.duracao() > 3.0);
        }
        // A preferência de quem já escolheu continua valendo, e a desconhecida cai na de fábrica.
        assert_eq!(Estilo::de_chave("rune-neon"), Estilo::RuneNeon);
        assert_eq!(Estilo::de_chave("nao-existe"), Estilo::Gota);
    }

    /// Comprime `notification-art.png` (o do `scripts/prancha-notificacoes.py`).
    #[test]
    #[ignore = "grava assets/notifications/notification-art.bc7"]
    fn grava_a_prancha_das_notificacoes() {
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/notifications");
        let (w, h) = crate::achievement_overlay::PRANCHA;
        crate::covers::init_com();
        let img = crate::covers::decode_to_rgba(&std::fs::read(pasta.join("notification-art.png")).unwrap(), w, h).unwrap();
        // A mistura da placa pede a cor já multiplicada pela transparência.
        let pixels: Vec<u8> = img.chunks_exact(4).flat_map(|p| {
            let a = p[3] as u32;
            [((p[0] as u32 * a + 127) / 255) as u8, ((p[1] as u32 * a + 127) / 255) as u8, ((p[2] as u32 * a + 127) / 255) as u8, p[3]]
        }).collect();
        let bc7 = crate::bc7::encode(&pixels, w as usize, h as usize);
        assert_eq!(bc7.len(), (w * h) as usize);
        println!("psnr {:.1} dB", crate::bc7::psnr(&pixels, &crate::bc7::decode(&bc7, w as usize, h as usize)));
        std::fs::write(pasta.join("notification-art.bc7"), bc7).unwrap();
    }
}
