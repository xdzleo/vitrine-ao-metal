//! Console surfaces use the existing resident BC7 atlas and DX12 instance list.
//! No image decode, system calls, collection allocation or background grid here.
use crate::{
    console_model::{Page, PowerAction},
    layout::{Fonts, Quad, QuadList, UiState},
    library::{Library, Source},
    listas::Prateleira,
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font},
    glass,
    motion,
    theme::{alpha, Color, Theme},
};

/// Quantas capas a prateleira da Home guarda, no tema que mostra mais.
pub const PRATELEIRA: usize = crate::ps5ish::VAGAS;
/// Quantas cabem na prateleira da Tungsten.
pub(crate) const CAPAS: usize = 8;

/// Quantas a dash de agora mostra.
fn vagas(ui: &UiState) -> usize {
    match ui.tema {
        crate::temas::Tema::Ps5ish => PRATELEIRA,
        crate::temas::Tema::Xbox => crate::xboxish::VAGAS,
        crate::temas::Tema::Xbox360 | crate::temas::Tema::Blades => crate::x360::VAGAS,
        crate::temas::Tema::Tungsten => CAPAS,
    }
}

pub fn refresh_home(ui: &mut UiState, lib: &Library, order: &[u32]) {
    ui.home_games.fill(u32::MAX);
    ui.home_count = 0;
    ui.home_installed = 0;
    ui.home_lista = ui.prateleira;
    let active = (!ui.running_target.is_empty())
        .then(|| {
            (0..lib.len())
                .find(|&i| lib.source[i] != Source::Catalogue && lib.target(i) == ui.running_target)
        })
        .flatten();
    ui.home_running = active.map_or(u32::MAX, |i| i as u32);
    // No tema Xbox a fileira é sempre a dos recentes: as outras listas são os grupos embaixo.
    let recentes = ui.prateleira == Prateleira::Recentes || ui.tema == crate::temas::Tema::Xbox;
    ui.xbox_grupos = if matches!(ui.tema, crate::temas::Tema::Xbox | crate::temas::Tema::Ps5ish) { crate::xboxish::montar_grupos(ui, lib) } else { Vec::new() };
    if ui.tema == crate::temas::Tema::Xbox { crate::xboxish::montar_loja(ui, lib); crate::xboxish::contar_biblioteca(ui, lib); }
    // No 360, as listas da faixa de jogos; o foco segue o jogo onde ele estiver.
    ui.ps5.loja_em_destaque = crate::ps5_inicio::destaque_da_loja(ui, Some(lib));
    ui.x360_listas = if ui.tema.do_360() { crate::x360::montar_listas(lib, order) } else { Vec::new() };
    if ui.tema.do_360() { crate::dash360::chegar(ui); }
    if let Some(i) = active.filter(|_| recentes) {
        ui.home_games[0] = i as u32;
        ui.home_count = 1;
    }
    let vagas = vagas(ui);
    // Inserção em vagas fixas: a ordem recente sai sem alocar uma segunda biblioteca.
    let pinned=ui.home_count;
    for &i in order {
        let index=i as usize;
        if lib.source[index]==Source::Catalogue||lib.target(index).is_empty(){continue;}
        ui.home_installed+=1;
        if !recentes||Some(index)==active{continue;}
        let mut at=pinned;
        while at<ui.home_count && lib.last_played[ui.home_games[at] as usize]>=lib.last_played[index]{at+=1;}
        if at>=vagas{continue;}
        let end=ui.home_count.min(vagas-1);
        for slot in (at+1..=end).rev(){ui.home_games[slot]=ui.home_games[slot-1];}
        ui.home_games[at]=i;ui.home_count=(ui.home_count+1).min(vagas);
    }
    if !recentes {
        for id in lista_da(ui, lib, ui.prateleira, vagas) {
            ui.home_games[ui.home_count] = id;
            ui.home_count += 1;
        }
    }
    if ui.console.row == 2 {
        ui.console.selected = ui.console.selected.min(ui.home_count.saturating_sub(1));
    }
    if ui.home_count == 0 { ui.console.cheia = false; }
}

/// Os primeiros `cabem` jogos de uma lista, na ordem dela. O jogo que a pessoa tem
/// vale mais que o mesmo jogo no catálogo; o que não está em nenhum dos dois não aparece.
pub(crate) fn lista_da(ui: &UiState, lib: &Library, qual: Prateleira, cabem: usize) -> Vec<u32> {
    let listas = ui.listas.clone();
    let lugar: std::collections::HashMap<u32, usize> =
        listas.da_prateleira(qual).iter().enumerate().rev().map(|(n, a)| (*a, n)).collect();
    if lugar.is_empty() { return Vec::new(); }
    let mut achados = vec![u32::MAX; listas.da_prateleira(qual).len()];
    for i in 0..lib.len() {
        if lib.appid[i] == 0 || lib.target(i).is_empty() { continue; }
        let Some(&n) = lugar.get(&lib.appid[i]) else { continue };
        let do_catalogo = lib.source[i] == Source::Catalogue;
        // Sem capa, o cartão do catálogo não diz nada do sofá.
        if do_catalogo && lib.cover_key(i).is_empty() { continue; }
        let antes = achados[n];
        if antes == u32::MAX || (!do_catalogo && lib.source[antes as usize] == Source::Catalogue) { achados[n] = i as u32; }
    }
    achados.into_iter().filter(|&i| i != u32::MAX).take(cabem).collect()
}

/// LT e RT (ou o clique no nome): a prateleira mostra outra lista, do começo.
pub fn trocar_prateleira(ui: &mut UiState, lib: &Library, order: &[u32], qual: Prateleira) {
    ui.prateleira = qual;
    refresh_home(ui, lib, order);
    ui.console.pick = 0;
    if ui.console.row == 2 {
        ui.console.selected = 0;
        // Lista vazia: o foco não fica numa capa que não existe.
        if ui.home_count == 0 { ui.console.row = 1; }
    }
}

/// LB e RB: a capa ao lado, com a arte na tela inteira. Depois da última capa vem a
/// primeira da lista seguinte, pulando as vazias.
pub fn passar_capa(ui: &mut UiState, lib: &Library, order: &[u32], lado: i8) {
    let atual = if ui.console.row == 2 { ui.console.selected } else { ui.console.pick }.min(ui.home_count.saturating_sub(1));
    let alvo = atual as i32 + lado.signum() as i32;
    let slot = if (0..ui.home_count as i32).contains(&alvo) {
        alvo as usize
    } else {
        for _ in Prateleira::TODAS {
            let vizinha = ui.prateleira.andar(lado.signum() as i32);
            trocar_prateleira(ui, lib, order, vizinha);
            if ui.home_count > 0 { break; }
        }
        if lado > 0 { 0 } else { ui.home_count.saturating_sub(1) }
    };
    ui.console.cheia = ui.home_count > 0;
    if ui.console.cheia {
        ui.console.row = 2;
        ui.console.selected = slot;
        ui.console.pick = slot;
    }
}

// Ellipsis drawn separately keeps the UTF-8 prefix borrowed, even for long names.
pub(crate) fn text(list: &mut QuadList, font: &Font, x: f32, y: f32, value: &str, max: f32, color: Color) {
    if font.measure(value) <= max {
        list.text(font, x, y, value, color);
        return;
    }
    let mut end = 0;
    let mut width = 0.;
    let ellipsis = font.glyph('…').advance;
    for (i, c) in value.char_indices() {
        let step = font.glyph(c).advance;
        if width + step + ellipsis > max {
            break;
        }
        width += step;
        end = i + c.len_utf8();
    }
    list.text(font, x, y, &value[..end], color);
    list.text(font, x + width, y, "…", color);
}
/// Um botão: chapa em repouso, incandescente com o foco. O texto fica no meio.
/// As confirmações do painel do sistema usam o mesmo, para nada destoar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn button(
    list: &mut QuadList,
    f: &Font,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    selected: bool,
    enabled: bool,
) {
    let calor = if selected { 1.0 } else { 0.0 };
    list.rect(x, y, w, h, glass::CHAPA_ALTA, h);
    glass::lens(list, x, y, w, h, h, calor);
    let room = w - h * 0.6;
    let lw = f.measure(label).min(room);
    text(list, f, x + (w - lw) * 0.5, y + (h - f.line_height) * 0.5, label, room + 1.0,
        glass::letra(if enabled { glass::TEXT } else { glass::FAINT }, calor));
}

