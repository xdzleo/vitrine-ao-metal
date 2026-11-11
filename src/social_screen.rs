//! A tela de amigos do Xbox: a lista à esquerda e a conversa à direita, como no
//! guia do console. Só desenha: o estado vem de `ui.social`, e nada aqui aloca
//! por mensagem — a quebra de linha anda por fatias do próprio texto.
use crate::{
    console_layout::text,
    glass,
    layout::{Fonts, QuadList, UiState},
    library_screen::{footer, frame, FOOT_GAP, FOOT_H},
    motion::{self, mix_color},
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font},
    theme::{alpha, Color, Theme},
    discord::Estado,
    xbox_social::{Pessoa, ABAS, ABA_DISCORD, ABA_WHATSAPP},
};

/// Chama `cada` com cada linha de `texto` que cabe em `max`, sem alocar.
pub fn quebrar(font: &Font, texto: &str, max: f32, mut cada: impl FnMut(&str)) {
    for paragrafo in texto.split('\n') {
        let mut inicio = 0;
        let mut fim = 0;
        let mut largura = 0.0;
        let espaco = font.glyph(' ').advance;
        let mut vazio = true;
        for (i, palavra) in palavra_a_palavra(paragrafo) {
            let w = font.measure(palavra);
            if !vazio && largura + espaco + w > max {
                cada(&paragrafo[inicio..fim]);
                vazio = true;
            }
            if vazio {
                // Uma palavra maior que a linha é cortada por letra.
                if w > max {
                    let mut corte = i;
                    let mut acum = 0.0;
                    for (j, c) in palavra.char_indices() {
                        let a = font.glyph(c).advance;
                        if acum + a > max && j > 0 {
                            cada(&paragrafo[corte..i + j]);
                            corte = i + j;
                            acum = 0.0;
                        }
                        acum += a;
                    }
                    inicio = corte;
                    fim = i + palavra.len();
                    largura = acum;
                } else {
                    inicio = i;
                    fim = i + palavra.len();
                    largura = w;
                }
                vazio = false;
            } else {
                fim = i + palavra.len();
                largura += espaco + w;
            }
        }
        if !vazio || paragrafo.is_empty() {
            cada(&paragrafo[inicio..fim]);
        }
    }
}

fn palavra_a_palavra(s: &str) -> impl Iterator<Item = (usize, &str)> {
    s.split(' ').scan(0usize, |pos, p| {
        let i = *pos;
        *pos += p.len() + 1;
        Some((i, p))
    }).filter(|(_, p)| !p.is_empty())
}

/// Escreve `texto` quebrando as linhas em `max`; devolve o `y` de baixo.
fn paragrafo(list: &mut QuadList, font: &Font, x: f32, mut y: f32, texto: &str, max: f32, cor: Color) -> f32 {
    quebrar(font, texto, max, |l| {
        list.text(font, x, y, l, cor);
        y += font.line_height;
    });
    y
}

/// Os sinais de entrega de uma mensagem minha, a partir de `x`: um tique (enviada),
/// dois (entregue), dois azuis (lida). Devolve a largura ocupada.
fn sinais(list: &mut QuadList, icons: &Font, x: f32, y: f32, linha: f32, estado: u8, s: f32) -> f32 {
    if estado == 0 {
        return 0.0;
    }
    let g = 19.0 * s;
    let cor = if estado >= 3 { crate::theme::rgb(0x4fc3f7) } else { alpha(glass::WHITE, 0.85) };
    let gy = y + (linha - g) * 0.5;
    crate::settings_screen::symbol(list, icons, crate::system_icons::CHECK, x, gy, g, cor);
    if estado >= 2 {
        crate::settings_screen::symbol(list, icons, crate::system_icons::CHECK, x + 8.0 * s, gy, g, cor);
        return g + 8.0 * s;
    }
    g
}

/// Largura que os sinais vão ocupar (para o balão reservar o lugar).
fn largura_sinais(estado: u8, s: f32) -> f32 {
    match estado {
        0 => 0.0,
        1 => 19.0 * s + 6.0 * s,
        _ => 27.0 * s + 6.0 * s,
    }
}

fn contar_linhas(font: &Font, texto: &str, max: f32) -> usize {
    let mut n = 0;
    quebrar(font, texto, max, |_| n += 1);
    n.max(1)
}

#[allow(clippy::too_many_arguments)]
fn foto(list: &mut QuadList, x: f32, y: f32, d: f32, slot: i32, cor: Color, s: f32) {
    if slot >= 0 {
        list.icon(x, y, d, d, slot as u32, d * 0.5);
    } else {
        glass::orb(list, x, y, d, cor, s);
    }
}

/// A foto ou o vídeo aberto, na tela cheia, por cima de tudo.
fn visor(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, v: &crate::xbox_social::Visor, width: f32, height: f32, s: f32) {
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    list.rect(0.0, 0.0, width, height, alpha(glass::INK, 1.0), 0.0);
    // O quadro de 16:9 inteiro (as barras pretas já vêm na textura).
    let rodape = 96.0 * s;
    let (mw, mh) = (width - 80.0 * s, height - rodape - 80.0 * s);
    let (w, h) = if mw / mh > 16.0 / 9.0 { (mh * 16.0 / 9.0, mh) } else { (mw, mw * 9.0 / 16.0) };
    let (x, y) = ((width - w) * 0.5, 40.0 * s + (mh - h) * 0.5);
    let falhou = ui.social.whatsapp.midias_falharam.contains(&v.arte);
    let mostrando = v.no_disco && ui.media_ready && (v.status == 2 || v.status == 4);
    if mostrando {
        list.media(x, y, w, h, 1.0, 0.5, 0.0);
    }
    let centro = |list: &mut QuadList, texto: &str| {
        let tw = body.measure(texto);
        list.text(body, (width - tw) * 0.5, y + (h - body.line_height) * 0.5, texto, glass::SOFT);
    };
    if falhou && !v.no_disco {
        centro(list, "Não deu para baixar. O WhatsApp apaga do servidor a mídia antiga.");
    } else if !v.no_disco {
        centro(list, if v.video { "Baixando o vídeo..." } else { "Baixando a foto..." });
    } else if v.status == 3 {
        centro(list, "Não deu para abrir este arquivo.");
    } else if !mostrando {
        centro(list, "Carregando...");
    }
    // Parado ou no fim: o botão de play no meio.
    if mostrando && v.video && (v.pausado || v.status == 4) {
        let d = 96.0 * s;
        glass::orb(list, (width - d) * 0.5, y + (h - d) * 0.5, d, glass::WHITE, s);
        crate::settings_screen::symbol(list, icons, crate::system_icons::PLAY, (width - d) * 0.5 + d * 0.3, y + (h - d) * 0.5 + d * 0.3, d * 0.4, glass::TEXT);
    }
    // O rodapé: quem mandou, a legenda e os botões.
    let ry = height - rodape;
    let quem = if v.hora.is_empty() { v.autor.clone() } else if v.autor.is_empty() { v.hora.clone() } else { format!("{} · {}", v.autor, v.hora) };
    list.text(micro_bold, 48.0 * s, ry + 8.0 * s, &quem, glass::TEXT);
    if !v.legenda.is_empty() {
        text(list, body, 48.0 * s, ry + 8.0 * s + micro_bold.line_height + 4.0 * s, &v.legenda, width * 0.55, glass::SOFT);
    }
    let dica = if !v.video || !v.no_disco {
        "[B] Fechar".to_string()
    } else if v.status == 4 {
        "[A] Ver de novo   [B] Fechar".to_string()
    } else if v.pausado {
        "[A] Continuar   [B] Fechar".to_string()
    } else {
        "[A] Pausar   [B] Fechar".to_string()
    };
    let dw = micro.measure(&dica.replace("[A]", "AA").replace("[B]", "BB"));
    list.prompt(micro, ui, width - 48.0 * s - dw, ry + 16.0 * s, &dica, glass::TEXT);
}

/* AS TRÊS COLUNAS, em pixels de 1080p: a trilha das abas, a lista e o painel.
 * O direcional anda entre elas (esquerda e direita) e dentro delas (cima e baixo). */
const TRILHA_W: f32 = 268.0;
const LISTA_W: f32 = 540.0;
const VAO: f32 = 24.0;
/// O nome curto de cada aba na trilha (o comprido vai no título).
const ROTULOS: [&str; ABAS.len()] = ["Amigos", "Pedidos", "Adicionar", "Discord", "WhatsApp"];
const WHATSAPP_COR: Color = [0.145, 0.827, 0.400, 1.0];

/// A cor de cada aba: a do serviço. É ela que acende o foco, os balões e o fundo.
fn cor_da_aba(aba: usize) -> Color {
    match aba {
        ABA_DISCORD => DISCORD_COR,
        ABA_WHATSAPP => WHATSAPP_COR,
        _ => glass::tint(5),
    }
}

