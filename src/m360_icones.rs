//! Os desenhos dos blocos do Metro, feitos por conta: formas simples somadas e recortadas,
//! no tamanho certo da tela. Nenhuma imagem do console entra aqui.
//!
//! Cada desenho mora numa caixa de `CAIXA` unidades da régua de 1280×720. As medidas (tamanho,
//! traço, lugar) seguem as do console; o contorno é nosso.

use crate::ps5ish_folha::Peca;

/// O lado da caixa, na régua de 1280×720.
pub(crate) const CAIXA: f32 = 72.0;
/// O quase branco dos desenhos e das legendas do console.
pub(crate) const CLARO: u8 = 237;

/// Os desenhos daqui, na ordem em que entram na folha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum D {
    Disco, Pino, Relogio, Controle, Apps, Perfil, Conta, Console, Lista, Cadeado, Familia, Desligar, Pessoa, Feed, Sacola, Entrar, Lupa,
    Pincel, Tela, Baixar, Som, Carta, Pontos, Seta,
    /// O controle do cartão dos jogos, em cinza no papel claro.
    ControleCinza,
}
pub(crate) const TODOS: [D; 25] = [
    D::Disco, D::Pino, D::Relogio, D::Controle, D::Apps, D::Perfil, D::Conta, D::Console, D::Lista, D::Cadeado, D::Familia, D::Desligar, D::Pessoa, D::Feed,
    D::Sacola, D::Entrar, D::Lupa, D::Pincel, D::Tela, D::Baixar, D::Som, D::Carta, D::Pontos, D::Seta, D::ControleCinza,
];

type P = (f32, f32);

/// Uma forma: a distância até a borda dela, negativa por dentro.
enum Forma {
    Disco(P, f32),
    /// O retângulo de um canto ao outro, com os cantos arredondados.
    Caixa(P, P, f32),
    /// O contorno fechado, engordado em `raio` (que arredonda as pontas).
    Contorno(Vec<P>, f32),
    /// Uma linha grossa de pontas redondas: do ponto ao ponto, com meia espessura.
    Traco(P, P, f32),
    /// Um pedaço de anel de pontas redondas: o centro, o raio do meio, a meia espessura e a
    /// metade da abertura de cima, em radianos.
    Anel(P, f32, f32, f32),
    /// Uma engrenagem: o centro, o raio do vale e o da ponta dos dentes, e quantos são.
    Engrenagem(P, f32, f32, f32),
}
use Forma::*;

/// Soma, ou recorta com uma folga em volta.
enum Passo { Mais(Forma), Menos(Forma), Folga(Forma, f32) }
use Passo::*;

fn ao_traco((x, y): P, (ax, ay): P, (bx, by): P) -> f32 {
    let (dx, dy, px, py) = (bx - ax, by - ay, x - ax, y - ay);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (px - dx * t).hypot(py - dy * t)
}

impl Forma {
    fn longe(&self, p: P) -> f32 {
        let (x, y) = p;
        match self {
            Disco(c, r) => (x - c.0).hypot(y - c.1) - r,
            Caixa(a, b, r) => {
                let (mx, my) = ((b.0 - a.0) * 0.5 - r, (b.1 - a.1) * 0.5 - r);
                let (dx, dy) = ((x - (a.0 + b.0) * 0.5).abs() - mx, (y - (a.1 + b.1) * 0.5).abs() - my);
                dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
            }
            Contorno(v, r) => {
                let (mut d, mut dentro) = (f32::MAX, false);
                for k in 0..v.len() {
                    let (a, b) = (v[k], v[(k + 1) % v.len()]);
                    d = d.min(ao_traco(p, a, b));
                    if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { dentro = !dentro; }
                }
                (if dentro { -d } else { d }) - r
            }
            Traco(a, b, m) => ao_traco(p, *a, *b) - m,
            Anel(c, r, m, abre) => {
                let (dx, dy) = ((x - c.0).abs(), y - c.1);
                if *abre > 0.0 && dx.atan2(-dy) < *abre {
                    (dx - r * abre.sin()).hypot(dy + r * abre.cos()) - m
                } else { (dx.hypot(dy) - r).abs() - m }
            }
            Engrenagem(c, vale, ponta, n) => {
                let (dx, dy) = (x - c.0, y - c.1);
                let onda = (dy.atan2(dx) * n).cos();
                let r = vale + (ponta - vale) * (onda * 2.2 + 0.5).clamp(0.0, 1.0);
                dx.hypot(dy) - r
            }
        }
    }
}

const PESSOA: [P; 5] = [(17.8, 35.3), (41.9, 27.6), (42.9, 53.0), (30.6, 53.0), (17.8, 35.9)];

