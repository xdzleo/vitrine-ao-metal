//! Os arquivos dos avatares do Xbox 360: o pacote de peças do console (STFS e o índice dele),
//! os blocos STRB, a compressão LZX, malhas, texturas, formas, esqueleto e animações.
//!
//! O formato é o que a open-avatar-lib documenta em `docs/FORMATS.md` (licença MIT, de quem
//! mediu os arquivos no console); este código é nosso, escrito daquela descrição. Nenhuma peça
//! da Microsoft vem com o Tungsten: elas são baixadas do servidor dela (`avatar.rs`).
//!
//! Tudo aqui lê arquivo que veio de fora: tamanho errado vira `None`, nunca um estouro.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;

/// Os ossos do corpo.
pub const OSSOS: usize = 71;
/// O passo com que toda medida foi arredondada, e que marca o começo de cada malha.
const PASSO: u32 = 0x36ED_4402;
/// Quanto cada eixo estica o passo: 2, 2/√1,5 e √3.
const EIXO: [f32; 3] = [2.0, 1.632_993_2, 1.732_050_8];
/// O fim do nome de toda peça que vem no pacote do console.
const CAUDA: [u8; 8] = [0xC1, 0xC8, 0xF1, 0x09, 0xA1, 0x9C, 0xB2, 0xE0];

/// O que uma peça veste (a máscara do índice).
pub mod lugar {
    pub const CABECA: u32 = 0x1;
    pub const CORPO: u32 = 0x2;
    pub const CABELO: u32 = 0x4;
    pub const CAMISA: u32 = 0x8;
    pub const CALCA: u32 = 0x10;
    pub const SAPATO: u32 = 0x20;
    pub const CHAPEU: u32 = 0x40;
    pub const LUVA: u32 = 0x80;
    pub const OCULOS: u32 = 0x100;
    pub const PULSO: u32 = 0x200;
    pub const BRINCO: u32 = 0x400;
    pub const ANEL: u32 = 0x800;
    pub const NA_MAO: u32 = 0x1000;
    pub const OLHOS: u32 = 0x2000;
    pub const SOBRANCELHA: u32 = 0x4000;
    pub const BOCA: u32 = 0x8000;
    pub const BARBA: u32 = 0x1_0000;
    pub const PELE: u32 = 0x2_0000;
    pub const SOMBRA: u32 = 0x4_0000;
    pub const NARIZ: u32 = 0x8_0000;
    pub const QUEIXO: u32 = 0x10_0000;
    pub const ORELHA: u32 = 0x20_0000;
    pub const MOLDE: u32 = 0x100_0000;
}

fn le16(d: &[u8], p: usize) -> Option<u32> { Some(u16::from_le_bytes(d.get(p..p.checked_add(2)?)?.try_into().ok()?) as u32) }
fn le32(d: &[u8], p: usize) -> Option<u32> { Some(u32::from_le_bytes(d.get(p..p.checked_add(4)?)?.try_into().ok()?)) }
fn be16(d: &[u8], p: usize) -> Option<u32> { Some(u16::from_be_bytes(d.get(p..p.checked_add(2)?)?.try_into().ok()?) as u32) }
fn be32(d: &[u8], p: usize) -> Option<u32> { Some(u32::from_be_bytes(d.get(p..p.checked_add(4)?)?.try_into().ok()?)) }
fn lef(d: &[u8], p: usize) -> Option<f32> { le32(d, p).map(f32::from_bits).filter(|v| v.is_finite()) }

/// `w` bits (até 32) a partir do bit `p`, do menos para o mais significativo. Fora do bloco lê zero.
fn bits(d: &[u8], p: u64, w: u32) -> u32 {
    if w == 0 { return 0; }
    let i = (p / 8) as usize;
    let v = match d.get(i..i.saturating_add(8)) {
        Some(b) => u64::from_le_bytes(b.try_into().unwrap_or_default()),
        None => (0..8).fold(0, |v, k| v | (d.get(i.saturating_add(k)).copied().unwrap_or(0) as u64) << (8 * k)),
    };
    ((v >> (p % 8)) & ((1u64 << w) - 1)) as u32
}

// ---- LZX -------------------------------------------------------------------------------------

struct Fluxo<'a> { d: &'a [u8], p: usize, buf: u64, n: u32 }

impl Fluxo<'_> {
    /// Palavras de 16 bits, cada uma lida do bit mais alto.
    fn enche(&mut self) {
        while self.n <= 32 {
            let w = (self.d.get(self.p).copied().unwrap_or(0) as u64) | ((self.d.get(self.p + 1).copied().unwrap_or(0) as u64) << 8);
            self.p += 2;
            self.buf = (self.buf << 16) | w;
            self.n += 16;
        }
    }
    fn le(&mut self, k: u32) -> u32 {
        if k == 0 { return 0; }
        self.enche();
        self.n -= k;
        ((self.buf >> self.n) & ((1u64 << k) - 1)) as u32
    }
    fn passou(&self) -> bool { self.p.saturating_sub((self.n / 16) as usize * 2) > self.d.len() + 2 }
}

/// Árvore de Huffman canônica: quantos códigos e quais símbolos por comprimento.
#[derive(Default)]
struct Huff { conta: [u32; 17], ordem: Vec<u16> }

impl Huff {
    fn nova(comp: &[u8]) -> Self {
        let mut h = Huff::default();
        for l in 1..=16u8 {
            for (s, _) in comp.iter().enumerate().filter(|(_, &c)| c == l) {
                h.conta[l as usize] += 1;
                h.ordem.push(s as u16);
            }
        }
        h
    }
    fn le(&self, f: &mut Fluxo) -> Option<u32> {
        let (mut codigo, mut primeiro, mut base) = (0u32, 0u32, 0u32);
        for l in 1..17 {
            codigo = (codigo << 1) | f.le(1);
            primeiro <<= 1;
            if codigo.wrapping_sub(primeiro) < self.conta[l] { return self.ordem.get((base + codigo - primeiro) as usize).map(|&s| s as u32); }
            base += self.conta[l];
            primeiro += self.conta[l];
        }
        None
    }
}

