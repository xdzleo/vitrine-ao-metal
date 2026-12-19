//! A capa feita de uma arte horizontal.
//!
//! O DEFEITO: jogo antigo na Steam não tem arte em retrato. A loja então gera uma: o
//! cabeçalho horizontal no alto e, embaixo dele, a última fileira de pixels esticada e
//! escurecida até o pé. Na grade isso vira uma faixa de arte em cima de um borrão de
//! listras. Quando nem isso existe, a Vitrine pegava o cabeçalho de 460 por 215 e
//! esticava para 512 por 768, o que achata tudo.
//!
//! A SAÍDA, como a capa de um console faz com arte que não é dela: a própria arte,
//! ampliada e desfocada, vira o fundo; a arte nítida entra inteira por cima, no terço
//! de cima, com as bordas se dissolvendo no fundo e um reflexo esmaecido embaixo.
//!
//! TUDO NA CPU E UMA VEZ SÓ, quando a capa chega ou na primeira abertura depois desta
//! versão. A placa recebe uma capa BC7 comum: a grade não sabe que ela foi composta, e
//! desenhar continua custando a mesma amostra de textura por pixel.

pub const W: usize = crate::covers::COVER_WIDTH as usize;
pub const H: usize = crate::covers::COVER_HEIGHT as usize;

/// O tamanho da grade de análise: um ponto por bloco BC7 de 4x4. Medir em blocos tira
/// o ruído da compressão, que mora dentro do bloco.
const GW: usize = W / 4;
const GH: usize = H / 4;

/// Uma fileira é "de borrão" quando nem as colunas que mais mudam passam disto, em
/// níveis de 0 a 255 entre um bloco e o de baixo.
const BORRAO: f32 = 5.0;
/// O mínimo de variação de lado a lado para o borrão ser o esticado da loja.
const LISTRAS: f32 = 1.0;

/// A faixa de arte de uma capa gerada a partir de arte horizontal: de qual a qual
/// fileira de pixels está a arte de verdade. `None` quando a capa é inteira.
pub fn faixa_de_arte(rgba: &[u8]) -> Option<(usize, usize)> {
    if rgba.len() != W * H * 4 {
        return None;
    }
    let grade = luz_por_bloco(rgba);
    let mut parada = [false; GH];
    for (y, p) in parada.iter_mut().enumerate().skip(1) {
        *p = mudanca_da_fileira(&grade, y) < BORRAO;
    }
    parada[0] = parada[1];
    // O borrão encosta numa ponta da capa (ou nas duas) e é contínuo até a arte.
    let embaixo = parada.iter().rev().take_while(|&&p| p).count();
    let em_cima = parada.iter().take_while(|&&p| p).count();
    let (de, ate) = (em_cima, GH - embaixo);
    if ate <= de {
        return None;
    }
    let alta = (ate - de) as f32 / GH as f32;
    // Arte horizontal em largura cheia: de 21:9 (0,19 da altura) a 4:3 (0,5).
    // A loja deixa borrão dos DOIS lados da faixa. Uma capa de verdade com céu liso em
    // cima ou chão liso embaixo tem só um, e fica como está.
    if !(0.17..=0.52).contains(&alta) || em_cima < GH / 25 || embaixo < GH / 7 {
        return None;
    }
    // A faixa tem que ser arte de verdade: um retrato liso com um título no meio não é.
    let viva = (de + 1..ate).filter(|&y| mudanca_da_fileira(&grade, y) >= BORRAO * 2.0).count();
    if viva * 2 < ate - de {
        return None;
    }
    // O borrão da loja é a fileira da borda esticada: tem as LISTRAS da arte de lado a
    // lado. O fundo liso de uma capa de verdade (logo sobre preto) não tem nenhuma.
    if listras(&grade, de - 1) < LISTRAS || listras(&grade, ate) < LISTRAS {
        return None;
    }
    Some((de * 4, ate * 4))
}