/// A mesma pessoa inclinada do amigo, da conta e do entrar: a cabeça e o tronco que afina.
fn pessoa(v: &mut Vec<Passo>) {
    v.push(Mais(Disco((27.0, 19.8), 7.2)));
    v.push(Mais(Contorno(PESSOA.to_vec(), 1.6)));
}

fn passos(d: D) -> Vec<Passo> {
    let mut v = Vec::with_capacity(8);
    match d {
        D::Disco => v.extend([Mais(Disco((36.0, 36.0), 19.9)), Menos(Disco((36.0, 36.0), 7.3)), Mais(Disco((36.0, 36.0), 3.3))]),
        D::Pino => {
            const CABECA: [P; 14] = [
                (43.0, 14.0), (57.4, 27.4), (55.6, 29.2), (49.8, 30.8), (40.4, 41.0), (40.6, 47.0), (38.0, 53.0), (36.6, 53.2), (18.6, 34.6),
                (18.6, 33.4), (24.4, 31.4), (29.8, 31.8), (40.6, 21.2), (41.0, 17.0),
            ];
            const PONTA: [P; 4] = [(26.0, 41.6), (29.4, 45.0), (14.4, 57.2), (13.8, 56.8)];
            v.extend([Mais(Contorno(CABECA.to_vec(), 0.4)), Mais(Contorno(PONTA.to_vec(), 0.3))]);
        }
        D::Relogio => v.extend([Mais(Anel((36.1, 36.0), 18.0, 2.25, 0.0)), Mais(Traco((36.1, 25.6), (36.1, 36.0), 2.1)), Mais(Traco((36.1, 36.0), (45.0, 36.0), 2.1))]),
        D::Controle | D::ControleCinza => {
            const C: [P; 24] = [
                (24.0, 21.6), (27.2, 21.6), (29.6, 23.4), (32.0, 24.0), (39.7, 24.0), (42.1, 23.4), (44.5, 21.6), (47.7, 21.6), (50.6, 23.2), (54.2, 32.6), (56.4, 43.2),
                (56.6, 47.6), (55.4, 48.9), (53.4, 49.0), (50.4, 47.2), (45.4, 42.4), (41.2, 41.0), (30.5, 41.0), (26.3, 42.4), (21.3, 47.2), (18.3, 49.0), (16.3, 48.9), (15.1, 47.6), (17.5, 32.6),
            ];
            v.extend([Mais(Contorno(C.to_vec(), 1.3)), Mais(Contorno(vec![(24.0, 21.6), (21.1, 23.2), (17.5, 32.6), (30.0, 34.0)], 1.3)), Mais(Contorno(vec![(15.1, 47.6), (15.3, 43.2), (17.5, 32.6), (26.0, 40.0)], 1.3)),
                Menos(Disco((35.9, 29.8), 2.9))]);
        }
        D::Apps => v.extend([Mais(Caixa((12.8, 24.0), (42.0, 48.7), 0.4)), Mais(Caixa((44.8, 24.0), (59.4, 35.2), 0.4)), Mais(Caixa((44.8, 37.3), (59.4, 48.7), 0.4))]),
        D::Perfil => v.extend([Mais(Caixa((17.3, 13.7), (55.0, 58.6), 2.0)), Menos(Caixa((20.3, 17.0), (51.8, 46.0), 0.0)), Mais(Disco((36.2, 25.6), 3.8)),
            Mais(Contorno(vec![(29.6, 31.6), (42.8, 31.6), (39.4, 42.9), (33.0, 42.9)], 1.0))]),
        D::Conta => {
            pessoa(&mut v);
            v.extend([Folga(Engrenagem((46.9, 49.7), 7.4, 9.8, 9.0), 1.7), Mais(Engrenagem((46.9, 49.7), 7.4, 9.8, 9.0)), Menos(Disco((46.9, 49.7), 4.4)), Mais(Disco((46.9, 49.7), 2.0))]);
        }
        D::Console => v.extend([Mais(Contorno(vec![(29.6, 14.2), (42.4, 14.2), (40.8, 39.6), (42.4, 57.3), (29.6, 57.3), (31.2, 39.6)], 1.0)), Menos(Disco((36.0, 42.6), 3.3))]),
        D::Lista => for y in [24.0, 35.0, 46.0] {
            v.extend([Mais(Disco((17.3, y), 2.8)), Mais(Caixa((23.0, y - 1.75), (57.5, y + 1.75), 1.0))]);
        },
        D::Cadeado => v.extend([Mais(Caixa((24.2, 15.8), (47.9, 44.0), 8.4)), Menos(Caixa((29.4, 21.3), (42.3, 32.5), 3.6)), Mais(Caixa((21.0, 32.4), (50.5, 56.0), 2.0))]),
        D::Familia => v.extend([
            Mais(Disco((27.1, 21.4), 7.9)), Mais(Contorno(vec![(16.9, 36.6), (38.4, 30.4), (44.0, 57.0), (30.4, 57.0)], 1.5)),
            Folga(Disco((43.2, 32.7), 5.3), 1.8), Folga(Contorno(vec![(36.5, 43.0), (54.8, 38.4), (54.8, 57.4), (45.8, 57.4)], 1.5), 1.8),
            Mais(Disco((43.2, 32.7), 5.3)), Mais(Contorno(vec![(36.5, 43.0), (54.8, 38.4), (54.8, 57.4), (45.8, 57.4)], 1.5))]),
        D::Desligar => v.extend([Mais(Anel((35.9, 38.4), 19.0, 2.3, 0.48)), Mais(Traco((35.9, 15.5), (35.9, 37.4), 2.25))]),
        D::Pessoa => pessoa(&mut v),
        D::Feed => {
            // Duas pessoas e o que cada uma diz: uma foto e um texto.
            for (x, y) in [(0.0, 0.0), (26.4, 22.4)] {
                v.extend([Mais(Disco((23.6 + x, 19.0 + y), 5.0)), Mais(Contorno([(16.4, 28.6), (20.0, 25.9), (28.4, 25.9), (32.0, 28.6), (32.0, 35.6), (15.6, 35.6)].map(|p: P| (p.0 + x, p.1 + y)).to_vec(), 0.9)),
                    Menos(Traco((18.6 + x, 31.6 + y), (18.6 + x, 37.0 + y), 0.5)), Menos(Traco((29.4 + x, 31.6 + y), (29.4 + x, 37.0 + y), 0.5))]);
            }
            v.extend([Mais(Caixa((37.4, 16.8), (60.0, 33.6), 0.6)), Mais(Contorno(vec![(35.0, 25.0), (38.0, 22.6), (38.0, 27.4)], 0.2)),
                Menos(Contorno(vec![(41.6, 28.6), (45.6, 24.4), (48.0, 23.0), (51.6, 25.0), (55.4, 28.6)], 0.5)),
                Mais(Caixa((13.4, 39.6), (37.0, 56.6), 0.6)), Mais(Contorno(vec![(39.0, 48.0), (36.4, 45.6), (36.4, 50.4)], 0.2)), Menos(Traco((17.0, 45.4), (33.8, 45.4), 0.6)), Menos(Traco((17.0, 50.8), (33.8, 50.8), 0.6))]);
        }
        D::Sacola => v.extend([
            Mais(Caixa((24.0, 11.4), (35.4, 32.0), 5.6)), Menos(Caixa((25.1, 12.5), (34.3, 32.0), 4.6)),
            Mais(Caixa((31.8, 10.2), (44.2, 32.0), 6.1)), Menos(Caixa((32.9, 11.3), (43.1, 32.0), 5.1)), Mais(Traco((34.9, 17.2), (34.9, 24.0), 0.55)),
            Mais(Contorno(vec![(20.4, 23.4), (53.2, 23.4), (54.8, 59.4), (18.6, 60.6)], 1.2))]),
        D::Entrar => {
            pessoa(&mut v);
            v.extend([Folga(Disco((46.9, 49.4), 10.4), 2.0), Mais(Disco((46.9, 49.4), 10.4)), Menos(Disco((46.9, 49.4), 6.6)),
                Mais(Traco((43.0, 49.4), (50.4, 49.4), 0.8)), Mais(Traco((47.6, 46.4), (50.6, 49.4), 0.8)), Mais(Traco((47.6, 52.4), (50.6, 49.4), 0.8))]);
        }
        D::Lupa => v.extend([Mais(Anel((42.6, 30.0), 16.2, 2.9, 0.0)), Mais(Traco((30.4, 43.0), (15.6, 57.0), 4.4)), Menos(Disco((42.6, 30.0), 13.3))]),
        /* os que o console não tem, no mesmo traço */
        D::Pincel => v.extend([Mais(Disco((36.0, 36.0), 20.0)), Menos(Disco((46.0, 47.0), 6.4)), Menos(Contorno(vec![(46.0, 47.0), (62.0, 44.0), (56.0, 62.0)], 2.0)),
            Menos(Disco((25.0, 33.0), 3.4)), Menos(Disco((33.0, 24.0), 3.4)), Menos(Disco((44.6, 26.4), 3.4)), Menos(Disco((27.6, 44.6), 3.4))]),
        D::Tela => v.extend([Mais(Caixa((13.0, 17.0), (59.0, 48.0), 2.0)), Menos(Caixa((16.4, 20.4), (55.6, 44.6), 0.0)), Mais(Caixa((32.6, 47.0), (39.4, 53.0), 0.0)), Mais(Caixa((25.0, 52.0), (47.0, 55.4), 0.8))]),
        D::Baixar => v.extend([Mais(Traco((36.0, 17.0), (36.0, 41.0), 2.4)), Mais(Traco((26.0, 32.6), (36.0, 42.6), 2.4)), Mais(Traco((46.0, 32.6), (36.0, 42.6), 2.4)), Mais(Traco((18.0, 54.0), (54.0, 54.0), 2.4))]),
        D::Som => v.extend([
            Mais(Anel((30.0, 36.0), 14.0, 2.0, 0.0)), Mais(Anel((30.0, 36.0), 22.0, 2.0, 0.0)), Menos(Caixa((0.0, 0.0), (37.0, 72.0), 0.0)),
            Menos(Contorno(vec![(30.0, 36.0), (70.0, -4.0), (30.0, -4.0)], 0.0)), Menos(Contorno(vec![(30.0, 36.0), (70.0, 76.0), (30.0, 76.0)], 0.0)),
            Mais(Contorno(vec![(17.0, 30.0), (24.0, 30.0), (33.0, 21.0), (33.0, 51.0), (24.0, 42.0), (17.0, 42.0)], 1.4))]),
        D::Carta => v.extend([Mais(Caixa((10.0, 18.0), (62.0, 55.0), 0.6)), Menos(Traco((9.0, 21.0), (36.0, 39.6), 1.9)), Menos(Traco((63.0, 21.0), (36.0, 39.6), 1.9))]),
        D::Seta => v.push(Mais(Contorno(vec![(14.4, 19.6), (36.0, 40.4), (57.6, 19.6), (57.6, 31.0), (36.0, 53.0), (14.4, 31.0)], 0.4))),
        D::Pontos => v.extend([Mais(Disco((36.0, 36.0), 26.0)), Menos(Anel((36.0, 36.0), 13.6, 3.0, 0.0)), Mais(Contorno(vec![(38.0, 36.0), (48.4, 23.4), (49.2, 35.8)], 0.0)), Menos(Traco((38.0, 37.4), (49.0, 37.4), 2.6)), Menos(Traco((47.2, 38.0), (47.2, 44.0), 2.4))]),
    }
    v
}