fn comprimentos(f: &mut Fluxo, comp: &mut [u8], de: usize, ate: usize) -> Option<()> {
    let pre: [u8; 20] = std::array::from_fn(|_| f.le(4) as u8);
    let pre = Huff::nova(&pre);
    let muda = |antes: u8, z: u32| ((antes as u32 + 17 - z) % 17) as u8;
    let mut x = de;
    while x < ate {
        let z = pre.le(f)?;
        let (n, v) = match z {
            17 => (4 + f.le(4), Some(0)),
            18 => (20 + f.le(5), Some(0)),
            19 => {
                let n = 4 + f.le(1);
                let z = pre.le(f)?;
                if z > 16 { return None; }
                (n, Some(muda(*comp.get(x)?, z)))
            }
            _ => (1, None),
        };
        for _ in 0..n {
            let c = comp.get_mut(x)?;
            *c = v.unwrap_or_else(|| muda(*c, z));
            x += 1;
        }
    }
    Some(())
}

const CASAS: usize = 30;

/// Por casa: quantos bits a mais ela lê e de onde ela começa.
const VOLTAS: [(u32, u32); CASAS] = {
    let mut v = [(0, 0); CASAS];
    let (mut k, mut base) = (0, 0);
    while k < CASAS {
        let e = if k < 4 { 0 } else { k as u32 / 2 - 1 };
        v[k] = (e, base);
        base += 1 << e;
        k += 1;
    }
    v
};

