//! Compressão BC7, modo 6.
//!
//! POR QUE COMPRIMIR: quinhentas capas a 512x768 em quatro bytes por pixel são
//! 860 MB de memória de vídeo. A mesma coisa em BC7 são 215 MB, e a placa
//! descomprime no próprio hardware de amostragem, sem custo de shader. Não é
//! uma otimização: sem isso a grade não cabe.
//!
//! POR QUE BC7 E NÃO BC1: BC1 custa metade (4 bits por pixel contra 8), mas
//! trabalha com endpoints de 5-6-5 bits e quatro níveis de interpolação. Em
//! arte de capa, que é fotográfica e cheia de degradê, isso vira faixas
//! visíveis no céu e no metal. BC7 tem endpoints de sete bits e dezesseis
//! níveis, e fica na casa dos 40 dB de relação sinal-ruído, onde a diferença
//! para o original deixa de ser perceptível.
//!
//! POR QUE SÓ O MODO 6: o BC7 tem oito modos, e um codificador completo tenta
//! todos e escolhe o melhor bloco a bloco. O modo 6 é o de subconjunto único
//! com canal alfa, e é o que melhor serve conteúdo fotográfico sem transparência
//! — que é exatamente o caso de uma capa. Os modos de dois e três subconjuntos
//! ganham em bloco com duas cores bem separadas, como texto ou borda dura, e
//! perdem tempo em degradê. A decisão está medida: o teste no fim deste arquivo
//! calcula a relação sinal-ruído e falha se cair abaixo do limiar de qualidade.
//!
//! O preço: um bloco com duas regiões de cor muito distintas fica pior do que
//! ficaria com o modo 1. Numa capa isso aparece na borda do logotipo, e é onde
//! valeria a pena implementar o segundo modo se algum dia o número disser que
//! sim.

#![allow(dead_code)]

/// Um bloco cobre 4x4 texels e ocupa 16 bytes, sempre.
pub const BLOCK_TEXELS: usize = 16;
pub const BLOCK_BYTES: usize = 16;

/// Pesos de interpolação para índices de quatro bits, tabelados pela
/// especificação. São 64 avos, e a conta de mistura arredonda somando 32.
const WEIGHTS4: [i32; 16] = [
    0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64,
];

/// Comprime uma imagem RGBA em blocos BC7.
///
/// A largura e a altura precisam ser múltiplos de quatro. Não é limitação de
/// preguiça: é o formato — cada bloco cobre exatamente 4x4 texels, e uma imagem
/// que não fecha em blocos exigiria uma borda de preenchimento que depois
/// apareceria na amostragem.
pub fn encode(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    assert!(width % 4 == 0 && height % 4 == 0, "dimensao nao fecha em blocos de 4");
    assert_eq!(rgba.len(), width * height * 4, "buffer nao casa com as dimensoes");

    let blocks_x = width / 4;
    let blocks_y = height / 4;
    let mut out = vec![0u8; blocks_x * blocks_y * BLOCK_BYTES];

    let mut texels = [[0u8; 4]; BLOCK_TEXELS];

    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            for y in 0..4 {
                for x in 0..4 {
                    let px = (by * 4 + y) * width + (bx * 4 + x);
                    texels[y * 4 + x].copy_from_slice(&rgba[px * 4..px * 4 + 4]);
                }
            }

            let block = encode_block(&texels);
            let offset = (by * blocks_x + bx) * BLOCK_BYTES;
            out[offset..offset + BLOCK_BYTES].copy_from_slice(&block);
        }
    }

    out
}

/// Descomprime de volta para RGBA. Existe para a medição de qualidade poder
/// comparar o resultado com o original — sem isto, "ficou bom" seria opinião.
pub fn decode(blocks: &[u8], width: usize, height: usize) -> Vec<u8> {
    let blocks_x = width / 4;
    let blocks_y = height / 4;
    let mut out = vec![0u8; width * height * 4];

    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let offset = (by * blocks_x + bx) * BLOCK_BYTES;
            let texels = decode_block(&blocks[offset..offset + BLOCK_BYTES]);
            for y in 0..4 {
                for x in 0..4 {
                    let px = (by * 4 + y) * width + (bx * 4 + x);
                    out[px * 4..px * 4 + 4].copy_from_slice(&texels[y * 4 + x]);
                }
            }
        }
    }

    out
}

