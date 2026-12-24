//! O editor do avatar, aberto pelo próprio perfil no tema Metro: as partes à esquerda e o avatar
//! à direita, vestindo na hora o que está em foco. O A guarda; o B volta ao que era.

use super::*;
use crate::{
    avatar::{self, Fase, Vista},
    avatar_cena::{Gesto, Guarda, Secao, CORES, SECOES},
    avatar_dados::Descricao,
};

/// O cartão do avatar, na régua do painel.
const CARTAO: [f32; 4] = [652.0, 150.0, 404.0, 453.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Onde { Raiz, Peca(Secao), Cores, Cor(usize) }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Faz { Abre(Onde), Veste(Option<u16>), Pinta(u32), Sorteia, DaConta }

struct Fila { nome: String, em_uso: bool, cor: Option<u32>, faz: Faz }

#[derive(Clone, Debug)]
pub(super) struct Editor {
    onde: Onde,
    sel: usize,
    /// A linha de onde a lista de agora foi aberta: a da raiz e a das cores.
    volta: [usize; 2],
    /// O avatar guardado; a lista só experimenta por cima dele.
    base: Option<Descricao>,
    giro: Anima,
    mudado: bool,
    sorte: u64,
}

impl Editor {
    pub(super) const fn novo() -> Editor { Editor { onde: Onde::Raiz, sel: 0, volta: [0; 2], base: None, giro: Anima::em(0.0), mudado: false, sorte: 0 } }
    pub(super) fn passar(&mut self, dt: f32) -> bool {
        // Na raiz nada está em prova: o avatar da conta pode chegar com o editor já aberto.
        if self.base.is_none() || self.onde == Onde::Raiz && !self.mudado { self.base = avatar::quem(); }
        self.giro.passar(dt)
    }
    fn perto(&self) -> bool {
        match self.onde { Onde::Peca(s) => s.de_perto(), Onde::Cor(k) => k > 0, _ => false }
    }
}

pub(super) fn abrir(e: &mut Estado) {
    e.avatar = true;
    e.ed = Editor { mudado: avatar::mudado_aqui(), ..Editor::novo() };
}

fn filas(ed: &Editor, g: &Guarda) -> Vec<Fila> {
    let abre = |nome: &str, o: Onde| Fila { nome: nome.into(), em_uso: false, cor: None, faz: Faz::Abre(o) };
    let Some(base) = &ed.base else { return Vec::new() };
    match ed.onde {
        Onde::Raiz => {
            let mulher = base.mulher();
            let mut v: Vec<Fila> = SECOES.iter().filter(|(s, _)| *s == Secao::Cores || !g.da_secao(*s, mulher).is_empty())
                .map(|&(s, n)| abre(n, if s == Secao::Cores { Onde::Cores } else { Onde::Peca(s) })).collect();
            v.push(Fila { nome: "Sortear um avatar".into(), em_uso: false, cor: None, faz: Faz::Sorteia });
            if ed.mudado && avatar::da_conta().is_some() { v.push(Fila { nome: "Voltar ao avatar da conta".into(), em_uso: false, cor: None, faz: Faz::DaConta }); }
            v
        }
        Onde::Cores => CORES.iter().enumerate().map(|(k, c)| Fila { cor: Some(base.cor(c.1)), ..abre(c.0, Onde::Cor(k)) }).collect(),
        Onde::Cor(k) => {
            let (_, onde, cores) = CORES[k.min(CORES.len() - 1)];
            let agora = base.cor(onde);
            // A cor que veio da conta pode não estar na lista: ela entra na frente.
            let mut v: Vec<u32> = cores.to_vec();
            if !v.contains(&agora) { v.insert(0, agora); }
            v.into_iter().enumerate().map(|(n, c)| Fila { nome: format!("Cor {}", n + 1), em_uso: c == agora, cor: Some(c), faz: Faz::Pinta(c) }).collect()
        }
        Onde::Peca(s) => {
            let em_uso = g.em_uso(base, s);
            let sem = s.tira().then(|| Fila { nome: "Nenhum".into(), em_uso: em_uso.is_none(), cor: None, faz: Faz::Veste(None) });
            sem.into_iter().chain(g.da_secao(s, base.mulher()).into_iter().map(|o| Fila { nome: o.nome.trim().into(), em_uso: em_uso == Some(o.numero), cor: None, faz: Faz::Veste(Some(o.numero)) })).collect()
        }
    }
}

/// O avatar com a linha em foco aplicada.
fn prova(ed: &Editor, g: &Guarda, f: &Fila) -> Option<Descricao> {
    let mut d = ed.base.clone()?;
    match (f.faz, ed.onde) {
        // O que já está vestido fica como está, com as cores dele.
        (Faz::Veste(n), Onde::Peca(s)) => if !f.em_uso { g.veste(&mut d, s, n); },
        (Faz::Pinta(c), Onde::Cor(k)) => d.poe_cor(CORES[k].1, c),
        _ => {}
    }
    Some(d)
}

/// Quem escolhe o cabelo vê o cabelo: o chapéu sai só da vista, e volta com o resto.
fn sem_chapeu(ed: &Editor, g: &Guarda, mut d: Descricao) -> Descricao {
    if ed.onde == Onde::Peca(Secao::Cabelo) { g.veste(&mut d, Secao::Chapeus, None); }
    d
}

/// Uma lista nova, com o foco no que está em uso.
fn vai(ed: &mut Editor, g: &Guarda, onde: Onde, sel: Option<usize>) {
    ed.onde = onde;
    let v = filas(ed, g);
    ed.sel = sel.or_else(|| v.iter().position(|f| f.em_uso)).unwrap_or(0).min(v.len().saturating_sub(1));
}

fn guarda_este(ed: &mut Editor, d: Descricao) {
    avatar::vestir(d.clone());
    avatar::guardar(Some(&d));
    (ed.base, ed.mudado) = (Some(d), true);
}

/// Um passo no editor. `false` quando é para sair dele.
pub(super) fn passo(ui: &mut UiState, p: &crate::Pending) -> bool {
    let e = &mut ui.x360.pag;
    let ed = &mut e.ed;
    let lado = p.right as i32 - p.left as i32;
    if lado != 0 { ed.giro.ir(ed.giro.alvo() + 0.5 * lado as f32, 0.3, sai); }
    if p.favorite { avatar::faz(Gesto::Acena); }
    let Some(g) = avatar::guarda() else {
        if p.accept { avatar::de_novo(); }
        return !p.back;
    };
    if ed.base.is_none() { ed.base = avatar::quem(); }
    if p.back {
        // O que só foi experimentado sai.
        if let Some(b) = &ed.base { avatar::vestir(b.clone()); }
        match ed.onde {
            Onde::Raiz => return false,
            Onde::Cor(_) => { let k = ed.volta[1]; vai(ed, &g, Onde::Cores, Some(k)); }
            _ => { let k = ed.volta[0]; vai(ed, &g, Onde::Raiz, Some(k)); }
        }
        return true;
    }
    let v = filas(ed, &g);
    if v.is_empty() { return true; }
    let desce = p.down as usize + (p.filter_next as usize + p.pagina_baixo as usize) * 10;
    let sobe = p.up as usize + (p.filter_prev as usize + p.pagina_cima as usize) * 10;
    ed.sel = (ed.sel + desce).saturating_sub(sobe).min(v.len() - 1);
    let f = &v[ed.sel];
    if let Some(d) = prova(ed, &g, f) {
        if p.accept && matches!(f.faz, Faz::Veste(_) | Faz::Pinta(_)) { guarda_este(ed, d); return true; }
        avatar::vestir(sem_chapeu(ed, &g, d));
    }
    if !p.accept { return true; }
    match f.faz {
        Faz::Abre(o) => {
            ed.volta[(ed.onde == Onde::Cores) as usize] = ed.sel;
            vai(ed, &g, o, None);
            if let Some(b) = ed.base.clone() { avatar::vestir(sem_chapeu(ed, &g, b)); }
        }
        Faz::Sorteia => {
            let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            ed.sorte = ed.sorte.wrapping_mul(31).wrapping_add(agora);
            let d = g.padrao(ed.sorte >> 7 & 1 == 1, ed.sorte, None);
            guarda_este(ed, d);
        }
        Faz::DaConta => if let Some(d) = avatar::da_conta() {
            avatar::guardar(None);
            avatar::vestir(d.clone());
            (ed.base, ed.mudado) = (Some(d), false);
            vai(ed, &g, Onde::Raiz, Some(0));
        },
        _ => {}
    }
    true
}

/// A lista aberta: qual é, a linha em foco e quantas há.
pub(super) fn lista(ui: &UiState) -> (u64, usize, usize) {
    let ed = &ui.x360.pag.ed;
    let qual = match ed.onde { Onde::Raiz => 0, Onde::Cores => 1, Onde::Peca(s) => 10 + s as u64, Onde::Cor(k) => 100 + k as u64 };
    (qual, ed.sel, avatar::guarda().map_or(0, |g| filas(ed, &g).len()))
}

/// Quantas listas há por cima da primeira.
pub(super) fn camadas(ui: &UiState) -> u8 {
    1 + match ui.x360.pag.ed.onde { Onde::Raiz => 0, Onde::Cor(_) => 2, _ => 1 }
}

/// Como o avatar aparece aqui.
pub(super) fn vista(e: &Estado) -> (f32, Vista) { (e.ed.giro.v(), if e.ed.perto() { Vista::Rosto } else { Vista::Corpo }) }

/// O que dizer enquanto não há avatar para mostrar.
pub(super) fn recado_da_fase() -> Option<String> {
    match avatar::fase() {
        Fase::Baixando(n) => Some(format!("Baixando os avatares da Microsoft: {n}%")),
        Fase::Falhou => Some("Não deu para baixar os avatares. Confira a internet e tente de novo.".into()),
        Fase::Comecando | Fase::Pronto => None,
    }
}

pub(super) fn desenhar(p: &mut Pano) {
    let ui = p.ui();
    let ed = &ui.x360.pag.ed;
    moldura(p, "Avatar");
    let titulo = match ed.onde {
        Onde::Raiz => "Personalizar o avatar",
        Onde::Cores => "Cores",
        Onde::Cor(k) => CORES[k].0,
        Onde::Peca(s) => SECOES.iter().find(|x| x.0 == s).map_or("", |x| x.1),
    };
    p.solto(TEXTO, X + 28.0, Y + 22.0, titulo, ESCURO);
    let v = avatar::guarda().map(|g| filas(ed, &g)).unwrap_or_default();
    acoes(p, 152.0, 10, &v.iter().map(|f| (f.nome.as_str(), true)).collect::<Vec<_>>(), ed.sel, |ui, i| ui.x360.pag.ed.sel = i);
    rolar(p, 152.0, 42.0, 10, v.len(), |p, k, y| {
        let f = &v[k];
        if let Some(c) = f.cor { p.borda(574.0, y + 8.0, 40.0, 24.0, 0.0, argb(c | 0xff00_0000), argb(0xff8d969c), 1.0); }
        if f.em_uso { p.glifo(icon::CHECK, 220.5, y + 20.0, 14.0, if k == ed.sel { BRANCO } else { VERDE }); }
    });
    let [x, y, w, h] = CARTAO;
    p.desce(x, y, w, h, argb(0xff7c858a), argb(0xff525b60));
    let fase = recado_da_fase();
    match &fase {
        Some(t) => { p.paragrafo((Normal, 22.0), x + 24.0, y + 24.0, t, w - 48.0, 32.0, 5, BRANCO); }
        None => boneco(p, x, y + 6.0, w, h - 6.0),
    }
    let mut d = Vec::new();
    if matches!(avatar::fase(), Fase::Falhou) { d.push((Button::Accept, "Tentar de novo")); }
    if let Some(f) = v.get(ed.sel) { d.push((Button::Accept, if matches!(f.faz, Faz::Veste(_) | Faz::Pinta(_)) { "Usar" } else { "Selecionar" })); }
    d.push((Button::Back, "Voltar"));
    if fase.is_none() { d.push((Button::Alternate, "Acenar")); }
    dicas(p, &d);
}

/// O avatar de pé no meio da caixa, sem deformar.
pub(super) fn boneco(p: &mut Pano, x: f32, y: f32, w: f32, h: f32) {
    if !p.ui().x360.avatar_pronto { return; }
    let l = (h * avatar::ASPECTO).min(w);
    let a = l / avatar::ASPECTO;
    let r = [p.x(x + (w - l) * 0.5), p.y(y + h - a), p.l(l), p.l(a)];
    p.t.list.avatar(r, 1.0);
}

/// Sai do editor sem ficar com o que só foi experimentado.
pub(super) fn largar(e: &mut Estado) {
    e.avatar = false;
    if let Some(b) = e.ed.base.take() { avatar::vestir(b); }
}
