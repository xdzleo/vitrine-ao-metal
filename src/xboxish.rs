//! O tema Xbox Series: a dash do Xbox Series X|S como ela é hoje, desenhada do zero aqui.
//!
//! A REFERÊNCIA É O CONSOLE, e não um tema: o Início de 2023 em diante (a arte na tela
//! inteira, os atalhos no alto, a fileira de jogos baixa e os cartões embaixo dela), "Meus
//! jogos e apps" com a lista à esquerda, a página do jogo que abre por cima da arte, e o
//! guia do botão Xbox. As medidas foram tomadas de fotos da tela, na régua de 1920×1080.
//! NENHUM ARQUIVO DA MICROSOFT NEM DE OUTRO TEMA está aqui: as ondas do fundo são uma conta
//! (`ondas`), os ícones são os da casa, e a letra é a Segoe UI do Windows.
//!
//! O que é daqui: o Início, a Biblioteca, a página do jogo e o guia. O resto do Tungsten usa
//! as telas de sempre nas cores do tema (ver `temas::cor`). As peças de desenho (`Tela`) são
//! as do `ps5ish.rs`.
//!
//! O GUIA troca só a forma do menu rápido: tudo o que o menu tem está nele, dividido nas
//! abas do console, e cada item devolve a mesma `Action` de antes.

use crate::{
    console_model::{Action, Input, Page, PowerAction},
    glass,
    layout::{self, Focus, Fonts, Grid, QuadList, Screen, UiState, SOURCES},
    library::{Library, Source},
    listas::Prateleira,
    motion::mix,
    ps5ish::{argb, mistura, regua, selos, trecho, video_aparece, Corrida, Tela, BRANCO, FAZ_TEMPO, L40, L52, R20, R26, S22, S26},
    recomp_screen,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color, Theme},
};

/// Quantos jogos a fileira mostra; a oitava vaga é "Meus jogos e apps".
pub const VAGAS: usize = 7;
/// Quantos jogos cada grupo de baixo mostra.
const NO_GRUPO: usize = 7;
/// As listas que viram grupos abaixo da fileira.
const GRUPOS: [Prateleira; 3] = [Prateleira::Jogados, Prateleira::Lancamentos, Prateleira::Melhores];

// As fileiras do Início. 0 e 2 são os mesmos números das outras dashes.
pub const TOPO: usize = 0;
pub const FILEIRA: usize = 2;
pub const MAIS: usize = 4;
pub const CARTOES: usize = 6;
/// O primeiro grupo; os outros vêm em seguida.
pub const GRUPO: usize = 7;

const FOCO: Color = argb(0xff2ba43d);
const VERDE: Color = argb(0xff107c10);
const FUNDO: Color = argb(0xff1f1f1f);
const CHAPA: Color = argb(0xff2b2b2b);
const VAZIO: Color = argb(0xff1a1a1a);
const APAGADO: Color = argb(0xffa6a6a6);
const PRETO: Color = [0.0, 0.0, 0.0, 1.0];

const ANDAR: f32 = 0.16;
const ROLAR: f32 = 0.28;

/* ------------------------------------------------------------------ */
/* Estado e tempo                                                      */
/* ------------------------------------------------------------------ */

/// As abas do guia.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Aba { #[default] Guia, Jogo, Som, Pessoas, Perfil }

/// O que um item do guia faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Retomar, Inicio, Jogos, Recente(usize),
    Conquistas, Overlay, Capturar, Gravar, EasyFps, Ventoinhas, Fechar,
    Volume, Mudo, Social, Perfil, Downloads, Catalogo, Ajustes, Energia,
}

#[derive(Clone, Debug)]
pub struct Estado {
    entrou: bool,
    /// Onde o foco estava ao sair do Início (fileira, posição, jogo da fileira).
    volta: (usize, usize, usize),
    aba: Aba,
    sel: usize,
    /// O guia está na tela, ou uma página que se abre dele (energia, ventoinhas...).
    no_guia: bool,
    foco_id: u64,
    foco_t: f32,
    tela_id: u64,
    tela_t: f32,
    aba_t: f32,
    video_t: f32,
    pos: Corrida,
    rolagem: Corrida,
    zoom_c: Corrida,
    ficha_id: (usize, u32),
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            entrou: false, volta: (FILEIRA, 0, 0), aba: Aba::Guia, sel: 0, no_guia: false,
            foco_id: 0, foco_t: FAZ_TEMPO, tela_id: 0, tela_t: FAZ_TEMPO, aba_t: FAZ_TEMPO, video_t: 0.0,
            pos: Corrida::em(0.0), rolagem: Corrida::em(0.0), zoom_c: Corrida::em(0.0), ficha_id: (usize::MAX, 0),
        }
    }
}

fn no_inicio(ui: &UiState) -> bool { ui.screen == Screen::Console && ui.console.page == Page::Home }
/// O guia aberto: o menu rápido deste tema.
pub fn no_guia(ui: &UiState) -> bool { ui.screen == Screen::Console && ui.console.page == Page::Quick }

fn foco_id(ui: &UiState) -> u64 {
    let f = match ui.focus { Focus::Grid => 0, Focus::Header(i) => 100 + i as u64, Focus::Sources(i) => 200 + i as u64, Focus::Modes(i) => 300 + i as u64, Focus::Search => 400 };
    mistura(&[ui.screen as u64, no_guia(ui) as u64, ui.console.row as u64, ui.console.selected as u64, ui.detail_action as u64, ui.ps5.secao as u64, ui.selected as u64, f, ui.xbox.aba as u64, ui.xbox.sel as u64])
}

/// Quanto o Início rolou para a fileira `linha` ficar à vista.
fn rola_ate(linha: usize, grupos: usize) -> f32 {
    if linha < GRUPO || grupos == 0 { return 0.0; }
    1080.0 + (linha - GRUPO).min(grupos.saturating_sub(2)) as f32 * PASSO_GRUPO
}

/// Avança os tempos. Devolve se algo ainda anda.
pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    let (inicio, guia, reduzido) = (no_inicio(ui), no_guia(ui), ui.motion.reduced);
    let tela = mistura(&[ui.screen as u64, guia as u64]);
    let pos = ui.console.pick.min(ui.home_count) as f32;
    let rola = rola_ate(if inicio { ui.console.row } else { FILEIRA }, ui.xbox_grupos.len());
    let video = inicio && ui.media_ready;
    let ficha = (ui.detail, ui.detail_appid);
    let na_ficha = ui.screen == Screen::Detail;
    let dentro = guia || (ui.screen == Screen::Console && !matches!(ui.console.page, Page::Home | Page::Switcher | Page::Tarefas | Page::Apps));
    if guia && !ui.xbox.no_guia { (ui.xbox.aba, ui.xbox.sel) = (Aba::Guia, 0); }
    ui.xbox.no_guia = dentro || (ui.xbox.no_guia && ui.screen != Screen::Console && ui.xbox.aba != Aba::Guia);
    if na_ficha && ficha != ui.xbox.ficha_id {
        ui.xbox.ficha_id = ficha;
        (ui.ps5.secao, ui.ps5.zoom) = (0, false);
        ui.xbox.zoom_c = Corrida::em(0.0);
    }
    if inicio && ui.xbox.entrou { ui.xbox.volta = (ui.console.row, ui.console.selected, ui.console.pick); }
    let zoom = ui.ps5.zoom as u8 as f32;
    let foco = foco_id(ui);
    let e = &mut ui.xbox;
    e.video_t = if video { e.video_t + dt } else { 0.0 };
    if reduzido {
        (e.foco_t, e.tela_t, e.aba_t) = (FAZ_TEMPO, FAZ_TEMPO, FAZ_TEMPO);
        (e.foco_id, e.tela_id) = (foco, tela);
        (e.pos, e.rolagem, e.zoom_c) = (Corrida::em(pos), Corrida::em(rola), Corrida::em(zoom));
        return false;
    }
    if e.foco_id != foco { (e.foco_id, e.foco_t) = (foco, 0.0); } else { e.foco_t = (e.foco_t + dt).min(FAZ_TEMPO); }
    if e.tela_id != tela { (e.tela_id, e.tela_t) = (tela, 0.0); } else { e.tela_t = (e.tela_t + dt).min(FAZ_TEMPO); }
    e.aba_t = (e.aba_t + dt).min(FAZ_TEMPO);
    let mut anda = e.pos.ir(pos, dt, ANDAR);
    anda |= e.rolagem.ir(rola, dt, ROLAR);
    anda |= e.zoom_c.ir(zoom, dt, 0.2);
    anda || e.foco_t < 0.3 || e.tela_t < 0.4 || e.aba_t < 0.3 || (video && e.video_t < 0.6)
}

/// O vídeo de fundo pode tocar: o foco está na fileira ou nos cartões, num jogo.
pub fn pede_video(ui: &UiState) -> bool {
    use crate::temas::VideoFundo;
    no_inicio(ui) && ui.console.row < GRUPO && ui.console.row != MAIS && ui.home_count > 0
        && match ui.ps5_video { VideoFundo::Nenhum => false, VideoFundo::Micro => true, VideoFundo::Trailer => !ui.ps5_video_parado }
}

/// Os jogos de que vale ter a capa quadrada na grade.
pub fn grade_perto(ui: &UiState, w: f32, h: f32, total: usize) -> std::ops::Range<usize> {
    let (r, g) = (regua(w, h), grade(w, h, total));
    let (col, passo, vista) = (g.columns as usize, g.cell_h / r.s, ui.scroll / r.s);
    let a = ((vista / passo).floor() as i32 - 1).max(0) as usize * col;
    let z = ((vista + r.h) / passo).ceil().max(0.0) as usize * col + col;
    a.min(total)..z.min(total)
}

/// De que jogo é a arte do fundo.
pub fn destaque(ui: &UiState) -> u32 {
    if no_guia(ui) {
        return if ui.home_running != u32::MAX { ui.home_running } else { ui.home_games[0] };
    }
    let c = &ui.console;
    if let Some((_, jogos)) = c.row.checked_sub(GRUPO).and_then(|g| ui.xbox_grupos.get(g)) {
        return jogos.get(c.selected).copied().unwrap_or(u32::MAX);
    }
    if ui.home_count == 0 { return u32::MAX; }
    ui.home_games[c.pick.min(ui.home_count - 1)]
}

/* ------------------------------------------------------------------ */
/* Navegação do Início                                                 */
/* ------------------------------------------------------------------ */

const ATALHOS: [(&str, char); 4] = [("Meus jogos e apps", icon::LIBRARY), ("Catálogo", icon::SHOP), ("Buscar", icon::SEARCH), ("Configurações", icon::SETTINGS)];

/// O foco na fileira, na vaga `p` (a última é "Meus jogos e apps").
fn na_vaga(ui: &mut UiState, p: usize) {
    let p = p.min(ui.home_count);
    ui.console.pick = p;
    (ui.console.row, ui.console.selected) = if p == ui.home_count { (MAIS, 0) } else { (FILEIRA, p) };
}

pub fn sair(ui: &mut UiState) { ui.xbox.entrou = false; }

