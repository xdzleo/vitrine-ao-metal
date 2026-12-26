//! O MACACO DO CONTROLE: milhares de sequências de botões ao acaso, nas telas que a
//! dashboard tem, conferindo depois de cada aperto o que nunca pode acontecer — o painel
//! cair, um índice apontar para fora da lista, a ficha mostrar um jogo que não está
//! mais lá, ou o B deixar de levar de volta ao Início.
//!
//! Roda como teste comum. `VITRINE_MACACO_RODADAS` aumenta o número de partidas.
use super::*;

struct Sorteio(u64);
impl Sorteio {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn ate(&mut self, max: u64) -> u64 { self.n() % max.max(1) }
}

fn biblioteca(n: usize) -> (library::Library, Vec<u32>) {
    let mut lib = library::Library::default();
    for i in 0..n {
        let fonte = [library::Source::Steam, library::Source::Xbox, library::Source::Catalogue, library::Source::Classics][i % 4];
        lib.push(&format!("Jogo {i:03} ação"), fonte, (i * 7) as u32, 1000 + i as u64);
    }
    (lib, (0..n as u32).collect())
}

fn aperto(r: &mut Sorteio) -> Pending {
    let mut p = Pending::default();
    let quantos = 1 + r.ate(3) as u32;
    match r.ate(20) {
        17 => p.guide_hold = true,
        18 => p.guide = true,
        19 => p.settings = true,
        0 | 1 => p.up = quantos,
        2 | 3 => p.down = quantos,
        4 | 5 => p.left = quantos,
        6 | 7 => p.right = quantos,
        8 | 9 => p.accept = true,
        10 | 11 => p.back = true,
        12 => p.favorite = true,
        13 => p.toggle_search = true,
        14 => if r.ate(2) == 0 { p.tab_prev = true } else { p.tab_next = true },
        15 => if r.ate(2) == 0 { p.filter_prev = true } else { p.filter_next = true },
        16 if r.ate(3) == 0 => p.r3 = true,
        _ => p.typed.push(['a', 'ç', 'é', '1', ' '][r.ate(5) as usize]),
    }
    p
}

