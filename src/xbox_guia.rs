//! O guia do botão Xbox (tema Xbox Series) e as páginas que se abrem dentro dele: conquistas,
//! energia e a confirmação.
//!
//! AS MEDIDAS SÃO DO CONSOLE: posições, tamanhos e cores foram lidos, pixel a pixel, das
//! imagens de 1920×1080 que a Microsoft publicou do guia atual (Xbox Wire, 2026), espelhadas
//! para a esquerda, que é o lado de fábrica. As abas também são as dele: Guia, Pessoas,
//! Conversas, Atividade no jogo, Capturar e Perfil; o som abre do botão do rodapé.
//!
//! A LETRA É A DO CONSOLE, do Windows da pessoa: Bahnschrift na hora e nos títulos, Segoe UI
//! no resto. Os ícones são o Segoe Fluent Icons do Windows, e os que ele não tem vêm de
//! `tungsten-guia.ttf`, desenhada por `assets/console/fonte-icone/guia_fonte.py`.

use super::*;
use crate::ps5ish::{C60, F32, F42, G32, G42, G74, N18, T32, T36};
use crate::xbox_social::{Acao, DoGuia, Pessoa, ABA_DISCORD, ABA_STEAM, ABA_UBISOFT, ABA_WHATSAPP};

/* ------------------------------------------------------------------ */
/* Ícones                                                              */
/* ------------------------------------------------------------------ */

pub const FONTE: &str = "Tungsten Guia";
/// A mesma, em caixa baixa: no tamanho grande só entram as marcas.
pub const FONTE_GRANDE: &str = "tungsten guia";
pub const MARCAS: &[char] = &[DISCORD, ZAP];
pub const ARQUIVO: &[u8] = include_bytes!("../assets/console/icones/tungsten-guia.ttf");
const BOTAO: char = '\u{e000}';
pub(super) const BALOES: char = '\u{e001}';
pub(super) const CONTROLE: char = '\u{e002}';
const COMPARTILHAR: char = '\u{e003}';
const MENU: char = '\u{e004}';
pub(super) const TACA: char = '\u{e005}';
const DIAMANTE: char = '\u{e006}';
// Os do Início.
pub(super) const LIVROS: char = '\u{e007}';
pub(super) const LOJA: char = '\u{e008}';
pub(super) const PASSE: char = '\u{e009}';
pub(super) const LUPA: char = '\u{e00a}';
pub(super) const ENGRENAGEM: char = '\u{e00b}';
pub(super) const PINCEL: char = '\u{e00c}';
/// O disco do gamerscore com o G vazado; ocupa a célula inteira.
pub(super) const SELO_G: char = '\u{e00d}';
// Os da loja.
pub(super) const SACOLA: char = '\u{e00e}';
pub(super) const LUPA_LOJA: char = '\u{e013}';
pub(super) const FECHAR: char = '\u{e00f}';
pub(super) const ESTRELA: char = '\u{e010}';
pub(super) const MEIA: char = '\u{e011}';
pub(super) const VAZIA: char = '\u{e012}';
// Os de "Meus jogos e apps".
pub(super) const APPS: char = '\u{e014}';
pub(super) const LISTA: char = '\u{e015}';
pub(super) const FUNIL: char = '\u{e016}';
pub(super) const BAIXO: char = '\u{e017}';
/// O canto branco da opção em uso, das Configurações; ocupa a célula inteira.
pub(super) const CANTO_USO: char = '\u{e018}';
/// As marcas dos dois serviços de conversa.
pub(super) const DISCORD: char = '\u{e019}';
pub(super) const ZAP: char = '\u{e01a}';
// Os dos blocos das Configurações.
pub(super) const REDE: char = '\u{e01b}';
pub(super) const CABOS: char = '\u{e01c}';
pub(super) const ENERGIA: char = '\u{e01d}';
pub(super) const CONSOLE: char = '\u{e01e}';
pub(super) const DISCOS: char = '\u{e01f}';
/// Os desenhos da fonte do guia.
pub const DA_CASA: &[char] = &[BOTAO, BALOES, CONTROLE, COMPARTILHAR, MENU, TACA, DIAMANTE, LIVROS, LOJA, PASSE, LUPA, ENGRENAGEM, PINCEL, SELO_G, SACOLA, FECHAR, ESTRELA, MEIA, VAZIA, LUPA_LOJA, APPS, LISTA, FUNIL, BAIXO, CANTO_USO, DISCORD, ZAP, REDE, CABOS, ENERGIA, CONSOLE, DISCOS];

pub(super) const FONE: char = '\u{e7f6}';
const GRAVAR: char = '\u{e7c8}';
// Os das Configurações.
pub(super) const SUBIR: char = '\u{e898}';
pub(super) const INFORMA: char = '\u{e946}';
pub(super) const REMOTO: char = '\u{e8af}';
pub(super) const SINO: char = '\u{ea8f}';
pub(super) const LIXEIRA: char = '\u{e74d}';
/// As letras da hora e dos títulos do guia, grandes demais para levarem o alfabeto inteiro ao
/// atlas: só o que elas escrevem.
pub const HORA: &str = "Bahnschrift";
pub const TITULO: &str = "Bahnschrift SemiBold";
pub const DA_HORA: &[char] = &['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', ' ', 'A', 'P', 'M', '—', '-'];
pub const DO_TITULO: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzÁÉÍÓÚÂÊÔÃÕÇáéíóúâêôãõàç…-";
/// A do título da página do teclado: a seminegrita do Windows, em caixa baixa pelo mesmo motivo
/// da loja, e só com as letras dos títulos.
pub const MEIA_GRANDE: &str = "segoe ui semibold";
/// A dos números grandes (quanto do disco está cheio), só com eles.
pub const NUMEROS: &str = "segoe ui";

/// As mesmas duas letras com o alfabeto inteiro dos nomes de jogos, para a loja. A caixa baixa é
/// de propósito: o Windows acha a mesma fonte, e o atlas sabe que o conjunto de letras é outro.
pub const LOJA_LISA: &str = "bahnschrift semilight";
pub const LOJA_MEIA: &str = "bahnschrift semibold";
pub const DA_LOJA: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]_abcdefghijklmnopqrstuvwxyz|~ÁÀÂÃÄÅÆÇÉÈÊËÍÎÏÑÓÒÔÕÖØÚÛÜáàâãäåæçéèêëíìîïñóòôõöøßúùûüºª°²³×…–—‘’“”•·®™";

/// Os do Segoe Fluent Icons que `system_icons::GLYPHS` não tem.
pub const DO_WINDOWS: &[char] = &[FONE, GRAVAR, SUBIR, INFORMA, REMOTO, SINO, LIXEIRA];

/* ------------------------------------------------------------------ */
/* Medidas e cores do console                                          */
/* ------------------------------------------------------------------ */

/// O painel: 540 de largura, a 80 da borda, do 32 ao 1048.
pub(super) const GX: f32 = 80.0;
pub(super) const GL: f32 = 540.0;
const GY: f32 = 32.0;
/// A margem do conteúdo dentro do painel.
const MARGEM: f32 = 30.0;

pub(super) const PAINEL: Color = argb(0xff1f1f1f);
const CHAPA_FOCO: Color = argb(0xff454545);
const ANEL: Color = argb(0xff32a460);
const ACENTO: Color = argb(0xff008746);
/// O verde escuro em que o painel termina embaixo.
const PE: Color = argb(0xff0a3b1f);
const CINZA: Color = argb(0xffafafaf);
const ABA_APAGADA: Color = argb(0xff7a7a7a);
const FIO: Color = argb(0xff4c4c4c);
const DESLIGADO: Color = argb(0xff8a8a8a);
const AMARELO: Color = argb(0xffffd34d);
const VERMELHO: Color = argb(0xffff6b5e);

/* ------------------------------------------------------------------ */
/* Abas e itens                                                        */
/* ------------------------------------------------------------------ */

/// As abas do guia. O som não está na fileira: abre do rodapé da primeira, como no console.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Aba { #[default] Guia, Pessoas, Conversas, Jogo, Capturas, Perfil, Som }

pub(super) const ABAS: [Aba; 6] = [Aba::Guia, Aba::Pessoas, Aba::Conversas, Aba::Jogo, Aba::Capturas, Aba::Perfil];