fn icone_da_aba(aba: usize) -> char {
    match aba {
        0 => icon::ACCOUNT,
        1 => icon::LINK,
        2 => icon::ADD,
        ABA_DISCORD => icon::GAME,
        _ => icon::PHONE,
    }
}

/// A bolinha vermelha com a contagem (o que espera a pessoa).
fn contagem(list: &mut QuadList, font: &Font, theme: &Theme, x: f32, cy: f32, n: usize, s: f32) {
    let d = 28.0 * s;
    list.rect(x, cy - d * 0.5, d, d, theme.red, d * 0.5);
    let num = if n > 9 { "9+".to_string() } else { n.to_string() };
    list.text(font, x + (d - font.measure(&num)) * 0.5, cy - font.line_height * 0.5, &num, glass::TEXT);
}

/// A inicial de quem não tem foto, dentro do círculo.
fn inicial(list: &mut QuadList, font: &Font, x: f32, y: f32, d: f32, nome: &str) {
    let letra: String = nome.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    if letra.chars().next().is_some_and(|c| font.has(c)) {
        list.text(font, x + (d - font.measure(&letra)) * 0.5, y + (d - font.line_height) * 0.5, &letra, glass::TEXT);
    }
}

/// O que o A faz com a mensagem em foco (ou com a caixa de escrever).
fn principal_da_mensagem(t: &crate::xbox_social::Tela) -> &'static str {
    match t.mensagem_em_foco() {
        Some(m) if t.aba == ABA_WHATSAPP && !m.arquivo.is_empty() => if m.video { "Ver o vídeo" } else { "Abrir a foto" },
        Some(m) if t.aba == ABA_WHATSAPP && !m.id.is_empty() => "Responder",
        _ => "Escrever",
    }
}