/// Um quadro como o laço principal faz, na parte que é só navegação: o console na
/// frente come a entrada; senão `apply_input`, e as Configurações andam depois.
fn quadro(p: &Pending, ui: &mut UiState, lib: &mut library::Library, visible: &[u32], grid: &layout::Grid, jogos: usize) {
    // O botão segurado, como o laço principal: a troca de aplicativo, de qualquer tela.
    if p.guide_hold {
        if ui.screen != layout::Screen::Console { ui.console_previous = ui.screen; }
        else if !matches!(ui.console.page, console_model::Page::Quick | console_model::Page::Switcher) { ui.console_previous = layout::Screen::Console; }
        ui.screen = layout::Screen::Console;
        ui.console.open(console_model::Page::Switcher);
        ui.keyboard = None;
        return;
    }
    // O toque no botão: o menu rápido (o guia do tema) de qualquer tela; no guia, fecha.
    if p.guide {
        if ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Quick {
            ui.screen = ui.console_previous;
            if ui.screen == layout::Screen::Console { ui.console.open(console_model::Page::Home); }
        } else {
            ui.console_previous = ui.screen;
            ui.screen = layout::Screen::Console;
            ui.console.open(console_model::Page::Quick);
            ui.keyboard = None;
        }
        return;
    }
    if ui.screen == layout::Screen::Console {
        use console_model::Action as A;
        let entrada = console_model::Input { respostas_em_lista: crate::temas::atual() == crate::temas::Tema::Xbox360,
            up: p.up, down: p.down, left: p.left, right: p.right, accept: p.accept, back: p.back,
            tab_prev: p.tab_prev, tab_next: p.tab_next, alternate: p.favorite, y: p.toggle_search, filter_prev: p.filter_prev, filter_next: p.filter_next, windows: ui.janelas.len(),
            linhas: crate::painel_pc::linhas(ui), dlss5: ui.dlss5.is_some(), guardados: ui.tem_quick_resume,
            pagina_cima: p.pagina_cima, pagina_baixo: p.pagina_baixo,
        };
        let mut entrada = entrada;
        xboxish::entrada_da_pergunta(ui, &mut entrada);
        // Os temas andam no Início (e no guia do Xbox) do jeito deles, como no laço principal.
        let acao = match (ui.tema, ui.console.page) {
            (temas::Tema::Ps5ish, console_model::Page::Home) => {
                ps5_inicio::chegar(ui, true);
                ps5_inicio::passo(ui, entrada, p.settings, false)
            }
            (temas::Tema::Ps5ish, console_model::Page::Quick | console_model::Page::Power) => ps5_guia::passo_do_guia(ui, entrada, p.settings, false),
            (temas::Tema::Xbox, console_model::Page::Home) => {
                xboxish::chegar(ui, true);
                xboxish::passo(ui, entrada, false)
            }
            (temas::Tema::Xbox, console_model::Page::Quick) => xboxish::passo_do_guia(ui, entrada, false),
            (temas::Tema::Xbox360 | temas::Tema::Blades, console_model::Page::Home) => {
                dash360::chegar(ui);
                dash360::passo(ui, entrada, p.settings, false)
            }
            // O Start, fora do Início do 360 e da troca: as Configurações.
            (_, pagina) if p.settings && !matches!(pagina, console_model::Page::Switcher | console_model::Page::Tarefas | console_model::Page::Apps) => A::Settings,
            (temas::Tema::Xbox360 | temas::Tema::Blades, console_model::Page::Quick) => dash360::passo_do_guia(ui, entrada, false),
            _ => ui.console.step(entrada, jogos, false),
        };
        match acao {
            A::Abrir { jogo, .. } => {
                assert!(visible.contains(&jogo), "um grupo abriu o jogo {jogo} de {}", visible.len());
                (ui.detail, ui.selected, ui.detail_action, ui.detail_tab) = (jogo as usize, jogo as usize, 0, 0);
                ui.screen = layout::Screen::Detail;
                // No 360 a página abre do botão principal, e o B dela volta ao Início.
                if ui.tema.do_360() {
                    dash360::abriu_a_ficha(ui, true);
                    ui.voltar_console = Some((layout::Screen::Detail, console_model::Page::Home, 0));
                }
            }
            A::Library | A::Catalogue | A::GamePass | A::Game(_) => { ui.screen = layout::Screen::Library; ui.focus = Focus::Grid; ui.selected = 0; }
            A::Downloads => { ui.voltar_console = Some((layout::Screen::Downloads, ui.console.page, ui.console.selected)); ui.screen = layout::Screen::Downloads; ui.focus = Focus::Grid; }
            A::Settings | A::Apps => {
                ui.voltar_console = Some((layout::Screen::Settings, ui.console.page, ui.console.selected));
                ui.screen = layout::Screen::Settings; ui.focus = Focus::Grid; ui.settings_focus = settings_screen::Focus::Categories;
            }
            // Os que abrem outro mundo (energia, amigos, perfil) não são deste teste.
            A::Power(_) => ui.console.open(console_model::Page::Home),
            A::Previous | A::Switch(_) => {
                if let A::Switch(i) = acao { assert!(i <= ui.janelas.len(), "a troca escolheu o cartão {i} de {}", ui.janelas.len() + 1); }
                ui.screen = ui.console_previous;
                if ui.screen == layout::Screen::Console { ui.console.open(console_model::Page::Home); }
            }
            A::CloseWindow(i) => {
                assert!(i >= 1 && i <= ui.janelas.len(), "a troca fechou o cartão {i} de {}", ui.janelas.len() + 1);
                ui.janelas.remove(i - 1);
                ui.console.janelas_mudaram(ui.janelas.len());
            }
            A::Desktop => ui.console.open(console_model::Page::Home),
            // As páginas do PC: só o índice; nada é encerrado nem aberto aqui.
            A::Encerrar(i) => assert!(i < ui.pc.resumo.programas.len(), "encerrar a linha {i} de {}", ui.pc.resumo.programas.len()),
            A::AbrirApp(i) => assert!(i < ui.pc.apps.len(), "abrir o app {i} de {}", ui.pc.apps.len()),
            // A prateleira deste teste é uma só: passar da ponta dá a volta nela.
            A::Capa(lado) if jogos > 0 => {
                assert!(lado == 1 || lado == -1);
                ui.console.row = 2;
                ui.console.selected = (ui.console.selected.min(jogos - 1) as i32 + lado as i32).rem_euclid(jogos as i32) as usize;
                ui.console.pick = ui.console.selected;
                ui.console.cheia = true;
            }
            _ => {}
        }
        if let A::Game(i) = acao { assert!(i < jogos, "o Início abriu o jogo {i} de {jogos}"); }
        return;
    }
    let tela = ui.screen;
    let teclado = ui.keyboard.is_some();
    // A loja do Xbox come a entrada dela antes, como no laço principal.
    let mut da_loja = p.clone();
    if tela == layout::Screen::Library && !teclado {
        xboxish::passo_da_loja(ui, &mut da_loja, visible);
        xboxish::passo_da_biblioteca(ui, &mut da_loja, lib, visible.len(), grid.columns as usize);
    }
    let p = &da_loja;
    let (mut r, mut d, mut w, mut dl, mut tk, mut f) = (true, None, None, None, None, None);
    apply_input(p, ui, lib, visible, grid, &mut r, &mut d, &mut w, &mut dl, &mut tk, &mut f);
    if d == Some(layout::DetailAction::Back) { ui.screen = layout::Screen::Library; }
    if ui.screen == layout::Screen::Settings && tela == layout::Screen::Settings && !teclado && ui.keyboard.is_none() {
        settings_screen::navigate(ui, p.up, p.down, p.left, p.right, p.accept, p.favorite, p.tab_prev, p.tab_next);
    }
    // Telas fora deste teste (o Social, o Perfil, os Mods): voltam pela porta delas.
    if matches!(ui.screen, layout::Screen::Social | layout::Screen::Perfil | layout::Screen::Mods | layout::Screen::SystemPanel | layout::Screen::UiBridge) {
        ui.screen = layout::Screen::Library;
    }
}