impl Aba {
    /// A aba acesa na fileira do alto.
    pub(super) fn na_fileira(self) -> usize { ABAS.iter().position(|a| *a == self).unwrap_or(0) }
    fn titulo(self) -> &'static str {
        match self {
            Aba::Guia => "",
            Aba::Pessoas => "Pessoas",
            Aba::Conversas => "Grupos e conversas",
            Aba::Jogo => "Atividade no jogo",
            Aba::Capturas => "Capturar e compartilhar",
            Aba::Perfil => "Perfil e sistema",
            Aba::Som => "Áudio e música",
        }
    }
}

/// O que um item do guia faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Retomar, Inicio, Jogos, Recente(usize),
    Downloads, Perfil, Catalogo, Buscar, Som,
    Amigos, Pedidos, Procurar,
    /// O grupo de voz do Xbox: criar ou, com ele aberto, chamar gente, o microfone e sair.
    Grupo, GrupoMudo, GrupoSair,
    Discord, WhatsApp, Steam, Ubisoft, Conversas, Nova,
    Conquistas, Dlss5, Guardados, Overlay, EasyFps, Ventoinhas, Fechar,
    Capturar, Gravar, Volume, Mudo, Ajustes, Energia,
}

/// Os itens da aba, e quantos deles (no fim) são os botões do rodapé.
pub(super) fn itens(ui: &UiState, aba: Aba) -> (Vec<Item>, usize) {
    use Item::*;
    let aberto = jogando(ui);
    match aba {
        Aba::Guia => {
            let mut v = if aberto { vec![Retomar, Inicio, Jogos] } else { vec![Inicio, Jogos] };
            let cabem = 6 - v.len();
            v.extend((0..ui.home_count).filter(|&k| !aberto || ui.home_games[k] != ui.home_running).take(cabem).map(Recente));
            v.extend([Downloads, Perfil, Catalogo, Buscar, Som]);
            (v, 5)
        }
        Aba::Pessoas => (vec![Amigos, Pedidos, Procurar], 0),
        Aba::Conversas => {
            let mut v = vec![Grupo];
            if ui.party.ativa() { v.extend([GrupoMudo, GrupoSair]); }
            v.extend([Discord, WhatsApp, Steam, Ubisoft, Conversas, Nova]);
            (v, 0)
        }
        Aba::Jogo => {
            let mut v = Vec::new();
            if aberto { v.extend([Retomar, Conquistas]); }
            if ui.tem_quick_resume { v.push(Guardados); }
            if aberto && ui.dlss5.is_some() { v.push(Dlss5); }
            if aberto && ui.overlay_jogo { v.push(Overlay); }
            v.extend([EasyFps, Ventoinhas]);
            if aberto { v.push(Fechar); }
            (v, 0)
        }
        Aba::Capturas => (vec![Gravar, Capturar], 0),
        Aba::Perfil => (vec![Perfil, Ajustes, Downloads, Catalogo, Energia], 0),
        Aba::Som => (vec![Volume, Mudo], 0),
    }
}

/// O item responde agora? (O mesmo critério do menu rápido.)
fn pode(ui: &UiState, item: Item) -> bool {
    match item {
        Item::Retomar | Item::Fechar => jogando(ui),
        Item::Capturar | Item::Gravar => jogando(ui) && !ui.capture.busy,
        Item::Volume | Item::Mudo => ui.audio.available,
        Item::Overlay => jogando(ui) && ui.overlay_jogo,
        Item::Dlss5 => jogando(ui) && ui.dlss5.is_some(),
        Item::Guardados => ui.tem_quick_resume,
        Item::Grupo => ui.gamertag.is_some(),
        Item::GrupoMudo => !ui.party.sem_mic,
        Item::Conquistas => jogando(ui) && matches!(ui.conquistas_estado, Some(Ok(()))),
        _ => true,
    }
}

/// O guia mostra os amigos agora: o serviço deles fica aberto e as fotos sobem.
pub fn mostra_amigos(ui: &UiState) -> bool {
    ui.tema == crate::temas::Tema::Xbox && no_guia(ui) && matches!(ui.xbox.aba, Aba::Pessoas | Aba::Conversas)
}

/// O guia ou uma das páginas que se abrem dentro do painel dele.
pub fn no_painel(ui: &UiState) -> bool {
    na_pilha(ui) || ui.screen == Screen::Console && matches!(ui.console.page, Page::Quick | Page::Achievements | Page::Power | Page::Confirm(_))
}

fn ir_para(ui: &mut UiState, aba: Aba) {
    if ui.xbox.aba != aba { (ui.xbox.aba, ui.xbox.sel, ui.xbox.aba_t) = (aba, 0, 0.0); }
}

/// Abre por cima do guia o painel de uma lista: a aba dela na tela de amigos e o que ela mostra.
fn social(ui: &mut UiState, aba: usize, lista: DoGuia) -> Action {
    let so = &mut ui.social;
    if so.aba != aba { so.trocar_aba(aba); }
    so.no_guia = Some(lista);
    (so.na_trilha, so.selecionando, so.no_mais, so.menu, so.visor) = (false, false, false, None, None);
    // As do Xbox começam sempre do alto; um serviço, de onde estava.
    if so.servico().is_none() { so.sel = so.na_lista().first().copied().unwrap_or(0); so.pedida.clear(); }
    Action::Friends
}

/// Um passo do controle no guia.
pub fn passo_do_guia(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    if i.back {
        if ui.xbox.aba == Aba::Som && ui.xbox.som_do_rodape {
            ir_para(ui, Aba::Guia);
            ui.xbox.sel = itens(ui, Aba::Guia).0.len() - 1;
            return Action::None;
        }
        return if aberto { Action::Resume } else { Action::Previous };
    }
    let (lista, rodape) = itens(ui, ui.xbox.aba);
    let corpo = lista.len() - rodape;
    let mut sel = ui.xbox.sel.min(lista.len() - 1);
    let no_volume = lista[sel] == Item::Volume;
    let no_rodape = sel >= corpo;
    let livre = !no_volume && !no_rodape;
    let troca = (i.tab_next || i.filter_next || (livre && i.right > 0)) as i32 - (i.tab_prev || i.filter_prev || (livre && i.left > 0)) as i32;
    if troca != 0 {
        let aqui = ui.xbox.aba.na_fileira() as i32;
        ir_para(ui, ABAS[(aqui + troca).rem_euclid(ABAS.len() as i32) as usize]);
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
        Item::Buscar => return Action::Buscar,
        Item::Recente(k) => return Action::Game(k),
        Item::Conquistas => { c.open(Page::Achievements); return Action::Achievements; }
        Item::Overlay => return Action::Overlay,
        Item::Dlss5 => c.open(Page::Dlss5),
        Item::Guardados => c.open(Page::Guardados),
        Item::Capturar => return Action::Screenshot,
        Item::Gravar => return Action::Record,
        Item::EasyFps => c.open(Page::Performance),
        Item::Ventoinhas => c.open(Page::Fans),
        Item::Fechar => c.open(Page::Confirm(PowerAction::CloseGame)),
        Item::Volume | Item::Mudo => return Action::Mute,
        Item::Som => { ir_para(ui, Aba::Som); ui.xbox.som_do_rodape = true; }
        Item::Amigos => return social(ui, 0, DoGuia::Amigos),
        Item::Conversas => return social(ui, 0, DoGuia::Conversas),
        Item::Nova => return social(ui, 0, DoGuia::Nova),
        Item::Pedidos => return social(ui, 1, DoGuia::Outra),
        Item::Procurar => return social(ui, 2, DoGuia::Outra),
        Item::Discord => return social(ui, ABA_DISCORD, DoGuia::Outra),
        Item::WhatsApp => return social(ui, ABA_WHATSAPP, DoGuia::Outra),
        Item::Steam => return social(ui, ABA_STEAM, DoGuia::Outra),
        Item::Ubisoft => return social(ui, ABA_UBISOFT, DoGuia::Outra),
        // Com o grupo aberto, a mesma linha chama mais gente.
        Item::Grupo if ui.party.ativa() => return social(ui, 0, DoGuia::Amigos),
        Item::Grupo => ui.social.pedido_da_party = Some(Acao::PartyCriar),
        Item::GrupoMudo => ui.social.pedido_da_party = Some(Acao::PartyMudo),
        Item::GrupoSair => { ui.social.pedido_da_party = Some(Acao::PartySair); ui.xbox.sel = 0; }
        Item::Perfil => return Action::Profile,
        Item::Downloads => return Action::Downloads,
        Item::Ajustes => return Action::Settings,
        Item::Energia => { c.open(Page::Power); c.energia_do_inicio = false; }
    }
    Action::None
}