/// O Início apareceu: o foco volta para onde estava, e nunca num lugar que sumiu.
pub fn chegar(ui: &mut UiState, apertou: bool) {
    let n = ui.home_count;
    if !ui.xbox.entrou && (n > 0 || apertou) {
        let (linha, sel, pick) = ui.xbox.volta;
        ui.console.pick = pick.min(n);
        (ui.console.row, ui.console.selected) = (linha, sel);
        ui.xbox.entrou = true;
    } else if !ui.xbox.entrou {
        na_vaga(ui, 0);
    }
    let c = &mut ui.console;
    c.pick = c.pick.min(n);
    let cabem = match c.row {
        TOPO => ATALHOS.len() + 1,
        CARTOES => 4,
        l if l >= GRUPO => ui.xbox_grupos.get(l - GRUPO).map_or(0, |g| g.1.len()),
        _ => { let p = c.pick; return na_vaga(ui, p); }
    };
    if cabem == 0 { let p = c.pick; na_vaga(ui, p) } else { c.selected = c.selected.min(cabem - 1); }
}

/// Um passo do controle no Início. `aberto`: o jogo da fileira em foco é o que está rodando.
pub fn passo(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    ui.console.cheia = false;
    let (linha, sel, p) = (ui.console.row, ui.console.selected, ui.console.pick.min(ui.home_count));
    let grupos = ui.xbox_grupos.len();
    if i.back {
        // O B volta à fileira; nela, ao primeiro jogo.
        na_vaga(ui, if matches!(linha, FILEIRA | MAIS) { 0 } else { p });
        return Action::None;
    }
    // LB, RB e os gatilhos pulam de seção, como a rolagem do console.
    let desce = i.down > 0 || i.tab_next || i.filter_next;
    let sobe = i.up > 0 || i.tab_prev || i.filter_prev;
    let lado = |sel: usize, fim: usize| sel.saturating_add(i.right as usize).min(fim).saturating_sub(i.left as usize);
    let do_grupo = |ui: &UiState, g: usize, col: usize| (GRUPO + g, col.min(ui.xbox_grupos[g].1.len() - 1));
    match linha {
        TOPO => {
            if desce { na_vaga(ui, p); return Action::None; }
            ui.console.selected = lado(sel, ATALHOS.len());
            if i.accept {
                return [Action::Profile, Action::Library, Action::Catalogue, Action::Buscar, Action::Settings][ui.console.selected.min(4)];
            }
        }
        CARTOES => {
            if sobe { na_vaga(ui, p); return Action::None; }
            if desce {
                if grupos > 0 { (ui.console.row, ui.console.selected) = do_grupo(ui, 0, [0, 2, 4, 5][sel.min(3)]); }
                return Action::None;
            }
            ui.console.selected = lado(sel, 3);
            if i.accept { return [Action::Friends, Action::Settings, Action::Profile, Action::Downloads][ui.console.selected.min(3)]; }
        }
        l if l >= GRUPO && l - GRUPO < grupos => {
            let g = l - GRUPO;
            if sobe {
                (ui.console.row, ui.console.selected) = if g == 0 { (CARTOES, (sel * 4 / NO_GRUPO).min(3)) } else { do_grupo(ui, g - 1, sel) };
                return Action::None;
            }
            if desce {
                if g + 1 < grupos { (ui.console.row, ui.console.selected) = do_grupo(ui, g + 1, sel); }
                return Action::None;
            }
            let jogos = &ui.xbox_grupos[g].1;
            let sel = lado(sel, jogos.len() - 1);
            let jogo = jogos[sel];
            ui.console.selected = sel;
            if i.accept || i.alternate { return Action::Abrir { jogo, jogar: i.alternate }; }
        }
        _ => {
            if sobe {
                (ui.console.row, ui.console.selected) = (TOPO, [0, 0, 1, 1, 2, 3, 4, 4][p.min(7)]);
                return Action::None;
            }
            if desce {
                (ui.console.row, ui.console.selected) = (CARTOES, (p / 2).min(3));
                return Action::None;
            }
            let p = lado(p, ui.home_count);
            na_vaga(ui, p);
            let jogo = p < ui.home_count;
            if i.accept { return if jogo { Action::Game(p) } else { Action::Library }; }
            if i.alternate && jogo { return if aberto { Action::Resume } else { Action::Jogar(p) }; }
        }
    }
    Action::None
}

/* ------------------------------------------------------------------ */
/* Peças                                                               */
/* ------------------------------------------------------------------ */

/// Segundos desde que o foco mudou, ou "faz tempo" com o movimento reduzido.
fn desde_o_foco(ui: &UiState) -> f32 { if ui.motion.reduced { FAZ_TEMPO } else { ui.xbox.foco_t } }

impl Tela<'_, '_, '_> {
    /// O foco do console: a borda verde arredondada, solta do bloco, com um brilho em volta.
    fn borda(&mut self, x: f32, y: f32, w: f32, h: f32, folga: f32, raio: f32) {
        let (s, p) = (self.r.s, trecho(desde_o_foco(self.ui), 0.0, 0.10));
        for (fora, forca, traco) in [(9.0, 0.07, 4.0), (6.0, 0.16, 4.0), (3.0, 0.34, 4.0), (0.0, 1.0, 4.0)] {
            let f = folga + fora;
            self.list.bordered((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, alpha(FOCO, 0.0), alpha(FOCO, forca * p), traco * s, (raio + f) * s);
        }
    }
    /// A tarja preta com o nome, no pé do bloco em foco.
    fn tarja(&mut self, x: f32, y: f32, w: f32, h: f32, nome: &str, forca: f32) {
        self.ret(x, y + h - 52.0, w, 52.0, 4.0, alpha(PRETO, 0.86 * forca));
        self.diz_ate(R26, x + 10.0, y + h - 26.0, nome, w - 20.0, alpha(BRANCO, forca));
    }
    /// A capa em pé; sem ela, a quadrada no meio do bloco, ou o nome.
    fn retrato(&mut self, lib: &Library, i: usize, x: f32, y: f32, w: f32, h: f32) {
        let s = self.r.s;
        if lib.cover[i] >= 0 {
            self.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, 4.0 * s, 0.5);
        } else if self.ui.ps5_capas.contains_key(&(i as u32)) {
            // Só a quadrada: ela no meio, e ela mesma escurecida no que sobra do bloco.
            self.capa(lib, i, x, y, w, h, 4.0);
            self.ret(x, y, w, h, 4.0, alpha(PRETO, 0.72));
            self.capa(lib, i, x, y + (h - w) * 0.5, w, w, 0.0);
        } else {
            self.sem_capa(lib.title(i), x, y, w, h);
        }
    }
    /// O bloco de quem não tem arte: escuro, com o nome no meio.
    fn sem_capa(&mut self, nome: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ret(x, y, w, h, 4.0, VAZIO);
        let k = if w > 190.0 { R26 } else { R20 };
        let linhas = self.quebra(k, nome, w - 24.0, 3);
        let alto = self.alto(k);
        for (n, l) in linhas.iter().enumerate() {
            let lw = self.mede(k, l);
            self.diz(k, x + (w - lw) * 0.5, y + h * 0.5 + (n as f32 - (linhas.len() - 1) as f32 * 0.5) * alto, l, BRANCO);
        }
    }
    fn quadrada(&mut self, lib: &Library, i: usize, x: f32, y: f32, d: f32) {
        if self.ui.ps5_capas.contains_key(&(i as u32)) || lib.cover[i] >= 0 {
            self.capa(lib, i, x, y, d, d, 4.0);
        } else {
            self.sem_capa(lib.title(i), x, y, d, d);
        }
    }
    /// A barra do que está baixando, e a marca do jogo aberto.
    fn andamento(&mut self, lib: &Library, i: usize, x: f32, y: f32, d: f32) {
        let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
        if baixando <= 100 {
            self.ret(x + 10.0, y + d - 16.0, d - 20.0, 6.0, 3.0, argb(0xb0000000));
            self.ret(x + 10.0, y + d - 16.0, ((d - 20.0) * baixando as f32 / 100.0).max(6.0), 6.0, 3.0, FOCO);
        }
        if self.ui.home_running as usize == i && !self.ui.running_name.is_empty() {
            let w = self.mede(R20, "Aberto") + 36.0;
            self.ret(x + 8.0, y + 8.0, w, 30.0, 15.0, argb(0xd9000000));
            self.ret(x + 18.0, y + 18.0, 10.0, 10.0, 5.0, argb(0xff6ccb5f));
            self.diz(R20, x + 33.0, y + 22.0, "Aberto", BRANCO);
        }
    }
    /// As dicas do controle, na caixa escura do canto de baixo.
    fn dicas(&mut self, texto: &str) {
        let (s, ui) = (self.r.s, self.ui);
        let f = self.letra(R26);
        // `prompt` desenha no tamanho do atlas; a largura só se sabe desenhando.
        let at = self.list.mark();
        let lw = self.list.prompt(f, ui, 0.0, 0.0, texto, BRANCO);
        self.list.apagar(at);
        let (x, y, h) = (self.r.w * s - 60.0 * s - lw - 40.0 * s, (self.r.h - 115.0) * s, 62.0 * s);
        self.list.rect(x, y, lw + 40.0 * s, h, argb(0xe60a0a0a), 5.0 * s);
        self.list.prompt(f, ui, x + 20.0 * s, y + (h - f.line_height) * 0.5, texto, BRANCO);
    }
    /// A foto da conta, redonda.
    fn avatar(&mut self, x: f32, y: f32, d: f32) {
        let s = self.r.s;
        if self.ui.avatar >= 0 {
            self.list.icon(x * s, y * s, d * s, d * s, self.ui.avatar as u32, d * 0.5 * s);
        } else {
            self.ret(x, y, d, d, d * 0.5, argb(0xfff2f2f2));
            self.simbolo(icon::ACCOUNT, x + d * 0.5, y + d * 0.5, d * 0.62, argb(0xff8a8a8a));
        }
    }
    fn relogio(&mut self, x_fim: f32, cy: f32) {
        let hora = self.ui.console_clock.clone();
        let mut x = x_fim - self.mede(S26, &hora);
        self.diz(S26, x, cy, &hora, BRANCO);
        if !self.ui.controle_bateria_txt.is_empty() {
            let t = self.ui.controle_bateria_txt.clone();
            x -= self.mede(R20, &t) + 26.0;
            self.diz(R20, x, cy, &t, BRANCO);
            self.simbolo(icon::GAME, x - 22.0, cy, 26.0, BRANCO);
            x -= 44.0;
        }
        if self.ui.downloads_ativos > 0 {
            let t = self.ui.downloads_ativos.to_string();
            x -= self.mede(R20, &t) + 22.0;
            self.diz(R20, x, cy, &t, BRANCO);
            self.simbolo(icon::DOWNLOAD, x - 18.0, cy, 24.0, BRANCO);
        }
    }
}

