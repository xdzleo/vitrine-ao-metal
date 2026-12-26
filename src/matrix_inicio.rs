//! A tela inicial do tema Matrix (ver `matrix.rs`).
use crate::{
    console_layout::{bateria, bateria_w, escrito, text, CAPAS},
    glass,
    layout::{Fonts, Quad, QuadList, UiState},
    library::{Library, Source},
    listas::Prateleira,
    motion,
    settings_screen::symbol,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color, Theme},
};

/// A tela inicial. A arte do jogo em destaque ocupa o alto e some no preto célula por célula;
/// embaixo fica a prateleira, sobre o campo de pontos do tema. O destaque é sempre o jogo em
/// foco. As fileiras são as de sempre: 0 o menu, 1 o destaque, 2 a prateleira.
#[allow(clippy::too_many_arguments)]
pub fn desenha(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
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
    // Leitura: escuro à esquerda, desvanecendo até passar do meio.
    list.ramp(0., 0., (w * 0.68).round(), art_h, alpha(ink, motion::mix(0.94, 0.45, c)), alpha(ink, 0.0), 0.);
    // O alto também: numa arte branca, a hora, o nome e a bateria sumiam.
    list.facho(0., 0., w, s(210.), alpha(ink, 0.80));
    // O pé da arte se desfaz em células; daí para baixo é o fundo do tema, que clareia aos poucos.
    let sombra = art_h * motion::mix(0.40, 0.52, c);
    if c < 0.999 { crate::matrix::desfaz(list, 0., sombra, w, art_h - sombra + 1., alpha(ink, some), s(18.), false); }
    if c > 0.001 { list.shade(0., sombra, w, art_h - sombra + 1., alpha(ink, 0.92 * c), 0.); }
    list.facho(0., art_h, w, h - art_h, ink);

    /* ---------------- topo: marca, menu, perfil ---------------- */
    let at_top = list.mark();
    let top = s(36.);
    let bar_h = s(60.);
    let brand = atlas.font(fonts.brand);
    if ui.console_art {
        list.push(Quad { rect: [x0, top + s(6.), s(48.), s(48.)], fill: [1.; 4], params: [s(10.), 0., 8., 0.], uv: [0., 0., 1., 1.], ..Default::default() });
    }
    let marca_w = list.text(brand, x0 + s(64.), top + (bar_h - brand.line_height) * 0.5, crate::NOME, glass::TEXT);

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
    let mut pen = x0 + s(64.) + marca_w + s(38.);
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
    // Os três da direita dividem uma chapa: são da pessoa e do sistema, e não do menu.
    list.rect(xs[5] - s(4.), top - s(4.), xs[7] + ws[7] - xs[5] + s(8.), bar_h + s(8.), alpha(glass::CHAPA, 0.82), s(12.));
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
    let ficha_h = s(36.);
    let fatos_h = if game.is_some() { ficha_h + s(16.) } else { 0. };
    let meta_h = if meta.is_empty() { 0. } else { tiny.line_height + s(4.) };
    // O bloco cresce para cima: o pé dele fica sempre no mesmo lugar, junto do botão.
    // Na tela cheia ele desce até a legenda, sem a frase e sem o botão: a arte é o assunto.
    let by = motion::mix(s(556.), h - s(72.), c);
    let mut y = by - s(26.) - (body.line_height * frase.len() as f32 + s(14.)) * some - meta_h - fatos_h - titulo_h - s(4.);
    if curto {
        list.text(big, tx - s(4.), y, name, glass::TEXT);
    } else {
        for (n, line) in linhas.iter().enumerate() {
            list.text(mid, tx - s(2.), y + mid.line_height * n as f32, line, glass::TEXT);
        }
    }
    y += titulo_h + s(8.);
    if let Some(i) = game {
        // Os fatos, cada um na sua chapa. O que é estado leva a cor do estado.
        let mut cx = tx;
        let ficha = |list: &mut QuadList, cx: &mut f32, texto: &str, cor: Color| {
            let fw = tiny_b.measure(texto) + s(26.);
            list.rect(*cx, y, fw, ficha_h, alpha(glass::CHAPA_ALTA, 0.88), s(6.));
            list.text_centered_y(tiny_b, *cx + s(13.), y, ficha_h, texto, cor);
            *cx += fw + s(8.);
        };
        ficha(list, &mut cx, if running { "Aberto agora" } else if crate::retomar::guardado(lib.target(i)) { "Guardado no SSD" } else if no_catalogo { "No Catálogo" } else { "Instalado" }, if running { glass::BRASA } else { glass::TEXT });
        if !no_catalogo { ficha(list, &mut cx, lib.source[i].label(), glass::TEXT); }
        let nota = ui.listas.notas.get(&lib.appid[i]).copied().unwrap_or_default();
        let critica = info.map_or(0, |i| i.metacritic as u32).max(nota.meta as u32);
        let mut buf = [0u8; 64];
        if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| no_catalogo && !p.agora.is_empty()) {
            ficha(list, &mut cx, &p.agora, glass::TEXT);
            if !p.desconto.is_empty() { ficha(list, &mut cx, escrito(&mut buf, format_args!("{} (era {})", p.desconto, p.antes)), t.green); }
        }
        if critica > 0 {
            let cor = match critica { 75.. => t.green, 50.. => t.yellow, _ => t.red };
            ficha(list, &mut cx, escrito(&mut buf, format_args!("Metacritic {critica}")), cor);
        }
        if nota.total > 0 {
            ficha(list, &mut cx, escrito(&mut buf, format_args!("{}% positivas na Steam", nota.pct)), glass::TEXT);
        }
        if ui.prateleira == Prateleira::Lancamentos && nota.data > 0 {
            let (ano, mes, dia) = (nota.data / 10_000, nota.data / 100 % 100, nota.data % 100);
            ficha(list, &mut cx, escrito(&mut buf, format_args!("Saiu em {dia:02}/{mes:02}/{ano}")), glass::TEXT);
        }
        if info.is_some_and(|i| i.controller == 2) {
            ficha(list, &mut cx, "Suporte total a controle", glass::TEXT);
        }
        y += fatos_h;
    }
    if !meta.is_empty() {
        text(list, tiny, tx, y, &meta, s(980.), glass::SOFT);
        y += meta_h;
    }
    y += s(10.);
    for line in frase.iter().filter(|_| some > 0.02) {
        list.text(body, tx, y, line, alpha(glass::TEXT, 0.88 * some * some));
        y += body.line_height;
    }
    list.shift_fade(at, (1.0 - fp) * s(40.) * m.feature_dir, 0., fp);

    // O botão principal: chapa em repouso, incandescente com o foco, afunda no toque.
    let at_btn = list.mark();
    let hero_on = m.hero.get(if row == 1 { 1. } else { 0. });
    let action = if running { "[A] Retomar" } else if game.is_some() { "[A] Ver jogo" } else { "[A] Abrir biblioteca" };
    let bh = s(66.);
    let prova = list.mark();
    let bw = list.prompt(forte, ui, 0., 0., action, glass::TEXT) + s(64.);
    list.truncate(prova);
    list.rect(tx, by, bw, bh, alpha(glass::CHAPA_ALTA, 0.96), s(10.));
    glass::lens(list, tx, by, bw, bh, s(10.), hero_on);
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
    let label_y = s(650.);
    /* AS LISTAS DA PRATELEIRA, pelo nome, entre os gatilhos que as trocam. */
    {
        let mut lx = x0;
        let gatilho = |list: &mut QuadList, x: f32, qual: &str| list.prompt(tiny, ui, x, label_y + (forte.line_height - tiny.line_height) * 0.5, qual, glass::FAINT);
        lx += gatilho(list, lx, "[LT]") + s(18.);
        for (n, qual) in Prateleira::TODAS.into_iter().enumerate() {
            let aqui = qual == ui.prateleira;
            let lw = list.text(forte, lx, label_y, qual.nome(), if aqui { glass::TEXT } else { glass::FAINT });
            if aqui { list.rect(lx, label_y + forte.line_height + s(4.), lw, s(5.), glass::BRASA, s(2.)); }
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
        list.rect(x0 + pick * (cw + gap), cards_y + ch + s(10.), cw, s(5.), alpha(glass::BRASA, p), s(2.));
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
