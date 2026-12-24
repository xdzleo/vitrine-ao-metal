//! Os temas: cada um é outra dash, e não outra cor da mesma.
//!
//! O tema decide três coisas: quem desenha e como se anda no Início, na Biblioteca e na ficha
//! (o `ps5ish.rs` tem as telas dele), e a paleta das telas que todos dividem (Configurações,
//! Downloads, amigos, menu rápido). Essas pedem as cores de `glass.rs`, e `cor` as traduz no
//! último passo, quando o retângulo entra na lista: uma tela nova já nasce em todos os temas.

use crate::theme::Color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tema {
    #[default]
    Tungsten,
    /// A dash do PS5ish, de davidkgriggs (MIT), refeita aqui. Ver `ps5ish.rs`.
    Ps5ish,
    /// A dash do Xbox Series X|S, desenhada aqui do zero. Ver `xboxish.rs`.
    Xbox,
    /// A dash do Xbox 360 na fase Metro (2011), do DashX360 de zivvoz, refeita aqui. Ver `x360.rs`.
    Xbox360,
    /// A primeira dash do Xbox 360, a das lâminas (2005), também do DashX360. Ver `blades.rs`.
    Blades,
}

impl Tema {
    pub const TODOS: [Tema; 5] = [Tema::Tungsten, Tema::Ps5ish, Tema::Xbox, Tema::Xbox360, Tema::Blades];

    /// As telas divididas (Configurações, Downloads, amigos) saem no jeito do Xbox: a letra
    /// Segoe UI, o canto curto e o foco como chapa cinza de borda verde.
    pub fn estilo_xbox(self) -> bool {
        matches!(self, Tema::Xbox | Tema::Xbox360 | Tema::Blades)
    }

    /// As duas dashes do Xbox 360, que dividem o pacote do DashX360 e o verde do foco.
    pub fn do_360(self) -> bool {
        matches!(self, Tema::Xbox360 | Tema::Blades)
    }

    /// O nome em `preferencias.txt` ("tema=ps5ish").
    pub fn chave(self) -> &'static str {
        match self {
            Tema::Tungsten => "tungsten",
            Tema::Ps5ish => "ps5ish",
            Tema::Xbox => "xbox",
            Tema::Xbox360 => "xbox360",
            Tema::Blades => "blades",
        }
    }

    pub fn de_chave(chave: &str) -> Tema {
        Tema::TODOS.into_iter().find(|t| t.chave() == chave).unwrap_or_default()
    }

    pub fn nome(self) -> &'static str {
        match self {
            Tema::Tungsten => "Matrix",
            Tema::Ps5ish => "PS5ish",
            Tema::Xbox => "Xbox Series",
            Tema::Xbox360 => "Xbox 360 Metro",
            Tema::Blades => "Xbox 360 Blades",
        }
    }

    pub fn frase(self) -> &'static str {
        match self {
            Tema::Tungsten => "O tema da casa: preto esverdeado, a luz verde no foco e a prateleira de capas.",
            Tema::Ps5ish => "A tela do PS5 de hoje: boas-vindas, centro de controle, troféus e ajustes. Artes do tema de davidkgriggs para o Playnite.",
            Tema::Xbox => "A dash do Xbox Series X|S: os jogos embaixo da arte, e o guia do botão Xbox.",
            Tema::Xbox360 => "Os blocos e as abas do Xbox 360 de 2012. Do DashX360, de zivvoz.",
            Tema::Blades => "As lâminas do primeiro Xbox 360, de 2005. Do DashX360, de zivvoz.",
        }
    }
}

/// O vídeo atrás do jogo em destaque no PS5ish e no Xbox: as duas opções do tema original
/// (`MicroVideoBackgrounds` e `TrailerVideoBackgrounds`), desligadas de fábrica como lá.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoFundo {
    #[default]
    Nenhum,
    /// O micro trailer da Steam: alguns segundos, mudo, em laço.
    Micro,
    /// O trailer inteiro, com os botões de parar e de som na página do jogo.
    Trailer,
}

impl VideoFundo {
    /// O nome em `preferencias.txt` ("ps5_video=micro").
    pub fn chave(self) -> &'static str {
        match self {
            VideoFundo::Nenhum => "",
            VideoFundo::Micro => "micro",
            VideoFundo::Trailer => "trailer",
        }
    }
    pub fn de_chave(chave: &str) -> VideoFundo {
        [VideoFundo::Micro, VideoFundo::Trailer].into_iter().find(|v| v.chave() == chave).unwrap_or_default()
    }
}

thread_local! {
    static ATUAL: std::cell::Cell<Tema> = const { std::cell::Cell::new(Tema::Tungsten) };
}