/// A arte do jogo na tela inteira; sem ela, as ondas.
fn arte(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    t.list.rect(0.0, 0.0, w, h, argb(0xff050a06), 0.0);
    if let Some(o) = ui.ps5_folha.as_ref().filter(|o| o.fotos == crate::ps5ish_folha::Fotos::Xbox) {
        let uv = o.fundo;
        t.foto(uv, 1.0);
    }
    let m = &ui.motion;
    let v = m.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
    if v > 0.001 { t.list.arte_cheia(0.0, 0.0, w, h, v); }
    if ui.media_ready && pede_video(ui) {
        let v = if m.reduced { 1.0 } else { video_aparece(ui.ps5_video, ui.xbox.video_t) };
        if v > 0.001 { t.list.media(0.0, 0.0, w, h, v, 0.5, 0.0); }
    }
}

/* ------------------------------------------------------------------ */
/* O Início                                                            */
/* ------------------------------------------------------------------ */

const LADO: f32 = 170.0;
const CRESCE: f32 = 103.0;
const PASSO: f32 = 204.0;
const CHAO: f32 = 806.0;
const PASSO_GRUPO: f32 = 430.0;

/// O bloco `k` da fileira com o foco em `pos`: (x, lado). O em foco cresce 103 e empurra os
/// da direita; todos ficam no mesmo chão.
fn bloco(k: usize, pos: f32) -> (f32, f32) {
    let d = k as f32 - pos;
    (105.0 + PASSO * k as f32 + CRESCE * d.clamp(0.0, 1.0), LADO + CRESCE * (1.0 - d.abs()).max(0.0))
}

#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        arte(t, w, h);
        let entra = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.25) };
        let at = t.list.mark();
        corpo_do_inicio(t, lib, w, h, true);
        if entra < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - entra) * 18.0 * t.r.s, entra); }
    });
}

/// Tudo por cima da arte. `vivo`: o Início é a tela da frente (no guia, ele fica por baixo).
fn corpo_do_inicio(t: &mut Tela, lib: &Library, w: f32, h: f32, vivo: bool) {
    let ui = t.ui;
    let (s, rw, n) = (t.r.s, t.r.w, ui.home_count);
    let (linha, sel) = if vivo { (ui.console.row, ui.console.selected) } else { (usize::MAX, 0) };
    let rola = if vivo { ui.xbox.rolagem.agora(ROLAR) } else { 0.0 };
    let ox = ((rw - 1920.0) * 0.5).max(0.0);
    // O pé escurece para os blocos se lerem; rolando, a tela inteira.
    t.list.shade(0.0, h * 0.42, w, h * 0.58, alpha(PRETO, 0.72), 0.0);
    if rola > 0.0 { t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.5 * (rola / 1080.0).min(1.0)), 0.0); }

    if rola < 1060.0 {
        /* ---------------- o alto (no guia, a hora é a dele) ---------------- */
        let cy = if vivo { 114.0 - rola } else { -300.0 };
        let ao_alto: fn(&mut UiState, usize) = |ui, i| (ui.console.row, ui.console.selected) = (TOPO, i);
        let nome = ui.gamertag.as_deref().unwrap_or("Entrar no Xbox");
        let nw = t.mede(R26, nome).min(420.0);
        let foco = linha == TOPO && sel == 0;
        if foco {
            t.ret(93.0, cy - 38.0, nw + 100.0, 76.0, 38.0, alpha(BRANCO, 0.16));
            t.borda(93.0, cy - 38.0, nw + 100.0, 76.0, 2.0, 38.0);
        }
        t.avatar(105.0, cy - 28.0, 56.0);
        t.diz_ate(R26, 177.0, cy, nome, 420.0, BRANCO);
        t.list.alvo_foco(93.0 * s, (cy - 38.0) * s, (nw + 100.0) * s, 76.0 * s, foco, ao_alto, 0);
        for (k, (nome, g)) in ATALHOS.into_iter().enumerate() {
            let cx = rw * 0.5 + (k as f32 - 1.5) * 84.0;
            let foco = linha == TOPO && sel == k + 1;
            if foco {
                t.ret(cx - 32.0, cy - 32.0, 64.0, 64.0, 8.0, alpha(BRANCO, 0.18));
                t.borda(cx - 32.0, cy - 32.0, 64.0, 64.0, 2.0, 8.0);
                let tw = t.mede(R20, nome);
                t.ret(cx - tw * 0.5 - 14.0, cy + 46.0, tw + 28.0, 36.0, 5.0, argb(0xd9000000));
                t.diz(R20, cx - tw * 0.5, cy + 63.0, nome, BRANCO);
            }
            t.simbolo(g, cx, cy, 32.0, BRANCO);
            t.list.alvo_foco((cx - 40.0) * s, (cy - 40.0) * s, 80.0 * s, 80.0 * s, foco, ao_alto, k + 1);
        }
        t.relogio(rw - 105.0, cy);

        /* ---------------- a fileira ---------------- */
        let pos = ui.xbox.pos.agora(ANDAR).clamp(0.0, n as f32);
        let na_fileira = matches!(linha, FILEIRA | MAIS);
        for k in 0..=n {
            let (x, d) = bloco(k, pos);
            let (x, y) = (x + ox, CHAO - d - rola);
            let perto = (1.0 - (k as f32 - pos).abs()).max(0.0);
            let foco = na_fileira && k == ui.console.pick.min(n);
            let nome = if k == n {
                t.ret(x, y, d, d, 4.0, argb(0xf01a1a1a));
                let m = (d - 24.0) * 0.5;
                for (q, &g) in ui.home_games[..n].iter().take(4).enumerate() {
                    if (g as usize) < lib.len() { t.quadrada(lib, g as usize, x + 8.0 + (q % 2) as f32 * (m + 8.0), y + 8.0 + (q / 2) as f32 * (m + 8.0), m); }
                }
                if n == 0 { t.simbolo(icon::LIBRARY, x + d * 0.5, y + d * 0.5, d * 0.35, BRANCO); }
                "Meus jogos e apps"
            } else {
                let i = ui.home_games[k] as usize;
                if i >= lib.len() { continue; }
                t.quadrada(lib, i, x, y, d);
                if perto < 0.5 { t.andamento(lib, i, x, y, d); }
                lib.title(i)
            };
            if perto > 0.05 && (na_fileira || !vivo || k == n) { t.tarja(x, y, d, d, nome, perto); }
            if foco { t.borda(x, y, d, d, 8.0, 4.0); }
            t.list.alvo_foco(x * s, y * s, d * s, d * s, foco, na_vaga, k);
        }

        /* ---------------- os cartões ---------------- */
        let baixando = match ui.downloads_ativos { 0 => "Nada na fila".to_string(), 1 => "1 baixando".to_string(), n => format!("{n} baixando") };
        let cartoes = [
            ("Amigos e chat", "Xbox, Discord e WhatsApp", icon::PEOPLE, 0xff7884f4, 0xff4650c0),
            ("Configurações", "", icon::SETTINGS, 0xff5f6976, 0xff2c303b),
            ("Conquistas", "Seu perfil e progresso", icon::STAR, 0xff3d9f4b, 0xff0d5a1b),
            ("Downloads", baixando.as_str(), icon::DOWNLOAD, 0xff3a8ce4, 0xff1b4c93),
        ];
        for (k, (nome, sub, g, a, b)) in cartoes.into_iter().enumerate() {
            let (x, y) = (105.0 + ox + 433.3 * k as f32, 833.0 - rola);
            let foco = linha == CARTOES && sel == k;
            t.list.ramp(x * s, y * s, 400.0 * s, 211.0 * s, argb(a), argb(b), 4.0 * s);
            t.simbolo(g, x + 200.0, y + if sub.is_empty() { 92.0 } else { 74.0 }, 54.0, BRANCO);
            t.diz_ate(S26, x + 20.0, y + if sub.is_empty() { 179.0 } else { 146.0 }, nome, 360.0, BRANCO);
            if !sub.is_empty() { t.diz_ate(R20, x + 20.0, y + 180.0, sub, 360.0, alpha(BRANCO, 0.75)); }
            if foco { t.borda(x, y, 400.0, 211.0, 8.0, 4.0); }
            t.list.alvo_foco(x * s, y * s, 400.0 * s, 211.0 * s, foco, |ui, i| (ui.console.row, ui.console.selected) = (CARTOES, i), k);
        }
    }

    /* ---------------- os grupos, rolando ---------------- */
    if rola > 0.0 {
        for (g, (qual, jogos)) in ui.xbox_grupos.iter().enumerate() {
            let y = 1080.0 + g as f32 * PASSO_GRUPO - rola;
            if y > t.r.h || y < -PASSO_GRUPO { continue; }
            t.diz(L40, 105.0 + ox, y + 78.0, qual.nome(), BRANCO);
            for (k, &i) in jogos.iter().enumerate() {
                let i = i as usize;
                if i >= lib.len() { continue; }
                let (x, y) = (105.0 + ox + 247.4 * k as f32, y + 120.0);
                let foco = linha == GRUPO + g && sel == k;
                t.retrato(lib, i, x, y, 216.0, 324.0);
                if foco { t.tarja(x, y, 216.0, 324.0, lib.title(i), 1.0); t.borda(x, y, 216.0, 324.0, 8.0, 4.0); }
                t.list.alvo_foco(x * s, y * s, 216.0 * s, 324.0 * s, foco, |ui, v| (ui.console.row, ui.console.selected) = (GRUPO + v / 100, v % 100), g * 100 + k);
            }
        }
        if linha != usize::MAX && linha >= GRUPO { t.dicas("[A] Abrir   [X] Jogar   [B] Início"); }
    }
}

/* ------------------------------------------------------------------ */
/* O guia                                                              */
/* ------------------------------------------------------------------ */

fn jogando(ui: &UiState) -> bool { !ui.running_name.is_empty() }

fn abas(ui: &UiState) -> Vec<Aba> {
    let mut v = vec![Aba::Guia, Aba::Jogo, Aba::Som, Aba::Pessoas, Aba::Perfil];
    if !jogando(ui) { v.retain(|a| *a != Aba::Jogo); }
    v
}

/// Os itens da aba, e quantos deles (no fim) são os botões do rodapé.
fn itens(ui: &UiState, aba: Aba) -> (Vec<Item>, usize) {
    use Item::*;
    let aberto = jogando(ui);
    match aba {
        Aba::Guia => {
            let mut v = if aberto { vec![Retomar, Inicio, Jogos] } else { vec![Inicio, Jogos] };
            let cabem = 6 - v.len();
            v.extend((0..ui.home_count).filter(|&k| !aberto || ui.home_games[k] != ui.home_running).take(cabem).map(Recente));
            v.extend([Social, Downloads, Mudo, Ajustes, Energia]);
            (v, 5)
        }
        Aba::Jogo => {
            let mut v = vec![Retomar, Conquistas];
            if ui.overlay_jogo { v.push(Overlay); }
            v.extend([Capturar, Gravar, EasyFps, Ventoinhas, Fechar]);
            (v, 0)
        }
        Aba::Som => (vec![Volume, Mudo], 0),
        Aba::Pessoas => (vec![Social], 0),
        Aba::Perfil => {
            let mut v = vec![Perfil, Downloads, Catalogo, Ajustes];
            // Com um jogo aberto, estes dois moram na aba dele.
            if !aberto { v.extend([EasyFps, Ventoinhas]); }
            v.push(Energia);
            (v, 0)
        }
    }
}