fn conferir(ui: &UiState, visible: &[u32], onde: &str) {
    if !visible.is_empty() {
        assert!(ui.selected < visible.len(), "{onde}: foco {} numa lista de {}", ui.selected, visible.len());
        if ui.screen == layout::Screen::Detail {
            assert!(ui.detail < visible.len(), "{onde}: ficha {} numa lista de {}", ui.detail, visible.len());
        }
    }
    match ui.focus {
        Focus::Header(i) | Focus::Modes(i) => assert!(i < layout::HEADER_ITEMS, "{onde}: cabeçalho {i}"),
        Focus::Sources(i) => assert!(i < layout::SOURCES.len(), "{onde}: aba {i}"),
        _ => {}
    }
    assert!(ui.source_filter < layout::SOURCES.len(), "{onde}: filtro {}", ui.source_filter);
    let n = layout::SettingsSection::ALL.len();
    assert!(ui.settings_section < n, "{onde}: seção {}", ui.settings_section);
    if ui.screen == layout::Screen::Settings && ui.settings_focus == settings_screen::Focus::Actions {
        let total = settings_screen::action_count(layout::SettingsSection::ALL[ui.settings_section], ui);
        assert!(total > 0, "{onde}: seção sem ações");
        let ligacao = ui.tema == temas::Tema::Xbox && xboxish::ligacao_dos_ajustes(ui.settings_action);
        assert!(ui.settings_action < total || ligacao, "{onde}: ação {} de {total}", ui.settings_action);
    }
    if ui.screen == layout::Screen::Console {
        assert!(!ui.console.busy, "{onde}: console ocupado sem pedido nenhum");
        if ui.console.page == console_model::Page::Switcher {
            let c = &ui.console;
            let (cartao, barra) = if c.row == 0 { (c.selected, 0) } else { (c.pick, c.selected) };
            assert!(c.row <= 1 && barra < console_model::BARRA_DA_TROCA.len(), "{onde}: troca na fileira {} item {barra}", c.row);
            assert!(cartao < ui.janelas.len() + 1, "{onde}: troca no cartão {cartao} de {}", ui.janelas.len() + 1);
        }
        if matches!(ui.console.page, console_model::Page::Tarefas | console_model::Page::Apps) {
            let n = crate::painel_pc::linhas(ui);
            assert!(ui.console.selected < n.max(1), "{onde}: linha {} de {n}", ui.console.selected);
        }
    }
}