/// Um pedaço comprimido, que nunca depende do anterior: janela de 32 KB.
fn lzx(d: &[u8], tam: usize) -> Option<Vec<u8>> {
    let mut f = Fluxo { d, p: 0, buf: 0, n: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(tam);
    let (mut cp, mut cl) = ([0u8; 256 + CASAS * 8], [0u8; 249]);
    let (mut hp, mut hl, mut ha) = (Huff::default(), Huff::default(), Huff::default());
    let mut r = [1usize; 3];
    if f.le(1) == 1 { f.le(16); f.le(16); }
    while out.len() < tam {
        let tipo = f.le(3);
        let falta = ((f.le(16) << 8) | f.le(8)) as usize;
        let fim = (out.len() + falta).min(tam);
        if falta == 0 || f.passou() { return None; }
        match tipo {
            1 | 2 => {
                if tipo == 2 { ha = Huff::nova(&std::array::from_fn::<u8, 8, _>(|_| f.le(3) as u8)); }
                let n = cp.len();
                comprimentos(&mut f, &mut cp, 0, 256)?;
                comprimentos(&mut f, &mut cp, 256, n)?;
                hp = Huff::nova(&cp);
                comprimentos(&mut f, &mut cl, 0, 249)?;
                hl = Huff::nova(&cl);
            }
            3 => {
                // Sem compressão: volta às palavras inteiras que ainda estavam no balde.
                let mut p = f.p.checked_sub((f.n / 16) as usize * 2)?;
                for v in &mut r { *v = le32(d, p)? as usize; p += 4; }
                let n = fim - out.len();
                out.extend_from_slice(d.get(p..p + n)?);
                f = Fluxo { d, p: p + n + (n & 1), buf: 0, n: 0 };
                continue;
            }
            _ => return None,
        }
        while out.len() < fim {
            let m = hp.le(&mut f)?;
            if m < 256 { out.push(m as u8); continue; }
            let m = m - 256;
            let mut comp = (m & 7) as usize + 2;
            if m & 7 == 7 { comp += hl.le(&mut f)? as usize; }
            let volta = match m >> 3 {
                0 => r[0],
                1 => { r.swap(0, 1); r[0] }
                2 => { r.swap(0, 2); r[0] }
                casa => {
                    let (e, base) = VOLTAS[casa as usize];
                    let resto = if tipo == 2 && e >= 3 { (f.le(e - 3) << 3) + ha.le(&mut f)? } else { f.le(e) };
                    let v = (base + resto) as usize - 2;
                    r = [v, r[0], r[1]];
                    v
                }
            };
            if volta == 0 || volta > out.len() || f.passou() { return None; }
            for _ in 0..comp.min(tam - out.len()) { out.push(out[out.len() - volta]); }
        }
    }
    Some(out)
}

/// Um bloco comprimido inteiro: pedaços de até 32 KB, cada um com os tamanhos dele na frente.
fn expande(b: &[u8]) -> Option<Vec<u8>> {
    let (mut p, mut out) = (0usize, Vec::new());
    while p + 12 <= b.len() {
        let (comp, onde, tam) = (le32(b, p)? as usize, le32(b, p + 4)? as usize, le32(b, p + 8)? as usize);
        if comp == 0 { break; }
        if onde != out.len() || tam > 0x8000 || out.len() > 32 << 20 { return None; }
        out.extend(lzx(b.get(p + 12..(p + 12).checked_add(comp)?)?, tam)?);
        p += 12 + comp;
    }
    (!out.is_empty()).then_some(out)
}

// ---- STRB ------------------------------------------------------------------------------------

const B_ANIMACAO: u32 = 1;
const B_TEXTURA: u32 = 2;
const B_MODELO: u32 = 3;
const B_FORMA: u32 = 4;
const B_CORES: u32 = 7;

/// O bloco pedido de um arquivo STRB.
fn bloco(d: &[u8], qual: u32) -> Option<&[u8]> {
    if d.get(..4)? != b"STRB" { return None; }
    let (guarda, pequeno) = (*d.get(4)? != 0, *d.get(5)? != 0);
    let (ti, tt) = (*d.get(0x16)? as usize, *d.get(0x17)? as usize);
    let alinha = if guarda { (*d.get(0x1A)? as usize).max(1) } else { 1 };
    if ti == 0 || tt == 0 || ti > 4 || tt > 4 || alinha > 64 { return None; }
    let sobe = |v: usize| v.div_ceil(alinha) * alinha;
    let num = |p: usize, n: usize| -> Option<usize> {
        let b = d.get(p..p + n)?;
        let soma = |a: usize, &x: &u8| (a << 8) | x as usize;
        Some(if pequeno { b.iter().rev().fold(0, soma) } else { b.iter().fold(0, soma) })
    };
    let cab = sobe(ti + 2 * tt);
    let mut p = sobe(if guarda { 30 } else { 26 });
    while p + cab <= d.len() {
        let (id, tam) = (num(p, ti)?, num(p + ti, tt)?);
        if id as u32 == qual { return d.get(p + cab..(p + cab).checked_add(tam)?); }
        p = p + cab + sobe(tam);
    }
    None
}

// ---- Medidas arredondadas --------------------------------------------------------------------

/// Três eixos arredondados: o mínimo e quantos bits cada um gasta (146 bits de cabeçalho).
#[derive(Clone, Copy, Default)]
struct Grupo { min: [f32; 3], w: [u32; 3] }

impl Grupo {
    const BITS: u64 = 146;
    fn le(d: &[u8], p: u64) -> Option<Grupo> {
        if bits(d, p, 32) != PASSO { return None; }
        let min: [f32; 3] = std::array::from_fn(|a| f32::from_bits(bits(d, p + 32 + 32 * a as u64, 32)));
        let w: [u32; 3] = std::array::from_fn(|a| bits(d, p + 128 + 6 * a as u64, 6));
        (min.iter().all(|v| v.is_finite()) && w.iter().all(|&w| w <= 32)).then_some(Grupo { min, w })
    }
    fn total(&self) -> u64 { self.w.iter().sum::<u32>() as u64 }
    fn valor(&self, d: &[u8], p: &mut u64) -> [f32; 3] {
        std::array::from_fn(|a| {
            let q = bits(d, *p, self.w[a]);
            *p += self.w[a] as u64;
            self.min[a] + q as f32 * f32::from_bits(PASSO) * EIXO[a]
        })
    }
}

/// Como um vértice está guardado: a posição e quatro campos (normal, pesos, ossos e cor), cada um
/// com uma base que se soma ao que está gravado.
struct Feitio { pos: Grupo, campo: [(u32, u32); 4], total: u64, primeiro: u64 }

impl Feitio {
    fn le(d: &[u8], p: usize) -> Option<Feitio> {
        if p.checked_add(51)? > d.len() { return None; }
        let g = Grupo::le(d, p as u64 * 8)?;
        let s = p as u64 * 8 + Grupo::BITS;
        let campo: [(u32, u32); 4] = std::array::from_fn(|k| (bits(d, s + 64 * k as u64, 32), bits(d, s + 64 * k as u64 + 32, 32)));
        if campo.iter().any(|c| c.1 > 32) { return None; }
        let total = g.total() + campo.iter().map(|c| c.1 as u64).sum::<u64>();
        Some(Feitio { pos: g, campo, total, primeiro: s + 256 })
    }
    fn vertice(&self, d: &[u8], p: &mut u64) -> Vertice {
        let pos = self.pos.valor(d, p);
        let c: [u32; 4] = std::array::from_fn(|k| {
            let v = self.campo[k].0.wrapping_add(bits(d, *p, self.campo[k].1));
            *p += self.campo[k].1 as u64;
            v
        });
        let com_sinal = |v: u32, de: u32, n: u32| (((v >> de) << (32 - n)) as i32 >> (32 - n)) as f32 / ((1 << (n - 1)) - 1) as f32;
        let normal = normaliza([com_sinal(c[0], 0, 11), com_sinal(c[0], 11, 11), com_sinal(c[0], 22, 10)]);
        Vertice { pos, normal, pesos: c[1].to_le_bytes(), ossos: c[2].to_le_bytes(), uv: [[0.0; 2]; 6] }
    }
}

pub(crate) fn normaliza(v: [f32; 3]) -> [f32; 3] {
    let t = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if t > 0.0 { v.map(|x| x / t) } else { v }
}

/// Um número de 16 bits em ponto flutuante.
fn meio(h: u32) -> f32 {
    let (s, e, m) = ((h >> 15) & 1, (h >> 10) & 31, h & 1023);
    let v = match e { 0 => m as f32 * 2f32.powi(-24), 31 => 0.0, _ => (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15) };
    if s == 1 { -v } else { v }
}

// ---- Modelo ----------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Vertice { pub pos: [f32; 3], pub normal: [f32; 3], pub pesos: [u8; 4], pub ossos: [u8; 4], pub uv: [[f32; 2]; 6] }

pub struct Malha { pub v: Vec<Vertice>, pub tri: Vec<[u16; 3]>, pub material: usize, conjuntos: usize }

/// Uma textura já aberta, em RGBA, com os quadros dela em fila (a boca e os olhos têm 14).
#[derive(Clone, Default)]
pub struct Textura { pub l: usize, pub a: usize, pub quadros: usize, pub px: Vec<[u8; 4]> }

/// Uma textura presa a um material: qual, por qual conjunto de coordenadas, e se repete na borda.
#[derive(Clone, Copy)]
pub struct Preso { pub papel: u32, pub textura: usize, pub uv: usize, pub repete: bool }

#[derive(Default)]
pub struct Material { pub tecnica: u32, pub presos: Vec<Preso>, pub valores: Vec<(u32, [f32; 4])> }

impl Material {
    pub fn preso(&self, papel: u32) -> Option<&Preso> { self.presos.iter().find(|p| p.papel == papel) }
    pub fn valor(&self, papel: u32) -> Option<[f32; 4]> { self.valores.iter().find(|p| p.0 == papel).map(|p| p.1) }
}

#[derive(Default)]
pub struct Modelo { pub malhas: Vec<Malha>, pub texturas: Vec<Textura>, pub materiais: Vec<Material>, pub cores: Option<[u32; 3]> }

fn abre_malha(d: &[u8], q: usize) -> Option<(Malha, usize)> {
    let n = le32(d, q)? as usize;
    let f = Feitio::le(d, q + 4)?;
    if n == 0 || n > 65535 { return None; }
    let wi = (usize::BITS - (n - 1).leading_zeros()).max(1);
    // Quantas coordenadas de textura há não está escrito: é o número depois do qual vem um
    // cabeçalho de índices que faz sentido.
    let (meias, conta, primeiro) = (0..=12usize).step_by(2).find_map(|h| {
        let cab = (f.primeiro + (f.total + 16 * h as u64) * n as u64).div_ceil(8) as usize;
        let c = le32(d, cab)? as usize;
        let serve = le16(d, cab + 4)? == 0 && le16(d, cab + 6)? == wi && c % 3 == 0 && c > 0
            && (cab + 8) as u64 * 8 + c as u64 * wi as u64 <= d.len() as u64 * 8;
        serve.then_some((h, c, (cab + 8) as u64 * 8))
    })?;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let mut p = f.primeiro + (f.total + 16 * meias as u64) * i as u64;
        let mut x = f.vertice(d, &mut p);
        for h in 0..meias { x.uv[h / 2][h % 2] = meio(bits(d, p + 16 * h as u64, 16)); }
        v.push(x);
    }
    let mut tri = Vec::with_capacity(conta / 3);
    for t in 0..conta / 3 {
        let i: [u16; 3] = std::array::from_fn(|k| bits(d, primeiro + (3 * t + k) as u64 * wi as u64, wi) as u16);
        if i.iter().any(|&i| i as usize >= n) { return None; }
        tri.push(i);
    }
    Some((Malha { v, tri, material: 0, conjuntos: meias / 2 }, (primeiro + conta as u64 * wi as u64).div_ceil(8) as usize))
}