/// O item responde agora? (O mesmo critério do menu rápido.)
fn pode(ui: &UiState, item: Item) -> bool {
    match item {
        Item::Retomar | Item::Fechar => jogando(ui),
        Item::Capturar | Item::Gravar => jogando(ui) && !ui.capture.busy,
        Item::Volume | Item::Mudo => ui.audio.available,
        Item::Overlay => jogando(ui) && ui.overlay_jogo,
        Item::Conquistas => jogando(ui) && matches!(ui.conquistas_estado, Some(Ok(()))),
        _ => true,
    }
}

/// Um passo do controle no guia.
pub fn passo_do_guia(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    if i.back { return if aberto { Action::Resume } else { Action::Previous }; }
    let todas = abas(ui);
    let aqui = todas.iter().position(|a| *a == ui.xbox.aba).unwrap_or(0);
    ui.xbox.aba = todas[aqui];
    let (lista, rodape) = itens(ui, ui.xbox.aba);
    let corpo = lista.len() - rodape;
    let mut sel = ui.xbox.sel.min(lista.len() - 1);
    let no_volume = lista[sel] == Item::Volume;
    let no_rodape = sel >= corpo;
    let livre = !no_volume && !no_rodape;
    let troca = (i.tab_next || i.filter_next || (livre && i.right > 0)) as i32 - (i.tab_prev || i.filter_prev || (livre && i.left > 0)) as i32;
    if troca != 0 {
        ui.xbox.aba = todas[(aqui as i32 + troca).rem_euclid(todas.len() as i32) as usize];
        (ui.xbox.sel, ui.xbox.aba_t) = (0, 0.0);
        return Action::None;
    }
    if no_rodape {
        if i.up > 0 { sel = corpo - 1; } else { sel = (sel + i.right as usize).min(lista.len() - 1).saturating_sub(i.left as usize).max(corpo); }
    } else {
        sel = (sel + i.down as usize).min(if rodape > 0 { corpo } else { corpo - 1 }).saturating_sub(i.up as usize);
    }
    ui.xbox.sel = sel;
    let item = lista[sel];
    if item == Item::Volume {
        let delta = (i.right.min(20) as i32 - i.left.min(20) as i32) * 5;
        if delta != 0 { return Action::Volume(delta.clamp(-100, 100) as i8); }
    }
    if !i.accept || !pode(ui, item) { return Action::None; }
    let c = &mut ui.console;
    match item {
        Item::Retomar => return Action::Resume,
        Item::Inicio => { ui.xbox.volta = (FILEIRA, 0, 0); c.open(Page::Home); }
        Item::Jogos => return Action::Library,
        Item::Catalogo => return Action::Catalogue,
        Item::Recente(k) => return Action::Game(k),
        Item::Conquistas => { c.open(Page::Achievements); return Action::Achievements; }
        Item::Overlay => return Action::Overlay,
        Item::Capturar => return Action::Screenshot,
        Item::Gravar => return Action::Record,
        Item::EasyFps => c.open(Page::Performance),
        Item::Ventoinhas => c.open(Page::Fans),
        Item::Fechar => c.open(Page::Confirm(PowerAction::CloseGame)),
        Item::Volume | Item::Mudo => return Action::Mute,
        Item::Social => return Action::Friends,
        Item::Perfil => return Action::Profile,
        Item::Downloads => return Action::Downloads,
        Item::Ajustes => return Action::Settings,
        Item::Energia => { c.open(Page::Power); c.energia_do_inicio = false; }
    }
    Action::None
}

fn rotulo(ui: &UiState, item: Item) -> (char, String, String) {
    let (g, nome, sub): (char, &str, String) = match item {
        Item::Retomar => (icon::PLAY, ui.running_name.as_str(), "Aberto agora".into()),
        Item::Inicio => (icon::HOME, "Início", String::new()),
        Item::Jogos => (icon::LIBRARY, "Meus jogos e apps", String::new()),
        Item::Catalogo => (icon::SHOP, "Catálogo", String::new()),
        Item::Recente(_) => (icon::GAME, "", String::new()),
        Item::Conquistas => (icon::STAR, "Conquistas", match &ui.conquistas_estado {
            Some(Ok(())) => String::new(),
            Some(Err(motivo)) => motivo.to_string(),
            None => "Verificando…".into(),
        }),
        Item::Overlay => (icon::MONITOR, "Overlay do jogo", "RenoDX e DLSS".into()),
        Item::Capturar => (icon::CAMERA, "Capturar imagem", String::new()),
        Item::Gravar => if ui.capture.recording { (icon::STOP, "Parar gravação", String::new()) } else { (icon::VIDEO, "Gravar vídeo", String::new()) },
        Item::EasyFps => (icon::SPEED, "EasyFPS", if ui.easyfps_on { "Ligado".into() } else { "FPS e temperaturas".into() }),
        Item::Ventoinhas => (icon::COOL, "Ventoinhas", "Bomba e fans".into()),
        Item::Fechar => (icon::CLOSE, "Fechar jogo", String::new()),
        Item::Volume => (icon::VOLUME, "Volume", String::new()),
        Item::Mudo => if ui.audio.muted { (icon::MUTE, "Reativar o som", String::new()) } else { (icon::VOLUME, "Silenciar", String::new()) },
        Item::Social => (icon::PEOPLE, "Amigos e chat", "Xbox, Discord e WhatsApp".into()),
        Item::Perfil => (icon::ACCOUNT, "Meu perfil", "Jogos e conquistas".into()),
        Item::Downloads => (icon::DOWNLOAD, "Downloads", match ui.downloads_ativos { 0 => String::new(), n => format!("{n} em andamento") }),
        Item::Ajustes => (icon::SETTINGS, "Configurações", String::new()),
        Item::Energia => (icon::POWER, "Energia", String::new()),
    };
    (g, nome.to_string(), sub)
}

const GX: f32 = 78.0;
const GL: f32 = 536.0;

/// Só nas capturas (`--xbox-foco linha,posição,aba[,jogo]`): põe o foco num lugar do Início ou
/// do guia, com um jogo aberto de mentira.
pub fn por_foco(ui: &mut UiState, lib: &Library, onde: &str) {
    let n: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let v = |k: usize| n.get(k).copied().unwrap_or(0);
    if v(3) > 0 && ui.home_count > 1 {
        ui.home_running = ui.home_games[1];
        ui.running_name = lib.title(ui.home_running as usize).to_string();
    }
    if no_guia(ui) {
        (ui.xbox.aba, ui.xbox.sel, ui.xbox.no_guia) = (abas(ui)[v(2).min(abas(ui).len() - 1)], v(1), true);
    } else {
        (ui.console.row, ui.console.selected) = (v(0), v(1));
        if v(0) == FILEIRA { na_vaga(ui, v(1)); }
        ui.xbox.entrou = true;
    }
}

/// O guia já na aba do som (as Configurações mandam para cá).
pub fn abrir_no_som(ui: &mut UiState) {
    (ui.xbox.aba, ui.xbox.sel, ui.xbox.no_guia) = (Aba::Som, 0, true);
}

/// O guia, por cima do Início escurecido.
#[allow(clippy::too_many_arguments)]
pub fn guia(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        arte(t, w, h);
        if !jogando(ui) { corpo_do_inicio(t, lib, w, h, false); }
        let p = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.18) };
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.32 + 0.28 * p), 0.0);
        t.list.shade(0.0, 0.0, w, h, alpha(PRETO, 0.01), 0.0);
        layout::alvos_cobrir();
        let s = t.r.s;

        /* ---------------- à direita: a hora e os recados ---------------- */
        let hora = ui.console_clock.clone();
        let hw = t.mede(L52, &hora);
        t.diz(L52, t.r.w - 152.0 - hw, 160.0, &hora, BRANCO);
        if !ui.controle_bateria_txt.is_empty() {
            let b = format!("Controle {}", ui.controle_bateria_txt);
            let bw = t.mede(R20, &b);
            t.diz(R20, t.r.w - 152.0 - bw, 206.0, &b, BRANCO);
        }
        t.diz(R26, 675.0, 192.0, "Segure o botão Xbox para trocar de aplicativo", BRANCO);
        let mut y = 240.0;
        for (linha, cor) in [(ui.audio.message.as_str(), argb(0xffffd34d)), (ui.console.message.as_str(), argb(0xffffd34d)), (ui.capture.message.as_str(), if ui.capture.recording { argb(0xffff6b5e) } else { APAGADO })] {
            if linha.is_empty() { continue; }
            t.diz_ate(R20, 675.0, y, linha, t.r.w - 675.0 - 160.0, cor);
            y += 36.0;
        }

        /* ---------------- o painel ---------------- */
        let at = t.list.mark();
        let ph = t.r.h - 68.0;
        t.ret(GX, 33.0, GL, ph, 10.0, argb(0xff1e1e1e));
        t.list.shade(GX * s, (33.0 + ph * 0.35) * s, GL * s, ph * 0.65 * s, argb(0xff15300f), 10.0 * s);
        t.ret(GX, 33.0, GL, 102.0, 10.0, argb(0xff232323));
        let todas = abas(ui);
        let aqui = todas.iter().position(|a| *a == ui.xbox.aba).unwrap_or(0);
        for (k, a) in todas.iter().enumerate() {
            let cx = 141.0 + 84.0 * k as f32;
            let cor = if k == aqui { BRANCO } else { APAGADO };
            match a {
                Aba::Guia => t.simbolo(icon::HOME, cx, 84.0, 40.0, cor),
                Aba::Jogo => t.simbolo(icon::GAME, cx, 84.0, 40.0, cor),
                Aba::Som => t.simbolo(icon::VOLUME, cx, 84.0, 38.0, cor),
                Aba::Pessoas => t.simbolo(icon::PEOPLE, cx, 84.0, 38.0, cor),
                Aba::Perfil => t.avatar(cx - 27.0, 57.0, 54.0),
            }
            if k == aqui { t.ret(cx - 42.0, 132.0, 84.0, 6.0, 2.0, FOCO); }
            t.list.alvo_agir((cx - 42.0) * s, 40.0 * s, 84.0 * s, 92.0 * s, |ui, i| {
                if let Some(&a) = abas(ui).get(i) { (ui.xbox.aba, ui.xbox.sel, ui.xbox.aba_t) = (a, 0, 0.0); }
            }, k);
        }
        let conteudo = t.list.mark();
        corpo_do_guia(t, lib, todas[aqui]);
        let a = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.aba_t, 0.0, 0.16) };
        if a < 1.0 { t.list.shift_fade(conteudo, 0.0, 0.0, a); }
        if p < 1.0 { t.list.shift_fade(at, (p - 1.0) * 90.0 * s, 0.0, p); }
        t.dicas(if jogando(ui) { "[LB] [RB] Abas   [A] Escolher   [B] Voltar ao jogo" } else { "[LB] [RB] Abas   [A] Escolher   [B] Fechar" });
    });
}