fn partida(semente: u64, passos: usize, visto: &mut std::collections::BTreeSet<String>) {
    let mut r = Sorteio(semente | 1);
    let tamanhos = [0usize, 1, 2, 7, 50];
    let (mut lib, mut visible) = biblioteca(tamanhos[r.ate(5) as usize]);
    let grid = layout::Grid { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0, columns: 6, cell_w: 200.0, cell_h: 300.0, rows: 3, ..unsafe { std::mem::zeroed() } };
    let tema = temas::Tema::TODOS[semente as usize % temas::Tema::TODOS.len()];
    let mut ui = UiState { screen: layout::Screen::Console, tema, ..Default::default() };
    // As linhas só de bateria entram na lista de Controle e aparelhos.
    ui.trocar_baterias(baterias::de_exemplo());
    let mut historico: Vec<String> = Vec::new();
    for passo in 0..passos {
        // De vez em quando a lista é refeita por baixo (a Steam chegou, um download terminou).
        if r.ate(40) == 0 {
            let marcas = marcar_foco(&ui, &lib, &visible);
            let (l, v) = biblioteca(tamanhos[r.ate(5) as usize]);
            lib = l; visible = v;
            reencontrar_foco(&mut ui, &lib, &visible, marcas);
            historico.push(format!("lista refeita: {}", visible.len()));
        }
        let p = aperto(&mut r);
        // A troca abre com algumas janelas; com ela aberta, uma janela pode fechar sozinha.
        if p.guide_hold { ui.janelas = vec![alternar::Janela::default(); r.ate(5) as usize]; }
        else if !ui.janelas.is_empty() && r.ate(30) == 0 {
            ui.janelas.pop();
            ui.console.janelas_mudaram(ui.janelas.len());
            historico.push("uma janela fechou sozinha".into());
        }
        historico.push(format!("{:?} {:?} ← {}", ui.screen, ui.focus, descrever(&p)));
        if historico.len() > 25 { historico.remove(0); }
        let jogos = visible.len().min(6);
        ui.home_count = jogos;
        for k in 0..jogos { ui.home_games[k] = k as u32; }
        ui.xbox_grupos = if tema == temas::Tema::Xbox && visible.len() > 6 { vec![(listas::Prateleira::Jogados, vec![3, 4, 5]), (listas::Prateleira::Melhores, vec![0, 1, 2, 6])] } else { Vec::new() };
        // Os filtros do 360 mudam com a lista, como os da biblioteca de verdade.
        ui.x360_listas = if tema.do_360() && !visible.is_empty() { vec![("Todos", visible.clone()), ("Favoritos", visible.iter().copied().step_by(3).collect())] } else { Vec::new() };
        // De outros bits da semente: com os do tema, a ficha da casa nunca tinha imagem.
        ui.media_count = if ui.screen == layout::Screen::Detail { (semente >> 9) as usize % 4 } else { 0 };
        // O laço faz o mesmo a cada quadro (ver a galeria da ficha em `main`).
        if ui.media_count == 0 { ui.galeria_cheia = false; }
        quadro(&p, &mut ui, &mut lib, &visible, &grid, jogos);
        visto.insert(format!("{:?}", ui.screen));
        visto.insert(format!("{tema:?} {:?}", ui.screen));
        if xboxish::no_guia(&ui) && tema == temas::Tema::Xbox { visto.insert("o guia do Xbox".into()); }
        if dash360::no_guia(&ui) { visto.insert(format!("o guia do 360 {tema:?}")); }
        if ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Switcher { visto.insert("troca de aplicativo".into()); }
        if ui.keyboard.is_some() { visto.insert("teclado".into()); }
        if ui.galeria_cheia && ui.screen == layout::Screen::Detail {
            assert!(ui.media_index < ui.media_count, "a galeria cheia fora da lista\n  {}", historico.join("\n  "));
            visto.insert("a galeria na tela inteira".into());
        }
        if ui.screen == layout::Screen::Settings && ui.settings_focus == settings_screen::Focus::Actions { visto.insert("ações das configurações".into()); }
        let _ = motion::step(&mut ui, 0.016);
        conferir(&ui, &visible, &format!("semente {semente} passo {passo}\n  {}", historico.join("\n  ")));
    }
    // A SAÍDA: de onde parou, B (e o teclado fechado) leva ao Início em poucos apertos.
    for _ in 0..12 {
        if ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Home { return; }
        let p = Pending { back: true, ..Default::default() };
        quadro(&p, &mut ui, &mut lib, &visible, &grid, visible.len().min(6));
        historico.push(format!("B → {:?} {:?} teclado={}", ui.screen, ui.console.page, ui.keyboard.is_some()));
    }
    panic!("semente {semente}: doze B e não voltou ao Início\n  {}", historico.join("\n  "));
}