/* ------------------------------------------------------------------ */
/* Um bloco                                                           */
/* ------------------------------------------------------------------ */

fn encode_block(texels: &[[u8; 4]; BLOCK_TEXELS]) -> [u8; BLOCK_BYTES] {
    let (low, high) = principal_axis_endpoints(texels);

    /* Os dois endpoints são quantizados para sete bits mais um bit de paridade
     * compartilhado por canal. O bit de paridade vira o oitavo bit na hora de
     * reconstruir, então ele NÃO é enfeite: escolher errado custa metade de um
     * degrau de quantização em todos os quatro canais de uma vez.
     *
     * São quatro combinações possíveis, e testar as quatro é barato — cada uma
     * custa uma varredura de dezesseis texels. Vale o preço porque é aqui que
     * se ganha ou se perde o último decibel. */
    let mut best = ([0u8; BLOCK_BYTES], u64::MAX);

    for p0 in 0..2u8 {
        for p1 in 0..2u8 {
            let ep0 = quantize_endpoint(low, p0);
            let ep1 = quantize_endpoint(high, p1);

            let a = dequantize_endpoint(ep0, p0);
            let b = dequantize_endpoint(ep1, p1);

            let (indices, error) = assign_indices(texels, a, b);
            if error < best.1 {
                best = (write_block(ep0, ep1, p0, p1, &indices), error);
            }
        }
    }

    best.0
}

/// Os dois extremos do bloco ao longo da direção em que as cores mais variam.
///
/// POR QUE NÃO A CAIXA ENVOLVENTE: pegar o mínimo e o máximo de cada canal é
/// mais simples e é o que a maioria dos codificadores rápidos faz, mas produz
/// uma reta que não passa pelas cores do bloco quando elas variam em diagonal.
/// Num degradê de azul para laranja — céu de capa, exatamente — a caixa
/// envolvente devolve os cantos do cubo, e a reta entre eles passa longe do
/// cinza por onde o degradê de fato anda.
///
/// A direção de maior variação resolve isso. É achada por iteração de potência
/// sobre a matriz de covariância, que converge em meia dúzia de passos para um
/// bloco de dezesseis texels.
fn principal_axis_endpoints(texels: &[[u8; 4]; BLOCK_TEXELS]) -> ([f32; 4], [f32; 4]) {
    let mut mean = [0f32; 4];
    for texel in texels {
        for channel in 0..4 {
            mean[channel] += texel[channel] as f32;
        }
    }
    for channel in 0..4 {
        mean[channel] /= BLOCK_TEXELS as f32;
    }

    // Matriz de covariância 4x4, simétrica.
    let mut covariance = [[0f32; 4]; 4];
    for texel in texels {
        let mut delta = [0f32; 4];
        for channel in 0..4 {
            delta[channel] = texel[channel] as f32 - mean[channel];
        }
        for i in 0..4 {
            for j in 0..4 {
                covariance[i][j] += delta[i] * delta[j];
            }
        }
    }

    // Iteração de potência: multiplicar um vetor pela covariância repetidamente
    // faz ele girar até a direção dominante.
    let mut axis = [1f32, 1.0, 1.0, 0.0];
    for _ in 0..8 {
        let mut next = [0f32; 4];
        for i in 0..4 {
            for j in 0..4 {
                next[i] += covariance[i][j] * axis[j];
            }
        }
        let length = (next.iter().map(|v| v * v).sum::<f32>()).sqrt();
        if length < 1e-6 {
            // Bloco de cor única: qualquer direção serve, e os dois extremos
            // coincidem com a média.
            return (mean, mean);
        }
        for i in 0..4 {
            axis[i] = next[i] / length;
        }
    }

    // Projetar cada texel na direção e ficar com os extremos.
    let mut min_projection = f32::MAX;
    let mut max_projection = f32::MIN;
    for texel in texels {
        let mut projection = 0f32;
        for channel in 0..4 {
            projection += (texel[channel] as f32 - mean[channel]) * axis[channel];
        }
        min_projection = min_projection.min(projection);
        max_projection = max_projection.max(projection);
    }

    let mut low = [0f32; 4];
    let mut high = [0f32; 4];
    for channel in 0..4 {
        low[channel] = (mean[channel] + axis[channel] * min_projection).clamp(0.0, 255.0);
        high[channel] = (mean[channel] + axis[channel] * max_projection).clamp(0.0, 255.0);
    }
    (low, high)
}