fn corpo_do_guia(t: &mut Tela, lib: &Library, aba: Aba) {
    let ui = t.ui;
    let s = t.r.s;
    let (lista, rodape) = itens(ui, aba);
    let corpo = lista.len() - rodape;
    let sel = ui.xbox.sel.min(lista.len() - 1);
    let ao_item: fn(&mut UiState, usize) = |ui, i| ui.xbox.sel = i;
    let passo = if aba == Aba::Guia { 108.0 } else { 92.0 };
    let mut y = 182.0;
    if matches!(aba, Aba::Perfil | Aba::Pessoas) {
        // O perfil como os amigos o veem (ver `presenca_xbox.rs`).
        t.avatar(GX + 30.0, 166.0, 76.0);
        t.diz_ate(S26, GX + 126.0, 188.0, ui.gamertag.as_deref().unwrap_or("Sem conta do Xbox"), GL - 150.0, BRANCO);
        if let Some((online, frase)) = ui.xbox_status.as_ref() {
            t.ret(GX + 126.0, 215.0, 12.0, 12.0, 6.0, if *online { argb(0xff6ccb5f) } else { APAGADO });
            t.diz_ate(R20, GX + 148.0, 220.0, frase, GL - 180.0, APAGADO);
        }
        y = 272.0;
    }
    for (k, &item) in lista[..corpo].iter().enumerate() {
        // Um fio separa os atalhos dos jogos recentes.
        if matches!(item, Item::Recente(_)) && k > 0 && !matches!(lista[k - 1], Item::Recente(_)) {
            t.ret(GX + 30.0, y + 14.0, GL - 60.0, 1.5, 0.0, argb(0xff5a5a5a));
            y += 30.0;
        }
        let alto = passo - 4.0;
        let foco = sel == k;
        let liga = pode(ui, item);
        let cor = if liga { BRANCO } else { argb(0xff7c7c7c) };
        if foco {
            t.ret(GX + 9.0, y, GL - 18.0, alto, 5.0, argb(0xff424242));
            t.borda(GX + 9.0, y, GL - 18.0, alto, 4.0, 5.0);
        }
        let (g, mut nome, mut sub) = rotulo(ui, item);
        let jogo = match item {
            Item::Recente(n) => ui.home_games.get(n).copied(),
            Item::Retomar => Some(ui.home_running),
            _ => None,
        }.map(|i| i as usize).filter(|&i| i < lib.len());
        let cy = y + alto * 0.5;
        match jogo {
            Some(i) => {
                t.quadrada(lib, i, GX + 18.0, cy - 42.0, 84.0);
                if item != Item::Retomar { nome = lib.title(i).to_string(); }
            }
            None => t.simbolo(g, GX + 60.0, cy, 34.0, cor),
        }
        if item == Item::Volume {
            let p = ui.audio.percent.min(100);
            t.diz(R26, GX + 121.0, cy - 16.0, &nome, cor);
            let v = format!("{p}%");
            let vw = t.mede(R26, &v);
            t.diz(R26, GX + GL - 40.0 - vw, cy - 16.0, &v, cor);
            t.ret(GX + 121.0, cy + 16.0, 375.0, 8.0, 4.0, argb(0xff6a6a6a));
            if p > 0 { t.ret(GX + 121.0, cy + 16.0, (375.0 * p as f32 / 100.0).max(8.0), 8.0, 4.0, if ui.audio.muted { APAGADO } else { FOCO }); }
            sub.clear();
        } else {
            t.diz_ate(R26, GX + 121.0, if sub.is_empty() { cy } else { cy - 15.0 }, &nome, GL - 150.0, cor);
            if !sub.is_empty() { t.diz_ate(R20, GX + 121.0, cy + 18.0, &sub, GL - 150.0, APAGADO); }
        }
        t.list.alvo_foco((GX + 9.0) * s, y * s, (GL - 18.0) * s, alto * s, foco, ao_item, k);
        y += passo;
    }
    if aba == Aba::Som && !ui.audio.device.is_empty() {
        t.diz_ate(R20, GX + 30.0, y + 24.0, &ui.audio.device, GL - 60.0, APAGADO);
    }
    let by = t.r.h - 138.0;
    for (n, &item) in lista[corpo..].iter().enumerate() {
        let (k, x) = (corpo + n, GX + 15.0 + 104.6 * n as f32);
        let foco = sel == k;
        t.ret(x, by, 87.0, 87.0, 4.0, if foco { argb(0xff424242) } else { argb(0xb00a0a0a) });
        let (g, nome, _) = rotulo(ui, item);
        t.simbolo(g, x + 43.5, by + 43.5, 34.0, BRANCO);
        if item == Item::Downloads && ui.downloads_ativos > 0 {
            t.ret(x + 60.0, by + 4.0, 24.0, 24.0, 12.0, FOCO);
            let c = ui.downloads_ativos.to_string();
            let cw = t.mede(R20, &c);
            t.diz(R20, x + 72.0 - cw * 0.5, by + 15.0, &c, BRANCO);
        }
        if foco {
            t.borda(x, by, 87.0, 87.0, 4.0, 4.0);
            let tw = t.mede(R20, &nome);
            let tx = (x + 43.5 - tw * 0.5).clamp(GX + 15.0, GX + GL - 15.0 - tw);
            t.diz(R20, tx, by - 24.0, &nome, BRANCO);
        }
        t.list.alvo_foco(x * s, by * s, 87.0 * s, 87.0 * s, foco, ao_item, k);
    }
}

/* ------------------------------------------------------------------ */
/* Meus jogos e apps                                                   */
/* ------------------------------------------------------------------ */

const GRADE_X: f32 = 526.0;
const GRADE_Y: f32 = 195.0;
const CELULA: f32 = 246.6;
const VAO: f32 = 14.6;
/// Onde a lista some ao rolar, debaixo do título.
const GRADE_TOPO: f32 = 168.0;
/// A lista da esquerda: as abas, e depois dela estes.
const DA_LISTA: [(usize, &str, char); 3] = [(layout::H_BUSCA, "Buscar", icon::SEARCH), (layout::H_DOWNLOADS, "Downloads", icon::DOWNLOAD), (layout::H_SETTINGS, "Configurações", icon::SETTINGS)];

/// A geometria da grade, para a rolagem e a navegação do laço.
pub fn grade(width: f32, height: f32, count: usize) -> Grid {
    let r = regua(width, height);
    let colunas = (((r.w - GRADE_X - 160.0) / CELULA + 0.01).floor() as u32).max(4);
    Grid {
        x: GRADE_X * r.s,
        y: GRADE_Y * r.s,
        width: CELULA * colunas as f32 * r.s,
        height: (r.h - GRADE_Y - 130.0).max(CELULA) * r.s,
        columns: colunas,
        cell_w: CELULA * r.s,
        cell_h: CELULA * r.s,
        rows: (count as u32).div_ceil(colunas),
    }
}

/// Em que linha da lista da esquerda o foco está.
fn na_lista(ui: &UiState) -> Option<usize> {
    match ui.focus {
        Focus::Sources(i) => Some(i.min(SOURCES.len() - 1)),
        Focus::Header(h) => Some(SOURCES.len() + DA_LISTA.iter().position(|d| d.0 == h).unwrap_or(1)),
        _ => None,
    }
}

/// Os direcionais em "Meus jogos e apps". `true`: o gesto foi daqui.
pub fn passo_da_biblioteca(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceitar: bool, colunas: usize, total: usize) -> bool {
    if let Some(at) = na_lista(ui) {
        if direita > 0 || (aceitar && at < SOURCES.len()) {
            if at < SOURCES.len() && at != ui.source_filter { (ui.source_filter, ui.selected, ui.scroll) = (at, 0, 0.0); }
            ui.focus = Focus::Grid;
            return true;
        }
        // O A num atalho segue o caminho de sempre do cabeçalho.
        if aceitar { return false; }
        // O Recomp tem a busca dele.
        let pula = |n: usize| ui.source_filter == recomp_screen::ABA && n == SOURCES.len();
        let mut n = (at + baixo as usize).min(SOURCES.len() + DA_LISTA.len() - 1).saturating_sub(cima as usize);
        if pula(n) { n = if cima > 0 { n - 1 } else { n + 1 }; }
        ui.focus = if n < SOURCES.len() { Focus::Sources(n) } else { Focus::Header(DA_LISTA[n - SOURCES.len()].0) };
        return true;
    }
    if ui.focus != Focus::Grid { return false; }
    if esquerda > 0 && (total == 0 || ui.selected % colunas.max(1) == 0) {
        ui.focus = Focus::Sources(ui.source_filter);
        return true;
    }
    // Na primeira fileira, para cima não leva a lugar nenhum: a lista fica à esquerda.
    cima > 0 && (total == 0 || ui.selected < colunas)
}

#[allow(clippy::too_many_arguments)]
pub fn biblioteca(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, visiveis: &[u32], ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    let recomp = ui.source_filter == recomp_screen::ABA;
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO, 0.0);
        let at = t.list.mark();
        if !recomp { blocos(t, theme, lib, visiveis); titulo(t, visiveis.len()); }
        let p = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.22) };
        if p < 1.0 { t.list.shift_fade(at, (1.0 - p) * 40.0 * r.s, 0.0, p); }
        lateral(t, visiveis.len());
    });
    if recomp {
        let f = crate::library_screen::Frame { s: r.s, x: GRADE_X * r.s, w: (r.w - GRADE_X - 100.0) * r.s };
        list.cores_exatas(|list| { Tela { list, atlas, fonts, ui, r }.diz(L40, 521.0, 99.0, "Recomp", BRANCO); });
        recomp_screen::draw(list, atlas, fonts, ui, f, h, glass::BRASA);
        let legendas = recomp_screen::legendas(ui);
        crate::library_screen::footer(list, atlas, fonts, ui, f, h, glass::BRASA, &legendas);
        return;
    }
    if visiveis.is_empty() {
        crate::library_screen::empty_state(list, atlas, fonts, ui, &grade(w, h, 0), r.s);
    }
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.dicas(if na_lista(ui).is_some() { "[A] Abrir   [B] Voltar" }
            else if ui.source_filter == layout::ABA_CATALOGO { "[A] Abrir   [X] Ordenar   [Y] Buscar" }
            else if ui.source_filter == layout::ABA_CLASSICOS { "[A] Abrir   [X] Console   [Y] Buscar   [LT] [RT] Página" }
            else { "[A] Abrir   [X] Favoritar   [Y] Buscar" });
    });
    if ui.seletor_console && layout::seletor_e_da_aba(ui) {
        crate::library_screen::seletor_de_console(list, atlas, fonts, ui, w, h, glass::BRASA, r.s);
    }
}