/// Quanto de cada pixel o desenho cobre, de 0 a 1. `lado`: o da caixa, em pixels.
fn cobertura(passos: &[Passo], p: P, por_pixel: f32) -> f32 {
    let cheio = |d: f32| (0.5 - d / por_pixel).clamp(0.0, 1.0);
    passos.iter().fold(0.0f32, |c, passo| match passo {
        Mais(f) => c.max(cheio(f.longe(p))),
        Menos(f) => c.min(1.0 - cheio(f.longe(p))),
        Folga(f, g) => c.min(1.0 - cheio(f.longe(p) - g)),
    })
}

/// O desenho num quadrado de `lado` pixels, em BGRA já multiplicado pelo alfa.
pub(crate) fn desenhar(d: D, lado: u32) -> Peca {
    let passos = passos(d);
    let u = CAIXA / lado.max(1) as f32;
    let tom = if d == D::ControleCinza { 106.0 } else { CLARO as f32 };
    let mut px = Vec::with_capacity((lado * lado * 4) as usize);
    for y in 0..lado {
        for x in 0..lado {
            let a = cobertura(&passos, ((x as f32 + 0.5) * u, (y as f32 + 0.5) * u), u);
            let c = (a * tom).round() as u8;
            px.extend([c, c, c, (a * 255.0).round() as u8]);
        }
    }
    Peca { w: lado, h: lado, px }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_desenho_tem_tinta_e_cabe_na_caixa() {
        for (k, &d) in TODOS.iter().enumerate() {
            assert_eq!(d as usize, k, "{d:?} fora da ordem");
            let p = desenhar(d, 108);
            assert_eq!(p.px.len(), 108 * 108 * 4);
            let tinta = p.px.chunks(4).filter(|c| c[3] > 128).count();
            assert!(tinta > 700 && tinta < 108 * 108 / 2, "{d:?}: {tinta}");
            assert!(p.px.chunks(4).all(|c| c[0] <= c[3]), "{d:?}: cor acima do alfa");
            // A borda da caixa fica vazia: a filtragem não puxa o vizinho da folha.
            for n in 0..108 { for (x, y) in [(n, 0), (n, 107), (0, n), (107, n)] { assert_eq!(p.px[(y * 108 + x) * 4 + 3], 0, "{d:?} encosta na borda"); } }
        }
    }
}
