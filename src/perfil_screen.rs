//! O PAINEL DO PERFIL, aberto pela foto no topo da tela inicial: a pessoa, os números
//! dela e a lista de TODOS os jogos com conquistas, como a aba de jogos do perfil num
//! console. Uma aba para o Xbox e outra para o RetroAchievements; A num jogo abre a
//! lista de conquistas dele. Os dados vêm de `perfil.rs`, baixados pela thread do Xbox.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::{
    console_layout::text,
    glass,
    layout::{Fonts, QuadList, Screen, UiState},
    library_screen::{footer, frame, top_bar, FOOT_GAP, FOOT_H},
    motion::{self, mix_color},
    perfil::{Conquista, Jogo, Perfil},
    settings_screen::symbol,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color, Theme},
};

pub const ABAS: [&str; 3] = ["Xbox", "RetroAchievements", "Recentes"];
/// A aba das conquistas desbloqueadas pelo Tungsten, a mais nova primeiro (`celular::conquistas_recentes`).
pub const ABA_RECENTES: usize = 2;

/// O estado da tela. Os dados são o retrato da thread do Xbox; o resto é navegação.
#[derive(Clone, Default)]
pub struct Tela {
    pub dados: Option<Arc<Perfil>>,
    /// 0..=100 enquanto baixa.
    pub pct: Option<u8>,
    /// A etapa do download, ou o erro do último.
    pub etapa: String,
    pub aba: usize,
    /// O jogo (ou, na aba Recentes, a conquista) em foco em cada aba.
    pub sel: [usize; 3],
    /// O jogo aberto (índice na aba), com a lista de conquistas na frente.
    pub jogo: Option<usize>,
    pub sel_conquista: usize,
    /// Endereço da arte → fatia no vetor de ícones (-1 enquanto não subiu).
    pub icones: HashMap<String, i32>,
    /// De onde a pessoa veio, para o B voltar.
    pub voltar: Option<(Screen, crate::console_model::Page)>,
    /// Jogos cuja lista já foi pedida nesta sessão (os que vieram sem ela).
    pub pedidos: HashSet<u64>,
    /// Quando o último download terminou bem: o aviso "Perfil baixado" fica alguns segundos.
    pub concluido: Option<std::time::Instant>,
    /// O aviso de download está valendo: só quando a pessoa abriu o perfil ainda não baixado.
    pub aviso: bool,
    /// O histórico da aba Recentes e a versão do arquivo de onde veio (ver `precisa_recentes`).
    pub recentes: Arc<Vec<crate::celular::Recente>>,
    pub recentes_versao: u64,
    /// Os ícones das últimas nove conquistas: a grade ao lado do avatar no tema Xbox 360.
    pub ultimas: Vec<String>,
    /// O G estimado de cada jogo do Xbox, por título (ver `g_estimado.rs`).
    pub estimados: Arc<crate::g_estimado::Mapa>,
}

/// Quanto tempo o aviso de download concluído fica na tela.
pub const AVISO_CONCLUIDO: f32 = 4.5;

/// O DOWNLOAD DO PERFIL EM QUALQUER TELA: a primeira vez leva minutos (mais de mil
/// jogos), e quem sai do painel no meio não tinha como saber que ainda baixava. Um
/// cartão no canto de cima, abaixo da pílula do perfil, com a porcentagem e a barra;
/// ao terminar, "Perfil baixado" por alguns segundos, e some. SÓ QUANDO A PESSOA PEDIU:
/// abrir o perfil ainda não baixado liga `aviso`; as atualizações em segundo plano
/// (perfil já baixado) não mostram nada.
pub fn aviso_download(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let t = &ui.perfil;
    // As páginas do tema Xbox 360 Metro já dizem o andamento no pé delas.
    if !t.aviso || (ui.screen == Screen::Perfil && crate::x360_paginas::aberta(ui)) {
        return;
    }
    let (titulo, sub, pct, a) = if let Some(pct) = t.pct {
        let sub = if t.etapa.is_empty() { "Os jogos e conquistas aparecem no perfil ao terminar.".to_string() } else { t.etapa.clone() };
        (format!("Baixando o seu perfil  ·  {pct}%"), sub, Some(pct), 1.0)
    } else if let Some(fim) = t.concluido {
        let e = fim.elapsed().as_secs_f32();
        if e >= AVISO_CONCLUIDO {
            return;
        }
        let n = t.dados.as_ref().map_or(0, |p| p.jogos.len() + p.retro.len());
        let sub = if n > 0 { format!("{n} jogos com conquistas. Abra pela foto no topo.") } else { "Abra pela foto no topo.".to_string() };
        ("Perfil baixado".to_string(), sub, Some(100), ((AVISO_CONCLUIDO - e) / 0.5).min(1.0))
    } else {
        return;
    };
    let f = frame(width, height);
    let s = f.s;
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let icons = atlas.font(fonts.system_icons);
    let accent = theme.green;
    let (w, h) = (560.0 * s, 118.0 * s);
    // No painel, o alto é do nome e das abas: o cartão fica embaixo, acima do rodapé.
    let y = if ui.screen == Screen::Perfil { height - FOOT_GAP * s - FOOT_H * s - 20.0 * s - h } else { 118.0 * s };
    let x = f.x + f.w - w;
    let m = list.mark();
    list.chapa(x, y, w, h, alpha(glass::INK, 0.96), alpha(accent, 0.6), 1.4 * s, 26.0 * s);
    let d = 52.0 * s;
    let (ox, oy) = (x + 22.0 * s, y + 22.0 * s);
    list.rect(ox, oy, d, d, alpha(accent, 0.9), d * 0.5);
    let glifo = if t.pct.is_some() { icon::DOWNLOAD } else { icon::CHECK };
    symbol(list, icons, glifo, ox + d * 0.24, oy + d * 0.24, d * 0.52, glass::TEXT);
    let tx = ox + d + 18.0 * s;
    let max = x + w - 24.0 * s - tx;
    text(list, body, tx, y + 18.0 * s, &titulo, max, glass::TEXT);
    text(list, micro, tx, y + 18.0 * s + body.line_height + 2.0 * s, &sub, max, glass::SOFT);
    if let Some(pct) = pct {
        let by = y + h - 22.0 * s;
        list.rect(tx, by, max, 8.0 * s, alpha(glass::WHITE, 0.12), 4.0 * s);
        list.rect(tx, by, max * pct.min(100) as f32 / 100.0, 8.0 * s, accent, 4.0 * s);
    }
    if a < 1.0 {
        list.shift_fade(m, 0.0, (1.0 - a) * -10.0 * s, a);
    }
}

/// O que a navegação pede para o laço fazer.
#[derive(Debug, PartialEq, Eq)]
pub enum Pedido {
    Nada,
    Sair,
    Atualizar,
    /// A lista de um jogo que veio sem ela.
    Lista { title_id: u64, x360: bool },
}

