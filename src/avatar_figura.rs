//! O avatar montado e desenhado: junta as peças de uma descrição e pinta uma pose numa imagem.
//!
//! O desenho é na CPU: um boneco tem uns seis mil triângulos num retângulo pequeno da tela, e
//! assim ele não disputa placa de vídeo nem memória dela com o jogo. As regras de cor e a luz
//! são as que a open-avatar-lib (MIT) mediu no console.

use crate::avatar_dados::*;

/// De onde uma camada pega o lugar na textura.
#[derive(Clone, Copy, PartialEq)]
enum Onde { Uv(usize, bool), Reflexo(f32) }

/// Uma camada de cor por cima da pele ou do tecido, já com as cores escolhidas dentro dela.
struct Camada { t: Textura, onde: Onde, traco: Option<Traco> }

/// As partes do rosto que mudam de quadro.
#[derive(Clone, Copy, PartialEq)]
enum Traco { Sobrancelha, Olho, Boca }

/// O que o rosto está fazendo: o quadro de cada traço.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Rosto { pub sobrancelha: usize, pub olho: usize, pub boca: usize }

/// Os quadros dos olhos e da boca que o Tungsten usa.
pub mod quadro {
    pub const OLHO_FELIZ: usize = 6;
    pub const PISCADA: usize = 8;
    pub const BOCA_RINDO: usize = 4;
    pub const BOCA_FELIZ: usize = 6;
}

struct Desenho { v: Vec<Vertice>, tri: Vec<[u16; 3]>, fundo: [f32; 3], camadas: Vec<Camada>, vidro: bool }

/// Um avatar pronto para posar.
pub struct Figura { partes: Vec<Desenho>, ossos: Esqueleto, pub alto: f32, pub mulher: bool }

/// De onde se olha: o avatar gira, a câmera fica na frente.
#[derive(Clone, Copy)]
pub struct Camera { pub giro: f32, pub centro: [f32; 3], pub longe: f32, /** a tangente de metade do campo, na altura */ pub abre: f32, pub sobe: f32 }

/// Uma imagem BGRA com o alfa já multiplicado, e o rascunho de quem aparece em cada ponto dela.
#[derive(Default)]
pub struct Imagem { pub l: usize, pub a: usize, pub px: Vec<u8>, telas: Vec<Visivel> }

impl Imagem {
    pub fn nova(l: usize, a: usize) -> Imagem { Imagem { l, a, px: vec![0; l * a * 4], telas: Vec::new() } }
    pub fn limpa(&mut self) { self.px.clear(); self.px.resize(self.l * self.a * 4, 0); }
}