impl Modelo {
    /// O modelo de um arquivo STRB.
    pub fn abre(strb: &[u8]) -> Option<Modelo> {
        let d = expande(bloco(strb, B_MODELO)?)?;
        let (quantas, texturas) = (le32(&d, 20)? as usize, le32(&d, 24)? as usize);
        if quantas > 64 || texturas > 32 { return None; }
        let mut m = Modelo::default();
        let mut partes: Vec<(usize, usize)> = Vec::new();
        let mut de = 0usize;
        for k in 0..quantas {
            let marca = PASSO.to_le_bytes();
            let q = de + d.get(de + 4..)?.windows(4).position(|w| w == marca)?;
            if k == 0 || q > de { partes.push((if k == 0 { 0x30 } else { de }, q)); }
            let (mut malha, fim) = abre_malha(&d, q)?;
            malha.material = partes.len() - 1;
            m.malhas.push(malha);
            de = fim;
        }
        if quantas == 0 { return Some(m); }
        for _ in 0..texturas {
            let (t, vazia) = Textura::cabecalho(d.get(de + 8..de + 41)?)?;
            de += 41;
            m.texturas.push(if vazia {
                Textura::default()
            } else {
                let (t, usou) = t.pinta(d.get(de..)?)?;
                de += usou;
                t
            });
        }
        for (cab, fim) in partes {
            let mut mat = Material { tecnica: le32(&d, cab)?, ..Default::default() };
            if fim < cab + 33 { return None; }
            for r in d.get(cab + 33..fim)?.chunks_exact(24) {
                let papel = le32(r, 4)?;
                match le32(r, 0)? {
                    1 => {
                        let (textura, uv) = (le16(r, 8)? as usize, le16(r, 10)? as usize);
                        if textura >= m.texturas.len() { return None; }
                        mat.presos.push(Preso { papel, textura, uv, repete: le32(r, 12)? != 0 });
                    }
                    3 => mat.valores.push((papel, [lef(r, 8)?, lef(r, 12)?, lef(r, 16)?, lef(r, 20)?])),
                    _ => {}
                }
            }
            m.materiais.push(mat);
        }
        // As três cores com que a peça vem de fábrica.
        m.cores = bloco(strb, B_CORES).and_then(|b| {
            let n = le32(b, 0)? as usize;
            if n == 0 || n > 64 || 4 + 24 * n != b.len() { return None; }
            Some([le32(b, 4)?, le32(b, 12)?, le32(b, 20)?])
        });
        Some(m)
    }
}

// ---- Texturas --------------------------------------------------------------------------------

struct Cabeca { dxt5: bool, l: usize, a: usize, quadros: usize }

impl Textura {
    /// O cabeçalho de 33 bytes: `(ele, se o lugar está vazio)`.
    fn cabecalho(h: &[u8]) -> Option<(Cabeca, bool)> {
        let (l, a, quadros) = (le32(h, 4)? as usize, le32(h, 8)? as usize, le32(h, 20)? as usize);
        let dxt5 = match h[0] & 63 { 0x12 => false, 0x14 => true, _ => return None };
        let certo = |v: usize| (4..=1024).contains(&v) && v % 4 == 0;
        if h[0] >> 6 != 1 || !certo(l) || !certo(a) || quadros == 0 || quadros > 64 { return None; }
        Some((Cabeca { dxt5, l, a, quadros }, le32(h, 24)? & 1 == 1))
    }

    /// A textura de um traço do rosto.
    pub fn abre(strb: &[u8]) -> Option<Textura> {
        let d = expande(bloco(strb, B_TEXTURA)?)?;
        let (t, vazia) = Textura::cabecalho(d.get(..33)?)?;
        if vazia { return None; }
        t.pinta(&d[33..]).map(|t| t.0)
    }

    pub fn quadro(&self, n: usize) -> &[[u8; 4]] {
        let tam = self.l * self.a;
        let n = if n < self.quadros { n } else { 0 };
        self.px.get(tam * n..tam * (n + 1)).unwrap_or(&[])
    }
}

