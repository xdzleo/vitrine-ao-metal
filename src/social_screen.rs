//! A tela de amigos do Xbox: a lista à esquerda e a conversa à direita, como no
//! guia do console. Só desenha: o estado vem de `ui.social`, e nada aqui aloca
//! por mensagem — a quebra de linha anda por fatias do próprio texto.
use crate::{
    console_layout::text,
    glass,
    layout::{Fonts, QuadList, UiState},
    library_screen::{footer, frame, top_bar, FOOT_GAP, FOOT_H},
    motion::{self, mix_color},
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font},
    theme::{alpha, Color, Theme},
    discord::Estado,
    xbox_social::{Pessoa, ABAS, ABA_DISCORD},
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

pub fn draw(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let f = frame(width, height);
    let s = f.s;
    let accent = glass::tint(5);
    glass::backdrop_with_art(list, width, height, accent, 0.55, if ui.console_art { 0.16 } else { 0.0 });
    top_bar(list, theme, atlas, fonts, ui, f);

    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    let t = &ui.social;
    let r = &t.retrato;
    let enter = |k: usize| ui.motion.screen_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let online = theme.green;

    /* ---------------- título e abas ---------------- */
    let at = list.mark();
    let ty = 136.0 * s;
    let d = &t.discord;
    let no_discord = t.aba == ABA_DISCORD;
    list.tracked_text(micro, f.x + 8.0 * s, ty, if no_discord { "DISCORD" } else { "XBOX" }, mix_color(accent, glass::WHITE, 0.45), 2.0 * s);
    list.text(title, f.x + 8.0 * s, ty + 30.0 * s, if no_discord && !d.titulo.is_empty() { d.titulo.as_str() } else if no_discord { "Discord" } else { "Amigos" }, glass::TEXT);
    let em_linha = r.amigos.iter().filter(|p| p.online).count();
    let aviso_atual = if no_discord { &d.aviso } else { &r.aviso };
    let linha_sub = if no_discord {
        if !d.aviso.is_empty() {
            d.aviso.clone()
        } else {
            match &d.estado {
                Estado::Pronto if d.no_servidor => format!("{} canais", d.lista.len().saturating_sub(1)),
                Estado::Pronto => format!("Conectado como {}", d.eu),
                Estado::Conectando => "Conectando ao Discord...".into(),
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
    text(list, micro, f.x + 8.0 * s, ty + 30.0 * s + title.line_height + 2.0 * s, &linha_sub, 700.0 * s,
        if aviso_atual.is_empty() { glass::SOFT } else { theme.yellow });

    let tab_h = 64.0 * s;
    let tab_y = 158.0 * s;
    let larguras: [f32; ABAS.len()] = std::array::from_fn(|i| body.measure(ABAS[i]) + 64.0 * s);
    let total: f32 = larguras.iter().sum::<f32>() + 12.0 * s;
    let tx0 = f.x + f.w - total - 130.0 * s;
    glass::panel(list, tx0, tab_y, total, tab_h, tab_h * 0.5, s);
    let mut tx = tx0 + 6.0 * s;
    for (i, nome) in ABAS.iter().enumerate() {
        let w = larguras[i];
        if i == t.aba {
            glass::lens(list, tx, tab_y + 6.0 * s, w, tab_h - 12.0 * s, (tab_h - 12.0 * s) * 0.5, 1.0, accent, s);
        }
        let n = match i {
            1 => r.pedidos.len() + r.convites.len(),
            ABA_DISCORD => d.lista.iter().filter(|p| p.nao_lida).count(),
            _ => 0,
        };
        list.text(body, tx + 32.0 * s, tab_y + (tab_h - body.line_height) * 0.5, nome,
            if i == t.aba { glass::TEXT } else { glass::SOFT });
        if n > 0 {
            let d = 26.0 * s;
            list.rect(tx + w - d * 0.8, tab_y + 4.0 * s, d, d, theme.red, d * 0.5);
            let num = if n > 9 { "9+".to_string() } else { n.to_string() };
            list.text(micro_bold, tx + w - d * 0.8 + (d - micro_bold.measure(&num)) * 0.5, tab_y + 4.0 * s + (d - micro_bold.line_height) * 0.5, &num, glass::TEXT);
        }
        tx += w;
    }
    list.prompt(micro, ui, tx0 + total + 18.0 * s, tab_y + (tab_h - micro.line_height) * 0.5, "[LB] [RB]", glass::SOFT);
    let p = enter(0);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    /* ---------------- a lista ---------------- */
    let y0 = 270.0 * s;
    let foot_y = height - FOOT_GAP * s - FOOT_H * s;
    let lista_w = 700.0 * s;
    let row_h = 96.0 * s;
    let pitch = 104.0 * s;
    let room = (foot_y - 24.0 * s - y0).max(row_h);
    let cabem = ((room + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let at = list.mark();
    let linhas = t.linhas();
    let total_linhas = t.total();
    if total_linhas == 0 {
        glass::panel(list, f.x, y0, lista_w, 200.0 * s, 40.0 * s, s);
        let vazio = match t.aba {
            0 if r.carregando => "Carregando...",
            0 => "Nenhum amigo na conta ainda.",
            1 => "Nenhum pedido ou convite agora.",
            ABA_DISCORD => match d.estado {
                Estado::Pronto => "Nenhuma conversa ou servidor ainda.",
                Estado::Conectando => "Conectando...",
                Estado::Qr | Estado::Confirme(_) => "Esperando o celular...",
                Estado::Gerando => "Gerando o código...",
                _ => "Aperte A para entrar com o QR code.",
            },
            _ if r.buscando => "Buscando...",
            _ => "Aperte Y e digite um gamertag.",
        };
        text(list, body, f.x + 40.0 * s, y0 + 100.0 * s - body.line_height * 0.5, vazio, lista_w - 80.0 * s, glass::SOFT);
    } else {
        let primeira = t.sel.saturating_sub(cabem.saturating_sub(1));
        let na_lista = !t.no_chat;
        for (pos, i) in (primeira..total_linhas).take(cabem).enumerate() {
            let y = y0 + pos as f32 * pitch;
            let foco = i == t.sel;
            if foco && na_lista {
                glass::lens(list, f.x, y, lista_w, row_h, row_h * 0.5, 1.0, accent, s);
            } else {
                glass::panel(list, f.x, y, lista_w, row_h, row_h * 0.5, s);
                if foco {
                    list.glass(f.x, y, lista_w, row_h, [0.0; 4], alpha(accent, 0.8), 2.0 * s, row_h * 0.5);
                }
            }
            let d = 64.0 * s;
            let ox = f.x + 18.0 * s;
            let oy = y + (row_h - d) * 0.5;
            let tx = ox + d + 20.0 * s;
            let max = lista_w - (tx - f.x) - 40.0 * s;
            if let Some(p) = linhas.get(i) {
                foto(list, ox, oy, d, t.fotos.get(i).copied().unwrap_or(-1), accent, s);
                if p.online {
                    let b = 18.0 * s;
                    list.rect(ox + d - b * 0.9, oy + d - b * 0.9, b, b, glass::INK, b * 0.5);
                    list.rect(ox + d - b * 0.75, oy + d - b * 0.75, b * 0.7, b * 0.7, online, b * 0.35);
                }
                text(list, body, tx, y + 16.0 * s, &p.gamertag, max - if p.nao_lida { 40.0 * s } else { 0.0 }, glass::TEXT);
                let segunda = if p.nao_lida && !p.ultima.is_empty() { p.ultima.as_str() } else { p.presenca.as_str() };
                let cor = if p.nao_lida { glass::TEXT } else if p.online { mix_color(online, glass::WHITE, 0.35) } else { glass::SOFT };
                text(list, micro, tx, y + 16.0 * s + body.line_height + 2.0 * s, segunda, max, cor);
                if p.nao_lida {
                    let b = 16.0 * s;
                    list.rect(f.x + lista_w - 40.0 * s, y + (row_h - b) * 0.5, b, b, accent, b * 0.5);
                }
            } else if let Some(c) = r.convites.get(i - linhas.len()) {
                glass::orb(list, ox, oy, d, accent, s);
                symbol(list, icons, if c.party { icon::VOLUME } else { icon::GAME }, ox + d * 0.25, oy + d * 0.25, d * 0.5, glass::TEXT);
                let o_que = if c.party { "Convite para party".to_string() } else if c.jogo.is_empty() { "Convite para jogar".to_string() } else { format!("Convite: {}", c.jogo) };
                text(list, body, tx, y + 16.0 * s, &o_que, max, glass::TEXT);
                text(list, micro, tx, y + 16.0 * s + body.line_height + 2.0 * s, &format!("de {}", c.de), max, glass::SOFT);
            }
        }
        if total_linhas > cabem {
            // A posição na lista, discreta, à direita das linhas.
            let trilho = cabem as f32 * pitch - (pitch - row_h);
            let alto = (trilho * cabem as f32 / total_linhas as f32).max(30.0 * s);
            let topo = y0 + (trilho - alto) * (t.sel as f32 / (total_linhas - 1).max(1) as f32);
            list.rect(f.x + lista_w + 10.0 * s, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
            list.rect(f.x + lista_w + 10.0 * s, topo, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
        }
    }
    let p = enter(1);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    /* ---------------- o painel da direita ---------------- */
    let at = list.mark();
    let px = f.x + lista_w + 40.0 * s;
    let pw = f.w - (px - f.x);
    let ph = foot_y - 24.0 * s - y0;
    if t.no_chat {
        list.glass(px, y0, pw, ph, alpha(glass::WHITE, 0.05), alpha(accent, 0.85), 2.0 * s, 40.0 * s);
    } else {
        glass::panel(list, px, y0, pw, ph, 40.0 * s, s);
    }
    let selecionada = t.selecionada();
    match (t.aba, selecionada) {
        (ABA_DISCORD, _) if d.estado != Estado::Pronto => entrar_discord(list, atlas, fonts, ui, px, y0, pw, ph, s),
        (ABA_DISCORD, Some(p)) if p.xuid.starts_with("dm:") || p.xuid.starts_with("c:") => conversa(list, theme, atlas, fonts, ui, p, px, y0, pw, ph, s, accent),
        (ABA_DISCORD, Some(p)) if p.xuid.starts_with("g:") => cartao(list, atlas, fonts, ui, p, "servidor do Discord", "[A] Abrir os canais", px, y0, pw, ph, s, accent),
        (ABA_DISCORD, Some(p)) => cartao(list, atlas, fonts, ui, p, "volta para as suas conversas e servidores", "[A] Voltar", px, y0, pw, ph, s, accent),
        (0, Some(p)) => conversa(list, theme, atlas, fonts, ui, p, px, y0, pw, ph, s, accent),
        (1, Some(p)) => cartao(list, atlas, fonts, ui, p, "quer ser seu amigo no Xbox", "[A] Aceitar   [X] Recusar", px, y0, pw, ph, s, accent),
        (1, None) if t.sel >= linhas.len() && !r.convites.is_empty() => {
            let c = &r.convites[(t.sel - linhas.len()).min(r.convites.len() - 1)];
            let msg = if c.party { "Convite para entrar na party".to_string() } else if c.jogo.is_empty() { "Convite para jogar junto".to_string() } else { format!("Convite para jogar {}", c.jogo) };
            list.text(title, px + 48.0 * s, y0 + 60.0 * s, &c.de, glass::TEXT);
            text(list, body, px + 48.0 * s, y0 + 60.0 * s + title.line_height + 8.0 * s, &msg, pw - 96.0 * s, glass::SOFT);
            text(list, micro, px + 48.0 * s, y0 + 60.0 * s + title.line_height + body.line_height + 24.0 * s,
                "Abra o jogo pela Vitrine: o convite aparece dentro dele.", pw - 96.0 * s, glass::SOFT);
        }
        (2, Some(p)) => cartao(list, atlas, fonts, ui, p, if r.amigos.iter().any(|a| a.xuid == p.xuid) { "já é seu amigo" } else { "mande um pedido para jogar e conversar juntos" }, "[A] Enviar pedido de amizade", px, y0, pw, ph, s, accent),
        _ => {
            let dica = match t.aba {
                0 => "Escolha um amigo para conversar.",
                ABA_DISCORD => "Escolha uma conversa, um grupo ou um servidor.",
                1 => "Pedidos de amizade e convites para jogar aparecem aqui.",
                _ => "Aperte Y para buscar alguém pelo gamertag.",
            };
            text(list, body, px + 48.0 * s, y0 + ph * 0.5 - body.line_height * 0.5, dica, pw - 96.0 * s, glass::SOFT);
        }
    }
    let p = enter(2);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    let dicas = match (t.aba, t.no_chat) {
        (0, true) | (ABA_DISCORD, true) => "[A] Escrever   [DPAD] Rolar   [B] Voltar à lista",
        (ABA_DISCORD, false) if !t.recusar_armado.is_empty() => "[X] Aperte de novo para sair da conta do Discord   [B] Cancelar",
        (ABA_DISCORD, false) if d.estado == Estado::Desconectado => "[A] Entrar com QR code   [LB] [RB] Abas   [B] Voltar",
        (ABA_DISCORD, false) if d.estado != Estado::Pronto => "[LB] [RB] Abas   [B] Voltar",
        (ABA_DISCORD, false) if d.no_servidor => "[A] Abrir   [B] Voltar às conversas   [LB] [RB] Abas",
        (ABA_DISCORD, false) => "[A] Abrir   [X] Sair da conta   [LB] [RB] Abas   [B] Voltar",
        (0, false) => "[A] Conversar   [Y] Adicionar amigo   [LB] [RB] Abas   [B] Voltar",
        (1, _) if !t.recusar_armado.is_empty() => "[X] Aperte de novo para recusar   [B] Voltar",
        (1, _) => "[A] Aceitar   [X] Recusar   [LB] [RB] Abas   [B] Voltar",
        _ => "[Y] Buscar gamertag   [A] Enviar pedido   [LB] [RB] Abas   [B] Voltar",
    };
    footer(list, atlas, fonts, ui, f, height, accent, dicas);
}

#[allow(clippy::too_many_arguments)]
fn cabecalho(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, p: &Pessoa, px: f32, y0: f32, pw: f32, s: f32, accent: Color, online: Color) -> f32 {
    let title = atlas.font(fonts.detail_value);
    let micro = atlas.font(fonts.micro);
    let d = 76.0 * s;
    let slot = ui.social.linhas().iter().position(|x| x.xuid == p.xuid).and_then(|i| ui.social.fotos.get(i).copied()).unwrap_or(-1);
    foto(list, px + 32.0 * s, y0 + 28.0 * s, d, slot, accent, s);
    let tx = px + 32.0 * s + d + 22.0 * s;
    text(list, title, tx, y0 + 30.0 * s, &p.gamertag, pw - (tx - px) - 40.0 * s, glass::TEXT);
    text(list, micro, tx, y0 + 30.0 * s + title.line_height + 4.0 * s, &p.presenca, pw - (tx - px) - 40.0 * s,
        if p.online { mix_color(online, glass::WHITE, 0.35) } else { glass::SOFT });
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
    let t = &ui.social;
    let (conversa_com, mensagens, carregando, enviando) = t.conversa();
    let topo = cabecalho(list, atlas, fonts, ui, p, px, y0, pw, s, accent, theme.green);
    list.rect(px + 32.0 * s, topo - 10.0 * s, pw - 64.0 * s, 1.0 * s, alpha(glass::WHITE, 0.10), 0.0);

    // A caixa de escrever, no pé do painel.
    let caixa_h = 72.0 * s;
    let caixa_y = y0 + ph - caixa_h - 24.0 * s;
    let caixa_x = px + 28.0 * s;
    let caixa_w = pw - 56.0 * s;
    list.glass(caixa_x, caixa_y, caixa_w, caixa_h, alpha(glass::WHITE, 0.06), alpha(glass::WHITE, if t.no_chat { 0.5 } else { 0.18 }), 1.2 * s, caixa_h * 0.5);
    let (escrito, cor) = if enviando {
        ("Enviando...", glass::SOFT)
    } else if t.rascunho.is_empty() {
        ("Escreva uma mensagem", glass::FAINT)
    } else {
        (t.rascunho.as_str(), glass::TEXT)
    };
    text(list, body, caixa_x + 30.0 * s, caixa_y + (caixa_h - body.line_height) * 0.5, escrito, caixa_w - 220.0 * s, cor);
    list.prompt(micro, ui, caixa_x + caixa_w - 170.0 * s, caixa_y + (caixa_h - micro.line_height) * 0.5,
        if t.no_chat { "[A] Escrever" } else { "[DPAD] Abrir" }, glass::SOFT);

    // As mensagens, de baixo para cima, recortadas entre o cabeçalho e a caixa.
    let baixo = caixa_y - 18.0 * s;
    if conversa_com != p.xuid && t.aba == ABA_DISCORD && !t.no_chat {
        text(list, micro, px + 48.0 * s, baixo - micro.line_height - 10.0 * s, "Aperte A para abrir a conversa.", pw - 96.0 * s, glass::SOFT);
        return;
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
        let mut y = baixo;
        let fim = mensagens.len().saturating_sub(t.rolagem.min(mensagens.len().saturating_sub(1)));
        for m in mensagens[..fim].iter().rev() {
            if y < topo {
                break;
            }
            // Só emoji (sem desenho na fonte) não vira balão vazio.
            let texto = if m.texto.chars().any(|c| !c.is_whitespace() && body.has(c)) { m.texto.as_str() } else { "(emoji ou figurinha)" };
            let n = contar_linhas(body, texto, max_bolha - pad * 2.0);
            let mut largura: f32 = 0.0;
            quebrar(body, texto, max_bolha - pad * 2.0, |l| largura = largura.max(body.measure(l)));
            let w = (largura + pad * 2.0).max(micro.measure(&m.hora) + pad * 2.0).max(90.0 * s);
            // Em grupo e canal, o nome de quem escreveu vai em cima do balão.
            let com_autor = !m.minha && !m.autor.is_empty() && (p.xuid.starts_with("c:") || p.presenca.starts_with("Grupo"));
            let w = if com_autor { w.max(micro.measure(&m.autor) + pad * 2.0) } else { w };
            let h = n as f32 * lh + pad * 1.4 + micro.line_height + if com_autor { micro.line_height } else { 0.0 };
            y -= h;
            let x = if m.minha { px + pw - 40.0 * s - w } else { px + 40.0 * s };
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
            quebrar(body, texto, max_bolha - pad * 2.0, |l| {
                list.text(body, x + pad, ly, l, glass::TEXT);
                ly += lh;
            });
            list.text(micro, x + w - pad - micro.measure(&m.hora), ly, &m.hora, glass::SOFT);
            y -= 12.0 * s;
        }
    });
}

/// O painel de entrar no Discord: o QR code grande, como no app do PC.
#[allow(clippy::too_many_arguments)]
fn entrar_discord(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, px: f32, y0: f32, pw: f32, ph: f32, s: f32) {
    let title = atlas.font(fonts.detail_value);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let d = &ui.social.discord;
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
            for passo in ["1. Abra o Discord no celular.", "2. Toque na sua foto e em \"Escanear código QR\".", "3. Aponte para o código ao lado e toque em Entrar."] {
                quebrar(body, passo, tw, |l| {
                    list.text(body, x, y, l, glass::SOFT);
                    y += body.line_height;
                });
                y += 12.0 * s;
            }
            text(list, micro, x, y + 18.0 * s, "Sua senha não passa pela Vitrine.", tw, glass::FAINT);
        }
        Estado::Confirme(nome) => {
            text(list, title, x, y0 + 70.0 * s, &format!("Olá, {nome}"), max, glass::TEXT);
            text(list, body, x, y0 + 70.0 * s + title.line_height + 20.0 * s, "Toque em Entrar no celular para terminar.", max, glass::SOFT);
        }
        Estado::Gerando => text(list, body, x, y0 + ph * 0.5 - body.line_height * 0.5, "Gerando o código...", max, glass::SOFT),
        Estado::Conectando => text(list, body, x, y0 + ph * 0.5 - body.line_height * 0.5, "Conectando ao Discord...", max, glass::SOFT),
        _ => {
            text(list, title, x, y0 + 70.0 * s, "Discord na Vitrine", max, glass::TEXT);
            text(list, body, x, y0 + 70.0 * s + title.line_height + 20.0 * s,
                "Suas conversas, grupos e servidores, ao lado dos amigos do Xbox. Você entra lendo um QR code com o app do celular.", max, glass::SOFT);
            list.prompt(micro, ui, x, y0 + 70.0 * s + title.line_height + body.line_height * 3.0 + 60.0 * s, "[A] Mostrar o QR code", glass::TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn palavras_guardam_a_posicao_no_texto() {
        let v: Vec<_> = super::palavra_a_palavra("oi  tudo bem").collect();
        assert_eq!(v, vec![(0, "oi"), (4, "tudo"), (9, "bem")]);
    }
}