/// Escreve num espaço da pilha: a Home é desenhada a cada quadro e não aloca por número.
pub(crate) fn escrito<'a>(buf: &'a mut [u8], args: std::fmt::Arguments) -> &'a str {
    use std::io::Write;
    let mut c = std::io::Cursor::new(&mut buf[..]);
    let _ = c.write_fmt(args);
    let n = c.position() as usize;
    std::str::from_utf8(&buf[..n]).unwrap_or("")
}

/* ---------------- troca de aplicativo ---------------- */

/// Um cartão da troca de aplicativo, já no lugar: `topo` é a faixa de cima (ícone e
/// nome), `k` o tamanho dele (1 o do meio, menor nos vizinhos) e `perto` 1 no meio e 0
/// a partir do vizinho.
pub struct Cartao {
    pub i: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub topo: f32,
    pub k: f32,
    pub perto: f32,
}
impl Cartao {
    /// Onde a imagem da janela fica. NADA da Vitrine é desenhado aqui dentro: a imagem
    /// ao vivo do Windows é composta por cima e esconderia.
    pub fn previa(&self, scale: f32) -> [f32; 4] {
        let m = 8. * scale * self.k;
        [self.x + m, self.y + self.topo, self.w - m * 2., self.h - self.topo - m]
    }
}

/// Os cartões que aparecem na tela, com o foco (animado) em `pos`. O do meio é grande;
/// os vizinhos, menores dos lados, como no modo Xbox do Windows.
pub fn cartoes(w: f32, h: f32, n: usize, pos: f32) -> Vec<Cartao> {
    let scale = (w / 1920.).min(h / 1080.);
    let (big_w, big_h, gap, small) = (1000. * scale, 600. * scale, 64. * scale, 0.6);
    let primeiro = big_w * 0.5 + gap + big_w * small * 0.5;
    let depois = big_w * small + gap;
    let mut lista = Vec::new();
    for i in 0..n {
        let d = i as f32 - pos;
        let a = d.abs();
        let perto = 1. - a.min(1.);
        let k = small + (1. - small) * perto;
        let longe = if a <= 1. { a * primeiro } else { primeiro + (a - 1.) * depois };
        let (cw, ch) = (big_w * k, big_h * k);
        let cx = w * 0.5 + longe * d.signum();
        if cx + cw * 0.5 < 0. || cx - cw * 0.5 > w {
            continue;
        }
        lista.push(Cartao { i, x: cx - cw * 0.5, y: h * 0.5 + 10. * scale - ch * 0.5, w: cw, h: ch, topo: 58. * scale * k, k, perto });
    }
    lista
}

/// Onde cada janela da troca de aplicativo aparece ao vivo, e com que opacidade:
/// (janela, retângulo, opacidade), para `alternar::Miniaturas::mostrar`.
pub fn previas(ui: &UiState, w: f32, h: f32) -> Vec<(usize, [f32; 4], f32)> {
    if ui.tema == crate::temas::Tema::Xbox { return crate::xboxish::previas(ui, w, h); }
    let scale = (w / 1920.).min(h / 1080.);
    let pos = foco_da_troca(ui);
    let entra = ui.motion.console_in.ease(motion::STAGGER, motion::SECTION_IN);
    cartoes(w, h, ui.janelas.len() + 1, pos)
        .into_iter()
        .filter(|c| c.i > 0)
        .filter_map(|c| {
            let janela = ui.janelas.get(c.i - 1)?;
            Some((janela.hwnd, c.previa(scale), entra * (0.55 + 0.45 * c.perto)))
        })
        .collect()
}

/// Onde o carrossel está (animado): o cartão em foco, ou, na barra de baixo, o cartão
/// de onde a pessoa desceu. O desenho e as imagens ao vivo usam a mesma conta.
pub(crate) fn foco_da_troca(ui: &UiState) -> f32 {
    let c = &ui.console;
    let foco = if c.row == 1 { c.pick } else { c.selected }.min(ui.janelas.len());
    ui.motion.list.get(foco as f32)
}

/// O logo da Tungsten (a arte do console), ou uma chapa quando não há arte.
pub(crate) fn logo(list: &mut QuadList, ui: &UiState, x: f32, y: f32, d: f32) {
    if ui.console_art {
        list.push(Quad { rect: [x, y, d, d], fill: [1.; 4], params: [d * 0.2, 0., 8., 0.], uv: [0., 0., 1., 1.], ..Default::default() });
    } else {
        glass::orb(list, x, y, d);
    }
}

/// O ícone do cartão `i` (0 é a Tungsten): o do programa, ou a inicial do título.
fn icone_do(list: &mut QuadList, ui: &UiState, f: &Font, i: usize, x: f32, y: f32, d: f32) {
    if i == 0 {
        return logo(list, ui, x, y, d);
    }
    let Some(j) = ui.janelas.get(i - 1) else { return };
    if j.slot >= 0 {
        list.icon(x, y, d, d, j.slot as u32, d * 0.18);
        return;
    }
    glass::orb(list, x, y, d);
    let letra: String = j.titulo.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let lw = f.measure(&letra);
    list.text(f, x + (d - lw) * 0.5, y + (d - f.line_height) * 0.5, &letra, glass::TEXT);
}