impl Cabeca {
    /// Abre os blocos DXT, com os bytes trocados de dois em dois como o console guarda.
    fn pinta(&self, d: &[u8]) -> Option<(Textura, usize)> {
        let tb = if self.dxt5 { 16 } else { 8 };
        let (bl, ba) = (self.l / 4, self.a / 4);
        let usa = bl * ba * tb * self.quadros;
        let d = d.get(..usa)?;
        let mut px = vec![[0u8; 4]; self.l * self.a * self.quadros];
        for (i, b) in d.chunks_exact(tb).enumerate() {
            let mut c = [0u8; 16];
            for k in 0..tb { c[k] = b[k ^ 1]; }
            let cor = &c[tb - 8..tb];
            let (a0, a1) = (c[0] as u32, c[1] as u32);
            let alfa: [u8; 8] = std::array::from_fn(|k| match k as u32 {
                0 => a0 as u8,
                1 => a1 as u8,
                k if a0 > a1 => (((8 - k) * a0 + (k - 1) * a1) / 7) as u8,
                k if k < 6 => (((6 - k) * a0 + (k - 1) * a1) / 5) as u8,
                6 => 0,
                _ => 255,
            });
            let ia = c[2..8].iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64);
            let (c0, c1) = (u16::from_le_bytes([cor[0], cor[1]]), u16::from_le_bytes([cor[2], cor[3]]));
            let abre = |c: u16| -> [u32; 3] {
                let (r, g, b) = ((c >> 11) as u32, (c >> 5 & 63) as u32, (c & 31) as u32);
                [(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2)]
            };
            let (r0, r1) = (abre(c0), abre(c1));
            let m = |p: u32, q: u32, d: u32| -> [u8; 4] {
                let v: [u32; 3] = std::array::from_fn(|x| (r0[x] * p + r1[x] * q) / d);
                [v[0] as u8, v[1] as u8, v[2] as u8, 255]
            };
            let paleta = if self.dxt5 || c0 > c1 { [m(1, 0, 1), m(0, 1, 1), m(2, 1, 3), m(1, 2, 3)] } else { [m(1, 0, 1), m(0, 1, 1), m(1, 1, 2), [0; 4]] };
            let ic = u32::from_le_bytes([cor[4], cor[5], cor[6], cor[7]]);
            let (bx, by, bq) = (i % bl, i / bl % ba, i / (bl * ba));
            for k in 0..16 {
                let mut p = paleta[(ic >> (2 * k) & 3) as usize];
                if self.dxt5 { p[3] = alfa[(ia >> (3 * k) & 7) as usize]; }
                px[(bq * self.a + by * 4 + k / 4) * self.l + bx * 4 + k % 4] = p;
            }
        }
        Some((Textura { l: self.l, a: self.a, quadros: self.quadros, px }, usa))
    }
}

// ---- Formas ----------------------------------------------------------------------------------

/// O que uma peça faz no corpo (ou um traço no rosto): esconde triângulos e muda vértices.
#[derive(Default)]
pub struct Forma { pub alvo: u16, pub some: Vec<u16>, muda: Vec<(u32, Vertice)>, indices: usize }

impl Forma {
    pub fn abre(strb: &[u8]) -> Option<Forma> {
        let b = bloco(strb, B_FORMA)?;
        if b.get(16..24)? != CAUDA || le32(b, 24)? != 0 { return None; }
        let (n, indices, w) = (le32(b, 0)? as usize, le32(b, 4)? as usize, le32(b, 28)?);
        if n > 0xFFFF || w > 16 { return None; }
        let fim = 32 + (n * w as usize).div_ceil(8);
        if fim > b.len() { return None; }
        let some = (0..n).map(|k| bits(b, 256 + k as u64 * w as u64, w) as u16).collect();
        let mut muda = Vec::new();
        if let (Some(quantos), Some(wd)) = (le32(b, fim), le32(b, fim + 28)) {
            let f = Feitio::le(b, fim + 32)?;
            let cada = wd as u64 + f.total;
            if quantos > 0xFFFF || wd > 32 || f.primeiro + cada * quantos as u64 > b.len() as u64 * 8 { return None; }
            for i in 0..quantos as u64 {
                let mut p = f.primeiro + cada * i;
                let onde = bits(b, p, wd);
                p += wd as u64;
                muda.push((onde, f.vertice(b, &mut p)));
            }
        }
        Some(Forma { alvo: le16(b, 12)? as u16, some, muda, indices })
    }

    /// Muda os vértices do alvo. Falso quando a forma é de outro modelo.
    pub fn aplica(&self, m: &mut Modelo) -> bool {
        let Some(primeira) = m.malhas.first() else { return false };
        if m.malhas.iter().map(|x| x.tri.len() * 6).sum::<usize>() != self.indices { return false; }
        let cada = 28 + 4 * primeira.conjuntos;
        for (onde, novo) in &self.muda {
            let mut v = *onde as usize / cada;
            for x in &mut m.malhas {
                if v < x.v.len() {
                    let uv = x.v[v].uv;
                    x.v[v] = Vertice { uv, ..*novo };
                    break;
                }
                v -= x.v.len();
            }
        }
        true
    }
}

// ---- Esqueleto e pose ------------------------------------------------------------------------

/// De quem cada osso é filho. Os filhos vêm sempre depois dos pais.
pub const PAIS: [u8; OSSOS] = [
    255, 0, 0, 0, 0, 1, 2, 2, 3, 3, 1, 6, 5, 6, 5, 8, 5, 8, 5, 14, 12, 11, 16, 15, 14, 20, 20, 20, 22, 22, 22, 25, 25, 25, 28, 28, 28,
    33, 33, 33, 33, 33, 33, 33, 36, 36, 36, 36, 36, 36, 36, 37, 38, 39, 40, 43, 44, 45, 46, 47, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60,
];