/// Nas páginas do painel as escolhas ficam uma embaixo da outra: cima e baixo valem os lados.
pub fn entrada_da_pagina(ui: &UiState, i: &mut Input) {
    if ui.tema == crate::temas::Tema::Xbox && matches!(ui.console.page, Page::Confirm(_)) {
        (i.left, i.right) = (i.left + i.up, i.right + i.down);
    }
}

/// A lista de conquistas do painel anda de uma em uma, com o foco nela.
pub fn andar_nas_conquistas(ui: &mut UiState, cima: u32, baixo: u32) {
    let fim = ui.achievements.len().saturating_sub(1);
    ui.achievement_row = ui.achievement_row.min(fim).saturating_add(baixo as usize).min(fim).saturating_sub(cima as usize);
}

/// O guia já na aba do som (as Configurações mandam para cá).
pub fn abrir_no_som(ui: &mut UiState) {
    (ui.xbox.aba, ui.xbox.sel, ui.xbox.no_guia, ui.xbox.som_do_rodape) = (Aba::Som, 0, true, false);
}

/// Só nas capturas: a aba (6 é a do som) e o item do guia.
pub(super) fn foco_de_captura(ui: &mut UiState, aba: usize, sel: usize) {
    let aba = ABAS.get(aba).copied().unwrap_or(Aba::Som);
    (ui.xbox.aba, ui.xbox.sel, ui.xbox.no_guia, ui.xbox.som_do_rodape) = (aba, sel, true, true);
}

/// Só nas capturas: uma das páginas do painel, com conquistas de exemplo.
pub(super) fn pagina_de_captura(ui: &mut UiState, pagina: usize, sel: usize) {
    match pagina {
        1 => {
            ui.console.open(Page::Achievements);
            ui.achievements = (0..28).map(|k| layout::AchievementRow {
                name: ["Primeira vitória", "Só mais uma partida antes de dormir, prometo", "Colecionador", "Sem um arranhão", "Fim da linha"][k % 5].into(),
                description: "Termine a campanha na dificuldade mais alta sem perder nenhum aliado pelo caminho.".into(),
                unlocked: k % 3 != 2, unlocked_on: if k % 3 != 2 { "06/09/2026".into() } else { String::new() },
                gamerscore: 10 + (k as u32 % 5) * 15, secret: k % 7 == 5, icon: -1, ..Default::default()
            }).collect();
            ui.achievement_row = sel;
        }
        2 => { ui.console.open(Page::Power); ui.console.selected = sel; }
        _ => { ui.console.open(Page::Confirm(PowerAction::CloseGame)); ui.console.confirm_yes = sel > 0; }
    }
}

/* ------------------------------------------------------------------ */
/* Peças                                                               */
/* ------------------------------------------------------------------ */

/// Quanto a linha sobe para as maiúsculas caírem no centro.
pub(super) fn sobe(k: usize) -> f32 {
    use crate::ps5ish::{D48, D80, M24, M26, M32, M40, M48};
    match k { N18 => 0.0, R20 | C25 | M24 | M26 => 1.0, M32 => 1.25, M40 => 1.6, D48 | M48 => 1.9, C60 => 3.0, D80 => 3.1, _ => 2.0 }
}

/// "3 novas", "1 nova" ou nada.
fn quantas(n: usize, uma: &str, varias: &str) -> String {
    match n { 0 => String::new(), 1 => format!("1 {uma}"), n => format!("{n} {varias}") }
}

fn nao_lidas(l: &[Pessoa]) -> usize { l.iter().filter(|p| p.nao_lida).count() }

fn conversas_novas(ui: &UiState) -> usize {
    nao_lidas(&ui.social.retrato.amigos) + nao_lidas(&ui.social.whatsapp.lista)
}

/// "25890" como se lê: "25.890".
pub(super) fn com_pontos(n: &str) -> String {
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) { return n.to_string(); }
    let mut s = String::with_capacity(n.len() + 3);
    for (k, c) in n.chars().enumerate() {
        if k > 0 && (n.len() - k) % 3 == 0 { s.push('.'); }
        s.push(c);
    }
    s
}

/// O ícone, o nome e a segunda linha de um item.
fn rotulo(ui: &UiState, item: Item) -> (char, String, String) {
    let (g, nome, sub): (char, &str, String) = match item {
        Item::Retomar => (icon::PLAY, ui.running_name.as_str(), "Aberto agora".into()),
        Item::Inicio => (icon::HOME, "Início", String::new()),
        Item::Jogos => (icon::LIBRARY, "Meus jogos e apps", String::new()),
        Item::Catalogo => (icon::SHOP, "Catálogo", String::new()),
        Item::Buscar => (icon::SEARCH, "Buscar", String::new()),
        Item::Som => (if ui.audio.muted { icon::MUTE } else { icon::VOLUME }, "Áudio e música", String::new()),
        Item::Recente(_) => (CONTROLE, "", String::new()),
        Item::Procurar => (icon::SEARCH, "Encontrar alguém", String::new()),
        Item::Amigos => (icon::PEOPLE, "Amigos", match ui.social.retrato.amigos.iter().filter(|p| p.online).count() {
            1 => "1 amigo online".into(),
            n => format!("{n} amigos online"),
        }),
        Item::Pedidos => (icon::ADD, "Pedidos e convites", quantas(ui.social.retrato.pedidos.len() + ui.social.retrato.convites.len(), "esperando resposta", "esperando resposta")),
        Item::Grupo => (FONE, if ui.party.ativa() { "Grupo" } else { "Iniciar um grupo" }, match ui.party.fase {
            crate::party_xbox::Fase::Conectando => "Conectando…".into(),
            crate::party_xbox::Fase::Conectada => quantas(ui.party.membros.len() + 1, "pessoa", "pessoas"),
            _ => ui.party.erro.clone(),
        }),
        Item::GrupoMudo => (icon::MUTE, "Microfone", if ui.party.sem_mic { "Nenhum microfone ligado".into() } else { String::new() }),
        Item::GrupoSair => (icon::CLOSE, "Sair do grupo", String::new()),
        Item::Discord => (DISCORD, "Discord", quantas(nao_lidas(&ui.social.discord.lista), "conversa nova", "conversas novas")),
        Item::WhatsApp => (ZAP, "WhatsApp", quantas(nao_lidas(&ui.social.whatsapp.lista), "conversa nova", "conversas novas")),
        Item::Steam => (CONTROLE, "Steam", quantas(ui.social.nao_lidas(ABA_STEAM), "conversa nova", "conversas novas")),
        Item::Ubisoft => (CONTROLE, "Ubisoft", quantas(ui.social.nao_lidas(ABA_UBISOFT), "conversa nova", "conversas novas")),
        Item::Conversas => (BALOES, "Conversas", quantas(nao_lidas(&ui.social.retrato.amigos), "não lida", "não lidas")),
        Item::Nova => (icon::ADD, "Nova conversa", String::new()),
        Item::Conquistas => (TACA, "Conquistas", match &ui.conquistas_estado {
            Some(Ok(())) => String::new(),
            Some(Err(motivo)) => motivo.to_string(),
            None => "Verificando…".into(),
        }),
        Item::Dlss5 => (icon::MONITOR, "DLSS 5", ui.dlss5.as_ref().map(|d| d.resumo().to_string()).unwrap_or_default()),
        Item::Guardados => (icon::REFRESH, "Quick resume", match crate::retomar::resumo() { r if r.is_empty() => "Experimental".into(), r => r }),
        Item::Overlay => (icon::MONITOR, "Overlay do jogo", "RenoDX e DLSS".into()),
        Item::Capturar => (icon::CAMERA, "Capturar imagem", String::new()),
        Item::Gravar => if ui.capture.recording { (icon::STOP, "Parar gravação", "Gravando".into()) } else { (GRAVAR, "Começar a gravar", String::new()) },
        Item::EasyFps => (icon::SPEED, "FPS e temperaturas", String::new()),
        Item::Ventoinhas => (icon::COOL, "Ventoinhas", String::new()),
        Item::Fechar => (icon::CLOSE, "Fechar jogo", String::new()),
        Item::Volume => (icon::VOLUME, "Volume", String::new()),
        Item::Mudo => (icon::MUTE, "Silenciar", String::new()),
        Item::Perfil => (TACA, "Jogos e conquistas", String::new()),
        Item::Downloads => (icon::DOWNLOAD, "Downloads", match ui.downloads_ativos { 0 => String::new(), n => format!("{n} em andamento") }),
        Item::Ajustes => (icon::SETTINGS, "Configurações", String::new()),
        Item::Energia => (icon::POWER, "Energia", String::new()),
    };
    (g, nome.to_string(), sub)
}