fn alternar(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let scale = (w / 1920.).min(h / 1080.);
    let s = |x: f32| x * scale;
    let body = atlas.font(fonts.sub);
    let forte = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let title = atlas.font(fonts.detail_title);
    let m = &ui.motion;
    let n = ui.janelas.len() + 1;
    let barra = ui.console.row == 1;
    let pos = foco_da_troca(ui);
    let entra = |k: usize| m.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);

    glass::backdrop(list, w, h);

    /* ---- o alto: os ícones de todos, entre o LB e o RB, e o relógio ---- */
    let at = list.mark();
    let (d, pitch) = (s(50.), s(70.));
    let largura = pitch * n as f32 - (pitch - d);
    let mut ix = (w - largura) * 0.5;
    let iy = s(34.);
    // O filamento anda por baixo do ícone do cartão do meio.
    list.rect(ix + pos * pitch, iy + d + s(10.), d, s(4.), if barra { glass::FAINT } else { glass::BRASA }, s(2.));
    // A largura do glifo do LB (o do RB é igual): a legenda fica colada nos ícones.
    let lb = small.line_height * 1.6;
    list.prompt(small, ui, ix - s(26.) - lb, iy + (d - small.line_height) * 0.5, "[LB]", glass::SOFT);
    for i in 0..n {
        let fundo = s(10.);
        list.alvo_foco(ix - fundo, iy - fundo, d + fundo * 2., d + fundo * 2., !barra && ui.console.selected == i, |ui, i| { ui.console.row = 0; ui.console.selected = i; }, i);
        icone_do(list, ui, body, i, ix, iy, d);
        ix += pitch;
    }
    list.prompt(small, ui, ix - (pitch - d) + s(26.), iy + (d - small.line_height) * 0.5, "[RB]", glass::SOFT);
    let relogio_w = body.measure(&ui.console_clock);
    list.text_centered_y(body, w - s(80.) - relogio_w, iy, d, &ui.console_clock, glass::TEXT);
    let bat = bateria_w(body, ui, scale, 1.);
    if bat > 0. {
        bateria(list, t, body, ui, w - s(80.) - relogio_w - s(28.) - bat, iy, d, scale, 1., glass::TEXT, 0.);
    }
    let p = entra(0);
    list.shift_fade(at, 0., -(1. - p) * s(20.), p);

    /* ---- os cartões ---- */
    let at = list.mark();
    let cartoes = cartoes(w, h, n, pos);
    // Os de longe primeiro: o do meio fica por cima de tudo.
    let mut ordem: Vec<&Cartao> = cartoes.iter().collect();
    ordem.sort_by(|a, b| a.perto.total_cmp(&b.perto));
    for c in ordem {
        let r = s(10.);
        let borda = s(5.);
        if !barra && c.perto > 0.01 {
            list.rect(c.x - borda, c.y - borda, c.w + borda * 2., c.h + borda * 2., alpha(glass::BRASA, c.perto), r);
        }
        list.rect(c.x, c.y, c.w, c.h, glass::CHAPA_ALTA, r);
        list.alvo_foco(c.x, c.y, c.w, c.h, !barra && ui.console.selected == c.i, |ui, i| { ui.console.row = 0; ui.console.selected = i; }, c.i);
        // A faixa de cima: ícone e nome, como o "XBOX" do cartão do Windows.
        let id = c.topo * 0.62;
        icone_do(list, ui, small, c.i, c.x + s(18.) * c.k, c.y + (c.topo - id) * 0.5 + s(3.) * c.k, id);
        let nome = if c.i == 0 { "Matrix" } else { ui.janelas.get(c.i - 1).map_or("", |j| j.titulo.as_str()) };
        let fonte = if c.k > 0.8 { forte } else { small };
        text(list, fonte, c.x + s(18.) * c.k + id + s(14.) * c.k, c.y + (c.topo - fonte.line_height) * 0.5 + s(3.) * c.k, nome, c.w - id - s(60.) * c.k, glass::TEXT);
        // Por baixo da imagem ao vivo: o ícone grande, que aparece se o Windows não der imagem.
        let [px, py, pw, ph] = c.previa(scale);
        list.rect(px, py, pw, ph, glass::INK, r * 0.6);
        if c.i == 0 {
            let big = s(150.) * c.k;
            logo(list, ui, px + (pw - big) * 0.5, py + ph * 0.42 - big * 0.5, big);
            let rotulo = if ui.running_name.is_empty() { "Voltar para o Matrix" } else { ui.running_name.as_str() };
            let rw = fonte.measure(rotulo).min(pw - s(40.));
            text(list, fonte, px + (pw - rw) * 0.5, py + ph * 0.42 + big * 0.5 + s(24.) * c.k, rotulo, pw - s(40.), glass::SOFT);
        } else {
            let big = s(130.) * c.k;
            icone_do(list, ui, title, c.i, px + (pw - big) * 0.5, py + (ph - big) * 0.5, big);
        }
        if c.perto < 1. {
            list.rect(c.x, c.y, c.w, c.h, alpha(glass::INK, 0.45 * (1. - c.perto)), r);
        }
    }
    // Embaixo do cartão do meio: o que os botões fazem nele.
    let fy = h * 0.5 + s(10.) + s(300.) + s(26.);
    let mut px = (w - s(1000.)) * 0.5 + s(6.);
    px += list.prompt(body, ui, px, fy, "[A] Selecionar", glass::TEXT) + s(36.);
    if !barra && ui.console.selected > 0 {
        list.prompt(body, ui, px, fy, "[X] Fechar", glass::TEXT);
    }
    if n == 1 {
        let aviso = "Nenhum outro aplicativo aberto";
        list.text(small, (w - small.measure(aviso)) * 0.5, fy + s(56.), aviso, glass::FAINT);
    }
    let p = entra(1);
    list.shift_fade(at, 0., (1. - p) * s(30.), p);

    /* ---- a barra de baixo: Tungsten e a área de trabalho ---- */
    let at = list.mark();
    let (bh, by) = (s(60.), h - s(34.) - s(60.));
    let rotulos = crate::console_model::BARRA_DA_TROCA;
    let larguras: Vec<f32> = rotulos.iter().map(|r| s(48.) + s(14.) + body.measure(r) + s(36.)).collect();
    let mut bx = (w - larguras.iter().sum::<f32>() - s(12.)) * 0.5;
    for (i, rotulo) in rotulos.iter().enumerate() {
        let bw = larguras[i];
        let focado = barra && ui.console.selected == i;
        let calor = if focado { 1. } else { 0. };
        list.rect(bx, by, bw, bh, glass::CHAPA, bh);
        glass::lens(list, bx, by, bw, bh, bh, calor);
        list.alvo_foco(bx, by, bw, bh, focado, |ui, i| { ui.console.row = 1; ui.console.selected = i; }, i);
        let ic = s(30.);
        if i == 0 {
            logo(list, ui, bx + s(18.), by + (bh - ic) * 0.5, ic);
        } else {
            let icons = atlas.font(fonts.system_icons);
            let glifo = match i {
                1 => icon::MONITOR,
                crate::console_model::NA_BARRA_TAREFAS => icon::SPEED,
                _ => icon::APPS,
            };
            symbol(list, icons, glifo, bx + s(18.), by + (bh - ic) * 0.5, ic, glass::letra(glass::TEXT, calor));
        }
        list.text_centered_y(body, bx + s(18.) + ic + s(14.), by, bh, rotulo, glass::letra(glass::TEXT, calor));
        bx += bw + s(12.);
    }
    let p = entra(2);
    list.shift_fade(at, 0., (1. - p) * s(20.), p);
}

/// O alto das telas do PC: o título, o resumo à direita e o relógio.
fn topo_do_pc(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, scale: f32, titulo: &str, resumo: &str) -> f32 {
    let s = |x: f32| x * scale;
    let title = atlas.font(fonts.detail_title);
    let body = atlas.font(fonts.sub);
    let x = s(80.);
    list.text(title, x, s(54.), titulo, glass::TEXT);
    let relogio_w = body.measure(&ui.console_clock);
    list.text_centered_y(body, w - s(80.) - relogio_w, s(54.), title.line_height, &ui.console_clock, glass::TEXT);
    let bat = bateria_w(body, ui, scale, 1.);
    if bat > 0. {
        bateria(list, t, body, ui, w - s(80.) - relogio_w - s(28.) - bat, s(54.), title.line_height, scale, 1., glass::TEXT, 0.);
    }
    let y = s(54.) + title.line_height + s(6.);
    text(list, body, x, y, resumo, w - s(160.), glass::SOFT);
    y + body.line_height + s(30.)
}

/// A janela de linhas que cabe na altura, com o foco a uma linha do pé enquanto dá.
fn janela_da_lista(n: usize, sel: usize, cabem: usize) -> std::ops::Range<usize> {
    let primeira = sel.saturating_sub(cabem.saturating_sub(2)).min(n.saturating_sub(cabem));
    primeira..(primeira + cabem).min(n)
}

/// A barra de rolagem à direita da lista.
fn rolagem(list: &mut QuadList, x: f32, y0: f32, alto: f32, n: usize, cabem: usize, sel: usize, s: f32) {
    if n <= cabem {
        return;
    }
    let pega = (alto * cabem as f32 / n as f32).max(30. * s);
    let topo = y0 + (alto - pega) * (sel as f32 / (n - 1).max(1) as f32);
    list.rect(x, y0, 4. * s, alto, alpha(glass::WHITE, 0.08), 2. * s);
    list.rect(x, topo, 4. * s, pega, alpha(glass::WHITE, 0.45), 2. * s);
}