/// A entrada do controle, já reduzida ao que esta tela usa.
#[derive(Default, Clone, Copy)]
pub struct Entrada {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    pub accept: bool,
    pub back: bool,
    pub tab_prev: bool,
    pub tab_next: bool,
    pub atualizar: bool,
}

impl Tela {
    pub fn jogos(&self) -> &[Jogo] {
        self.jogos_da_aba(self.aba)
    }

    fn jogos_da_aba(&self, aba: usize) -> &[Jogo] {
        match &self.dados {
            _ if aba == ABA_RECENTES => &[],
            Some(p) if aba == 1 => &p.retro,
            Some(p) => &p.jogos,
            None => &[],
        }
    }

    /// Os dados novos (o download terminou, a lista de um jogo chegou): o jogo aberto e o em
    /// foco continuam OS MESMOS, achados pelo título. O download vem reordenado (o jogado por
    /// último no alto), e o índice velho abria OUTRO jogo na cara de quem apertou X dentro dele.
    pub fn trocar_dados(&mut self, novos: Option<Arc<Perfil>>) {
        if self.dados.as_ref().map(Arc::as_ptr) == novos.as_ref().map(Arc::as_ptr) {
            return;
        }
        let aberto = self.jogo_aberto().map(|j| j.title_id);
        let foco: [Option<u64>; 2] = std::array::from_fn(|aba| self.jogos_da_aba(aba).get(self.sel[aba]).map(|j| j.title_id));
        self.dados = novos;
        self.contar_ultimas();
        for (aba, id) in foco.into_iter().enumerate() {
            if let Some(i) = id.and_then(|id| self.jogos_da_aba(aba).iter().position(|j| j.title_id == id)) {
                self.sel[aba] = i;
            }
        }
        if let Some(id) = aberto {
            match self.jogos().iter().position(|j| j.title_id == id) {
                Some(i) => self.jogo = Some(i),
                None => {
                    self.jogo = None;
                    self.sel_conquista = 0;
                }
            }
        }
    }

    /// O G estimado de um jogo do Xbox. Os números do RetroAchievements são de outra
    /// contagem, e podem coincidir com os do Xbox.
    pub(crate) fn estimado(&self, j: &Jogo) -> Option<u32> {
        if self.aba != 0 { return None; }
        self.estimados.get(&j.title_id).copied()
    }

    pub fn jogo_aberto(&self) -> Option<&Jogo> {
        self.jogo.and_then(|i| self.jogos().get(i))
    }

    /// Ao abrir: começa pela aba que tem jogos, no topo da lista.
    pub fn abrir(&mut self, voltar: (Screen, crate::console_model::Page)) {
        self.voltar = Some(voltar);
        /* A LISTA QUE NÃO VEIO PODE SER PEDIDA DE NOVO: sem rede uma vez, o jogo ficava em
         * "Baixando as conquistas deste jogo..." até fechar o Tungsten. */
        self.pedidos.clear();
        self.jogo = None;
        self.sel_conquista = 0;
        if let Some(p) = &self.dados {
            if p.jogos.is_empty() && !p.retro.is_empty() {
                self.aba = 1;
            }
        }
    }

    fn contar_ultimas(&mut self) {
        self.ultimas = crate::perfil::ultimas_conquistas(self.dados.as_deref(), &self.recentes, 9);
    }

    /// Quem joga: o nome da sessão ou, enquanto ela não entrou, o do perfil guardado.
    pub fn nome<'a>(&'a self, sessao: Option<&'a str>) -> Option<&'a str> {
        sessao.or(self.dados.as_deref().map(|d| d.gamertag.as_str())).filter(|n| !n.is_empty())
    }

    /// Os pontos, do mesmo jeito.
    pub fn pontos<'a>(&'a self, sessao: &'a str) -> &'a str {
        if sessao.is_empty() { self.dados.as_deref().map_or("", |d| d.gamerscore.as_str()) } else { sessao }
    }

    /// A versão gravada mudou (ou nunca leu): o laço relê o arquivo e chama `trocar_recentes`.
    pub fn precisa_recentes(&self, versao: u64) -> bool {
        self.recentes_versao != versao
    }

    /// O histórico novo: a conquista em foco continua a mesma (as novas entram no topo).
    pub fn trocar_recentes(&mut self, lista: Vec<crate::celular::Recente>, versao: u64) {
        let foco = self.recentes.get(self.sel[ABA_RECENTES]).map(|r| (r.chave.clone(), r.quando));
        self.recentes = Arc::new(lista);
        self.recentes_versao = versao;
        self.contar_ultimas();
        let i = foco.and_then(|f| self.recentes.iter().position(|r| (r.chave.as_str(), r.quando) == (f.0.as_str(), f.1)));
        self.sel[ABA_RECENTES] = i.unwrap_or(0).min(self.recentes.len().saturating_sub(1));
    }

    fn atualizar(&mut self) -> Pedido {
        self.pedidos.clear();
        Pedido::Atualizar
    }

    pub fn entrada(&mut self, e: Entrada) -> Pedido {
        if self.jogo.is_some() {
            if e.back {
                self.jogo = None;
                return Pedido::Nada;
            }
            let n = self.jogo_aberto().map_or(0, |j| j.conquistas.len());
            // Esquerda e direita pulam de oito em oito (uma tela).
            let passo = e.down as usize + e.right as usize * 8;
            let volta = e.up as usize + e.left as usize * 8;
            self.sel_conquista = (self.sel_conquista + passo).saturating_sub(volta).min(n.saturating_sub(1));
            if e.atualizar {
                return self.atualizar();
            }
            return Pedido::Nada;
        }
        if e.back {
            return Pedido::Sair;
        }
        if e.tab_prev || e.tab_next {
            let n = ABAS.len();
            self.aba = if e.tab_next { (self.aba + 1) % n } else { (self.aba + n - 1) % n };
            return Pedido::Nada;
        }
        if self.aba == ABA_RECENTES {
            // A lista vem do disco, não do Xbox: X aqui só a relê.
            if e.atualizar {
                self.recentes_versao = 0;
                return Pedido::Nada;
            }
            let n = self.recentes.len();
            let passo = e.down as usize + e.right as usize * 6;
            let volta = e.up as usize + e.left as usize * 6;
            self.sel[ABA_RECENTES] = (self.sel[ABA_RECENTES] + passo).saturating_sub(volta).min(n.saturating_sub(1));
            return Pedido::Nada;
        }
        if e.atualizar {
            return self.atualizar();
        }
        let n = self.jogos().len();
        // Sem jogos ainda (o perfil não chegou), nada a mover: a posição pedida fica.
        if n == 0 {
            return Pedido::Nada;
        }
        let aba = self.aba;
        let passo = e.down as usize + e.right as usize * 5;
        let volta = e.up as usize + e.left as usize * 5;
        self.sel[aba] = (self.sel[aba] + passo).saturating_sub(volta).min(n.saturating_sub(1));
        if e.accept && n > 0 {
            let i = self.sel[aba];
            self.jogo = Some(i);
            self.sel_conquista = 0;
            let j = &self.jogos()[i];
            // Sem lista, ou com a da varredura, que não diz quantos jogadores têm cada uma.
            let (id, x360, vazio) = (j.title_id, j.x360, j.conquistas.iter().all(|c| c.raridade <= 0.0));
            if aba == 0 && vazio && self.pedidos.insert(id) {
                return Pedido::Lista { title_id: id, x360 };
            }
        }
        Pedido::Nada
    }