/// De que bloco o item é: entre um bloco e outro vai o fio.
fn bloco_do_item(item: Item) -> u8 {
    match item {
        Item::Recente(_) | Item::Procurar | Item::Perfil | Item::Discord | Item::WhatsApp | Item::Steam | Item::Ubisoft => 1,
        Item::Conversas | Item::Nova | Item::Ajustes | Item::Downloads | Item::Catalogo | Item::Conquistas | Item::Dlss5 | Item::Guardados | Item::Overlay => 2,
        Item::Energia | Item::EasyFps | Item::Ventoinhas => 3,
        Item::Fechar => 4,
        _ => 0,
    }
}

/// A altura do item (a caixa do foco) na aba.
fn altura(item: Item, aba: Aba, sub: &str) -> f32 {
    match (aba, item) {
        (Aba::Guia, _) => 106.0,
        (_, Item::Retomar | Item::Volume) => 96.0,
        (Aba::Pessoas, _) => if sub.is_empty() { 74.0 } else { 112.0 },
        (_, Item::Discord | Item::WhatsApp | Item::Steam | Item::Ubisoft) => 92.0,
        (Aba::Conversas, _) if !sub.is_empty() => 106.0,
        _ if sub.is_empty() => 72.0,
        _ => 84.0,
    }
}

impl Tela<'_, '_, '_> {
    /// `diz` com a linha onde o console a põe: ele centra pela altura das maiúsculas.
    pub(super) fn fala(&mut self, k: usize, x: f32, cy: f32, t: &str, cor: Color) -> f32 { self.diz(k, x, cy - sobe(k), t, cor) }
    pub(super) fn fala_ate(&mut self, k: usize, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 { self.diz_ate(k, x, cy - sobe(k), t, max, cor) }
    /// Um ícone de traço fino, da fonte do Windows ou da do guia, numa célula de `d`.
    pub(super) fn fino(&mut self, g: char, cx: f32, cy: f32, d: f32, cor: Color) {
        let s = self.r.s;
        let k = if d > 60.0 && MARCAS.contains(&g) { G74 } else { match (DA_CASA.contains(&g), d > 34.0) { (true, true) => G42, (true, false) => G32, (false, true) => F42, (false, false) => F32 } };
        let f = self.letra(k);
        crate::settings_screen::symbol(self.list, f, g, (cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, cor);
    }
    /// O foco do guia: o anel claro de 4, um vão de 4 em que o brilho aparece, e a chapa cinza.
    pub(super) fn foco_do_guia(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (s, p) = (self.r.s, if self.ui.motion.reduced { 1.0 } else { trecho(desde_o_foco(self.ui), 0.0, 0.10) });
        for k in 0..14 {
            let f = 1.0 + k as f32;
            let forca = 0.40 * (1.0 - k as f32 / 14.0);
            self.list.bordered((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, alpha(ACENTO, 0.0), alpha(ACENTO, forca * p), s, (10.0 + f) * s);
        }
        self.ret(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 9.0, alpha(ACENTO, 0.15 * p));
        self.ret(x + 8.0, y + 8.0, w - 16.0, h - 16.0, 4.0, CHAPA_FOCO);
        self.list.bordered(x * s, y * s, w * s, h * s, alpha(ANEL, 0.0), alpha(ANEL, p), 4.0 * s, 10.0 * s);
    }
    /// A bolinha com a conta, no canto de um ícone.
    pub(super) fn selo(&mut self, cx: f32, cy: f32, n: usize) {
        if n == 0 { return; }
        let txt = if n > 9 { "9+".to_string() } else { n.to_string() };
        self.ret(cx - 14.0, cy - 14.0, 28.0, 28.0, 14.0, ACENTO);
        let w = self.mede(N18, &txt);
        self.fala(N18, cx - w * 0.5, cy, &txt, BRANCO);
    }
    /// A chave liga/desliga, com o estado escrito antes dela. `fim` é a borda direita.
    pub(super) fn chave_xbox(&mut self, fim: f32, cy: f32, sim: bool, cor: Color) {
        let s = self.r.s;
        let x = fim - 47.0;
        if sim {
            self.ret(x, cy - 12.0, 47.0, 24.0, 12.0, ANEL);
            self.ret(x + 28.0, cy - 7.0, 14.0, 14.0, 7.0, BRANCO);
        } else {
            self.list.bordered(x * s, (cy - 12.0) * s, 47.0 * s, 24.0 * s, alpha(cor, 0.0), cor, 2.0 * s, 12.0 * s);
            self.ret(x + 6.0, cy - 6.0, 12.0, 12.0, 6.0, cor);
        }
        let txt = if sim { "Ligado" } else { "Desligado" };
        let w = self.mede(R26, txt);
        self.fala(R26, x - 14.0 - w, cy, txt, CINZA);
    }
    /// O G do gamerscore: o disco branco com a letra recortada.
    fn g(&mut self, cx: f32, cy: f32, d: f32) { self.ponto(cx, cy, d, false); }
    /// O mesmo disco, com o P dos pontos do RetroAchievements quando `retro`.
    pub(super) fn ponto(&mut self, cx: f32, cy: f32, d: f32, retro: bool) {
        self.ret(cx - d * 0.5, cy - d * 0.5, d, d, d * 0.5, BRANCO);
        let l = if retro { "P" } else { "G" };
        let w = self.mede(N18, l);
        self.fala(N18, cx - w * 0.5, cy - 0.5, l, argb(0xff1a1a1a));
    }
    /// O nome em até duas linhas, no meio da altura.
    fn duas_linhas(&mut self, x: f32, cy: f32, t: &str, largura: f32, cor: Color) {
        let linhas = self.quebra(R26, t, largura, 2);
        for (n, l) in linhas.iter().enumerate() {
            self.fala_ate(R26, x, cy + (n as f32 - (linhas.len() - 1) as f32 * 0.5) * 35.0, l, largura, cor);
        }
    }
    /// O painel, com a sombra em volta e o pé puxado para a cor do tema.
    pub(super) fn painel_do_guia(&mut self) {
        let (s, h) = (self.r.s, self.r.h - GY * 2.0);
        for k in 0..10 {
            let f = 2.0 + k as f32 * 2.0;
            self.list.bordered((GX - f) * s, (GY - f) * s, (GL + f * 2.0) * s, (h + f * 2.0) * s, alpha(PRETO, 0.0), alpha(PRETO, 0.22 * (1.0 - k as f32 / 10.0)), 2.0 * s, (16.0 + f) * s);
        }
        self.ret(GX, GY, GL, h, 16.0, PAINEL);
        let de = GY + 490.0;
        self.list.shade(GX * s, de * s, GL * s, (GY + h - de) * s, PE, 16.0 * s);
    }
}

/// O jogo aberto (ou o Início) escurecido, a hora com o que vem acima dela, e as dicas ao lado do painel.
fn em_volta(t: &mut Tela, lib: &Library, w: f32, h: f32, p: f32, dicas: bool) {
    let ui = t.ui;
    if crate::jogo_atras::desenhar(t.list, ui, w, h) {
        // O jogo continua à vista: o console só o escurece um pouco, mais do lado do painel.
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.38 * p), 0.0);
    } else {
        arte(t, w, h);
        if !jogando(ui) { corpo_do_inicio(t, lib, w, h, false); }
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.66 * p), 0.0);
    }
    layout::alvos_cobrir();

    let fim = t.r.w - 150.0;
    let hora = ui.console_clock.clone();
    let hw = t.mede(C60, &hora);
    t.fala(C60, fim - hw, 157.0, &hora, BRANCO);
    let mut x = fim;
    if let Some(b) = ui.controle_bateria {
        // A pilha: o contorno, o polo e a carga.
        let (cor, s) = (if b.porcento <= 20 && !b.carregando { VERMELHO } else { BRANCO }, t.r.s);
        t.ret(x - 3.0, 93.5, 3.0, 7.0, 1.0, cor);
        t.list.bordered((x - 26.0) * s, 90.5 * s, 23.0 * s, 13.0 * s, alpha(cor, 0.0), cor, 1.6 * s, 1.5 * s);
        t.ret(x - 23.0, 93.5, (17.0 * b.porcento.min(100) as f32 / 100.0).max(2.0), 7.0, 0.5, if b.carregando { ANEL } else { cor });
        x -= 45.0;
    }
    if ui.audio.available && ui.audio.muted {
        t.fino(icon::MUTE, x - 12.0, 97.0, 25.0, BRANCO);
        x -= 44.0;
    }
    if !ui.gamerscore.is_empty() {
        let g = com_pontos(&ui.gamerscore);
        let gw = t.mede(N18, &g);
        t.fala(N18, x - gw, 97.0, &g, BRANCO);
        t.g(x - gw - 23.0, 97.0, 28.0);
    }

    let x = GX + GL + 48.0;
    let mut y = 163.0;
    if dicas {
        for (g, texto) in [(BOTAO, "Segure para trocar de aplicativo"), (MENU, "Configurações")] {
            t.fino(g, x + 18.0, y, 38.0, BRANCO);
            t.fala(R26, x + 46.0, y + 2.0, texto, BRANCO);
            y += 52.0;
        }
    }
    let gravando = if ui.capture.recording { VERMELHO } else { CINZA };
    // Com um painel das conversas aberto o lugar dos recados é dele.
    if na_pilha(ui) { return; }
    let recados = [(ui.audio.message.as_str(), AMARELO), (ui.console.message.as_str(), AMARELO), (if dicas { ui.capture.message.as_str() } else { "" }, gravando)];
    for (linha, cor) in recados {
        if linha.is_empty() { continue; }
        t.fala_ate(R20, x + 46.0, y, linha, (t.r.w - x - 446.0).max(300.0), cor);
        y += 36.0;
    }
}

