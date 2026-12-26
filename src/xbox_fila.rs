//! "Gerenciar fila" do tema Xbox Series: os instalados há pouco, os dois botões e um cartão
//! por download. As medidas são de 1920×1080, lidas de uma captura do console.
//!
//! O que cada linha é e o que o A e o X fazem nela continua sendo do laço (`DownloadAction`);
//! daqui saem o caminho do foco e os dois botões que valem para a fila inteira.

use super::{config::*, *};
use crate::{
    layout::{DownloadAction, DownloadRow},
    ps5ish::D48,
};

/// Um bloco dos instalados: o canto, o lado e o passo.
const IX: f32 = 146.0;
const IY: f32 = 222.0;
const LADO_I: f32 = 201.0;
const PASSO_I: f32 = 216.0;
const NA_FILEIRA: usize = 8;
/// Os botões da fila.
const BOTAO_Y: f32 = 565.0;
const BOTAO_W: f32 = 252.0;
const BOTAO_H: f32 = 61.0;
/// Os cartões.
const CY: f32 = 666.0;
const CARTAO_W: f32 = 1628.0;
const CARTAO_H: f32 = 272.0;
const PASSO_C: f32 = 288.0;
/// Quanto a página sobe sem a fileira dos instalados.
const SEM_FILEIRA: f32 = 341.0;
const FUNDO_F: Color = argb(0xff222222);
const CARTAO_COR: Color = argb(0xff303030);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Zona { Instalados, Botoes, #[default] Lista }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Botao { Pausar, Retomar, Cancelar, Limpar, Codigo, Colar, Digitar }

impl Botao {
    fn nome(self, armado: bool) -> &'static str {
        match self {
            Botao::Pausar => "Pausar tudo",
            Botao::Retomar => "Retomar tudo",
            Botao::Cancelar if armado => "Cancelar mesmo?",
            Botao::Cancelar => "Cancelar tudo",
            Botao::Limpar => "Limpar a lista",
            Botao::Codigo => "Entrar com código",
            Botao::Colar => "Colar a chave",
            Botao::Digitar => "Digitar a chave",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Fila {
    zona: Zona,
    coluna: usize,
    /// O "Cancelar tudo" espera o segundo aperto.
    armado: bool,
    dentro: bool,
    /// A pessoa já mexeu no foco desta visita: antes disso ele espera as linhas chegarem.
    mexeu: bool,
    /// Os jogos da fileira do alto, e o de cada linha da fila, na biblioteca.
    instalados: Vec<u32>,
    jogos: Vec<Option<u32>>,
    chave: u64,
    /// O jogo que o A da fileira pediu para abrir.
    abrir: Option<u32>,
    rola: Corrida,
}

impl Default for Fila {
    fn default() -> Self { Fila { zona: Zona::Lista, coluna: 0, armado: false, dentro: false, mexeu: false, instalados: Vec::new(), jogos: Vec::new(), chave: 0, abrir: None, rola: Corrida::em(0.0) } }
}

impl Fila {
    pub(super) fn marca(&self) -> u64 { mistura(&[self.zona as u64, self.coluna as u64]) }
}

fn pausavel(l: &DownloadRow) -> bool { matches!(l.rotulo.as_str(), "BAIXANDO" | "NA FILA" | "PREPARANDO NO REAL-DEBRID" | "BUSCANDO O TORRENT" | "CONFERINDO") }

fn botoes(ui: &UiState) -> Vec<Botao> {
    if ui.downloads.is_empty() {
        return if ui.debrid_ok { Vec::new() } else { vec![Botao::Codigo, Botao::Colar, Botao::Digitar] };
    }
    let todas_paradas = !ui.downloads.iter().any(pausavel) && ui.downloads.iter().any(|l| l.rotulo == "PAUSADA");
    // Só prontas: não há o que pausar nem cancelar.
    if ui.downloads.iter().all(|l| l.cor == 1) { return vec![Botao::Limpar]; }
    vec![if todas_paradas { Botao::Retomar } else { Botao::Pausar }, Botao::Cancelar]
}

fn com(mais: Option<DownloadAction>, mut v: Vec<DownloadAction>) -> Vec<DownloadAction> { v.extend(mais); v }

/// Uma ação da tela em ações de linha: as da fila inteira viram uma por download.
pub fn acoes_da_fila(ui: &UiState, a: DownloadAction) -> Vec<DownloadAction> {
    let linhas = |quer: fn(&DownloadRow) -> bool, faz: fn(u64) -> DownloadAction| ui.downloads.iter().filter(|l| quer(l)).map(|l| faz(l.id)).collect();
    // As da Steam se pausam e cancelam na janela dela, que abre uma vez só, e não uma por linha.
    let steam = || ui.downloads.iter().find(|l| l.na_steam()).map(|l| DownloadAction::Principal(l.id));
    match a {
        DownloadAction::PausarTudo => com(steam(), linhas(|l| pausavel(l) && !l.da_steam(), DownloadAction::Principal)),
        DownloadAction::RetomarTudo => com(steam(), linhas(|l| l.rotulo == "PAUSADA" && !l.da_steam(), DownloadAction::Principal)),
        // As prontas não têm o que cancelar: continuam na lista.
        DownloadAction::CancelarTudo => com(steam(), linhas(|l| l.cor != 1 && !l.na_steam(), DownloadAction::Cancelar)),
        DownloadAction::LimparProntas => linhas(|l| l.cor == 1, DownloadAction::Principal),
        _ => vec![a],
    }
}

/// Acha na biblioteca os jogos da fileira e os das linhas; só refaz quando algo muda.
pub fn arrumar_fila(ui: &mut UiState, lib: &Library) {
    let na_tela = ui.tema == crate::temas::Tema::Xbox && ui.screen == Screen::Downloads;
    if !na_tela { ui.xbox.fila.dentro = false; return; }
    if !ui.xbox.fila.dentro {
        let f = &mut ui.xbox.fila;
        (f.dentro, f.mexeu, f.armado, f.coluna, f.zona, f.rola) = (true, false, false, 0, Zona::Lista, Corrida::em(0.0));
    }
    if !ui.xbox.fila.mexeu { ui.xbox.fila.zona = Zona::Lista; }
    let mut partes = vec![lib.len() as u64 + 1, ui.instalados.len() as u64];
    partes.extend(ui.downloads.iter().flat_map(|l| [l.id, l.cor as u64, l.alvo.len() as u64]));
    let chave = mistura(&partes);
    if chave != ui.xbox.fila.chave {
        // O que acabou de ficar pronto vem antes; depois, pela data da pasta.
        let prontos = ui.downloads.iter().filter(|l| l.cor == 1 && !l.alvo.is_empty()).map(|l| l.alvo.as_str());
        let mut alvos: Vec<&str> = Vec::new();
        for a in prontos.chain(ui.instalados.iter().map(String::as_str)) { if !alvos.contains(&a) { alvos.push(a); } }
        alvos.truncate(NA_FILEIRA * 2);
        let mut onde: std::collections::HashMap<&str, u32> = Default::default();
        let quer: std::collections::HashSet<&str> = alvos.iter().copied().chain(ui.downloads.iter().map(|l| l.alvo.as_str())).filter(|a| !a.is_empty()).collect();
        if !quer.is_empty() {
            for i in 0..lib.len() { if let Some(a) = quer.get(lib.target(i)) { onde.entry(a).or_insert(i as u32); } }
        }
        // A linha pronta já não aponta para o catálogo: acha o jogo instalado pelo nome.
        let pelo_nome = |l: &DownloadRow| (0..lib.len()).find(|&i| lib.source[i] != Source::Catalogue && lib.title(i).eq_ignore_ascii_case(&l.titulo)).map(|i| i as u32);
        let instalados = alvos.iter().filter_map(|a| onde.get(a).copied()).filter(|&i| lib.instalado(i as usize)).take(NA_FILEIRA).collect();
        let jogos = ui.downloads.iter().map(|l| onde.get(l.alvo.as_str()).copied().or_else(|| pelo_nome(l))).collect();
        (ui.xbox.fila.instalados, ui.xbox.fila.jogos, ui.xbox.fila.chave) = (instalados, jogos, chave);
    }
    assentar(ui);
}

/// O foco num lugar que existe: a fila encolhe sozinha.
fn assentar(ui: &mut UiState) {
    let (nb, ni, nl) = (botoes(ui).len(), ui.xbox.fila.instalados.len(), ui.downloads.len());
    let f = &mut ui.xbox.fila;
    if f.zona == Zona::Lista && nl == 0 { (f.zona, f.coluna) = (Zona::Botoes, 0); }
    if f.zona == Zona::Botoes && nb == 0 { (f.zona, f.coluna) = (Zona::Instalados, 0); }
    if f.zona == Zona::Instalados && ni == 0 { (f.zona, f.coluna) = (if nl > 0 { Zona::Lista } else { Zona::Botoes }, 0); }
    let n = match f.zona { Zona::Instalados => ni, Zona::Botoes => nb, Zona::Lista => 1 };
    f.coluna = f.coluna.min(n.saturating_sub(1));
}

pub fn jogo_da_fila(ui: &mut UiState) -> Option<u32> { ui.xbox.fila.abrir.take() }

/// O B desarma antes de sair.
pub fn voltar_na_fila(ui: &mut UiState) -> bool {
    let armado = ui.xbox.fila.armado || ui.download_confirm != 0;
    (ui.xbox.fila.armado, ui.download_confirm) = (false, 0);
    ui.tema == crate::temas::Tema::Xbox && armado
}

pub fn passo_da_fila(ui: &mut UiState, p: &crate::Pending, acao: &mut Option<DownloadAction>) {
    assentar(ui);
    let (cima, baixo, esq, dir) = (p.up as usize, p.down as usize, p.left as usize, p.right as usize);
    let (ni, total) = (ui.xbox.fila.instalados.len(), ui.downloads.len());
    let b = botoes(ui);
    if cima + baixo + esq + dir > 0 { (ui.xbox.fila.armado, ui.xbox.fila.mexeu) = (false, true); }
    ui.xbox.fila.mexeu |= p.accept;
    match ui.xbox.fila.zona {
        Zona::Instalados => {
            let f = &mut ui.xbox.fila;
            f.coluna = (f.coluna + dir).saturating_sub(esq).min(ni.saturating_sub(1));
            if baixo > 0 && !b.is_empty() { (f.zona, f.coluna) = (Zona::Botoes, 0); }
            else if p.accept { f.abrir = f.instalados.get(f.coluna).copied(); }
        }
        Zona::Botoes => {
            let f = &mut ui.xbox.fila;
            f.coluna = (f.coluna + dir).saturating_sub(esq).min(b.len().saturating_sub(1));
            if cima > 0 && ni > 0 { (f.zona, f.coluna) = (Zona::Instalados, 0); }
            else if baixo > 0 && total > 0 { (f.zona, f.coluna) = (Zona::Lista, 0); ui.download_sel = 0; }
            else if p.accept {
                match b.get(f.coluna) {
                    Some(Botao::Pausar) => *acao = Some(DownloadAction::PausarTudo),
                    Some(Botao::Retomar) => *acao = Some(DownloadAction::RetomarTudo),
                    Some(Botao::Cancelar) if f.armado => { f.armado = false; *acao = Some(DownloadAction::CancelarTudo); }
                    Some(Botao::Cancelar) => f.armado = true,
                    Some(Botao::Limpar) => *acao = Some(DownloadAction::LimparProntas),
                    Some(Botao::Codigo) => *acao = Some(DownloadAction::Entrar),
                    Some(Botao::Colar) => *acao = Some(DownloadAction::ColarToken),
                    Some(Botao::Digitar) => { ui.token_draft.clear(); ui.keyboard = Some(layout::Keyboard::new(layout::Typing::DebridToken)); }
                    None => {}
                }
            }
        }
        Zona::Lista if total > 0 => {
            if cima > ui.download_sel {
                (ui.xbox.fila.zona, ui.xbox.fila.coluna, ui.download_confirm) = (Zona::Botoes, 0, 0);
            } else {
                ui.download_sel = (ui.download_sel + baixo - cima).min(total - 1);
                let id = ui.downloads[ui.download_sel].id;
                if ui.download_pick != id { ui.download_confirm = 0; }
                ui.download_pick = id;
                if p.accept { (*acao, ui.download_confirm) = (Some(DownloadAction::Principal(id)), 0); }
                if p.toggle_search && ui.downloads[ui.download_sel].primeiro.is_some() { (*acao, ui.download_confirm) = (Some(DownloadAction::Priorizar(id)), 0); }
                if p.favorite {
                    // São dois apertos, como nos outros temas.
                    if ui.downloads[ui.download_sel].na_steam() { *acao = Some(DownloadAction::Principal(id)); }
                    else if ui.download_confirm == id { (*acao, ui.download_confirm) = (Some(DownloadAction::Cancelar(id)), 0); } else { ui.download_confirm = id; }
                }
            }
        }
        Zona::Lista => {}
    }
    // Os ombros trocam o disco de destino.
    if p.tab_next { *acao = Some(DownloadAction::Pasta(1)); }
    if p.tab_prev { *acao = Some(DownloadAction::Pasta(-1)); }
}

/// Só nas capturas: `zona,posição` (0 instalados, 1 botões, 2 lista).
pub fn fila_por_captura(ui: &mut UiState, onde: &str) {
    let v: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let n = v.get(1).copied().unwrap_or(0);
    (ui.xbox.fila.dentro, ui.xbox.fila.mexeu) = (true, true);
    (ui.xbox.fila.zona, ui.xbox.fila.coluna) = match v.first() { Some(0) => (Zona::Instalados, n), Some(1) => (Zona::Botoes, n), _ => { ui.download_sel = n; (Zona::Lista, 0) } };
}

fn sobe(ui: &UiState) -> f32 { if ui.xbox.fila.instalados.is_empty() { SEM_FILEIRA } else { 0.0 } }

pub(super) fn animar(ui: &mut UiState, dt: f32) -> bool {
    if ui.screen != Screen::Downloads { return false; }
    let fim = CY - sobe(ui) + PASSO_C * ui.download_sel.min(ui.downloads.len().saturating_sub(1)) as f32 + CARTAO_H;
    let alvo = if ui.xbox.fila.zona == Zona::Lista { (fim - 944.0).max(0.0) } else { 0.0 };
    if ui.motion.reduced { ui.xbox.fila.rola = Corrida::em(alvo); return false; }
    ui.xbox.fila.rola.ir(alvo, dt, ROLAR)
}

/// "PREPARANDO NO REAL-DEBRID" como se lê.
fn frase(rotulo: &str) -> String {
    let m = rotulo.to_lowercase().replace("real-debrid", "Real-Debrid");
    let mut c = m.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A linha de estado do cartão: "Baixando. Faltam 51 min".
fn estado(l: &DownloadRow) -> String {
    let f = frase(&l.rotulo);
    if l.falta.is_empty() { return f; }
    let mut c = l.falta.chars();
    let resto: String = c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default();
    if resto == f { f } else { format!("{f}. {resto}") }
}

pub fn fila(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO_F, 0.0);
        let at = t.list.mark();
        corpo(t, lib);
        t.chega(at);
    });
}

fn corpo(t: &mut Tela, lib: &Library) {
    let (ui, s) = (t.ui, t.r.s);
    let f = &ui.xbox.fila;
    let topo = -f.rola.agora(ROLAR);
    t.titulo_da_pagina(144.0, 84.0 + topo, "Gerenciar", "Fila");

    /* ---------------- os instalados há pouco ---------------- */
    let mut anel = None;
    if !f.instalados.is_empty() {
        t.menor(D48, 0.77, 144.0, 164.0 + topo, "Instalados recentemente", 900.0, BRANCO);
        for (k, &i) in f.instalados.iter().enumerate().filter(|(_, i)| (**i as usize) < lib.len()) {
            let (x, y) = (IX + PASSO_I * k as f32, IY + topo);
            let foco = f.zona == Zona::Instalados && k == f.coluna;
            t.quadrada(lib, i as usize, x, y, LADO_I);
            if foco { t.tarja(x, y, LADO_I, LADO_I, LADO_I, lib.title(i as usize), 1.0); anel = Some((x, y, LADO_I, LADO_I)); }
            t.list.alvo_foco(x * s, y * s, LADO_I * s, LADO_I * s, foco, |ui, i| (ui.xbox.fila.zona, ui.xbox.fila.coluna) = (Zona::Instalados, i), k);
        }
    }
    let topo = topo - sobe(ui);

    /* ---------------- a fila ---------------- */
    t.menor(D48, 0.77, 144.0, 505.0 + topo, "Instalando", 500.0, BRANCO);
    let pasta = [ui.download_pasta.as_str(), ui.download_livre.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
    if !pasta.is_empty() {
        let at = t.list.mark();
        let g = t.letra(R20);
        let lw = t.list.prompt(g, ui, 0.0, 0.0, "[LB] [RB]", BRANCO) / s;
        t.list.apagar(at);
        let pw = t.mede(R20, &pasta).min(800.0);
        t.fala_ate(R20, IX + CARTAO_W - pw, 505.0 + topo, &pasta, 801.0, APAGADO);
        t.list.prompt(g, ui, (IX + CARTAO_W - pw - lw - 16.0) * s, (505.0 + topo) * s - g.line_height * 0.5, "[LB] [RB]", APAGADO);
    }
    let b = botoes(ui);
    for (k, q) in b.iter().enumerate() {
        let (x, y) = (IX + 268.0 * k as f32, BOTAO_Y + topo);
        let foco = f.zona == Zona::Botoes && k == f.coluna;
        t.ret(x, y, BOTAO_W, BOTAO_H, 3.0, if foco { argb(0xff4d4d4d) } else { argb(0xff383838) });
        let nome = q.nome(f.armado && foco);
        let lw = t.mede(R26, nome);
        t.fala(R26, x + (BOTAO_W - lw) * 0.5, y + 32.0, nome, BRANCO);
        if foco { anel = Some((x, y, BOTAO_W, BOTAO_H)); }
        t.list.alvo_foco(x * s, y * s, BOTAO_W * s, BOTAO_H * s, foco, |ui, i| (ui.xbox.fila.zona, ui.xbox.fila.coluna) = (Zona::Botoes, i), k);
    }
    if ui.downloads.is_empty() { vazia(t, topo); }

    let sel = ui.download_sel.min(ui.downloads.len().saturating_sub(1));
    for (k, l) in ui.downloads.iter().enumerate() {
        let y = CY + topo + PASSO_C * k as f32;
        if y > t.r.h || y + CARTAO_H < 0.0 { continue; }
        let foco = f.zona == Zona::Lista && k == sel;
        cartao(t, lib, l, f.jogos.get(k).copied().flatten(), y, foco);
        if foco { anel = Some((IX, y, CARTAO_W, CARTAO_H)); }
        t.list.alvo_clique(IX * s, y * s, CARTAO_W * s, CARTAO_H * s, foco, |ui, i| {
            ui.xbox.fila.zona = Zona::Lista;
            ui.download_sel = i;
            if let Some(l) = ui.downloads.get(i) { ui.download_pick = l.id; }
        }, k);
    }
    if let Some((x, y, w, h)) = anel { t.borda(x, y, w, h, 8.0, 5.0); }

    let na_linha = ui.downloads.get(sel).filter(|_| f.zona == Zona::Lista);
    let y = na_linha.filter(|l| ui.download_confirm != l.id).and_then(|l| l.do_y()).map_or(String::new(), |y| format!("   [Y] {y}"));
    let dica = match na_linha {
        Some(l) if l.na_steam() => "[A] Abrir na Steam",
        Some(l) if ui.download_confirm == l.id => "[X] Cancelar mesmo   [B] Deixar",
        Some(l) if pausavel(l) => "[A] Pausar   [X] Cancelar",
        Some(l) if l.rotulo == "PAUSADA" => "[A] Retomar   [X] Cancelar",
        Some(l) if l.cor == 1 => "[A] Tirar da lista",
        Some(l) if l.rotulo == crate::download::ROTULO_ENTREGAR => "[A] Abrir em outro programa   [X] Cancelar",
        Some(_) => "[A] Tentar agora   [X] Cancelar",
        None => "",
    };
    t.dica(&format!("{dica}{y}"));
}

fn cartao(t: &mut Tela, lib: &Library, l: &DownloadRow, jogo: Option<u32>, y: f32, foco: bool) {
    let (x, fim) = (450.0, 1736.0);
    t.ret(IX, y, CARTAO_W, CARTAO_H, 4.0, if foco { argb(0xff454545) } else { CARTAO_COR });
    let jogo = jogo.filter(|&i| (i as usize) < lib.len());
    let tem_arte = jogo.is_some_and(|i| t.ui.ps5_capas.contains_key(&i) || lib.cover[i as usize] >= 0);
    match (jogo, t.ui.fila_capas.get(&l.id).copied()) {
        // A do jogo na biblioteca some quando a vaga dela na placa vai para outro: a da linha, não.
        (_, Some(f)) if !tem_arte => t.capa_da_fatia(f, IX, y, CARTAO_H, CARTAO_H, 4.0),
        (Some(i), _) => t.quadrada(lib, i as usize, IX, y, CARTAO_H),
        (None, _) => {
            t.ret(IX, y, CARTAO_H, CARTAO_H, 4.0, VAZIO);
            t.fino(icon::DOWNLOAD, IX + CARTAO_H * 0.5, y + CARTAO_H * 0.5, 64.0, APAGADO);
        }
    }
    let vw = if l.velocidade.is_empty() { 0.0 } else { t.mede(R26, &l.velocidade) };
    if vw > 0.0 { t.fala(R26, fim - vw, y + 49.0, &l.velocidade, BRANCO); }
    t.fala_ate(S26, x, y + 49.0, &l.titulo, fim - x - vw - 40.0, BRANCO);
    t.fala_ate(R26, x - 1.0, y + 85.0, &estado(l), fim - x, BRANCO);
    let mostra = !l.percentual.is_empty() && (l.fracao > 0.0 || l.rotulo == "INSTALANDO");
    let pw = if mostra { t.mede(R26, &l.percentual) } else { 0.0 };
    if mostra { t.fala(R26, fim - pw, y + 153.0, &l.percentual, BRANCO); }
    let de_onde = if l.tamanho.starts_with(|c: char| c.is_ascii_digit()) { format!("Rede: {}", l.tamanho) } else { l.tamanho.clone() };
    t.fala_ate(R26, x - 1.0, y + 153.0, &de_onde, fim - x - pw - 40.0, BRANCO);
    if l.cor != 1 { t.ret(x, y + 183.0, fim + 1.0 - x, 8.0, 4.0, if foco { argb(0xff5a5a5a) } else { argb(0xff3f3f3f) }); }
    if l.fracao > 0.0 && l.cor != 1 { t.ret(x, y + 183.0, ((fim + 1.0 - x) * l.fracao.min(1.0)).max(8.0), 8.0, 4.0, if l.cor == 2 { argb(0xfff2c84b) } else { BRANCO }); }
    // Embaixo da barra: o motivo de estar parado, ou por onde vem e o arquivo da vez.
    let nota = if !l.motivo.is_empty() { l.motivo.clone() } else {
        let vez = if l.arquivos.1 > 1 { format!("Arquivo {} de {}", l.arquivos.0, l.arquivos.1) } else { String::new() };
        [l.caminho.as_str(), vez.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ")
    };
    t.fala_ate(R20, x, y + 213.0, &nota, fim - x, if l.cor == 2 { argb(0xfff2c84b) } else { argb(0xffd0d0d0) });
}

/// Sem nada na fila: a frase, ou a entrada da conta do Real-Debrid.
fn vazia(t: &mut Tela, topo: f32) {
    let ui = t.ui;
    if ui.debrid_ok {
        t.fala(R26, IX, 584.0 + topo, "Nada na sua fila agora.", BRANCO);
        t.fala(R26, IX, 584.0 + topo + ENTRELINHA, "Escolha um jogo na loja e aperte Baixar: ele aparece aqui.", BRANCO);
        return;
    }
    let y = 690.0 + topo;
    if !ui.device_code.is_empty() {
        t.menor(D48, 1.0, 144.0, y, &ui.device_code, 900.0, BRANCO);
        t.fala(R26, IX, y + 56.0, "Digite este código em real-debrid.com/device no celular.", BRANCO);
    } else {
        t.fala(R26, IX, y, "Conecte a sua conta do Real-Debrid para baixar por link direto.", BRANCO);
        t.fala(R26, IX, y + ENTRELINHA, "Sem ela, a loja ainda baixa por torrent.", BRANCO);
    }
    if !ui.download_status.is_empty() { t.fala_ate(R26, IX, y + 110.0, &ui.download_status, 1500.0, APAGADO); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{temas::Tema, Pending};

    fn ui(n: usize) -> UiState {
        let downloads = (0..n as u64).map(|i| DownloadRow { id: i + 1, rotulo: ["BAIXANDO", "PAUSADA", "PRONTA", "NA FILA"][i as usize % 4].into(), cor: [0, 3, 1, 3][i as usize % 4], ..Default::default() }).collect();
        UiState { tema: Tema::Xbox, screen: Screen::Downloads, debrid_ok: true, downloads, ..Default::default() }
    }
    fn aperta(ui: &mut UiState, p: Pending) -> Option<DownloadAction> { let mut a = None; passo_da_fila(ui, &p, &mut a); a }

    #[test]
    fn a_fila_inteira_abre_a_steam_uma_vez_so() {
        let linha = |id, rotulo: &str, cor, tamanho: &str| DownloadRow { id, rotulo: rotulo.into(), cor, tamanho: tamanho.into(), ..Default::default() };
        let mut ui = UiState::default();
        ui.downloads = vec![linha(1, "BAIXANDO", 0, "4 GB"), linha(2, "BAIXANDO", 0, "Steam · x"), linha(3, "NA FILA", 3, "Steam · x"), linha(4, "FALHOU", 2, "Steam · x"), linha(5, "PRONTA", 1, "Steam · x")];
        assert_eq!(acoes_da_fila(&ui, DownloadAction::PausarTudo), [DownloadAction::Principal(1), DownloadAction::Principal(2)]);
        assert_eq!(acoes_da_fila(&ui, DownloadAction::CancelarTudo), [DownloadAction::Cancelar(1), DownloadAction::Cancelar(4), DownloadAction::Principal(2)]);
        assert_eq!(acoes_da_fila(&ui, DownloadAction::LimparProntas), [DownloadAction::Principal(5)]);
    }

    #[test]
    fn da_linha_aos_botoes_e_a_fila_inteira() {
        let mut u = ui(4);
        assert_eq!(aperta(&mut u, Pending { down: 1, ..Default::default() }), None);
        assert_eq!(aperta(&mut u, Pending { accept: true, ..Default::default() }), Some(DownloadAction::Principal(2)));
        // O X são dois apertos, e andar desarma.
        assert_eq!(aperta(&mut u, Pending { favorite: true, ..Default::default() }), None);
        aperta(&mut u, Pending { down: 1, ..Default::default() });
        assert_eq!(aperta(&mut u, Pending { favorite: true, ..Default::default() }), None);
        assert_eq!(aperta(&mut u, Pending { favorite: true, ..Default::default() }), Some(DownloadAction::Cancelar(3)));
        // Para cima da primeira: os botões.
        aperta(&mut u, Pending { up: 9, ..Default::default() });
        assert_eq!(u.xbox.fila.zona, Zona::Botoes);
        let a = aperta(&mut u, Pending { accept: true, ..Default::default() }).unwrap();
        assert_eq!(acoes_da_fila(&u, a), [DownloadAction::Principal(1), DownloadAction::Principal(4)]);
        // Cancelar tudo também pede dois apertos, e poupa a pronta.
        aperta(&mut u, Pending { right: 1, ..Default::default() });
        assert_eq!(aperta(&mut u, Pending { accept: true, ..Default::default() }), None);
        assert!(voltar_na_fila(&mut u) && !voltar_na_fila(&mut u));
        aperta(&mut u, Pending { accept: true, ..Default::default() });
        let a = aperta(&mut u, Pending { accept: true, ..Default::default() }).unwrap();
        assert_eq!(acoes_da_fila(&u, a), [DownloadAction::Cancelar(1), DownloadAction::Cancelar(2), DownloadAction::Cancelar(4)]);
    }

    #[test]
    fn sem_fila_o_foco_cai_no_que_existe() {
        let mut u = ui(0);
        u.debrid_ok = false;
        assert_eq!(aperta(&mut u, Pending { accept: true, ..Default::default() }), Some(DownloadAction::Entrar));
        let mut lib = Library::default();
        let i = lib.push("Jogo", Source::Local, 0, 0);
        lib.set_target(i, "C:/jogo.exe");
        u.instalados = vec!["C:/jogo.exe".into(), "C:/outro.exe".into()];
        arrumar_fila(&mut u, &lib);
        assert_eq!(u.xbox.fila.instalados, [i as u32]);
        aperta(&mut u, Pending { up: 1, ..Default::default() });
        aperta(&mut u, Pending { accept: true, ..Default::default() });
        assert_eq!(jogo_da_fila(&mut u), Some(i as u32));
        assert_eq!(jogo_da_fila(&mut u), None);
    }

    #[test]
    fn o_estado_se_le_como_frase() {
        let l = DownloadRow { rotulo: "PREPARANDO NO REAL-DEBRID".into(), ..Default::default() };
        assert_eq!(estado(&l), "Preparando no Real-Debrid");
        let l = DownloadRow { rotulo: "BAIXANDO".into(), falta: "faltam 51 min".into(), ..Default::default() };
        assert_eq!(estado(&l), "Baixando. Faltam 51 min");
    }
}