fn rgb(argb: u32) -> [f32; 3] { [16, 8, 0].map(|d| (argb >> d & 255) as f32 / 255.0) }
fn mais(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { std::array::from_fn(|k| a[k] + b[k]) }
fn vezes(a: [f32; 3], k: f32) -> [f32; 3] { a.map(|x| x * k) }
fn escalar(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }

/// Pinta uma máscara: o vermelho, o verde e o azul dela valem as três cores. Sai com o alfa já
/// multiplicado, para a camada entrar por cima com uma conta só.
fn tinge(t: &Textura, c: [[f32; 3]; 3]) -> Textura {
    let px = t.px.iter().map(|p| {
        let (m, a) = ([p[0], p[1], p[2]].map(|x| x as f32 / 255.0), p[3] as f32);
        let r = mais(mais(vezes(c[0], m[0]), vezes(c[1], m[1])), vezes(c[2], m[2]));
        let v = r.map(|x| (x.clamp(0.0, 1.0) * a + 0.5) as u8);
        [v[0], v[1], v[2], p[3]]
    }).collect();
    Textura { px, ..*t }
}

fn multiplica(t: &Textura) -> Textura {
    tinge(t, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
}

/// Se a textura é de uma cor só, qual.
fn lisa(t: &Textura) -> Option<[u8; 4]> {
    let p = *t.px.first()?;
    t.px.iter().all(|q| q.iter().zip(&p).all(|(a, b)| a.abs_diff(*b) <= 1)).then_some(p)
}

const BRANCO: [f32; 3] = [1.0; 3];
const PRETO: [f32; 3] = [0.0; 3];
const PELE_E_CORPO: u32 = lugar::CABECA | lugar::CORPO;

/// O número da peça do corpo de mulher; o do homem é zero, e o da cabeça, dois.
const CORPO_DE_MULHER: usize = 1;

/// Uma peça antes de virar desenho.
struct Solta { numero: Option<usize>, lugares: u32, modelo: Modelo, forma: Option<Forma>, cores: Option<[[f32; 3]; 3]>, rosto: Vec<Textura> }

impl Figura {
    /// Monta o avatar da descrição. `fora` entrega o arquivo das coisas que não vêm no pacote; o
    /// que faltar ganha uma peça do console no lugar, para ninguém aparecer sem calça.
    pub fn monta(p: &Pacote, d: &Descricao, fora: &dyn Fn(&[u8; 16]) -> Option<Vec<u8>>) -> Option<Figura> {
        let mulher = d.mulher();
        let mut soltas: Vec<Solta> = Vec::new();
        let (mut falta, mut veste) = (0u32, 0u32);
        for i in d.itens() {
            if i.lugares & lugar::NA_MAO != 0 { continue; }
            let numero = Descricao::do_pacote(&i.id);
            let arq = match numero { Some(n) => p.arquivo(n), None => fora(&i.id) };
            match arq.and_then(|a| Self::solta(p, d, &a, numero, i.lugares, i.cores)) {
                Some(s) => { veste |= i.lugares; soltas.push(s); }
                None => falta |= i.lugares,
            }
        }
        let padrao = [(lugar::CAMISA, 0xFF33_59BF), (lugar::CALCA, 0xFF26_262E), (lugar::SAPATO, 0xFF66_3D1F)];
        for (onde, cor) in padrao.into_iter().filter(|(o, _)| falta & !veste & o != 0) {
            let genero = if mulher { 2 } else { 1 };
            let Some(n) = p.pecas.iter().position(|x| x.mascara == onde && x.genero & genero != 0) else { continue };
            if let Some(s) = p.arquivo(n).and_then(|a| Self::solta(p, d, &a, Some(n), onde, [cor; 3])) { soltas.push(s); }
        }
        // De chapéu, o cabelo é outro: o que cabe debaixo dele.
        if soltas.iter().any(|s| s.lugares & lugar::CHAPEU != 0) {
            for s in soltas.iter_mut().filter(|s| s.lugares & lugar::CABELO != 0) {
                let outro = s.numero.and_then(|n| p.pecas.get(n)?.liga).filter(|l| l.0 == lugar::CABELO);
                if let Some(m) = outro.and_then(|l| Modelo::abre(&p.arquivo(l.1 as usize)?)) { s.modelo = m; }
            }
        }
        let corpo = soltas.iter().position(|s| s.lugares & lugar::CORPO != 0)?;
        let ossos = Esqueleto::do_corpo(&soltas[corpo].modelo)?;
        // Cada roupa muda o corpo por baixo dela e esconde o que ela cobre.
        let formas: Vec<Forma> = soltas.iter_mut().filter_map(|s| s.forma.take()).collect();
        for f in &formas {
            if let Some(s) = soltas.iter_mut().find(|s| s.numero == Some(f.alvo as usize)) { f.aplica(&mut s.modelo); }
        }
        let mut fig = Figura { partes: Vec::new(), ossos, alto: 0.0, mulher };
        for s in soltas {
            let some: Vec<u16> = formas.iter().filter(|f| Some(f.alvo as usize) == s.numero).flat_map(|f| f.some.iter().copied()).collect();
            fig.poe(s, &some);
        }
        (!fig.partes.is_empty()).then_some(fig)
    }

    fn solta(p: &Pacote, d: &Descricao, arq: &[u8], numero: Option<usize>, lugares: u32, cores: [u32; 3]) -> Option<Solta> {
        let mut modelo = Modelo::abre(arq)?;
        let forma = match numero {
            Some(n) => p.pecas.get(n)?.liga.filter(|l| l.0 == lugar::MOLDE).and_then(|l| Forma::abre(&p.arquivo(l.1 as usize)?)),
            None => Forma::abre(arq),
        };
        let cores = if lugares & PELE_E_CORPO != 0 {
            Some([rgb(d.cor(cor::PELE)); 3])
        } else if lugares & lugar::CABELO != 0 {
            Some([rgb(d.cor(cor::CABELO)); 3])
        } else if cores.iter().any(|c| c >> 24 != 0) {
            Some(cores.map(rgb))
        } else {
            modelo.cores.map(|c| c.map(rgb))
        };
        let mut rosto = Vec::new();
        if lugares & lugar::CABECA != 0 {
            let c = |k: usize| rgb(d.cor(k));
            let (pele, b, n) = (c(cor::PELE), BRANCO, PRETO);
            let tintas = [
                (lugar::PELE, [c(cor::TRACO1), c(cor::TRACO2), pele]),
                (lugar::BARBA, [c(cor::BARBA), b, pele]),
                (lugar::SOBRANCELHA, [c(cor::SOBRANCELHA), b, pele]),
                (lugar::OLHOS, [c(cor::OLHOS), b, pele]),
                (lugar::BOCA, [c(cor::BOCA), b, pele]),
                (lugar::SOMBRA, [c(cor::SOMBRA), n, n]),
            ];
            rosto.resize_with(6, Textura::default);
            for id in d.tracos() {
                let Some((n, arq)) = Descricao::do_pacote(&id).and_then(|n| Some((n, p.arquivo(n)?))) else { continue };
                let mascara = p.pecas[n].mascara;
                match tintas.iter().position(|t| t.0 == mascara) {
                    Some(k) => if let Some(t) = Textura::abre(&arq) { rosto[k] = tinge(&t, tintas[k].1); },
                    // Nariz, queixo e orelha não são pintura: mudam a cabeça.
                    None => if let Some(f) = Forma::abre(&arq) { f.aplica(&mut modelo); },
                }
            }
        }
        Some(Solta { numero, lugares, modelo, forma, cores, rosto })
    }

    fn poe(&mut self, s: Solta, some: &[u16]) {
        let m = s.modelo;
        let mut antes = 0usize;
        for malha in m.malhas {
            let mut tri = malha.tri;
            let quantos = tri.len();
            if !some.is_empty() {
                let mut k = 0;
                tri.retain(|_| { k += 1; !some.contains(&((antes + k - 1) as u16)) });
            }
            antes += quantos;
            for v in &malha.v { self.alto = self.alto.max(v.pos[1]); }
            let Some(mat) = m.materiais.get(malha.material) else { continue };
            let mut d = Desenho { v: malha.v, tri, fundo: [0.7; 3], camadas: Vec::new(), vidro: mat.tecnica == 3 };
            let camada = |papel: u32| mat.preso(papel).filter(|p| p.uv < 6).and_then(|p| Some((m.texturas.get(p.textura).filter(|t| !t.px.is_empty())?, Onde::Uv(p.uv, p.repete))));
            if !s.rosto.is_empty() {
                if let Some(c) = s.cores { d.fundo = c[0]; }
                let mut presos: Vec<&Preso> = mat.presos.iter().filter(|p| p.uv < 6).collect();
                presos.sort_by_key(|p| p.textura);
                for p in presos {
                    let Some(t) = s.rosto.get(p.textura).filter(|t| !t.px.is_empty()) else { continue };
                    let traco = match p.textura { 2 => Some(Traco::Sobrancelha), 3 => Some(Traco::Olho), 4 => Some(Traco::Boca), _ => None };
                    d.camadas.push(Camada { t: t.clone(), onde: Onde::Uv(p.uv, p.repete), traco });
                }
            } else {
                if let Some((t, onde)) = camada(1) {
                    match lisa(t).filter(|_| !d.vidro) {
                        Some(p) => d.fundo = [p[0], p[1], p[2]].map(|x| x as f32 / 255.0),
                        // O fundo do tecido vale inteiro; só na lente dos óculos o alfa conta.
                        None if d.vidro => d.camadas.push(Camada { t: multiplica(t), onde, traco: None }),
                        None => d.camadas.push(Camada { t: Textura { px: t.px.iter().map(|p| [p[0], p[1], p[2], 255]).collect(), ..*t }, onde, traco: None }),
                    }
                }
                if let (Some((t, onde)), Some(c)) = (camada(2), s.cores) {
                    let t = tinge(t, c);
                    match lisa(&t) {
                        Some(p) if p[3] == 0 => {}
                        Some(p) if d.camadas.is_empty() => {
                            let a = p[3] as f32 / 255.0;
                            d.fundo = std::array::from_fn(|k| d.fundo[k] * (1.0 - a) + p[k] as f32 / 255.0);
                        }
                        _ => d.camadas.push(Camada { t, onde, traco: None }),
                    }
                }
                if let Some((t, onde)) = camada(3) {
                    if t.px.iter().any(|p| p[3] > 0) { d.camadas.push(Camada { t: multiplica(t), onde, traco: None }); }
                }
                // O brilho de metal e de vidro: um reflexo que segue a normal.
                if let Some(t) = mat.preso(4).and_then(|p| m.texturas.get(p.textura)).filter(|t| !t.px.is_empty()) {
                    let forca = mat.valor(0x19).map_or(0.0, |v| v[0]).clamp(0.0, 1.0);
                    if forca > 0.0 { d.camadas.push(Camada { t: Textura { px: t.px.iter().map(|p| [p[0], p[1], p[2], 255]).collect(), ..*t }, onde: Onde::Reflexo(forca), traco: None }); }
                }
            }
            if !d.tri.is_empty() { self.partes.push(d); }
        }
    }

    /// Quantos triângulos ele tem.
    pub fn triangulos(&self) -> usize { self.partes.iter().map(|p| p.tri.len()).sum() }

    /// Pinta a pose por cima do que já está na imagem. `sombra` é a força da sombra no chão.
    pub fn pinta(&self, pose: &Pose, rosto: Rosto, cam: &Camera, sombra: f32, img: &mut Imagem) {
        self.pinta_em(32, pose, rosto, cam, sombra, img);
    }

    /// `alta`: quantas linhas da imagem cada faixa tem.
    pub(crate) fn pinta_em(&self, alta: usize, pose: &Pose, rosto: Rosto, cam: &Camera, sombra: f32, img: &mut Imagem) {
        let (l, a) = (img.l, img.a);
        if l == 0 || a == 0 || img.px.len() != l * a * 4 { return; }
        let matrizes = self.ossos.matrizes(pose);
        let (sg, cg) = cam.giro.sin_cos();
        let (ss, cs) = cam.sobe.sin_cos();
        // Do mundo para a câmera: gira o avatar, tira o centro, inclina e afasta.
        let gira = |v: [f32; 3]| [v[0] * cg + v[2] * sg, v[1], v[2] * cg - v[0] * sg];
        let na_camera = |v: [f32; 3]| { let y = v[1]; [v[0], y * cs - v[2] * ss, y * ss + v[2] * cs] };
        let foco = a as f32 * 0.5 / cam.abre;
        let na_tela = |v: [f32; 3]| {
            let z = (cam.longe - v[2]).max(0.05);
            [l as f32 * 0.5 + v[0] * foco / z, a as f32 * 0.5 - v[1] * foco / z, 1.0 / z]
        };
        if sombra > 0.0 { self.no_chao(&matrizes, cam, sombra, foco, (sg, cg, ss, cs), img); }

        // Onde cada vértice caiu e para onde olha.
        let mut pontos: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(self.partes.len());
        for p in &self.partes {
            pontos.push(p.v.iter().map(|v| {
                let (mut q, mut n) = ([0f32; 3], [0f32; 3]);
                for k in 0..4 {
                    let w = v.pesos[k] as f32 / 255.0;
                    if w == 0.0 { continue; }
                    let m = &matrizes[(v.ossos[k] as usize).min(OSSOS - 1)];
                    for c in 0..3 {
                        let x = &m[4 * c..4 * c + 4];
                        q[c] += w * (x[0] * v.pos[0] + x[1] * v.pos[1] + x[2] * v.pos[2] + x[3]);
                        n[c] += w * (x[0] * v.normal[0] + x[1] * v.normal[1] + x[2] * v.normal[2]);
                    }
                }
                let q = gira(q);
                (na_tela(na_camera([q[0] - cam.centro[0], q[1] - cam.centro[1], q[2] - cam.centro[2]])), gira(n))
            }).collect());
        }

        /* EM FAIXAS, CADA UMA NUMA LINHA DO PROCESSADOR: é o que cabe em sessenta quadros por
         * segundo. O corpo não enche a imagem por igual, então são mais faixas do que linhas, e quem
         * acaba pega a próxima. */
        img.telas.resize_with(a.div_ceil(alta), Visivel::default);
        let faixas = std::sync::Mutex::new(img.px.chunks_mut(l * 4 * alta).zip(&mut img.telas).enumerate());
        let trabalha = || loop {
            // A trava só guarda a vez de pegar; o desenho é fora dela.
            let Some((k, (px, tela))) = faixas.lock().unwrap_or_else(|e| e.into_inner()).next() else { break };
            self.pinta_faixa(&pontos, rosto, tela, px, l, k * alta);
        };
        std::thread::scope(|s| {
            for _ in 1..linhas() {
                // Sem poder abrir outra linha, esta faz tudo.
                let _ = std::thread::Builder::new().name("avatar-faixa".into()).spawn_scoped(s, || { crate::prioridade::abaixo_da_tela(); trabalha() });
            }
            trabalha();
        });
    }

    /// Primeiro só quem está na frente, em quatro amostras por ponto; a cor é calculada uma
    /// vez por triângulo visível em cada ponto. `topo` é a linha da imagem onde a faixa começa.
    fn pinta_faixa(&self, pontos: &[Vec<([f32; 3], [f32; 3])>], rosto: Rosto, tela: &mut Visivel, px: &mut [u8], l: usize, topo: usize) {
        tela.prepara(l, px.len() / (l * 4), topo);
        for vidro in [false, true] {
            if vidro && !self.partes.iter().any(|p| p.vidro) { break; }
            if vidro { tela.esquece(); }
            for (np, p) in self.partes.iter().enumerate().filter(|(_, p)| p.vidro == vidro) {
                for (nt, t) in p.tri.iter().enumerate() {
                    tela.triangulo(t.map(|i| pontos[np][i as usize].0), ((np as u32 + 1) << 16) | nt as u32);
                }
            }
            self.colore(tela, pontos, rosto, vidro, px);
        }
    }

    fn colore(&self, tela: &Visivel, pontos: &[Vec<([f32; 3], [f32; 3])>], rosto: Rosto, vidro: bool, img: &mut [u8]) {
        const LUZ: [f32; 3] = [-0.451_335, 0.551_632, 0.702_077];
        const COR_DA_LUZ: [f32; 3] = [0.80, 0.78, 0.74];
        const CEU: [f32; 3] = [0.46, 0.47, 0.50];
        const CHAO: [f32; 3] = [0.22, 0.20, 0.19];
        const ABRACA: f32 = 0.35;
        for y in 0..tela.a {
            let (x0, x1) = tela.faixa[y];
            for x in x0..x1 {
                let q: [u32; AMOSTRAS] = std::array::from_fn(|k| tela.quem[(y * tela.l + x) * AMOSTRAS + k]);
                if q == [0; AMOSTRAS] { continue; }
                let mut soma = [0f32; 4];
                for k in 0..AMOSTRAS {
                    let id = q[k];
                    if id == 0 || q[..k].contains(&id) { continue; }
                    // O meio das amostras que são deste triângulo.
                    let (mut cx, mut cy, mut n) = (0.0, 0.0, 0.0);
                    for j in k..AMOSTRAS { if q[j] == id { cx += LUGAR[j].0; cy += LUGAR[j].1; n += 1.0; } }
                    let (np, nt) = ((id >> 16) as usize - 1, (id & 0xFFFF) as usize);
                    let p = &self.partes[np];
                    let t = p.tri[nt].map(|i| i as usize);
                    let v = t.map(|i| pontos[np][i]);
                    let Some(w) = baricentro(v.map(|v| v.0), x as f32 + cx / n, (tela.topo + y) as f32 + cy / n) else { continue };
                    let normal = normaliza(std::array::from_fn(|c| w[0] * v[0].1[c] + w[1] * v[1].1[c] + w[2] * v[2].1[c]));
                    let (mut cor, mut alfa) = (p.fundo, 1.0);
                    for (nc, c) in p.camadas.iter().enumerate() {
                        let (u, repete, forca) = match c.onde {
                            Onde::Uv(s, r) => (std::array::from_fn(|k| w[0] * p.v[t[0]].uv[s][k] + w[1] * p.v[t[1]].uv[s][k] + w[2] * p.v[t[2]].uv[s][k]), r, 1.0),
                            Onde::Reflexo(f) => ([normal[0] * 0.5 + 0.5, 0.5 - normal[1] * 0.5], false, f),
                        };
                        let quadro = match c.traco { None => 0, Some(Traco::Sobrancelha) => rosto.sobrancelha, Some(Traco::Olho) => rosto.olho, Some(Traco::Boca) => rosto.boca };
                        let s = amostra(&c.t, quadro, u, repete);
                        if vidro && nc == 0 && c.onde != Onde::Reflexo(forca) { alfa = s[3]; cor = [s[0], s[1], s[2]].map(|x| x / s[3].max(0.01)); continue; }
                        cor = std::array::from_fn(|k| cor[k] * (1.0 - s[3] * forca) + s[k] * forca);
                    }
                    let lado = ((escalar(normal, LUZ) + ABRACA) / (1.0 + ABRACA)).clamp(0.0, 1.0);
                    let alto = normal[1] * 0.5 + 0.5;
                    let parte = n / AMOSTRAS as f32 * alfa;
                    for c in 0..3 {
                        let luz = CHAO[c] + (CEU[c] - CHAO[c]) * alto + COR_DA_LUZ[c] * lado;
                        soma[c] += (cor[c] * luz).min(1.0) * parte;
                    }
                    soma[3] += parte;
                }
                let px = &mut img[(y * tela.l + x) * 4..][..4];
                let fica = 1.0 - soma[3].min(1.0);
                for (i, c) in [(0, 2), (1, 1), (2, 0), (3, 3)] { px[i] = (px[i] as f32 * fica + soma[c] * 255.0 + 0.5).min(255.0) as u8; }
            }
        }
    }

    /// A sombra redonda no chão, debaixo do corpo.
    fn no_chao(&self, m: &[[f32; 12]; OSSOS], cam: &Camera, forca: f32, foco: f32, (sg, cg, ss, cs): (f32, f32, f32, f32), img: &mut Imagem) {
        const RAIO: f32 = 0.42;
        let bacia: [f32; 3] = std::array::from_fn(|c| m[0][4 * c] * self.ossos.0[0][0] + m[0][4 * c + 1] * self.ossos.0[0][1] + m[0][4 * c + 2] * self.ossos.0[0][2] + m[0][4 * c + 3]);
        let (bx, bz) = (bacia[0] * cg + bacia[2] * sg - cam.centro[0], bacia[2] * cg - bacia[0] * sg - cam.centro[2]);
        // Cada ponto da tela, levado de volta até o chão.
        let olho = [0.0, cam.longe * ss, cam.longe * cs];
        for y in img.a / 3..img.a {
            for x in 0..img.l {
                let v = [(x as f32 + 0.5 - img.l as f32 * 0.5) / foco, (img.a as f32 * 0.5 - y as f32 - 0.5) / foco, -1.0];
                let d = [v[0], v[1] * cs + v[2] * ss, v[2] * cs - v[1] * ss];
                if d[1] >= -1e-4 { continue; }
                let t = (-cam.centro[1] - olho[1]) / d[1];
                let (px, pz) = (olho[0] + d[0] * t - bx, olho[2] + d[2] * t - bz);
                let r = 1.0 - (px * px + pz * pz) / (RAIO * RAIO);
                if t > 0.0 && r > 0.0 { img.px[(y * img.l + x) * 4 + 3] = (r * r * forca * 255.0) as u8; }
            }
        }
    }
}

const AMOSTRAS: usize = 4;
/// Onde cada amostra cai dentro do ponto.
const LUGAR: [(f32, f32); AMOSTRAS] = [(0.375, 0.125), (0.875, 0.375), (0.125, 0.625), (0.625, 0.875)];

/// Quantas linhas do processador desenham juntas: metade delas, para o resto do PC não sentir.
fn linhas() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4)))
}