fn abrindo(ui: &UiState) -> f32 { if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.18) } }

/// O guia, por cima do Início escurecido.
#[allow(clippy::too_many_arguments)]
pub fn guia(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let p = abrindo(ui);
        em_volta(t, lib, w, h, p, true);
        let s = t.r.s;
        let at = t.list.mark();
        painel_da_aba(t, lib);
        if p < 1.0 { t.list.shift_fade(at, (p - 1.0) * 90.0 * s, 0.0, p); }
    });
}

/// O guia parado atrás dos painéis das conversas.
pub(super) fn aba_atras(t: &mut Tela, lib: &Library, w: f32, h: f32) {
    em_volta(t, lib, w, h, 1.0, false);
    painel_da_aba(t, lib);
}

/// O painel com a fileira das abas e o que a aberta mostra.
fn painel_da_aba(t: &mut Tela, lib: &Library) {
    let (ui, s) = (t.ui, t.r.s);
    t.painel_do_guia();
    // O alto escurece até a linha das abas.
    t.list.shade(GX * s, (GY + 40.0) * s, GL * s, 68.0 * s, alpha(PRETO, 0.22), 0.0);
    let aqui = ui.xbox.aba.na_fileira();
    for (k, a) in ABAS.iter().enumerate() {
        let cx = GX + 60.0 + 84.0 * k as f32;
        let cor = if k == aqui { BRANCO } else { ABA_APAGADA };
        match a {
            Aba::Guia | Aba::Som => t.fino(BOTAO, cx, 88.0, 42.0, cor),
            Aba::Pessoas => t.fino(icon::PEOPLE, cx, 88.0, 40.0, cor),
            Aba::Conversas => t.fino(BALOES, cx, 88.0, 42.0, cor),
            Aba::Jogo => t.fino(CONTROLE, cx, 88.0, 42.0, cor),
            Aba::Capturas => t.fino(COMPARTILHAR, cx, 88.0, 42.0, cor),
            Aba::Perfil => t.avatar(cx - 26.0, 62.0, 52.0),
        }
        let conta = match a { Aba::Pessoas => ui.social.retrato.pedidos.len(), Aba::Conversas => conversas_novas(ui), _ => 0 };
        t.selo(cx + 17.0, 70.0, conta);
        if k == aqui { t.ret(cx - 42.0, 140.0, 84.0, 9.0, 4.0, ACENTO); }
        t.list.alvo_agir((cx - 42.0) * s, 40.0 * s, 84.0 * s, 109.0 * s, |ui, i| ir_para(ui, ABAS[i.min(ABAS.len() - 1)]), k);
    }
    let conteudo = t.list.mark();
    corpo_do_guia(t, lib, ui.xbox.aba);
    let a = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.aba_t, 0.0, 0.16) };
    if a < 1.0 { t.list.shift_fade(conteudo, 0.0, 0.0, a); }
}