    /// Os endereços de arte que a tela mostra agora (e um pouco em volta), na ordem.
    pub fn artes_visiveis(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(p) = &self.dados {
            if !p.avatar.is_empty() {
                out.push(p.avatar.clone());
            }
        }
        if let Some(j) = self.jogo_aberto() {
            if !j.imagem.is_empty() {
                out.push(j.imagem.clone());
            }
            // Três fileiras de oito em volta, para a grade do tema Xbox 360.
            let ini = self.sel_conquista.saturating_sub(24);
            out.extend(j.conquistas.iter().skip(ini).take(56).map(|c| c.icone.clone()).filter(|u| !u.is_empty()));
        } else if self.aba == ABA_RECENTES {
            let ini = self.sel[ABA_RECENTES].saturating_sub(10);
            out.extend(self.recentes.iter().skip(ini).take(24).map(|r| r.icone.clone()).filter(|u| !u.is_empty()));
        } else {
            let sel = self.sel[self.aba];
            let ini = sel.saturating_sub(8);
            out.extend(self.jogos().iter().skip(ini).take(20).map(|j| j.imagem.clone()).filter(|u| !u.is_empty()));
        }
        out
    }

    pub fn slot(&self, url: &str) -> i32 {
        if url.is_empty() {
            return -1;
        }
        self.icones.get(url).copied().unwrap_or(-1)
    }
}