/// Quem aparece em cada amostra de uma faixa da tela, que começa na linha `topo`.
#[derive(Default)]
struct Visivel { l: usize, a: usize, topo: usize, z: Vec<f32>, quem: Vec<u32>, /** onde cada linha foi tocada */ faixa: Vec<(usize, usize)> }

impl Visivel {
    /// Limpa só o que o desenho anterior sujou.
    fn prepara(&mut self, l: usize, a: usize, topo: usize) {
        if (self.l, self.a, self.topo) != (l, a, topo) {
            *self = Visivel { l, a, topo, z: vec![0.0; l * a * AMOSTRAS], quem: vec![0; l * a * AMOSTRAS], faixa: vec![(l, 0); a] };
            return;
        }
        self.esquece();
        for (y, f) in self.faixa.iter_mut().enumerate() {
            if f.0 < f.1 { self.z[(y * l + f.0) * AMOSTRAS..(y * l + f.1) * AMOSTRAS].fill(0.0); }
            *f = (l, 0);
        }
    }

    fn esquece(&mut self) {
        for (y, f) in self.faixa.iter().enumerate() {
            if f.0 < f.1 { self.quem[(y * self.l + f.0) * AMOSTRAS..(y * self.l + f.1) * AMOSTRAS].fill(0); }
        }
    }