/// O tema do quadro. Quem só tem a geometria (a grade da Biblioteca) pergunta aqui.
pub fn atual() -> Tema {
    ATUAL.with(std::cell::Cell::get)
}

pub fn usar(tema: Tema) {
    if atual() != tema {
        crate::ponteiro::usar_tema(tema);
    }
    ATUAL.with(|t| t.set(tema));
    NO_XBOX.store(tema == Tema::Xbox, std::sync::atomic::Ordering::Relaxed);
    NO_MATRIX.store(tema == Tema::Tungsten, std::sync::atomic::Ordering::Relaxed);
}

/// O tema Xbox está valendo, para as janelas próprias (o teclado e a barra por cima de outros
/// programas), que se pintam pelo GDI.
static NO_XBOX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn no_xbox() -> bool { NO_XBOX.load(std::sync::atomic::Ordering::Relaxed) }
/// O mesmo para o Matrix.
static NO_MATRIX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn no_matrix() -> bool { NO_MATRIX.load(std::sync::atomic::Ordering::Relaxed) }

/// A cor da casa traduzida para o tema. Estado (verde, amarelo, vermelho) e marcas de fora
/// passam como estão; só o grafite e a brasa mudam.
#[cfg(test)]
pub fn cor(tema: Tema, c: Color) -> Color {
    cor_de(tema, c, false)
}