/// Onde cada osso gira, com o corpo de braços abertos. O pacote não traz o esqueleto: cada eixo
/// é o meio da pele que o osso divide com o resto do corpo.
pub struct Esqueleto(pub [[f32; 3]; OSSOS]);

impl Esqueleto {
    pub fn do_corpo(m: &Modelo) -> Option<Esqueleto> {
        let mut soma = [[0f64; 4]; OSSOS];
        for v in m.malhas.iter().flat_map(|m| &m.v) {
            for i in 0..4 {
                for j in i + 1..4 {
                    let (mut a, mut b) = (v.ossos[i] as usize, v.ossos[j] as usize);
                    let peso = v.pesos[i].min(v.pesos[j]) as f64;
                    if peso == 0.0 || a >= OSSOS || b >= OSSOS { continue; }
                    while a != b {
                        let fundo = if a > b { &mut a } else { &mut b };
                        for c in 0..3 { soma[*fundo][c] += peso * v.pos[c] as f64; }
                        soma[*fundo][3] += peso;
                        *fundo = PAIS[*fundo] as usize;
                    }
                }
            }
        }
        if soma[2][3] == 0.0 || soma[3][3] == 0.0 { return None; }
        let mut p = [[0f32; 3]; OSSOS];
        for b in 1..OSSOS { if soma[b][3] > 0.0 { p[b] = std::array::from_fn(|c| (soma[b][c] / soma[b][3]) as f32); } }
        p[0] = std::array::from_fn(|c| 0.5 * (p[2][c] + p[3][c]));
        for b in 1..OSSOS { if soma[b][3] == 0.0 { p[b] = p[PAIS[b] as usize]; } }
        Some(Esqueleto(p))
    }

    /// As matrizes 3x4 que levam cada vértice do corpo parado para a pose.
    pub fn matrizes(&self, pose: &Pose) -> [[f32; 12]; OSSOS] {
        let mut mundo = [[0f32; 12]; OSSOS];
        let mut pele = [[0f32; 12]; OSSOS];
        for (b, o) in pose.0.iter().enumerate().take(OSSOS) {
            let r = matriz(o.gira);
            let pai = PAIS[b] as usize;
            let base: [f32; 3] = if b == 0 { self.0[0] } else { std::array::from_fn(|c| self.0[b][c] - self.0[pai][c]) };
            let local: [f32; 12] = std::array::from_fn(|k| if k % 4 == 3 { base[k / 4] + o.anda[k / 4] } else { r[k / 4][k % 4] * o.escala[k % 4] });
            mundo[b] = if b == 0 { local } else { compoe(&mundo[pai], &local) };
            let mut s = mundo[b];
            for l in 0..3 { s[4 * l + 3] -= s[4 * l] * self.0[b][0] + s[4 * l + 1] * self.0[b][1] + s[4 * l + 2] * self.0[b][2]; }
            pele[b] = s;
        }
        pele
    }
}

fn compoe(a: &[f32; 12], b: &[f32; 12]) -> [f32; 12] {
    std::array::from_fn(|k| {
        let (l, c) = (k / 4 * 4, k % 4);
        a[l] * b[c] + a[l + 1] * b[4 + c] + a[l + 2] * b[8 + c] + if c == 3 { a[l + 3] } else { 0.0 }
    })
}

fn matriz([x, y, z, w]: [f32; 4]) -> [[f32; 3]; 3] {
    [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
     [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
     [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)]]
}

/// Quanto um osso saiu do lugar parado.
#[derive(Clone, Copy)]
pub struct Osso { pub anda: [f32; 3], pub gira: [f32; 4], pub escala: [f32; 3] }

#[derive(Clone)]
pub struct Pose(pub Vec<Osso>);

impl Pose {
    pub fn parada() -> Pose { Pose(vec![Osso { anda: [0.0; 3], gira: [0.0, 0.0, 0.0, 1.0], escala: [1.0; 3] }; OSSOS]) }

    /// Do meio de uma pose para a outra: `t` de 0 a 1.
    pub fn entre(&self, b: &Pose, t: f32) -> Pose {
        let mistura = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t) };
        Pose(self.0.iter().zip(&b.0).map(|(a, b)| {
            let lado = if a.gira.iter().zip(&b.gira).map(|(x, y)| x * y).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
            let g: [f32; 4] = std::array::from_fn(|k| a.gira[k] * (1.0 - t) + b.gira[k] * t * lado);
            let n = g.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
            Osso { anda: mistura(a.anda, b.anda), gira: g.map(|x| x / n), escala: mistura(a.escala, b.escala) }
        }).collect())
    }
}

/// Uma animação do console, com os quadros já abertos.
pub struct Animacao { pub por_segundo: f32, pub quadros: Vec<Pose> }

impl Animacao {
    pub fn abre(strb: &[u8]) -> Option<Animacao> {
        const CANAIS: usize = OSSOS * 3;
        const QUADROS: u64 = 0x30 * 8 + 216 * Grupo::BITS;
        let b = bloco(strb, B_ANIMACAO)?;
        let (n, fps) = (le32(b, 0)? as usize, lef(b, 4)?);
        if le32(b, 8)? as usize != OSSOS || n == 0 || n > 4000 || !(1.0..=120.0).contains(&fps) { return None; }
        // A tabela lista os ossos de trás para a frente; os quadros, em ordem.
        let mut canal = vec![[Grupo::default(); 3]; OSSOS];
        let mut por_quadro = 0;
        for t in 0..CANAIS {
            let g = Grupo::le(b, 0x30 * 8 + t as u64 * Grupo::BITS)?;
            por_quadro += g.total();
            canal[OSSOS - 1 - t / 3][t % 3] = g;
        }
        if QUADROS + por_quadro * n as u64 > b.len() as u64 * 8 { return None; }
        let mut p = QUADROS;
        let quadros = (0..n).map(|_| Pose(canal.iter().map(|c| {
            let (anda, log, escala) = (c[0].valor(b, &mut p), c[1].valor(b, &mut p), c[2].valor(b, &mut p));
            // O giro é o eixo vezes metade do ângulo.
            let meio = (log[0] * log[0] + log[1] * log[1] + log[2] * log[2]).sqrt();
            let k = if meio > 1e-8 { meio.sin() / meio } else { 1.0 };
            Osso { anda, gira: [log[0] * k, log[1] * k, log[2] * k, meio.cos()], escala }
        }).collect())).collect();
        Some(Animacao { por_segundo: fps, quadros })
    }