fn descrever(p: &Pending) -> String {
    let mut s = String::new();
    for (nome, n) in [("↑", p.up), ("↓", p.down), ("←", p.left), ("→", p.right)] { if n > 0 { s += &format!("{nome}{n} "); } }
    for (nome, b) in [("Guia segurado", p.guide_hold), ("Guia", p.guide), ("Start", p.settings), ("A", p.accept), ("B", p.back), ("X", p.favorite), ("Y", p.toggle_search), ("LB", p.tab_prev), ("RB", p.tab_next), ("LT", p.filter_prev), ("RT", p.filter_next), ("R3", p.r3)] { if b { s += nome; s += " "; } }
    if !p.typed.is_empty() { s += &format!("digitou {:?}", p.typed); }
    s
}

#[test]
fn macaco_do_controle() {
    let rodadas: u64 = std::env::var("VITRINE_MACACO_RODADAS").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let mut visto = std::collections::BTreeSet::new();
    for semente in 1..=rodadas {
        partida(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15), 200, &mut visto);
    }
    // O macaco tem de passar por todas as telas deste teste, senão ele não prova nada.
    for tela in ["Console", "Library", "Detail", "Downloads", "Settings", "teclado", "ações das configurações", "troca de aplicativo",
        "Xbox Library", "Xbox Detail", "Ps5ish Library", "Ps5ish Detail", "Xbox360 Library", "Xbox360 Detail", "Blades Library", "Blades Detail",
        "o guia do Xbox", "o guia do 360 Xbox360", "o guia do 360 Blades", "a galeria na tela inteira"] {
        assert!(visto.contains(tela), "o macaco nunca chegou em {tela}: {visto:?}");
    }
}

/// A galeria da ficha no tema da casa: LB e RB trocam a imagem dentro e fora da tela inteira,
/// Y abre, e o que fecha não sai da ficha nem aperta o botão que está atrás.
#[test]
fn a_galeria_da_ficha_abre_na_tela_inteira() {
    let (mut lib, visible) = biblioteca(7);
    let grid = layout::Grid { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0, columns: 6, cell_w: 200.0, cell_h: 300.0, rows: 3, ..unsafe { std::mem::zeroed() } };
    let mut ui = UiState { screen: layout::Screen::Detail, tema: temas::Tema::Tungsten, media_count: 3, ..Default::default() };
    let mut aperta = |ui: &mut UiState, p: Pending| quadro(&p, ui, &mut lib, &visible, &grid, 6);
    let y = || Pending { toggle_search: true, ..Default::default() };
    aperta(&mut ui, Pending { tab_next: true, ..Default::default() });
    assert_eq!((ui.media_index, ui.galeria_cheia), (1, false));
    aperta(&mut ui, y());
    assert!(ui.galeria_cheia);
    // Dentro dela: os ombros e os lados, dando a volta. O botão em foco na ficha não anda.
    for (p, onde) in [(Pending { tab_next: true, ..Default::default() }, 2), (Pending { right: 1, ..Default::default() }, 0),
        (Pending { left: 1, ..Default::default() }, 2), (Pending { tab_prev: true, ..Default::default() }, 1), (Pending { left: 7, ..Default::default() }, 0)] {
        aperta(&mut ui, p);
        assert_eq!((ui.media_index, ui.galeria_cheia, ui.detail_action), (onde, true, 0));
    }
    // Os gatilhos e as setas não mexem na aba de trás.
    aperta(&mut ui, Pending { filter_next: true, ..Default::default() });
    assert_eq!((ui.detail_tab, ui.galeria_cheia), (0, true));
    for fecha in [Pending { back: true, ..Default::default() }, Pending { accept: true, ..Default::default() }, y()] {
        ui.galeria_cheia = true;
        aperta(&mut ui, fecha);
        assert_eq!((ui.galeria_cheia, ui.screen, ui.detail_action), (false, layout::Screen::Detail, 0));
    }
    // Sem imagem nenhuma, ou na página de conquistas, o Y não abre nada.
    ui.media_count = 0;
    aperta(&mut ui, y());
    assert!(!ui.galeria_cheia);
    (ui.media_count, ui.detail_tab) = (3, 1);
    aperta(&mut ui, y());
    assert!(!ui.galeria_cheia);
    // Fechada, o B sai da ficha como sempre.
    ui.detail_tab = 0;
    aperta(&mut ui, Pending { back: true, ..Default::default() });
    assert_eq!(ui.screen, layout::Screen::Library);
}