/// O GERENCIADOR DE TAREFAS: cada programa numa linha, com o ícone, o nome, quantos processos,
/// a CPU e a memória; os aplicativos (com janela) primeiro, o mais pesado no alto. O A arma o
/// "Encerrar?" da linha e o segundo A encerra.
fn tarefas(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let scale = (w / 1920.).min(h / 1080.);
    let s = |x: f32| x * scale;
    let body = atlas.font(fonts.sub);
    let forte = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let big = atlas.font(fonts.detail_value);
    let pc = &ui.pc;
    let r = &pc.resumo;
    let entra = |k: usize| ui.motion.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    glass::backdrop(list, w, h);

    let at = list.mark();
    let resumo = if r.programas.is_empty() {
        "Lendo os programas abertos…".to_string()
    } else {
        format!("CPU {:.0}%   ·   Memória {} de {}   ·   {} processos", r.cpu, crate::painel_pc::memoria(r.memoria_usada), crate::painel_pc::memoria(r.memoria_total), r.quantos)
    };
    let y0 = topo_do_pc(list, t, atlas, fonts, ui, w, scale, "Gerenciador de tarefas", &resumo);
    // Os dois medidores, do PC inteiro.
    let (mx, mw) = (s(80.), s(360.));
    if r.memoria_total > 0 {
        glass::filamento(list, mx, y0 - s(18.), mw, s(6.), r.cpu / 100.);
        glass::filamento(list, mx + mw + s(40.), y0 - s(18.), mw, s(6.), r.memoria_usada as f32 / r.memoria_total as f32);
    }
    let p = entra(0);
    list.shift_fade(at, 0., -(1. - p) * s(20.), p);

    let at = list.mark();
    let x = s(80.);
    let lw = w - s(160.) - s(20.);
    let col_mem = x + lw - s(40.);
    let col_cpu = col_mem - s(260.);
    // Os nomes das colunas.
    let cy = y0 + s(8.);
    list.text(small, x + s(100.), cy, "Nome", glass::FAINT);
    list.text(small, col_cpu - small.measure("CPU"), cy, "CPU", glass::FAINT);
    list.text(small, col_mem - small.measure("Memória"), cy, "Memória", glass::FAINT);
    let ly = cy + small.line_height + s(14.);
    let pe = h - s(130.);
    let (row_h, pitch) = (s(84.), s(92.));
    let cabem = (((pe - ly) + (pitch - row_h)) / pitch).floor().max(1.) as usize;
    let n = r.programas.len();
    if n == 0 {
        list.text(big, x, ly + s(20.), if pc.carregando { "Um instante…" } else { "Nada para mostrar" }, glass::SOFT);
    }
    let sel = ui.console.selected.min(n.saturating_sub(1));
    let armado = ui.console.confirm_yes;
    for (pos, i) in janela_da_lista(n, sel, cabem).enumerate() {
        let g = &r.programas[i];
        let y = ly + pos as f32 * pitch;
        let foco = i == sel;
        let rr = s(18.);
        list.alvo_foco(x, y, lw, row_h, foco, |ui, i| { ui.console.selected = i; ui.console.confirm_yes = false; }, i);
        glass::panel(list, x, y, lw, row_h, rr, scale);
        if foco && armado {
            list.rect(x, y, lw, row_h, alpha(glass::DANGER, 0.22), rr);
        }
        glass::lens(list, x, y, lw, row_h, rr, if foco { 1. } else { 0. });
        let calor = if foco { 1. } else { 0. };
        let apagado = if g.protegido { 0.55 } else { 1. };
        let tinta = |c: Color| alpha(glass::letra(c, calor), apagado);
        // O ícone, ou a inicial.
        let d = row_h - s(28.);
        let (ix, iy) = (x + s(22.), y + s(14.));
        match pc.icones.get(&crate::painel_pc::chave_do_exe(&g.caminho)).copied().filter(|v| *v >= 0) {
            Some(slot) => list.icon(ix, iy, d, d, slot as u32, d * 0.18),
            None => {
                list.rect(ix, iy, d, d, glass::CHAPA_ALTA, d * 0.22);
                let letra: String = g.nome.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                list.text(forte, ix + (d - forte.measure(&letra)) * 0.5, iy + (d - forte.line_height) * 0.5, &letra, glass::SOFT);
            }
        }
        let tx = ix + d + s(22.);
        let max = col_cpu - s(160.) - tx;
        text(list, body, tx, y + s(10.), &g.nome, max, tinta(glass::TEXT));
        let sub = if foco && armado {
            "Encerrar? Pode perder o que não foi salvo".to_string()
        } else {
            let mut sub = if g.app { if g.titulo.is_empty() { "Aplicativo".to_string() } else { g.titulo.clone() } } else { "Em segundo plano".to_string() };
            if g.pids.len() > 1 { sub = format!("{sub}  ·  {} processos", g.pids.len()); }
            if g.protegido { sub = format!("{sub}  ·  do sistema"); }
            sub
        };
        text(list, small, tx, y + s(10.) + body.line_height + s(2.), &sub, max, if foco && armado { glass::DANGER } else { tinta(glass::SOFT) });
        let cpu = format!("{:.1}%", g.cpu).replace('.', ",");
        let quente = if g.cpu >= 25. { glass::BRASA } else { glass::TEXT };
        list.text_centered_y(forte, col_cpu - forte.measure(&cpu), y, row_h, &cpu, tinta(quente));
        let mem = crate::painel_pc::memoria(g.memoria);
        list.text_centered_y(forte, col_mem - forte.measure(&mem), y, row_h, &mem, tinta(glass::TEXT));
    }
    rolagem(list, x + lw + s(12.), ly, cabem as f32 * pitch - (pitch - row_h), n, cabem, sel, scale);
    let p = entra(1);
    list.shift_fade(at, 0., (1. - p) * s(30.), p);

    // O pé: o que os botões fazem, e o resultado do último encerrar.
    let fy = h - s(80.);
    let protegido = r.programas.get(sel).is_some_and(|g| g.protegido);
    let dicas = if armado { "[A] Encerrar   [B] Cancelar" } else if protegido || n == 0 { "[DPAD] Andar   [B] Voltar" } else { "[A] Encerrar   [DPAD] Andar   [B] Voltar" };
    let mut px = x;
    px += list.prompt(body, ui, px, fy, dicas, glass::TEXT) + s(40.);
    if !pc.mensagem.is_empty() {
        text(list, small, px, fy + (body.line_height - small.line_height) * 0.5, &pc.mensagem, w - px - s(80.), glass::SOFT);
    }
}