    fn triangulo(&mut self, p: [[f32; 3]; 3], id: u32) {
        let (ax, ay) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let (bx, by) = (p[2][0] - p[0][0], p[2][1] - p[0][1]);
        let area = ax * by - bx * ay;
        if !(area.abs() > 1e-6) { return; }
        let (de, ate) = (self.topo, self.topo + self.a);
        let menor = |k: usize| p[0][k].min(p[1][k]).min(p[2][k]).max(0.0) as usize;
        let maior = |k: usize, fim: usize| (p[0][k].max(p[1][k]).max(p[2][k]).max(0.0).ceil() as usize).min(fim);
        let (x0, x1, y0, y1) = (menor(0), maior(0, self.l), menor(1).max(de), maior(1, ate));
        if x0 >= x1 || y0 >= y1 { return; }
        let inv = 1.0 / area;
        // Os pesos do segundo e do terceiro canto andam em linha reta pela tela.
        let (ux, uy) = (by * inv, -bx * inv);
        let (vx, vy) = (-ay * inv, ax * inv);
        let (dz1, dz2) = (p[1][2] - p[0][2], p[2][2] - p[0][2]);
        for y in y0..y1 {
            let mut tocou = false;
            // Nas quatro amostras de um ponto a conta é a mesma, só parte de outro lugar.
            let ini: [(f32, f32, f32); AMOSTRAS] = std::array::from_fn(|k| {
                let (dx, dy) = (x0 as f32 + LUGAR[k].0 - p[0][0], y as f32 + LUGAR[k].1 - p[0][1]);
                let (u, v) = (dx * ux + dy * uy, dx * vx + dy * vy);
                (u, v, p[0][2] + u * dz1 + v * dz2)
            });
            let passo_z = ux * dz1 + vx * dz2;
            let i = ((y - de) * self.l + x0) * AMOSTRAS;
            let n = (x1 - x0) * AMOSTRAS;
            let (zs, qs) = (&mut self.z[i..i + n], &mut self.quem[i..i + n]);
            for (x, (z, q)) in zs.chunks_exact_mut(AMOSTRAS).zip(qs.chunks_exact_mut(AMOSTRAS)).enumerate() {
                let x = x as f32;
                for k in 0..AMOSTRAS {
                    let (u, v) = (ini[k].0 + x * ux, ini[k].1 + x * vx);
                    // Quanto maior o inverso da distância, mais perto.
                    let novo = ini[k].2 + x * passo_z;
                    if (u >= 0.0) & (v >= 0.0) & (u + v <= 1.0) & (novo > z[k]) { z[k] = novo; q[k] = id; tocou = true; }
                }
            }
            if tocou { let f = &mut self.faixa[y - de]; *f = (f.0.min(x0), f.1.max(x1)); }
        }
    }
}