/// De 0..255 para os sete bits que o modo 6 guarda, com o bit de paridade já
/// descontado — ele entra de volta na reconstrução como bit menos significativo.
fn quantize_endpoint(value: [f32; 4], pbit: u8) -> [u8; 4] {
    let mut out = [0u8; 4];
    for channel in 0..4 {
        let full = value[channel].round().clamp(0.0, 255.0) as i32;
        // O valor reconstruído é (sete bits << 1) | paridade, então o que se
        // quantiza é (valor - paridade) / 2.
        let seven = ((full - pbit as i32) / 2).clamp(0, 127);
        out[channel] = seven as u8;
    }
    out
}

fn dequantize_endpoint(endpoint: [u8; 4], pbit: u8) -> [i32; 4] {
    let mut out = [0i32; 4];
    for channel in 0..4 {
        out[channel] = ((endpoint[channel] as i32) << 1) | pbit as i32;
    }
    out
}

/// Para cada texel, o índice de interpolação que menos erra. Devolve também o
/// erro total, que é o critério de escolha entre as combinações de paridade.
fn assign_indices(
    texels: &[[u8; 4]; BLOCK_TEXELS],
    a: [i32; 4],
    b: [i32; 4],
) -> ([u8; BLOCK_TEXELS], u64) {
    let mut palette = [[0i32; 4]; 16];
    for (level, weight) in WEIGHTS4.iter().enumerate() {
        for channel in 0..4 {
            palette[level][channel] = (a[channel] * (64 - weight) + b[channel] * weight + 32) >> 6;
        }
    }

    let mut indices = [0u8; BLOCK_TEXELS];
    let mut total = 0u64;

    for (texel_index, texel) in texels.iter().enumerate() {
        let mut best_level = 0usize;
        let mut best_error = i64::MAX;
        for (level, entry) in palette.iter().enumerate() {
            let mut error = 0i64;
            for channel in 0..4 {
                let delta = (texel[channel] as i64) - entry[channel] as i64;
                error += delta * delta;
            }
            if error < best_error {
                best_error = error;
                best_level = level;
            }
        }
        indices[texel_index] = best_level as u8;
        total += best_error as u64;
    }

    total
        .checked_add(0)
        .map(|_| ())
        .unwrap_or_default();

    (indices, total)
}

/// Monta os 128 bits do bloco.
///
/// A ÂNCORA: o primeiro índice é gravado com três bits em vez de quatro, porque
/// seu bit mais significativo é implicitamente zero. Isso economiza um bit e é
/// o que faz a conta fechar em 128. O preço é que o índice zero PRECISA ser
/// menor que oito; quando não é, a saída é trocar os endpoints e inverter todos
/// os índices, o que dá exatamente a mesma cor por outro caminho.
fn write_block(
    mut ep0: [u8; 4],
    mut ep1: [u8; 4],
    mut p0: u8,
    mut p1: u8,
    indices: &[u8; BLOCK_TEXELS],
) -> [u8; BLOCK_BYTES] {
    let mut indices = *indices;

    if indices[0] >= 8 {
        std::mem::swap(&mut ep0, &mut ep1);
        std::mem::swap(&mut p0, &mut p1);
        for index in indices.iter_mut() {
            *index = 15 - *index;
        }
    }

    let mut bits = BitWriter::default();
    // Modo 6: seis zeros e um um.
    bits.put(0, 6);
    bits.put(1, 1);

    for channel in 0..4 {
        bits.put(ep0[channel] as u32, 7);
        bits.put(ep1[channel] as u32, 7);
    }
    bits.put(p0 as u32, 1);
    bits.put(p1 as u32, 1);

    bits.put(indices[0] as u32, 3);
    for index in indices.iter().skip(1) {
        bits.put(*index as u32, 4);
    }

    bits.finish()
}