    pub fn dura(&self) -> f32 { self.quadros.len() as f32 / self.por_segundo }

    /// A pose no segundo `t`, em roda.
    pub fn em(&self, t: f32) -> Pose {
        let f = (t.max(0.0) * self.por_segundo) % self.quadros.len() as f32;
        let i = (f as usize).min(self.quadros.len() - 1);
        self.quadros[i].entre(&self.quadros[(i + 1) % self.quadros.len()], f - i as f32)
    }
}

// ---- O pacote do console ---------------------------------------------------------------------

/// Uma peça do índice.
#[derive(Clone, Debug)]
pub struct Peca {
    pub nome: String,
    pub mascara: u32,
    /// 1 homem, 2 mulher, 3 os dois.
    pub genero: u8,
    /// A peça ligada a esta: `(máscara, número)`.
    pub liga: Option<(u32, u16)>,
    pub(crate) ini: u32,
    pub(crate) tam: u32,
}

/// O `FFFE07DF00000002` da atualização do console, com o índice na memória e o resto no disco.
pub struct Pacote { arq: Mutex<File>, base: u64, dobra: u32, comeco: u32, pub pecas: Vec<Peca> }

const BLOCO: u64 = 0x1000;

impl Pacote {
    pub fn abre(caminho: &Path, idioma: usize) -> Option<Pacote> {
        let mut arq = File::open(caminho).ok()?;
        let mut cab = vec![0u8; 0x3A0];
        arq.read_exact(&mut cab).ok()?;
        if ![b"PIRS", b"LIVE", b"CON "].iter().any(|m| cab.starts_with(*m)) { return None; }
        let base = (be32(&cab, 0x340)? as u64).div_ceil(BLOCO) * BLOCO;
        let dobra = if cab[0x379 + 2] & 1 == 1 { 0 } else { 1 };
        let u24 = |b: &[u8], p: usize| Some(le16(b, p)? | (*b.get(p + 2)? as u32) << 16);
        let mut p = Pacote { arq: Mutex::new(arq), base, dobra, comeco: 0, pecas: Vec::new() };
        let tabela = p.bloco_inteiro(u24(&cab, 0x379 + 5)?)?;
        let nome = b"AvatarAssetPack.toc";
        let e = tabela.chunks_exact(0x40).find(|e| (e[0x28] & 63) as usize == nome.len() && e.starts_with(nome))?;
        // O índice do console é um arquivo só, em blocos seguidos.
        if e[0x28] & 0x40 == 0 { return None; }
        p.comeco = u24(e, 0x2F)?;
        p.pecas = p.indice(be32(e, 0x34)?, idioma)?;
        Some(p)
    }

    fn onde(&self, bloco: u32) -> u64 {
        const T: u32 = 170;
        const T2: u32 = T * T;
        let bloco = bloco.min(1 << 24);
        let mut n = (((bloco + T) / T) << self.dobra) + bloco;
        if bloco >= T {
            n += ((bloco + T2) / T2) << self.dobra;
            if bloco >= T2 { n += 1 << self.dobra; }
        }
        self.base + n as u64 * BLOCO
    }

    fn bloco_inteiro(&self, b: u32) -> Option<Vec<u8>> {
        let mut v = vec![0u8; BLOCO as usize];
        let mut a = self.arq.lock().ok()?;
        a.seek(SeekFrom::Start(self.onde(b))).ok()?;
        a.read_exact(&mut v).ok()?;
        Some(v)
    }

    fn trecho(&self, de: u32, tam: u32) -> Option<Vec<u8>> {
        if tam > 32 << 20 { return None; }
        let mut out = Vec::with_capacity(tam as usize);
        let (mut p, fim) = (de as u64, de as u64 + tam as u64);
        let mut a = self.arq.lock().ok()?;
        while p < fim {
            let b = self.comeco.checked_add((p / BLOCO) as u32)?;
            let (mut n, mut k) = (BLOCO - p % BLOCO, b);
            while p + n < fim && self.onde(k + 1) == self.onde(k) + BLOCO { n += BLOCO; k += 1; }
            let n = n.min(fim - p);
            a.seek(SeekFrom::Start(self.onde(b) + p % BLOCO)).ok()?;
            let antes = out.len();
            out.resize(antes + n as usize, 0);
            a.read_exact(&mut out[antes..]).ok()?;
            p += n;
        }
        Some(out)
    }