/// O peso de cada canto num ponto da tela, já com a perspectiva.
fn baricentro(p: [[f32; 3]; 3], x: f32, y: f32) -> Option<[f32; 3]> {
    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if area.abs() < 1e-9 { return None; }
    let lado = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1]);
    let w = [lado(p[1], p[2]) * p[0][2], lado(p[2], p[0]) * p[1][2], lado(p[0], p[1]) * p[2][2]];
    let s = w[0] + w[1] + w[2];
    (s.abs() > 1e-12).then(|| w.map(|v| v / s))
}

/// A textura num ponto, misturada com os vizinhos.
fn amostra(t: &Textura, quadro: usize, uv: [f32; 2], repete: bool) -> [f32; 4] {
    let px = t.quadro(quadro);
    let (l, a) = (t.l as i32, t.a as i32);
    if px.is_empty() || !uv[0].is_finite() || !uv[1].is_finite() { return [0.0; 4]; }
    let (x, y) = (uv[0] * l as f32 - 0.5, uv[1] * a as f32 - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let dentro = |v: f32, n: i32| -> (i32, i32) {
        let v = v as i32;
        if repete { (v.rem_euclid(n), (v.wrapping_add(1)).rem_euclid(n)) } else { (v.clamp(0, n - 1), v.saturating_add(1).clamp(0, n - 1)) }
    };
    let ((xa, xb), (ya, yb)) = (dentro(x0, l), dentro(y0, a));
    let p = |x: i32, y: i32| px[(y * l + x) as usize];
    let (p00, p10, p01, p11) = (p(xa, ya), p(xb, ya), p(xa, yb), p(xb, yb));
    let (w00, w10, w01, w11) = ((1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy);
    std::array::from_fn(|c| (p00[c] as f32 * w00 + p10[c] as f32 * w10 + p01[c] as f32 * w01 + p11[c] as f32 * w11) / 255.0)
}
