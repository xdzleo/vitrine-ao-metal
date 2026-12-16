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
}

impl Tema {
    pub const TODOS: [Tema; 2] = [Tema::Tungsten, Tema::Ps5ish];

    /// O nome em `preferencias.txt` ("tema=ps5ish").
    pub fn chave(self) -> &'static str {
        match self {
            Tema::Tungsten => "tungsten",
            Tema::Ps5ish => "ps5ish",
        }
    }

    pub fn de_chave(chave: &str) -> Tema {
        Tema::TODOS.into_iter().find(|t| t.chave() == chave).unwrap_or_default()
    }

    pub fn nome(self) -> &'static str {
        match self {
            Tema::Tungsten => "Tungsten",
            Tema::Ps5ish => "PS5ish",
        }
    }

    pub fn frase(self) -> &'static str {
        match self {
            Tema::Tungsten => "A dash original: grafite, a brasa no foco e a prateleira de capas.",
            Tema::Ps5ish => "A fileira de jogos no alto e a arte na tela inteira. Do tema de davidkgriggs para o Playnite.",
        }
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
    ATUAL.with(|t| t.set(tema));
}

/// A cor da casa traduzida para o tema. Estado (verde, amarelo, vermelho) e marcas de fora
/// passam como estão; só o grafite e a brasa mudam.
pub fn cor(tema: Tema, c: Color) -> Color {
    if tema == Tema::Tungsten {
        return c;
    }
    let (r, g, b) = (c[0], c[1], c[2]);
    let alto = r.max(g).max(b);
    let baixo = r.min(g).min(b);
    let croma = alto - baixo;
    /* A BRASA, o morno e a tinta são o mesmo laranja em três forças: o foco vira a chapa
     * branca com a letra escura, e o aberto sem foco vira cinza. */
    if r == alto && b == baixo && croma > 0.6 * alto {
        let matiz = (g - b) / croma * 60.0;
        if (10.0..42.0).contains(&matiz) {
            const PASSOS: [(f32, f32); 4] = [(0.0, 0.10), (0.12, 0.157), (0.30, 0.26), (1.0, 0.949)];
            let i = PASSOS.windows(2).position(|p| alto <= p[1].0).unwrap_or(2);
            let (a, z) = (PASSOS[i], PASSOS[i + 1]);
            let v = a.1 + (z.1 - a.1) * (alto - a.0) / (z.0 - a.0);
            return [v, v, (v * 1.01).min(1.0), c[3]];
        }
    }
    /* O GRAFITE QUENTE vira o azul quase preto do tema. Quanto mais claro, mais neutro. */
    if croma <= 0.075 && r >= g && g >= b {
        let v = (r + g + b) / 3.0;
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
    fn a_chave_volta_para_o_mesmo_tema() {
        for t in Tema::TODOS {
            assert_eq!(Tema::de_chave(t.chave()), t);
        }
        assert_eq!(Tema::de_chave(""), Tema::Tungsten);
        assert_eq!(Tema::de_chave("um-tema-que-saiu"), Tema::Tungsten);
    }

    #[test]
    fn no_ps5ish_o_foco_fica_branco_com_a_letra_escura_e_o_estado_nao_muda() {
        let t = Tema::Ps5ish;
        let clara = |c: Color| (c[0] + c[1] + c[2]) / 3.0;
        assert!(clara(cor(t, glass::BRASA)) > 0.9);
        assert!(clara(cor(t, glass::TINTA)) < 0.2);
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