fn titulo(t: &mut Tela, quantos: usize) {
    let ui = t.ui;
    let fim = t.r.w - 170.0;
    let conta = format!("{quantos} {}", if quantos == 1 { "jogo" } else { "jogos" });
    let cw = t.mede(R26, &conta);
    t.diz(R26, fim - cw, 100.0, &conta, APAGADO);
    let nome = if ui.query.is_empty() { if ui.source_filter == 0 { "Meus jogos" } else { SOURCES[ui.source_filter].0 }.to_string() } else { format!("Busca: {}", ui.query) };
    t.diz_ate(L40, 521.0, 99.0, &nome, fim - cw - 560.0, BRANCO);
    let ordem = if ui.source_filter == layout::ABA_CATALOGO { format!("Ordenado por {}", ui.ordem_catalogo.nome().to_lowercase()) }
        else if ui.source_filter == layout::ABA_CLASSICOS { format!("Console: {}", ui.console_classicos.unwrap_or("todos")) }
        else { String::new() };
    let ow = t.mede(R20, &ordem);
    t.diz(R20, fim - ow, 136.0, &ordem, APAGADO);
    let recado = if ui.running_name.is_empty() { ui.status.clone() } else { format!("Aberto agora: {}", ui.running_name) };
    t.diz_ate(R20, 522.0, 142.0, &recado, fim - ow - 580.0, APAGADO);
}

fn lateral(t: &mut Tela, quantos: usize) {
    let ui = t.ui;
    let (s, rh) = (t.r.s, t.r.h);
    t.ret(0.0, 0.0, 441.0, rh, 0.0, FUNDO);
    t.ret(441.0, 0.0, 2.0, rh, 0.0, argb(0xff3a3a3a));
    t.avatar(75.0, 78.0, 54.0);
    t.diz_ate(R26, 143.0, 106.0, ui.gamertag.as_deref().unwrap_or("Meus jogos e apps"), 280.0, APAGADO);
    const GLIFOS: [char; SOURCES.len()] = [icon::LIBRARY, icon::GAME, icon::GAME, icon::SHOP, icon::RESTORE, icon::REFRESH];
    let em_foco = na_lista(ui);
    let linha = |t: &mut Tela, n: usize, y: f32, g: char, nome: &str, conta: String| {
        let aberta = n == ui.source_filter;
        let foco = em_foco == Some(n);
        if aberta || foco { t.ret(0.0, y, 441.0, 58.0, 0.0, if foco { argb(0xff3c3c3c) } else { CHAPA }); }
        if aberta { t.ret(435.0, y, 6.0, 58.0, 0.0, VERDE); }
        t.simbolo(g, 105.0, y + 29.0, 26.0, BRANCO);
        t.diz(R26, 137.0, y + 29.0, nome, BRANCO);
        let cw = t.mede(R26, &conta);
        t.diz(R26, 398.0 - cw, y + 29.0, &conta, BRANCO);
        if foco { t.borda(10.0, y, 421.0, 58.0, 2.0, 5.0); }
        t.list.alvo_foco(0.0, y * s, 441.0 * s, 58.0 * s, foco, |ui, n| {
            ui.focus = if n < SOURCES.len() { Focus::Sources(n) } else { Focus::Header(DA_LISTA[n - SOURCES.len()].0) };
        }, n);
    };
    for (n, g) in GLIFOS.into_iter().enumerate() {
        let conta = if n == ui.source_filter && n != recomp_screen::ABA { quantos.to_string() } else { String::new() };
        linha(t, n, 190.0 + 72.0 * n as f32, g, SOURCES[n].0, conta);
    }
    let y = 190.0 + 72.0 * SOURCES.len() as f32;
    t.ret(36.0, y + 3.0, 347.0, 2.0, 0.0, argb(0xff3a3a3a));
    for (k, (_, nome, g)) in DA_LISTA.into_iter().enumerate() {
        let conta = if nome == "Downloads" && ui.downloads_ativos > 0 { ui.downloads_ativos.to_string() } else { String::new() };
        linha(t, SOURCES.len() + k, y + 22.0 + 72.0 * k as f32, g, nome, conta);
    }
    let hora = ui.console_clock.clone();
    t.diz(R26, 75.0, rh - 84.0, &hora, APAGADO);
}

fn blocos(t: &mut Tela, theme: &Theme, lib: &Library, visiveis: &[u32]) {
    let ui = t.ui;
    let m = &ui.motion;
    let (s, rh, total) = (t.r.s, t.r.h, visiveis.len());
    if total == 0 { return; }
    let g = grade(t.r.w * s, rh * s, total);
    let col = g.columns as usize;
    let lado = CELULA - VAO;
    let vista = m.scroll.get(ui.scroll) / s;
    t.list.set_clip_band(GRADE_TOPO * s, (rh + 10.0) * s);
    t.list.set_clip_feather(mix(1.0, 24.0, (vista / 60.0).clamp(0.0, 1.0)) * s, 1.0);
    let primeira = (((vista - (GRADE_Y - GRADE_TOPO)) / CELULA).floor() as i32).max(0) as usize;
    let ultima = (((vista + rh - GRADE_Y) / CELULA).ceil().max(0.0) as usize + 1).min(total.div_ceil(col));
    let entra = m.grid_in.ease(0.0, crate::motion::SECTION_IN);
    let at = t.list.mark();
    let mut focado = None;
    t.list.recorte(true);
    for k in primeira * col..(ultima * col).min(total) {
        let i = visiveis[k] as usize;
        let (x, y) = (GRADE_X + (k % col) as f32 * CELULA, GRADE_Y + (k / col) as f32 * CELULA - vista);
        let foco = ui.focus == Focus::Grid && k == ui.selected;
        t.quadrada(lib, i, x, y, lado);
        if foco && ui.grid_preview == Some(k) && ui.media_ready {
            t.list.media(x * s, y * s, lado * s, lado * s, m.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 4.0 * s);
        }
        selos(t, theme, lib, i, x, y, lado, foco);
        t.list.alvo_foco(x * s, y * s, lado * s, lado * s, foco, |ui, i| { ui.focus = Focus::Grid; ui.selected = i; ui.foco_do_mouse = true; }, k);
        if foco { focado = Some((i, x, y)); }
    }
    if let Some((i, x, y)) = focado {
        let preco = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| lib.source[i] == Source::Catalogue && !p.agora.is_empty());
        t.list.shade(x * s, (y + lado * 0.45) * s, lado * s, lado * 0.55 * s, argb(0xf2000000), 4.0 * s);
        let linhas = t.quebra(R26, lib.title(i), lado - 24.0, 2);
        let alto = t.alto(R26);
        for (n, l) in linhas.iter().enumerate() { t.diz_ate(R26, x + 12.0, y + lado - 24.0 - (linhas.len() - 1 - n) as f32 * alto, l, lado - 24.0, BRANCO); }
        if let Some(p) = preco { t.diz(S22, x + 12.0, y + lado - 28.0 - linhas.len() as f32 * alto, &p.agora, BRANCO); }
        t.borda(x, y, lado, lado, 4.0, 4.0);
    }
    if entra < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - entra) * 24.0 * s, entra); }
    t.list.recorte(false);
}

/* ------------------------------------------------------------------ */
/* A página do jogo                                                    */
/* ------------------------------------------------------------------ */

/// Os direcionais na página do jogo: os botões embaixo, a mídia em cima.
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceitar: bool) -> bool {
    let tem_midia = ui.media_count > 0;
    let e = &mut ui.ps5;
    if cima > 0 && tem_midia { e.secao = 1; }
    if baixo > 0 || !tem_midia { e.secao = 0; }
    if e.secao == 0 { e.zoom = false; return cima > 0 || baixo > 0; }
    let n = ui.media_count.max(1);
    ui.media_index = (ui.media_index + direita as usize + n - (esquerda as usize % n)) % n;
    if aceitar { e.zoom = !e.zoom; }
    true
}

#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    let pagina = list.mark();
    let r = regua(w, h);
    let aba = ui.motion.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        arte(t, w, h);
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.30), 0.0);
        t.ret(0.0, 88.0, r.w, r.h - 176.0, 0.0, argb(0xc2050505));
        let at = t.list.mark();
        pagina_do_jogo(t, lib, jogo, w, h);
        let p = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.22) };
        if p < 1.0 || aba > 0.0 { t.list.shift_fade(at, 0.0, (1.0 - p) * 36.0 * r.s, p * (1.0 - aba)); }
    });
    if aba > 0.0 {
        let at = list.mark();
        list.cores_exatas(|list| {
            let t = &mut Tela { list, atlas, fonts, ui, r };
            t.diz_ate(L52, 80.0, 158.0, lib.title(jogo), r.w - 200.0, BRANCO);
            t.diz(R26, 80.0, 214.0, "Conquistas", APAGADO);
        });
        let le = lib.source[jogo] != Source::Catalogue || ui.retro == crate::conquistas_retro::Estado::Pronto;
        layout::detail_achievements(list, theme, atlas, fonts, ui, le, 80.0 * r.s, 262.0 * r.s, (r.w - 160.0) * r.s, (r.h - 262.0 - 150.0) * r.s, glass::BRASA, w / 1600.0);
        list.cores_exatas(|list| Tela { list, atlas, fonts, ui, r }.dicas("[LT] Voltar ao jogo   [DPAD] Rolar"));
        list.shift_fade(at, (1.0 - aba) * 60.0 * r.s, 0.0, aba);
    }
    layout::folhas_da_ficha(list, atlas, fonts, lib, jogo, ui, w, h, pagina);
}

