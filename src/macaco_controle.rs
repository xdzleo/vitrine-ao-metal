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
        let entrada = console_model::Input {
            up: p.up, down: p.down, left: p.left, right: p.right, accept: p.accept, back: p.back,
            tab_prev: p.tab_prev, tab_next: p.tab_next, alternate: p.favorite, y: p.toggle_search, filter_prev: p.filter_prev, filter_next: p.filter_next, windows: ui.janelas.len(),
            linhas: crate::painel_pc::linhas(ui),
            pagina_cima: p.pagina_cima, pagina_baixo: p.pagina_baixo,
        };
        let mut entrada = entrada;
        xboxish::entrada_da_pergunta(ui, &mut entrada);
        // Os temas andam no Início (e no guia do Xbox) do jeito deles, como no laço principal.
        let acao = match (ui.tema, ui.console.page) {
            (temas::Tema::Ps5ish, console_model::Page::Home) => {
                ps5ish::chegar(ui, true);
                ps5ish::passo(&mut ui.console, entrada, jogos, false, ps5ish::botoes(ui.ps5_video))
            }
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
        ui.media_count = semente as usize % 4;
        quadro(&p, &mut ui, &mut lib, &visible, &grid, jogos);
        visto.insert(format!("{:?}", ui.screen));
        visto.insert(format!("{tema:?} {:?}", ui.screen));
        if xboxish::no_guia(&ui) && tema == temas::Tema::Xbox { visto.insert("o guia do Xbox".into()); }
        if dash360::no_guia(&ui) { visto.insert(format!("o guia do 360 {tema:?}")); }
        if ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Switcher { visto.insert("troca de aplicativo".into()); }
        if ui.keyboard.is_some() { visto.insert("teclado".into()); }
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
    for (nome, b) in [("Guia segurado", p.guide_hold), ("Guia", p.guide), ("Start", p.settings), ("A", p.accept), ("B", p.back), ("X", p.favorite), ("Y", p.toggle_search), ("LB", p.tab_prev), ("RB", p.tab_next), ("LT", p.filter_prev), ("RT", p.filter_next)] { if b { s += nome; s += " "; } }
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
        "o guia do Xbox", "o guia do 360 Xbox360", "o guia do 360 Blades"] {
        assert!(visto.contains(tela), "o macaco nunca chegou em {tela}: {visto:?}");
    }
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