fn corpo_do_guia(t: &mut Tela, lib: &Library, aba: Aba) {
    let ui = t.ui;
    let s = t.r.s;
    let (lista, rodape) = itens(ui, aba);
    let corpo = lista.len() - rodape;
    // Atrás de outro painel nada está em foco.
    let sel = if na_pilha(ui) { usize::MAX } else { ui.xbox.sel.min(lista.len() - 1) };
    let ao_item: fn(&mut UiState, usize) = |ui, i| ui.xbox.sel = i;
    let (tx, fim) = (GX + MARGEM, GX + GL - MARGEM);
    let mut y = 182.0;
    if aba != Aba::Guia {
        t.fala(T32, GX + 32.0, 187.0, aba.titulo(), BRANCO);
        y = if aba == Aba::Pessoas { 216.0 } else { 222.0 };
    }
    let recado = match aba {
        Aba::Perfil => {
            // O nome, e embaixo a foto com o que os amigos veem (`presenca_xbox.rs`).
            t.fala_ate(R26, tx, 256.0, ui.gamertag.as_deref().unwrap_or("Sem conta do Xbox"), GL - 60.0, BRANCO);
            t.avatar(tx, 280.0, 52.0);
            let estado = match ui.xbox_status.as_ref() { Some((_, frase)) => frase.as_str(), None if ui.gamertag.is_some() => "Conectado", None => "Entre em Configurações" };
            t.fala_ate(R26, tx + 66.0, 307.0, estado, GL - 126.0, CINZA);
            y = 357.0;
            ""
        }
        Aba::Jogo if !jogando(ui) => "Nenhum jogo aberto.",
        Aba::Capturas if !jogando(ui) => "Abra um jogo para capturar a tela.",
        _ => "",
    };
    if !recado.is_empty() {
        t.fala_ate(R26, tx, 256.0, recado, GL - 60.0, CINZA);
        y = 294.0;
    }
    for (k, &item) in lista[..corpo].iter().enumerate() {
        if k > 0 && bloco_do_item(item) != bloco_do_item(lista[k - 1]) {
            // Na primeira aba o fio vai de ponta a ponta das capas; nas outras, do texto.
            let (x, w) = if aba == Aba::Guia { (GX + 15.0, GL - 30.0) } else { (tx, 480.0) };
            // Nas conversas o ícone grande dos serviços pede mais espaço.
            let (fio, vao) = if aba == Aba::Conversas { if item == Item::Discord { (15.0, 44.0) } else { (28.0, 54.0) } } else { (19.0, 40.0) };
            t.ret(x, y + fio, w, 2.0, 0.0, FIO);
            y += vao;
        }
        let (g, nome, sub) = rotulo(ui, item);
        let alto = altura(item, aba, &sub);
        let foco = sel == k;
        let cor = if pode(ui, item) { BRANCO } else { DESLIGADO };
        if foco { t.foco_do_guia(GX + 10.0, y, GL - 20.0, alto); }
        let cy = y + alto * 0.5;
        let jogo = match item {
            Item::Recente(n) => ui.home_games.get(n).copied(),
            Item::Retomar => Some(ui.home_running),
            _ => None,
        }.map(|i| i as usize).filter(|&i| i < lib.len());
        if aba == Aba::Guia {
            let (x, cabe) = (GX + 124.0, GL - 148.0);
            let nome = match (jogo, item) { (Some(i), Item::Recente(_)) => lib.title(i).to_string(), _ => nome };
            match jogo {
                Some(i) => t.quadrada(lib, i, GX + 18.0, cy - 42.0, 84.0),
                None => t.fino(g, GX + 62.0, cy, 36.0, cor),
            }
            if sub.is_empty() {
                t.duas_linhas(x, cy, &nome, cabe, cor);
            } else {
                t.fala_ate(R26, x, cy - 16.0, &nome, cabe, cor);
                t.fala_ate(R20, x, cy + 18.0, &sub, cabe, CINZA);
            }
        } else {
            // O texto começa a 78 com ícone; a foto e a capa pedem mais.
            let x = match item {
                // Em Pessoas e nas conversas do Xbox a linha é só o texto; os serviços têm a marca grande.
                Item::Discord | Item::WhatsApp | Item::Steam | Item::Ubisoft => { t.fino(g, GX + 51.0, cy, 46.0, cor); GX + 92.0 }
                Item::Grupo => { t.fino(g, GX + 49.0, cy, 36.0, cor); GX + 92.0 }
                _ if matches!(aba, Aba::Pessoas | Aba::Conversas) => tx,
                Item::Retomar => {
                    match jogo { Some(i) => t.quadrada(lib, i, tx - 6.0, cy - 36.0, 72.0), None => t.fino(g, tx + 28.0, cy, 32.0, cor) }
                    tx + 84.0
                }
                _ => { t.fino(g, GX + 46.0, if item == Item::Volume { cy - 17.0 } else { cy - 2.0 }, 32.0, cor); GX + 78.0 }
            };
            let cabe = fim - x;
            match item {
                Item::Volume => {
                    let v = ui.audio.percent.min(100);
                    t.fala(R26, x, cy - 15.0, &nome, cor);
                    let texto = v.to_string();
                    let vw = t.mede(R26, &texto);
                    t.fala(R26, fim - vw, cy - 15.0, &texto, CINZA);
                    let cheio = cabe * v as f32 / 100.0;
                    t.ret(x, cy + 20.0, cabe, 4.0, 2.0, ABA_APAGADA);
                    t.ret(x, cy + 20.0, cheio, 4.0, 2.0, if ui.audio.muted { CINZA } else { ANEL });
                    t.ret(x + (cheio - 10.0).clamp(0.0, cabe - 20.0), cy + 12.0, 20.0, 20.0, 10.0, BRANCO);
                }
                Item::Mudo => { t.fala(R26, x, cy, &nome, cor); t.chave_xbox(fim, cy, ui.audio.muted, cor); }
                Item::GrupoMudo if sub.is_empty() => { t.fala(R26, x, cy, &nome, cor); t.chave_xbox(fim, cy, !ui.party.mudo, cor); }
                Item::EasyFps => { t.fala_ate(R26, x, cy, &nome, cabe - 180.0, cor); t.chave_xbox(fim, cy, ui.easyfps_on, cor); }
                _ if sub.is_empty() => { t.fala_ate(R26, x, cy, &nome, cabe, cor); }
                _ if matches!(aba, Aba::Pessoas | Aba::Conversas) => {
                    t.fala_ate(R26, x, cy - 17.0, &nome, cabe, cor);
                    t.fala_ate(R26, x, cy + 18.0, &sub, cabe, CINZA);
                }
                _ => {
                    t.fala_ate(R26, x, cy - 14.0, &nome, cabe, cor);
                    t.fala_ate(R20, x, cy + 17.0, &sub, cabe, CINZA);
                }
            }
        }
        t.list.alvo_foco((GX + 10.0) * s, y * s, (GL - 20.0) * s, alto * s, foco, ao_item, k);
        y += if aba == Aba::Guia { 108.0 } else { alto };
    }
    let nota = match aba {
        Aba::Som => ui.audio.device.as_str(),
        Aba::Capturas => ui.capture.message.as_str(),
        Aba::Pessoas if ui.social.retrato.amigos.is_empty() => {
            let r = &ui.social.retrato;
            if r.carregando { "Procurando seus amigos…" } else if ui.gamertag.is_none() { "Entre na sua conta do Xbox em Configurações." } else { r.aviso.as_str() }
        }
        _ => "",
    };
    if !nota.is_empty() { t.fala_ate(R20, tx, y + 26.0, nota, GL - 60.0, CINZA); }

    /* ---------------- os botões do pé ---------------- */
    let by = t.r.h - 135.0;
    for (n, &item) in lista[corpo..].iter().enumerate() {
        let (k, x) = (corpo + n, GX + 15.0 + 106.0 * n as f32);
        let foco = sel == k;
        if foco { t.foco_do_guia(x - 6.0, by - 6.0, 98.0, 98.0); } else { t.ret(x, by, 86.0, 86.0, 4.0, argb(0x73000000)); }
        let (g, nome, _) = rotulo(ui, item);
        t.fino(g, x + 43.0, by + 43.0, 34.0, BRANCO);
        if item == Item::Downloads { t.selo(x + 62.0, by + 24.0, ui.downloads_ativos as usize); }
        if foco {
            // O nome do botão aparece em cima dele.
            let tw = t.mede(R20, &nome);
            t.fala(R20, (x + 43.0 - tw * 0.5).clamp(GX + 15.0, GX + GL - 15.0 - tw), by - 32.0, &nome, BRANCO);
        }
        t.list.alvo_foco(x * s, by * s, 86.0 * s, 86.0 * s, foco, ao_item, k);
    }
}

/* ------------------------------------------------------------------ */
/* As páginas do painel: conquistas, energia e confirmação             */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn pagina(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let p = abrindo(ui);
        em_volta(t, lib, w, h, p, false);
        let at = t.list.mark();
        t.painel_do_guia();
        let conteudo = t.list.mark();
        match ui.console.page {
            Page::Achievements => conquistas(t, lib),
            Page::Confirm(acao) => confirmar(t, acao),
            _ => energia(t),
        }
        let s = t.r.s;
        let a = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.aba_t, 0.0, 0.16) };
        if a < 1.0 { t.list.shift_fade(conteudo, 0.0, 0.0, a); }
        if p < 1.0 { t.list.shift_fade(at, (p - 1.0) * 90.0 * s, 0.0, p); }
    });
}

/// Uma linha de 72 das páginas do painel, com o ícone quando ele vem.
#[allow(clippy::too_many_arguments)]
fn linha(t: &mut Tela, y: f32, g: Option<char>, nome: &str, foco: bool, cor: Color, ir: fn(&mut UiState, usize), k: usize) {
    let s = t.r.s;
    if foco { t.foco_do_guia(GX + 10.0, y, GL - 20.0, 72.0); }
    if let Some(g) = g { t.fino(g, GX + 46.0, y + 34.0, 32.0, cor); }
    let x = if g.is_some() { GX + 78.0 } else { GX + MARGEM };
    t.fala_ate(R26, x, y + 36.0, nome, GX + GL - MARGEM - x, cor);
    t.list.alvo_foco((GX + 10.0) * s, y * s, (GL - 20.0) * s, 72.0 * s, foco, ir, k);
}

fn energia(t: &mut Tela) {
    let ui = t.ui;
    t.fala(T36, GX + 32.0, 72.0, "Energia", BRANCO);
    let acoes = [(PowerAction::Shutdown, icon::POWER), (PowerAction::Restart, icon::REFRESH), (PowerAction::Exit, icon::CLOSE), (PowerAction::Hide, icon::MONITOR)];
    for (k, (acao, g)) in acoes.into_iter().enumerate() {
        // Desligar e reiniciar são do console; os outros dois, só do Tungsten.
        let y = 112.0 + 72.0 * k as f32 + if k > 1 { 40.0 } else { 0.0 };
        if k == 2 { t.ret(GX + MARGEM, y - 21.0, 480.0, 2.0, 0.0, FIO); }
        linha(t, y, Some(g), acao.label(), ui.console.selected == k, BRANCO, |ui, i| ui.console.selected = i, k);
    }
}