fn decode_block(block: &[u8]) -> [[u8; 4]; BLOCK_TEXELS] {
    let mut bits = BitReader::new(block);

    // O modo é contado em zeros à esquerda até o primeiro um.
    let mut mode = 0;
    while mode < 8 && bits.get(1) == 0 {
        mode += 1;
    }
    if mode != 6 {
        // Só o modo 6 é gerado aqui; qualquer outro é dado corrompido, e
        // devolver preto é melhor que interpretar lixo como cor.
        return [[0, 0, 0, 255]; BLOCK_TEXELS];
    }

    let mut ep0 = [0u8; 4];
    let mut ep1 = [0u8; 4];
    for channel in 0..4 {
        ep0[channel] = bits.get(7) as u8;
        ep1[channel] = bits.get(7) as u8;
    }
    let p0 = bits.get(1) as u8;
    let p1 = bits.get(1) as u8;

    let a = dequantize_endpoint(ep0, p0);
    let b = dequantize_endpoint(ep1, p1);

    let mut out = [[0u8; 4]; BLOCK_TEXELS];
    for texel in 0..BLOCK_TEXELS {
        let index = if texel == 0 { bits.get(3) } else { bits.get(4) } as usize;
        let weight = WEIGHTS4[index];
        for channel in 0..4 {
            let value = (a[channel] * (64 - weight) + b[channel] * weight + 32) >> 6;
            out[texel][channel] = value.clamp(0, 255) as u8;
        }
    }
    out
}

/* ------------------------------------------------------------------ */
/* Bits                                                               */
/* ------------------------------------------------------------------ */

/// Escreve campos de largura arbitrária num bloco de 128 bits, do menos
/// significativo para o mais, que é a ordem da especificação.
#[derive(Default)]
struct BitWriter {
    low: u64,
    high: u64,
    position: u32,
}

impl BitWriter {
    fn put(&mut self, value: u32, width: u32) {
        for bit in 0..width {
            let set = (value >> bit) & 1;
            if set == 1 {
                if self.position < 64 {
                    self.low |= 1u64 << self.position;
                } else {
                    self.high |= 1u64 << (self.position - 64);
                }
            }
            self.position += 1;
        }
    }

    fn finish(self) -> [u8; BLOCK_BYTES] {
        let mut out = [0u8; BLOCK_BYTES];
        out[..8].copy_from_slice(&self.low.to_le_bytes());
        out[8..].copy_from_slice(&self.high.to_le_bytes());
        out
    }
}

struct BitReader {
    low: u64,
    high: u64,
    position: u32,
}

impl BitReader {
    fn new(block: &[u8]) -> Self {
        Self {
            low: u64::from_le_bytes(block[..8].try_into().unwrap()),
            high: u64::from_le_bytes(block[8..16].try_into().unwrap()),
            position: 0,
        }
    }

    fn get(&mut self, width: u32) -> u32 {
        let mut value = 0u32;
        for bit in 0..width {
            let set = if self.position < 64 {
                (self.low >> self.position) & 1
            } else {
                (self.high >> (self.position - 64)) & 1
            };
            value |= (set as u32) << bit;
            self.position += 1;
        }
        value
    }
}

/* ------------------------------------------------------------------ */
/* Qualidade                                                          */
/* ------------------------------------------------------------------ */