fn pagina_do_jogo(t: &mut Tela, lib: &Library, jogo: usize, w: f32, h: f32) {
    let ui = t.ui;
    let (rw, s) = (t.r.w, t.r.s);
    let info = ui.detail_info.as_ref();
    let instalado = lib.source[jogo] != Source::Catalogue;

    /* ---------------- o nome e a linha dele ---------------- */
    t.diz_ate(L52, 80.0, 158.0, lib.title(jogo), rw - 200.0, BRANCO);
    let mut partes: Vec<&str> = Vec::new();
    if let Some(i) = info { partes.extend([i.publishers.as_str(), i.year.as_str()]); }
    if instalado { partes.extend([ui.detail_tamanho.as_str(), ui.detail_api.as_str()]); }
    partes.push(lib.source[jogo].label());
    let linha = partes.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
    t.diz_ate(R20, 81.0, 214.0, &linha, rw - 200.0, argb(0xffc4c4c4));

    /* ---------------- a capa e os cartões ---------------- */
    let (y, alto) = (270.0, 500.0);
    t.retrato(lib, jogo, 80.0, y, 375.0, alto);
    let cartao = |t: &mut Tela, x: f32, larg: f32, nome: &str| {
        t.ret(x, y, larg, alto, 4.0, argb(0xb3202327));
        t.diz(S22, x + 26.0, y + 36.0, nome, BRANCO);
    };
    let par = |t: &mut Tela, x: f32, cy: f32, larg: f32, rotulo: &str, valor: &str| {
        t.diz(R20, x + 26.0, cy, rotulo, APAGADO);
        t.diz_ate(R26, x + 26.0, cy + 32.0, valor, larg - 52.0, BRANCO);
    };
    cartao(t, 471.0, 416.0, "Suas estatísticas");
    let minutos = lib.minutes[jogo];
    let tempo = if minutos >= 60 { format!("{} h {} min", minutos / 60, minutos % 60) } else { format!("{minutos} min") };
    let vez = ui.play_history.get(lib.target(jogo)).map(|p| p.label.clone()).unwrap_or_else(|| "Nunca".into());
    let lido = (instalado || ui.retro == crate::conquistas_retro::Estado::Pronto) && !ui.achievements.is_empty();
    let da_loja = info.map_or(0, |i| i.achievements_total as usize);
    let (obtidas, total) = if lido { (ui.achievements.iter().filter(|a| a.unlocked).count(), ui.achievements.len()) }
        else if instalado && lib.total[jogo] > 0 { (lib.unlocked[jogo] as usize, lib.total[jogo] as usize) }
        else { (0, da_loja) };
    par(t, 471.0, y + 84.0, 416.0, "Tempo jogado", &tempo);
    par(t, 471.0, y + 170.0, 416.0, "Última vez", &vez);
    if total > 0 {
        par(t, 471.0, y + 256.0, 416.0, "Conquistas", &format!("{obtidas} de {total}"));
        t.ret(497.0, y + 318.0, 364.0, 8.0, 4.0, argb(0xff4a4d52));
        if obtidas > 0 { t.ret(497.0, y + 318.0, (364.0 * obtidas as f32 / total as f32).max(8.0), 8.0, 4.0, FOCO); }
    }
    if instalado || total > 0 {
        let f = t.letra(R20);
        t.list.prompt(f, ui, 497.0 * s, (y + 440.0) * s, "[RT] Ver as conquistas", BRANCO);
        t.list.alvo_agir(471.0 * s, y * s, 416.0 * s, alto * s, |ui, _| { ui.detail_tab = 1; ui.achievement_row = 0; }, 0);
    }
    cartao(t, 903.0, 436.0, "Informações");
    let mut dados: Vec<(&str, String)> = Vec::new();
    if let Some(i) = info {
        dados.extend([("Estúdio", i.developers.clone()), ("Lançamento", if i.release.is_empty() { i.year.clone() } else { i.release.clone() }), ("Gênero", i.genres.clone())]);
        if i.metacritic > 0 { dados.push(("Metacritic", i.metacritic.to_string())); }
        if !i.reviews.is_empty() { dados.push((if i.fonte_avaliacoes.is_empty() { "Na Steam" } else { "No LaunchBox" }, format!("{}% positivas", i.reviews_pct))); }
        if !i.jogadores.is_empty() { dados.push(("Jogadores", i.jogadores.clone())); }
        if let Some((nome, horas)) = i.hltb.first() { dados.push(("Para zerar", format!("{nome}: {horas}"))); }
    }
    dados.retain(|d| !d.1.is_empty());
    for (n, (rotulo, valor)) in dados.iter().take(5).enumerate() { par(t, 903.0, y + 84.0 + 82.0 * n as f32, 436.0, rotulo, valor); }
    if dados.is_empty() { t.diz(R20, 929.0, y + 84.0, if ui.detail_appid > 0 { "Esperando a loja…" } else { "Sem informações da loja." }, APAGADO); }

    /* ---------------- a mídia e a descrição ---------------- */
    let (mx, ml) = (1355.0, rw - 80.0 - 1355.0);
    let ma = ml * 9.0 / 16.0;
    let foco = ui.ps5.secao == 1 && ui.detail_tab == 0;
    let zoom = ui.xbox.zoom_c.agora(0.2);
    let texto = info.map_or("", |i| i.description.as_str());
    if ui.media_count > 0 || !texto.is_empty() { t.ret(mx, y, ml, alto, 4.0, argb(0xb3202327)); }
    if ui.media_count > 0 {
        t.ret(mx, y, ml, ma, 4.0, PRETO);
        if ui.media_ready { t.list.media(mx * s, y * s, ml * s, ma * s, ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 4.0 * s); }
        let conta = format!("{} de {}", ui.media_index + 1, ui.media_count);
        let cw = t.mede(R20, &conta);
        t.ret(mx + ml - cw - 32.0, y + ma - 44.0, cw + 20.0, 32.0, 4.0, argb(0xc0000000));
        t.diz(R20, mx + ml - cw - 22.0, y + ma - 28.0, &conta, BRANCO);
        t.list.alvo_foco(mx * s, y * s, ml * s, ma * s, foco, |ui, _| ui.ps5.secao = 1, 0);
    }
    let dy = if ui.media_count > 0 { y + ma } else { y };
    let cabem = ((y + alto - dy - 30.0) / 28.0).floor().max(1.0) as usize;
    for (n, l) in t.quebra(R20, texto, ml - 48.0, cabem).iter().enumerate() { t.diz(R20, mx + 24.0, dy + 32.0 + n as f32 * 28.0, l, argb(0xffdcdcdc)); }
    if foco && zoom < 0.5 { t.borda(mx, y, ml, ma, 6.0, 4.0); }

    /* ---------------- os botões ---------------- */
    let a = layout::acoes_ficha(lib, jogo, ui);
    let by = 802.0;
    let acoes = layout::DetailAction::visible_com(ui.detail_ajustavel, ui.detail_apagavel, ui.detail_atualizacao.is_some());
    let mut x = 80.0;
    for (n, acao) in acoes.iter().enumerate() {
        use layout::DetailAction as D;
        let foco = ui.ps5.secao == 0 && ui.detail_tab == 0 && ui.detail_action == n;
        let (g, nome) = match acao {
            _ if n == 0 => (a.glifo, a.rotulo.to_uppercase()),
            D::Favorite => if lib.favorite[jogo] { (icon::HEART_FILL, "FAVORITO".into()) } else { (icon::HEART, "FAVORITAR".into()) },
            D::Atualizar => (icon::DOWNLOAD, "ATUALIZAR".into()),
            D::Delete => (icon::CLOSE, if ui.apagar_armado { "APERTE DE NOVO".into() } else { "APAGAR".to_string() }),
            D::Ajustes => (icon::SETTINGS, "AJUSTES".into()),
            _ => (icon::CHEVRON, String::new()),
        };
        let bw = if n == 0 { 380.0 } else { t.mede(S26, &nome) + 108.0 };
        t.ret(x, by, bw, 80.0, 4.0, if n == 0 { argb(0xff2c9f3f) } else if foco { argb(0xff59626c) } else { argb(0xff3c444d) });
        if n == 0 {
            t.diz_ate(S26, x + 28.0, by + 40.0, &nome, bw - 100.0, BRANCO);
            t.simbolo(g, x + bw - 44.0, by + 40.0, 30.0, BRANCO);
            if let Some(f) = a.fracao {
                t.ret(x, by + 74.0, bw, 6.0, 0.0, argb(0x80000000));
                t.ret(x, by + 74.0, bw * f.clamp(0.0, 1.0), 6.0, 0.0, BRANCO);
            }
        } else {
            t.simbolo(g, x + 42.0, by + 40.0, 28.0, BRANCO);
            t.diz(S26, x + 74.0, by + 40.0, &nome, BRANCO);
        }
        if foco { t.borda(x, by, bw, 80.0, 6.0, 4.0); }
        t.list.alvo_foco(x * s, by * s, bw * s, 80.0 * s, foco, |ui, i| { ui.ps5.secao = 0; ui.detail_action = i; }, n);
        x += bw + 14.0;
    }
    let preco = crate::precos::valendo(&ui.precos, lib.appid[jogo]).filter(|p| !instalado && !p.agora.is_empty());
    let mut lx = 81.0;
    if let Some(p) = preco {
        lx += t.diz(S22, lx, 932.0, &p.agora, BRANCO) + 12.0;
        if !p.desconto.is_empty() { lx += t.diz(S22, lx, 932.0, &p.desconto, argb(0xff6ccb5f)) + 12.0; }
        lx += 14.0;
    }
    t.diz_ate(R20, lx, 932.0, &a.legenda, rw - 160.0 - lx, argb(0xffc4c4c4));

    /* ---------------- a mídia na tela inteira ---------------- */
    if zoom > 0.001 && ui.media_ready {
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, zoom), 0.0);
        t.list.media(0.0, 0.0, w, h, zoom, 0.5, 0.0);
        if zoom > 0.5 { t.dicas(&format!("[A] Sair da tela cheia   {} de {}", ui.media_index + 1, ui.media_count)); }
    } else {
        t.dicas(if foco { "[A] Tela cheia   [LB] [RB] Trocar" } else if instalado || total > 0 { "[RT] Conquistas   [B] Voltar" } else { "[B] Voltar" });
    }
}

/* ------------------------------------------------------------------ */
/* Os grupos e o fundo                                                 */
/* ------------------------------------------------------------------ */

/// Os grupos de baixo do Início, refeitos com a fileira. Uma lista com menos de três não vira grupo.
pub fn montar_grupos(ui: &UiState, lib: &Library) -> Vec<(Prateleira, Vec<u32>)> {
    GRUPOS.into_iter().map(|q| (q, crate::console_layout::lista_da(ui, lib, q, NO_GRUPO))).filter(|g| g.1.len() >= 3).collect()
}