fn confirmar(t: &mut Tela, acao: PowerAction) {
    let ui = t.ui;
    t.fala_ate(T36, GX + 32.0, 72.0, acao.label(), GL - 64.0, BRANCO);
    let nota = match acao {
        PowerAction::Exit => "O painel será encerrado. Seu jogo permanece aberto.",
        PowerAction::CloseGame => "Salve seu progresso antes de fechar o jogo.",
        _ => &crate::retomar::nota_ao_desligar(),
    };
    let mut y = 124.0;
    for l in t.quebra(R26, nota, GL - 60.0, 4) {
        t.fala(R26, GX + MARGEM, y, &l, CINZA);
        y += 35.0;
    }
    y += 6.0;
    let sim = if ui.console.busy { "Aguarde…" } else { acao.label() };
    for (k, nome) in ["Cancelar", sim].into_iter().enumerate() {
        let cor = if k == 1 && ui.console.busy { DESLIGADO } else { BRANCO };
        linha(t, y + 72.0 * k as f32, None, nome, ui.console.confirm_yes == (k == 1), cor, |ui, i| ui.console.confirm_yes = i == 1, k);
    }
}

/// O anel de progresso: a trilha cinza e, por cima, o arco verde a partir do alto.
fn anel_de_progresso(t: &mut Tela, cx: f32, cy: f32, v: f32) {
    let s = t.r.s;
    t.list.bordered((cx - 36.0) * s, (cy - 36.0) * s, 72.0 * s, 72.0 * s, alpha(FIO, 0.0), FIO, 8.0 * s, 36.0 * s);
    let passos = (v.clamp(0.0, 1.0) * 128.0).round() as usize;
    if passos == 0 { return; }
    for k in 0..=passos {
        let a = (k as f32 / 128.0) * std::f32::consts::TAU;
        t.ret(cx + 32.0 * a.sin() - 4.0, cy - 32.0 * a.cos() - 4.0, 8.0, 8.0, 4.0, ACENTO);
    }
}

/// A barra fina embaixo de uma linha.
fn barra(t: &mut Tela, x: f32, y: f32, w: f32, v: f32) {
    t.ret(x, y, w, 4.0, 2.0, argb(0xff5a5a5a));
    if v > 0.0 { t.ret(x, y, (w * v.min(1.0)).max(4.0), 4.0, 2.0, ACENTO); }
}

/// Uma conquista como o painel a mostra.
pub(super) struct UmaConquista<'a> {
    pub nome: &'a str,
    pub descricao: &'a str,
    pub icone: i32,
    pub obtida: bool,
    pub secreta: bool,
    pub gs: u32,
    /// Quando foi obtida, como se lê. Vazio quando não se sabe.
    pub quando: std::borrow::Cow<'a, str>,
    /// Quantos por cento dos jogadores têm; negativo quando não se sabe.
    pub raridade: f32,
}

/// De onde vem a capa do jogo no cartão da conquista em foco.
#[derive(Clone, Copy)]
pub(super) enum Capa { Jogo(usize), Quadrada(u32), Icone(u32), Nenhuma }

/// A lista de conquistas de um jogo no painel do guia: a do jogo aberto, a da página de um
/// jogo e a de um jogo do perfil são a mesma, como no console.
pub(super) struct Conquistas<'a> {
    pub jogo: &'a str,
    pub linhas: Vec<UmaConquista<'a>>,
    pub sel: usize,
    /// O que dizer quando não há nenhuma: a frase e a explicação.
    pub vazio: (&'a str, &'a str),
    /// Os pontos são do RetroAchievements, e não G do Xbox.
    pub retro: bool,
    pub capa: Capa,
    pub ir: fn(&mut UiState, usize),
}

impl<'a> Conquistas<'a> {
    /// As do jogo que o Tungsten tem na mão (`ui.achievements`).
    pub fn do_jogo(ui: &'a UiState, nome: &'a str, jogo: Option<usize>, vazio: (&'a str, &'a str)) -> Self {
        let linhas = ui.achievements.iter().map(|a| UmaConquista {
            nome: &a.name, descricao: &a.description, icone: a.icon, obtida: a.unlocked, secreta: a.secret, gs: a.gamerscore,
            quando: a.unlocked_on.as_str().into(), raridade: -1.0,
        }).collect();
        Conquistas { jogo: nome, linhas, sel: ui.achievement_row, vazio, retro: false, capa: jogo.map_or(Capa::Nenhuma, Capa::Jogo), ir: |ui, i| ui.achievement_row = i }
    }
}

/// O painel de conquistas por cima de outra tela, que já escurece junto. `p` é quanto ele chegou.
pub(super) fn painel_de_conquistas(t: &mut Tela, lib: &Library, c: &Conquistas, p: f32) {
    let s = t.r.s;
    t.list.rect(0.0, 0.0, t.r.w * s, t.r.h * s, alpha(PRETO, 0.66 * p), 0.0);
    layout::alvos_cobrir();
    let at = t.list.mark();
    t.painel_do_guia();
    lista_de_conquistas(t, lib, c);
    if p < 1.0 { t.list.shift_fade(at, (p - 1.0) * 90.0 * s, 0.0, p); }
}

fn conquistas(t: &mut Tela, lib: &Library) {
    let ui = t.ui;
    let vazio = if ui.conquistas_lendo {
        ("Lendo as conquistas…", "A lista aparece aqui em instantes.")
    } else {
        ("Nenhuma conquista para mostrar", if ui.conquistas_aviso.is_empty() { "Este jogo não tem conquistas conhecidas." } else { ui.conquistas_aviso.as_str() })
    };
    let jogo = Some(ui.home_running as usize).filter(|&i| i < lib.len());
    lista_de_conquistas(t, lib, &Conquistas::do_jogo(ui, &ui.running_name, jogo, vazio));
}