/// Quanto a fileira muda de uma coluna para a vizinha, em média.
fn listras(grade: &[f32], y: usize) -> f32 {
    let linha = &grade[y * GW..(y + 1) * GW];
    linha.windows(2).map(|p| (p[1] - p[0]).abs()).sum::<f32>() / (GW - 1) as f32
}

fn luz_por_bloco(rgba: &[u8]) -> Vec<f32> {
    let mut grade = vec![0f32; GW * GH];
    for y in 0..H {
        let linha = &rgba[y * W * 4..(y + 1) * W * 4];
        let destino = &mut grade[(y / 4) * GW..(y / 4 + 1) * GW];
        for (x, px) in linha.chunks_exact(4).enumerate() {
            destino[x / 4] += (px[0] as f32 * 2.0 + px[1] as f32 * 5.0 + px[2] as f32) / (8.0 * 16.0);
        }
    }
    grade
}

/// Quanto a fileira `y` difere da de cima, nas colunas que mais mudam (o décimo de
/// cima): um título pequeno num fundo liso conta, um degradê suave não.
fn mudanca_da_fileira(grade: &[f32], y: usize) -> f32 {
    let mut d = [0f32; GW];
    for x in 0..GW {
        d[x] = (grade[y * GW + x] - grade[(y - 1) * GW + x]).abs();
    }
    let corte = GW - GW / 10;
    d.select_nth_unstable_by(corte, f32::total_cmp);
    d[corte..].iter().sum::<f32>() / (GW - corte) as f32
}

/* ------------------------------------------------------------------ */
/* A composição                                                        */
/* ------------------------------------------------------------------ */

/// Uma imagem RGBA solta, de qualquer tamanho.
pub struct Arte<'a> {
    pub rgba: &'a [u8],
    pub w: usize,
    pub h: usize,
}

impl Arte<'_> {
    /// A cor em (x, y) contínuos, com interpolação bilinear e borda presa.
    fn amostra(&self, x: f32, y: f32) -> [f32; 3] {
        let x = x.clamp(0.0, (self.w - 1) as f32);
        let y = y.clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize, c: usize| self.rgba[(y * self.w + x) * 4 + c] as f32;
        let mut out = [0f32; 3];
        for (c, o) in out.iter_mut().enumerate() {
            let a = p(x0, y0, c) + (p(x1, y0, c) - p(x0, y0, c)) * fx;
            let b = p(x0, y1, c) + (p(x1, y1, c) - p(x0, y1, c)) * fx;
            *o = a + (b - a) * fy;
        }
        out
    }

    /// A média de um retângulo: o filtro certo para reduzir muito.
    fn media(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 3] {
        let (xa, xb) = (x0.max(0.0) as usize, (x1.ceil() as usize).clamp(1, self.w));
        let (ya, yb) = (y0.max(0.0) as usize, (y1.ceil() as usize).clamp(1, self.h));
        let (xa, ya) = (xa.min(xb - 1), ya.min(yb - 1));
        let mut soma = [0f32; 3];
        for y in ya..yb {
            for px in self.rgba[(y * self.w + xa) * 4..(y * self.w + xb) * 4].chunks_exact(4) {
                soma[0] += px[0] as f32;
                soma[1] += px[1] as f32;
                soma[2] += px[2] as f32;
            }
        }
        let n = ((xb - xa) * (yb - ya)) as f32;
        soma.map(|v| v / n)
    }
}

fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// O fundo: a arte cobrindo a capa toda, reduzida a 8 por 12 e borrada. Ampliar disso
/// é o desfoque, e ele sai de graça: três passadas de 3x3 numa grade de 96 pontos
/// fazem o que um desfoque de raio 120 faria nos 393 mil pixels da capa.
fn fundo(arte: &Arte) -> Vec<[f32; 3]> {
    const FW: usize = 8;
    const FH: usize = 12;
    // Cobrir sem distorcer: corta as laterais da arte horizontal.
    let largura = (arte.h as f32 * W as f32 / H as f32).min(arte.w as f32);
    let x0 = (arte.w as f32 - largura) * 0.5;
    let mut g = vec![[0f32; 3]; FW * FH];
    for y in 0..FH {
        for x in 0..FW {
            let (ax, bx) = (x0 + largura * x as f32 / FW as f32, x0 + largura * (x + 1) as f32 / FW as f32);
            let (ay, by) = (arte.h as f32 * y as f32 / FH as f32, arte.h as f32 * (y + 1) as f32 / FH as f32);
            g[y * FW + x] = arte.media(ax, ay, bx, by);
        }
    }
    for _ in 0..3 {
        let antes = g.clone();
        for y in 0..FH {
            for x in 0..FW {
                let mut soma = [0f32; 3];
                let mut peso = 0.0;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (sx, sy) = (x as i32 + dx, y as i32 + dy);
                        if sx < 0 || sy < 0 || sx >= FW as i32 || sy >= FH as i32 {
                            continue;
                        }
                        let w = if dx == 0 && dy == 0 { 4.0 } else if dx == 0 || dy == 0 { 2.0 } else { 1.0 };
                        let c = antes[sy as usize * FW + sx as usize];
                        for k in 0..3 {
                            soma[k] += c[k] * w;
                        }
                        peso += w;
                    }
                }
                g[y * FW + x] = soma.map(|v| v / peso);
            }
        }
    }
    // Ampliar com interpolação suave (as amostras no centro de cada célula).
    let mut out = vec![[0f32; 3]; W * H];
    for y in 0..H {
        let gy = ((y as f32 + 0.5) / H as f32 * FH as f32 - 0.5).clamp(0.0, (FH - 1) as f32);
        let (y0, fy) = (gy as usize, suave(gy.fract()));
        let y1 = (y0 + 1).min(FH - 1);
        for x in 0..W {
            let gx = ((x as f32 + 0.5) / W as f32 * FW as f32 - 0.5).clamp(0.0, (FW - 1) as f32);
            let (x0, fx) = (gx as usize, suave(gx.fract()));
            let x1 = (x0 + 1).min(FW - 1);
            let mut c = [0f32; 3];
            for k in 0..3 {
                let a = g[y0 * FW + x0][k] + (g[y0 * FW + x1][k] - g[y0 * FW + x0][k]) * fx;
                let b = g[y1 * FW + x0][k] + (g[y1 * FW + x1][k] - g[y1 * FW + x0][k]) * fx;
                c[k] = a + (b - a) * fy;
            }
            out[y * W + x] = c;
        }
    }
    out
}

