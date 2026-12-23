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
    motion::{self, mix_color},
    theme::{alpha, Color, Theme},
};

/// Quantas capas a prateleira da Home guarda, no tema que mostra mais.
pub const PRATELEIRA: usize = crate::ps5ish::VAGAS;
/// Quantas cabem na prateleira da Tungsten.
const CAPAS: usize = 8;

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
fn escrito<'a>(buf: &'a mut [u8], args: std::fmt::Arguments) -> &'a str {
    use std::io::Write;
    let mut c = std::io::Cursor::new(&mut buf[..]);
    let _ = c.write_fmt(args);
    let n = c.position() as usize;
    std::str::from_utf8(&buf[..n]).unwrap_or("")
}

/// A HOME.
///
/// A arte do jogo em destaque ocupa a tela inteira, e o destaque é sempre o jogo em
/// foco: andar na prateleira troca a arte, o título e a ficha, como num console. O bloco
/// do jogo se apoia na prateleira, embaixo, e deixa a arte livre no alto; nada fica
/// dentro de caixa. Só o que tem o foco acende. A navegação é a de antes (fileira 0
/// menu, 1 destaque, 2 prateleira).
#[allow(clippy::too_many_arguments)]
fn home(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    let scale = (w / 1920.).min(h / 1080.);
    let s = |v: f32| v * scale;
    let x0 = (w - s(1760.)) * 0.5;
    let m = &ui.motion;
    let ink = glass::INK;
    let body = atlas.font(fonts.sub);
    let forte = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let small_b = atlas.font(fonts.micro_bold);
    let tiny = atlas.font(fonts.tiny);
    let tiny_b = atlas.font(fonts.tiny_bold);
    let big = atlas.font(fonts.hero_title);
    let mid = atlas.font(fonts.detail_title);
    let icons = atlas.font(fonts.system_icons);
    let row = ui.console.row;
    let enter = |k: usize| m.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(28.);
    let press = motion::bump(m.press.linear(0., motion::PRESS));
    let row_at = m.home_row.get(row as f32);

    let feature = ui.home_feature as usize;
    let game = (feature < lib.len()).then_some(feature);
    let info = ui.home_info.as_ref().filter(|_| game.is_some());

    /* ---------------- fundo: a arte do jogo em destaque ---------------- */
    glass::backdrop(list, w, h);
    // A arte larga é 1536×496: cobrindo a tela inteira ela seria ampliada mais de duas
    // vezes e ficaria borrada. Ocupando o alto da tela, a ampliação cai para ~1,5×, e a
    // base funde no preto, onde fica a prateleira.
    // NA TELA CHEIA (LB e RB) ela cresce até o pé, e a arte grande entra por cima.
    let cheia = ui.console.cheia;
    let c = m.cheia.get(if cheia { 1. } else { 0. });
    let some = 1. - c;
    let art_h = motion::mix(h * 0.76, h, c).round();
    // Enquanto a arte larga do jogo novo não chegou (ou acende), a capa DELE faz a base:
    // o fundo nunca fica com a arte do jogo anterior parada.
    if !ui.home_hero || m.hero_swap.running() {
        if let Some(i) = game.filter(|&i| lib.cover[i] >= 0) {
            list.cover_fill(w * 0.46, 0., w * 0.54, art_h, lib.cover[i] as u32, 0.);
            list.ramp(w * 0.46, 0., w * 0.30, art_h, ink, alpha(ink, 0.), 0.);
        } else if let Some(i) = game {
            // Sem arte nenhuma, o alto da tela fica na cor que a capa do jogo tem na prateleira.
            list.ramp(0., 0., w, art_h, ink, crate::layout::cover_colors(lib.title(i)).0, 0.);
        }
    }
    // A arte anterior sumindo e a do jogo em destaque acendendo, cada uma na sua vaga.
    let _ = list.hero_art(ui, 0., 0., w, art_h, 1.0, 0.70, 0.);
    let nitida = c * m.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1. } else { 0. });
    if nitida > 0.001 { list.arte_cheia(0., 0., w, art_h, nitida); }
    // Leitura: escuro à esquerda, desvanecendo até passar do meio; base fundindo no preto.
    list.ramp(0., 0., (w * 0.66).round(), art_h, alpha(ink, motion::mix(0.90, 0.45, c)), alpha(ink, 0.0), 0.);
    // O alto também: numa arte branca, a hora, o nome e a bateria sumiam.
    list.facho(0., 0., w, s(200.), alpha(ink, 0.78));
    let sombra = art_h * motion::mix(0.36, 0.52, c);
    list.shade(0., sombra, w, art_h - sombra + 1., alpha(ink, motion::mix(1., 0.92, c)), 0.);
    list.rect(0., art_h, w, h - art_h, ink, 0.);

    /* ---------------- topo: marca, menu, perfil ---------------- */
    let at_top = list.mark();
    let top = s(36.);
    let bar_h = s(60.);
    let brand = atlas.font(fonts.brand);
    if ui.console_art {
        list.push(Quad { rect: [x0, top + s(6.), s(48.), s(48.)], fill: [1.; 4], params: [s(10.), 0., 8., 0.], uv: [0., 0., 1., 1.], ..Default::default() });
    }
    let marca_w = list.text(brand, x0 + s(62.), top + (bar_h - brand.line_height) * 0.5, "Tungsten", glass::TEXT);

    // Perfil e relógio à direita.
    let clock_w = body.measure(&ui.console_clock);
    let tag = ui.gamertag.as_deref().unwrap_or("Convidado");
    let tag_w = small_b.measure(tag).min(s(220.));
    // A bateria do controle vai embaixo do nome: o bloco não cresce e não empurra
    // Configurações e Energia para cima das abas.
    let bat_w = bateria_w(small, ui, scale, 0.8);
    let col_w = tag_w.max(bat_w);
    let perfil_w = s(8.) + s(44.) + s(14.) + col_w + s(30.) + clock_w + s(16.);
    let perfil_x = x0 + s(1760.) - perfil_w + s(16.);

    // As sete entradas do menu: cinco com o nome e, junto do perfil, duas só com o ícone
    // (Configurações e Energia), como num console.
    let labels = ["Biblioteca", "Catálogo", "Downloads", "Aplicativos", "Amigos"];
    let glyph = s(28.);
    let pad = s(22.);
    // A oitava posição é o perfil: A nele abre o painel do perfil.
    let mut xs = [0f32; 8];
    let mut ws = [0f32; 8];
    let mut pen = x0 + s(62.) + marca_w + s(36.);
    for i in 0..5 {
        xs[i] = pen;
        ws[i] = pad * 2. + body.measure(labels[i]);
        pen += ws[i] + s(4.);
    }
    ws[6] = bar_h;
    xs[6] = perfil_x - s(8.) - bar_h;
    ws[5] = bar_h;
    xs[5] = xs[6] - s(4.) - bar_h;
    xs[7] = perfil_x;
    ws[7] = perfil_w;
    // A chapa do foco anda entre posições de larguras diferentes e muda de forma no
    // caminho. Com o foco fora do menu ela não existe: a Home não é uma das abas.
    let nav_on = (1. - row_at).clamp(0., 1.);
    let nav_at = m.nav.get(if row == 0 { ui.console.selected as f32 } else { 0. }).clamp(0., 7.);
    let i0 = (nav_at.floor() as usize).min(7);
    let i1 = (i0 + 1).min(7);
    let f = nav_at - i0 as f32;
    let (mut lx, mut lw, mut ly, mut lh) = (motion::mix(xs[i0], xs[i1], f), motion::mix(ws[i0], ws[i1], f), top, bar_h);
    if row == 0 {
        let inset = s(3.) * press;
        lx += inset; ly += inset; lw -= inset * 2.; lh -= inset * 2.;
        // Estica no caminho e afina, e volta ao tamanho quando chega.
        let (sx, sy) = motion::stretch(ui.console.selected as f32 - nav_at);
        let (nw, nh) = (lw * sx, lh * sy);
        lx -= (nw - lw) * 0.5; ly -= (nh - lh) * 0.5; lw = nw; lh = nh;
    }
    glass::lens(list, lx, ly, lw, lh, lh * 0.5, nav_on);
    /* PARA O MOUSE. A Home tem três fileiras (menu, destaque, prateleira) e o estado
     * guarda a fileira e a posição nela; sair da prateleira guarda a capa em destaque,
     * como o direcional faz. */
    let ao_menu: fn(&mut crate::layout::UiState, usize) = |ui, i| {
        if ui.console.row == 2 { ui.console.pick = ui.console.selected; }
        ui.console.row = 0;
        ui.console.selected = i;
    };
    for i in 0..if cheia { 0 } else { 8 } {
        list.alvo_foco(xs[i], top, ws[i], bar_h, row == 0 && ui.console.selected == i, ao_menu, i);
    }
    for i in 0..7 {
        let e = (1. - (i as f32 - nav_at).abs()).clamp(0., 1.) * nav_on;
        let color = glass::letra(glass::TEXT, e);
        if i < 5 {
            list.text(body, xs[i] + pad, top + (bar_h - body.line_height) * 0.5, labels[i], color);
            // O que está baixando agora, sem sair da Home.
            if let Some(d) = ui.downloads.iter().find(|d| d.cor == 0).filter(|_| i == 2) {
                let (bx, bw) = (xs[i] + pad, ws[i] - pad * 2.);
                list.rect(bx, top + bar_h - s(9.), bw, s(4.), alpha(color, 0.25), s(2.));
                list.rect(bx, top + bar_h - s(9.), (bw * d.fracao).max(s(4.)), s(4.), color, s(2.));
            }
        } else {
            symbol(list, icons, [icon::SETTINGS, icon::POWER][i - 5], xs[i] + (bar_h - glyph) * 0.5, top + (bar_h - glyph) * 0.5, glyph, color);
        }
    }
    // O perfil por cima da chapa: escuro quando ela está acesa.
    let e7 = (1. - (7. - nav_at).abs()).clamp(0., 1.) * nav_on;
    let tinta7 = glass::letra(glass::TEXT, e7);
    let foto = s(44.);
    if ui.avatar >= 0 {
        list.icon(perfil_x + s(8.), top + s(8.), foto, foto, ui.avatar as u32, foto * 0.5);
    } else {
        list.rect(perfil_x + s(8.), top + s(8.), foto, foto, glass::CHAPA_ALTA, foto * 0.5);
        symbol(list, icons, icon::ACCOUNT, perfil_x + s(8.) + (foto - s(24.)) * 0.5, top + s(8.) + (foto - s(24.)) * 0.5, s(24.), glass::SOFT);
    }
    let tag_x = perfil_x + s(66.);
    if ui.controle_bateria.is_some() {
        text(list, small_b, tag_x, top + s(6.), tag, tag_w, tinta7);
        bateria(list, t, small, ui, tag_x, top + s(31.), s(24.), scale, 0.8, glass::letra(glass::SOFT, e7), e7);
    } else {
        text(list, small_b, tag_x, top + (bar_h - small_b.line_height) * 0.5, tag, tag_w, tinta7);
    }
    list.text_centered_y(body, tag_x + col_w + s(30.), top, bar_h, &ui.console_clock, tinta7);
    let p = m.console_in.ease(0., motion::SECTION_IN);
    list.shift_fade(at_top, 0., -(1.0 - p) * s(16.) - c * s(60.), p * some);
    if c > 0.999 { list.apagar(at_top); }

    /* ---------------- destaque ---------------- */
    let fp = m.feature_in.ease(0., motion::FEATURE_IN);
    let at = list.mark();
    let tx = x0;
    let running = !ui.running_name.is_empty() && ui.home_feature == ui.home_running;
    let name = if running {
        ui.running_name.as_str()
    } else {
        game.map(|i| lib.title(i)).unwrap_or("Nenhum jogo instalado ainda")
    };
    let limit = s(1060.);
    let curto = big.measure(name) <= limit;
    let linhas = if curto { Vec::new() } else { mid.wrap(name, limit, 2) };
    let titulo_h = if curto { big.line_height } else { mid.line_height * linhas.len() as f32 };
    // Ano · estúdio · gêneros, quando a loja já respondeu.
    let mut meta = String::new();
    if let Some(info) = info {
        for part in [info.year.as_str(), info.developers.as_str(), info.genres.as_str()] {
            if part.is_empty() { continue; }
            if !meta.is_empty() { meta.push_str("  ·  "); }
            meta.push_str(part);
        }
    }
    // A frase da loja, em até duas linhas.
    let no_catalogo = game.is_some_and(|i| lib.source[i] == Source::Catalogue);
    let blurb = if running {
        "O jogo continua aberto."
    } else if let Some(info) = info.filter(|i| !i.description.is_empty()) {
        info.description.as_str()
    } else if game.is_some() {
        if no_catalogo { "Disponível no Catálogo." } else { "Pronto para jogar." }
    } else {
        "Instale um jogo, ou escolha um no Catálogo, e ele aparece aqui."
    };
    let frase = body.wrap(blurb, s(860.), 2);
    let fatos_h = if game.is_some() { tiny_b.line_height + s(6.) } else { 0. };
    let meta_h = if meta.is_empty() { 0. } else { tiny.line_height + s(4.) };
    // O bloco cresce para cima: o pé dele fica sempre no mesmo lugar, junto do botão.
    // Na tela cheia ele desce até a legenda, sem a frase e sem o botão: a arte é o assunto.
    let by = motion::mix(s(556.), h - s(72.), c);
    let mut y = by - s(26.) - (body.line_height * frase.len() as f32 + s(14.)) * some - meta_h - fatos_h - titulo_h;
    if curto {
        list.text(big, tx - s(4.), y, name, glass::TEXT);
    } else {
        for (n, line) in linhas.iter().enumerate() {
            list.text(mid, tx - s(2.), y + mid.line_height * n as f32, line, glass::TEXT);
        }
    }
    y += titulo_h + s(4.);
    if let Some(i) = game {
        let mut cx = tx;
        let sep = s(26.);
        cx += list.text(tiny_b, cx, y, if running { "Aberto agora" } else if no_catalogo { "No Catálogo" } else { "Instalado" }, if running { glass::BRASA } else { glass::TEXT }) + sep;
        if !no_catalogo { cx += list.text(tiny_b, cx, y, lib.source[i].label(), glass::TEXT) + sep; }
        let nota = ui.listas.notas.get(&lib.appid[i]).copied().unwrap_or_default();
        let critica = info.map_or(0, |i| i.metacritic as u32).max(nota.meta as u32);
        let mut buf = [0u8; 64];
        if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| no_catalogo && !p.agora.is_empty()) {
            cx += list.text(tiny_b, cx, y, &p.agora, glass::TEXT) + if p.desconto.is_empty() { sep } else { s(10.) };
            if !p.desconto.is_empty() { cx += list.text(tiny_b, cx, y, escrito(&mut buf, format_args!("{} (era {})", p.desconto, p.antes)), t.green) + sep; }
        }
        if critica > 0 {
            let cor = match critica { 75.. => t.green, 50.. => t.yellow, _ => t.red };
            cx += list.text(tiny_b, cx, y, escrito(&mut buf, format_args!("Metacritic {critica}")), cor) + sep;
        }
        if nota.total > 0 {
            cx += list.text(tiny_b, cx, y, escrito(&mut buf, format_args!("{}% positivas na Steam", nota.pct)), glass::TEXT) + sep;
        }
        if ui.prateleira == Prateleira::Lancamentos && nota.data > 0 {
            let (ano, mes, dia) = (nota.data / 10_000, nota.data / 100 % 100, nota.data % 100);
            cx += list.text(tiny_b, cx, y, escrito(&mut buf, format_args!("Saiu em {dia:02}/{mes:02}/{ano}")), glass::TEXT) + sep;
        }
        if info.is_some_and(|i| i.controller == 2) {
            list.text(tiny_b, cx, y, "Suporte total a controle", glass::TEXT);
        }
        y += fatos_h;
    }
    if !meta.is_empty() {
        text(list, tiny, tx, y, &meta, s(980.), glass::SOFT);
        y += meta_h;
    }
    y += s(10.);
    for line in frase.iter().filter(|_| some > 0.02) {
        list.text(body, tx, y, line, alpha(glass::SOFT, glass::SOFT[3] * some * some));
        y += body.line_height;
    }
    list.shift_fade(at, (1.0 - fp) * s(40.) * m.feature_dir, 0., fp);

    // O botão principal: chapa em repouso, incandescente com o foco, afunda no toque.
    let at_btn = list.mark();
    let hero_on = m.hero.get(if row == 1 { 1. } else { 0. });
    let action = if running { "[A] Retomar" } else if game.is_some() { "[A] Ver jogo" } else { "[A] Abrir biblioteca" };
    let bh = s(66.);
    let prova = list.mark();
    let bw = (list.prompt(forte, ui, 0., 0., action, glass::TEXT) + s(64.));
    list.truncate(prova);
    list.rect(tx, by, bw, bh, alpha(glass::CHAPA_ALTA, 0.96), bh);
    glass::lens(list, tx, by, bw, bh, bh, hero_on);
    list.prompt(forte, ui, tx + s(30.), by + (bh - forte.line_height) * 0.5, action, glass::letra(glass::TEXT, hero_on));
    if !cheia { list.alvo_foco(tx, by, bw, bh, row == 1, |ui, _| {
        if ui.console.row == 2 { ui.console.pick = ui.console.selected; }
        ui.console.row = 1;
        ui.console.selected = 0;
    }, 0); }
    let k = 1.0 + 0.04 * hero_on - if row == 1 { 0.06 * press } else { 0. };
    list.scale_from(at_btn, tx, by + bh * 0.5, k);
    list.shift_fade(at_btn, 0., 0., some);
    if c > 0.999 { list.apagar(at_btn); }
    let p = enter(0);
    list.shift_fade(at, 0., lift(p), p);

    /* ---------------- prateleira ---------------- */
    let estante = list.mark();
    let label_y = s(654.);
    /* AS LISTAS DA PRATELEIRA, pelo nome, entre os gatilhos que as trocam. */
    {
        let mut lx = x0;
        let gatilho = |list: &mut QuadList, x: f32, qual: &str| list.prompt(tiny, ui, x, label_y + (forte.line_height - tiny.line_height) * 0.5, qual, glass::FAINT);
        lx += gatilho(list, lx, "[LT]") + s(18.);
        for (n, qual) in Prateleira::TODAS.into_iter().enumerate() {
            let aqui = qual == ui.prateleira;
            let lw = list.text(forte, lx, label_y, qual.nome(), if aqui { glass::TEXT } else { glass::FAINT });
            if aqui { list.rect(lx, label_y + forte.line_height + s(1.), lw, s(4.), glass::BRASA, s(2.)); }
            if !cheia { list.alvo_agir(lx - s(14.), label_y - s(8.), lw + s(28.), forte.line_height + s(16.), |ui, i| ui.prateleira = Prateleira::TODAS[i], n); }
            lx += lw + s(34.);
        }
        gatilho(list, lx - s(12.), "[RT]");
        let mut buf = [0u8; 40];
        let conta = match ui.prateleira {
            Prateleira::Recentes if ui.home_count == 0 => "",
            Prateleira::Recentes => escrito(&mut buf, format_args!("{} na biblioteca", ui.home_installed)),
            Prateleira::Jogados => "na Steam, agora",
            Prateleira::Lancamentos => "dos últimos dois meses",
            Prateleira::Melhores => "pela crítica do Metacritic",
        };
        list.text(tiny, x0 + s(1760.) - tiny.measure(conta), label_y + s(3.), conta, glass::FAINT);
    }
    let p = enter(1);
    list.shift_fade(estante, 0., lift(p), p);
    let cards_y = s(710.);
    let cw = s(196.);
    let ch = s(294.);
    let gap = s((1760. - 196. * CAPAS as f32) / (CAPAS - 1) as f32);
    let radius = s(10.);
    let shelf_on = (row_at - 1.0).clamp(0., 1.);
    for (pos, &id) in ui.home_games[..ui.home_count].iter().enumerate() {
        let i = id as usize;
        if i >= lib.len() { continue; }
        let at = list.mark();
        let cx = x0 + pos as f32 * (cw + gap);
        let focused = row == 2 && ui.console.selected == pos;
        if !cheia { list.alvo_foco(cx, cards_y, cw, ch, focused, |ui, i| { ui.console.row = 2; ui.console.selected = i; }, pos); }
        let e = m.shelf[pos].get(if focused { 1. } else { 0. });
        if lib.cover[i] >= 0 {
            list.cover_fill(cx, cards_y, cw, ch, lib.cover[i] as u32, radius);
        } else {
            crate::library_screen::capa_sem_arte(list, forte, lib.title(i), cx, cards_y, cw, ch, radius, scale);
        }
        if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|_| lib.source[i] == Source::Catalogue) {
            crate::library_screen::preco(list, t, small_b, p, cx + s(8.), cards_y + ch - s(8.), cw - s(16.), scale);
        }
        // Com o foco na prateleira, as outras capas recuam.
        list.rect(cx, cards_y, cw, ch, alpha(ink, 0.45 * shelf_on * (1.0 - e)), radius);
        let k = 1.0 + 0.07 * e - if focused { 0.05 * press } else { 0. };
        list.scale_from(at, cx + cw * 0.5, cards_y + ch * 0.5, k);
        let p = enter(2 + pos);
        list.shift_fade(at, 0., lift(p), p);
    }
    // Fora da prateleira, o filamento marca de qual capa é o destaque.
    if row != 2 && ui.home_count > 0 && ui.running_name.is_empty() {
        let pick = ui.console.pick.min(ui.home_count - 1) as f32;
        let p = enter(2);
        list.rect(x0 + pick * (cw + gap), cards_y + ch + s(10.), cw, s(4.), alpha(glass::BRASA, p), s(2.));
    }
    // A moldura do foco anda de capa em capa, por cima do cartão erguido.
    if row == 2 && ui.home_count > 0 {
        let ring = m.shelf_ring.get(ui.console.selected as f32);
        let k = 1.07 - 0.05 * press;
        let rw = cw * k + s(14.);
        let rh = ch * k + s(14.);
        let rx = x0 + ring * (cw + gap) + cw * 0.5 - rw * 0.5;
        let ry = cards_y + ch * 0.5 - rh * 0.5;
        list.bordered(rx, ry, rw, rh, crate::theme::TRANSPARENT, alpha(glass::BRASA, shelf_on), s(5.), radius * k + s(7.));
    }
    if ui.home_count == 0 {
        let recado = match ui.prateleira {
            Prateleira::Recentes => "Os jogos que você abrir ficam aqui, do mais recente para o mais antigo.",
            _ => "Esta lista mostra os jogos do Catálogo, e ainda não chegou nenhum dela. Na primeira vez leva alguns minutos.",
        };
        text(list, body, x0, cards_y, recado, s(1700.), glass::SOFT);
    }
    list.shift_fade(estante, 0., c * s(90.), some);
    if c > 0.999 { list.apagar(estante); }

    /* ---------------- legendas ---------------- */
    let at = list.mark();
    let fy = h - s(44.);
    let mut px = x0;
    if cheia {
        px += list.prompt(small, ui, px, fy, "[LB] [RB] Trocar de jogo", glass::TEXT) + s(28.);
        px += list.prompt(small, ui, px, fy, "[A] Ver jogo", glass::TEXT) + s(28.);
        px += list.prompt(small, ui, px, fy, "[LT] [RT] Trocar de lista", glass::TEXT) + s(28.);
        list.prompt(small, ui, px, fy, "[B] Voltar", glass::TEXT);
        // De que lista é, e em que capa dela está.
        let mut buf = [0u8; 80];
        let onde = escrito(&mut buf, format_args!("{}  ·  {} de {}", ui.prateleira.nome(), ui.console.selected + 1, ui.home_count));
        list.text(small_b, x0 + s(1760.) - small_b.measure(onde), fy, onde, glass::TEXT);
    } else {
        px += list.prompt(small, ui, px, fy, "[A] Abrir", glass::SOFT) + s(28.);
        px += list.prompt(small, ui, px, fy, "[LB] [RB] Ver os jogos em tela cheia", glass::SOFT) + s(28.);
        px += list.prompt(small, ui, px, fy, "[B] Voltar", glass::SOFT) + s(28.);
        list.text(small, px, fy, "Botão Xbox: menu rápido. Segure para trocar de aplicativo.", glass::FAINT);
    }
    let p = enter(9);
    list.shift_fade(at, 0., 0., p);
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
        let nome = if c.i == 0 { "Tungsten" } else { ui.janelas.get(c.i - 1).map_or("", |j| j.titulo.as_str()) };
        let fonte = if c.k > 0.8 { forte } else { small };
        text(list, fonte, c.x + s(18.) * c.k + id + s(14.) * c.k, c.y + (c.topo - fonte.line_height) * 0.5 + s(3.) * c.k, nome, c.w - id - s(60.) * c.k, glass::TEXT);
        // Por baixo da imagem ao vivo: o ícone grande, que aparece se o Windows não der imagem.
        let [px, py, pw, ph] = c.previa(scale);
        list.rect(px, py, pw, ph, glass::INK, r * 0.6);
        if c.i == 0 {
            let big = s(150.) * c.k;
            logo(list, ui, px + (pw - big) * 0.5, py + ph * 0.42 - big * 0.5, big);
            let rotulo = if ui.running_name.is_empty() { "Voltar para a Tungsten" } else { ui.running_name.as_str() };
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
        return home(list, t, atlas, fonts, lib, ui, w, h);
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

    if crate::jogo_atras::desenhar(list, ui, w, h) {
        /* POR CIMA DO JOGO: um véu, e a coluna da esquerda mais funda, onde ficam as letras
         * soltas. As outras páginas têm letra na tela toda, e o véu delas é inteiro. */
        let p = enter(0);
        if ui.console.page == Page::Quick {
            list.rect(0., 0., w, h, alpha(glass::INK, 0.30 * p), 0.);
            list.ramp(0., 0., w * 0.62, h, alpha(glass::INK, 0.62 * p), alpha(glass::INK, 0.), 0.);
        } else {
            list.rect(0., 0., w, h, alpha(glass::INK, 0.84 * p), 0.);
        }
    } else {
        glass::backdrop(list, w, h);
    }
    // O menu rápido é uma folha que ocupa a direita da tela, de cima a baixo.
    let bx = x + s(860.);
    if ui.console.page == Page::Quick {
        let at = list.mark();
        list.rect(bx - s(40.), 0., w - bx + s(40.), h, glass::CHAPA, 0.);
        let p = enter(0);
        list.shift_fade(at, (1. - p) * s(60.), 0., 1.);
    }
    logo(list, ui, x, s(40.), s(50.));
    let brand = atlas.font(fonts.brand);
    list.text_centered_y(brand, x + s(64.), s(40.), s(50.), "Tungsten", glass::TEXT);
    // A hora, a carga do controle e quem está jogando, encostados na margem.
    let mut fim = x + s(1760.) - body.measure(&ui.console_clock);
    list.text_centered_y(body, fim, s(40.), s(50.), &ui.console_clock, glass::TEXT);
    let bat = bateria_w(body, ui, scale, 1.);
    if bat > 0. {
        fim -= bat + s(30.);
        bateria(list, t, body, ui, fim, s(40.), s(50.), scale, 1., glass::TEXT, 0.);
    }
    if ui.console.page != Page::Quick || ui.xbox_status.is_none() {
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
    let marca = x + s(64.) + brand.measure("Tungsten") + s(40.);
    outras_baterias(list, t, body, ui, fim - s(30.), marca, s(40.), s(50.), scale);

    match ui.console.page {
        // A Home e a troca de aplicativo têm tela própria: ver home e alternar.
        Page::Home | Page::Switcher | Page::Tarefas | Page::Apps => {}
        Page::Quick => {
            let at = list.mark();
            let sem_jogo = ui.running_name.is_empty();
            let largura = s(760.);
            let nome = if sem_jogo { "Menu rápido" } else { ui.running_name.as_str() };
            let mut y = s(190.);
            for linha in title.wrap(nome, largura, 2).iter() {
                list.text(title, x, y, linha, glass::TEXT);
                y += title.line_height;
            }
            y += s(6.);
            let frase = if sem_jogo { "Nenhum jogo aberto." } else { "Aberto agora. B volta para ele." };
            text(list, body, x, y, frase, largura, glass::SOFT);
            y += body.line_height + s(44.);
            // O que está valendo agora: só aparece o que tem o que dizer.
            let gravando = if ui.capture.recording { t.red } else { glass::SOFT };
            for (linha, cor) in [(ui.audio.device.as_str(), glass::SOFT), (ui.audio.message.as_str(), t.yellow), (ui.console.message.as_str(), t.yellow), (ui.capture.message.as_str(), gravando)] {
                if linha.is_empty() { continue; }
                text(list, small, x, y, linha, largura, cor);
                y += small.line_height + s(14.);
            }
            // O download da vez, com a barra: o menu aberto por cima do jogo também o mostra.
            if let Some(d) = ui.downloads.iter().find(|d| d.cor == 0) {
                let conta = [d.percentual.as_str(), d.velocidade.as_str(), d.falta.as_str()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ");
                text(list, small, x, y, &format!("Baixando {}", d.titulo), largura, glass::TEXT);
                y += small.line_height + s(8.);
                text(list, small, x, y, &conta, largura, glass::SOFT);
                y += small.line_height + s(10.);
                list.rect(x, y, s(520.), s(6.), alpha(glass::WHITE, 0.16), s(3.));
                list.rect(x, y, (s(520.) * d.fracao).max(s(6.)), s(6.), glass::WHITE, s(3.));
            }
            /* O SEU PERFIL NO XBOX, como os amigos veem: online ou não, e o jogo em que a
             * conta aparece. Vem da API de presença do Xbox (ver `presenca_xbox.rs`). */
            if let Some((online, frase)) = ui.xbox_status.as_ref() {
                let d = s(72.);
                let cy = s(884.);
                if ui.avatar >= 0 {
                    list.icon(x, cy, d, d, ui.avatar as u32, d * 0.5);
                } else {
                    list.rect(x, cy, d, d, glass::CHAPA_ALTA, d * 0.5);
                    symbol(list, icons, icon::ACCOUNT, x + (d - s(34.)) * 0.5, cy + (d - s(34.)) * 0.5, s(34.), glass::SOFT);
                }
                let ponto = s(18.);
                let (px, py) = (x + d - ponto * 0.9, cy + d - ponto * 0.9);
                list.rect(px - s(4.), py - s(4.), ponto + s(8.), ponto + s(8.), glass::INK, (ponto + s(8.)) * 0.5);
                list.rect(px, py, ponto, ponto, if *online { t.green } else { glass::FAINT }, ponto * 0.5);
                let tx = x + d + s(24.);
                let alto = (d - forte.line_height - small.line_height - s(2.)) * 0.5;
                text(list, forte, tx, cy + alto, ui.gamertag.as_deref().unwrap_or("Seu perfil no Xbox"), largura - d - s(24.), glass::TEXT);
                text(list, small, tx, cy + alto + forte.line_height + s(2.), frase, largura - d - s(24.), if *online { glass::TEXT } else { glass::SOFT });
            }
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let by = s(150.);
            let bw = s(900.);
            let bh = s(84.);
            let pitch = s(92.);
            const A_VISTA: usize = 9;
            use crate::console_model::{QuickItem, QUICK_ITEMS};
            // Sem conquistas funcionando, o item diz o motivo (e fica apagado).
            let rotulo_conquistas = match &ui.conquistas_estado {
                _ if ui.running_name.is_empty() => "Conquistas do jogo".to_string(),
                Some(Ok(())) => "Conquistas do jogo".to_string(),
                Some(Err(motivo)) => format!("Conquistas não funcionam · {motivo}"),
                None => "Conquistas do jogo · verificando…".to_string(),
            };
            let label_of = |item: QuickItem| match item {
                QuickItem::Resume => "Retomar jogo",
                QuickItem::Overlay => "Overlay do jogo · RenoDX e DLSS",
                QuickItem::Home => "Ir para Home",
                QuickItem::Volume => "Volume",
                QuickItem::Mute => if ui.audio.muted { "Reativar áudio" } else { "Silenciar áudio" },
                QuickItem::EasyFps => "EasyFPS",
                QuickItem::Fans => "Ventoinhas · bomba e fans",
                QuickItem::Social => "Social · amigos, Discord e WhatsApp",
                QuickItem::Achievements => rotulo_conquistas.as_str(),
                QuickItem::Settings => "Configurações",
                QuickItem::CloseGame => "Fechar jogo",
                QuickItem::Power => "Energia",
                QuickItem::Screenshot => "Capturar imagem",
                QuickItem::Record => if ui.capture.recording { "Parar gravação" } else { "Gravar vídeo" },
            };
            // A lista rola de verdade, recortada na própria faixa.
            let sobra = QUICK_ITEMS.len().saturating_sub(A_VISTA) as f32;
            let start_at = m.list_scroll.get(ui.console.selected.saturating_sub(6) as f32).min(sobra);
            let sel_at = m.list.get(ui.console.selected as f32);
            list.set_clip_band(by - s(6.), by + pitch * A_VISTA as f32 + s(6.));
            let first = (start_at.floor() as usize).saturating_sub(1);
            let row_y = |i: f32| by + (i - start_at) * pitch;
            let pode = |item: QuickItem| match item {
                QuickItem::Resume | QuickItem::CloseGame | QuickItem::Screenshot | QuickItem::Record => !ui.running_name.is_empty() && !ui.capture.busy,
                QuickItem::Volume | QuickItem::Mute => ui.audio.available,
                // Só com o jogo aberto e o ReShade na pasta dele.
                QuickItem::Overlay => !ui.running_name.is_empty() && ui.overlay_jogo,
                QuickItem::Achievements => !ui.running_name.is_empty() && matches!(ui.conquistas_estado, Some(Ok(()))),
                _ => true,
            };
            // Num item que agora não faz nada, o foco fica só morno: o A não responde ali.
            let calor = QUICK_ITEMS.get(ui.console.selected).map_or(1., |&i| if pode(i) { 1. } else { 0.5 });
            list.clipped(|list| {
                glass::lens(list, bx + inset, row_y(sel_at) + inset, bw - inset * 2., bh - inset * 2., bh, calor);
                for (i, &item) in QUICK_ITEMS.iter().enumerate().skip(first).take(A_VISTA + 2) {
                    let y = row_y(i as f32);
                    list.alvo_clique(bx, y, bw, bh, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
                    let enabled = pode(item);
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.) * calor;
                    let glyph = match item {
                        QuickItem::Resume => icon::PLAY,
                        QuickItem::Overlay => icon::MONITOR,
                        QuickItem::Home => icon::HOME,
                        QuickItem::Volume => icon::VOLUME,
                        QuickItem::Mute => if ui.audio.muted { icon::VOLUME } else { icon::MUTE },
                        QuickItem::Settings => icon::SETTINGS,
                        QuickItem::CloseGame => icon::CLOSE,
                        QuickItem::Power => icon::POWER,
                        QuickItem::Screenshot => icon::CAMERA,
                        QuickItem::Record => if ui.capture.recording { icon::STOP } else { icon::VIDEO },
                        QuickItem::EasyFps => icon::SPEED,
                        QuickItem::Fans => icon::COOL,
                        QuickItem::Social => icon::ACCOUNT,
                        QuickItem::Achievements => icon::STAR,
                    };
                    // Apagado também por cima da brasa: a tinta fica a meio caminho.
                    let ink = if enabled { glass::letra(glass::TEXT, e) } else { mix_color(alpha(glass::FAINT, 0.7), glass::SOFT, e) };
                    symbol(list, icons, glyph, bx + s(26.), y + (bh - s(32.)) * 0.5, s(32.), ink);
                    let room = if item == QuickItem::Volume { s(190.) } else { s(790.) };
                    text(list, body, bx + s(82.), y + (bh - body.line_height) * 0.5, label_of(item), room, ink);
                    if item == QuickItem::Volume {
                        let p = ui.audio.percent.min(100);
                        let cor = if ui.audio.muted { glass::FAINT } else { glass::TEXT };
                        glass::trilho(list, bx + s(290.), y + (bh - s(10.)) * 0.5, s(420.), s(10.), p as f32 / 100., cor, e);
                        let digits = [b'0' + p / 100, b'0' + p / 10 % 10, b'0' + p % 10, b'%'];
                        let start = if p >= 100 { 0 } else if p >= 10 { 1 } else { 2 };
                        let valor = std::str::from_utf8(&digits[start..]).unwrap_or("");
                        list.text(body, bx + s(806.) - body.measure(valor), y + (bh - body.line_height) * 0.5, valor, ink);
                        list.controller_icon(ui, crate::controller_glyphs::Button::Dpad, bx + bw - s(62.), y + (bh - s(36.)) * 0.5, s(36.), glass::TEXT);
                    }
                }
            });
            // Há mais opções do que cabem: um trilho fino diz onde a lista está.
            if sobra > 0. {
                let total = pitch * A_VISTA as f32 - (pitch - bh);
                let parte = total * A_VISTA as f32 / QUICK_ITEMS.len() as f32;
                list.rect(bx + bw + s(20.), by + (total - parte) * start_at / sobra, s(4.), parte, alpha(glass::WHITE, 0.28), s(2.));
            }
        }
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
                ("Lados mudam de 5 em 5%. A alterna entre o automático da BIOS e um valor fixo. Ao fechar o Tungsten, tudo volta ao automático.", glass::SOFT)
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
                    _ => "Salve seu progresso. Os aplicativos receberão o pedido de encerramento.",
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
fn bateria_w(f: &Font, ui: &UiState, scale: f32, k: f32) -> f32 {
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
fn outras_baterias(list: &mut QuadList, t: &Theme, f: &Font, ui: &UiState, mut fim: f32, limite: f32, top: f32, h: f32, scale: f32) {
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
fn bateria(list: &mut QuadList, t: &Theme, f: &Font, ui: &UiState, x: f32, top: f32, h: f32, scale: f32, k: f32, ink: Color, calor: f32) {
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