#[test]
fn um_botao_por_quadro_na_ordem() {
    use input::{Direction as D, Kind as K};
    let vazio = Pending::default();
    assert!(!quadro_ocupado(&vazio, K::Accept), "o primeiro botão entra");
    let andou = Pending { right: 2, ..Default::default() };
    assert!(!quadro_ocupado(&andou, K::Move(D::Right)), "segurar o direcional soma");
    assert!(quadro_ocupado(&andou, K::Accept), "A depois de andar espera o quadro seguinte");
    let confirmou = Pending { accept: true, ..Default::default() };
    assert!(quadro_ocupado(&confirmou, K::Accept), "dois A são dois quadros, duas letras");
    assert!(quadro_ocupado(&confirmou, K::Move(D::Right)), "→ depois do A não muda onde o A caiu");
    assert!(!quadro_ocupado(&confirmou, K::Guide), "o Guia nunca espera");
}

/* ------------------------------------------------------------------ */
/* A Game Base: amigos, pedidos, busca, Discord e WhatsApp             */
/* ------------------------------------------------------------------ */

/// Os serviços da Game Base sem ninguém do outro lado, e o que foi pedido a cada um.
struct Social {
    xbox: redes::Redes, discord: discord::Servico, zap: whatsapp::Servico, party: party_xbox::Party,
    do_xbox: std::sync::mpsc::Receiver<xbox_social::Comando>,
    do_discord: tokio::sync::mpsc::UnboundedReceiver<discord::Comando>,
    do_zap: tokio::sync::mpsc::UnboundedReceiver<whatsapp::Comando>,
}

impl Social {
    fn novo() -> Self {
        let ((xbox, do_xbox), (discord, do_discord), (zap, do_zap)) = (redes::Redes::mudo(), discord::Servico::mudo(), whatsapp::Servico::mudo());
        Self { xbox, discord, zap, party: Default::default(), do_xbox, do_discord, do_zap }
    }
    /// Um quadro da tela: com o teclado aberto, ele come a entrada; senão, a tela.
    fn quadro(&mut self, p: &Pending, ui: &mut UiState) {
        if ui.keyboard.is_some() {
            let grid = layout::Grid { columns: 6, rows: 3, ..unsafe { std::mem::zeroed() } };
            let (mut r, mut d, mut w, mut dl, mut tk, mut f) = (true, None, None, None, None, None);
            apply_input(p, ui, &mut library::Library::default(), &[], &grid, &mut r, &mut d, &mut w, &mut dl, &mut tk, &mut f);
        } else if ui.screen == layout::Screen::Social {
            // Como no laço de verdade: o tema do 360 tem a entrada dele.
            let entra = if ui.tema == temas::Tema::Xbox360 { social_do_360 } else { social_input };
            entra(p, ui, &self.xbox, &self.discord, &self.zap, &mut self.party, &mut false);
        }
        let _ = motion::step(ui, 0.016);
    }
}

/// A Game Base aberta pelo Início, com a gente inventada das capturas em todas as abas.
fn na_game_base(tema: temas::Tema, conversas: usize) -> UiState {
    let mut ui = UiState { screen: layout::Screen::Social, tema, ..Default::default() };
    ui.social.voltar = Some((layout::Screen::Console, console_model::Page::Home));
    ui.social.retrato = xbox_social::retrato_de_exemplo();
    let mut servico = discord::Retrato { estado: discord::Estado::Pronto, ..Default::default() };
    servico.lista = ["dm:1", "g:2", "dm:3"].iter().take(conversas).map(|x| xbox_social::Pessoa { xuid: x.to_string(), gamertag: format!("Conversa {x}"), ..Default::default() }).collect();
    servico.conversa_com = "dm:1".into();
    servico.mensagens = ui.social.retrato.mensagens.iter().enumerate().map(|(i, m)| xbox_social::Mensagem { id: format!("m{i}"), arquivo: if i == 2 { "foto".into() } else { String::new() }, foto: i == 2, ..m.clone() }).collect();
    (ui.social.discord, ui.social.whatsapp) = (servico.clone(), servico);
    ui.social.trocar_aba(0);
    ui.trocar_baterias(baterias::de_exemplo());
    ui
}