pub fn draw(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let f = frame(width, height);
    let s = f.s;
    let t = &ui.social;
    let accent = cor_da_aba(t.aba);
    glass::backdrop_with_art(list, width, height, accent, 0.55, if ui.console_art { 0.16 } else { 0.0 });

    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    let r = &t.retrato;
    let enter = |k: usize| ui.motion.screen_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let online = theme.green;

    /* ---------------- o título ---------------- */
    let at = list.mark();
    let ty = 48.0 * s;
    // Discord e WhatsApp dividem o desenho: `d` é o retrato do que está aberto.
    let d = t.servico().unwrap_or(&t.discord);
    let no_discord = t.servico().is_some();
    let no_zap = t.aba == ABA_WHATSAPP;
    let servico = if no_zap { "WhatsApp" } else { "Discord" };
    // O selo diz o grupo da trilha; o nome do serviço já é o título.
    let selo = if no_discord && (d.titulo.is_empty() || d.titulo.eq_ignore_ascii_case(servico)) { "CONVERSAS" } else if no_zap { "WHATSAPP" } else if no_discord { "DISCORD" } else { "XBOX" };
    list.tracked_text(micro, f.x + 8.0 * s, ty, selo, mix_color(accent, glass::WHITE, 0.45), 2.0 * s);
    let nome_da_tela = if no_discord && !d.titulo.is_empty() { d.titulo.as_str() } else if no_discord { servico } else { ABAS[t.aba] };
    text(list, title, f.x + 8.0 * s, ty + 30.0 * s, nome_da_tela, f.w * 0.6, glass::TEXT);
    let em_linha = r.amigos.iter().filter(|p| p.online).count();
    let aviso_atual = if no_discord { &d.aviso } else { &r.aviso };
    let linha_sub = if no_discord {
        if !d.aviso.is_empty() {
            d.aviso.clone()
        } else {
            match &d.estado {
                Estado::Pronto if d.no_servidor => format!("{} canais", d.lista.len().saturating_sub(1)),
                Estado::Pronto => format!("Conectado como {}", d.eu),
                Estado::Conectando => format!("Conectando ao {servico}..."),
                _ if no_zap => "Conecte este PC pelo WhatsApp do celular".into(),
                _ => "Entre com o app do Discord no celular".into(),
            }
        }
    } else if !r.aviso.is_empty() {
        r.aviso.clone()
    } else if r.carregando && r.amigos.is_empty() {
        "Carregando seus amigos do Xbox...".to_string()
    } else {
        format!("{em_linha} online · {} amigos", r.amigos.len())
    };
    text(list, micro, f.x + 8.0 * s, ty + 30.0 * s + title.line_height + 2.0 * s, &linha_sub, f.w * 0.7,
        if aviso_atual.is_empty() { glass::SOFT } else { theme.yellow });
    let p = enter(0);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    let y0 = 182.0 * s;
    let foot_y = height - FOOT_GAP * s - FOOT_H * s;
    let ph = foot_y - 24.0 * s - y0;
    let na_lista = !t.no_chat && !t.na_trilha;

    /* ---------------- a trilha das abas ---------------- */
    let at = list.mark();
    let trilha_w = TRILHA_W * s;
    glass::panel(list, f.x, y0, trilha_w, ph, 36.0 * s, s);
    let mut ry = y0 + 22.0 * s;
    for i in 0..ABAS.len() {
        if i == 0 || i == ABA_DISCORD {
            list.tracked_text(micro, f.x + 26.0 * s, ry, if i == 0 { "XBOX" } else { "CONVERSAS" }, glass::FAINT, 2.0 * s);
            ry += micro.line_height + 10.0 * s;
        }
        let (ix, iw, ih) = (f.x + 10.0 * s, trilha_w - 20.0 * s, 72.0 * s);
        let cor = cor_da_aba(i);
        let aberta = i == t.aba;
        /* Para o mouse: na trilha, o clique anda até a aba (cima e baixo, como o
         * direcional, que é quem pede a lista nova); de outra coluna, primeiro vem
         * para a trilha (esquerda) e o mesmo clique termina de chegar. */
        if t.na_trilha {
            list.alvo_andar(ix, ry, iw, ih, 0, i as i32 - t.aba as i32);
        } else {
            list.alvo_andar(ix, ry, iw, ih, -1, 0);
        }
        if aberta && t.na_trilha {
            glass::lens(list, ix, ry, iw, ih, ih * 0.5, 1.0, cor, s);
        } else if aberta {
            // A aba aberta, com o foco em outra coluna: marcada, mas apagada.
            list.glass(ix, ry, iw, ih, alpha(cor, 0.14), alpha(mix_color(cor, glass::WHITE, 0.35), 0.55), 1.3 * s, ih * 0.5);
        }
        let od = 46.0 * s;
        let (ox, oy) = (ix + 13.0 * s, ry + (ih - od) * 0.5);
        list.rect(ox, oy, od, od, alpha(cor, if aberta { 0.92 } else { 0.30 }), od * 0.5);
        symbol(list, icons, icone_da_aba(i), ox + od * 0.26, oy + od * 0.26, od * 0.48, if aberta { glass::TEXT } else { glass::SOFT });
        let n = match i {
            1 => r.pedidos.len() + r.convites.len(),
            ABA_DISCORD => t.discord.lista.iter().filter(|p| p.nao_lida).count(),
            ABA_WHATSAPP => t.whatsapp.lista.iter().filter(|p| p.nao_lida).count(),
            _ => 0,
        };
        let lx = ox + od + 14.0 * s;
        let fonte = if aberta { micro_bold } else { micro };
        text(list, fonte, lx, ry + (ih - fonte.line_height) * 0.5, ROTULOS[i], ix + iw - lx - if n > 0 { 44.0 * s } else { 12.0 * s },
            if aberta { glass::TEXT } else { glass::SOFT });
        if n > 0 {
            contagem(list, micro_bold, theme, ix + iw - 40.0 * s, ry + ih * 0.5, n, s);
        }
        ry += ih + 6.0 * s;
        if i + 1 == ABA_DISCORD {
            ry += 18.0 * s;
        }
    }
    list.prompt(micro, ui, f.x + 26.0 * s, y0 + ph - micro.line_height - 22.0 * s, "[LB] [RB]  Trocar", glass::FAINT);
    let p = enter(0);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    /* ---------------- a lista ---------------- */
    let lista_x = f.x + trilha_w + VAO * s;
    let lista_w = LISTA_W * s;
    let row_h = 88.0 * s;
    let pitch = 96.0 * s;
    let raio = 28.0 * s;
    let cabem = ((ph + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let at = list.mark();
    let linhas = t.linhas();
    let total_linhas = t.total();
    if total_linhas == 0 {
        glass::panel(list, lista_x, y0, lista_w, 200.0 * s, 36.0 * s, s);
        let vazio = match t.aba {
            0 if r.carregando => "Carregando...",
            0 => "Nenhum amigo na conta ainda.",
            1 => "Nenhum pedido ou convite agora.",
            ABA_DISCORD | ABA_WHATSAPP => match d.estado {
                Estado::Pronto if no_zap => "Nenhuma conversa ainda. O histórico chega do celular em alguns instantes.",
                Estado::Pronto => "Nenhuma conversa ou servidor ainda.",
                Estado::Conectando => "Conectando...",
                Estado::Qr | Estado::Confirme(_) => "Esperando o celular...",
                Estado::Gerando => "Gerando o código...",
                _ => "Aperte A para entrar com o QR code.",
            },
            _ if r.buscando => "Buscando...",
            _ => "Aperte Y e digite um gamertag.",
        };
        paragrafo(list, body, lista_x + 36.0 * s, y0 + 44.0 * s, vazio, lista_w - 72.0 * s, glass::SOFT);
    } else {
        /* A LINHA EM FOCO FICA NO MEIO DA JANELA (dá para ver o que vem antes e
         * depois); nas pontas da lista a janela encosta e o foco anda até a borda. */
        /* A JANELA DESLIZA: ela persegue a linha em foco em vez de pular de linha
         * em linha. A linha que passa da borda some esmaecendo (a faixa de corte
         * do quadro é uma só, e é da conversa). */
        let janela = (ui.motion.social_sel.get(t.sel as f32) - (cabem / 2) as f32).clamp(0.0, total_linhas.saturating_sub(cabem) as f32);
        let pe_da_lista = y0 + cabem as f32 * pitch - (pitch - row_h);
        for i in (janela.floor() as usize..total_linhas).take(cabem + 1) {
            let y = y0 + (i as f32 - janela) * pitch;
            let sobra = (y0 - y).max(y + row_h - pe_da_lista).max(0.0);
            let visivel = (1.0 - sobra / (row_h * 0.6)).clamp(0.0, 1.0);
            if visivel <= 0.0 {
                continue;
            }
            let linha_em = list.mark();
            let foco = i == t.sel;
            // A lista rola para manter o foco no meio: só o clique leva o foco.
            list.alvo_clique(lista_x, y, lista_w, row_h, foco && na_lista,
                |ui, i| { ui.social.sel = i; ui.social.na_trilha = false; ui.social.no_chat = false; ui.social.selecionando = false; }, i);
            if foco && na_lista {
                glass::lens(list, lista_x, y, lista_w, row_h, raio, 1.0, accent, s);
            } else if foco {
                // A linha aberta, com o foco em outra coluna.
                list.glass(lista_x, y, lista_w, row_h, alpha(accent, 0.14), alpha(mix_color(accent, glass::WHITE, 0.35), 0.55), 1.3 * s, raio);
            } else {
                list.glass(lista_x, y, lista_w, row_h, alpha(glass::WHITE, 0.03), alpha(glass::WHITE, 0.10), 1.0 * s, raio);
            }
            let d = 60.0 * s;
            let ox = lista_x + 14.0 * s;
            let oy = y + (row_h - d) * 0.5;
            let tx = ox + d + 18.0 * s;
            let direita = lista_x + lista_w - 22.0 * s;
            if let Some(p) = linhas.get(i) {
                let slot = t.fotos.get(i).copied().unwrap_or(-1);
                foto(list, ox, oy, d, slot, accent, s);
                if slot < 0 {
                    inicial(list, body, ox, oy, d, &p.gamertag);
                }
                if p.online {
                    let b = 18.0 * s;
                    list.rect(ox + d - b * 0.9, oy + d - b * 0.9, b, b, glass::INK, b * 0.5);
                    list.rect(ox + d - b * 0.75, oy + d - b * 0.75, b * 0.7, b * 0.7, online, b * 0.35);
                }
                // À direita: o que espera a pessoa (não lida) ou, em foco, a seta de abrir.
                let reserva = if p.nao_lida || (foco && na_lista) { 34.0 * s } else { 0.0 };
                let max = direita - tx - reserva;
                text(list, if p.nao_lida { micro_bold } else { body }, tx, y + if p.nao_lida { 18.0 * s } else { 13.0 * s }, &p.gamertag, max, glass::TEXT);
                let segunda = if p.nao_lida && !p.ultima.is_empty() { p.ultima.as_str() } else if !p.ultima.is_empty() && no_zap { p.ultima.as_str() } else { p.presenca.as_str() };
                let cor = if p.nao_lida { glass::TEXT } else if p.online { mix_color(online, glass::WHITE, 0.35) } else { glass::SOFT };
                text(list, micro, tx, y + 13.0 * s + body.line_height + 2.0 * s, segunda, max, cor);
                if p.nao_lida {
                    let b = 14.0 * s;
                    list.glow(direita - b * 0.5, y + row_h * 0.5, b * 1.6, b * 1.6, alpha(accent, 0.6));
                    list.rect(direita - b, y + (row_h - b) * 0.5, b, b, mix_color(accent, glass::WHITE, 0.25), b * 0.5);
                } else if foco && na_lista {
                    symbol(list, icons, icon::CHEVRON, direita - 20.0 * s, y + (row_h - 20.0 * s) * 0.5, 20.0 * s, glass::SOFT);
                }
            } else if let Some(c) = r.convites.get(i - linhas.len()) {
                list.rect(ox, oy, d, d, alpha(accent, 0.85), d * 0.5);
                symbol(list, icons, if c.party { icon::VOLUME } else { icon::GAME }, ox + d * 0.25, oy + d * 0.25, d * 0.5, glass::TEXT);
                let max = direita - tx;
                let o_que = if c.party { "Convite para party".to_string() } else if c.jogo.is_empty() { "Convite para jogar".to_string() } else { format!("Convite: {}", c.jogo) };
                text(list, body, tx, y + 13.0 * s, &o_que, max, glass::TEXT);
                text(list, micro, tx, y + 13.0 * s + body.line_height + 2.0 * s, &format!("de {}", c.de), max, glass::SOFT);
            }
            if visivel < 1.0 {
                list.shift_fade(linha_em, 0.0, 0.0, visivel);
            }
        }
        if total_linhas > cabem {
            // A posição na lista, discreta, à direita das linhas.
            let trilho = cabem as f32 * pitch - (pitch - row_h);
            let alto = (trilho * cabem as f32 / total_linhas as f32).max(30.0 * s);
            let topo = y0 + (trilho - alto) * (janela / (total_linhas - cabem).max(1) as f32);
            list.rect(lista_x + lista_w + 9.0 * s, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
            list.rect(lista_x + lista_w + 9.0 * s, topo, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
        }
    }
    let p = enter(1);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    /* ---------------- o painel da direita ---------------- */
    let at = list.mark();
    let px = lista_x + lista_w + VAO * s;
    let pw = f.x + f.w - px;
    if t.no_chat {
        list.glass(px, y0, pw, ph, alpha(glass::WHITE, 0.05), alpha(mix_color(accent, glass::WHITE, 0.3), 0.85), 2.0 * s, 36.0 * s);
    } else {
        glass::panel(list, px, y0, pw, ph, 36.0 * s, s);
    }
    let selecionada = t.selecionada();
    match (t.aba, selecionada) {
        // Conectando com conversas guardadas: elas continuam na tela.
        (ABA_DISCORD | ABA_WHATSAPP, _) if d.estado != Estado::Pronto && !(d.estado == Estado::Conectando && !d.lista.is_empty()) => entrar_discord(list, atlas, fonts, ui, px, y0, pw, ph, s),
        (ABA_WHATSAPP, Some(p)) => conversa(list, theme, atlas, fonts, ui, p, px, y0, pw, ph, s, accent),
        (ABA_DISCORD, Some(p)) if p.xuid.starts_with("dm:") || p.xuid.starts_with("c:") => conversa(list, theme, atlas, fonts, ui, p, px, y0, pw, ph, s, accent),
        (ABA_DISCORD, Some(p)) if p.xuid.starts_with("g:") => cartao(list, atlas, fonts, ui, p, "servidor do Discord", "[A] Abrir os canais", px, y0, pw, ph, s, accent),
        (ABA_DISCORD, Some(p)) if p.xuid.starts_with("v:") => cartao(list, atlas, fonts, ui, p, "canal de voz", "[A] Entrar no canal", px, y0, pw, ph, s, accent),
        (ABA_DISCORD, Some(p)) => cartao(list, atlas, fonts, ui, p, "volta para as suas conversas e servidores", "[A] Voltar", px, y0, pw, ph, s, accent),
        (0, Some(p)) => conversa(list, theme, atlas, fonts, ui, p, px, y0, pw, ph, s, accent),
        (1, Some(p)) => cartao(list, atlas, fonts, ui, p, "quer ser seu amigo no Xbox", "[A] Aceitar      [X] Recusar e outras ações", px, y0, pw, ph, s, accent),
        (1, None) if t.sel >= linhas.len() && !r.convites.is_empty() => {
            let c = &r.convites[(t.sel - linhas.len()).min(r.convites.len() - 1)];
            let msg = if c.party { "Convite para entrar na party".to_string() } else if c.jogo.is_empty() { "Convite para jogar junto".to_string() } else { format!("Convite para jogar {}", c.jogo) };
            list.text(title, px + 48.0 * s, y0 + 60.0 * s, &c.de, glass::TEXT);
            text(list, body, px + 48.0 * s, y0 + 60.0 * s + title.line_height + 8.0 * s, &msg, pw - 96.0 * s, glass::SOFT);
            let dica_y = y0 + 60.0 * s + title.line_height + body.line_height + 24.0 * s;
            if c.party && !c.handle.is_empty() {
                list.prompt(micro, ui, px + 48.0 * s, dica_y, "[A] Entrar na party", glass::TEXT);
            } else {
                text(list, micro, px + 48.0 * s, dica_y, "Abra o jogo pelo Tungsten: o convite aparece dentro dele.", pw - 96.0 * s, glass::SOFT);
            }
        }
        (2, Some(p)) => cartao(list, atlas, fonts, ui, p, if r.amigos.iter().any(|a| a.xuid == p.xuid) { "já é seu amigo" } else { "mande um pedido para jogar e conversar juntos" }, "[A] Enviar pedido de amizade", px, y0, pw, ph, s, accent),
        _ => {
            let dica = match t.aba {
                0 => "Escolha um amigo para conversar.",
                ABA_DISCORD => "Escolha uma conversa, um grupo ou um servidor.",
                ABA_WHATSAPP => "Escolha uma conversa.",
                1 => "Pedidos de amizade e convites para jogar aparecem aqui.",
                _ => "Aperte Y para buscar alguém pelo gamertag.",
            };
            text(list, body, px + 48.0 * s, y0 + ph * 0.5 - body.line_height * 0.5, dica, pw - 96.0 * s, glass::SOFT);
        }
    }
    let p = enter(2);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    /* ---------------- o rodapé: só o que vale AGORA, na coluna em foco ---------------- */
    let conectado = !no_discord || d.estado == Estado::Pronto || (d.estado == Estado::Conectando && !d.lista.is_empty());
    let dicas: String = if t.menu.is_some() {
        "[A] Escolher   [B] Fechar o menu".into()
    } else if t.no_chat {
        format!("[A] {}   [X] Ações   [DPAD] Mensagens   [B] {}", principal_da_mensagem(t),
            if t.selecionando || t.respondendo.is_some() { "Soltar" } else { "Voltar à lista" })
    } else if t.na_trilha {
        "[DPAD] Escolher   [A] Abrir   [B] Sair".into()
    } else if !conectado {
        match d.estado {
            Estado::Desconectado => "[A] Entrar com QR code   [LB] [RB] Aba   [B] Sair".into(),
            _ => "[LB] [RB] Aba   [B] Sair".into(),
        }
    } else {
        let principal = match (t.aba, selecionada) {
            (_, None) if t.aba != 1 || r.convites.is_empty() => "",
            (0, _) => "[A] Conversar   ",
            (1, Some(_)) => "[A] Aceitar   ",
            (1, None) => "[A] Entrar na party   ",
            (2, _) => "[A] Enviar pedido   ",
            (ABA_DISCORD, Some(p)) if p.xuid.starts_with("v:") => "[A] Entrar na voz   ",
            _ => "[A] Abrir   ",
        };
        let busca = if no_discord { "" } else { "[Y] Buscar gamertag   " };
        let volta = if t.aba == ABA_DISCORD && d.no_servidor { "Conversas" } else { "Sair" };
        format!("{principal}[X] Ações   {busca}[LB] [RB] Aba   [LT] [RT] Pular   [B] {volta}")
    };
    footer(list, atlas, fonts, ui, f, height, accent, &dicas);
    if let Some(m) = &t.menu {
        menu(list, atlas, fonts, ui, m, width, height, s, accent);
    }
    if let Some(v) = &t.visor {
        visor(list, atlas, fonts, ui, v, width, height, s);
    }
}

/// O menu de ações, por cima da tela: uma folha no meio, uma ação por linha.
#[allow(clippy::too_many_arguments)]
fn menu(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, m: &crate::xbox_social::Menu, width: f32, height: f32, s: f32, accent: Color) {
    let nome = atlas.font(fonts.detail_value);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let icons = atlas.font(fonts.system_icons);
    list.rect(0.0, 0.0, width, height, alpha(glass::INK, 0.66), 0.0);
    let (row_h, pitch) = (72.0 * s, 80.0 * s);
    let w = 640.0 * s;
    let topo = 40.0 * s + micro.line_height + 6.0 * s + nome.line_height + 26.0 * s;
    let pe = 30.0 * s + micro.line_height + 30.0 * s;
    let h = topo + m.itens.len() as f32 * pitch - (pitch - row_h) + pe;
    let (x, y) = ((width - w) * 0.5, (height - h) * 0.5);
    // Fundo firme: o vidro sozinho deixa a tela de trás atravessar o texto.
    list.rect(x, y, w, h, alpha(glass::INK, 1.0), 40.0 * s);
    glass::panel(list, x, y, w, h, 40.0 * s, s);
    list.tracked_text(micro, x + 40.0 * s, y + 40.0 * s, "AÇÕES", mix_color(accent, glass::WHITE, 0.45), 2.0 * s);
    text(list, nome, x + 40.0 * s, y + 40.0 * s + micro.line_height + 6.0 * s, &m.titulo, w - 80.0 * s, glass::TEXT);
    for (i, item) in m.itens.iter().enumerate() {
        let (rx, ry, rw) = (x + 18.0 * s, y + topo + i as f32 * pitch, w - 36.0 * s);
        let foco = i == m.sel;
        list.alvo_foco(rx, ry, rw, row_h, foco, |ui, i| if let Some(m) = ui.social.menu.as_mut() {
            if m.sel != i { m.armado = false; }
            m.sel = i;
        }, i);
        let cor = if item.perigo { glass::DANGER } else { glass::TEXT };
        if foco {
            glass::lens(list, rx, ry, rw, row_h, row_h * 0.5, 1.0, if item.perigo { glass::DANGER } else { accent }, s);
        }
        let g = 26.0 * s;
        symbol(list, icons, item.icone, rx + 26.0 * s, ry + (row_h - g) * 0.5, g, if foco || item.perigo { cor } else { glass::SOFT });
        let rotulo = if foco && item.perigo && m.armado { "Aperte A de novo para confirmar" } else { item.rotulo.as_str() };
        text(list, body, rx + 26.0 * s + g + 20.0 * s, ry + (row_h - body.line_height) * 0.5, rotulo, rw - 110.0 * s, if foco || item.perigo { cor } else { glass::SOFT });
    }
    list.prompt(micro, ui, x + 40.0 * s, y + h - 30.0 * s - micro.line_height, "[A] Escolher      [B] Fechar", glass::SOFT);
}

#[allow(clippy::too_many_arguments)]
fn cabecalho(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, p: &Pessoa, px: f32, y0: f32, pw: f32, s: f32, accent: Color, online: Color) -> f32 {
    let title = atlas.font(fonts.detail_value);
    let micro = atlas.font(fonts.micro);
    let d = 76.0 * s;
    let slot = ui.social.linhas().iter().position(|x| x.xuid == p.xuid).and_then(|i| ui.social.fotos.get(i).copied()).unwrap_or(-1);
    foto(list, px + 32.0 * s, y0 + 28.0 * s, d, slot, accent, s);
    if slot < 0 {
        inicial(list, title, px + 32.0 * s, y0 + 28.0 * s, d, &p.gamertag);
    }
    let tx = px + 32.0 * s + d + 22.0 * s;
    text(list, title, tx, y0 + 30.0 * s, &p.gamertag, pw - (tx - px) - 40.0 * s, glass::TEXT);
    // No WhatsApp, a conversa aberta mostra "online", "digitando..." ou "visto por último...".
    let zap = &ui.social.whatsapp;
    let (linha, ativa) = if ui.social.aba == ABA_WHATSAPP && zap.conversa_com == p.xuid && !zap.presenca.is_empty() {
        (zap.presenca.as_str(), zap.presenca == "online" || zap.presenca.ends_with("..."))
    } else {
        (p.presenca.as_str(), p.online)
    };
    text(list, micro, tx, y0 + 30.0 * s + title.line_height + 4.0 * s, linha, pw - (tx - px) - 40.0 * s,
        if ativa { mix_color(online, glass::WHITE, 0.35) } else { glass::SOFT });
    y0 + 28.0 * s + d + 24.0 * s
}

#[allow(clippy::too_many_arguments)]
fn cartao(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, p: &Pessoa, frase: &str, dica: &str, px: f32, y0: f32, pw: f32, _ph: f32, s: f32, accent: Color) {
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let y = cabecalho(list, atlas, fonts, ui, p, px, y0, pw, s, accent, glass::tint(3));
    text(list, body, px + 48.0 * s, y + 20.0 * s, frase, pw - 96.0 * s, glass::SOFT);
    list.prompt(micro, ui, px + 48.0 * s, y + 30.0 * s + body.line_height + 20.0 * s, dica, glass::TEXT);
}

#[allow(clippy::too_many_arguments)]
fn conversa(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, p: &Pessoa, px: f32, y0: f32, pw: f32, ph: f32, s: f32, accent: Color) {
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    let t = &ui.social;
    let servico_whatsapp = t.aba == crate::xbox_social::ABA_WHATSAPP;
    let (conversa_com, mensagens, carregando, enviando) = t.conversa();
    let topo = cabecalho(list, atlas, fonts, ui, p, px, y0, pw, s, accent, theme.green);
    list.rect(px + 32.0 * s, topo - 10.0 * s, pw - 64.0 * s, 1.0 * s, alpha(glass::WHITE, 0.10), 0.0);

    // A caixa de escrever, no pé do painel.
    let caixa_h = 72.0 * s;
    let caixa_y = y0 + ph - caixa_h - 24.0 * s;
    let caixa_x = px + 28.0 * s;
    let caixa_w = pw - 56.0 * s;
    let na_caixa = t.no_chat && !t.selecionando;
    if na_caixa {
        glass::lens(list, caixa_x, caixa_y, caixa_w, caixa_h, caixa_h * 0.5, 1.0, accent, s);
    } else {
        list.glass(caixa_x, caixa_y, caixa_w, caixa_h, alpha(glass::WHITE, 0.05), alpha(glass::WHITE, 0.16), 1.2 * s, caixa_h * 0.5);
    }
    let (escrito, cor) = if enviando {
        ("Enviando...", glass::SOFT)
    } else if t.rascunho.is_empty() {
        ("Escreva uma mensagem", glass::FAINT)
    } else {
        (t.rascunho.as_str(), glass::TEXT)
    };
    /* DIGITANDO NO TECLADO DE VERDADE, o teclado da tela não aparece e é aqui que a
     * pessoa lê o que escreve: o FIM do texto (com "…" no começo quando não cabe) e o
     * cursor logo depois da última letra. */
    let digitando = ui.keyboard.as_ref().is_some_and(|k| k.fisico && k.target == crate::layout::Typing::Chat) && !enviando;
    if digitando {
        let limite = caixa_w - 240.0 * s;
        let cabe = body.measure(&t.rascunho) <= limite;
        let mut inicio = 0;
        if !cabe {
            let reticencias = body.measure("…");
            let mut largura = 0.0;
            inicio = t.rascunho.len();
            for (i, c) in t.rascunho.char_indices().rev() {
                let mut b = [0u8; 4];
                let a = body.measure(c.encode_utf8(&mut b));
                if largura + a + reticencias > limite { break; }
                largura += a;
                inicio = i;
            }
        }
        let mostrado = if cabe { t.rascunho.clone() } else { format!("…{}", &t.rascunho[inicio..]) };
        let ty = caixa_y + (caixa_h - body.line_height) * 0.5;
        let fim = caixa_x + 30.0 * s + list.text(body, caixa_x + 30.0 * s, ty, &mostrado, glass::TEXT);
        list.rect(fim + 3.0 * s, ty + body.line_height * 0.12, 3.0 * s, body.line_height * 0.76, accent, 1.5 * s);
        let dica = "Enter envia · Esc fecha";
        list.text(micro, caixa_x + caixa_w - micro.measure(dica) - 30.0 * s, caixa_y + (caixa_h - micro.line_height) * 0.5, dica, glass::FAINT);
    } else {
        text(list, body, caixa_x + 30.0 * s, caixa_y + (caixa_h - body.line_height) * 0.5, escrito, caixa_w - 240.0 * s, cor);
    }
    if na_caixa && !digitando {
        let dica = "[A] Escrever";
        let dw = largura_do_prompt(list, micro, ui, dica);
        list.prompt(micro, ui, caixa_x + caixa_w - dw - 30.0 * s, caixa_y + (caixa_h - micro.line_height) * 0.5, dica, glass::TEXT);
    }

    // Respondendo a uma mensagem: a citação numa faixa logo acima da caixa.
    let mut baixo = caixa_y - 18.0 * s;
    if let (Some((_, autor, citado)), true) = (t.respondendo.as_ref(), servico_whatsapp) {
        let fh = micro_bold.line_height + micro.line_height + 18.0 * s;
        let fy = caixa_y - 10.0 * s - fh;
        list.glass(caixa_x, fy, caixa_w, fh, alpha(glass::WHITE, 0.07), alpha(accent, 0.7), 1.2 * s, 18.0 * s);
        list.rect(caixa_x + 14.0 * s, fy + 10.0 * s, 4.0 * s, fh - 20.0 * s, accent, 2.0 * s);
        text(list, micro_bold, caixa_x + 30.0 * s, fy + 9.0 * s, &format!("Respondendo a {autor}"), caixa_w - 200.0 * s, mix_color(accent, glass::WHITE, 0.55));
        let linha = citado.lines().next().unwrap_or("");
        text(list, micro, caixa_x + 30.0 * s, fy + 9.0 * s + micro_bold.line_height, linha, caixa_w - 200.0 * s, glass::SOFT);
        list.prompt(micro, ui, caixa_x + caixa_w - 170.0 * s, fy + (fh - micro.line_height) * 0.5, "[B] Cancelar", glass::SOFT);
        baixo = fy - 14.0 * s;
    }
    if conversa_com != p.xuid || (carregando && mensagens.is_empty()) {
        text(list, micro, px + 48.0 * s, baixo - micro.line_height - 10.0 * s, "Carregando a conversa...", pw - 96.0 * s, glass::SOFT);
        return;
    }
    if mensagens.is_empty() {
        text(list, micro, px + 48.0 * s, baixo - micro.line_height - 10.0 * s, "Nenhuma mensagem ainda. Diga oi!", pw - 96.0 * s, glass::SOFT);
        return;
    }
    let max_bolha = (pw - 96.0 * s) * 0.70;
    let pad = 18.0 * s;
    let lh = body.line_height;
    list.set_clip_band(topo, baixo);
    list.clipped(|list| {
        // Com o seletor, a conversa sobe um pouco para o contorno da escolhida caber inteiro.
        let no_seletor = ui.motion.chat_sel.get(if t.selecionando && t.no_chat { 1.0 } else { 0.0 });
        let mut y = baixo - 12.0 * s * no_seletor;
        /* O SELETOR DAS MENSAGENS. A mensagem em foco fica acesa, com um anel da
         * cor do serviço e, ao lado, o que o A faz com ela; as outras esmaecem.
         * Uma mensagem mais nova continua à vista embaixo dela, para dar o
         * contexto (antes a escolhida era sempre a última linha da conversa, e
         * o único sinal era um contorno branco). */
        let selecionando = t.no_chat && t.selecionando;
        /* A ROLAGEM DESLIZA. `resto` é quantas mensagens novas saem por baixo, com
         * fração: cada uma desce a própria altura (a fração, só um pedaço) antes de
         * ser desenhada, e a faixa de corte esconde o que passou do pé. O valor
         * persegue o alvo com embalo, então segurar o direcional é um deslizar só. */
        let mut resto = ui.motion.chat.get(if selecionando { t.rolagem.saturating_sub(1) as f32 } else { 0.0 }).max(0.0);
        let mut descer = |y: &mut f32, h: f32| {
            let f = resto.min(1.0);
            *y += f * (h + 12.0 * s);
            resto -= f;
        };
        let apagado = 1.0 - 0.58 * no_seletor;
        let dica_da_escolhida = format!("[A] {}", principal_da_mensagem(t));
        let foco_k = t.rolagem;
        // A mensagem em desenho: (a posição dela, onde os quads dela começam).
        let mut aberta = None;
        for (k, m) in mensagens.iter().rev().enumerate() {
            // A mensagem anterior terminou: fora do foco, esmaece.
            if let Some((ka, at)) = aberta.take() {
                if !(selecionando && ka == foco_k) && apagado < 1.0 {
                    list.shift_fade(at, 0.0, 0.0, apagado);
                }
            }
            if y < topo {
                break;
            }
            aberta = Some((k, list.mark()));
            let escolhida = selecionando && k == foco_k;
            let realce = |list: &mut QuadList, x: f32, y: f32, w: f32, h: f32| {
                if escolhida {
                    let folga = 6.0 * s;
                    list.glow(x + w * 0.5, y + h * 0.5, w * 0.6, h * 0.9, alpha(accent, 0.22));
                    list.bordered(x - folga, y - folga, w + folga * 2.0, h + folga * 2.0, [0.0; 4], mix_color(accent, glass::WHITE, 0.55), 3.0 * s, 22.0 * s + folga);
                    // O que o A faz, do lado livre do balão.
                    let dw = largura_do_prompt(list, micro, ui, &dica_da_escolhida);
                    let (ch, cw) = (40.0 * s, dw + 32.0 * s);
                    let cx = if x + w * 0.5 > px + pw * 0.5 { x - folga - 14.0 * s - cw } else { x + w + folga + 14.0 * s };
                    let cx = cx.clamp(px + 24.0 * s, px + pw - 24.0 * s - cw);
                    let cy = y + (h - ch) * 0.5;
                    list.rect(cx, cy, cw, ch, alpha(glass::INK, 0.88), ch * 0.5);
                    list.glass(cx, cy, cw, ch, alpha(glass::WHITE, 0.06), alpha(glass::WHITE, 0.40), 1.2 * s, ch * 0.5);
                    list.prompt(micro, ui, cx + 16.0 * s, cy + (ch - micro.line_height) * 0.5, &dica_da_escolhida, glass::TEXT);
                }
            };
            let tw = if m.minha { largura_sinais(m.estado, s) } else { 0.0 };
            // Em grupo e canal, o nome de quem escreveu vai em cima do balão e,
            // no WhatsApp, a foto da pessoa ao lado.
            let em_grupo = p.xuid.starts_with("c:") || p.presenca.starts_with("Grupo");
            let com_autor = !m.minha && !m.autor.is_empty() && em_grupo;
            let avatar = 40.0 * s;
            let recuo = if em_grupo && !m.minha && servico_whatsapp { avatar + 12.0 * s } else { 0.0 };
            let arte = t.imagens.get(&m.imagem).copied().filter(|f| !m.imagem.is_empty() && *f >= 0);
            if recuo > 0.0 {
                // A foto da pessoa rente ao pé da mensagem; sem foto, a inicial.
                let ax = px + 40.0 * s;
                let ay = y - avatar - if arte.is_some() && !m.foto { micro.line_height + 6.0 * s } else { 0.0 };
                match t.imagens.get(&m.foto_autor).copied().filter(|f| !m.foto_autor.is_empty() && *f >= 0) {
                    Some(fatia) => list.icon(ax, ay, avatar, avatar, fatia as u32, avatar * 0.5),
                    None => {
                        glass::orb(list, ax, ay, avatar, mix_color(accent, glass::WHITE, 0.25), s);
                        let inicial: String = m.autor.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
                        if inicial.chars().next().is_some_and(|c| micro_bold.has(c)) {
                            let iw = micro_bold.measure(&inicial);
                            list.text(micro_bold, ax + (avatar - iw) * 0.5, ay + (avatar - micro_bold.line_height) * 0.5, &inicial, glass::TEXT);
                        }
                    }
                }
            }
            // A foto ou o vídeo mandado: num balão, quadrado, com quem mandou em
            // cima e a legenda embaixo. O vídeo sem miniatura ganha um quadro escuro.
            if m.video || (m.foto && arte.is_some()) {
                let lado = 220.0 * s;
                let largura_texto = lado;
                let n = if m.legenda.is_empty() { 0 } else { contar_linhas(body, &m.legenda, largura_texto) };
                let w = lado + pad;
                let h = pad * 0.5 + if com_autor { micro.line_height + 4.0 * s } else { 0.0 } + lado + n as f32 * lh + micro.line_height + pad * 0.8;
                descer(&mut y, h);
                y -= h;
                let x = if m.minha { px + pw - 40.0 * s - w } else { px + 40.0 * s + recuo };
                if m.minha {
                    list.glass(x, y, w, h, alpha(accent, 0.55), alpha(glass::WHITE, 0.30), 1.0 * s, 22.0 * s);
                } else {
                    list.glass(x, y, w, h, alpha(glass::WHITE, 0.08), alpha(glass::WHITE, 0.16), 1.0 * s, 22.0 * s);
                }
                let mut ly = y + pad * 0.5;
                if com_autor {
                    list.text(micro, x + pad, ly, &m.autor, mix_color(accent, glass::WHITE, 0.55));
                    ly += micro.line_height + 4.0 * s;
                }
                let (ix, iy) = (x + pad * 0.5, ly);
                match arte {
                    Some(fatia) => list.icon(ix, iy, lado, lado, fatia as u32, 16.0 * s),
                    None => list.rect(ix, iy, lado, lado, alpha(glass::INK, 0.85), 16.0 * s),
                }
                if m.video {
                    let d = 64.0 * s;
                    glass::orb(list, ix + (lado - d) * 0.5, iy + (lado - d) * 0.5, d, glass::WHITE, s);
                    crate::settings_screen::symbol(list, icons, crate::system_icons::PLAY, ix + (lado - d) * 0.5 + d * 0.3, iy + (lado - d) * 0.5 + d * 0.3, d * 0.4, glass::TEXT);
                }
                ly += lado + 4.0 * s;
                if !m.legenda.is_empty() {
                    quebrar(body, &m.legenda, largura_texto, |l| {
                        list.text(body, x + pad * 0.5 + 6.0 * s, ly, l, glass::TEXT);
                        ly += lh;
                    });
                }
                list.text(micro, x + w - pad - tw - micro.measure(&m.hora), ly, &m.hora, glass::SOFT);
                sinais(list, icons, x + w - pad - tw + 6.0 * s, ly, micro.line_height, m.estado, s);
                realce(list, x, y, w, h);
                y -= 12.0 * s;
                continue;
            }
            // A figurinha já baixada aparece desenhada, sem balão, como no celular.
            if let Some(fatia) = arte {
                let lado = 170.0 * s;
                let h = lado + micro.line_height + 6.0 * s;
                descer(&mut y, h);
                y -= h;
                let x = if m.minha { px + pw - 40.0 * s - lado } else { px + 40.0 * s + recuo };
                list.icon(x, y, lado, lado, fatia as u32, 18.0 * s);
                let hx = if m.minha { x + lado - tw - micro.measure(&m.hora) } else { x };
                list.text(micro, hx, y + lado + 4.0 * s, &m.hora, glass::SOFT);
                if m.minha {
                    sinais(list, icons, x + lado - tw + 6.0 * s, y + lado + 4.0 * s, micro.line_height, m.estado, s);
                }
                realce(list, x, y, lado, h);
                y -= 12.0 * s;
                continue;
            }
            // Só emoji (sem desenho na fonte) não vira balão vazio.
            let texto = if m.texto.chars().any(|c| !c.is_whitespace() && body.has(c)) { m.texto.as_str() } else { "(emoji ou figurinha)" };
            let n = contar_linhas(body, texto, max_bolha - pad * 2.0);
            let mut largura: f32 = 0.0;
            quebrar(body, texto, max_bolha - pad * 2.0, |l| largura = largura.max(body.measure(l)));
            let w = (largura + pad * 2.0).max(micro.measure(&m.hora) + tw + pad * 2.0).max(90.0 * s);
            let w = if com_autor { w.max(micro.measure(&m.autor) + pad * 2.0) } else { w };
            // A mensagem citada (resposta), num quadro dentro do balão.
            let cita = !m.cita_texto.is_empty();
            let cita_h = if cita { micro_bold.line_height + micro.line_height + 16.0 * s } else { 0.0 };
            let w = if cita {
                let cw = micro_bold.measure(&m.cita_autor).max(micro.measure(m.cita_texto.lines().next().unwrap_or(""))) + pad * 2.0 + 24.0 * s;
                w.max(cw.min(max_bolha))
            } else { w };
            let h = n as f32 * lh + pad * 1.4 + micro.line_height + if com_autor { micro.line_height } else { 0.0 } + if cita { cita_h + 8.0 * s } else { 0.0 };
            descer(&mut y, h);
            y -= h;
            let x = if m.minha { px + pw - 40.0 * s - w } else { px + 40.0 * s + recuo };
            if m.minha {
                list.glass(x, y, w, h, alpha(accent, 0.55), alpha(glass::WHITE, 0.30), 1.0 * s, 22.0 * s);
            } else {
                list.glass(x, y, w, h, alpha(glass::WHITE, 0.08), alpha(glass::WHITE, 0.16), 1.0 * s, 22.0 * s);
            }
            let mut ly = y + pad * 0.7;
            if com_autor {
                list.text(micro, x + pad, ly, &m.autor, mix_color(accent, glass::WHITE, 0.55));
                ly += micro.line_height;
            }
            if cita {
                let (cx, cwid) = (x + pad * 0.6, w - pad * 1.2);
                list.rect(cx, ly, cwid, cita_h, alpha(glass::INK, 0.30), 12.0 * s);
                list.rect(cx, ly, 4.0 * s, cita_h, mix_color(accent, glass::WHITE, 0.45), 2.0 * s);
                text(list, micro_bold, cx + 14.0 * s, ly + 8.0 * s, &m.cita_autor, cwid - 24.0 * s, mix_color(accent, glass::WHITE, 0.55));
                text(list, micro, cx + 14.0 * s, ly + 8.0 * s + micro_bold.line_height, m.cita_texto.lines().next().unwrap_or(""), cwid - 24.0 * s, glass::SOFT);
                ly += cita_h + 8.0 * s;
            }
            quebrar(body, texto, max_bolha - pad * 2.0, |l| {
                list.text(body, x + pad, ly, l, glass::TEXT);
                ly += lh;
            });
            list.text(micro, x + w - pad - tw - micro.measure(&m.hora), ly, &m.hora, glass::SOFT);
            sinais(list, icons, x + w - pad - tw + 6.0 * s, ly, micro.line_height, m.estado, s);
            realce(list, x, y, w, h);
            y -= 12.0 * s;
        }
        // A última desenhada (a mais antiga à vista) também.
        if let Some((ka, at)) = aberta {
            if !(selecionando && ka == foco_k) && apagado < 1.0 {
                list.shift_fade(at, 0.0, 0.0, apagado);
            }
        }
    });
}

/// O painel de entrar no Discord: o QR code grande, como no app do PC.
#[allow(clippy::too_many_arguments)]
fn entrar_discord(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, px: f32, y0: f32, pw: f32, ph: f32, s: f32) {
    let title = atlas.font(fonts.detail_value);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let d = ui.social.servico().unwrap_or(&ui.social.discord);
    let zap = ui.social.aba == ABA_WHATSAPP;
    let x = px + 48.0 * s;
    let max = pw - 96.0 * s;
    match &d.estado {
        Estado::Qr if d.qr_lado > 0 => {
            // Quadrado branco com margem de 4 módulos, como a norma pede.
            let n = d.qr_lado + 8;
            let lado = (ph - 120.0 * s).min(pw * 0.45).min(520.0 * s);
            let m = (lado / n as f32).floor().max(1.0);
            let lado = m * n as f32;
            let qx = px + pw - 48.0 * s - lado;
            let qy = y0 + (ph - lado) * 0.5;
            list.rect(qx, qy, lado, lado, glass::WHITE, 16.0 * s);
            for (i, &escuro) in d.qr.iter().enumerate() {
                if escuro {
                    let (cx, cy) = ((i % d.qr_lado + 4) as f32, (i / d.qr_lado + 4) as f32);
                    list.rect(qx + cx * m, qy + cy * m, m, m, [0.0, 0.0, 0.0, 1.0], 0.0);
                }
            }
            let tw = qx - x - 40.0 * s;
            let mut y = y0 + 70.0 * s;
            text(list, title, x, y, "Entre com o celular", tw, glass::TEXT);
            y += title.line_height + 20.0 * s;
            let passos = if zap {
                ["1. Abra o WhatsApp no celular.", "2. Toque em Mais opções (ou Configurações) e em Dispositivos conectados.", "3. Toque em Conectar dispositivo e aponte para o código ao lado."]
            } else {
                ["1. Abra o Discord no celular.", "2. Toque na sua foto e em \"Escanear código QR\".", "3. Aponte para o código ao lado e toque em Entrar."]
            };
            for passo in passos {
                quebrar(body, passo, tw, |l| {
                    list.text(body, x, y, l, glass::SOFT);
                    y += body.line_height;
                });
                y += 12.0 * s;
            }
            paragrafo(list, micro, x, y + 18.0 * s, if zap { "Este PC entra como um aparelho conectado; o celular continua sendo o principal." } else { "Sua senha não passa pelo Tungsten." }, tw, glass::FAINT);
        }
        Estado::Confirme(nome) => {
            text(list, title, x, y0 + 70.0 * s, &format!("Olá, {nome}"), max, glass::TEXT);
            text(list, body, x, y0 + 70.0 * s + title.line_height + 20.0 * s, "Toque em Entrar no celular para terminar.", max, glass::SOFT);
        }
        Estado::Gerando => text(list, body, x, y0 + ph * 0.5 - body.line_height * 0.5, "Gerando o código...", max, glass::SOFT),
        Estado::Conectando => {
            paragrafo(list, body, x, y0 + ph * 0.5 - body.line_height * 0.5, if zap { "Conectando ao WhatsApp... na primeira vez, o histórico demora um pouco." } else { "Conectando ao Discord..." }, max, glass::SOFT);
        }
        _ if zap => {
            text(list, title, x, y0 + 70.0 * s, "WhatsApp no Tungsten", max, glass::TEXT);
            let y = y0 + 70.0 * s + title.line_height + 20.0 * s;
            let y = paragrafo(list, body, x, y, "Suas conversas e grupos, ao lado dos amigos do Xbox. Este PC entra como um aparelho conectado, lendo um QR code com o WhatsApp do celular.", max, glass::SOFT);
            let y = paragrafo(list, micro, x, y + 20.0 * s, "O Tungsten é um cliente não oficial: usar um pode ir contra os termos do WhatsApp e levar à suspensão da conta.", max, glass::FAINT);
            list.prompt(micro, ui, x, y + 30.0 * s, "[A] Mostrar o QR code", glass::TEXT);
        }
        _ => {
            text(list, title, x, y0 + 70.0 * s, "Discord no Tungsten", max, glass::TEXT);
            text(list, body, x, y0 + 70.0 * s + title.line_height + 20.0 * s,
                "Suas conversas, grupos e servidores, ao lado dos amigos do Xbox. Você entra lendo um QR code com o app do celular.", max, glass::SOFT);
            list.prompt(micro, ui, x, y0 + 70.0 * s + title.line_height + body.line_height * 3.0 + 60.0 * s, "[A] Mostrar o QR code", glass::TEXT);
        }
    }
}

/// Mede um `prompt` (ele só sabe a largura desenhando): desenha e desfaz.
fn largura_do_prompt(list: &mut QuadList, font: &Font, ui: &UiState, texto: &str) -> f32 {
    let m = list.mark();
    let w = list.prompt(font, ui, 0.0, 0.0, texto, glass::WHITE);
    list.truncate(m);
    w
}

/// A vídeo-chamada do Discord está na tela: na aba dele, com vídeo para mostrar.
pub fn video_da_chamada(ui: &UiState) -> bool {
    let c = &ui.social.chamada;
    c.discord && c.tela && matches!(c.fase, crate::whatsapp::Fase::EmCurso | crate::whatsapp::Fase::Chamando | crate::whatsapp::Fase::Conectando)
        && ui.screen == crate::layout::Screen::Social && ui.social.aba == ABA_DISCORD
}

/// O roxo do Discord, para a chamada dele.
const DISCORD_COR: [f32; 4] = [0.345, 0.396, 0.949, 1.0];

/// A chamada (do WhatsApp ou do Discord) e a mensagem nova, por cima de qualquer tela.
///
/// CHEGANDO, a chamada toma a tela: véu, cartão no meio, A atende e B recusa
/// (o laço desvia os botões enquanto toca). DEPOIS, vira uma pílula no alto, que
/// fica em todas as telas até a chamada acabar; os controles (Y desliga, X
/// silencia) moram na aba do WhatsApp, para não roubar botões das outras telas.
pub fn por_cima(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    use crate::whatsapp::Fase;
    let s = frame(width, height).s;
    let c = &ui.social.chamada;
    let mut verde = theme.green;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    // A aba da chamada: a do WhatsApp ou a do Discord, conforme de quem ela é.
    let aba_da_chamada = if c.discord { ABA_DISCORD } else { ABA_WHATSAPP };
    let no_zap = ui.screen == crate::layout::Screen::Social && ui.social.aba == aba_da_chamada;
    let servico = if c.discord { "DISCORD" } else { "WHATSAPP" };
    if c.discord {
        verde = DISCORD_COR;
    }
    // A pílula e o cartão moram embaixo, logo acima do rodapé: o alto é da barra e das abas.
    let pe = height - FOOT_GAP * s - FOOT_H * s - 20.0 * s;
    let mut base_banner = pe;

    /* TELA CHEIA: o vídeo (a transmissão assistida, ou a grade da chamada) cobre
     * tudo, com só uma linha de dica embaixo. */
    if ui.social.tela_cheia && video_da_chamada(ui) {
        list.rect(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 1.0], 0.0);
        list.media(0.0, 0.0, width, height, 1.0, 0.5, 0.0);
        let rotulo = if c.assistindo.is_empty() { c.com.clone() } else { format!("{} · ao vivo", c.assistindo) };
        let dica = format!("{rotulo}      [A] Sair da tela cheia   [LT] {}", if c.assistindo.is_empty() { "Assistir" } else { "Parar de assistir" });
        let dica = if c.assistindo.is_empty() && c.ao_vivo.is_empty() { format!("{rotulo}      [A] Sair da tela cheia") } else { dica };
        let dw = largura_do_prompt(list, micro, ui, &dica);
        let h = 52.0 * s;
        let (x, y) = ((width - dw) * 0.5 - 24.0 * s, height - h - 24.0 * s);
        list.glass(x, y, dw + 48.0 * s, h, alpha(glass::INK, 0.7), alpha(verde, 0.6), 1.4 * s, h * 0.5);
        list.prompt(micro, ui, x + 24.0 * s, y + (h - micro.line_height) * 0.5, &dica, glass::TEXT);
        return;
    }
    match c.fase {
        Fase::Nenhuma => {}
        Fase::Chegando => {
            list.rect(0.0, 0.0, width, height, alpha(glass::INK, 0.62), 0.0);
            let (w, h) = (780.0 * s, 440.0 * s);
            let (x, y) = ((width - w) * 0.5, (height - h) * 0.5);
            // Fundo firme: o vidro sozinho deixa a tela de trás atravessar o texto.
            list.rect(x, y, w, h, alpha(glass::INK, 0.94), 48.0 * s);
            glass::panel(list, x, y, w, h, 48.0 * s, s);
            let d = 128.0 * s;
            let (ox, oy) = (x + (w - d) * 0.5, y + 46.0 * s);
            for (k, a) in [(34.0, 0.10), (18.0, 0.20)] {
                let e = k * s;
                list.rect(ox - e, oy - e, d + e * 2.0, d + e * 2.0, alpha(verde, a), (d + e * 2.0) * 0.5);
            }
            glass::orb(list, ox, oy, d, verde, s);
            symbol(list, icons, icon::PHONE, ox + d * 0.27, oy + d * 0.27, d * 0.46, glass::TEXT);
            let centro = |f: &Font, t: &str| x + (w - f.measure(t)) * 0.5;
            let rotulo = if c.grupo { format!("CHAMADA DE VOZ EM GRUPO · {servico}") } else { format!("CHAMADA DE VOZ · {servico}") };
            let rotulo = rotulo.as_str();
            let mut ty = oy + d + 40.0 * s;
            list.text(micro_bold, centro(micro_bold, rotulo), ty, rotulo, mix_color(verde, glass::WHITE, 0.4));
            ty += micro_bold.line_height + 8.0 * s;
            let nome = micro_elide(title, &c.com, w - 80.0 * s);
            list.text(title, centro(title, &nome), ty, &nome, glass::TEXT);
            ty += title.line_height + 6.0 * s;
            let sub = if c.grupo && !c.participantes.is_empty() {
                format!("{} chamou o grupo", c.participantes[0])
            } else if c.video {
                "Chamada de vídeo: o Tungsten atende só com voz".to_string()
            } else {
                String::new()
            };
            if !sub.is_empty() {
                list.text(body, centro(body, &sub), ty, &sub, glass::SOFT);
            }
            let dica = "[A] Atender      [B] Recusar";
            let dw = largura_do_prompt(list, micro, ui, dica);
            list.prompt(micro, ui, x + (w - dw) * 0.5, y + h - 44.0 * s - micro.line_height, dica, glass::TEXT);
        }
        _ => {
            let texto = match c.fase {
                Fase::Chamando if c.grupo => format!("Chamando o grupo {}...", c.com),
                Fase::Chamando => format!("Chamando {}...", c.com),
                Fase::Conectando => format!("Conectando com {}...", c.com),
                Fase::EmCurso => {
                    let t = crate::whatsapp::duracao(c.inicio.map(|i| i.elapsed()).unwrap_or_default());
                    if c.grupo {
                        let n = c.participantes.len() + 1;
                        format!("{} · {n} na chamada · {t}", c.com)
                    } else {
                        format!("{} · {t}", c.com)
                    }
                }
                _ if c.aviso.is_empty() => "Chamada encerrada".to_string(),
                _ => c.aviso.clone(),
            };
            let mut dica_discord = format!(
                "[Y] Sair   [X] {}   [MENU] {}   [RT] {}",
                if c.mudo { "Ativar mic" } else { "Mudo" },
                if c.camera { "Sem câmera" } else { "Câmera" },
                if c.transmitindo { "Parar tela" } else { "Tela" },
            );
            if !c.assistindo.is_empty() {
                dica_discord.push_str("   [LT] Parar de assistir");
            } else if let Some(quem) = c.ao_vivo.first() {
                dica_discord.push_str(&format!("   [LT] Assistir {quem}"));
            }
            if c.tela {
                dica_discord.push_str("   [A] Tela cheia");
            }
            let dica = match c.fase {
                Fase::Encerrada => "",
                _ if !no_zap && c.discord => "Amigos › Discord para desligar",
                _ if !no_zap => "Amigos › WhatsApp para desligar",
                _ if c.discord => dica_discord.as_str(),
                _ if c.mudo => "[Y] Desligar   [X] Ativar microfone",
                _ => "[Y] Desligar   [X] Silenciar",
            };
            // Transmitindo a tela: a pílula diz, como o "AO VIVO" do Discord.
            let texto = if c.transmitindo && c.fase != Fase::Encerrada { format!("{texto} · AO VIVO") } else { texto };
            let texto = if !c.assistindo.is_empty() && c.fase != Fase::Encerrada { format!("{texto} · vendo {}", c.assistindo) } else { texto };
            // O aviso da câmera (sem câmera, câmera ocupada...) vai junto do tempo.
            let texto = if c.fase != Fase::Encerrada && !c.aviso.is_empty() { format!("{texto} · {}", c.aviso) } else { texto };
            // O vídeo, por cima da aba do Discord: os outros em grade e esta câmera no canto.
            if video_da_chamada(ui) {
                let (vw, vh) = (1120.0 * s, 630.0 * s);
                let (vx, vy) = ((width - vw) * 0.5, (pe - 68.0 * s - 24.0 * s - vh).max(80.0 * s));
                list.rect(vx - 6.0 * s, vy - 6.0 * s, vw + 12.0 * s, vh + 12.0 * s, alpha(glass::INK, 0.9), 30.0 * s);
                list.media(vx, vy, vw, vh, 1.0, 0.5, 24.0 * s);
            }
            let h = 68.0 * s;
            let dot = 40.0 * s;
            let tw = body.measure(&texto).min(560.0 * s);
            let dw = if dica.is_empty() { 0.0 } else if no_zap { largura_do_prompt(list, micro, ui, dica) } else { micro.measure(dica) };
            let w = 14.0 * s + dot + 16.0 * s + tw + if dw > 0.0 { 28.0 * s + dw } else { 0.0 } + 26.0 * s;
            let (x, y) = ((width - w) * 0.5, pe - h);
            let cor = if c.fase == Fase::Encerrada { theme.red } else { verde };
            list.glass(x, y, w, h, alpha(glass::INK, 0.82), alpha(cor, 0.75), 1.6 * s, h * 0.5);
            let (bx, by) = (x + 14.0 * s, y + (h - dot) * 0.5);
            list.rect(bx, by, dot, dot, alpha(cor, 0.9), dot * 0.5);
            symbol(list, icons, if c.mudo { icon::MUTE } else { icon::PHONE }, bx + dot * 0.22, by + dot * 0.22, dot * 0.56, glass::TEXT);
            let tx = bx + dot + 16.0 * s;
            text(list, body, tx, y + (h - body.line_height) * 0.5, &texto, tw + 1.0, glass::TEXT);
            if dw > 0.0 {
                let dx = tx + tw + 28.0 * s;
                let dy = y + (h - micro.line_height) * 0.5;
                if no_zap {
                    list.prompt(micro, ui, dx, dy, dica, glass::SOFT);
                } else {
                    list.text(micro, dx, dy, dica, glass::SOFT);
                }
            }
            base_banner = y - 14.0 * s;
        }
    }

    // A mensagem nova: um cartão no canto, que some sozinho.
    if let Some((quem, msg, desde)) = &ui.social.banner {
        let t = desde.elapsed().as_secs_f32();
        if t < 4.5 {
            let a = (t / 0.25).min(1.0) * ((4.5 - t) / 0.5).min(1.0);
            let (w, h) = (560.0 * s, 104.0 * s);
            let (x, y) = (width - w - 40.0 * s, base_banner - h + (1.0 - a) * 12.0 * s);
            let m = list.mark();
            list.glass(x, y, w, h, alpha(glass::INK, 0.86), alpha(verde, 0.6), 1.4 * s, 28.0 * s);
            let d = 52.0 * s;
            list.rect(x + 22.0 * s, y + (h - d) * 0.5, d, d, alpha(verde, 0.9), d * 0.5);
            symbol(list, icons, icon::PHONE, x + 22.0 * s + d * 0.24, y + (h - d) * 0.5 + d * 0.24, d * 0.52, glass::TEXT);
            let tx = x + 22.0 * s + d + 18.0 * s;
            let max = w - (tx - x) - 24.0 * s;
            text(list, micro_bold, tx, y + 20.0 * s, quem, max, mix_color(verde, glass::WHITE, 0.45));
            text(list, body, tx, y + 20.0 * s + micro_bold.line_height + 4.0 * s, msg, max, glass::TEXT);
            list.shift_fade(m, 0.0, 0.0, a);
        }
    }
}

fn micro_elide(font: &Font, texto: &str, max: f32) -> String {
    if font.measure(texto) <= max { texto.to_string() } else { font.elide(texto, max) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn palavras_guardam_a_posicao_no_texto() {
        let v: Vec<_> = super::palavra_a_palavra("oi  tudo bem").collect();
        assert_eq!(v, vec![(0, "oi"), (4, "tudo"), (9, "bem")]);
    }
}