/// A capa inteira, 512 por 768 em RGBA, a partir de uma arte horizontal.
pub fn compor(arte: &Arte) -> Vec<u8> {
    let mut cor = fundo(arte);

    // A arte nítida em largura cheia, centrada um pouco acima do meio.
    let natural = W as f32 * arte.h as f32 / arte.w as f32;
    let alta = natural.min(H as f32 * 0.62);
    /* MAIS ALTA QUE A FAIXA (a arte quadrada do Xbox, que é a capa da conta inteira; tudo de
     * 4:5 a quase 1:1), ela perde o mesmo tanto em cima e embaixo. Antes ela era ACHATADA
     * para caber: 7% na quadrada, 26% na de 4:5. `janela` é quantas linhas da arte entram. */
    let janela = arte.h as f32 * alta / natural;
    let corte = (arte.h as f32 - janela) * 0.5;
    let centro = H as f32 * 0.40;
    let topo = (centro - alta * 0.5).max(0.0);

    // O fundo escurece e ganha cor: é cenário, e não pode disputar com a arte. Atrás da
    // arte, a luz dela mesma, como a de uma tela num quarto escuro.
    let media = arte.media(0.0, 0.0, arte.w as f32, arte.h as f32);
    for (i, c) in cor.iter_mut().enumerate() {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let t = y / H as f32;
        let luz = 0.42 * (1.0 - 0.6 * t.powf(1.3));
        let cinza = (c[0] * 2.0 + c[1] * 5.0 + c[2]) / 8.0;
        let (dx, dy) = ((x - W as f32 * 0.5) / (W as f32 * 0.85), (y - centro) / (H as f32 * 0.42));
        let halo = (1.0 - (dx * dx + dy * dy)).max(0.0).powi(2) * 0.30;
        for k in 0..3 {
            c[k] = (cinza + (c[k] - cinza) * 1.4) * luz + media[k] * halo;
        }
    }
    let escala = arte.w as f32 / W as f32;
    // Igual a `escala`: um pixel da arte vira o mesmo tanto na largura e na altura.
    let escala_y = janela / alta;
    // Reduzindo mais que o dobro, a média do retângulo; senão, bilinear.
    let reduz = escala > 2.0;
    let pena = (alta * 0.16).min(40.0);
    let reflexo_alto = alta * 0.55;
    for y in 0..H {
        let yf = y as f32 + 0.5;
        let dentro = yf - topo;
        let (fonte_y, opaco) = if dentro >= 0.0 && dentro < alta {
            // A borda de cima só se dissolve quando não encosta no alto da capa.
            let cima = if topo > 0.5 { suave(dentro / pena) } else { 1.0 };
            let baixo = suave((alta - dentro) / pena);
            (dentro, cima.min(baixo))
        } else if dentro >= alta && dentro < alta + reflexo_alto {
            // O reflexo: a arte de cabeça para baixo, sumindo.
            let d = dentro - alta;
            (alta - d - 1.0, 0.22 * (1.0 - suave(d / reflexo_alto)))
        } else {
            continue;
        };
        if opaco <= 0.0 {
            continue;
        }
        let sy = corte + fonte_y * escala_y;
        for x in 0..W {
            let c = if reduz {
                let sx = x as f32 * escala;
                arte.media(sx, sy, sx + escala, sy + escala_y)
            } else {
                arte.amostra((x as f32 + 0.5) * escala - 0.5, sy - 0.5)
            };
            let destino = &mut cor[y * W + x];
            for k in 0..3 {
                destino[k] += (c[k] - destino[k]) * opaco;
            }
        }
    }

    // Uma luz fria vindo do alto e o pé escuro: o mesmo acabamento das capas de vitrine.
    let mut out = vec![255u8; W * H * 4];
    for (i, c) in cor.iter().enumerate() {
        let (x, y) = ((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
        let borda = 1.0 - 0.18 * ((x - 0.5) * 2.0).powi(2);
        let pe = 1.0 - 0.35 * suave((y - 0.78) / 0.22);
        for k in 0..3 {
            out[i * 4 + k] = (c[k] * borda * pe).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Se a capa é uma das geradas pela Steam, ela recomposta; senão, nada.
pub fn consertar(rgba: &[u8]) -> Option<Vec<u8>> {
    let (de, ate) = faixa_de_arte(rgba)?;
    let faixa = &rgba[de * W * 4..ate * W * 4];
    Some(compor(&Arte { rgba: faixa, w: W, h: ate - de }))
}

/* ------------------------------------------------------------------ */
/* O conserto do que já está no disco                                  */
/* ------------------------------------------------------------------ */

/// Muda quando a regra muda, e aí o disco é conferido de novo.
const VERSAO: &str = "capas-bonitas-1";

/// Confere o cache inteiro numa thread de fundo e recompõe as capas feias, uma vez.
/// Cada capa refeita é avisada por `refeita`, para a tela trocar a que está na placa.
pub fn consertar_o_cache(raiz: std::path::PathBuf, refeita: impl Fn(String) + Send + Sync + 'static) {
    let marca = raiz.join(format!("{VERSAO}.ok"));
    if marca.exists() {
        return;
    }
    let _ = std::thread::Builder::new().name("vitrine-capas-bonitas".into()).spawn(move || {
        // Prioridade de fundo, para processador E disco: a rolagem nunca disputa com isto.
        unsafe {
            use windows::Win32::System::Threading::*;
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
        }
        let arquivos: Vec<std::path::PathBuf> = std::fs::read_dir(&raiz)
            .map(|e| e.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "bc7")).collect())
            .unwrap_or_default();
        let mut tudo_certo = true;
        for caminho in arquivos {
            let Ok(blocos) = std::fs::read(&caminho) else { continue };
            if blocos.len() != W * H {
                continue;
            }
            let rgba = crate::bc7::decode(&blocos, W, H);
            let Some(nova) = consertar(&rgba) else { continue };
            let blocos = crate::bc7::encode(&nova, W, H);
            let temporario = caminho.with_extension("parcial");
            let gravou = std::fs::write(&temporario, &blocos).is_ok() && std::fs::rename(&temporario, &caminho).is_ok();
            if !gravou {
                // A tela pode estar lendo esta agora: fica para a próxima abertura.
                let _ = std::fs::remove_file(&temporario);
                tudo_certo = false;
                continue;
            }
            if let Some(nome) = caminho.file_stem().and_then(|s| s.to_str()) {
                refeita(nome.to_string());
            }
        }
        if tudo_certo {
            let _ = std::fs::write(&marca, b"");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma capa como as da Steam: arte listrada no alto e a última fileira esticada.
    fn gerada_pela_steam(de: usize, ate: usize) -> Vec<u8> {
        let mut rgba = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let fy = y.clamp(de, ate - 1);
                let v = if (de..ate).contains(&y) { ((x * 7 + fy * 13) % 251) as u8 } else { ((x * 7 + fy * 13) % 251) as u8 / 2 };
                rgba[(y * W + x) * 4..][..4].copy_from_slice(&[v, v / 2, 255 - v, 255]);
            }
        }
        rgba
    }

    #[test]
    fn acha_a_faixa_da_capa_gerada() {
        let (de, ate) = faixa_de_arte(&gerada_pela_steam(110, 350)).expect("é gerada");
        assert!((106..=114).contains(&de), "{de}");
        assert!((346..=358).contains(&ate), "{ate}");
    }

    #[test]
    fn capa_inteira_e_capa_lisa_ficam_como_estao() {
        let inteira: Vec<u8> = (0..W * H).flat_map(|i| [((i * 31) % 253) as u8, ((i / W * 3) % 256) as u8, 90, 255]).collect();
        assert_eq!(faixa_de_arte(&inteira), None);
        let lisa = vec![200u8; W * H * 4];
        assert_eq!(faixa_de_arte(&lisa), None, "sem arte nenhuma não há o que recompor");
    }

    /// Na coluna do meio da capa, o tamanho de cada faixa inteira de cor (preto ou branco)
    /// dentro do trecho em que a arte nítida aparece sem esmaecer.
    fn faixas_na_coluna(capa: &[u8], x: usize, de: usize, ate: usize) -> Vec<usize> {
        let claro = |y: usize| capa[(y * W + x) * 4] > 128;
        let mut cortes = Vec::new();
        for y in de + 1..ate {
            if claro(y) != claro(y - 1) {
                cortes.push(y);
            }
        }
        cortes.windows(2).map(|p| p[1] - p[0]).collect()
    }

    #[test]
    fn a_arte_quadrada_nao_sai_achatada() {
        // Um xadrez de casas de 48 por 48: na capa, cada casa tem que continuar quadrada.
        let (w, h, casa) = (480usize, 480usize, 48usize);
        let xadrez: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let v = if ((i % w) / casa + (i / w) / casa) % 2 == 0 { 255 } else { 0 };
                [v, v, v, 255]
            })
            .collect();
        let capa = compor(&Arte { rgba: &xadrez, w, h });
        // A largura de uma casa na capa: 48 × 512/480 = 51,2.
        let largura = casa as f32 * W as f32 / w as f32;
        let alturas = faixas_na_coluna(&capa, W / 2 + 10, 140, 470);
        assert!(alturas.len() >= 4, "{alturas:?}");
        for altura in alturas {
            assert!((altura as f32 - largura).abs() <= 1.5, "casa com {altura} de altura e {largura} de largura: a arte foi achatada");
        }
        // A arte larga de sempre continua inteira, sem corte nenhum.
        let (w, h) = (960usize, 432usize);
        let larga: Vec<u8> = (0..w * h).flat_map(|i| { let v = if ((i % w) / casa + (i / w) / casa) % 2 == 0 { 255 } else { 0 }; [v, v, v, 255] }).collect();
        let capa = compor(&Arte { rgba: &larga, w, h });
        let largura = casa as f32 * W as f32 / w as f32;
        for altura in faixas_na_coluna(&capa, W / 2 + 6, 235, 380) {
            assert!((altura as f32 - largura).abs() <= 1.5, "{altura} contra {largura}");
        }
    }

    #[test]
    fn a_composicao_tem_o_tamanho_da_capa_e_nao_estoura() {
        let cabecalho: Vec<u8> = (0..460 * 215).flat_map(|i| [(i % 256) as u8, 128, 255, 255]).collect();
        let capa = compor(&Arte { rgba: &cabecalho, w: 460, h: 215 });
        assert_eq!(capa.len(), W * H * 4);
        assert!(capa.chunks_exact(4).all(|p| p[3] == 255));
        assert!(consertar(&gerada_pela_steam(0, 240)).is_none(), "sem borrão em cima não é da loja");
    }

    /// Mede o detector nas capas reais e monta um mosaico das que ele pega, antes e
    /// depois. `VITRINE_CAPAS` aponta a pasta; o resultado vai para `VITRINE_MOSAICO`.
    #[test]
    #[ignore]
    fn mosaico_das_capas_reais() {
        let raiz = std::path::PathBuf::from(std::env::var("VITRINE_CAPAS").unwrap());
        let saida = std::env::var("VITRINE_MOSAICO").unwrap();
        let pular: usize = std::env::var("VITRINE_PULAR").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut arquivos: Vec<_> = std::fs::read_dir(&raiz).unwrap().filter_map(Result::ok).map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "bc7")).collect();
        arquivos.sort();
        let inicio = std::time::Instant::now();
        let achadas = std::sync::Mutex::new(Vec::new());
        let proxima = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| loop {
                    let i = proxima.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(p) = arquivos.get(i) else { break };
                    let b = std::fs::read(p).unwrap();
                    if b.len() != W * H { continue; }
                    let rgba = crate::bc7::decode(&b, W, H);
                    if let Some(f) = faixa_de_arte(&rgba) {
                        achadas.lock().unwrap().push((i, f, rgba));
                    }
                });
            }
        });
        let mut achadas = achadas.into_inner().unwrap();
        achadas.sort_by_key(|a| a.0);
        println!("{} de {} capas recompostas, conferidas em {:?}", achadas.len(), arquivos.len(), inicio.elapsed());
        // Mosaico: pares antes|depois a um quarto do tamanho, 6 pares por linha.
        let (cw, ch) = (W / 4, H / 4);
        let pares: Vec<_> = achadas.iter().skip(pular).take(24).collect();
        let colunas = 6;
        let linhas = pares.len().div_ceil(colunas).max(1);
        let (mw, mh) = (colunas * cw * 2 + colunas * 8, linhas * (ch + 8));
        let mut m = vec![30u8; mw * mh * 4];
        for (n, (_, _, rgba)) in pares.iter().enumerate() {
            let depois = consertar(rgba).unwrap();
            for (lado, img) in [rgba, &depois].into_iter().enumerate() {
                let ox = (n % colunas) * (cw * 2 + 8) + lado * cw;
                let oy = (n / colunas) * (ch + 8);
                for y in 0..ch {
                    for x in 0..cw {
                        let src = ((y * 4) * W + x * 4) * 4;
                        let dst = ((oy + y) * mw + ox + x) * 4;
                        m[dst..dst + 4].copy_from_slice(&img[src..src + 4]);
                    }
                }
            }
        }
        crate::write_bmp(&saida, &m, mw, mh, mw * 4).unwrap();
        for (i, f, _) in achadas.iter().take(40) {
            println!("  {} {:?}", arquivos[*i].file_stem().unwrap().to_string_lossy(), f);
        }
    }
}