/// A cor é da família da brasa (o laranja do foco, em qualquer força)?
pub fn da_brasa(c: Color) -> bool {
    let (alto, baixo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let croma = alto - baixo;
    c[0] == alto && c[2] == baixo && croma > 0.6 * alto && (10.0..42.0).contains(&((c[1] - c[2]) / croma * 60.0))
}

/// A cor da casa traduzida para o tema. `letra`: a cor é de um texto ou ícone, e não de uma chapa (no Xbox a chapa do foco é
/// verde-escura com a letra branca, e o verde da chapa não se lê como letra no fundo escuro).
pub fn cor_de(tema: Tema, c: Color, letra: bool) -> Color {
    if tema == Tema::Tungsten {
        return c;
    }
    let (r, g, b) = (c[0], c[1], c[2]);
    let alto = r.max(g).max(b);
    let baixo = r.min(g).min(b);
    let croma = alto - baixo;
    /* A BRASA, o morno e a tinta são o mesmo laranja em três forças: o foco, o que está
     * aberto sem foco e a letra por cima do foco. */
    if da_brasa(c) {
        if tema.estilo_xbox() {
            // A letra escura de cima da brasa vira branca; a brasa, verde. O do 360 é o
            // `MetroGreenBrush` do DashX360 (#028D02).
            const CINZA: [f32; 3] = [0.24, 0.24, 0.24];
            let verde: [f32; 3] = if tema.do_360() { [0.008, 0.553, 0.008] } else { [0.063, 0.486, 0.063] };
            // A tinta em traço (a bolinha de escolha em cima do foco) também é branca.
            let v = if !letra && (0.10..0.12).contains(&alto) {
                [1.0; 3]
            } else if letra {
                if alto < 0.2 { [1.0; 3] } else { [0.46, 0.83, 0.40] }
            } else {
                let p = ((alto - 0.30) / 0.70).clamp(0.0, 1.0);
                let escuro = (0.4 + alto * 2.0).min(1.0);
                std::array::from_fn(|k| CINZA[k] * escuro + (verde[k] - CINZA[k] * escuro) * p)
            };
            return [v[0], v[1], v[2], c[3]];
        }
        /* No PS5 o foco é a moldura (`QuadList::push`), e a letra é sempre branca. O que sobra
         * da brasa é o pequeno que está ligado ou andando (a chave, a barra, a etiqueta): o
         * azul do console. */
        const CINZA: [f32; 3] = [0.25, 0.26, 0.28];
        const AZUL: [f32; 3] = [0.13, 0.49, 0.92];
        let v = if letra || (0.10..0.12).contains(&alto) {
            [1.0; 3]
        } else {
            let p = ((alto - 0.30) / 0.70).clamp(0.0, 1.0);
            let escuro = (0.4 + alto * 2.0).min(1.0);
            std::array::from_fn(|k| CINZA[k] * escuro + (AZUL[k] - CINZA[k] * escuro) * p)
        };
        return [v[0], v[1], v[2], c[3]];
    }
    /* O GRAFITE QUENTE vira o azul quase preto do tema. Quanto mais claro, mais neutro. */
    if croma <= 0.075 && r >= g && g >= b {
        let v = (r + g + b) / 3.0;
        // No Xbox, cinza sem matiz, um degrau mais claro nas chapas escuras.
        if tema.estilo_xbox() {
            let v = (v + 0.06 * (1.0 - v) * (1.0 - v)).min(1.0);
            return [v, v, v, c[3]];
        }
        let frio = (1.0 - v) * (1.0 - v) * 0.16;
        return [v * (1.0 - frio), v, (v * (1.0 + frio * 2.4)).min(1.0), c[3]];
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass;

    #[test]
    fn no_xbox_o_foco_e_verde_com_a_letra_branca_e_o_estado_nao_muda() {
        let t = Tema::Xbox;
        let chapa = cor(t, glass::BRASA);
        assert!(chapa[1] > 0.4 && chapa[0] < 0.1 && chapa[2] < 0.1, "{chapa:?}");
        assert_eq!(cor_de(t, glass::TINTA, true), [1.0; 4]);
        let letra = cor_de(t, glass::BRASA, true);
        assert!(letra[1] > 0.75 && letra[1] > letra[0] + 0.3, "{letra:?}");
        let morno = cor(t, glass::MORNO);
        assert!(morno[0] == morno[1] && morno[1] == morno[2] && morno[0] > 0.18, "{morno:?}");
        for c in [0x6fca8a, 0xf2c84b, 0xff6f5c, 0x25d366, 0x5865f2] {
            assert_eq!(cor(t, crate::theme::rgb(c)), crate::theme::rgb(c), "{c:06x}");
        }
        let fundo = cor(t, glass::INK);
        assert!(fundo[0] == fundo[2] && fundo[0] < 0.13, "{fundo:?}");
    }

    #[test]
    fn no_360_o_foco_e_o_verde_da_metro_e_o_cinza_nao_tem_matiz() {
        for t in [Tema::Xbox360, Tema::Blades] {
        let chapa = cor(t, glass::BRASA);
        assert!(chapa[0] < 0.02 && (chapa[1] - 0.553).abs() < 0.01 && chapa[2] < 0.02, "{chapa:?}");
        assert_eq!(cor_de(t, glass::TINTA, true), [1.0; 4]);
        assert!(cor_de(t, glass::BRASA, true)[1] > 0.75);
        let fundo = cor(t, glass::INK);
        assert!(fundo[0] == fundo[1] && fundo[1] == fundo[2], "{fundo:?}");
        for c in [0x6fca8a, 0xf2c84b, 0xff6f5c, 0x25d366, 0x5865f2] {
            assert_eq!(cor(t, crate::theme::rgb(c)), crate::theme::rgb(c), "{c:06x}");
        }
        assert!(t.estilo_xbox());
        }
        assert!(Tema::Xbox.estilo_xbox() && !Tema::Ps5ish.estilo_xbox() && !Tema::Tungsten.estilo_xbox());
    }

    #[test]
    fn a_chave_volta_para_o_mesmo_tema() {
        for t in Tema::TODOS {
            assert_eq!(Tema::de_chave(t.chave()), t);
        }
        assert_eq!(Tema::de_chave(""), Tema::Tungsten);
        assert_eq!(Tema::de_chave("um-tema-que-saiu"), Tema::Tungsten);
    }

    #[test]
    fn no_ps5ish_a_letra_e_branca_o_ligado_e_azul_e_o_estado_nao_muda() {
        let t = Tema::Ps5ish;
        let clara = |c: Color| (c[0] + c[1] + c[2]) / 3.0;
        let ligado = cor(t, glass::BRASA);
        assert!(ligado[2] > 0.85 && ligado[0] < 0.2, "{ligado:?}");
        assert_eq!(cor_de(t, glass::TINTA, true), [1.0; 4]);
        assert_eq!(cor_de(t, glass::BRASA, true), [1.0; 4]);
        assert!((0.15..0.35).contains(&clara(cor(t, glass::MORNO))));
        for c in [0x6fca8a, 0xf2c84b, 0xff6f5c, 0x25d366, 0x5865f2] {
            assert_eq!(cor(t, crate::theme::rgb(c)), crate::theme::rgb(c), "{c:06x}");
        }
        let fundo = cor(t, glass::INK);
        assert!(fundo[2] > fundo[0] && clara(fundo) < 0.08, "{fundo:?}");
        assert_eq!(cor(Tema::Tungsten, glass::BRASA), glass::BRASA);
        // Entre o morno e a brasa (a chapa esquentando) não há salto para trás.
        let mut antes = 0.0;
        for k in 0..=20 {
            let v = clara(cor(t, crate::motion::mix_color(glass::MORNO, glass::BRASA, k as f32 / 20.0)));
            assert!(v >= antes, "{k}: {v} < {antes}");
            antes = v;
        }
    }
}
