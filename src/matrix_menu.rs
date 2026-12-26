//! O menu rápido do tema Matrix (ver `matrix.rs`): à esquerda, o que está acontecendo agora; à
//! direita, a lista, numa chapa solta da borda. A ordem, os botões e o que cada item faz moram
//! em `console_model.rs`.
use crate::{
    console_layout::{bateria, bateria_w, logo, outras_baterias, text},
    console_model::{QuickItem, QUICK_ITEMS},
    glass,
    layout::{Fonts, QuadList, UiState},
    motion::{self, mix_color},
    settings_screen::symbol,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Theme},
};

/// Quantas linhas cabem sem rolar.
const A_VISTA: usize = 9;

fn glifo(item: QuickItem, ui: &UiState) -> char {
    match item {
        QuickItem::Resume => icon::PLAY,
        QuickItem::Overlay => icon::MONITOR,
        QuickItem::Dlss5 => icon::VIDEO,
        QuickItem::Guardados => icon::REFRESH,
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
    }
}

#[allow(clippy::too_many_arguments)]
pub fn desenha(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let scale = (w / 1920.).min(h / 1080.);
    let s = |x: f32| x * scale;
    let x = (w - s(1760.)) * 0.5;
    let body = atlas.font(fonts.sub);
    let forte = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let title = atlas.font(fonts.detail_title);
    let icons = atlas.font(fonts.system_icons);
    let m = &ui.motion;
    let enter = |k: usize| m.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(28.);
    let inset = s(4.) * motion::bump(m.press.linear(0., motion::PRESS));

    let por_cima = crate::jogo_atras::desenhar(list, ui, w, h);
    if por_cima {
        // POR CIMA DO JOGO: um véu leve, e a coluna da esquerda mais funda, onde a letra é solta.
        let p = enter(0);
        list.rect(0., 0., w, h, alpha(glass::INK, 0.30 * p), 0.);
        list.ramp(0., 0., w * 0.62, h, alpha(glass::INK, 0.80 * p), alpha(glass::INK, 0.), 0.);
    } else {
        glass::backdrop(list, w, h);
    }

    // A chapa da lista, solta das bordas da tela.
    let (bx, by, bw) = (x + s(860.), s(150.), s(900.));
    let (bh, pitch) = (s(84.), s(92.));
    let folga = s(20.);
    let (px, py) = (bx - folga, by - folga);
    let (pw, ph) = (bw + folga * 2., pitch * A_VISTA as f32 - (pitch - bh) + folga * 2.);

    let cabeca = list.mark();
    logo(list, ui, x, s(40.), s(50.));
    let brand = atlas.font(fonts.brand);
    list.text_centered_y(brand, x + s(66.), s(40.), s(50.), crate::NOME, glass::TEXT);
    let mut fim = x + s(1760.) - body.measure(&ui.console_clock);
    list.text_centered_y(body, fim, s(40.), s(50.), &ui.console_clock, glass::TEXT);
    let bat = bateria_w(body, ui, scale, 1.);
    if bat > 0. {
        fim -= bat + s(30.);
        bateria(list, t, body, ui, fim, s(40.), s(50.), scale, 1., glass::TEXT, 0.);
    }
    if ui.xbox_status.is_none() {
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
    outras_baterias(list, t, body, ui, fim - s(30.), x + s(66.) + brand.measure(crate::NOME) + s(40.), s(40.), s(50.), scale);
    let p = enter(0);
    list.shift_fade(cabeca, 0., 0., p);

    /* ---------------- a coluna do agora ---------------- */
    let at = list.mark();
    let sem_jogo = ui.running_name.is_empty();
    let largura = s(740.);
    let nome = if sem_jogo { "Menu rápido" } else { ui.running_name.as_str() };
    let mut y = s(178.);
    for linha in title.wrap(nome, largura, 2).iter() {
        list.text(title, x, y, linha, glass::TEXT);
        y += title.line_height;
    }
    y += s(6.);
    if !sem_jogo {
        list.rect(x, y + (body.line_height - s(12.)) * 0.5, s(12.), s(12.), glass::BRASA, s(3.));
    }
    let frase = if sem_jogo { "Nenhum jogo aberto." } else { "Aberto agora. B volta para ele." };
    text(list, body, x + if sem_jogo { 0. } else { s(26.) }, y, frase, largura, glass::SOFT);
    y += body.line_height + s(40.);
    // O que está valendo agora, uma chapa para cada coisa: só aparece o que tem o que dizer.
    let gravando = if ui.capture.recording { t.red } else { glass::SOFT };
    let avisos = [
        (icon::VOLUME, ui.audio.device.as_str(), glass::TEXT),
        (icon::VOLUME, ui.audio.message.as_str(), t.yellow),
        (icon::SETTINGS, ui.console.message.as_str(), t.yellow),
        (icon::VIDEO, ui.capture.message.as_str(), gravando),
    ];
    let lado = s(28.);
    for (g, linha, cor) in avisos.into_iter().filter(|a| !a.1.is_empty()) {
        let alto = s(60.);
        let lw = (small.measure(linha) + s(94.)).min(largura);
        list.rect(x, y, lw, alto, alpha(glass::CHAPA, 0.86), s(10.));
        symbol(list, icons, g, x + s(20.), y + (alto - lado) * 0.5, lado, glass::SOFT);
        text(list, small, x + s(66.), y + (alto - small.line_height) * 0.5, linha, lw - s(86.), cor);
        y += alto + s(12.);
    }
    // O download da vez, com a barra: o menu aberto por cima do jogo também o mostra.
    if let Some(d) = ui.downloads.iter().find(|d| d.cor == 0) {
        let conta = [d.percentual.as_str(), d.velocidade.as_str(), d.falta.as_str()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        let (cw, ch) = (s(600.), small.line_height * 2. + s(62.));
        list.rect(x, y, cw, ch, alpha(glass::CHAPA, 0.86), s(10.));
        symbol(list, icons, icon::DOWNLOAD, x + s(20.), y + s(16.), lado, glass::SOFT);
        text(list, small, x + s(66.), y + s(16.), &format!("Baixando {}", d.titulo), cw - s(86.), glass::TEXT);
        text(list, small, x + s(66.), y + s(16.) + small.line_height + s(4.), &conta, cw - s(86.), glass::SOFT);
        glass::filamento(list, x + s(20.), y + ch - s(24.), cw - s(40.), s(8.), d.fracao);
    }
    /* O SEU PERFIL NO XBOX, como os amigos veem: online ou não, e o jogo em que a conta aparece.
     * Vem da API de presença do Xbox (ver `presenca_xbox.rs`). */
    if let Some((online, frase)) = ui.xbox_status.as_ref() {
        let d = s(64.);
        let alto = d + s(32.);
        let cy = py + ph - alto;
        let tx = x + s(16.) + d + s(24.);
        let tag = ui.gamertag.as_deref().unwrap_or("Seu perfil no Xbox");
        let cw = (forte.measure(tag).max(small.measure(frase)) + s(16.) + d + s(24.) + s(32.)).min(largura);
        list.rect(x, cy, cw, alto, alpha(glass::CHAPA, 0.86), s(10.));
        if ui.avatar >= 0 {
            list.icon(x + s(16.), cy + s(16.), d, d, ui.avatar as u32, d * 0.5);
        } else {
            list.rect(x + s(16.), cy + s(16.), d, d, glass::CHAPA_ALTA, d * 0.5);
            symbol(list, icons, icon::ACCOUNT, x + s(16.) + (d - s(32.)) * 0.5, cy + s(16.) + (d - s(32.)) * 0.5, s(32.), glass::SOFT);
        }
        let ponto = s(16.);
        let (px, py) = (x + s(16.) + d - ponto * 0.9, cy + s(16.) + d - ponto * 0.9);
        list.rect(px - s(4.), py - s(4.), ponto + s(8.), ponto + s(8.), glass::INK, (ponto + s(8.)) * 0.5);
        list.rect(px, py, ponto, ponto, if *online { t.green } else { glass::FAINT }, ponto * 0.5);
        let topo = (alto - forte.line_height - small.line_height - s(2.)) * 0.5;
        text(list, forte, tx, cy + topo, tag, x + cw - tx - s(16.), glass::TEXT);
        text(list, small, tx, cy + topo + forte.line_height + s(2.), frase, x + cw - tx - s(16.), if *online { glass::TEXT } else { glass::SOFT });
    }
    let p = enter(1);
    list.shift_fade(at, 0., lift(p), p);

    /* ---------------- a lista ---------------- */
    let folha = list.mark();
    list.rect(px, py, pw, ph, alpha(glass::CHAPA, if por_cima { 0.94 } else { 0.86 }), s(10.));
    // Sem conquistas funcionando, o item diz o motivo (e fica apagado).
    let rotulo_conquistas = match &ui.conquistas_estado {
        _ if sem_jogo => "Conquistas do jogo".to_string(),
        Some(Ok(())) => "Conquistas do jogo".to_string(),
        Some(Err(motivo)) => format!("Conquistas não funcionam · {motivo}"),
        None => "Conquistas do jogo · verificando…".to_string(),
    };
    let rotulo_guardados = match crate::retomar::resumo() { r if r.is_empty() => "Quick resume (experimental)".to_string(), r => format!("Quick resume · {r}") };
    let label_of = |item: QuickItem| match item {
        QuickItem::Resume => "Retomar jogo",
        QuickItem::Overlay => "Overlay do jogo · RenoDX e DLSS",
        QuickItem::Dlss5 => match ui.dlss5.as_ref().map(crate::dlss5::Vista::resumo) {
            Some("Ligado") => "DLSS 5 · ligado",
            Some("Desligado") => "DLSS 5 · desligado",
            _ => "DLSS 5",
        },
        QuickItem::Guardados => rotulo_guardados.as_str(),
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
    let pode = |item: QuickItem| match item {
        QuickItem::Resume | QuickItem::CloseGame | QuickItem::Screenshot | QuickItem::Record => !sem_jogo && !ui.capture.busy,
        QuickItem::Volume | QuickItem::Mute => ui.audio.available,
        // Só com o jogo aberto e o ReShade na pasta dele.
        QuickItem::Overlay => !sem_jogo && ui.overlay_jogo,
        QuickItem::Dlss5 => !sem_jogo && ui.dlss5.is_some(),
        QuickItem::Guardados => ui.tem_quick_resume,
        QuickItem::Achievements => !sem_jogo && matches!(ui.conquistas_estado, Some(Ok(()))),
        _ => true,
    };
    // A lista rola de verdade, recortada na própria chapa.
    let sobra = QUICK_ITEMS.len().saturating_sub(A_VISTA) as f32;
    let start_at = m.list_scroll.get(ui.console.selected.saturating_sub(6) as f32).min(sobra);
    let sel_at = m.list.get(ui.console.selected as f32);
    list.set_clip_band(py + s(2.), py + ph - s(2.));
    let first = (start_at.floor() as usize).saturating_sub(1);
    let row_y = |i: f32| by + (i - start_at) * pitch;
    // Num item que agora não faz nada, o foco fica só morno: o A não responde ali.
    let calor = QUICK_ITEMS.get(ui.console.selected).map_or(1., |&i| if pode(i) { 1. } else { 0.5 });
    list.clipped(|list| {
        glass::lens(list, bx + inset, row_y(sel_at) + inset, bw - inset * 2., bh - inset * 2., s(10.), calor);
        for (i, &item) in QUICK_ITEMS.iter().enumerate().skip(first).take(A_VISTA + 2) {
            let y = row_y(i as f32);
            list.alvo_clique(bx, y, bw, bh, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
            let enabled = pode(item);
            let perto = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
            let e = perto * calor;
            // Apagado também por cima da luz: a tinta fica a meio caminho.
            let ink = if enabled { glass::letra(glass::TEXT, e) } else { mix_color(alpha(glass::FAINT, 0.7), glass::SOFT, e) };
            // O ícone mora numa célula; com o foco ela escurece, e o ícone continua claro.
            let d = s(56.);
            let (qx, qy) = (bx + s(14.), y + (bh - d) * 0.5);
            let aceso = (e * 2. - 1.).max(0.);
            list.rect(qx, qy, d, d, alpha(mix_color(glass::CHAPA_ALTA, glass::TINTA, aceso), if enabled { 0.96 } else { 0.5 }), s(10.));
            let cor = if enabled { mix_color(glass::TEXT, glass::BRASA, aceso) } else { ink };
            symbol(list, icons, glifo(item, ui), qx + (d - s(30.)) * 0.5, qy + (d - s(30.)) * 0.5, s(30.), cor);
            let tx = bx + s(94.);
            let room = if item == QuickItem::Volume { s(180.) } else { s(770.) };
            text(list, body, tx, y + (bh - body.line_height) * 0.5, label_of(item), room, ink);
            if item == QuickItem::Volume {
                let p = ui.audio.percent.min(100);
                let cor = if ui.audio.muted { glass::FAINT } else { glass::TEXT };
                glass::trilho(list, bx + s(300.), y + (bh - s(10.)) * 0.5, s(410.), s(10.), p as f32 / 100., cor, e);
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
        let total = ph - s(40.);
        let parte = total * A_VISTA as f32 / QUICK_ITEMS.len() as f32;
        list.rect(px + pw + s(12.), py + s(20.), s(4.), total, alpha(glass::WHITE, 0.08), s(2.));
        list.rect(px + pw + s(12.), py + s(20.) + (total - parte) * start_at / sobra, s(4.), parte, alpha(glass::WHITE, 0.45), s(2.));
    }
    // A chapa e a lista chegam juntas, da direita.
    let p = enter(0);
    list.shift_fade(folha, (1. - p) * s(60.), 0., p);

    list.prompt(small, ui, x, h - s(44.), "[DPAD] Navegar   [A] Confirmar   [B] Voltar", glass::SOFT);
}