    fn indice(&self, total: u32, idioma: usize) -> Option<Vec<Peca>> {
        let cab = self.trecho(0, 0x30)?;
        let (versao, n, idiomas) = (be32(&cab, 0x18)?, be32(&cab, 0x1C)? as usize, be32(&cab, 0x28)? as usize);
        if versao != 2 || n == 0 || n > 0x10000 || idiomas == 0 || idiomas > 64 { return None; }
        let cada = 0xBC + 4 * idiomas + 8;
        let idioma = if idioma < idiomas { idioma } else { 0 };
        let r = self.trecho(0x30, u32::try_from(cada * n).ok()?)?;
        let (mut v, mut nomes) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for e in r.chunks_exact(cada) {
            let (ini, tam) = (be32(e, cada - 8)?, be32(e, cada - 4)?);
            if ini.checked_add(tam)? > total { return None; }
            let l = &e[0x9C..0xAC];
            let liga = if l[8..] == CAUDA { Some((be32(l, 0)?, be16(l, 4)? as u16)) } else { None };
            nomes.push(be32(e, 0xBC + 4 * idioma)?);
            v.push(Peca { nome: String::new(), mascara: be32(e, 0)?, genero: e[4], liga, ini, tam });
        }
        // Os nomes ficam entre o índice e a primeira peça: lê de uma vez.
        let de = 0x30 + (cada * n) as u32;
        let ate = v.iter().filter(|p| p.tam > 0).map(|p| p.ini).min()?.min(total);
        if ate > de {
            let t = self.trecho(de, ate - de)?;
            for (p, &o) in v.iter_mut().zip(&nomes) {
                let Some(b) = o.checked_sub(de).and_then(|o| t.get(o as usize..)) else { continue };
                let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|&c| c != 0).take(96).collect();
                p.nome = String::from_utf16_lossy(&u);
            }
        }
        Some(v)
    }

    /// O arquivo STRB de uma peça.
    pub fn arquivo(&self, n: usize) -> Option<Vec<u8>> {
        let p = self.pecas.get(n)?;
        if p.tam == 0 { return None; }
        self.trecho(p.ini, p.tam)
    }
}

// ---- A descrição -----------------------------------------------------------------------------

/// As cores do rosto, na ordem da descrição.
pub mod cor {
    pub const PELE: usize = 0;
    pub const CABELO: usize = 1;
    pub const BOCA: usize = 2;
    pub const OLHOS: usize = 3;
    pub const SOBRANCELHA: usize = 4;
    pub const SOMBRA: usize = 5;
    pub const BARBA: usize = 6;
    pub const TRACO1: usize = 7;
    pub const TRACO2: usize = 8;
}

/// Uma coisa vestida: o nome dela (16 bytes), onde vai e as três cores.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Item { pub id: [u8; 16], pub lugares: u32, pub cores: [u32; 3] }

/// O avatar de alguém nos 1000 bytes que o Xbox 360 guarda no perfil: é o mesmo arquivo que o
/// console, o 360sona e o editor recompilado leem e gravam.
#[derive(Clone, PartialEq)]
#[derive(Debug)]
pub struct Descricao(Vec<u8>);

impl Descricao {
    pub const TAMANHO: usize = 1000;
    const TRACOS: usize = 0x0C;
    const CORES: usize = 0xFC;
    const ITENS: usize = 0x120;
    /// Quantos traços e quantas coisas cabem.
    pub const CABEM: usize = 15;

    pub fn le(b: &[u8]) -> Option<Descricao> {
        let d = Descricao(b.get(..Self::TAMANHO)?.to_vec());
        // O corpo é sempre uma peça do console, com este meio de nome: sem nenhuma, não é avatar.
        d.itens().iter().any(|i| i.id[8..12] == CAUDA[..4]).then_some(d)
    }

    pub fn nova() -> Descricao { Descricao(vec![0; Self::TAMANHO]) }
    pub fn bytes(&self) -> &[u8] { &self.0 }

    /// O número da peça no pacote; `None` para o que se comprava à parte.
    pub fn do_pacote(id: &[u8; 16]) -> Option<usize> { (id[8..] == CAUDA).then(|| u16::from_be_bytes([id[4], id[5]]) as usize) }

    pub fn id(p: &Peca, n: usize) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[..4].copy_from_slice(&p.mascara.to_be_bytes());
        b[4..6].copy_from_slice(&(n as u16).to_be_bytes());
        b[6..8].copy_from_slice(&(p.genero as u16).to_be_bytes());
        b[8..].copy_from_slice(&CAUDA);
        b
    }

    fn id_em(&self, p: usize) -> Option<[u8; 16]> {
        let b: [u8; 16] = self.0.get(p..p + 16)?.try_into().ok()?;
        (b != [0; 16]).then_some(b)
    }

    /// Os traços do rosto. A conta traz números soltos nos lugares vagos: sem o fim do nome, não é peça.
    pub fn tracos(&self) -> Vec<[u8; 16]> { (0..Self::CABEM).filter_map(|k| self.id_em(Self::TRACOS + 16 * k)).filter(|id| id[8..] != [0; 8]).collect() }

    pub fn itens(&self) -> Vec<Item> {
        (0..Self::CABEM).filter_map(|k| {
            let p = Self::ITENS + 32 * k;
            Some(Item { id: self.id_em(p)?, lugares: be16(&self.0, p + 16)?, cores: [be32(&self.0, p + 20)?, be32(&self.0, p + 24)?, be32(&self.0, p + 28)?] })
        }).collect()
    }

    pub fn cor(&self, k: usize) -> u32 { be32(&self.0, Self::CORES + 4 * k).unwrap_or(0) }
    pub fn poe_cor(&mut self, k: usize, argb: u32) { if k < 9 { self.0[Self::CORES + 4 * k..][..4].copy_from_slice(&argb.to_be_bytes()); } }

    pub fn mulher(&self) -> bool { self.itens().iter().any(|i| i.lugares & lugar::CORPO != 0 && Self::do_pacote(&i.id) == Some(1)) }

    pub fn poe_tracos(&mut self, v: &[[u8; 16]]) {
        for k in 0..Self::CABEM { self.0[Self::TRACOS + 16 * k..][..16].copy_from_slice(&v.get(k).copied().unwrap_or_default()); }
    }

    pub fn poe_itens(&mut self, v: &[Item]) {
        for k in 0..Self::CABEM {
            let mut e = [0u8; 32];
            if let Some(i) = v.get(k) {
                e[..16].copy_from_slice(&i.id);
                e[16..18].copy_from_slice(&(i.lugares as u16).to_be_bytes());
                for c in 0..3 { e[20 + 4 * c..24 + 4 * c].copy_from_slice(&i.cores[c].to_be_bytes()); }
            }
            self.0[Self::ITENS + 32 * k..][..32].copy_from_slice(&e);
        }
    }
}