fn aperta(f: impl Fn(&mut Pending)) -> Pending { let mut p = Pending::default(); f(&mut p); p }

/// Botões ao acaso na Game Base, em todos os temas: nenhum índice sai da lista, o menu tem
/// linha em foco, e doze B sempre levam para fora.
#[test]
fn macaco_da_game_base() {
    let rodadas: u64 = std::env::var("VITRINE_MACACO_RODADAS").ok().and_then(|v| v.parse().ok()).unwrap_or(1200);
    let mut visto = std::collections::BTreeSet::new();
    for semente in 1..=rodadas {
        let mut r = Sorteio(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        // Metade das partidas no tema com a tela própria.
        let tema = if semente % 2 == 0 { temas::Tema::Ps5ish } else { temas::Tema::TODOS[(semente / 2) as usize % temas::Tema::TODOS.len()] };
        let mut s = Social::novo();
        let mut ui = na_game_base(tema, r.ate(4) as usize);
        let mut historico = Vec::new();
        for _ in 0..200 {
            // A lista muda por baixo: alguém saiu, um serviço caiu, a conta foi trocada.
            match r.ate(60) {
                0 => { let mut novo = ui.social.retrato.clone(); novo.amigos.pop(); novo.pedidos.pop(); ui.social.trocar(novo); historico.push("a lista encolheu".to_string()); }
                1 => { ui.social.trocar_whatsapp(discord::Retrato::default()); historico.push("o WhatsApp saiu".into()); }
                2 => { ui.social.trocar(xbox_social::Retrato::default()); historico.push("sem amigos".into()); }
                3 => { ui = na_game_base(tema, r.ate(4) as usize); historico.push("de novo".into()); }
                _ => {}
            }
            let p = aperto(&mut r);
            historico.push(format!("{:?} aba {} linha {} conversa={} teclado={} ← {}", ui.screen, ui.social.aba, ui.social.sel, ui.social.no_chat, ui.keyboard.is_some(), descrever(&p)));
            if historico.len() > 25 { historico.remove(0); }
            s.quadro(&p, &mut ui);
            let onde = format!("{tema:?} semente {semente}\n  {}", historico.join("\n  "));
            let t = &ui.social;
            assert!(t.sel < t.total().max(1), "linha {} de {}: {onde}", t.sel, t.total());
            if let Some(m) = &t.menu { assert!(m.sel < m.itens.len(), "menu sem linha: {onde}"); visto.insert("menu"); }
            if t.no_chat { visto.insert("conversa"); }
            if t.selecionando { visto.insert("mensagem"); }
            if t.visor.is_some() { visto.insert("foto"); }
            if t.respondendo.is_some() { visto.insert("resposta"); }
            if ui.keyboard.is_some() { visto.insert("teclado"); }
            if tema == temas::Tema::Ps5ish { let _ = ps5_social::rolagem(&ui); }
            // Mensagem e busca pedidas: o laço de verdade as manda e limpa.
            ui.social.enviar = None;
            ui.social.buscar = None;
            if ui.screen != layout::Screen::Social { visto.insert("saiu"); ui = na_game_base(tema, r.ate(4) as usize); }
        }
        let saiu = (0..12).any(|_| {
            s.quadro(&aperta(|p| p.back = true), &mut ui);
            // Dentro de um servidor o B pede a lista de volta, e o serviço responde.
            ui.social.discord.no_servidor = false;
            ui.screen != layout::Screen::Social
        });
        assert!(saiu, "{tema:?} semente {semente}: doze B e não saiu\n  {}", historico.join("\n  "));
    }
    for e in ["menu", "conversa", "mensagem", "foto", "resposta", "teclado", "saiu"] { assert!(visto.contains(e), "nunca chegou em {e}: {visto:?}"); }
}

#[test]
fn a_conversa_do_ps5_escreve_manda_e_volta() {
    let (mut s, mut ui) = (Social::novo(), na_game_base(temas::Tema::Ps5ish, 3));
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert!(ui.social.no_chat, "o A abre a conversa");
    assert_eq!(ui.ps5.social.foco, 0, "o foco na caixa de escrever");
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert!(ui.keyboard.as_ref().is_some_and(|k| k.target == layout::Typing::Chat && k.shift), "a caixa abre o teclado, com maiúscula");
    s.quadro(&aperta(|p| p.accept = true), &mut ui); // a tecla do meio
    s.quadro(&aperta(|p| p.toggle_search = true), &mut ui);
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert_eq!(ui.social.rascunho, "G g", "a maiúscula vale uma letra, e o Y é o espaço");
    s.quadro(&aperta(|p| p.tab_prev = true), &mut ui);
    s.quadro(&aperta(|p| p.favorite = true), &mut ui);
    assert_eq!(ui.social.rascunho, "Gg", "o LB anda com o cursor e o X apaga antes dele");
    s.quadro(&aperta(|p| p.filter_next = true), &mut ui);
    assert_eq!(ui.social.enviar.take().as_deref(), Some("Gg"), "o RT envia");
    assert!(ui.keyboard.is_none() && ui.social.rascunho.is_empty() && ui.social.no_chat);
    // O "+": uma mensagem pronta vai sem abrir o teclado.
    s.quadro(&aperta(|p| p.right = 1), &mut ui);
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    s.quadro(&aperta(|p| p.down = 1), &mut ui);
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert_eq!(ui.social.enviar.take().as_deref(), Some(ps5_social::RAPIDAS[1]));
    s.quadro(&aperta(|p| p.back = true), &mut ui);
    assert!(!ui.social.no_chat && ui.screen == layout::Screen::Social, "o B fecha o cartão e fica na lista");
    s.quadro(&aperta(|p| p.back = true), &mut ui);
    assert_eq!(ui.screen, layout::Screen::Console);
}

#[test]
fn o_pedido_de_amizade_aceita_de_primeira_e_recusa_na_segunda() {
    use xbox_social::Comando;
    let (mut s, mut ui) = (Social::novo(), na_game_base(temas::Tema::Ps5ish, 3));
    s.quadro(&aperta(|p| p.tab_next = true), &mut ui);
    assert_eq!(ui.social.aba, 1);
    let pedidos = |s: &Social| s.do_xbox.try_iter().filter(|c| matches!(c, Comando::Aceitar(_) | Comando::Recusar(_))).count();
    s.quadro(&aperta(|p| p.right = 2), &mut ui);
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert_eq!(pedidos(&s), 0, "recusar pergunta antes");
    s.quadro(&aperta(|p| p.down = 1), &mut ui);
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert_eq!(pedidos(&s), 0, "a pergunta era da outra pessoa");
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert!(matches!(s.do_xbox.try_recv(), Ok(Comando::Recusar(x)) if x == "9"));
    s.quadro(&aperta(|p| p.left = 1), &mut ui);
    s.quadro(&aperta(|p| p.accept = true), &mut ui);
    assert!(matches!(s.do_xbox.try_recv(), Ok(Comando::Aceitar(x)) if x == "9"));
    // Um convite para jogo não tem botão nenhum: o foco volta para o nome.
    s.quadro(&aperta(|p| p.down = 2), &mut ui);
    assert_eq!((ui.social.sel, ui.ps5.social.coluna), (3, 0));
}

#[test]
fn a_conversa_aberta_pelo_centro_de_controle_volta_para_ele() {
    let (mut s, mut ui) = (Social::novo(), na_game_base(temas::Tema::Ps5ish, 3));
    ui.social.voltar = Some((layout::Screen::Console, console_model::Page::Quick));
    ui.social.sel = 2;
    ui.social.no_chat = true;
    ui.ps5.social.do_guia = true;
    s.quadro(&aperta(|p| p.back = true), &mut ui);
    assert_eq!((ui.screen, ui.console.page), (layout::Screen::Console, console_model::Page::Quick));
    assert_eq!(ps5_guia::base_aberta(&ui), Some(0), "na Game Base do centro de controle");
}