/// OS APPS: tudo o que o "Todos os aplicativos" do Menu Iniciar mostra, numa lista em ordem
/// alfabética; o A abre.
fn apps(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let scale = (w / 1920.).min(h / 1080.);
    let s = |x: f32| x * scale;
    let body = atlas.font(fonts.sub);
    let forte = atlas.font(fonts.chip_bold);
    let big = atlas.font(fonts.detail_value);
    let pc = &ui.pc;
    let entra = |k: usize| ui.motion.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    glass::backdrop(list, w, h);

    let at = list.mark();
    let n = pc.apps.len();
    let resumo = if n == 0 && pc.carregando { "Lendo o Menu Iniciar…".to_string() } else { format!("{n} apps instalados") };
    let y0 = topo_do_pc(list, t, atlas, fonts, ui, w, scale, "Apps", &resumo);
    let p = entra(0);
    list.shift_fade(at, 0., -(1. - p) * s(20.), p);

    let at = list.mark();
    // A lista no meio da tela, como a de um console: larga o bastante para nomes longos.
    let lw = s(1100.).min(w - s(160.));
    let x = (w - lw) * 0.5;
    let pe = h - s(130.);
    let (row_h, pitch) = (s(80.), s(88.));
    let cabem = (((pe - y0) + (pitch - row_h)) / pitch).floor().max(1.) as usize;
    if n == 0 {
        list.text(big, x, y0 + s(20.), if pc.carregando { "Um instante…" } else { "Nenhum app encontrado" }, glass::SOFT);
    }
    let sel = ui.console.selected.min(n.saturating_sub(1));
    for (pos, i) in janela_da_lista(n, sel, cabem).enumerate() {
        let a = &pc.apps[i];
        let y = y0 + pos as f32 * pitch;
        let foco = i == sel;
        let rr = s(18.);
        list.alvo_clique(x, y, lw, row_h, foco, |ui, i| ui.console.selected = i, i);
        glass::panel(list, x, y, lw, row_h, rr, scale);
        glass::lens(list, x, y, lw, row_h, rr, if foco { 1. } else { 0. });
        let calor = if foco { 1. } else { 0. };
        let d = row_h - s(26.);
        let (ix, iy) = (x + s(20.), y + s(13.));
        if a.slot >= 0 {
            list.icon(ix, iy, d, d, a.slot as u32, d * 0.18);
        } else {
            list.rect(ix, iy, d, d, glass::CHAPA_ALTA, d * 0.22);
            let letra: String = a.nome.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            list.text(forte, ix + (d - forte.measure(&letra)) * 0.5, iy + (d - forte.line_height) * 0.5, &letra, glass::SOFT);
        }
        let tx = ix + d + s(24.);
        list.text_centered_y(body, tx, y, row_h, &a.nome, glass::letra(glass::TEXT, calor));
    }
    rolagem(list, x + lw + s(14.), y0, cabem as f32 * pitch - (pitch - row_h), n, cabem, sel, scale);
    let p = entra(1);
    list.shift_fade(at, 0., (1. - p) * s(30.), p);

    let fy = h - s(80.);
    list.prompt(body, ui, x, fy, if n > 0 { "[A] Abrir   [DPAD] Andar   [B] Voltar" } else { "[B] Voltar" }, glass::TEXT);
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    list: &mut QuadList,
    t: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    lib: &Library,
    ui: &UiState,
    w: f32,
    h: f32,
) {
    if ui.console.page == Page::Home {
        return crate::matrix_inicio::desenha(list, t, atlas, fonts, lib, ui, w, h);
    }
    if ui.console.page == Page::Quick {
        return crate::matrix_menu::desenha(list, t, atlas, fonts, ui, w, h);
    }
    if ui.console.page == Page::Switcher {
        return alternar(list, t, atlas, fonts, ui, w, h);
    }
    if ui.console.page == Page::Tarefas {
        return tarefas(list, t, atlas, fonts, ui, w, h);
    }
    if ui.console.page == Page::Apps {
        return apps(list, t, atlas, fonts, ui, w, h);
    }
    let scale = (w / 1920.).min(h / 1080.);
    let s = |x: f32| x * scale;
    let x = (w - s(1760.)) * 0.5;
    let body = atlas.font(fonts.sub);
    let forte = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let title = atlas.font(fonts.detail_title);
    let icons = atlas.font(fonts.system_icons);
    let m = &ui.motion;
    // Bloco k da página: entra subindo, um depois do outro.
    let enter = |k: usize| m.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(28.);
    let press = motion::bump(m.press.linear(0., motion::PRESS));
    let inset = s(4.) * press;
    let fio = s(1.).max(1.);

    let por_cima = crate::jogo_atras::desenhar(list, ui, w, h);
    if por_cima && matches!(ui.console.page, Page::Dlss5 | Page::Guardados) {
        // O DLSS 5 se ajusta olhando para o jogo: só a coluna da lista escurece.
        let p = enter(0);
        list.ramp(0., 0., x + s(1060.), h, alpha(glass::INK, 0.92 * p), alpha(glass::INK, 0.), 0.);
        list.rect(0., 0., w, s(110.), alpha(glass::INK, 0.45 * p), 0.);
    } else if por_cima {
        // POR CIMA DO JOGO: um véu inteiro, porque estas páginas têm letra na tela toda.
        list.rect(0., 0., w, h, alpha(glass::INK, 0.84 * enter(0)), 0.);
    } else {
        glass::backdrop(list, w, h);
    }
    logo(list, ui, x, s(40.), s(50.));
    let brand = atlas.font(fonts.brand);
    list.text_centered_y(brand, x + s(64.), s(40.), s(50.), "Matrix", glass::TEXT);
    // A hora, a carga do controle e quem está jogando, encostados na margem.
    let mut fim = x + s(1760.) - body.measure(&ui.console_clock);
    list.text_centered_y(body, fim, s(40.), s(50.), &ui.console_clock, glass::TEXT);
    let bat = bateria_w(body, ui, scale, 1.);
    if bat > 0. {
        fim -= bat + s(30.);
        bateria(list, t, body, ui, fim, s(40.), s(50.), scale, 1., glass::TEXT, 0.);
    }
    {
        if let Some(tag) = ui.gamertag.as_deref() {
            let tw = body.measure(tag).min(s(260.));
            fim -= tw + s(30.);
            text(list, body, fim, s(40.) + (s(50.) - body.line_height) * 0.5, tag, tw + 1., glass::SOFT);
            if ui.avatar >= 0 {
                list.icon(fim - s(62.), s(40.), s(50.), s(50.), ui.avatar as u32, s(25.));
                fim -= s(62.);
            }
        }
    }
    let marca = x + s(64.) + brand.measure("Matrix") + s(40.);
    outras_baterias(list, t, body, ui, fim - s(30.), marca, s(40.), s(50.), scale);

    match ui.console.page {
        // A Home e o menu rápido moram no tema (ver matrix_inicio e matrix_menu); as outras, acima.
        Page::Home | Page::Quick | Page::Switcher | Page::Tarefas | Page::Apps => {}
        /* AS CONQUISTAS DO JOGO ABERTO, por cima dele: o mesmo painel da ficha, sem sair do
         * jogo. B volta ao menu rápido. */
        Page::Achievements => {
            let at = list.mark();
            text(list, title, x, s(140.), "Conquistas", s(1720.), glass::TEXT);
            text(list, body, x, s(140.) + title.line_height + s(4.), &ui.running_name, s(1720.), glass::SOFT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let (py, ph) = (s(290.), s(680.));
            if ui.achievements.is_empty() {
                let at = list.mark();
                let (msg, hint) = if ui.conquistas_lendo {
                    ("Lendo as conquistas…", "A lista aparece aqui em instantes.")
                } else {
                    ("Nenhuma conquista para mostrar", if ui.conquistas_aviso.is_empty() { "Este jogo não tem conquistas conhecidas." } else { ui.conquistas_aviso.as_str() })
                };
                text(list, forte, x, py + s(20.), msg, s(1680.), glass::TEXT);
                text(list, body, x, py + s(20.) + forte.line_height + s(6.), hint, s(1680.), glass::SOFT);
                let p = enter(1);
                list.shift_fade(at, 0., lift(p), p);
            } else {
                crate::layout::detail_achievements(list, t, atlas, fonts, ui, true, x, py, s(1760.), ph, glass::BRASA, scale);
            }
        }
        Page::Performance => {
            let at = list.mark();
            text(list, title, x, s(190.), "Desempenho", s(1720.), glass::TEXT);
            text(list, body, x, s(190.) + title.line_height + s(4.), &ui.running_name, s(1720.), glass::SOFT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            /* O EASYFPS é a única coisa selecionável aqui: A liga e desliga. As
             * leituras abaixo vêm dele (FPS e temperaturas) e da sessão (CPU e
             * RAM do jogo). O mostrador sobre o jogo aparece quando se volta a ele. */
            let at = list.mark();
            let (ty, th) = (s(350.), s(96.));
            glass::lens(list, x + inset, ty + inset, s(1760.) - inset * 2., th - inset * 2., th, 1.);
            list.alvo_foco(x, ty, s(1760.), th, true, |_, _| {}, 0);
            let linha = ty + (th - body.line_height) * 0.5;
            text(list, forte, x + s(32.), linha, "EasyFPS: FPS e temperaturas sobre o jogo", s(1050.), glass::TINTA);
            let sw = body.measure(&ui.easyfps_status).min(s(560.));
            text(list, body, x + s(1760.) - s(124.) - sw, linha, &ui.easyfps_status, sw + 1., glass::TINTA);
            glass::switch(list, x + s(1760.) - s(92.), ty + (th - s(32.)) * 0.5, if ui.easyfps_on { 1. } else { 0. }, 1., scale);
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            let game = format!("{} · {}", ui.metrics.cpu, ui.metrics.memory);
            let (fps, temps) = if ui.easyfps_on && !ui.easyfps.fps.is_empty() {
                (format!("{} FPS · {}", ui.easyfps.fps, ui.easyfps.detail), format!("{} · {}", ui.easyfps.gpu, ui.easyfps.cpu))
            } else {
                ("Ligue o EasyFPS para medir".to_string(), "Ligue o EasyFPS para medir".to_string())
            };
            for (i, (label, value)) in [("FPS do jogo", fps.as_str()), ("Temperatura e uso", temps.as_str()), ("Jogo, CPU e memória", game.as_str())].iter().enumerate() {
                let at = list.mark();
                let cy = s(480. + i as f32 * 84.);
                let ly = cy + (s(84.) - body.line_height) * 0.5;
                text(list, body, x + s(32.), ly, label, s(560.), glass::SOFT);
                text(list, body, x + s(620.), ly, value, s(1100.), glass::TEXT);
                list.rect(x + s(32.), cy + s(83.), s(1696.), fio, alpha(glass::WHITE, 0.10), 0.);
                let p = enter(2 + i);
                list.shift_fade(at, 0., lift(p), p);
            }
            text(list, small, x + s(32.), s(766.), "Ligado, o FPS e as temperaturas ficam no canto do jogo quando você volta para ele.", s(1700.), glass::SOFT);
        }
        Page::Dlss5 | Page::Guardados => {
            /* O DLSS 5 DO JOGO: um ajuste por linha, com a barra ou a chave dele; ao lado, o que
             * a linha em foco faz e quando a mudança vale. */
            let (titulo, sob, d) = crate::dlss5::pagina(ui);
            let at = list.mark();
            text(list, title, x, s(130.), titulo, s(1720.), glass::TEXT);
            text(list, body, x, s(130.) + title.line_height + s(2.), sob, s(1720.), glass::SOFT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            const A_VISTA: usize = 9;
            let n = d.linhas.len();
            let (ty, th, pitch, lw) = (s(268.), s(68.), s(75.), s(800.));
            let alto = pitch * A_VISTA as f32 - (pitch - th);
            let sobra = n.saturating_sub(A_VISTA) as f32;
            let start_at = m.list_scroll.get(ui.console.selected.saturating_sub(6) as f32).min(sobra);
            let sel_at = m.list.get(ui.console.selected as f32);
            let at = list.mark();
            list.set_clip_band(ty - s(2.), ty + alto + s(2.));
            list.clipped(|list| {
                let row_y = |i: f32| ty + (i - start_at) * pitch;
                let first = (start_at.floor() as usize).saturating_sub(1);
                for i in first..n.min(first + A_VISTA + 2) { glass::panel(list, x, row_y(i as f32), lw, th, s(10.), scale); }
                glass::lens(list, x + inset, row_y(sel_at) + inset, lw - inset * 2., th - inset * 2., s(10.), 1.);
                for (i, l) in d.linhas.iter().enumerate().skip(first).take(A_VISTA + 2) {
                    let y = row_y(i as f32);
                    list.alvo_clique(x, y, lw, th, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let ink = glass::letra(glass::TEXT, e);
                    let ly = y + (th - body.line_height) * 0.5;
                    let vw = body.measure(&l.valor).min(s(260.));
                    // O nome de um jogo vai até o valor; o de um ajuste, até a barra.
                    text(list, body, x + s(32.), ly, l.nome(), if l.textos.is_some() { lw - s(88.) - vw } else { s(290.) }, ink);
                    if let Some(on) = l.ligada {
                        glass::switch(list, x + lw - s(92.), y + (th - s(32.)) * 0.5, if on { 1. } else { 0. }, e, scale);
                        text(list, body, x + lw - s(116.) - vw, ly, &l.valor, vw + 1., ink);
                    } else {
                        text(list, body, x + lw - s(32.) - vw, ly, &l.valor, vw + 1., ink);
                    }
                    if let Some(f) = l.fracao { glass::trilho(list, x + s(340.), y + (th - s(10.)) * 0.5, s(270.), s(10.), f, glass::TEXT, e); }
                }
            });
            rolagem(list, x + lw + s(12.), ty, alto, n, A_VISTA, ui.console.selected, scale);
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            // A linha em foco, por extenso, numa chapa no pé: o resto da tela é do jogo.
            let at = list.mark();
            let folga = s(28.);
            let (cx, cw) = (x + lw + s(60.), s(900.));
            let (dx, dw) = (cx + folga, cw - folga * 2.);
            let foco = d.linhas.get(ui.console.selected);
            let explica = foco.map(|l| body.wrap(l.explica(), dw, 4)).unwrap_or_default();
            let aviso = small.wrap(&d.aviso, dw, 3);
            let tem_quando = foco.is_some_and(|l| !l.quando().is_empty());
            let ch = folga * 2. + forte.line_height + s(10.) + explica.len() as f32 * body.line_height
                + if tem_quando { s(16.) + small.line_height } else { 0. }
                + if aviso.is_empty() { 0. } else { s(16.) + aviso.len() as f32 * small.line_height };
            let mut y = ty + alto - ch;
            glass::panel(list, cx, y, cw, ch, s(10.), scale);
            y += folga;
            if let Some(l) = d.linhas.get(ui.console.selected) {
                text(list, forte, dx, y, l.nome(), dw, glass::TEXT);
                y += forte.line_height + s(10.);
                for linha in &explica { list.text(body, dx, y, linha, glass::SOFT); y += body.line_height; }
                if tem_quando {
                    y += s(16.);
                    list.rect(dx, y + (small.line_height - s(12.)) * 0.5, s(12.), s(12.), if l.na_hora { glass::BRASA } else { t.yellow }, s(3.));
                    text(list, small, dx + s(26.), y, l.quando(), dw - s(26.), glass::TEXT);
                    y += small.line_height;
                }
            }
            y += s(16.);
            for linha in &aviso { list.text(small, dx, y, linha, t.yellow); y += small.line_height; }
            let p = enter(2);
            list.shift_fade(at, 0., lift(p), p);
        }
        Page::Fans => {
            /* AS VENTOINHAS: duas linhas, a bomba e os fans. Os lados mudam de 5 em 5 e o
             * A alterna entre o automático da BIOS e um % fixo. Embaixo, cada canal do
             * chip com a RPM e o % de agora (o que o ajudante leu). */
            let fv = &ui.fans_view;
            let at = list.mark();
            text(list, title, x, s(170.), "Ventoinhas", s(1720.), glass::TEXT);
            text(list, body, x, s(170.) + title.line_height + s(4.), if fv.chip.is_empty() { "Bomba e fans" } else { fv.chip.as_str() }, s(1720.), glass::SOFT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let sel_at = m.list.get(ui.console.selected as f32);
            let (ty, th, pitch) = (s(320.), s(96.), s(104.));
            let rows: [(char, &str, u32); 2] = [
                (icon::DROP, "Bomba (Water Pump e AIO Pump)", ui.fans_choice.pump),
                (icon::COOL, "Todas as fans", ui.fans_choice.fans),
            ];
            let at = list.mark();
            for i in 0..2 { glass::panel(list, x, ty + i as f32 * pitch, s(1760.), th, th, scale); }
            glass::lens(list, x + inset, ty + sel_at * pitch + inset, s(1760.) - inset * 2., th - inset * 2., th, 1.);
            for (i, (glyph, label, value)) in rows.iter().enumerate() {
                let y = ty + i as f32 * pitch;
                list.alvo_clique(x, y, s(1760.), th, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
                let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                let ink = glass::letra(glass::TEXT, e);
                symbol(list, icons, *glyph, x + s(30.), y + (th - s(32.)) * 0.5, s(32.), ink);
                text(list, body, x + s(86.), y + (th - body.line_height) * 0.5, label, s(700.), ink);
                // A trilha: cheia até o %; no automático, vazia.
                glass::trilho(list, x + s(860.), y + (th - s(10.)) * 0.5, s(560.), s(10.), *value as f32 / 100., glass::TEXT, e);
                let v = crate::fans::label(*value);
                let vw = body.measure(&v).min(s(290.));
                text(list, body, x + s(1728.) - vw, y + (th - body.line_height) * 0.5, &v, vw + 1., ink);
            }
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            // Os canais do chip, em duas colunas.
            let at = list.mark();
            let (cy0, cpitch, cw) = (s(566.), s(58.), s(850.));
            for (k, (name, rpm, pct, pump, ours)) in fv.channels.iter().enumerate() {
                let (col, row) = (k % 2, k / 2);
                let (cx, cy) = (x + col as f32 * (cw + s(60.)), cy0 + row as f32 * cpitch);
                let ly = cy + (cpitch - small.line_height) * 0.5;
                symbol(list, icons, if *pump { icon::DROP } else { icon::COOL }, cx + s(4.), cy + (cpitch - s(24.)) * 0.5, s(24.), if *ours { glass::TEXT } else { glass::FAINT });
                text(list, small, cx + s(44.), ly, name, s(400.), glass::TEXT);
                let rw = small.measure(rpm).min(s(200.));
                text(list, small, cx + s(680.) - rw, ly, rpm, rw + 1., glass::SOFT);
                let pw = small.measure(pct).min(s(140.));
                text(list, small, cx + cw - s(4.) - pw, ly, pct, pw + 1., if *ours { glass::TEXT } else { glass::SOFT });
                list.rect(cx, cy + cpitch - fio, cw, fio, alpha(glass::WHITE, 0.10), 0.);
            }
            let p = enter(2);
            list.shift_fade(at, 0., lift(p), p);
            let (note, ink) = if fv.note.is_empty() {
                ("Lados mudam de 5 em 5%. A alterna entre o automático da BIOS e um valor fixo. Ao fechar o Matrix, tudo volta ao automático.", glass::SOFT)
            } else { (fv.note.as_str(), t.yellow) };
            text(list, small, x, s(942.), note, s(1700.), ink);
        }
        Page::Power | Page::Confirm(_) => {
            let at = list.mark();
            let heading = if let Page::Confirm(action) = ui.console.page { action.label() } else { "Energia e sessão" };
            text(list, title, x, s(240.), heading, s(1550.), glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let sel_at = m.list.get(match ui.console.page {
                Page::Confirm(_) => if ui.console.confirm_yes { 1. } else { 0. },
                _ => ui.console.selected as f32,
            });
            let at = list.mark();
            if let Page::Confirm(action) = ui.console.page {
                let note = match action {
                    PowerAction::Exit => "O painel será encerrado. Seu jogo permanece aberto.",
                    PowerAction::CloseGame => "Salve seu progresso antes de fechar o jogo.",
                    _ => &crate::retomar::nota_ao_desligar(),
                };
                text(list, body, x, s(240.) + title.line_height + s(10.), note, s(1660.), glass::SOFT);
                let (by, bw, bh, pitch) = (s(420.), s(420.), s(88.), s(440.));
                for i in 0..2 {
                    list.rect(x + i as f32 * pitch, by, bw, bh, glass::CHAPA_ALTA, bh);
                    list.alvo_foco(x + i as f32 * pitch, by, bw, bh, ui.console.confirm_yes == (i == 1), |ui, i| ui.console.confirm_yes = i == 1, i);
                }
                glass::lens(list, x + sel_at * pitch + inset, by + inset, bw - inset * 2., bh - inset * 2., bh, 1.);
                for (i, label) in ["Cancelar", if ui.console.busy { "Aguarde…" } else { "Confirmar" }].iter().enumerate() {
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let enabled = i == 0 || !ui.console.busy;
                    let ink = glass::letra(if enabled { glass::TEXT } else { glass::FAINT }, e);
                    list.text(forte, x + i as f32 * pitch + (bw - forte.measure(label)) * 0.5, by + (bh - forte.line_height) * 0.5, label, ink);
                }
            } else {
                let actions = [PowerAction::Shutdown, PowerAction::Restart, PowerAction::Exit, PowerAction::Hide];
                let (by, bw, bh, pitch) = (s(360.), s(900.), s(92.), s(100.));
                for i in 0..actions.len() {
                    glass::panel(list, x, by + i as f32 * pitch, bw, bh, bh, scale);
                    list.alvo_foco(x, by + i as f32 * pitch, bw, bh, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
                }
                glass::lens(list, x + inset, by + sel_at * pitch + inset, bw - inset * 2., bh - inset * 2., bh, 1.);
                for (i, action) in actions.iter().enumerate() {
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let glyph = [icon::POWER, icon::REFRESH, icon::CLOSE, icon::MONITOR][i];
                    let row_top = by + i as f32 * pitch;
                    let ink = glass::letra(glass::TEXT, e);
                    // Desligar leva a cor de alerta, sem precisar ser lido.
                    let ic = if i == 0 { glass::letra(glass::DANGER, e) } else { ink };
                    symbol(list, icons, glyph, x + s(30.), row_top + (bh - s(34.)) * 0.5, s(34.), ic);
                    text(list, body, x + s(90.), row_top + (bh - body.line_height) * 0.5, action.label(), bw - s(120.), ink);
                }
            }
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            text(list, small, x, s(800.), &ui.console.message, s(1640.), t.yellow);
        }
    }
    let linhas = matches!(ui.console.page, Page::Dlss5 | Page::Guardados).then(|| &crate::dlss5::pagina(ui).2.linhas);
    if let Some(l) = linhas.and_then(|d| d.get(ui.console.selected)) {
        list.prompt(small, ui, x, h - s(44.), &l.dicas(), glass::SOFT);
        return;
    }
    list.prompt(small, ui, x, h - s(44.), "[DPAD] Navegar   [A] Confirmar   [B] Voltar", glass::SOFT);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_never_includes_account_catalogue_entries() {
        let mut lib = Library::default();
        let a = lib.push("Jogo local", Source::Local, 0, 0);
        lib.set_target(a, "C:\\Games\\game.exe");
        lib.push("Disponível para baixar", Source::Catalogue, 0, 2);
        lib.push("Histórico da conta Xbox sem instalação", Source::Xbox, 0, 3);
        let mut ui = UiState::default();
        refresh_home(&mut ui, &lib, &lib.sorted_by_title());
        assert_eq!(ui.home_count, 1);
        assert_eq!(ui.home_games[0], a as u32);
        assert_eq!(ui.home_installed, 1);
        lib.clear();
        refresh_home(&mut ui, &lib, &[]);
        assert_eq!(ui.home_count, 0);
    }
    #[test]
    fn a_lista_da_prateleira_prefere_o_que_a_pessoa_tem_e_as_capas_passam_de_uma_para_a_outra() {
        let mut lib = Library::default();
        let mut novo = |nome: &str, source, appid: u32, capa: &str| {
            let i = lib.push(nome, source, 0, 0);
            lib.set_target(i, &format!("alvo-{nome}-{}", i));
            lib.set_cover_key(i, capa);
            lib.appid[i] = appid;
            i as u32
        };
        let _do_catalogo = novo("Hades", Source::Catalogue, 3, "capa");
        let meu = novo("Hades", Source::Local, 3, "");
        let outro = novo("Balatro", Source::Catalogue, 1, "capa");
        novo("Sem capa", Source::Catalogue, 4, "");
        let mut ui = UiState::default();
        ui.listas = std::sync::Arc::new(crate::listas::Dados::de_teste(&[4, 3, 77, 1], &[]));
        let order = lib.sorted_by_title();
        refresh_home(&mut ui, &lib, &order);
        assert_eq!((ui.home_count, ui.home_games[0]), (1, meu), "os recentes continuam só com o que é da pessoa");
        // RB na única capa dos recentes: a primeira da lista seguinte, em tela cheia.
        passar_capa(&mut ui, &lib, &order, 1);
        assert_eq!((ui.prateleira, ui.console.cheia, ui.console.row), (Prateleira::Jogados, true, 2));
        assert_eq!(ui.home_games[..ui.home_count], [meu, outro]);
        passar_capa(&mut ui, &lib, &order, 1);
        assert_eq!(ui.console.selected, 1);
        // As outras duas listas estão vazias: pula as duas e volta aos recentes.
        passar_capa(&mut ui, &lib, &order, 1);
        assert_eq!((ui.prateleira, ui.console.selected), (Prateleira::Recentes, 0));
        passar_capa(&mut ui, &lib, &order, -1);
        assert_eq!((ui.prateleira, ui.console.selected), (Prateleira::Jogados, 1), "para trás entra pela última");
        // Uma lista vazia escolhida no gatilho não deixa o foco numa capa que não existe.
        trocar_prateleira(&mut ui, &lib, &order, Prateleira::Melhores);
        assert_eq!((ui.home_count, ui.console.row, ui.console.cheia), (0, 1, false));
        // Sem jogo nenhum, LB e RB não abrem tela cheia vazia.
        let vazia = Library::default();
        passar_capa(&mut ui, &vazia, &[], 1);
        assert!(!ui.console.cheia && ui.home_count == 0);
    }
    #[test]
    fn an_external_game_never_uses_another_games_cover() {
        let mut lib = Library::default();
        let i = lib.push("Instalado", Source::Local, 0, 0);
        lib.set_target(i, "C:\\Games\\a.exe");
        let mut ui = UiState::default();
        ui.running_target = "C:\\Games\\b.exe".into();
        ui.running_name = "Externo".into();
        refresh_home(&mut ui, &lib, &lib.sorted_by_title());
        assert_eq!(ui.home_running, u32::MAX);
        ui.running_target = lib.target(i).into();
        refresh_home(&mut ui, &lib, &lib.sorted_by_title());
        assert_eq!(ui.home_running, i as u32);
    }
}

/// Largura da bateria do controle (pilha e "82%"); 0 sem controle que conte a carga.
/// `k` é o tamanho da pilha.
pub(crate) fn bateria_w(f: &Font, ui: &UiState, scale: f32, k: f32) -> f32 {
    if ui.controle_bateria.is_none() {
        return 0.;
    }
    pilha_w(f, &ui.controle_bateria_txt, scale, k)
}

fn pilha_w(f: &Font, txt: &str, scale: f32, k: f32) -> f32 {
    ((26. + 3.) * k + 8.) * scale + f.measure(txt)
}

/// Os outros aparelhos sem fio, da direita (`fim`) para a esquerda até `limite`: "Mouse", a
/// pilha e a carga. Quem está dormindo fica apagado; quem não cabe fica só nas Configurações.
#[allow(clippy::too_many_arguments)]
pub(crate) fn outras_baterias(list: &mut QuadList, t: &Theme, f: &Font, ui: &UiState, mut fim: f32, limite: f32, top: f32, h: f32, scale: f32) {
    for i in ui.baterias.iter().filter(|i| i.tipo != crate::baterias::Tipo::Controle) {
        let (txt, nome) = (i.texto(), i.tipo.nome());
        let (nw, pw) = (f.measure(nome), pilha_w(f, &txt, scale, 0.8));
        let x = fim - pw - 10. * scale - nw;
        if x < limite {
            return;
        }
        let (tinta, fraca) = if i.dormindo { (glass::FAINT, glass::FAINT) } else { (glass::TEXT, glass::SOFT) };
        list.text_centered_y(f, x, top, h, nome, fraca);
        let b = crate::bateria_controle::Bateria { porcento: i.porcento, carregando: i.carregando };
        pilha(list, t, f, b, &txt, x + nw + 10. * scale, top, h, scale, 0.8, tinta, if i.dormindo { 1. } else { 0. });
        fim = x - 28. * scale;
    }
}

/// A pilha desenhada (contorno, polo e carga) e o "82%" ao lado. Verde carregando,
/// vermelha com 20% ou menos.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bateria(list: &mut QuadList, t: &Theme, f: &Font, ui: &UiState, x: f32, top: f32, h: f32, scale: f32, k: f32, ink: Color, calor: f32) {
    let Some(b) = ui.controle_bateria else { return };
    pilha(list, t, f, b, &ui.controle_bateria_txt, x, top, h, scale, k, ink, calor);
}

/// `calor` acima de meio tira o verde e o vermelho: a pilha inteira fica numa cor só.
#[allow(clippy::too_many_arguments)]
fn pilha(list: &mut QuadList, t: &Theme, f: &Font, b: crate::bateria_controle::Bateria, txt: &str, x: f32, top: f32, h: f32, scale: f32, k: f32, ink: Color, calor: f32) {
    let s = |v: f32| v * scale;
    let (bw, bh) = (s(26. * k), s(13. * k));
    let y = (top + (h - bh) * 0.5).round();
    let x = x.round();
    let l = s(1.6).max(1.);
    let rim = alpha(ink, 0.85);
    list.rect(x, y, bw, l, rim, 0.);
    list.rect(x, y + bh - l, bw, l, rim, 0.);
    list.rect(x, y, l, bh, rim, 0.);
    list.rect(x + bw - l, y, l, bh, rim, 0.);
    list.rect(x + bw, y + bh * 0.3, s(3. * k), bh * 0.4, rim, s(1.));
    // Por cima da brasa do foco, o estado fica na tinta: verde ou vermelho ali não se lê.
    let estado = |cor: Color| if calor > 0.5 { ink } else { cor };
    let fill = if b.carregando { estado(t.green) } else if b.porcento <= 20 { estado(t.red) } else { ink };
    let inner = bw - l * 2. - s(2.);
    let cheio = (inner * b.porcento.min(100) as f32 / 100.).max(if b.porcento > 0 { s(2.) } else { 0. });
    if cheio > 0. {
        list.rect(x + l + s(1.), y + l + s(1.), cheio, bh - l * 2. - s(2.), fill, s(1.));
    }
    let cor = fill;
    list.text_centered_y(f, x + bw + s(3. * k) + s(8.), top, h, txt, cor);
}