fn lista_de_conquistas(t: &mut Tela, lib: &Library, c: &Conquistas) {
    let s = t.r.s;
    let (x, fim) = (GX + 32.0, GX + GL - 32.0);
    t.fala(T36, x, 72.0, "Conquistas", BRANCO);
    t.fala_ate(R26, x, 116.0, c.jogo, GL - 64.0, CINZA);
    let total = c.linhas.len();
    if total == 0 {
        t.fala_ate(R26, x, 190.0, c.vazio.0, GL - 64.0, BRANCO);
        for (n, l) in t.quebra(R26, c.vazio.1, GL - 64.0, 5).iter().enumerate() { t.fala(R26, x, 232.0 + 35.0 * n as f32, l, CINZA); }
        return;
    }
    let obtidas = c.linhas.iter().filter(|a| a.obtida).count();
    let g_total: u32 = c.linhas.iter().map(|a| a.gs).sum();
    let g_obtido: u32 = c.linhas.iter().filter(|a| a.obtida).map(|a| a.gs).sum();
    let parte = obtidas as f32 / total as f32;

    /* ---------------- os dois anéis ---------------- */
    let conta = |t: &mut Tela, x: f32, a: String, b: String| {
        let w = t.fala(R26, x, 200.0, &a, BRANCO);
        t.fala(R26, x + w, 200.0, &format!("/{b}"), CINZA);
    };
    let mut ax = x + 36.0;
    // Só o Xbox dá pontos; na lista da Steam fica só a taça.
    if g_total > 0 {
        anel_de_progresso(t, ax, 200.0, g_obtido as f32 / g_total as f32);
        t.ponto(ax, 200.0, 26.0, c.retro);
        conta(t, ax + 52.0, g_obtido.to_string(), g_total.to_string());
        ax += 246.0;
    }
    anel_de_progresso(t, ax, 200.0, parte);
    t.fino(TACA, ax, 200.0, 28.0, BRANCO);
    conta(t, ax + 52.0, obtidas.to_string(), total.to_string());

    /* ---------------- o jogo inteiro ---------------- */
    let completo = obtidas == total;
    t.fino(DIAMANTE, x + 36.0, 318.0, 42.0, if completo { ANEL } else { ABA_APAGADA });
    t.fala(R26, x + 88.0, 298.0, if completo { "Jogo completo" } else { "Completar o jogo" }, BRANCO);
    t.fala(R26, x + 88.0, 338.0, &format!("{obtidas}/{total}"), CINZA);
    let pct = format!("{}%", obtidas * 100 / total);
    let pw = t.mede(R26, &pct);
    t.fala(R26, fim - pw, 338.0, &pct, CINZA);
    barra(t, x, 371.0, fim - x, parte);

    /* ---------------- a lista ---------------- */
    let (topo, passo) = (408.0, 103.0);
    let cabem = (((t.r.h - GY - 8.0 - topo) / passo).floor() as usize).max(1);
    let sel = c.sel.min(total - 1);
    let primeira = sel.saturating_sub(cabem / 2).min(total.saturating_sub(cabem));
    let secreta = |a: &UmaConquista| a.secreta && !a.obtida;
    for (k, a) in c.linhas.iter().enumerate().skip(primeira).take(cabem) {
        let y = topo + (k - primeira) as f32 * passo;
        let foco = k == sel;
        if foco { t.foco_do_guia(GX + 10.0, y, GL - 20.0, 94.0); }
        let mut borda = fim;
        if a.gs > 0 {
            let g = a.gs.to_string();
            let gw = t.mede(R26, &g);
            t.fala(R26, fim - gw, y + 39.0, &g, BRANCO);
            t.ponto(fim - gw - 16.0, y + 39.0, 21.0, c.retro);
            borda = fim - gw - 40.0;
        } else if a.obtida {
            t.fino(icon::CHECK, fim - 14.0, y + 39.0, 26.0, ANEL);
            borda = fim - 44.0;
        }
        let nome = if secreta(a) { "Conquista secreta" } else { a.nome };
        t.fala_ate(R26, x, y + 39.0, nome, borda - x - 8.0, if a.obtida { BRANCO } else { CINZA });
        barra(t, x, y + 72.0, fim - x, if a.obtida { 1.0 } else { 0.0 });
        t.list.alvo_clique((GX + 10.0) * s, y * s, (GL - 20.0) * s, 94.0 * s, foco, c.ir, k);
    }

    /* ---------------- o cartão da que está em foco ---------------- */
    let a = &c.linhas[sel];
    let (cx, cy, cw) = (GX + GL + 116.0, 174.0, 556.0);
    let (nome, descricao) = if secreta(a) { ("Conquista secreta", "Continue jogando para descobrir.") } else { (a.nome, a.descricao) };
    let nomes = t.quebra(S26, nome, if a.gs > 0 { 400.0 } else { 492.0 }, 2);
    let linhas = t.quebra(R26, descricao, 492.0, 6);
    let tem = if a.raridade > 0.0 { format!("{} dos jogadores têm esta", format!("{:.2}%", a.raridade).replace('.', ",")) } else { String::new() };
    let ch = 222.0 + 35.0 * (nomes.len() + linhas.len() + !tem.is_empty() as usize) as f32;
    // O cartão fica fora do painel: a hora está à direita dele, e em tela estreita ele não cabe.
    if cx + cw > t.r.w { return; }
    t.ret(cx, cy, cw, ch, 16.0, PAINEL);
    let capa = if a.icone >= 0 && !secreta(a) { Capa::Icone(a.icone as u32) } else { c.capa };
    match capa {
        Capa::Icone(fatia) => t.list.icon((cx + 32.0) * s, (cy + 24.0) * s, 72.0 * s, 72.0 * s, fatia, 4.0 * s),
        Capa::Quadrada(fatia) => t.list.cover_fill_em((cx + 32.0) * s, (cy + 24.0) * s, 72.0 * s, 72.0 * s, fatia, 4.0 * s, 0.5),
        Capa::Jogo(i) => t.quadrada(lib, i, cx + 32.0, cy + 24.0, 72.0),
        Capa::Nenhuma => { t.ret(cx + 32.0, cy + 24.0, 72.0, 72.0, 4.0, FIO); t.fino(TACA, cx + 68.0, cy + 60.0, 38.0, BRANCO); }
    }
    t.fala_ate(R26, cx + 122.0, cy + 60.0, c.jogo, cw - 150.0, BRANCO);
    let mut y = cy + 156.0;
    if a.gs > 0 {
        let g = a.gs.to_string();
        let gw = t.mede(R26, &g);
        t.fala(R26, cx + cw - 32.0 - gw, y, &g, BRANCO);
        t.ponto(cx + cw - 48.0 - gw, y, 21.0, c.retro);
    }
    for l in &nomes { t.fala(S26, cx + 32.0, y, l, BRANCO); y += 35.0; }
    for l in &linhas { t.fala(R26, cx + 32.0, y, l, CINZA); y += 35.0; }
    if !tem.is_empty() { t.fala_ate(R26, cx + 32.0, y, &tem, 492.0, CINZA); y += 35.0; }
    y += 14.0;
    let (g, estado) = match (a.obtida, a.quando.is_empty()) {
        (true, true) => (icon::CHECK, "Desbloqueada".to_string()),
        (true, false) => (icon::CHECK, format!("Desbloqueada em {}", a.quando)),
        _ => (icon::KEY, "Bloqueada".to_string()),
    };
    t.fino(g, cx + 44.0, y, 26.0, if a.obtida { ANEL } else { BRANCO });
    t.fala_ate(R26, cx + 68.0, y + 1.0, &estado, 440.0, CINZA);
    barra(t, cx + 32.0, y + 32.0, 492.0, if a.obtida { 1.0 } else { 0.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_titulos_do_guia_estao_no_atlas() {
        let acoes = [PowerAction::Shutdown, PowerAction::Restart, PowerAction::Exit, PowerAction::CloseGame, PowerAction::Hide];
        let titulos = ABAS.iter().chain([&Aba::Som]).map(|a| a.titulo()).chain(acoes.iter().map(|a| a.label())).chain(["Energia", "Conquistas", "Baixar"]);
        for t in titulos {
            for c in t.chars() { assert!(DO_TITULO.contains(c), "{c} de {t}"); }
        }
    }

    #[test]
    fn o_gamerscore_ganha_os_pontos() {
        for (a, b) in [("0", "0"), ("890", "890"), ("1000", "1.000"), ("25890", "25.890"), ("1234567", "1.234.567"), ("", ""), ("—", "—")] {
            assert_eq!(com_pontos(a), b);
        }
    }

    #[test]
    fn cada_linha_do_guia_abre_a_lista_dela() {
        let mut u = UiState::default();
        u.tema = crate::temas::Tema::Xbox;
        u.social.trocar_aba(ABA_WHATSAPP);
        for n in ["Ana", "Bia", "Caio"] { u.social.retrato.amigos.push(Pessoa { xuid: n.into(), gamertag: n.into(), ..Default::default() }); }
        u.social.retrato.amigos[2].ultima = "oi".into();
        u.console.open(Page::Quick);
        u.xbox.aba = Aba::Conversas;
        assert_eq!(itens(&u, Aba::Conversas).0, [Item::Grupo, Item::Discord, Item::WhatsApp, Item::Steam, Item::Ubisoft, Item::Conversas, Item::Nova]);
        u.xbox.sel = 5;
        let a = |u: &mut UiState| passo_do_guia(u, Input { accept: true, ..Default::default() }, false);
        assert_eq!(a(&mut u), Action::Friends);
        assert_eq!((u.social.aba, u.social.sel, u.social.no_guia), (0, 2, Some(DoGuia::Conversas)), "só quem tem conversa");
        u.xbox.sel = 1;
        a(&mut u);
        assert_eq!((u.social.aba, u.social.no_guia), (ABA_DISCORD, Some(DoGuia::Outra)));
        // O grupo sem conta do Xbox não faz nada; com ela, pede ao laço.
        u.xbox.sel = 0;
        assert_eq!(a(&mut u), Action::None);
        assert!(u.social.pedido_da_party.is_none());
        u.gamertag = Some("Eu".into());
        a(&mut u);
        assert_eq!(u.social.pedido_da_party, Some(Acao::PartyCriar));
    }

    #[test]
    fn a_lista_de_conquistas_para_nas_pontas() {
        let mut u = UiState::default();
        andar_nas_conquistas(&mut u, 0, 5);
        assert_eq!(u.achievement_row, 0);
        u.achievements = vec![Default::default(); 4];
        andar_nas_conquistas(&mut u, 0, 9);
        assert_eq!(u.achievement_row, 3);
        andar_nas_conquistas(&mut u, 9, 0);
        assert_eq!(u.achievement_row, 0);
    }
}