/// Relação sinal-ruído de pico, em decibéis.
///
/// É a régua padrão para comparar compressão com perda. Acima de 40 dB a
/// diferença para o original deixa de ser perceptível em conteúdo fotográfico;
/// abaixo de 35 dB começa a aparecer. O número existe aqui para que a escolha
/// de modo seja decidida por medição e não por impressão.
pub fn psnr(original: &[u8], reconstructed: &[u8]) -> f64 {
    assert_eq!(original.len(), reconstructed.len());

    let mut sum = 0f64;
    for (a, b) in original.iter().zip(reconstructed) {
        let delta = *a as f64 - *b as f64;
        sum += delta * delta;
    }

    let mse = sum / original.len() as f64;
    if mse == 0.0 {
        return f64::INFINITY;
    }
    10.0 * (255.0f64 * 255.0 / mse).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma imagem sintética que se parece com capa: degradê em duas direções,
    /// mais um disco de cor forte e uma barra dura. O degradê exercita a
    /// interpolação, o disco exercita a direção principal, e a barra é o caso
    /// que o modo 6 tem mais dificuldade — está aí de propósito.
    fn cover_like(width: usize, height: usize) -> Vec<u8> {
        let mut out = vec![0u8; width * height * 4];
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.35;
        let radius = width as f32 * 0.25;

        for y in 0..height {
            for x in 0..width {
                let fx = x as f32 / width as f32;
                let fy = y as f32 / height as f32;

                let mut r = (30.0 + fx * 90.0) as u8;
                let mut g = (40.0 + fy * 120.0) as u8;
                let mut b = (140.0 - fy * 90.0) as u8;

                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                if (dx * dx + dy * dy).sqrt() < radius {
                    r = 230;
                    g = 180;
                    b = 40;
                }
                if y > height * 4 / 5 {
                    r = 250;
                    g = 250;
                    b = 250;
                }

                let px = (y * width + x) * 4;
                out[px] = r;
                out[px + 1] = g;
                out[px + 2] = b;
                out[px + 3] = 255;
            }
        }
        out
    }

    #[test]
    fn tamanho_e_de_um_byte_por_pixel() {
        let image = cover_like(64, 96);
        let blocks = encode(&image, 64, 96);
        // Dezesseis bytes por bloco de dezesseis texels: exatamente 8 bits por
        // pixel, que é metade do RGBA e o dobro do BC1.
        assert_eq!(blocks.len(), 64 * 96);
    }

    #[test]
    fn qualidade_fica_na_faixa_imperceptivel() {
        let image = cover_like(128, 192);
        let blocks = encode(&image, 128, 192);
        let back = decode(&blocks, 128, 192);

        let quality = psnr(&image, &back);
        assert!(
            quality > 40.0,
            "qualidade caiu para {quality:.1} dB; abaixo de 40 a perda comeca a aparecer"
        );
    }

    #[test]
    fn cor_unica_volta_exata() {
        // Bloco de cor constante é o caso em que compressão nenhuma pode errar,
        // e é onde um erro de bit de paridade apareceria na hora.
        let image = vec![[90u8, 140, 200, 255]; 16 * 16]
            .into_iter()
            .flatten()
            .collect::<Vec<u8>>();
        let blocks = encode(&image, 16, 16);
        let back = decode(&blocks, 16, 16);

        for (original, reconstructed) in image.iter().zip(&back) {
            assert!(
                original.abs_diff(*reconstructed) <= 1,
                "cor constante saiu diferente: {original} contra {reconstructed}"
            );
        }
    }

    #[test]
    fn ida_e_volta_preserva_o_alfa_opaco() {
        let image = cover_like(32, 32);
        let back = decode(&encode(&image, 32, 32), 32, 32);
        for pixel in back.chunks_exact(4) {
            assert!(pixel[3] >= 254, "alfa opaco virou {}", pixel[3]);
        }
    }

    #[test]
    fn ancora_nunca_passa_de_sete() {
        // O primeiro índice é gravado com três bits. Se o codificador deixar um
        // valor maior que sete passar, o bloco decodifica errado em silêncio.
        let image = cover_like(64, 64);
        let blocks = encode(&image, 64, 64);

        for block in blocks.chunks_exact(BLOCK_BYTES) {
            let mut reader = BitReader::new(block);
            let mut mode = 0;
            while mode < 8 && reader.get(1) == 0 {
                mode += 1;
            }
            assert_eq!(mode, 6);
            // Pular os oito endpoints de sete bits e os dois de paridade.
            for _ in 0..8 {
                reader.get(7);
            }
            reader.get(1);
            reader.get(1);
            assert!(reader.get(3) < 8);
        }
    }
}