/// O fundo sem arte: ondas verdes, calculadas. BGRA opaco de `w`×`h`.
pub fn ondas(w: usize, h: usize) -> Vec<u8> {
    // (altura, inclinação, amplitude, frequência, fase, espessura, engorda, cor de cima, cor de baixo)
    type Onda = (f32, f32, f32, f32, f32, f32, f32, [f32; 3], [f32; 3]);
    const ONDAS: [Onda; 7] = [
        (-0.30, 0.62, 0.10, 3.1, 0.4, 0.34, 0.25, [10.0, 52.0, 16.0], [22.0, 92.0, 30.0]),
        (-0.42, 0.50, 0.12, 3.4, 0.9, 0.22, 0.30, [40.0, 96.0, 22.0], [86.0, 146.0, 34.0]),
        (-0.30, 0.30, 0.09, 3.9, 1.5, 0.10, 0.26, [78.0, 120.0, 30.0], [132.0, 196.0, 48.0]),
        (0.52, 0.42, 0.10, 3.0, 2.6, 0.22, 0.10, [16.0, 84.0, 26.0], [7.0, 38.0, 14.0]),
        (0.66, 0.50, 0.09, 3.3, 2.9, 0.16, 0.06, [26.0, 104.0, 28.0], [9.0, 44.0, 14.0]),
        (0.74, 0.52, 0.07, 3.5, 3.3, 0.10, 0.02, [92.0, 116.0, 30.0], [38.0, 62.0, 18.0]),
        (0.88, 0.46, 0.06, 3.2, 3.7, 0.30, 0.10, [10.0, 46.0, 16.0], [4.0, 18.0, 8.0]),
    ];
    let mut px = vec![0u8; w * h * 4];
    let hf = h as f32;
    for x in 0..w {
        let u = x as f32 / w as f32;
        let curvas = ONDAS.map(|(a, inclina, amp, freq, fase, grossa, engorda, ..)| {
            let cima = a + inclina * u + amp * (u * freq + fase).sin() + amp * 0.3 * (u * freq * 2.3 + fase * 1.7).sin();
            (cima * hf, (cima + grossa + engorda * u + amp * 0.4 * (u * freq * 1.4 + fase).cos()) * hf)
        });
        for y in 0..h {
            let (v, yf) = (y as f32 / hf, y as f32);
            let mut cor = [5.0 + 4.0 * v, 11.0 + 9.0 * v, 7.0 + 5.0 * v];
            for (k, &(cima, baixo)) in curvas.iter().enumerate() {
                let cobre = (yf - cima + 0.5).clamp(0.0, 1.0) * (baixo - yf + 0.5).clamp(0.0, 1.0);
                // A sombra que a onda joga na de trás, acima dela.
                if yf < cima { let d = (cima - yf) / (0.05 * hf); if d < 1.0 { let e = 1.0 - 0.28 * (1.0 - d) * (1.0 - d); for c in &mut cor { *c *= e; } } }
                if cobre <= 0.0 { continue; }
                let p = ((yf - cima) / (baixo - cima).max(1.0)).clamp(0.0, 1.0);
                let (a, b) = (ONDAS[k].7, ONDAS[k].8);
                for c in 0..3 { cor[c] = mix(cor[c], mix(a[c], b[c], p) * (0.55 + 0.45 * u), cobre); }
            }
            let o = (y * w + x) * 4;
            // Um grão de meio nível, para o degradê não fazer faixas.
            let grao = ((x * 13 + y * 7) % 16) as f32 / 16.0 - 0.5;
            for c in 0..3 { px[o + c] = (cor[2 - c] + grao).clamp(0.0, 255.0) as u8; }
            px[o + 3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temas::Tema;

    fn i() -> Input { Input::default() }
    fn ui(jogos: usize, grupos: &[usize]) -> UiState {
        let mut ui = UiState { tema: Tema::Xbox, home_count: jogos, ..Default::default() };
        for k in 0..jogos { ui.home_games[k] = k as u32; }
        ui.xbox_grupos = grupos.iter().zip(GRUPOS).map(|(&n, q)| (q, (100..100 + n as u32).collect())).collect();
        ui.audio.available = true;
        chegar(&mut ui, true);
        ui
    }

    #[test]
    fn a_fileira_cabe_na_tela_com_o_foco_em_qualquer_bloco() {
        for pos in 0..=VAGAS {
            let mut fim = 0.0;
            for k in 0..=VAGAS {
                let (x, d) = bloco(k, pos as f32);
                assert!(x >= fim, "bloco {k} por cima do anterior com o foco em {pos}");
                assert_eq!(d, if k == pos { 273.0 } else { 170.0 });
                fim = x + d;
            }
            assert!((fim - 1806.0).abs() < 1.0, "a margem da direita é a da esquerda: {fim}");
        }
    }

    #[test]
    fn o_inicio_anda_da_barra_do_alto_ate_os_grupos() {
        let mut u = ui(7, &[7, 3]);
        assert_eq!((u.console.row, u.console.selected), (FILEIRA, 0));
        passo(&mut u, Input { right: 2, ..i() }, false);
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Game(2));
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, false), Action::Jogar(2));
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, true), Action::Resume);
        passo(&mut u, Input { right: 20, ..i() }, false);
        assert_eq!((u.console.row, passo(&mut u, Input { accept: true, ..i() }, false)), (MAIS, Action::Library));
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (CARTOES, 3));
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Downloads);
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (GRUPO, 5));
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Abrir { jogo: 105, jogar: false });
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (GRUPO + 1, 2), "o grupo menor segura no último");
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!(u.console.row, GRUPO + 1);
        passo(&mut u, Input { back: true, ..i() }, false);
        assert_eq!(u.console.row, MAIS, "o B volta à fileira, onde ela estava");
        passo(&mut u, Input { back: true, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (FILEIRA, 0));
        passo(&mut u, Input { up: 1, ..i() }, false);
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Profile);
    }

    /// Cem mil apertos ao acaso no Início e no guia, com a biblioteca e o jogo aberto mudando.
    #[test]
    fn nenhuma_sequencia_deixa_o_foco_no_vazio() {
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut u = ui(7, &[7, 7, 7]);
        for _ in 0..100_000 {
            if sorte(30) == 0 {
                u.home_count = sorte(8) as usize;
                u.xbox_grupos.truncate(0);
                for q in GRUPOS.into_iter().take(sorte(4) as usize) { u.xbox_grupos.push((q, vec![5; 1 + sorte(7) as usize])); }
            }
            if sorte(60) == 0 { u.running_name = if sorte(2) == 0 { String::new() } else { "Jogo".into() }; u.overlay_jogo = sorte(2) == 0; }
            let qual = sorte(13);
            let e = Input { up: (qual == 0) as u32, down: (qual == 1) as u32, left: (qual == 2) as u32 * 3, right: (qual == 3) as u32 * 2, accept: qual == 4, back: qual == 5, alternate: qual == 6, tab_next: qual == 7, tab_prev: qual == 8, filter_next: qual == 9, ..i() };
            let aberto = jogando(&u);
            if u.console.page == Page::Quick {
                let a = passo_do_guia(&mut u, e, aberto);
                if let Action::Game(k) = a { assert!(k < u.home_count); }
                if matches!(a, Action::Resume | Action::Screenshot | Action::Record | Action::Overlay) { assert!(aberto, "{a:?} sem jogo"); }
                let (lista, _) = itens(&u, u.xbox.aba);
                assert!(u.xbox.sel < lista.len() || e.tab_next, "item {} de {}", u.xbox.sel, lista.len());
                if u.console.page != Page::Quick || matches!(a, Action::Resume | Action::Previous) { u.console.open(Page::Home); sair(&mut u); }
            } else {
                chegar(&mut u, true);
                let a = passo(&mut u, e, aberto);
                chegar(&mut u, true);
                let cabem = match u.console.row { TOPO => 5, FILEIRA => u.home_count, MAIS => 1, CARTOES => 4, l => u.xbox_grupos[l - GRUPO].1.len() };
                assert!(u.console.selected < cabem, "fileira {} posição {} de {cabem}", u.console.row, u.console.selected);
                if let Action::Game(k) | Action::Jogar(k) = a { assert!(k < u.home_count); }
                if sorte(20) == 0 { u.console.open(Page::Quick); }
            }
            let _ = destaque(&u);
            animar(&mut u, 0.016);
        }
    }

    /// O guia só muda a forma: tudo o que o menu rápido faz continua a um caminho de distância.
    #[test]
    fn o_guia_tem_tudo_o_que_o_menu_rapido_tem() {
        let mut u = ui(4, &[]);
        u.running_name = "Jogo".into();
        u.home_running = 2;
        u.overlay_jogo = true;
        u.conquistas_estado = Some(Ok(()));
        let mut acoes = Vec::new();
        let mut paginas = Vec::new();
        for aba in abas(&u) {
            for sel in 0..itens(&u, aba).0.len() {
                u.console.open(Page::Quick);
                (u.xbox.aba, u.xbox.sel) = (aba, sel);
                acoes.push(passo_do_guia(&mut u, Input { accept: true, ..i() }, true));
                paginas.push(u.console.page);
            }
        }
        for a in [Action::Resume, Action::Library, Action::Mute, Action::Friends, Action::Achievements, Action::Overlay, Action::Settings, Action::Screenshot, Action::Record, Action::Profile, Action::Downloads, Action::Catalogue] {
            assert!(acoes.contains(&a), "{a:?} sumiu do guia");
        }
        for p in [Page::Home, Page::Performance, Page::Fans, Page::Power, Page::Achievements, Page::Confirm(PowerAction::CloseGame)] {
            assert!(paginas.contains(&p), "{p:?} sumiu do guia");
        }
        // O jogo aberto não aparece de novo entre os recentes.
        assert!(!itens(&u, Aba::Guia).0.contains(&Item::Recente(2)));
        u.console.open(Page::Quick);
        (u.xbox.aba, u.xbox.sel) = (Aba::Som, 0);
        assert_eq!(passo_do_guia(&mut u, Input { right: 2, ..i() }, true), Action::Volume(10));
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, true), Action::Resume);
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, false), Action::Previous);
    }

    #[test]
    fn voltar_de_uma_pagina_do_guia_cai_no_mesmo_item_e_abrir_de_novo_comeca_do_alto() {
        let mut u = ui(4, &[]);
        u.screen = Screen::Console;
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        (u.xbox.aba, u.xbox.sel) = (Aba::Perfil, 5);
        animar(&mut u, 0.016);
        u.console.open(Page::Fans);
        animar(&mut u, 0.016);
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        assert_eq!((u.xbox.aba, u.xbox.sel), (Aba::Perfil, 5));
        u.console.open(Page::Home);
        animar(&mut u, 0.016);
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        assert_eq!((u.xbox.aba, u.xbox.sel), (Aba::Guia, 0));
    }

    #[test]
    fn da_grade_para_a_lista_e_de_volta() {
        let mut u = ui(4, &[]);
        u.screen = Screen::Library;
        (u.focus, u.selected) = (Focus::Grid, 5);
        assert!(passo_da_biblioteca(&mut u, 0, 0, 1, 0, false, 5, 40));
        assert_eq!(u.focus, Focus::Sources(0));
        passo_da_biblioteca(&mut u, 0, 1, 0, 0, false, 5, 40);
        assert!(passo_da_biblioteca(&mut u, 0, 0, 0, 1, false, 5, 40));
        assert_eq!((u.focus, u.source_filter, u.selected), (Focus::Grid, 1, 0), "entrar numa aba nova começa do alto");
        (u.focus, u.selected) = (Focus::Grid, 7);
        assert!(!passo_da_biblioteca(&mut u, 0, 0, 1, 0, false, 5, 40), "no meio da fileira, quem anda é a grade");
        u.focus = Focus::Sources(5);
        passo_da_biblioteca(&mut u, 0, 1, 0, 0, false, 5, 40);
        assert_eq!(u.focus, Focus::Header(layout::H_BUSCA));
        assert!(!passo_da_biblioteca(&mut u, 0, 0, 0, 0, true, 5, 40), "o A nos atalhos é o do cabeçalho");
        passo_da_biblioteca(&mut u, 0, 9, 0, 0, false, 5, 40);
        assert_eq!(u.focus, Focus::Header(layout::H_SETTINGS));
        // Sem jogo nenhum, ainda dá para sair pela esquerda.
        u.focus = Focus::Grid;
        assert!(passo_da_biblioteca(&mut u, 0, 0, 1, 0, false, 5, 0));
        assert_eq!(u.focus, Focus::Sources(1));
    }

    #[test]
    fn a_grade_cabe_em_toda_tela() {
        for (w, h, col) in [(1280.0, 720.0, 5), (1920.0, 1080.0, 5), (3840.0, 2160.0, 5), (2560.0, 1080.0, 7)] {
            let g = grade(w, h, 164);
            assert_eq!(g.columns, col, "{w}x{h}");
            assert!(g.x + g.width <= w && g.height >= g.cell_h);
        }
    }

    #[test]
    fn as_ondas_sao_opacas_e_verdes() {
        let px = ondas(320, 135);
        let (mut b, mut g, mut r) = (0u64, 0u64, 0u64);
        for p in px.chunks_exact(4) { assert_eq!(p[3], 255); b += p[0] as u64; g += p[1] as u64; r += p[2] as u64; }
        assert!(g > r && r > b, "r {r} g {g} b {b}");
    }
}