/// 485899 → "485.899".
pub fn milhar(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "2025-03-14" → "14/03/2025".
pub(crate) fn data_br(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 { format!("{}/{}/{}", p[2], p[1], p[0]) } else { iso.to_owned() }
}

/// Um troféu pequeno, desenhado (a fonte de ícones não tem um).
fn trofeu(list: &mut QuadList, x: f32, y: f32, h: f32, cor: Color) {
    let w = h * 0.8;
    list.rect(x + w * 0.12, y, w * 0.76, h * 0.5, cor, h * 0.22);
    list.rect(x, y + h * 0.06, w * 0.18, h * 0.26, cor, h * 0.08);
    list.rect(x + w * 0.82, y + h * 0.06, w * 0.18, h * 0.26, cor, h * 0.08);
    list.rect(x + w * 0.42, y + h * 0.48, w * 0.16, h * 0.26, cor, 0.0);
    list.rect(x + w * 0.22, y + h * 0.74, w * 0.56, h * 0.2, cor, h * 0.05);
}

/// O selo do placar: "G" num círculo, como no console; "P" para os pontos do RetroAchievements.
fn selo(list: &mut QuadList, font: &crate::text::Font, x: f32, y: f32, d: f32, letra: &str, cor: Color) {
    list.rect(x, y, d, d, cor, d * 0.5);
    // Sobre a brasa o selo é de tinta, e a letra dele fica acesa.
    let dentro = if cor[0] > 0.5 { glass::INK } else { glass::BRASA };
    list.text(font, x + (d - font.measure(letra)) * 0.5, y + (d - font.line_height) * 0.5, letra, dentro);
}

fn capa(list: &mut QuadList, x: f32, y: f32, d: f32, slot: i32, raio: f32, cor: Color) {
    if slot >= 0 {
        list.icon(x, y, d, d, slot as u32, raio);
    } else {
        list.rect(x, y, d, d, cor, raio);
    }
}

#[cfg(test)]
thread_local! {
    /// Para o teste: o espaço entre o último número do jogo e o rodapé.
    static SOBRA_DO_RESUMO: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

pub fn draw(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let f = frame(width, height);
    let s = f.s;
    let accent = glass::BRASA;
    glass::backdrop(list, width, height);
    top_bar(list, theme, atlas, fonts, ui, f);
    let t = &ui.perfil;
    let enter = |k: usize| ui.motion.screen_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let big = atlas.font(fonts.detail_value);
    let foot_y = height - FOOT_GAP * s - FOOT_H * s;
    let retro = t.aba == 1;
    let ponto = if retro { "P" } else { "G" };

    /* ---------------- quem é: foto, nome e os números ---------------- */
    let at = list.mark();
    let ty = 132.0 * s;
    let d = 104.0 * s;
    let p = t.dados.as_deref();
    let avatar = p.map(|p| t.slot(&p.avatar)).unwrap_or(ui.avatar);
    if avatar >= 0 {
        list.icon(f.x, ty, d, d, avatar as u32, d * 0.5);
    } else {
        list.rect(f.x, ty, d, d, glass::CHAPA_ALTA, d * 0.5);
        crate::settings_screen::symbol(list, atlas.font(fonts.system_icons), crate::system_icons::ACCOUNT, f.x + d * 0.27, ty + d * 0.27, d * 0.46, glass::SOFT);
    }
    let nx = f.x + d + 28.0 * s;
    let nome = if retro {
        p.map(|p| p.retro_usuario.as_str()).filter(|n| !n.is_empty()).unwrap_or("RetroAchievements")
    } else {
        p.map(|p| p.gamertag.as_str()).filter(|n| !n.is_empty()).or(ui.gamertag.as_deref()).unwrap_or("Seu perfil")
    };
    text(list, title, nx, ty + 4.0 * s, nome, 760.0 * s, glass::TEXT);
    let jogos = t.jogos();
    let obtidas: u64 = jogos.iter().map(|j| j.obtidas as u64).sum();
    let completos = jogos.iter().filter(|j| j.total > 0 && j.obtidas >= j.total).count();
    let recentes = t.aba == ABA_RECENTES;
    let pontos: u64 = if recentes {
        t.recentes.iter().map(|r| r.gamerscore.max(0) as u64).sum()
    } else if retro {
        jogos.iter().map(|j| j.gs as u64).sum()
    } else {
        p.and_then(|p| p.gamerscore.parse().ok()).unwrap_or_else(|| jogos.iter().map(|j| j.gs as u64).sum())
    };
    let ly = ty + 4.0 * s + title.line_height + 6.0 * s;
    let mut lx = nx;
    let sd = 30.0 * s;
    selo(list, micro_bold, lx, ly + (body.line_height - sd) * 0.5, sd, ponto, glass::TEXT);
    lx += sd + 10.0 * s;
    let txt = milhar(pontos);
    list.text(body, lx, ly, &txt, glass::TEXT);
    lx += body.measure(&txt) + 34.0 * s;
    trofeu(list, lx, ly + (body.line_height - 26.0 * s) * 0.5, 26.0 * s, glass::TEXT);
    lx += 32.0 * s;
    let resumo = if recentes {
        let n = t.recentes.len() as u64;
        let jogos_n = t.recentes.iter().map(|r| r.jogo.as_str()).filter(|j| !j.is_empty()).collect::<HashSet<_>>().len() as u64;
        format!("{}   ·   {} jogos   ·   desbloqueadas pelo Tungsten", milhar(n), milhar(jogos_n))
    } else {
        format!("{}   ·   {} jogos   ·   {} completos", milhar(obtidas), milhar(jogos.len() as u64), milhar(completos as u64))
    };
    list.text(body, lx, ly, &resumo, glass::SOFT);

    // As abas, à direita: os nomes, com o filamento embaixo da aberta.
    let tab_h = 56.0 * s;
    let tab_y = ty + (d - tab_h) * 0.5;
    let larguras: [f32; 3] = std::array::from_fn(|i| body.measure(ABAS[i]) + 40.0 * s);
    let total: f32 = larguras.iter().sum::<f32>();
    let prova = list.mark();
    let dica_w = list.prompt(micro, ui, 0.0, 0.0, "[LB] [RB]", glass::SOFT);
    list.truncate(prova);
    let tx0 = f.x + f.w - total - dica_w - 24.0 * s;
    let mut tx = tx0;
    for (i, nome) in ABAS.iter().enumerate() {
        // Para o mouse: o clique troca de aba (com um jogo aberto, as abas não respondem).
        if t.jogo.is_none() {
            list.alvo_agir(tx, tab_y, larguras[i], tab_h, |ui, i| ui.perfil.aba = i, i);
        }
        if i == t.aba {
            list.rect(tx + 20.0 * s, tab_y + tab_h - 5.0 * s, larguras[i] - 40.0 * s, 5.0 * s, accent, 2.5 * s);
        }
        list.text(body, tx + 20.0 * s, tab_y + (tab_h - body.line_height) * 0.5, nome, if i == t.aba { glass::TEXT } else { glass::SOFT });
        tx += larguras[i];
    }
    list.prompt(micro, ui, f.x + f.w - dica_w, tab_y + (tab_h - micro.line_height) * 0.5, "[LB] [RB]", glass::SOFT);

    // O download em andamento: a barra e a etapa, logo abaixo.
    let mut y0 = ty + d + 34.0 * s;
    if t.pct.is_some() && t.aviso {
        // O cartão do aviso já mostra a barra e a etapa.
    } else if let Some(pct) = t.pct {
        let bw = f.w;
        glass::filamento(list, f.x, y0, bw, 8.0 * s, pct as f32 / 100.0);
        let linha = format!("Baixando o perfil  {pct}%   ·   {}", t.etapa);
        text(list, micro, f.x, y0 + 16.0 * s, &linha, bw, glass::SOFT);
        y0 += 16.0 * s + micro.line_height + 18.0 * s;
    } else if !t.etapa.is_empty() {
        text(list, micro, f.x, y0, &format!("O perfil não foi atualizado: {}", t.etapa), f.w, theme.yellow);
        y0 += micro.line_height + 18.0 * s;
    } else if let Some(p) = p {
        if !p.baixado_em.is_empty() {
            text(list, micro, f.x, y0, &format!("Atualizado em {}", p.baixado_em), f.w, glass::FAINT);
            y0 += micro.line_height + 18.0 * s;
        }
    }
    let e = enter(0);
    list.shift_fade(at, 0.0, (1.0 - e) * 28.0 * s, e);

    let at = list.mark();
    match t.jogo_aberto() {
        None if recentes => lista_recentes(list, theme, atlas, fonts, t, f.x, y0, f.w, foot_y - 20.0 * s - y0, s),
        Some(j) => conquistas(list, theme, atlas, fonts, t, j, f.x, y0, f.w, foot_y - 20.0 * s - y0, s, ponto),
        None => lista(list, atlas, fonts, ui, t, f.x, y0, f.w, foot_y - 20.0 * s - y0, s, accent, ponto, big),
    }
    let e = enter(1);
    list.shift_fade(at, 0.0, (1.0 - e) * 28.0 * s, e);

    let dicas = if t.jogo.is_some() {
        "[DPAD] Rolar   [X] Atualizar   [B] Voltar aos jogos"
    } else if recentes {
        "[DPAD] Rolar   [X] Recarregar   [LB] [RB] Trocar de aba   [B] Voltar"
    } else {
        "[A] Ver conquistas   [X] Atualizar perfil   [LB] [RB] Xbox / RetroAchievements / Recentes   [B] Voltar"
    };
    footer(list, atlas, fonts, ui, f, height, accent, dicas);
}

/// A lista dos jogos: capa, nome, conquistas, placar, barra e porcentagem.
#[allow(clippy::too_many_arguments)]
fn lista(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, t: &Tela, x: f32, y0: f32, w: f32, h: f32, s: f32, accent: Color, ponto: &str, big: &crate::text::Font) {
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let jogos = t.jogos();
    if jogos.is_empty() {
        let msg = match (t.aba, t.pct.is_some(), t.dados.as_ref()) {
            (_, true, _) => "Baixando o seu perfil. Os jogos aparecem aqui quando terminar.",
            (1, _, Some(p)) if p.retro_usuario.is_empty() => "Entre no RetroAchievements (Configurações → Emuladores) e aperte X para trazer seus jogos retrô.",
            (1, _, _) => "Nenhum jogo com conquista no RetroAchievements ainda.",
            (_, _, None) if ui.gamertag.is_none() => "Entre na conta do Xbox ou no RetroAchievements e aperte X para baixar o seu perfil.",
            _ => "Aperte X para baixar o seu perfil.",
        };
        let titulo = if t.pct.is_some() { "Baixando o seu perfil" } else { "Nada para mostrar ainda" };
        list.text(big, x, y0 + 24.0 * s, titulo, glass::TEXT);
        text(list, body, x, y0 + 24.0 * s + big.line_height + 10.0 * s, msg, w, glass::SOFT);
        return;
    }
    let row_h = 128.0 * s;
    let pitch = 140.0 * s;
    let cabem = ((h + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let sel = t.sel[t.aba].min(jogos.len() - 1);
    // O foco fica a uma linha do pé enquanto dá, para ver o próximo.
    let primeira = sel.saturating_sub(cabem.saturating_sub(2)).min(jogos.len().saturating_sub(cabem));
    let lw = w - 24.0 * s;
    for (pos, i) in (primeira..jogos.len()).take(cabem).enumerate() {
        let j = &jogos[i];
        let y = y0 + pos as f32 * pitch;
        let foco = i == sel;
        if t.jogo.is_none() {
            list.alvo_clique(x, y, lw, row_h, foco, |ui, i| { let aba = ui.perfil.aba.min(1); ui.perfil.sel[aba] = i; }, i);
        }
        let r = 22.0 * s;
        glass::panel(list, x, y, lw, row_h, r, s);
        glass::lens(list, x, y, lw, row_h, r, if foco { 1.0 } else { 0.0 });
        let tinta = glass::letra(glass::TEXT, if foco { 1.0 } else { 0.0 });
        capa(list, x, y, row_h, t.slot(&j.imagem), r, crate::layout::cover_colors(&j.nome).0);
        let tx = x + row_h + 30.0 * s;
        let pct = j.porcento();
        let pct_txt = format!("{pct}%");
        let pct_w = big.measure(&pct_txt);
        let fim = x + lw - 30.0 * s;
        text(list, body, tx, y + 18.0 * s, &j.nome, fim - tx - 20.0 * s, tinta);
        // Segunda linha: troféu + obtidas, selo + placar, e o console nos retrô.
        let ly = y + 18.0 * s + body.line_height + 10.0 * s;
        let mut lx = tx;
        trofeu(list, lx, ly + (micro.line_height - 22.0 * s) * 0.5, 22.0 * s, tinta);
        lx += 30.0 * s;
        let n = format!("{}/{}", j.obtidas, j.total);
        list.text(micro, lx, ly, &n, tinta);
        lx += micro.measure(&n).max(110.0 * s) + 36.0 * s;
        let sd = 24.0 * s;
        selo(list, micro_bold, lx, ly + (micro.line_height - sd) * 0.5, sd, ponto, tinta);
        lx += sd + 10.0 * s;
        let g = format!("{}/{}", milhar(j.gs as u64), milhar(j.gs_total as u64));
        list.text(micro, lx, ly, &g, tinta);
        lx += micro.measure(&g) + 36.0 * s;
        if !j.plataforma.is_empty() {
            text(list, micro, lx, ly, &j.plataforma, fim - pct_w - lx - 30.0 * s, glass::letra(glass::SOFT, if foco { 1.0 } else { 0.0 }));
        } else if let Some(g) = t.estimado(j) {
            text(list, micro, lx.max(tx + 420.0 * s), ly, &format!("G estimado {}", milhar(g as u64)), fim - pct_w - lx - 30.0 * s, glass::letra(glass::SOFT, if foco { 1.0 } else { 0.0 }));
        }
        // A barra de progresso no pé da linha e a porcentagem grande à direita.
        let by = y + row_h - 26.0 * s;
        let bw = fim - tx - pct_w - 30.0 * s;
        if foco {
            glass::trilho(list, tx, by, bw, 6.0 * s, pct as f32 / 100.0, accent, 1.0);
        } else {
            glass::filamento(list, tx, by, bw, 6.0 * s, pct as f32 / 100.0);
        }
        list.text(big, fim - pct_w, y + row_h - 18.0 * s - big.line_height, &pct_txt, tinta);
    }
    if jogos.len() > cabem {
        let trilho = cabem as f32 * pitch - (pitch - row_h);
        let alto = (trilho * cabem as f32 / jogos.len() as f32).max(30.0 * s);
        let topo = y0 + (trilho - alto) * (sel as f32 / (jogos.len() - 1).max(1) as f32);
        list.rect(x + w - 8.0 * s, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
        list.rect(x + w - 8.0 * s, topo, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
    }
}

/// Um jogo aberto: o resumo à esquerda e a lista de conquistas à direita.
#[allow(clippy::too_many_arguments)]
fn conquistas(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, t: &Tela, j: &Jogo, x: f32, y0: f32, w: f32, h: f32, s: f32, ponto: &str) {
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let big = atlas.font(fonts.detail_value);

    // O resumo.
    let lw = 440.0 * s;
    // A capa não passa de metade da altura: embaixo dela vêm o nome e os números.
    // E deixa o lugar deles: na tela ultralarga a letra é maior que a altura pede, e o último
    // número caía em cima do rodapé.
    let texto_h = body.line_height * 2.0 + big.line_height + micro.line_height * 4.0 + 100.0 * s;
    let cd = (lw - 40.0 * s).min(h * 0.56).min(h - texto_h).max(120.0 * s);
    capa(list, x, y0, cd, t.slot(&j.imagem), 20.0 * s, crate::layout::cover_colors(&j.nome).0);
    let mut y = y0 + cd + 22.0 * s;
    let tw = lw - 40.0 * s;
    let mut linhas = 0;
    crate::social_screen::quebrar(body, &j.nome, tw, |l| {
        if linhas < 2 {
            list.text(body, x, y, l, glass::TEXT);
            y += body.line_height;
        }
        linhas += 1;
    });
    if !j.plataforma.is_empty() {
        list.text(micro, x, y, &j.plataforma, glass::SOFT);
        y += micro.line_height;
    }
    y += 14.0 * s;
    let pct = j.porcento();
    list.text(big, x, y, &format!("{pct}%"), glass::TEXT);
    y += big.line_height + 6.0 * s;
    glass::filamento(list, x, y, tw, 8.0 * s, pct as f32 / 100.0);
    y += 26.0 * s;
    trofeu(list, x, y + (micro.line_height - 22.0 * s) * 0.5, 22.0 * s, glass::TEXT);
    list.text(micro, x + 32.0 * s, y, &format!("{} de {} conquistas", j.obtidas, j.total), glass::TEXT);
    y += micro.line_height + 8.0 * s;
    selo(list, micro_bold, x, y + (micro.line_height - 22.0 * s) * 0.5, 22.0 * s, ponto, glass::TEXT);
    list.text(micro, x + 32.0 * s, y, &format!("{} de {}", milhar(j.gs as u64), milhar(j.gs_total as u64)), glass::TEXT);
    if let Some(g) = t.estimado(j) {
        y += micro.line_height + 8.0 * s;
        list.text(micro, x + 32.0 * s, y, &format!("G estimado {}", milhar(g as u64)), glass::TEXT);
        #[cfg(test)]
        SOBRA_DO_RESUMO.set(y0 + h - (y + micro.line_height));
    }

    // A lista.
    let rx = x + lw + 28.0 * s;
    let rw = w - lw - 28.0 * s;
    let lista = &j.conquistas;
    if lista.is_empty() {
        // (A de 360 também traz as que faltam: ver `perfil::lista_360`.)
        text(list, body, rx, y0 + 8.0 * s, "Baixando as conquistas deste jogo...", rw, glass::SOFT);
        return;
    }
    let row_h = 100.0 * s;
    let pitch = 110.0 * s;
    let cabem = ((h + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let sel = t.sel_conquista.min(lista.len() - 1);
    let primeira = sel.saturating_sub(cabem.saturating_sub(2)).min(lista.len().saturating_sub(cabem));
    let lw2 = rw - 24.0 * s;
    for (pos, i) in (primeira..lista.len()).take(cabem).enumerate() {
        let c: &Conquista = &lista[i];
        let y = y0 + pos as f32 * pitch;
        list.alvo_agir(rx, y, lw2, row_h, |ui, i| ui.perfil.sel_conquista = i, i);
        let r = 20.0 * s;
        let e = if i == sel { 1.0 } else { 0.0 };
        glass::panel(list, rx, y, lw2, row_h, r, s);
        glass::lens(list, rx, y, lw2, row_h, r, e);
        let tinta = |cor: Color| glass::letra(cor, e);
        let d = row_h - 24.0 * s;
        let ox = rx + 12.0 * s;
        let slot = t.slot(&c.icone);
        if slot >= 0 {
            list.icon(ox, y + 12.0 * s, d, d, slot as u32, 14.0 * s);
            if !c.obtida {
                // A que falta: a arte apagada.
                list.rect(ox, y + 12.0 * s, d, d, alpha(glass::INK, 0.62), 14.0 * s);
            }
        } else {
            list.rect(ox, y + 12.0 * s, d, d, glass::CHAPA_ALTA, 14.0 * s);
            trofeu(list, ox + d * 0.3, y + 12.0 * s + d * 0.28, d * 0.44, if c.obtida { glass::TEXT } else { glass::FAINT });
        }
        let tx = ox + d + 22.0 * s;
        let dir = 250.0 * s;
        let max = lw2 - (tx - rx) - dir;
        let (nome, desc) = if c.secreta { ("Conquista secreta", "Continue jogando para descobrir.") } else { (c.nome.as_str(), c.descricao.as_str()) };
        text(list, body, tx, y + 14.0 * s, nome, max, tinta(if c.obtida { glass::TEXT } else { glass::SOFT }));
        text(list, micro, tx, y + 14.0 * s + body.line_height + 4.0 * s, desc, max, tinta(glass::SOFT));
        // À direita: o placar e a data (ou o cadeado).
        let fim = rx + lw2 - 26.0 * s;
        let g = c.gs.to_string();
        let sd = 24.0 * s;
        let gw = micro_bold.measure(&g);
        list.text(micro_bold, fim - gw, y + 18.0 * s, &g, tinta(glass::TEXT));
        selo(list, micro_bold, fim - gw - 10.0 * s - sd, y + 18.0 * s + (micro_bold.line_height - sd) * 0.5, sd, ponto, tinta(glass::TEXT));
        let segunda = if c.obtida {
            if c.data.is_empty() { "Obtida".to_owned() } else { format!("Obtida em {}", data_br(&c.data)) }
        } else if c.raridade >= 0.0 {
            format!("Bloqueada · {:.1}% têm", c.raridade)
        } else {
            "Bloqueada".to_owned()
        };
        let cor = if c.obtida { mix_color(theme.green, glass::WHITE, 0.3) } else { glass::FAINT };
        let sw = micro.measure(&segunda);
        list.text(micro, fim - sw, y + row_h - 18.0 * s - micro.line_height, &segunda, tinta(cor));
    }
    if lista.len() > cabem {
        let trilho = cabem as f32 * pitch - (pitch - row_h);
        let alto = (trilho * cabem as f32 / lista.len() as f32).max(30.0 * s);
        let topo = y0 + (trilho - alto) * (sel as f32 / (lista.len() - 1).max(1) as f32);
        list.rect(rx + rw - 8.0 * s, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
        list.rect(rx + rw - 8.0 * s, topo, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
    }
}

/// Milissegundos (UTC) → "Hoje, 14:32", "Ontem, 09:10" ou "05/11/2026, 14:32", no fuso deste PC.
pub(crate) fn quando_br(ms: u64) -> String {
    use windows::Win32::{Foundation::FILETIME, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    use windows::Win32::Foundation::SYSTEMTIME;
    if ms == 0 {
        return String::new();
    }
    let local_de = |ms: u64| -> Option<SYSTEMTIME> {
        let ticks = (ms / 1000).saturating_add(11_644_473_600).saturating_mul(10_000_000) + (ms % 1000) * 10_000;
        let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        unsafe { FileTimeToSystemTime(&file, &mut utc).ok()?; SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?; }
        Some(local)
    };
    let Some(l) = local_de(ms) else { return String::new() };
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let dia = |t: &SYSTEMTIME| (t.wYear, t.wMonth, t.wDay);
    let hora = format!("{:02}:{:02}", l.wHour, l.wMinute);
    match (local_de(agora), local_de(agora.saturating_sub(86_400_000))) {
        (Some(h), _) if dia(&h) == dia(&l) => format!("Hoje, {hora}"),
        (_, Some(o)) if dia(&o) == dia(&l) => format!("Ontem, {hora}"),
        _ => format!("{:02}/{:02}/{:04}, {hora}", l.wDay, l.wMonth, l.wYear),
    }
}

/// A aba Recentes: as conquistas que o Tungsten viu desbloquear, a mais nova no alto, com o
/// jogo, a origem (Steam, Xbox, RetroAchievements...) e o dia e a hora.
#[allow(clippy::too_many_arguments)]
fn lista_recentes(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, t: &Tela, x: f32, y0: f32, w: f32, h: f32, s: f32) {
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let big = atlas.font(fonts.detail_value);
    let lista = &t.recentes;
    if lista.is_empty() {
        list.text(big, x, y0 + 24.0 * s, "Nenhuma conquista ainda", glass::TEXT);
        text(list, body, x, y0 + 24.0 * s + big.line_height + 10.0 * s, "As conquistas que você desbloquear jogando pelo Tungsten aparecem aqui, da mais nova para a mais antiga.", w, glass::SOFT);
        return;
    }
    let row_h = 104.0 * s;
    let pitch = 114.0 * s;
    let cabem = ((h + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let sel = t.sel[ABA_RECENTES].min(lista.len() - 1);
    let primeira = sel.saturating_sub(cabem.saturating_sub(2)).min(lista.len().saturating_sub(cabem));
    let lw = w - 24.0 * s;
    for (pos, i) in (primeira..lista.len()).take(cabem).enumerate() {
        let c = &lista[i];
        let y = y0 + pos as f32 * pitch;
        list.alvo_agir(x, y, lw, row_h, |ui, i| ui.perfil.sel[ABA_RECENTES] = i, i);
        let r = 20.0 * s;
        let e = if i == sel { 1.0 } else { 0.0 };
        glass::panel(list, x, y, lw, row_h, r, s);
        glass::lens(list, x, y, lw, row_h, r, e);
        let tinta = |cor: Color| glass::letra(cor, e);
        let d = row_h - 24.0 * s;
        let ox = x + 12.0 * s;
        let slot = t.slot(&c.icone);
        if slot >= 0 {
            list.icon(ox, y + 12.0 * s, d, d, slot as u32, 14.0 * s);
        } else {
            list.rect(ox, y + 12.0 * s, d, d, glass::CHAPA_ALTA, 14.0 * s);
            trofeu(list, ox + d * 0.3, y + 12.0 * s + d * 0.28, d * 0.44, glass::TEXT);
        }
        let tx = ox + d + 22.0 * s;
        let dir = 300.0 * s;
        let max = lw - (tx - x) - dir;
        text(list, body, tx, y + 12.0 * s, &c.titulo, max, tinta(glass::TEXT));
        let jogo = match (c.jogo.is_empty(), c.origem.is_empty()) {
            (false, false) => format!("{}  ·  {}", c.jogo, c.origem),
            (false, true) => c.jogo.clone(),
            (true, false) => c.origem.clone(),
            (true, true) => String::new(),
        };
        let ly = y + 12.0 * s + body.line_height + 2.0 * s;
        text(list, micro_bold, tx, ly, &jogo, max, tinta(mix_color(theme.green, glass::WHITE, 0.3)));
        if !c.descricao.is_empty() {
            text(list, micro, tx, ly + micro_bold.line_height + 2.0 * s, &c.descricao, max, tinta(glass::SOFT));
        }
        // À direita: o placar (quando tem) e o dia e a hora do desbloqueio.
        let fim = x + lw - 26.0 * s;
        if c.gamerscore > 0 {
            let g = c.gamerscore.to_string();
            let sd = 24.0 * s;
            let gw = micro_bold.measure(&g);
            list.text(micro_bold, fim - gw, y + 18.0 * s, &g, tinta(glass::TEXT));
            selo(list, micro_bold, fim - gw - 10.0 * s - sd, y + 18.0 * s + (micro_bold.line_height - sd) * 0.5, sd, "G", tinta(glass::TEXT));
        }
        let quando = quando_br(c.quando);
        let qw = micro.measure(&quando);
        list.text(micro, fim - qw, y + row_h - 18.0 * s - micro.line_height, &quando, tinta(glass::SOFT));
    }
    if lista.len() > cabem {
        let trilho = cabem as f32 * pitch - (pitch - row_h);
        let alto = (trilho * cabem as f32 / lista.len() as f32).max(30.0 * s);
        let topo = y0 + (trilho - alto) * (sel as f32 / (lista.len() - 1).max(1) as f32);
        list.rect(x + w - 8.0 * s, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
        list.rect(x + w - 8.0 * s, topo, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tela() -> Tela {
        let jogo = |id: u64, n: usize| Jogo { title_id: id, total: n as u32, conquistas: (0..n).map(|_| Conquista::default()).collect(), ..Default::default() };
        let mut sem_lista = jogo(3, 0);
        sem_lista.total = 10;
        Tela {
            dados: Some(Arc::new(Perfil { jogos: vec![jogo(1, 30), jogo(2, 5), sem_lista], retro: vec![jogo(9, 4)], ..Default::default() })),
            ..Default::default()
        }
    }

    #[test]
    fn aba_recentes_navega_e_guarda_o_foco() {
        use crate::celular::Recente;
        let r = |chave: &str, quando: u64| Recente { chave: chave.into(), titulo: chave.into(), quando, icone: format!("http://{chave}"), ..Default::default() };
        let mut t = tela();
        assert!(t.precisa_recentes(1));
        t.trocar_recentes(vec![r("c", 3), r("b", 2), r("a", 1)], 1);
        assert!(!t.precisa_recentes(1));
        // LB volta da Xbox direto para a Recentes (as três abas giram).
        t.entrada(Entrada { tab_prev: true, ..Default::default() });
        assert_eq!(t.aba, ABA_RECENTES);
        assert!(t.jogos().is_empty());
        assert_eq!(t.entrada(Entrada { down: 1, ..Default::default() }), Pedido::Nada);
        assert_eq!(t.entrada(Entrada { accept: true, ..Default::default() }), Pedido::Nada);
        assert!(t.jogo.is_none(), "A não abre nada na Recentes");
        assert_eq!(t.artes_visiveis().first().map(String::as_str), Some("http://c"));
        // Uma nova chega no topo: o foco continua na "b".
        t.trocar_recentes(vec![r("d", 4), r("c", 3), r("b", 2), r("a", 1)], 2);
        assert_eq!(t.recentes[t.sel[ABA_RECENTES]].chave, "b");
        // X relê o arquivo em vez de baixar o perfil do Xbox.
        assert_eq!(t.entrada(Entrada { atualizar: true, ..Default::default() }), Pedido::Nada);
        assert!(t.precisa_recentes(2));
        t.entrada(Entrada { down: 99, ..Default::default() });
        assert_eq!(t.sel[ABA_RECENTES], 3, "para na última");
        t.entrada(Entrada { tab_next: true, ..Default::default() });
        assert_eq!(t.aba, 0);
        assert_eq!(t.entrada(Entrada { back: true, ..Default::default() }), Pedido::Sair);
    }

    #[test]
    fn quando_mostra_hoje_ou_a_data() {
        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        assert!(quando_br(agora).starts_with("Hoje, "), "{}", quando_br(agora));
        let velho = quando_br(1_700_000_000_000); // novembro de 2023
        assert!(velho.contains("/11/2023, "), "{velho}");
        assert_eq!(quando_br(0), "");
    }

    #[test]
    fn navega_abre_e_volta() {
        let mut t = tela();
        assert_eq!(t.entrada(Entrada { down: 9, ..Default::default() }), Pedido::Nada);
        assert_eq!(t.sel[0], 2, "para no último");
        // Jogo sem lista: abrir pede a lista uma vez só.
        assert_eq!(t.entrada(Entrada { accept: true, ..Default::default() }), Pedido::Lista { title_id: 3, x360: false });
        t.entrada(Entrada { back: true, ..Default::default() });
        assert_eq!(t.entrada(Entrada { accept: true, ..Default::default() }), Pedido::Nada);
        t.entrada(Entrada { back: true, ..Default::default() });
        assert!(t.jogo.is_none());
        t.entrada(Entrada { up: 9, accept: true, ..Default::default() });
        assert_eq!(t.jogo, Some(0));
        t.entrada(Entrada { right: 1, down: 1, ..Default::default() });
        assert_eq!(t.sel_conquista, 9, "direita pula uma tela");
        assert_eq!(t.entrada(Entrada { back: true, ..Default::default() }), Pedido::Nada);
        assert_eq!(t.entrada(Entrada { back: true, ..Default::default() }), Pedido::Sair);
    }

    #[test]
    fn a_lista_que_nao_veio_e_pedida_de_novo() {
        let mut t = tela();
        let pedida = Pedido::Lista { title_id: 3, x360: false };
        assert_eq!(t.entrada(Entrada { down: 9, ..Default::default() }), Pedido::Nada);
        assert_eq!(t.entrada(Entrada { accept: true, ..Default::default() }), pedida);
        t.entrada(Entrada { back: true, ..Default::default() });
        t.entrada(Entrada { atualizar: true, ..Default::default() });
        assert_eq!(t.entrada(Entrada { accept: true, ..Default::default() }), pedida, "depois de atualizar");
        t.abrir((Screen::Console, crate::console_model::Page::Home));
        assert_eq!(t.entrada(Entrada { accept: true, ..Default::default() }), pedida, "ao abrir a tela de novo");
    }

    #[test]
    fn abas_trocam_e_guardam_a_posicao() {
        let mut t = tela();
        t.entrada(Entrada { down: 1, ..Default::default() });
        t.entrada(Entrada { tab_next: true, ..Default::default() });
        assert_eq!((t.aba, t.jogos().len()), (1, 1));
        t.entrada(Entrada { tab_prev: true, ..Default::default() });
        assert_eq!(t.sel[0], 1);
        assert_eq!(t.entrada(Entrada { atualizar: true, ..Default::default() }), Pedido::Atualizar);
    }

    #[test]
    fn dados_novos_mantem_o_jogo_aberto() {
        let mut t = tela();
        t.entrada(Entrada { down: 1, accept: true, ..Default::default() });
        assert_eq!(t.jogo_aberto().map(|j| j.title_id), Some(2));
        // O download novo reordena: o 2 (jogado agora) sobe para o topo.
        let mut novo = (**t.dados.as_ref().unwrap()).clone();
        novo.jogos.rotate_right(2);
        t.trocar_dados(Some(Arc::new(novo)));
        assert_eq!(t.jogo_aberto().map(|j| j.title_id), Some(2), "continua o mesmo jogo");
        assert_eq!(t.jogos()[t.sel[0]].title_id, 2, "e o foco também");
        // O jogo saiu do perfil: a lista dele fecha.
        t.trocar_dados(Some(Arc::new(Perfil::default())));
        assert!(t.jogo.is_none());
    }

    #[test]
    fn numeros_e_datas() {
        assert_eq!(milhar(485899), "485.899");
        assert_eq!(milhar(1173), "1.173");
        assert_eq!(milhar(12), "12");
        assert_eq!(data_br("2025-03-14"), "14/03/2025");
    }

    /// Um desenho grosseiro sem placa de vídeo, para olhar a posição dos textos: só os
    /// retângulos e as letras, num PPM na pasta de `VITRINE_DESENHO`.
    fn desenhar_no_processador(nome: &str, quads: &[crate::layout::Quad], atlas: &Atlas, w: usize, h: usize) {
        use crate::layout::mode;
        let Some(pasta) = std::env::var_os("VITRINE_DESENHO") else { return };
        let mut px = vec![[0.07f32, 0.07, 0.08]; w * h];
        for q in quads {
            let modo = q.params[2] % mode::CLIP_GRID;
            if ![mode::SOLID, mode::GLYPH, mode::GLASS, mode::ICON].contains(&modo) { continue; }
            let [x, y, qw, qh] = q.rect;
            for py in y.max(0.0) as usize..((y + qh).max(0.0) as usize).min(h) {
                for pxx in x.max(0.0) as usize..((x + qw).max(0.0) as usize).min(w) {
                    let mut a = q.fill[3];
                    if modo == mode::GLYPH {
                        let u = q.uv[0] + (pxx as f32 + 0.5 - x) / qw * (q.uv[2] - q.uv[0]);
                        let v = q.uv[1] + (py as f32 + 0.5 - y) / qh * (q.uv[3] - q.uv[1]);
                        let (ax, ay) = ((u * atlas.side as f32) as usize, (v * atlas.altura as f32) as usize);
                        a *= atlas.coverage.get(ay * atlas.side as usize + ax).copied().unwrap_or(0) as f32 / 255.0;
                    }
                    let d = &mut px[py * w + pxx];
                    for c in 0..3 { d[c] = d[c] * (1.0 - a) + q.fill[c] * a; }
                }
            }
        }
        let mut saida = format!("P6 {w} {h} 255\n").into_bytes();
        saida.extend(px.iter().flatten().map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
        std::fs::write(std::path::Path::new(&pasta).join(format!("{nome}.ppm")), saida).unwrap();
    }

    #[test]
    fn o_g_estimado_cabe_na_tela() {
        for (width, height) in [(1280.0f32, 720.0f32), (1920.0, 1080.0), (3840.0, 2160.0), (3440.0, 1440.0)] {
            let (atlas, fonts) = crate::build_atlas_tela(width, height).unwrap();
            let conquista = |i: u32| Conquista {
                id: i.to_string(), nome: format!("Conquista {i} com um nome comprido o bastante para encostar na direita {}", "e mais um pouco ".repeat(5)),
                descricao: "Uma descrição também comprida, para ver se a elipse chega antes dos números da direita. ".repeat(3),
                obtida: i < 3, data: "2025-03-14".into(), gs: 100, raridade: [0.07, 100.0, 12.34][i as usize % 3], ..Default::default()
            };
            let jogo = |id: u64| Jogo {
                title_id: id, nome: "Um jogo de nome comprido: Edição Definitiva do Ano Remasterizada".into(),
                obtidas: 3, total: 164, gs: 1_300, gs_total: 13_000, conquistas: (0..20).map(conquista).collect(), ..Default::default()
            };
            let mut ui = UiState { screen: Screen::Perfil, ..Default::default() };
            ui.perfil.dados = Some(Arc::new(Perfil { jogos: (1..9).map(jogo).collect(), baixado_em: "21/12/2026 14:02".into(), ..Default::default() }));
            ui.perfil.estimados = Arc::new((1..1_177).map(|id| (id, 8_765)).collect());
            // Os números de uma conta grande, para o topo.
            ui.perfil.dados = ui.perfil.dados.take().map(|p| { let mut p = (*p).clone(); p.gamerscore = "485899".into(); p.jogos[7].obtidas = 23_456;
                let curto = Jogo { total: 1, obtidas: 1, gs: 400, conquistas: Vec::new(), ..p.jogos[0].clone() };
                p.jogos.extend((9..1_177).map(|id| Jogo { title_id: id, ..curto.clone() })); Arc::new(p) });
            let theme = Theme::tungsten();
            let mut quads = vec![crate::layout::Quad::default(); 16_384];
            for aberto in [None, Some(0)] {
                ui.perfil.jogo = aberto;
                let mut list = QuadList::new(&mut quads);
                draw(&mut list, &theme, &atlas, &fonts, &ui, width, height);
                assert_eq!(list.dropped(), 0);
                assert!(SOBRA_DO_RESUMO.get() >= 0.0, "{width}: os números do jogo entram no rodapé");
                desenhar_no_processador(&format!("perfil-{width}-{}", aberto.is_some()), list.as_slice(), &atlas, width as usize, height as usize);
                // Nenhuma letra no rodapé nem fora da tela.
                for q in list.as_slice().iter().filter(|q| q.params[2] == crate::layout::mode::GLYPH) {
                    let [x, y, w, h] = q.rect;
                    assert!(x >= -0.1 && y >= -0.1 && x + w <= width + 0.1 && y + h <= height + 0.1, "{width}: {:?}", q.rect);
                }
            }
            // A ficha do jogo: o G estimado embaixo do gamerscore.
            ui.achievements = (0..30).map(|i| crate::layout::AchievementRow { name: format!("Conquista {i}"), description: "O que foi preciso fazer".into(), unlocked: i < 9, gamerscore: 30, icon: -1, raridade: Some(3.0 + i as f32), ..Default::default() }).collect();
            let s = width / 1920.0;
            let mut list = QuadList::new(&mut quads);
            crate::layout::detail_achievements(&mut list, &theme, &atlas, &fonts, &ui, true, 96.0 * s, 560.0 * s, width - 192.0 * s, 400.0 * s, glass::TEXT, s);
            assert_eq!(list.dropped(), 0);
            desenhar_no_processador(&format!("ficha-{width}"), list.as_slice(), &atlas, width as usize, height as usize);
        }
    }
}
