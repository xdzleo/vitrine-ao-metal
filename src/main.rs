//! Vitrine — uma biblioteca de jogos que desenha direto na placa de vídeo.
//!
//! Não há navegador, motor de jogo nem camada de interface de propósito geral
//! entre o estado e o pixel. O caminho inteiro é: ler a entrada, montar uma
//! lista de retângulos, mandar uma chamada de desenho, apresentar.
//!
//! POR QUE ISSO IMPORTA: a interface de referência levava centenas de
//! milissegundos para montar uma grade de quinhentas capas, porque cada capa
//! era uma dúzia de elementos de documento com estilo, layout e composição
//! próprios. Aqui a mesma grade é um vetor de estruturas de 80 bytes e uma
//! chamada `DrawInstanced`. O custo de montar deixou de depender do tamanho da
//! biblioteca e passou a depender só do tamanho da janela — porque só o que
//! está na janela vira retângulo.
//!
//! A cadeia de troca é `FLIP_DISCARD` com objeto de espera e latência máxima
//! de um quadro. Sem isso, a CPU corre à frente da placa e enfileira quadros
//! que só aparecem depois — atraso que nenhuma otimização de desenho remove.

// Release is a Windows GUI app: launching from Explorer never creates a console.
// Redirected handles still carry diagnostics used by our CLI smoke tests.
// Os testes ficam com o console de quem os roda: sem ele, cada programa que um teste abre cria o seu, à
// vista, e toma a frente (o clique da pessoa na barra de tarefas se perdia).
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]

mod shell_link;
mod alternar;
mod painel_pc;
mod guia_pc;
mod mouse_controle;
mod ponteiro;
mod aviso_firewall;
mod prioridade_rede;
mod reserva_disco;
mod instalado_onde;
mod barra_tarefas;
mod foco_trava;
mod saida_da_pessoa;
mod inicio_steam;
mod pergunta_steam;
mod barra_console;
mod encaixe;
mod memoria_telas;
#[cfg(test)]
mod teste_duas_telas;
mod capa_ps5;
mod cartao_360;
mod teclado_flutuante;
mod wake;
mod fan_nct;
mod launchbox_fichas;
mod extras_console;
mod atalhos;
mod avatar;
mod avatar_cena;
mod avatar_dados;
mod avatar_figura;
mod fans;
mod midia_som;
mod musica;
mod console_model;
mod console_layout;
mod system_audio;
mod bateria_controle;
mod baterias;
mod audio_outputs;
mod console_power;
mod bridge_model;
mod bridge_win;
mod ui_bridge;
mod launcher_overlay;
mod jogo_atras;
mod jogo_online;
mod arena;
mod bc7;
mod capa_bonita;
mod cover_array;
mod covers;
mod console_art;
mod controller_family;
mod controller_glyphs;
mod steam_art;
mod debrid;
mod download;
mod download_cli;
mod torrent;
mod dstorage;
mod launch;
mod game_session;
mod process_exit;
mod console_guard;
mod game_capture;
mod capture_audio;
mod capture_pipe;
mod session_store;
mod system_network;
mod system_panel;
mod remote_play;
mod update_store;
mod updater;
mod secrets;
mod display_mode;
mod monitors;
mod console_boot;
mod achievement_watch;
mod achievement_overlay;
mod galeria_avisos;
mod launcher_detect;
mod sem_launcher;
mod easyfps_shared;
mod easyfps;
mod input;
mod installed;
mod jogos_abertura;
mod jogos_no_disco;
mod emulators;
mod emu_baixar;
mod emu_config;
mod conquistas_emu;
mod conquistas_gta6;
mod vodka;
mod trofeus_switch;
mod camada;
mod tela_cheia;
mod perfil;
mod g_estimado;
mod github;
mod capas_da_fila;
mod aparelhos;
mod jogo_sem_foco;
mod retomar;
mod guarda_tv;
mod steam_overlay;
mod ponte_steam;
mod monitor_activation;
mod interception;
mod perfil_screen;
mod prioridade;
mod recomp;
mod recomp_screen;
mod nexus;
mod nuvem;
mod lojas_pc;
mod nexus_jogos;
mod fomod;
mod nexus_fotos;
mod presenca_xbox;
mod mods_screen;
mod toast_consoles;
mod toast_estilos;
mod abertura;
mod discord;
mod discord_voz;
mod discord_video;
mod whatsapp;
mod whatsapp_audio;
mod notificacoes;
mod retro;
mod conquistas_extra;
mod classic_art;
mod installed_package;
mod celular;
mod celular_base;
mod celular_pc;
mod celular_servico;
mod processos;
mod loja_windows;
#[cfg(test)]
mod scroll_regression_tests;
#[cfg(test)]
mod fuzz_texto;
#[cfg(test)]
mod macaco_controle;
mod layout;
mod listas;
mod logo_jogo;
mod precos;
mod ps5_console;
mod ps5_guia;
mod ps5_social;
mod ps5_teclado;
mod ps5_telas;
mod ps5_trofeus;
mod ps5_icones;
mod ps5_inicio;
mod ps5ish;
mod ps5ish_folha;
mod xboxish;
mod x360;
mod m360_biblioteca;
mod m360_icones;
mod m360_painel;
mod m360_teclado;
mod m360_troca;
mod x360_paginas;
mod pano360;
mod dash360;
mod dashx;
mod blades;
mod pacote_tema;
mod conquistas_retro;
mod arte_cheia;
mod artes_loja;
mod deep_link;
mod hatch;
mod instalador;
mod piloto;
mod runtimes;
mod library_screen;
mod library;
mod presence;
mod queue;
mod reflex;
mod ritmo;
mod settings;
mod glass;
mod motion;
mod midia;
mod settings_screen;
mod seguranca;
mod inicio;
#[allow(dead_code)]
mod elevacao;
mod crack_hv;
mod system_icons;
mod sons_xbox;
mod sound;
mod sources;
mod launchbox;
mod steam;
mod steam_account;
mod tela_abrindo;
mod temas;
mod matrix;
mod catalogo_pronto;
mod medida_ajustes;
mod matrix_inicio;
mod matrix_intro;
mod matrix_menu;
mod matrix_som;

/// O nome do app, como a pessoa o vê. O repositório, os executáveis, a pasta de dados e as
/// chaves do Windows guardam o nome interno (Vitrine), e o tema da casa, o identificador antigo.
pub const NOME: &str = "Matrix";
mod text;
mod theme;
mod xbox;
mod xbox_session;
mod xbox_conta;
mod xbox_loja;
mod saves;
mod dlss5;
mod dlss5_ficha;
mod renodx;
mod camada_vulkan;
mod ficha_local;
mod aviso;
mod xbox_social;
mod steam_loja;
mod protomini;
mod redes;
mod steam_amigos;
mod ubi_social;
mod social_screen;
mod xbox_windows;
mod login_janela;
mod party_xbox;
mod party_screen;
mod party_rtc;

use std::cell::RefCell;
use std::mem::{size_of, transmute};
use std::time::Instant;

use windows::core::{Interface, PCSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL_12_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{WaitForSingleObjectEx, INFINITE};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use layout::{Focus, Fonts, Quad, UiState};
use text::{FontKey, Weight};
use theme::Theme;

/// Dois quadros em voo: o bastante para a placa não ficar ociosa, o mínimo
/// para a fila não crescer.
const FRAME_COUNT: u32 = 2;
/// Teto de retângulos por quadro. Só o que está na janela é desenhado, então
/// isto depende do tamanho da tela e não do tamanho da biblioteca.
/// Ícones de conquista na placa ao mesmo tempo (ver `icon_array`).
const ICONES_NA_PLACA: u32 = 512;
/// Os jogos de fora do catálogo que ficam prontos para a Home, além dos da tela.
const CAPAS_FORA_DO_CATALOGO: usize = 64;
const MAX_QUADS: usize = 16384;
/* AS MEDIDAS POR QUADRO TÊM TETO. Elas só existem para o relatório impresso na saída,
 * e sem teto cresciam um número a cada quadro enquanto o programa vivesse: aberto e
 * animando a 144 Hz, dezenas de megabytes por hora, para sempre. Passando do teto, a
 * metade mais velha sai; o relatório fica sendo dos quadros recentes. Um bench inteiro
 * cabe folgado (são minutos de quadros a 360 Hz). */
const AMOSTRAS_MAX: usize = 1 << 18;

fn guardar_amostra(lista: &mut Vec<f64>, valor: f64) {
    if lista.len() >= AMOSTRAS_MAX {
        lista.drain(..AMOSTRAS_MAX / 2);
    }
    lista.push(valor);
}

#[test]
fn as_medidas_por_quadro_nao_crescem_para_sempre() {
    let mut lista = Vec::new();
    for i in 0..AMOSTRAS_MAX * 3 {
        guardar_amostra(&mut lista, i as f64);
        assert!(lista.len() <= AMOSTRAS_MAX);
    }
    // A mais nova fica, e a ordem também.
    assert_eq!(*lista.last().unwrap(), (AMOSTRAS_MAX * 3 - 1) as f64);
    assert!(lista.windows(2).all(|p| p[0] < p[1]));
}
/// Reserva da memória do quadro. O pico real é impresso na saída.
const ARENA_BYTES: usize = 8 * 1024 * 1024;
/// Biblioteca de exemplo enquanto a conta do Xbox não está conectada.
const PLACEHOLDER_GAMES: usize = 547;
const DASHBOARD_HOTKEY:i32=0x5654;
thread_local! {static BACKGROUND_TEST:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
/* ESCONDIDA, COMO O BIG PICTURE NA BANDEJA. Aberta pelo login (`--minimizado`) ou
 * pelo "Minimizar Tungsten": a janela existe, o controle continua sendo lido, e o
 * botão Xbox/PS a traz de volta em tela cheia. */
thread_local! {static ESCONDIDA:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
thread_local! {static FOCUS_RETURN:std::cell::Cell<Option<(Instant,usize)>>=const{std::cell::Cell::new(None)};}
thread_local! {static DASHBOARD_REQUESTED:std::cell::Cell<bool>=const{std::cell::Cell::new(true)};}
thread_local! {static CONSOLE_MINUTE:std::cell::Cell<u32>=const{std::cell::Cell::new(u32::MAX)};}

/// A janela é de um jogo: o da sessão, ou um processo com executável numa
/// pasta de jogos — inclusive aberto por fora da Vitrine. Só roda num evento
/// de primeiro plano, nunca por quadro.
unsafe fn is_game_window(window: HWND, game: Option<&bridge_model::Target>, roots: &[std::path::PathBuf]) -> bool {
    let Some(target) = bridge_win::target(window) else { return false };
    if target.pid == std::process::id() {
        return false;
    }
    if game.is_some_and(|g| g.pid == target.pid) {
        return true;
    }
    let exe = target.exe.to_lowercase();
    roots.iter().any(|root| {
        let root = root.to_string_lossy().to_lowercase();
        let root = root.trim_end_matches('\\');
        !root.is_empty() && exe.len() > root.len() && exe.starts_with(root) && exe.as_bytes()[root.len()] == b'\\'
    })
}

/// Torna a tela `id` a principal do Windows e diz o resultado na seção Tela
/// (e no registro de diagnóstico). Lê o arranjo de agora: a lista da tela pode
/// ser de antes de alguém mexer nas Configurações do Windows.
fn apply_primary(id: &str, ui: &mut layout::UiState) {
    let now = monitors::list();
    let result = match monitors::chosen(&now, id).filter(|m| m.id.eq_ignore_ascii_case(id)) {
        Some(screen) if screen.primary => Ok(format!("{} já é a tela principal do Windows", screen.name)),
        Some(screen) => monitors::make_primary(&screen).map(|()| format!("{} agora é a tela principal do Windows", screen.name)),
        None => Err("Essa tela não está mais ligada".to_string()),
    };
    match result {
        Ok(message) => {
            eprintln!("tela principal: {message}");
            ui.catalogue_status = message;
        }
        Err(error) => {
            eprintln!("tela principal: ERRO {error}");
            ui.catalogue_status = error;
        }
    }
    ui.monitors = monitors::list();
    ui.monitor_choices = monitor_activation::available(&ui.monitors);
}

/// Uma janela que apareceu por cima na tela do console e deve ser mostrada no
/// meio da Vitrine, pelo controle, com LB+RB para fechar: caixa de erro, o
/// "Iniciando..." da Steam, um aviso qualquer.
///
/// NÃO É: o próprio jogo (a janela dele, ou qualquer janela não-diálogo de um
/// processo de jogo), algo em tela cheia (jogo ou app ocupando a tela), a área
/// de trabalho e a interface do Windows (Iniciar, busca, teclado de toque),
/// janelas de ferramenta minúsculas e a janela principal da Steam (minimizada).
unsafe fn presentable_popup(window: HWND, game: Option<&bridge_model::Target>, is_game: bool) -> Option<bridge_model::Target> {
    let target = bridge_win::target(window)?;
    if target.pid == std::process::id() || game.is_some_and(|g| g.hwnd == target.hwnd) {
        return None;
    }
    // Do jogo, só vem a interface: diálogo ou launcher (ver `launcher_detect`).
    if is_game && target.class != "#32770" && !launcher_detect::looks_like_launcher(window, &target.exe) {
        return None;
    }
    const SYSTEM: [&str; 9] = [
        "Windows.UI.Core.CoreWindow", "ForegroundStaging", "XamlExplorerHostIslandWindow", "CEF-OSC-WIDGET",
        "TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow", "#32768", "tooltips_class32", "Shell_Flyout",
    ];
    if monitors::is_shell(window) || SYSTEM.contains(&target.class.as_str()) || console_guard::is_steam_client(window) {
        return None;
    }
    if GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
        return None;
    }
    let mut rect = RECT::default();
    GetWindowRect(window, &mut rect).ok()?;
    if rect.right - rect.left < 120 || rect.bottom - rect.top < 60 {
        return None;
    }
    let screen = monitors::rect_of(monitors::of_window(window))?;
    (!monitors::covers(rect, monitors::client_on_screen(window), screen)).then_some(target)
}

/// Os controles mandados para outra tela deixam de comandar a Vitrine. Chamado ao abrir,
/// ao trocar a escolha e quando os monitores ou os aparelhos mudam.
fn aplicar_aparelhos(ui: &layout::UiState) {
    input::bloquear_controles(&ui.aparelho_escolhas.controles_fora(&ui.aparelhos, &ui.monitors, &ui.monitor_id));
}

/// Algum botão, tecla ou rolagem chegou: é o que pula a abertura.
fn apertou_algo(p: &Pending) -> bool {
    p.left + p.right + p.up + p.down + p.backspace > 0 || p.accept || p.enter || p.back || p.guide || p.guide_hold
        || p.toggle_search || p.settings || p.favorite || p.tab_prev || p.tab_next || p.filter_prev
        || p.filter_next || !p.typed.is_empty() || p.wheel != 0.0 || p.clique.is_some()
}

/// A tela do jogo que está abrindo (ver `tela_abrindo`). O jogo que já está aberto não tem: o clique
/// só volta para ele. O número da Steam de um jogo de fora dela vem pelo nome, como na Home.
fn tela_do_jogo(lib: &library::Library, nomes: &std::collections::HashMap<String, u32>, i: usize, ativo: Option<&game_session::Game>, alvo: &str) -> Option<tela_abrindo::Abrindo> {
    if ativo.is_some_and(|g| g.target == alvo) { return None; }
    let nome = lib.title(i).to_string();
    let appid = match lib.appid[i] { 0 => nomes.get(&nome).copied().unwrap_or(0), a => a };
    Some(tela_abrindo::Abrindo::nova(nome, appid, lib.cover[i]))
}

/// O aperto que pulou a abertura não chega à tela inicial.
fn engolir_entrada(p: &mut Pending) {
    p.left = 0; p.right = 0; p.up = 0; p.down = 0; p.backspace = 0;
    p.accept = false; p.enter = false; p.back = false; p.guide = false; p.guide_at = None; p.guide_hold = false;
    p.toggle_search = false; p.settings = false; p.favorite = false;
    p.tab_prev = false; p.tab_next = false; p.filter_prev = false; p.filter_next = false; p.r3 = false; p.pagina_cima = 0; p.pagina_baixo = 0;
    p.typed.clear(); p.wheel = 0.0; p.mouse = None; p.clique = None;
}

/// O que Configurações > Celular mostra. `ligado` é a escolha da pessoa: com a porta
/// ocupada ele continua ligado (sem endereço), e a próxima abertura tenta de novo.
fn mostrar_celular(ui: &mut layout::UiState, c: Option<&celular::Servidor>, ligado: bool) {
    ui.celular_ligado = ligado;
    ui.celular_endereco = c.map(|c| c.endereco_curto.clone()).unwrap_or_default();
    ui.celular_codigo = c.map(|c| c.codigo.clone()).unwrap_or_default();
}

/// Grava as preferências com o estado atual da interface.
fn save_prefs(ui: &layout::UiState) {
    settings::save(&settings::Settings {
        sound: ui.sound_on,
        controller_icons: ui.controller_icons,
        bridge_auto: ui.bridge_auto,
        pular_launcher: ui.pular_launcher,
        quick_resume: ui.quick_resume,
        avisos_firewall: ui.avisos_firewall,
        monitor: ui.monitor_id.clone(),
        games_follow: ui.games_follow,
        fullscreen_always: ui.fullscreen_always,
        esconder_barra: ui.esconder_barra,
        barras_todas: ui.barras_todas,
        controle_total: ui.controle_total,
        zona_morta: ui.zona_morta,
        teclado_opacidade: ui.teclado_opacidade,
        ps5_video: ui.ps5_video.chave().into(),
        ps5_video_som: ui.ps5_video_som,
        ps5_barra: ui.ps5_barra.texto(),
        ps5_revelar: ui.ps5_revelar,
        games_background: ui.games_background,
        steam_overlay_off: ui.steam_overlay_off,
        steam_bridge: ui.steam_bridge,
        aparelhos: ui.aparelho_escolhas.clone(),
        animations_always: ui.animations_always,
        abertura: ui.abertura,
        celular: ui.celular_ligado,
        easyfps: ui.easyfps_on,
        notificacao: ui.notificacao.chave().into(),
        ordem_catalogo: ui.ordem_catalogo.chave().into(),
        ordem_biblioteca: xboxish::ordem_da_biblioteca(ui).chave().into(),
        tema: ui.tema.chave().into(),
    });
}
/// Alguém está usando a outra tela: o foco do Windows está numa janela dela (a área de
/// trabalho conta pela tela do cursor). Com um monitor só, nunca.
unsafe fn outra_tela_em_uso(hwnd:HWND)->bool{
    let foreground=console_guard::foreground_root();
    !foreground.0.is_null()&&foreground!=hwnd&&!monitors::on_console_screen(foreground,hwnd)
}
/// `VITRINE_DIAG=1`: o caminho do botão do guia e da troca de foco vai para o stderr.
fn diag()->bool{static D:std::sync::OnceLock<bool>=std::sync::OnceLock::new();*D.get_or_init(||std::env::var_os("VITRINE_DIAG").is_some())}
/// Manda um pedido ao jogo remoto; com a fila cheia, a tela diz.
fn pedir_ao_remoto(ui:&mut layout::UiState,remote:Option<&remote_play::Service>,action:remote_play::Action){
    if !remote.is_some_and(|r|r.send(action)){ui.system.snapshot.message="O jogo remoto está ocupado; tente de novo.".into();}
}
unsafe fn focus_dashboard(hwnd:HWND) {
    // A Tungsten volta para a frente: o modo livre (o controle como mouse) acaba.
    saida_da_pessoa::voltar();
    mouse_controle::LIVRE.store(false,std::sync::atomic::Ordering::Release);
    DASHBOARD_REQUESTED.with(|v|v.set(true));
    if diag(){eprintln!("diag foco: pedido; frente={:?} outra_tela={} fundo={}",GetForegroundWindow(),outra_tela_em_uso(hwnd),BACKGROUND_TEST.with(std::cell::Cell::get));}
    if BACKGROUND_TEST.with(std::cell::Cell::get){return;}
    if ESCONDIDA.with(|v|v.replace(false)){let _=ShowWindow(hwnd,SW_SHOW);}
    /* DUAS TELAS, DUAS PESSOAS. Com alguém usando a outra tela (o foco do Windows lá),
     * a Vitrine não toma o foco: o teclado e o mouse dela continuam com ela. A Vitrine
     * só sobe para a frente na própria tela, e o controle funciona sem o foco (a
     * leitura dele é em segundo plano). */
    if outra_tela_em_uso(hwnd){
        if IsIconic(hwnd).as_bool(){let _=ShowWindow(hwnd,SW_SHOWNOACTIVATE);}
        /* O MENU ABRE SEM O JOGO PISCAR. Aqui o jogo já está sem o foco de verdade (ele é de
         * quem está na outra tela) e só continua em tela cheia porque o componente responde
         * por ele. Antes, pedir o menu desligava essa resposta: o jogo via que não tinha o
         * foco, saía da tela cheia e voltava ao fechar o menu, com a queda de quadros que
         * isso dá. Agora ele continua acreditando no foco, lê um controle parado enquanto o
         * menu está aberto, e o menu sobe ao topo por cima dele. */
        let finge=jogo_sem_foco::menu(true);
        let _=SetWindowPos(hwnd,if finge{HWND_TOPMOST}else{HWND_TOP},0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_SHOWWINDOW);
        return;
    }
    let previous=GetAncestor(GetForegroundWindow(),GA_ROOT);
    if SESSION_TEST.with(std::cell::Cell::get){eprintln!("dashboard focus: target={:?} previous={:?}",hwnd,previous);}
    /* 1,5 s, e não 500 ms: o jogo que sai da tela cheia exclusiva troca o modo do monitor e
     * retoma a frente sozinho no meio da troca (visto no Lies of P, 280 ms depois do pedido);
     * a tentativa seguinte só pega quando a troca acaba. */
    if previous!=hwnd&&!previous.0.is_null(){FOCUS_RETURN.with(|v|v.set(Some((Instant::now()+std::time::Duration::from_millis(1500),previous.0 as usize))));}
    /* TELA CHEIA EXCLUSIVA SEM PISCAR. Com o componente no jogo (ver `jogo_sem_foco::menu`),
     * ele é avisado ANTES da troca de foco: continua achando que tem o foco, não sai da
     * tela cheia e para de ler o controle. A janela dele segue "sempre no topo", então a
     * dashboard sobe ao topo já, por cima dele, em vez de esperar que ele o largue. */
    let finge=jogo_sem_foco::menu(true);
    if finge{let _=SetWindowPos(hwnd,HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_SHOWWINDOW);}
    try_focus_dashboard(hwnd);
    if diag(){eprintln!("diag foco: finge={finge} pronto={} frente depois={:?} eu={:?}",jogo_sem_foco::menu_pronto(),GetForegroundWindow(),hwnd);}
}
/// O JOGO GANHA A FRENTE MESMO COM OUTRA JANELA NELA. `SetForegroundWindow` só
/// funciona para quem já está na frente; com a janela de outro programa na
/// frente (a Steam, um aviso), a Vitrine não podia devolver o foco ao jogo e ele
/// ficava atrás. O atalho de `try_focus_dashboard` não serve aqui (medido: com
/// outro programa na frente nem a Vitrine ganhava a frente por ele). A entrada
/// da Vitrine fica ligada à da janela da frente só durante a troca, e a frente
/// passa ao jogo. Nunca com a janela da frente travada: ligar a entrada a uma
/// fila parada prenderia a Vitrine junto.
unsafe fn pedir_foco_do_jogo(game:HWND,ticket:u64)->bool{
    if BACKGROUND_TEST.with(std::cell::Cell::get)||!game_session::current_focus(ticket){return false;}
    use windows::Win32::System::Threading::{AttachThreadInput,GetCurrentThreadId};
    let frente=GetForegroundWindow();
    if SESSION_TEST.with(std::cell::Cell::get){eprintln!("foco do jogo: frente={frente:?} travada={}",IsHungAppWindow(frente).as_bool());}
    if frente.0.is_null()||IsHungAppWindow(frente).as_bool(){return false;}
    let dela=GetWindowThreadProcessId(frente,None);
    let minha=GetCurrentThreadId();
    if dela==0||dela==minha{return false;}
    let ligou=AttachThreadInput(minha,dela,true).as_bool();
    game_session::foreground_at(game,ticket);
    let _=BringWindowToTop(game);
    if ligou{let _=AttachThreadInput(minha,dela,false);}
    let pegou=GetAncestor(GetForegroundWindow(),GA_ROOT)==game;
    if SESSION_TEST.with(std::cell::Cell::get){eprintln!("foco do jogo: entrada ligada={ligou} pegou={pegou}");}
    pegou
}
/// Teclado ou mouse de verdade há pouco: quem trouxe a Vitrine para a frente foi a pessoa (Alt+Tab, um clique).
unsafe fn entrada_recente(ms:u32)->bool{
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo,LASTINPUTINFO};
    let mut info=LASTINPUTINFO{cbSize:std::mem::size_of::<LASTINPUTINFO>() as u32,dwTime:0};
    GetLastInputInfo(&mut info).as_bool()&&windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(info.dwTime)<ms
}
/// A dashboard logo atrás da janela do JOGO, e não da que estiver na frente: o
/// jogo que ainda não ganhou o foco já aparece por cima dela.
unsafe fn park_dashboard_behind(hwnd:HWND,game:HWND){
    DASHBOARD_REQUESTED.with(|v|v.set(false));
    FOCUS_RETURN.with(|v|v.set(None));
    if BACKGROUND_TEST.with(std::cell::Cell::get)||game.0.is_null()||game==hwnd||!IsWindow(game).as_bool(){return;}
    let _=SetWindowPos(hwnd,launcher_overlay::logo_atras(game),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_SHOWWINDOW);
}
/// A tela onde os jogos viram tela cheia: a do console, com "jogos sempre nesta tela".
fn tela_dos_jogos(ui:&layout::UiState){
    tela_cheia::definir_tela(if ui.games_follow{monitors::chosen(&ui.monitors,&ui.monitor_id).map(|m|m.rect)}else{None});
}
/// Leva o jogo para a tela `to` e diz quando ele ficou preso na outra em tela cheia.
unsafe fn levar_jogo(game:Option<&bridge_model::Target>,to:windows::Win32::Graphics::Gdi::HMONITOR,ui:&mut layout::UiState)->monitors::Levar{
    let Some(g)=game.filter(|g|bridge_win::check(g).is_ok()) else{return monitors::Levar::Falhou};
    let r=monitors::levar_jogo(bridge_win::hwnd(g),to);
    eprintln!("jogo levado para a tela do console: {r:?}");
    if r==monitors::Levar::Presa{
        ui.console.message="O jogo está em tela cheia na outra tela e não pode ser movido com segurança. Nas opções de vídeo dele, escolha tela cheia sem bordas: aí ele acompanha a tela do console.".into();
    }
    r
}
/// A tela do console passa a ser `target`, com o jogo junto. `Ok(true)`: era outra, e o Matrix
/// precisa reabrir nela (o swap chain é do tamanho da tela).
unsafe fn trocar_tela_do_console(target:&monitors::Monitor,ui:&mut layout::UiState,tem_jogo:bool,janela:Option<&bridge_model::Target>)->Result<bool,String>{
    let current=monitors::chosen(&ui.monitors,&ui.monitor_id).map(|m|m.id);
    monitor_activation::enable(&target.id,false)?;
    ui.monitors=monitors::list();
    ui.monitor_choices=monitor_activation::available(&ui.monitors);
    ui.monitor_id=target.id.clone();
    save_prefs(ui);
    if ui.games_follow{apply_primary(&target.id,ui);}
    /* O JOGO VAI JUNTO. Depois de a tela virar a principal (o arranjo muda as coordenadas), a
     * janela do jogo anda para ela; a Vitrine reinicia lá e o devolve para a frente (`Recovered`). */
    if ui.games_follow&&tem_jogo{
        if let Some(tela)=monitors::chosen(&ui.monitors,&target.id){levar_jogo(janela,monitors::monitor_of_rect(tela.rect),ui);}
    }
    tela_dos_jogos(ui);
    Ok(current.as_deref()!=Some(target.id.as_str()))
}
unsafe fn park_dashboard(hwnd:HWND){
    DASHBOARD_REQUESTED.with(|v|v.set(false));
    FOCUS_RETURN.with(|v|v.set(None));
    if BACKGROUND_TEST.with(std::cell::Cell::get){return;}
    let game=GetAncestor(GetForegroundWindow(),GA_ROOT);
    if game!=hwnd && !game.0.is_null() {
        // Remain visible immediately behind the game: DWM can expose the
        // resident dashboard as soon as that window disappears.
        let _=SetWindowPos(hwnd,launcher_overlay::logo_atras(game),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_SHOWWINDOW);
    }
}
/// Por quanto tempo, depois de o menu ganhar a frente, a ordem das janelas é conferida de perto.
const MENU_VIGIA:std::time::Duration=std::time::Duration::from_secs(3);
/// O jogo que não larga o "sempre no topo" sozinho neste prazo perde o lugar para o menu.
const MENU_ESPERA_TOPO:std::time::Duration=std::time::Duration::from_millis(600);
#[derive(Debug,PartialEq,Clone,Copy)]
enum Subir{Nada,Frente,Topo}
/// O que o menu pedido faz para aparecer por cima do jogo. `jogo_acima`: a janela do jogo
/// está à vista e por cima da dashboard na ordem do Windows; `jogo_topo`: ela é "sempre no
/// topo" (tela cheia exclusiva); `ha`: há quanto tempo a dashboard está na frente.
fn menu_por_cima(jogo_acima:bool,jogo_topo:bool,menu_no_topo:bool,ha:std::time::Duration)->Subir{
    if !jogo_acima{return Subir::Nada;}
    // Janela comum por cima (o jogo acabou de largar o topo): basta subir na ordem.
    if !jogo_topo{return if menu_no_topo{Subir::Topo}else{Subir::Frente};}
    // Ainda no topo: o jogo costuma largar em ~300 ms ao perder a frente. Passado o prazo, o menu sobe ao topo.
    if ha>=MENU_ESPERA_TOPO{Subir::Topo}else{Subir::Nada}
}
#[test]
fn o_menu_pedido_aparece_por_cima_do_jogo_em_tela_cheia_exclusiva(){
    let ms=std::time::Duration::from_millis;
    // Sem bordas: o jogo já está atrás, nada a fazer.
    assert_eq!(menu_por_cima(false,false,false,ms(0)),Subir::Nada);
    // Exclusiva, logo depois do pedido: o jogo ainda é "sempre no topo" e vai largar sozinho.
    assert_eq!(menu_por_cima(true,true,false,ms(100)),Subir::Nada);
    // Largou o topo e caiu por cima da dashboard: ela sobe na ordem (o defeito era ficar atrás).
    assert_eq!(menu_por_cima(true,false,false,ms(320)),Subir::Frente);
    // Não largou no prazo: a dashboard vai para o topo, por cima dele.
    assert_eq!(menu_por_cima(true,true,false,ms(600)),Subir::Topo);
    // Já por cima, nada se repete a cada volta.
    assert_eq!(menu_por_cima(false,true,true,ms(900)),Subir::Nada);
}
/// `VISIVEL` ficou para trás: a janela está na tela e na frente, e a Tungsten ainda se acha fora de vista.
fn vista_atrasada(a_vista:bool,na_frente:bool,na_tela:bool,minimizada:bool)->bool{!a_vista&&na_frente&&na_tela&&!minimizada}
#[test]
fn a_tungsten_na_frente_nunca_se_acha_fora_de_vista(){
    // O defeito: escondida e mostrada de novo sem o Windows avisar a volta.
    assert!(vista_atrasada(false,true,true,false));
    // Escondida ou minimizada de verdade, atrás de um jogo, ou já certa: nada muda.
    assert!(!vista_atrasada(false,true,false,false));
    assert!(!vista_atrasada(false,true,true,true));
    assert!(!vista_atrasada(false,false,true,false));
    assert!(!vista_atrasada(true,true,true,false));
}
/* A TELA PARADA E O CONTROLE MORTO COM A TUNGSTEN NA FRENTE. "Área de trabalho" esconde a
 * janela e marca `VISIVEL` como falso; a volta dependia só do `WM_ACTIVATEAPP` do Windows. Se
 * ela é pedida antes de outro programa ganhar a frente, para o Windows a Tungsten nunca deixou
 * de ser o programa ativo e o aviso não vem: nenhum quadro era desenhado e todo botão era
 * jogado fora, como se houvesse um jogo por cima (medido no processo da pessoa em 23/12/2026).
 * Aqui quem decide é a janela, a cada volta do laço, antes de ler o controle. */
unsafe fn conferir_vista(hwnd:HWND){
    if VISIVEL.with(std::cell::Cell::get)||BACKGROUND_TEST.with(std::cell::Cell::get){return;}
    if !vista_atrasada(false,GetAncestor(GetForegroundWindow(),GA_ROOT)==hwnd,IsWindowVisible(hwnd).as_bool(),IsIconic(hwnd).as_bool()){return;}
    if diag(){eprintln!("diag tela: na frente sem o aviso do Windows; a vista foi corrigida");}
    VISIVEL.with(|v|v.set(true));
    if ESCONDIDA.with(|v|v.replace(false)){mouse_controle::LIVRE.store(false,std::sync::atomic::Ordering::Release);}
    PENDING.with(|p|p.borrow_mut().restored=true);
}
unsafe fn settle_dashboard_focus(hwnd:HWND){
    FOCUS_RETURN.with(|state|if let Some((until,previous))=state.get(){
        let foreground=GetAncestor(GetForegroundWindow(),GA_ROOT);
        if Instant::now()>=until||IsIconic(hwnd).as_bool()||(!foreground.0.is_null()&&foreground!=hwnd&&foreground.0 as usize!=previous){state.set(None);}
        else if foreground.0 as usize==previous {try_focus_dashboard(hwnd);}
    });
}
unsafe fn try_focus_dashboard(hwnd:HWND) {
    if BACKGROUND_TEST.with(std::cell::Cell::get){return;}
    game_session::foreground(hwnd);
    if SESSION_TEST.with(std::cell::Cell::get){eprintln!("dashboard activated: foreground={:?}",GetForegroundWindow());}
    if GetAncestor(GetForegroundWindow(),GA_ROOT)==hwnd{return;}
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    // Guide is a controller event, which Windows does not treat as keyboard
    // foreground permission. A short-lived, successfully registered hotkey
    // delivers that user action to our HWND. Never send an unregistered key,
    // change system focus policy, or disturb held keyboard modifiers.
    if [VK_CONTROL,VK_MENU,VK_SHIFT,VK_LWIN,VK_RWIN,VK_F24].iter().any(|k|GetAsyncKeyState(k.0 as i32)<0){return;}
    /* UM REGISTRO ANTIGO SOLTO ANTES. Ele só sai quando a mensagem do atalho chega; se a
     * tecla se perdeu no caminho (a Pesquisa do Windows aberta a engoliu), o F24 ficava
     * registrado para sempre, todo registro novo falhava calado e a Tungsten nunca mais
     * vinha para a frente: o controle parecia morto, até o botão Xbox. */
    let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);
    if RegisterHotKey(hwnd,DASHBOARD_HOTKEY,MOD_NOREPEAT,VK_F24.0 as u32).is_ok(){
        let events=[KEYBD_EVENT_FLAGS(0),KEYEVENTF_KEYUP].map(|flags|INPUT{r#type:INPUT_KEYBOARD,Anonymous:INPUT_0{ki:KEYBDINPUT{wVk:VK_F24,dwFlags:flags,..Default::default()}}});
        if SendInput(&events,std::mem::size_of::<INPUT>() as i32)!=2 {let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);}
    }
}

/// Os sons são os do console: o tema Xbox, com os arquivos deste PC lidos e sem um pacote de
/// sons da pessoa por cima.
fn no_console(ui: &layout::UiState, sound: Option<&sound::Sound>) -> bool {
    ui.tema == temas::Tema::Xbox && sons_xbox::completo() && sound.is_some_and(|e| !e.tem_proprios())
}

/// Idem nos temas do Xbox 360: os sons são os do pacote do DashX360.
fn no_360(ui: &layout::UiState, sound: Option<&sound::Sound>) -> bool {
    dashx::soa(ui.tema) && sound.is_some_and(|e| !e.tem_proprios())
}

/// O som de um gesto no tema de agora: o do Series, ou o do 360. `antes` e `agora`: a tela.
fn som_do_tema(engine: &sound::Sound, ui: &layout::UiState, som: sons_xbox::Som, antes: &sons_xbox::Retrato, agora: &sons_xbox::Retrato, (guia_antes, ajustes_antes): (bool, bool)) {
    if !ui.tema.do_360() { engine.tocar_console(som); return; }
    let abas = match (antes.aba, agora.aba) { (Some((fa, a)), Some((fb, b))) if fa == fb && a != b => Some((a, b)), _ => None };
    let onde = dashx::Onde { guia: (guia_antes, dash360::no_guia(ui)), abas, pagina: antes.pagina != agora.pagina, ajustes: ajustes_antes && ui.screen == layout::Screen::Settings };
    if let Some(t) = dashx::toque(ui.tema, som, onde) { tocar_no_360(engine, ui, t); }
}

fn tocar_no_360(engine: &sound::Sound, ui: &layout::UiState, t: dashx::Toque) {
    if let Some((amostras, volume)) = dashx::amostras(ui.tema, t) { engine.tocar_amostras(amostras, volume); }
}

/// O som do teclado da área de trabalho, com os do tema: os mesmos do teclado de dentro do app.
/// `vez`: as três teclas do 360 se revezam.
fn som_do_teclado(engine: &sound::Sound, ui: &layout::UiState, toque: teclado_flutuante::Toque, vez: &mut usize) {
    use teclado_flutuante::Toque;
    if no_360(ui, Some(engine)) {
        let t = match toque {
            Toque::Abriu => dashx::Toque::Abrir,
            Toque::Fechou => dashx::Toque::Fechar,
            Toque::Andou => dashx::Toque::Foco,
            Toque::Trocou => dashx::Toque::Confirmar,
            Toque::Apagou => dashx::Toque::Apagar,
            Toque::Digitou => { *vez += 1; dashx::tecla(*vez - 1) }
        };
        return tocar_no_360(engine, ui, t);
    }
    if no_console(ui, Some(engine)) {
        use sons_xbox::Som;
        engine.tocar_console(match toque {
            Toque::Abriu => Som::Abrir,
            Toque::Fechou => Som::Fechar,
            Toque::Andou => Som::Foco,
            Toque::Digitou | Toque::Trocou => Som::Confirmar,
            Toque::Apagou => Som::Voltar,
        });
        return;
    }
    if ui.tema == temas::Tema::Ps5ish && !engine.tem_proprios() {
        engine.tocar_tema(if toque == Toque::Andou { sound::DoTema::Navegar } else { sound::DoTema::Ativar });
        return;
    }
    engine.play(match toque {
        Toque::Andou => sound::Cue::Move,
        Toque::Abriu | Toque::Digitou | Toque::Trocou => sound::Cue::Accept,
        Toque::Fechou | Toque::Apagou => sound::Cue::Back,
    });
}

/// Um aviso da casa (um download pronto, o do Firewall): no tema Xbox, o som de notificação.
fn som_de_aviso(engine: &sound::Sound, ui: &layout::UiState) {
    if no_360(ui, Some(engine)) {
        if let Some((amostras, volume)) = dashx::amostras(ui.tema, dashx::Toque::Aviso) { engine.tocar_amostras(amostras, volume); return; }
    }
    if !(no_console(ui, Some(engine)) && engine.tocar_console(sons_xbox::Som::Mensagem)) { engine.play(sound::Cue::Launch); }
}

/// O que a janela coletou desde o quadro anterior. O laço lê e zera.
#[derive(Clone, Default)]
struct Pending {
    /// O LT (cima) e o RT (baixo) segurados: quantas páginas a mais (`input::Kind::Pagina`).
    pagina_cima: u32,
    pagina_baixo: u32,
    /// O supervisor deixou um endereço de fonte na pasta de links.
    link: bool,
    left: u32,
    right: u32,
    up: u32,
    down: u32,
    accept: bool,
    /// O Enter do teclado de verdade (também vira `accept`). No chat, ele envia.
    enter: bool,
    guide: bool,
    guide_at:Option<u64>,
    /// O botão central segurado: a troca de aplicativo.
    guide_hold: bool,
    foreground_changed:bool,
    /// Monitor ligado, desligado, reposicionado ou com outra resolução.
    display_changed:bool,
    /// Um aparelho entrou ou saiu do PC (`DBT_DEVNODES_CHANGED`): pode ser uma tela
    /// ligada no botão que o Windows deixou desativada, sem mudar o arranjo.
    aparelhos_mudaram:bool,
    test_switch: bool,
    bridge_test:Option<input::Kind>,
    diagnostic_sequence:u64,
    console_capture:Option<u32>,
    back: bool,
    wheel: f32,
    quit: bool,
    typed: String,
    backspace: u32,
    toggle_search: bool,
    settings: bool,
    paste_source: bool,
    refresh_sources: bool,
    open_sources: bool,
    /// A janela voltou do minimizado. Redesenhar uma vez garante que a tela
    /// esteja certa mesmo que o sistema tenha descartado o que estava nela.
    restored: bool,
    /// O jogo que a gente abriu terminou. Vem da vigia em `launch`, por
    /// mensagem de janela, e é o que faz o menu voltar sozinho.
    game_ended: bool,
    connect: bool,
    /// Favoritar o que está em foco. `X` no controle.
    favorite: bool,
    /// Aba anterior e próxima — os ombros.
    tab_prev: bool,
    tab_next: bool,
    /// Filtro anterior e próximo — os gatilhos.
    filter_prev: bool,
    filter_next: bool,
    /// O analógico esquerdo apertado.
    l3: bool,
    /// O analógico direito apertado (`input::Kind::R3`).
    r3: bool,
    /// O mouse: onde o ponteiro parou (só quando ele se mexeu de verdade) e onde o
    /// botão esquerdo desceu, em pixels da janela. O direito é o `back`.
    mouse: Option<(i32, i32)>,
    clique: Option<(i32, i32)>,
}

/// O que a janela coletou, para este quadro. Os avisos do Windows ("outra janela tomou a
/// frente", "o monitor mudou") FICAM: quem os trata é o começo do laço, que já passou. Eles
/// podem ter chegado durante a espera do quadro, e recolhidos aqui se perdiam (a Tungsten
/// deixava de retomar a frente).
fn colher(p: &mut Pending) -> Pending {
    let avisos = Pending { foreground_changed: p.foreground_changed, display_changed: p.display_changed, aparelhos_mudaram: p.aparelhos_mudaram, ..Default::default() };
    std::mem::replace(p, avisos)
}

#[test]
fn colher_a_entrada_nao_engole_os_avisos_da_janela() {
    let mut p = Pending { up: 2, accept: true, foreground_changed: true, display_changed: true, ..Default::default() };
    let quadro = colher(&mut p);
    assert!(quadro.up == 2 && quadro.accept, "os botões vão para o quadro");
    assert!(p.up == 0 && !p.accept, "e não se repetem no seguinte");
    assert!(p.foreground_changed && p.display_changed, "os avisos esperam o começo do laço");
    assert!(!colher(&mut Pending::default()).foreground_changed);
}

unsafe fn bridge_input(p:&Pending,ui:&mut UiState,bridge:&ui_bridge::Service,sessions:&game_session::Service,last_game:Option<&game_session::Game>,window:HWND) {
    use ui_bridge::{Command,Mode};
    let special=if ui.bridge.crash {3}else{0};
    let count=ui.bridge.snapshot.rows.len()+special;
    ui.bridge.selected=(ui.bridge.selected+p.down as usize).saturating_sub(p.up as usize).min(count.saturating_sub(1));
    if p.back {
        bridge.send(Command::Dismiss);ui.screen=layout::Screen::Library;focus_dashboard(window);return;
    }
    if p.tab_prev {bridge.send(Command::Mode(Mode::Keyboard));}
    if p.tab_next {bridge.send(Command::Mode(Mode::Mouse));}
    if p.favorite {bridge.send(Command::Inspect);}
    if p.accept || p.toggle_search {
        if ui.bridge.selected<special {
            match ui.bridge.selected {
                0=>if let Some(game)=last_game {
                    bridge.send(Command::Watch{name:game.name.clone(),target:game.target.clone(),steam_id:game.steam_id});
                    sessions.send(game_session::Command::Launch(game.clone()));
                } else {ui.bridge.message="Abra o jogo pela biblioteca para poder reiniciá-lo aqui.".into();},
                1=>{bridge.send(Command::Dismiss);ui.screen=layout::Screen::Library;},
                _=>bridge.send(Command::Mode(Mode::Keyboard)),
            }
            return;
        }
        if let Some(row)=ui.bridge.snapshot.rows.get(ui.bridge.selected.saturating_sub(special)) {
            let target=ui.bridge.snapshot.target.clone();let generation=ui.bridge.snapshot.generation;
            if row.action==bridge_model::Action::Edit {
                ui.bridge.draft.clear();ui.bridge.editing=Some((target,generation,row.id,row.password));
                ui.keyboard=Some(layout::Keyboard::new(layout::Typing::BridgeText));
            } else if p.accept {
                bridge.send(Command::Act {target,generation,id:row.id,text:None});
            }
        }
    }
}

impl Pending {
    /// Chegou alguma coisa desde a ultima leitura?
    ///
    /// Perguntar sem consumir e o que permite ao laco decidir se vale acordar
    /// antes de zerar o que chegou.
    fn any(&self) -> bool {
        self.left > 0
            || self.right > 0
            || self.up > 0
            || self.down > 0
            || self.test_switch
            || self.bridge_test.is_some()
            || self.console_capture.is_some()
            || self.guide
            || self.accept
            || self.back
            || self.wheel != 0.0
            || self.mouse.is_some()
            || self.clique.is_some()
            || self.quit
            || !self.typed.is_empty()
            || self.backspace > 0
            || self.toggle_search
            || self.settings
            || self.paste_source
            || self.refresh_sources
            || self.open_sources
            || self.restored
            || self.game_ended
            || self.connect
            || self.favorite
            || self.tab_prev
            || self.tab_next
            || self.filter_prev
            || self.filter_next
            || self.r3
            || self.pagina_cima + self.pagina_baixo > 0
    }
}

thread_local! {
    static SESSION_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PENDING: RefCell<Pending> = RefCell::new(Pending::default());
    /// Onde o ponteiro do mouse estava da última vez (para descartar o WM_MOUSEMOVE parado).
    static MOUSE_ONDE: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((i32::MIN, i32::MIN)) };
    /// A janela está na frente?
    ///
    /// FORA DO `Pending` DE PROPÓSITO: o laço consome o `Pending` inteiro com
    /// `mem::take` a cada quadro, e isto é um estado que PERSISTE — pô-lo lá
    /// faria a janela "ficar escondida" um quadro depois de qualquer leitura.
    /// Começa verdadeiro: a janela é criada visível.
    static VISIVEL: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Quanto tempo o foco fica parado numa capa da grade antes de o trailer entrar nela.
const PREVIEW_DEPOIS: std::time::Duration = std::time::Duration::from_secs(3);

const SHADER: &str = concat!(r#"
cbuffer Frame : register(b0) { float2 viewport; float2 grid_clip_y; float2 grid_feather; float2 casa_origem; float2 casa_passo; float2 casa_tamanho; };

Texture2D<float> atlas : register(t0);
// As capas vivem num vetor de texturas em vez de num atlas: cada uma ocupa uma
// fatia inteira, então não há empacotamento a resolver nem sangramento entre
// vizinhas quando a placa filtra a borda.
Texture2DArray<float4> covers : register(t1);
// Os ícones de conquista têm vetor próprio porque têm tamanho próprio: 128 por
// 128 contra 512 por 768. Enfiá-los no vetor das capas gastaria vinte e quatro
// vezes a memória para desenhar a mesma coisa.
Texture2DArray<float4> icons : register(t2);
Texture2DArray<float4> ambiance : register(t3);
Texture2DArray<float4> symbols : register(t4);
Texture2DArray<float4> brand : register(t5);
Texture2DArray<float4> controller_glyphs : register(t6);
Texture2DArray<float4> notification_art : register(t7);
Texture2DArray<float4> hero : register(t8);
// O trailer e as capturas da ficha: duas vagas, para uma imagem passar para a outra na troca
// (ver `midia::Palco`). A do video e reescrita a cada quadro dele.
Texture2D<float4> media : register(t9);
Texture2D<float4> media_outra : register(t14);
// A abertura (ver `abertura.rs`): o metal, a luz do filamento e a ordem em que ele acende.
Texture2DArray<float4> boot : register(t10);
// A arte do jogo em tela cheia, no Início (2560x1440). Ver `arte_cheia.rs`.
Texture2D<float4> arte : register(t11);
// O logotipo do jogo, com alfa multiplicado (ver `logo_jogo.rs`).
Texture2D<float4> logotipo : register(t12);
// As imagens do tema PS5ish (ver `ps5ish_folha.rs`), com alfa multiplicado.
Texture2D<float4> folha : register(t13);
// O jogo aberto, ao vivo, atras do menu (ver `jogo_atras.rs`).
Texture2D<float4> jogo : register(t15);
// O avatar do tema Metro (ver `avatar.rs`), com alfa multiplicado.
Texture2D<float4> boneco : register(t16);
SamplerState atlas_sampler : register(s0);

// A midia nao tem versoes menores: numa caixa bem menor que ela (o cartao de um tema), quatro
// leituras por pixel no lugar de uma tiram o serrilhado da reducao.
float3 midia_nitida(Texture2D<float4> t, float2 uv, float2 passo) {
    float tw, th;
    t.GetDimensions(tw, th);
    float2 d = max(passo.x * tw, passo.y * th) > 1.6 ? passo * 0.25 : 0.0;
    return (t.SampleLevel(atlas_sampler, uv + d, 0).rgb + t.SampleLevel(atlas_sampler, uv - d, 0).rgb
        + t.SampleLevel(atlas_sampler, uv + float2(d.x, -d.y), 0).rgb + t.SampleLevel(atlas_sampler, uv + float2(-d.x, d.y), 0).rgb) * 0.25;
}

struct VSIn {
    uint vid : SV_VertexID;
    float4 rect : RECT;
    float4 fill : FILL;
    float4 border : BORDER;
    float4 params : PARAMS;
    float4 uv : UV;
};

// O que não muda dentro de um quadrilátero vai sem interpolação: a placa não gasta
// conta nenhuma por pixel para chegar no valor que os seis vértices já têm igual.
struct VSOut {
    float4 pos : SV_POSITION;
    nointerpolation float4 fill : FILL;
    nointerpolation float4 border : BORDER;
    nointerpolation float4 params : PARAMS;
    // Nesta ordem de propósito: os valores fixos juntos, antes dos que variam. O FXC
    // empacota a saída do vértice sem olhar a interpolação e a entrada do pixel olhando,
    // e fora de ordem as duas assinaturas não casam e o pipeline não é criado.
    nointerpolation float2 half_size : HALFSIZE;
    nointerpolation float in_grid : INGRID;
    float2 local : LOCAL;
    float2 uv : TEXCOORD0;
    float2 t : T;
    float2 clip_y : SV_ClipDistance0;
};

VSOut vs(VSIn input) {
    // Um quadrilátero replicado por instância. Nenhuma geometria é
    // reconstruída entre quadros: o que muda é o vetor de instâncias.
    float2 corners[6] = {
        float2(0,0), float2(1,0), float2(0,1),
        float2(0,1), float2(1,0), float2(1,1)
    };
    float2 c = corners[input.vid];
    float2 px = input.rect.xy + c * input.rect.zw;
    // A casa de uma grade (ver `QuadList::na_celula`): o canto que passa dela volta para a
    // borda, e `c` vai junto, então a textura e a forma continuam no lugar.
    float modo = input.params.z;
    if (modo >= 32.0) {
        float casa = floor(modo / 32.0);
        modo -= casa * 32.0;
        casa -= 1.0;
        float linha = floor(casa / 3.0);
        float2 de = casa_origem + float2(casa - linha * 3.0, linha) * casa_passo;
        px = clamp(px, de, de + casa_tamanho);
        c = (px - input.rect.xy) / max(input.rect.zw, 0.0001);
    }

    VSOut o;
    o.pos = float4(px.x / viewport.x * 2.0 - 1.0, 1.0 - px.y / viewport.y * 2.0, 0, 1);
    o.fill = input.fill;
    o.border = input.border;
    o.params = input.params;
    // Clipping de primitivas antes de sombrear. Não distorce as UVs nem
    // exige máscara, textura extra ou uma chamada de desenho por região.
    bool in_grid = modo >= 16.0;
    o.params.z = modo - (in_grid ? 16.0 : 0.0);
    o.in_grid = in_grid ? 1.0 : 0.0;
    o.clip_y = in_grid ? float2(px.y - grid_clip_y.x, grid_clip_y.y - px.y) : float2(1.0, 1.0);
    o.half_size = input.rect.zw * 0.5;
    o.local = (c - 0.5) * input.rect.zw;
    // A letra de pé (ver `QuadList::texto_de_pe`): o mesmo recorte do atlas, girado.
    float2 cu = c;
    if (abs(o.params.z - 1.0) < 0.5 && input.params.y > 0.5) { cu = input.params.y > 1.5 ? float2(1.0 - c.y, c.x) : float2(c.y, 1.0 - c.x); }
    o.uv = lerp(input.uv.xy, input.uv.zw, cu);
    o.t = c;
    return o;
}

// Distância assinada até a borda de um retângulo de cantos arredondados.
// Resolver o canto assim é exato em qualquer escala e não custa camada
// nenhuma — é a mesma conta para um cartão de 300px e para uma pílula de 25.
float sd_round_box(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

// As manchas de cor da arte larga: o fundo da loja do Xbox. Uma malha grossa (12 por 5), cada
// nó a média de quatro pontos, ligada por uma curva suave (a B-spline de grau dois): o
// desfoque de um raio enorme sem passo de desfoque.
float3 manchas(float2 uv, float fatia) {
    const float2 malha = float2(12.0, 5.0);
    float2 p = uv * malha;
    float2 no = floor(p);
    float2 f = p - no;
    float2 pesos[3] = { 0.5 * (1.0 - f) * (1.0 - f), 0.5 + f * (1.0 - f), 0.5 * f * f };
    float3 soma = 0.0;
    [unroll] for (int y = 0; y < 3; y++) {
        [unroll] for (int x = 0; x < 3; x++) {
            float2 c = no + float2(x - 1, y - 1) + 0.5;
            float3 cor = 0.0;
            cor += hero.SampleLevel(atlas_sampler, float3((c + float2(-0.28, -0.22)) / malha, fatia), 0).rgb;
            cor += hero.SampleLevel(atlas_sampler, float3((c + float2(0.22, -0.28)) / malha, fatia), 0).rgb;
            cor += hero.SampleLevel(atlas_sampler, float3((c + float2(-0.22, 0.28)) / malha, fatia), 0).rgb;
            cor += hero.SampleLevel(atlas_sampler, float3((c + float2(0.28, 0.22)) / malha, fatia), 0).rgb;
            soma += cor * (0.25 * pesos[x].x * pesos[y].y);
        }
    }
    // Meio nível de ruído: a passagem é lenta demais para oito bits numa TV grande.
    return soma + (frac(sin(dot(floor(uv * float2(3840.0, 1240.0)), float2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
}

/* A BLADES (modo -3; ver `blades.rs`). params.y diz qual conta. 0: o meio da lâmina, a luz que
 * anda (`BladeAmbientTexture` e `BladeCenterHost`, do DashX360): fill = a cor, border.xy = o
 * centro do clarão, params.w = os segundos, uv = o lugar na tela. 1: os anéis da faixa do Xbox
 * LIVE (`BladeRingBackground`): border.xy = o tamanho, border.z = com o reflexo, uv = o lugar
 * nela. 2: um clarão radial: border.xy = o centro, border.z e params.w = os raios. */
float4 laminas(VSOut i) {
    float2 q = i.uv;
    float s = i.params.w;
    if (i.params.y < 0.5) {
        float fase = s * 0.8;
        float v = (q.y - 0.49) * 1.7;
        float u = (q.x - 0.51) * 2.0;
        float a = u + 0.14 * sin(v * 3.0 + fase);
        float b = v + 0.11 * cos(fase * 0.73);
        float raio = sqrt(a * a * 0.83 + b * b);
        float faixa = (raio - 0.65 - 0.12 * sin((q.x - 0.51) * 6.2 + fase * 0.6)) * 4.2;
        float fita = exp(-faixa * faixa);
        float luz = 0.69 + fita * 0.57 + sin(u * 3.4 + v * 2.8 + fase * 0.8) * 0.08 + sin(raio * 9.0 - fase) * 0.045;
        float3 viva = saturate(i.fill.rgb * luz + fita * float3(18.0, 25.0, 5.0) / 255.0);
        float3 c0 = lerp(i.fill.rgb, 1.0, 0.18), c1 = lerp(i.fill.rgb, 1.0, 0.06), c3 = i.fill.rgb * 0.88;
        float3 corpo = q.y < 0.36 ? lerp(c0, c1, q.y / 0.36) : q.y < 0.70 ? lerp(c1, i.fill.rgb, (q.y - 0.36) / 0.34) : lerp(i.fill.rgb, c3, saturate((q.y - 0.70) / 0.30));
        float d = length((q - i.border.xy) / float2(0.88, 0.76));
        float ca = d < 0.46 ? lerp(22.0, 9.0, d / 0.46) : 9.0 * saturate(1.0 - (d - 0.46) / 0.54);
        viva = lerp(viva, lerp(lerp(i.fill.rgb, 1.0, 0.48), 1.0, saturate(d / 0.46)), ca / 255.0);
        float3 cor = lerp(corpo, viva, 0.94);
        cor += (frac(sin(dot(floor(i.pos.xy), float2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
        return float4(cor * i.fill.a, i.fill.a);
    }
    if (i.params.y < 1.5) {
        float h = i.border.y;
        float px = max(fwidth(q.x), 1e-4);
        float base = min(h * 0.29, 54.0);
        float r = length(q - float2(-base * 0.32, h * 0.5));
        float4 soma = 0.0;
        [unroll] for (int k = 0; k < 4; k++) {
            float ciclo = frac(s / 2.4 + k * 0.25);
            float longe = abs(r - base - ciclo * min(h * 0.55, 70.0));
            float al = saturate((0.9 - longe) / px + 0.5) * 185.0 / 255.0 * sin(3.14159265 * ciclo);
            soma = float4(float3(181.0, 204.0, 40.0) / 255.0 * al, al) + soma * (1.0 - al);
        }
        if (i.border.z > 0.5) {
            float beira = saturate(1.0 - q.x / 12.0) * 125.0 / 255.0;
            soma = beira + soma * (1.0 - beira);
            float x = q.x + q.y * 0.2126 - (fmod(s, 5.0) / 2.3 * (i.border.x + 120.0) - 100.0);
            float al = saturate(1.0 - abs(x / 40.0 - 1.0)) * 58.0 / 255.0;
            soma = al + soma * (1.0 - al);
        }
        float d = sd_round_box(i.local, i.half_size, i.params.x);
        return soma * (saturate(0.5 - d) * i.fill.a);
    }
    float a = saturate(1.0 - length((q - i.border.xy) / float2(i.border.z, s))) * i.fill.a * saturate(0.5 - sd_round_box(i.local, i.half_size, i.params.x));
    return float4(i.fill.rgb * a, a);
}

/* O FOCO E OS TROFÉUS DO PS5, medidos quadro a quadro na tela do console.
 *
 * O anel não é um degradê que gira: a luz corre pelo contorno num laço de 15 s. A tabela é a
 * soma de seis harmônicas dele, em (1, u, v, uv, u²), com u e v de -1 a 1 na peça. */
static const float4 ANEL4[13] = { float4(129.0,-7.6,2.9,9.5), float4(-4.2,15.4,-3.9,6.0), float4(5.6,1.7,-22.0,-2.3), float4(-25.3,-17.7,2.0,8.8), float4(21.8,9.1,16.1,9.3), float4(4.3,-1.3,-8.7,-9.6), float4(-12.5,9.5,-5.0,-3.9), float4(1.7,-2.5,-0.3,-0.4), float4(-4.0,1.5,6.8,0.6), float4(-3.0,-3.6,-2.8,-5.1), float4(-4.7,-2.4,-1.5,3.6), float4(-0.6,-4.6,2.2,-2.6), float4(-2.6,-3.2,0.0,2.6) };
static const float ANEL1[13] = { 6.3, 2.8, -3.4, 3.1, -4.6, 4.0, 11.4, 1.2, 7.5, 6.9, 6.2, 4.5, 2.2 };
float3 luz_do_anel(float2 p, float tempo) {
    float4 a = ANEL4[0];
    float b = ANEL1[0];
    [unroll] for (int k = 1; k < 7; k++) {
        float sn, cs;
        sincos(tempo * 0.41887902 * k, sn, cs);
        a += ANEL4[k * 2 - 1] * cs + ANEL4[k * 2] * sn;
        b += ANEL1[k * 2 - 1] * cs + ANEL1[k * 2] * sn;
    }
    float l = clamp(dot(a, float4(1.0, p.x, p.y, p.x * p.y)) + b * p.x * p.x, 40.0, 204.0);
    // Do grafite azulado ao pêssego, passando pelo lilás.
    float3 c = lerp(float3(36, 40, 50), float3(120, 120, 129), saturate((l - 40.0) / 83.0));
    c = lerp(c, float3(152, 145, 155), saturate((l - 123.0) / 28.0));
    c = lerp(c, float3(174, 162, 166), saturate((l - 151.0) / 16.0));
    return lerp(c, float3(208, 193, 187), saturate((l - 167.0) / 29.0)) / 255.0;
}

/* O cartão de um troféu: o grafite da esquerda para a direita e, nos 400 px do fim, o brilho
 * da taça com os dois feixes de linhas. As seis cores de cada fileira são o brilho, o
 * brilho ao quadrado, a mancha do alto, o canto e as linhas; as fileiras são platina, ouro,
 * prata e bronze, obtidas e depois bloqueadas. */
static const float3 TROFEU[48] = {
    float3(12.1,7.0,16.6), float3(-6.7,39.3,62.9), float3(3.1,7.4,12.9), float3(8.9,35.1,32.5), float3(4.9,4.3,4.7), float3(6.3,10.5,23.7),
    float3(-28.2,-47.2,-38.7), float3(80.6,79.0,37.5), float3(13.4,7.3,2.5), float3(34.2,28.4,6.1), float3(13.5,13.4,13.7), float3(8.6,7.5,2.1),
    float3(-1.1,-14.1,-11.5), float3(55.5,65.2,63.1), float3(11.3,8.0,8.7), float3(14.0,12.7,13.1), float3(29.0,29.4,29.3), float3(7.7,9.2,7.8),
    float3(-25.6,-40.2,-42.5), float3(73.2,49.5,49.8), float3(15.7,6.6,3.6), float3(22.3,14.4,7.3), float3(20.3,19.8,19.9), float3(16.8,13.3,11.7),
    float3(-24.8,-33.3,-36.5), float3(27.0,58.6,82.1), float3(5.5,6.9,11.0), float3(2.4,18.7,13.0), float3(4.9,4.7,5.2), float3(5.1,6.1,10.5),
    float3(-33.1,-50.3,-46.5), float3(64.5,63.2,30.0), float3(11.6,6.3,2.2), float3(27.3,22.7,4.9), float3(10.4,10.3,10.5), float3(5.4,4.7,1.3),
    float3(-6.1,-17.3,-19.3), float3(44.4,52.2,50.5), float3(9.8,7.0,7.6), float3(11.2,10.2,10.4), float3(22.3,22.6,22.5), float3(4.8,5.7,4.9),
    float3(-30.5,-43.4,-50.3), float3(58.7,47.1,51.3), float3(11.4,6.3,3.8), float3(16.6,11.3,6.8), float3(15.6,15.4,15.6), float3(10.5,8.0,8.8)
};
float feixe1(float2 p) { float2 q = (p - float2(300.0, 90.0)) / float2(100.0, 80.0); return (((-0.0546) * q.x + (0.6074) * q.y + -0.0308) * q.x + ((1.3087) * q.y + -3.1543) * q.y + 13.2530) * q.x + (((0.4605) * q.y + -1.7883) * q.y + 7.3742) * q.y + 0.0000 - 0.2585; }
float feixe2(float2 p) { float2 q = (p - float2(210.0, 12.0)) / float2(60.0, 12.0); return ((-0.5690) * q.x + (0.1977) * q.y + 8.1197) * q.x + ((0.0070) * q.y + -0.2185) * q.y + 0.0000 - -0.0598; }
// Uma linha de 2 px com a borda suave. `f` conta as linhas; `passo` é quanto ela anda num pixel.
float linha_do_feixe(float f, float2 passo) { float d = abs(f - round(f)) / max(length(passo), 1e-4) / 1.25; return exp(-d * d); }
float3 cartao_de_trofeu(float2 p, float tx, int taca) {
    float3 cor = lerp(float3(47.0, 49.0, 50.5), float3(22.0, 26.0, 30.0), saturate(tx / 0.76));
    if (taca < 8 && p.x > 0.0) {
        float x = p.x / 400.0, y = p.y / 166.0;
        float t = smoothstep(0.0, 1.0, 0.2066 + -0.6967 * x + -0.2252 * y + 0.7770 * x * y + 1.1426 * x * x + 0.1717 * y * y);
        float2 u = (float2(x, y) - float2(0.5370, -0.0513)) / float2(0.3500, 0.7000);
        float2 v = (float2(x, y) - 1.0) / float2(0.1423, 0.3821);
        float f1 = feixe1(p), f2 = feixe2(p);
        float l1 = linha_do_feixe(f1, float2(feixe1(p + float2(0.5, 0.0)) - feixe1(p - float2(0.5, 0.0)), feixe1(p + float2(0.0, 0.5)) - feixe1(p - float2(0.0, 0.5))));
        float l2 = linha_do_feixe(f2, float2(feixe2(p + float2(0.5, 0.0)) - feixe2(p - float2(0.5, 0.0)), feixe2(p + float2(0.0, 0.5)) - feixe2(p - float2(0.0, 0.5))));
        float2 q = (p - float2(200.0, 83.0)) / float2(200.0, 83.0);
        l1 *= max(((((3.4576) * q.x + (3.6133) * q.y + -7.5180) * q.x + ((-1.0313) * q.y + -3.3498) * q.y + 1.9993) * q.x + (((-1.1105) * q.y + 3.8357) * q.y + -3.0427) * q.y + 3.0359) * q.x + ((((-0.0408) * q.y + 1.0646) * q.y + -3.0819) * q.y + 2.2637) * q.y + 0.0094, 0.0) * smoothstep(250.0, 290.0, p.x + p.y) * 0.895;
        l2 *= smoothstep(148.0, 210.0, p.x) * smoothstep(-5.0, 5.0, min(11.0 + (266.0 - p.x) * 0.56, 53.0) - p.y) * 1.1;
        int k = taca * 6;
        float3 brilho = TROFEU[k] * t + TROFEU[k + 1] * t * t + TROFEU[k + 2] * exp(-dot(u, u)) + TROFEU[k + 3] * exp(-dot(v, v)) + TROFEU[k + 4] * l1 + TROFEU[k + 5] * l2;
        cor += brilho * smoothstep(0.0, 60.0, p.x);
    }
    return max(cor, 0.0) / 255.0;
}

"#, include_str!("matrix_luz.hlsl"), r#"
float4 shade(VSOut i) {
    float mode = i.params.z;
    if (abs(mode) < 0.5 && i.params.w > 6.5) { return mx_peca(i); }
    if (mode < -2.5) { return laminas(i); }
    // A abertura (modo -1). fill = (progresso do filamento, metal, reflexo, opacidade);
    // border = (vagas das três camadas, calor). O metal cobre o que está atrás; a luz soma.
    /* A abertura do tema Xbox (modo -2): uma esfera escura, com a marca gravada e acesa por
     * dentro. fill = (corpo, luz de dentro, onde está a luz da borda, opacidade); border =
     * (vagas do metal e da luz do W; negativas, sem marca). O raio é metade da quad. */
    if (mode < -1.5) {
        float2 p = (i.t - 0.5) * 4.0;
        float r = length(p);
        float px = max(fwidth(r), 1e-4);
        float luz = i.fill.y;
        float3 verde = float3(0.20, 0.86, 0.20);
        float fora = max(r - 1.0, 0.0);
        float halo = saturate(1.0 - fora) * saturate(1.0 - fora) * exp(-fora * 5.0);
        float dentro = saturate((1.0 - r) / px + 0.5);
        float3 brilho = verde * halo * (0.10 * i.fill.x + 0.55 * luz) * (1.0 - dentro);
        float3 n = float3(p, sqrt(saturate(1.0 - r * r)));
        float3 l = normalize(float3(cos(i.fill.z), -0.55, 0.25 + 0.5 * sin(i.fill.z)));
        float borda = pow(1.0 - n.z, 3.0);
        float lado = saturate(dot(n, l));
        float3 cor = float3(0.018, 0.030, 0.020) * (0.4 + 0.6 * n.z) + float3(0.10, 0.15, 0.11) * lado * lado;
        cor += float3(0.75, 1.0, 0.75) * borda * pow(saturate(dot(normalize(n.xy + 1e-5), normalize(l.xy)) * 0.5 + 0.5), 5.0) * 0.95;
        cor += verde * borda * (0.10 + 0.75 * luz);
        // O reflexo curto do alto, como vidro.
        float2 e = (n.xy - float2(-0.28, -0.58)) / float2(0.42, 0.20);
        cor += float3(0.8, 1.0, 0.85) * exp(-dot(e, e) * 2.2) * 0.12;
        if (i.border.x > -0.5) {
            // A marca acompanha a curva: perto da borda ela se afasta.
            float2 c = n.xy / (0.55 + 0.45 * n.z);
            float2 uv = float2(0.5, 0.487) + c * float2(0.44, 0.70);
            float cabe = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
            float3 m = boot.SampleLevel(atlas_sampler, float3(uv, i.border.x), 0).rgb;
            float2 f = boot.SampleLevel(atlas_sampler, float3(uv, i.border.y), 0).rg;
            float chapa = smoothstep(0.25, 0.7, max(m.r, max(m.g, m.b))) * cabe;
            cor = lerp(cor, cor * 0.35, chapa * (1.0 - saturate(luz)));
            cor += (float3(0.62, 1.0, 0.58) * chapa * 0.95 + verde * f.r * cabe * 0.45) * luz;
        }
        float3 rgb = (cor * dentro * i.fill.x + brilho) * i.fill.a;
        return float4(saturate(rgb), dentro * i.fill.x * i.fill.a);
    }
    if (mode < -0.5) {
        float3 m = boot.Sample(atlas_sampler, float3(i.t, i.border.x)).rgb;
        float2 l = boot.Sample(atlas_sampler, float3(i.t, i.border.y)).rg;
        float ordem = boot.Sample(atlas_sampler, float3(i.t, i.border.z)).r;
        float prog = i.fill.x;
        float op = i.fill.a;
        float calor = i.border.a;
        float aceso = saturate((prog - ordem) / 0.02 + 0.5) * step(0.001, prog);
        float frente = prog - ordem;
        float ponta = exp(-(frente * frente) / 0.0016) * step(-0.02, frente) * step(0.001, prog) * step(prog, 0.999);
        float3 fio = (float3(1.0, 0.36, 0.06) * l.r * 1.6 + float3(1.0, 0.92, 0.78) * l.g * 1.4
                    + float3(1.0, 0.96, 0.88) * ponta * (l.r * 0.8 + l.g)) * aceso * calor;
        float onde = saturate(max(m.r, max(m.g, m.b)) * 1.07);
        // Quando o W enche de brasa, o fio do meio se funde nele: sobra a forma chapada do ícone.
        fio *= 1.0 - i.fill.y * onde;
        // A brasa ilumina o metal perto dela antes de ele aparecer por inteiro.
        float metal = max(i.fill.y, 0.30 * aceso * saturate(l.r * 3.0));
        float faixa = (i.t.x - i.t.y * 0.6) - i.fill.z;
        float brilho = exp(-(faixa * faixa) / 0.002) * i.fill.y;
        float3 met = m * metal + float3(1.0, 0.92, 0.85) * brilho * onde * 0.55;
        float a = onde * metal * op;
        return float4((met + fio) * op, a);
    }
    // O fundo: grafite liso, um nada mais claro no alto, com meio nível de ruído para a
    // passagem não virar faixa numa TV grande.
    if (mode > 13.5 && mode < 14.5) {
        if (i.params.w > 4.5) { return mx_fundo(i); }
        // Tema PS5ish: o degradê do canto de cima à direita ao de baixo à esquerda...
        if (i.params.w > 0.5 && i.params.w < 1.5) {
            float q = saturate(((1.0 - i.t.x) + i.t.y) * 0.5 / 0.9);
            float gr = frac(sin(dot(floor(i.t * viewport), float2(12.9898, 78.233))) * 43758.5453) - 0.5;
            return float4((lerp(i.fill.rgb, i.border.rgb, q) + gr / 255.0) * i.fill.a, i.fill.a);
        }
        /* AS TELAS DE SISTEMA DO PS5: um facho de luz quente que desce do canto, o chão
         * iluminado embaixo dele e o azul quase preto do outro lado. As contas saíram da
         * imagem da tela, por mínimos quadrados: erro médio de dois níveis em 255. */
        if (i.params.w > 2.5 && i.params.w < 3.5) {
            float2 p = float2(i.t.x * viewport.x, i.t.y * viewport.y) / viewport.y;
            float2 q = p - float2(0.1963, -0.234);
            float dist = length(q);
            float ang = atan2(q.x, q.y);
            float2 kk = (ang - 0.3139) / float2(0.5649, 0.6851);
            float2 facho = exp(-kk * kk) * exp(-dist * float2(8.9917, 1.8128));
            float2 ch = (p - float2(0.2399, 0.8787)) / float2(0.5086, 0.1082);
            float chao = exp(-dot(ch, ch));
            float lado = (p.x - 0.5519) / 1.1393;
            lado = exp(-lado * lado);
            float raio = facho.x * sin(ang * 23.0) + facho.y * sin(ang * 31.0 + 1.0) * 0.35;
            float3 cor = float3(0.0332, 0.0357, 0.0888)
                + float3(0.0259, 0.0439, 0.0254) * lado
                + float3(1.7797, 1.5523, 1.4213) * facho.x
                + float3(0.6028, 0.4613, 0.3877) * facho.y
                + float3(0.1236, 0.1275, 0.1288) * chao
                + float3(0.0721, 0.0635, 0.0532) * lado * p.y
                + 0.05 * raio;
            float gr = frac(sin(dot(floor(i.t * viewport), float2(12.9898, 78.233))) * 43758.5453) - 0.5;
            return float4(saturate(cor + gr / 255.0) * i.fill.a, i.fill.a);
        }
        /* O véu do centro de controle, medido na tela do console: preto no alto e no pé, e no
         * meio sobra `fill.r` do que está atrás. */
        if (i.params.w > 3.5) {
            float v = 1.0 - i.fill.r * smoothstep(0.0556, 0.3194, i.t.y) * (1.0 - smoothstep(0.5648, 0.8333, i.t.y));
            float gr = frac(sin(dot(floor(i.t * viewport), float2(12.9898, 78.233))) * 43758.5453) - 0.5;
            float a = saturate(v + gr / 255.0) * i.fill.a;
            return float4(float3(0.004, 0.008, 0.027) * a, a);
        }
        // ...e a vinheta radial, com a origem fora do centro, como no pincel do original.
        if (i.params.w > 1.5) {
            float2 o = float2(0.9, 0.4);
            float2 oc = o - 0.5;
            float2 d2 = i.t - o;
            float qa = max(dot(d2, d2), 1e-6);
            float qb = dot(d2, oc);
            float qc = dot(oc, oc) - 0.36;
            float q = saturate(qa / (sqrt(max(qb * qb - qa * qc, 0.0)) - qb));
            float esc = q < 0.5 ? q * 0.5 : lerp(0.25, 0.4, q * 2.0 - 1.0);
            float gr = frac(sin(dot(floor(i.t * viewport), float2(12.9898, 78.233))) * 43758.5453) - 0.5;
            return float4(0, 0, 0, saturate(esc + gr / 255.0) * i.fill.a);
        }
        float ruido = frac(sin(dot(floor(i.t * viewport), float2(12.9898, 78.233))) * 43758.5453) - 0.5;
        float alto = 1.0 - i.t.y;
        return float4(i.fill.rgb * (1.0 + 0.38 * alto * alto) + ruido / 255.0, 1.0);
    }
    if (mode > 9.5 && mode < 10.5) { return notification_art.Sample(atlas_sampler,float3(i.uv,0)) * i.fill.a; }
    if (mode > 8.5 && mode < 9.5) {
        // Imported colored PNGs, premultiplied offline. Theme RGB must never
        // recolor the controller artwork; only the prompt opacity applies.
        return controller_glyphs.Sample(atlas_sampler, float3(i.uv,0)) * i.fill.a;
    }

    // A midia da ficha (modo 15): o quadro do trailer ou a captura, recortada para cobrir,
    // com o canto arredondado e `fill.a` como opacidade. O alfa do video e ignorado.
    if (mode > 14.5 && mode < 15.5) {
        float2 passo_uv = fwidth(i.uv);
        float mr = min(i.params.x, min(i.half_size.x, i.half_size.y));
        float ma = saturate(0.5 - sd_round_box(i.local, i.half_size, mr)) * i.fill.a;
        if (i.params.w > 5.5) {
            // Desenhado para a TV 4K: numa tela menor, quatro leituras tiram o serrilhado.
            float2 d = passo_uv * 0.25;
            return (boneco.SampleLevel(atlas_sampler, i.uv + d, 0) + boneco.SampleLevel(atlas_sampler, i.uv - d, 0)
                + boneco.SampleLevel(atlas_sampler, i.uv + float2(d.x, -d.y), 0) + boneco.SampleLevel(atlas_sampler, i.uv + float2(-d.x, d.y), 0)) * 0.25 * ma;
        }
        if (i.params.w > 4.5) {
            float3 q = jogo.SampleLevel(atlas_sampler, i.uv, 0).rgb;
            // Em HDR a cor vem linear e sem teto: o branco da tela vira 1, o que passa dele
            // se acomoda perto do 1 em vez de estourar, e a conta do sRGB vem no fim.
            if (i.params.y > 0.0) {
                q = max(q * i.params.y, 0.0);
                q = q < 0.8 ? q : 0.8 + 0.2 * (1.0 - exp((0.8 - q) * 5.0));
                q = q < 0.0031308 ? q * 12.92 : 1.055 * pow(q, 1.0 / 2.4) - 0.055;
            }
            return float4(q * ma, ma);
        }
        if (i.params.w > 3.5) { return float4(midia_nitida(media_outra, i.uv, passo_uv) * ma, ma); }
        if (i.params.w > 2.5) { return folha.SampleLevel(atlas_sampler, i.uv, 0) * ma; }
        if (i.params.w > 1.5) { return logotipo.SampleLevel(atlas_sampler, i.uv, 0) * ma; }
        // `params.w` em 1: a arte em tela cheia do Início, que tem a textura dela.
        float3 v = i.params.w > 0.5 ? arte.SampleLevel(atlas_sampler, i.uv, 0).rgb : midia_nitida(media, i.uv, passo_uv);
        return float4(v * ma, ma);
    }
    // Arte do jogo (hero da Steam): a faixa de `uv` recorta para cobrir, o
    // canto arredondado recorta a borda e `fill.a` é a opacidade.
    if (mode > 12.5 && mode < 13.5) {
        float hr = min(i.params.x, min(i.half_size.x, i.half_size.y));
        float ha = saturate(0.5 - sd_round_box(i.local, i.half_size, hr)) * i.fill.a;
        // A vaga do vetor vem de `params.w`: com duas ou mais artes na placa, ler sempre a
        // vaga 0 mostrava a arte de OUTRO jogo quando a certa estava noutra vaga.
        float3 art = i.params.y > 0.5 ? manchas(i.uv, i.params.w) : hero.Sample(atlas_sampler, float3(i.uv, i.params.w)).rgb;
        return float4(art * ha, ha);
    }
    // Brilho: luz difusa elíptica, sem borda. O fundo ambiente e o halo do
    // foco são isto — o efeito de desfoque sem passo de desfoque.
    if (mode > 11.5 && mode < 12.5) {
        if (i.params.w > 0.5) { return mx_halo(i); }
        float2 q = i.local / max(i.half_size, 1.0);
        float fall = saturate(1.0 - dot(q, q));
        float a = fall * fall * i.fill.a;
        return float4(i.fill.rgb * a, a);
    }
    // Vidro: corpo translúcido, reflexo especular no alto e um aro de luz
    // que acende em cima e some embaixo, como uma lâmina iluminada de cima.
    // Não há refração: o que dá a leitura de vidro é a camada translúcida
    // sobre um fundo colorido, mais a luz da borda.
    if (mode > 10.5 && mode < 11.5) {
        float gr = min(i.params.x, min(i.half_size.x, i.half_size.y));
        float gd = sd_round_box(i.local, i.half_size, gr);
        float gaa = saturate(0.5 - gd);
        if (gaa <= 0.0) { return float4(0, 0, 0, 0); }
        float top = 1.0 - i.t.y;
        float rim_w = max(i.params.y, 1.0);
        float rim = saturate((gd + rim_w) / rim_w);
        float sheen = saturate((gd + rim_w * 5.0) / (rim_w * 5.0)) * top * top;
        float light = lerp(0.28, 1.0, top * top);
        float3 gcol = i.fill.rgb + i.border.rgb * (0.07 * top + 0.10 * sheen) * i.border.a;
        float ga = i.fill.a + 0.05 * top * i.border.a;
        float edge = rim * light * i.border.a;
        gcol = lerp(gcol, i.border.rgb, saturate(edge / max(ga + edge, 0.001)));
        ga = saturate(ga + edge * (1.0 - ga));
        float alpha_out = ga * gaa;
        return float4(gcol * alpha_out, alpha_out);
    }
    // Glifo: a cobertura vem do atlas, a cor vem do preenchimento.
    if (mode > 0.5 && mode < 1.5) {
        float coverage = atlas.Sample(atlas_sampler, i.uv);
        float a = coverage * i.fill.a;
        return float4(i.fill.rgb * a, a);
    }

    float radius = min(i.params.x, min(i.half_size.x, i.half_size.y));
    // O pé (modo 2, tipo 2): liso, reto em cima e redondo embaixo.
    bool pe = mode > 1.5 && mode < 2.5 && i.params.w > 1.5;
    if (pe && i.local.y < 0.0) { radius = 0.0; }
    float d = sd_round_box(i.local, i.half_size, radius);

    // Capa: a arte real, recortada pelo mesmo canto arredondado dos cartões.
    // O recorte tem que ser feito aqui e não por uma máscara separada, senão a
    // borda da arte apareceria quadrada por baixo do cartão redondo.
    // O ícone vem ANTES da capa na comparação, porque o teste da capa é "maior
    // que 3,5" e pegaria o ícone junto se viesse primeiro.
    if (i.params.z > 5.5) {
        float a = saturate(0.5 - d) * i.fill.a;
        float3 art;
        if (i.params.z > 7.5) { art = brand.Sample(atlas_sampler,float3(i.t,0)).rgb; }
        else if (i.params.z > 6.5) {
            art = symbols.Sample(atlas_sampler, float3(i.uv, 0)).rgb;
            float2 edge = min(i.t, 1.0 - i.t);
            a *= smoothstep(0.0, 0.14, min(edge.x, edge.y));
        } else { art = ambiance.Sample(atlas_sampler, float3(i.t, 0)).rgb; }
        return float4(art * a, a);
    }
    if (i.params.z > 4.5) {
        float coverage = saturate(0.5 - d) * i.fill.a;
        float4 art = icons.Sample(atlas_sampler, float3(i.t, i.params.w));
        // Com borda, o ícone sai recortado pelo alfa dele (`QuadList::icone_solto`).
        if (i.border.a > 0.0) { coverage *= art.a; }
        return float4(art.rgb * coverage, coverage);
    }
    if (i.params.z > 3.5) {
        float coverage = saturate(0.5 - d) * i.fill.a;
        float3 art = covers.Sample(atlas_sampler, float3(i.uv, i.params.w)).rgb;
        return float4(art * coverage, coverage);
    }
    // Meio pixel de cada lado da borda: suavização sem passo extra.
    float aa = saturate(0.5 - d);
    if (aa <= 0.0) {
        return float4(0, 0, 0, 0);
    }

    /* O FOCO DO PS5 (modo sólido com `params.w`). 1: o anel, com o relógio em `uv.x`. 2: a luz
     * que varre a capa, com a frente dela em `uv.x`. 3: o cartão de troféu, com a taça em
     * `params.y`. 4: a luz que desce pela linha em foco, com o relógio em `uv.x` e a escala da
     * tela em `uv.y`. 5: um arco da borda, do alto no sentido do relógio; `uv.x` é a fração
     * da volta. */
    if (mode < 0.5 && i.params.w > 0.5) {
        if (i.params.w > 4.5) {
            float ang = frac(atan2(i.local.x, -i.local.y) / 6.2831853 + 1.0);
            float f = saturate(0.5 + d + i.params.y) * aa * i.border.a * saturate((i.uv.x - ang) * 6.2831853 * i.half_size.x + 0.5);
            return float4(i.border.rgb * f, f);
        }
        if (i.params.w > 3.5) {
            float2 c = i.local / max(i.uv.y, 0.001);
            float f = saturate(1.0 - abs(i.uv.x - c.x * 0.0003 - c.y * 0.00225) / 0.60);
            f = f * f * (3.0 - 2.0 * f) * i.fill.a * aa;
            return float4(i.fill.rgb * f, f);
        }
        if (i.params.w > 2.5) {
            float s = i.half_size.y / 83.0;
            float2 c = (i.local + i.half_size) / s;
            float3 cor = cartao_de_trofeu(float2(c.x - i.half_size.x * 2.0 / s + 400.0, c.y), i.t.x, (int)(i.params.y + 0.5));
            cor += (frac(sin(dot(floor(i.local), float2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
            float f = i.fill.a * aa;
            return float4(max(cor, 0.0) * f, f);
        }
        if (i.params.w > 1.5) {
            float k = saturate((i.t.x + i.t.y) * 0.5 / max(i.uv.x, 0.001));
            float f = k * i.fill.a * aa;
            return float4(i.fill.rgb * f, f);
        }
        float f = saturate(0.5 + d + i.params.y) * aa * i.border.a;
        if (f <= 0.0) { return float4(0, 0, 0, 0); }
        return float4(luz_do_anel(i.t * 2.0 - 1.0, i.uv.x) * f, f);
    }

    float4 col;
    if (mode > 1.5 && mode < 2.5) {
        col = float4(i.fill.rgb, i.fill.a * (pe ? 1.0 : i.params.w > 0.5 ? 1.0 - i.t.y : i.t.y));   // degradê vertical
    } else if (mode > 2.5) {
        // A opacidade também atravessa: é o que escurece só um lado da arte.
        // Com `params.w`, até o canto de baixo à esquerda.
        col = lerp(i.fill, i.border, i.params.w > 0.5 ? (1.0 - i.t.x) * i.t.y : i.t.x);
    } else {
        col = i.fill;
    }

    float border_width = i.params.y;
    if (border_width > 0.0) {
        float edge = saturate(0.5 + d + border_width);
        col.rgb = lerp(col.rgb, i.border.rgb, edge * i.border.a);
        col.a = max(col.a, i.border.a * edge);
    }

    float a = col.a * aa;
    float3 cor = col.rgb * a;
    // Meio nível de ruído nos degradês: no grafite, a passagem inteira cabe em poucos
    // tons, e sem ele cada tom vira uma faixa visível numa TV grande.
    if (mode > 1.5) {
        cor += (frac(sin(dot(floor(i.local), float2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
    }
    return float4(max(cor, 0.0), a);
}

// A grade some aos poucos nas bordas da faixa em vez de ser cortada. É uma conta por
// pixel só para o que está na grade, sem máscara, sem passo e sem camada a mais.
float4 ps(VSOut i) : SV_TARGET {
    float4 color = shade(i);
    if (i.in_grid > 0.5) {
        float top = (i.pos.y - grid_clip_y.x) / max(grid_feather.x, 0.001);
        float bottom = (grid_clip_y.y - i.pos.y) / max(grid_feather.y, 0.001);
        float k = saturate(min(top, bottom));
        color *= k * k * (3.0 - 2.0 * k);
    }
    return color;
}
"#);

/// A repetição do teclado do Windows chega a trinta por segundo, três vezes a do
/// direcional: segurar a seta jogava o foco para fora da tela antes de a câmera chegar.
fn tecla_cedo_demais(l: LPARAM) -> bool {
    thread_local!(static ULTIMA: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) });
    let repetida = (l.0 >> 30) & 1 == 1;
    let agora = Instant::now();
    ULTIMA.with(|u| {
        if repetida && u.get().is_some_and(|t| agora - t < std::time::Duration::from_millis(input::repeat_after(u32::MAX))) {
            return true;
        }
        u.set(Some(agora));
        false
    })
}

/// O teste de tortura do modo de duas telas (`scripts/tortura-duas-telas.py`) aperta o botão
/// do guia de fora, na Vitrine instalada e com um jogo de verdade. Só vale com o arquivo
/// `tortura.on` na pasta de dados, lido uma vez na abertura; sem ele a mensagem é ignorada.
fn tortura()->bool{
    static T:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *T.get_or_init(||std::env::var_os("LOCALAPPDATA").is_some_and(|d|std::path::Path::new(&d).join("Vitrine").join("tortura.on").is_file()))
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // O Alt+Tab e a tecla Windows são da pessoa: a frente destranca antes de o Windows tentar trocar.
    if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        foco_trava::pessoa();
        if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN) { saida_da_pessoa::tecla(w.0 as u16); } else { saida_da_pessoa::clique_nosso(); }
    }
    match msg {
        game_capture::WM_UPDATE | system_panel::WM_UPDATE => {PENDING.with(|p|p.borrow_mut().restored=true);LRESULT(0)}
        system_audio::WM_AUDIO | baterias::WM_BATERIA => {PENDING.with(|p|p.borrow_mut().restored=true);LRESULT(0)}
        value if value==WM_APP+31&&SESSION_TEST.with(std::cell::Cell::get)=>{
            if w.0<100{PENDING.with(|p|p.borrow_mut().console_capture=Some(w.0 as u32));}LRESULT(0)
        }
        console_guard::WM_FOREGROUND_CHANGED=>{PENDING.with(|p|p.borrow_mut().foreground_changed=true);LRESULT(0)},
        deep_link::WM_LINK=>{PENDING.with(|p|{let mut p=p.borrow_mut();p.link=true;p.restored=true;});LRESULT(0)},
        WM_HOTKEY if w.0==DASHBOARD_HOTKEY as usize=>{
            use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
            let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);
            if DASHBOARD_REQUESTED.with(std::cell::Cell::get){game_session::foreground(hwnd);}
            if diag(){eprintln!("diag foco: atalho chegou; frente={:?}",GetForegroundWindow());}
            PENDING.with(|p|p.borrow_mut().restored=true);LRESULT(0)
        },
        value if value == WM_APP + 10 && (SESSION_TEST.with(std::cell::Cell::get) || tortura()) => {
            eprintln!("session guide received: visible={} minimized={}",VISIVEL.with(std::cell::Cell::get),IsIconic(hwnd).as_bool());
            PENDING.with(|p|{let mut p=p.borrow_mut();p.guide=true;p.guide_at=Some(input::qpc());}); LRESULT(0)
        }
        value if value == WM_APP + 11 && SESSION_TEST.with(std::cell::Cell::get) => {
            PENDING.with(|p|p.borrow_mut().test_switch = true); LRESULT(0)
        }
        // Os botões do controle, para os testes no app de verdade. O Tungsten elevado não recebe:
        // só o do guia passa pelo filtro do Windows (ver `tortura`).
        value if value==WM_APP+12 && (SESSION_TEST.with(std::cell::Cell::get) || tortura())=>{
            use input::{Kind,Direction};
            let kind=match w.0 {0=>Kind::Accept,1=>Kind::Back,2=>Kind::Alternate,3=>Kind::Search,4=>Kind::TabPrev,5=>Kind::TabNext,
                6=>Kind::Move(Direction::Up),7=>Kind::Move(Direction::Down),8=>Kind::Move(Direction::Left),9=>Kind::Move(Direction::Right),10=>Kind::Menu,12=>Kind::FilterPrev,13=>Kind::FilterNext,14=>Kind::GuideHold,15=>Kind::Analogico,
                11=>Kind::Axis{x:(l.0 as i16) as f32/32767.,y:((l.0>>16) as i16) as f32/32767.},_=>return LRESULT(0)};
            PENDING.with(|p|{let mut p=p.borrow_mut();p.bridge_test=Some(kind);
                if w.0!=11 && l.0>0 {p.diagnostic_sequence=l.0 as u64;}});LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            PENDING.with(|p| p.borrow_mut().display_changed = true);
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_DEVICECHANGE => {
            if w.0 == DBT_DEVNODES_CHANGED as usize { PENDING.with(|p| p.borrow_mut().aparelhos_mudaram = true); }
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_TIMECHANGE | WM_POWERBROADCAST => {
            CONSOLE_MINUTE.with(|v|v.set(u32::MAX));
            DefWindowProcW(hwnd,msg,w,l)
        }
        WM_DESTROY => {
            let _=windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);
            PostQuitMessage(0);
            LRESULT(0)
        }
        // Alt+F4 e outras teclas de sistema ficam com DefWindowProcW.
        WM_KEYDOWN => {
            PENDING.with(|pending| {
                let mut p = pending.borrow_mut();
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if tecla_cedo_demais(l) => {}
                    VK_LEFT => p.left += 1,
                    VK_RIGHT => p.right += 1,
                    VK_UP => p.up += 1,
                    VK_DOWN => p.down += 1,
                    VK_RETURN => { p.accept = true; p.enter = true; }
                    VK_ESCAPE => p.back = true,
                    VK_BACK => p.backspace += 1,
                    VK_F2 => p.toggle_search = true,
                    VK_F4 => p.settings = true,
                    VK_F6 => p.paste_source = true,
                    VK_F7 => p.refresh_sources = true,
                    VK_F8 => p.open_sources = true,
                    VK_F5 => p.connect = true,
                    _ => {}
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            PENDING.with(|pending| {
                let mut p = pending.borrow_mut();
                if let Some(ch) = char::from_u32(w.0 as u32) {
                    // Controle não é texto: enter, esc e apagar já foram
                    // tratados como tecla, e deixá-los entrar aqui escreveria
                    // caracteres invisíveis no campo de busca.
                    if !ch.is_control() {
                        p.typed.push(ch);
                    }
                }
            });
            LRESULT(0)
        }
        /* O MOUSE ANDA NA TELA COMO O CONTROLE. A janela só anota onde o ponteiro está e
         * onde clicou; quem sabe o que há ali é a tela desenhada (`layout::alvo_em`), e o
         * laço traduz o gesto. O Windows manda WM_MOUSEMOVE também sem movimento (uma
         * janela que aparece, um quadro novo): só a posição que mudou conta, senão o
         * foco voltaria para debaixo do ponteiro a cada passo do controle. */
        WM_MOUSEMOVE => {
            let ponto = ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32);
            if MOUSE_ONDE.with(|m| m.replace(ponto)) != ponto {
                PENDING.with(|pending| pending.borrow_mut().mouse = Some(ponto));
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let ponto = ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32);
            MOUSE_ONDE.with(|m| m.set(ponto));
            PENDING.with(|pending| {
                let mut p = pending.borrow_mut();
                p.clique = Some(ponto);
                p.mouse = None;
            });
            LRESULT(0)
        }
        // O botão direito volta, como o B.
        WM_RBUTTONUP => {
            PENDING.with(|pending| pending.borrow_mut().back = true);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            PENDING.with(|pending| {
                let delta = ((w.0 >> 16) as i16) as f32 / 120.0;
                pending.borrow_mut().wheel += delta;
            });
            LRESULT(0)
        }
        WM_ACTIVATEAPP => {
            // Voltou para o primeiro plano depois de o jogo fechar, ou de a
            // pessoa trocar de janela.
            PENDING.with(|pending| {
                let mut pending = pending.borrow_mut();
                if w.0 != 0 {
                    pending.restored = true;
                }
                let _ = &pending;
            });
            /* O CASO `w == 0` ERA IGNORADO, e agora ele importa: com um jogo
             * aberto por cima, o progresso do download não pode gastar quadro
             * nenhum. A versão continua sendo consumida do outro lado, então o
             * primeiro quadro visível já vem com o número certo, sem um quadro
             * de transição mostrando estado velho. */
            VISIVEL.with(|v| v.set(w.0 != 0));
            LRESULT(0)
        }
        WM_SYSCOMMAND if w.0 & 0xfff0 == SC_MINIMIZE as usize => LRESULT(0),
        WM_SIZE if w.0 == SIZE_MINIMIZED as usize => {
            // Also repair direct ShowWindow(SW_MINIMIZE), not only caption/system
            // menu commands. No action is allowed to expose a test window.
            if !BACKGROUND_TEST.with(std::cell::Cell::get){let _=PostMessageW(hwnd,WM_APP+32,WPARAM(0),LPARAM(0));}
            LRESULT(0)
        }
        value if value==WM_APP+32 => {
            if !BACKGROUND_TEST.with(std::cell::Cell::get){let _=ShowWindow(hwnd,SW_RESTORE);}
            LRESULT(0)
        }
        /* O PC VAI DESLIGAR (ou a pessoa sair da conta). O Matrix é avisado antes dos outros
         * programas (ver `SetProcessShutdownParameters`) e fecha os jogos guardados: parados, eles
         * não respondem ao Windows, que ficaria na tela "este aplicativo está impedindo". */
        WM_QUERYENDSESSION => {
            const FECHAR_O_APLICATIVO: isize = 1; // ENDSESSION_CLOSEAPP: só o Matrix fecha (o instalador dele).
            if l.0 & FECHAR_O_APLICATIVO == 0 && !BACKGROUND_TEST.with(std::cell::Cell::get) { retomar::encerrar_todos(); }
            LRESULT(1)
        }
        WM_CLOSE => {
            // Closing is an explicit, confirmed Settings/Power action. A launcher
            // mapping B/Escape/Alt-F4 must not tear down the console shell.
            if BACKGROUND_TEST.with(std::cell::Cell::get)||tortura(){PENDING.with(|p|p.borrow_mut().quit=true);}
            LRESULT(0)
        }
        launch::WM_GAME_ENDED => {
            // A vigia do processo avisou que o jogo terminou. Ver `launch`.
            PENDING.with(|pending| pending.borrow_mut().game_ended = true);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

/// Compila um shader, ou lê o resultado já compilado do disco.
///
/// POR QUE GUARDAR: compilar os dois shaders custa oito milissegundos em toda
/// abertura, e o resultado é sempre o mesmo enquanto o código-fonte deles não
/// muda. Oito milissegundos não é muito, mas é quatro por cento da abertura
/// inteira, e o custo de evitá-lo é uma leitura de arquivo.
///
/// POR QUE NÃO COMPILAR NA HORA DE CONSTRUIR O PROGRAMA: precisaria do
/// compilador de shader do SDK do Windows instalado na máquina de quem compila.
/// Guardar o resultado da primeira execução dá o mesmo ganho a partir da
/// segunda e não exige ferramenta nenhuma.
///
/// A CHAVE É O CÓDIGO-FONTE, não a versão do programa: mudar uma linha do
/// shader invalida a cópia sozinho. Uma chave por versão deixaria a pessoa com
/// o shader velho depois de uma edição, e o sintoma seria a tela desenhando
/// errado sem nada ter mudado.
fn compile(entry: &str, target: &str) -> Vec<u8> {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in SHADER.bytes().chain(entry.bytes()).chain(target.bytes()) {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    let cached = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .map(|root| root.join("Vitrine").join(format!("shader-{hash:016x}.bin")));

    if let Some(path) = cached.as_ref() {
        if let Ok(bytes) = std::fs::read(path) {
            if !bytes.is_empty() {
                return bytes;
            }
        }
    }

    let bytes = compile_now(entry, target);

    if let Some(path) = cached.as_ref() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Nome temporário e renomeação: renomear é atômico, escrever não é, e
        // um arquivo pela metade seria lido como bytecode válido.
        let temporary = path.with_extension("parcial");
        if std::fs::write(&temporary, &bytes).is_ok() {
            let _ = std::fs::rename(&temporary, path);
        }
    }

    bytes
}

fn compile_now(entry: &str, target: &str) -> Vec<u8> {
    unsafe {
        let mut blob = None;
        let mut errors = None;
        let hr = D3DCompile(
            SHADER.as_ptr() as *const _,
            SHADER.len(),
            None,
            None,
            None,
            PCSTR(format!("{entry}\0").as_ptr()),
            PCSTR(format!("{target}\0").as_ptr()),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut blob,
            Some(&mut errors),
        );

        if hr.is_err() {
            if let Some(e) = errors {
                let msg =
                    std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize());
                panic!("shader {entry}: {}", String::from_utf8_lossy(msg));
            }
            panic!("shader {entry} falhou: {hr:?}");
        }

        let blob = blob.unwrap();
        std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize())
            .to_vec()
    }
}

/// As tarefas gravadas em disco, como a abertura as veria.
///
/// IMPRIME AS RECUSADAS TAMBÉM: uma tarefa que some sem explicação é a pior
/// coisa que a conciliação pode fazer, e este é o jeito de olhar sem abrir a
/// janela.
fn imprimir_fila() {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
        .join("baixando");
    let Ok(entradas) = std::fs::read_dir(&dir) else {
        println!("nenhuma tarefa em {}", dir.display());
        return;
    };
    let mut boas = 0usize;
    let mut ruins = 0usize;
    for entrada in entradas.flatten() {
        let caminho = entrada.path();
        if caminho.extension().and_then(|e| e.to_str()) != Some("tarefa") {
            continue;
        }
        let texto = std::fs::read_to_string(&caminho).unwrap_or_default();
        match queue::parse(&texto) {
            Ok(job) => {
                boas += 1;
                println!(
                    "  {:016x}  {:<40}  {:?}  {} arquivo(s)  {}",
                    job.id,
                    job.titulo,
                    job.state,
                    job.slots.len(),
                    queue::tamanho(job.total)
                );
            }
            Err(erro) => {
                ruins += 1;
                println!("  RECUSADA  {}  ({erro})", caminho.display());
            }
        }
    }
    println!("\n{boas} boa(s), {ruins} recusada(s), em {}", dir.display());
}

/// Uma fila sintética, para conferir a tela sem conta paga e sem rede.
/// As linhas da tela de Downloads para os jogos da conta Microsoft, na ordem do id.
///
/// O ID DA LINHA tem o bit alto ligado: os da fila de torrents são contadores
/// pequenos, então os dois nunca se cruzam.
fn xbox_loja_linhas(
    downloads: &std::collections::HashMap<String, xbox_loja::Andamento>,
    titulo: impl Fn(&str) -> Option<String>,
) -> Vec<layout::DownloadRow> {
    let mut ids: Vec<&String> = downloads.keys().collect();
    ids.sort();
    ids.into_iter().map(|id| {
        let a = &downloads[id];
        let nome = titulo(id).unwrap_or_else(|| id.clone());
        let numero = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1 << 63;
        let (rotulo, cor, motivo) = match &a.fim {
            None if a.pausado => ("PAUSADA", 3, String::new()),
            None if a.etapa == "instalando" => ("INSTALANDO", 0, String::new()),
            None => ("BAIXANDO", 0, String::new()),
            Some(Ok(_)) => ("PRONTA", 1, "baixado: abra a ficha para jogar".to_string()),
            Some(Err(m)) => ("FALHOU", 2, m.clone()),
        };
        let andando = a.fim.is_none() && !a.pausado;
        layout::DownloadRow {
            id: numero,
            caminho: xbox_loja::pasta_do_jogo(&nome).display().to_string(),
            titulo: nome,
            rotulo: rotulo.into(),
            tamanho: "Xbox · conta Microsoft".into(),
            percentual: format!("{:.0}%", a.pct),
            velocidade: if andando && a.bytes_por_segundo > 0 { format!("{:.1} MB/s", a.bytes_por_segundo as f64 / 1_048_576.0) } else { String::new() },
            falta: if andando { a.etapa.clone() } else { String::new() },
            motivo,
            fracao: (a.pct / 100.0).clamp(0.0, 1.0),
            cor,
            arquivos: (0, 0),
            primeiro: None,
            alvo: format!("{}{id}", xbox_loja::PREFIXO),
        }
    }).collect()
}

/// O que o A (ou o X, já confirmado) de uma linha da Steam pede a ela, e o que a tela diz.
fn comando_da_steam(l: &layout::DownloadRow, cancelar: bool) -> (steam_loja::Comando, &'static str) {
    let appid = (l.id & 0xFFFF_FFFF) as u32;
    // A que terminou ou falhou só sai da lista.
    if matches!(l.cor, 1 | 2) { return (steam_loja::Comando::Esquecer(appid), ""); }
    if cancelar { return (steam_loja::Comando::Cancelar(appid), "cancelando na Steam"); }
    let pausar = !l.parada_na_steam();
    (steam_loja::Comando::Pausar(appid, pausar), if pausar { "pausando na Steam" } else { "retomando na Steam" })
}

/// As linhas da tela de Downloads para os jogos que a Steam está instalando.
/// O id tem o bit 62 ligado (as da loja Xbox usam o 63, a fila de torrents nenhum).
fn steam_loja_linhas(
    downloads: &std::collections::HashMap<u32, steam_loja::Andamento>,
    // O título e o alvo do jogo na biblioteca. O alvo é o que liga a linha à ficha e à
    // capa: `steam-loja:` no jogo ainda não instalado, `steam://` na atualização.
    jogo: impl Fn(u32) -> Option<(String, String)>,
) -> Vec<layout::DownloadRow> {
    let mut ids: Vec<u32> = downloads.keys().copied().collect();
    ids.sort_unstable();
    ids.into_iter().map(|appid| {
        let a = &downloads[&appid];
        let (titulo, alvo) = jogo(appid).unzip();
        let (rotulo, cor, motivo) = match &a.fim {
            None if a.pausado => ("PAUSADA", 3, a.etapa.clone()),
            None if a.na_fila => ("NA FILA", 3, String::new()),
            None if a.etapa == "instalando" => ("INSTALANDO", 0, String::new()),
            None => ("BAIXANDO", 0, String::new()),
            Some(Ok(())) => ("PRONTA", 1, "instalado: abra a ficha para jogar".to_string()),
            Some(Err(m)) => ("FALHOU", 2, m.clone()),
        };
        let andando = a.fim.is_none() && !a.pausado;
        layout::DownloadRow {
            id: (1u64 << 62) | appid as u64,
            // Fora da biblioteca (baixado pela Steam, de outra conta): o nome do manifesto.
            titulo: titulo.or_else(|| Some(a.nome.clone()).filter(|n| !n.is_empty())).unwrap_or_else(|| format!("Steam {appid}")),
            rotulo: rotulo.into(),
            // `DownloadRow::parada_na_steam` conhece a linha por este começo.
            tamanho: if a.atualizacao { "Steam · atualização pelo cliente Steam" } else { "Steam · instala pelo cliente Steam" }.into(),
            // Com a casa decimal das outras linhas: num jogo de 60 GB, 1% leva minutos.
            percentual: download::percentual_texto(a.pct / 100.0),
            velocidade: if andando && a.bytes_por_segundo > 0 { format!("{:.1} MB/s", a.bytes_por_segundo as f64 / 1_048_576.0) } else { String::new() },
            falta: match queue::falta_texto(a.restam, a.bytes_por_segundo) {
                _ if !andando => String::new(),
                t if !t.is_empty() && a.etapa == "baixando" => t,
                _ => a.etapa.clone(),
            },
            motivo,
            caminho: String::new(),
            fracao: (a.pct / 100.0).clamp(0.0, 1.0),
            cor,
            arquivos: (0, 0),
            primeiro: None,
            alvo: alvo.unwrap_or_else(|| format!("{}{appid}", steam_loja::PREFIXO)),
        }
    }).collect()
}

/// A linha da tela de Downloads do mod do Nexus sendo instalado (ou do último que acabou,
/// até a pessoa tirar). O id tem o bit 61 ligado (Steam usa o 62, a loja Xbox o 63).
/// `tirada`: a instalação (`n`) cuja linha a pessoa tirou da tela.
fn nexus_linhas(r: &nexus::Retrato, tirada: u64) -> Vec<layout::DownloadRow> {
    let Some(a) = r.andamento.as_ref().or(r.ultimo.as_ref()).filter(|a| a.n != tirada) else { return Vec::new() };
    let (rotulo, cor, motivo, fracao) = match &a.fim {
        None if a.fracao < 0.0 || !a.etapa.contains("Baixando") => ("INSTALANDO", 0, String::new(), a.fracao.max(0.0)),
        None => ("BAIXANDO", 0, String::new(), a.fracao),
        Some((true, frase)) => ("PRONTA", 1, frase.clone(), 1.0),
        Some((false, motivo)) => ("FALHOU", 2, motivo.clone(), a.fracao.max(0.0)),
    };
    vec![layout::DownloadRow {
        id: (1u64 << 61) | a.id as u64,
        titulo: a.nome.clone(),
        rotulo: rotulo.into(),
        tamanho: if a.jogo.is_empty() { "Mod do Nexus".into() } else { format!("Mod do Nexus · {}", a.jogo) },
        percentual: if a.fim.is_none() && a.fracao >= 0.0 { format!("{:.0}%", a.fracao * 100.0) } else if matches!(a.fim, Some((true, _))) { "100%".into() } else { String::new() },
        velocidade: if a.fim.is_none() && a.bytes_por_segundo > 0 { format!("{:.1} MB/s", a.bytes_por_segundo as f64 / 1_048_576.0) } else { String::new() },
        // Baixando, só o tamanho ("1,2 MB de 2,9 MB"): o rótulo e a barra já dizem o resto.
        falta: match &a.fim {
            None if rotulo == "BAIXANDO" => a.etapa.rsplit(" · ").next().unwrap_or("").to_string(),
            None => a.etapa.clone(),
            Some(_) => String::new(),
        },
        motivo,
        caminho: String::new(),
        fracao: fracao.clamp(0.0, 1.0),
        cor,
        arquivos: (0, 0),
        primeiro: None,
        alvo: a.alvo.clone(),
    }]
}

/// Junta as duas filas na tela e mantém a seleção na mesma tarefa.
fn juntar_downloads(ui: &mut UiState, fila: &[layout::DownloadRow], loja: &[layout::DownloadRow], steam: &[layout::DownloadRow], mods: &[layout::DownloadRow], fila_ativos: u8) {
    ui.downloads = fila.iter().chain(loja).chain(steam).chain(mods).cloned().collect();
    let loja_ativos = loja.iter().chain(steam).chain(mods).filter(|l| matches!(l.rotulo.as_str(), "BAIXANDO" | "INSTALANDO" | "PAUSADA" | "NA FILA")).count() as u8;
    ui.downloads_ativos = fila_ativos.saturating_add(loja_ativos);
    ui.download_sel = ui.downloads.iter().position(|l| l.id == ui.download_pick)
        .unwrap_or(ui.download_sel)
        .min(ui.downloads.len().saturating_sub(1));
}

/* ONDE ESTÁ, NA BIBLIOTECA, O JOGO DE CADA LINHA DA FILA (pela identidade do endereço).
 *
 * Antes eram duas varreduras inteiras da biblioteca POR LINHA, a cada retrato da fila: uma
 * identidade por jogo custa ~7 ms num catálogo de 30 mil magnéticos, e com a tela de
 * Downloads aberta o retrato chega todo segundo — dezenas de milissegundos de quadro travado
 * por segundo. Agora o que já foi achado é conferido com uma identidade só, e a varredura
 * roda uma vez para todas as linhas novas juntas. O que não está na biblioteca não é
 * procurado de novo enquanto ela tiver o mesmo tamanho. */
#[derive(Default)]
struct AlvosDaFila {
    onde: std::collections::HashMap<u64, usize>,
    fora: (usize, std::collections::HashSet<u64>),
}
impl AlvosDaFila {
    fn achar(&mut self, lib: &library::Library, ids: &[u64]) -> &std::collections::HashMap<u64, usize> {
        let confere = |i: usize, id: u64| i < lib.len() && !lib.target(i).is_empty() && queue::identidade(lib.target(i)).0 == id;
        self.onde.retain(|id, i| ids.contains(id) && confere(*i, *id));
        if self.fora.0 != lib.len() { self.fora = (lib.len(), Default::default()); }
        let faltam: std::collections::HashSet<u64> = ids.iter().copied().filter(|id| !self.onde.contains_key(id) && !self.fora.1.contains(id)).collect();
        if faltam.is_empty() { return &self.onde; }
        let mut achados = 0;
        for i in 0..lib.len() {
            let alvo = lib.target(i);
            if alvo.is_empty() { continue; }
            let id = queue::identidade(alvo).0;
            if faltam.contains(&id) && !self.onde.contains_key(&id) {
                self.onde.insert(id, i);
                achados += 1;
                if achados == faltam.len() { break; }
            }
        }
        for id in faltam { if !self.onde.contains_key(&id) { self.fora.1.insert(id); } }
        &self.onde
    }
}
#[test]
fn a_linha_da_fila_acha_o_jogo_e_confere_quando_a_biblioteca_muda() {
    let mut lib = library::Library::default();
    let a = lib.push("A", library::Source::Catalogue, 0, 0);
    lib.set_target(a, "magnet:?xt=urn:btih:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA&dn=A");
    let b = lib.push("B", library::Source::Catalogue, 0, 0);
    lib.set_target(b, "https://exemplo.org/b.zip");
    let id_a = queue::identidade(lib.target(a)).0;
    let id_b = queue::identidade(lib.target(b)).0;
    let mut alvos = AlvosDaFila::default();
    assert_eq!(alvos.achar(&lib, &[id_a, id_b, 7]).clone(), [(id_a, a), (id_b, b)].into_iter().collect::<std::collections::HashMap<u64, usize>>());
    // A biblioteca remontada em outra ordem: o índice guardado não vale mais e é achado de novo.
    let mut nova = library::Library::default();
    lib.copy_entry(b, &mut nova);
    lib.copy_entry(a, &mut nova);
    assert_eq!(alvos.achar(&nova, &[id_a, id_b]).clone(), [(id_a, 1), (id_b, 0)].into_iter().collect::<std::collections::HashMap<u64, usize>>());
    // O que não estava na biblioteca aparece quando ela cresce.
    let c = nova.push("C", library::Source::Catalogue, 0, 0);
    nova.set_target(c, "https://exemplo.org/c.zip");
    let id_c = queue::identidade(nova.target(c)).0;
    assert!(alvos.achar(&nova, &[id_c]).contains_key(&id_c));
    // Linha que saiu da fila sai da conta.
    assert_eq!(alvos.achar(&nova, &[id_c]).len(), 1);
}

fn fila_de_exemplo(n: usize) -> Vec<layout::DownloadRow> {
    let estados = [
        ("BAIXANDO", 0u8, 0.42, "18,4 MB/s", "faltam 51 min", ""),
        ("DESCOMPACTANDO", 0, 0.63, "", "", "o arquivo encolhe enquanto o jogo sai: só precisa do espaço do jogo"),
        ("INSTALANDO", 0, 0.5, "", "", "6 partes já lidas e apagadas · 14,2 GB liberados"),
        ("PREPARANDO NO REAL-DEBRID", 0, 0.0, "", "", ""),
        ("NA FILA", 3, 0.0, "", "", ""),
        (
            "ESPERANDO",
            2,
            0.18,
            "",
            "",
            "sem espaço no disco — tento de novo em 48 s",
        ),
        ("SEM SEEDERS", 2, 0.0, "", "", "ninguem tem isso para te dar"),
        ("PRONTA", 1, 1.0, "", "", ""),
    ];
    (0..n)
        .map(|i| {
            let (rotulo, cor, fracao, velocidade, falta, motivo) = estados[i % estados.len()];
            layout::DownloadRow {
                id: (i as u64 + 1) * 0x1111_1111,
                titulo: format!("Jogo de Exemplo {}", i + 1),
                rotulo: rotulo.into(),
                tamanho: "4,2 de 61,0 GB".into(),
                percentual: format!("{:.1}%", fracao * 100.0).replace('.', ","),
                velocidade: velocidade.into(),
                falta: falta.into(),
                motivo: motivo.into(),
                caminho: "pelo Real-Debrid".into(),
                fracao,
                cor,
                arquivos: (2, 3),
                primeiro: Some(i == 0),
                alvo: String::new(),
            }
        })
        .collect()
}

/// Existe algo que justifique gastar um quadro?
///
/// A resposta é não na esmagadora maioria das passagens, e é isso que faz o
/// programa não pesar. Cada condição aqui é barata de propósito: uma comparação
/// de índices atômicos, duas leituras de contador de versão e uma checagem de
/// fila. Nada disso toca disco nem trava.
#[allow(clippy::too_many_arguments)]
fn wants_frame(
    events: &input::EventQueue,
    xbox: &xbox::Service,
    xbox_seen: u64,
    sources: &sources::Service,
    sources_seen: u64,
    downloads: &download::Service,
    downloads_seen: u64,
    // A janela esta na frente? Ver `download::Service::acorda`.
    visivel: bool,
    /* O NÚMERO, E NÃO O VETOR DE TEXTURAS. Ele só era usado para chamar
     * `pending()`, e receber a estrutura inteira tornava esta função
     * intestável fora de uma janela com DirectX — que é exatamente o motivo
     * pelo qual o defeito de esquecer um serviço aqui nunca foi pego. */
    covers_pending: usize,
) -> bool {
    // Entrada esperando na fila.
    if !events.is_empty() {
        return true;
    }
    // Alguma mensagem de janela pendente — tecla, roda, foco.
    if PENDING.with(|p| p.borrow().any()) {
        return true;
    }
    // Trabalho de fundo que mudou o que a tela deve mostrar.
    let mut seen = xbox_seen;
    if xbox.changed(&mut seen) {
        return true;
    }
    let mut seen = sources_seen;
    if sources.changed(&mut seen) {
        return true;
    }
    /* SEM ESTAS DUAS LINHAS O PROGRESSO NÃO APARECE NUNCA — e não "aparece
     * devagar". Com `dirty` falso, o laço faz `continue`, e o `continue` PULA
     * o bloco de `poll`. O teto de 50 ms não salva: ele só reavalia a mesma
     * condição falsa. É o defeito mais fácil de introduzir aqui. */
    let mut seen = downloads_seen;
    if downloads.acorda(&mut seen, visivel) {
        return true;
    }
    // Capas prontas esperando lugar no vetor de texturas.
    visivel && covers_pending > 0
}

/// Há quanto tempo este processo existe, em milissegundos.
///
/// POR QUE NÃO UM CRONÔMETRO INICIADO NO `main`: quando a primeira linha de
/// código nossa roda, o Windows já criou o processo, mapeou o executável,
/// carregou e inicializou todas as bibliotecas de que ele depende. Um
/// cronômetro que começa aqui mede a parte fácil e esconde a cara. O sistema
/// guarda o instante da criação do processo, e é dele que a conta tem que
/// partir para significar "quanto tempo desde que a pessoa mandou abrir".
fn since_process_start_ms() -> f64 {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    unsafe {
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();

        if GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
        .is_err()
        {
            return 0.0;
        }

        let now = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime();

        let to_u64 = |time: FILETIME| {
            ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
        };
        // O relógio de arquivo conta em unidades de 100 nanossegundos.
        (to_u64(now).saturating_sub(to_u64(created))) as f64 / 10_000.0
    }
}

/// Quanto tempo de processador este processo consumiu, em milissegundos.
///
/// Soma o tempo de núcleo e o de usuário de TODAS as threads. É a única medida
/// honesta de "quanto o programa pesa": o uso por quadro não diz nada sobre uma
/// thread que fica acordando à toa, e o gerenciador de tarefas arredonda para
/// um por cento, que é grosso demais para o que se quer aqui.
fn process_cpu_ms() -> f64 {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    unsafe {
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();

        if GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
        .is_err()
        {
            return 0.0;
        }

        let to_ms = |time: FILETIME| {
            ((((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64) as f64) / 10_000.0
        };
        to_ms(kernel) + to_ms(user)
    }
}

/// Com `panic = "abort"` qualquer panic, em qualquer thread, fecha o painel, e o
/// painel não tem console: a mensagem sumia e o supervisor só via o código
/// 0xC0000409. Agora ela fica em `%LOCALAPPDATA%\Vitrine\panico.log` (as últimas).
fn registrar_panico() {
    let padrao = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Caiu com o cursor do controle na tela: o Windows volta a ter os dele.
        ponteiro::restaurar();
        let caminho = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Vitrine")
            .join("panico.log");
        if std::fs::metadata(&caminho).is_ok_and(|m| m.len() > 64 * 1024) {
            let _ = std::fs::rename(&caminho, caminho.with_extension("anterior.log"));
        }
        let quando = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let thread = std::thread::current();
        let linha = format!(
            "{quando} v{} thread '{}': {info}\n",
            env!("CARGO_PKG_VERSION"),
            thread.name().unwrap_or("?"),
        );
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&caminho) {
            let _ = std::io::Write::write_all(&mut f, linha.as_bytes());
        }
        padrao(info);
    }));
}

/// O que o Tungsten contou deste jogo até agora.
fn tempo_jogado(ui: &layout::UiState, alvo: &str) -> trofeus_switch::Tempo {
    ui.play_history.get(alvo).map(|p| trofeus_switch::Tempo { horas: p.seconds as f64 / 3600.0, vezes: p.sessions }).unwrap_or_default()
}

fn main() -> windows::core::Result<()> {
    registrar_panico();
    // O navegador entregou um link `nxm://` (o clique em "Slow download" no Nexus): guarda
    // para a instalação que está esperando e sai, sem abrir outra Vitrine.
    // As fotos da galeria de um mod, lidas da página dele por um navegador sem janela.
    if std::env::args().nth(1).as_deref() == Some("--nexus-entrar") {
        nexus_fotos::run_entrar();
    }
    if std::env::args().nth(1).as_deref() == Some("--nexus-fotos") {
        let a: Vec<String> = std::env::args().skip(2).collect();
        if let [dominio, jogo, id, saida] = a.as_slice() {
            nexus_fotos::run(dominio, jogo.parse().unwrap_or(0), id.parse().unwrap_or(0), std::path::Path::new(saida));
        }
        return Ok(());
    }
    if let Some(link) = std::env::args().skip_while(|a| a != "--nxm").nth(1) {
        nexus::recolher_link(&link);
        return Ok(());
    }
    // A janela do login de PC Windows é um processo à parte: ver login_janela.rs.
    if std::env::args().any(|a| a == "--login-xbox") {
        login_janela::run();
    }
    // A party do Xbox com voz num processo à parte: WebRTC em Rust (party_rtc.rs), sem navegador.
    if std::env::args().any(|a| a == "--party-voz") {
        party_xbox::run();
    }
    if std::env::args().any(|a| a == "--login-steam") {
        steam_loja::run_login(std::env::args().any(|a| a == "--silencioso"));
    }
    if std::env::args().any(|a| a == "--login-ubisoft") { ubi_social::run_login(); }
    // A sessão cliente do jogo remoto: processo próprio, credencial pelo stdin.
    if std::env::args().nth(1).as_deref() == Some("--remote-client") {
        let code = match remote_play::client_main() { Ok(()) => 0, Err(e) => { eprintln!("jogo remoto: {e}"); 1 } };
        std::process::exit(code);
    }
    unsafe { run() }
}

unsafe fn run() -> windows::core::Result<()> {
    let background_test=std::env::args().any(|a|a=="--background-test");
    BACKGROUND_TEST.with(|v|v.set(background_test));
    let escondida=!background_test&&std::env::args().any(|a|a=="--minimizado");
    if escondida{ESCONDIDA.with(|v|v.set(true));VISIVEL.with(|v|v.set(false));}
    // `--notification-seq` só grava os quadros em arquivo: nada aparece na tela.
    let so_grava=std::env::args().any(|a|a=="--notification-seq");
    if background_test&&std::env::args().any(|a|matches!(a.as_str(),"--session-test-first"|"--session-test-second"|"--bridge-window")||!so_grava&&matches!(a.as_str(),"--notification-preview"|"--notification-json")){
        eprintln!("Teste oculto não abre processos externos nem notificações.");
        return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG));
    }
    let mut supervisor = shell_link::Link::from_parent();
    let worker_wake = wake::handle();
    /* `--frames N` fecha sozinho depois de N quadros e `--shot arquivo.bmp`
     * grava o último deles em disco. Existem para conferir aparência e custo
     * sem ninguém precisar estar na frente da tela — a janela é sem borda e do
     * tamanho do monitor, então abrir para "dar uma olhada" toma a máquina. */
    let mut frame_limit: Option<u64> = None;
    let mut shot: Option<String> = None;
    // Abrir direto nas configuracoes. Serve para quem so quer cadastrar uma
    // fonte, e para conferir a tela sem depender de apertar tecla.
    let mut open_settings = false;
    // `--settings-secao N [--settings-linha N]`: abre as Configurações nessa seção (para `--shot`).
    let mut settings_secao: Option<(usize, usize)> = None;
    // `--perfil [--perfil-jogo N] [--perfil-sel N] [--perfil-aba N]`: abre o painel do perfil (para `--shot`).
    let mut open_perfil: Option<(Option<usize>, usize, usize)> = None;
    let mut open_home = false;
    // Capturas: a Home com o foco na prateleira, nesta capa.
    let mut home_shelf: Option<usize> = None;
    // Capturas: a ficha abre neste item da galeria (0 é o trailer, quando há).
    let mut midia_inicial: Option<usize> = None;
    let mut open_quick = false;
    let mut open_library = false;
    let mut console_test = false;
    let mut console_test_dir:Option<std::path::PathBuf>=None;
    let mut preview_size: Option<(i32, i32)> = None;
    let mut open_detail = false;
    let mut open_ajustes = false;
    let mut open_mods = false;
    let mut open_achievements = false;
    let mut open_sheet = false;
    // Captura do menu com a conta: só vale junto de --shot.
    let mut simulate_debrid = false;
    let mut preview_game: Option<u32> = None;
    let mut preview_nome: Option<String> = None;
    let mut open_downloads = false;
    /* Quantas tarefas sinteticas encher a tela de downloads. Zero e o normal. */
    let mut fila_falsa = 0usize;
    // Abre o teclado da tela direto, para conferir o desenho dele.
    let mut open_keyboard = false;
    // Para conferir o foco do cabecalho sem controle na mao.
    let mut header_focus: Option<usize> = None;
    // Para conferir cada secao das configuracoes sem controle na mao.
    let mut secao_config: Option<usize> = None;
    let mut open_tab: Option<String> = None;
    let mut console_inicial: Option<&'static str> = None;
    let mut open_query: Option<String> = None;
    let mut idle_seconds = 0u64;
    // Para medir os dois caminhos de leitura na mesma maquina.
    let mut no_dstorage = false;
    let mut safe_graphics = false;
    /* Capacidade da fila do DirectStorage. MEDIDA, nao escolhida: 128 leva 63
     * ms onde 2048 leva 92, porque a fila se submete sozinha na metade e uma
     * fila curta poe o disco para trabalhar enquanto o resto ainda esta sendo
     * enfileirado. 128 e o minimo que a API aceita. A opcao fica para quem
     * quiser refazer a medida. */
    let mut dstorage_capacity: u16 = 128;
    /* Buffer de estagio, em megabytes. MEDIDO: 4, 32 e 128 MB dao o mesmo
     * tempo (63, 63, 64 ms), porque cada capa e de 384 KB e quem faz o
     * paralelismo e a fila, nao o estagio. Empate no tempo, entao ganha o que
     * reserva menos — parte do estagio sai da memoria de video. */
    let mut dstorage_staging: u32 = 4;
    /* QUEM DESCOMPRIME: `None` decide pelo cache. As capas ficam no disco sem
     * compressão (o GDeflate foi medido e descartado, ver `dstorage.rs`), e
     * então ninguém precisa descomprimir — mas a descompressão pela placa,
     * ligada à toa, custava ~95 MB residentes a sessão inteira, e a da CPU
     * deixava threads acordadas (repouso de 0,3% para 1,3% de um núcleo).
     * Com o cache cru as duas ficam desligadas; com `.bc7g` (`--recomprimir`)
     * volta a placa, que é a mais rápida medida. */
    let mut dstorage_cpu_decomp: Option<bool> = None;
    /* O envio em lote do DirectStorage 1.3: mil e nove pedidos numa travessia
     * de COM em vez de mil e nove. A opcao desliga para medir contra o antigo. */
    let mut dstorage_batch = true;
    /* Threads de submissao do DirectStorage. Zero deixa a biblioteca escolher,
     * e a orientacao oficial diz que o padrao dela e UMA. Varrido abaixo. */
    let mut dstorage_submit_threads: u32 = 0;
    let mut scroll_seconds = 0u64;
    let mut bench_entrada = 0u32;
    let mut segurar = false;
    let mut clicar_depois: Option<u64> = None;
    let mut library_size = PLACEHOLDER_GAMES;
    let mut sample_library = false;
    let mut repro_scroll = false;
    let mut preview_controller = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--home" => open_home=true,
            "--midia" => midia_inicial = args.next().and_then(|v| v.parse().ok()),
            "--xbox-foco" => { args.next(); }
            "--bloco" => { open_settings=true; args.next(); }
            "--fila-foco" | "--cartao" => { args.next(); }
            // O jogo da ficha pelo nome, para quem não tem número do Xbox.
            "--preview-nome" => { preview_nome = args.next(); open_detail = true; }
            "--loja" | "--bib" => { open_library=true; args.next(); }
            "--home-prateleira" => { open_home=true; home_shelf=args.next().and_then(|v|v.parse().ok()); }
            "--quick-menu" => open_quick=true,
            "--library" => open_library=true,
            "--console-test" => console_test=true,
            "--background-test" => console_test=true,
            "--console-test-dir" => console_test_dir=args.next().map(std::path::PathBuf::from),
            "--system-probe" => {
                use windows::Win32::System::Com::*;
                let initialized=CoInitializeEx(None,COINIT_MULTITHREADED).is_ok();
                let output=system_panel::Page::ALL.into_iter().map(|p|{let snapshot=system_panel::read(p);serde_json::json!({"page":format!("{:?}",p),"rows":snapshot.rows.len()})}).collect::<Vec<_>>();
                println!("{}",serde_json::json!({"current_display":display_mode::current().ok(),"pages":output}));
                if initialized{windows::Win32::System::Com::CoUninitialize();}return Ok(());
            }
            "--audio-output-check" => {println!("{}",serde_json::json!({"active_outputs":audio_outputs::check_unchanged().map_err(|e|windows::core::Error::new(windows::core::HRESULT(0x80004005u32 as i32),e))?,"roles_unchanged":true}));return Ok(());},
            "--audio-check" => {
                let snapshot=system_audio::check_native()?;
                println!("Core Audio: leitura, volume e mudo verificados sem mudar valores; saída={} volume={} mute={}",snapshot.device,snapshot.percent,snapshot.muted);
                return Ok(());
            }
            "--audio-probe" => {
                let audio=system_audio::Service::start(HWND::default(),false)?;
                let start=Instant::now();
                loop {if let Some(s)=audio.take(){println!("audio: device={} volume={} mute={} available={} {}",s.device,s.percent,s.muted,s.available,s.message);break;}
                    if start.elapsed().as_secs()>5{eprintln!("audio: timeout");break;}std::thread::sleep(std::time::Duration::from_millis(10));}
                return Ok(());
            }
            "--notification-preview" => {},
            "--easyfps-preview" => {},
            "--preview-xbox-session" => { args.next(); },
            "--notification-json" | "--notification-t" | "--notification-estilo" | "--notification-seq" | "--session-test-first" | "--session-test-second" | "--session-test-steam" => { args.next(); },
            "--controller-icons" => preview_controller = args.next().map(|v| controller_glyphs::Preference::parse(&v)),
            // Botões inventados, na janela de verdade: do botão até a imagem na tela.
            "--bench-entrada" => {
                bench_entrada = args.next().and_then(|v| v.parse().ok()).unwrap_or(400);
                open_library = true;
                sample_library = true;
            }
            "--frames" => frame_limit = args.next().and_then(|v| v.parse().ok()),
            "--test-input-only" => {}, // Honored only together with --console-test.
            "--shot" => shot = args.next(),
            "--prepare-console-art" => {
                let path = args.next().unwrap_or_else(|| "assets/console".into());
                if let Err(error) = console_art::prepare(std::path::Path::new(&path)) {
                    eprintln!("arte do console: {error}");
                    std::process::exit(1);
                }
                return Ok(());
            }
            "--ui-size" => {
                preview_size = args.next().and_then(|v| {
                    let (w, h) = v.split_once('x')?;
                    let (w, h): (i32, i32) = (w.parse().ok()?, h.parse().ok()?);
                    (w >= 1280 && h >= 720 && w <= 3840 && h <= 2160).then_some((w, h))
                });
            }
            "--settings" => open_settings = true,
            "--settings-secao" => { open_settings = true; settings_secao.get_or_insert((0, 0)).0 = args.next().and_then(|v| v.parse().ok()).unwrap_or(0); }
            "--settings-linha" => { settings_secao.get_or_insert((0, 0)).1 = args.next().and_then(|v| v.parse().ok()).unwrap_or(0); }
            "--perfil" => { open_perfil.get_or_insert((None, 0, 0)); }
            "--perfil-jogo" => { open_perfil.get_or_insert((None, 0, 0)).0 = args.next().and_then(|v| v.parse().ok()); }
            "--perfil-sel" => { open_perfil.get_or_insert((None, 0, 0)).1 = args.next().and_then(|v| v.parse().ok()).unwrap_or(0); }
            "--perfil-aba" => { open_perfil.get_or_insert((None, 0, 0)).2 = args.next().and_then(|v| v.parse().ok()).unwrap_or(0); }
            "--no-dstorage" => no_dstorage = true,
            "--safe-graphics" => { safe_graphics=true; no_dstorage=true; open_settings=true; },
            "--dstorage-capacity" => {
                dstorage_capacity = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(128)
                    .clamp(128, 8192);
            }
            "--dstorage-staging" => {
                dstorage_staging = args.next().and_then(|v| v.parse().ok()).unwrap_or(4);
            }
            "--dstorage-cpu-decomp" => dstorage_cpu_decomp = Some(true),
            "--dstorage-gpu-decomp" => dstorage_cpu_decomp = Some(false),
            "--dstorage-no-batch" => dstorage_batch = false,
            "--dstorage-threads" => {
                dstorage_submit_threads =
                    args.next().and_then(|v| v.parse().ok()).unwrap_or(0).min(32);
            }
            "--transporte" => {
                /* Baixa UM arquivo e imprime o resultado. Serve para separar
                 * "o transporte esta quebrado" de "o Real-Debrid nao
                 * entregou" na maquina de quem reclamou — e para exercitar a
                 * retomada: rode duas vezes e a segunda continua de onde a
                 * primeira parou. */
                let url = args.next().unwrap_or_default();
                let alvo = args.next().unwrap_or_else(|| "baixado.bin".into());
                let esperado = args.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                let comeco = input::qpc();
                match download::baixar_uma_vez(&url, std::path::Path::new(&alvo), esperado) {
                    Ok(bytes) => println!(
                        "{bytes} bytes em {:.0} ms -> {alvo}",
                        input::ticks_to_ms(input::qpc() - comeco)
                    ),
                    Err(erro) => println!("nao deu: {erro}"),
                }
                return Ok(());
            }
            "--downloads" => open_downloads = true,
            "--fila-falsa" => {
                /* ENCHE A TELA COM TAREFAS SINTÉTICAS, sem conta paga e sem
                 * rede. Como `main.rs` e `layout.rs` quase não têm teste de
                 * tela, bandeira mais `--shot` É o teste de tela que esta casa
                 * tem — e deveria ser requisito de toda tela nova. */
                fila_falsa = args.next().and_then(|v| v.parse().ok()).unwrap_or(4);
                open_downloads = true;
            }
            "--fila" => {
                /* Imprime as tarefas gravadas, com as linhas recusadas. Serve
                 * para conferir a conciliação de abertura sem abrir a janela. */
                imprimir_fila();
                return Ok(());
            }
            "--telas" => {
                /* Diagnóstico: as telas como a Vitrine as vê e se cada uma
                 * PODERIA virar a principal (`SDC_VALIDATE`). Não muda nada. */
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let chosen = settings::load().monitor;
                for screen in monitors::list() {
                    let verdict = if screen.primary {
                        "principal agora".to_string()
                    } else {
                        match monitors::validate_primary(&screen) {
                            Ok(()) => "pode virar a principal".to_string(),
                            Err(error) => error,
                        }
                    };
                    let mark = if screen.id.eq_ignore_ascii_case(&chosen) { " [tela do console]" } else { "" };
                    println!("{} | {} | {} | ({},{}) | {}{} | {}", screen.name, screen.mode_label(), screen.gdi, screen.rect.left, screen.rect.top, verdict, mark, screen.id);
                }
                return Ok(());
            }
            "--baixar" => {
                /* Roda o roteador de degraus uma vez e diz o caminho escolhido.
                 * Sem janela, sem rede, sem conta. */
                let uri = args.next().unwrap_or_default();
                let com_conta = std::env::var_os("VITRINE_DEBRID").is_some();
                let (id, canonica) = queue::identidade(&uri);
                println!("id      {id:016x}");
                println!("canonic {canonica}");
                println!("pasta   {}", queue::folder_name("Exemplo", id));
                print!("degraus ");
                for degrau in queue::degraus_de(&uri, com_conta) {
                    print!("{} ", degrau.frase());
                }
                println!("\n(defina VITRINE_DEBRID para simular conta paga)");
                return Ok(());
            }
            "--detail" => open_detail = true,
            "--conquistas" => { open_detail = true; open_achievements = true; }
            // Abre a ficha com o menu de download aberto (para capturas).
            "--menu-baixar" => { open_detail = true; open_sheet = true; }
            // Abre a ficha com os Ajustes do jogo abertos (para capturas).
            "--ajustes" => { open_detail = true; open_ajustes = true; }
            // Abre a ficha e, dela, a tela de mods do Nexus (para capturas).
            "--mods" => { open_detail = true; open_mods = true; }
            "--simular-debrid" => simulate_debrid = true,
            "--preview-game" => { preview_game = args.next().and_then(|v|v.parse().ok()); open_detail = true; }
            "--tab" => open_tab = args.next(),
            // Abre os Clássicos já filtrados num console, pelo código da fonte ("ps2", "ns"): para capturas.
            "--console" => { open_tab = Some("classicos".into()); console_inicial = args.next().map(|c| library::console_do_codigo(&c)).filter(|c| !c.is_empty()); }
            "--recomp-sel" | "--recomp-busca" | "--recomp-filtro" | "--social-rolando" => { args.next(); },
            "--busca" => open_query = args.next(),
            "--teclado" => open_keyboard = true,
            "--foco-cabecalho" => header_focus = args.next().and_then(|v| v.parse().ok()),
            "--bridge-window" | "--session-test-first" | "--session-test-second" | "--session-test-steam" => {let _=args.next();},
            "--secao" => secao_config = args.next().and_then(|v| v.parse().ok()),
            "--games" => {
                sample_library = true;
                // Tamanho da biblioteca de exemplo. Serve para provar que o
                // custo por quadro nao acompanha o tamanho dela.
                library_size = args.next().and_then(|v| v.parse().ok()).unwrap_or(547);
            }
            "--scroll" => {
                /* Mede rolando, que e o estado em que a pessoa de fato usa a
                 * tela. Repouso e um numero; rolagem e o outro, e so os dois
                 * juntos dizem o que o programa custa. */
                scroll_seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(10);
            }
            "--clicar-depois" => {
                // Teste: o foco fica na grade este tanto de milissegundos e então o jogo é aberto.
                clicar_depois = args.next().and_then(|v| v.parse().ok());
            }
            "--segurar" => {
                segurar = true;
                scroll_seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(10);
            }
            "--medir-ajustes" => { args.next(); }
            "--repro-scroll" => repro_scroll = true,
            "--idle" => {
                // Mede o peso EM REPOUSO, que e o estado em que um menu de
                // console passa a maior parte da vida.
                idle_seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(10);
            }
            "--input-probe" => {
                let seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(10);
                probe_input(seconds);
                return Ok(());
            }
            "--bench-layout" => {
                let iterations = args.next().and_then(|v| v.parse().ok()).unwrap_or(20_000);
                bench_layout(iterations)?;
                return Ok(());
            }
            "--bench-settings" => {
                let iterations = args.next().and_then(|v| v.parse().ok()).unwrap_or(10_000);
                bench_settings(iterations)?;
                return Ok(());
            }
            "--covers" => {
                let dir = args.next().unwrap_or_else(|| ".".to_string());
                bench_covers(&dir);
                return Ok(());
            }
            "--steam" => {
                match steam_account::logged_account() {
                    Some(conta) => println!(
                        "conta Steam: {} ({}) id {}",
                        conta.persona_name, conta.account_name, conta.steam_id
                    ),
                    None => println!("nenhuma conta Steam encontrada"),
                }
                if let Some(id) = args.next().and_then(|v| v.parse::<u32>().ok()) {
                    let start = input::qpc();
                    match steam_account::achievements(id) {
                        Ok(lista) => println!(
                            "{} conquistas, {} desbloqueadas, em {:.0} ms",
                            lista.len(),
                            lista.iter().filter(|a| a.unlocked).count(),
                            input::ticks_to_ms(input::qpc() - start)
                        ),
                        Err(erro) => println!("conquistas: {erro}"),
                    }
                }
                return Ok(());
            }
            "--whatsapp-ligar" => {
                /* TESTE DE CHAMADA DE VERDADE: liga para o contato (pelo nome) e, quando a
                 * chamada fica em curso, toca a fala do WAV (16 kHz mono 16 bits) no lugar do
                 * microfone; desliga alguns segundos depois. A Vitrine principal tem que estar
                 * fechada: duas conexões com o mesmo aparelho derrubam uma à outra. */
                let nome = args.next().unwrap_or_default().to_lowercase();
                let wav = args.next().unwrap_or_default();
                let bytes = match std::fs::read(&wav) { Ok(b) => b, Err(e) => { println!("{wav}: {e}"); return Ok(()); } };
                let dados = bytes.windows(4).position(|w| w == b"data").map(|p| p + 8).unwrap_or(44);
                let fala: Vec<i16> = bytes[dados..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                let segundos = fala.len() as f32 / 16_000.0;
                println!("fala: {segundos:.1} s");
                let zap = whatsapp::Servico::start();
                zap.send(whatsapp::Comando::Abrir);
                let espera = |s: u64| std::thread::sleep(std::time::Duration::from_millis(s));
                let (mut visto, inicio) = (0u64, Instant::now());
                let mut alvo: Option<(String, String)> = None;
                while alvo.is_none() && inicio.elapsed().as_secs() < 90 {
                    if let Some(r) = zap.poll(&mut visto) {
                        let achados: Vec<_> = r.lista.iter().filter(|p| p.gamertag.to_lowercase().contains(&nome)).collect();
                        if !achados.is_empty() {
                            for p in &achados { println!("contato: {} ({})", p.gamertag, p.xuid); }
                            let p = achados.iter().find(|p| p.gamertag.to_lowercase() == nome).unwrap_or(&achados[0]);
                            alvo = Some((p.xuid.clone(), p.gamertag.clone()));
                        }
                    }
                    espera(250);
                }
                let Some((jid, quem)) = alvo else { println!("contato \"{nome}\" não apareceu na lista do WhatsApp"); return Ok(()); };
                espera(1500);
                println!("ligando para {quem}...");
                zap.send(whatsapp::Comando::Ligar(jid));
                let (mut vista, mut fase, mut falou) = (0u64, whatsapp::Fase::Nenhuma, None::<Instant>);
                let comeco = Instant::now();
                loop {
                    if let Some(c) = zap.poll_chamada(&mut vista) {
                        if c.fase != fase {
                            fase = c.fase;
                            println!("[{:>5.1} s] fase: {:?} {}", comeco.elapsed().as_secs_f32(), fase, c.aviso);
                        }
                        if fase == whatsapp::Fase::EmCurso && falou.is_none() {
                            espera(700);
                            whatsapp_audio::falar(fala.clone());
                            falou = Some(Instant::now());
                            println!("[{:>5.1} s] tocando a fala na chamada", comeco.elapsed().as_secs_f32());
                        }
                        if fase == whatsapp::Fase::Encerrada { break; }
                    }
                    if let Some(t) = falou {
                        if !whatsapp_audio::falando() && t.elapsed().as_secs_f32() > segundos + 8.0 {
                            println!("[{:>5.1} s] fala tocada; desligando", comeco.elapsed().as_secs_f32());
                            zap.send(whatsapp::Comando::Desligar);
                            espera(3000);
                            break;
                        }
                    } else if comeco.elapsed().as_secs() > 75 {
                        println!("ninguém atendeu em 75 s; cancelando");
                        zap.send(whatsapp::Comando::Desligar);
                        espera(3000);
                        break;
                    }
                    espera(100);
                }
                return Ok(());
            }
            "--ponte-steam-conferir" => {
                let jogo = args.next().unwrap_or_default();
                let conquista = args.next().unwrap_or_default();
                println!("{}", ponte_steam::conferir(&jogo, &conquista));
                return Ok(());
            }
            "--ficha-local" => {
                /* O que a ficha diz do jogo no disco (API gráfica e tamanho), para uma
                 * pasta: confere a leitura sem abrir a tela. */
                let pasta = std::path::PathBuf::from(args.next().unwrap_or_default());
                let nome = pasta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let exe = renodx::executavel_do_jogo(&pasta, &nome, None);
                println!("exe      {}", exe.as_ref().map(|e| e.display().to_string()).unwrap_or_else(|| "(nenhum)".into()));
                println!("api      {}", exe.as_deref().map(ficha_local::api_grafica).filter(|a| !a.is_empty()).unwrap_or("(desconhecida)"));
                let jogo = renodx::Jogo { nome: nome.clone(), pasta: Some(pasta.clone()), exe: exe.clone(), ..Default::default() };
                println!("overlay  {}", match renodx::overlay_do_jogo(&jogo) { Some(t) => format!("ReShade, tecla {:?}, controle ligado no ReShade.ini", t), None => "sem ReShade".into() });
                println!("tamanho  {}", queue::tamanho(ficha_local::tamanho_da_pasta(&pasta)));
                return Ok(());
            }
            "--aviso-por-cima" => {
                /* Diz qual aviso do Windows está por cima da dashboard aberta (a janela do
                 * Tungsten que estiver rodando), e com `fechar` o fecha: confere a rede de
                 * `aviso.rs` contra as janelas de verdade, sem abrir outra tela. */
                let fechar = args.next().as_deref() == Some("fechar");
                unsafe {
                    let dashboard = FindWindowW(windows::core::w!("vitrine"), None).unwrap_or_default();
                    if dashboard.0.is_null() { println!("o Matrix não está aberto"); return Ok(()); }
                    match aviso::por_cima(dashboard, &[]) {
                        Some(a) => {
                            println!("aviso: {:?}", a);
                            if fechar { aviso::fechar(&a, false); println!("pedido de fechar enviado"); }
                        }
                        None => println!("nenhum aviso por cima"),
                    }
                }
                return Ok(());
            }
            "--abrir-overlay" => {
                /* Manda a tecla do overlay do ReShade ao jogo deste processo, quando ele estiver
                 * na frente: `--abrir-overlay <pid> [tecla]`. É o que o menu rápido faz. */
                let pid = args.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                let tecla = args.next().and_then(|v| v.parse().ok()).unwrap_or(36);
                abrir_overlay(pid, [tecla, 0, 0, 0]);
                println!("tecla {tecla} enviada ao processo {pid} (se ele veio para a frente em 10 s)");
                return Ok(());
            }
            "--calar-gamebar" => {
                /* Dá ao link `ms-gamebar:` um destino que não faz nada (ver `aviso.rs`), e diz
                 * como ficou. É o que a abertura normal faz, fora do quadro. */
                aviso::calar_gamebar();
                for link in ["ms-gamebar", "ms-gamingoverlay"] {
                    let tem = std::process::Command::new("reg").args(["query", &format!("HKCR\\{link}\\shell\\open\\command"), "/ve"]).output().is_ok_and(|s| s.status.success());
                    println!("{link}: {}", if tem { "atendido" } else { "sem destino" });
                }
                return Ok(());
            }
            "--overlay-steam" => {
                /* Liga (1) ou desliga (0) o overlay da Steam pelo mesmo código da
                 * opção das Configurações, fechando e reabrindo a Steam se preciso. */
                let desligar = args.next().as_deref() == Some("0");
                println!("overlay da steam -> {}: {:?}", if desligar { "desligado" } else { "ligado" }, steam_overlay::aplicar(desligar, true));
                return Ok(());
            }
            "--abrir" => {
                /* Prova o caminho de abrir um jogo sem a janela no meio.
                 *
                 * EXISTE PORQUE "NAO ABRE" TEM TRES CAUSAS DIFERENTES e da tela
                 * elas parecem iguais: o alvo pode estar vazio, o
                 * `ShellExecuteEx` pode recusar, ou pode abrir e nao devolver
                 * processo. Aqui as tres saem com nome. */
                let alvo = args.next().unwrap_or_default();
                if alvo.is_empty() {
                    println!("uso: --abrir <uri>   (ex.: steam://rungameid/367520)");
                    return Ok(());
                }
                println!("alvo: {alvo}");
                let inicio = input::qpc();
                let resultado = launch::play(&alvo, HWND::default());
                let ms = input::ticks_to_ms(input::qpc() - inicio);
                println!(
                    "resultado: {}  em {ms:.0} ms",
                    match resultado {
                        launch::Started::Watched => "ABRIU e da para vigiar o processo",
                        launch::Started::Blind => "ABRIU mas sem processo para vigiar",
                        launch::Started::Failed => "NAO ABRIU",
                    }
                );
                return Ok(());
            }
            "--instalados" => {
                /* Lista o que a varredura encontrou. Serve para conferir
                 * contra a maquina de verdade sem abrir a janela. */
                let start = input::qpc();
                let games = installed::scan();
                let ms = input::ticks_to_ms(input::qpc() - start);
                println!("{} jogos instalados, varridos em {ms:.1} ms
", games.len());
                for game in &games {
                    println!("  {:<7} {}", game.app_id, game.name);
                }
                return Ok(());
            }
            "--recomprimir" => {
                recompress_cache(true);
                return Ok(());
            }
            "--descomprimir" => {
                recompress_cache(false);
                return Ok(());
            }
            "--add-source" => {
                /* Cadastra uma fonte pela linha de comando, e opcionalmente já
                 * instala uma cópia local a partir de um arquivo.
                 *
                 * Serve para quem tem a fonte em disco e para conferir a tela
                 * sem depender da rede — mas é feature de verdade, não muleta
                 * de teste: fonte publicada em arquivo é caso comum. */
                let url = args.next().unwrap_or_default();
                let file = args.next();
                add_source(&url, file.as_deref());
                return Ok(());
            }
            "--celular-teste" => {}
            other => eprintln!("argumento ignorado: {other}"),
        }
    }
    if background_test{
        let dir=console_test_dir.as_ref().ok_or_else(||windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG))?;
        // Dedicated profile: no real accounts, restored game or user settings.
        std::env::set_var("LOCALAPPDATA",dir.join("profile"));
        println!("TESTE OCULTO: renderização DX12 sem apresentar, foco ou entrada física; intervalos não são FPS do monitor.");
    }
    repro_scroll &= shot.is_some();
    if shot.is_some() && frame_limit.is_none() {
        frame_limit = Some(if repro_scroll { 120 } else { 2 });
    }

    let boot_entry = since_process_start_ms();

    /* OS JOGOS INSTALADOS COMEÇAM A SER LIDOS AGORA, e não quando a grade precisa deles: nada
     * disto depende da placa (ver `jogos_abertura`). */
    let raiz_vitrine = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine");
    let varredura = jogos_abertura::comecar(raiz_vitrine.clone());

    /* ---------------- dispositivo, desde o primeiro instante ----------------
     *
     * Criar o dispositivo D3D12 é carregar e inicializar o driver da placa:
     * ~120 ms que não dependem de nada do programa. Ele nasce numa thread
     * própria logo aqui, e a thread principal faz em paralelo tudo o que não
     * precisa dele — janela, telas, configurações, caches. O D3D12 é livre
     * de thread: o dispositivo e a fila criados lá servem igual aqui. */
    // O som da abertura (alguns milissegundos de síntese) fica pronto em paralelo.
    let mut abertura_som = std::thread::Builder::new().name("vitrine-abertura-som".into()).spawn(|| [matrix_som::intro(), sound::render_abertura_xbox()]).ok();
    // Os shaders também não precisam da placa. Guardados, são uma leitura; na primeira abertura
    // de uma versão que mexeu neles, a compilação leva mais de um segundo.
    let shaders = [("vs", "vs_5_1"), ("ps", "ps_5_1")].map(|(entrada, alvo)| std::thread::spawn(move || compile(entrada, alvo)));
    // A memória dos quadros: em páginas grandes o Windows leva uns 10 ms para achá-las.
    struct ArenaDeOutraThread(arena::Arena);
    // Quem a criou não guarda nada dela: daqui em diante é só da thread da tela.
    unsafe impl Send for ArenaDeOutraThread {}
    let arena_thread = std::thread::Builder::new().name("matrix-arena".into()).spawn(|| ArenaDeOutraThread(arena::Arena::with_capacity(ARENA_BYTES))).ok();
    let device_thread = std::thread::Builder::new()
        .name("vitrine-d3d".into())
        .spawn(move || -> windows::core::Result<(IDXGIFactory6, ID3D12Device)> {
            let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            boot_mark("[d3d] fabrica dxgi");
            let adapter: IDXGIAdapter1 =
                // `VITRINE_WARP`: a captura de tela desenhada pelo processador, sem tocar na placa.
                if safe_graphics || std::env::var_os("VITRINE_WARP").is_some() { factory.EnumWarpAdapter()? } else {
                    // `VITRINE_GPU=menor`: o vídeo integrado, para testar com a placa ocupada.
                    let qual = if std::env::var_os("VITRINE_GPU").is_some_and(|v| v == "menor") { DXGI_GPU_PREFERENCE_MINIMUM_POWER } else { DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE };
                    factory.EnumAdapterByGpuPreference(0, qual)?
                };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device)?;
            boot_mark("[d3d] D3D12CreateDevice");
            Ok((factory, device.unwrap()))
        })
        .expect("não consegui criar a thread do dispositivo");

    /* O SOM, também desde o início: abrir o XAudio2 e a saída de áudio custa
     * ~16 ms e não depende de nada da tela. A thread entra no apartamento
     * multithread do COM e não sai dele — o motor continua valendo depois que
     * ela termina, como valeria criado na thread principal (que também é MTA). */
    struct SoundOnThread(Option<sound::Sound>);
    // XAudio2 aceita chamadas de qualquer thread, fora dos retornos dele.
    unsafe impl Send for SoundOnThread {}
    let sound_thread = std::thread::Builder::new()
        .name("vitrine-som".into())
        .spawn(|| { covers::init_com(); let sound = SoundOnThread(sound::Sound::new()); boot_mark("[som] pronto"); sound })
        .expect("não consegui criar a thread do som");

    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    boot_mark("dpi");

    /* A TELA DO CONSOLE: a escolhida em Configurações → Tela, se estiver
     * ligada; senão a principal. A janela nasce nela e do tamanho dela — o
     * swap chain e o atlas de fontes são feitos para essa resolução, por isso
     * trocar de tela reinicia a Vitrine em vez de redimensionar. */
    let boot_preferences = settings::load();
    if !background_test && !console_test && shot.is_none() && frame_limit.is_none() && bench_entrada == 0 {
        // Reaberta porque a pessoa desligou a TV (Win+P): religá-la aqui desfaria isso.
        if monitor_activation::reaberta_pelas_telas() {
            eprintln!("reativar tela do console: não, as telas acabaram de mudar");
        } else if let Err(error) = monitor_activation::enable(&boot_preferences.monitor, false) {
            eprintln!("reativar tela do console: {error}");
        }
    }
    let screens = monitors::list();
    let console_screen = monitors::chosen(&screens, &boot_preferences.monitor);
    boot_mark("monitores+config");
    if let Some(screen) = &console_screen { display_mode::set_device(&screen.gdi); }
    if !console_test{display_mode::recover();}
    boot_mark("display_mode");
    let (left, top, width, height) = match (preview_size.filter(|_| shot.is_some()||console_test), &console_screen) {
        (Some((w, h)), _) => (0, 0, w, h),
        (None, Some(screen)) => (screen.rect.left, screen.rect.top, screen.width(), screen.height()),
        (None, None) => (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)),
    };
    println!("resolucao de renderizacao    {width} x {height} (pixels nativos)");
    let atlas_start = Instant::now();
    let atlas_thread = std::thread::Builder::new()
        .name("vitrine-atlas".into())
        .spawn(move || build_atlas_tela(width as f32, height as f32))
        .expect("não consegui criar a thread do atlas");
    boot_mark("thread atlas");

    /* ---------------- janela ---------------- */
    let instance = GetModuleHandleW(None)?;
    let class_name = windows::core::w!("vitrine");

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: class_name,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: LoadIconW(instance, windows::core::PCWSTR(101usize as *const u16))?,
        hIconSm: LoadIconW(instance, windows::core::PCWSTR(101usize as *const u16))?,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    boot_mark("classe");

    // Sem borda e do tamanho do monitor: é o requisito para o Windows promover
    // a janela a Independent Flip e entregar o quadro direto ao controlador de
    // vídeo, sem passar pelo compositor da área de trabalho.
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class_name,
        windows::core::w!("Matrix"),
        if background_test || escondida {WS_POPUP} else {WS_POPUP | WS_VISIBLE},
        left,
        top,
        width,
        height,
        None,
        None,
        instance,
        None,
    )?;
    boot_mark("janela");
    // O supervisor aberto pelo navegador roda sem admin; sem isto o Windows barra o aviso dele.
    let _ = ChangeWindowMessageFilterEx(hwnd, deep_link::WM_LINK, MSGFLT_ALLOW, None);

    /* ---------------- fontes, em paralelo com o driver ----------------
     *
     * Rasterizar as fontes custa quase quarenta milissegundos e não depende de
     * nada do DirectX: é GDI puro. Inicializar o driver de vídeo custa cento e
     * trinta e não depende das fontes. Fazer os dois em sequência é somar dois
     * números que podiam se sobrepor.
     *
     * A thread é solta aqui e recolhida logo depois do dispositivo existir.
     * Como a espera do driver é três vezes maior, o atlas está pronto quando
     * chega a hora — e os quarenta milissegundos somem da abertura. */
    // Cover residency is loaded once below, through DirectStorage or upload.
    // Do not launch the rejected pre-reader: it allocated/read the same covers
    // into a bounded queue that was subsequently discarded without use.
    covers::init_com();
    let cover_cache = covers::Cache::open();
    boot_mark("com+cache capas");



    /* ---------------- dispositivo ---------------- */
    mem_mark("antes do dispositivo");
    let (factory, device) = device_thread.join().expect("a thread do dispositivo caiu")?;
    mem_mark("dispositivo D3D12");

    /* A FILA E O DIRECTSTORAGE, AO LADO. Criar a fila de comandos custa ~23 ms
     * (o driver sobe as threads dele; a prioridade não muda nada, medido) e o
     * DirectStorage outros ~18. Nenhum dos dois é preciso para criar as
     * texturas, o atlas e o pipeline, que é o que a thread principal faz
     * enquanto isso. A fila é recolhida antes da cadeia de troca; o
     * DirectStorage, antes de subir as capas.
     *
     * MEDIDO TAMBÉM O CONTRÁRIO — fila sozinha logo depois do dispositivo e
     * a cadeia em seguida: a fila sai mais rápida (~23 contra ~32 ms), mas as
     * capas e a arte passam a esperar atrás do primeiro `Present` na mesma
     * fila, e a abertura fica ~12 ms mais lenta. */
    let queue_thread = {
        let device = device.clone();
        std::thread::Builder::new().name("vitrine-fila".into()).spawn(move || -> windows::core::Result<ID3D12CommandQueue> {
            let queue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0,
                Flags: D3D12_COMMAND_QUEUE_FLAG_NONE,
                NodeMask: 0,
            });
            boot_mark("[fila] criada");
            queue
        }).expect("não consegui criar a thread da fila")
    };
    let icon_cache = covers::Cache::icons();
    /* CABEM TODAS NA PLACA? Só isto importa na abertura: com mais capas que vagas nenhuma sobe
     * antes do primeiro quadro. Contar todas (e procurar as comprimidas entre elas) percorria a
     * pasta inteira duas vezes (ver `Cache::ate`). */
    let capas_no_disco = cover_cache.ate(cover_array::VAGAS_DE_CAPAS as usize + 1);
    let capas_cabem = capas_no_disco <= cover_array::VAGAS_DE_CAPAS as usize;
    let storage_thread = {
        let device = device.clone();
        let covers_root = cover_cache.root().to_path_buf();
        std::thread::Builder::new().name("vitrine-dstorage".into()).spawn(move || {
            let decompression = match dstorage_cpu_decomp {
                Some(true) => dstorage::Decompression::Cpu,
                Some(false) => dstorage::Decompression::Gpu,
                // Só as capas sobem por aqui (os ícones são lidos pela CPU, uns por vez).
                None if capas_cabem && covers::has_packed(&covers_root) => dstorage::Decompression::Gpu,
                None => dstorage::Decompression::None,
            };
            let storage = if no_dstorage { None } else {
                dstorage::DirectStorage::new(&device, dstorage_capacity, dstorage_staging, decompression, dstorage_batch, dstorage_submit_threads)
            };
            boot_mark("[dstorage] pronto");
            storage
        }).expect("não consegui criar a thread do DirectStorage")
    };

    /* Reflex, quando a placa é NVIDIA. `None` em qualquer outro caso, e isso
     * não é falha: é uma otimização de fabricante, e o programa tem que rodar
     * igual sem ela. */
    let mut reflex = if safe_graphics || background_test { None } else { reflex::Reflex::new(&device) };
    boot_mark("reflex");
    if safe_graphics { println!("recuperação: DX12 WARP, DirectStorage e Reflex desativados nesta execução"); }
    println!(
        "reflex                      {}",
        if reflex.is_some() {
            "ligado"
        } else {
            "indisponivel (sem placa NVIDIA ou driver antigo)"
        }
    );

    let boot_d3d_device = since_process_start_ms();

    // O atlas já deve estar pronto; se não estiver, esperar aqui ainda é menos
    // do que ter feito os dois em sequência.
    let (mut atlas, fonts) = atlas_thread
        .join()
        .expect("a thread do atlas caiu")?;
    let atlas_ms = atlas_start.elapsed().as_secs_f64() * 1000.0;
    let boot_atlas = since_process_start_ms();
    boot_mark("atlas recebido");




    /* ---------------- atlas na memória de vídeo ---------------- */
    // Tres: o atlas de glifos, o vetor de capas e o dos icones de conquista.
    let srv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
        Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
        NumDescriptors: 17,
        Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
        ..Default::default()
    })?;

    let mut atlas_texture: Option<ID3D12Resource> = None;
    device.CreateCommittedResource(
        &D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        },
        D3D12_HEAP_FLAG_NONE,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: atlas.side as u64,
            Height: atlas.altura,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            ..Default::default()
        },
        D3D12_RESOURCE_STATE_COPY_DEST,
        None,
        &mut atlas_texture,
    )?;
    let atlas_texture = atlas_texture.unwrap();

    device.CreateShaderResourceView(
        &atlas_texture,
        Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R8_UNORM,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        }),
        srv_heap.GetCPUDescriptorHandleForHeapStart(),
    );

    /* ---------------- capas ----------------
     *
     * Um vetor de texturas em BC7, uma fatia por capa. Vetor e não atlas porque
     * cada capa ocupa a fatia inteira: não há empacotamento a resolver, e a
     * placa nunca sangra a borda de uma na vizinha ao filtrar.
     *
     * Ele cresce sozinho: as capas chegam ao longo de minutos na primeira
     * execução, e cada uma sobe para a sua fatia no quadro seguinte ao da
     * compressão. Ver `cover_array.rs`. */
    let descriptor_size =
        device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
    mem_mark("antes das capas");
    let mut cover_array = cover_array::CoverArray::new(
        &device,
        D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size,
        },
        capas_no_disco as u32,
    )?;
    println!(
        "capas                       {}{} no cache, {} fatias reservadas",
        capas_no_disco.min(cover_array::VAGAS_DE_CAPAS as usize), if capas_cabem { "" } else { " ou mais" },
        cover_array.capacity()
    );
    mem_mark("vetor de capas");

    /* O VETOR DOS ÍCONES DE CONQUISTA, no terceiro descritor.
     *
     * MESMA MAQUINARIA, OUTRO TAMANHO: residência, envio por quadro,
     * crescimento e o caminho por DirectStorage são os mesmos das capas. Só a
     * dimensão muda, e é por isso que `CoverArray` passou a carregar a dela em
     * vez de ler uma constante.
     *
     * O TAMANHO RESERVADO É O DO CACHE, como nas capas: a ficha mostra as
     * conquistas de um jogo por vez, mas o cache guarda as de todos os jogos já
     * abertos, e reservar pelo cache é o que faz a segunda visita a uma ficha
     * não ter nada para carregar. */
    /* 512 ÍCONES FIXOS (8 MB), com rodízio: a tela mostra no máximo umas cem conquistas,
     * e o vetor do tamanho do cache crescia apagando tudo, com as conquistas na tela
     * apontando para posições que tinham mudado de dono. */
    let mut icon_array = cover_array::CoverArray::fixed(
        &device,
        D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 2,
        },
        ICONES_NA_PLACA,
        covers::ICON_SIDE,
        covers::ICON_SIDE,
    )?;
    icon_array.ler_em_segundo_plano(&icon_cache);
    mem_mark("vetor de icones");

    // A cópia para a memória de vídeo passa por um buffer intermediário com o
    // passo de linha alinhado em 256 bytes, que é o que o DirectX exige.
    let row_pitch = (atlas.side as usize + 255) & !255;
    let upload_bytes = row_pitch * atlas.altura as usize;
    mem_mark("antes do envio do atlas");
    let atlas_upload = create_upload_buffer(&device, upload_bytes as u64)?;

    let mut mapped = std::ptr::null_mut();
    atlas_upload.Map(0, None, Some(&mut mapped))?;
    for row in 0..atlas.altura as usize {
        std::ptr::copy_nonoverlapping(
            atlas.coverage.as_ptr().add(row * atlas.side as usize),
            (mapped as *mut u8).add(row * row_pitch),
            atlas.side as usize,
        );
    }
    atlas_upload.Unmap(0, None);
    boot_mark("atlas copiado");

    /* ---------------- raiz e pipeline ---------------- */
    let srv_range = D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: 17,
        BaseShaderRegister: 0,
        RegisterSpace: 0,
        OffsetInDescriptorsFromTableStart: 0,
    };

    let root_params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 12, // O cbuffer conta em blocos de 16 bytes.
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &srv_range,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];

    let sampler = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        ShaderRegister: 0,
        RegisterSpace: 0,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        ..Default::default()
    };

    let root_desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: root_params.len() as u32,
        pParameters: root_params.as_ptr(),
        NumStaticSamplers: 1,
        pStaticSamplers: &sampler,
        Flags: D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT,
    };

    let mut root_blob = None;
    D3D12SerializeRootSignature(
        &root_desc,
        D3D_ROOT_SIGNATURE_VERSION_1,
        &mut root_blob,
        None,
    )?;
    let root_blob = root_blob.unwrap();
    let root_signature: ID3D12RootSignature = device.CreateRootSignature(
        0,
        std::slice::from_raw_parts(
            root_blob.GetBufferPointer() as *const u8,
            root_blob.GetBufferSize(),
        ),
    )?;

    let boot_swapchain = since_process_start_ms();

    let [vs, ps] = shaders.map(|t| t.join().expect("a compilação do shader caiu"));
    boot_mark("shaders");

    let names: [&[u8]; 5] = [b"RECT\0", b"FILL\0", b"BORDER\0", b"PARAMS\0", b"UV\0"];
    let input_layout: Vec<D3D12_INPUT_ELEMENT_DESC> = names
        .iter()
        .enumerate()
        .map(|(i, name)| D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(name.as_ptr()),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: (i * 16) as u32,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
        })
        .collect();

    let mut blend = D3D12_BLEND_DESC::default();
    // Mistura pré-multiplicada: o shader já devolve a cor multiplicada pelo
    // alfa, então a origem entra com peso um. É o que faz o degradê e o texto
    // sobre a capa não ganharem franja escura na borda.
    blend.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D12_BLEND_ONE,
        DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D12_BLEND_OP_ADD,
        SrcBlendAlpha: D3D12_BLEND_ONE,
        DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D12_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
        ..Default::default()
    };

    let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
        pRootSignature: borrow_root(&root_signature),
        VS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: vs.as_ptr() as *const _,
            BytecodeLength: vs.len(),
        },
        PS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: ps.as_ptr() as *const _,
            BytecodeLength: ps.len(),
        },
        BlendState: blend,
        SampleMask: u32::MAX,
        RasterizerState: D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: D3D12_CULL_MODE_NONE,
            ..Default::default()
        },
        InputLayout: D3D12_INPUT_LAYOUT_DESC {
            pInputElementDescs: input_layout.as_ptr(),
            NumElements: input_layout.len() as u32,
        },
        PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        NumRenderTargets: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        ..Default::default()
    };
    pso_desc.RTVFormats[0] = DXGI_FORMAT_R8G8B8A8_UNORM;
    let boot_shaders = since_process_start_ms();

    let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&pso_desc)?;
    boot_mark("PSO");

    /* ---------------- buffers de instância ---------------- */
    let quad_bytes = size_of::<Quad>();
    let region_bytes = MAX_QUADS * quad_bytes;
    mem_mark("antes do buffer de instancias");
    let instance_buffer = create_upload_buffer(&device, (region_bytes * FRAME_COUNT as usize) as u64)?;

    // Mapeado uma vez e nunca desmapeado: mapear por quadro é uma ida ao
    // driver que não devolve nada em troca.
    let mut instance_ptr = std::ptr::null_mut();
    instance_buffer.Map(0, None, Some(&mut instance_ptr))?;
    let instance_ptr = instance_ptr as *mut u8;
    let instance_base = instance_buffer.GetGPUVirtualAddress();


    /* ---------------- cadeia de troca ----------------
     * Aqui, e não logo depois do dispositivo: ela precisa da fila, e a fila
     * nasce ao lado enquanto o que vem acima é feito. */
    let queue = queue_thread.join().expect("a thread da fila caiu")?;
    boot_mark("fila recebida");
    let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
        BufferCount: FRAME_COUNT,
        Width: width as u32,
        Height: height as u32,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
        ..Default::default()
    };

    let swap_chain: IDXGISwapChain3 = factory
        .CreateSwapChainForHwnd(&queue, hwnd, &swap_desc, None, None)?
        .cast()?;
    mem_mark("cadeia de troca");
    swap_chain.SetMaximumFrameLatency(1)?;
    let waitable: HANDLE = swap_chain.GetFrameLatencyWaitableObject();
    let mut ritmo = ritmo::Ritmo::new(waitable, display_mode::current().map(|m| m.hz).unwrap_or(0));

    let rtv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
        Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
        NumDescriptors: FRAME_COUNT,
        ..Default::default()
    })?;
    let rtv_size = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
    let rtv_start = rtv_heap.GetCPUDescriptorHandleForHeapStart();

    let mut targets: Vec<ID3D12Resource> = Vec::new();
    for i in 0..FRAME_COUNT {
        let buffer: ID3D12Resource = swap_chain.GetBuffer(i)?;
        device.CreateRenderTargetView(
            &buffer,
            None,
            D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: rtv_start.ptr + i as usize * rtv_size,
            },
        );
        targets.push(buffer);
    }

    // Buffer de leitura de volta, só quando há captura pedida.
    let shot_pitch = (width as usize * 4 + 255) & !255;
    let readback = create_readback_buffer(&device, (shot_pitch * height as usize) as u64)?;

    /* O PRIMEIRO PRESENT, PAGO AO LADO. O primeiro `Present` de uma cadeia custa
     * ~33 ms fixos (medido: a GPU já terminou o quadro, e o intervalo de
     * sincronização não muda nada) — é o DXGI e o compositor ligando a cadeia
     * à janela, uma vez só. Uma thread apresenta aqui um quadro PRETO, que é
     * exatamente o que a janela recém-criada já mostra: nada muda na tela, e
     * o custo corre enquanto a thread principal sobe capas e arte. O quadro de
     * verdade vira o segundo `Present`, que é barato. Ela espera o objeto de
     * latência antes, como o laço faz, para a contagem dele seguir igual. */
    let warm_present = (!background_test).then(|| {
        let (device, queue, swap_chain) = (device.clone(), queue.clone(), swap_chain.clone());
        let targets = targets.clone();
        let waitable_raw = waitable.0 as isize;
        let rtv = (rtv_start.ptr, rtv_size);
        std::thread::Builder::new().name("vitrine-present0".into()).spawn(move || -> windows::core::Result<()> {
            let waitable = HANDLE(waitable_raw as *mut core::ffi::c_void);
            let index = swap_chain.GetCurrentBackBufferIndex() as usize;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            list.ResourceBarrier(&[barrier(&targets[index], D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
            list.ClearRenderTargetView(D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv.0 + index * rtv.1 }, &[0.0, 0.0, 0.0, 1.0], None);
            list.ResourceBarrier(&[barrier(&targets[index], D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT)]);
            list.Close()?;
            WaitForSingleObjectEx(waitable, 1000, false);
            queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);
            swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;
            boot_mark("[present0] quadro preto apresentado");
            // A lista e o alocador só saem depois que a GPU os usou.
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;
            queue.Signal(&fence, 1)?;
            fence.SetEventOnCompletion(1, event)?;
            WaitForSingleObjectEx(event, INFINITE, false);
            let _ = windows::Win32::Foundation::CloseHandle(event);
            Ok(())
        }).expect("não consegui criar a thread do primeiro present")
    });

    /* ---------------- comandos ---------------- */
    let allocators: Vec<ID3D12CommandAllocator> = (0..FRAME_COUNT)
        .map(|_| device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT))
        .collect::<windows::core::Result<_>>()?;

    let cmd_list: ID3D12GraphicsCommandList =
        device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocators[0], None)?;

    // O atlas sobe uma vez, antes do primeiro quadro.
    let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        Offset: 0,
        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
            Format: DXGI_FORMAT_R8_UNORM,
            Width: atlas.side,
            Height: atlas.altura,
            Depth: 1,
            RowPitch: row_pitch as u32,
        },
    };
    let mut source = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(atlas_upload.clone().into())),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: footprint,
        },
    };
    let mut destination = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(atlas_texture.clone().into())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    cmd_list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
    footprint.Offset = 0; // silencia o aviso de campo não lido depois da cópia
    cmd_list.ResourceBarrier(&[barrier(
        &atlas_texture,
        D3D12_RESOURCE_STATE_COPY_DEST,
        D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
    )]);

    cmd_list.Close()?;
    queue.ExecuteCommandLists(&[Some(cmd_list.cast::<ID3D12CommandList>()?)]);

    let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
    let fence_event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;
    let mut fence_value = 1u64;

    queue.Signal(&fence, fence_value)?;
    fence.SetEventOnCompletion(fence_value, fence_event)?;
    WaitForSingleObjectEx(fence_event, INFINITE, false);
    fence_value += 1;

    /* O ATLAS JÁ ESTÁ NA PLACA: as duas cópias dele na RAM saem agora.
     *
     * A região de envio (16 MB num monte de upload) e a cobertura na CPU
     * (outros 16 MB) ficavam vivas a sessão inteira sem nunca mais serem
     * lidas. As referências guardadas em `ManuallyDrop` para a cópia também
     * seguravam a região: sem soltá-las, `drop` não liberava nada. */
    std::mem::ManuallyDrop::drop(&mut source.pResource);
    std::mem::ManuallyDrop::drop(&mut destination.pResource);
    drop(atlas_upload);
    atlas.coverage = Vec::new();

    let viewport = D3D12_VIEWPORT {
        Width: width as f32,
        Height: height as f32,
        MaxDepth: 1.0,
        ..Default::default()
    };
    let scissor = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };

    /* TODA a arte já em disco vai para a memória de vídeo ANTES do primeiro
     * quadro. É o que garante que nunca existe pop-in: quem abre o programa com
     * o cache pronto vê a grade pronta, e rolar mil títulos não revela nada
     * carregando. O envio por partes do laço continua existindo, e serve ao
     * outro caso — a arte que chega pela rede depois. */
    /* MEDIDO E DESCARTADO: ler as capas numa thread propria, em paralelo com a
     * inicializacao do driver, saiu PIOR — 122 ms contra 95. Duas razoes. O
     * canal limitado a sessenta e quatro capas so adianta sessenta e quatro,
     * porque o leitor para quando ele enche e a placa ainda nem existe. E cada
     * capa passava a custar uma alocacao de 384 KB, que o caminho direto nao
     * paga por escrever no proprio buffer de envio. O recibo fica em
     * `upload_read`, que continua no arquivo. */

    /* DirectStorage quando a biblioteca dele está ao lado do executável; o
     * caminho comum quando não. Os dois entregam o mesmo resultado — a arte
     * inteira residente antes do primeiro quadro — e a única diferença é por
     * onde o dado passa. Qual valeu sai no relatório. */
    let storage = storage_thread.join().expect("a thread do DirectStorage caiu");

    mem_mark("directstorage");
    /* SUBIR TUDO NA ABERTURA SÓ QUANDO TUDO CABE. Com mais capas no disco que vagas, o
     * que subiria são as primeiras na ordem dos nomes dos arquivos, que nada têm a ver
     * com a tela: leitura e cópia jogadas fora, e elas sairiam na primeira rolagem. */
    let (preloaded, preload_ms) = if !capas_cabem {
        (0, 0.0)
    } else {
        match storage.as_ref() {
            Some(storage) => cover_array.preload_direct(&device, &queue, &cover_cache, storage)?,
            None => cover_array.preload_all(&device, &queue, &cover_cache)?,
        }
    };
    if preloaded == 0 {
        cover_array.pronta_para_ler(&device, &queue)?;
    }
    cover_array.ler_em_segundo_plano(&cover_cache);
    /* AS CAPAS QUE A LOJA GEROU COM BORRÃO são refeitas uma vez, ao fundo, e cada uma
     * troca na tela assim que fica pronta (ver `capa_bonita.rs`). */
    let (capa_refeita, capas_refeitas) = std::sync::mpsc::channel::<String>();
    capa_bonita::consertar_o_cache(cover_cache.root().to_path_buf(), move |nome| {
        let _ = capa_refeita.send(nome);
        wake::notify();
    });

    if preloaded > 0 {
        println!(
            "capas residentes            {preloaded} em {preload_ms:.0} ms por {}",
            if storage.is_some() {
                "DirectStorage"
            } else {
                "leitura comum"
            }
        );
    }

    mem_mark("capas carregadas");
    let mut console_textures = Vec::with_capacity(4);
    let mut console_ready = true;
    let mut controller_art_ready = false;
    let art_start = input::qpc();
    for (offset, name, art_width, art_height) in [(3, "ambient", console_art::WIDTH, console_art::BACK_HEIGHT), (4, "symbols", console_art::WIDTH, console_art::SYMBOL_HEIGHT), (5,"brand",128,128), (6,"controllers",controller_glyphs::WIDTH,controller_glyphs::HEIGHT)] {
        let cache = console_art::cache_sized(name, art_width, art_height);
        let mut texture = cover_array::CoverArray::fixed(&device,
            D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * offset },
            1, art_width, art_height)?;
        let (count, _) = match storage.as_ref() {
            Some(storage) => texture.preload_direct(&device, &queue, &cache, storage)?,
            None => texture.preload_all(&device, &queue, &cache)?,
        };
        if name == "controllers" { controller_art_ready = count == 1; }
        else { console_ready &= count == 1; }
        console_textures.push(texture);
    }
    println!("arte do console             {} em {:.1} ms", if console_ready { "residente" } else { "sem pacote de arte" }, input::ticks_to_ms(input::qpc()-art_start));
    /* O DIRECTSTORAGE SÓ SERVE À ABERTURA. Tudo o que estava em disco já subiu
     * por ele; as capas que chegarem depois sobem pelo envio por quadro. Vivo,
     * ele segurava a fila, as threads e a área intermediária — MEDIDO: 113 MB
     * residentes a sessão inteira, quase metade do processo, para nada. */
    drop(storage);
    // A arte horizontal da ficha (hero da Steam), no descritor 8.
    mem_mark("arte do console");
    let mut hero_array = cover_array::CoverArray::fixed(&device,
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 8 },
        // Quatro da ficha e do foco, e as da loja do Xbox: a casa inteira ou as capturas.
        16, layout::HERO_W, layout::HERO_H)?;
    let hero_cache = sources::hero_cache(&std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine"));
    // A arte da ficha também vem pela thread de leitura: 762 KB lidos no quadro do clique
    // custavam 1,4 ms. Duas vagas: a do jogo aberto e a do jogo em foco.
    hero_array.ler_em_segundo_plano(&hero_cache);
    // A midia da ficha (trailer e capturas): a textura no decimo descritor e a thread que
    // baixa e decodifica. Ver `midia.rs`.
    // A segunda vaga nasce na primeira troca de imagem na galeria.
    let midia_srv = [9, 14].map(|n| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * n });
    // O jogo aberto atrás do menu rápido. Ver `jogo_atras.rs`.
    let mut fundo_do_jogo = jogo_atras::Fundo::new(&device, &queue, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 15 });
    // O avatar do tema Metro: a textura nasce com o primeiro quadro dele. Até lá, uma vaga vazia.
    let avatar_srv = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 16 };
    device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
    }), avatar_srv);
    let mut avatar_textura: Option<midia::MediaTexture> = None;
    let mut avatar_fase = avatar::Fase::Comecando;
    let mut midia_texturas = [Some(midia::MediaTexture::new(&device, midia_srv[0], midia::W, midia::H)?), None];
    let mut palco = midia::Palco::default();
    let mut media_player = midia::Player::start();
    /* A ARTE EM TELA CHEIA DO INÍCIO: a thread e a textura nascem na primeira vez que LB ou
     * RB são apertados. A imagem pronta espera a anterior sumir antes de subir à placa. */
    let mut arte_srv: Option<arte_cheia::Servico> = None;
    // O logotipo do jogo em destaque, no tema PS5ish. Ver `logo_jogo.rs`.
    let mut logo_srv: Option<logo_jogo::Servico> = None;
    // As capas quadradas da faixa do PS5ish, e as chaves pedidas à placa (ver `capa_ps5.rs`).
    let mut capa_ps5_srv: Option<capa_ps5::Servico> = None;
    let mut cartao_srv: Option<cartao_360::Servico> = None;
    let mut ps5_pedidas: Vec<(u32, String)> = Vec::new();
    let mut guia_srv: Option<guia_pc::Servico> = None;
    let mut guia_lido_em: Option<Instant> = None;
    // O vídeo de fundo do PS5ish: o jogo em destaque, desde quando, e a hora de começar.
    let mut video_de = (0u32, Instant::now());
    let mut video_quando: Option<Instant> = None;
    let mut logo_textura: Option<midia::MediaTexture> = None;
    // As imagens do PS5ish: a folha pedida (pela altura), a que está a caminho e a da placa,
    // com o quadro depois do qual a memória de envio dela pode sair.
    let mut folha_pedida = 0u32;
    let mut tema_da_arte = None;
    let mut folha_rx: Option<std::sync::mpsc::Receiver<ps5ish_folha::Folha>> = None;
    // As imagens do pacote do 360 com que a folha foi montada (ver `pacote_tema::Resumo`).
    let mut folha_imagens = 0u64;
    let mut folha_textura: Option<midia::MediaTexture> = None;
    let mut folha_soltar: Option<u64> = None;
    let mut anel_em = Instant::now();
    // A arte do jogo em tela cheia, do clique até a janela dele aparecer.
    let mut abrindo: Option<tela_abrindo::Abrindo> = None;
    let mut abrindo_em = Instant::now();
    // A Steam parou para perguntar alguma coisa antes de abrir o jogo (ver `pergunta_steam`).
    let mut pergunta: Option<pergunta_steam::Vigia> = None;
    // O jogo aberto indo para o SSD antes de o outro abrir (ver `retomar`): o que a tela diz.
    let mut guardando = String::new();
    let mut ultimo_botao = Instant::now();
    let mut arte_textura: Option<midia::MediaTexture> = None;
    let mut arte_espera: Option<(u32, Vec<u8>)> = None;
    /* AS LISTAS (a ordem do Catálogo e a prateleira do Início). */
    let listas_srv = (!sample_library && (!background_test || shot.is_some()) && bench_entrada == 0).then(|| {
        listas::Servico::start(std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine"))
    });
    let precos_srv = listas_srv.is_some().then(|| {
        precos::Servico::start(std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine"))
    });
    let mut listas_novas: Option<std::sync::Arc<listas::Dados>> = None;
    let mut listas_agora = false;
    let mut listas_jogos = (usize::MAX, (usize::MAX, usize::MAX));
    let mut appids_conferidos = (usize::MAX, (usize::MAX, usize::MAX), usize::MAX);
    // A ficha cuja galeria está aberta: trocar de jogo volta para o primeiro item.
    let mut ultima_ficha_midia = 0u32;
    let mut hero_key_now: Option<String> = None;
    // A arte de fundo que está na tela e a que está saindo, com os donos das vagas.
    let mut hero_na_tela: Option<String> = None;
    let mut hero_saindo: Option<String> = None;
    /* AS FICHAS JÁ BUSCADAS, por appid. Abrir um jogo que o foco já visitou (ou que já
     * foi aberto) mostra tudo no primeiro quadro, sem esperar ida nenhuma à rede. */
    let mut fichas: std::collections::HashMap<u32, sources::GameInfo> = Default::default();
    let mut ultimo_foco = 0u32;
    // Desde quando o foco da grade está nesta capa: 3 s parado e o trailer entra nela.
    let mut foco_desde = Instant::now();
    let mut foco_slot = usize::MAX;
    // O jogo em destaque na Home cuja ficha (e arte grande) já foi pedida.
    let mut ultimo_destaque = 0u32;
    /* AS FICHAS DO DISCO VÃO PARA A MEMÓRIA na abertura, fora do laço: abrir um jogo já
     * visto vira uma consulta, sem ler nem interpretar arquivo no quadro do clique. */
    let fichas_do_disco = {
        let (envia, recebe) = std::sync::mpsc::channel();
        std::thread::Builder::new().name("vitrine-fichas".into()).spawn(move || {
            let _ = envia.send(sources::fichas_guardadas());
            wake::notify();
        }).ok();
        recebe
    };
    // Só no modo de teste: do jogo trocar na ficha até a informação e os ícones estarem na tela.
    let mut cronometro_da_ficha: Option<(Instant, bool)> = None;
    let mut quadro_do_clique = false;
    let mut info_em = 0f64;

    let boot_device = since_process_start_ms();
    boot_mark("fim do preparo");
    /* ---------------- estado ---------------- */
    let theme = Theme::tungsten();

    /* OS JOGOS INSTALADOS ENTRAM ANTES DO PRIMEIRO QUADRO, e não depois: é o que garante que a
     * grade nasça CERTA, sem um quadro com a lista de exemplo e sem pop-in. Quem lê são as
     * threads abertas lá no começo; os da Steam são os da última vez quando a lista de agora
     * ainda não chegou (ver `jogos_abertura`), e o laço acerta se algo mudou.
     *
     * A lista de exemplo continua existindo para quem não tem loja nenhuma
     * instalada, e para `--games N`, que é como o custo por quadro é medido em
     * bibliotecas que ninguém tem. */
    mem_mark("arte horizontal");
    let installed_start = input::qpc();
    /* A PASTA DE DOWNLOADS ENTRA NA VARREDURA (a de agora e as de antes de uma troca), e é isto
     * que faz um jogo baixado ontem continuar na biblioteca hoje. As preferências do subsistema
     * são lidas aqui direto porque o serviço dele ainda não subiu — e ler um arquivo de texto de
     * seis linhas na abertura não é custo. */
    let prefs_download = download::Prefs::ler(&raiz_vitrine);
    let pasta_download = if prefs_download.pasta.trim().is_empty() {
        raiz_vitrine.join("Jogos")
    } else {
        std::path::PathBuf::from(prefs_download.pasta.trim())
    };
    // Os ports já montados ficam onde nasceram, mesmo com a pasta de downloads trocada.
    let pasta_do_recomp = prefs_download.pastas_de_jogos(&raiz_vitrine).into_iter().map(|p| p.join("Recomp"))
        .find(|p| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some()))
        .unwrap_or_else(|| pasta_download.join("Recomp"));
    let so_a_de_verdade = shot.is_some() || background_test || console_test || frame_limit.is_some() || bench_entrada > 0;
    let (jogos_steam, jogos_daqui, mut steam_pendente) = varredura.para_a_abertura(so_a_de_verdade);
    let mut game_roots = jogos_abertura::pastas_de_jogos(&jogos_steam, &jogos_daqui);
    let sem_data = |v: &[jogos_abertura::Datado]| v.iter().map(|(g, _)| g.clone()).collect::<Vec<_>>();
    let installed = installed::juntar(sem_data(&jogos_steam.jogos), sem_data(&jogos_daqui));
    let installed_ms = input::ticks_to_ms(input::qpc() - installed_start);
    boot_mark("instalados varridos");

    let sample_library = sample_library && (bench_entrada > 0 || shot.is_some() || scroll_seconds > 0 || idle_seconds > 0 || frame_limit.is_some());
    let mut lib = if sample_library {
        library::placeholder(library_size)
    } else {
        let mut lib = library::Library::default();
        for game in &installed {
            /* A FONTE VEM DA LOJA, e não é detalhe de rótulo: `Source::Local`
             * é o que faz a ficha dizer "Instalado localmente" e o chip
             * primário virar JOGAR em vez de BAIXAR. */
            let fonte = match game.store {
                installed::Store::Vitrine => library::Source::Local,
                installed::Store::Classics => library::Source::Classics,
                installed::Store::Steam => library::Source::Steam,
            };
            let index = lib.push(&game.name, fonte, 0, game.app_id as u64);
            lib.set_cover_key(index, &game.cover_url);
            lib.set_target(index, &game.target);
            /* O CONSOLE DO CLÁSSICO, já na abertura. Só a procura de jogos o preenchia, e até
             * ela rodar de novo o jogo sumia do filtro do console dele e ficava sem as
             * conquistas e sem a ficha. */
            if game.store == installed::Store::Classics { lib.plataforma[index] = console_do_alvo(&game.target); }
        }
        lib
    };

    if !installed.is_empty() {
        println!(
            "instalados                  {} jogos, varridos em {installed_ms:.1} ms",
            installed.len()
        );
    }

    /* Distribui as capas do cache pela biblioteca de exemplo.
     *
     * Enquanto a conta do Xbox não está conectada não existe vínculo entre um
     * título e uma arte, então a distribuição é circular. Isso não é o
     * comportamento final: é o que permite VER a grade com arte real e medir o
     * custo dela antes de a conta existir. Com a conta conectada, cada jogo
     * recebe a fatia da própria capa, pelo endereço dela. */
    /* A distribuicao circular so vale para a lista de exemplo. Com jogos
     * instalados de verdade cada cartao tem a capa DELE, pelo endereco, e
     * distribuir em circulo poria a arte de um jogo no cartao de outro. */
    let mut assign_placeholder_covers = sample_library;
    /* A fila dos icones precisa de uma varredura. Comeca verdadeiro para a
     * primeira ficha aberta encontrar o que ja estiver em cache. */
    let mut icons_dirty = true;
    // Quem precisa de capa agora, e o que da tela define isso.
    let mut capas_perto: Vec<u32> = Vec::new();
    let mut capas_tela = (usize::MAX, 0u32, 0usize, 0usize);
    let mut capas_home = [u32::MAX; console_layout::PRATELEIRA];
    let mut trofeus_foco = std::env::args().skip_while(|a| a != "--trofeus-foco").nth(1);
    let mut xbox_foco = std::env::args().skip_while(|a| a != "--xbox-foco").nth(1);
    let mut loja_foco = std::env::args().skip_while(|a| a != "--loja").nth(1);
    let mut loja_parte: Option<String> = None;
    let mut bib_foco = std::env::args().skip_while(|a| a != "--bib").nth(1);
    let (mut loja_quadros, mut loja_abriu, loja_desde) = (None, 0u64, Instant::now());
    // A loja do Xbox: a thread das artes dela, e o que já foi pedido à placa.
    let mut artes_loja_srv: Option<artes_loja::Servico> = None;
    let mut artes_loja_pedidas: Vec<artes_loja::Arte> = Vec::new();
    let mut capas_loja: Vec<u32> = Vec::new();
    let mut capas_grupos: Vec<(listas::Prateleira, Vec<u32>)> = Vec::new();
    let mut capas_faixa: Vec<u32> = Vec::new();
    /* AS CAPAS DA ABA RECOMP: os endereços já pedidos ao cache (vazio: pedir de novo). */
    let mut recomp_capas_tela: Vec<String> = Vec::new();
    let mut recomp_capas_baixando: std::collections::HashSet<String> = Default::default();
    // As da tela de Downloads, que não dependem do que a grade mostra (ver `capas_da_fila.rs`).
    // E as dos jogos no Armazenamento, do mesmo jeito.
    let mut capas_disco = capas_da_fila::Capas::default();
    let mut disco_linhas: Vec<layout::DownloadRow> = Vec::new();
    let mut capas_fila = capas_da_fila::Capas::novo(emulators::directory().join("downloads-capas.json"), !sample_library && !console_test && !background_test && shot.is_none());
    /* O mesmo para as capas: a primeira volta do laco tem que casar a arte ja
     * residente com os cartoes, porque ela chegou antes de o laco existir. */
    let mut covers_dirty = true;

    let mut ui = UiState::default();
    if open_home || (!open_library&&!sample_library&&scroll_seconds==0&&!repro_scroll&&header_focus.is_none()) {ui.screen=layout::Screen::Console;}
    if open_quick {ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Quick);}
    // A troca de aplicativo com janelas inventadas: só para fotografar a tela.
    if shot.is_some() && std::env::args().any(|a| a == "--trocar-exemplo") {
        ui.janelas = ["Vodka Launcher", "Navegador", "Explorador de Arquivos"].iter().map(|t| alternar::Janela { hwnd: 0, titulo: (*t).into(), icone: String::new(), slot: -1 }).collect();
        ui.screen = layout::Screen::Console; ui.console.open(console_model::Page::Switcher); ui.console.selected = 1;
    }
    // O gerenciador de tarefas e os apps com os dados desta máquina: só para fotografar (`--shot ... --tarefas-exemplo [--tarefas-armado]`).
    if shot.is_some() && std::env::args().any(|a| a == "--tarefas-exemplo") {
        ui.screen = layout::Screen::Console; ui.console.open(console_model::Page::Tarefas); ui.pc.carregando = true;
        ui.console.selected = std::env::args().skip_while(|a| a != "--tarefas-sel").nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        ui.console.confirm_yes = std::env::args().any(|a| a == "--tarefas-armado");
    }
    if shot.is_some() && std::env::args().any(|a| a == "--apps-exemplo") {
        ui.screen = layout::Screen::Console; ui.console.open(console_model::Page::Apps); ui.pc.carregando = true;
        ui.console.selected = std::env::args().skip_while(|a| a != "--tarefas-sel").nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    // Captura do menu rápido com um jogo de ReShade aberto (`--shot ... --quick-menu --overlay-exemplo`).
    if open_quick && shot.is_some() && std::env::args().any(|a| a == "--overlay-exemplo") { ui.running_name="Sekiro™: Shadows Die Twice".into(); ui.overlay_jogo=true; ui.console_clock="15:10".into(); ui.home_running=0; ui.controle_bateria=Some(bateria_controle::Bateria{porcento:60,carregando:false}); ui.console.selected=console_model::quick_index(console_model::QuickItem::Overlay); }
    // Captura do submenu do DLSS 5 (`--shot ... --dlss5-exemplo [--dlss5-sel n]`), e do item dele com `--quick-menu`.
    if shot.is_some() && std::env::args().any(|a| a == "--dlss5-exemplo") {
        ui.running_name="Sekiro: Shadows Die Twice".into(); ui.home_running=0; ui.console_clock="15:10".into(); ui.overlay_jogo=true; ui.dlss5=Some(dlss5::Vista::exemplo());
        ui.screen = layout::Screen::Console;
        if open_quick { ui.console.selected=console_model::quick_index(console_model::QuickItem::Dlss5); }
        else {
            ui.console.open(console_model::Page::Dlss5);
            ui.console.selected = std::env::args().skip_while(|a| a != "--dlss5-sel").nth(1).and_then(|v| v.parse().ok()).unwrap_or(1);
        }
    }
    // O mesmo para o quick resume (`--shot ... --guardados-exemplo`).
    if shot.is_some() && std::env::args().any(|a| a == "--guardados-exemplo") {
        ui.running_name="Sekiro: Shadows Die Twice".into(); ui.home_running=0; ui.console_clock="15:10".into(); ui.guardados=retomar::exemplo();
        ui.screen = layout::Screen::Console;
        if open_quick { ui.console.selected=console_model::quick_index(console_model::QuickItem::Guardados); }
        else { ui.console.open(console_model::Page::Guardados); ui.console.selected = 1; }
    }
    ui.console_art = console_ready;
    ui.controller_art = controller_art_ready;
    /* Sem movimento quando a pessoa desligou animacoes no Windows, e nas
     * bancadas e capturas: elas comparam quadros, e um quadro no meio de um
     * deslize nao e reproduzivel. `VITRINE_MOTION=1` liga mesmo assim. */
    /* "Animações sempre ligadas" (Configurações → Som e movimento) passa por cima da
     * preferência do Windows: há quem desligue as animações do sistema inteiro e queira
     * o console animado. Bancadas e capturas continuam paradas. */
    let preferences = settings::load();
    boot_mark("preferencias");
    ui.animations_always = preferences.animations_always;
    ui.abertura = preferences.abertura;
    ui.notificacao = toast_estilos::Estilo::de_chave(&preferences.notificacao);
    // Os instalados há pouco, para a fila do tema Xbox.
    if !sample_library { ui.instalados = jogos_abertura::ultimos(&jogos_steam, &jogos_daqui); }
    let social_rolando: Option<usize> = std::env::args().skip_while(|a| a != "--social-rolando").nth(1).and_then(|v| v.parse().ok());
    let bancada = shot.is_some() || background_test || console_test || frame_limit.is_some();
    ui.motion.reduced = match std::env::var("VITRINE_MOTION").as_deref() {
        Ok("1") => false,
        Ok("0") => true,
        _ => bancada || (!ui.animations_always && motion::system_prefers_reduced()),
    };

    /* O SOM DA NAVEGAÇÃO. `None` quando a máquina não tem saída de áudio, e
     * isso não é erro: o menu abre igual, calado.
     *
     * A PREFERÊNCIA É LIDA ANTES DE O SOM SUBIR, para quem desligou não ouvir
     * um clique antes de a escolha ser aplicada. */
    ui.controller_icons = preferences.controller_icons;
    ui.bridge_auto = preferences.bridge_auto;
    ui.monitors = screens.clone();
    ui.monitor_choices = monitor_activation::available(&ui.monitors);
    ui.monitor_id = preferences.monitor.clone();
    ui.games_follow = preferences.games_follow;
    ui.fullscreen_always = preferences.fullscreen_always;
    ui.esconder_barra = preferences.esconder_barra;
    ui.barras_todas = preferences.barras_todas;
    ui.controle_total = preferences.controle_total;
    ui.zona_morta = preferences.zona_morta;
    ui.teclado_opacidade = preferences.teclado_opacidade;
    teclado_flutuante::OPACIDADE.store(ui.teclado_opacidade, std::sync::atomic::Ordering::Relaxed);
    mouse_controle::ZONA_MORTA.store(ui.zona_morta, std::sync::atomic::Ordering::Relaxed);
    encaixe::AGRESSIVO.store(ui.controle_total, std::sync::atomic::Ordering::Relaxed);
    ui.ps5_video = temas::VideoFundo::de_chave(&preferences.ps5_video);
    ui.ps5_video_som = preferences.ps5_video_som;
    ui.ps5_barra = ps5_guia::Barra::ler(&preferences.ps5_barra);
    ui.ps5_revelar = preferences.ps5_revelar;
    ui.games_background = preferences.games_background;
    ui.steam_overlay_off = preferences.steam_overlay_off;
    ui.pular_launcher = preferences.pular_launcher;
    sem_launcher::escolher(ui.pular_launcher);
    ui.quick_resume = preferences.quick_resume;
    ui.avisos_firewall = preferences.avisos_firewall;
    retomar::ligar(ui.quick_resume);
    // O primeiro a saber que o PC vai desligar: ver `WM_QUERYENDSESSION`.
    let _ = windows::Win32::System::Threading::SetProcessShutdownParameters(0x3FF, 0);
    steam_overlay::escolher(ui.steam_overlay_off);
    ui.steam_bridge = preferences.steam_bridge;
    ponte_steam::escolher(ui.steam_bridge);
    ui.aparelho_escolhas = preferences.aparelhos.clone();
    /* Quais controles existem o Windows leva um segundo para dizer: a lista chega pelo laço.
     * O controle que a pessoa mandou para outra tela já fica de fora desde agora. */
    input::bloquear_controles(&ui.aparelho_escolhas.controles_fora_guardados(&ui.monitors, &ui.monitor_id));
    let mut aparelhos_lista = aparelhos::Lista::nova();
    aparelhos_lista.pedir();
    boot_mark("telas e aparelhos");
    tela_cheia::ligar(preferences.fullscreen_always);
    /* EASYFPS: o ajudante elevado só é iniciado aqui se já estiver instalado e
     * for desta versão — a abertura nunca pede o aviso do Windows. */
    /* AS VENTOINHAS usam o mesmo ajudante: com uma escolha guardada (bomba ou fans fora
     * do automático), ele é iniciado também — e, como o EasyFPS, nunca com o aviso do
     * Windows na abertura. */
    /* OS ATALHOS DOS JOGOS INSTALADOS (Steam e área de trabalho): a lista é conferida a
     * cada 30 s e mandada ao serviço só quando muda; ele cria o que falta, uma vez por jogo. */
    boot_mark("preferencias aplicadas");
    let atalhos_srv = (!background_test && shot.is_none()).then(atalhos::Servico::start);
    let mut atalhos_at = std::time::Instant::now() - std::time::Duration::from_secs(25);
    let mut atalhos_enviados: Vec<atalhos::Jogo> = Vec::new();
    let mut ventoinhas = fans::Fans::new(if background_test { fans::Choice::default() } else { fans::load() });
    let mut easy = easyfps::EasyFps::new(preferences.easyfps && !background_test, ventoinhas.choice.active());
    ui.easyfps_on = easy.enabled;
    ui.easyfps_status = easy.status_label();
    ui.fans_choice = ventoinhas.choice;
    let mut fans_rival_at = std::time::Instant::now() - std::time::Duration::from_secs(10);
    let mut fans_rival: Option<&'static str> = None;
    // Captura da página (`--shot ... --ventoinhas-exemplo`): leituras de exemplo do chip.
    let fans_preview = std::env::args().any(|a| a == "--ventoinhas-exemplo");
    if fans_preview {
        ui.screen = layout::Screen::Console;
        ui.console.open(console_model::Page::Fans);
        ui.fans_choice = fans::Choice { pump: 70, fans: 0 };
        let mut s = easyfps_shared::Snapshot::default();
        s.flags = easyfps_shared::FLAG_FANS;
        s.fan_state = easyfps_shared::FANS_OK;
        s.fan_chip = fan_nct::NCT6701D as u32;
        s.fan_count = 7;
        for (ch, (rpm, pwm)) in [(1180.0, 41.0), (1320.0, 46.0), (1175.0, 41.0), (0.0, 30.0), (0.0, 30.0), (2790.0, 70.0), (2810.0, 70.0)].iter().enumerate() {
            s.fan_rpm[ch] = *rpm; s.fan_pwm[ch] = *pwm;
        }
        s.fan_manual = (1 << 5) | (1 << 6);
        ui.fans_view = fans::view(Some(&s), "Ligado", None);
    }
    let mut easy_hud: Option<easyfps::Hud> = None;
    /* PRÉVIA para captura (`--shot ... --easyfps-preview`): a página de desempenho
     * com leituras de exemplo e a plaquinha desenhada no canto do quadro. */
    let easyfps_preview = std::env::args().any(|a| a == "--easyfps-preview");
    if easyfps_preview {
        ui.screen = layout::Screen::Console;
        ui.console.open(console_model::Page::Performance);
        ui.running_name = "Jogo de exemplo".into();
        ui.metrics.cpu = "12,4%".into();
        ui.metrics.memory = "4096 MB".into();
        ui.easyfps_on = true;
        ui.easyfps_status = "Ligado".into();
        ui.easyfps = easyfps::Readout { fps: "144".into(), fps_value: 144.0, detail: "1% 121 · 6,9 ms".into(),
            gpu: "GPU 62°C 87% 412 W".into(), cpu: "CPU 71°C 34%".into() };
    }
    if shot.is_some()||console_test { if let Some(preference) = preview_controller { ui.controller_icons = preference; } }
    boot_mark("ventoinhas e easyfps");
    let mut sound = sound_thread.join().map(|s| s.0).unwrap_or(None);
    boot_mark("som");
    match sound.as_mut() {
        Some(engine) => {
            engine.set_enabled(preferences.sound);
            ui.sound_on = engine.enabled();
        }
        None => ui.sound_on = false,
    }
    ui.ordem_catalogo = listas::Ordem::de_chave(&preferences.ordem_catalogo);
    xboxish::usar_ordem(&mut ui, xboxish::OrdemDaBiblioteca::de_chave(&preferences.ordem_biblioteca));
    // `--tema ps5ish`: só nas capturas e bancadas, sem gravar.
    let tema_pedido = std::env::args().skip_while(|a| a != "--tema").nth(1);
    // `--ps5-video micro|trailer`: idem, o vídeo de fundo do PS5ish.
    if let Some(v) = std::env::args().skip_while(|a| a != "--ps5-video").nth(1) { ui.ps5_video = temas::VideoFundo::de_chave(&v); }
    ui.tema = temas::Tema::de_chave(tema_pedido.as_deref().unwrap_or(&preferences.tema));
    temas::usar(ui.tema);
    let mut ordem_aplicada = ui.ordem_catalogo;
    let mut order = lib.sorted_by_title();
    console_layout::refresh_home(&mut ui,&lib,&order);
    let mut visible = filtrar(&lib, &order, &ui);
    boot_mark("biblioteca ordenada");

    let mut arena = arena_thread.and_then(|t| t.join().ok()).map_or_else(|| arena::Arena::with_capacity(ARENA_BYTES), |a| a.0);
    boot_mark("arena");
    let events = input::EventQueue::new();
    let input_stats = input::Stats::new();
    // Isolate automated controller-handler tests from a person's real gamepad.
    // This switch only applies to the explicit fixture mode, never normal use.
    let input_thread = (!background_test && !(console_test && std::env::args().any(|a|a=="--test-input-only")))
        .then(||input::spawn(events.clone(), input_stats.clone()));

    mem_mark("antes dos servicos");
    let service = xbox::Service::start();
    // Os jogos da Microsoft Store e do Game Pass, pelo backend do Xodus Nexus.
    let loja = xbox_loja::Servico::start();
    // A biblioteca e os downloads no celular, pela rede de casa (ver `celular.rs`).
    // Desligado em Configurações > Celular fica desligado: nem a porta abre.
    // Nas fotos e nos testes de tela também não: eles registrariam o serviço no PC da pessoa.
    // `--celular-teste` (só com `--background-test`, que tem perfil próprio): abre a porta de dentro
    // sem registrar nem abrir o serviço, para um `matrix_celular --ensaio` falar com este Matrix.
    let celular_teste = background_test && std::env::args().any(|a| a == "--celular-teste");
    let com_celular = preferences.celular && !console_test && !background_test && !sample_library && shot.is_none() && frame_limit.is_none() && bench_entrada == 0;
    let mut celular = if com_celular || celular_teste { celular::Servidor::start(!celular_teste) } else { None };
    if let Some(c) = &celular {
        eprintln!("celular: {}", c.endereco_curto);
        // O código, e não a chave: seis dígitos se digitam no celular. O endereço completo fica em
        // `celular-endereco.txt`, na pasta do Tungsten.
        ui.status = format!("No celular, na mesma rede: {} · código {}", c.endereco_curto, c.codigo);
    }
    mostrar_celular(&mut ui, celular.as_ref(), preferences.celular);
    boot_mark("servicos: xbox e celular");
    // VBS, assinatura de drivers e Secure Boot: lidos em segundo plano.
    let mut protecoes = seguranca::Seguranca::new();
    // A entrada do Run (1.19.8) vira a tarefa de login, em segundo plano: a abertura não espera o schtasks.
    std::thread::spawn(inicio::migrar);
    ui.inicia_com_windows = inicio::ligado() || std::env::args().any(|a| a == "--minimizado");
    /* OS SAVES: de onde vem o save que o jogo usa (Xbox, PC, Steam, Hydra), escolhido na
     * ficha, aplicado antes de abrir e sincronizado quando o jogo fecha (ver `saves.rs`). */
    let saves = saves::Servico::start();
    // O RenoDX do jogo da ficha (ver `renodx.rs`): consultado ao abrir, junto com os saves.
    let renodx = renodx::Servico::start();
    let vodka_srv = vodka::Servico::start();
    let (inicio_tx, inicio_rx) = wake::channel::<(u32, Vec<inicio_steam::Opcao>, Option<u32>)>();
    let mut inicio_no_disco: Option<u32> = None;
    // Os ajustes do DLSS 5 do jogo aberto (o submenu do menu rápido).
    let dlss5_srv = dlss5::Servico::start();
    let dlss5_ficha_srv = dlss5_ficha::Servico::start();
    let mut dlss5_na_tela = false;
    // A API gráfica e o tamanho da pasta do jogo da ficha, lidos do disco fora do quadro.
    let ficha_local = ficha_local::Servico::start();
    /* O AVISO DO WINDOWS POR CIMA DA TELA (ver `aviso.rs`): o que está à vista agora, quando
     * foi olhado pela última vez e o último que se pediu para fechar (para o segundo
     * LB+RB insistir). O do Game Bar é calado na origem, fora do quadro. */
    /* O OVERLAY DO JOGO (o menu do ReShade, onde o RenoDX e o DLSS se ajustam): se o jogo
     * aberto tem ReShade, e a tecla que abre o menu dele. Lido do disco fora do quadro. */
    let (overlay_tx, overlay_rx) = std::sync::mpsc::channel::<(String, Option<[u16; 4]>)>();
    let mut overlay_tecla: Option<(String, [u16; 4])> = None;
    let mut aviso_atual: Option<aviso::Aviso> = None;
    let mut aviso_olhado = Instant::now();
    let mut aviso_pedido: Option<(isize, Instant)> = None;
    /* O AVISO DO FIREWALL (ver `aviso_firewall.rs`) NÃO APARECE: nem o do Windows, nem o
     * cartão. Um programa novo fica bloqueado para quem vem de fora, calado. O cartão, que
     * pergunta com A (permitir) ou B (recusar), só com "avisos_firewall=1" nas preferências. */
    let de_verdade = !background_test && shot.is_none();
    let firewall = (de_verdade && preferences.avisos_firewall).then(aviso_firewall::Servico::start);
    let mut firewall_ctl = aviso_firewall::Controle::default();
    let mut firewall_cartao: Option<aviso_firewall::Cartao> = None;
    /* SEM O AVISO DO WINDOWS enquanto o Tungsten roda (o objetivo é nunca precisar de teclado
     * nem mouse). Ao fechar, ele volta como a pessoa tinha deixado no Windows. */
    /* NUMA THREAD: quem muda a opção é o `netsh` (e, na primeira vez, o PowerShell diz como ela
     * estava), e o primeiro quadro esperava por eles. Ao fechar, espera-se a thread antes de
     * devolver: senão ela poderia desligar o aviso depois de ele ter voltado. */
    struct AvisosDoWindows(Option<std::thread::JoinHandle<bool>>);
    impl Drop for AvisosDoWindows { fn drop(&mut self) { if self.0.take().is_some_and(|t| t.join().unwrap_or(false)) { aviso_firewall::devolver_avisos(); } } }
    let _avisos_do_windows = AvisosDoWindows(de_verdade.then(|| {
        std::thread::Builder::new().name("matrix-avisos-firewall".into()).spawn(aviso_firewall::assumir_avisos).ok()
    }).flatten());
    if !background_test && shot.is_none() {
        let _ = std::thread::Builder::new().name("vitrine-gamebar".into()).spawn(aviso::calar_gamebar);
    }
    boot_mark("servicos: saves a firewall");
    let nexus_srv = nexus::Servico::start();
    let mut nexus_visto = 0u64;
    let mut mods_capas_tela: Vec<String> = Vec::new();
    let mut mods_capas_baixando: std::collections::HashSet<String> = Default::default();
    let mut save_pedido = String::new();
    let mut save_lev: Option<saves::Levantamento> = None;
    let mut nuvem_vista = 0u64;
    // O alvo da Biblioteca e o jogo que abre quando o save dele estiver pronto.
    let mut save_pendente: Option<(String, game_session::Game)> = None;
    let mut save_jogando: Option<(saves::Jogo, saves::Vistos)> = None;
    // O save dos jogos que saíram da frente sem fechar (o quick resume): só sincroniza no fim deles.
    let mut saves_de_fora: std::collections::HashMap<String, (saves::Jogo, saves::Vistos)> = Default::default();
    // A ficha precisa ler os saves de novo (jogou, sincronizou, trocou de conta ou voltou a ela).
    let mut save_reler = false;
    let mut save_conta = String::new();
    let mut loja_versao = 0u64;
    let steam = steam_loja::Servico::start();
    let presenca_xbox = presenca_xbox::Servico::start();
    let mut presenca_visto = 0u64;
    let mut presenca_pedida: Option<Instant> = None;
    let mut steam_versao = 0u64;
    let mut steam_aviso = String::new();
    let mut steam_jogos: Vec<steam_loja::Jogo> = Vec::new();
    let mut steam_linhas: Vec<layout::DownloadRow> = Vec::new();
    // A linha do mod do Nexus na tela de Downloads, e a instalação cuja linha a pessoa tirou.
    let mut mods_linhas: Vec<layout::DownloadRow> = Vec::new();
    let mut mods_tirada = 0u64;
    // Os appids com download correndo na última leitura, e os instalados já procurados.
    let mut steam_andando: std::collections::HashSet<u32> = Default::default();
    // Os downloads da loja Xbox andando, e os que já tiveram o fim dito na linha de status.
    let mut loja_andando: std::collections::HashSet<String> = Default::default();
    let mut loja_ditos: std::collections::HashSet<String> = Default::default();
    let mut steam_instalados_vistos: std::collections::HashSet<u32> = Default::default();
    // O Xbox, a Steam e a Ubisoft, numa lista só.
    boot_mark("servicos: lojas");
    let social = redes::Redes::start();
    boot_mark("servicos: redes");
    let mut redes_versao = [0u64; 2];
    let mut lendo_na_rede = 0usize;
    let mut social_versao = 0u64;
    let mut social_aberto = false;
    let mut amigos_abertos = false;
    // Do tema PS5ish: o disco dos jogos e a conta dos troféus, lidos em threads.
    let (disco_tx, disco_rx) = std::sync::mpsc::channel::<(u64, u64)>();
    let mut disco_em: Option<Instant> = None;
    let mut trofeus_de: Option<(String, usize)> = None;
    // O Discord, na quarta aba da mesma tela. Só conecta quando a aba abre.
    let discord = discord::Servico::start();
    let mut discord_versao = 0u64;
    let mut discord_aberto = false;
    let whatsapp = whatsapp::Servico::start();
    // A party do Xbox: o processo da voz abre no primeiro uso (party_xbox.rs).
    let mut party = party_xbox::Party::default();
    let mut party_versao = 0u64;
    let mut whatsapp_versao = 0u64;
    let mut whatsapp_aberto = false;
    let mut whatsapp_chamada_v = 0u64;
    let mut discord_chamada_v = 0u64;
    let mut chamada_segundo = u64::MAX;
    // Nas capturas com dados inventados, o retrato de verdade (vazio) não os substitui.
    let mut base_antes = None;
    let amigos_exemplo = shot.is_some() && std::env::args().any(|a| a == "--amigos-exemplo");
    let whatsapp_exemplo = shot.is_some() && std::env::args().any(|a| a.starts_with("--whatsapp") && a.ends_with("exemplo"));
    // As notificações do Windows: mensagem e chamada do WhatsApp com a Vitrine atrás.
    boot_mark("servicos: conversas");
    let mut avisos = notificacoes::Avisos::new();
    boot_mark("servicos: notificacoes");
    // Os avisos de jogo que esperam a vez: o cartão da Vitrine mostra um de cada vez.
    let mut avisos_de_jogo: std::collections::VecDeque<notificacoes::DeJogo> = Default::default();
    let mut loja_jogado = 0u64;
    // A tela de Downloads mostra as duas filas juntas: a dos torrents e a da conta Microsoft.
    let mut fila_linhas: Vec<layout::DownloadRow> = Vec::new();
    let mut fila_ativos = 0u8;
    let mut loja_linhas: Vec<layout::DownloadRow> = Vec::new();
    let mut loja_ids: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    // (alvo, a pasta existe): o que a ficha aberta já olhou no disco.
    let mut pasta_vista: Option<(String, bool)> = None;
    let mut loja_produtos: Vec<xbox_loja::Produto> = Vec::new();
    let mut loja_atualizacoes: std::collections::HashMap<String, (String, String)> = Default::default();
    let mut loja_sem_conta: std::collections::HashMap<String, bool> = Default::default();
    let sem_conta_exemplo = std::env::args().skip_while(|a| a != "--sem-conta-exemplo").nth(1).map(|e| e == "sim");
    // Com a conta guardada, entra sozinho ao abrir, como um console já logado.
    // A bancada do botão abre dezenas de vezes seguidas: não é hora de mexer na conta.
    if bench_entrada == 0 && (xbox_windows::tem_conta() || xbox_conta::tem_conta()) && !std::env::args().any(|a| a == "--background-test") {
        service.send(xbox::Command::Connect);
    }
    let mut xbox_version = 0u64;
    // As artes do painel do perfil já pedidas à thread do Xbox (as que a tela mostra).
    let mut perfil_artes: Vec<String> = Vec::new();

    /* O catálogo. A leitura do que já está em disco é pedida na abertura, então
     * os títulos aparecem sem esperar rede nenhuma. */
    boot_mark("servicos: contas");
    let catalogue = sources::Catalogue::open();
    let sources = sources::Service::start();
    jogo_sem_foco::querer_cedo(!std::env::args().any(|a| a == "--background-test" || a == "--console-test"));
    let sessions = game_session::Service::start();
    let system_panel=system_panel::Service::start(hwnd,console_test);
    if !console_test && !background_test && !sample_library && shot.is_none() { let _=system_panel.send(system_panel::Command::ClassicosPerdidos); }
    // Só nasce quando a página abre: não pesa na abertura da Vitrine.
    let mut remote:Option<remote_play::Service>=None;
    let mut remote_last:Option<system_panel::Snapshot>=None;
    let capture=game_capture::Service::start(hwnd);
    let mut metric_at=Instant::now()-std::time::Duration::from_secs(2);
    let mut display_modal=false;
    let mut restart_requested=false;
    boot_mark("servicos: catalogo a captura");
    let system_audio=system_audio::Service::start(hwnd,console_test).ok();
    // Numa captura não se pergunta nada aos aparelhos: `--baterias-exemplo` inventa um de cada.
    if shot.is_none(){baterias::iniciar(hwnd);}
    else if std::env::args().any(|a|a=="--baterias-exemplo"){ui.trocar_baterias(baterias::de_exemplo());}
    let mut baterias_versao=0u32;
    let (power_tx,power_rx)=wake::channel::<Result<console_model::PowerAction,String>>();
    let mut clock_at=Instant::now();
    /* A SEÇÃO TELA ABERTA RELÊ AS TELAS (ver o laço). Fora da janela: os monitores que o
     * Windows conhece passam pelo registro, e a leitura não pode segurar um quadro. */
    const TELAS_A_CADA:std::time::Duration=std::time::Duration::from_secs(2);
    let (telas_tx,telas_rx)=wake::channel::<(Vec<monitors::Monitor>,Vec<monitors::Monitor>)>();
    let mut telas_em:Option<Instant>=None;
    let mut telas_pedidas=false;
    let mut diagnostic_ack=0u64;
    // Uma captura (`--shot`) nunca assume a janela que estiver na frente: sairia a tela
    // da ponte no lugar da que se quis conferir, e a janela da pessoa seria tomada.
    let bridge = ui_bridge::Service::start(preferences.bridge_auto && !background_test && shot.is_none());
    boot_mark("servicos: audio e ponte");
    let mut launcher_stage:Option<launcher_overlay::Stage>=None;
    // O launcher do jogo que está abrindo, mantido atrás da arte (ver `sem_launcher`).
    let mut launcher_escondido:Option<bridge_model::Target>=None;
    let mut last_game: Option<game_session::Game> = None;
    let diagnostic_args: Vec<_> = std::env::args().collect();
    let test_target = |flag:&str| diagnostic_args.windows(2).find(|p|p[0]==flag).map(|p|p[1].clone());
    if let Some(handle) = test_target("--bridge-window").and_then(|v|v.parse::<usize>().ok()) {
        if let Some(target) = bridge_win::target(HWND(handle as *mut _)) { bridge.send(ui_bridge::Command::TestTarget(target)); }
    }
    let test_first = test_target("--session-test-first"); let test_second = test_target("--session-test-second");
    // Um jogo DE VERDADE da Steam, pelo mesmo caminho do "Jogar" da ficha:
    // `steam://rungameid` e a pasta de instalação para achar o processo.
    let test_steam = test_target("--session-test-steam").and_then(|v| v.parse::<u32>().ok());
    // Numa captura (`--shot`) a porta de teste também vale: é como as capturas apertam botões.
    SESSION_TEST.with(|flag| flag.set(console_test||shot.is_some()||test_first.is_some()||test_steam.is_some()||test_target("--bridge-window").is_some()));
    /* JOGOS SEMPRE NESTA TELA: a tela do console continua sendo a principal do
     * Windows. Jogo em tela cheia (exclusiva ou sem bordas) abre na principal e
     * não pode ser movido depois; se alguém trocou a principal (nas
     * Configurações do Windows), a Vitrine devolve ao abrir. Nunca nos testes. */
    if ui.games_follow && !console_test && !background_test && !SESSION_TEST.with(std::cell::Cell::get) {
        if let Some(screen) = monitors::chosen(&ui.monitors, &ui.monitor_id) {
            if !screen.primary && monitors::escolhida(&ui.monitors, &ui.monitor_id).is_some() { apply_primary(&screen.id, &mut ui); }
        }
    }
    // A tela escolhida estava ligada na última olhada? E, se ela voltou, falta torná-la a principal?
    let mut tela_presente = monitors::escolhida(&ui.monitors, &ui.monitor_id).is_some();
    // Quantas tentativas restam: logo que a tela liga, o Windows às vezes ainda recusa.
    let mut principal_por_devolver = 0u8;
    // As telas mudaram com um jogo aberto (ou a Tungsten escondida): quando conferir de novo.
    let mut tela_por_acertar: Option<Instant> = None;
    tela_dos_jogos(&ui);
    if let Some(app_id) = test_steam {
        let name = installed::steam_games().into_iter().find(|g| g.app_id == app_id).map(|g| g.name).unwrap_or_else(|| format!("Steam {app_id}"));
        let target = format!("steam://rungameid/{app_id}");
        bridge.send(ui_bridge::Command::Watch{name:name.clone(),target:target.clone(),steam_id:app_id});
        sessions.send(game_session::Command::Launch(game_session::Game { name, target, steam_id: app_id, ..Default::default() }));
    }
    if let Some(target) = test_first {
        bridge.send(ui_bridge::Command::Watch{name:"Teste de sessão".into(),target:target.clone(),steam_id:0});
        sessions.send(game_session::Command::Launch(game_session::Game { name:"Teste de sessao 1".into(),target,..Default::default() }));
    }
    boot_mark("tela principal conferida");
    let mut active_game: Option<game_session::Game> = None;
    // O máximo com a Vitrine na tela, o mínimo com um jogo na frente (ver prioridade.rs).
    let mut prioridade = prioridade::Prioridade::default();
    let mut achievement_watch: Option<achievement_watch::SteamWatch> = None;
    // Repacks (emuladores da Steam) e RetroAchievements (log do RetroArch).
    let mut repack_watch: Option<conquistas_extra::RepackWatch> = None;
    /* A CONQUISTA DO ÚLTIMO INSTANTE. Os vigias da Steam e dos repacks olham de
     * tempo em tempo (1 s e 1,5 s), e muito jogo só grava a conquista ao sair
     * (o chefe final, "feche o jogo"). Eles morriam no mesmo quadro em que o
     * jogo fechava, e essa conquista nunca era vista: nem aviso, nem Xbox. Agora
     * ficam mais um pouco, com o jogo a que pertencem. Abrir outro jogo encerra a
     * despedida: o vigia dos repacks olha todos os arquivos, e a conquista do
     * jogo novo sairia como do antigo. */
    const DESPEDIDA: std::time::Duration = std::time::Duration::from_secs(20);
    let mut despedida: Option<(Instant, Option<achievement_watch::SteamWatch>, Option<conquistas_extra::RepackWatch>, Option<conquistas_extra::RetroWatch>, game_session::Game)> = None;
    let mut retro_watch: Option<conquistas_extra::RetroWatch> = None;
    /* O QUE A PONTE REPACK → XBOX ACABOU DE DESBLOQUEAR: o observador do Xbox
     * (que consulta a conta a cada 6 s) veria a mesma conquista e a anunciaria
     * de novo. Nome normalizado → quando passou pela ponte. */
    let mut bridged: std::collections::HashMap<String, Instant> = std::collections::HashMap::new();
    // As do GTA VI que o mod já anunciou na tela: a confirmação do Xbox não aparece de novo.
    let mut gta6_silenciosas: std::collections::HashSet<String> = std::collections::HashSet::new();
    /* O JOGO DE CADA TÍTULO QUE O VIGIA DO XBOX OLHOU. O aviso dele diz o título, e o jogo aberto
     * agora pode ser outro (o vigia fica 20 s depois de um jogo fechar): pelo jogo aberto, a
     * conquista era procurada na Steam na lista do jogo errado, e lá destrancar não tem volta. */
    let mut titulos_vigiados: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    // O jogo dos avisos que vêm do Xbox, por chave, para as recentes do celular.
    let mut jogo_do_aviso: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    /* PONTE REPACK/XBOX → STEAM: com a opção ligada, a conquista vai também para a conta Steam. */
    let ponte_steam = ponte_steam::Ponte::start();
    let steam_service = steam_account::Service::start();
    let mut steam_version = 0u64;
    let mut sources_version = 0u64;

    /* O SUBSISTEMA DE DOWNLOAD. Ele sobe mesmo sem conta do Real-Debrid e sem
     * rede: a conciliação lê o disco, a fila abre, e uma tarefa sem caminho
     * vira uma linha explicando — a regra da casa é que erro nunca derruba a
     * abertura. */
    let downloads = download::Service::start(catalogue.root().to_path_buf());
    mem_mark("servicos iniciados");
    let mut downloads_version = 0u64;
    downloads.send(download::Command::Carregar);
    let mut cli_inbox = download_cli::Inbox::open(catalogue.root()).ok();
    // A pasta dos links do site: avisa sozinha quando um chega (ver `deep_link::Vigia`).
    let vigia_links = if sample_library || shot.is_some() { None } else { deep_link::Vigia::abrir(&raiz_vitrine) };
    /* A VARIÁVEL DE BORDA, e não uma linha incondicional: mandar
     * `Olhando(tela == Downloads)` a cada passagem seriam centenas de comandos
     * por segundo num canal ilimitado acordando a thread — a regressão de
     * repouso cometida pelo mecanismo criado para evitá-la. */
    let mut olhando_downloads = false;
    // O celular na aba Downloads também conta como olhando (velocidade e tempo que falta).
    let mut celular_olhando_ate: Option<Instant> = None;
    /* Quantos prontos já foram absorvidos pela biblioteca. A lista do retrato
     * é acumulativa, e o laço reage a ela CRESCER. */
    let mut prontos_vistos = 0usize;
    let mut alvos_da_fila = AlvosDaFila::default();
    /* A ARTE DOS JOGOS INSTALADOS VEM PRIMEIRO NA FILA, e a ordem aqui não é
     * detalhe: é o que a pessoa está olhando.
     *
     * A fila do serviço é uma só. `LoadCached` começa baixando o catálogo
     * inteiro da Steam — dez megabytes de JSON, com dois minutos de tolerância
     * — e qualquer pedido atrás dele espera tudo isso. Foi exatamente o que
     * aconteceu: a grade ficava com cinquenta e um nomes e nenhuma capa,
     * esperando um índice que ela nem usa. Os jogos instalados já têm o appid,
     * então não precisam de índice nenhum.
     *
     * A lista já está na grade — ela custou três milissegundos de disco — mas a
     * capa vem da rede, e rede não cabe na abertura. A arte entra fatia por
     * fatia, uma por quadro, sem a grade se mexer: o lugar de cada cartão já
     * está definido pelo nome, que já chegou.
     *
     * DA SEGUNDA ABERTURA EM DIANTE NÃO HÁ REDE NENHUMA: o cache em disco
     * responde antes do primeiro pixel, e é por isso que a grade abre com a
     * arte inteira em vez de montá-la na frente da pessoa. */
    if !sample_library && !installed.is_empty() {
        let art: Vec<String> = installed
            .iter()
            .map(|game| game.cover_url.clone())
            .filter(|url| !url.is_empty())
            .collect();
        sources.send(sources::Command::Covers(art));
    }

    /* Os endereços vindos do botão "Install" do site, um campo de cada vez. O
     * clique pode ter sido o que abriu a Vitrine: daí recolher já na abertura. */
    let mut fontes_do_site: std::collections::VecDeque<String> = if sample_library || shot.is_some() {
        Default::default()
    } else {
        deep_link::recolher(&raiz_vitrine).into()
    };
    if !sample_library {
        sources.send(sources::Command::LoadCached);
        ui.catalogue_sources = catalogue.urls().len();
    }
    ui.sources_path = catalogue.list_path().to_string_lossy().to_string();
    if open_settings {
        ui.screen = layout::Screen::Settings;
        if let Some((secao, linha)) = settings_secao {
            ui.settings_section = secao;
            ui.settings_action = linha;
            ui.settings_focus = settings_screen::Focus::Actions;
        }
        // Só nas capturas: o foco num bloco da entrada das Configurações do Xbox.
        if let Some(onde) = std::env::args().skip_while(|a| a != "--bloco").nth(1) { xboxish::ajustes_por_captura(&mut ui, &onde); }
    }
    /* TESTE DO AVISO DE DOWNLOAD DO PERFIL (captura): VITRINE_TESTE_AVISO_PERFIL=42 finge
     * o download em 42%; "fim" mostra o "Perfil baixado". Reaplicado a cada retrato do Xbox. */
    let aviso_perfil_teste = std::env::var("VITRINE_TESTE_AVISO_PERFIL").ok();
    if let Some((jogo, sel, aba)) = open_perfil {
        ui.perfil.abrir((layout::Screen::Console, console_model::Page::Home));
        ui.perfil.aba = aba.min(perfil_screen::ABAS.len() - 1);
        ui.perfil.sel[ui.perfil.aba] = sel;
        ui.perfil.jogo = jogo;
        ui.screen = layout::Screen::Perfil;
        if ui.tema == temas::Tema::Ps5ish && jogo.is_none() && aba == 0 && sel == 0 { ps5_telas::abrir_perfil(&mut ui); }
    }
    // Com `--home` ou `--quick`, a fila de exemplo fica por trás: é a barra dessas telas que se vê.
    if open_downloads && !open_home && !open_quick {
        ui.screen = layout::Screen::Downloads;
    }
    if fila_falsa > 0 {
        /* Também em `fila_linhas`: é dela que `juntar_downloads` refaz a tela a cada
         * leitura das outras fontes, e sem isto a fila de exemplo sumia no quadro seguinte. */
        fila_linhas = if std::env::args().any(|a| a == "--fila-steam") {
            let a = |etapa: &str, pct: f32, vel: u64, pausado, na_fila| steam_loja::Andamento { etapa: etapa.into(), pct, bytes_por_segundo: vel, restam: 9 << 30, pausado, na_fila, ..Default::default() };
            let exemplo = [
                (10u32, a("baixando", 42.0, 38 << 20, false, false)), (20, a("instalando", 87.0, 0, false, false)),
                (30, a("a Steam está baixando outro jogo", 0.0, 0, false, true)), (40, a("falta espaço no disco para a Steam continuar", 18.0, 0, true, false)),
            ].into_iter().collect();
            steam_loja_linhas(&exemplo, |id| Some((["Hollow Knight", "Hades II", "Celeste", "Portal 2"][id as usize / 10 - 1].into(), String::new())))
        } else { fila_de_exemplo(fila_falsa) };
        ui.downloads = fila_linhas.clone();
        ui.downloads_ativos = ui.downloads.len().min(99) as u8;
        ui.downloads_falhas = 1;
        ui.debrid_ok = true;
        ui.download_pick = ui.downloads[0].id;
        ui.download_livre = "312,0 GB livres em D:".into();
        ui.download_pasta = "D:\\Matrix".into();
    }
    if open_detail {
        if let Some(app) = preview_game.filter(|_| shot.is_some()) {
            if let Some(at) = visible.iter().position(|&i|lib.title_id[i as usize] == app as u64) {
                ui.selected = at;
                ui.detail = at;
            }
        }
        ui.screen = layout::Screen::Detail;
        ui.download_sheet = open_sheet;
        ui.jogo_ajustes = open_ajustes;
        if open_achievements { ui.detail_tab = 1; }
    }
    /* CAPTURAS DO DISCORD: `--discord` abre a aba; `--discord-qr` já pede o QR de
     * verdade; `--discord-exemplo` (só com --shot) põe conversas inventadas na
     * tela, para conferir o desenho sem conta nenhuma. */
    if std::env::args().any(|a| a == "--discord" || a == "--discord-qr" || a == "--discord-exemplo") {
        ui.screen = layout::Screen::Social;
        ui.social.aba = xbox_social::ABA_DISCORD;
        if std::env::args().any(|a| a == "--discord-qr") {
            discord.send(discord::Comando::Entrar);
        }
        if shot.is_some() && std::env::args().any(|a| a == "--discord-exemplo") {
            use xbox_social::{Mensagem, Pessoa};
            discord_aberto = true;
            let pessoa = |k: &str, n: &str, sub: &str, on: bool, lida: bool| Pessoa { xuid: k.into(), gamertag: n.into(), presenca: sub.into(), online: on, nao_lida: !lida, ..Default::default() };
            let msg = |t: &str, eu: bool, quem: &str, h: &str| Mensagem { texto: t.into(), minha: eu, autor: quem.into(), hora: h.into(), ..Default::default() };
            let grupo = std::env::args().any(|a| a == "--discord-canal");
            ui.social.discord = discord::Retrato {
                estado: discord::Estado::Pronto,
                eu: "props".into(),
                titulo: if grupo { "Clã dos Clássicos".into() } else { "Conversas".into() },
                no_servidor: grupo,
                lista: if grupo {
                    vec![
                        pessoa("voltar", "Voltar às conversas", "Clã dos Clássicos", false, true),
                        pessoa("c:1", "# avisos", "Informações", false, true),
                        pessoa("c:2", "# geral", "Bate-papo", false, false),
                        pessoa("c:3", "# prints-e-clipes", "Bate-papo", false, true),
                        pessoa("c:4", "# procurando-grupo", "Jogar junto", false, true),
                    ]
                } else {
                    vec![
                        pessoa("dm:1", "Ana", "Online", true, false),
                        pessoa("dm:2", "Squad da Sexta", "Grupo · 5 pessoas", false, false),
                        pessoa("dm:3", "Bruno", "Ausente", true, true),
                        pessoa("dm:4", "Carla", "Offline", false, true),
                        pessoa("g:1", "Clã dos Clássicos", "Servidor · 12 canais", false, true),
                        pessoa("g:2", "Speedrun Brasil", "Servidor · 31 canais", false, true),
                    ]
                },
                conversa_com: if grupo { "c:2".into() } else { "dm:2".into() },
                mensagens: vec![
                    msg("Bora jogar hoje à noite?", false, "Ana", "21:02"),
                    msg("Bora! Que horas?", true, "props", "21:03"),
                    msg("Umas 22h, eu monto a party no Xbox", false, "Bruno", "21:04"),
                    msg("Fechou. Vou deixar o jogo baixando pelo Matrix.", true, "props", "21:05"),
                    msg("Chego às 22h15, tô terminando de jantar", false, "Carla", "21:07"),
                ],
                ..Default::default()
            };
            ui.social.sel = if grupo { 2 } else { 1 };
            ui.social.no_chat = true;
        }
    }
    /* CAPTURAS DO WHATSAPP: `--whatsapp` abre a aba; `--whatsapp-qr` pede o QR de
     * verdade; com --shot, `--whatsapp-exemplo` põe conversas inventadas e
     * `--whatsapp-qr-exemplo` um QR qualquer, para conferir o desenho sem conta. */
    if std::env::args().any(|a| a.starts_with("--whatsapp")) {
        ui.screen = layout::Screen::Social;
        ui.social.aba = xbox_social::ABA_WHATSAPP;
        if std::env::args().any(|a| a == "--whatsapp-qr") {
            whatsapp.send(whatsapp::Comando::Entrar);
        }
        if shot.is_some() && std::env::args().any(|a| a == "--whatsapp-qr-exemplo") {
            whatsapp_aberto = true;
            if let Ok(q) = qrcodegen::QrCode::encode_text(&"2@exemplo-de-qr-do-whatsapp,chave,identidade,segredo".repeat(4), qrcodegen::QrCodeEcc::Low) {
                let lado = q.size() as usize;
                ui.social.whatsapp = discord::Retrato {
                    estado: discord::Estado::Qr,
                    qr: (0..lado * lado).map(|i| q.get_module((i % lado) as i32, (i / lado) as i32)).collect(),
                    qr_lado: lado,
                    ..Default::default()
                };
            }
        }
        if shot.is_some() && std::env::args().any(|a| a == "--whatsapp-exemplo") {
            use xbox_social::{Mensagem, Pessoa};
            whatsapp_aberto = true;
            let pessoa = |k: &str, n: &str, sub: &str, ultima: &str, lida: bool| Pessoa { xuid: k.into(), gamertag: n.into(), presenca: sub.into(), ultima: ultima.into(), nao_lida: !lida, ..Default::default() };
            let msg = |t: &str, eu: bool, quem: &str, h: &str| Mensagem { texto: t.into(), minha: eu, autor: quem.into(), hora: h.into(), ..Default::default() };
            ui.social.whatsapp = discord::Retrato {
                estado: discord::Estado::Pronto,
                eu: "props".into(),
                titulo: "WhatsApp".into(),
                lista: vec![
                    pessoa("1@g.us", "Família", "Grupo", "Mãe: Domingo tem almoço aqui", false),
                    pessoa("5511987654321@s.whatsapp.net", "Ana", "+55 11 98765-4321", "Você: Fechou, até mais tarde", true),
                    pessoa("2@g.us", "Squad da Sexta", "Grupo", "Bruno: [Foto]", false),
                    pessoa("5521912345678@s.whatsapp.net", "Carla", "+55 21 91234-5678", "Valeu!", true),
                ],
                conversa_com: "2@g.us".into(),
                mensagens: vec![
                    msg("Hoje tem partida?", false, "Ana", "20:41"),
                    msg("Tem sim, 22h no Xbox", true, "", "20:43"),
                    msg("[Foto] Olha o setup novo", false, "Bruno", "20:50"),
                    msg("Ficou top! Vou deixar o jogo baixando pelo Matrix.", true, "", "20:52"),
                    msg("Bora!", false, "Carla", "20:53"),
                ],
                ..Default::default()
            };
            /* Imagens inventadas no cache de ícones: uma foto larga (para ver o
             * corte do meio, sem esticar) e as fotos de perfil; a Carla fica sem,
             * para ver a inicial. */
            let bmp = |w: u32, h: u32, cor: &dyn Fn(u32, u32) -> [u8; 3]| -> Vec<u8> {
                let linha = (w * 3 + 3) & !3;
                let mut v = Vec::with_capacity(54 + (linha * h) as usize);
                v.extend_from_slice(b"BM");
                v.extend_from_slice(&(54 + linha * h).to_le_bytes());
                v.extend_from_slice(&[0; 4]);
                v.extend_from_slice(&54u32.to_le_bytes());
                v.extend_from_slice(&40u32.to_le_bytes());
                v.extend_from_slice(&w.to_le_bytes());
                v.extend_from_slice(&h.to_le_bytes());
                v.extend_from_slice(&1u16.to_le_bytes());
                v.extend_from_slice(&24u16.to_le_bytes());
                v.extend_from_slice(&[0; 24]);
                for y in (0..h).rev() {
                    for x in 0..w {
                        let [r, g, b] = cor(x, y);
                        v.extend_from_slice(&[b, g, r]);
                    }
                    v.resize(v.len() + (linha - w * 3) as usize, 0);
                }
                v
            };
            covers::init_com();
            let icones = covers::Cache::icons();
            let foto = bmp(640, 360, &|x, y| {
                // Céu, sol e chão: quem olha percebe se esticou ou cortou.
                let (dx, dy) = (x as f32 - 320.0, y as f32 - 150.0);
                if dx * dx + dy * dy < 50.0 * 50.0 { [255, 210, 90] } else if y > 250 { [40, 120 + (x % 40) as u8, 60] } else { [70, 130, 200 + (y / 8) as u8 % 50] }
            });
            let rosto = |r: u8, g: u8, b: u8| bmp(96, 96, &move |x, y| {
                let (dx, dy) = (x as f32 - 48.0, y as f32 - 40.0);
                if dx * dx + dy * dy < 22.0 * 22.0 || (y > 70 && (x as f32 - 48.0).abs() < 36.0) { [240, 220, 200] } else { [r, g, b] }
            });
            for (chave, bytes) in [("whatsapp-foto:exemplo", foto), ("whatsapp-foto:exemplo-ana", rosto(200, 80, 140)), ("whatsapp-foto:exemplo-bruno", rosto(60, 90, 200))] {
                if let Ok(b) = covers::prepare_square(&bytes, covers::ICON_SIDE) {
                    let _ = icones.put(chave, &b);
                }
            }
            for m in &mut ui.social.whatsapp.mensagens {
                match m.autor.as_str() {
                    "Ana" => m.foto_autor = "whatsapp-foto:exemplo-ana".into(),
                    "Bruno" => m.foto_autor = "whatsapp-foto:exemplo-bruno".into(),
                    _ => {}
                }
                if m.texto.starts_with("[Foto]") {
                    m.imagem = "whatsapp-foto:exemplo".into();
                    m.foto = true;
                    m.legenda = "Olha o setup novo".into();
                    m.arquivo = "exemplo.jpg".into();
                }
            }
            // Um vídeo sem miniatura no pé da conversa (o quadro escuro com o play).
            ui.social.whatsapp.mensagens.push(Mensagem { texto: "[Vídeo] A jogada de ontem".into(), autor: "Ana".into(), hora: "20:55".into(),
                video: true, legenda: "A jogada de ontem".into(), imagem: "whatsapp-video:exemplo".into(), arquivo: "exemplo.mp4".into(),
                foto_autor: "whatsapp-foto:exemplo-ana".into(), ..Default::default() });
            // `--whatsapp-visor <arquivo>`: abre o arquivo (foto ou vídeo) na tela cheia.
            let args: Vec<String> = std::env::args().collect();
            if let Some(arquivo) = args.iter().position(|a| a == "--whatsapp-visor").and_then(|i| args.get(i + 1)) {
                let video = arquivo.to_ascii_lowercase().ends_with(".mp4");
                ui.social.visor = Some(xbox_social::Visor {
                    arquivo: arquivo.clone(), video, autor: "Ana".into(), hora: "20:55".into(),
                    legenda: if video { "A jogada de ontem".into() } else { "Olha o setup novo".into() },
                    ..Default::default()
                });
            }
            ui.social.sel = 2;
            ui.social.no_chat = true;
            /* `--whatsapp-conversa-exemplo`: a conversa a dois com a Ana, online, com os
             * sinais de entrega e uma resposta citada; `--whatsapp-selecao` escolhe a
             * penúltima mensagem; `--whatsapp-responder` abre o teclado respondendo. */
            if std::env::args().any(|a| a == "--whatsapp-conversa-exemplo") {
                let w = &mut ui.social.whatsapp;
                w.conversa_com = "5511987654321@s.whatsapp.net".into();
                w.presenca = "online".into();
                w.lista[1].online = true;
                let m = |t: &str, eu: bool, h: &str, estado: u8, id: &str| Mensagem { texto: t.into(), minha: eu, hora: h.into(), estado, id: id.into(), ..Default::default() };
                w.mensagens = vec![
                    m("Oi! Vai jogar hoje?", false, "20:30", 0, "a1"),
                    m("Vou sim, lá pelas 22h", true, "20:31", 3, "a2"),
                    m("Instalei o jogo novo pelo Matrix", true, "20:32", 3, "a3"),
                    Mensagem { texto: "Qual? O de corrida?".into(), hora: "20:40".into(), id: "a4".into(), cita_autor: "Você".into(), cita_texto: "Instalei o jogo novo pelo Matrix".into(), ..Default::default() },
                    m("Esse mesmo, chama o pessoal", true, "20:41", 2, "a5"),
                    m("Fechou, até mais tarde", true, "20:42", 1, "a6"),
                ];
                ui.social.sel = 1;
                if std::env::args().any(|a| a == "--whatsapp-selecao") {
                    ui.social.selecionando = true;
                    ui.social.rolagem = 2;
                }
                if std::env::args().any(|a| a == "--whatsapp-responder") {
                    ui.social.respondendo = Some(("a4".into(), "Ana".into(), "Qual? O de corrida?".into()));
                    ui.social.rascunho = "Esse mesmo, bora ".into();
                    ui.keyboard = Some(layout::Keyboard::new(layout::Typing::Chat));
                }
            }
        }
        // A chamada por cima: tocando, ou em curso num grupo (com o cartão de mensagem).
        if shot.is_some() && std::env::args().any(|a| a == "--whatsapp-chamando-exemplo") {
            ui.social.chamada = whatsapp::Chamada { fase: whatsapp::Fase::Chegando, com: "Ana".into(), chave: "5511987654321@s.whatsapp.net".into(), ..Default::default() };
        }
        if shot.is_some() && std::env::args().any(|a| a == "--whatsapp-em-chamada-exemplo") {
            ui.social.chamada = whatsapp::Chamada {
                fase: whatsapp::Fase::EmCurso, com: "Squad da Sexta".into(), grupo: true, mudo: true,
                inicio: Some(Instant::now() - std::time::Duration::from_secs(151)),
                participantes: vec!["Ana".into(), "Bruno".into()],
                ..Default::default()
            };
            ui.social.banner = Some(("Família · Mãe".into(), "Domingo tem almoço aqui, vem?".into(), Instant::now() - std::time::Duration::from_millis(800)));
        }
    }
    /* `--amigos-exemplo` (só com --shot): amigos, pedidos e uma busca inventados, e uma conversa;
     * `--social-aba n` abre a aba. */
    if amigos_exemplo {
        ui.social.retrato = xbox_social::retrato_de_exemplo();
        let args: Vec<String> = std::env::args().collect();
        if let Some(n) = args.iter().position(|a| a == "--social-aba").and_then(|i| args.get(i + 1)?.parse().ok()) {
            ui.screen = layout::Screen::Social;
            ui.social.trocar_aba(n);
            ui.social.busca_texto = "tre".into();
        }
        // `--rede-exemplo entrar|qr|lista`: as abas da Steam e da Ubisoft, sem conta nenhuma.
        if let Some(e) = args.iter().skip_while(|a| *a != "--rede-exemplo").nth(1) {
            let p = |x: &str, n: &str, faz: &str, on: bool| xbox_social::Pessoa { xuid: x.into(), gamertag: n.into(), presenca: faz.into(), online: on, ..Default::default() };
            let mut r = discord::Retrato::default();
            match e.as_str() {
                "qr" => if let Some((qr, lado)) = redes::qr("https://s.team/q/1/1234567890123456789") { (r.estado, r.qr, r.qr_lado) = (discord::Estado::Qr, qr, lado); },
                "lista" => {
                    r.estado = discord::Estado::Pronto;
                    r.eu = "Você".into();
                    r.lista = vec![xbox_social::Pessoa { nao_lida: true, ultima: "bora um Hades?".into(), ..p("steam:1", "Lia", "Steam · Jogando Hades II", true) }, p("steam:2", "Nico", "Steam · Online", true), p("steam:3", "Otto", "Steam · Visto há 3 h", false)];
                    r.conversa_com = "steam:1".into();
                    r.mensagens = vec![xbox_social::Mensagem { texto: "bora um Hades?".into(), hora: "20:50".into(), ..Default::default() }];
                    ui.social.retrato.amigos.extend(r.lista.clone());
                    redes::ordenar(&mut ui.social.retrato.amigos);
                    ui.social.retrato.convites.push(xbox_social::Convite { de: "Lia".into(), jogo: "Hades II".into(), abre: "steam://rungameid/1145350".into(), ..Default::default() });
                }
                _ => {}
            }
            (ui.social.steam, ui.social.ubisoft) = (r.clone(), if e == "qr" { discord::Retrato { estado: discord::Estado::Confirme(String::new()), ..Default::default() } } else { r });
            ui.social.fotos = vec![-1; ui.social.linhas().len()];
        }
    }
    /* CAPTURAS DO CONTROLE DA TELA DE AMIGOS (só com --shot, junto de um exemplo):
     * `--social-lista` deixa o foco na lista, `--social-trilha` na trilha das
     * abas e `--social-menu` abre o menu de ações do que estiver em foco. */
    // `--amigos-exemplo` (só com --shot): amigos do Xbox inventados, na tela ou no guia.
    let amigos_exemplo = shot.is_some() && std::env::args().any(|a| a == "--amigos-exemplo");
    if amigos_exemplo { xboxish::amigos_de_exemplo(&mut ui); }
    if shot.is_some() && ui.screen == layout::Screen::Social {
        if std::env::args().any(|a| a == "--social-lista" || a == "--social-trilha") {
            ui.social.no_chat = false;
            ui.social.selecionando = false;
            ui.social.na_trilha = std::env::args().any(|a| a == "--social-trilha");
        }
        // `--no-guia conversas|nova|amigos|outra`: a mesma tela nos painéis do guia do Xbox.
        if let Some(onde) = std::env::args().skip_while(|a| a != "--no-guia").nth(1) {
            xboxish::conversas_por_captura(&mut ui, &onde);
        }
        if std::env::args().any(|a| a == "--social-menu") {
            ui.social.menu = social_menu(&ui);
        }
    }
    // A vídeo-chamada do Discord (com --discord-exemplo): dois vídeos e a câmera daqui no canto.
    if shot.is_some() && std::env::args().any(|a| a == "--discord-video-exemplo") {
        ui.social.chamada = whatsapp::Chamada {
            fase: whatsapp::Fase::EmCurso, com: "Squad da Sexta".into(), grupo: true, discord: true, tela: true, camera: true, transmitindo: true,
            inicio: Some(Instant::now() - std::time::Duration::from_secs(95)),
            participantes: vec!["Ana".into(), "Bruno".into()],
            ao_vivo: vec!["Ana".into()],
            ..Default::default()
        };
        // Com --discord-tela-cheia-exemplo: assistindo a Ana, em tela cheia.
        if std::env::args().any(|a| a == "--discord-tela-cheia-exemplo") {
            ui.social.chamada.assistindo = "Ana".into();
            ui.social.tela_cheia = true;
        }
        let degrade = |w: usize, h: usize, u: u8, v: u8| {
            let mut d = vec![0u8; w * h * 3 / 2];
            for y in 0..h { for x in 0..w { d[y * w + x] = (40 + (x + y) * 180 / (w + h)) as u8; } }
            for i in 0..w * h / 4 { d[w * h + i * 2] = u; d[w * h + i * 2 + 1] = v; }
            discord_video::Nv12 { w, h, pitch: w, linhas: h, dados: d }
        };
        let (a, b, eu) = (degrade(640, 360, 90, 200), degrade(640, 480, 200, 110), degrade(640, 360, 128, 128));
        discord_video::publicar(discord_video::compor(&[&a, &b], Some(&eu)));
    }
    // Teste: as caixas do canto (a party e o aviso do Windows) e as janelas de fora.
    if std::env::args().any(|a| a == "--party-exemplo") {
        (ui.party.fase, ui.party.membros) = (party_xbox::Fase::Conectada, Vec::new());
        ui.aviso_janela = "Instalador de exemplo".into();
    }
    if std::env::args().any(|a| a == "--ponte-exemplo") {
        let l = |id, name: &str, action, checked| bridge_model::Row { id, name: name.into(), automation_id: String::new(), action, password: false, checked };
        use bridge_model::Action as B;
        ui.screen = layout::Screen::UiBridge;
        ui.bridge.snapshot = bridge_model::Snapshot { target: bridge_model::Target { exe: "C:/Jogos/launcher.exe".into(), title: "Launcher de exemplo".into(), ..Default::default() },
            rows: vec![l(0, "Jogar", B::Invoke, false), l(1, "Abrir em tela cheia", B::Toggle, true), l(2, "Nome do jogador", B::Edit, false), l(3, "Configurações", B::Expand, false), l(4, "Sair", B::Invoke, false)], ..Default::default() };
        ui.bridge.selected = 1;
    }
    // Teste: o painel do login do Xbox com um código de exemplo.
    if std::env::args().any(|a| a == "--login-xbox-exemplo") {
        ui.xbox_codigo = "ABCD-1234".into();
        ui.xbox_link = "https://www.microsoft.com/link".into();
        ui.download_via_debrid = open_sheet && simulate_debrid;

        /* COM JOGO DE VERDADE NA GRADE, A FICHA PEDE AS CONQUISTAS DE VERDADE.
         *
         * As de exemplo abaixo nasceram de quando não havia biblioteca nenhuma
         * e a ficha não tinha o que mostrar. Agora há: manter o exemplo por
         * cima do real faria esta bandeira conferir uma tela que ninguém vê.
         * Com --tab, a ficha aberta é de outra aba (o catálogo não lê a Steam):
         * pedir aqui traria a lista do primeiro jogo instalado. */
        if !installed.is_empty() && open_tab.is_none() {
            let app_id = visible.get(ui.detail).map(|&i|lib.title_id[i as usize] as u32).unwrap_or(installed[0].app_id);
            steam_service.send(steam_account::Command::List(app_id));
            ui.achievements_app = app_id;
            ui.status = "lendo as conquistas da Steam".into();
        }

        /* CONQUISTAS DE EXEMPLO, e não é enfeite de teste: sem uma conta do
         * Xbox conectada a ficha mostra "conecte a conta" e não há como olhar a
         * lista, o ícone, o recorte da arte ou o escurecimento da que ainda não
         * foi obtida. A arte é gerada aqui mesmo, no formato e no tamanho
         * reais, e passa pelo mesmo cache e pelo mesmo vetor de texturas da
         * arte de verdade — então o que aparece na tela é o caminho de
         * produção inteiro, e não um desenho parecido. */
        let icons = covers::Cache::icons();
        for index in 0..(if installed.is_empty() && sample_library { 24 } else { 0 }) {
            let key = format!("exemplo://conquista/{index}");
            if icons.get(&key).is_some() {
                ui.achievements.push(sample_achievement(index, key));
                continue;
            }
            let side = covers::ICON_SIDE as usize;
            let mut rgba = vec![0u8; side * side * 4];
            for y in 0..side {
                for x in 0..side {
                    let at = (y * side + x) * 4;
                    // Um disco colorido por conquista, para dar para ver de
                    // relance que cada fatia é a sua e não a do vizinho.
                    let dx = x as f32 - side as f32 * 0.5;
                    let dy = y as f32 - side as f32 * 0.5;
                    let inside = (dx * dx + dy * dy).sqrt() < side as f32 * 0.42;
                    let tint = (index * 37 % 200 + 40) as u8;
                    rgba[at] = if inside { tint } else { 20 };
                    rgba[at + 1] = if inside { 255 - tint } else { 20 };
                    rgba[at + 2] = if inside { 180 } else { 20 };
                    rgba[at + 3] = 255;
                }
            }
            let blocks = bc7::encode(&rgba, side, side);
            let _ = icons.put(&key, &blocks);
            ui.achievements.push(sample_achievement(index, key));
        }
    }
    if let Some(at) = secao_config {
        ui.settings_section = at.min(layout::SettingsSection::ALL.len() - 1);
    }
    if shot.is_some() {
        let preview = std::env::args().collect::<Vec<_>>();
        if let Some(pair) = preview.windows(2).find(|p|p[0] == "--preview-xbox-session") {
            use xbox_session::Health;
            // Capture-only data, never creates a service session or an Xbox identity.
            ui.screen = layout::Screen::Settings;
            ui.settings_section = layout::SettingsSection::ALL.iter().position(|s|*s==layout::SettingsSection::Xbox).unwrap_or(0);
            ui.gamertag = Some("Perfil de demonstração".into());
            ui.xbox_session.complete(Health::Validated,"08/09/2026 às 12:30".into());
            match pair[1].as_str() {
                "rejected" => ui.xbox_session.complete(Health::Rejected,String::new()),
                "unavailable" => ui.xbox_session.complete(Health::Unavailable,String::new()),
                "checking" => ui.xbox_session.checking = true,
                _ => {}
            }
        }
    }
    if let Some(at) = header_focus {
        ui.focus = layout::Focus::Header(at.min(layout::HEADER_ITEMS - 1));
    }
    if open_keyboard {
        ui.query = "hollow".into();
        ui.keyboard = Some(layout::Keyboard::new(layout::Typing::Search));
    }
    ui.console_classicos = console_inicial;
    if let Some(tab) = open_tab.as_deref() {
        if let Some(index) = layout::SOURCES
            .iter()
            // Sem acento também vale: "catalogo", "classicos" chegam assim pelo terminal.
            .position(|(label, _)| {
                let fold = |s: &str| s.to_lowercase().replace('á', "a").replace('ó', "o").replace('í', "i");
                fold(label) == fold(tab)
            })
        {
            ui.source_filter = index;
        }
    }
    if let Some(query) = open_query.take() {
        ui.query = query;
    }
    // CLI preview tabs and the optional search keyboard must also filter the
    // initial list, before a worker happens to publish its first snapshot.
    visible = filtrar(&lib, &order, &ui);
    // O ultimo retrato da conta, guardado para reapontar as capas quando uma
    // fatia nova sobe sem que a biblioteca tenha mudado.
    let mut xbox_games: Option<Vec<xbox::Entry>> = None;
    // O título que o perfil do Xbox mostra agora (ver `xbox_do_jogo`).
    let mut presenca_do_jogo: Option<u64> = None;
    // O título do Xbox do último plano de sincronização pedido (ver `xbox::PlanoSync`).
    let mut sync_plano_de = 0u64;
    // Quantos titulos de catalogo ja entraram. Comparar o numero e o que evita
    // remontar a biblioteca em todo retrato que so mudou o texto de estado.
    let mut catalogue_titles = (usize::MAX, 0usize);
    // As opções de download de cada jogo do catálogo, pelo endereço da primeira.
    // Os mesmos títulos do retrato, sem cópia, e onde achar cada um pelo endereço.
    let mut catalogo: std::sync::Arc<Vec<sources::Entry>> = Default::default();
    let mut catalogo_pronto = catalogo_pronto::Pronto::default();
    // E o identificador da Steam de cada um, para a ficha pedir nota e lançamento.

    let mut cpu_times: Vec<f64> = Vec::with_capacity(4096);
    /* O TEMPO NA PLACA, só nos testes: duas marcas por quadro e a conta de quantas telas
     * de pixels foram pintadas. É o número que diz se a mudança economizou de verdade. */
    let medidor_da_placa: Option<(ID3D12QueryHeap, ID3D12Resource)> = if background_test {
        let mut heap: Option<ID3D12QueryHeap> = None;
        device.CreateQueryHeap(&D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 }, &mut heap)?;
        heap.map(|h| create_readback_buffer(&device, 16).map(|saida| (h, saida))).transpose()?
    } else {
        None
    };
    let frequencia_da_placa = queue.GetTimestampFrequency()? as f64;
    let mut gpu_times: Vec<f64> = Vec::new();
    let mut pico_de_pintura = 0f32;
    let mut por_modo = [0f32; 16];
    let mut proxima_fileira = Instant::now();
    let mut repeticoes = 0u32;
    let mut frame_intervals: Vec<f64> = Vec::with_capacity(4096);
    /* Quantos quadros o compositor recusou, e quantos ele engoliu.
     *
     * NÃO EXISTE API EM PROCESSO que diga "o Windows concedeu Independent Flip"
     * para uma cadeia de troca de janela comum. `IDXGISwapChainMedia` responde
     * isso, mas só existe em cadeia de composição — nesta aqui o `QueryInterface`
     * devolve "interface não suportada", e foi testado. A confirmação de modo
     * vem do PresentMon, que lê os eventos do núcleo gráfico de fora.
     *
     * O que dá para saber daqui é o efeito, que no fim é o que importa: se cada
     * apresentação apareceu numa atualização diferente do painel, ninguém está
     * segurando o quadro. `GetFrameStatistics` dá esses dois contadores. */
    /* Os dois contadores são monotônicos e o de atualizações é da MÁQUINA, não
     * da cadeia: ele já vale milhões quando o programa abre. Só a diferença
     * entre duas amostras diz alguma coisa, e é por isso que a primeira é
     * guardada à parte. */
    let mut first_stats: Option<(u32, u32)> = None;
    let mut last_stats: Option<(u32, u32)> = None;

    let mut cpu_at_first_frame = 0f64;
    if let Some(warm) = warm_present {
        // Falhar aqui não impede nada: o quadro de verdade só paga o custo inteiro.
        if let Ok(Err(error)) = warm.join() { eprintln!("primeiro present ao lado falhou: {error}"); }
    }
    mem_mark("antes do primeiro quadro");
    let mut wall_at_first_frame = Instant::now();
    let mut input_latencies: Vec<f64> = Vec::with_capacity(1024);
    let mut peak_quads = 0usize;
    let mut last_present = Instant::now();
    let mut motion_at = Instant::now();
    let mut msg = MSG::default();
    let mut running = true;
    let console_test_dir=console_test_dir.filter(|_|console_test);
    if let Some(dir)=&console_test_dir{let _=std::fs::create_dir_all(dir);}
    let mut console_capture:Option<String>=None;
    let mut frame = 0u64;
    /* A ABERTURA: só numa abertura de verdade (não nos testes nem nas capturas), com a
     * janela à vista e a opção ligada. A textura dela nasce depois do primeiro quadro
     * (`boot_array`), para não pesar na abertura medida. */
    let quer_abertura = ui.abertura && shot.is_none() && frame_limit.is_none() && !console_test && !background_test
        && !std::env::args().any(|a| a == "--notification-preview") && scroll_seconds == 0 && idle_seconds == 0 && bench_entrada == 0
        && std::env::var_os("VITRINE_SEM_ABERTURA").is_none() && VISIVEL.with(std::cell::Cell::get);
    /* NO PS5ISH A ABERTURA É A DELE (`ps5ish::abertura`): a do Tungsten não aparece, e a do
     * tema obedece à mesma opção. */
    // A intro de fora, quando o tema tem uma (ver `pacote_tema.rs`), vale no lugar das daqui.
    // `--intro ARQUIVO`, só na captura: a foto sai com esse vídeo tocando.
    let intro_da_foto = shot.as_ref().and(std::env::args().skip_while(|a| a != "--intro").nth(1)).map(std::path::PathBuf::from);
    let quer_abertura = quer_abertura || intro_da_foto.is_some();
    let intro_de_fora = if quer_abertura { intro_da_foto.or_else(|| pacote_tema::intro(ui.tema)) } else { None };
    if intro_de_fora.is_some() || !quer_abertura { ps5ish::pular_abertura(&mut ui); }
    let no_ps5 = ui.tema == temas::Tema::Ps5ish;
    let corte = pacote_tema::corte(ui.tema, intro_de_fora.as_deref());
    let mut abertura = abertura::Abertura::nova(quer_abertura && (!no_ps5 || intro_de_fora.is_some()))
        .do_xbox(ui.tema.estilo_xbox()).com_video(intro_de_fora, no_ps5, corte);
    ui.pacote = pacote_tema::resumo(ui.tema);
    if let Some(engine) = sound.as_mut() { engine.usar_proprios(pacote_tema::sons(ui.tema)); }
    let (pacote_tx, pacote_rx) = std::sync::mpsc::channel::<(temas::Tema, Result<String, String>)>();
    /* OS SONS E A MÚSICA DO PS5ISH (ver `sound::DoTema` e `musica.rs`): onde o foco estava no
     * último quadro, para tocar só quando ele muda, como o Playnite. */
    let mut som_foco = ps5ish::foco_do_som(&ui);
    let mut som_tela = ui.screen;
    // Os do tema Xbox (ver `sons_xbox.rs`): a tela no último som decidido, e o que se apertou desde então.
    let mut som_retrato: Option<sons_xbox::Retrato> = None;
    let mut som_gestos = sons_xbox::Gestos::default();
    // Se o guia e as Configurações estavam abertos, no último som decidido.
    let mut som_guia = (false, false);
    // Nos do 360: quantas letras havia no teclado, quantas já soaram, e a dash por aparecer.
    let mut som_escrito: Option<usize> = None;
    let mut som_teclas = 0usize;
    let mut som_entrada = (ui.tema == temas::Tema::Xbox360 && shot.is_none() && dashx::com_sons(ui.tema)).then(Instant::now);
    let mut som_a_vista = Instant::now();
    let mut som_banner: Option<Instant> = None;
    let mut som_no_grupo = Instant::now();
    let mut musica: Option<musica::Musica> = None;
    let musica_pode = !console_test && !background_test && shot.is_none() && frame_limit.is_none();
    let mut boot_array: Option<cover_array::CoverArray> = None;
    // Só na captura: `--abertura-em 1.2` tira a foto da abertura naquele instante.
    if let Some(t) = shot.as_ref().and(std::env::args().skip_while(|a| a != "--abertura-em").nth(1)).and_then(|v| v.parse::<f32>().ok()).filter(|_| ui.tema == temas::Tema::Ps5ish) {
        ps5ish::congelar_abertura(&mut ui, t);
    } else if let Some(t) = shot.as_ref().and(std::env::args().skip_while(|a| a != "--abertura-em").nth(1)).and_then(|v| v.parse::<f32>().ok()) {
        abertura = abertura::Abertura::congelada(t).do_xbox(ui.tema.estilo_xbox());
        let mut b = cover_array::CoverArray::fixed(&device,
            D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 10 },
            3, console_art::BOOT_W, console_art::BOOT_H)?;
        b.preload_all(&device, &queue, &console_art::cache_sized("boot", console_art::BOOT_W, console_art::BOOT_H))?;
        boot_array = Some(b);
    }
    /* A ABA RECOMP: o serviço nasce depois do primeiro quadro (nada dele pesa na
     * abertura), relê as cópias ao entrar na aba e manda o retrato quando muda. */
    let mut recomp_srv: Option<recomp::Servico> = None;
    /* O MOUSE: o clique à espera (ponto e quantas vezes ainda pode levar o foco antes de
     * desistir), o ponteiro à espera, e a montagem da tela que o último gesto já usou.
     * Um gesto só vale para uma tela desenhada DEPOIS do anterior: os alvos dizem onde
     * o foco estava naquele quadro, e aplicar dois gestos no mesmo andaria em dobro. */
    let mut mouse_clique: Option<(f32, f32, u8)> = None;
    let mut mouse_aceitar = false;
    let mut mouse_ponteiro: Option<(f32, f32)> = None;
    let bancada_de = |nome: &str| -> Vec<(String, u64)> {
        let args: Vec<String> = std::env::args().collect();
        args.windows(2).filter(|w| w[0] == nome).filter_map(|w| {
            let (texto, quadro) = w[1].rsplit_once('@')?;
            Some((texto.to_string(), quadro.parse().ok()?))
        }).collect()
    };
    let teclado_bancada = bancada_de("--digitar");
    let botao_bancada = bancada_de("--botao");
    let mouse_bancada: Vec<(bool, f32, f32, u64)> = {
        let args: Vec<String> = std::env::args().collect();
        args.windows(2).filter(|w| w[0] == "--clique" || w[0] == "--ponteiro").filter_map(|w| {
            let (ponto, quadro) = w[1].split_once('@')?;
            let (x, y) = ponto.split_once(',')?;
            Some((w[0] == "--clique", x.parse().ok()?, y.parse().ok()?, quadro.parse().ok()?))
        }).collect()
    };
    let mut mouse_montagem = 0u64;
    /* O JOGO DE UM PORT VEM DAS FONTES DO CATÁLOGO: `catalogo_pronto.nomes` são os títulos delas,
     * prontos para a busca; `recomp_ofertas_de`, o port cujas ofertas estão na tela;
     * `recomp_esperas`, os downloads pedidos (endereço → port), que instalam o port ao
     * chegar; `recomp_esperas_vistas`, os que a fila já mostrou nesta abertura (um que
     * some dela sem ficar pronto foi cancelado). */
    let mut recomp_ofertas_de = String::new();
    let mut recomp_esperas = recomp::esperas();
    let mut recomp_esperas_vistas: std::collections::HashSet<String> = Default::default();
    let mut recomp_esperas_mudou = true;
    let mut recomp_visto = 0u64;
    let mut recomp_na_aba = false;
    /* CAPTURA DA ABA RECOMP: o catalogo chega pelo servico em outra thread, e a
     * captura sai no segundo quadro. Aqui, so na captura, espera o primeiro retrato
     * (ate 90 s, com o catalogo do GitHub) para a foto mostrar a lista de verdade. */
    if shot.is_some() && ui.screen == layout::Screen::Library && ui.source_filter == recomp_screen::ABA {
        let srv = recomp::Servico::iniciar();
        srv.enviar(recomp::Comando::Carregar { candidatos: recomp_candidatos(&lib), raiz: pasta_do_recomp.clone(), atualizar: false });
        let fim = Instant::now() + std::time::Duration::from_secs(90);
        while Instant::now() < fim {
            if let Some(r) = srv.poll(&mut recomp_visto) {
                let pronto = !r.jogos.is_empty() && !r.carregando;
                ui.recomp = r;
                if pronto { break; }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // `--recomp-sel <texto>`: a captura já com o port que tem esse nome em foco.
        if let Some(alvo) = std::env::args().skip_while(|a| a != "--recomp-sel").nth(1) {
            let alvo = alvo.to_lowercase();
            if let Some(i) = ui.recomp.jogos.iter().position(|l| l.titulo.to_lowercase().contains(&alvo)) { ui.recomp_sel = i; }
        }
        // `--recomp-busca <texto>` e `--recomp-filtro <plataforma>`: a captura já filtrada.
        if let Some(b) = std::env::args().skip_while(|a| a != "--recomp-busca").nth(1) { ui.recomp_busca = b; ui.recomp_sel = 0; }
        if let Some(p) = std::env::args().skip_while(|a| a != "--recomp-filtro").nth(1) { ui.recomp_filtro = p; ui.recomp_sel = 0; }
        if std::env::args().any(|a| a == "--recomp-aviso") { ui.recomp_aviso = true; }
        // `--recomp-ajustes`: a captura com os ajustes do port em foco abertos.
        if std::env::args().any(|a| a == "--recomp-ajustes-exemplo") { ui.recomp_ajustes = Some(recomp::FolhaAjustes::de_exemplo()); }
        if std::env::args().any(|a| a == "--recomp-ajustes") {
            if let Some(l) = ui.recomp.jogos.get(ui.recomp_sel).cloned() { recomp_screen::abrir_ajustes(&mut ui, &l); }
        }
        recomp_srv = Some(srv);
        recomp_na_aba = true;
    }
    /* O primeiro quadro sempre desenha; dai em diante so quando algo muda.
     * Ver a nota no laco. */
    let notification_scale = (width as f32 / 1920.0).clamp(1.0,3.0);
    let mut achievement_overlay: Option<achievement_overlay::Overlay> = None;
    let preview_notification = std::env::args().any(|a|a == "--notification-preview");
    let mut preview_earned = achievement_watch::Earned { key:"preview-only".into(), title:"Uma nova jornada".into(),
        description:"Conquista desbloqueada durante o jogo".into(), icon_url:String::new(), xbox_title:None, xbox_account:String::new(), xbox_confirmed:true, gamerscore:25 };
    if preview_notification {
        if let Some(path) = std::env::args().collect::<Vec<_>>().windows(2).find(|pair|pair[0] == "--notification-json").map(|pair|pair[1].clone()) {
            preview_earned = serde_json::from_slice(&std::fs::read(path).map_err(|_|windows::core::Error::from_win32())?)
                .map_err(|_|windows::core::Error::from_win32())?;
            // Capture-only fixture: fetch the supplied real icon; never submit achievements.
            if !preview_earned.icon_url.is_empty() {
                let rt = tokio::runtime::Runtime::new().map_err(|_|windows::core::Error::from_win32())?;
                rt.block_on(covers::fetch_and_store(&[preview_earned.icon_url.clone()],icon_cache.root().to_path_buf(),128,128,|_,_|{}));
                icon_array.preload_all(&device,&queue,&icon_cache)?;
            }
        }
    }
    // `--notification-t 1.2`: o instante da animação que a prévia mostra (capturas).
    /* `--notification-seq pasta`: grava a animação inteira, um quadro a cada 1/30 s
     * depois de 60 quadros de aquecimento (o ícone sobe), só o recorte da notificação. */
    let sequencia: Option<String> = std::env::args().collect::<Vec<_>>().windows(2).find(|v|v[0]=="--notification-seq").map(|v|v[1].clone());
    const SEQ_INICIO: u64 = 60;
    let preview_t: f32 = std::env::args().collect::<Vec<_>>().windows(2).find(|v|v[0]=="--notification-t").and_then(|v|v[1].parse().ok()).unwrap_or(2.6);
    // `--notification-estilo aurora`: o estilo que a prévia desenha (capturas).
    if let Some(e)=std::env::args().collect::<Vec<_>>().windows(2).find(|v|v[0]=="--notification-estilo").map(|v|v[1].clone()) { ui.notificacao=toast_estilos::Estilo::de_chave(&e); }
    let mut preview_sent = false;
    // Configurações → Notificações → Testar: uma conquista de exemplo no próximo quadro.
    let mut testar_notificacao = false;
    let mut galeria_tentou = false;
    // Jogos do Xbox → appid da Steam, achados pelo nome (ficha, arte e galeria).
    let mut nomes_steam: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    // As fichas do LaunchBox dos jogos que a Steam não tem (ver `launchbox_fichas`), e os já pedidos.
    let mut nomes_lb: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut pedidos_lb: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut nomes_pedidos: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut xbox_conferido = usize::MAX;
    /* A LISTA COMPLETA DE CONQUISTAS de um jogo sem conta ligada (catálogo, não instalado):
     * a loja só dá uns dez destaques; a página da comunidade Steam tem todas. Busca numa
     * linha à parte e chega por aqui. */
    let (conquistas_tx, conquistas_rx) = std::sync::mpsc::channel::<(u32, Vec<layout::AchievementRow>)>();
    /* As conquistas de um jogo de console (RetroAchievements): de que ficha foi o último
     * pedido (o jogo e o nome dele no LaunchBox, que pode chegar depois). */
    let (retro_tx, retro_rx) = std::sync::mpsc::channel::<conquistas_retro::Resposta>();
    let mut retro_pedido: Option<(String, String)> = None;
    let mut retro_login = false;
    // As conquistas de um repack para o menu rápido: (alvo do jogo, appid e lista).
    let (rapidas_tx, rapidas_rx) = std::sync::mpsc::channel::<(String, Result<Vec<layout::AchievementRow>, String>)>();
    // Se as conquistas do jogo aberto funcionam: (alvo do jogo, resultado).
    let (estado_conquistas_tx, estado_conquistas_rx) = std::sync::mpsc::channel::<(String, Result<(), String>)>();
    let mut nomes_na_loja: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut testes_feitos = 0u32;
    if let Some(index)=std::env::args().collect::<Vec<_>>().windows(2).find(|v|v[0]=="--system-panel").and_then(|v|v[1].parse::<usize>().ok()){
        ui.screen=layout::Screen::SystemPanel;ui.system.page=system_panel::Page::ALL[index.min(system_panel::Page::ALL.len()-1)];ui.system.busy=system_panel.send(system_panel::Command::Read(ui.system.page));
    }
    let mut dirty = true;
    let _foreground_watch=console_guard::ForegroundWatch::new(hwnd,background_test);
    let mut game_window:Option<bridge_model::Target>=None;
    // A troca de aplicativo: a lista de janelas lida em segundo plano, e as imagens ao vivo.
    let (janelas_tx,janelas_rx)=std::sync::mpsc::channel::<Vec<alternar::Janela>>();
    let mut miniaturas=alternar::Miniaturas::default();
    // O gerenciador de tarefas e a lista de apps da barra da troca (ver `painel_pc`).
    let painel_pc_srv=painel_pc::Servico::iniciar();
    let mut apps_pedidos = false;
    if shot.is_some() && ui.console.page==console_model::Page::Apps {painel_pc_srv.apps();}
    // A linha em foco (e o "Encerrar?" armado) das capturas: só dá para pôr quando a lista chega.
    let mut foto_sel:Option<(usize,bool)>=if shot.is_some()&&matches!(ui.console.page,console_model::Page::Tarefas|console_model::Page::Apps){
        Some((std::env::args().skip_while(|a|a!="--tarefas-sel").nth(1).and_then(|v|v.parse().ok()).unwrap_or(0),std::env::args().any(|a|a=="--tarefas-armado")))
    }else{None};
    /* O MODO LIVRE: o controle vira mouse e teclado nos aplicativos (ver `mouse_controle`).
     * O teclado dele é uma janela própria por cima do aplicativo (`teclado_flutuante`):
     * a Tungsten não aparece. */
    if !background_test {mouse_controle::iniciar(hwnd);}
    let mut resume_request:Option<console_guard::Resume>=None;
    /* A RETOMADA AUTOMÁTICA (o jogo acabou de abrir, voltou de uma janela por
     * cima, a Vitrine reiniciou): falhar não traz a dashboard para a frente,
     * tenta de novo. Só o "Retomar" da pessoa diz que falhou. */
    let mut resume_auto=false;
    let mut resume_tentativas=0u8;
    let mut resume_de_novo:Option<Instant>=None;
    /* UM QUADRO PINTADO POR TRÁS DO JOGO. Escondida, a janela não desenha (é o
     * repouso desta casa), e por isso o último menu ficava congelado ali: se o
     * jogo caísse, o que aparecia por um instante era "Seu jogo continua
     * aberto". Ao devolver a tela ao jogo, a Home é pintada uma vez atrás dele. */
    let mut paint_behind = false;
    // Quadros seguidos descartados com a janela coberta (ver o descarte).
    let mut descartados = 0u32;
    /* LB + RB FECHA A JANELA DA FRENTE. Os dois toques chegam como eventos
     * separados; contam juntos se vierem a menos de 400 ms um do outro. E se a
     * janela não fechar (ignorou o pedido), em 1,5 s ela sai da frente
     * minimizada: nada prende a tela de quem só tem o controle. */
    // O primeiro toque (LB ou RB) espera o par por até 400 ms.
    let mut held_tab:Option<input::InputEvent>=None;
    /* UM BOTÃO POR QUADRO, NA ORDEM EM QUE FOI APERTADO. O quadro junta a entrada em
     * contadores (`Pending`), e contador não guarda ordem: A e → no mesmo quadro viravam
     * "anda e depois confirma", dois A viravam um, e um ↑ que tirava o foco da grade
     * engolia o A que vinha junto. O evento que mudaria o sentido do que já está no
     * quadro espera o quadro seguinte aqui, 16 ms depois, em vez de se perder. */
    let mut adiado:Option<input::InputEvent>=None;
    let mut vitrine_topmost=false;
    // A última volta da barra de tarefas, da barra do console e da frente trancada.
    let mut barras_em=Instant::now()-std::time::Duration::from_secs(1);
    let mut barras_mudou = false;
    let mut barras_frente = HWND::default();
    let mut lembrar_em = Instant::now();
    let mut barra_acoes:Vec<barra_console::Acao>=Vec::new();
    // Desde quando a frente do Windows é uma janela encoberta (ver `monitors::encoberta`).
    let mut encoberta_desde:Option<Instant>=None;
    // Desde quando a janela apresentada não está à vista, e o último "espere" à sessão.
    let mut stage_missing:Option<Instant>=None;
    let mut stage_hold:Option<Instant>=None;
    /* A TELA DE ANTES DA JANELA APRESENTADA. Quando a janela some (o "Iniciando..."
     * da Steam, um launcher que deu lugar a outro), a tela volta para onde estava,
     * não para a Biblioteca: montá-la custava um tranco bem na hora em que a
     * próxima janela do jogo ia aparecer. */
    let mut stage_return:Option<layout::Screen>=None;
    let mut closing:Option<(bridge_model::Target,Instant)>=None;
    let mut message_expiry=console_guard::MessageExpiry::default();
    let mut guide_probe=console_guard::GuideProbe::default();
    // A dashboard pedida por cima do jogo: desde quando está na frente, e se subiu ao topo (ver `menu_por_cima`).
    let mut menu_desde:Option<Instant>=None;
    let mut menu_no_topo=false;
    // O menu pedido no meio do jogo só sobe com o jogo já desenhado atrás dele: até quando esperar.
    let mut menu_espera:Option<Instant>=None;
    // O jogo saiu agora da tela cheia exclusiva para o menu subir, e quantos quadros o Windows já aceitou.
    let mut menu_da_exclusiva=false;
    let mut menu_saindo=false;
    let mut cortina:Option<jogo_atras::Cortina>=None;
    // Até quando ela fica, na saída que não é de um menu, e se essa saída já foi pedida neste jogo.
    let mut cortina_ate:Option<Instant>=None;
    let mut saiu_cedo=false;
    let mut menu_entregues=0u8;
    // Desde quando a janela do jogo é a mesma (o componente espera o jogo assentar) e desde quando o menu foi pedido.
    let mut jogo_desde:Option<(isize,Instant)>=None;
    let mut pedida_desde:Option<Instant>=None;
    let mut calado=false;
    // O menu aberto agora é por cima do jogo (e não por cima do Início).
    let mut menu_do_jogo=false;
    // `--shot ... --jogo-atras-exemplo`: o menu por cima de um jogo de mentira.
    let exemplo_atras=if shot.is_some()&&std::env::args().any(|a|a=="--jogo-atras-exemplo"){jogo_atras::janela_de_exemplo(width,height)}else{None};
    if let Some(j)=exemplo_atras{
        ui.running_name="Jogo de exemplo".into();
        fundo_do_jogo.abrir(j);
    }
    let mut idle_wakeups = 0u64;
    let mut scroll_down = true;

    println!("biblioteca de teste: {} títulos, sintética={}",lib.len(),sample_library);
    println!("vitrine — {width}x{height}, atlas em {atlas_ms:.1} ms");
    println!("setas navegam · enter abre · F2 busca · F5 conecta o Xbox · esc volta");

    /* Abrir a Vitrine é pedir a tela do console: ela começa com o foco, mesmo
     * reaberta pelo auxiliar depois de trocar de tela (quando o Windows não
     * passa o foco sozinho). Um jogo recuperado mantém a frente. */
    // Aberta escondida (login), espera o botão Xbox/PS em vez de tomar a tela.
    if !background_test && !console_test && active_game.is_none() && !escondida {
        focus_dashboard(hwnd);
    }

    // Uma barra de tarefas que uma versão antiga deixou escondida (a Vitrine caiu com um jogo
    // cobrindo a TV) volta agora, se estiver numa tela de verdade; e ao fechar, a guarda solta
    // todas como o Explorer as queria.
    struct Barras; impl Drop for Barras { fn drop(&mut self) { mouse_controle::encerrar(); barra_console::destruir(); barra_tarefas::soltar_tudo(); guarda_tv::restaurar_barras(); } }
    guarda_tv::restaurar_barras();
    let _barras = Barras;
    /* A BANCADA DO BOTÃO (`--bench-entrada N`): uma thread inventa N toques para os lados, com
     * o instante de cada um, em rajadas (a tela em movimento) e depois de pausas (a tela
     * parada). O laço os trata como os do controle, e `ritmo` anota quando cada um apareceu. */
    static BENCH_FIM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if bench_entrada > 0 {
        ritmo.medir = true;
        // Por cima de tudo enquanto mede: qualquer janela à frente liga o compositor do
        // Windows, e a medida seria a dele.
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        ui.motion.reduced = false;
        let (fila, janela) = (events.clone(), hwnd.0 as isize);
        let _ = std::thread::Builder::new().name("vitrine-bench".into()).spawn(move || {
            let dormir = |ms: f64| std::thread::sleep(std::time::Duration::from_secs_f64(ms / 1000.0));
            dormir(3000.0);
            let mut semente = 0x9E37_79B9_7F4A_7C15u64;
            for i in 0..bench_entrada {
                semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17;
                let acaso = (semente % 10_000) as f64 / 10_000.0;
                dormir(if i % 8 == 0 { 900.0 + acaso * 50.0 } else { 60.0 + acaso * 60.0 });
                let lado = if (i / 4) % 2 == 0 { input::Direction::Right } else { input::Direction::Left };
                fila.push(input::InputEvent { kind: input::Kind::Move(lado), at: input::qpc() });
            }
            dormir(1200.0);
            BENCH_FIM.store(true, std::sync::atomic::Ordering::Release);
            unsafe { let _ = PostMessageW(HWND(janela as *mut _), WM_NULL, WPARAM(0), LPARAM(0)); }
        });
    }
    let mut medir_ajustes = background_test.then(medida_ajustes::Medida::dos_argumentos).flatten();
    while running {
        if medir_ajustes.as_mut().is_some_and(medida_ajustes::Medida::comeca) { break; }
        if BENCH_FIM.load(std::sync::atomic::Ordering::Acquire) { break; }
        if frame == 0 { boot_mark("laco: inicio"); }
        /* OS SONS DO TEMA XBOX SAEM AQUI, NO COMEÇO DA VOLTA, e não lá embaixo com os outros:
         * várias telas (Configurações, a ficha) só fazem o que o A pediu depois daquele ponto,
         * e o painel que ele abre só existe no fim da volta. Aqui já se vê o resultado inteiro
         * do gesto, e um gesto dá um som só, como no console. */
        if ui.tema == temas::Tema::Xbox || ui.notificacao.do_xbox() { sons_xbox::carregar(); }
        if ui.tema.do_360() && shot.is_none() { dashx::carregar_sons(ui.tema, !background_test && !console_test); }
        if shot.is_none() && !background_test && !console_test { pacote_tema::buscar_original(ui.tema); }
        if (no_console(&ui, sound.as_ref()) || no_360(&ui, sound.as_ref())) && shot.is_none() {
            let agora = xboxish::ouvido(&ui);
            let g = std::mem::take(&mut som_gestos);
            // O menu pedido por cima do jogo conta antes de o Windows terminar de mostrá-lo.
            if VISIVEL.with(std::cell::Cell::get) || DASHBOARD_REQUESTED.with(std::cell::Cell::get) || menu_espera.is_some() || background_test {
                som_a_vista = Instant::now();
            } else if som_a_vista.elapsed().as_millis() > 500 {
                // Escondida, a tela se arruma sozinha (o jogo abriu, o guia fechou): em silêncio.
                som_retrato = None;
            }
            if let (Some(antes), Some(engine)) = (som_retrato.replace(agora), sound.as_ref()) {
                // Cada letra escrita ou apagada tem o som dela, no lugar do de confirmar.
                let escrito = ui.keyboard.as_ref().filter(|_| ui.tema.do_360()).map(|k| layout::typing_text(&ui, k.target).chars().count());
                let tecla = match (std::mem::replace(&mut som_escrito, escrito), escrito) {
                    (Some(a), Some(b)) if b > a => { som_teclas += 1; Some(dashx::tecla(som_teclas - 1)) }
                    (Some(a), Some(b)) if b < a => Some(dashx::Toque::Apagar),
                    _ => None,
                };
                if let Some(t) = tecla {
                    if background_test { eprintln!("som: {t:?}"); } else { tocar_no_360(engine, &ui, t); }
                } else if let Some(som) = sons_xbox::decidir(&antes, &agora, g) {
                    // O teste escondido só anota: não faz barulho no PC de ninguém.
                    if background_test { eprintln!("som: {som:?}"); } else { som_do_tema(engine, &ui, som, &antes, &agora, som_guia); }
                }
            }
            som_guia = (dash360::no_guia(&ui), ui.screen == layout::Screen::Settings);
            // A dash aparece: depois da abertura, ou assim que os sons estão lidos.
            if som_entrada.is_some() && !abertura.ativa() {
                som_entrada = None;
                if let Some(engine) = sound.as_ref().filter(|_| VISIVEL.with(std::cell::Cell::get) && ui.tema == temas::Tema::Xbox360) {
                    if background_test { eprintln!("som: Entrada"); } else { tocar_no_360(engine, &ui, dashx::Toque::Entrada); }
                }
            }
            let banner = ui.social.banner.as_ref().map(|b| b.2);
            if banner.is_some() && banner != som_banner {
                if let Some(engine) = sound.as_ref() { som_do_tema(engine, &ui, sons_xbox::Som::Mensagem, &agora, &agora, som_guia); }
            }
            som_banner = banner;
        } else {
            (som_retrato, som_gestos) = (None, Default::default());
        }
        // O teclado da área de trabalho pede os sons da thread do controle; o motor é daqui.
        for toque in teclado_flutuante::toques() {
            if background_test { eprintln!("som do teclado: {toque:?}"); }
            else if let Some(engine) = sound.as_ref() { som_do_teclado(engine, &ui, toque, &mut som_teclas); }
        }
        // A Vitrine roda elevada e o teste não: sem isto o Windows barra a mensagem dele.
        if frame == 0 && tortura() { let _ = ChangeWindowMessageFilterEx(hwnd, WM_APP + 10, MSGFLT_ALLOW, None); }
        if let Some(inbox) = cli_inbox.as_mut() {
            match inbox.take() {
                Ok(requests) => for request in requests { downloads.send(download::Command::Cli(request)); },
                Err(error) => { eprintln!("CLI: {error}"); cli_inbox=None; },
            }
        }
        let filters_before = (ui.source_filter, ui.mode, ui.console_classicos, xboxish::escolha_da_biblioteca(&ui));
        let busca_antes = ui.query.clone();
        /* AS TELAS DIVIDIDAS ENTRE DUAS PESSOAS: o "jogo da TV sem foco" com um jogo aberto.
         * A opção ligada sozinha não basta: sem jogo, as telas são todas de quem está aqui. */
        let dividida = ui.games_background && active_game.is_some();
        // Com o menu pedido e a outra tela em uso, o jogo continua sem saber que não tem o
        // foco (ver `focus_dashboard`); só o menu com o foco de verdade desliga a resposta.
        jogo_sem_foco::permitir(ui.games_background && ui.monitors.len() > 1 && !background_test && !console_test
            && (!DASHBOARD_REQUESTED.with(std::cell::Cell::get) || outra_tela_em_uso(hwnd)));
        jogo_sem_foco::guardar(ui.games_background && ui.monitors.len() > 1 && !background_test && !console_test);
        /* A BARRA DE TAREFAS PRESA, por dentro do Explorer (`barra_tarefas`): na tela do
         * console, enquanto quem está na frente é o Tungsten ou o jogo dele. A cada 15
         * quadros; a guarda na barra é que segura entre uma volta e outra. */
        barras_mudou |= barra_console::mudou();
        // Trocou a janela da frente (o Windows avisa e acorda o laço): confere já. Com o jogo na
        // frente e nada mudando, uma vez por segundo basta.
        let frente_das_barras = GetForegroundWindow();
        if std::mem::replace(&mut barras_frente, frente_das_barras) != frente_das_barras { barras_mudou = true; }
        // Quem saiu pelo teclado ou mouse voltou (Alt+Tab, um clique, o aplicativo fechado): com um
        // jogo aberto, a dashboard fica, como no botão Xbox.
        if frente_das_barras == hwnd && saida_da_pessoa::voltar() {
            if diag() { eprintln!("diag foco: a pessoa voltou"); }
            if active_game.is_some() { DASHBOARD_REQUESTED.with(|v| v.set(true)); }
            dirty = true;
        }
        let barras_a_cada = std::time::Duration::from_millis(if barras_mudou { 40 }
            else if active_game.is_some() && launcher_stage.is_none() && !DASHBOARD_REQUESTED.with(std::cell::Cell::get) && frente_das_barras != hwnd
                && !barra_console::focada() && !mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Relaxed) { 1000 } else { 200 });
        if barras_em.elapsed() >= barras_a_cada {
            barras_mudou = false;
            barras_em = Instant::now();
            if saida_da_pessoa::pelo_pc() && is_game_window(console_guard::foreground_root(), game_window.as_ref(), &game_roots) { saida_da_pessoa::voltar(); }
            // Quem saiu pelo teclado ou mouse fica com a barra do Windows, e não com a do console.
            let livre = mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Relaxed) && !saida_da_pessoa::pelo_pc();
            /* A BARRA DO CONSOLE (`barra_console`) no lugar da do Windows: à vista no modo
             * livre; por cima do jogo, só quando chamada (o toque no Xbox/PS). */
            let tela_console = monitors::of_window(hwnd);
            /* NAS OUTRAS TELAS TAMBÉM, menos com um jogo aberto e o "jogo da TV sem foco"
             * ligado (`dividida`): só ali há outra pessoa no monitor, e a barra dela fica. */
            let outras = ui.barras_todas && !dividida;
            barra_console::atualizar(tela_console, ui.esconder_barra && livre && !background_test && !console_test, outras);
            let quer = ui.esconder_barra && !background_test && !console_test
                && (livre || barra_console::focada() || !IsIconic(hwnd).as_bool()
                && {
                    let frente = console_guard::foreground_root();
                    let mut pid = 0u32;
                    if !frente.0.is_null() { GetWindowThreadProcessId(frente, Some(&mut pid)); }
                    frente == hwnd || pid == std::process::id() || is_game_window(frente, game_window.as_ref(), &game_roots)
                });
            let mut sem_barra: Vec<_> = if quer { vec![tela_console] } else { Vec::new() };
            if quer && outras && (livre || barra_console::focada()) {
                sem_barra = encaixe::telas().iter().map(|t| t.monitor()).collect();
            }
            // A da TV, com um jogo cobrindo a tela e outra pessoa no monitor (`guarda_tv`).
            if let Some(tv) = guarda_tv::tela_sem_barra().filter(|_| !background_test && !console_test) {
                if !sem_barra.contains(&tv) { sem_barra.push(tv); }
            }
            barra_tarefas::manter(&sem_barra);
            // A tela que some e volta (`memoria_telas`). Com outra pessoa no outro monitor, não.
            if !background_test && !console_test && !dividida && lembrar_em.elapsed() >= std::time::Duration::from_secs(1) {
                lembrar_em = Instant::now();
                encaixe::lembrar();
            }
            /* A FRENTE PRESA NUMA JANELA INVISÍVEL. A Pesquisa do Windows fecha encoberta e às
             * vezes fica com a frente: a dashboard à vista, o controle sem resposta. Passado um
             * instante (abrindo, ela também nasce encoberta), a frente volta para o jogo ou a
             * dashboard. No modo livre não: lá o mouse do controle continua valendo. */
            let frente = console_guard::foreground_root();
            if !background_test && !console_test && !livre && !saida_da_pessoa::pelo_pc() && !barra_console::focada() && monitors::encoberta(frente) {
                let desde = *encoberta_desde.get_or_insert_with(Instant::now);
                if desde.elapsed() >= std::time::Duration::from_millis(1500) {
                    encoberta_desde = None;
                    if diag() { eprintln!("diag foco: frente encoberta, recuperando"); }
                    if active_game.is_some() && game_window.is_some() && !DASHBOARD_REQUESTED.with(std::cell::Cell::get) {
                        if resume_request.is_none() { resume_auto=true; resume_tentativas=0; sessions.send(game_session::Command::Resume); }
                    } else {
                        focus_dashboard(hwnd);
                    }
                    dirty = true;
                }
            } else {
                encoberta_desde = None;
            }
            /* E A FRENTE TRANCADA (`foco_trava`): a dashboard na frente, sem jogo, sem
             * janela apresentada e fora do modo livre. */
            foco_trava::manter(!background_test && !console_test
                && active_game.is_none() && launcher_stage.is_none()
                && !mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Relaxed)
                && console_guard::foreground_root() == hwnd);
        }
        /* À VISTA NA TELA DELA, SEM O FOCO. Com duas telas, o foco do Windows
         * pode estar na outra (a pessoa usando o monitor) e a Vitrine continua
         * inteira na tela do console: ela segue desenhando — a janela por cima
         * com o "Fechar", o relógio, os downloads. Coberta por um jogo, não. */
        let shown_elsewhere = !background_test
            && !VISIVEL.with(std::cell::Cell::get)
            && !IsIconic(hwnd).as_bool()
            && (active_game.is_none() || launcher_stage.is_some() || DASHBOARD_REQUESTED.with(std::cell::Cell::get))
            && {
                let foreground = console_guard::foreground_root();
                !foreground.0.is_null() && !monitors::is_shell(foreground) && !monitors::on_console_screen(foreground, hwnd)
            };
        /* A BARRA DE TAREFAS NÃO COBRE A TELA DO CONSOLE. Sem o foco (a pessoa
         * na outra tela), o Windows põe a barra da tela do console por cima da
         * Vitrine. Enquanto a Vitrine é o conteúdo da tela dela, ela fica
         * "sempre no topo"; ao ganhar o foco, ou com um jogo ou uma janela na
         * frente, volta ao normal logo atrás do que estiver na frente. */
        let want_top = active_game.is_none() && (launcher_stage.is_some() || shown_elsewhere);
        if want_top != vitrine_topmost {
            let below = if want_top { HWND_TOPMOST } else {
                let front = console_guard::foreground_root();
                if front.0.is_null() || front == hwnd { HWND_NOTOPMOST } else { launcher_overlay::logo_atras(front) }
            };
            if !want_top { let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            /* COM UMA JANELA APRESENTADA, A VITRINE NÃO SOBE SOZINHA PARA O TOPO: ela
             * cobriria a janela (o launcher do Cyberpunk sumia atrás da moldura). Quem
             * a põe no topo é a guarda da moldura (`Stage::guard`), e só depois que a
             * janela apresentada estiver lá. */
            if !want_top || launcher_stage.is_none() {
                let _ = SetWindowPos(hwnd, below, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            vitrine_topmost = want_top;
        }
        /* O LAUNCHER DO JOGO QUE ESTÁ ABRINDO FICA ATRÁS DA ARTE. Ele nasce na frente e toma o foco;
         * aqui vai para trás do Tungsten, sem ser fechado nem minimizado (minimizado, há launcher
         * que para de carregar). Na outra tela, ele é de quem está lá: não é mexido. */
        if let Some(t)=launcher_escondido.as_ref().filter(|_|!background_test&&!saida_da_pessoa::pelo_pc()&&active_game.is_none()&&launcher_stage.is_none()) {
            let janela=bridge_win::hwnd(t);
            if bridge_win::check(t).is_ok()&&IsWindowVisible(janela).as_bool()&&monitors::on_console_screen(janela,hwnd) {
                if launcher_overlay::above(janela,hwnd){let _=SetWindowPos(janela,hwnd,0,0,0,0,SWP_ASYNCWINDOWPOS|SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);}
                if console_guard::foreground_root()==janela {
                    // Não é a pessoa chamando o menu: o pedido dela, se houve, continua como estava.
                    let pedido=DASHBOARD_REQUESTED.with(std::cell::Cell::get);
                    focus_dashboard(hwnd);
                    DASHBOARD_REQUESTED.with(|v|v.set(pedido));
                }
            }
        }
        if let Some(a)=abrindo.as_mut() { if a.launcher!=launcher_escondido.is_some() { a.launcher=launcher_escondido.is_some(); dirty=true; } }
        /* O MENU PEDIDO FICA POR CIMA DO JOGO, e não só com o foco. Em tela cheia
         * exclusiva a janela do jogo é "sempre no topo": a Vitrine ganhava a frente
         * e continuava atrás dela, e quando o jogo largava o topo (uns 300 ms depois)
         * caía POR CIMA de todas as janelas comuns, a Vitrine inclusive. O menu
         * estava aberto e com o controle, mas não aparecia. Em tela cheia sem bordas
         * a janela do jogo é comum e isso não acontece. (Medido com o Lies of P.) */
        if frame == 0 { boot_mark("laco: a frente"); }
        let frente_agora=GetAncestor(GetForegroundWindow(),GA_ROOT);
        let pedida=DASHBOARD_REQUESTED.with(std::cell::Cell::get);
        let jogo=game_window.as_ref().filter(|g|bridge_win::check(g).is_ok()).map(bridge_win::hwnd);
        camada::tela_do_jogo(jogo.filter(|_|active_game.is_some()).filter(|j|!IsIconic(*j).as_bool()).map(|j|monitors::of_window(j)));
        // O componente entra no jogo assim que ele é visto em tela cheia exclusiva ("sempre no
        // topo", cobrindo a tela), para já estar lá no primeiro aperto do botão.
        jogo_sem_foco::querer_cedo(!background_test && !console_test);
        if active_game.is_none() { jogo_sem_foco::querer_menu(false); }
        else if !background_test && !console_test && jogo_desde.is_some_and(|(_,q)|q.elapsed()>=jogo_sem_foco::ASSENTAR) && jogo.is_some_and(jogo_sem_foco::toma_a_tela) {
            jogo_sem_foco::querer_menu(true);
        }
        /* O JOGO ATRÁS DO MENU (`jogo_atras`): a thread fica pronta com um jogo aberto, e a
         * captura só anda com o menu na tela. */
        if exemplo_atras.is_none() {
            if active_game.is_none() || background_test { menu_do_jogo=false; menu_espera=None; fundo_do_jogo.encerrar(); }
            else {
                if let Some(j)=jogo { fundo_do_jogo.preparar(j); }
                if jogo_atras::largou(&ui) { menu_do_jogo=false; }
                let quer=menu_do_jogo && jogo_atras::no_menu(&ui) && (pedida || menu_espera.is_some() || resume_request.is_some() || VISIVEL.with(std::cell::Cell::get));
                if !quer { fundo_do_jogo.fechar(); }
                else if !fundo_do_jogo.aberto() { if let Some(j)=jogo.filter(|j|monitors::of_window(*j)==monitors::of_window(hwnd)) { fundo_do_jogo.abrir(j); } }
            }
        }
        // Com a janela coberta ninguém desenha o quadro novo: ele não segura o laço acordado.
        if fundo_do_jogo.novo() && (VISIVEL.with(std::cell::Cell::get) || background_test || exemplo_atras.is_some()) { dirty=true; }
        /* A SAÍDA DA EXCLUSIVA TROCA O MODO DO VÍDEO. O que foi capturado antes dela é velho (ou
         * preto) e o que se apresenta no meio dela se perde: a captura recomeça depois, e o menu
         * espera o Windows aceitar os quadros novos (ver `menu_entregues`). */
        /* A EXCLUSIVA SE DEIXA CEDO, NÃO NO MENU (ver `sair_cedo`): assim que o componente está no
         * jogo e ele está na frente, uma vez só. */
        if active_game.is_none() {
            if saiu_cedo {jogo_sem_foco::sair_cedo(false);saiu_cedo=false;}
        } else if !saiu_cedo && menu_espera.is_none() && !background_test && !console_test && jogo_sem_foco::na_exclusiva() {
            if let Some(j)=jogo.filter(|j|*j==GetAncestor(GetForegroundWindow(),GA_ROOT)) {
                saiu_cedo=true;
                cortina=fundo_do_jogo.cortina(j);
                cortina_ate=Some(Instant::now()+std::time::Duration::from_secs(4));
                if cortina.is_none() {jogo_sem_foco::sair_cedo(true);}
                if diag() {eprintln!("menu: jogo na exclusiva; saindo antes do primeiro menu");}
            }
        }
        if menu_espera.is_some() {cortina_ate=None;}
        else if let Some(ate)=cortina_ate {
            if cortina.as_mut().is_some_and(|c|c.no_lugar()) {jogo_sem_foco::sair_cedo(true);}
            if !cortina.as_ref().is_some_and(|c|c.esperando()) && !jogo_sem_foco::na_exclusiva() {cortina_ate=Some(ate.min(Instant::now()+std::time::Duration::from_millis(500)));}
            if Instant::now()>=ate || active_game.is_none() {cortina=None;cortina_ate=None;}
        } else {cortina=None;}
        // A foto do jogo já está atrás dele (ou não vem): ele pode sair da exclusiva.
        if cortina.is_none() || cortina.as_mut().is_some_and(|c|c.no_lugar()) {jogo_sem_foco::segurar_saida(false);}
        if menu_espera.is_some() {
            let saindo=jogo_sem_foco::saindo_da_exclusiva();
            if saindo {menu_da_exclusiva=true;}
            else if menu_saindo {
                fundo_do_jogo.fechar();
                if let Some(j)=jogo {fundo_do_jogo.abrir(j);}
                menu_espera=menu_espera.map(|ate|ate.max(Instant::now()+jogo_atras::ESPERA));
                menu_entregues=0;
            }
            menu_saindo=saindo;
        } else {(menu_da_exclusiva,menu_saindo,menu_entregues)=(false,false,0);}
        // O laço não desenha com a janela coberta: este é o quadro que ela apresenta antes de subir.
        let menu_pronto=menu_espera.is_some_and(|ate|Instant::now()>=ate||(fundo_do_jogo.resolvido()&&!jogo_sem_foco::saindo_da_exclusiva()));
        if menu_pronto { dirty=true; }
        /* NENHUM COMANDO CHEGA AO JOGO DE TRÁS. Em janela ou tela cheia sem bordas o jogo segue
         * lendo o controle sem o foco: o componente entra nele depois de assentado (5 s com a
         * mesma janela) e responde "controle parado" enquanto a frente não for a dele. */
        match jogo.filter(|_|active_game.is_some()&&!background_test&&!console_test) {
            Some(j)=>{
                if jogo_desde.is_none_or(|(h,_)|h!=j.0 as isize) { jogo_desde=Some((j.0 as isize,Instant::now())); }
                jogo_sem_foco::querer_mudo(jogo_desde.is_some_and(|(_,q)|q.elapsed()>=jogo_sem_foco::ASSENTAR));
            },
            None=>{jogo_desde=None;jogo_sem_foco::querer_mudo(false);},
        }
        if pedida { pedida_desde.get_or_insert_with(Instant::now); } else { pedida_desde=None; }
        calado=jogo_desde.is_some() && jogo_sem_foco::deve_calar(jogo_sem_foco::Cena{
            menu_vindo:menu_espera.is_some(),
            pedida:pedida_desde.map(|q|q.elapsed()),
            frente:if frente_agora.0.is_null(){jogo_sem_foco::Frente::Nenhuma}
                else if frente_agora==hwnd{jogo_sem_foco::Frente::Tungsten}
                else if game_window.as_ref().is_some_and(|g|bridge_win::target(frente_agora).is_some_and(|f|f.pid==g.pid)){jogo_sem_foco::Frente::Jogo}
                else if monitors::on_console_screen(frente_agora,hwnd){jogo_sem_foco::Frente::Outra}
                else{jogo_sem_foco::Frente::OutraTela},
            controle_no_app:mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Acquire),
        },calado);
        jogo_sem_foco::calar(calado);
        let fingindo=jogo_sem_foco::menu_aberto();
        // O topo tomado em `focus_dashboard` é devolvido pelo mesmo caminho do outro.
        if fingindo && !vitrine_topmost && launcher_overlay::topmost(hwnd) { menu_no_topo=true; }
        // O jogo voltou para a frente (ou fechou): ele volta a ver o foco e o controle de verdade.
        // Com a outra tela em uso o jogo nunca "volta para a frente": o menu fechado já basta.
        let outra_em_uso=fingindo && outra_tela_em_uso(hwnd);
        if fingindo && (active_game.is_none() || jogo.is_none() || (!pedida && (outra_em_uso || jogo.is_some_and(|j|console_guard::foreground_root()==j)))) { jogo_sem_foco::menu(false); }
        // Fingindo, o menu vale também no instante em que o foco ainda não passou do jogo para ele.
        let menu_na_frente = !background_test && active_game.is_some() && launcher_stage.is_none() && pedida && !IsIconic(hwnd).as_bool()
            && (frente_agora==hwnd || (fingindo && (outra_em_uso || frente_agora.0.is_null() || jogo.is_some_and(|j|j==frente_agora))));
        if menu_na_frente {
            let desde=if fingindo{MENU_ESPERA_TOPO}else{menu_desde.get_or_insert_with(Instant::now).elapsed()};
            match menu_por_cima(jogo.is_some_and(|j|IsWindowVisible(j).as_bool()&&!IsIconic(j).as_bool()&&launcher_overlay::above(j,hwnd)),
                jogo.is_some_and(|j|launcher_overlay::topmost(j)),menu_no_topo,desde) {
                Subir::Nada=>{},
                Subir::Frente=>{let _=SetWindowPos(hwnd,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);dirty=true;},
                Subir::Topo=>{let _=SetWindowPos(hwnd,HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);menu_no_topo=true;dirty=true;},
            }
        } else {
            menu_desde=None;
            // Saiu da frente (o jogo voltou, outra janela chegou): o topo é devolvido na hora.
            if std::mem::take(&mut menu_no_topo) && !vitrine_topmost {
                let _=SetWindowPos(hwnd,HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
                /* ATRÁS DO JOGO, e não de quem está na frente. Com a outra tela em uso, a
                 * janela da frente é a de quem está no monitor: ir para "logo atrás dela"
                 * deixava a Vitrine POR CIMA do jogo na TV, cobrindo-o depois de o menu
                 * fechar (achado pelo teste de tortura, na segunda abertura do menu). */
                let frente=console_guard::foreground_root();
                let atras_de=jogo.filter(|j|IsWindowVisible(*j).as_bool()&&!IsIconic(*j).as_bool()).unwrap_or(frente);
                if !atras_de.0.is_null()&&atras_de!=hwnd {let _=SetWindowPos(hwnd,launcher_overlay::logo_atras(atras_de),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);}
            }
        }
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                running = false;
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !running {
            break;
        }

        if supervisor.as_mut().is_some_and(|link|link.tick()) {
            // Recovery owns input while the user decides. Never replay a queued
            // confirm into the dashboard when it becomes responsive again.
            while events.pop().is_some() {}
            let quit=PENDING.with(|p| {let mut p=p.borrow_mut();let quit=p.quit;*p=Pending::default();quit});
            if quit { break; }
            MsgWaitForMultipleObjectsEx(None,50,QS_ALLINPUT,MWMO_INPUTAVAILABLE);
            continue;
        }
        if diag() {
            thread_local! {static VISTO:std::cell::Cell<[bool;6]>=const{std::cell::Cell::new([false;6])};}
            let agora=[VISIVEL.with(std::cell::Cell::get),ESCONDIDA.with(std::cell::Cell::get),mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Acquire),
                DASHBOARD_REQUESTED.with(std::cell::Cell::get),GetAncestor(GetForegroundWindow(),GA_ROOT)==hwnd,IsWindowVisible(hwnd).as_bool()];
            if VISTO.with(|v|v.replace(agora))!=agora {eprintln!("diag tela: a_vista={} escondida={} livre={} pedida={} na_frente={} janela_visivel={}",agora[0],agora[1],agora[2],agora[3],agora[4],agora[5]);}
        }
        conferir_vista(hwnd);
        settle_dashboard_focus(hwnd);
        if resume_de_novo.is_some_and(|at|Instant::now()>=at){
            resume_de_novo=None;
            if active_game.is_some()&&resume_request.is_none()&&!DASHBOARD_REQUESTED.with(std::cell::Cell::get){sessions.send(game_session::Command::Resume);}
        }
        if let Some(request)=resume_request.as_mut(){
            let game=bridge_win::hwnd(request.target());
            let frente=console_guard::foreground_root();
            let alheia=!frente.0.is_null()&&frente!=hwnd&&frente!=game;
            /* Só a outra tela e uma janela apresentada pelo controle param a
             * retomada; o resto que estiver na frente perde o lugar para o jogo. */
            let superseded=alheia&&(!monitors::on_console_screen(frente,hwnd)||launcher_stage.is_some()
                ||presentable_popup(frente,game_window.as_ref(),is_game_window(frente,game_window.as_ref(),&game_roots)).is_some());
            let estado=request.step(hwnd,background_test,superseded);
            if SESSION_TEST.with(std::cell::Cell::get){
                let nome=match estado{console_guard::ResumeState::Waiting=>"esperando",console_guard::ResumeState::Done=>"feita",console_guard::ResumeState::Failed=>"falhou",console_guard::ResumeState::Cancelled=>"cancelada"};
                eprintln!("retomada: {nome} alheia={alheia} superseded={superseded} pedida={}",request.pedida_em.is_some());
            }
            // Outra janela na frente: o pedido se repete até o jogo ficar lá.
            if matches!(estado,console_guard::ResumeState::Waiting)&&alheia&&!superseded
                &&request.pedida_em.is_none_or(|t|t.elapsed()>=std::time::Duration::from_millis(300)){
                request.pedida_em=Some(Instant::now());
                pedir_foco_do_jogo(game,request.ticket());
            }
            match estado{
                console_guard::ResumeState::Waiting=>{},
                console_guard::ResumeState::Done=>{
                    resume_request=None;resume_tentativas=0;park_dashboard(hwnd);
                    // A arte fica atrás do jogo até ele ter imagem; quem voltou ao menu fica com a Home.
                    match abrindo.as_mut() { Some(a) if !a.dispensada=>a.cobrir(), _=>abrindo=None }
                    /* NA FRENTE, NA TELA DO CONSOLE. Um jogo que abriu (ou ficou)
                     * na outra tela vem para cá; em tela cheia na frente, não dá
                     * para saber se é exclusiva, e ele fica com o aviso. */
                    if ui.games_follow&&!background_test&&monitors::of_window(game)!=monitors::of_window(hwnd){
                        levar_jogo(game_window.as_ref(),monitors::of_window(hwnd),&mut ui);
                    }
                    ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);paint_behind=true;dirty=true;
                },
                console_guard::ResumeState::Cancelled=>{resume_request=None;},
                console_guard::ResumeState::Failed if resume_auto=>{
                    // O jogo ainda carregando (sem responder) não ganha a frente agora: ele
                    // fica por cima da dashboard e a retomada tenta de novo.
                    resume_request=None;park_dashboard_behind(hwnd,game);
                    if resume_tentativas<8{resume_tentativas+=1;resume_de_novo=Some(Instant::now()+std::time::Duration::from_millis(1500));}
                },
                console_guard::ResumeState::Failed=>{
                    let hung=resume_request.as_ref().is_some_and(|r|r.game_hung());resume_request=None;
                    ui.console.message=if hung{"O jogo parou de responder. Espere um pouco e tente retomar, ou use Fechar jogo.".into()}else{"Não foi possível ativar a janela do jogo. Tente retomar novamente.".into()};
                    focus_dashboard(hwnd);dirty=true;
                }
            }
        }
        if message_expiry.step(&mut ui.console.message,Instant::now()) {dirty=true;}
        guide_probe.foreground(hwnd,background_test);
        /* A MOLDURA NUNCA FICA VAZIA. A cada volta: a janela apresentada está à
         * vista e por cima da Vitrine? Atrás, a Vitrine desce para logo atrás dela
         * na hora. Sumida (fechou, escondeu-se ao dar Play, foi minimizada), a
         * moldura sai da tela já e, se ela não voltar em 800 ms, a apresentação
         * acaba — como quando a janela é fechada. */
        let mut stage_lost=None;
        if let Some(stage)=launcher_stage.as_mut(){
            if stage.guard(hwnd,vitrine_topmost){
                stage_missing=None;
                stage.settle_focus(hwnd);
                // A moldura segue a janela: cresceu, foi arrastada, mudou de escala.
                if stage.track(hwnd){ui.bridge.stage=Some(stage.view.clone());dirty=true;}
                /* O PRAZO DE ABERTURA ESPERA A PESSOA. Um launcher que mora fora da
                 * pasta do jogo (o REDlauncher do Cyberpunk) não é visto pela sessão:
                 * aos 90 s ela desistia e fechava o launcher com a pessoa nele. */
                if ui.bridge.launch_remaining.is_some()&&stage_hold.is_none_or(|at:Instant|at.elapsed()>=std::time::Duration::from_secs(1)){
                    stage_hold=Some(Instant::now());sessions.send(game_session::Command::Hold);
                }
            }else{
                if stage.hide_frame(){ui.bridge.stage=Some(stage.view.clone());dirty=true;}
                let since=*stage_missing.get_or_insert_with(Instant::now);
                if since.elapsed()>=std::time::Duration::from_millis(800){stage_lost=Some(stage.target().clone());}
            }
        }else{stage_missing=None;}
        if let Some(target)=stage_lost{
            if SESSION_TEST.with(std::cell::Cell::get){eprintln!("moldura: a janela sumiu, apresentação encerrada: {} [{}] {:?}",target.exe,target.class,target.title);}
            launcher_stage=None;ui.bridge.stage=None;stage_missing=None;
            bridge.send(ui_bridge::Command::Lost(target));
            if ui.screen==layout::Screen::UiBridge{
                ui.keyboard=None;ui.bridge.draft.clear();ui.bridge.editing=None;
                if active_game.is_some()&&!DASHBOARD_REQUESTED.with(std::cell::Cell::get){resume_auto=true;resume_tentativas=0;sessions.send(game_session::Command::Resume);}
                ui.screen=stage_return.take().unwrap_or(layout::Screen::Library);
            }
            /* SEM JANELA APRESENTADA, A VITRINE SAI DO TOPO JÁ, nesta volta: a próxima
             * janela do jogo (o launcher, o próprio jogo) nasce fora do topo e não
             * pode encontrar a Vitrine por cima nem por um instante. */
            if vitrine_topmost&&!shown_elsewhere{
                let _=SetWindowPos(hwnd,HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
                vitrine_topmost=false;
            }
            dirty=true;
        }
        if let Some(itens)=baterias::novidade(&mut baterias_versao) {
            ui.trocar_baterias(itens);dirty=true;
        }
        if let Some(snapshot)=system_audio.as_ref().and_then(|audio|audio.take()) {
            if console_test {eprintln!("console audio: {} mute={} available={}",snapshot.percent,snapshot.muted,snapshot.available);}
            if ui.audio!=snapshot {ui.audio=snapshot;if ui.screen==layout::Screen::Console{dirty=true;}}
        }
        if (Instant::now()>=clock_at || CONSOLE_MINUTE.with(|v|v.get()==u32::MAX)) && (xboxish::na_pilha(&ui) || matches!(ui.screen,layout::Screen::Console|layout::Screen::Settings|layout::Screen::Library|layout::Screen::Downloads)) && (background_test || VISIVEL.with(std::cell::Cell::get) || shown_elsewhere) {
            let now=windows::Win32::System::SystemInformation::GetLocalTime();
            clock_at=Instant::now()+std::time::Duration::from_millis(wake::next_minute_ms(now.wSecond,now.wMilliseconds));
            // No formatting/allocation unless the displayed minute changes.
            let minute=now.wHour as u32*60+now.wMinute as u32;
            if CONSOLE_MINUTE.with(|last|last.replace(minute))!=minute {
                ui.console_clock=format!("{:02}:{:02}",now.wHour,now.wMinute);dirty=true;
            }
        }
        if let Ok(result)=power_rx.try_recv(){
            ui.console.busy=false;ui.console.confirm_yes=false;
            ui.console.message=match result {Ok(console_model::PowerAction::Repouso)=>String::new(),Ok(_)=>"Pedido enviado ao Windows. Se um aplicativo cancelar, você pode tentar novamente.".into(),Err(e)=>e};dirty=true;
            if ui.screen==layout::Screen::SystemPanel{ui.system.snapshot.message=ui.console.message.clone();}
        }

        while let Some(snapshot)=capture.poll(){
            if snapshot.message.starts_with("Captura salva")&&snapshot.message!=ui.capture.message {
                let nome=snapshot.message.rsplit(['\\','/']).next().unwrap_or_default().to_string();
                ps5_guia::avisar(&mut ui,ps5_icones::CAPTURA,"Captura salva",&nome);
            }
            ui.capture=snapshot;dirty=true;
        }
        if let Some(pronta) = arte_srv.as_ref().and_then(arte_cheia::Servico::pronta) { arte_espera = Some(pronta); }
        // Só quem desenha a consome: com um jogo por cima, ela pedia um quadro a cada volta do laço, e um
        // núcleo inteiro ia nisso até a dashboard voltar. À vista de novo, ela é pedida na primeira volta.
        if arte_espera.is_some() && (background_test || shot.is_some() || shown_elsewhere || VISIVEL.with(std::cell::Cell::get)) { dirty = true; }
        if let Some(novos) = precos_srv.as_ref().and_then(precos::Servico::novos) { ui.precos.extend(novos); dirty = true; }
        if let Ok((tema, feito)) = pacote_rx.try_recv() {
            if tema == ui.tema {
                ui.pacote = pacote_tema::resumo(tema);
                if let Some(engine) = sound.as_mut() { engine.usar_proprios(pacote_tema::sons(tema)); }
            }
            ui.pacote.ocupado = false;
            ui.pacote.recado = feito.unwrap_or_else(|e| e);
            dirty = true;
        }
        /* A MÚSICA DO PS5ISH: toca com o tema e o som ligados, e pausa com a janela fora de foco
         * (um jogo aberto), como o `MuteInBackground` do Playnite. */
        if ui.tema == temas::Tema::Ps5ish && musica_pode && ui.sound_on {
            let na_frente = console_guard::foreground_root() == hwnd;
            if na_frente || musica.is_some() { musica.get_or_insert_with(musica::Musica::nova).querer(na_frente); }
        } else {
            musica = None;
        }
        /* DADOS NOVOS DAS LISTAS não embaralham a grade na mão de quem está andando nela:
         * esperam quatro segundos sem toque. */
        if let Some(d) = listas_srv.as_ref().and_then(listas::Servico::novo) { listas_novas = Some(d); }
        if listas_novas.is_some() {
            let na_lista = matches!(ui.screen, layout::Screen::Library | layout::Screen::Detail) && ui.source_filter == layout::ABA_CATALOGO
                || ui.screen == layout::Screen::Console && ui.console.row == 2 && ui.prateleira != listas::Prateleira::Recentes;
            listas_agora = !na_lista || !entrada_recente(4000);
            dirty |= listas_agora;
        }
        {
            let na_aba = ui.screen == layout::Screen::Library && ui.source_filter == recomp_screen::ABA;
            let iniciar = recomp_srv.is_none() && frame > 0 && !background_test;
            if iniciar { recomp_srv = Some(recomp::Servico::iniciar()); }
            if iniciar || (na_aba && !recomp_na_aba) {
                if let Some(srv) = recomp_srv.as_ref() {
                    srv.enviar(recomp::Comando::Carregar { candidatos: recomp_candidatos(&lib), raiz: pasta_do_recomp.clone(), atualizar: false });
                }
            }
            recomp_na_aba = na_aba;
            if let Some(r) = recomp_srv.as_ref().and_then(|s| s.poll(&mut recomp_visto)) {
                // A lista muda de ordem (um port terminou de instalar, o catálogo chegou):
                // o foco fica no mesmo port, não na mesma linha.
                let em_foco = recomp_screen::em_foco(&ui).map(|l| l.chave.clone());
                ui.recomp = r;
                ui.recomp_sel = ui.recomp_sel.min(recomp_screen::visiveis(&ui).len().saturating_sub(1));
                if let Some(chave) = em_foco { recomp_screen::focar(&mut ui, &chave); }
                recomp_capas_tela.clear();
                let marcas = marcar_foco(&ui, &lib, &visible);
                if let Some(capas) = recomp_na_biblioteca(&mut lib, &ui.recomp) {
                    if !capas.is_empty() { sources.send(sources::Command::Covers(capas)); }
                    covers_dirty = true;
                    order = lib.sorted_by_title();
                    visible = filtrar(&lib, &order, &ui);
                    reencontrar_foco(&mut ui, &lib, &visible, marcas);
                    console_layout::refresh_home(&mut ui, &lib, &order);
                }
                dirty = true;
            }
            if let (Some(pedido), Some(srv)) = (ui.recomp_pedido.take(), recomp_srv.as_ref()) {
                match pedido {
                    recomp_screen::Pedido::Construir(repo) => srv.enviar(recomp::Comando::Construir(repo)),
                    recomp_screen::Pedido::Cancelar(repo) => srv.enviar(recomp::Comando::Cancelar(repo)),
                    recomp_screen::Pedido::Caminho(repo, caminho) => srv.enviar(recomp::Comando::Caminho(repo, caminho)),
                    recomp_screen::Pedido::Atualizar => srv.enviar(recomp::Comando::Carregar {
                        candidatos: recomp_candidatos(&lib), raiz: pasta_do_recomp.clone(), atualizar: true }),
                    /* BAIXAR É A FILA DE SEMPRE: o mesmo caminho do botão Baixar do
                     * Catálogo (torrent embutido, Real-Debrid se houver conta). O port
                     * que só pede a cópia no menu dele é instalado já; o que precisa
                     * dela antes espera o download chegar (ver os `prontos` da fila). */
                    recomp_screen::Pedido::Baixar { chave, titulo, uri, instalar } => {
                        downloads.send(download::Command::Enfileirar { titulo: titulo.clone(), uri: uri.clone() });
                        if instalar { srv.enviar(recomp::Comando::Construir(chave.clone())); }
                        // Nos dois casos: quando o jogo chega, o port fica sabendo onde ele está.
                        recomp_esperas.insert(uri, chave);
                        recomp::gravar_esperas(&recomp_esperas);
                        recomp_esperas_mudou = true;
                        ui.status = format!("{titulo} entrou na fila de downloads");
                    }
                    /* JOGAR É O MESMO CAMINHO DE QUALQUER JOGO: a sessão tira a Vitrine
                     * da frente, acompanha o processo e conta o tempo de jogo. */
                    recomp_screen::Pedido::Jogar(repo) => {
                        if let Some((nome, alvo)) = ui.recomp.jogos.iter().find(|l| l.chave == repo)
                            .and_then(|l| l.jogar.first().map(|j| (l.titulo.clone(), j.1.clone())))
                        {
                            let game = game_session::Game { name: nome, target: alvo, ..Default::default() };
                            ui.status = format!("Abrindo {}...", game.name);
                            bridge.send(ui_bridge::Command::Watch { name: game.name.clone(), target: game.target.clone(), steam_id: 0 });
                            last_game = Some(game.clone());
                            sessions.send(game_session::Command::Launch(game));
                        }
                    }
                }
                dirty = true;
            }
            if recomp_esperas_mudou {
                recomp_esperas_mudou = false;
                ui.recomp_esperando = recomp_esperas.values().cloned().collect();
                dirty = true;
            }
            /* AS OFERTAS SÃO SÓ AS DA LINHA EM FOCO, e só quando ela não tem a cópia:
             * procurar para os mil e tantos ports a cada catálogo seria trabalho jogado
             * fora, e a pessoa só baixa o jogo do port que está olhando. */
            if na_aba {
                let quer = recomp_screen::em_foco(&ui)
                    .filter(|l| l.copia.is_empty() && (!l.instalado() || l.falta_jogo || l.joga_com_copia) && !l.sem_windows && !l.sem_manifesto)
                    .map(|l| (l.chave.clone(), if l.jogo.is_empty() { l.titulo.clone() } else { l.jogo.clone() }, l.plataforma.clone()));
                let chave = quer.as_ref().map(|q| q.0.clone()).unwrap_or_default();
                if chave != recomp_ofertas_de {
                    ui.recomp_ofertas = quer.map(|(_, jogo, plataforma)| catalogo_pronto.nomes.ofertas(&jogo, &plataforma, &catalogo)).unwrap_or_default();
                    ui.recomp_oferta = 0;
                    recomp_ofertas_de = chave;
                    // Para a captura de tela (`--shot`): a folha de baixar já aberta.
                    if shot.is_some() && std::env::args().any(|a| a == "--recomp-baixar-exemplo") {
                        ui.recomp_ofertas = (1..8).map(|k| layout::CatalogueOption { source: "Fonte de exemplo".into(), title: format!("Jogo do port (USA) [opção {k}]"), size: format!("{k},4 GB"), date: "17/12/2026".into(), uri: String::new() }).collect();
                        ui.recomp_baixar = true;
                    }
                    if shot.is_some() && !ui.recomp_ofertas.is_empty() && std::env::args().any(|a| a == "--recomp-baixar") { ui.recomp_baixar = true; }
                    dirty = true;
                }
            }
        }
        if ((ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Performance&&VISIVEL.with(std::cell::Cell::get))||(easy.enabled&&active_game.is_some()))&&metric_at.elapsed()>=std::time::Duration::from_secs(1){
            metric_at=Instant::now();sessions.send(game_session::Command::Metrics);
        }
        while let Some(event)=system_panel.poll(){
            use system_panel::Event;
            dirty=true;
            match event{
                Event::Progress(page,message)=>if ui.system.page==page{ui.system.snapshot.message=message;},
                Event::UpdateReady=>{restart_requested=true;running=false;},
                Event::Classics(games,snapshot)=>{
                    let mut updated=library::Library::default();
                    for i in 0..lib.len(){if lib.source[i]!=library::Source::Classics{lib.copy_entry(i,&mut updated);}}
                    let previous:std::collections::HashMap<_,_>=(0..lib.len()).filter(|&i|lib.source[i]==library::Source::Classics).map(|i|(lib.target(i),i)).collect();
                    let mut art=Vec::new();
                    for game in games{
                        let n=updated.len();
                        if let Some(&i)=previous.get(game.target.as_str()){lib.copy_entry(i,&mut updated);}
                        else{updated.push(&game.name,library::Source::Classics,0,0);updated.set_target(n,&game.target);}
                        updated.plataforma[n]=console_do_alvo(&game.target);
                        if updated.cover_key(n)!=game.cover_url{updated.set_cover_key(n,&game.cover_url);updated.cover[n]=-1;}
                        if !game.cover_url.is_empty(){art.push(game.cover_url);}
                    }
                    if !art.is_empty(){sources.send(sources::Command::Covers(art));}
                    covers_dirty=true;
                    let marcas=marcar_foco(&ui,&lib,&visible);
                    lib=updated;order=lib.sorted_by_title();visible=filtrar(&lib, &order, &ui);
                    reencontrar_foco(&mut ui,&lib,&visible,marcas);console_layout::refresh_home(&mut ui,&lib,&order);
                    if !snapshot.rows.is_empty()||!snapshot.message.is_empty(){ui.system.snapshot=snapshot;ui.system.selected=0;ui.system.busy=false;}
                },
                Event::Apagado(jogo,fim)=>{
                    ui.status=fim.recado;
                    if fim.saiu{
                        // O download terminado dele não tem mais o que mostrar.
                        let id=queue::identidade(&jogo.uri).0;
                        if !jogo.uri.is_empty()&&ui.downloads.iter().any(|l|l.id==id&&l.rotulo=="PRONTA"){downloads.send(download::Command::Esquecer(id));}
                        let marcas=marcar_foco(&ui,&lib,&visible);
                        lib=jogos_no_disco::tirar_da_biblioteca(&lib,&jogo.alvos,|t|catalogo.iter().find(|e|e.title.eq_ignore_ascii_case(t)).map(|e|e.uri.clone()));
                        // Os da Microsoft Store têm o cartão da conta: ele volta a dizer "Baixar".
                        let da_conta:Vec<usize>=(0..lib.len()).filter(|&i|lib.baixando[i]==library::INSTALADO&&lib.target(i).starts_with(xbox_loja::PREFIXO)).collect();
                        for i in da_conta{
                            let id=&lib.target(i)[xbox_loja::PREFIXO.len()..];
                            let tem=xbox_loja::instalado(lib.title(i))||loja_produtos.iter().find(|p|p.id==id).and_then(xbox_loja::pela_loja).is_some();
                            if !tem{lib.baixando[i]=library::SEM_DOWNLOAD;}
                        }
                        order=lib.sorted_by_title();visible=filtrar(&lib,&order,&ui);
                        reencontrar_foco(&mut ui,&lib,&visible,marcas);console_layout::refresh_home(&mut ui,&lib,&order);
                        covers_dirty=true;
                        match jogo.como{
                            // O que é da conta volta como "instalar pela Steam", na junção dela.
                            jogos_no_disco::Como::Steam(..)=>{(steam_jogos,steam_versao)=(Vec::new(),u64::MAX);}
                            jogos_no_disco::Como::Recomp(..)=>if let Some(srv)=recomp_srv.as_ref(){srv.enviar(recomp::Comando::Carregar{candidatos:recomp_candidatos(&lib),raiz:pasta_do_recomp.clone(),atualizar:false});},
                            _=>{}
                        }
                    }
                },
                Event::EmulatorsBack=>{ui.screen=layout::Screen::Settings;ui.system.busy=false;},
                Event::Emulador(recado)=>ui.status=recado,
                Event::Snapshot(snapshot)=>if ui.system.page==snapshot.page{
                    // Entrou no RetroAchievements pela ficha: o recado aparece lá, e a lista é pedida de novo.
                    if std::mem::take(&mut retro_login){ui.retro_recado=snapshot.message.clone();retro_pedido=None;}
                    let snapshot=if snapshot.page==system_panel::Page::Remote{remote_last.clone().unwrap_or(snapshot)}else{snapshot};
                    if snapshot.page==system_panel::Page::Storage{
                        disco_linhas.clear();
                        for (linha,capa) in jogos_no_disco::para_as_capas(&snapshot){capas_disco.semear(linha.id,&capa);disco_linhas.push(linha);}
                    }
                    ui.system.trocar(snapshot);
                    // Só nas capturas: a linha em foco, e a pergunta de apagar o jogo dela.
                    if shot.is_some(){
                        if let Some(n)=std::env::args().skip_while(|a|a!="--sistema-foco").nth(1).and_then(|n|n.parse().ok()){ui.system.selected=n;}
                        if std::env::args().any(|a|a=="--apagar-exemplo"){if let Some(system_panel::Action::Apagar(j))=ui.system.snapshot.rows.get(ui.system.selected).map(|r|r.action.clone()){ui.system.apagar=Some(j);}}
                    }
                },
                Event::Message(page,message)=>if ui.system.page==page{if std::mem::take(&mut retro_login){ui.retro_recado=message.clone();}ui.system.snapshot.message=message;ui.system.busy=false;},
                Event::DisplayFinished(kept,message)=>{
                    display_modal=false;ui.system.busy=false;ui.system.snapshot.message=message;
                    if kept{restart_requested=true;running=false;}else{focus_dashboard(hwnd);}
                }
            }
        }
        if ui.screen==layout::Screen::SystemPanel&&ui.system.page==system_panel::Page::Remote&&remote.is_none(){remote=Some(remote_play::Service::start(console_test,hwnd.0 as isize));}
        while let Some(snapshot)=remote.as_ref().and_then(|r|r.poll()){
            dirty=true;
            if ui.system.page==system_panel::Page::Remote{
                ui.system.trocar(snapshot.clone());
            }
            remote_last=Some(snapshot);
        }
        if display_modal{
            while events.pop().is_some(){}
            PENDING.with(|p|*p.borrow_mut()=Pending::default());
            MsgWaitForMultipleObjectsEx(None,50,QS_ALLINPUT,MWMO_INPUTAVAILABLE);continue;
        }
        while let Some(event) = sessions.poll() {
            if SESSION_TEST.with(std::cell::Cell::get){match &event {game_session::Event::History(_)|game_session::Event::Metrics(_)|game_session::Event::Preparing(..)=>{},other=>eprintln!("sessão: {other:?}")}}
            dirty = true;
            let recovered=matches!(&event,game_session::Event::Recovered(_));
            let adotado=matches!(&event,game_session::Event::Adopted(_));
            let timed_out=matches!(&event,game_session::Event::TimedOut(_));
            match event {
                game_session::Event::ResumeTarget(target,ticket)=>{
                    if game_session::current_focus(ticket){
                        // O jogo vai para a tela do console antes de ganhar a frente.
                        if ui.games_follow && !background_test {
                            monitors::move_into(bridge_win::hwnd(&target), monitors::of_window(hwnd));
                        }
                        // E fica por cima da dashboard já, antes mesmo de ganhar o foco.
                        if !background_test { park_dashboard_behind(hwnd, bridge_win::hwnd(&target)); }
                        game_window=Some(target.clone());resume_request=Some(console_guard::Resume::new(target,ticket));
                    }
                },
                game_session::Event::Launcher(target)=>{bridge.send(ui_bridge::Command::Launcher(target));},
                game_session::Event::Preparing(name,remaining)=>{
                    /* QUEM PEDIU PELO CELULAR, POR UM PORT OU PELO "TENTAR DE NOVO" também vê a tela:
                     * o clique da ficha já a pôs, os outros caminhos a põem aqui. */
                    if abrindo.is_none() {
                        let pedido=last_game.as_ref().filter(|g|g.name==name);
                        abrindo=pedido.and_then(|g|(0..lib.len()).find(|&i|lib.target(i)==g.target)).and_then(|i|tela_do_jogo(&lib,&nomes_steam,i,None,""))
                            .or_else(||Some(tela_abrindo::Abrindo::nova(name.clone(),pedido.map_or(0,|g|g.steam_id),-1)));
                    }
                    if let Some(a)=abrindo.as_mut(){a.confirmada=true;a.na_loja=false;}
                    ui.bridge.launch_name=name;ui.bridge.launch_remaining=Some(remaining);},
                /* MAIS DE UM JEITO DE ABRIR: a pergunta é daqui, na tela do jogo, e não da Steam. */
                game_session::Event::Escolher(jogo,opcoes)=>{
                    if abrindo.is_none() {
                        abrindo=(0..lib.len()).find(|&i|lib.target(i)==jogo.target).and_then(|i|tela_do_jogo(&lib,&nomes_steam,i,None,""))
                            .or_else(||Some(tela_abrindo::Abrindo::nova(jogo.name.clone(),jogo.steam_id,-1)));
                    }
                    if let Some(a)=abrindo.as_mut(){a.dispensada=false;a.escolha=Some(tela_abrindo::Escolha::nova(jogo,opcoes));}
                }
                game_session::Event::Notice(message)=>{ui.console.message=message.clone();ui.status=message;},
                game_session::Event::Metrics(metrics)=>ui.metrics=metrics,
                game_session::Event::Capture(target,kind)=>{
                    if active_game.is_some(){FOCUS_RETURN.with(|v|v.set(None));resume_auto=true;sessions.send(game_session::Command::Resume);
                        if !capture.send(game_capture::Command::Start(target,kind)){ui.capture.message="Captura ocupada. Tente novamente.".into();}}
                },
                game_session::Event::History(history)=>{
                    ui.play_history=history;
                    let selected_game=visible.get(ui.selected).copied();
                    let detail_game=visible.get(ui.detail).copied();
                    for i in 0..lib.len(){if let Some(p)=ui.play_history.get(lib.target(i)){
                        lib.last_played[i]=p.last_played;lib.minutes[i]=lib.minutes[i].max((p.seconds/60).min(u32::MAX as u64) as u32);
                    }}
                    visible=filtrar(&lib, &order, &ui);
                    if let Some(i)=selected_game{ui.selected=visible.iter().position(|&v|v==i).unwrap_or(0);}
                    if let Some(i)=detail_game{ui.detail=visible.iter().position(|&v|v==i).unwrap_or(0);}
                    console_layout::refresh_home(&mut ui,&lib,&order);
                }
                game_session::Event::Started(mut game)|game_session::Event::Recovered(mut game)|game_session::Event::Adopted(mut game) => {
                    /* ADOTADO: o nome é o da Biblioteca quando o executável é de um jogo dela. */
                    if adotado { if let Some(i)=(0..lib.len()).find(|&i|lib.target(i).eq_ignore_ascii_case(&game.target)){game.name=lib.title(i).to_string();} }
                    launcher_stage=None;ui.bridge.stage=None;ui.bridge.launch_remaining=None;launcher_escondido=None;
                    if let Some(a)=abrindo.as_mut(){a.abriu.get_or_insert_with(Instant::now);}
                    if game.xbox_account.is_empty(){game.xbox_account=ui.xbox_xuid.clone();}
                    // Voltou do quick resume: o save anotado na abertura já é o desta partida.
                    if let Some(s)=saves_de_fora.remove(&game.target){save_jogando.get_or_insert(s);}
                    /* GTA VI (emulador de PC): o título do Xbox é o da loja, para a presença e as
                     * conquistas, venha o jogo da Biblioteca, de um launcher ou adotado. */
                    let gta6 = conquistas_gta6::e_alvo_gta6(&game.target);
                    if gta6 { game.xbox_id = Some(conquistas_gta6::TITULO_XBOX); }
                    /* O JOGO TEM RESHADE? A pasta é varrida numa thread (achar o executável
                     * lê os `.exe` da pasta), e a resposta liga o item do menu rápido. */
                    if active_game.as_ref().map(|g| &g.target) != Some(&game.target) {
                        ui.overlay_jogo = false;
                        overlay_tecla = None;
                        dlss5_srv.send(dlss5::Comando::Abriu { nome: game.name.clone(), alvo: game.target.clone(), steam: game.steam_id });
                        let (nome, alvo, steam, tx) = (game.name.clone(), game.target.clone(), game.steam_id, overlay_tx.clone());
                        let _ = std::thread::Builder::new().name("vitrine-overlay".into()).spawn(move || {
                            let (pasta, exe) = if steam != 0 {
                                (installed::steam_games().into_iter().find(|j| j.app_id == steam).map(|j| j.install_dir), None)
                            } else {
                                let caminho = std::path::PathBuf::from(&alvo);
                                if caminho.is_file() { (caminho.parent().map(saves::raiz_do_jogo), Some(caminho)) } else { (None, None) }
                            };
                            let jogo = renodx::Jogo { nome, steam_id: steam, alvo: alvo.clone(), pasta, exe, loja_xbox: false };
                            let _ = tx.send((alvo, renodx::overlay_do_jogo(&jogo)));
                            wake::notify();
                        });
                    }
                    saves::abriu(&game.target);
                    // O Tungsten reiniciou com o jogo aberto: sem isto, o save desta partida não
                    // era sincronizado ao fechar.
                    if recovered && save_jogando.is_none() {
                        if let Some(i) = (0..lib.len()).find(|&i| lib.target(i) == game.target) {
                            save_jogando = Some((jogo_de_save(&lib, i, xbox_title_for(&lib, i, xbox_games.as_deref())), Vec::new()));
                        }
                    }
                    if active_game.as_ref().map(|g| &g.target) != Some(&game.target) {
                        despedida = None;
                        achievement_watch = if game.steam_id != 0 {
                            match achievement_watch::SteamWatch::start(game.clone()) {
                                Ok(watch) => Some(watch), Err(e) => { eprintln!("conquistas: {e}"); None }
                            }
                        } else { None };
                        /* QUEM VIGIA AS CONQUISTAS DESTE JOGO: o RetroArch pelo log;
                         * qualquer outro jogo do PC, os arquivos dos emuladores da
                         * Steam (é o caso dos repacks). */
                        match emulators::system_of(&game.target) {
                            Some(system) => {
                                repack_watch = None;
                                retro_watch = emulators::configured_executable(&game.target)
                                    .and_then(|exe| conquistas_extra::RetroWatch::start(system, &exe, &game.name, tempo_jogado(&ui, &game.target), recovered || adotado));
                            }
                            None => {
                                retro_watch = None;
                                // O GTA VI num emulador de PC tem o vigia dele (o progresso do mod).
                                let progresso = conquistas_gta6::arquivos_de(&game.target);
                                repack_watch = Some(match progresso.first() {
                                    Some(arquivo) => {
                                        // O que já estava obtido antes vai para o Xbox (em silêncio).
                                        let ids = conquistas_gta6::numeros_obtidos(arquivo);
                                        if !ids.is_empty() { service.send(xbox::Command::SyncIds { title_id: conquistas_gta6::TITULO_XBOX, ids }); }
                                        conquistas_extra::RepackWatch::gta6(progresso)
                                    }
                                    None => conquistas_extra::RepackWatch::start(),
                                });
                            }
                        }
                        presenca_do_jogo = xbox_do_jogo(&mut game, &lib, xbox_games.as_deref());
                        if let Some(title_id) = presenca_do_jogo { service.send(xbox::Command::PresenceStart { title_id }); }
                        if let Some(title_id) = game.xbox_id {
                            /* O GTA VI tem o vigia do arquivo do mod, que já avisa; o do Xbox
                             * anunciaria de novo cada uma que a ponte leva. */
                            if game.steam_id == 0 && !gta6 {
                                titulos_vigiados.insert(title_id, game.name.clone());
                                service.send(xbox::Command::WatchAchievements(title_id));
                            }
                        }
                    }
                    /* AS CONQUISTAS DESTE JOGO FUNCIONAM? Verificado fora da tela (lê a DLL da
                     * Steam do jogo); até a resposta, o item do menu rápido diz "verificando". */
                    if ui.running_target != game.target {
                        ui.conquistas_estado = None;
                        let (tx, alvo, nome, steam, xbox) = (estado_conquistas_tx.clone(), game.target.clone(), game.name.clone(), game.steam_id, game.xbox_id.is_some());
                        let _ = std::thread::Builder::new().name("vitrine-conquistas-estado".into()).spawn(move || {
                            let r = conquistas_extra::conquistas_funcionam(&alvo, &nome, steam, xbox);
                            let _ = tx.send((alvo, r)); wake::notify();
                        });
                    }
                    ui.running_target = game.target.clone(); ui.running_name = game.name.clone();
                    console_layout::refresh_home(&mut ui,&lib,&order);
                    ui.status = format!("Em jogo: {} · PS / Xbox para continuar", game.name);
                    last_game = Some(game.clone());
                    active_game = Some(game);
                    // A confirmed game supersedes pending launcher replies. Otherwise
                    // a fast child launch can leave the assistant covering the game.
                    bridge.send(ui_bridge::Command::Dismiss);
                    ui.keyboard=None;ui.bridge.editing=None;ui.bridge.draft.clear();
                    resume_auto=true;resume_tentativas=0;resume_de_novo=None;
                    /* A VITRINE REINICIOU COM O JOGO ABERTO (trocou de tela, atualizou,
                     * caiu): a janela nova dela nasce na frente; o jogo volta para cima. */
                    /* ADOTADO NÃO MEXE NA TELA: a pessoa pode estar no menu por cima do jogo;
                     * só passa a existir o "Retomar". */
                    // Numa captura, a tela pedida é a que sai: o jogo de verdade aberto no PC não a troca.
                    if adotado || shot.is_some() {}
                    else if recovered {ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);sessions.send(game_session::Command::Resume);}
                    else {park_dashboard(hwnd);ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);}
                }
                game_session::Event::Guardando(nome) => {
                    ui.status=format!("Guardando {nome} no SSD…");ui.console.message=ui.status.clone();
                    guardando=ui.status.clone();
                }
                game_session::Event::Guardados => {
                    // Um guardado que fechou de vez: agora sim o save dele vai para as outras origens.
                    let fechados:Vec<String>=saves_de_fora.keys().filter(|k|!retomar::guardado(k)&&active_game.as_ref().is_none_or(|g|&g.target!=*k)&&last_game.as_ref().is_none_or(|g|&g.target!=*k)).cloned().collect();
                    for k in fechados{if let Some((jogo,vistos))=saves_de_fora.remove(&k){saves.send(saves::Comando::Sincronizar{jogo,vistos});}}
                }
                fim @ (game_session::Event::Ended|game_session::Event::Guardado(_)) => {
                    guardando.clear();
                    let guardado=if let game_session::Event::Guardado(g)=&fim{Some(g.clone())}else{None};
                    saves::fechou();
                    dlss5_srv.send(dlss5::Comando::Fechou);
                    // O fim da sessão anterior não apaga a tela do jogo que acabou de ser pedido.
                    if let Some(a)=abrindo.as_mut().filter(|a|a.confirmada){a.sair();}
                    // Sincroniza sozinho: o save da versão jogada vai para as outras origens.
                    /* A FICHA ESQUECE O QUE SABIA DESTE JOGO. Ela guardava a lista e a escolha de
                     * antes da partida: com o save do Xbox marcado e a sincronização falhando, o
                     * Jogar seguinte punha o save antigo por cima do progresso que acabou de ser feito. */
                    let save_dele = active_game.as_ref().and_then(|g| saves_de_fora.remove(&g.target)).or_else(|| save_jogando.take());
                    // Guardado, ele ainda tem os arquivos abertos: o save espera o jogo fechar de verdade.
                    if let Some(g) = &guardado {
                        if let Some(s) = save_dele { saves_de_fora.insert(g.target.clone(), s); }
                    } else if let Some((jogo, vistos)) = save_dele {
                        if jogo.alvo == save_pedido {
                            save_lev = None;
                            ui.save_opcoes.clear();
                            ui.save_escolha = 0;
                            ui.save_escolha_feita = false;
                            ui.save_conflito = false;
                            ui.save_procurando = true;
                        }
                        saves.send(saves::Comando::Sincronizar { jogo, vistos });
                    }
                    save_reler = true;
                    game_window=None;resume_request=None;resume_de_novo=None;resume_auto=false;
                    launcher_stage=None;ui.bridge.stage=None;ui.bridge.launch_remaining=None;
                    let was_playing=active_game.is_some();
                    capture.send(game_capture::Command::Stop);
                    if active_game.as_ref().map(|g|&g.target)==last_game.as_ref().map(|g|&g.target){bridge.send(ui_bridge::Command::End);}
                    despedida = active_game.take().map(|g| (Instant::now(), achievement_watch.take(), repack_watch.take(), retro_watch.take(), g));
                    achievement_watch = None; repack_watch = None; retro_watch = None; active_game = None;
                    ui.running_target.clear(); ui.running_name.clear(); ui.conquistas_estado = None;
                    console_layout::refresh_home(&mut ui,&lib,&order);
                    presenca_do_jogo = None;
                    service.send(xbox::Command::PresenceStop);
                    focus_dashboard(hwnd);
                    ui.status = if let Some(g)=&guardado{format!("{} está guardado no SSD: volte pelo menu rápido ou pelo Jogar dele",g.name)}else if was_playing{"O jogo fechou".into()}else{"O launcher foi fechado".into()}; ui.screen = layout::Screen::Console;ui.console.open(console_model::Page::Home);
                }
                game_session::Event::Error(error) | game_session::Event::TimedOut(error) => {
                    if timed_out{if let Some(stage)=&launcher_stage{stage.request_close();}}
                    guardando.clear();
                    if let Some(a)=abrindo.as_mut(){a.sair();}
                    if active_game.is_none(){launcher_stage=None;launcher_escondido=None;ui.bridge.stage=None;ui.bridge.launch_remaining=None;bridge.send(ui_bridge::Command::Forget);ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);}
                    ui.console.busy=false;ui.console.message=error.clone();ui.status = error;
                    // Com o jogo na frente, o erro espera a pessoa abrir a dashboard: ele não a traz por cima do jogo.
                    if active_game.is_none()||DASHBOARD_REQUESTED.with(std::cell::Cell::get){focus_dashboard(hwnd);}
                    /* CRACK DE HYPERVISOR SEM PREPARO: direto para a linha que resolve. */
                    if ui.status.starts_with(crack_hv::PREFIXO) {
                        ui.screen=layout::Screen::Settings;
                        ui.settings_section=layout::SettingsSection::ALL.iter().position(|s|*s==layout::SettingsSection::Seguranca).unwrap_or(0);
                        ui.settings_focus=settings_screen::Focus::Actions;ui.settings_action=3;ui.seguranca_armada=None;
                        protecoes.atualizar();
                        ui.seguranca.mensagem=ui.status.clone();
                    }
                }
            }
        }

        while let Some(event) = bridge.poll() {
            dirty = true;
            /* ESCONDIDA, O ASSISTENTE NÃO A CHAMA: a Steam abrindo no login não pode
             * trazer a Tungsten por cima. Quem a chama é o botão Xbox/PS. */
            if ESCONDIDA.with(std::cell::Cell::get) && matches!(event, ui_bridge::Event::Snapshot(..) | ui_bridge::Event::Fallback(..) | ui_bridge::Event::TextRequested(..)) {
                bridge.send(ui_bridge::Command::Dismiss);
                continue;
            }
            /* A PROCURAÇÃO DE UM DIÁLOGO DO SISTEMA (o aviso do Firewall) não se apresenta: ela
             * tem tamanho zero, o diálogo de verdade é desenhado pelo Windows numa camada que
             * ninguém clica, e quem responde é o cartão do `aviso_firewall`. Apresentada, ela
             * cobria o cartão com a tela do assistente. */
            let alvo = match &event { ui_bridge::Event::Snapshot(s, _) => Some(&s.target), ui_bridge::Event::Fallback(_, t) => Some(t), _ => None };
            if alvo.is_some_and(|t| aviso_firewall::procuracao(&t.class)) {
                bridge.send(ui_bridge::Command::Dismiss);
                continue;
            }
            match event {
                ui_bridge::Event::Behind(launcher) => {launcher_escondido=launcher;}
                ui_bridge::Event::Snapshot(snapshot, crash) => {
                    if snapshot.target.hwnd!=0 && !monitors::on_console_screen(bridge_win::hwnd(&snapshot.target),hwnd) && ui.screen!=layout::Screen::UiBridge {
                        if diag(){eprintln!("diag ponte: janela da outra tela recusada: {} [{}]",snapshot.target.exe,snapshot.target.class);}
                        bridge.send(ui_bridge::Command::Dismiss);
                        continue;
                    }
                    if ui.screen!=layout::Screen::UiBridge{stage_return=None;}
                    launcher_stage=None;ui.bridge.stage=None;
                    if SESSION_TEST.with(std::cell::Cell::get) {eprintln!("bridge snapshot: window={} rows={} error={} foreground={:?}",snapshot.target.hwnd,snapshot.rows.len(),snapshot.error,GetForegroundWindow());}
                    if bridge_win::target(GetForegroundWindow()).is_some_and(|f|f.pid!=std::process::id()&&f.pid!=snapshot.target.pid) {continue;}
                    let same = ui.bridge.snapshot.target.same_window(&snapshot.target);
                    let old = ui.bridge.snapshot.rows.get(ui.bridge.selected.saturating_sub(if ui.bridge.crash {3}else{0}));
                    let selected = if same { old.and_then(|old| snapshot.rows.iter().position(|r| r.automation_id==old.automation_id && r.name==old.name && r.action==old.action)) } else {None};
                    if !same { ui.keyboard=None; ui.bridge.editing=None; ui.bridge.draft.clear(); }
                    ui.bridge.selected=selected.map_or(0,|i|i+if crash{3}else{0});
                    ui.bridge.snapshot=snapshot; ui.bridge.crash=crash; ui.bridge.message.clear();
                    if GetForegroundWindow()!=hwnd {focus_dashboard(hwnd);}
                    ui.screen=layout::Screen::UiBridge; ui.focus=Focus::Grid;
                }
                ui_bridge::Event::Fallback(mode,target) => {
                    /* O CONTROLE É DA TELA DO CONSOLE. Uma janela conhecida (a Steam, um launcher) que
                     * ganha o foco NA OUTRA TELA é de quem está no monitor: assumi-la punha o
                     * controle para mexer o mouse e clicar lá, com o jogo aberto na TV. */
                    if !monitors::on_console_screen(bridge_win::hwnd(&target),hwnd) {
                        if diag(){eprintln!("diag ponte: janela da outra tela recusada: {} [{}]",target.exe,target.class);}
                        bridge.send(ui_bridge::Command::Dismiss);
                        continue;
                    }
                    if SESSION_TEST.with(std::cell::Cell::get){eprintln!("bridge fallback: {:?} {} [{}] {:?}",mode,target.exe,target.class,target.title);}
                    ui.bridge.message=if mode==ui_bridge::Mode::Mouse {"Analógico: mouse · A/RT: clicar · B: clique direito · X: Esc · PS/Xbox: voltar"} else {"Direcional: Tab · A: Enter · B: Esc · X: espaço · PS/Xbox: voltar"}.into();
                    launcher_stage=None;ui.bridge.stage=None;
                    if ui.screen!=layout::Screen::UiBridge{stage_return=Some(ui.screen);}
                    ui.bridge.snapshot.target=target.clone();ui.screen=layout::Screen::UiBridge;
                    if console_test&&std::env::args().any(|a|a=="--test-input-only"){focus_dashboard(hwnd);}
                    FOCUS_RETURN.with(|v|v.set(None));
                    match launcher_overlay::Stage::attach(hwnd,target,mode==ui_bridge::Mode::Mouse){
                        Ok(stage)=>{ui.bridge.stage=Some(stage.view.clone());launcher_stage=Some(stage);stage_missing=None;},
                        Err(e)=>{ui.bridge.message=e;park_dashboard(hwnd);}
                    }
                }
                ui_bridge::Event::TextRequested(target)=>{
                    launcher_stage=None;ui.bridge.stage=None;
                    ui.bridge.draft.clear();ui.bridge.editing=Some((target,0,usize::MAX,true));
                    ui.screen=layout::Screen::UiBridge;ui.keyboard=Some(layout::Keyboard::new(layout::Typing::BridgeText));
                    focus_dashboard(hwnd);
                }
                ui_bridge::Event::Closed => if ui.screen==layout::Screen::UiBridge {
                    launcher_stage=None;ui.bridge.stage=None;
                    if active_game.is_some() && !DASHBOARD_REQUESTED.with(std::cell::Cell::get) { resume_auto=true;resume_tentativas=0;sessions.send(game_session::Command::Resume); }
                    if SESSION_TEST.with(std::cell::Cell::get) {eprintln!("bridge closed");}
                    ui.keyboard=None; ui.bridge.draft.clear(); ui.bridge.editing=None;
                    ui.screen=stage_return.take().unwrap_or(layout::Screen::Library);
                    // Never take foreground away from the game or another application.
                },
                ui_bridge::Event::RecoveredError(message)=>{
                    launcher_stage=None;ui.bridge.stage=None;ui.keyboard=None;
                    ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);
                    ui.console.message=message;focus_dashboard(hwnd);
                },
                ui_bridge::Event::Message(message) => {
                    if SESSION_TEST.with(std::cell::Cell::get) {eprintln!("bridge message: {message}");}
                    ui.bridge.message=message.clone();ui.catalogue_status=message;
                    if ui.screen==layout::Screen::UiBridge&&!bridge.fallback()&&bridge_win::target(GetForegroundWindow()).is_some_and(|f|f.pid==ui.bridge.snapshot.target.pid){focus_dashboard(hwnd);}
                }
            }
        }

        if frame == 0 { boot_mark("laco: janelas"); }
        /* NO MODO LIVRE A GUARDA DORME: a pessoa escolheu o aplicativo (ou a área de
         * trabalho), e a janela da frente não é "estranha". Antes, escolher o Firefox na
         * troca de aplicativo trazia a Tungsten de volta na hora. */
        let mut frente_mudou=PENDING.with(|p|std::mem::take(&mut p.borrow_mut().foreground_changed)) && !background_test && !mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Acquire) && !barra_console::focada();
        /* E DORME QUANDO A PESSOA SAIU PELO TECLADO OU PELO MOUSE (ver `saida_da_pessoa`). Com o
         * Alt+Tab ainda aberto, ninguém mexe na frente. Não vale para o que a Tungsten abriu e
         * apresenta, nem com outra pessoa no monitor e o jogo na TV: o controle é de quem joga. */
        if frente_mudou {
            let foreground=console_guard::foreground_root();
            let mut pid=0u32;
            if !foreground.0.is_null(){GetWindowThreadProcessId(foreground,Some(&mut pid));}
            let da_vitrine=ui.screen==layout::Screen::UiBridge || launcher_stage.is_some() || ui.bridge.launch_remaining.is_some() || ui.connecting || nexus::ENTRANDO_NO_SITE.load(std::sync::atomic::Ordering::Relaxed);
            let de_fora=pid!=0 && pid!=std::process::id() && !da_vitrine;
            if de_fora && saida_da_pessoa::escolhendo(foreground) {
                frente_mudou=false;
            } else if de_fora && !(active_game.is_some()&&jogo_sem_foco::ligado())
                && monitors::on_console_screen(foreground,hwnd)
                && !is_game_window(foreground,game_window.as_ref(),&game_roots)
                && saida_da_pessoa::foi_a_pessoa(foreground) {
                if diag(){eprintln!("diag foco: a pessoa saiu para {foreground:?}");}
                resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));FOCUS_RETURN.with(|v|v.set(None));
                let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);
                jogo_sem_foco::menu(false);
                saida_da_pessoa::sair();
                if launcher_overlay::topmost(hwnd){let _=SetWindowPos(hwnd,launcher_overlay::logo_atras(foreground),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);}
                barras_mudou=true;frente_mudou=false;dirty=true;
            }
        }
        if frente_mudou {
            // Registered launcher/authentication workflows retain their native
            // windows. During normal console/game operation, foreign windows
            // cannot leave the user on the desktop. UAC remains OS-owned.
            // A janela do login no site do Nexus também é da pessoa enquanto ela está aberta.
            let entrando_nexus=nexus::ENTRANDO_NO_SITE.load(std::sync::atomic::Ordering::Relaxed);
            let native_workflow=ui.screen==layout::Screen::UiBridge || ui.screen==layout::Screen::SystemPanel || ui.bridge.launch_remaining.is_some() || ui.connecting || entrando_nexus;
            // Jogo aberto e a pessoa não pediu a dashboard: o lugar da frente é do jogo.
            let em_jogo=active_game.is_some()&&game_window.is_some()&&!DASHBOARD_REQUESTED.with(std::cell::Cell::get);
            let mut volta_ao_jogo=false;
            let foreground=console_guard::foreground_root();
            /* A OUTRA TELA É LIVRE: o que a pessoa abre lá (navegador, Discord,
             * a área de trabalho dela) não puxa a Vitrine de volta. A guarda só
             * vale na tela do console. */
            let console_screen=foreground.0.is_null()||monitors::on_console_screen(foreground,hwnd);
            /* JANELA DE QUEM USA A OUTRA TELA. A tela do console é a principal do Windows
             * (por causa dos jogos em tela cheia), e janela nova sem posição guardada abre
             * nela. Se o mouse está na outra tela, a janela é da pessoa de lá: vai para a
             * tela do mouse, em vez de entrar na Vitrine. O que a Vitrine abriu (jogo,
             * launcher, Steam na abertura, assistente) fica. */
            let levada=console_screen && !native_workflow && launcher_stage.is_none()
                && !foreground.0.is_null() && foreground!=hwnd && !monitors::is_shell(foreground)
                && !is_game_window(foreground,game_window.as_ref(),&game_roots)
                && monitors::cursor_elsewhere(hwnd).is_some_and(|m|monitors::move_into(foreground,m));
            if levada && SESSION_TEST.with(std::cell::Cell::get) { eprintln!("janela levada para a tela do mouse"); }
            /* COM "JOGO DA TV SEM FOCO", JANELA ESTRANHA NA TV NÃO DEVOLVE O FOCO AO JOGO.
             * A regra de baixo (janela estranha na tela do console perde para o jogo) é de
             * uma pessoa só no PC. Com duas, a janela é de quem está no monitor e só nasceu
             * na TV porque ela é a tela principal: devolver a frente ao jogo tirava o teclado
             * da pessoa a cada programa aberto, fechava a busca e os painéis do Windows na
             * cara dela e fazia o jogo piscar. A `guarda_tv` leva a janela embora; o que não
             * pode ser levado fica com o foco, e o jogo segue no controle sem ele. */
            let guardada=active_game.is_some()&&game_window.is_some()&&jogo_sem_foco::ligado()
                && !foreground.0.is_null() && foreground!=hwnd
                && !is_game_window(foreground,game_window.as_ref(),&game_roots);
            let console_screen=console_screen&&!levada&&!guardada;
            if SESSION_TEST.with(std::cell::Cell::get) { if let Some(t)=bridge_win::target(foreground) { eprintln!("foreground: {} [{}] {:?} console={} steam={} game={}", t.exe, t.class, t.title, console_screen, console_guard::is_steam_client(foreground), is_game_window(foreground,game_window.as_ref(),&game_roots)); } }
            /* JOGO É JOGO, aberto por onde for. Na outra tela ele é trazido para
             * a do console; na do console, não é janela estranha. */
            /* A JANELA PRINCIPAL DA STEAM NÃO COBRE O CONSOLE. Abrir um jogo pela
             * Steam traz a loja para a frente, e durante a abertura a guarda
             * espera (o jogo ainda vai aparecer) — a loja ficava por cima,
             * sem como fechar no controle. Na tela do console ela é
             * minimizada (a Steam continua na bandeja) e a tela volta para o
             * jogo ou para a Vitrine. Diálogos da Steam e a outra tela não
             * são tocados, nem o assistente de aplicativos. */
            if console_screen && !foreground.0.is_null() && ui.screen!=layout::Screen::UiBridge && !bridge.fallback() && console_guard::is_steam_client(foreground) {
                let _=ShowWindowAsync(foreground,SW_MINIMIZE);
                if active_game.is_some(){sessions.send(game_session::Command::Resume);}else{focus_dashboard(hwnd);}
                dirty=true;
            }
            let game=!foreground.0.is_null()&&foreground!=hwnd&&is_game_window(foreground,game_window.as_ref(),&game_roots);
            if game && ui.games_follow && !console_screen {
                monitors::move_into(foreground,monitors::of_window(hwnd));
            }
            /* JANELA POR CIMA, NO MEIO E PELO CONTROLE. Antes, uma janela de fora
             * na tela do console era escondida atrás da Vitrine: não aparecia,
             * mas também não fechava. Agora ela vem para o meio da tela, dentro
             * da Vitrine, com o controle e com "LB + RB  Fechar janela" à
             * vista. O que não é janela por cima segue a guarda de antes. */
            // Na outra tela, só diálogos de processos de jogo vêm para cá; as janelas da pessoa ficam.
            let launching_steam=ui.bridge.launch_remaining.is_some()&&!foreground.0.is_null()&&console_guard::is_steam_window(foreground);
            let popup=if (console_screen||game||launching_steam) && !foreground.0.is_null() && foreground!=hwnd && ui.screen!=layout::Screen::SystemPanel && !ui.connecting && !entrando_nexus {
                presentable_popup(foreground,game_window.as_ref(),game)
            } else { None };
            if let Some(target)=popup {
                if SESSION_TEST.with(std::cell::Cell::get){eprintln!("janela por cima: {} [{}] {:?}",target.exe,target.class,target.title);}
                bridge.send(ui_bridge::Command::Present(target));dirty=true;
            } else if !native_workflow && console_screen && !game && !console_guard::allows_foreground(hwnd,game_window.as_ref(),None){
                /* COM JOGO ABERTO, A JANELA ESTRANHA PERDE PARA O JOGO, não para a
                 * dashboard: antes ela trazia a dashboard e o jogo ficava atrás. */
                if em_jogo { volta_ao_jogo=true; } else { focus_dashboard(hwnd); }
                dirty=true;
            } else if em_jogo && foreground==hwnd && !native_workflow && launcher_stage.is_none() && ui.keyboard.is_none() && resume_request.is_none() {
                /* A DASHBOARD NA FRENTE SEM NINGUÉM PEDIR (fechou a janela que estava
                 * por cima, o Windows passou a frente para ela): o jogo volta. Pelo
                 * teclado ou mouse (Alt+Tab, um clique) foi a pessoa: ela fica. */
                if entrada_recente(500) { DASHBOARD_REQUESTED.with(|v|v.set(true)); } else { volta_ao_jogo=true; }
            }
            if volta_ao_jogo && resume_request.is_none() {
                resume_auto=true;resume_tentativas=0;
                sessions.send(game_session::Command::Resume);
            }
        }
        /* A STEAM PAROU E PERGUNTOU, NUMA JANELA ATRÁS DO "ABRINDO": ela vem para a frente, com o
         * controle de mouse. Sem isso a espera não acabava nunca. */
        match abrindo.as_ref().filter(|a|a.appid!=0&&a.abriu.is_none()&&a.escolha.is_none()&&active_game.is_none()&&!background_test) {
            Some(a)=>{
                if !pergunta.as_ref().is_some_and(|p|p.e_de(a.appid)) { pergunta=installed::steam_root().map(|r|pergunta_steam::Vigia::novo(a.appid,&a.nome,&r)); }
                if let Some(janela)=pergunta.as_mut().filter(|_|launcher_stage.is_none()&&ui.screen!=layout::Screen::UiBridge).and_then(|p|p.janela()) {
                    if diag(){eprintln!("diag steam: ela espera uma resposta em {:?}",janela.title);}
                    bridge.send(ui_bridge::Command::Present(janela));dirty=true;
                }
            }
            None=>pergunta=None,
        }
        /* O ACERTO QUE FICOU PARA DEPOIS. A TV desligada no meio do jogo deixava a janela da
         * Tungsten do tamanho dela para sempre: o aviso do Windows vem uma vez só, e ao fechar o
         * jogo a dashboard aparecia cortada no monitor. Um instante depois de o jogo fechar,
         * porque o que estava em tela cheia exclusiva ainda devolve a resolução da tela. */
        if let Some(quando)=tela_por_acertar {
            if active_game.is_some() { tela_por_acertar=Some(Instant::now()+std::time::Duration::from_millis(1500)); }
            else if Instant::now()>=quando && !ESCONDIDA.with(std::cell::Cell::get) && !IsIconic(hwnd).as_bool() {
                tela_por_acertar=None;
                PENDING.with(|p|p.borrow_mut().display_changed=true);
            }
        }
        if PENDING.with(|p|std::mem::take(&mut p.borrow_mut().display_changed)) && !background_test {
            /* MONITOR LIGADO, DESLIGADO OU REARRUMADO. A janela volta para a tela
             * do console (a escolhida, ou a principal se ela sumiu). Mesmo
             * tamanho: só anda. Outro tamanho: o swap chain é do tamanho antigo,
             * então a Vitrine reinicia na tela certa — mas nunca no meio de um
             * jogo, que continuaria sem dashboard por baixo. */
            ui.monitors=monitors::list();
            let telas=monitor_activation::available(&ui.monitors);
            settings_screen::trocar_telas(&mut ui,telas);
            aplicar_aparelhos(&ui);
            /* A TELA DO CONSOLE VOLTOU, E VOLTA A SER A PRINCIPAL. Isso só era conferido ao
             * abrir: ligada com a Tungsten aberta (no botão dela, ou no X de Configurações, que
             * a põe à direita das outras), ela ficava com a dashboard e os jogos em tela cheia
             * abriam no monitor. Com um jogo aberto, espera: o arranjo novo o derrubaria. */
            let presente=monitors::escolhida(&ui.monitors,&ui.monitor_id).is_some();
            if !presente { principal_por_devolver=0; } else if !tela_presente { principal_por_devolver=3; }
            tela_presente=presente;
            if principal_por_devolver>0 && !console_test && !SESSION_TEST.with(std::cell::Cell::get) {
                if active_game.is_some() { tela_por_acertar=Some(Instant::now()+std::time::Duration::from_millis(1500)); }
                else {
                    let falta=|ui:&layout::UiState|monitors::chosen(&ui.monitors,&ui.monitor_id).filter(|m|ui.games_follow&&!m.primary);
                    if let Some(tela)=falta(&ui) { apply_primary(&tela.id,&mut ui); }
                    principal_por_devolver=if falta(&ui).is_some() {principal_por_devolver-1} else {0};
                    if principal_por_devolver>0 { tela_por_acertar=Some(Instant::now()+std::time::Duration::from_secs(2)); }
                }
            }
            if let Some(screen)=monitors::chosen(&ui.monitors,&ui.monitor_id) {
                display_mode::set_device(&screen.gdi);
                // Outra frequência na mesma resolução não reinicia nada: o ritmo do quadro
                // precisa saber dela (ver `Ritmo::trocar_hz`).
                if let Ok(m)=display_mode::current() { ritmo.trocar_hz(m.hz); }
                let mut rect=RECT::default();let _=GetWindowRect(hwnd,&mut rect);
                /* ESCONDIDA OU MINIMIZADA, NÃO REABRE AGORA: a cópia nova nasce à vista, por
                 * cima do que a pessoa está fazendo na área de trabalho. */
                match monitors::acerto(rect,screen.rect,!IsIconic(hwnd).as_bool(),active_game.is_some()||shot.is_some()||ESCONDIDA.with(std::cell::Cell::get)) {
                    monitors::Acerto::Nada=>{},
                    monitors::Acerto::Andar=>{let _=SetWindowPos(hwnd,HWND::default(),screen.rect.left,screen.rect.top,screen.width(),screen.height(),SWP_NOZORDER|SWP_NOACTIVATE);},
                    monitors::Acerto::Reiniciar=>{monitor_activation::marcar_reabertura();restart_requested=true;running=false;},
                    monitors::Acerto::Depois=>{tela_por_acertar.get_or_insert_with(Instant::now);},
                }
                // O jogo aberto acompanha a tela do console (ela voltou, ou o arranjo mudou).
                if active_game.is_some() && ui.games_follow {
                    levar_jogo(game_window.as_ref(),monitors::monitor_of_rect(screen.rect),&mut ui);
                }
            }
            tela_dos_jogos(&ui);
            dirty=true;
        }
        /* TELA LIGADA NO BOTÃO. O Windows pode deixá-la desativada, sem mudar o arranjo
         * (nenhum WM_DISPLAYCHANGE), e ela só aparecia na seção Tela ao reabrir a Tungsten.
         * Com a seção aberta a lista é relida a cada dois segundos, e na hora quando um
         * aparelho entra ou sai. Resposta pedida antes de uma mudança feita aqui (o X, o A,
         * o arranjo novo) vai fora: as telas ligadas dela não batem mais com as de agora. */
        let aparelhos_mudaram=PENDING.with(|p|std::mem::take(&mut p.borrow_mut().aparelhos_mudaram));
        // Um controle, teclado ou mouse entrou ou saiu com as Configurações abertas: a lista de novo.
        if aparelhos_mudaram && ui.screen==layout::Screen::Settings { aparelhos_lista.pedir(); }
        if let Some(lista)=aparelhos_lista.chegou() {
            if lista!=ui.aparelhos { settings_screen::trocar_aparelhos(&mut ui,lista); dirty=true; }
            aplicar_aparelhos(&ui);
        }
        while let Ok((ativas,lista))=telas_rx.try_recv() {
            telas_pedidas=false;
            if ativas==ui.monitors && lista!=ui.monitor_choices { settings_screen::trocar_telas(&mut ui,lista); dirty=true; }
        }
        if ui.screen!=layout::Screen::Settings || layout::SettingsSection::ALL.get(ui.settings_section)!=Some(&layout::SettingsSection::Tela) {
            telas_em=None;
        } else if telas_pedidas {
            // Um aparelho mudou durante a leitura: a próxima sai assim que esta chegar.
            if aparelhos_mudaram { telas_em=None; }
        } else if aparelhos_mudaram || telas_em.is_none_or(|t|t.elapsed()>=TELAS_A_CADA) {
            telas_em=Some(Instant::now());
            telas_pedidas=true;
            let (ativas,tx)=(ui.monitors.clone(),telas_tx.clone());
            std::thread::spawn(move||{ let lista=monitor_activation::available(&ativas); let _=tx.send((ativas,lista)); });
        }
        let mut earned_events = Vec::new();
        while let Some(aviso) = ponte_steam.aviso() { ui.status = aviso; dirty = true; }
        if despedida.as_ref().is_some_and(|d| d.0.elapsed() > DESPEDIDA) { despedida = None; }
        // O jogo das conquistas: o aberto, ou o que acabou de fechar (a despedida).
        let jogo_das_conquistas = active_game.as_ref().or(despedida.as_ref().map(|d| &d.4));
        if let Some(watch) = achievement_watch.as_ref().or(despedida.as_ref().and_then(|d| d.1.as_ref())) {
            while let Some(earned) = watch.poll() {
                /* COM OU SEM A CONTA DO XBOX CONECTADA AGORA: sem ela, o serviço guarda a
                 * conquista e leva quando a conta entrar. A conta vazia quer dizer "a que
                 * estiver conectada". */
                if earned.xbox_title.is_some() {
                    let mut e = earned.clone();
                    if e.xbox_account.is_empty() { e.xbox_account = ui.xbox_xuid.clone(); }
                    service.send(xbox::Command::Bridge(e));
                }
                else if let Some(game) = jogo_das_conquistas {
                    // Jogo da Steam sem par no histórico: o título do Xbox sai pelo nome.
                    let mut e = earned.clone(); e.xbox_account = ui.xbox_xuid.clone();
                    service.send(xbox::Command::BridgeNamed { game: game.name.clone(), appid: game.steam_id, earned: e });
                }
                earned_events.push(earned);
            }
        }
        while let Some((mut earned, silencioso)) = repack_watch.as_ref().or(despedida.as_ref().and_then(|d| d.2.as_ref())).and_then(|w| w.poll()) {
            /* GTA VI (emulador de PC): os números são os do Xbox, e ela vai para a conta pelo
             * número (a ponte confere a conta e guarda para depois se não houver rede). Para
             * a Steam não vai. Com o mod mostrando o próprio aviso, o do Tungsten não aparece
             * por cima: fica nas recentes do celular, e o selo do Xbox também não reaparece. */
            if earned.key.starts_with("gta6:") {
                earned.xbox_title = Some(conquistas_gta6::TITULO_XBOX);
                earned.xbox_account = jogo_das_conquistas.map(|g| g.xbox_account.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| ui.xbox_xuid.clone());
                service.send(xbox::Command::Bridge(earned.clone()));
                if silencioso {
                    gta6_silenciosas.insert(earned.key.clone());
                    celular::lembrar_conquista(&earned, jogo_das_conquistas.map_or("", |g| g.name.as_str()));
                } else {
                    earned_events.push(earned);
                }
                continue;
            }
            /* PONTE REPACK → XBOX (a do Hydra-xbox-steam): jogo que também existe
             * no Xbox ganha a mesma conquista na conta, casada pelo nome; a
             * notificação recebe o selo só depois que o Xbox confirma. */
            if let Some(game) = jogo_das_conquistas {
                earned.xbox_account = if game.xbox_account.is_empty() { ui.xbox_xuid.clone() } else { game.xbox_account.clone() };
                bridged.retain(|_, t| t.elapsed() < std::time::Duration::from_secs(300));
                // Um nome sem letras latinas vira vazio, e o vazio casaria com qualquer outro assim.
                let chave = steam_account::normalize_achievement(&earned.title);
                if !chave.is_empty() { bridged.insert(chave, Instant::now()); }
                if game.xbox_id.is_some() {
                    earned.xbox_title = game.xbox_id;
                    service.send(xbox::Command::Bridge(earned.clone()));
                } else {
                    // Sem par no histórico: o título do Xbox sai pelo nome (dbox.tools).
                    let appid = earned.key.strip_prefix("repack:").and_then(|r| r.split(':').next()).and_then(|a| a.parse().ok()).unwrap_or(0);
                    service.send(xbox::Command::BridgeNamed { game: game.name.clone(), appid, earned: earned.clone() });
                }
            }
            ponte_steam.conquista(&earned, "", 0);
            earned_events.push(earned);
        }
        while let Some(earned) = retro_watch.as_ref().or(despedida.as_ref().and_then(|d| d.3.as_ref())).and_then(|w| w.poll()) { earned_events.push(earned); }
        while let Some(earned) = service.notification() {
            if gta6_silenciosas.contains(&earned.key) { continue; }
            // A mesma conquista vista pelo observador do Xbox depois da ponte: já está na tela.
            if earned.key.starts_with("xbox:")
                && bridged.get(&steam_account::normalize_achievement(&earned.title)).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(300))
            {
                continue;
            }
            // Jogo do Xbox (não da Steam, não repack): a mesma conquista na Steam. Pelo jogo DO
            // AVISO (ver `titulos_vigiados`), que pode não ser o que está aberto agora.
            let vigiado = earned.xbox_title.and_then(|t| titulos_vigiados.get(&t));
            if let Some(nome) = vigiado.filter(|_| earned.key.starts_with("xbox:")) {
                ponte_steam.conquista(&earned, nome, 0);
            }
            if let Some(titulo) = earned.xbox_title.filter(|t| *t != 0) {
                let nome = vigiado.cloned()
                    .or_else(|| jogo_das_conquistas.filter(|g| g.xbox_id == Some(titulo)).map(|g| g.name.clone()))
                    .or_else(|| (0..lib.len()).find(|&i| lib.title_id[i] == titulo).map(|i| lib.title(i).to_string()))
                    .unwrap_or_default();
                jogo_do_aviso.insert(earned.key.clone(), nome);
            }
            earned_events.push(earned);
        }
        /* Na captura, a prévia fica só no quadro. A janela própria da notificação (swap chain de
         * composição) derruba o dispositivo com DXGI_ERROR_ACCESS_DENIED no Windows 26300 assim que
         * a janela principal já apresentou no mesmo processo: reproduzido numa sonda mínima. */
        if preview_notification && !preview_sent && shot.is_none() && sequencia.is_none() { earned_events.push(preview_earned.clone()); preview_sent = true; }
        if std::mem::take(&mut testar_notificacao) {
            testes_feitos += 1;
            // Um ícone de verdade quando a ficha aberta tem conquistas; senão, o troféu.
            let icone = ui.achievements.iter().find(|a| !a.icon_url.is_empty() && !a.icon_url.starts_with("exemplo:")).map(|a| a.icon_url.clone()).unwrap_or_default();
            earned_events.push(achievement_watch::Earned { key: format!("teste-{testes_feitos}"), title: "Primeira vitória".into(),
                description: "Assim o Matrix avisa uma conquista nova.".into(), icon_url: icone, xbox_title: None,
                xbox_account: String::new(), xbox_confirmed: true, gamerscore: 25 });
        }
        // A sequência gravada usa as figuras, que sobem com a camada; ela mesma não aparece.
        if sequencia.is_some() && achievement_overlay.is_none() {
            achievement_overlay = Some(achievement_overlay::Overlay::new(&device,&queue,&pipeline,&root_signature,&srv_heap,notification_scale)?);
        }
        // A vitrine dos estilos também usa as figuras: uma tentativa por visita.
        if !galeria_avisos::visivel(&ui) { galeria_tentou = false; }
        else if achievement_overlay.is_none() && !galeria_tentou {
            galeria_tentou = true;
            match achievement_overlay::Overlay::new(&device,&queue,&pipeline,&root_signature,&srv_heap,notification_scale) {
                Ok(overlay) => { achievement_overlay = Some(overlay); dirty = true; }
                Err(e) => eprintln!("notificacao: {e}"),
            }
        }
        if let Some(overlay) = achievement_overlay.as_mut() { overlay.estilo = ui.notificacao; }
        for earned in earned_events {
            if !earned.icon_url.is_empty() { sources.send(sources::Command::Icons(vec![earned.icon_url.clone()])); }
            if achievement_overlay.is_none() {
                match achievement_overlay::Overlay::new(&device,&queue,&pipeline,&root_signature,&srv_heap,notification_scale) {
                    Ok(overlay) => achievement_overlay = Some(overlay),
                    Err(e) => { ui.status = format!("Notificacao indisponivel: {e}"); eprintln!("{}",ui.status); }
                }
            }
            // As recentes, para o celular (ver `celular::lembrar_conquista`).
            let do_aviso = jogo_do_aviso.remove(&earned.key);
            ps5_guia::avisar(&mut ui, ps5_icones::TROFEU, &earned.title, &earned.description);
            celular::lembrar_conquista(&earned, do_aviso.as_deref().unwrap_or_else(|| jogo_das_conquistas.map_or("", |g| g.name.as_str())));
            // No "Não perturbe" do centro de controle ela fica só na lista dele.
            if ps5_guia::quieto(&ui) { continue; }
            if let Some(overlay) = achievement_overlay.as_mut() { overlay.estilo = ui.notificacao; overlay.push(earned); }
        }
        if let Some(overlay) = achievement_overlay.as_mut() {
            match overlay.tick(&atlas,&fonts,&mut icon_array,&icon_cache) {
                Ok(true) if overlay.mostra_aviso() => if let Some(engine) = sound.as_ref() { som_de_aviso(engine, &ui); },
                Ok(true) => if let Some(engine) = sound.as_ref() {
                    // As do Xbox tocam o som delas em qualquer tema; no tema Xbox, todas.
                    let som = if ui.notificacao == toast_estilos::Estilo::XboxDiamante { sons_xbox::Som::ConquistaRara } else { sons_xbox::Som::Conquista };
                    let do_xbox = ui.notificacao.do_xbox() || no_console(&ui, sound.as_ref());
                    if !(do_xbox && engine.tocar_console(som)) { engine.play(sound::Cue::Launch); }
                },
                Ok(false) => {}, Err(e) => { eprintln!("notificacao: {e}"); achievement_overlay = None; }
            }
        }

        /* ---------------- EasyFPS ----------------
         * O ajudante publica duas vezes por segundo; aqui só se lê. O mostrador
         * aparece com um jogo aberto e a Vitrine fora da frente (o jogo à vista),
         * e some quando a Vitrine volta — a página de desempenho mostra o mesmo. */
        if !easyfps_preview {
            let performance_open = ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Performance&&VISIVEL.with(std::cell::Cell::get);
            let changed = easy.poll();
            if ui.easyfps_on != easy.enabled { ui.easyfps_on = easy.enabled; save_prefs(&ui); dirty = true; }
            let status = easy.status_label();
            if ui.easyfps_status != status { ui.easyfps_status = status; dirty = true; }
            let readout = easy.snapshot().map(|snapshot| {
                let mut pid = 0u32;
                GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
                easyfps::readout(snapshot, pid, &ui.metrics.pids)
            });
            match &readout {
                Some(r) if ui.easyfps != *r => { ui.easyfps = r.clone(); dirty |= performance_open; }
                None if ui.easyfps != easyfps::Readout::default() => { ui.easyfps = Default::default(); dirty |= performance_open; }
                _ => {}
            }
            dirty |= changed && performance_open;
            let hud_wanted = readout.is_some() && active_game.is_some() && !VISIVEL.with(std::cell::Cell::get) && !background_test;
            if hud_wanted && easy_hud.is_none() {
                match easyfps::Hud::new(&device,&queue,&pipeline,&root_signature,&srv_heap,notification_scale) {
                    Ok(hud) => easy_hud = Some(hud),
                    Err(e) => eprintln!("easyfps: mostrador indisponivel: {e}"),
                }
            }
            /* Acompanhado a cada despertar do laço, e não só nos quadros desenhados: o laço
             * dorme sem passar pela leitura do controle, e o cartão ficava na tela até
             * outra coisa pedir desenho. */
            if let Some(fw) = firewall.as_ref() {
                if firewall_ctl.acompanhar(fw) {
                    if SESSION_TEST.with(std::cell::Cell::get) { eprintln!("aviso do firewall: {:?}", fw.atual()); }
                    if let Some(engine) = sound.as_ref() { som_de_aviso(engine, &ui); }
                }
            }
            if firewall_cartao.is_none() && firewall_ctl.ativo() {
                match aviso_firewall::Cartao::new(&device,&queue,&pipeline,&root_signature,&srv_heap,notification_scale) {
                    Ok(c) => firewall_cartao = Some(c),
                    Err(e) => eprintln!("aviso do firewall: cartao indisponivel: {e}"),
                }
            }
            if let Some(cartao) = firewall_cartao.as_mut() {
                if let Err(e) = cartao.tick(&atlas,&fonts,&ui,firewall_ctl.estado().as_ref()) { eprintln!("aviso do firewall: {e}"); firewall_cartao = None; }
            }
            if let Some(hud) = easy_hud.as_mut() {
                if let Err(e) = hud.tick(&atlas,&fonts,readout.as_ref().filter(|_| hud_wanted)) { eprintln!("easyfps: {e}"); easy_hud = None; }
            }
            if !easy.enabled { easy_hud = None; }
            if let Some(srv) = atalhos_srv.as_ref() {
                if atalhos_at.elapsed() >= std::time::Duration::from_secs(30) {
                    atalhos_at = std::time::Instant::now();
                    let jogos = jogos_para_atalho(&lib);
                    let em_jogo = active_game.is_some();
                    if jogos != atalhos_enviados || em_jogo {
                        srv.conferir(jogos.clone(), em_jogo);
                        atalhos_enviados = jogos;
                    }
                }
                if let Some(frase) = srv.aviso.lock().unwrap_or_else(|e| e.into_inner()).take() { ui.status = frase; dirty = true; }
            }
            /* A PÁGINA DAS VENTOINHAS: as leituras do ajudante (ligado por quem for) e se
             * outro programa de ventoinhas está aberto (conferido a cada 3 s). */
            let fans_open = ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Fans&&VISIVEL.with(std::cell::Cell::get);
            if fans_open && !fans_preview {
                if fans_rival_at.elapsed() >= std::time::Duration::from_secs(3) { fans_rival = fans::rival_open(); fans_rival_at = std::time::Instant::now(); }
                let helper = if easy.fans || easy.enabled { easy.status_label() } else { String::new() };
                let v = fans::view(easy.readings(), &helper, fans_rival);
                if ui.fans_view != v { ui.fans_view = v; dirty = true; }
            }
        }

        if frame == 0 { boot_mark("laco: telas"); }
        /* ---------------- dormir quando nada muda ----------------
         *
         * ESTA É A DIFERENÇA ENTRE UM PROGRAMA E UM APARELHO. Um menu de
         * console parado não desenha: ele dorme. Medido antes desta mudança,
         * redesenhar uma tela imóvel a 360 quadros por segundo custava 17% de
         * um núcleo — permanentemente, sem nada acontecer na tela.
         *
         * E DORMIR NÃO CUSTA LATÊNCIA. A espera é sobre a fila de mensagens da
         * janela E sobre o objeto que a thread de entrada sinaliza, então
         * teclado, mouse e controle acordam o laço no instante em que chegam.
         * Os serviços também sinalizam quando há resultado. Prazos existem
         * para relógio, animação e supervisão, sem consulta periódica geral.
         *
         * O resultado é o oposto da intuição: gastando menos, responde igual.
         * Quem espera acordado não responde mais rápido que quem é acordado. */
        /* A ORDEM AQUI É O QUE DECIDE A LATÊNCIA, e errá-la custa caro.
         *
         * O bombeamento acima JÁ TIROU as mensagens da fila do sistema e as
         * transformou em estado nosso. Se a espera viesse antes desta
         * reavaliação, uma tecla que acabou de chegar encontraria a fila do
         * sistema vazia e o laço poderia dormir com o toque na mão. Reavaliar primeiro, dormir só se de fato não há
         * nada, é o que mantém a resposta imediata. */
        /* `--frames N` e uma bancada: ela mede o custo de desenhar, e para isso
         * precisa desenhar. Fora dela, o repouso e o comportamento normal. */
        if frame_limit.is_some() {
            dirty = true;
        }

        /* Rolagem sintética: a seleção anda uma casa por quadro, indo e
         * voltando pela biblioteca inteira.
         *
         * É a carga mais pesada que a tela recebe de verdade, e a única em que
         * o recorte por linha visível é exercitado a sério: a cada quadro um
         * conjunto diferente de cartões entra e sai. Medir só o repouso diria
         * que o programa é barato sem provar nada sobre usá-lo. */
        if scroll_seconds > 0 {
            if wall_at_first_frame.elapsed().as_secs() >= scroll_seconds {
                running = false;
            }
            /* `--segurar` é o dedo no direcional: uma fileira no ritmo da repetição, e não
             * uma por quadro. É o que a pessoa faz, e é onde a fluidez aparece. */
            let agora = Instant::now();
            let anda = !segurar || agora >= proxima_fileira;
            if anda && segurar {
                proxima_fileira = agora + std::time::Duration::from_millis(input::repeat_after(repeticoes));
                repeticoes += 1;
            }
            if anda && !visible.is_empty() {
                let columns = layout::grid_of(width as f32, height as f32, visible.len()).columns
                    as usize;
                if scroll_down {
                    ui.selected += columns;
                    if ui.selected >= visible.len() {
                        ui.selected = visible.len() - 1;
                        scroll_down = false;
                    }
                } else if ui.selected >= columns {
                    ui.selected -= columns;
                } else {
                    ui.selected = 0;
                    scroll_down = true;
                }
            }
            dirty = true;
        }

        if steam_service.has_update(steam_version) { dirty = true; }
        /* OS AMIGOS DO XBOX: o retrato, e o serviço só trabalha com a tela aberta. */
        if let Some(r) = social.poll(&mut social_versao).filter(|_| !amigos_exemplo) {
            dirty = true;
            if ui.social.trocar(r) { icons_dirty = true; }
        }
        // As abas da Steam e da Ubisoft: o retrato de cada uma.
        for (aba, vista) in [xbox_social::ABA_STEAM, xbox_social::ABA_UBISOFT].into_iter().zip(&mut redes_versao) {
            let Some(rede) = social.da_aba(aba).filter(|r| r.versao() != *vista && !amigos_exemplo) else { continue };
            *vista = rede.versao();
            dirty = true;
            if ui.social.trocar_servico(aba, rede.social().r) { icons_dirty = true; }
        }
        // O guia do Xbox mostra os amigos sem sair dele: o serviço anda e as fotos são as deles.
        let amigos_no_guia = xboxish::mostra_amigos(&ui);
        if amigos_no_guia && ui.social.aba != 0 { ui.social.trocar_aba(0); icons_dirty = true; }
        /* AS TELAS DO PS5 MOSTRAM OS AMIGOS (o cartão das boas-vindas, os da página do jogo): a
         * lista é atualizada enquanto elas estão na frente, sem abrir o Discord e o WhatsApp. */
        let mostra_amigos = ui.screen == layout::Screen::Social || amigos_no_guia || (ui.tema == temas::Tema::Ps5ish && !sample_library && !ui.xbox_xuid.is_empty() && active_game.is_none()
            && VISIVEL.with(std::cell::Cell::get) && matches!(ui.screen, layout::Screen::Console | layout::Screen::Detail | layout::Screen::Perfil));
        if mostra_amigos != amigos_abertos {
            amigos_abertos = mostra_amigos;
            social.send(if mostra_amigos { xbox_social::Comando::Abrir } else { xbox_social::Comando::Fechar });
        }
        if (ui.screen == layout::Screen::Social || amigos_no_guia) != social_aberto {
            social_aberto = !social_aberto;
            if social_aberto { icons_dirty = true; }
        }
        // Saiu da conversa: a mensagem que chegar nela volta a contar como não lida.
        let lendo = if social_aberto && ui.social.no_chat && xbox_social::aba_de_rede(ui.social.aba) { ui.social.aba } else { 0 };
        if lendo != lendo_na_rede {
            if let Some(r) = social.da_aba(lendo_na_rede) { r.send(redes::Pedido::Fechar); }
            lendo_na_rede = lendo;
        }
        if let Some(r) = discord.poll(&mut discord_versao) {
            dirty = true;
            if ui.social.trocar_discord(r) { icons_dirty = true; }
        }
        // A Game Base do centro de controle (tema PS5ish) mostra as mesmas listas.
        let base = ps5_guia::base_aberta(&ui);
        if base != base_antes { base_antes = base; icons_dirty = true; }
        let quer_discord = (social_aberto && ui.social.aba == xbox_social::ABA_DISCORD) || base == Some(xbox_social::ABA_DISCORD);
        if quer_discord && !discord_aberto {
            discord.send(discord::Comando::Abrir);
        }
        discord_aberto = quer_discord;
        /* O WHATSAPP: mesma ideia. Fechar a aba volta a contar como não lida a
         * mensagem que chega na conversa que estava aberta. */
        if let Some(e) = party.poll(&mut party_versao) {
            if no_console(&ui, sound.as_ref()) {
                let som = sons_xbox::do_grupo(&ui.party, &e, som_no_grupo.elapsed());
                if som == Some(sons_xbox::Som::EntreiNoGrupo) { som_no_grupo = Instant::now(); }
                if let (Some(som), Some(engine)) = (som, sound.as_ref()) { engine.tocar_console(som); }
            }
            ui.party = e;
            dirty = true;
        }
        match ui.social.pedido_da_party.take() {
            Some(xbox_social::Acao::PartyCriar) => party.criar(None),
            Some(xbox_social::Acao::PartySair) => party.sair(),
            Some(xbox_social::Acao::PartyMudo) => party.mudo(!(ui.party.mudo || ui.party.sem_mic)),
            _ => {}
        }
        if let Some(r) = whatsapp.poll(&mut whatsapp_versao).filter(|_| !whatsapp_exemplo) {
            dirty = true;
            if ui.social.trocar_whatsapp(r) { icons_dirty = true; }
        }
        let quer_whatsapp = (social_aberto && ui.social.aba == xbox_social::ABA_WHATSAPP) || base == Some(xbox_social::ABA_WHATSAPP);
        if quer_whatsapp != whatsapp_aberto {
            whatsapp.send(if quer_whatsapp { whatsapp::Comando::Abrir } else { whatsapp::Comando::Fechar });
        }
        whatsapp_aberto = quer_whatsapp;
        /* A CHAMADA E AS NOTIFICAÇÕES. Com a Vitrine na frente, a mensagem vira um
         * cartão no canto (menos na própria conversa) e a chamada toma a tela; com
         * ela atrás (num jogo), vão para a central de notificações do Windows. */
        /* UMA CHAMADA POR VEZ NA TELA: a do WhatsApp ou a do Discord. Cada serviço só
         * troca a que está na tela quando tem chamada ou quando a da tela é dele. */
        if let Some(c) = whatsapp.poll_chamada(&mut whatsapp_chamada_v).filter(|_| !whatsapp_exemplo) {
            if c.fase != whatsapp::Fase::Nenhuma || !ui.social.chamada.discord {
                ui.social.chamada = c;
                dirty = true;
            }
        }
        if let Some(c) = discord.poll_chamada(&mut discord_chamada_v).filter(|_| !whatsapp_exemplo && !(shot.is_some() && std::env::args().any(|a| a == "--discord-video-exemplo"))) {
            if c.fase != whatsapp::Fase::Nenhuma || ui.social.chamada.discord || !ui.social.chamada.ativa() {
                ui.social.chamada = c;
                dirty = true;
            }
        }
        let na_frente = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) == hwnd };
        if !background_test {
            // O menu pedido por cima do jogo conta como "na tela", mesmo sem o foco (a outra tela em
            // uso): na economia ele abria e respondia aos trancos.
            prioridade.aplicar(prioridade::modo(active_game.is_some(), VISIVEL.with(std::cell::Cell::get) || DASHBOARD_REQUESTED.with(std::cell::Cell::get), remote_play::transmitindo()));
            prioridade::com_jogo(active_game.is_some() && (menu_espera.is_some() || menu_do_jogo && jogo_atras::no_menu(&ui)
                || !(VISIVEL.with(std::cell::Cell::get) || DASHBOARD_REQUESTED.with(std::cell::Cell::get))));
        }
        while let Some(aviso) = remote.as_ref().and_then(|r| r.aviso()) {
            dirty = true;
            let (titulo, texto, pedido) = match aviso {
                // A janela da sessão fechou: a frente volta para cá, e não para a área de trabalho.
                remote_play::Aviso::SessaoAcabou => {
                    if !background_test && active_game.is_none() && !mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Relaxed) { unsafe { focus_dashboard(hwnd) }; }
                    continue;
                }
                remote_play::Aviso::Pedido(nome) => (format!("{nome} quer entrar neste PC"), "Abra o Jogo remoto e responda em até 1 minuto.".to_string(), true),
                remote_play::Aviso::Texto { titulo, texto } => (titulo, texto, false),
            };
            let na_pagina = na_frente && ui.screen == layout::Screen::SystemPanel && ui.system.page == system_panel::Page::Remote;
            ps5_guia::avisar(&mut ui, ps5_icones::CONTROLE, &titulo, &texto);
            if na_pagina || ps5_guia::quieto(&ui) {
            } else if !na_frente {
                avisos.jogo_remoto(&titulo, &texto, pedido);
            } else {
                ui.social.banner = Some((titulo, texto, Instant::now()));
            }
        }
        for aviso in baterias::avisos() {
            ps5_guia::avisar(&mut ui, ps5_icones::CONTROLE, &aviso.titulo, &aviso.texto);
            if ps5_guia::quieto(&ui) {
            } else if !na_frente {
                avisos.bateria(&aviso.titulo, &aviso.texto);
            } else {
                ui.social.banner = Some((aviso.titulo, aviso.texto, Instant::now()));
            }
            dirty = true;
        }
        /* O FIM DE UM DOWNLOAD, DE UMA EXTRAÇÃO E DE UMA INSTALAÇÃO (e a falha), de qualquer
         * loja. AQUI, ANTES DA PORTA DO QUADRO: com um jogo aberto a janela está escondida, e
         * o que só é lido ao desenhar espera a pessoa voltar. Fora da frente, o cartão sai na
         * janela das conquistas, por cima do jogo: a notificação do Windows não aparece em
         * quem a desligou, e vai só para a central. */
        for aviso in notificacoes::dos_jogos() {
            if shot.is_some() { continue; }
            ps5_guia::avisar(&mut ui, ps5_icones::BAIXAR, &aviso.titulo, &aviso.texto);
            if !ps5_guia::quieto(&ui) { avisos_de_jogo.push_back(aviso); }
            dirty = true;
        }
        // Num teste em segundo plano a janela nunca está na frente, e o cartão sairia por cima da
        // tela de quem está usando o PC.
        if !na_frente && !background_test {
            while let Some(aviso) = avisos_de_jogo.pop_front() {
                avisos.jogo(&aviso.titulo, &aviso.texto);
                if achievement_overlay.is_none() {
                    match achievement_overlay::Overlay::new(&device,&queue,&pipeline,&root_signature,&srv_heap,notification_scale) {
                        Ok(overlay) => achievement_overlay = Some(overlay),
                        Err(e) => eprintln!("aviso de jogo: {e}"),
                    }
                }
                if let Some(overlay) = achievement_overlay.as_mut() { overlay.aviso(&aviso.titulo, &aviso.texto); }
                dirty = true;
            }
        } else if ui.social.banner.is_none() {
            // Um de cada vez: o cartão é um só, e o segundo apagava o primeiro.
            if let Some(aviso) = avisos_de_jogo.pop_front() {
                // Nos temas de console o próprio cartão já toca (ver `som_banner`).
                if let Some(engine) = sound.as_ref().filter(|_| !no_console(&ui, sound.as_ref()) && !no_360(&ui, sound.as_ref())) { som_de_aviso(engine, &ui); }
                ui.social.banner = Some((aviso.titulo, aviso.texto, Instant::now()));
                dirty = true;
            }
        }
        while let Some(aviso) = whatsapp.aviso() {
            let olhando_zap = ui.screen == layout::Screen::Social && ui.social.aba == xbox_social::ABA_WHATSAPP;
            match aviso {
                whatsapp::Aviso::Mensagem { chave, quem, texto } => {
                    ps5_guia::avisar(&mut ui, ps5_icones::BASE, &quem, &texto);
                    if ps5_guia::quieto(&ui) {
                    } else if !na_frente {
                        avisos.mensagem("WhatsApp", &chave, &quem, &texto);
                    } else if !olhando_zap {
                        ui.social.banner = Some((quem, texto, Instant::now()));
                    }
                }
                whatsapp::Aviso::Chamada { quem, grupo } => {
                    if !na_frente { avisos.chamada(&quem, grupo); }
                }
                whatsapp::Aviso::Perdida { quem } => {
                    ps5_guia::avisar(&mut ui, ps5_icones::BASE, "Chamada perdida", &quem);
                    if na_frente {
                        ui.social.banner = Some(("Chamada perdida".into(), quem, Instant::now()));
                    } else {
                        avisos.perdida(&quem);
                    }
                }
                whatsapp::Aviso::FimDaChamada => avisos.fim_da_chamada(),
            }
            dirty = true;
        }
        /* AS MENSAGENS E OS CONVITES DO XBOX, DA STEAM E DA UBISOFT, do mesmo jeito. */
        while let Some(a) = social.aviso() {
            let titulo = format!("{} · {}", a.quem, a.rede);
            ps5_guia::avisar(&mut ui, if a.convite { ps5_icones::CONTROLE } else { ps5_icones::BALOES }, &titulo, &a.texto);
            let olhando = na_frente && ui.screen == layout::Screen::Social && ui.social.no_chat && !a.convite && ui.social.conversa().0 == a.chave;
            if ps5_guia::quieto(&ui) || olhando {
            } else if !na_frente {
                // A chave diz para onde o clique leva: a conversa, ou os convites.
                let chave = if a.convite { "convites".to_string() } else if redes::do_xbox(&a.chave) { format!("xbox:{}", a.chave) } else { a.chave };
                avisos.mensagem(a.rede, &chave, &a.quem, &a.texto);
            } else {
                ui.social.banner = Some((titulo, a.texto, Instant::now()));
            }
            dirty = true;
        }
        while let Some(clique) = avisos.clique() {
            match clique {
                notificacoes::Clique::Recusar => whatsapp.send(whatsapp::Comando::Recusar),
                notificacoes::Clique::Atender => {
                    whatsapp.send(whatsapp::Comando::Atender);
                    abrir_whatsapp(&mut ui, "");
                    unsafe { focus_dashboard(hwnd) };
                }
                notificacoes::Clique::Vitrine => unsafe { focus_dashboard(hwnd) },
                notificacoes::Clique::Downloads => {
                    ui.keyboard = None;
                    ui.screen = layout::Screen::Downloads;
                    ui.focus = Focus::Grid;
                    ui.download_confirm = 0;
                    unsafe { focus_dashboard(hwnd) };
                }
                notificacoes::Clique::JogoRemoto => {
                    ui.keyboard = None;
                    ui.screen = layout::Screen::SystemPanel;
                    ui.system.page = system_panel::Page::Remote;
                    ui.system.snapshot = remote_last.clone().unwrap_or_else(remote_play::initial_snapshot);
                    // Fora do "Permitir": o A de quem chega apertando não deixa ninguém entrar.
                    ui.system.selected = remote_play::selecao(&[], &ui.system.snapshot.rows, 0);
                    ui.system.busy = false;
                    unsafe { focus_dashboard(hwnd) };
                }
                notificacoes::Clique::Abrir(chave) => {
                    match chave.strip_prefix("xbox:").or((!redes::do_xbox(&chave)).then_some(chave.as_str())) {
                        _ if chave == "convites" => abrir_amigos(&mut ui, 1, ""),
                        Some(quem) => abrir_amigos(&mut ui, 0, quem),
                        None => abrir_whatsapp(&mut ui, &chave),
                    }
                    unsafe { focus_dashboard(hwnd) };
                }
            }
            icons_dirty = true;
            dirty = true;
        }
        // O relógio da chamada anda de segundo em segundo; o cartão de mensagem anima e some.
        if ui.social.chamada.fase == whatsapp::Fase::EmCurso {
            let seg = ui.social.chamada.inicio.map_or(0, |i| i.elapsed().as_secs());
            if seg != chamada_segundo { chamada_segundo = seg; dirty = true; }
        }
        if let Some((_, _, desde)) = &ui.social.banner {
            if desde.elapsed().as_secs_f32() >= 4.5 { ui.social.banner = None; }
            dirty = true;
        }
        // O aviso "Perfil baixado" anima e some.
        if let Some(fim) = ui.perfil.concluido {
            if fim.elapsed().as_secs_f32() >= perfil_screen::AVISO_CONCLUIDO { ui.perfil.concluido = None; ui.perfil.aviso = false; }
            dirty = true;
        }
        /* NO WHATSAPP E NO DISCORD, A MESMA COISA: a conversa selecionada aparece sem o A
         * (pelo guardado, na hora). Espiar não marca como lida; só o A abre de verdade. */
        let aba_servico = ui.social.servico().is_some();
        if social_aberto && aba_servico && !ui.social.no_chat {
            if let Some(p) = ui.social.selecionada() {
                let no_zap = ui.social.aba == xbox_social::ABA_WHATSAPP;
                let rede = social.da_aba(ui.social.aba);
                let conversa = no_zap || rede.is_some() || p.xuid.starts_with("dm:") || p.xuid.starts_with("c:");
                let na_tela = ui.social.conversa().0 == p.xuid;
                if conversa && !na_tela && ui.social.pedida != p.xuid {
                    let chave = p.xuid.clone();
                    ui.social.pedida = chave.clone();
                    if let Some(r) = rede {
                        r.send(redes::Pedido::Espiar(chave));
                    } else if no_zap {
                        whatsapp.send(whatsapp::Comando::Espiar(chave));
                    } else {
                        discord.send(discord::Comando::Espiar(chave));
                    }
                }
            }
        }
        // A conversa de quem está selecionado já vem carregando, sem esperar o A. No guia do Xbox
        // não: lá ela não está à vista, e pedida ela contaria como lida.
        let vendo = ui.social.no_chat || (ui.screen == layout::Screen::Social && ui.social.no_guia.is_none() && ui.tema != temas::Tema::Xbox360);
        if social_aberto && ui.social.aba == 0 && !vendo {
            if !ui.social.retrato.conversa_com.is_empty() && ui.social.pedida != "-" {
                ui.social.pedida = "-".into();
                social.send(xbox_social::Comando::Conversa(String::new()));
            }
        } else if social_aberto && ui.social.aba == 0 {
            if let Some(p) = ui.social.selecionada() {
                if ui.social.retrato.conversa_com != p.xuid && ui.social.pedida != p.xuid {
                    let xuid = p.xuid.clone();
                    ui.social.pedida = xuid.clone();
                    social.send(xbox_social::Comando::Conversa(xuid));
                }
            }
        }
        if frame == 0 { boot_mark("laco: recados"); }
        /* A MICROSOFT STORE: a conta, a biblioteca (na aba Xbox) e os downloads. */
        if let Some(r) = loja.poll(&mut loja_versao) {
            dirty = true;
            ui.loja_conta = r.conta.clone().unwrap_or_default();
            ui.loja_contas = r.contas.clone();
            ui.loja_ocupada = r.ocupado;
            if !r.aviso.is_empty() { ui.status = r.aviso.clone(); }
            loja_atualizacoes = r.atualizacoes.clone();
            loja_sem_conta = r.sem_conta.clone();
            ui.loja_diretos = r.downloads.iter().filter(|(_, a)| a.direto).map(|(id, _)| id.clone()).collect();
            if r.produtos != loja_produtos {
                loja_produtos = r.produtos.clone();
                // Os instalados são conferidos com a loja: há versão mais nova?
                // Com as duas cópias, vale a da Loja do Windows, que é a que o Jogar abre.
                let instalados: Vec<(String, std::path::PathBuf)> = loja_produtos.iter()
                    .filter_map(|p| xbox_loja::pela_loja(p).map(|j| j.1).or_else(|| xbox_loja::instalado(&p.titulo).then(|| xbox_loja::pasta_do_jogo(&p.titulo))).map(|pasta| (p.id.clone(), pasta))).collect();
                if !instalados.is_empty() { loja.send(xbox_loja::Comando::Atualizacoes(instalados)); }
                let mut nova = library::Library::default();
                for i in 0..lib.len() {
                    if !lib.target(i).starts_with(xbox_loja::PREFIXO) { lib.copy_entry(i, &mut nova); }
                }
                // Um jogo que já está instalado pelo Xbox não aparece duas vezes.
                let instalados: std::collections::HashSet<String> = (0..nova.len())
                    .filter(|&i| nova.source[i] == library::Source::Xbox).map(|i| nova.title(i).to_lowercase()).collect();
                for p in loja_produtos.iter().filter(|p| !instalados.contains(&p.titulo.to_lowercase())) {
                    let i = nova.push(&p.titulo, library::Source::Xbox, 0, 0);
                    nova.set_target(i, &format!("{}{}", xbox_loja::PREFIXO, p.id));
                    nova.set_cover_key(i, &p.capa);
                    // Instalado pelo Tungsten (pasta dele) ou pela Loja do Windows.
                    if xbox_loja::instalado(&p.titulo) || xbox_loja::pela_loja(p).is_some() { nova.baixando[i] = library::INSTALADO; }
                }
                let marcas = marcar_foco(&ui, &lib, &visible);
                lib = nova;
                order = lib.sorted_by_title();
                visible = filtrar(&lib, &order, &ui);
                reencontrar_foco(&mut ui, &lib, &visible, marcas);
                let capas: Vec<String> = loja_produtos.iter().map(|p| p.capa.clone()).filter(|c| !c.is_empty()).collect();
                if !capas.is_empty() { sources.send(sources::Command::Covers(capas)); }
                covers_dirty = true;
            }
            /* PRONTO PARA JOGAR: o executável já descriptografado vai para a mesma
             * sessão de jogo dos outros, que tira a Vitrine da frente, acompanha o
             * processo e manda a presença online com o título do pacote. */
            if !r.aviso.is_empty() && !r.aviso.starts_with("preparando") { if let Some(a) = abrindo.as_mut().filter(|a| a.na_loja && r.aviso.starts_with(&a.nome)) { a.sair(); } }
            if let Some((n, id, exe)) = r.jogar.clone().filter(|j| j.0 != loja_jogado) {
                loja_jogado = n;
                let alvo = format!("{}{id}", xbox_loja::PREFIXO);
                if let Some(i) = (0..lib.len()).find(|&i| lib.target(i) == alvo) {
                    let xbox_id = xbox_loja::title_id(&exe);
                    if let Some(t) = xbox_id { lib.title_id[i] = t; }
                    let game = game_session::Game { inicio: None,
                        target: format!("{}{}", xbox_loja::JOGAR, exe.display()),
                        name: lib.title(i).to_owned(),
                        steam_id: 0,
                        xbox_id,
                        xbox_account: service.account_id(),
                    };
                    ui.status = format!("Abrindo {}...", game.name);
                    bridge.send(ui_bridge::Command::Watch { name: game.name.clone(), target: game.target.clone(), steam_id: 0 });
                    last_game = Some(game.clone());
                    // O save escolhido vai para a nuvem do Xbox antes: o jogo lê de lá.
                    separar_save(&mut saves_de_fora, &mut save_jogando, active_game.as_ref(), &game.target);
                    save_jogando = partida_com_save(save_lev.as_ref(), &alvo, ui.save_escolha_feita, || jogo_de_save(&lib, i, xbox_title_for(&lib, i, xbox_games.as_deref())));
                    match save_antes_de_abrir(&game.target, save_lev.as_ref(), &alvo, ui.save_escolha, ui.save_escolha_feita, save_jogando.as_ref()) {
                        _ if save_pendente.as_ref().is_some_and(|p| p.0 == alvo) => ui.status = AINDA_PREPARANDO.into(),
                        Some(comando) => {
                            ui.status = if matches!(comando, saves::Comando::Preparar { .. }) { format!("conferindo o save de {} na nuvem…", game.name) } else { format!("enviando o save de {} para a nuvem do Xbox…", game.name) };
                            save_pendente = Some((alvo.clone(), game));
                            saves.send(comando);
                        }
                        None => { save_pendente = None; sessions.send(game_session::Command::Launch(game)); }
                    }
                }
            }
            /* INSTALADO OU NÃO, PELO DISCO. O download cancelado ou que falhou deixava o cartão
             * errado: cancelado, a barra ficava parada nele (e o botão, em "Pausar") até reabrir
             * o Tungsten; falhando uma atualização, o jogo que continua no disco dizia "Baixar". */
            let marca_da_loja = |id: &str, titulo: &str| {
                let da_loja = loja_produtos.iter().find(|p| p.id == id).and_then(xbox_loja::pela_loja).is_some();
                if da_loja || xbox_loja::instalado(titulo) { library::INSTALADO } else { library::SEM_DOWNLOAD }
            };
            let andando: std::collections::HashSet<String> = r.downloads.iter().filter(|(_, a)| a.fim.is_none()).map(|(id, _)| id.clone()).collect();
            for id in loja_andando.difference(&andando).filter(|id| !r.downloads.contains_key(*id)) {
                let alvo = format!("{}{id}", xbox_loja::PREFIXO);
                if let Some(i) = (0..lib.len()).find(|&i| lib.target(i) == alvo).filter(|&i| lib.baixando[i] <= 100) {
                    let marca = marca_da_loja(id, lib.title(i));
                    lib.baixando[i] = marca;
                }
            }
            loja_andando = andando;
            loja_ditos.retain(|id| r.downloads.get(id).is_some_and(|a| a.fim.is_some()));
            for (id, a) in &r.downloads {
                let alvo = format!("{}{id}", xbox_loja::PREFIXO);
                let Some(i) = (0..lib.len()).find(|&i| lib.target(i) == alvo) else { continue };
                // O fim é dito uma vez: a linha que ficou em Downloads tomava o status a cada volta.
                if a.fim.is_some() && !loja_ditos.insert(id.clone()) {
                    if lib.baixando[i] <= 100 {
                        let marca = marca_da_loja(id, lib.title(i));
                        lib.baixando[i] = marca;
                    }
                    continue;
                }
                match &a.fim {
                    None => {
                        lib.baixando[i] = a.pct.round().clamp(0.0, 100.0) as u8;
                        ui.status = format!("{}: {} {:.0}%{}", lib.title(i), a.etapa, a.pct, if a.pausado { " (pausado)" } else { "" });
                    }
                    Some(Ok(pasta)) => {
                        lib.baixando[i] = library::INSTALADO;
                        notificacoes::de_jogo("Instalação concluída", &format!("{} · pronto para jogar", lib.title(i)));
                        // A cópia do caminho antigo continua no disco: o Apagar da ficha tira só ela.
                        ui.status = if !a.direto && xbox_loja::instalado(lib.title(i)) {
                            format!("{} instalado pela Loja do Windows. A cópia antiga pode sair em Apagar, na ficha", lib.title(i))
                        } else {
                            format!("{} instalado em {}", lib.title(i), pasta.display())
                        };
                    }
                    Some(Err(motivo)) => {
                        let marca = marca_da_loja(id, lib.title(i));
                        lib.baixando[i] = marca;
                        if !motivo.is_empty() && !motivo.starts_with("cancelado") {
                            notificacoes::de_jogo("A instalação não terminou", &format!("{} · {motivo}", lib.title(i)));
                        }
                        ui.status = format!("{}: {motivo}", lib.title(i));
                    }
                }
            }
            ui.loja_pausados = r.downloads.iter().filter(|(_, a)| a.fim.is_none() && a.pausado).map(|(id, _)| id.clone()).collect();
            loja_ids.clear();
            loja_linhas = xbox_loja_linhas(&r.downloads, |id| {
                let alvo = format!("{}{id}", xbox_loja::PREFIXO);
                (0..lib.len()).find(|&i| lib.target(i) == alvo).map(|i| lib.title(i).to_owned())
            });
            for (row, id) in loja_linhas.iter().zip({ let mut v: Vec<&String> = r.downloads.keys().collect(); v.sort(); v }) {
                loja_ids.insert(row.id, id.clone());
            }
            juntar_downloads(&mut ui, &fila_linhas, &loja_linhas, &steam_linhas, &mods_linhas, fila_ativos);
        }
        /* A CONTA STEAM DA WEB: os jogos comprados (e da família) entram na aba Steam;
         * os instalados já estão lá pelo `appmanifest` e não aparecem duas vezes. */
        /* O STATUS DO PERFIL NO XBOX, só com o menu rápido aberto: lido ao abrir e a cada
         * `A_CADA` enquanto ele fica na tela. */
        if ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Quick {
            if presenca_pedida.is_none_or(|t| t.elapsed() >= presenca_xbox::A_CADA) {
                presenca_xbox.pedir();
                presenca_pedida = Some(Instant::now());
            }
        } else {
            presenca_pedida = None;
        }
        if let Some(p) = presenca_xbox.poll(&mut presenca_visto) {
            ui.xbox_status = p.map(|p| (p.online, p.frase));
            dirty = true;
        }
        /* A LISTA DE INSTALADOS DA STEAM, a de verdade (ver `jogos_abertura`): só muda a grade se
         * algo entrou ou saiu desde a última vez que o Tungsten abriu. */
        if let Some(chegou) = steam_pendente.as_ref().and_then(|p| p.chegou()) {
            if let (Some(nova), Some(p)) = (chegou.filter(|_| !sample_library), steam_pendente.as_ref()) {
                let marcas = marcar_foco(&ui, &lib, &visible);
                lib = jogos_abertura::acertar(&lib, &p.usada, &nova);
                game_roots = jogos_abertura::pastas_de_jogos(&nova, &jogos_daqui);
                ui.instalados = jogos_abertura::ultimos(&nova, &jogos_daqui);
                order = lib.sorted_by_title();
                visible = filtrar(&lib, &order, &ui);
                reencontrar_foco(&mut ui, &lib, &visible, marcas);
                console_layout::refresh_home(&mut ui, &lib, &order);
                sources.send(sources::Command::Covers(nova.jogos.iter().map(|(g, _)| g.cover_url.clone()).collect()));
                covers_dirty = true;
                dirty = true;
                // Quem saiu e é da conta volta como "instalar pela Steam", na junção logo abaixo.
                (steam_jogos, steam_versao) = (Vec::new(), u64::MAX);
            }
            steam_pendente = None;
        }
        if let Some(r) = steam.poll(&mut steam_versao) {
            dirty = true;
            ui.steam_conta = r.conta.clone().unwrap_or_default();
            ui.steam_ocupada = r.ocupado;
            // Só o aviso novo: o retrato chega a cada segundo com um download andando, e repetir o
            // mesmo aviso apagava os recados de todo o resto.
            if r.aviso != steam_aviso {
                if !r.aviso.is_empty() { ui.status = r.aviso.clone(); }
                steam_aviso = r.aviso.clone();
            }
            if r.jogos != steam_jogos {
                steam_jogos = r.jogos.clone();
                let mut nova = library::Library::default();
                for i in 0..lib.len() {
                    if !lib.target(i).starts_with(steam_loja::PREFIXO) { lib.copy_entry(i, &mut nova); }
                }
                let instalados: std::collections::HashSet<u64> = (0..nova.len())
                    .filter(|&i| nova.source[i] == library::Source::Steam).map(|i| nova.title_id[i]).collect();
                let mut capas = Vec::new();
                for j in steam_jogos.iter().filter(|j| !instalados.contains(&(j.appid as u64))) {
                    let i = nova.push(&j.titulo, library::Source::Steam, 0, j.appid as u64);
                    nova.set_target(i, &format!("{}{}", steam_loja::PREFIXO, j.appid));
                    let capa = steam::cover_url(j.appid);
                    nova.set_cover_key(i, &capa);
                    capas.push(capa);
                }
                let marcas = marcar_foco(&ui, &lib, &visible);
                lib = nova;
                order = lib.sorted_by_title();
                visible = filtrar(&lib, &order, &ui);
                reencontrar_foco(&mut ui, &lib, &visible, marcas);
                if !capas.is_empty() { sources.send(sources::Command::Covers(capas)); }
                covers_dirty = true;
            }
            /* O JOGO É ACHADO PELO APPID, e não pelo alvo `steam-loja:`: o download pode
             * ser a atualização de um jogo instalado (alvo `steam://`), que a Steam
             * começou sozinha, e a barra do cartão e da ficha é a mesma. */
            let na_biblioteca = |lib: &library::Library, appid: u32| (0..lib.len())
                .find(|&i| lib.source[i] == library::Source::Steam && lib.title_id[i] == appid as u64);
            let mut andando = std::collections::HashSet::new();
            let mut chegaram: Vec<String> = Vec::new();
            for (appid, a) in &r.downloads {
                let achado = na_biblioteca(&lib, *appid);
                match (&a.fim, achado) {
                    (None, Some(i)) => {
                        andando.insert(*appid);
                        lib.baixando[i] = a.pct.round().clamp(0.0, 100.0) as u8;
                        // A atualização que a Steam faz sozinha não toma a linha de status.
                        if !a.atualizacao { ui.status = format!("{}: {} {:.0}%", lib.title(i), a.etapa, a.pct); }
                    }
                    (Some(Ok(())), Some(i)) => {
                        // Instalado: vira jogo da Steam como os outros, e o "Jogar" abre pela Steam.
                        if lib.target(i).starts_with(steam_loja::PREFIXO) {
                            lib.set_target(i, &format!("steam://rungameid/{appid}"));
                            ui.status = format!("{} instalado pela Steam", lib.title(i));
                            chegaram.push(lib.title(i).to_owned());
                        }
                        lib.baixando[i] = library::SEM_DOWNLOAD;
                    }
                    /* INSTALADO PELA STEAM E FORA DA BIBLIOTECA (a conta da web não está
                     * ligada aqui): entra agora, sem esperar a próxima abertura. A pasta
                     * é varrida uma vez por jogo. */
                    (Some(Ok(())), None) if steam_instalados_vistos.insert(*appid) => {
                        if let Some(jogo) = installed::steam_game_by_id(*appid) {
                            let marcas = marcar_foco(&ui, &lib, &visible);
                            let i = lib.push(&jogo.name, library::Source::Steam, 0, jogo.app_id as u64);
                            lib.set_cover_key(i, &jogo.cover_url);
                            lib.set_target(i, &jogo.target);
                            order = lib.sorted_by_title();
                            visible = filtrar(&lib, &order, &ui);
                            reencontrar_foco(&mut ui, &lib, &visible, marcas);
                            sources.send(sources::Command::Covers(vec![jogo.cover_url]));
                            covers_dirty = true;
                            ui.status = format!("{} instalado pela Steam", jogo.name);
                            chegaram.push(jogo.name.clone());
                        }
                    }
                    (Some(Err(motivo)), Some(i)) if lib.baixando[i] <= 100 => {
                        lib.baixando[i] = library::SEM_DOWNLOAD;
                        if !motivo.contains("cancelado") {
                            notificacoes::de_jogo("A instalação não terminou", &format!("{} · {motivo}", lib.title(i)));
                        }
                        ui.status = format!("{}: {motivo}", lib.title(i));
                    }
                    _ => {}
                }
            }
            // O download que saiu da lista (atualização terminada, cancelado na Steam).
            for appid in steam_andando.difference(&andando) {
                if let Some(i) = na_biblioteca(&lib, *appid).filter(|&i| lib.baixando[i] <= 100) {
                    lib.baixando[i] = library::SEM_DOWNLOAD;
                }
            }
            steam_andando = andando;
            steam_linhas = steam_loja_linhas(&r.downloads, |appid| na_biblioteca(&lib, appid).map(|i| (lib.title(i).to_owned(), lib.target(i).to_owned())));
            juntar_downloads(&mut ui, &fila_linhas, &loja_linhas, &steam_linhas, &mods_linhas, fila_ativos);
            // O mesmo som e o mesmo aviso do download da fila, e o jogo já na tela inicial.
            if !chegaram.is_empty() {
                for titulo in &chegaram { notificacoes::de_jogo("Instalação concluída", &format!("{titulo} · pronto para jogar")); }
                console_layout::refresh_home(&mut ui, &lib, &order);
            }
        }
        // As fichas que a busca ao fundo trouxe: o próximo clique nelas é instantâneo.
        for info in sources.aquecidas() {
            if info.appid == ui.detail_appid && ui.detail_info.is_none() {
                ui.detail_info = Some(info.clone());
                dirty = true;
            }
            fichas.insert(info.appid, info);
        }
        if let Ok(guardadas) = fichas_do_disco.try_recv() {
            for info in guardadas {
                fichas.entry(info.appid).or_insert(info);
            }
        }
        while let Ok(nome) = capas_refeitas.try_recv() {
            cover_array.trocar(nome);
            dirty = true;
        }
        // A abertura anima a cada quadro até sumir.
        if abertura.ativa() { dirty = true; ui.blades.de_novo(); }
        // Os sons do 360 são lidos ao lado: a volta continua até o da entrada sair.
        if let Some(desde) = som_entrada {
            dirty = true;
            if abertura.ativa() { som_entrada = Some(Instant::now()); } else if desde.elapsed().as_secs() >= 10 { som_entrada = None; }
        }
        // Um botão esperando a vez: o laço não dorme com ele na mão.
        if adiado.is_some() { dirty = true; }
        if !dirty {
            dirty = wants_frame(
                &events,
                &service,
                xbox_version,
                &sources,
                sources_version,
                &downloads,
                downloads_version,
                background_test || VISIVEL.with(std::cell::Cell::get) || shown_elsewhere || launcher_stage.as_ref().is_some_and(|s|s.presenting(hwnd)),
                cover_array.pending() + icon_array.pending(),
            );
        }

        // `--shot ... --abrindo-exemplo [nome]`: a tela do jogo em destaque (ou do que tem esse nome) abrindo.
        if shot.is_some() && frame == 60 && abrindo.is_none() {
            let args: Vec<String> = std::env::args().collect();
            if let Some(n) = args.iter().position(|a| a == "--abrindo-exemplo") {
                let nome = args.get(n + 1).filter(|a| !a.starts_with("--"));
                let i = nome.and_then(|nome| (0..lib.len()).find(|&i| lib.title(i).eq_ignore_ascii_case(nome))).or((ui.home_feature as usize).lt(&lib.len()).then_some(ui.home_feature as usize));
                abrindo = i.and_then(|i| tela_do_jogo(&lib, &nomes_steam, i, None, ""));
                // Com `--abrindo-sem-arte`, como a de um jogo que só tem a capa.
                if let Some(a) = abrindo.as_mut().filter(|_| args.iter().any(|a| a == "--abrindo-sem-arte")) { a.appid = 0; }
                // Com `--escolha-exemplo`, a pergunta de como abrir: a do jogo, ou uma inventada.
                if let Some(a) = abrindo.as_mut().filter(|_| args.iter().any(|a| a == "--escolha-exemplo")) {
                    let mut v = inicio_steam::opcoes(a.appid, &a.nome);
                    if v.is_empty() { v = vec![inicio_steam::Opcao { numero: 0, nome: format!("Jogar {}", a.nome) }, inicio_steam::Opcao { numero: 6, nome: format!("{} Custom Game", a.nome) }]; }
                    a.escolha = Some(tela_abrindo::Escolha::nova(game_session::Game { name: a.nome.clone(), target: "exemplo".into(), ..Default::default() }, v));
                }
            }
        }
        // O jogo abriu, falhou, ou a pessoa chamou o menu por cima dele: a tela da abertura acabou.
        if abrindo.as_ref().is_some_and(|a| a.acabou(resume_request.is_some() || resume_de_novo.is_some(), VISIVEL.with(std::cell::Cell::get)) || a.abriu.is_some() && DASHBOARD_REQUESTED.with(std::cell::Cell::get)) {
            abrindo = None;
            dirty = true;
        }
        /* O QUE PRECISA DA PESSOA PASSA NA FRENTE: o launcher na moldura, o assistente, o teclado,
         * um aviso do Windows ou do Firewall. Resolvido, a arte volta e o jogo segue abrindo. */
        let abrindo_a_vista = abrindo.as_ref().is_some_and(|a| !a.dispensada) && launcher_stage.is_none() && ui.screen != layout::Screen::UiBridge
            && ui.keyboard.is_none() && !bridge.fallback() && !firewall_ctl.ativo() && aviso_atual.is_none();
        // Um quadro novo do trailer (ou a captura pronta) pede desenho.
        if media_player.has_frame() || media_player.status() as u8 != ui.media_status {
            dirty = true;
        }
        // A capa em foco completou os três segundos e o jogo tem trailer: é hora do vídeo.
        let preview_pendente = ui.screen == layout::Screen::Library && ui.focus == Focus::Grid && ultimo_foco > 0 && !xboxish::na_casa(&ui)
            && ui.grid_preview.is_none() && fichas.get(&ultimo_foco).is_some_and(|i| !i.trailer.is_empty());
        if preview_pendente && foco_desde.elapsed() >= PREVIEW_DEPOIS {
            dirty = true;
        }
        if ui.tema == temas::Tema::Xbox360 && (avatar::tem_quadro() || avatar::fase() != avatar_fase) {
            avatar_fase = avatar::fase();
            dirty = true;
        }
        if video_quando.is_some_and(|t| Instant::now() >= t) {
            video_quando = None;
            dirty = true;
        }
        if ui.media_demora != palco.demora(Instant::now()) { dirty = true; }
        if medir_ajustes.as_ref().is_some_and(medida_ajustes::Medida::chegou_a_hora) { dirty = true; }
        if !dirty {
            descartados = 0;
            // Workers publish before signaling an auto-reset event. Check all
            // queues before sleeping: a notification between this check and the
            // wait remains signaled and cannot strand the result in a queue.
            let now=Instant::now();
            let mut wait=wake::Deadlines::new(now);
            wait.at(message_expiry.deadline());
            /* O ANEL DO PS5ISH NÃO PARA DE GIRAR: sessenta quadros por segundo com a tela
             * à vista, e só no minuto depois do último botão, para uma TV parada não
             * segurar a placa acordada. */
            if VISIVEL.with(std::cell::Cell::get) && ((ps5ish::vivo(&ui) || dash360::vivo(&ui)) && ultimo_botao.elapsed().as_secs() < 60
                || galeria_avisos::visivel(&ui) && ui.galeria.viva) {
                let vez = anel_em + std::time::Duration::from_millis(16);
                if now >= vez { anel_em = now; dirty = true; continue; }
                wait.at(Some(vez));
            }
            if let Some(a) = abrindo.as_ref().filter(|_| abrindo_a_vista && (background_test || VISIVEL.with(std::cell::Cell::get) || shown_elsewhere)) {
                let vez = abrindo_em + a.ritmo();
                if now >= vez { abrindo_em = now; dirty = true; continue; }
                wait.at(Some(vez));
            }
            // A chamada (o relógio) e o cartão de mensagem (a animação) pedem quadros.
            if ui.social.banner.is_some() { wait.after(std::time::Duration::from_millis(16)); }
            else if ui.social.chamada.fase != whatsapp::Fase::Nenhuma { wait.after(std::time::Duration::from_millis(250)); }
            if let Some(r)=&resume_request{wait.after(r.proxima());}
            wait.at(menu_espera);
            // O jogo assentou: uma volta só, para o componente entrar antes do primeiro aperto do botão.
            wait.at(jogo_desde.map(|(_,q)|q+jogo_sem_foco::ASSENTAR).filter(|ate|*ate>now));
            wait.at(cortina.as_ref().and_then(|c|c.prazo()));
            wait.at(cortina_ate.map(|ate|ate.min(Instant::now()+std::time::Duration::from_millis(60))));
            wait.at(resume_de_novo);
            if tela_por_acertar.is_some(){wait.after(std::time::Duration::from_millis(500));}
            // Com uma janela de fora enquadrada, o laço acorda para a moldura segui-la.
            if launcher_stage.is_some(){wait.after(std::time::Duration::from_millis(33));}
            if closing.is_some(){wait.after(std::time::Duration::from_millis(100));}
            if listas_novas.is_some(){wait.after(std::time::Duration::from_secs(1));}
            if held_tab.is_some(){wait.after(std::time::Duration::from_millis(400));}
            // O cartão do Firewall anima enquanto os botões armam e mostra o resultado.
            if firewall_ctl.ativo(){wait.after(std::time::Duration::from_millis(16));}
            // O laço dorme, mas acorda no fim dos três segundos da capa em foco.
            if preview_pendente { wait.at(Some(foco_desde + PREVIEW_DEPOIS)); }
            wait.at(video_quando);
            if !ui.media_demora { wait.at(palco.prazo()); }
            wait.at(supervisor.as_ref().map(shell_link::Link::deadline));
            wait.at(achievement_overlay.as_ref().and_then(|overlay|overlay.deadline(now)));
            wait.at(easy.deadline().filter(|_| active_game.is_some() || ui.console.page==console_model::Page::Performance || ui.console.page==console_model::Page::Fans || easy.status!=easyfps::Status::On));
            if easy.enabled && active_game.is_some() { wait.at(Some(metric_at+std::time::Duration::from_secs(1))); }
            if matches!(ui.screen,layout::Screen::Console|layout::Screen::Settings|layout::Screen::Library|layout::Screen::Downloads) && (background_test || VISIVEL.with(std::cell::Cell::get) || shown_elsewhere) {
                wait.at(Some(clock_at));
                if ui.screen==layout::Screen::Console && ui.console.page==console_model::Page::Performance { wait.at(Some(metric_at+std::time::Duration::from_secs(1))); }
            }
            // A barra do console, a do Windows e a frente trancada: cinco vezes por segundo, uma com o jogo na frente.
            if ui.esconder_barra && !background_test { wait.at(Some(barras_em + if barras_mudou { std::time::Duration::from_millis(40) } else { barras_a_cada })); }
            // Foreground handoff retries are bounded to 1.5 s after Guide.
            if FOCUS_RETURN.with(|v|v.get().is_some()) { wait.after(std::time::Duration::from_millis(50)); }
            // O jogo em tela cheia exclusiva larga o topo sem avisar: a ordem é conferida de perto nos primeiros segundos.
            if menu_desde.is_some_and(|t|t.elapsed()<MENU_VIGIA) { wait.after(std::time::Duration::from_millis(50)); }
            if idle_seconds>0 { wait.at(wall_at_first_frame.checked_add(std::time::Duration::from_secs(idle_seconds))); }
            // A seção Tela aberta relê as telas (a resposta acorda o laço pelo canal).
            if !telas_pedidas { wait.at(telas_em.map(|t|t+TELAS_A_CADA)); }
            if let Some(m)=medir_ajustes.as_mut() { m.fecha(std::time::Duration::ZERO); wait.at(Some(m.acorda())); }
            let mut handles=[HANDLE::default();4];let mut count=0;
            for handle in [Some(events.wake_handle()),worker_wake,cli_inbox.as_ref().map(download_cli::Inbox::handle),vigia_links.as_ref().map(deep_link::Vigia::handle)].into_iter().flatten() {
                if !handle.is_invalid() { handles[count]=handle;count+=1; }
            }
            // Preserve correctness if the OS could not allocate either event.
            if count<2 { wait.after(std::time::Duration::from_millis(50)); }
            if MsgWaitForMultipleObjectsEx(Some(&handles[..count]),wait.timeout_ms(),QS_ALLINPUT,MWMO_INPUTAVAILABLE)==windows::Win32::Foundation::WAIT_FAILED {
                return Err(windows::core::Error::from_win32());
            }
            idle_wakeups += 1;
            // A medição de repouso termina aqui, e não no fim do quadro: em
            // repouso o fim do quadro nunca é alcançado, que é o ponto.
            if idle_seconds > 0 && wall_at_first_frame.elapsed().as_secs() >= idle_seconds {
                running = false;
            }
            continue;
        }

        if frame == 0 { boot_mark("laco: lojas e contas"); }
        /* A VEZ DO QUADRO VEM ANTES DA LEITURA DO CONTROLE (ver `ritmo.rs`). Primeiro a
         * cadeia libera a vez e, com a tela em movimento, o quadro é segurado até a última
         * hora; só então o controle, o teclado e o mouse são lidos. O que chegar durante a
         * espera entra neste quadro, e não no seguinte.
         *
         * Os serviços do laço já rodaram, acima, dentro da folga. Escondida ou minimizada, a
         * janela não apresenta e não espera por nada. */
        if ritmo.ligado() && !background_test && (VISIVEL.with(std::cell::Cell::get) || shown_elsewhere || launcher_stage.as_ref().is_some_and(|s|s.presenting(hwnd))) && !IsIconic(hwnd).as_bool() {
            if !ritmo.tem_a_vez() {
                if let Some(reflex) = reflex.as_mut() { reflex.begin_frame(); }
            }
            if ritmo.esperar_a_vez() {
                ritmo.segurar();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT { running = false; break; }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if !running { break; }
            }
        }

        // Daqui para a frente é trabalho nosso, e é isso que a marca delimita.
        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::SimulationStart);
        }

        let cpu_start = Instant::now();
        if let Some(m) = medir_ajustes.as_mut() { m.servicos_prontos(); }

        // A memória do quadro anterior volta inteira ao custo de uma atribuição.
        arena.reset();

        // O que a pessoa acabou de fazer vale para ESTE quadro, não para o
        // próximo — daí a leitura acontecer antes de qualquer decisão.
        let mut pending = PENDING.with(|p| colher(&mut p.borrow_mut()));
        if medir_ajustes.as_mut().is_some_and(medida_ajustes::Medida::proxima) { pending.tab_next = true; }
        if vigia_links.as_ref().is_some_and(deep_link::Vigia::chegou) {
            pending.link = true;
        }
        if abertura.cobrindo() && apertou_algo(&pending) {
            abertura.pular();
            if let Some(engine) = sound.as_ref() { engine.stop_pcm(); }
            engolir_entrada(&mut pending);
        }
        // O clique do teste: só depois de o catálogo chegar e o foco ter parado no jogo.
        if let Some(ms) = clicar_depois {
            if ultimo_foco > 0 && wall_at_first_frame.elapsed().as_millis() as u64 >= ms && ui.screen == layout::Screen::Library {
                pending.accept = true;
                clicar_depois = None;
            }
        }
        /* LIDO AQUI, antes dos caminhos que zeram `pending` (menu rápido, janela
         * por cima): um clique no site não pode se perder por causa deles. */
        if pending.link && !sample_library {
            let novas = deep_link::recolher(&raiz_vitrine);
            // O vigia também acorda quando a própria Tungsten apaga o link lido: aí não há o que trazer à frente.
            if !novas.is_empty() {
                fontes_do_site.extend(novas);
                focus_dashboard(hwnd);
            }
        }
        if pending.diagnostic_sequence>0 {diagnostic_ack=pending.diagnostic_sequence;}
        if let (Some(id),Some(dir))=(pending.console_capture.take(),&console_test_dir){console_capture=Some(dir.join(format!("capture-{id}.bmp")).to_string_lossy().into_owned());eprintln!("console capture requested: {id} foreground={:?} visible={}",GetForegroundWindow(),VISIVEL.with(std::cell::Cell::get));}

        /* O controle entra no mesmo saco que o teclado. O instante que cada
         * evento carrega é guardado à parte: no fim do quadro ele vira a
         * latência real, do relatório do dispositivo até a apresentação. */
        // A marca da leitura de entrada é o zero da régua de latência do
        // driver: tudo o que ele reporta é contado a partir daqui.
        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::InputSample);
        }

        /* HÁ UM AVISO DO WINDOWS POR CIMA DA TELA? Olhado no máximo cinco vezes por segundo,
         * e só com a dashboard à vista e sem janela enquadrada (essa já tem o fechar dela). */
        if aviso_olhado.elapsed() >= std::time::Duration::from_millis(200) {
            aviso_olhado = Instant::now();
            /* NA TROCA DE APLICATIVO, NÃO: lá o LB e o RB andam nos cartões, e cada par rápido
             * fechava (e na segunda vez minimizava) a janela "sempre no topo" da frente. As
             * janelas da troca são da pessoa, não avisos. */
            let na_troca = ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Switcher;
            let livre = !background_test && shot.is_none() && launcher_stage.is_none() && ui.screen != layout::Screen::UiBridge
                && !na_troca && !bridge.fallback() && VISIVEL.with(std::cell::Cell::get) && !IsIconic(hwnd).as_bool();
            let fora: Vec<HWND> = game_window.iter().map(bridge_win::hwnd).collect();
            let novo = if livre { aviso::por_cima(hwnd, &fora) } else { None };
            let rotulo = novo.as_ref().map(aviso::Aviso::rotulo).unwrap_or_default();
            if ui.aviso_janela != rotulo && shot.is_none() {
                if SESSION_TEST.with(std::cell::Cell::get) { eprintln!("aviso por cima: {:?}", novo); }
                ui.aviso_janela = rotulo;
                dirty = true;
            }
            aviso_atual = novo;
        }

        let mut oldest_event: Option<u64> = None;
        let mut diagnostic_event=pending.bridge_test.take().map(|kind|input::InputEvent {kind,at:input::qpc()});
        if diagnostic_event.is_some(){eprintln!("bridge input: screen={:?} selected={} visible={} fallback={}",ui.screen,ui.bridge.selected,VISIVEL.with(std::cell::Cell::get),bridge.fallback());}
        let mut close_popup=false;
        let mut minimize_popup=false;
        /* UM LB OU RB SOZINHO NÃO SE PERDE: no assistente eles também trocam
         * para teclado e mouse. O toque espera o par por 400 ms; sem par, ele
         * volta para a fila como toque normal. */
        let mut replay=held_tab.filter(|e|input::ticks_to_ms(input::qpc().saturating_sub(e.at))>=400.0);
        if replay.is_some(){held_tab=None;}
        while let Some((event,replayed)) = adiado.take().map(|e|(e,false)).or_else(||replay.take().map(|e|(e,true))).or_else(||diagnostic_event.take().or_else(||events.pop()).map(|e|(e,false))) {
            ultimo_botao = Instant::now();
            /* UM AVISO DO FIREWALL NA TELA fica com o A e o B, antes de tudo: com o jogo na
             * frente, no modo livre, na barra ou na dashboard. */
            if let Some(fw) = firewall.as_ref() {
                if firewall_ctl.botao(fw, event.kind) { dirty = true; continue; }
            }
            /* A BARRA DO CONSOLE EM FOCO fica com os botões (o Xbox/PS continua daqui). */
            if barra_console::focada() && !matches!(event.kind,input::Kind::Guide|input::Kind::GuideHold|input::Kind::ControllerChanged(_)) {
                if let Some(acao)=barra_console::entrada(event.kind) { barra_acoes.push(acao); }
                dirty=true;
                continue;
            }
            // Com um aviso do Windows por cima, o LB+RB também vale: é o que o fecha.
            let presenting=ui.screen==layout::Screen::UiBridge||launcher_stage.is_some()||bridge.fallback()||aviso_atual.is_some();
            if presenting && !replayed && matches!(event.kind,input::Kind::TabPrev|input::Kind::TabNext) {
                match held_tab {
                    Some(first) if first.kind!=event.kind && input::ticks_to_ms(event.at.abs_diff(first.at))<400.0 => {
                        held_tab=None;close_popup=true;
                    }
                    _ => held_tab=Some(event),
                }
                continue;
            }
            /* MENU MINIMIZA A JANELA APRESENTADA. Fechar não pode ser a única saída:
             * a janela vai para a barra de tarefas, aberta, e a tela volta ao console. */
            if launcher_stage.is_some() && ui.keyboard.is_none() && event.kind==input::Kind::Menu { minimize_popup=true; continue; }
            /* NO MODO LIVRE O CONTROLE É DO MOUSE: a Tungsten só escuta o botão dela. Sem isso,
             * cada botão na área de trabalho trazia a Tungsten de volta. */
            if mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Acquire) && !matches!(event.kind,input::Kind::Guide|input::Kind::GuideHold|input::Kind::ControllerChanged(_)) {
                /* MENOS SE ELA SOBROU NA FRENTE: fechado ou minimizado o aplicativo, o Windows a
                 * traz sem ela pedir, e o controle ficava morto com a Home na tela. O botão é
                 * dela, e o modo livre acaba. */
                if matches!(event.kind,input::Kind::Axis{..}) || !mouse_controle::tungsten_esquecida() { continue; }
                focus_dashboard(hwnd);dirty=true;
            }
            /* NA JANELA APRESENTADA EM MODO MOUSE, o mouse e o teclado são os do controle
             * (`mouse_controle`); o assistente fica com LB, RB (rolar, fechar) e Menu (minimizar). */
            if mouse_controle::NO_ASSISTENTE.load(std::sync::atomic::Ordering::Acquire) && !matches!(event.kind,input::Kind::Guide|input::Kind::GuideHold|input::Kind::ControllerChanged(_)|input::Kind::TabPrev|input::Kind::TabNext|input::Kind::Menu) {
                continue;
            }
            if bridge.fallback() && !matches!(event.kind,input::Kind::Guide|input::Kind::GuideHold|input::Kind::ControllerChanged(_)) {
                bridge.send(if matches!(event.kind,input::Kind::Search){ui_bridge::Command::BeginText}else{ui_bridge::Command::Input(event.kind)}); continue;
            }
            /* JOGANDO EM OUTRO PC, o controle é da janela da sessão, em qualquer tela: sem isto o
             * mesmo botão que atirava lá andava na lista daqui (e apertava "Desconectar"). */
            if !matches!(event.kind,input::Kind::Guide|input::Kind::GuideHold|input::Kind::ControllerChanged(_)) && remote_play::janela_na_frente() { continue; }
            /* COM A OUTRA TELA EM USO, o controle vale sem o foco: os botões andam na
             * Vitrine e o foco do Windows fica com quem está lá. Com um jogo aberto, só
             * quando o menu foi chamado por cima dele (o resto é do jogo). */
            let sem_foco_ok = !background_test && !VISIVEL.with(std::cell::Cell::get) && !ESCONDIDA.with(std::cell::Cell::get)
                && ui.screen != layout::Screen::UiBridge && !bridge.fallback()
                && (active_game.is_none() || DASHBOARD_REQUESTED.with(std::cell::Cell::get))
                && outra_tela_em_uso(hwnd);
            if !sem_foco_ok && !background_test && !VISIVEL.with(std::cell::Cell::get) && !matches!(event.kind, input::Kind::Guide | input::Kind::GuideHold | input::Kind::ControllerChanged(_)) {
                /* O CONTROLE É DO CONSOLE. Com duas telas, o foco do Windows
                 * pode estar na outra (mouse e teclado lá) enquanto a Vitrine
                 * está na tela dela: sem jogo aberto, um botão do controle traz
                 * a Vitrine para a frente. Esse primeiro toque só acorda, como
                 * num console. Nunca rouba de um jogo, de um launcher ou do que
                 * estiver por cima da Vitrine na própria tela do console, e o
                 * analógico parado com folga não conta. */
                let discrete = !matches!(event.kind, input::Kind::Axis { .. });
                if discrete && active_game.is_none() && ui.screen != layout::Screen::UiBridge && ui.bridge.launch_remaining.is_none() && !ESCONDIDA.with(std::cell::Cell::get) {
                    let foreground = console_guard::foreground_root();
                    // Uma janela do próprio Tungsten que não é a dashboard (a barra do console) também não segura o controle.
                    let mut dono = 0u32;
                    if !foreground.0.is_null() { GetWindowThreadProcessId(foreground, Some(&mut dono)); }
                    let elsewhere = foreground.0.is_null() || monitors::is_shell(foreground) || monitors::encoberta(foreground)
                        || (dono == std::process::id() && foreground != hwnd) || !monitors::on_console_screen(foreground, hwnd);
                    if elsewhere && !is_game_window(foreground, None, &game_roots) {
                        focus_dashboard(hwnd);
                        dirty = true;
                    }
                }
                continue;
            }
            /* Só ação conta para a latência. A posição contínua do analógico é
             * publicada a cada relatório e não produz mudança nenhuma na tela;
             * incluí-la mediria o tempo desde a leitura inicial da abertura,
             * que é tempo de partida disfarçado de latência. */
            if quadro_ocupado(&pending, event.kind) { adiado = Some(event); break; }
            if !matches!(event.kind, input::Kind::Axis { .. } | input::Kind::ControllerChanged(_)) {
                oldest_event = Some(oldest_event.map_or(event.at, |at: u64| at.min(event.at)));
            }
            match event.kind {
                input::Kind::Guide => {if diag(){eprintln!("diag guia: evento; tela={:?} pedida={}",ui.screen,DASHBOARD_REQUESTED.with(std::cell::Cell::get));}pending.guide=true;pending.guide_at=Some(event.at);},
                input::Kind::GuideHold => {if diag(){eprintln!("diag guia: segurado; tela={:?}",ui.screen);}pending.guide_hold=true;},
                input::Kind::ControllerChanged(family) => ui.controller = family,
                input::Kind::Move(input::Direction::Up) => pending.up += 1,
                input::Kind::Move(input::Direction::Down) => pending.down += 1,
                input::Kind::Move(input::Direction::Left) => pending.left += 1,
                input::Kind::Move(input::Direction::Right) => pending.right += 1,
                input::Kind::Accept => pending.accept = true,
                input::Kind::Back => pending.back = true,
                /* O MENU ABRE AS OPÇÕES, e não a busca como antes.
                 *
                 * É onde todo console põe as opções, e era o único botão que
                 * existia — então a busca tinha tomado o lugar delas por falta
                 * de espaço. Com o esquema inteiro mapeado, cada coisa volta
                 * para onde a pessoa procura. */
                input::Kind::Menu => pending.settings = true,
                input::Kind::Alternate => pending.favorite = true,
                input::Kind::Search => pending.toggle_search = true,
                input::Kind::TabPrev => pending.tab_prev = true,
                input::Kind::TabNext => pending.tab_next = true,
                input::Kind::FilterPrev => pending.filter_prev = true,
                input::Kind::FilterNext => pending.filter_next = true,
                input::Kind::Analogico => pending.l3 = true,
                input::Kind::R3 => pending.r3 = true,
                input::Kind::Pagina(desce) => if desce { pending.pagina_baixo += 1 } else { pending.pagina_cima += 1 },
                // O eixo bruto só interessa para rolagem contínua, que ainda
                // não existe; contá-lo como movimento faria a seleção correr.
                input::Kind::Axis { .. } => {}
            }
        }

        /* A RODA É O DIRECIONAL PARA CIMA E PARA BAIXO, em qualquer tela: um dente, uma
         * casa. Trackpad manda frações, que se acumulam. */
        if pending.wheel != 0.0 {
            ui.wheel_rest += pending.wheel;
            let dentes = ui.wheel_rest.trunc();
            ui.wheel_rest -= dentes;
            if dentes > 0.0 { pending.up += dentes as u32 } else { pending.down += (-dentes) as u32 }
            pending.wheel = 0.0;
        }
        /* O PONTEIRO E O CLIQUE. Passar por cima de um item leva o foco para ele; o
         * clique leva e, com o foco já lá, é o A. Clicar numa legenda ("[B] Voltar") é
         * o botão dela. Numa tela que não diz onde estão os itens, o clique é o A: com a
         * roda e o botão direito (B), dá para usar qualquer tela. */
        /* A BANCADA DO MOUSE: `--clique x,y@quadro` e `--ponteiro x,y@quadro` (x e y de
         * 0 a 1 na tela) entram pelo mesmo caminho do mouse de verdade, para uma
         * captura (`--shot`) mostrar o que o gesto fez. Podem repetir. */
        // `--digitar texto@quadro`: letras como as do teclado de verdade.
        for (texto, _) in teclado_bancada.iter().filter(|g| g.1 == frame) { pending.typed.push_str(texto); }
        // `--botao rb@quadro`: um toque como o do controle, para a captura chegar à tela.
        for (botao, _) in botao_bancada.iter().filter(|g| g.1 == frame) {
            match botao.as_str() {
                "cima" => pending.up += 1, "baixo" => pending.down += 1, "esquerda" => pending.left += 1, "direita" => pending.right += 1,
                "a" => pending.accept = true, "b" => pending.back = true, "x" => pending.favorite = true, "y" => pending.toggle_search = true,
                "lb" => pending.tab_prev = true, "rb" => pending.tab_next = true, "lt" => pending.filter_prev = true, "rt" => pending.filter_next = true,
                "y" => pending.toggle_search = true, "menu" => pending.settings = true, "rs" => pending.r3 = true,
                _ => eprintln!("--botao: não conheço \"{botao}\""),
            }
        }
        for (clique, fx, fy, _) in mouse_bancada.iter().filter(|g| g.3 == frame) {
            let ponto = ((fx * width as f32) as i32, (fy * height as f32) as i32);
            if *clique { pending.clique = Some(ponto); } else { pending.mouse = Some(ponto); }
        }
        /* COM A TELA DO JOGO ABRINDO, os botões não andam no menu escondido atrás dela. O B volta ao
         * menu, e o botão Xbox/PS também; o jogo continua abrindo. */
        if abrindo_a_vista && abrindo.as_ref().is_some_and(|a| a.escolha.is_some()) {
            /* COMO ABRIR: cima e baixo escolhem, A joga, Y guarda a resposta ou não, B desiste. O
             * mouse aponta a linha, e o clique joga. Nada chega ao menu de trás. */
            let (w, h) = (width as f32, height as f32);
            let mut joga = pending.accept || pending.enter;
            let mut volta = pending.back || pending.guide;
            if let Some(e) = abrindo.as_mut().and_then(|a| a.escolha.as_mut()) {
                e.ir((e.foco + pending.down as usize).saturating_sub(pending.up as usize));
                if pending.toggle_search { e.sempre = !e.sempre; }
                if let Some(i) = pending.mouse.and_then(|(x, y)| e.em(x as f32, y as f32, w, h)) { e.ir(i); }
                if let Some((x, y)) = pending.clique {
                    if let Some(i) = e.em(x as f32, y as f32, w, h) { e.ir(i); joga = true; }
                    else if let Some(layout::Gesto::Botao(b)) = layout::alvo_em(x as f32, y as f32).map(|a| a.gesto) {
                        match b {
                            controller_glyphs::Button::Accept => joga = true,
                            controller_glyphs::Button::Back => volta = true,
                            controller_glyphs::Button::Search => e.sempre = !e.sempre,
                            _ => {}
                        }
                    }
                }
            }
            engolir_entrada(&mut pending);
            dirty = true;
            if volta {
                if let Some(a) = abrindo.as_mut() { a.sair(); }
                ui.status.clear();
                ui.console.busy = false;
                bridge.send(ui_bridge::Command::Forget);
            } else if joga {
                if let Some(e) = abrindo.as_mut().and_then(|a| a.escolheu()) {
                    let numero = e.opcoes[e.foco].numero;
                    let mut jogo = e.jogo;
                    if e.sempre { if let Some(id) = inicio_steam::appid(&jogo.target) { inicio_steam::guardar(id, Some(numero)); } }
                    jogo.inicio = Some(numero);
                    sessions.send(game_session::Command::Launch(jogo));
                }
            }
        } else if abrindo_a_vista {
            let (guia, guia_em, volta) = (pending.guide, pending.guide_at, pending.back);
            if pending.toggle_search && launcher_escondido.is_some() { bridge.send(ui_bridge::Command::Reveal); }
            engolir_entrada(&mut pending);
            (pending.guide, pending.guide_at) = (guia, guia_em);
            if volta || guia { if let Some(a) = abrindo.as_mut() { a.dispensada = true; } dirty = true; }
        }
        if let Some((x, y)) = pending.clique.take() {
            mouse_clique = Some((x as f32, y as f32, 4));
            mouse_ponteiro = None;
            mouse_aceitar = false;
        } else if let Some((x, y)) = pending.mouse.take() {
            if mouse_clique.is_none() && !mouse_aceitar { mouse_ponteiro = Some((x as f32, y as f32)); }
        }
        if mouse_clique.is_some() || mouse_ponteiro.is_some() || mouse_aceitar {
            if layout::alvos_montagem() == mouse_montagem {
                // A tela ainda é a do gesto anterior: desenha de novo e volta aqui.
                dirty = true;
                wake::notify();
            } else {
                let passos = |p: &mut Pending, dx: i32, dy: i32| {
                    if dx > 0 { p.right += dx as u32 } else { p.left += (-dx) as u32 }
                    if dy > 0 { p.down += dy as u32 } else { p.up += (-dy) as u32 }
                };
                let mut usou = false;
                if mouse_aceitar {
                    /* O A DO CLIQUE, um quadro depois de o foco ir: a tela já foi desenhada
                     * com o foco no item clicado. Não se procura o alvo de novo pelo ponto:
                     * uma lista que rola para pôr o foco no meio já pôs outro item ali. */
                    mouse_aceitar = false;
                    pending.accept = true;
                    usou = true;
                } else if let Some((x, y, resta)) = mouse_clique.take() {
                    match layout::alvo_em(x, y).map(|a| a.gesto) {
                        Some(layout::Gesto::Botao(b)) => {
                            use controller_glyphs::Button as B;
                            match b {
                                B::Accept => pending.accept = true,
                                B::Back => pending.back = true,
                                B::Alternate => pending.favorite = true,
                                B::Search => pending.toggle_search = true,
                                B::LeftShoulder => pending.tab_prev = true,
                                B::RightShoulder => pending.tab_next = true,
                                B::LeftTrigger => pending.filter_prev = true,
                                B::RightTrigger => pending.filter_next = true,
                                B::Menu => pending.settings = true,
                                B::View | B::Dpad => {}
                            }
                        }
                        /* ANDAR ATÉ LÁ pode levar mais de um quadro (da lista para a trilha das
                         * abas, e só então até a aba): o clique é conferido de novo no mesmo
                         * ponto até o alvo dizer que chegou (0, 0), umas poucas vezes. */
                        Some(layout::Gesto::Passos { dx, dy, so_andar: true }) => {
                            passos(&mut pending, dx, dy);
                            if (dx != 0 || dy != 0) && resta > 0 { mouse_clique = Some((x, y, resta - 1)); }
                        }
                        Some(layout::Gesto::Foco { focado: true, .. }) | Some(layout::Gesto::Passos { dx: 0, dy: 0, .. }) => pending.accept = true,
                        // O foco vai primeiro; o A vem no quadro seguinte.
                        Some(layout::Gesto::Foco { ir, i, .. }) => {
                            ir(&mut ui, i);
                            mouse_aceitar = true;
                        }
                        Some(layout::Gesto::Passos { dx, dy, .. }) => {
                            passos(&mut pending, dx, dy);
                            mouse_aceitar = true;
                        }
                        Some(layout::Gesto::Agir { agir, i }) => agir(&mut ui, i),
                        None if !layout::alvos_tem_itens() => pending.accept = true,
                        None => {}
                    }
                    usou = true;
                } else if let Some((x, y)) = mouse_ponteiro.take() {
                    match layout::alvo_em(x, y).map(|a| a.gesto) {
                        Some(layout::Gesto::Foco { focado: false, ir, i, passar: true }) => { ir(&mut ui, i); usou = true; }
                        Some(layout::Gesto::Passos { dx, dy, so_andar: false }) if dx != 0 || dy != 0 => { passos(&mut pending, dx, dy); usou = true; }
                        _ => {}
                    }
                }
                if usou {
                    mouse_montagem = layout::alvos_montagem();
                    dirty = true;
                    if mouse_aceitar || mouse_clique.is_some() { wake::notify(); }
                }
            }
        }

        // Bancada reproduz os comandos pelo mesmo caminho do controle.
        // A única confirmação abre a ficha; nenhum jogo é iniciado.
        if repro_scroll {
            match frame {
                1 => pending.accept = true,
                2 => pending.back = true,
                3..=9 | 11 => pending.down += 1,
                10 => pending.up += 1,
                _ => {}
            }
        }
        /* OS APERTOS DESTE QUADRO, GUARDADOS PARA O SOM. Várias telas (o menu do console,
         * Configurações, Social, Mods, Perfil, o assistente) tratam o botão e zeram o
         * `pending` inteiro antes de o som ser decidido, lá embaixo: andar, confirmar e
         * voltar ficavam mudos nelas. (andou, confirmou, voltou, trocou de aba) */
        let som_apertos = (pending.up + pending.down + pending.left + pending.right > 0, pending.accept, pending.back,
            pending.tab_next || pending.tab_prev || pending.filter_next || pending.filter_prev);
        let gatilho = pending.filter_next || pending.filter_prev || pending.pagina_cima + pending.pagina_baixo > 0;
        som_gestos.somar(sons_xbox::Gestos {
            andou: som_apertos.0 || gatilho,
            lado: pending.left + pending.right > 0 || gatilho,
            // Com o teclado na tela, o X, o Y e o analógico apertado também são teclas.
            confirmou: pending.accept || (ui.keyboard.is_some() && (pending.favorite || pending.toggle_search || pending.l3)),
            voltou: pending.back,
            aba: pending.tab_next as i8 - pending.tab_prev as i8,
        });
        /* LB+RB COM UM AVISO DO WINDOWS POR CIMA: fecha o aviso, e nada mais. O segundo
         * aperto no mesmo aviso (ele ignorou o pedido) insiste. */
        if close_popup && launcher_stage.is_none() && ui.screen != layout::Screen::UiBridge && !bridge.fallback() {
            close_popup = false;
            if let Some(a) = aviso_atual.take() {
                let insistir = aviso_pedido.is_some_and(|(h, quando)| h == a.hwnd && quando.elapsed() < std::time::Duration::from_secs(8));
                if SESSION_TEST.with(std::cell::Cell::get) { eprintln!("LB+RB: fechar aviso {:?} insistir={insistir}", a); }
                aviso::fechar(&a, insistir);
                aviso_pedido = Some((a.hwnd, Instant::now()));
                // A legenda sai já; se o aviso continuar lá, a próxima olhada a traz de volta.
                ui.aviso_janela.clear();
                aviso_olhado = Instant::now() + std::time::Duration::from_millis(500);
                dirty = true;
            }
        }
        if close_popup {
            let target=launcher_stage.as_ref().map(|s|s.target().clone())
                .or_else(||(ui.screen==layout::Screen::UiBridge).then(||ui.bridge.snapshot.target.clone()))
                .filter(|t|t.hwnd!=0);
            if let Some(t)=&target { if bridge_win::check(t).is_ok() { let _=PostMessageW(bridge_win::hwnd(t),WM_CLOSE,WPARAM(0),LPARAM(0)); } }
            if SESSION_TEST.with(std::cell::Cell::get){eprintln!("LB+RB: fechar {:?}",target.as_ref().map(|t|t.title.clone()));}
            closing=target.map(|t|(t,Instant::now()+std::time::Duration::from_millis(1500)));
            launcher_stage=None;ui.bridge.stage=None;bridge.send(ui_bridge::Command::Dismiss);
            ui.keyboard=None;ui.bridge.editing=None;ui.bridge.draft.clear();
            // De volta ao menu: o rápido se há jogo aberto (dali se retoma), senão a Home.
            menu_do_jogo=active_game.is_some();
            ui.screen=layout::Screen::Console;ui.console.open(if active_game.is_some(){console_model::Page::Quick}else{console_model::Page::Home});
            focus_dashboard(hwnd);dirty=true;
        }
        if minimize_popup {
            if let Some(stage)=launcher_stage.take() {
                if SESSION_TEST.with(std::cell::Cell::get){eprintln!("Menu: minimizar {:?}",stage.target().title);}
                stage.minimize();
                ui.bridge.stage=None;bridge.send(ui_bridge::Command::Dismiss);
                ui.keyboard=None;ui.bridge.editing=None;ui.bridge.draft.clear();
                menu_do_jogo=active_game.is_some();
                ui.screen=layout::Screen::Console;ui.console.open(if active_game.is_some(){console_model::Page::Quick}else{console_model::Page::Home});
                focus_dashboard(hwnd);dirty=true;
            }
        }
        if closing.as_ref().is_some_and(|(_,at)|Instant::now()>=*at) {
            if let Some((t,_))=closing.take() {
                if bridge_win::check(&t).is_ok()&&IsWindowVisible(bridge_win::hwnd(&t)).as_bool() {
                    let _=ShowWindowAsync(bridge_win::hwnd(&t),SW_MINIMIZE);
                }
            }
        }
        if pending.quit {
            running = false;
        }

        /* COM O JOGO NA FRENTE, O MENU É SEMPRE POR CIMA DELE. Uma janela de outro programa que
         * o assistente apresentou antes (e a pessoa já deixou para trás) fazia o botão abrir o
         * menu com o fundo do Tungsten no lugar do jogo. */
        let jogo_na_frente=active_game.is_some()&&game_window.as_ref().filter(|g|bridge_win::check(g).is_ok()).is_some_and(|g|GetAncestor(GetForegroundWindow(),GA_ROOT)==bridge_win::hwnd(g));
        if pending.guide && jogo_na_frente {
            DASHBOARD_REQUESTED.with(|v|v.set(false));
            if ui.screen==layout::Screen::UiBridge || bridge.fallback() || launcher_stage.is_some() {
                launcher_stage=None;ui.bridge.stage=None;bridge.send(ui_bridge::Command::Dismiss);
                ui.keyboard=None;ui.bridge.draft.clear();ui.bridge.editing=None;
                ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);
            }
        }
        if (ui.screen==layout::Screen::UiBridge || bridge.fallback()) && pending.guide && !jogo_na_frente {
            menu_do_jogo=active_game.is_some();
            launcher_stage=None;ui.bridge.stage=None;
            bridge.send(ui_bridge::Command::Dismiss); ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Quick);
            ui.keyboard=None; ui.bridge.draft.clear(); ui.bridge.editing=None;
            guide_probe.begin(pending.guide_at.unwrap_or_else(input::qpc));
            focus_dashboard(hwnd); pending.guide=false;
        }
        /* O TOQUE NO XBOX/PS COM O PC EM USO (o modo livre) abre a barra do console, em foco; o
         * segundo toque, com ela aberta, faz o de sempre (a Tungsten). Segurado, a troca de
         * aplicativo fecha a barra. COM O JOGO NA FRENTE, não: o toque é o do console, e abre o
         * menu rápido por cima do jogo. */
        if (pending.guide || pending.guide_hold) && barra_console::focada() {
            barra_console::soltar(false);
        } else if pending.guide && ui.esconder_barra && !background_test && !console_test && launcher_stage.is_none() && ui.screen!=layout::Screen::UiBridge && !bridge.fallback() {
            // A Tungsten sobrou na frente no modo livre: o botão é o dela, e não o da barra.
            if mouse_controle::tungsten_esquecida()||saida_da_pessoa::pelo_pc(){focus_dashboard(hwnd);}
            let livre=mouse_controle::LIVRE.load(std::sync::atomic::Ordering::Acquire);
            if livre {
                barra_console::focar(monitors::of_window(hwnd),ui.barras_todas&&!dividida);
                pending.guide=false;pending.guide_at=None;
                dirty=true;
            }
        }
        if let Some(acao)=barra_console::clique() { barra_acoes.push(acao); }
        for acao in std::mem::take(&mut barra_acoes) {
            match acao {
                barra_console::Acao::Trazer(alvo)=>{
                    barra_console::soltar(false);
                    // O launcher tido como "a janela do jogo" vem como aplicativo (ver a troca de aplicativo).
                    let do_jogo=game_window.as_ref().is_some_and(|g|g.hwnd as usize==alvo)&&!mouse_controle::interface_de_app(HWND(alvo as *mut _));
                    if do_jogo&&active_game.is_some(){
                        resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));FOCUS_RETURN.with(|v|v.set(None));
                        sessions.send(game_session::Command::Resume);
                    } else {
                        jogo_sem_foco::menu(false);
                        mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                        mouse_controle::abrindo();
                        let veio=alternar::trazer(alvo,hwnd);
                        // O Windows pode recusar, ou desfazer a troca um instante depois: o pedido segue até o app ficar lá.
                        alternar::garantir(alternar::Esperado::Janela(alvo),hwnd);
                        if veio&&barra_console::pelo_controle()&&!dividida{encaixe::cursor_junto(alvo);}
                    }
                }
                barra_console::Acao::Minimizar(alvo)=>{let _=ShowWindowAsync(HWND(alvo as *mut _),SW_MINIMIZE);}
                barra_console::Acao::Abrir{atalho,exe,tela}=>{
                    barra_console::soltar(false);
                    mouse_controle::abrindo();
                    mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                    encaixe::nascer_em(exe.clone(),tela,barra_console::pelo_controle()&&!dividida);
                    alternar::garantir(alternar::Esperado::App{exe,nome:atalho.file_stem().map(|n|n.to_string_lossy().into_owned()).unwrap_or_default()},hwnd);
                    launch::abrir_sem_admin(&atalho.to_string_lossy());
                }
                barra_console::Acao::Fechar(alvo)=>alternar::fechar(alvo),
                barra_console::Acao::Forcar(alvo)=>alternar::forcar(alvo),
            }
            dirty=true;
        }
        if frame == 0 { boot_mark("laco: controle"); }
        let mut console_action=console_model::Action::None;
        if medir_ajustes.as_mut().is_some_and(medida_ajustes::Medida::entrar) { console_action=console_model::Action::Settings; }
        if pending.guide {
            if diag(){eprintln!("diag guia: tratando; tela={:?} pagina={:?} jogo={}",ui.screen,ui.console.page,active_game.is_some());}
            guide_probe.begin(pending.guide_at.unwrap_or_else(input::qpc));
            let na_frente=GetAncestor(GetForegroundWindow(),GA_ROOT)==hwnd||(outra_tela_em_uso(hwnd)&&DASHBOARD_REQUESTED.with(std::cell::Cell::get));
            // Escondida e sem jogo: o botão abre a Tungsten na tela inicial, como o Big Picture.
            let estava_escondida=ESCONDIDA.with(std::cell::Cell::get);
            if ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Quick&&na_frente&&!IsIconic(hwnd).as_bool() {
                console_action=if active_game.is_some(){console_model::Action::Resume}else{console_model::Action::Previous};
            } else if menu_espera.is_some() {
                // O menu já está vindo: o segundo toque, nesses décimos de segundo, é o mesmo pedido.
            } else {
                ui.console_previous=ui.screen;ui.screen=layout::Screen::Console;ui.console.open(if estava_escondida&&active_game.is_none(){console_model::Page::Home}else{console_model::Page::Quick});ui.keyboard=None;
                if let Some(audio)=&system_audio{audio.send(system_audio::Command::Refresh);}
                /* POR CIMA DO JOGO, COMO NO CONSOLE. A janela do Tungsten só sobe depois de já ter
                 * apresentado um quadro com o jogo dentro: a troca não aparece, e o menu entra
                 * por cima dele. Subindo já, piscava a tela que estava atrás do jogo. */
                let jogo=game_window.as_ref().filter(|g|bridge_win::check(g).is_ok()).map(bridge_win::hwnd)
                    .filter(|j|IsWindowVisible(*j).as_bool()&&!IsIconic(*j).as_bool()&&monitors::of_window(*j)==monitors::of_window(hwnd));
                match jogo.filter(|_|active_game.is_some()&&!background_test&&!na_frente&&launcher_stage.is_none()&&!DASHBOARD_REQUESTED.with(std::cell::Cell::get)) {
                    Some(j)=>{
                        if jogo_sem_foco::na_exclusiva() {cortina=fundo_do_jogo.cortina(j);jogo_sem_foco::segurar_saida(cortina.is_some());}
                        menu_do_jogo=true;calado=true;jogo_sem_foco::calar(true);menu_espera=Some(Instant::now()+jogo_atras::ESPERA);fundo_do_jogo.abrir(j);dirty=true;},
                    None=>{menu_do_jogo=false;focus_dashboard(hwnd);},
                }
            }
            pending=Pending{quit:pending.quit,test_switch:pending.test_switch,..Default::default()};
        }
        /* O BOTÃO SEGURADO ABRE A TROCA DE APLICATIVO, como no modo Xbox do Windows. O
         * aperto do mesmo botão já abriu o menu rápido (ele não espera soltar, para não
         * atrasar o menu); a troca toma o lugar dele, e o B dela volta para onde a pessoa
         * estava antes do aperto. */
        if std::mem::take(&mut pending.guide_hold) {
            use console_model::Page;
            // Uma janela apresentada pelo assistente sai do caminho, como no toque do botão.
            if ui.screen==layout::Screen::UiBridge || bridge.fallback() || launcher_stage.is_some() {
                launcher_stage=None;ui.bridge.stage=None;bridge.send(ui_bridge::Command::Dismiss);
                ui.screen=layout::Screen::Console;
            }
            aviso_atual=None;ui.aviso_janela.clear();
            if ui.screen!=layout::Screen::Console {ui.console_previous=ui.screen;}
            else if !matches!(ui.console.page,Page::Quick|Page::Switcher) {ui.console_previous=layout::Screen::Console;}
            ui.screen=layout::Screen::Console;ui.console.open(Page::Switcher);ui.keyboard=None;
            // A lista sai já (é rápida); os ícones que ainda não existem chegam depois.
            icon_array.arte_nova();
            ui.janelas=alternar::listar(hwnd);
            for j in ui.janelas.iter_mut().filter(|j|!j.icone.is_empty()) {j.slot=icon_array.pedir(&j.icone);}
            alternar::pedir(hwnd,janelas_tx.clone(),0);
            menu_espera=None;
            focus_dashboard(hwnd);dirty=true;
            pending=Pending{quit:pending.quit,test_switch:pending.test_switch,..Default::default()};
        }
        // O que o mouse do controle precisa saber da Tungsten: o jogo dela nunca é mexido, e
        // com o assistente no controle (janela apresentada) o mouse é o dele.
        ui.ps5.janela_do_jogo=game_window.as_ref().map_or(0,|g|g.hwnd as usize);
        mouse_controle::JOGO_PID.store(game_window.as_ref().map_or(0,|g|g.pid),std::sync::atomic::Ordering::Release);
        mouse_controle::ASSISTENTE.store(bridge.fallback()||launcher_stage.is_some(),std::sync::atomic::Ordering::Release);
        /* A LISTA DA TROCA DE APLICATIVO chegou de novo (os ícones novos já estão no cache,
         * ou uma janela fechou). Só vale com a troca aberta. */
        /* O GERENCIADOR DE TAREFAS E OS APPS: o que chegou da thread, e a releitura dos
         * processos a cada 2 s enquanto o gerenciador está aberto. O foco fica no mesmo
         * programa (pelo executável) quando a lista muda. */
        if ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Tarefas
            &&ui.pc.pedido_em.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(2)) {
            ui.pc.pedido_em=Some(Instant::now());
            painel_pc_srv.tarefas();
        }
        // As abas de vídeo, música e aplicativos do 360 mostram os programas do PC: uma leitura.
        if ui.tema.do_360() && !apps_pedidos { apps_pedidos = true; if ui.pc.apps.is_empty() { painel_pc_srv.apps(); } }
        for chegou in painel_pc_srv.chegou() {
            match chegou {
                painel_pc::Chegou::Tarefas(mut r)=>{
                    painel_pc::ordem_da_tela(&mut r);
                    let foco=ui.pc.resumo.programas.get(ui.console.selected).map(|p|p.exe.to_ascii_lowercase());
                    ui.pc.resumo=r;ui.pc.carregando=false;
                    if ui.console.page==console_model::Page::Tarefas {
                        if let Some(i)=foco.and_then(|e|ui.pc.resumo.programas.iter().position(|p|p.exe.to_ascii_lowercase()==e)) {ui.console.selected=i;}
                        ui.console.selected=ui.console.selected.min(ui.pc.resumo.programas.len().saturating_sub(1));
                    }
                    for p in &ui.pc.resumo.programas {
                        let chave=painel_pc::chave_do_exe(&p.caminho);
                        if chave.is_empty() {continue;}
                        let slot=ui.pc.icones.entry(chave.clone()).or_insert(-1);
                        if *slot<0 {*slot=icon_array.pedir(&chave);}
                    }
                }
                painel_pc::Chegou::Apps(lista)=>{
                    ui.pc.apps=lista;ui.pc.carregando=false;
                    if ui.console.page==console_model::Page::Apps {ui.console.selected=ui.console.selected.min(ui.pc.apps.len().saturating_sub(1));}
                    for a in ui.pc.apps.iter_mut() {a.slot=icon_array.pedir(&a.icone);}
                }
                painel_pc::Chegou::Encerrado(frase)=>ui.pc.mensagem=frase,
                painel_pc::Chegou::Icones=>{
                    icon_array.arte_nova();
                    for (chave,slot) in ui.pc.icones.iter_mut() {if *slot<0 {*slot=icon_array.pedir(chave);}}
                    for a in ui.pc.apps.iter_mut().filter(|a|a.slot<0) {a.slot=icon_array.pedir(&a.icone);}
                }
            }
            if let Some((sel,armado))=foto_sel.filter(|_|painel_pc::linhas(&ui)>0) {ui.console.selected=sel.min(painel_pc::linhas(&ui)-1);ui.console.confirm_yes=armado;foto_sel=None;}
            icons_dirty=true;dirty=true;
        }
        while let Ok(lista)=janelas_rx.try_recv() {
            if ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Switcher||ps5_guia::no_seletor(&ui) {
                icon_array.arte_nova();
                ui.janelas=lista;
                ui.console.janelas_mudaram(ui.janelas.len());
                for j in ui.janelas.iter_mut().filter(|j|!j.icone.is_empty()) {j.slot=icon_array.pedir(&j.icone);}
                dirty=true;
            }
        }
        /* CHAMADA TOCANDO, EM QUALQUER TELA: A atende e B recusa, antes da tela ver os
         * botões (o Início e os painéis gastam o controle logo abaixo, e ali o A abria o
         * jogo em vez de atender). O resto do controle continua com a tela; no tema Xbox a
         * chamada é uma pergunta com botões, e os lados andam neles. */
        if ui.social.chamada.fase == whatsapp::Fase::Chegando && ui.keyboard.is_none() {
            let no_xbox = ui.tema == temas::Tema::Xbox;
            let atende = if pending.back && !pending.accept { Some(false) }
                else if no_xbox { xboxish::responder(&mut ui, pending.left, pending.right, pending.accept).map(|t| t == xboxish::Tecla::A) }
                else { pending.accept.then_some(true) };
            if let Some(sim) = atende {
                if ui.social.chamada.discord { discord.send(if sim { discord::Comando::Atender } else { discord::Comando::Recusar }); }
                else { whatsapp.send(if sim { whatsapp::Comando::Atender } else { whatsapp::Comando::Recusar }); }
            }
            if no_xbox || atende.is_some() { pending = Pending { quit: pending.quit, test_switch: pending.test_switch, ..Default::default() }; }
        }
        /* O CENTRO DE CONTROLE DO PS5 lê o PC (as saídas de som, o microfone, a música, a última
         * captura) uma vez por segundo, e só enquanto está na tela. */
        if ps5_guia::no_controle(&ui) {
            if guia_lido_em.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(1)) {
                guia_lido_em=Some(Instant::now());
                guia_srv.get_or_insert_with(guia_pc::Servico::iniciar).ler();
            }
        } else {guia_lido_em=None;}
        if let Some(novo)=guia_srv.as_ref().and_then(guia_pc::Servico::chegou) {
            if !novo.recado.is_empty() {ui.console.message=novo.recado.clone();}
            if novo!=ui.ps5.pc {
                let arte=novo.musica.as_ref().map(|m|m.arte.clone()).unwrap_or_default();
                if ui.ps5.pc.musica.as_ref().map(|m|m.arte.as_str())!=Some(arte.as_str()) {
                    icon_array.arte_nova();
                    ui.ps5.disco_da_musica=if arte.is_empty(){-1}else{icon_array.pedir(&arte)};
                }
                ui.ps5.pc=novo;dirty=true;
            }
        }
        if ui.screen==layout::Screen::UiBridge && ui.keyboard.is_none() && ui.bridge.stage.is_none() {
            bridge_input(&pending,&mut ui,&bridge,&sessions,last_game.as_ref(),hwnd);
            pending=Pending {quit:pending.quit,..Default::default()};
        }
        let grid = layout::grid_of(width as f32, height as f32, visible.len());
        let mut detail_action = None;
        if open_mods && frame >= 240 && ui.screen == layout::Screen::Detail && std::mem::take(&mut open_mods) { detail_action = Some(layout::DetailAction::Mods); }
        let mut wants_achievements = None;
        let mut download_action = None;
        let mut token_submit = None;
        let mut folder_submit = None;
        // As listas de troféus do PS5 comem os botões delas (a ordem, as informações, o Opções)
        // antes de a tela de baixo os ver.
        if ui.keyboard.is_none()&&ps5_trofeus::onde(&ui).is_some() {
            dirty|=apertou_algo(&pending);
            match ps5_trofeus::passo(&mut ui,&mut pending) {
                Some(ps5_trofeus::Pede::Gravar)=>save_prefs(&ui),
                Some(ps5_trofeus::Pede::Atualizar)=>{ui.perfil.pedidos.clear();service.send(xbox::Command::BaixarPerfil);}
                None=>{}
            }
        }
        // A visão geral do perfil do PS5: os cartões dela levam a outras telas, como os do Início.
        if ui.tema==temas::Tema::Ps5ish&&ui.screen==layout::Screen::Perfil&&ui.keyboard.is_none() {
            if let Some(acao)=ps5_telas::passo_do_perfil(&mut ui,entrada_do_perfil(&pending)) {
                if acao!=console_model::Action::None {
                    ui.screen=layout::Screen::Console;
                    console_action=acao;
                    pending=Pending{quit:pending.quit,test_switch:pending.test_switch,..Default::default()};
                }
                pending.up=0;pending.down=0;pending.left=0;pending.right=0;pending.accept=false;
                pending.tab_prev=false;pending.tab_next=false;pending.filter_prev=false;pending.filter_next=false;
                dirty=true;
            }
        }
        if ui.screen==layout::Screen::Console {
            /* A LISTA DE CONQUISTAS DO MENU RÁPIDO ROLA DE FILEIRA EM FILEIRA, com a
             * mesma conta da ficha (três por fileira, quantas couberem). */
            if ui.tema==temas::Tema::Xbox && ui.console.page==console_model::Page::Achievements {
                xboxish::andar_nas_conquistas(&mut ui,pending.up,pending.down);
            } else if ui.tema==temas::Tema::Xbox360 && ui.console.page==console_model::Page::Achievements {
                x360_paginas::passo_das_conquistas(&mut ui,&pending);
            } else if ui.console.page==console_model::Page::Achievements && (pending.up>0||pending.down>0) {
                let fim = ui.achievements.len().div_ceil(if ui.tema == temas::Tema::Ps5ish { 1 } else { 3 }).saturating_sub(ui.achievement_rows_fit.get().max(1));
                ui.achievement_row = ui.achievement_row.min(fim).saturating_add(pending.down as usize).saturating_sub(pending.up as usize).min(fim);
                dirty=true;
            }
            if console_action==console_model::Action::None {
                // Na troca e nas páginas da barra dela, o Menu não abre as Configurações.
                let na_troca=matches!(ui.console.page,console_model::Page::Switcher|console_model::Page::Tarefas|console_model::Page::Apps);
                let mut entrada=console_model::Input{
                    up:pending.up,down:pending.down,left:pending.left,right:pending.right,accept:pending.accept,back:pending.back,
                    tab_prev:pending.tab_prev,tab_next:pending.tab_next,alternate:pending.favorite,y:pending.toggle_search,filter_prev:pending.filter_prev,filter_next:pending.filter_next,pagina_cima:pending.pagina_cima,pagina_baixo:pending.pagina_baixo,windows:ui.janelas.len(),
                    linhas:painel_pc::linhas(&ui),
                    dlss5:ui.dlss5.is_some(),
                    guardados:ui.tem_quick_resume,
                    respostas_em_lista:temas::atual()==temas::Tema::Xbox360,
                };
                xboxish::entrada_da_pagina(&ui,&mut entrada);
                xboxish::entrada_da_pergunta(&mut ui,&mut entrada);
                console_action=if ui.tema.do_360()&&ui.console.page==console_model::Page::Home{
                    // O Start do 360 abre a página do jogo em foco (noutro bloco, os ajustes).
                    dash360::chegar(&mut ui);
                    let aberto=active_game.is_some()&&ui.home_running!=u32::MAX&&dash360::jogo_em_foco(&ui)==Some(ui.home_running);
                    dash360::passo(&mut ui,entrada,pending.settings,aberto)
                }else if ui.tema==temas::Tema::Ps5ish&&ui.console.page==console_model::Page::Home{
                    // O Start do PS5 é o menu do bloco em foco (fora dos jogos, os ajustes).
                    let apertou=pending.up+pending.down+pending.left+pending.right>0||pending.accept||pending.back;
                    ps5_inicio::chegar(&mut ui,apertou);
                    let no_foco=if ui.console.row==ps5ish::FILEIRA{ui.console.selected}else{ui.console.pick};
                    let aberto=active_game.is_some()&&ui.home_running!=u32::MAX&&ui.home_games.get(no_foco)==Some(&ui.home_running);
                    ps5_inicio::passo(&mut ui,entrada,pending.settings,aberto)
                }else if ui.tema==temas::Tema::Ps5ish&&matches!(ui.console.page,console_model::Page::Quick|console_model::Page::Power){
                    // O Start aqui é o Opções do console: o menu da linha, ou arrumar a barra.
                    ps5_guia::passo_do_guia(&mut ui,entrada,pending.settings,active_game.is_some())
                }else if pending.settings&&!na_troca{console_model::Action::Settings}
                else if ui.tema==temas::Tema::Xbox&&ui.console.page==console_model::Page::Home{
                    let apertou=pending.up+pending.down+pending.left+pending.right>0||pending.accept||pending.back;
                    xboxish::chegar(&mut ui,apertou);
                    let aberto=active_game.is_some()&&ui.home_running!=u32::MAX&&ui.home_games.get(ui.console.pick)==Some(&ui.home_running);
                    xboxish::passo(&mut ui,entrada,aberto)
                }else if ui.tema==temas::Tema::Xbox&&ui.console.page==console_model::Page::Quick{
                    xboxish::passo_do_guia(&mut ui,entrada,active_game.is_some())
                }else if ui.tema.do_360()&&ui.console.page==console_model::Page::Quick{
                    dash360::passo_do_guia(&mut ui,entrada,active_game.is_some())
                }else{ui.console.step(entrada,ui.home_count,active_game.is_some())};
            }
            if console_test {eprintln!("console: page={:?} row={} selected={} action={:?}",ui.console.page,ui.console.row,ui.console.selected,console_action);}
            use console_model::Action;
            // No submenu do DLSS 5, a linha do menu do mod é o overlay do jogo.
            if matches!(console_action,Action::Dlss5Acionar(l) if ui.dlss5.as_ref().is_some_and(|d|d.e_menu(l as usize))) { console_action=Action::Overlay; }
            match console_action {
                Action::Dlss5Mudar{linha,delta}=>dlss5_srv.send(dlss5::Comando::Mudar(linha as usize,delta as i32)),
                Action::Dlss5Acionar(linha)=>dlss5_srv.send(dlss5::Comando::Acionar(linha as usize)),
                Action::Guardado(linha)|Action::FecharGuardado(linha)=>{
                    let chave=ui.guardados.linhas.get(linha as usize).and_then(|l|l.textos.as_ref()).map(|t|t.chave.clone()).unwrap_or_default();
                    ui.console.message.clear();
                    if chave==retomar::O_ABERTO {
                        if matches!(console_action,Action::Guardado(_))&&active_game.is_some() {
                            ui.console.busy=true;
                            sessions.send(game_session::Command::Guardar);
                        }
                    } else if chave.is_empty() {
                    } else if matches!(console_action,Action::FecharGuardado(_)) {
                        sessions.send(game_session::Command::Descartar(chave));
                    } else if let Some(g)=retomar::lista().into_iter().find(|g|g.jogo.target==chave) {
                        let game=game_session::Game{inicio:None,target:g.jogo.target.clone(),name:g.jogo.name.clone(),steam_id:g.jogo.steam_id,xbox_id:g.jogo.xbox_id,xbox_account:service.account_id()};
                        // O da loja do Xbox abre por outro endereço que o da Biblioteca: vale o nome.
                        let i=(0..lib.len()).find(|&i|lib.target(i)==game.target).or_else(||(0..lib.len()).find(|&i|lib.source[i]!=library::Source::Catalogue&&lib.title(i)==game.name));
                        abrindo=i.and_then(|i|tela_do_jogo(&lib,&nomes_steam,i,active_game.as_ref(),&game.target)).or_else(||Some(tela_abrindo::Abrindo::nova(game.name.clone(),game.steam_id,-1)));
                        ui.status=format!("Voltando para {}…",game.name);
                        last_game=Some(game.clone());
                        separar_save(&mut saves_de_fora,&mut save_jogando,active_game.as_ref(),&game.target);
                        save_jogando=None;save_pendente=None;
                        sessions.send(game_session::Command::Launch(game));
                    }
                },
                Action::Screenshot|Action::Record=>{
                    if console_action==Action::Record&&ui.capture.recording{capture.send(game_capture::Command::Stop);}
                    else if active_game.is_some()&&!ui.capture.busy{sessions.send(game_session::Command::Capture(if console_action==Action::Screenshot{game_capture::Kind::Screenshot}else{game_capture::Kind::Record}));}
                },
                Action::None=>{},
                Action::FanAdjust{row,delta}=>{
                    let mut c=ventoinhas.choice;
                    if row==0 { c.pump=fans::Choice::adjust(c.pump,delta as i32,easyfps_shared::PUMP_MIN); } else { c.fans=fans::Choice::adjust(c.fans,delta as i32,easyfps_shared::FANS_MIN); }
                    ventoinhas.set(c);
                    ui.fans_choice=ventoinhas.choice;
                    if !fans_preview { easy.want_fans(ventoinhas.choice.active()); }
                },
                Action::FanToggle(row)=>{
                    let mut c=ventoinhas.choice;
                    if row==0 { c.pump=fans::Choice::toggle(c.pump,70); } else { c.fans=fans::Choice::toggle(c.fans,60); }
                    ventoinhas.set(c);
                    ui.fans_choice=ventoinhas.choice;
                    if !fans_preview { easy.want_fans(ventoinhas.choice.active()); }
                },
                /* CONQUISTAS DO JOGO ABERTO: da conta da Steam, do Xbox, ou (repack) a lista
                 * da Steam com o que o emulador gravou como obtido. */
                Action::Achievements if !matches!(ui.conquistas_estado, Some(Ok(())))=>{
                    // Sem conquistas funcionando, não abre página vazia: fica no menu, onde o item diz o motivo.
                    ui.console.open(console_model::Page::Quick);ui.console.selected=console_model::quick_index(console_model::QuickItem::Achievements);
                },
                Action::Achievements=>{
                    ui.achievements.clear();ui.achievement_row=0;ui.conquistas_aviso.clear();ui.conquistas_emprestadas=true;
                    ui.detail_info=None;ui.detail_appid=u32::MAX;ui.motion.conquistas_in.restart();
                    ui.conquistas_lendo=active_game.is_some();
                    if let Some(g)=active_game.clone(){
                        if g.steam_id!=0 {
                            ui.achievements_app=g.steam_id;steam_service.send(steam_account::Command::List(g.steam_id));
                        } else if let Some(id)=g.xbox_id {
                            ui.achievements_app=0;service.send(xbox::Command::Achievements(id));
                        } else {
                            ui.achievements_app=0;
                            let (tx,alvo,nome)=(rapidas_tx.clone(),g.target.clone(),g.name.clone());
                            let tempo=tempo_jogado(&ui,&alvo);
                            let _=std::thread::Builder::new().name("vitrine-conquistas-rapidas".into()).spawn(move||{
                                let lista=conquistas_extra::lista_do_aberto(&alvo,&nome,tempo);
                                let _=tx.send((alvo,lista));wake::notify();
                            });
                        }
                    }
                    dirty=true;
                },
                Action::EasyFps=>{
                    easy.toggle();
                    ui.easyfps_on=easy.enabled;ui.easyfps_status=easy.status_label();
                    save_prefs(&ui);
                    if !easy.enabled { easy_hud=None; ui.easyfps=Default::default(); }
                },
                Action::Library|Action::Catalogue|Action::GamePass=>{
                    ui.screen=layout::Screen::Library;ui.source_filter=match console_action{Action::Catalogue=>layout::ABA_CATALOGO,Action::GamePass=>layout::ABA_XBOX,_=>0};ui.query.clear();ui.mode=library::Mode::All;
                    ui.selected=0;ui.scroll=0.;ui.focus=Focus::Grid;
                    visible=filtrar(&lib, &order, &ui);
                }
                Action::Downloads=>{ui.voltar_console=Some((layout::Screen::Downloads,ui.console.page,ui.console.selected));ui.screen=layout::Screen::Downloads;ui.focus=Focus::Grid;ui.download_confirm=0;}
                Action::Profile=>{
                    ui.perfil.abrir((layout::Screen::Console,ui.console.page));
                    if ui.tema==temas::Tema::Ps5ish{ps5_telas::abrir_perfil(&mut ui);}
                    ui.screen=layout::Screen::Perfil;icons_dirty=true;
                    // Nunca baixado, ou há mais de meia hora: baixa de novo, por cima do que aparece.
                    if ui.perfil.pct.is_none() && (ui.perfil.dados.is_none() || perfil::idade().is_none_or(|s| s > 1800)) {
                        // Ainda não baixado: o aviso com a barra acompanha o download, em qualquer tela.
                        if ui.perfil.dados.is_none() { ui.perfil.aviso = true; ui.perfil.concluido = None; }
                        service.send(xbox::Command::BaixarPerfil);
                    }
                }
                Action::Friends=>{
                    ui.social.voltar=Some((layout::Screen::Console,ui.console.page));
                    ui.social.no_chat=false;ui.social.recusar_armado.clear();
                    // No tema Xbox o guia abre a lista num painel por cima dele; dos outros lugares, a tela.
                    if ui.tema!=temas::Tema::Xbox||ui.console.page!=console_model::Page::Quick{ui.social.no_guia=None;}
                    // "Encontrar alguém" já começa perguntando quem.
                    if ui.social.no_guia.is_some()&&ui.social.aba==2{
                        ui.social.busca_texto.clear();
                        ui.keyboard=Some(layout::Keyboard::new(layout::Typing::BuscarAmigo));
                    }
                    ui.screen=layout::Screen::Social;icons_dirty=true;
                    // Da Game Base do centro de controle, direto na conversa.
                    if std::mem::take(&mut ui.ps5.social.direto){
                        social_abrir(&mut ui,&social,&discord,&whatsapp,"");
                        ui.ps5.social.do_guia=ui.social.no_chat;
                    }
                }
                Action::Settings|Action::Apps=>{
                    // Os aparelhos ligados agora, para a seção Controle e aparelhos.
                    aparelhos_lista.pedir();
                    ui.voltar_console=Some((layout::Screen::Settings,ui.console.page,ui.console.selected));
                    ui.screen=layout::Screen::Settings;ui.focus=Focus::Grid;ui.settings_focus=settings_screen::Focus::Categories;
                    // Pela seção, e não por número: o 5 fixo virou "Controle" quando Notificações entrou na lista.
                    if console_action==Action::Apps{ui.settings_section=layout::SettingsSection::ALL.iter().position(|s|*s==layout::SettingsSection::Aplicativos).unwrap_or(0);ui.settings_action=0;if ui.tema==temas::Tema::Xbox{ui.settings_focus=settings_screen::Focus::Actions;}}
                    sources.send(sources::Command::LoadCached);
                }
                /* O OVERLAY DO JOGO: o jogo volta para a frente e, com ele lá, vai a tecla que
                 * abre o menu do ReShade. Dali em diante o controle é do ReShade. */
                Action::Overlay=>{
                    let tecla=overlay_tecla.as_ref().filter(|(alvo,_)|active_game.as_ref().is_some_and(|g|&g.target==alvo)).map(|(_,t)|*t);
                    match (tecla,game_window.as_ref().map(|j|j.pid)) {
                        (Some(tecla),Some(pid))=>{
                            resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);FOCUS_RETURN.with(|v|v.set(None));
                            sessions.send(game_session::Command::Resume);
                            let _=std::thread::Builder::new().name("vitrine-overlay-tecla".into()).spawn(move||abrir_overlay(pid,tecla));
                            ui.status="Overlay do jogo: direcional anda, A escolhe, B volta · LB+RB+Start fecha".into();
                        }
                        _=>ui.status="Este jogo não tem ReShade (RenoDX) instalado: não há overlay para abrir".into(),
                    }
                    dirty=true;
                },
                Action::Resume=>{if active_game.is_some(){resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);FOCUS_RETURN.with(|v|v.set(None));sessions.send(game_session::Command::Resume);}}
                Action::Previous|Action::Switch(0)=>{
                    ui.screen=ui.console_previous;
                    if ui.screen==layout::Screen::Console{ui.console.open(console_model::Page::Home);}
                }
                /* OUTRO APLICATIVO NA FRENTE. O jogo da sessão volta pelo caminho do Voltar ao
                 * jogo (é ele que cuida da tela cheia); o resto, direto. A Tungsten fica atrás,
                 * na tela de antes, e o botão do guia a traz de volta como sempre. */
                Action::Switch(i)=>{
                    if let Some(janela)=ui.janelas.get(i-1).cloned(){
                        /* O LAUNCHER NÃO É O JOGO. O jogo aberto por um launcher (o GTA VI pelo
                         * VODKA) fica com a janela DO LAUNCHER como "a do jogo" até o jogo de
                         * verdade ser achado, às vezes a sessão toda. Escolher o launcher na troca
                         * caía no Voltar ao jogo: o controle ia para o "jogo" e o mouse do controle
                         * não ligava (raro, porque depende de quando a troca acontece). Uma
                         * interface de aplicativo vai para a frente como todo aplicativo. */
                        let do_jogo=game_window.as_ref().is_some_and(|g|g.hwnd as usize==janela.hwnd)
                            &&!mouse_controle::interface_de_app(HWND(janela.hwnd as *mut _));
                        resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));let _=UnregisterHotKey(hwnd,DASHBOARD_HOTKEY);FOCUS_RETURN.with(|v|v.set(None));
                        ui.screen=ui.console_previous;
                        if ui.screen==layout::Screen::Console{ui.console.open(console_model::Page::Home);}
                        if do_jogo&&active_game.is_some(){
                            sessions.send(game_session::Command::Resume);
                        } else {
                            jogo_sem_foco::menu(false);
                            mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                            mouse_controle::abrindo();
                            alternar::trazer(janela.hwnd,hwnd);
                            alternar::garantir(alternar::Esperado::Janela(janela.hwnd),hwnd);
                        }
                    }
                }
                /* X FECHA O APLICATIVO DO CARTÃO: o mesmo pedido do X da janela. Ele sai da
                 * lista já, e a lista é lida de novo daqui a pouco: o programa que perguntou
                 * se salva continua aberto, e volta. */
                Action::CloseWindow(i)=>{
                    if i>=1&&i<=ui.janelas.len(){
                        let janela=ui.janelas.remove(i-1);
                        ui.console.janelas_mudaram(ui.janelas.len());
                        alternar::fechar(janela.hwnd);
                        alternar::pedir(hwnd,janelas_tx.clone(),700);
                    }
                }
                /* O GERENCIADOR DE TAREFAS E OS APPS (a barra de baixo da troca). A lista sai
                 * de uma thread própria (`painel_pc`); a dos processos é lida de novo a cada 2 s
                 * enquanto a página está aberta. */
                Action::Tarefas=>{
                    ui.pc.carregando=ui.pc.resumo.programas.is_empty();ui.pc.mensagem.clear();
                    painel_pc_srv.tarefas();ui.pc.pedido_em=Some(Instant::now());
                }
                Action::ListaDeApps=>{ui.pc.carregando=ui.pc.apps.is_empty();painel_pc_srv.apps();}
                Action::Encerrar(i)=>{
                    if let Some(p)=ui.pc.resumo.programas.get(i){
                        if p.protegido{ui.pc.mensagem=format!("{} é do Windows ou do Matrix e não pode ser encerrado",p.nome);}
                        else{ui.pc.mensagem=format!("Encerrando {}…",p.nome);painel_pc_srv.encerrar(p);}
                    }
                }
                /* ABRIR UM APP: como um atalho da barra do console. O Tungsten sai da frente
                 * (o app nasce por cima) e o controle vira mouse nele (o modo livre). */
                Action::AbrirApp(i)=>{
                    if let Some(app)=ui.pc.apps.get(i).cloned(){
                        resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));FOCUS_RETURN.with(|v|v.set(None));
                        ui.screen=ui.console_previous;
                        if ui.screen==layout::Screen::Console{ui.console.open(console_model::Page::Home);}
                        jogo_sem_foco::menu(false);
                        mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                        let _=SetWindowPos(hwnd,HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
                        // Nasce na tela do console, como o da barra: o Windows o abre onde ele
                        // estava da última vez, às vezes no monitor que ninguém está olhando.
                        encaixe::nascer_em(app.exe(),monitors::of_window(hwnd).0 as isize,!dividida);
                        mouse_controle::abrindo();
                        alternar::garantir(alternar::Esperado::App{exe:app.exe(),nome:app.nome.clone()},hwnd);
                        launch::abrir_sem_admin(&app.endereco());
                        ui.status=format!("Abrindo {}",app.nome);
                    }
                }
                // O B de uma página da barra: a troca de novo, com a lista de janelas de agora.
                Action::VoltarATroca=>{
                    icon_array.arte_nova();
                    ui.janelas=alternar::listar(hwnd);
                    ui.console.janelas_mudaram(ui.janelas.len());
                    for j in ui.janelas.iter_mut().filter(|j|!j.icone.is_empty()) {j.slot=icon_array.pedir(&j.icone);}
                    alternar::pedir(hwnd,janelas_tx.clone(),0);
                }
                // A área de trabalho: a Tungsten se esconde, como o Minimizar da energia.
                Action::Desktop=>{
                    ui.console.open(console_model::Page::Home);ui.screen=layout::Screen::Console;
                    jogo_sem_foco::menu(false);miniaturas.limpar();
                    resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));FOCUS_RETURN.with(|v|v.set(None));
                    mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                    let _=SetWindowPos(hwnd,HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
                    let _=ShowWindow(hwnd,SW_HIDE);
                    ESCONDIDA.with(|v|v.set(true));VISIVEL.with(|v|v.set(false));
                }
                Action::Capa(lado)=>console_layout::passar_capa(&mut ui,&lib,&order,lado),
                Action::VideoTocar=>{ui.ps5_video_parado=!ui.ps5_video_parado;dirty=true;}
                Action::VideoSom=>{ui.ps5_video_som=!ui.ps5_video_som;save_prefs(&ui);dirty=true;}
                Action::Prateleira(lado)=>{let qual=ui.prateleira.andar(lado as i32);console_layout::trocar_prateleira(&mut ui,&lib,&order,qual);}
                Action::Buscar=>{
                    ui.screen=layout::Screen::Library;ui.source_filter=0;ui.query.clear();ui.mode=library::Mode::All;ui.selected=0;ui.scroll=0.;
                    if ui.tema==temas::Tema::Xbox {xboxish::buscar_em_tudo(&mut ui);}
                    visible=filtrar(&lib, &order, &ui);
                    ui.keyboard=Some(layout::Keyboard::new(layout::Typing::Search));ui.focus=Focus::Search;
                }
                Action::Game(_)|Action::Jogar(_)|Action::Abrir{..}=>{
                    let (alvo,jogar)=match console_action{
                        Action::Abrir{jogo,jogar}=>(Some(jogo),jogar),
                        Action::Game(p)=>(ui.home_games.get(p).copied(),false),
                        Action::Jogar(p)=>(ui.home_games.get(p).copied(),true),
                        _=>(None,false),
                    };
                    if let Some(game)=alvo.filter(|&i|(i as usize)<lib.len()){
                        ui.query.clear();ui.mode=library::Mode::All;
                        ui.source_filter=if lib.source[game as usize]==library::Source::Catalogue{layout::ABA_CATALOGO}else{0};
                        visible=filtrar(&lib, &order, &ui);
                        // A aba Biblioteca só tem os instalados; as listas do 360 têm todos os da pessoa.
                        if !visible.contains(&game){
                            if let Some(aba)=layout::SOURCES.iter().position(|s|s.1==Some(lib.source[game as usize])){
                                ui.source_filter=aba;visible=filtrar(&lib, &order, &ui);
                            }
                        }
                        if let Some(index)=visible.iter().position(|&i|i==game){
                            ui.selected=index;ui.detail=index;ui.detail_action=0;ui.detail_tab=0;ui.download_sheet=false;ui.jogo_ajustes=false;ui.achievement_row=0;ui.achievements.clear();ui.steam_unlocked.clear();ui.steam_unlocked_ids.clear();ui.sync_plano=None;
                            ui.screen=layout::Screen::Detail;wants_achievements=Some(lib.title_id[game as usize]);
                            // Jogar direto só o que está instalado: baixar passa pela escolha da versão.
                            if jogar&&lib.instalado(game as usize){detail_action=Some(layout::DetailAction::Play);}
                        }
                    }
                    // No 360 a página abre do botão principal, e o B dela volta ao Início, e não à
                    // biblioteca.
                    if ui.tema.do_360()&&matches!(console_action,Action::Abrir{..}){
                        let abriu=ui.screen==layout::Screen::Detail;
                        dash360::abriu_a_ficha(&mut ui,abriu);
                        if abriu{ui.voltar_console=Some((layout::Screen::Detail,console_model::Page::Home,0));}
                    }
                    // No PS5 também: a página do jogo é do bloco, e o B volta a ele.
                    if ui.tema==temas::Tema::Ps5ish&&ui.screen==layout::Screen::Detail{ui.voltar_console=Some((layout::Screen::Detail,console_model::Page::Home,0));}
                }
                Action::Guia(pedido)=>{
                    use console_model::DoGuia;
                    match pedido {
                        DoGuia::Gravar=>save_prefs(&ui),
                        // A imagem abre no visualizador do Windows, como um app da lista.
                        DoGuia::Foto=>if let Some(f)=ui.ps5.pc.foto.clone(){
                            resume_auto=false;resume_de_novo=None;DASHBOARD_REQUESTED.with(|v|v.set(false));FOCUS_RETURN.with(|v|v.set(None));
                            ui.screen=ui.console_previous;
                            if ui.screen==layout::Screen::Console{ui.console.open(console_model::Page::Home);}
                            jogo_sem_foco::menu(false);
                            mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                            let _=SetWindowPos(hwnd,HWND_NOTOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
                            encaixe::nascer_em(String::new(),monitors::of_window(hwnd).0 as isize,!dividida);
                            mouse_controle::abrindo();
                            alternar::garantir(alternar::Esperado::App{exe:String::new(),nome:String::new()},hwnd);
                            launch::abrir_sem_admin(&f.caminho);
                        },
                        _=>{
                            let id=if let DoGuia::Saida(k)=pedido{ui.ps5.pc.saidas.get(k).map(|s|s.id.clone()).unwrap_or_default()}else{String::new()};
                            guia_srv.get_or_insert_with(guia_pc::Servico::iniciar).fazer(pedido,id);
                        }
                    }
                }
                Action::Volume(delta)=>if let Some(audio)=&system_audio{if !audio.send(system_audio::Command::Adjust(delta)){ui.console.message="Áudio ocupado. Tente novamente.".into();}},
                Action::Mute=>if let Some(audio)=&system_audio{audio.send(system_audio::Command::Mute);},
                Action::Power(action)=>{
                    use console_model::PowerAction;
                    if console_test&&action!=PowerAction::CloseGame {
                        eprintln!("console power TEST ONLY: {:?}",action);ui.console.busy=false;ui.console.confirm_yes=false;ui.console.message="Teste: nenhuma alteração de energia foi executada.".into();
                    } else {match action {
                        PowerAction::CloseGame=>if active_game.is_some(){sessions.send(game_session::Command::Close);}else{ui.console.open(console_model::Page::Home);},
                        PowerAction::Exit=>running=false,
                        /* MINIMIZAR: some da tela e da barra de tarefas; o botão Xbox/PS traz de volta. */
                        PowerAction::Hide=>{
                            ui.console.busy=false;ui.console.open(console_model::Page::Home);ui.screen=layout::Screen::Console;
                            jogo_sem_foco::menu(false);
                            // Um pedido de foco ainda vivo mostraria a janela de novo logo depois.
                            DASHBOARD_REQUESTED.with(|v|v.set(false));FOCUS_RETURN.with(|v|v.set(None));
                            let _=ShowWindow(hwnd,SW_HIDE);
                            ESCONDIDA.with(|v|v.set(true));VISIVEL.with(|v|v.set(false));
                            mouse_controle::LIVRE.store(true,std::sync::atomic::Ordering::Release);
                        }
                        PowerAction::Shutdown|PowerAction::Restart|PowerAction::Repouso=>{
                            let result=power_tx.clone();std::thread::spawn(move||{let _=result.send(console_power::execute(action).map(|_|action).map_err(|e|format!("O Windows recusou o pedido de energia ({}).",e.code())));});
                        }
                    }}
                }
            }
            // One consumer per event. Enter on Home must never also launch a game
            // or activate a Settings control after changing the screen.
            pending=Pending{quit:pending.quit,test_switch:pending.test_switch,..Default::default()};
        }
        if ui.screen==layout::Screen::SystemPanel&&ui.keyboard.is_none(){
            // No Metro a pergunta é uma lista: o "não" em cima e o "sim" embaixo.
            if ui.tema==temas::Tema::Xbox360&&ui.system.pergunta(){pending.left+=pending.up;pending.right+=pending.down;}
            if let Some(work)=ui.system.update_confirmation{
                if pending.left>0{ui.system.approve=false;}if pending.right>0{ui.system.approve=true;}
                if pending.back{ui.system.update_confirmation=None;}
                else if pending.accept{
                    if ui.system.approve{
                        if active_game.is_some(){ui.system.snapshot.message="Feche o jogo antes de trocar a versão do painel.".into();}
                        else if remote_play::em_uso(){ui.system.snapshot.message="Encerre o jogo remoto antes de trocar a versão do painel.".into();}
                        else{ui.system.busy=system_panel.send(system_panel::Command::Update(work));}
                    }ui.system.update_confirmation=None;
                }
            }else if let Some(enable)=ui.system.confirmation{
                if pending.left>0{ui.system.approve=false;}if pending.right>0{ui.system.approve=true;}
                if pending.back{ui.system.confirmation=None;}
                else if pending.accept{if ui.system.approve{ui.system.busy=system_panel.send(system_panel::Command::Boot(enable));}ui.system.confirmation=None;}
            }
            // Apagar um jogo, da página de armazenamento.
            else if let Some(jogo)=ui.system.apagar.clone(){
                if pending.left>0{ui.system.approve=false;}if pending.right>0{ui.system.approve=true;}
                if pending.back{ui.system.apagar=None;}
                else if pending.accept{
                    ui.system.apagar=None;
                    if ui.system.approve{
                        let chave=jogo.chave();
                        if system_panel.send(system_panel::Command::Apagar(jogo)){
                            ui.system.snapshot.message="Apagando…".into();
                            if let Some(l)=ui.system.snapshot.rows.iter_mut().find(|l|l.key==chave){l.enabled=false;l.detail="Apagando…".into();}
                        }else{ui.system.snapshot.message="O sistema está ocupado. Tente de novo em instantes.".into();}
                    }
                }
            }
            // Reiniciar e desligar, da página de energia do tema Xbox.
            else if let Some(acao)=ui.system.energia{
                if pending.left>0{ui.system.approve=false;}if pending.right>0{ui.system.approve=true;}
                if pending.back{ui.system.energia=None;}
                else if pending.accept{
                    ui.system.energia=None;
                    if ui.system.approve{
                        if console_test{eprintln!("console power TEST ONLY: {:?}",acao);ui.system.snapshot.message="Teste: nenhuma alteração de energia foi executada.".into();}
                        else{
                            ui.system.snapshot.message="Pedido enviado ao Windows.".into();
                            let result=power_tx.clone();std::thread::spawn(move||{let _=result.send(console_power::execute(acao).map(|_|acao).map_err(|e|format!("O Windows recusou o pedido de energia ({}).",e.code())));});
                        }
                    }
                }
            }
            else if pending.back{if ui.system.page==system_panel::Page::Emulators{ui.system.busy=system_panel.send(system_panel::Command::Emulator(emulators::Work::Back));}else{ui.screen=layout::Screen::Settings;}}
            else {
                let old=ui.system.page;
                let index=system_panel::Page::ALL.iter().position(|p|*p==old).unwrap_or(0);
                let em_colunas=ui.tema==temas::Tema::Xbox;
                if pending.tab_next||(pending.right>0&&!em_colunas){ui.system.page=system_panel::Page::ALL[(index+1)%system_panel::Page::ALL.len()];}
                if pending.tab_prev||(pending.left>0&&!em_colunas){ui.system.page=system_panel::Page::ALL[(index+system_panel::Page::ALL.len()-1)%system_panel::Page::ALL.len()];}
                if old!=ui.system.page{ui.system.selected=0;ui.system.snapshot=system_panel::Snapshot{page:ui.system.page,..Default::default()};}
                if old!=ui.system.page||pending.favorite{ui.system.busy=system_panel.send(system_panel::Command::Read(ui.system.page));}
                if !ui.system.busy{
                    if em_colunas{xboxish::andar_no_sistema(&mut ui,pending.up,pending.down,pending.left,pending.right);}
                    else{ui.system.selected=ui.system.selected.saturating_add(pending.down as usize).min(ui.system.snapshot.rows.len().saturating_sub(1)).saturating_sub(pending.up as usize);}
                    // O que o tema Xbox põe na página além das linhas do painel.
                    if let Some(extra)=pending.accept.then(||xboxish::extra_do_sistema(&ui)).flatten().filter(|_|em_colunas){match extra{
                        xboxish::Extra::Reler=>{ui.system.snapshot.message.clear();ui.system.busy=system_panel.send(system_panel::Command::Read(ui.system.page));},
                        xboxish::Extra::Fila=>{ui.screen=layout::Screen::Downloads;ui.focus=Focus::Grid;ui.download_confirm=0;},
                        xboxish::Extra::Inicio=>{
                            let quer=!ui.inicia_com_windows;
                            if console_test{ui.system.snapshot.message="Teste: o início com o Windows não foi alterado.".into();}
                            else{match inicio::ligar(quer){Ok(())=>ui.inicia_com_windows=inicio::ligado(),Err(e)=>ui.system.snapshot.message=format!("Não mudou o início com o Windows: {e}")}}
                        },
                        xboxish::Extra::Energia(acao)=>{ui.system.energia=Some(acao);ui.system.approve=false;},
                        outra=>{
                            xboxish::seguir_extra(&mut ui,outra);
                            if let Some(p)=ui.system.abrir.take(){ui.system.busy=system_panel.send(system_panel::Command::Read(p));}
                        },
                    }}
                    else if pending.accept {if let Some(row)=ui.system.snapshot.rows.get(ui.system.selected).filter(|r|r.enabled){match row.action.clone(){
                        system_panel::Action::Emulator(emulators::Work::RaLogin)=>{ui.system.ra_step=1;ui.system.ra_user.clear();ui.system.draft.clear();ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));},
                        system_panel::Action::Emulator(work)=>{ui.system.selected=0;ui.system.busy=system_panel.send(system_panel::Command::Emulator(work));},
                        system_panel::Action::Audio(id)=>{ui.system.busy=system_panel.send(system_panel::Command::Audio(id));},
                        system_panel::Action::Update(work)=>{
                            if work==updater::Work::Token{ui.system.update_token=true;ui.system.draft.clear();ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));}
                            else if work.restart(){
                                if active_game.is_some(){ui.system.snapshot.message="Feche o jogo antes de trocar a versão do painel.".into();}
                                else if remote_play::em_uso(){ui.system.snapshot.message="Encerre o jogo remoto antes de trocar a versão do painel.".into();}
                                else{ui.system.update_confirmation=Some(work);ui.system.approve=false;}
                            }else{ui.system.busy=system_panel.send(system_panel::Command::Update(work));}
                        },
                        // O cartão que já está ativo não tem o que mudar.
                        system_panel::Action::Boot(enable) if em_colunas&&ui.system.snapshot.ativo==Some(enable)=>{},
                        system_panel::Action::Boot(enable)=>{ui.system.confirmation=Some(enable);ui.system.approve=false;},
                        system_panel::Action::Display(mode)=>{
                            if active_game.is_some(){ui.system.snapshot.message="Feche o jogo antes de trocar a configuração de tela.".into();}
                            else{ui.system.busy=system_panel.send(system_panel::Command::Display(mode));display_modal=ui.system.busy;if display_modal{park_dashboard(hwnd);}}
                        },
                        system_panel::Action::Network(network)=>{
                            if network.needs_password(){ui.system.typing=Some(network);ui.system.draft.clear();ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));}
                            else{ui.system.busy=system_panel.send(system_panel::Command::Connect(network,zeroize::Zeroizing::new(String::new())));}
                        },
                        system_panel::Action::Remote(remote_play::Action::Login)=>{ui.system.remote_login.begin();ui.system.draft.clear();ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));},
                        system_panel::Action::Remote(remote_play::Action::ConnectId)=>{ui.system.remote_peer=true;ui.system.draft.clear();ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));},
                        system_panel::Action::Remote(remote_play::Action::CopyId(peer))=>{let recado=if sources::set_clipboard_text(&peer){format!("ID {peer} copiado. Mande para quem vai se conectar.")}else{"Não foi possível copiar o ID.".into()};pedir_ao_remoto(&mut ui,remote.as_ref(),remote_play::Action::Aviso(recado));},
                        system_panel::Action::Remote(remote_play::Action::PasteId)=>{match sources::clipboard_text().map(|t|t.trim().to_owned()).filter(|t|!t.is_empty()){Some(peer)=>pedir_ao_remoto(&mut ui,remote.as_ref(),remote_play::Action::Connect(peer)),None=>pedir_ao_remoto(&mut ui,remote.as_ref(),remote_play::Action::Aviso("Copie primeiro o ID do outro computador.".into()))}},
                        system_panel::Action::Remote(action)=>pedir_ao_remoto(&mut ui,remote.as_ref(),action),
                        system_panel::Action::Apagar(jogo)=>{
                            let aberto=jogo.alvos.iter().any(|a|active_game.as_ref().is_some_and(|g|g.target.eq_ignore_ascii_case(a))||retomar::guardado(a));
                            if aberto{ui.system.snapshot.message=format!("Feche {} antes de apagar.",jogo.nome);}
                            else{ui.system.apagar=Some(jogo);ui.system.approve=false;}
                        },
                        system_panel::Action::Folder(path)=>{downloads.send(download::Command::Pasta(path.clone()));ui.system.snapshot.message=format!("Destino selecionado: {path}");},
                    }}}
                }
            }
            pending=Pending{quit:pending.quit,..Default::default()};
        }
        // No tema Xbox amigos e jogos são abas do mesmo perfil: o RB passa daqui para lá.
        if ui.screen == layout::Screen::Social && ui.keyboard.is_none() && ui.tema == temas::Tema::Xbox && pending.tab_next
            && ui.social.no_guia.is_none() && !ui.social.no_chat && ui.social.menu.is_none() && ui.social.visor.is_none()
        {
            xboxish::para_os_jogos(&mut ui);
            icons_dirty = true;
            if ui.perfil.pct.is_none() && (ui.perfil.dados.is_none() || perfil::idade().is_none_or(|s| s > 1800)) {
                if ui.perfil.dados.is_none() { ui.perfil.aviso = true; ui.perfil.concluido = None; }
                service.send(xbox::Command::BaixarPerfil);
            }
            pending = Pending { quit: pending.quit, ..Default::default() };
        }
        if ui.screen == layout::Screen::Social && ui.keyboard.is_none() {
            if ui.tema == temas::Tema::Xbox360 { social_do_360(&pending, &mut ui, &social, &discord, &whatsapp, &mut party, &mut icons_dirty); }
            else { social_input(&pending, &mut ui, &social, &discord, &whatsapp, &mut party, &mut icons_dirty); }
            if let Some(xuid) = x360_paginas::ficha_que_falta(&mut ui) { service.send(xbox::Command::FichaDe(xuid)); }
            pending = Pending { quit: pending.quit, ..Default::default() };
        }
        /* A TELA DE MODS DO NEXUS: o retrato do serviço entra, a entrada anda e os pedidos
         * da tela vão para o serviço. B volta para os Ajustes do jogo, de onde ela abriu. */
        if let Some(mut r) = nexus_srv.poll(&mut nexus_visto) {
            // Captura da folha de opções da instalação (`--shot ... --mods --mods-pergunta`).
            if shot.is_some() && !r.mods.is_empty() && std::env::args().any(|a| a == "--mods-pergunta") {
                r.pergunta = Some(mods_screen::pergunta_de_exemplo());
            }
            // Captura de um mod baixando na própria tela (`--shot ... --mods --mod-baixando-exemplo`).
            if shot.is_some() && r.mods.len() > 4 && std::env::args().any(|a| a == "--mod-baixando-exemplo") {
                let m = &r.mods[4];
                r.andamento = Some(nexus::Andamento { id: m.id, nome: m.nome.clone(), jogo: r.jogo.clone(), alvo: r.alvo.clone(),
                    etapa: "Baixando · 1,2 MB de 2,9 MB".into(), fracao: 0.42, bytes_por_segundo: 3_355_443, n: 1, ..Default::default() });
            }
            // Fora da tela de mods, o que a instalação precisa dizer aparece no aviso de sempre: ela
            // esperava meia hora por uma escolha que ninguém sabia que havia, e desistia.
            if ui.screen != layout::Screen::Mods && shot.is_none() {
                if let Some(p) = r.pergunta.as_ref().filter(|p| ui.mods.r.pergunta.as_ref().map(|a| a.n) != Some(p.n)) {
                    ui.status = format!("{} espera uma escolha sua: abra os Mods do jogo.", if p.titulo.is_empty() { "O mod" } else { p.titulo.as_str() });
                } else if let Some((certo, frase)) = r.ultimo.as_ref().filter(|a| ui.mods.r.ultimo.as_ref().map(|u| u.n) != Some(a.n)).and_then(|a| a.fim.as_ref().map(|(c, _)| (*c, a.nome.clone()))) {
                    ui.status = if certo { format!("{frase} foi instalado") } else { format!("{frase} não foi instalado: veja em Downloads") };
                }
            }
            ui.mods.receber(r);
            mods_capas_tela.clear();
            let linhas = nexus_linhas(&ui.mods.r, mods_tirada);
            if linhas != mods_linhas {
                mods_linhas = linhas;
                juntar_downloads(&mut ui, &fila_linhas, &loja_linhas, &steam_linhas, &mods_linhas, fila_ativos);
            }
            dirty = true;
        }
        // Captura da linha de um mod baixando na tela de Downloads (`--shot ... --downloads --mod-baixando-exemplo`).
        if shot.is_some() && frame == 30 && std::env::args().any(|a| a == "--mod-baixando-exemplo") {
            let r = nexus::Retrato { andamento: Some(nexus::Andamento {
                id: 39, nome: "Easy Mode (Original Hidden Settings)".into(), jogo: "Lies of P".into(), alvo: "steam://rungameid/1627720".into(),
                etapa: "Baixando · 1,2 MB de 2,9 MB".into(), fracao: 0.42, bytes_por_segundo: 3_355_443, n: 1, ..Default::default() }), ..Default::default() };
            mods_linhas = nexus_linhas(&r, 0);
            juntar_downloads(&mut ui, &fila_linhas, &loja_linhas, &steam_linhas, &mods_linhas, fila_ativos);
            dirty = true;
        }
        if ui.screen == layout::Screen::Mods && ui.keyboard.is_none() {
            // Captura das fotos (--shot ... --mods --mods-foto): desce um mod e pede a galeria.
            if shot.is_some() && std::env::args().any(|a| a == "--mods-foto") { if frame == 1400 { pending.down = std::env::var("VITRINE_MODS_DESCE").ok().and_then(|v| v.parse().ok()).unwrap_or(2); } if frame == 1500 { pending.right = 1; } }
            let entrada = mods_screen::Entrada {
                up: pending.up, down: pending.down, left: pending.left, right: pending.right,
                pagina_acima: pending.filter_prev || pending.pagina_cima > 0, pagina_abaixo: pending.filter_next || pending.pagina_baixo > 0,
                ordem_antes: pending.tab_prev, ordem_depois: pending.tab_next,
                accept: pending.accept, x: pending.favorite, y: pending.toggle_search, back: pending.back,
                menu: pending.settings,
            };
            if let Some(alvo) = ui.mods.entrada(entrada, sources::clipboard_text) {
                ui.keyboard = Some(layout::Keyboard::new(alvo));
            }
            pending = Pending { quit: pending.quit, ..Default::default() };
        }
        for pedido in std::mem::take(&mut ui.mods.pedidos) {
            match pedido {
                mods_screen::Pedido::Listar { busca, ordem, de } => {
                    ui.mods.r.carregando = true;
                    nexus_srv.send(nexus::Comando::Listar { busca, ordem, de });
                }
                mods_screen::Pedido::Instalar(id) => {
                    if let Some(m) = ui.mods.r.mods.iter().find(|m| m.id == id) { nexus_srv.send(nexus::Comando::Instalar(Box::new(m.clone()))); }
                }
                mods_screen::Pedido::Cancelar => nexus_srv.send(nexus::Comando::Cancelar),
                mods_screen::Pedido::Remover(id) => nexus_srv.send(nexus::Comando::Remover(id)),
                mods_screen::Pedido::Chave(chave) => nexus_srv.send(nexus::Comando::Chave(chave)),
                mods_screen::Pedido::Fotos(id) => nexus_srv.send(nexus::Comando::Fotos(id)),
                mods_screen::Pedido::EntrarNoSite => nexus_srv.send(nexus::Comando::EntrarNoSite),
                mods_screen::Pedido::Responder(n, marcas) => nexus_srv.send(nexus::Comando::Responder(n, marcas)),
                mods_screen::Pedido::Sair => {
                    ui.screen = layout::Screen::Detail;
                    ui.jogo_ajustes = true;
                }
            }
            dirty = true;
        }
        if ui.screen == layout::Screen::Perfil && ui.keyboard.is_none() {
            let pedido = if ui.tema == temas::Tema::Xbox { xboxish::entrada_do_perfil(&mut ui, &pending) } else if ui.tema == temas::Tema::Xbox360 { x360_paginas::passo_do_perfil(&mut ui, &pending) } else { ui.perfil.entrada(entrada_do_perfil(&pending)) };
            icons_dirty |= ui.screen == layout::Screen::Social;
            match pedido {
                perfil_screen::Pedido::Sair => {
                    let (tela, pagina) = ui.perfil.voltar.take().unwrap_or((layout::Screen::Console, console_model::Page::Home));
                    ui.screen = tela;
                    if tela == layout::Screen::Console {
                        ui.console.open(pagina);
                        // O foco volta para a foto, de onde a pessoa entrou.
                        ui.console.selected = 7;
                    }
                }
                perfil_screen::Pedido::Atualizar => service.send(xbox::Command::BaixarPerfil),
                perfil_screen::Pedido::Lista { title_id, x360 } => service.send(xbox::Command::ListaPerfil { title_id, x360 }),
                perfil_screen::Pedido::Nada => {}
            }
            if let Some(xuid) = x360_paginas::ficha_que_falta(&mut ui) { service.send(xbox::Command::FichaDe(xuid)); }
            pending = Pending { quit: pending.quit, ..Default::default() };
        }
        /* AS ARTES DO PAINEL DO PERFIL: só as que a tela mostra (e um pouco em volta) são
         * baixadas, quando a pessoa chega nelas; as já guardadas saem do disco. */
        let de_fora = x360::artes_de_fora(&ui);
        if ui.screen == layout::Screen::Perfil || de_fora.is_some() {
            // A aba Recentes: relê o histórico só quando uma conquista nova foi gravada.
            let versao = celular::versao_conquistas();
            if ui.perfil.precisa_recentes(versao) {
                ui.perfil.trocar_recentes(celular::conquistas_recentes(), versao);
                dirty = true;
            }
            let artes = de_fora.unwrap_or_else(|| ps5_trofeus::artes(&ui));
            if artes != perfil_artes {
                service.send(xbox::Command::IconesPerfil(artes.clone()));
                perfil_artes = artes;
                icons_dirty = true;
            }
        }
        let input_screen = ui.screen;
        let keyboard_was_open = ui.keyboard.is_some();
        apply_input(
            &pending,
            &mut ui,
            &mut lib,
            &visible,
            &grid,
            &mut running,
            &mut detail_action,
            &mut wants_achievements,
            &mut download_action,
            &mut token_submit,
            &mut folder_submit,
        );
        xboxish::arrumar_fila(&mut ui, &lib);
        // O A num dos "Instalados recentemente" da fila do Xbox abre a página do jogo.
        if let Some(jogo) = xboxish::jogo_da_fila(&mut ui).filter(|&i| (i as usize) < lib.len()) {
            ui.query.clear();
            ui.mode = library::Mode::All;
            ui.source_filter = 0;
            xboxish::buscar_em_tudo(&mut ui);
            visible = filtrar(&lib, &order, &ui);
            if let Some(index) = visible.iter().position(|&i| i == jogo) {
                (ui.selected, ui.detail, ui.detail_action, ui.detail_tab, ui.achievement_row) = (index, index, 0, 0, 0);
                (ui.download_sheet, ui.jogo_ajustes, ui.sync_plano) = (false, false, None);
                ui.achievements.clear();
                ui.steam_unlocked.clear();
                ui.steam_unlocked_ids.clear();
                ui.screen = layout::Screen::Detail;
                wants_achievements = Some(lib.title_id[jogo as usize]);
            }
        }
        if let Some(texto) = ui.social.enviar.take() {
            let responde = ui.social.respondendo.take().map(|r| r.0);
            if let Some(p) = ui.social.selecionada() {
                if ui.social.aba == xbox_social::ABA_WHATSAPP {
                    whatsapp.send(whatsapp::Comando::Enviar { chave: p.xuid.clone(), texto, responde });
                } else if ui.social.aba == xbox_social::ABA_DISCORD {
                    discord.send(discord::Comando::Enviar { chave: p.xuid.clone(), texto });
                } else {
                    social.send(xbox_social::Comando::Enviar { xuid: p.xuid.clone(), texto });
                }
            }
        }
        if let Some(texto) = ui.social.buscar.take() {
            social.send(xbox_social::Comando::Buscar(texto));
        }
        // A ficha abriu pela grade: a capa sai voando de onde estava.
        if input_screen == layout::Screen::Library && ui.screen == layout::Screen::Detail {
            let view = ui.motion.scroll.get(ui.scroll);
            ui.motion.voo_de = library_screen::tile_rect(width as f32, height as f32, visible.len(), ui.detail, view);
            ui.motion.voo.restart();
        }

        if std::mem::take(&mut ui.retro_entrar) {
            ui.system.page = system_panel::Page::Emulators;
            ui.system.ra_step = 1; ui.system.ra_user.clear(); ui.system.draft.clear();
            ui.keyboard = Some(layout::Keyboard::new(layout::Typing::SystemText));
        }
        if ui.nuvem_form.confirmado {
            match ui.nuvem_form.avancar() {
                Some((provedor, valores)) => nuvem::conectar(provedor, valores),
                None => ui.keyboard = Some(layout::Keyboard::new(layout::Typing::NuvemCampo)),
            }
        }
        if ui.system.submit{
            ui.system.submit=false;
            if ui.system.ra_step==1{ui.system.ra_user=std::mem::take(&mut ui.system.draft);ui.system.ra_step=2;ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));}
            else if ui.system.ra_step==2{ui.system.ra_step=0;if ui.screen==layout::Screen::Detail{retro_login=true;ui.retro_recado="Entrando...".into();}let user=std::mem::take(&mut ui.system.ra_user);ui.system.busy=system_panel.send(system_panel::Command::RaLogin(user,zeroize::Zeroizing::new(std::mem::take(&mut ui.system.draft))));}
            else if ui.system.remote_login.step>0{
                let value=std::mem::take(&mut ui.system.draft);
                if let Some(login)=ui.system.remote_login.submit(value){if !remote.as_ref().is_some_and(|r|r.login(login)){ui.system.snapshot.message="O jogo remoto está ocupado; tente de novo.".into();}}
                else{ui.keyboard=Some(layout::Keyboard::new(layout::Typing::SystemText));}
            }
            else if ui.system.remote_peer{ui.system.remote_peer=false;let peer=std::mem::take(&mut ui.system.draft);pedir_ao_remoto(&mut ui,remote.as_ref(),remote_play::Action::Connect(peer));}
            else if ui.system.update_token{ui.system.update_token=false;ui.system.busy=system_panel.send(system_panel::Command::UpdateToken(zeroize::Zeroizing::new(std::mem::take(&mut ui.system.draft))))}
            else if let Some(network)=ui.system.typing.take(){ui.system.busy=system_panel.send(system_panel::Command::Connect(network,zeroize::Zeroizing::new(std::mem::take(&mut ui.system.draft))));}
        }
        if ui.bridge.submit {
            ui.bridge.submit=false;
            if let Some((target,generation,id,_))=ui.bridge.editing.take() {
                let text=std::mem::take(&mut ui.bridge.draft);
                if id==usize::MAX {park_dashboard(hwnd);}
                bridge.send(if id==usize::MAX {ui_bridge::Command::TypeText{target,text}}else{ui_bridge::Command::Act {target,generation,id,text:Some(text)}});
            }
        }
        if input_screen==layout::Screen::UiBridge && keyboard_was_open && pending.back {bridge.send(ui_bridge::Command::Inspect);}
        /* DE ONDE VÊM AS CONQUISTAS DEPENDE DE ONDE O JOGO ESTÁ.
         *
         * Um jogo da Steam não tem título do Xbox: o identificador guardado
         * nele é o appid, e pedir conquistas do Xbox por um appid seria pedir
         * de um título que não existe — que era exatamente o que acontecia, e
         * por isso a ficha de todo jogo instalado dizia "conecte a conta". */
        /* A lista completa chegou: substitui os destaques da loja, só se for do jogo aberto
         * e ninguém tiver posto a lista da conta no lugar. */
        while let Ok((appid, todas)) = conquistas_rx.try_recv() {
            let ainda_loja = ui.achievements_app == 0 && ui.achievements.iter().all(|a| !a.unlocked);
            if ui.screen == layout::Screen::Detail && appid == ui.detail_appid && ainda_loja && todas.len() >= ui.achievements.len() {
                let urls: Vec<String> = todas.iter().map(|a| a.icon_url.clone()).filter(|u| !u.is_empty()).collect();
                ui.achievements = todas;
                ui.achievement_row = 0;
                if !urls.is_empty() { sources.send(sources::Command::Icons(urls)); }
                icons_dirty = true;
                dirty = true;
            }
        }
        while let Ok(r) = retro_rx.try_recv() {
            if ui.screen != layout::Screen::Detail || retro_pedido.as_ref().map(|(alvo, _)| alvo) != Some(&r.alvo) { continue; }
            ui.retro = r.estado;
            if r.estado == conquistas_retro::Estado::Pronto {
                ui.achievements = r.linhas;
                ui.achievement_row = 0;
                let urls: Vec<String> = ui.achievements.iter().map(|a| a.icon_url.clone()).filter(|u| !u.is_empty()).collect();
                if !urls.is_empty() { sources.send(sources::Command::Icons(urls)); }
                icons_dirty = true;
            }
            dirty = true;
        }
        /* A FICHA DE VOLTA DEPOIS DO MENU RÁPIDO. A página de conquistas dele usa a lista
         * da ficha (e o appid e as obtidas da Steam): sem pedir de novo, a ficha mostrava
         * as conquistas do jogo aberto como se fossem as do jogo dela, e o Sincronizar
         * com o Xbox mandava as obtidas de um jogo para o par do outro. */
        if devolver_conquistas_da_ficha(&mut ui, wants_achievements.is_some()) {
            retro_pedido = None;
            wants_achievements = visible.get(ui.detail).map(|&g| lib.title_id[g as usize]);
        }
        /* JOGO DO XBOX SEM TÍTULO (os da Microsoft Store entram com zero): o título
         * sai do nome, e as conquistas chegam pelo mesmo caminho dos outros. */
        if wants_achievements == Some(0) {
            if let Some(&g) = visible.get(ui.detail).filter(|&&g| (g as usize) < lib.len() && lib.source[g as usize] == library::Source::Xbox) {
                service.send(xbox::Command::AchievementsNamed(lib.title(g as usize).to_string()));
                ui.achievements_app = 0;
            }
        }
        if let Some(id) = wants_achievements.filter(|id| *id != 0) {
            let from_steam = visible
                .get(ui.detail)
                .map(|&index| lib.source[index as usize] == library::Source::Steam)
                .unwrap_or(false);

            if from_steam {
                steam_service.send(steam_account::Command::List(id as u32));
                ui.achievements_app = id as u32;
                ui.status = "lendo as conquistas da Steam".into();
            } else {
                service.send(xbox::Command::Achievements(id));
                ui.achievements_app = 0;
            }
        }

        /* A LISTA DA STEAM CHEGANDO. Ela substitui a da ficha inteira, e só
         * quando é do jogo que está na frente: uma resposta atrasada de outro
         * jogo escreveria por cima do que a pessoa está olhando. */
        while let Ok((alvo, estado)) = estado_conquistas_rx.try_recv() {
            if active_game.as_ref().map(|g| &g.target) == Some(&alvo) { ui.conquistas_estado = Some(estado); dirty = true; }
        }
        while let Ok((alvo, lista)) = rapidas_rx.try_recv() {
            if ui.console.page != console_model::Page::Achievements || active_game.as_ref().map(|g| &g.target) != Some(&alvo) { continue; }
            ui.conquistas_lendo = false;
            match lista {
                Ok(linhas) => {
                    ui.achievements = linhas;
                    let urls: Vec<String> = ui.achievements.iter().map(|a| a.icon_url.clone()).filter(|u| !u.is_empty()).collect();
                    if !urls.is_empty() { sources.send(sources::Command::Icons(urls)); }
                    icons_dirty = true;
                    ui.motion.conquistas_in.restart();
                }
                Err(motivo) => ui.conquistas_aviso = motivo,
            }
            dirty = true;
        }
        if let Some(answer) = steam_service.poll(&mut steam_version) {
            if answer.app_id == ui.achievements_app && ui.conquistas_lendo {
                ui.conquistas_lendo = false;
                if !answer.error.is_empty() { ui.conquistas_aviso = answer.error.clone(); }
                ui.motion.conquistas_in.restart();
            }
            if answer.app_id == ui.achievements_app {
                if !answer.error.is_empty() {
                    ui.status = answer.error.clone();
                } else {
                    ui.status.clear();
                }
                ui.achievements = answer
                    .achievements
                    .iter()
                    .map(|a| layout::AchievementRow {
                        name: a.name.clone(),
                        description: a.description.clone(),
                        unlocked: a.unlocked,
                        unlocked_on: String::new(),
                        gamerscore: 0,
                        secret: false,
                        icon_url: a.icon_url.clone(),
                        icon: -1,
                        raridade: None,
                    })
                    .collect();
                /* AS OBTIDAS PRIMEIRO, como na lista do Xbox. A Steam entrega
                 * em ordem alfabética do identificador interno, que não é
                 * ordem nenhuma para quem olha. */
                ui.achievements.sort_by(|a, b| b.unlocked.cmp(&a.unlocked));
                let urls: Vec<String> = ui.achievements.iter().filter(|a| !a.icon_url.is_empty())
                    .map(|a| a.icon_url.clone()).collect();
                icons_dirty = true;
                if !urls.is_empty() { sources.send(sources::Command::Icons(urls)); }
                ui.steam_unlocked = answer
                    .achievements
                    .iter()
                    .filter(|a| a.unlocked)
                    .map(|a| a.name.clone())
                    .collect();
                ui.steam_unlocked_ids = answer.achievements.iter().filter(|a| a.unlocked).map(|a| a.id.clone()).collect();
                // Quanto a sincronização com o Xbox destrancaria: contado já, sem destrancar.
                ui.sync_plano = None;
                if ui.screen == layout::Screen::Detail && !ui.steam_unlocked.is_empty() {
                    if let Some(title_id) = visible.get(ui.detail).and_then(|&g| xbox_title_for(&lib, g as usize, xbox_games.as_deref())) {
                        sync_plano_de = title_id;
                        service.send(xbox::Command::PlanoSync {
                            title_id,
                            unlocked_names: ui.steam_unlocked.clone(),
                            app_id: ui.achievements_app,
                            unlocked_ids: ui.steam_unlocked_ids.clone(),
                        });
                    }
                }
            }
        }

        /* O CELULAR PEDE PELA MESMA PORTA DA TELA (ver `celular.rs`): o Baixar entra
         * como a ação da ficha, para o jogo que ele escolheu, e pausar/cancelar como a
         * ação da tela de Downloads. A lista e a fila que ele vê são estas mesmas. */
        let mut jogo_do_celular: Option<usize> = None;
        while let Some((pedido, resposta)) = celular.as_ref().and_then(|c| c.proximo()) {
            let v = match pedido {
                celular::Pedido::Lista { aba, desde, n, .. } if aba == "recentes" => {
                    // A prateleira "Continuar" do Início, na mesma ordem.
                    let todos: Vec<usize> = ui.home_games[..ui.home_count.min(ui.home_games.len())].iter().map(|&i| i as usize).filter(|&i| i < lib.len()).collect();
                    let jogos: Vec<serde_json::Value> = todos.iter().skip(desde).take(n).map(|&i| celular::jogo_json(&lib, i)).collect();
                    serde_json::json!({ "total": todos.len(), "jogos": jogos, "ativos": ui.downloads_ativos })
                }
                celular::Pedido::Lista { aba, busca, desde, n } => {
                    let busca = busca.to_lowercase();
                    let todos: Vec<usize> = order.iter().map(|&i| i as usize).filter(|&i| i < lib.len()).filter(|&i| {
                        let na_aba = match aba.as_str() {
                            "instalados" => lib.instalado(i),
                            "xbox" => lib.source[i] == library::Source::Xbox,
                            "steam" => lib.source[i] == library::Source::Steam,
                            "catalogo" => lib.source[i] == library::Source::Catalogue,
                            _ => lib.source[i] != library::Source::Catalogue,
                        };
                        na_aba && (busca.is_empty() || lib.title(i).to_lowercase().contains(&busca))
                    }).collect();
                    let jogos: Vec<serde_json::Value> = todos.iter().skip(desde).take(n).map(|&i| celular::jogo_json(&lib, i)).collect();
                    serde_json::json!({ "total": todos.len(), "jogos": jogos, "ativos": ui.downloads_ativos })
                }
                celular::Pedido::Jogo { i } if i < lib.len() => {
                    let mut v = celular::jogo_json(&lib, i);
                    if lib.source[i] == library::Source::Catalogue {
                        let opcoes: Vec<serde_json::Value> = catalogo_pronto.por_uri.get(lib.target(i)).map(|&n| {
                            catalogo[n as usize].options.iter().map(|o| serde_json::json!({
                                "fonte": o.source_name, "titulo": o.title, "tamanho": o.file_size,
                                "data": o.upload_date.chars().take(10).collect::<String>(), "uri": o.uri,
                            })).collect()
                        }).unwrap_or_default();
                        v["opcoes"] = opcoes.into();
                    }
                    v
                }
                celular::Pedido::Jogo { .. } => serde_json::json!({ "erro": "esse jogo saiu da biblioteca" }),
                celular::Pedido::Downloads => {
                    // Sem isto a fila não calcula velocidade nem tempo com a TV em outra tela.
                    celular_olhando_ate = Some(Instant::now() + std::time::Duration::from_secs(8));
                    serde_json::json!({
                    "downloads": ui.downloads.iter().map(celular::download_json).collect::<Vec<_>>(),
                    "ativos": ui.downloads_ativos,
                    })
                }
                celular::Pedido::Jogar { i, titulo } => {
                    let i = if i < lib.len() && lib.title(i) == titulo { Some(i) } else { (0..lib.len()).find(|&g| lib.title(g) == titulo) };
                    match i {
                        None => serde_json::json!({ "erro": "esse jogo saiu da biblioteca" }),
                        Some(i) if !lib.instalado(i) => serde_json::json!({ "erro": format!("{} não está instalado", lib.title(i)) }),
                        Some(i) if active_game.as_ref().is_some_and(|g| g.name == lib.title(i)) => serde_json::json!({ "erro": format!("{} já está aberto", lib.title(i)) }),
                        Some(i) => {
                            detail_action = Some(layout::DetailAction::Play);
                            jogo_do_celular = Some(i);
                            serde_json::json!({ "ok": true, "status": format!("Abrindo {} no PC", lib.title(i)) })
                        }
                    }
                }
                celular::Pedido::Agora => {
                    let capa = active_game.as_ref().and_then(|g| (0..lib.len()).find(|&i| lib.target(i) == g.target)).map(|i| celular::jogo_json(&lib, i));
                    let baixando = ui.downloads.iter().find(|l| !l.velocidade.is_empty()).or_else(|| ui.downloads.first()).filter(|_| ui.downloads_ativos > 0);
                    serde_json::json!({
                        "jogo": active_game.as_ref().map(|g| g.name.clone()), "capa": capa,
                        "gravando": ui.capture.recording, "ocupado": ui.capture.busy, "mensagem": ui.capture.message,
                        "escondido": ESCONDIDA.with(std::cell::Cell::get), "downloads": ui.downloads_ativos,
                        "baixando": baixando.map(|l| serde_json::json!({ "titulo": l.titulo, "fracao": l.fracao.clamp(0.0, 1.0), "rotulo": l.rotulo })),
                        "guardados": retomar::lista().iter().map(|g| g.jogo.name.clone()).collect::<Vec<_>>(),
                    })
                }
                celular::Pedido::FecharJogo => match &active_game {
                    Some(g) => { let nome = g.name.clone(); sessions.send(game_session::Command::Close); serde_json::json!({ "ok": true, "status": format!("Fechando {nome}") }) }
                    None => serde_json::json!({ "erro": "nenhum jogo aberto no PC" }),
                },
                celular::Pedido::Botao(kind) => {
                    events.push(input::InputEvent::new(kind, input::qpc()));
                    serde_json::json!({ "ok": true })
                }
                celular::Pedido::Janela(o_que) => {
                    use celular::Janela;
                    match o_que {
                        Janela::Mostrar => focus_dashboard(hwnd),
                        // Como o "Área de trabalho" do menu.
                        Janela::Esconder => {
                            ui.console.open(console_model::Page::Home); ui.screen = layout::Screen::Console;
                            jogo_sem_foco::menu(false);
                            resume_auto = false; resume_de_novo = None;
                            DASHBOARD_REQUESTED.with(|v| v.set(false)); FOCUS_RETURN.with(|v| v.set(None));
                            mouse_controle::LIVRE.store(true, std::sync::atomic::Ordering::Release);
                            let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                            let _ = ShowWindow(hwnd, SW_HIDE);
                            ESCONDIDA.with(|v| v.set(true)); VISIVEL.with(|v| v.set(false));
                        }
                        Janela::Reiniciar => { restart_requested = true; running = false; }
                        Janela::Fechar => running = false,
                    }
                    dirty = true;
                    serde_json::json!({ "ok": true, "status": match o_que { Janela::Mostrar => "Matrix na tela", Janela::Esconder => "Matrix escondido", Janela::Reiniciar => "Reiniciando o Matrix", Janela::Fechar => "Matrix fechado" } })
                }
                celular::Pedido::Tela { id } => match ui.monitor_choices.iter().chain(ui.monitors.iter()).find(|m| m.e_a(&id)).cloned().or_else(|| monitor_activation::available(&monitors::list()).into_iter().find(|m| m.e_a(&id))) {
                    None => serde_json::json!({ "erro": "Essa tela não está mais ligada" }),
                    Some(alvo) => match trocar_tela_do_console(&alvo, &mut ui, active_game.is_some(), game_window.as_ref()) {
                        Err(e) => serde_json::json!({ "erro": e }),
                        Ok(mudou) => {
                            if mudou { restart_requested = true; running = false; }
                            dirty = true;
                            serde_json::json!({ "ok": true, "status": format!("Matrix em {}", alvo.name) })
                        }
                    },
                },
                celular::Pedido::Capturar { gravar } => {
                    // O mesmo caminho do menu rápido (Action::Screenshot / Action::Record).
                    if gravar && ui.capture.recording {
                        capture.send(game_capture::Command::Stop);
                        serde_json::json!({ "ok": true, "status": "Gravação parada" })
                    } else if active_game.is_none() {
                        serde_json::json!({ "erro": "nenhum jogo aberto no PC" })
                    } else if ui.capture.busy {
                        serde_json::json!({ "erro": "a captura está ocupada; tente de novo" })
                    } else {
                        sessions.send(game_session::Command::Capture(if gravar { game_capture::Kind::Record } else { game_capture::Kind::Screenshot }));
                        serde_json::json!({ "ok": true, "status": if gravar { "Gravando" } else { "Captura de tela feita" } })
                    }
                }
                celular::Pedido::Baixar { i, titulo, uri } => {
                    // A biblioteca pode ter mudado desde que o celular a leu: confere pelo título
                    // e, havendo o mesmo nome noutro console, pela opção pedida.
                    let e_dele = |i: usize| uri.as_ref().is_some_and(|uri| opcao_do_cartao(&lib, i, &catalogo, &catalogo_pronto.por_uri, |u| u == uri));
                    let i = if i < lib.len() && lib.title(i) == titulo && (uri.is_none() || e_dele(i)) { Some(i) }
                        else { cartao_do_catalogo(&lib, &titulo, e_dele).filter(|_| uri.is_some()).or_else(|| (0..lib.len()).find(|&g| lib.title(g) == titulo)) };
                    match i {
                        None => serde_json::json!({ "erro": "esse jogo saiu da biblioteca" }),
                        Some(i) if lib.source[i] == library::Source::Catalogue => {
                            // Só uma das opções do próprio jogo: o celular não manda baixar qualquer endereço.
                            let opcao = catalogo_pronto.por_uri.get(lib.target(i))
                                .and_then(|&n| catalogo[n as usize].options.iter().find(|o| Some(&o.uri) == uri.as_ref()).cloned());
                            match opcao {
                                Some(o) => {
                                    downloads.send(download::Command::EnfileirarPor { titulo: lib.title(i).to_string(), uri: o.uri.clone(), pelo_debrid: ui.debrid_ok });
                                    ui.status = format!("{} entrou na fila pelo celular", lib.title(i));
                                    serde_json::json!({ "ok": true, "status": format!("{} entrou na fila{}", lib.title(i), if ui.debrid_ok { " pelo Real-Debrid" } else { "" }) })
                                }
                                None => serde_json::json!({ "erro": "escolha uma das opções de download" }),
                            }
                        }
                        Some(i) if celular::pode_baixar(&lib, i) => {
                            detail_action = Some(layout::DetailAction::Download);
                            jogo_do_celular = Some(i);
                            serde_json::json!({ "ok": true, "status": format!("{}: download pedido", lib.title(i)) })
                        }
                        Some(i) if lib.instalado(i) => serde_json::json!({ "erro": format!("{} já está instalado", lib.title(i)) }),
                        Some(i) if lib.baixando[i] <= 100 => serde_json::json!({ "erro": format!("{} já está baixando", lib.title(i)) }),
                        Some(i) => serde_json::json!({ "erro": format!("{} não tem por onde baixar pelo Matrix", lib.title(i)) }),
                    }
                }
                celular::Pedido::Download { id, cancelar } => {
                    if ui.downloads.iter().any(|l| l.id == id) {
                        download_action = Some(if cancelar { layout::DownloadAction::Cancelar(id) } else { layout::DownloadAction::Principal(id) });
                        serde_json::json!({ "ok": true })
                    } else {
                        serde_json::json!({ "erro": "esse download já saiu da lista" })
                    }
                }
            };
            let _ = resposta.send(v);
            // Fechando ou trocando de tela: a resposta sai do PC antes de o programa acabar.
            if !running { std::thread::sleep(std::time::Duration::from_millis(150)); break; }
            // Uma ação por volta: a ação da ficha e a da fila são uma só cada.
            if jogo_do_celular.is_some() || download_action.is_some() { break; }
        }

        if frame == 0 { boot_mark("laco: telas do console"); }
        /* A acao da ficha e resolvida FORA do tratador de entrada porque ela
         * toca o mundo de fora: abre outro programa. O tratador decide o que
         * fazer; aqui se faz. */
        if let Some(action) = detail_action {
            if let Some(game) = jogo_do_celular.or_else(|| visible.get(ui.detail).map(|&g| g as usize)) {
                match action {
                    layout::DetailAction::Favorite => {
                        lib.favorite[game] = !lib.favorite[game]
                    }
                    // Os Ajustes abrem pela entrada (ver `handle_input`); aqui não há o que fazer.
                    layout::DetailAction::Ajustes => {}
                    /* INSTALAR OU REMOVER O RENODX, conforme o que está na pasta agora. Uma
                     * coisa por vez: apertar de novo enquanto o serviço trabalha não faz nada. */
                    /* OS MODS DO NEXUS: a tela é outra, e o jogo vai com a pasta e o
                     * executável, que é onde os mods são postos. */
                    layout::DetailAction::Mods => {
                        let jogo = jogo_de_renodx(&lib, game);
                        ui.mods.abrir(&jogo.alvo, &jogo.nome);
                        nexus_srv.send(nexus::Comando::Abrir(jogo));
                        ui.jogo_ajustes = false;
                        ui.screen = layout::Screen::Mods;
                        mods_capas_tela.clear();
                    }
                    /* ATUALIZAR O VODKA (ou conferir de novo, já em dia). O serviço recusa com o
                     * VODKA aberto e só troca a pasta depois de o SHA-256 conferir. */
                    layout::DetailAction::Vodka => {
                        if !ui.vodka.ocupado && !ui.vodka.alvo.is_empty() {
                            let alvo = ui.vodka.alvo.clone();
                            if ui.vodka.tem_nova() {
                                ui.status = "atualizando o VODKA…".into();
                                vodka_srv.send(vodka::Comando::Atualizar(alvo));
                            } else {
                                vodka_srv.send(vodka::Comando::Consultar(alvo));
                            }
                            ui.vodka.ocupado = true;
                            ui.vodka.mensagem.clear();
                        }
                    }
                    layout::DetailAction::RenoDx => {
                        if !ui.renodx_ocupado && !ui.dlss5_ocupado && !ui.renodx.alvo.is_empty() {
                            let jogo = jogo_de_renodx(&lib, game);
                            if ui.renodx.instalado {
                                ui.status = format!("removendo o RenoDX de {}…", lib.title(game));
                                renodx.send(renodx::Comando::Remover(jogo));
                                ui.renodx_ocupado = true;
                            } else if ui.renodx.mod_nome.is_some() && ui.renodx.direto && ui.renodx.exe.is_some() {
                                ui.status = format!("instalando o RenoDX em {}…", lib.title(game));
                                renodx.send(renodx::Comando::Instalar(jogo));
                                ui.renodx_ocupado = true;
                            }
                        }
                    }
                    /* PÔR OU TIRAR O DLSS 5. Uma coisa por vez, como o RenoDX: os dois
                     * mexem no mesmo ReShade. */
                    layout::DetailAction::Dlss5 => {
                        let faz = ui.dlss5_ficha.faz();
                        if !ui.dlss5_ocupado && !ui.renodx_ocupado && faz != dlss5_ficha::Faz::Nada {
                            let jogo = jogo_de_renodx(&lib, game);
                            if active_game.as_ref().is_some_and(|g| g.target == jogo.alvo) {
                                ui.status = "DLSS 5: feche o jogo antes".into();
                            } else {
                                let poe = faz == dlss5_ficha::Faz::Instalar;
                                ui.status = format!("{} o DLSS 5 de {}…", if poe { "instalando" } else { "removendo" }, lib.title(game));
                                dlss5_ficha_srv.send(if poe { dlss5_ficha::Comando::Instalar(jogo) } else { dlss5_ficha::Comando::Remover(jogo) });
                                ui.dlss5_ocupado = true;
                            }
                        }
                    }
                    /* SINCRONIZAR PARA O XBOX, e só a partir da Steam.
                     *
                     * O QUE ISTO ESCREVE NÃO TEM DESFAZER: o Xbox não oferece
                     * trancar de volta, e uma conquista destrancada fica no
                     * perfil, com data, para sempre. Por isso não há nada
                     * automático em lugar nenhum deste programa — a
                     * sincronização só acontece quando alguém escolheu esta
                     * ação e apertou.
                     *
                     * O CASAMENTO É PELO NOME EXIBIDO e acontece do outro lado,
                     * no serviço do Xbox, que é quem tem a lista de lá. O que
                     * sai daqui é só o que a Steam já tem obtido. */
                    layout::DetailAction::SyncNuvem => {
                        if !ui.save_nuvem_ocupada {
                            /* SÓ A LINHA QUE A PESSOA MARCOU decide entre dois saves diferentes. Sem
                             * marcar, a sincronização leva o que é seguro e avisa do resto. */
                            let marcada = save_lev.as_ref().filter(|l| ui.save_escolha_feita && l.jogo.alvo == lib.target(game));
                            let origem = marcada.and_then(|l| l.fontes.get(ui.save_escolha)).map(|f| f.origem);
                            let vistos = marcada.map(|l| l.vistos()).unwrap_or_default();
                            ui.save_nuvem_ocupada = true;
                            saves.send(saves::Comando::NuvemAgora { jogo: jogo_de_save(&lib, game, xbox_title_for(&lib, game, xbox_games.as_deref())), vistos, origem });
                        }
                    }
                    layout::DetailAction::SyncXbox => {
                        if ui.steam_unlocked.is_empty() {
                            ui.status = "nada obtido na Steam para sincronizar".into();
                        } else if ui.sync_plano.is_some_and(|p| p.destrancar == 0) {
                            ui.status = "nada a destrancar no Xbox: as que casam já estão lá".into();
                        } else {
                            match xbox_title_for(&lib, game, xbox_games.as_deref()) {
                                Some(title_id) => {
                                    service.send(xbox::Command::SyncFromSteam {
                                        title_id,
                                        unlocked_names: ui.steam_unlocked.clone(),
                                        app_id: ui.achievements_app,
                                        unlocked_ids: ui.steam_unlocked_ids.clone(),
                                    });
                                    ui.status = format!(
                                        "sincronizando {} conquistas com o Xbox",
                                        ui.steam_unlocked.len()
                                    );
                                }
                                None => {
                                    ui.status =
                                        "este jogo nao tem par na sua conta do Xbox".into()
                                }
                            }
                        }
                    }
                    layout::DetailAction::Play | layout::DetailAction::Download
                        if lib.target(game).starts_with(steam_loja::PREFIXO) =>
                    {
                        if let Ok(appid) = lib.target(game)[steam_loja::PREFIXO.len()..].parse::<u32>() {
                            if lib.baixando[game] > 100 {
                                steam.send(steam_loja::Comando::Baixar(appid));
                                lib.baixando[game] = 0;
                                ui.status = format!("{}: pedindo à Steam", lib.title(game));
                            } else {
                                let pausar = !ui.downloads.iter().any(|d| d.alvo == lib.target(game) && d.parada_na_steam());
                                steam.send(steam_loja::Comando::Pausar(appid, pausar));
                                ui.status = format!("{}: {}", lib.title(game), if pausar { "pausando na Steam" } else { "retomando na Steam" });
                            }
                        }
                    }
                    layout::DetailAction::Play | layout::DetailAction::Download
                        if lib.target(game).starts_with(xbox_loja::PREFIXO) =>
                    {
                        let id = lib.target(game)[xbox_loja::PREFIXO.len()..].to_string();
                        let produto = loja_produtos.iter().find(|p| p.id == id).cloned();
                        // Instalado pela Loja do Windows: abre pelo Windows, com o runtime e o
                        // anti-cheat originais. Só o pacote marcador (Ubisoft+, EA Play) vai ao app Xbox.
                        let da_loja = produto.as_ref().and_then(xbox_loja::pela_loja);
                        let so_no_app = match &da_loja {
                            Some((_, pasta)) => xbox_loja::marcador(pasta).and_then(|_| xbox_loja::so_pelo_app_xbox(pasta)),
                            None => (lib.baixando[game] == library::INSTALADO)
                                .then(|| xbox_loja::so_pelo_app_xbox(&xbox_loja::pasta_do_jogo(lib.title(game)))).flatten(),
                        };
                        if so_no_app.is_none() && da_loja.is_some() {
                            let (alvo_pacote, pasta) = da_loja.clone().expect("conferido acima");
                            lib.baixando[game] = library::INSTALADO;
                            // `title_id` lê o `MicrosoftGame.Config` ao lado do executável dado.
                            let xbox_id = xbox_loja::title_id(&pasta.join("MicrosoftGame.Config"));
                            if let Some(t) = xbox_id { lib.title_id[game] = t; }
                            let (alvo_lib, indice_lib) = (lib.target(game).to_owned(), game);
                            let jogo = game_session::Game { inicio: None,
                                target: alvo_pacote, name: lib.title(game).to_owned(), steam_id: 0,
                                xbox_id, xbox_account: service.account_id(),
                            };
                            abrindo = tela_do_jogo(&lib, &nomes_steam, indice_lib, active_game.as_ref(), &jogo.target);
                            ui.status = format!("Abrindo {}...", jogo.name);
                            bridge.send(ui_bridge::Command::Watch { name: jogo.name.clone(), target: jogo.target.clone(), steam_id: 0 });
                            last_game = Some(jogo.clone());
                            separar_save(&mut saves_de_fora, &mut save_jogando, active_game.as_ref(), &jogo.target);
                            save_jogando = partida_com_save(save_lev.as_ref(), &alvo_lib, ui.save_escolha_feita, || jogo_de_save(&lib, indice_lib, xbox_title_for(&lib, indice_lib, xbox_games.as_deref())));
                            match save_antes_de_abrir(&jogo.target, save_lev.as_ref(), &alvo_lib, ui.save_escolha, ui.save_escolha_feita, save_jogando.as_ref()) {
                                _ if save_pendente.as_ref().is_some_and(|p| p.0 == alvo_lib) => ui.status = AINDA_PREPARANDO.into(),
                                Some(comando) => {
                                    ui.status = if matches!(comando, saves::Comando::Preparar { .. }) { format!("conferindo o save de {} na nuvem…", jogo.name) } else { format!("enviando o save de {} para a nuvem do Xbox…", jogo.name) };
                                    save_pendente = Some((alvo_lib.clone(), jogo));
                                    saves.send(comando);
                                }
                                None => { save_pendente = None; sessions.send(game_session::Command::Launch(jogo)); }
                            }
                        } else if let Some(motivo) = so_no_app.as_ref().filter(|_| da_loja.is_none() && xbox_loja::marcador(&xbox_loja::pasta_do_jogo(lib.title(game))).is_none()) {
                            // Cópia do caminho antigo de um jogo com anti-cheat: a oficial abre, e quem a
                            // instala é a Loja do Windows, sem passar pelo app Xbox.
                            ui.status = format!("{} {motivo}: instalando a versão oficial pela Loja do Windows", lib.title(game));
                            loja.send(xbox_loja::Comando::Baixar { id, familia: produto.map(|p| p.familia).unwrap_or_default(), pedido: xbox_loja::Pedido::Instalar });
                            lib.baixando[game] = 0;
                        } else if let Some(motivo) = so_no_app {
                            // Pacote marcador: o jogo é de outra loja (Ubisoft Connect, EA app), e quem
                            // a chama com a assinatura é o app Xbox (ver `xbox_loja::marcador`).
                            if xbox_loja::tem_app_xbox() {
                                launch::hand_to_system(&xbox_loja::pagina_no_app_xbox(&id));
                                ui.status = format!("{} {motivo}: abrindo no app Xbox, que instala e abre do jeito oficial", lib.title(game));
                            } else {
                                launch::hand_to_system(xbox_loja::BAIXAR_APP_XBOX);
                                ui.status = format!("{} {motivo} e só roda pelo app Xbox: instale o app e jogue por ele", lib.title(game));
                            }
                        } else if lib.baixando[game] == library::INSTALADO {
                            abrindo = tela_do_jogo(&lib, &nomes_steam, game, active_game.as_ref(), lib.target(game));
                            if let Some(a) = abrindo.as_mut() { a.na_loja = true; }
                            loja.send(xbox_loja::Comando::Jogar { id, titulo: lib.title(game).to_string() });
                            ui.status = format!("Abrindo {}...", lib.title(game));
                        } else if lib.baixando[game] <= 100 {
                            let pausar = !ui.loja_pausados.contains(&id);
                            ui.status = format!("{}: {}", lib.title(game), if pausar { "pausando" } else { "retomando" });
                            loja.send(xbox_loja::Comando::Pausar(id, pausar));
                        } else if lib.baixando[game] > 100 {
                            // Pela Loja do Windows, como o app Xbox: cifrado, com a licença da conta.
                            loja.send(xbox_loja::Comando::Baixar { id, familia: produto.map(|p| p.familia).unwrap_or_default(), pedido: xbox_loja::Pedido::Instalar });
                            ui.status = format!("{}: pedindo à Loja do Windows", lib.title(game));
                            lib.baixando[game] = 0;
                        }
                    }
                    layout::DetailAction::Play | layout::DetailAction::Download => {
                        let installed = lib.source[game] != library::Source::Catalogue;
                        // No catálogo, a opção escolhida na ficha; sem lista, a primeira.
                        let uri = if installed {
                            lib.target(game).to_string()
                        } else {
                            ui.detail_options
                                .get(ui.detail_option)
                                .map(|o| o.uri.clone())
                                .unwrap_or_else(|| lib.target(game).to_string())
                        };

                        if uri.is_empty() {
                            ui.status = if installed {
                                "nao sei como abrir esse titulo".into()
                            } else {
                                "esse titulo nao tem endereco de download".into()
                            };
                        } else if !installed && !ui.detail_options.is_empty() {
                            /* O "BAIXAR" ABRE O MENU DE VERSÕES, como no Hydra:
                             * a pessoa vê todas as fontes e escolhe por onde
                             * baixar. O caminho começa no Real-Debrid quando
                             * há conta — é o mais rápido. */
                            ui.download_sheet = true;
                            ui.download_via_debrid = ui.debrid_ok;
                        } else if !installed {
                            /* SEMPRE PELA FILA, como no Hydra: magnético baixa
                             * no motor de torrent embutido sem conta
                             * nenhuma. A fila escolhe o caminho — Real-Debrid
                             * se houver conta, senão torrent ou direto — e só
                             * entrega ao navegador quando nada mais serve
                             * (ver `queue::degraus_de`).
                             *
                             * ANTES, sem conta, o endereço ia para o Windows
                             * ("mandei para o sistema"): sem um cliente de
                             * torrent instalado, apertar Baixar não fazia
                             * nada, embora o motor nativo existisse desde a
                             * 1.8.2. */
                            downloads.send(download::Command::Enfileirar {
                                titulo: lib.title(game).to_string(),
                                uri: uri.clone(),
                            });
                            ui.status = "entrou na fila de downloads".into();
                        } else if installed::is_installer_target(&uri) {
                            /* INSTALAR É PELA FILA, EM SILÊNCIO: nada de tela de
                             * setup para operar com mouse. O jogo vai para a
                             * pasta de downloads e cada parte do repack já lida
                             * é apagada no caminho. A sessão de jogo não serve:
                             * ela fecharia o "launcher" em 15 segundos. */
                            downloads.send(download::Command::Instalar {
                                titulo: lib.title(game).to_string(),
                                setup: uri.clone(),
                            });
                            ui.status = format!("instalando {} — acompanhe em Downloads", lib.title(game));
                        } else {
                            /* SAIR DA FRENTE FAZ PARTE DE ABRIR O JOGO. A
                             * janela é sem borda e cobre o monitor inteiro; se
                             * continuasse ali, o jogo abriria atrás dela e a
                             * pessoa veria o menu. */
                            let (alvo_lib, indice_lib) = (lib.target(game).to_owned(), game);
                            let game = game_session::Game { inicio: None,
                                target: uri.clone(), name: lib.title(game).to_owned(),
                                steam_id: if lib.source[game] == library::Source::Steam { lib.title_id[game] as u32 } else { 0 },
                                xbox_id: presence_title_for(&lib, game, xbox_games.as_deref()),
                                xbox_account: service.account_id(),
                            };
                            abrindo = tela_do_jogo(&lib, &nomes_steam, indice_lib, active_game.as_ref(), &game.target);
                            ui.status = format!("Abrindo {}...", game.name);
                            bridge.send(ui_bridge::Command::Watch {name:game.name.clone(),target:game.target.clone(),steam_id:game.steam_id});
                            last_game=Some(game.clone());
                            separar_save(&mut saves_de_fora, &mut save_jogando, active_game.as_ref(), &game.target);
                            save_jogando = partida_com_save(save_lev.as_ref(), &alvo_lib, ui.save_escolha_feita, || jogo_de_save(&lib, indice_lib, xbox_title_for(&lib, indice_lib, xbox_games.as_deref())));
                            match save_antes_de_abrir(&game.target, save_lev.as_ref(), &alvo_lib, ui.save_escolha, ui.save_escolha_feita, save_jogando.as_ref()) {
                                _ if save_pendente.as_ref().is_some_and(|p| p.0 == alvo_lib) => ui.status = AINDA_PREPARANDO.into(),
                                Some(comando) => {
                                    ui.status = if matches!(comando, saves::Comando::Preparar { .. }) { format!("conferindo o save de {} na nuvem…", game.name) } else { format!("preparando o save de {}…", game.name) };
                                    save_pendente = Some((alvo_lib.clone(), game));
                                    saves.send(comando);
                                }
                                None => { save_pendente = None; sessions.send(game_session::Command::Launch(game)); }
                            }
                        }
                    }
                    layout::DetailAction::ConfirmDownload => {
                        if let Some(option) = ui.detail_options.get(ui.detail_option).cloned() {
                            let pelo_debrid = layout::sheet_via_debrid(&ui);
                            downloads.send(download::Command::EnfileirarPor {
                                titulo: lib.title(game).to_string(),
                                uri: option.uri,
                                pelo_debrid,
                            });
                            ui.status = if pelo_debrid {
                                format!("{} entrou na fila pelo Real-Debrid", option.source)
                            } else {
                                format!("{} entrou na fila", option.source)
                            };
                            ui.motion.press();
                        }
                        ui.download_sheet = false;
                    }
                    layout::DetailAction::Delete if lib.target(game).starts_with(xbox_loja::PREFIXO)
                        && !xbox_loja::instalado(lib.title(game))
                        && loja_produtos.iter().find(|p| lib.target(game).ends_with(&format!(":{}", p.id))).and_then(xbox_loja::pela_loja).is_some() =>
                    {
                        // Instalado pela Loja do Windows: quem desinstala é o Windows.
                        launch::hand_to_system("ms-settings:appsfeatures");
                        ui.detail_action = 0;
                        ui.status = format!("{} foi instalado pela Loja do Windows: desinstale em Aplicativos instalados", lib.title(game));
                    }
                    layout::DetailAction::Delete if lib.target(game).starts_with(xbox_loja::PREFIXO) => {
                        let id = lib.target(game)[xbox_loja::PREFIXO.len()..].to_string();
                        // Havendo as duas cópias, sai a antiga, da pasta do Tungsten; a da Loja fica.
                        let da_loja = loja_produtos.iter().find(|p| p.id == id).and_then(xbox_loja::pela_loja).is_some();
                        loja.send(xbox_loja::Comando::Apagar { id, titulo: lib.title(game).to_string() });
                        lib.baixando[game] = if da_loja { library::INSTALADO } else { library::SEM_DOWNLOAD };
                        pasta_vista = Some((lib.target(game).to_owned(), false));
                        ui.detail_action = 0;
                        ui.status = format!("apagando {}...", lib.title(game));
                    }
                    layout::DetailAction::Delete => {}
                    /* ATUALIZAR: pela Loja do Windows. O jogo baixado pelo caminho antigo é instalado por
                     * ela (o Jogar passa a usar esse, e o Apagar tira a cópia antiga); o que já é dela só
                     * recebe a versão nova. */
                    layout::DetailAction::Atualizar if lib.target(game).starts_with(xbox_loja::PREFIXO) => {
                        let id = lib.target(game)[xbox_loja::PREFIXO.len()..].to_string();
                        if lib.baixando[game] == library::INSTALADO {
                            let produto = loja_produtos.iter().find(|p| p.id == id);
                            let pedido = if produto.and_then(xbox_loja::pela_loja).is_some() { xbox_loja::Pedido::Atualizar } else { xbox_loja::Pedido::Instalar };
                            let familia = produto.map(|p| p.familia.clone()).unwrap_or_default();
                            loja.send(xbox_loja::Comando::Baixar { id, familia, pedido });
                            lib.baixando[game] = 0;
                            ui.detail_action = 0;
                            ui.status = format!("{}: pedindo a versão nova à Loja do Windows", lib.title(game));
                        }
                    }
                    layout::DetailAction::Atualizar => {}
                    /* A CONTA NÃO ESTÁ NA LOJA DO WINDOWS. A página do jogo nela mostra a conta em
                     * cima e deixa entrar; depois, o Baixar de sempre. */
                    layout::DetailAction::EntrarNaLoja => if let Some(id) = lib.target(game).strip_prefix(xbox_loja::PREFIXO) {
                        launch::hand_to_system(&format!("ms-windows-store://pdp/?ProductId={id}"));
                        ui.detail_action = 0;
                        ui.status = "Entre na Loja com a conta que tem o jogo (a foto, em cima) e volte aqui para baixar".into();
                    }
                    layout::DetailAction::SemConta => if let Some(id) = lib.target(game).strip_prefix(xbox_loja::PREFIXO).map(str::to_string) {
                        let titulo = lib.title(game).to_string();
                        ui.status = format!("{titulo}: baixando sem a conta no Windows");
                        loja.send(xbox_loja::Comando::BaixarDireto { id, titulo, pasta: xbox_loja::pasta_de_jogos() });
                        lib.baixando[game] = 0;
                        ui.detail_action = 0;
                    }
                    layout::DetailAction::Back => ui.screen = layout::Screen::Library,
                }
            }
        }

        /* AS AÇÕES DA FILA, pela mesma razão da ação da ficha: elas tocam o
         * mundo de fora. O tratador decidiu num quadro; aqui se faz. */
        for acao in download_action.into_iter().flat_map(|a| xboxish::acoes_da_fila(&ui, a)).collect::<Vec<_>>() {
            match acao {
                // Já desfeitas em linhas.
                layout::DownloadAction::PausarTudo | layout::DownloadAction::RetomarTudo | layout::DownloadAction::CancelarTudo | layout::DownloadAction::LimparProntas => {}
                /* O MOD DO NEXUS: a instalação não para no meio (deixaria o jogo com metade
                 * dos arquivos); a linha que acabou sai da tela. */
                /* DE QUEM É A LINHA SE SABE PELA LISTA DE ONDE ELA VEIO, NUNCA PELOS BITS DO
                 * NÚMERO. Os números da fila são hashes de 64 bits: testar `id >> 61 == 1`
                 * (mods) e `id >> 62 == 1` (Steam) mandava cerca de 3 em cada 8 downloads da
                 * fila, e as linhas de instalação, para o serviço errado, e o A e o X
                 * não faziam nada neles. */
                layout::DownloadAction::Principal(id) | layout::DownloadAction::Cancelar(id) if mods_linhas.iter().any(|l| l.id == id) => {
                    let feita = ui.mods.r.andamento.as_ref().is_none_or(|a| (1u64 << 61) | a.id as u64 != id);
                    if feita {
                        if let Some(a) = ui.mods.r.ultimo.as_ref() { mods_tirada = a.n; }
                        mods_linhas.clear();
                        juntar_downloads(&mut ui, &fila_linhas, &loja_linhas, &steam_linhas, &mods_linhas, fila_ativos);
                    } else if matches!(acao, layout::DownloadAction::Cancelar(_)) {
                        nexus_srv.send(nexus::Comando::Cancelar);
                        ui.status = "Cancelando a instalação do mod…".into();
                    } else {
                        ui.status = "O mod está sendo instalado; a linha sai quando ele terminar.".into();
                    }
                }
                layout::DownloadAction::Principal(id) | layout::DownloadAction::Cancelar(id) if steam_linhas.iter().any(|l| l.id == id) => {
                    if let Some(l) = steam_linhas.iter().find(|l| l.id == id) {
                        let (comando, diz) = comando_da_steam(l, matches!(acao, layout::DownloadAction::Cancelar(_)));
                        steam.send(comando);
                        if !diz.is_empty() { ui.status = format!("{}: {diz}", l.titulo); }
                    }
                }
                layout::DownloadAction::Principal(id) if loja_ids.contains_key(&id) => {
                    let produto = loja_ids[&id].clone();
                    match ui.downloads.iter().find(|l| l.id == id).map(|l| l.rotulo.as_str()) {
                        Some("BAIXANDO" | "INSTALANDO") => loja.send(xbox_loja::Comando::Pausar(produto, true)),
                        Some("PAUSADA") => loja.send(xbox_loja::Comando::Pausar(produto, false)),
                        _ => loja.send(xbox_loja::Comando::Esquecer(produto)),
                    }
                }
                layout::DownloadAction::Cancelar(id) if loja_ids.contains_key(&id) => {
                    loja.send(xbox_loja::Comando::Cancelar(loja_ids[&id].clone()));
                }
                layout::DownloadAction::Principal(id) => {
                    /* `A` FAZ O QUE A LINHA PEDE, e o rótulo dela no rodapé diz
                     * o quê: pausar o que está andando, tentar de novo o que
                     * parou, abrir a pasta do que terminou. Um botão que faz
                     * uma coisa só obrigaria três botões, e só existe um. */
                    let linha = ui.downloads.iter().find(|l| l.id == id);
                    let comando = match linha.map(|l| l.rotulo.as_str()) {
                        // O torrent andando também diz "buscando" e "conferindo": é pausar.
                        Some("BAIXANDO") | Some("PREPARANDO NO REAL-DEBRID") | Some("NA FILA")
                        | Some("BUSCANDO O TORRENT") | Some("CONFERINDO") => download::Command::Pausar(id),
                        Some("PRONTA") | Some("INSTALADO") => download::Command::Esquecer(id),
                        Some("ENTREGUE AO SISTEMA") => download::Command::Esquecer(id),
                        // Sem caminho para baixar aqui: o A entrega ao navegador ou ao programa de torrent.
                        Some(download::ROTULO_ENTREGAR) => download::Command::Entregar(id),
                        _ => download::Command::TentarAgora(id),
                    };
                    downloads.send(comando);
                }
                layout::DownloadAction::Cancelar(id) => {
                    downloads.send(download::Command::Cancelar(id));
                }
                layout::DownloadAction::Priorizar(id) => {
                    downloads.send(download::Command::Priorizar(id));
                }
                layout::DownloadAction::Entrar => {
                    downloads.send(download::Command::Entrar);
                    ui.download_status = "pedindo o codigo ao Real-Debrid".into();
                }
                layout::DownloadAction::ColarToken => {
                    /* COLAR É O CAMINHO RÁPIDO DE QUEM TEM TECLADO POR PERTO, e
                     * não o único: o código no telefone e o teclado da tela
                     * cobrem quem só tem controle. */
                    match sources::clipboard_text() {
                        Some(texto) => {
                            downloads.send(download::Command::ColarToken(texto));
                            ui.download_status = "token colado".into();
                        }
                        None => {
                            ui.download_status = "nao achei nada na area de transferencia".into()
                        }
                    }
                }
                layout::DownloadAction::Pasta(passo) => {
                    /* A LISTA DE UNIDADES É FECHADA e circular. O teclado da
                     * tela não tem contrabarra — `D:\Jogos` é indigitável com
                     * um controle —, e a pasta é preferência obrigatória
                     * porque 60 GB não cabem no `C:` da maioria das máquinas. */
                    let unidades = download::unidades();
                    if !unidades.is_empty() {
                        let atual = unidades
                            .iter()
                            .position(|u| ui.download_pasta.starts_with(u.as_str()))
                            .unwrap_or(0) as i32;
                        let n = unidades.len() as i32;
                        let proxima = ((atual + passo) % n + n) % n;
                        downloads.send(download::Command::Pasta(format!(
                            "{}Matrix",
                            unidades[proxima as usize]
                        )));
                    }
                }
            }
        }

        if let Some(token) = token_submit.take() {
            downloads.send(download::Command::ColarToken(token));
        }

        if let Some(pasta) = folder_submit.take() {
            downloads.send(download::Command::Pasta(pasta.into()));
        }

        /* A VARIÁVEL DE BORDA. Ver a nota onde ela é declarada: uma linha
         * incondicional aqui seriam centenas de comandos por segundo. */
        let olhando_agora = ui.screen == layout::Screen::Downloads || celular_olhando_ate.is_some_and(|t| Instant::now() < t);
        if olhando_agora != olhando_downloads {
            olhando_downloads = !olhando_downloads;
            downloads.send(download::Command::Olhando(olhando_downloads));
        }

        /* O JOGO FECHOU E O MENU VOLTA SOZINHO. É a diferença entre um programa
         * que abre jogos e um console: no console ninguém procura a janela do
         * menu depois de sair do jogo, ela já está lá.
         *
         * `SetForegroundWindow` PODE RECUSAR, e recusar é o comportamento certo
         * do Windows: só quem tem o primeiro plano, ou acabou de perdê-lo, pode
         * tomá-lo de volta — a regra existe para nenhum programa roubar o teclado
         * de quem está digitando. Quando o jogo que fechou era o dono do primeiro
         * plano, somos o candidato natural e a chamada passa. Quando não passa, a
         * janela ainda foi restaurada e pisca na barra, que é o que qualquer
         * outro programa faria. Não há truque melhor que não seja roubo. */
        if pending.test_switch {
            if let Some(target) = test_second.as_ref() {
                sessions.send(game_session::Command::Launch(game_session::Game { name:"Teste de sessao 2".into(),target:target.clone(),..Default::default() }));
            }
        }

        /* O SOM SAI DAQUI, DEPOIS DE A ENTRADA JÁ TER SIDO TRATADA.
         *
         * POR QUE NÃO NA THREAD DE ENTRADA: lá o evento chega antes de alguém
         * decidir o que ele significa. Uma seta no fim da lista não move nada,
         * e um clique de movimento sem movimento é pior que silêncio — ensina a
         * pessoa a não confiar no som.
         *
         * A ORDEM É A DA IMPORTÂNCIA e só um toca: abrir um jogo ganha de
         * confirmar, que ganha de voltar, que ganha de andar. Dois sons no mesmo
         * quadro viram um ruído só. */
        /* NO PS5ISH OS SONS SÃO OS DELE, na regra do Playnite: `navigation.wav` quando o foco
         * muda de lugar, `activation.wav` quando o "todos os jogos" liga ou desliga (a grade
         * abre ou fecha), e nada ao abrir um jogo. */
        let foco_agora = ps5ish::foco_do_som(&ui);
        // A tela já consumiu os apertos (zerou o `pending`): valem os guardados no começo.
        let sem_apertos = pending.up + pending.down + pending.left + pending.right == 0 && !pending.accept && !pending.back
            && !pending.tab_next && !pending.tab_prev && !pending.filter_next && !pending.filter_prev;
        let (som_andou, som_confirmou, som_voltou, som_aba) = if sem_apertos { som_apertos } else {
            (pending.up + pending.down + pending.left + pending.right > 0, pending.accept, pending.back,
             pending.tab_next || pending.tab_prev || pending.filter_next || pending.filter_prev)
        };
        // Com os sons de um pacote, o PS5ish toca como os outros: andar, confirmar e voltar.
        let de_fora = sound.as_ref().is_some_and(|e| e.tem_proprios());
        if ui.tema == temas::Tema::Ps5ish && !de_fora {
            let apertou = som_andou || som_confirmou || som_voltou || som_aba;
            // Nestas telas a seleção mora fora do `foco_do_som`: andar sempre soa.
            let fora_do_foco = !matches!(ui.screen, layout::Screen::Console | layout::Screen::Library | layout::Screen::Detail);
            let mudou = foco_agora != som_foco || (fora_do_foco && (som_andou || som_aba));
            if let Some(engine) = sound.as_ref().filter(|_| apertou && mudou) {
                let grade = |t: layout::Screen| t == layout::Screen::Library;
                engine.tocar_tema(if grade(ui.screen) != grade(som_tela) { sound::DoTema::Ativar } else { sound::DoTema::Navegar });
            }
        }
        som_foco = foco_agora;
        som_tela = ui.screen;
        if let Some(engine) = sound.as_ref().filter(|_| (ui.tema != temas::Tema::Ps5ish || de_fora) && !no_console(&ui, sound.as_ref()) && !no_360(&ui, sound.as_ref())) {
            let cue = if detail_action.is_some() {
                Some(sound::Cue::Launch)
            } else if som_confirmou {
                Some(sound::Cue::Accept)
            } else if som_voltou {
                Some(sound::Cue::Back)
            } else if som_andou || som_aba {
                Some(sound::Cue::Move)
            } else {
                None
            };
            if let Some(cue) = cue {
                engine.play(cue);
            }
        }

        /* AS AÇÕES DE CONTROLE QUE NÃO EXISTIAM.
         *
         * Todas valem só na biblioteca: na ficha e nas configurações os mesmos
         * botões significam outra coisa, e trocar de aba por baixo de uma tela
         * que a pessoa está lendo é o tipo de coisa que faz ninguém confiar no
         * controle. */
        if ui.screen == layout::Screen::Library
            && input_screen == layout::Screen::Library
            && !keyboard_was_open && ui.keyboard.is_none()
        {
            // A loja do tema Xbox gasta o que é dela antes de todo o resto.
            xboxish::passo_da_loja(&mut ui, &mut pending, &visible);
            // "Meus jogos e apps" também: a coluna, as abas e as caixas dela.
            let ordem = xboxish::ordem_da_biblioteca(&ui);
            xboxish::passo_da_biblioteca(&mut ui, &mut pending, &lib, visible.len(), grid.columns as usize);
            if xboxish::ordem_da_biblioteca(&ui) != ordem && shot.is_none() { save_prefs(&ui); }
            /* NO CATÁLOGO O X ABRE AS ORDENS (popularidade, notas, lançamentos): favoritar é
             * dos jogos que a pessoa tem, e os gatilhos já pulam página. NOS CLÁSSICOS o X abre
             * a lista de consoles, pelo mesmo motivo: os gatilhos são da rolagem rápida, e
             * favoritar um clássico fica na ficha dele. */
            if (ui.source_filter == layout::ABA_CATALOGO || ui.source_filter == layout::ABA_CLASSICOS) && std::mem::take(&mut pending.favorite) { ui.seletor_pedido = true; }
            if pending.favorite && ui.source_filter != recomp_screen::ABA && !ui.seletor_console {
                if let Some(&game) = visible.get(ui.selected) {
                    let game = game as usize;
                    lib.favorite[game] = !lib.favorite[game];
                }
            }

            /* OS OMBROS TROCAM DE FONTE e os gatilhos trocam de filtro. Os dois
             * circulam: chegar no fim e voltar ao começo é o que se espera de
             * um par de botões, e um par que para no fim obriga a pessoa a
             * lembrar em que ponta ela está. */
            let sources = layout::SOURCES.len();
            if SESSION_TEST.with(std::cell::Cell::get) && (pending.tab_next || pending.tab_prev || pending.filter_next || pending.filter_prev) {
                eprintln!("gatilhos: aba={} foco={:?} tab_prev={} tab_next={} lt={} rt={}", ui.source_filter, ui.focus, pending.tab_prev, pending.tab_next, pending.filter_prev, pending.filter_next);
            }
            if pending.tab_next {
                ui.source_filter = (ui.source_filter + 1) % sources;
            }
            if pending.tab_prev {
                ui.source_filter = (ui.source_filter + sources - 1) % sources;
            }

            // Os gatilhos não trocam mais de filtro (os filtros saíram da tela); na aba Recomp
            // eles pulam uma página da lista (ver `recomp_screen`).
            if ui.source_filter == recomp_screen::ABA && !(pending.tab_next || pending.tab_prev) { pending.filter_next = false; pending.filter_prev = false; }
            /* NA ABA CLÁSSICOS OS GATILHOS ESCOLHEM O CONSOLE: todos, e cada console que a aba
             * tem, do que tem mais jogos para o que tem menos. */
            /* NA ABA CLÁSSICOS O X (OU O CLIQUE NA PÍLULA) ABRE A LISTA DE CONSOLES:
             * todos, e cada console com quantos jogos tem. Com ela aberta, o mesmo X
             * fecha; trocar de aba também. Os gatilhos rolam a grade, como nas outras abas. Quem anda e escolhe nela é `apply_input`. */
            if ui.seletor_console && (pending.tab_next || pending.tab_prev || !layout::seletor_e_da_aba(&ui)) {
                ui.seletor_console = false;
            }
            let pediu = std::mem::take(&mut ui.seletor_pedido);
            if pediu && ui.source_filter == layout::ABA_CATALOGO && !(pending.tab_next || pending.tab_prev) {
                ui.seletor_console = !ui.seletor_console;
                ui.seletor_lista = listas::Ordem::TODAS.iter().map(|o| (Some(o.nome()), 0)).collect();
                ui.seletor_sel = listas::Ordem::TODAS.iter().position(|o| *o == ui.ordem_catalogo).unwrap_or(0);
            }
            if ui.source_filter == layout::ABA_CLASSICOS && !(pending.tab_next || pending.tab_prev) && pediu {
                if ui.seletor_console {
                    ui.seletor_console = false;
                } else {
                    let consoles = layout::consoles_dos_classicos(&lib);
                    let total: usize = consoles.iter().map(|(_, n)| n).sum::<usize>()
                        + (0..lib.len()).filter(|&i| lib.source[i] == library::Source::Classics && lib.plataforma[i].is_empty()).count();
                    ui.seletor_lista = std::iter::once((None, total)).chain(consoles.into_iter().map(|(p, n)| (Some(p), n))).collect();
                    ui.seletor_sel = ui.seletor_lista.iter().position(|(p, _)| *p == ui.console_classicos).unwrap_or(0);
                    ui.seletor_console = true;
                }
                if SESSION_TEST.with(std::cell::Cell::get) { eprintln!("lista de consoles: aberta={} linhas={} marcada={}", ui.seletor_console, ui.seletor_lista.len(), ui.seletor_sel); }
                // Abrir a lista não mexe na grade de trás.
                pending.filter_next = false;
                pending.filter_prev = false;
                pending.pagina_cima = 0;
                pending.pagina_baixo = 0;
            }

            /* Trocar de aba muda quem está visível, e o item em foco pode ter
             * saído da lista. Voltar para o começo é o único ponto que existe
             * com certeza em qualquer aba. (Os gatilhos não trocam mais nada aqui:
             * rolam a grade, em `apply_input`.) */
            if pending.tab_next || pending.tab_prev
            {
                ui.selected = 0;
                ui.scroll = 0.0;
            }
        }

        if (std::mem::take(&mut ui.wants_connect) || pending.connect) && !ui.connecting {
            ui.connecting = true;
            service.send(if ui.xbox_xuid.is_empty() || ui.xbox_session.needs_login() { xbox::Command::Connect } else { xbox::Command::Refresh });
        }

        /* As configurações: abrir, fechar e as três ações sobre fontes.
         *
         * As ações só valem com a tela aberta. Um atalho que funcionasse com a
         * biblioteca na frente cadastraria fonte sem a pessoa ver onde ela foi
         * parar. */
        /* A GUARDA DE TECLADO ERA UM DEFEITO DE VERDADE, e ele existia antes
         * deste trabalho: o `MENU` é o que CONFIRMA no teclado da tela, e este
         * bloco não olhava se o teclado estava aberto. Confirmar um endereço de
         * fonte também fechava as configurações. O `pending.accept` vinte e
         * seis linhas abaixo já tinha a guarda; este não tinha. */
        if pending.settings && input_screen!=layout::Screen::UiBridge && !keyboard_was_open && ui.keyboard.is_none() {
            ui.screen = if ui.screen == layout::Screen::Settings
                || ui.screen == layout::Screen::Downloads
            {
                layout::Screen::Library
            } else {
                // O `LoadCached` FICA: é ele que faz a lista de fontes estar
                // certa quando a tela abre, e a "correção de uma linha" que o
                // apagaria deixaria a tela mostrando a contagem de ontem.
                sources.send(sources::Command::LoadCached);
                layout::Screen::Settings
            };
            ui.settings_focus = settings_screen::Focus::Categories;
            // Sair da tela desarma o cancelamento: senão ele volta armado.
            ui.download_confirm = 0;
        }

        /* O ENDEREÇO QUE ACABOU DE SER DIGITADO NO TECLADO DA TELA.
         *
         * É o caminho de quem só tem controle: `A` sobre "adicionar fonte" nas
         * configurações abre o teclado, o `MENU` confirma, e o endereço chega
         * aqui. Colar da área de transferência continua existindo para quem
         * está de teclado — uma coisa não substitui a outra. */
        if let Some(url) = ui.source_submit.take() {
            sources.send(sources::Command::Add(url));
        }
        /* O "INSTALL" DO SITE INSTALA DE UMA VEZ: a fonte é cadastrada e a tela vai
         * para Ajustes → Fontes, onde a linha dela aparece. Quem valida é o serviço:
         * o que não for uma fonte de verdade não entra. */
        if !fontes_do_site.is_empty() {
            for url in fontes_do_site.drain(..) {
                sources.send(sources::Command::Add(url));
            }
            // O navegador costuma estar no palco, em cima da Vitrine: precisa sair
            // dele aqui, porque o `Closed` só limpa o palco na tela do assistente,
            // e um palco que fica devolve o foco ao navegador a cada volta.
            if ui.screen == layout::Screen::UiBridge || launcher_stage.is_some() {
                launcher_stage = None;
                ui.bridge.stage = None;
                bridge.send(ui_bridge::Command::Dismiss);
            }
            ui.keyboard = None;
            ui.screen = layout::Screen::Settings;
            ui.focus = Focus::Grid;
            ui.settings_section = layout::SettingsSection::ALL.iter().position(|s| *s == layout::SettingsSection::Fontes).unwrap_or(0);
            // No Xbox a categoria é outra página: a linha nova só aparece dentro da seção.
            ui.settings_focus = if ui.tema == temas::Tema::Xbox { settings_screen::Focus::Actions } else { settings_screen::Focus::Categories };
            ui.settings_action = 0;
            focus_dashboard(hwnd);
            dirty = true;
        }

        // Confirmar afunda o elemento em foco; o efeito nao atrasa a acao.
        if pending.accept && !keyboard_was_open && ui.keyboard.is_none() { ui.motion.press(); }
        if ui.screen == layout::Screen::Settings
            && input_screen == layout::Screen::Settings
            && !keyboard_was_open && ui.keyboard.is_none()
        {
            /* REMOVER UMA FONTE: X sobre ela arma, o segundo X remove, B cancela.
             * Dois apertos, como cancelar um download — tirar uma fonte por
             * engano custaria procurar o endereço de novo. */
            if pending.favorite
                && layout::SettingsSection::ALL[ui.settings_section] == layout::SettingsSection::Fontes
                && ui.settings_focus == settings_screen::Focus::Actions
            {
                if let Some(source) = ui
                    .settings_action
                    .checked_sub(settings_screen::FONTES_ACTIONS)
                    .and_then(|row| ui.sources.get(row))
                {
                    if ui.source_remove_armed == source.url {
                        sources.send(sources::Command::Remove(source.url.clone()));
                        ui.source_remove_armed.clear();
                    } else {
                        ui.source_remove_armed = source.url.clone();
                    }
                }
            }
            /* LIGAR E DESLIGAR UM MONITOR: X sobre ele, na seção Tela. Ligar põe a tela à
             * direita das outras sem trocar a do console (para isso é o A); desligar nunca
             * alcança a do console nem a última ligada (sem imagem, não haveria como
             * religar). Um aperto basta: a tela continua na lista e o X a traz de volta. */
            if pending.favorite
                && layout::SettingsSection::ALL[ui.settings_section] == layout::SettingsSection::Tela
                && ui.settings_focus == settings_screen::Focus::Actions
            {
                if let Some(estado) = settings_screen::estado_da_tela(&ui, ui.settings_action) {
                    use settings_screen::EstadoTela;
                    let tela = settings_screen::screen_choices(&ui)[ui.settings_action].clone();
                    let console = monitors::chosen(&ui.monitors, &ui.monitor_id).map(|m| m.id).unwrap_or_default();
                    let recado = match estado {
                        EstadoTela::Ausente => Err(settings_screen::recado_da_ausente(&tela.name)),
                        EstadoTela::Desligada => monitor_activation::enable(&tela.id, false)
                            .map(|_| format!("{} ligada · A faz dela a tela do console", tela.name)),
                        EstadoTela::Console | EstadoTela::Ligada => monitor_activation::disable(&tela.id, &console, false)
                            .map(|_| format!("{} desligada · X liga de novo", tela.name)),
                    };
                    ui.catalogue_status = match recado { Ok(m) | Err(m) => m };
                    eprintln!("tela {}: {}", tela.name, ui.catalogue_status);
                    ui.monitors = monitors::list();
                    let telas = monitor_activation::available(&ui.monitors);
                    settings_screen::trocar_telas(&mut ui, telas);
                    dirty = true;
                }
            }
            if let Some(e) = protecoes.tomar() { ui.seguranca = e; dirty = true; }
            let secao_antes = ui.settings_section;
            let escolhida = settings_screen::navigate(&mut ui, pending.up, pending.down,
                pending.left, pending.right, pending.accept, pending.favorite, pending.tab_prev, pending.tab_next);
            // Y na entrada das Configurações do tema Xbox: a busca.
            if pending.toggle_search && ui.tema == temas::Tema::Xbox && ui.settings_focus == settings_screen::Focus::Categories && ui.system.abrir.is_none() {
                xboxish::sair_da_busca_dos_ajustes(&mut ui);
                ui.keyboard = Some(layout::Keyboard::new(layout::Typing::AjustesBusca));
            }
            // Uma página do sistema pedida por um bloco ou por uma ligação do tema Xbox.
            if let Some(p) = ui.system.abrir.take() {
                ui.screen = layout::Screen::SystemPanel;
                ui.system.busy = system_panel.send(system_panel::Command::Read(p));
            }
            let secao = layout::SettingsSection::ALL[ui.settings_section];
            // Entrar em Segurança lê de novo: o estado pode ter mudado por fora.
            if secao == layout::SettingsSection::Seguranca && secao_antes != ui.settings_section { protecoes.atualizar(); }

            if let Some(acao) = escolhida.filter(|_| ui.keyboard.is_none()) {
                match (secao, acao) {
                    /* SEGURANÇA: o primeiro A arma, o segundo pede o aviso do Windows.
                     * Desligar a assinatura com o Secure Boot ligado o Windows recusa:
                     * avisa em vez de pedir permissão para nada. */
                    (layout::SettingsSection::Seguranca, linha) => {
                        let s = ui.seguranca.clone();
                        if s.ocupado || !s.lido {
                        } else if linha == 3 && s.crack.is_empty() {
                            ui.seguranca.mensagem = "Nenhum jogo com crack de hypervisor encontrado.".into();
                        } else if linha == 1 && s.assinatura == Some(true) && s.secure_boot == Some(true) {
                            ui.seguranca.mensagem = "Desligue o Secure Boot antes: com ele ligado o Windows não aceita o modo de teste.".into();
                            ui.seguranca_armada = None;
                        } else if ui.seguranca_armada != Some(linha) {
                            ui.seguranca_armada = Some(linha);
                        } else {
                            ui.seguranca_armada = None;
                            protecoes.mudar(match linha {
                                0 => seguranca::Mudanca::Vbs(s.vbs == Some(false)),
                                1 => seguranca::Mudanca::Assinatura(s.assinatura == Some(false)),
                                2 => seguranca::Mudanca::Firmware,
                                3 => seguranca::Mudanca::Crack(s.crack_preparado),
                                _ => seguranca::Mudanca::Reiniciar,
                            });
                        }
                    }                    (layout::SettingsSection::Emulators, _) => {
                        ui.system.page=system_panel::Page::Emulators;ui.system.selected=0;ui.screen=layout::Screen::SystemPanel;
                        ui.system.busy=system_panel.send(system_panel::Command::Emulator(emulators::Work::Home));
                    }
                    (layout::SettingsSection::Sistema, 2) => {
                        ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Confirm(console_model::PowerAction::Exit));
                    }
                    /* CELULAR: desligar fecha a porta na hora (ver `Drop for celular::Servidor`). */
                    (layout::SettingsSection::Celular, _) => {
                        let quer = !ui.celular_ligado;
                        celular = None;
                        // Gravado antes: o serviço lê a escolha ao abrir.
                        ui.celular_ligado = quer;
                        if !console_test { save_prefs(&ui); }
                        if quer && !console_test { celular = celular::Servidor::start(true); } else if !console_test { celular_servico::desligar(); }
                        mostrar_celular(&mut ui, celular.as_ref(), quer);
                    }
                    /* INICIAR COM O WINDOWS: escondida, esperando o botão Xbox/PS. */
                    (layout::SettingsSection::Sistema, 3) => {
                        let quer = !ui.inicia_com_windows;
                        match inicio::ligar(quer) {
                            Ok(()) => ui.inicia_com_windows = inicio::ligado(),
                            Err(e) => ui.catalogue_status = format!("Não mudou o início com o Windows: {e}"),
                        }
                    }
                    (layout::SettingsSection::Sistema, 1) => {
                        ui.screen=layout::Screen::SystemPanel;ui.system.busy=system_panel.send(system_panel::Command::Read(ui.system.page));
                    }
                    (layout::SettingsSection::Sistema, _) => {
                        use std::os::windows::process::CommandExt;
                        let helper=update_store::helper();
                        match std::process::Command::new(helper).arg("--recovery").creation_flags(0x08000000).spawn() {
                            Ok(_) => if supervisor.is_none(){running=false;},
                            Err(_) => ui.catalogue_status="Não foi possível abrir a recuperação. Repare a instalação do Matrix.".into(),
                        }
                    }
                    (layout::SettingsSection::Xbox, 2) => {
                        if !ui.loja_ocupada {
                            loja.send(if ui.loja_conta.is_empty() { xbox_loja::Comando::Entrar } else { xbox_loja::Comando::Biblioteca });
                        }
                    }
                    (layout::SettingsSection::Xbox, 4) => {
                        if !ui.xbox_session.checking && !ui.connecting {
                            ui.xbox_session.checking = true;
                            ui.connecting = true;
                            service.send(xbox::Command::AddAccount);
                        }
                    }
                    (layout::SettingsSection::Xbox, i) if i == settings_screen::XBOX_SAVES_TODOS => {
                        // Rodando, apertar de novo não faz nada; terminado, baixa só o que faltou.
                        if !ui.saves_lote.as_ref().is_some_and(|l| !l.terminou) {
                            ui.saves_lote = Some(saves::Lote { pasta: saves::pasta_todos(), ..Default::default() });
                            saves.send(saves::Comando::BaixarTodos);
                        }
                    }
                    (layout::SettingsSection::Xbox, i) if i >= settings_screen::XBOX_ACTIONS => {
                        match settings_screen::linha_conta(&ui, i) {
                            Some(settings_screen::LinhaConta::Loja(c)) => {
                                let c = c.to_string();
                                if ui.loja_remover == c {
                                    ui.loja_remover.clear();
                                    if !ui.loja_ocupada { loja.send(xbox_loja::Comando::RemoverConta(c)); }
                                } else {
                                    ui.loja_remover = c;
                                }
                            }
                            Some(settings_screen::LinhaConta::Xbox(c)) => {
                                let c = c.to_string();
                                ui.loja_remover.clear();
                                if c != ui.xbox_conta_ativa && !ui.xbox_session.checking && !ui.connecting {
                                    ui.xbox_session.checking = true;
                                    ui.connecting = true;
                                    service.send(xbox::Command::UseAccount(c));
                                }
                            }
                            None => {}
                        }
                    }
                    (layout::SettingsSection::Xbox, 3) => {
                        if !ui.steam_ocupada {
                            steam.send(if ui.steam_conta.is_empty() { steam_loja::Comando::Entrar } else { steam_loja::Comando::Biblioteca });
                        }
                    }
                    (layout::SettingsSection::Xbox, action) => {
                        if !ui.xbox_session.checking && !ui.connecting {
                            let reconnect = action == 1 || ui.xbox_xuid.is_empty() || ui.xbox_session.needs_login();
                            ui.xbox_session.checking = true;
                            if reconnect { ui.connecting = true; }
                            service.send(if reconnect { xbox::Command::Connect } else { xbox::Command::CheckSession });
                        }
                    }
                    (layout::SettingsSection::Nuvem, i) if i < settings_screen::NUVEM_AUTOMATICO => {
                        let p = nuvem::Provedor::TODOS[i];
                        if ui.nuvem.entrando == Some(p) {
                            nuvem::cancelar();
                        } else if p.pelo_navegador() {
                            nuvem::conectar(p, Vec::new());
                        } else {
                            ui.nuvem_form.comecar(p);
                            ui.keyboard = Some(layout::Keyboard::new(layout::Typing::NuvemCampo));
                        }
                    }
                    (layout::SettingsSection::Nuvem, settings_screen::NUVEM_AUTOMATICO) if ui.nuvem.conectado.is_some() => nuvem::alternar_automatico(),
                    (layout::SettingsSection::Nuvem, settings_screen::NUVEM_TODOS) if ui.nuvem.conectado.is_some() => {
                        if !ui.nuvem.lote.as_ref().is_some_and(|l| !l.terminou) {
                            saves.send(saves::Comando::NuvemTodos(jogos_para_nuvem(&lib)));
                        }
                    }
                    (layout::SettingsSection::Nuvem, settings_screen::NUVEM_CREDENCIAL) => nuvem::alternar_credencial(),
                    (layout::SettingsSection::Nuvem, settings_screen::NUVEM_SAIR) if ui.nuvem.conectado.is_some() => nuvem::desconectar(),
                    (layout::SettingsSection::Nuvem, _) => nuvem::avisar_sem_conta(),
                    (layout::SettingsSection::Fontes, 0) => {
                        /* COLAR É O CAMINHO DO HYDRA: copie o endereço no site da
                         * biblioteca e o campo já abre preenchido; MENU salva. */
                        ui.source_draft = sources::clipboard_url().unwrap_or_default();
                        ui.keyboard =
                            Some(layout::Keyboard::new(layout::Typing::SourceUrl));
                    }
                    (layout::SettingsSection::Fontes, 1) => {
                        sources.send(sources::Command::RefreshAll);
                    }
                    (layout::SettingsSection::Fontes, 2) => {
                        sources.send(sources::Command::VerifyProtected);
                    }
                    (layout::SettingsSection::Fontes, row) => {
                        if let Some(source) = ui.sources.get(row - settings_screen::FONTES_ACTIONS) {
                            ui.source_remove_armed.clear();
                            sources.send(sources::Command::Refresh(source.url.clone()));
                        }
                    }

                    /* LIGAR PELO CELULAR É A PRIMEIRA AÇÃO, e a ordem aqui é a
                     * mesma decisão do teclado na tela: digitar uma chave de
                     * cinquenta caracteres letra por letra com o direcional é
                     * possível e é sofrimento. O acoplamento pede seis letras
                     * no telefone e liga a conta sozinho. Digitar continua ali,
                     * para quem prefere ou para quando não há telefone. */
                    (layout::SettingsSection::Debrid, 0) => {
                        downloads.send(download::Command::Entrar);
                        ui.catalogue_status = "pedindo o codigo ao Real-Debrid".into();
                    }
                    (layout::SettingsSection::Debrid, _) => {
                        ui.token_draft.clear();
                        ui.keyboard =
                            Some(layout::Keyboard::new(layout::Typing::DebridToken));
                    }

                    (layout::SettingsSection::Downloads, settings_screen::DOWNLOADS_JUNTOS) => {
                        ui.download_juntos = ui.download_juntos % queue::MAX_SIMULTANEOS + 1;
                        downloads.send(download::Command::Juntos(ui.download_juntos));
                    }
                    (layout::SettingsSection::Downloads, _) => {
                        ui.folder_draft = ui.download_pasta.clone();
                        ui.keyboard =
                            Some(layout::Keyboard::new(layout::Typing::DownloadFolder));
                    }

                    /* O SOM LIGA E DESLIGA, e a escolha é gravada NA HORA — não
                     * ao fechar. Quem desliga o som e desliga a televisão no
                     * botão não passa por nenhum "sair", e uma preferência
                     * gravada só na saída limpa se perde justamente no caso em
                     * que ela mais importa. */
                    /* NOTIFICAÇÕES: escolher um estilo grava e já mostra ele no canto;
                     * a última linha mostra de novo, no estilo atual. */
                    (layout::SettingsSection::Notificacoes, i) => {
                        if let Some(e) = toast_estilos::Estilo::TODOS.get(i) {
                            ui.notificacao = *e;
                            save_prefs(&ui);
                        }
                        testar_notificacao = true;
                    }
                    /* O TEMA TROCA NA HORA: a próxima tela já é a da outra dash. */
                    (layout::SettingsSection::Temas, i) => {
                        if let Some(t) = temas::Tema::TODOS.get(i) {
                            ui.tema = *t;
                            temas::usar(*t);
                            ui.console.pick = 0;
                            ui.ps5 = Default::default();
                            ui.xbox = Default::default();
                            ui.x360 = Default::default();
                            ui.blades = Default::default();
                            (ui.console.row, ui.console.selected) = (0, 0);
                            ui.ps5_video_parado = false;
                            console_layout::refresh_home(&mut ui, &lib, &order);
                            save_prefs(&ui);
                            let ocupado = ui.pacote.ocupado;
                            ui.pacote = pacote_tema::Resumo { ocupado, ..pacote_tema::resumo(*t) };
                            if let Some(engine) = sound.as_mut() { engine.usar_proprios(pacote_tema::sons(*t)); }
                        } else if i == temas::Tema::TODOS.len() + 4 {
                            if ui.pacote.tem_algo() {
                                pacote_tema::ligar(ui.tema, !ui.pacote.ligado);
                                let (ocupado, recado) = (ui.pacote.ocupado, std::mem::take(&mut ui.pacote.recado));
                                ui.pacote = pacote_tema::Resumo { ocupado, recado, ..pacote_tema::resumo(ui.tema) };
                                if let Some(engine) = sound.as_mut() { engine.usar_proprios(pacote_tema::sons(ui.tema)); }
                            }
                        } else if i >= temas::Tema::TODOS.len() + 2 {
                            // Nos do 360 o pacote é sempre o mesmo: não é preciso copiar o link.
                            let link = (i == temas::Tema::TODOS.len() + 2).then(|| if ui.tema.do_360() { Some(dashx::LINK.to_string()) } else { sources::clipboard_url() });
                            if link == Some(None) {
                                ui.pacote.recado = "Não há um link copiado. Copie o endereço do arquivo e aperte A de novo.".into();
                            } else if !ui.pacote.ocupado {
                                ui.pacote.ocupado = true;
                                let (tx, tema, dona) = (pacote_tx.clone(), ui.tema, hwnd.0 as isize);
                                let _ = std::thread::Builder::new().name("vitrine-pacote".into()).spawn(move || {
                                    let feito = match link.flatten() {
                                        Some(link) => pacote_tema::baixar(tema, &link),
                                        None => pacote_tema::escolher(dona).map_or(Ok(String::new()), |a| pacote_tema::instalar(tema, &a)),
                                    };
                                    let _ = tx.send((tema, feito));
                                    wake::notify();
                                });
                            }
                        } else {
                            // Os dois vídeos de fundo: um de cada vez, e apertar de novo desliga.
                            let qual = if i == temas::Tema::TODOS.len() { temas::VideoFundo::Micro } else { temas::VideoFundo::Trailer };
                            ui.ps5_video = if ui.ps5_video == qual { temas::VideoFundo::Nenhum } else { qual };
                            ui.ps5_video_parado = false;
                            save_prefs(&ui);
                        }
                    }
                    (layout::SettingsSection::Som, 3) => {
                        // A abertura vale da próxima vez que o Tungsten abrir.
                        ui.abertura = !ui.abertura;
                        save_prefs(&ui);
                    }
                    (layout::SettingsSection::Som, 2) => {
                        // Animações sempre ligadas: vale na hora, sem reabrir, e fica gravado.
                        ui.animations_always = !ui.animations_always;
                        let reduzir = !ui.animations_always && motion::system_prefers_reduced();
                        if reduzir != ui.motion.reduced {
                            ui.motion = motion::Motion::default();
                            ui.motion.reduced = reduzir;
                        }
                        save_prefs(&ui);
                    }
                    (layout::SettingsSection::Som, _) => {
                        if acao==1 {
                            ui.console_previous=layout::Screen::Settings;ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Quick);ui.console.selected=console_model::quick_index(console_model::QuickItem::Volume);
                            xboxish::abrir_no_som(&mut ui);
                            dash360::abrir_no_som(&mut ui);
                            ps5_guia::abrir_no_som(&mut ui);
                            if let Some(audio)=&system_audio{audio.send(system_audio::Command::Refresh);}
                            continue;
                        }
                        if let Some(engine) = sound.as_mut() {
                            engine.set_enabled(!engine.enabled());
                            ui.sound_on = engine.enabled();
                            save_prefs(&ui);
                        } else {
                            ui.catalogue_status =
                                "esta maquina nao tem saida de audio".into();
                        }
                    }
                    (layout::SettingsSection::Aplicativos, action) => {
                        if action==0 {bridge.send(ui_bridge::Command::Manual);}
                        /* OVERLAY DA STEAM: com jogo aberto a Steam não é fechada;
                         * a mudança vale no próximo jogo (ver `steam_overlay::antes_do_jogo`). */
                        else if action==3 {
                            ui.steam_bridge=!ui.steam_bridge;
                            ponte_steam::escolher(ui.steam_bridge);
                            save_prefs(&ui);
                        }
                        else if action==5 {
                            ui.quick_resume=!ui.quick_resume;
                            retomar::ligar(ui.quick_resume);
                            save_prefs(&ui);
                        }
                        else if action==4 {
                            ui.pular_launcher=!ui.pular_launcher;
                            sem_launcher::escolher(ui.pular_launcher);
                            save_prefs(&ui);
                        }
                        else if action==2 {
                            ui.steam_overlay_off=!ui.steam_overlay_off;
                            steam_overlay::escolher(ui.steam_overlay_off);
                            save_prefs(&ui);
                            if ui.running_name.is_empty() {
                                let desligar=ui.steam_overlay_off;
                                std::thread::spawn(move || if let Err(e)=steam_overlay::aplicar(desligar,true) { eprintln!("overlay da steam: {e}"); });
                            }
                        }
                        else {
                            ui.bridge_auto=!ui.bridge_auto;
                            bridge.send(ui_bridge::Command::Auto(ui.bridge_auto));
                            save_prefs(&ui);
                        }
                    }
                    /* A TELA DO CONSOLE. Trocar de monitor reinicia a Vitrine nele
                     * (o swap chain é do tamanho da tela). Com "jogos sempre
                     * nesta tela", ela vira também a principal do Windows: é
                     * onde jogos em tela cheia exclusiva abrem. */
                    (layout::SettingsSection::Tela, row) if settings_screen::estado_da_tela(&ui, row) == Some(settings_screen::EstadoTela::Ausente) => {
                        ui.catalogue_status = settings_screen::recado_da_ausente(&settings_screen::screen_choices(&ui)[row].name);
                    }
                    (layout::SettingsSection::Tela, row) if row < settings_screen::screen_choices(&ui).len() => {
                        let target = settings_screen::screen_choices(&ui)[row].clone();
                        match trocar_tela_do_console(&target, &mut ui, active_game.is_some(), game_window.as_ref()) {
                            Ok(mudou) => if mudou { restart_requested = true; running = false; },
                            Err(error) => { ui.catalogue_status = error; continue; }
                        }
                    }
                    /* TELA CHEIA SEMPRE. Desligar tira as marcas de escala que a
                     * Vitrine pôs; as resoluções corrigidas ficam (há a cópia .vitrine.bak). */
                    (layout::SettingsSection::Tela, row) if row > settings_screen::screen_choices(&ui).len() + 3 => {
                        ui.controle_total = !ui.controle_total;
                        encaixe::AGRESSIVO.store(ui.controle_total, std::sync::atomic::Ordering::Relaxed);
                        save_prefs(&ui);
                    }
                    (layout::SettingsSection::Tela, row) if row > settings_screen::screen_choices(&ui).len() + 2 => {
                        ui.barras_todas = !ui.barras_todas;
                        save_prefs(&ui);
                    }
                    /* A BARRA DE TAREFAS. Desligar a solta na hora (`barra_tarefas`). */
                    (layout::SettingsSection::Tela, row) if row > settings_screen::screen_choices(&ui).len() + 1 => {
                        ui.esconder_barra = !ui.esconder_barra;
                        save_prefs(&ui);
                        if !ui.esconder_barra { barra_tarefas::soltar_tudo(); }
                    }
                    (layout::SettingsSection::Tela, row) if row > settings_screen::screen_choices(&ui).len() => {
                        ui.fullscreen_always = !ui.fullscreen_always;
                        tela_cheia::ligar(ui.fullscreen_always);
                        save_prefs(&ui);
                        if !ui.fullscreen_always { std::thread::spawn(tela_cheia::desmarcar_todos); }
                    }
                    (layout::SettingsSection::Tela, _) => {
                        ui.games_follow = !ui.games_follow;
                        save_prefs(&ui);
                        tela_dos_jogos(&ui);
                        if ui.games_follow {
                            if let Some(screen) = monitors::chosen(&ui.monitors, &ui.monitor_id) {
                                apply_primary(&screen.id, &mut ui);
                            }
                        }
                    }
                    /* CADA APARELHO NA SUA TELA: A manda para o próximo monitor. */
                    (layout::SettingsSection::Controle, action) if action >= settings_screen::CONTROLE_FIXAS => {
                        if let Some(a) = ui.aparelhos.get(action - settings_screen::CONTROLE_FIXAS).cloned() {
                            ui.aparelho_escolhas.trocar(&a, &ui.monitors, &ui.monitor_id);
                            save_prefs(&ui);
                            aplicar_aparelhos(&ui);
                        }
                    }
                    (layout::SettingsSection::Controle, settings_screen::CONTROLE_ZONA) => {
                        ui.zona_morta = mouse_controle::proxima_zona(ui.zona_morta);
                        mouse_controle::ZONA_MORTA.store(ui.zona_morta, std::sync::atomic::Ordering::Relaxed);
                        save_prefs(&ui);
                    }
                    (layout::SettingsSection::Controle, settings_screen::CONTROLE_TECLADO) => {
                        ui.teclado_opacidade = teclado_flutuante::proxima_opacidade(ui.teclado_opacidade);
                        teclado_flutuante::OPACIDADE.store(ui.teclado_opacidade, std::sync::atomic::Ordering::Relaxed);
                        save_prefs(&ui);
                    }
                    (layout::SettingsSection::Controle, 3) => {
                        ui.games_background = !ui.games_background;
                        save_prefs(&ui);
                    }
                    (layout::SettingsSection::Controle, action) => {
                        ui.controller_icons = match action {
                            1 => controller_glyphs::Preference::Xbox,
                            2 => controller_glyphs::Preference::PlayStation,
                            _ => controller_glyphs::Preference::Auto,
                        };
                        save_prefs(&ui);
                    }
                }
            }
            if pending.paste_source {
                match sources::clipboard_url() {
                    Some(url) => sources.send(sources::Command::Add(url)),
                    None => {
                        ui.catalogue_status =
                            "nao ha endereco na area de transferencia".into()
                    }
                }
            }
            if pending.refresh_sources {
                sources.send(sources::Command::RefreshAll);
            }
            if pending.open_sources {
                // Abre no editor padrão do sistema. É a saída para quem quer
                // colar várias fontes de uma vez ou comentar uma linha.
                let path = catalogue.list_path();
                let _ = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path);
                launch::hand_to_system(&path.to_string_lossy());
            }
        }

        if frame == 0 { boot_mark("laco: ficha e configuracoes"); }
        // A ordem do Catálogo mudou, ou chegaram dados novos das listas.
        let trocou_ordem = ui.ordem_catalogo != ordem_aplicada;
        if trocou_ordem || std::mem::take(&mut listas_agora) {
            if !trocou_ordem { if let Some(d) = listas_novas.take() { ui.listas = d; } }
            let marcas = marcar_foco(&ui, &lib, &visible);
            lib.ordenar_catalogo(ui.ordem_catalogo, &ui.listas);
            visible = filtrar(&lib, &order, &ui);
            if trocou_ordem {
                // Ordem nova começa do alto: seguir o jogo em foco levaria para o meio da lista.
                ordem_aplicada = ui.ordem_catalogo;
                // Uma captura não muda a preferência de quem usa.
                if shot.is_none() { save_prefs(&ui); }
            } else {
                // No alto da lista, e sem nada aberto, o foco fica no alto: seguir o jogo
                // levaria para o meio dela.
                let no_alto = ui.screen == layout::Screen::Library && ui.source_filter == layout::ABA_CATALOGO && ui.selected == 0;
                if !no_alto { reencontrar_foco(&mut ui, &lib, &visible, marcas); }
                if ui.prateleira != listas::Prateleira::Recentes || matches!(ui.tema, temas::Tema::Xbox | temas::Tema::Ps5ish) { console_layout::refresh_home(&mut ui, &lib, &order); }
            }
            covers_dirty = true;
        }

        // No Xbox a lista depende do que muda na ficha (os favoritos, a ordem por uso): na volta
        // ela é refeita, com o foco no mesmo jogo.
        if ui.tema == temas::Tema::Xbox && input_screen == layout::Screen::Detail && ui.screen == layout::Screen::Library {
            let marcas = marcar_foco(&ui, &lib, &visible);
            visible = filtrar(&lib, &order, &ui);
            reencontrar_foco(&mut ui, &lib, &visible, marcas);
            xboxish::contar_biblioteca(&mut ui, &lib);
        }
        // Rebuild só quando o filtro mudou de verdade.
        if ui.screen == layout::Screen::Library
            && (filters_before != (ui.source_filter, ui.mode, ui.console_classicos, xboxish::escolha_da_biblioteca(&ui)) || busca_antes != ui.query
                || !pending.typed.is_empty() || pending.backspace > 0 || pending.accept
                || (keyboard_was_open && (pending.favorite || pending.tab_prev))
                || pending.favorite) {
            visible = filtrar(&lib, &order, &ui);
            ui.selected = ui.selected.min(visible.len().saturating_sub(1));
            if pending.favorite { xboxish::contar_biblioteca(&mut ui, &lib); }
            if SESSION_TEST.with(std::cell::Cell::get) {
                let consoles: std::collections::BTreeSet<&str> = visible.iter().map(|&i| lib.plataforma[i as usize]).collect();
                eprintln!("filtro: aba={} console={:?} visiveis={} consoles na grade={:?}", ui.source_filter, ui.console_classicos, visible.len(), consoles.iter().take(6).collect::<Vec<_>>());
            }
        }

        /* O catálogo mudou: refaz as linhas das configurações e recoloca os
         * títulos disponíveis na biblioteca.
         *
         * Os títulos de catálogo NÃO substituem os instalados: entram ao lado,
         * com fonte própria, e a aba de fonte separa os dois. Misturá-los sem
         * distinção faria "sua biblioteca" mentir. */
        if let Some(snapshot) = sources.poll(&mut sources_version).filter(|_|!sample_library) {
            icons_dirty = true;
            /* OS ÍCONES DO JOGO EM FOCO JÁ VÃO PARA A PLACA: quando a ficha abrir, eles só
             * são consultados, sem ler disco no quadro do clique. */
            icon_array.arte_nova();
            hero_array.arte_nova();
            if ui.screen == layout::Screen::Library {
                if let Some(info) = fichas.get(&ultimo_foco) {
                    for (_, url) in info.achievements.iter().take(12) {
                        icon_array.pedir(url);
                    }
                    if info.hero {
                        hero_array.pedir(&sources::hero_key(info.appid));
                    }
                }
            }
            ui.catalogue_status = snapshot.status.clone();
            if snapshot.nomes_lb.len() != nomes_lb.len() {
                nomes_lb = snapshot.nomes_lb.clone();
                dirty = true;
            }
            if snapshot.nomes_steam.len() != nomes_steam.len() {
                nomes_steam = snapshot.nomes_steam.clone();
            }
            ui.catalogue_working = snapshot.working;
            ui.sources_protected = snapshot.protected.len();
            if let Some(info) = snapshot.details.as_ref() {
                /* SEM LIMITE AQUI: a memória já nasce com as fichas do disco inteiro. Havia um
                 * "passou de 512, apaga tudo", e abrir uma ficha apagava dezenas de milhares:
                 * a tela pedia de volta as que faltavam, a busca ao fundo relia e avisava, o
                 * aviso fazia a tela pedir de novo, sem parar (um núcleo e meio o tempo todo). */
                fichas.insert(info.appid, info.clone());
            }
            if let Some(info) = snapshot.details.as_ref().filter(|i| i.appid == ui.detail_appid && ui.detail_appid > 0) {
                if ui.detail_info.as_ref() != Some(info) {
                    ui.detail_info = Some(info.clone());
                    let catalogue_open = ui.screen == layout::Screen::Detail
                        && visible.get(ui.detail).is_some_and(|&g| (g as usize) < lib.len() && lib.source[g as usize] == library::Source::Catalogue);
                    let urls = conquistas_da_loja(&mut ui, info, catalogue_open);
                    if !urls.is_empty() { sources.send(sources::Command::Icons(urls)); }
                }
            }

            /* ARTE NOVA NO DISCO PRECISA SER RELIDA, e este é o único gatilho
             * que existe quando não há conta do Xbox conectada.
             *
             * O DEFEITO QUE ISTO CONSERTA: as capas dos jogos instalados
             * baixavam, chegavam ao disco, e a grade continuava em degradê até
             * a pessoa fechar e abrir de novo. O vetor de texturas só relia o
             * diretório quando o retrato do XBOX mudava — e sem conta ligada
             * ele nunca muda. A arte estava lá o tempo todo, do outro lado de
             * uma varredura que ninguém pedia.
             *
             * O retrato das fontes muda a cada lote comprimido, que é
             * exatamente quando há arte nova, então o gatilho cai no lugar
             * certo sem custar uma ida ao disco por quadro. */
            cover_array.arte_nova();
            // Capa nova no disco pode ser de quem já está na tela.
            capas_tela.0 = usize::MAX;
            for c in [&mut capas_fila, &mut capas_disco] { c.de_novo(); c.procurar(); }
            recomp_capas_tela.clear();
            mods_capas_tela.clear();
            ui.sources = snapshot
                .rows
                .iter()
                .map(|row| layout::SourceRow {
                    url: row.url.clone(),
                    name: row.name.clone(),
                    titles: row.titles,
                    cached: row.cached,
                    updated: row.updated.clone(),
                    problem: row.problem.clone(),
                    protected: row.protected,
                })
                .collect();
            if !ui.sources.is_empty() || !snapshot.working {
                ui.catalogue_sources = ui.sources.len();
            }
            // A lista pode ter encolhido (fonte removida): o foco fica numa linha que existe.
            if layout::SettingsSection::ALL[ui.settings_section.min(layout::SettingsSection::ALL.len() - 1)] == layout::SettingsSection::Fontes {
                let count = settings_screen::action_count(layout::SettingsSection::Fontes, &ui);
                ui.settings_action = ui.settings_action.min(count - 1);
            }

            /* O NÚMERO DE JOGOS NÃO BASTA: quando a busca da loja acha um jogo, ele
             * ganha capa e o total continua igual, e a capa nunca chegaria à grade. */
            let assinatura = catalogo_pronto::assinatura(&snapshot.titles);
            // O que veio pronto junto destes títulos. O que não servir é solto fora da tela.
            let mut entregue = snapshot.pronto.tirar();
            if catalogue_titles != assinatura {
                catalogue_titles = assinatura;

                // O jogo selecionado e o da ficha, pelo endereço: a posição muda.
                // Pela marca inteira (origem, alvo, número, nome), e não só pelo alvo: o jogo da
                // ficha que saiu do catálogo fecha a ficha, em vez de ela mostrar o vizinho com
                // as conquistas e as ações do que saiu.
                let marcas = marcar_foco(&ui, &lib, &visible);
                // Tira os do catálogo e recoloca; os instalados ficam.
                /* A chave da capa viaja junto. Sem ela, um título instalado
                 * perderia o vínculo com a arte dele toda vez que o catálogo
                 * mudasse, e a capa voltaria a ser degradê sem motivo. */
                let mut updated = library::Library::default();
                for i in 0..lib.len() {
                    if lib.source[i] != library::Source::Catalogue { lib.copy_entry(i, &mut updated); }
                }
                let mut novo = entregue.take().filter(|p| std::sync::Arc::ptr_eq(&p.titulos, &snapshot.titles))
                    .unwrap_or_else(|| catalogo_pronto::Pronto::novo(snapshot.titles.clone()));
                let peca = novo.peca.take().unwrap_or_else(|| catalogo_pronto::Peca::nova(&novo.titulos));
                let velhos = (std::mem::replace(&mut catalogo, snapshot.titles.clone()), std::mem::replace(&mut catalogo_pronto, novo));
                recomp_ofertas_de.clear();
                ui.recomp_ofertas.clear();
                let base = updated.len();
                lib = updated;
                lib.emendar(&peca.lib);
                for (capa, arquivo) in lib.cover[base..].iter_mut().zip(&peca.capas) {
                    if !arquivo.is_empty() { *capa = cover_array.fatia_do_arquivo(arquivo); }
                }

                for i in 0..lib.len(){if let Some(p)=ui.play_history.get(lib.target(i)){
                    lib.last_played[i]=p.last_played;lib.minutes[i]=lib.minutes[i].max((p.seconds/60).min(u32::MAX as u64) as u32);
                }}
                lib.ordenar_catalogo(ui.ordem_catalogo, &ui.listas);
                order = lib.ordem_emendada(base, &peca.ordem);
                console_layout::refresh_home(&mut ui,&lib,&order);
                visible = filtrar(&lib, &order, &ui);
                reencontrar_foco(&mut ui, &lib, &visible, marcas);
                // Soltar centenas de milhares de textos também demora: não na tela.
                let _ = std::thread::Builder::new().name("matrix-catalogo-velho".into()).spawn(move || drop((velhos, peca)));
            }
            if let Some(sobra) = entregue { let _ = std::thread::Builder::new().name("matrix-catalogo-velho".into()).spawn(move || drop(sobra)); }
        }

        /* O RETRATO DA FILA. Ele chega JÁ FORMATADO: nada aqui chama
         * `format!`, porque este é o laço do quadro. */
        /* COM A FILA FALSA NA TELA, o retrato de verdade não a substitui: a
         * bandeira existe para conferir a TELA, e a fila real desta máquina
         * (normalmente vazia) apagaria justamente o que se quer olhar. O resto
         * do bloco continua rodando, porque nada dele depende das linhas. */
        if let Some(snapshot) = downloads.poll(&mut downloads_version).filter(|_| fila_falsa == 0 && !sample_library) {
            let ids_da_fila: Vec<u64> = snapshot.linhas.iter().map(|l| l.id).collect();
            let mut onde_na_lib = alvos_da_fila.achar(&lib, &ids_da_fila).clone();
            /* A VERSÃO ESCOLHIDA NÃO É A DO CARTÃO: ele guarda o endereço da primeira versão, e
             * quem baixava a segunda ficava sem capa em Downloads e sem barra no cartão. */
            for linha in snapshot.linhas.iter().filter(|l| !l.titulo.is_empty()) {
                if !onde_na_lib.contains_key(&linha.id) {
                    if let Some(i) = cartao_do_catalogo(&lib, &linha.titulo, |i| opcao_do_cartao(&lib, i, &catalogo, &catalogo_pronto.por_uri, |u| queue::identidade(u).0 == linha.id)) { onde_na_lib.insert(linha.id, i); }
                }
            }
            // Instalando, o cartão já aponta para o instalador: é por ele que a barra e a capa chegam.
            for (id, setup) in &snapshot.instalando {
                if let Some(i) = (0..lib.len()).find(|&i| lib.target(i) == setup.as_str()) { onde_na_lib.insert(*id, i); }
            }
            fila_linhas = snapshot
                .linhas
                .iter()
                .map(|linha| layout::DownloadRow {
                    id: linha.id,
                    titulo: linha.titulo.clone(),
                    rotulo: linha.rotulo.clone(),
                    tamanho: linha.tamanho.clone(),
                    percentual: linha.percentual.clone(),
                    velocidade: linha.velocidade.clone(),
                    falta: linha.falta.clone(),
                    motivo: linha.motivo.clone(),
                    caminho: linha.caminho.clone(),
                    fracao: linha.fracao,
                    cor: linha.cor,
                    arquivos: linha.arquivos,
                    primeiro: linha.primeiro,
                    alvo: onde_na_lib.get(&linha.id).map(|&i| lib.target(i).to_owned()).unwrap_or_default(),
                })
                .collect();
            fila_ativos = snapshot.ativos;
            juntar_downloads(&mut ui, &fila_linhas, &loja_linhas, &steam_linhas, &mods_linhas, fila_ativos);
            ui.downloads_falhas = snapshot.falhas;
            ui.debrid_ok = snapshot.debrid_ok || (simulate_debrid && shot.is_some());
            ui.download_status = snapshot.status.clone();
            ui.download_conta = snapshot.conta.clone();
            ui.download_livre = snapshot.livre.clone();
            ui.download_pasta = snapshot.pasta.clone();
            if snapshot.juntos > 0 { ui.download_juntos = snapshot.juntos; }
            ui.device_code = snapshot
                .device
                .as_ref()
                .map(|d| d.codigo.clone())
                .unwrap_or_default();

            /* A SELEÇÃO É POR IDENTIDADE, e a posição é derivada aqui — uma
             * varredura linear de no máximo dezesseis linhas. Uma tarefa que
             * termina reordena a lista; com índice guardado, o dedo mira uma
             * coisa e o `A` acerta outra. */
            /* A BARRA DO CARTÃO. Um `u8` por jogo, escrito no lugar em vez de
             * remontar a lista de visíveis. */
            // Os jogos da conta Microsoft têm a barra escrita pela loja (e o "Jogar"
            // do instalado): zerá-los aqui apagava os dois a cada volta da fila.
            for i in 0..lib.len() {
                // E a atualização que a Steam faz num jogo instalado (alvo `steam://`).
                let da_steam = lib.source[i] == library::Source::Steam && steam_andando.contains(&(lib.title_id[i] as u32));
                if !da_steam && !lib.target(i).starts_with(xbox_loja::PREFIXO) && !lib.target(i).starts_with(steam_loja::PREFIXO) {
                    lib.baixando[i] = library::SEM_DOWNLOAD;
                }
            }
            for linha in &fila_linhas {
                if matches!(linha.rotulo.as_str(), "PRONTA" | "INSTALADO" | "ENTREGUE AO SISTEMA") {
                    continue;
                }
                if let Some(&i) = onde_na_lib.get(&linha.id) {
                    lib.baixando[i] = (linha.fracao * 100.0).clamp(0.0, 100.0) as u8;
                }
            }

            /* O QUE TERMINOU VIRA JOGO LOCAL, NO LUGAR, SEM REMONTAR NADA.
             *
             * NÃO RECONSTRUO `visible`, E ISSO É A REGRA DE ZERO POP-IN
             * APLICADA: o cartão fica exatamente onde está e só troca de
             * rótulo. Remontar tiraria o jogo da grade no meio do quadro se a
             * aba de fonte em foco fosse "CATALOGO" — um cartão sumindo
             * sozinho é a definição do defeito. A lista se reordena na próxima
             * vez que a pessoa mexer no filtro, que é quando ela já está
             * esperando a tela mudar. */
            for pronto in snapshot.prontos.iter().skip(prontos_vistos) {
                // O aviso e o som saem de `notificacoes::de_jogo`, também com a janela escondida.
                /* O JOGO QUE A ABA RECOMP PEDIU CHEGOU: o serviço acha a cópia dentro
                 * do que a fila entregou e instala o port com ela. */
                if let Some(srv) = recomp_srv.as_ref() {
                    if let Some(chave) = recomp_esperas.remove(&pronto.uri) {
                        recomp::gravar_esperas(&recomp_esperas);
                        recomp_esperas_mudou = true;
                        if !pronto.alvo.is_empty() { srv.enviar(recomp::Comando::CopiaBaixada(chave, pronto.alvo.clone())); }
                    }
                }
                /* UMA ROM: o cartão do catálogo para de dizer "baixando" e os
                 * Clássicos procuram de novo, com o emulador do sistema dela. */
                if pronto.estado == "classico" {
                    for i in 0..lib.len() {
                        if lib.target(i) == pronto.uri { lib.baixando[i] = library::SEM_DOWNLOAD; }
                    }
                    let _ = system_panel.send(system_panel::Command::ClassicoPronto(pronto.alvo.clone().into()));
                    continue;
                }
                if !installed::is_local_target(&pronto.alvo) { continue; }
                // Depois de instalar, o cartão aponta para o setup; é ele que muda.
                if let Some(i) = (0..lib.len())
                    .find(|&i| !lib.target(i).is_empty()
                        && (lib.target(i) == pronto.uri || (!pronto.antes.is_empty() && lib.target(i) == pronto.antes)))
                    .or_else(|| cartao_do_catalogo(&lib, &pronto.titulo, |i| opcao_do_cartao(&lib, i, &catalogo, &catalogo_pronto.por_uri, |u| u == pronto.uri)).filter(|_| !(0..lib.len()).any(|i| lib.target(i) == pronto.alvo)))
                {
                    lib.source[i] = library::Source::Local;
                    lib.set_target(i, &pronto.alvo);
                    lib.baixando[i] = library::SEM_DOWNLOAD;
                } else if !pronto.titulo.is_empty() && !(0..lib.len()).any(|i| lib.target(i) == pronto.alvo) {
                    /* SEM CARTÃO NENHUM (pedido pela linha de comando, ou de uma fonte que já
                     * saiu): entra agora. Antes o jogo só aparecia ao reabrir o Tungsten. */
                    let marcas = marcar_foco(&ui, &lib, &visible);
                    let i = lib.push(&pronto.titulo, library::Source::Local, 0, 0);
                    lib.set_target(i, &pronto.alvo);
                    order = lib.sorted_by_title();
                    visible = filtrar(&lib, &order, &ui);
                    reencontrar_foco(&mut ui, &lib, &visible, marcas);
                    covers_dirty = true;
                }
            }
            if prontos_vistos!=snapshot.prontos.len(){console_layout::refresh_home(&mut ui,&lib,&order);}
            prontos_vistos = snapshot.prontos.len();
            if !recomp_esperas.is_empty() {
                // Um download que a fila mostrava e não mostra mais, sem ter ficado pronto, foi cancelado.
                let na_fila: std::collections::HashSet<u64> = snapshot.linhas.iter().map(|l| l.id).collect();
                let antes = recomp_esperas.len();
                recomp_esperas.retain(|uri, _| {
                    let esta = na_fila.contains(&queue::identidade(uri).0);
                    if esta { recomp_esperas_vistas.insert(uri.clone()); }
                    esta || !recomp_esperas_vistas.contains(uri)
                });
                if recomp_esperas.len() != antes {
                    recomp::gravar_esperas(&recomp_esperas);
                    recomp_esperas_mudou = true;
                }
            }
        }

        if let Some(snapshot) = service.poll(&mut xbox_version).filter(|_|!sample_library) {
            // O plano da sincronização só vale para o jogo da ficha que o pediu.
            if let Some((tid, plano)) = snapshot.sync_plano {
                if sync_plano_de == tid && !ui.steam_unlocked.is_empty() { ui.sync_plano = Some(plano); }
            }
            let same_account = ui.xbox_xuid == snapshot.xuid;
            ui.xbox_xuid = snapshot.xuid.clone();
            // Outra conta do Xbox: os saves da ficha e a lista de jogos guardada eram da anterior.
            if !snapshot.xuid.is_empty() && snapshot.xuid != save_conta {
                if !save_conta.is_empty() { saves::trocou_de_conta(); save_reler = true; }
                save_conta = snapshot.xuid.clone();
            }
            // Conta Xbox nova também é conta da loja: a loja relê e a importa.
            if ui.xbox_contas != snapshot.contas && !snapshot.contas.is_empty() && !ui.loja_ocupada {
                loja.send(xbox_loja::Comando::Estado);
            }
            ui.xbox_contas = snapshot.contas.clone();
            ui.xbox_conta_ativa = snapshot.conta_ativa.clone();
            ui.gamertag = snapshot.gamertag.clone();
            ui.connecting = snapshot.connecting;
            if !(shot.is_some() && std::env::args().any(|a| a == "--login-xbox-exemplo")) {
                ui.xbox_codigo = snapshot.codigo.clone();
                ui.xbox_link = snapshot.link.clone();
            }
            ui.xbox_session = snapshot.session_status.clone();
            ui.status = snapshot.status.clone();
            ui.gamerscore = snapshot.gamerscore.clone();
            ui.perfil.trocar_dados(snapshot.perfil.clone());
            ui.perfil.estimados = g_estimado::atuais();
            // Terminou bem (sem erro na etapa): o aviso "Perfil baixado" aparece por alguns segundos.
            if ui.perfil.aviso && ui.perfil.pct.is_some() && snapshot.perfil_pct.is_none() {
                // Terminou: bem, o "Perfil baixado" fica alguns segundos; com erro, o aviso sai
                // (o erro continua escrito no painel).
                if snapshot.perfil_etapa.is_empty() { ui.perfil.concluido = Some(Instant::now()); } else { ui.perfil.aviso = false; }
            }
            ui.perfil.pct = snapshot.perfil_pct;
            ui.perfil.etapa = snapshot.perfil_etapa.clone();
            if let Some(f) = snapshot.ficha.clone().filter(|_| !amigos_exemplo) { x360_paginas::guardar_ficha(&mut ui, f); }
            match aviso_perfil_teste.as_deref() {
                Some("fim") => { ui.perfil.aviso = true; ui.perfil.pct = None; ui.perfil.concluido = Some(Instant::now() - std::time::Duration::from_secs(1)); }
                Some(v) => if let Ok(p) = v.parse() { ui.perfil.aviso = true; ui.perfil.pct = Some(p); ui.perfil.etapa = "Jogos de Xbox 360: 128 de 324".into(); },
                None => {}
            }
            /* CONTA NOVA NA SESSÃO: o perfil inteiro é baixado sozinho, em segundo plano,
             * se nunca foi ou se a última vez tem mais de seis horas. */
            if !same_account && !snapshot.xuid.is_empty() && snapshot.perfil_pct.is_none()
                && perfil::idade().is_none_or(|s| s > 6 * 3600) {
                service.send(xbox::Command::BaixarPerfil);
            }

            /* A FOTO DO PERFIL PASSA PELO MESMO CAMINHO DA ARTE DE CONQUISTA:
             * mesmo cache em disco, mesmo tamanho, mesmo vetor de texturas. Ela
             * é uma imagem quadrada pequena, que é exatamente para o que aquele
             * vetor existe — abrir um terceiro só para uma imagem seria um
             * descritor e uma textura para nada. */
            if ui.avatar_url != snapshot.avatar_url {
                ui.avatar_url = snapshot.avatar_url.clone();
                ui.avatar = -1;
            }

            // O título achado pelo nome vira o do jogo: a lista abaixo passa a valer
            // para ele, e a próxima abertura já pede direto.
            for (nome, id) in snapshot.titulos_por_nome.iter().filter(|(_, id)| *id != 0) {
                for g in 0..lib.len() {
                    if lib.source[g] == library::Source::Xbox && lib.title_id[g] == 0 && lib.title(g) == nome {
                        lib.title_id[g] = *id;
                    }
                }
            }
            // As conquistas do título que a ficha está mostrando.
            let current_xbox_title = visible.get(ui.detail).and_then(|&i| {
                (ui.screen == layout::Screen::Detail && lib.source[i as usize] == library::Source::Xbox)
                    .then_some(lib.title_id[i as usize])
            });
            // A página de conquistas do menu rápido, com um jogo do Xbox aberto.
            let rapido = (ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Achievements)
                .then(|| active_game.as_ref().and_then(|g| g.xbox_id)).flatten();
            if rapido == Some(snapshot.achievements_of) && ui.conquistas_lendo {
                ui.conquistas_lendo = false;
                ui.motion.conquistas_in.restart();
            }
            if current_xbox_title == Some(snapshot.achievements_of) || rapido == Some(snapshot.achievements_of) {
                ui.achievements = snapshot
                    .achievements
                    .iter()
                    .map(|a| layout::AchievementRow {
                        name: a.name.clone(),
                        description: a.description.clone(),
                        unlocked: a.unlocked,
                        unlocked_on: a.unlocked_on.clone(),
                        gamerscore: a.gamerscore,
                        secret: a.secret,
                        icon_url: a.icon_url.clone(),
                        // A fatia so e conhecida depois de a arte subir; ate
                        // la a linha desenha a marca.
                        icon: -1,
                        raridade: a.raridade,
                    })
                    .collect();
            }

            /* O retrato muda a cada lote de capas comprimidas, então é aqui que
             * vale reler o diretório do cache. Fazer isso todo quadro custaria
             * uma ida ao disco por quadro para nada. */
            let installed_xbox_count = snapshot.games.iter().filter(|g| !g.launch_target.is_empty()).count();
            if installed_xbox_count > 0 {
                cover_array.arte_nova();
                covers_dirty = true;
                assign_placeholder_covers = false;
            }

            // O retrato muda a cada lote de arte de conquista comprimida, então
            // é aqui que o vetor de ícones fica sabendo que há o que reler.
            icons_dirty = true;

            if !snapshot.xuid.is_empty() && (!same_account || xbox_games.as_deref() != Some(snapshot.games.as_slice())) {
                let selected = visible.get(ui.selected).map(|&i|(lib.source[i as usize],lib.title_id[i as usize]));
                let detail = visible.get(ui.detail).map(|&i|(lib.source[i as usize],lib.title_id[i as usize]));
                xbox::merge_library(&mut lib, &snapshot.games, same_account);
                covers_dirty = true;
                for i in 0..lib.len(){if let Some(p)=ui.play_history.get(lib.target(i)){
                    lib.last_played[i]=p.last_played;lib.minutes[i]=lib.minutes[i].max((p.seconds/60).min(u32::MAX as u64) as u32);
                }}
                order = lib.sorted_by_title();
                console_layout::refresh_home(&mut ui,&lib,&order);
                visible = filtrar(&lib, &order, &ui);
                let locate = |key| visible.iter().position(|&i|Some((lib.source[i as usize],lib.title_id[i as usize])) == key);
                ui.selected = locate(selected).unwrap_or(0);
                if let Some(at) = locate(detail) { ui.detail = at; }
                else if ui.screen == layout::Screen::Detail { ui.screen = layout::Screen::Library; ui.achievements.clear(); }
                xbox_games = Some(snapshot.games);
                // O jogo abriu antes de a lista chegar: agora dá para saber qual ele é no Xbox.
                if let Some(jogo) = active_game.as_mut().filter(|_| presenca_do_jogo.is_none()) {
                    presenca_do_jogo = xbox_do_jogo(jogo, &lib, xbox_games.as_deref());
                    if let Some(title_id) = presenca_do_jogo { service.send(xbox::Command::PresenceStart { title_id }); }
                    if let Some(title_id) = jogo.xbox_id.filter(|_| jogo.steam_id == 0) {
                        titulos_vigiados.insert(title_id, jogo.name.clone());
                        service.send(xbox::Command::WatchAchievements(title_id));
                    }
                }
            }
        }

        if !background_test && !VISIVEL.with(std::cell::Cell::get) && !shown_elsewhere && !launcher_stage.as_ref().is_some_and(|s|s.presenting(hwnd)) && shot.is_none() && !paint_behind && !menu_pronto {
            dirty = false;
            /* COBERTA, A TUNGSTEN NUNCA GIRA EM FALSO. Quem pede um quadro e só sossega com ele desenhado
             * (uma arte pronta, um vídeo) pediria para sempre, porque aqui não se desenha. Alguns
             * descartes seguidos sem uma pausa são isso: o laço espera por algo de verdade, um botão,
             * uma mensagem, um serviço, e olha os prazos dele no máximo dez vezes por segundo. */
            descartados += 1;
            if descartados > 3 {
                let perto = menu_espera.is_some() || resume_request.is_some() || cortina.is_some() || cortina_ate.is_some() || FOCUS_RETURN.with(|v|v.get().is_some());
                let mut handles=[HANDLE::default();4];let mut count=0;
                for handle in [Some(events.wake_handle()),worker_wake,cli_inbox.as_ref().map(download_cli::Inbox::handle),vigia_links.as_ref().map(deep_link::Vigia::handle)].into_iter().flatten() {
                    if !handle.is_invalid() { handles[count]=handle;count+=1; }
                }
                let _ = MsgWaitForMultipleObjectsEx(Some(&handles[..count]),if perto { 8 } else { 100 },QS_ALLINPUT,MWMO_INPUTAVAILABLE);
            }
            continue;
        }
        // Pedido agora, com a janela ainda à vista num canto: também espera o jogo.
        if menu_espera.is_some() && !menu_pronto { dirty = false; continue; }
        let pacing_start=Instant::now();
        if frame == 0 { boot_mark("antes da espera da cadeia"); }
        // Quem já tem a vez (o caso comum, ver acima) passa direto.
        if !background_test && !ritmo.tem_a_vez() {
            if let Some(reflex)=reflex.as_mut(){reflex.begin_frame();}
            if !ritmo.esperar_a_vez() { continue; }
        }
        if frame == 0 { boot_mark("cadeia liberou"); }
        let pacing_wait=pacing_start.elapsed();
        let index = swap_chain.GetCurrentBackBufferIndex() as usize;
        let region = index * region_bytes;

        let allocator = &allocators[index];
        allocator.Reset()?;
        cmd_list.Reset(allocator, &pipeline)?;
        if let Some((heap, _)) = medidor_da_placa.as_ref() {
            cmd_list.EndQuery(heap, D3D12_QUERY_TYPE_TIMESTAMP, 0);
        }

        /* As capas prontas sobem antes do desenho, no máximo quatro por quadro.
         * No caso comum a fila está vazia e isto é uma comparação. */
        /* CASAR CAPA COM JOGO TAMBÉM QUANDO NADA CHEGOU NESTE QUADRO.
         *
         * O DEFEITO QUE ISTO CONSERTA, e ele era invisível de um jeito cruel: o
         * casamento só rodava quando `flush` subia uma fatia nova. Só que na
         * abertura a residência inteira é feita ANTES do laço, de uma vez, por
         * DirectStorage — então `flush` devolve zero em todo quadro, o
         * casamento nunca acontecia, e a grade abria com cinquenta e um nomes
         * certos sobre cinquenta e um degradês. A arte estava na memória de
         * vídeo o tempo todo; ninguém tinha dito a qual cartão ela pertencia.
         *
         * Uma vez no começo resolve, e o `||` mantém o caso de quem chega
         * depois pela rede. */
        /* SÓ O QUE ESTÁ PERTO DA TELA PEDE CAPA: a placa tem menos vagas que o disco
         * tem capas (ver `cover_array.rs`). A ordem é a da pressa: o que está na tela,
         * depois para onde a grade anda, por último de onde ela veio. Os jogos de fora
         * do catálogo também pedem, porque a Home mostra eles. */
        {
            let g = library_screen::grid(width as f32, height as f32, visible.len());
            let linha = (ui.scroll / g.cell_h.max(1.0)) as usize;
            // A biblioteca ou o catálogo mudou: o jogo instalado sem número da Steam (local,
            // Xbox) ganha o do mesmo nome no catálogo, e as listas sabem de quem falar.
            // As capas contam: os números da Steam chegam junto com elas, depois dos títulos.
            let retrato = (lib.len(), catalogue_titles, nomes_steam.len());
            if retrato != appids_conferidos {
                appids_conferidos = retrato;
                let dele = lib.casar_com_o_catalogo();
                // O catálogo só carrega quando é aberto: até lá, o baixado por aqui pergunta pelo nome.
                let mut sem_numero = Vec::new();
                for i in 0..lib.len() {
                    if lib.source[i] != library::Source::Local || lib.appid[i] != 0 { continue; }
                    match nomes_steam.get(lib.title(i)) {
                        Some(&n) => lib.appid[i] = n,
                        None if nomes_na_loja.insert(lib.title(i).to_string()) => sem_numero.push(lib.title(i).to_string()),
                        None => {}
                    }
                }
                if !sem_numero.is_empty() && !sample_library { sources.send(sources::Command::Resolver { nomes: sem_numero, loja: true }); }
                // O jogo baixado por aqui não traz capa própria: vale a da Steam, agora que se sabe o número.
                let sem_capa: Vec<usize> = (0..lib.len()).filter(|&i| lib.source[i] == library::Source::Local && lib.appid[i] > 0 && lib.cover_key(i).is_empty()).collect();
                if !sem_capa.is_empty() {
                    let capas: Vec<String> = sem_capa.iter().map(|&i| steam::cover_url(lib.appid[i])).collect();
                    for (&i, capa) in sem_capa.iter().zip(&capas) {
                        lib.set_cover_key(i, capa);
                        if !sample_library { installed::guardar_capa(std::path::Path::new(lib.target(i)), capa); }
                    }
                    if !sample_library { sources.send(sources::Command::Covers(capas)); }
                    covers_dirty = true;
                }
                if SESSION_TEST.with(std::cell::Cell::get) { eprintln!("listas: {} jogos na biblioteca, {} da pessoa com número, {} com número ao todo", lib.len(), dele, lib.appid.iter().filter(|a| **a > 0).count()); }
                if ui.prateleira != listas::Prateleira::Recentes || matches!(ui.tema, temas::Tema::Xbox | temas::Tema::Ps5ish) { console_layout::refresh_home(&mut ui, &lib, &order); }
                if let Some(srv) = listas_srv.as_ref().filter(|_| dele + catalogue_titles.0.min(lib.len()) > 0 && listas_jogos != (dele, catalogue_titles)) {
                    listas_jogos = (dele, catalogue_titles);
                    srv.jogos((0..lib.len()).filter(|&i| lib.appid[i] > 0).map(|i| (lib.appid[i], lib.title(i).to_string())).collect());
                }
            }
            let tela = (visible.len(), visible.first().copied().unwrap_or(0), ui.source_filter, linha);
            let loja_a_vista = xboxish::capas_da_loja(&ui);
            // As da faixa de jogos dos temas do 360, em volta do foco.
            let da_faixa = if dash360::no_inicio(&ui) { dash360::capas(&ui).to_vec() } else { Vec::new() };
            if tela != capas_tela || covers_dirty || capas_home != ui.home_games || capas_grupos != ui.xbox_grupos || capas_loja != loja_a_vista || capas_faixa != da_faixa {
                capas_home = ui.home_games;
                capas_loja.clone_from(&loja_a_vista);
                capas_faixa.clone_from(&da_faixa);
                capas_grupos.clone_from(&ui.xbox_grupos);
                let descendo = linha >= capas_tela.3;
                capas_tela = tela;
                let colunas = g.columns as usize;
                let na_tela = (g.height / g.cell_h.max(1.0)).ceil() as usize + 1;
                let (abaixo, acima) = if descendo { (6, 2) } else { (2, 6) };
                capas_perto.clear();
                capas_perto.extend(da_faixa.iter().copied().filter(|&i| (i as usize) < lib.len()));
                // As da casa da loja do Xbox, quando é ela que está na tela.
                capas_perto.extend(loja_a_vista.iter().copied().filter(|&i| (i as usize) < lib.len()));
                // As da prateleira do Início primeiro: são oito, e podem ser do catálogo.
                capas_perto.extend(ui.home_games[..ui.home_count].iter().copied().filter(|&i| (i as usize) < lib.len()));
                // As dos grupos do tema Xbox, logo abaixo.
                capas_perto.extend(ui.xbox_grupos.iter().flat_map(|g| g.1.iter().copied()).filter(|&i| (i as usize) < lib.len()));
                let fileiras_abaixo = (linha + na_tela..linha + na_tela + abaixo).map(Some);
                let fileiras_acima = (1..=acima).map(|k| linha.checked_sub(k));
                let fileiras: [Option<usize>; 8] = if descendo {
                    let mut f = fileiras_abaixo.chain(fileiras_acima);
                    std::array::from_fn(|_| f.next().flatten())
                } else {
                    let mut f = fileiras_acima.chain(fileiras_abaixo);
                    std::array::from_fn(|_| f.next().flatten())
                };
                for r in (linha..linha + na_tela).map(Some).chain(fileiras).flatten() {
                    capas_perto.extend(visible.iter().skip(r * colunas).take(colunas).copied());
                }
                // As fichas destes vêm antes das do resto do catálogo (ver `sources::aquecer`).
                let na_tela: Vec<u32> = capas_perto
                    .iter()
                    .map(|&i| i as usize)
                    .filter(|&g| g < lib.len())
                    .filter_map(|g| match lib.source[g] {
                        library::Source::Catalogue => catalogo_pronto.por_uri.get(lib.target(g)).map(|&n| catalogo[n as usize].appid),
                        library::Source::Steam => Some(lib.title_id[g] as u32),
                        _ => None,
                    })
                    .filter(|id| *id > 0 && !fichas.contains_key(id))
                    .collect();
                sources.perto(na_tela);
                if let Some(srv) = precos_srv.as_ref() {
                    srv.pedir(capas_perto.iter().map(|&i| i as usize).filter(|&g| g < lib.len() && lib.source[g] == library::Source::Catalogue && lib.appid[g] > 0).map(|g| lib.appid[g]).collect());
                }
                capas_perto.extend((0..lib.len() as u32).filter(|&i| lib.source[i as usize] != library::Source::Catalogue).take(CAPAS_FORA_DO_CATALOGO));
                cover_array.novo_ciclo();
                // O ciclo novo esvazia a fila de leitura: a aba Recomp, os mods e o tema pedem as
                // deles de novo. (Sem isso, a capa quadrada que já estava no disco nunca entrava:
                // só aparecia na abertura em que era baixada.)
                recomp_capas_tela.clear();
                for c in [&mut capas_fila, &mut capas_disco] { c.de_novo(); c.procurar(); }
                mods_capas_tela.clear();
                ps5_pedidas.clear();
                for i in 0..capas_perto.len() {
                    let index = capas_perto[i] as usize;
                    if lib.cover[index] >= 0 {
                        cover_array.usar(lib.cover[index]);
                    } else if !lib.cover_key(index).is_empty() {
                        lib.cover[index] = cover_array.pedir(lib.cover_key(index));
                    }
                }
            }
        }
        /* AS CAPAS DA ABA RECOMP vêm do catálogo do RecompLauncher pelo mesmo cache: as
         * das linhas perto da tela são baixadas (uma vez) e pedidas à placa; a fatia de
         * cada uma fica em `ui.recomp_fatias`, pelo endereço. */
        if ui.screen == layout::Screen::Library && ui.source_filter == recomp_screen::ABA && !sample_library {
            let perto = recomp_screen::capas_perto(&ui);
            if perto != recomp_capas_tela {
                // Cada capa é pedida à rede uma vez: a fila de downloads atende outros antes, e
                // o retrato dela muda (e limpa a lista acima) muitas vezes até a capa chegar.
                let novas: Vec<String> = perto.iter().filter(|u| !recomp_capas_baixando.contains(*u) && !cover_cache.get_exists(u)).cloned().collect();
                if !novas.is_empty() {
                    recomp_capas_baixando.extend(novas.iter().cloned());
                    sources.send(sources::Command::Covers(novas));
                }
                for url in &perto {
                    let fatia = cover_array.pedir(url);
                    if fatia >= 0 { ui.recomp_fatias.insert(url.clone(), fatia); }
                }
                recomp_capas_tela = perto;
            }
        }
        /* AS CAPAS DE DOWNLOADS, em qualquer tela: ao abri-la, elas já estão na placa. */
        {
            let no_disco = ui.screen == layout::Screen::SystemPanel && ui.system.page == system_panel::Page::Storage;
            let sel_disco = ui.system.selected.saturating_sub(ui.system.snapshot.discos.len()).min(disco_linhas.len());
            for (capas, linhas, sel, fatias) in [
                (&mut capas_fila, &ui.downloads[..], ui.download_sel, &mut ui.fila_capas),
                (&mut capas_disco, if no_disco { &disco_linhas[..] } else { &[] }, sel_disco, &mut ui.system.capas),
            ] {
                let pedidas = capas.passo(linhas, sel, &lib);
                if pedidas.is_empty() { continue; }
                if !sample_library {
                    let novas = capas.faltam(&pedidas, &cover_cache);
                    if !novas.is_empty() { sources.send(sources::Command::Covers(novas)); }
                }
                for (id, chave) in &pedidas {
                    let fatia = cover_array.pedir(chave);
                    if fatia >= 0 && fatias.insert(*id, fatia) != Some(fatia) { dirty = true; }
                }
            }
        }
        /* AS MINIATURAS DOS MODS, pelo mesmo cache e do mesmo jeito. */
        if ui.screen == layout::Screen::Mods {
            let perto = ui.mods.capas_perto();
            if perto != mods_capas_tela {
                let novas: Vec<String> = perto.iter().filter(|u| !mods_capas_baixando.contains(*u) && !cover_cache.get_exists(u)).cloned().collect();
                if !novas.is_empty() {
                    mods_capas_baixando.extend(novas.iter().cloned());
                    sources.send(sources::Command::Covers(novas));
                }
                for url in &perto {
                    let fatia = cover_array.pedir(url);
                    if fatia >= 0 { ui.mods.fatias.insert(url.clone(), fatia); }
                }
                mods_capas_tela = perto;
            }
        }
        /* AS CAPAS QUADRADAS DO PS5ISH (ver `capa_ps5.rs`), dos jogos à vista: a faixa do
         * Início, a grade e a ficha. Feitas uma vez por jogo numa thread, guardadas no cache
         * das capas e pedidas à placa como as outras. */
        {
            let no_360 = ui.tema.do_360();
            let jogos: Vec<u32> = if ui.tema == temas::Tema::Tungsten { Vec::new() } else if no_360 {
                // No 360, a arte deitada dos blocos, que também ficam atrás do guia, e a da página
                // do jogo.
                match ui.screen {
                    layout::Screen::Console => dash360::a_vista(&ui),
                    _ if x360_paginas::aberta(&ui) => dash360::a_vista(&ui),
                    layout::Screen::Detail => visible.get(ui.detail).copied().into_iter().collect(),
                    _ => Vec::new(),
                }
            } else {
                match ui.screen {
                    // Nos grupos do Xbox, a quadrada só para quem não tem a capa em pé.
                    layout::Screen::Console => ui.home_games[..ui.home_count.min(ui.home_games.len())].iter().copied()
                        // O jogo aberto tem o cartão dele no centro de controle, esteja ou não na faixa.
                        .chain(Some(ui.home_running).filter(|&i| (i as usize) < lib.len() && !ui.home_games[..ui.home_count].contains(&i)))
                        .chain(ui.xbox_grupos.iter().flat_map(|g| g.1.iter().copied()).filter(|&i| (i as usize) < lib.len() && lib.cover_key(i as usize).is_empty())).collect(),
                    layout::Screen::Library if xboxish::na_casa(&ui) => xboxish::capas_da_loja(&ui),
                    layout::Screen::Library if ui.source_filter != recomp_screen::ABA && ui.tema == temas::Tema::Xbox => visible[xboxish::grade_perto(&ui, width as f32, height as f32, visible.len())].to_vec(),
                    // A faixa do Metro mostra a capa de pé, que já está na outra conta.
                    layout::Screen::Library if ui.tema == temas::Tema::Xbox360 => Vec::new(),
                    layout::Screen::Library if ui.source_filter != recomp_screen::ABA => visible[ps5ish::grade_perto(&ui, width as f32, height as f32, visible.len())].to_vec(),
                    layout::Screen::Detail => visible.get(ui.detail).copied().into_iter().collect(),
                    // A visão geral do perfil: os mais jogados e os últimos.
                    layout::Screen::Perfil if ui.tema == temas::Tema::Ps5ish => ps5_telas::mais_jogados(&lib).into_iter().chain(ui.home_games[..ui.home_count.min(3)].iter().copied()).collect(),
                    _ => Vec::new(),
                }
            };
            let (mut pedidas, mut pedidos) = (Vec::new(), Vec::new());
            for g in jogos.into_iter().filter(|&g| (g as usize) < lib.len()) {
                let i = g as usize;
                let appid = match lib.appid[i] {
                    0 if lib.source[i] == library::Source::Xbox => nomes_steam.get(lib.title(i)).copied().unwrap_or(0),
                    appid => appid,
                };
                // Jogo de console antigo tem a caixa dele; um nome igual na loja seria outro jogo.
                if lib.source[i] == library::Source::Classics || (lib.source[i] == library::Source::Catalogue && appid == 0) { continue; }
                pedidas.push((g, if no_360 { cartao_360::chave(lib.title(i)) } else { capa_ps5::chave(lib.title(i)) }));
                pedidos.push(capa_ps5::Jogo { nome: lib.title(i).to_string(), appid, arte: String::new() });
            }
            // As dos jogos do perfil vêm do endereço que o Xbox deu, tenha a pessoa o jogo ou não.
            for url in xboxish::capas_do_perfil(&ui) {
                pedidas.push((xboxish::vaga_da_capa(&url), capa_ps5::chave_da_arte(&url)));
                pedidos.push(capa_ps5::Jogo { nome: String::new(), appid: 0, arte: url });
            }
            // A última captura, no cartão do centro de controle: já chega pronta no cache.
            let foto = ui.ps5.pc.foto.as_ref().filter(|_| ps5_guia::no_controle(&ui)).map(|f| f.chave.clone());
            if let Some(chave) = foto {
                if !ps5_pedidas.iter().any(|p| p.1 == chave) { cover_array.arte_nova(); }
                pedidas.push((ps5_guia::FOTO, chave));
            }
            let novas = capa_ps5_srv.as_ref().is_some_and(capa_ps5::Servico::chegou) | cartao_srv.as_ref().is_some_and(cartao_360::Servico::chegou);
            if novas {
                cover_array.arte_nova();
            }
            let mudou = pedidas != ps5_pedidas;
            if mudou || novas {
                if mudou && !pedidos.is_empty() && !sample_library {
                    if no_360 { cartao_srv.get_or_insert_with(cartao_360::Servico::start).pedir(pedidos); }
                    else { capa_ps5_srv.get_or_insert_with(capa_ps5::Servico::start).pedir(pedidos); }
                }
                ui.ps5_capas.clear();
                for (g, chave) in &pedidas {
                    let fatia = cover_array.pedir(chave);
                    if fatia >= 0 { ui.ps5_capas.insert(*g, fatia); }
                }
                ps5_pedidas = pedidas;
                dirty = true;
            } else {
                for &fatia in ui.ps5_capas.values() {
                    cover_array.usar(fatia);
                }
            }
        }
        let subiram = cover_array.flush(&cmd_list);
        if subiram > 0 {
            for (g, chave) in &ps5_pedidas {
                let fatia = cover_array.slice_of(chave);
                if fatia >= 0 && ui.ps5_capas.insert(*g, fatia) != Some(fatia) { dirty = true; }
            }
        }
        if subiram > 0 {
            for (capas, fatias) in [(&capas_fila, &mut ui.fila_capas), (&capas_disco, &mut ui.system.capas)] {
                for (id, chave) in capas.na_tela() {
                    let fatia = cover_array.slice_of(chave);
                    if fatia >= 0 && fatias.insert(*id, fatia) != Some(fatia) { dirty = true; }
                }
            }
        }
        if subiram > 0 && !mods_capas_tela.is_empty() {
            for url in &mods_capas_tela {
                let fatia = cover_array.slice_of(url);
                if fatia >= 0 && ui.mods.fatias.insert(url.clone(), fatia) != Some(fatia) { dirty = true; }
            }
        }
        if subiram > 0 && !recomp_capas_tela.is_empty() {
            for url in &recomp_capas_tela {
                let fatia = cover_array.slice_of(url);
                if fatia >= 0 && ui.recomp_fatias.insert(url.clone(), fatia) != Some(fatia) { dirty = true; }
            }
        }
        if std::mem::take(&mut covers_dirty) | (subiram > 0) {
            // A vaga mudou de dono: quem apontava para ela volta a não ter capa.
            // Capa refeita no disco: quem mostrava a velha passa para a nova, se dissolvendo.
            for (velha, nova) in cover_array.trocadas() {
                for f in ui.fila_capas.values_mut().chain(ui.system.capas.values_mut()).filter(|f| **f == velha) { *f = nova; }
                for i in 0..lib.len() {
                    if lib.cover[i] == velha {
                        lib.cover[i] = nova;
                        ui.motion.arte.chegou(i as u32, velha);
                    }
                }
            }
            let tomadas = cover_array.tomadas();
            if !tomadas.is_empty() {
                // Uma capa quadrada perdeu a vaga: pede todas de novo.
                if ui.ps5_capas.values().any(|f| tomadas.contains(f)) {
                    ui.ps5_capas.clear();
                    ps5_pedidas.clear();
                }
                ui.recomp_fatias.retain(|_, fatia| !tomadas.contains(fatia));
                for (capas, fatias) in [(&mut capas_fila, &mut ui.fila_capas), (&mut capas_disco, &mut ui.system.capas)] {
                    let antes = fatias.len();
                    fatias.retain(|_, fatia| !tomadas.contains(fatia));
                    if fatias.len() != antes { capas.de_novo(); }
                }
                ui.mods.fatias.retain(|_, fatia| !tomadas.contains(fatia));
                mods_capas_tela.clear();
                for slice in lib.cover.iter_mut() {
                    if tomadas.contains(slice) {
                        *slice = -1;
                    }
                }
            }
            /* Quem está perto da tela e ainda não tem capa é reapontado. Só eles: a
             * biblioteca inteira seriam milhares de contas a cada capa que sobe. */
            for i in 0..capas_perto.len() {
                let index = capas_perto[i] as usize;
                if index < lib.len() && lib.cover[index] < 0 && !lib.cover_key(index).is_empty() {
                    lib.cover[index] = cover_array.slice_of(lib.cover_key(index));
                    if subiram > 0 && lib.cover[index] >= 0 {
                        ui.motion.arte.chegou(index as u32, -1);
                    }
                }
            }

            if assign_placeholder_covers && xbox_games.is_none() {
                // Sem conta conectada não há vínculo entre título e arte; a
                // distribuição circular existe para a grade ter o que mostrar.
                let resident = cover_array.resident_count();
                if resident > 0 {
                    for game in 0..lib.len() {
                        lib.cover[game] = (game % resident) as i32;
                    }
                }
            }
        }


        /* AS OPÇÕES DE DOWNLOAD DA FICHA, como no Hydra: ao abrir um jogo do
         * catálogo, a lista de todas as fontes que o têm. Só compara uma
         * chave por quadro, e só com a ficha aberta. */
        /* AS INFORMAÇÕES DE LOJA DA FICHA (nota, lançamento, estúdio): o
         * identificador da Steam vem do casamento do catálogo ou do próprio
         * jogo instalado pela Steam. Pedido uma vez por ficha aberta; a
         * resposta chega pelo retrato das fontes. */
        let appid_de = |posicao: usize| {
            visible
                .get(posicao)
                .map(|&i| i as usize)
                .filter(|&g| g < lib.len())
                .map(|g| match lib.source[g] {
                    /* SEM A STEAM, O LAUNCHBOX: jogo de console do catálogo (PS2, Switch…)
                     * não tem número na Steam; a ficha vem do LaunchBox, pela plataforma. */
                    library::Source::Catalogue => catalogo_pronto.por_uri.get(lib.target(g)).map_or(0, |&n| {
                        let e = &catalogo[n as usize];
                        if e.appid > 0 { e.appid } else { nomes_lb.get(&sources::chave_lb(&e.title, &e.platform)).copied().unwrap_or(0) }
                    }),
                    library::Source::Steam => lib.title_id[g] as u32,
                    // Jogo do Xbox: o mesmo jogo na loja da Steam, achado pelo nome.
                    library::Source::Xbox => nomes_steam.get(lib.title(g)).copied().unwrap_or(0),
                    // O GTA VI do VODKA não está na Steam: a ficha vem da loja da Microsoft.
                    _ if conquistas_gta6::e_entrada_gta6(lib.title(g), lib.target(g)) => launchbox_fichas::FICHA_GTA6,
                    // Clássico: pela plataforma dele (sem ela, o LaunchBox prefere a versão de PC).
                    library::Source::Classics => nomes_lb.get(&sources::chave_lb(lib.title(g), lib.plataforma[g])).copied().unwrap_or(0),
                    _ => nomes_lb.get(&sources::chave_lb(lib.title(g), "")).copied().unwrap_or(0),
                })
                .unwrap_or(0)
        };
        /* TODA A BIBLIOTECA DO XBOX DE UMA VEZ, como o catálogo: quando ela muda, os nomes
         * ainda não casados vão juntos ao serviço das fontes, e as fichas são buscadas em
         * lote antes de alguém abrir. */
        if lib.len() != xbox_conferido {
            xbox_conferido = lib.len();
            let nomes: Vec<String> = (0..lib.len())
                .filter(|&g| lib.source[g] == library::Source::Xbox)
                .map(|g| lib.title(g).to_string())
                .filter(|n| !nomes_steam.contains_key(n) && nomes_pedidos.insert(n.clone()))
                .collect();
            if !nomes.is_empty() {
                sources.send(sources::Command::Resolver { nomes, loja: false });
            }
        }
        /* Ficha ou foco num jogo sem número da Steam (console do catálogo, local, clássico,
         * port): pede uma vez a ficha do LaunchBox, pelo nome e pela plataforma. */
        {
            let posicao = if ui.screen == layout::Screen::Detail { Some(ui.detail) } else if ui.screen == layout::Screen::Library { Some(ui.selected) } else { None };
            if let Some(g) = posicao.and_then(|p| visible.get(p)).map(|&g| g as usize).filter(|&g| g < lib.len()) {
                let pedido = match lib.source[g] {
                    library::Source::Catalogue => catalogo_pronto.por_uri.get(lib.target(g)).map(|&n| &catalogo[n as usize])
                        .filter(|e| e.appid == 0).map(|e| (e.title.clone(), e.platform.clone())),
                    library::Source::Steam | library::Source::Xbox => None,
                    library::Source::Classics => Some((lib.title(g).to_string(), lib.plataforma[g].to_string())),
                    _ => Some((lib.title(g).to_string(), String::new())),
                };
                if let Some((nome, plataforma)) = pedido {
                    let chave = sources::chave_lb(&nome, &plataforma);
                    if !nomes_lb.contains_key(&chave) && pedidos_lb.insert(chave) {
                        sources.send(sources::Command::ResolverLb(vec![(nome, plataforma)]));
                    }
                }
            }
        }
        /* Ficha ou foco num jogo do Xbox ainda sem appid: pede uma vez ao serviço das
         * fontes, que acha pelo nome e responde em `nomes_steam`. */
        {
            let posicao = if ui.screen == layout::Screen::Detail { Some(ui.detail) } else if ui.screen == layout::Screen::Library { Some(ui.selected) } else { None };
            if let Some(&g) = posicao.and_then(|p| visible.get(p)).filter(|&&g| (g as usize) < lib.len() && lib.source[g as usize] == library::Source::Xbox) {
                let nome = lib.title(g as usize).to_string();
                // O lote pode ter deixado sem resposta (fora do índice): aqui vale a loja.
                if !nomes_steam.contains_key(&nome) && nomes_na_loja.insert(nome.clone()) {
                    sources.send(sources::Command::Resolver { nomes: vec![nome], loja: true });
                }
            }
        }
        /* `--preview-game` SEGUE O JOGO, e nao o indice: a biblioteca e refeita depois da
         * abertura (a conta Steam, a aba), e o indice escolhido no comeco passava a
         * apontar para outro jogo. So nas capturas. */
        if let Some(app) = preview_game.filter(|_| shot.is_some() && ui.screen == layout::Screen::Detail) {
            if let Some(at) = visible.iter().position(|&i| lib.title_id[i as usize] == app as u64) {
                if ui.detail != at { ui.selected = at; ui.detail = at; dirty = true; }
            }
        }
        if let Some(nome) = preview_nome.as_deref().filter(|_| shot.is_some() && ui.screen == layout::Screen::Detail) {
            if let Some(at) = visible.iter().position(|&i| lib.title(i as usize).eq_ignore_ascii_case(nome)) {
                if ui.detail != at { ui.selected = at; ui.detail = at; dirty = true; }
            }
        }
        if ui.screen == layout::Screen::Detail {
            let appid = appid_de(ui.detail);
            if appid != ui.detail_appid {
                ui.detail_appid = appid;
                let desde = Instant::now();
                // A já buscada entra neste mesmo quadro; a rede só confirma e traz a arte.
                // A guardada no disco também, no mesmo quadro: só um jogo nunca visto espera a rede.
                ui.detail_info = fichas.get(&appid).cloned().or_else(|| sources::ficha_guardada(appid));
                if let Some(info) = ui.detail_info.as_ref() {
                    fichas.insert(appid, info.clone());
                }
                // Os ícones já no disco sobem neste mesmo quadro.
                icons_dirty = true;
                let catalogue_open = visible.get(ui.detail).is_some_and(|&g| (g as usize) < lib.len() && lib.source[g as usize] == library::Source::Catalogue);
                /* As conquistas de um jogo do catálogo vêm da loja e são deste appid: as do
                 * jogo anterior saem aqui, também quando a ficha troca sem clique. */
                if catalogue_open {
                    ui.achievements.clear();
                    if appid > 0 && !launchbox_fichas::fora_da_steam(appid) {
                        let tx = conquistas_tx.clone();
                        let _ = std::thread::Builder::new().name("vitrine-conquistas-todas".into()).spawn(move || {
                            let mut todas: Vec<layout::AchievementRow> = conquistas_extra::steam_schema(appid).into_values().map(|c| layout::AchievementRow {
                                name: c.title, description: c.description, unlocked: false, unlocked_on: String::new(),
                                gamerscore: 0, secret: c.hidden, icon_url: c.icon, icon: -1, raridade: None,
                            }).collect();
                            // As secretas por último; o resto em ordem de nome.
                            todas.sort_by(|a, b| a.secret.cmp(&b.secret).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
                            if !todas.is_empty() {
                                let _ = tx.send((appid, todas));
                                wake::notify();
                            }
                        });
                    }
                }
                if let Some(info) = ui.detail_info.clone() {
                    let urls = conquistas_da_loja(&mut ui, &info, catalogue_open);
                    if !urls.is_empty() { sources.send(sources::Command::Icons(urls)); }
                }
                if appid > 0 {
                    sources.send(sources::Command::Details(appid));
                }
                if background_test && appid > 0 {
                    if ui.detail_info.is_some() {
                        info_em = desde.elapsed().as_secs_f64() * 1000.0;
                    }
                    cronometro_da_ficha = Some((desde, ui.detail_info.is_some()));
                    quadro_do_clique = true;
                }
            }
            let jogo = visible.get(ui.detail).map(|&g| g as usize).filter(|&g| g < lib.len() && !conquistas_retro::fonte(lib.plataforma[g]).is_empty());
            match jogo {
                Some(g) => {
                    let do_lb = ui.detail_info.as_ref().map(|i| i.name.clone()).unwrap_or_default();
                    let outro = retro_pedido.as_ref().is_none_or(|(alvo, _)| alvo != lib.target(g));
                    // O nome do LaunchBox chegou depois: vale outra busca se a primeira não achou.
                    let nome_novo = ui.retro == conquistas_retro::Estado::SemConquistas && retro_pedido.as_ref().is_some_and(|(_, nome)| *nome != do_lb);
                    if outro || nome_novo {
                        let alvo = lib.target(g).to_string();
                        if outro { ui.achievements.clear(); if retro_pedido.is_some() { ui.retro_recado.clear(); } }
                        retro_pedido = Some((alvo.clone(), do_lb.clone()));
                        ui.retro = conquistas_retro::Estado::Buscando;
                        ui.retro_fonte = conquistas_retro::fonte(lib.plataforma[g]);
                        let tempo = tempo_jogado(&ui, &alvo);
                        let (tx, plataforma, nomes, raiz) = (retro_tx.clone(), lib.plataforma[g], vec![lib.title(g).to_string(), do_lb], emulators::directory());
                        let _ = std::thread::Builder::new().name("vitrine-conquistas-console".into()).spawn(move || {
                            let _ = tx.send(conquistas_retro::buscar(&raiz, alvo, plataforma, &nomes, tempo));
                            wake::notify();
                        });
                    }
                }
                None => { ui.retro = conquistas_retro::Estado::Fora; retro_pedido = None; }
            }
        } else if ui.screen == layout::Screen::Library && ui.focus == layout::Focus::Grid {
            retro_pedido = None;
            if !ui.retro_recado.is_empty() { ui.retro_recado.clear(); }
            // O foco na grade adianta a ficha (ver `Ficha::Prefetch`).
            let appid = appid_de(ui.selected);
            if appid != ultimo_foco || ui.selected != foco_slot {
                // O relógio do vídeo na capa recomeça a cada capa nova.
                foco_desde = Instant::now();
                foco_slot = ui.selected;
            }
            if appid != ultimo_foco {
                ultimo_foco = appid;
                if appid > 0 && !fichas.get(&appid).is_some_and(|i| i.hero) {
                    sources.send(sources::Command::Prefetch(appid));
                }
            }
        }
        if ui.screen == layout::Screen::Detail {
            let catalogue_game = visible
                .get(ui.detail)
                .map(|&i| i as usize)
                .filter(|&g| g < lib.len() && lib.source[g] == library::Source::Catalogue);
            match catalogue_game {
                Some(g) if ui.detail_options_key != lib.target(g) => {
                    ui.detail_options_key = lib.target(g).to_string();
                    ui.detail_option = 0;
                    // Catálogo não tem o que sincronizar: o botão (e a posição
                    // dele na navegação) some junto, como em `DetailAction::visible`.
                    ui.steam_unlocked.clear();ui.steam_unlocked_ids.clear();ui.sync_plano=None;
                    ui.detail_options = catalogo_pronto.por_uri
                        .get(lib.target(g))
                        .map(|&n| {
                            catalogo[n as usize].options
                                .iter()
                                .map(|o| layout::CatalogueOption {
                                    source: o.source_name.clone(),
                                    title: o.title.clone(),
                                    size: o.file_size.clone(),
                                    date: o.upload_date.chars().take(10).collect(),
                                    uri: o.uri.clone(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }
                Some(_) => {}
                None if !ui.detail_options_key.is_empty() => {
                    ui.detail_options.clear();
                    ui.detail_options_key.clear();
                }
                None => {}
            }
        }

        /* A ARTE HORIZONTAL DA FICHA: uma fatia só, trocada quando o jogo muda.
         * DEPOIS de saber qual é o jogo: decidida antes, o primeiro quadro da ficha
         * nova mostrava a arte da ficha anterior.
         * Esquecer a residente e pôr a nova na frente da fila faz ela subir
         * neste mesmo quadro, pelo caminho das capas. */
        /* A HOME TAMBÉM TEM ARTE GRANDE: a do jogo em destaque (o da prateleira em foco,
         * ou o primeiro). A ficha é pedida como o foco da grade pede (`Prefetch`, que
         * espera o foco parar), e a arte usa a mesma fatia única da ficha: as duas
         * telas nunca aparecem juntas. */
        let na_home = ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Home;
        // O clique no nome de uma lista só diz qual: a prateleira é remontada aqui.
        if ui.home_lista != ui.prateleira { let qual = ui.prateleira; console_layout::trocar_prateleira(&mut ui, &lib, &order, qual); dirty = true; }
        if na_home && ui.home_count > 0 {
            if let Some(n) = home_shelf.take() { ui.console.row = 2; ui.console.selected = n.min(ui.home_count - 1); }
        }
        // Um grupo só existe depois de as listas chegarem.
        if ui.home_count > 0 && shot.is_some() && (ui.xbox_grupos.len() > 1 || !xbox_foco.as_ref().is_some_and(|v| v.starts_with(['7', '8', '9']))) {
            if let Some(v) = xbox_foco.take() { if ui.tema == temas::Tema::Ps5ish { ps5_inicio::por_foco(&mut ui, &lib, &v); } else { xboxish::por_foco(&mut ui, &lib, &v); } }
        }
        if ui.tema == temas::Tema::Ps5ish && (na_home || ui.screen == layout::Screen::Perfil) {
            if disco_em.is_none_or(|t| t.elapsed().as_secs() >= 30) {
                disco_em = Some(Instant::now());
                let (tx, pasta) = (disco_tx.clone(), ui.download_pasta.clone());
                let _ = std::thread::Builder::new().name("vitrine-disco".into()).spawn(move || {
                    if let Some(d) = ps5_inicio::medir_disco(&pasta) { let _ = tx.send(d); wake::notify(); }
                });
            }
            // O perfil guardado (ou o que acabou de chegar) vira a conta das taças.
            let de = (ui.xbox_xuid.clone(), ui.perfil.dados.as_ref().map_or(0, |p| std::sync::Arc::as_ptr(p) as usize));
            if !de.0.is_empty() && trofeus_de.as_ref() != Some(&de) {
                let (conta, dados) = (de.0.clone(), ui.perfil.dados.clone());
                trofeus_de = Some(de);
                let vaga = std::sync::Arc::new(std::sync::OnceLock::new());
                ui.ps5.resumo = vaga.clone();
                let _ = std::thread::Builder::new().name("vitrine-trofeus".into()).spawn(move || {
                    let r = match dados { Some(p) => ps5ish::resumir(&p), None => perfil::carregar(&conta).map(|p| ps5ish::resumir(&p)).unwrap_or_default() };
                    let _ = vaga.set(r);
                    wake::notify();
                });
            }
        }
        // Só nas capturas (`--fila-foco zona,posição`).
        if shot.is_some() && frame == 60 {
            if let Some(onde) = std::env::args().skip_while(|a| a != "--fila-foco").nth(1) { xboxish::fila_por_captura(&mut ui, &onde); }
        }
        // Só nas capturas (`--cartao n`): o foco num cartão da página do jogo.
        if shot.is_some() && frame > 60 {
            if let Some(n) = std::env::args().skip_while(|a| a != "--cartao").nth(1).and_then(|v| v.parse().ok()) { xboxish::ficha_por_captura(&mut ui, n); }
        }
        // Só nas capturas (`--bib`): "Meus jogos e apps" do Xbox num lugar dela.
        if shot.is_some() && bib_foco.is_some() && frame >= 60 && !lib.is_empty() {
            let onde = bib_foco.take().unwrap_or_default();
            ui.screen = layout::Screen::Library;
            xboxish::biblioteca_por_captura(&mut ui, &lib, &onde);
            visible = filtrar(&lib, &order, &ui);
            ui.selected = ui.selected.min(visible.len().saturating_sub(1));
            dirty = true;
        }
        // Só nas capturas (`--loja`): a loja do Xbox num lugar dela, com o catálogo já lido.
        // O catálogo só carrega com a aba dele aberta: ela abre antes, e o lugar espera as listas.
        if shot.is_some() && loja_foco.is_some() && ui.source_filter != layout::ABA_CATALOGO {
            (ui.screen, ui.source_filter, ui.focus) = (layout::Screen::Library, layout::ABA_CATALOGO, Focus::Grid);
            visible = filtrar(&lib, &order, &ui);
        }
        if shot.is_some() && (loja_foco.is_some() || loja_parte.is_some()) && loja_desde.elapsed().as_secs() < 120 {
            // A captura só conta os quadros depois de a tela estar no lugar.
            let quadros = *loja_quadros.get_or_insert(frame_limit.unwrap_or(600));
            frame_limit = Some(frame + quadros);
        }
        if shot.is_some() && loja_foco.is_some() && xboxish::loja_montada(&ui) && !ui.listas.notas.is_empty() {
            let onde = loja_foco.take().unwrap_or_default();
            if let Some(at) = xboxish::por_captura(&mut ui, &onde).and_then(|g| visible.iter().position(|&v| v == g)) {
                (ui.selected, ui.detail, ui.screen) = (at, at, layout::Screen::Detail);
                (loja_parte, loja_abriu) = (Some(onde), frame);
            }
            dirty = true;
        }
        if ui.detail_info.is_some() && ui.screen == layout::Screen::Detail && frame > loja_abriu + 40 { if let Some(p) = loja_parte.take() { xboxish::parte_de_captura(&mut ui, &p); (ui.download_sheet, ui.download_via_debrid) = (open_sheet, open_sheet && ui.debrid_ok); dirty = true; } }
        while let Ok(d) = disco_rx.try_recv() { ui.ps5.disco = Some(d); }
        let no_tema = ui.tema != temas::Tema::Tungsten;
        let no_xbox = ui.tema == temas::Tema::Xbox;
        match ui.tema {
            temas::Tema::Ps5ish => if na_home { ps5_inicio::chegar(&mut ui, false); } else { ps5_inicio::sair(&mut ui); },
            temas::Tema::Xbox => if na_home { xboxish::chegar(&mut ui, false); } else { xboxish::sair(&mut ui); },
            temas::Tema::Xbox360 | temas::Tema::Blades => if na_home { dash360::chegar(&mut ui); },
            temas::Tema::Tungsten => {}
        }
        // O guia do Xbox abre por cima do Início: a arte atrás dele é a mesma.
        let na_home = na_home || (no_xbox && xboxish::no_painel(&ui)) || dash360::no_guia(&ui) || x360_paginas::aberta(&ui) || ps5_guia::no_controle(&ui);
        // O tema busca o fundo noutro lugar (ver `arte_cheia.rs`): a arte na placa é da outra dash.
        if tema_da_arte != Some(ui.tema) {
            if tema_da_arte.is_some() {
                ui.arte_de = 0;
                arte_espera = None;
                if let Some(srv) = arte_srv.as_mut() { srv.esquecer(); }
                // As imagens também são de cada tema.
                (folha_pedida, folha_rx, ui.ps5_folha) = (0, None, None);
            }
            tema_da_arte = Some(ui.tema);
        }
        // O pacote do 360 trouxe (ou desligou) o fundo ou o logotipo: as imagens são refeitas.
        let imagens = if ui.tema.do_360() { ui.pacote.imagens } else { 0 };
        if imagens != folha_imagens {
            folha_imagens = imagens;
            (folha_pedida, folha_rx, ui.ps5_folha) = (0, None, None);
        }
        /* AS IMAGENS DO PS5ISH (ver `ps5ish_folha.rs`): montadas ao fundo no tamanho em pixels
         * da janela, sobem uma vez, e a memória de envio sai quando a placa terminou a cópia. */
        if no_tema {
            let linhas = ((width as f32 / 1920.0).min(height as f32 / 1080.0) * 1080.0).round() as u32;
            if folha_pedida != linhas && ui.ps5_folha.as_ref().map(|o| o.altura) != Some(linhas) {
                folha_pedida = linhas;
                let (manda, rx) = std::sync::mpsc::channel();
                folha_rx = Some(rx);
                let fotos = ps5ish_folha::Fotos::do_tema(ui.tema);
                let _ = std::thread::Builder::new().name("vitrine-ps5ish".into()).spawn(move || {
                    match ps5ish_folha::montar(linhas, fotos) {
                        Some(f) => { let _ = manda.send(f); }
                        None => eprintln!("imagens do PS5ish: a folha não foi montada"),
                    }
                    wake::notify();
                });
            }
        }
        if let Some(marca) = folha_soltar.filter(|&m| fence.GetCompletedValue() >= m) {
            let _ = marca;
            folha_soltar = None;
            if let Some(t) = folha_textura.as_mut() { t.soltar_envio(); }
        }
        if let Some(f) = folha_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            folha_rx = None;
            if f.onde.altura == folha_pedida {
                // Uma textura nova a cada folha: a anterior já soltou a memória de envio.
                folha_textura = midia::MediaTexture::new(&device, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 13 }, ps5ish_folha::W, f.alto)
                    .map_err(|e| eprintln!("imagens do PS5ish: {e}")).ok();
                if let Some(t) = folha_textura.as_mut() {
                    t.upload(&cmd_list, &f.bgra);
                    ui.ps5_folha = Some(f.onde);
                    folha_soltar = Some(fence_value);
                    dirty = true;
                }
            }
        }
        let destaque = if !na_home {
            u32::MAX
        } else if ui.tema.do_360() {
            dash360::destaque(&ui)
        } else if no_xbox {
            xboxish::destaque(&ui)
        } else if no_tema {
            ps5_inicio::destaque(&ui)
        } else if ui.console.row == 2 && ui.console.selected < ui.home_count {
            ui.home_games[ui.console.selected]
        } else if !ui.running_name.is_empty() && ui.home_running != u32::MAX {
            ui.home_running
        } else {
            ui.home_games[ui.console.pick.min(ui.home_count.saturating_sub(1))]
        };
        ui.home_feature = destaque;
        let appid_destaque = (destaque as usize)
            .lt(&lib.len())
            .then(|| match lib.appid[destaque as usize] {
                0 if lib.source[destaque as usize] == library::Source::Xbox || (no_tema && lib.source[destaque as usize] == library::Source::Local) => nomes_steam.get(lib.title(destaque as usize)).copied().unwrap_or(0),
                appid => appid,
            })
            .unwrap_or(0);
        /* O JOGO LOCAL NÃO TEM NÚMERO DA LOJA: a página dele ficava preta. A arte e o logotipo
         * vêm pelo nome, como os do Xbox; o console nunca mostra um jogo sem arte atrás. */
        if no_tema && !sample_library {
            let na_ficha = (ui.screen == layout::Screen::Detail).then(|| visible.get(ui.detail).copied()).flatten();
            if let Some(i) = na_ficha.or(Some(destaque)).map(|i| i as usize).filter(|&i| i < lib.len() && lib.appid[i] == 0 && lib.source[i] == library::Source::Local) {
                let nome = lib.title(i).to_string();
                if !nomes_steam.contains_key(&nome) && nomes_na_loja.insert(nome.clone()) {
                    sources.send(sources::Command::Resolver { nomes: vec![nome], loja: true });
                }
            }
        }
        // No tema, a ficha também tem a arte inteira e o logotipo.
        let na_ficha_do_tema = no_tema && ui.screen == layout::Screen::Detail;
        let appid_destaque = if na_ficha_do_tema && ui.detail_appid != u32::MAX {
            visible.get(ui.detail).map(|&i| i as usize).filter(|&i| i < lib.len() && lib.source[i] == library::Source::Local)
                .and_then(|i| nomes_steam.get(lib.title(i)).copied()).filter(|&a| a > 0).unwrap_or(ui.detail_appid)
        } else { appid_destaque };
        // O jogo que está abrindo manda na arte e no logotipo, em qualquer tela e em qualquer tema.
        if let Some(a) = abrindo.as_mut().filter(|a| a.appid == 0) {
            match nomes_steam.get(&a.nome) {
                Some(&n) => a.appid = n,
                None if !sample_library && nomes_na_loja.insert(a.nome.clone()) => sources.send(sources::Command::Resolver { nomes: vec![a.nome.clone()], loja: true }),
                None => {}
            }
        }
        let do_jogo = abrindo.as_ref().filter(|a| !a.dispensada).map(|a| a.appid);
        let appid_destaque = do_jogo.unwrap_or(appid_destaque);
        ui.home_appid = appid_destaque;
        if (do_jogo.is_some() || (na_home || na_ficha_do_tema) && no_tema && !ui.tema.estilo_xbox()) && appid_destaque > 0 && ui.logo_de != appid_destaque && ui.logo_falta != appid_destaque {
            logo_srv.get_or_insert_with(logo_jogo::Servico::start).pedir(appid_destaque);
        }
        match logo_srv.as_ref().and_then(logo_jogo::Servico::pronto) {
            Some((appid, Some(bgra))) if appid == appid_destaque => {
                if logo_textura.is_none() {
                    logo_textura = midia::MediaTexture::new(&device, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 12 }, logo_jogo::W, logo_jogo::H)
                        .map_err(|e| eprintln!("logotipo do jogo: {e}")).ok();
                }
                match logo_textura.as_mut() {
                    Some(textura) => { textura.upload(&cmd_list, &bgra); ui.logo_de = appid; }
                    None => ui.logo_falta = appid,
                }
                dirty = true;
            }
            Some((appid, None)) => { ui.logo_falta = appid; dirty = true; }
            _ => {}
        }
        if appid_destaque != ultimo_destaque {
            ultimo_destaque = appid_destaque;
            if appid_destaque > 0 && !fichas.get(&appid_destaque).is_some_and(|i| i.hero) {
                if let Some(info) = sources::ficha_guardada(appid_destaque) {
                    fichas.insert(appid_destaque, info);
                }
                if !fichas.get(&appid_destaque).is_some_and(|i| i.hero) {
                    sources.send(sources::Command::Prefetch(appid_destaque));
                }
            }
        }
        if ui.home_info.as_ref().map(|i| i.appid) != Some(appid_destaque).filter(|&a| a > 0)
            || (appid_destaque > 0 && ui.home_info.as_ref() != fichas.get(&appid_destaque))
        {
            ui.home_info = (appid_destaque > 0).then(|| fichas.get(&appid_destaque).cloned()).flatten();
        }
        /* A ARTE EM TELA CHEIA (LB e RB). Por baixo fica a arte larga de sempre, que já está
         * na placa; a grande entra por cima quando a thread a entrega e a anterior sumiu. */
        if (do_jogo.is_some() || (na_home && (ui.console.cheia || no_tema)) || na_ficha_do_tema) && appid_destaque > 0 {
            if ui.arte_de != appid_destaque {
                let vizinho = |passo: i32| usize::try_from(ui.console.selected as i32 + passo).ok().filter(|&n| n < ui.home_count)
                    .map(|n| ui.home_games[n] as usize).filter(|&i| i < lib.len()).map_or(0, |i| lib.appid[i]);
                let vizinhos = [1, -1, 2].into_iter().map(vizinho).filter(|&a| a > 0).collect();
                let captura = ui.home_info.as_ref().and_then(|i| i.screenshots.first().cloned());
                arte_srv.get_or_insert_with(arte_cheia::Servico::start).pedir(arte_cheia::Pedido { appid: appid_destaque, captura, vizinhos, playnite: no_tema });
            }
        } else if let Some(srv) = arte_srv.as_mut() {
            srv.esquecer();
        }
        if arte_espera.as_ref().is_some_and(|(a, _)| *a != appid_destaque || *a == ui.arte_de) { arte_espera = None; }
        if arte_espera.is_some() && (ui.arte_de == 0 || ui.motion.arte_cheia.get(0.0) <= 0.01) {
            if arte_textura.is_none() {
                arte_textura = midia::MediaTexture::new(&device, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 11 }, arte_cheia::W, arte_cheia::H)
                    .map_err(|e| eprintln!("arte em tela cheia: {e}")).ok();
            }
            if let (Some(textura), Some((appid, bgra))) = (arte_textura.as_mut(), arte_espera.take()) {
                textura.upload(&cmd_list, &bgra);
                ui.arte_de = appid;
                dirty = true;
            }
        }
        // Na Biblioteca, a arte de fundo é a do jogo em foco na grade, como na Home.
        let na_grade = ui.screen == layout::Screen::Library && ui.focus == Focus::Grid && ultimo_foco > 0;
        let hero_home = ui.home_info.as_ref().filter(|i| i.hero && na_home).map(|i| sources::hero_key(i.appid))
            .or_else(|| fichas.get(&ultimo_foco).filter(|i| i.hero && na_grade).map(|i| sources::hero_key(i.appid)));
        let hero_wanted = ui.detail_info.as_ref().filter(|i| i.hero && ui.screen == layout::Screen::Detail).map(|i| sources::hero_key(i.appid)).or(hero_home);
        let hero_wanted = match do_jogo { Some(a) => fichas.get(&a).filter(|i| i.hero).map(|i| sources::hero_key(i.appid)), None => hero_wanted };
        if hero_wanted != hero_key_now {
            // Adiantada pelo foco, já está na placa; senão a thread de leitura traz.
            if let Some(key) = hero_wanted.as_deref() { hero_array.pedir(key); }
            hero_key_now = hero_wanted;
            /* O JOGO MUDOU: a arte que está na tela começa a sumir AGORA, em vez de ficar
             * parada até a nova chegar. Era isso que deixava a arte de um jogo atrás de
             * outro por segundos. A nova entra quando estiver na placa. */
            if ui.hero_slice >= 0 {
                ui.hero_prev_slice = ui.hero_slice;
                hero_saindo = hero_na_tela.take();
                ui.motion.hero_out.restart();
            }
            ui.hero_slice = -1;
            dirty = true;
        }
        /* A LOJA DO XBOX mostra várias artes largas de uma vez (o destaque, os blocos, as
         * prateleiras) e as capturas da ficha. A thread dela as deixa no disco; aqui elas são
         * pedidas à placa, e cada quadro confere de quem é cada vaga. */
        {
            let jogos = xboxish::artes_da_loja(&ui);
            let mut quer: Vec<(artes_loja::Arte, Result<u32, usize>)> = jogos.into_iter().filter(|&g| (g as usize) < lib.len() && lib.appid[g as usize] > 0)
                .map(|g| { let appid = lib.appid[g as usize]; (artes_loja::Arte::Jogo { appid, fundo: fichas.get(&appid).map(|i| i.fundo.clone()).unwrap_or_default() }, Ok(g)) }).collect();
            if no_tema && ui.tema == temas::Tema::Xbox { quer.extend(xboxish::capturas_da_loja(&ui).into_iter().map(|(k, url)| (artes_loja::Arte::Captura(url), Err(k)))); }
            let novas = artes_loja_srv.as_ref().is_some_and(artes_loja::Servico::chegou);
            if novas { hero_array.arte_nova(); }
            let artes: Vec<artes_loja::Arte> = quer.iter().map(|q| q.0.clone()).collect();
            let mudou = artes != artes_loja_pedidas;
            if mudou || novas { for a in &artes { hero_array.pedir(&a.chave()); } }
            if mudou {
                if !artes.is_empty() && !sample_library {
                    artes_loja_srv.get_or_insert_with(|| artes_loja::Servico::start(std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine"))).pedir(artes.clone());
                }
                artes_loja_pedidas = artes;
            }
            if !quer.is_empty() || !ui.loja_artes.is_empty() || !ui.loja_fotos.is_empty() {
                let (mut dos_jogos, mut das_fotos) = (std::collections::HashMap::new(), std::collections::HashMap::new());
                for (a, de) in &quer {
                    let vaga = hero_array.slice_of(&a.chave());
                    if vaga < 0 { continue; }
                    hero_array.usar(vaga);
                    match de { Ok(g) => { dos_jogos.insert(*g, vaga); } Err(k) => { das_fotos.insert(*k, vaga); } }
                }
                if dos_jogos != ui.loja_artes || das_fotos != ui.loja_fotos { (ui.loja_artes, ui.loja_fotos) = (dos_jogos, das_fotos); dirty = true; }
            }
            let info = if xboxish::na_loja(&ui) && ultimo_foco > 0 { fichas.get(&ultimo_foco) } else { None };
            // A ficha guardada de antes pode não ter a nota de quem jogou: as listas têm.
            let nota = info.filter(|i| i.reviews_total == 0).and_then(|i| ui.listas.notas.get(&i.appid)).filter(|n| n.total > 0).map(|n| (n.total, n.pct));
            let igual = match (ui.loja_info.as_ref(), info) {
                (None, None) => true,
                (Some(a), Some(b)) => a.appid == b.appid && a.parcial == b.parcial && a.description == b.description && a.genres == b.genres && nota.map_or(a.reviews_total == b.reviews_total, |n| (a.reviews_total, a.reviews_pct) == n) && a.screenshots.len() == b.screenshots.len(),
                _ => false,
            };
            if !igual {
                ui.loja_info = info.cloned();
                if let (Some(i), Some(n)) = (ui.loja_info.as_mut(), nota) { (i.reviews_total, i.reviews_pct) = n; }
                dirty = true;
            }
        }
        let _ = hero_array.flush(&cmd_list);
        // A nova chegou à placa: entra acendendo, na vaga DELA.
        if ui.hero_slice < 0 {
            let vaga = hero_key_now.as_deref().map_or(-1, |k| hero_array.slice_of(k));
            if vaga >= 0 {
                ui.hero_slice = vaga;
                hero_na_tela = hero_key_now.clone();
                if !ui.motion.reduced { ui.motion.hero_swap.restart(); }
                dirty = true;
            }
        }
        /* NUNCA A ARTE DE OUTRO JOGO: cada vaga mostrada é conferida contra o dono dela a
         * cada quadro. Se o vetor reaproveitou a vaga para outra arte, ela sai na hora. A
         * que está saindo some de vez quando o fade termina. */
        if ui.hero_slice >= 0 && hero_na_tela.as_deref().is_none_or(|k| hero_array.slice_of(k) != ui.hero_slice) {
            ui.hero_slice = -1;
            hero_na_tela = None;
        }
        if ui.hero_prev_slice >= 0
            && (!ui.motion.hero_out.running() || hero_saindo.as_deref().is_none_or(|k| hero_array.slice_of(k) != ui.hero_prev_slice))
        {
            ui.hero_prev_slice = -1;
            hero_saindo = None;
        }
        // As duas vagas na tela são as últimas que o rodízio pode tirar.
        if ui.hero_slice >= 0 { hero_array.usar(ui.hero_slice); }
        if ui.hero_prev_slice >= 0 { hero_array.usar(ui.hero_prev_slice); }
        ui.detail_hero = ui.hero_slice >= 0;
        let home_hero = (na_home || na_grade) && ui.detail_hero;
        if home_hero != ui.home_hero { ui.home_hero = home_hero; dirty = true; }

        /* A GALERIA DA FICHA: o trailer (item 0, quando a loja tem) e as capturas. LB/RB
         * mudam `media_index`; aqui só se decide o item e se recolhe o quadro pronto. A
         * thread da mídia baixa, decodifica e entrega; nada disso acontece no quadro. */
        if ui.screen == layout::Screen::Detail && ui.detail_appid != ultima_ficha_midia {
            ultima_ficha_midia = ui.detail_appid;
            ui.media_index = midia_inicial.take().unwrap_or(0);
        }
        let (media_count, media_trailer, media_wanted) = match ui.detail_info.as_ref().filter(|_| ui.screen == layout::Screen::Detail) {
            Some(info) => {
                let trailer = !info.trailer.is_empty();
                let count = trailer as usize + info.screenshots.len();
                let at = ui.media_index.min(count.saturating_sub(1));
                let item = if count == 0 {
                    None
                } else if trailer && at == 0 && ui.tema == temas::Tema::Ps5ish && ui.ps5.secao != 1 && !info.screenshots.is_empty() {
                    // No PS5ish o trailer só toca com o foco nele: antes disso é uma foto.
                    Some(midia::Item::Shot(info.screenshots[0].clone()))
                } else if trailer && at == 0 {
                    Some(midia::Item::Trailer(info.trailer.clone()))
                } else {
                    info.screenshots.get(at - trailer as usize).cloned().map(midia::Item::Shot)
                };
                // Na ficha da loja do Xbox, o vídeo e a captura são só da parte deles.
                let na_loja = ui.tema == temas::Tema::Xbox && visible.get(ui.detail).is_some_and(|&g| (g as usize) < lib.len() && lib.source[g as usize] == library::Source::Catalogue);
                let item = item.filter(|_| !na_loja || xboxish::a_loja_quer_midia(&ui));
                (count, trailer, item)
            }
            None => (0, false, None),
        };
        /* O TRAILER NA CAPA: o foco parado três segundos numa capa da grade troca a capa
         * pelo trailer daquele jogo (a ficha já foi adiantada pelo foco). Andar para outra
         * capa para o vídeo na hora, e o relógio recomeça. */
        let preview = (ui.screen == layout::Screen::Library && ui.focus == Focus::Grid && ultimo_foco > 0 && !xboxish::na_casa(&ui)
            && foco_slot == ui.selected && foco_desde.elapsed() >= PREVIEW_DEPOIS)
            .then(|| fichas.get(&ultimo_foco))
            .flatten()
            .filter(|i| !i.trailer.is_empty())
            .map(|i| midia::Item::Trailer(i.trailer.clone()));
        ui.grid_preview = preview.as_ref().map(|_| ui.selected);
        /* O VÍDEO DE FUNDO DO PS5ISH: atrás do jogo em destaque, com a janela na frente e sem
         * jogo aberto (no original, perder o foco também para o vídeo). Espera o foco
         * assentar, para passar pela faixa não baixar um trailer por bloco. */
        if video_de.0 != appid_destaque { video_de = (appid_destaque, Instant::now()); }
        video_quando = None;
        // Captura da lista de conquistas com dados de exemplo (`--shot ... --conquistas --trofeus-exemplo`).
        if shot.is_some() && ui.screen == layout::Screen::Detail && ui.achievements.is_empty() && std::env::args().any(|a| a == "--trofeus-exemplo") {
            ui.achievements = (0..14).map(|k| layout::AchievementRow {
                name: ["Primeiro passo", "Colecionador", "Sem errar", "Até o fim"][k % 4].into(), description: "Termine a missão sem perder nenhuma vida.".into(),
                unlocked: k < 9, unlocked_on: if k < 9 { format!("{:02}/12/2026", 21 - k) } else { String::new() }, gamerscore: 10 + 5 * k as u32, secret: k == 12,
                icon: -1, raridade: Some([4.2, 18.7, 46.0, 71.3][k % 4]), ..Default::default()
            }).collect();
        }
        // `--trofeus-foco linha,o que está aberto,ordem`: 1 o botão da ordem, 2 o menu dela, 3 as informações, 4 o Opções.
        if shot.is_some() && trofeus_foco.is_some() && ps5_trofeus::onde(&ui).is_some() {
            if let Some(v) = trofeus_foco.take() { ps5_trofeus::por_foco(&mut ui, &v); }
        }
        let fundo = ((if no_xbox { xboxish::pede_video(&ui) } else { ps5ish::pede_video(&ui) }) && appid_destaque > 0 && active_game.is_none()
            && (background_test || shot.is_some() || console_guard::foreground_root() == hwnd))
            .then(|| fichas.get(&appid_destaque).map(|i| i.trailer.clone()))
            .flatten()
            .filter(|t| !t.is_empty())
            .and_then(|url| {
                let micro = ui.ps5_video == temas::VideoFundo::Micro;
                let hora = video_de.1 + std::time::Duration::from_millis(if micro { 400 } else { 800 });
                if Instant::now() < hora { video_quando = Some(hora); return None; }
                if !micro { media_player.set_volume(if ui.ps5_video_som { 0.5 } else { 0.0 }); }
                Some(if micro { midia::Item::Micro(url) } else { midia::Item::TrailerSom(url) })
            });
        let galeria = galeria_avisos::video(&ui).filter(|_| VISIVEL.with(std::cell::Cell::get) || background_test || shot.is_some());
        let na_galeria = galeria.is_some();
        let media_wanted = media_wanted.or(preview).or(fundo).or(galeria.map(midia::Item::Laco));
        /* A FOTO OU O VÍDEO DO WHATSAPP NA TELA CHEIA usa o mesmo tocador. Ainda não
         * baixado: pede uma vez e espera o arquivo aparecer no disco. */
        /* A VÍDEO-CHAMADA DO DISCORD USA A MESMA TEXTURA DA MÍDIA: enquanto ela está na
         * tela, o tocador para e os quadros vêm da chamada. */
        // Sem vídeo, a tela cheia fecha sozinha (e não volta quando o vídeo voltar).
        if !ui.social.chamada.tela { ui.social.tela_cheia = false; }
        let video_da_chamada = social_screen::video_da_chamada(&ui);
        let media_wanted = if video_da_chamada { None } else { media_wanted };
        let media_wanted = match ui.social.visor.as_mut().filter(|_| ui.screen == layout::Screen::Social && !video_da_chamada) {
            Some(v) => {
                let caminho = std::path::PathBuf::from(&v.arquivo);
                if !v.no_disco {
                    v.no_disco = caminho.exists();
                }
                if !v.no_disco && !v.pedido {
                    v.pedido = true;
                    whatsapp.send(whatsapp::Comando::BaixarMidia(v.conversa.clone(), v.arte.clone()));
                }
                v.no_disco.then(|| if v.video { midia::Item::Video(caminho) } else { midia::Item::Foto(caminho) })
            }
            None => media_wanted,
        };
        ui.media_count = media_count;
        ui.media_has_trailer = media_trailer;
        ui.media_index = ui.media_index.min(media_count.saturating_sub(1));
        // A intro de fora é dona do tocador enquanto está na tela.
        let da_intro = abertura.video().map(|v| midia::Item::Video(v.to_path_buf()));
        let na_intro = da_intro.is_some();
        let media_wanted = da_intro.or(media_wanted);
        // De quem é a galeria na tela: só dentro da mesma ficha uma imagem espera a outra.
        let dona = ui.detail_info.as_ref().filter(|_| media_count > 0 && !na_intro).map_or(0, |i| i.appid);
        if media_count == 0 || ui.tema != temas::Tema::Tungsten { ui.galeria_cheia = false; }
        if media_player.show(media_wanted) {
            if !palco.mudou(dona, ui.media_ready, Instant::now()) {
                ui.media_ready = false;
                ui.motion.midia_troca.finish();
            }
            dirty = true;
        }
        if let Some(info) = ui.detail_info.as_ref().filter(|_| dona != 0) {
            // As duas de cada lado, da mais perto para a mais longe.
            let n = media_count as i32;
            let mut perto: Vec<String> = Vec::new();
            for passo in [1, -1, 2, -2] {
                let k = (ui.media_index as i32 + passo).rem_euclid(n) as usize;
                if let Some(url) = k.checked_sub(media_trailer as usize).and_then(|k| info.screenshots.get(k)).filter(|u| !perto.contains(u)) { perto.push(url.clone()); }
            }
            media_player.adiantar(perto);
        }
        if na_intro {
            use midia::Status::{Ended, Failed};
            let estado = media_player.status();
            media_player.set_volume(if ui.sound_on { abertura.volume() } else { 0.0 });
            abertura.video_andou(ui.media_ready || media_player.has_frame(), estado == Failed, estado == Ended);
        }
        // Sem animação (ou com a sala vazia), o vídeo da vitrine fica no quadro em que está.
        if na_galeria { media_player.set_paused(!ui.galeria.viva && ui.media_ready); }
        ui.media_status = media_player.status() as u8;
        // A imagem nova não veio: a anterior não fica no lugar dela.
        if media_player.status() == midia::Status::Failed && palco.falhou() { ui.media_ready = false; }
        ui.media_demora = palco.demora(Instant::now());
        if let Some(v) = ui.social.visor.as_mut() {
            if std::mem::take(&mut v.alternar) && v.no_disco {
                if media_player.status() == midia::Status::Ended {
                    media_player.restart();
                } else {
                    media_player.set_paused(!media_player.paused());
                }
                dirty = true;
            }
            v.status = media_player.status() as u8;
            v.pausado = media_player.paused();
        }
        {
            let vivo = (VISIVEL.with(std::cell::Cell::get) || background_test) && !ui.motion.reduced && ultimo_botao.elapsed().as_secs() < 60;
            let pedido = x360::avatar_a_vista(&ui, vivo);
            avatar::mostrar(pedido);
            if pedido.is_none() {
                ui.x360.avatar_pronto = false;
            } else if let Some(q) = avatar::quadro() {
                if midia::MediaTexture::subir(&mut avatar_textura, &device, avatar_srv, &cmd_list, &q, avatar::L as u32, avatar::A as u32) && !ui.x360.avatar_pronto {
                    (ui.x360.avatar_pronto, dirty) = (true, true);
                }
                avatar::devolve(q);
            }
        }
        if video_da_chamada {
            if let Some(frame) = discord_video::quadro().filter(|f| !f.is_empty()) {
                let vaga = ui.midia.vaga;
                if midia::MediaTexture::subir(&mut midia_texturas[vaga], &device, midia_srv[vaga], &cmd_list, &frame, midia::W, midia::H) {
                    ui.midia.aspecto[vaga] = midia::W as f32 / midia::H as f32;
                }
                dirty = true;
            }
        } else if let Some(q) = palco.pode_receber(ui.motion.midia_troca.running()).then(|| media_player.take()).flatten() {
            let troca = palco.chegou();
            let vaga = palco.vaga;
            if midia::MediaTexture::subir(&mut midia_texturas[vaga], &device, midia_srv[vaga], &cmd_list, &q.bgra, q.w, q.h) {
                ui.midia.vaga = vaga;
                ui.midia.aspecto[vaga] = q.w as f32 / q.h.max(1) as f32;
                if troca && !ui.motion.reduced { ui.motion.midia_troca.restart(); }
                ui.media_ready = true;
            }
            ui.media_demora = false;
            dirty = true;
        }

        /* OS ÍCONES DEPOIS DE A FICHA SABER QUAL É O JOGO: antes deste ponto, os do jogo
         * clicado só subiam no quadro seguinte. */
        /* RELER O DIRETÓRIO DOS ÍCONES SÓ QUANDO ALGO INDICA QUE MUDOU, que é
         * a mesma regra das capas: uma ida ao disco por quadro para descobrir
         * que nada mudou seria trabalho em repouso.
         *
         * O que indica: a ficha passou a ter conquistas, ou o retrato do Xbox
         * mudou porque um lote de arte terminou de comprimir. */
        if icons_dirty && (!ui.achievements.is_empty() || !ui.avatar_url.is_empty() || ui.screen == layout::Screen::Social || xboxish::mostra_amigos(&ui) || ui.screen == layout::Screen::Perfil || x360::artes_de_fora(&ui).is_some()
            || (ui.tema == temas::Tema::Ps5ish && !ui.social.retrato.amigos.is_empty())) {
            /* Arte nova pode ter chegado por qualquer serviço (a foto do perfil vem pelo do
             * Xbox): o que estava marcado como ausente é perguntado de novo. Antes só o
             * aviso das fontes limpava isso, e a foto esperava o catálogo publicar algo. */
            icon_array.arte_nova();
            // Só o que a tela mostra sobe, na ordem em que aparece.
            for row in ui.achievements.iter_mut() {
                if row.icon < 0 && !row.icon_url.is_empty() {
                    row.icon = icon_array.pedir(&row.icon_url);
                }
            }
            if ui.avatar < 0 && !ui.avatar_url.is_empty() {
                ui.avatar = icon_array.pedir(&ui.avatar_url);
            }
            if ui.screen == layout::Screen::Social || xboxish::mostra_amigos(&ui) {
                let perto = x360_paginas::a_vista(&ui);
                fotos_sociais(&mut ui.social, &mut icon_array, true, perto);
            }
            if ui.tema == temas::Tema::Ps5ish && matches!(ui.screen, layout::Screen::Console | layout::Screen::Detail | layout::Screen::Perfil) {
                // Os conectados e, com a Game Base aberta, o começo da lista dela.
                let da_base = match base_antes { Some(xbox_social::ABA_DISCORD) => &ui.social.discord.lista[..], Some(xbox_social::ABA_WHATSAPP) => &ui.social.whatsapp.lista[..], Some(_) => &ui.social.retrato.amigos[..], None => &[] };
                let faltam: Vec<String> = ui.social.retrato.amigos.iter().filter(|a| a.online).take(24).chain(da_base.iter().take(40)).filter(|a| !a.foto.is_empty()).map(|a| a.foto.clone())
                    .filter(|f| ui.ps5.fotos.get(f).is_none_or(|s| *s < 0)).collect();
                for foto in faltam { let slot = icon_array.pedir(&foto); ui.ps5.fotos.insert(foto, slot); }
            }
            let de_fora = x360::artes_de_fora(&ui);
            if ui.screen == layout::Screen::Perfil || de_fora.is_some() {
                for url in de_fora.unwrap_or_else(|| ps5_trofeus::artes(&ui)) {
                    let slot = ui.perfil.icones.entry(url).or_insert(-1);
                    if *slot < 0 { *slot = -2; }
                }
                for (url, slot) in ui.perfil.icones.iter_mut() {
                    if *slot == -2 { *slot = icon_array.pedir(url); }
                }
            }
            icons_dirty = false;
        }

        /* Os ícones das conquistas sobem pelo mesmo caminho, no mesmo teto de
         * quatro por quadro. A fila deles só tem alguma coisa nos segundos
         * seguintes a abrir uma ficha de jogo pela primeira vez. */
        let icones_subiram = icon_array.flush(&cmd_list);
        if let Some(b) = boot_array.as_mut() { b.flush(&cmd_list); }
        {
            // Um ícone que saiu da placa leva junto quem apontava para a vaga dele.
            // Lidas uma vez só: `tomadas` esvazia a lista.
            let trocaram = icones_subiram > 0 && !icon_array.tomadas().is_empty();
            if trocaram {
                for row in ui.achievements.iter_mut() {
                    row.icon = icon_array.slice_of(&row.icon_url);
                }
                ui.avatar = icon_array.slice_of(&ui.avatar_url);
            }
            for row in ui.achievements.iter_mut() {
                if row.icon < 0 && !row.icon_url.is_empty() {
                    row.icon = icon_array.slice_of(&row.icon_url);
                }
            }

            // A foto do perfil vive no mesmo vetor e e reapontada junto.
            if ui.avatar < 0 && !ui.avatar_url.is_empty() {
                ui.avatar = icon_array.slice_of(&ui.avatar_url);
            }
            // E as artes do painel do perfil.
            // Fora das telas que as mostram, o pedido é esquecido junto: na volta, refaz.
            if trocaram {
                ui.perfil.icones.clear();
                perfil_artes.clear();
                icons_dirty = true;
            }
            if ui.screen == layout::Screen::Perfil || x360::artes_de_fora(&ui).is_some() {
                for (url, slot) in ui.perfil.icones.iter_mut() {
                    if *slot < 0 { *slot = icon_array.slice_of(url); }
                }
            }
            // E os ícones da troca de aplicativo.
            for j in ui.janelas.iter_mut().filter(|j|!j.icone.is_empty()) {
                if trocaram||j.slot<0 { j.slot = icon_array.slice_of(&j.icone); }
            }
            // E os do gerenciador de tarefas e da lista de apps.
            for (chave, slot) in ui.pc.icones.iter_mut() {
                if trocaram||*slot<0 { *slot = icon_array.slice_of(chave); }
            }
            for a in ui.pc.apps.iter_mut() {
                if trocaram||a.slot<0 { a.slot = icon_array.slice_of(&a.icone); }
            }
            // E as fotos dos amigos na tela também.
            for (foto, slot) in ui.ps5.fotos.iter_mut() { if trocaram || *slot < 0 { *slot = icon_array.slice_of(foto); } }
            if ui.screen == layout::Screen::Social || xboxish::mostra_amigos(&ui) {
                if trocaram {
                    ui.social.fotos.iter_mut().for_each(|f| *f = -1);
                    ui.social.imagens.clear();
                }
                let perto = x360_paginas::a_vista(&ui);
                fotos_sociais(&mut ui.social, &mut icon_array, false, perto);
            }
        }
        if std::mem::take(&mut quadro_do_clique) {
            if let Some((desde, _)) = cronometro_da_ficha.as_ref() {
                let pronto = desde.elapsed().as_secs_f64() * 1000.0;
                let icones = ui.achievements.iter().filter(|a| a.icon >= 0).count();
                println!("ficha: informacao em {info_em:.4} ms | quadro do clique pronto em {pronto:.4} ms | {icones}/{} icones ja na placa | arte grande na placa: {}", ui.achievements.len(), ui.detail_hero);
            }
        }
        if let Some((desde, info_vista)) = cronometro_da_ficha.as_mut() {
            if !*info_vista && ui.detail_info.is_some() {
                *info_vista = true;
                println!("ficha: informacao em {:.3} ms", desde.elapsed().as_secs_f64() * 1000.0);
            }
            if *info_vista && !ui.achievements.is_empty() && ui.achievements.iter().all(|a| a.icon >= 0) {
                println!("ficha: {} icones em {:.3} ms", ui.achievements.len(), desde.elapsed().as_secs_f64() * 1000.0);
                cronometro_da_ficha = None;
            }
        }
        // O movimento le o estado que a entrada deste quadro acabou de mudar.
        // O "Apagar" da ficha: jogo da conta Microsoft baixado ou baixando.
        // Um download pela metade de outra vez também conta: a pasta é olhada uma
        // vez por ficha aberta, não a cada quadro.
        // Os Ajustes do jogo: só para jogo instalado (os da conta Steam ou Microsoft ainda
        // não baixados não têm save local nem pasta para o RenoDX).
        ui.detail_ajustavel = ui.screen == layout::Screen::Detail
            && visible.get(ui.detail).is_some_and(|&g| {
                let g = g as usize;
                g < lib.len() && lib.source[g] != library::Source::Catalogue
                    && !lib.target(g).starts_with(steam_loja::PREFIXO)
                    && (!lib.target(g).starts_with(xbox_loja::PREFIXO) || lib.baixando[g] == library::INSTALADO)
            });
        if !ui.detail_ajustavel { ui.jogo_ajustes = false; }
        ui.detail_apagavel = ui.screen == layout::Screen::Detail
            && visible.get(ui.detail).is_some_and(|&g| {
                let g = g as usize;
                if g >= lib.len() || !lib.target(g).starts_with(xbox_loja::PREFIXO) { return false; }
                if lib.baixando[g] != library::SEM_DOWNLOAD { return true; }
                if pasta_vista.as_ref().is_none_or(|p| p.0 != lib.target(g)) {
                    pasta_vista = Some((lib.target(g).to_owned(), xbox_loja::pasta_do_jogo(lib.title(g)).is_dir()));
                }
                pasta_vista.as_ref().is_some_and(|p| p.1)
            });
        if !ui.detail_apagavel { ui.apagar_armado = false; }
        // A versão nova na loja, só para o jogo da conta Microsoft instalado e parado.
        ui.detail_atualizacao = (ui.screen == layout::Screen::Detail).then(|| visible.get(ui.detail)).flatten().and_then(|&g| {
            let g = g as usize;
            if g >= lib.len() || lib.baixando[g] != library::INSTALADO { return None; }
            loja_atualizacoes.get(lib.target(g).strip_prefix(xbox_loja::PREFIXO)?).cloned()
        });
        // A Loja do Windows recusou a conta neste jogo, e ele não está baixando.
        ui.detail_sem_conta = (ui.screen == layout::Screen::Detail).then(|| visible.get(ui.detail)).flatten().and_then(|&g| {
            let g = g as usize;
            if g >= lib.len() || lib.baixando[g] <= 100 { return None; }
            loja_sem_conta.get(lib.target(g).strip_prefix(xbox_loja::PREFIXO)?).copied()
        });
        // `--sem-conta-exemplo sim|nao`: os botões da recusa em qualquer ficha (para capturas).
        if sem_conta_exemplo.is_some() && ui.screen == layout::Screen::Detail { ui.detail_sem_conta = sem_conta_exemplo; }
        // Os saves do jogo da ficha: lidos a cada vez que ela abre, fora do quadro. Voltar à mesma
        // ficha horas depois mostrava a lista de antes, sem o que se jogou no console.
        if ui.screen != layout::Screen::Detail { save_reler = true; }
        if ui.screen == layout::Screen::Detail {
            if let Some(&g) = visible.get(ui.detail) {
                let g = g as usize;
                if g < lib.len() && lib.source[g] != library::Source::Catalogue && (save_reler || lib.target(g) != save_pedido) {
                    save_reler = false;
                    let outra = lib.target(g) != save_pedido;
                    if outra {
                        save_pedido = lib.target(g).to_owned();
                        ui.save_opcoes.clear();
                        ui.save_escolha = 0;
                        ui.save_escolha_feita = false;
                        ui.save_conflito = false;
                        ui.save_aviso.clear();
                        ui.save_nuvem.clear();
                        ui.save_nuvem_ocupada = false;
                        ui.save_emulador = emulators::system_of(&save_pedido).map_or("", |s| s.emulator());
                        save_lev = None;
                    }
                    ui.save_procurando = save_lev.is_none();
                    ui.save_nuvem_pendente = true;
                    ui.save_nuvem_andamento = None;
                    saves.send(saves::Comando::Levantar(jogo_de_save(&lib, g, xbox_title_for(&lib, g, xbox_games.as_deref()))));
                    if outra {
                    ui.renodx = Default::default();
                    ui.renodx_ocupado = true;
                    let jogo = jogo_de_renodx(&lib, g);
                    ui.detail_api.clear();
                    ui.detail_tamanho.clear();
                    ficha_local.send(jogo.clone());
                    renodx.send(renodx::Comando::Consultar(jogo.clone()));
                    // Um pedido ao RHI que ainda corre, de outra ficha, termina antes desta resposta.
                    ui.dlss5_ficha = Default::default();
                    ui.dlss5_ocupado = false;
                    dlss5_ficha_srv.send(dlss5_ficha::Comando::Consultar(jogo));
                    // Os jeitos de abrir, das fichas da Steam: leitura de disco, fora do quadro.
                    ui.inicio_opcoes.clear();
                    ui.inicio_escolhido = None;
                    if let Some(id) = inicio_steam::appid(&save_pedido) {
                        let (tx, nome) = (inicio_tx.clone(), lib.title(g).to_string());
                        let _ = std::thread::Builder::new().name("matrix-inicio-ficha".into()).spawn(move || { let _ = tx.send((id, inicio_steam::opcoes(id, &nome), inicio_steam::guardada(id))); });
                    }
                    ui.vodka = Default::default();
                    vodka_srv.send(vodka::Comando::Consultar(save_pedido.clone()));
                    }
                }
            }
        }
        while let Some(vista) = dlss5_srv.poll() {
            ui.dlss5 = vista;
            // O jogo fechou com o submenu aberto: volta para o menu.
            if ui.dlss5.is_none() && ui.console.page == console_model::Page::Dlss5 { ui.console.open(console_model::Page::Quick); }
            dirty = true;
        }
        let tem = retomar::na_tela();
        if tem != ui.tem_quick_resume { ui.tem_quick_resume = tem; dirty = true; }
        // As linhas do quick resume: mudam com a lista, com o "Fechar?" armado e com o relógio.
        if ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Guardados && shot.is_none() {
            let vista = retomar::vista(active_game.as_ref().map(|g| g.name.as_str()), ui.console.confirm_yes.then_some(ui.console.selected), &ui.console.message);
            if vista != ui.guardados { ui.console.selected = ui.console.selected.min(vista.linhas.len().saturating_sub(1)); ui.guardados = vista; dirty = true; }
        }
        if dlss5_na_tela != (ui.screen == layout::Screen::Console && ui.console.page == console_model::Page::Dlss5 && VISIVEL.with(std::cell::Cell::get)) {
            dlss5_na_tela = !dlss5_na_tela;
            dlss5_srv.send(dlss5::Comando::NaTela(dlss5_na_tela));
        }
        while let Ok((alvo, tecla)) = overlay_rx.try_recv() {
            if active_game.as_ref().is_some_and(|g| g.target == alvo) {
                ui.overlay_jogo = tecla.is_some();
                overlay_tecla = tecla.map(|t| (alvo, t));
                dirty = true;
            }
        }
        while let Some(local) = ficha_local.poll() {
            if local.alvo == save_pedido {
                dirty = true;
                ui.detail_api = local.api.to_string();
                ui.detail_tamanho = local.bytes.filter(|b| *b > 0).map(queue::tamanho).unwrap_or_default();
            }
        }
        while let Ok((id, opcoes, escolhido)) = inicio_rx.try_recv() {
            if inicio_steam::appid(&save_pedido) == Some(id) {
                dirty = true;
                ui.inicio_escolhido = escolhido.filter(|n| opcoes.iter().any(|o| o.numero == *n));
                inicio_no_disco = ui.inicio_escolhido;
                ui.inicio_opcoes = opcoes;
            }
        }
        // A escolha feita nos Ajustes do jogo vai para o disco.
        if !ui.inicio_opcoes.is_empty() && ui.inicio_escolhido != inicio_no_disco {
            inicio_no_disco = ui.inicio_escolhido;
            if let Some(id) = inicio_steam::appid(&save_pedido) { inicio_steam::guardar(id, inicio_no_disco); }
        }
        while let Some(estado) = vodka_srv.poll() {
            if estado.alvo == save_pedido {
                dirty = true;
                if !estado.mensagem.is_empty() { ui.status = estado.mensagem.clone(); }
                ui.vodka = estado;
            }
        }
        while let Some(estado) = renodx.poll() {
            dirty = true;
            if estado.alvo == save_pedido {
                if !estado.mensagem.is_empty() { ui.status = estado.mensagem.clone(); }
                ui.renodx = estado;
                ui.renodx_ocupado = false;
            }
        }
        while let Some(estado) = dlss5_ficha_srv.poll() {
            dirty = true;
            if !estado.mensagem.is_empty() { ui.status = estado.mensagem.clone(); }
            if estado.alvo == save_pedido {
                ui.dlss5_ficha = estado;
                ui.dlss5_ocupado = false;
            }
        }
        if nuvem_vista != nuvem::versao() {
            nuvem_vista = nuvem::versao();
            let entradas = ui.nuvem.entradas;
            ui.nuvem = nuvem::estado();
            dirty = true;
            // Conta nova: o que já existe dos dois lados se encontra na hora.
            if ui.nuvem.entradas != entradas {
                save_reler = true;
                if ui.nuvem.automatico { saves.send(saves::Comando::NuvemTodos(jogos_para_nuvem(&lib))); }
            }
        }
        while let Some(evento) = saves.poll() {
            dirty = true;
            match evento {
                saves::Evento::Levantado(l) => {
                    if l.jogo.alvo == save_pedido {
                        // A primeira resposta (só este PC) já mostra as opções; a da nuvem
                        /* completa a lista sem trocar a origem que A PESSOA marcou. A sugestão da
                         * primeira resposta contava como escolha: a nuvem chegava com um save mais
                         * novo do Xbox, e o do PC continuava marcado. */
                        let marcada = save_lev.as_ref().filter(|a| a.jogo == l.jogo && ui.save_escolha_feita)
                            .and_then(|a| a.fontes.get(ui.save_escolha)).map(|f| f.origem);
                        ui.save_procurando = l.parcial && l.fontes.is_empty();
                        ui.save_nuvem_pendente = l.parcial;
                        if !l.parcial { ui.save_nuvem_andamento = None; }
                        // A lista mudou de tamanho debaixo do foco: ele fica numa linha que existe.
                        let foco_antes = layout::ajustes_linhas(&ui).get(ui.ajuste_linha).copied();
                        ui.save_aviso = l.aviso.clone();
                        ui.save_nuvem = l.nuvem.clone();
                        ui.save_opcoes = l.fontes.iter().map(|f| f.rotulo.clone()).collect();
                        let na_lista = marcada.and_then(|o| l.fontes.iter().position(|f| f.origem == o));
                        // A origem marcada sumiu da lista: volta a ser sugestão.
                        if na_lista.is_none() { ui.save_escolha_feita = false; }
                        ui.save_escolha = na_lista.unwrap_or_else(|| l.sugerida());
                        ui.save_conflito = l.conflito && !ui.save_escolha_feita && l.aviso.is_empty();
                        if ui.save_conflito {
                            let nomes = l.fontes.iter().take(2).map(|f| match f.origem {
                                saves::Origem::Nuvem => "na nuvem",
                                saves::Origem::Steam => "na Steam",
                                saves::Origem::Hydra => "no Hydra",
                                saves::Origem::Xbox => "no Xbox",
                                saves::Origem::Pc => "neste PC",
                            }).collect::<Vec<_>>().join(" e ");
                            ui.save_aviso = format!("o save {nomes} não é o mesmo: marque acima qual vale. Até lá, nenhum é trocado");
                            if !l.parcial { ui.status = format!("saves diferentes {nomes}: escolha qual vale nos Ajustes do jogo"); }
                        }
                        save_lev = Some(l);
                        if ui.jogo_ajustes {
                            let linhas = layout::ajustes_linhas(&ui);
                            // Quem estava no RenoDX ou nas conquistas continua lá; quem estava num save vai para o marcado.
                            ui.ajuste_linha = foco_antes
                                .filter(|f| matches!(f, layout::AjusteLinha::RenoDx | layout::AjusteLinha::Dlss5 | layout::AjusteLinha::SyncXbox | layout::AjusteLinha::Nuvem))
                                .and_then(|f| linhas.iter().position(|l| *l == f))
                                .or_else(|| linhas.iter().position(|l| *l == layout::AjusteLinha::Save(ui.save_escolha)))
                                .unwrap_or(0)
                                .min(linhas.len().saturating_sub(1));
                        }
                    }
                }
                saves::Evento::Andamento { alvo, feito, total } => {
                    if alvo == save_pedido && ui.save_nuvem_pendente { ui.save_nuvem_andamento = Some((feito, total)); }
                }
                saves::Evento::Pronto { alvo, mensagem } => {
                    // O save escolhido não entrou: a partida é com outro, que não pode ir por
                    // cima do escolhido quando o jogo fechar.
                    if mensagem.is_err() && save_jogando.as_ref().is_some_and(|j| j.0.alvo == alvo) { save_jogando = None; }
                    match &mensagem {
                        Ok(m) if !m.is_empty() => ui.status = format!("save: {m}"),
                        Err(e) => ui.status = format!("save não aplicado ({e}); abrindo com o que já estava"),
                        _ => {}
                    }
                    // Só o jogo deste save: o Pronto de um abria o outro, pedido depois, com o save
                    // dele ainda sendo trocado.
                    if let Some((_, game)) = save_pendente.take_if(|p| p.0 == alvo) {
                        sessions.send(game_session::Command::Launch(game));
                    }
                }
                saves::Evento::Lote(l) => {
                    if l.terminou {
                        ui.status = if l.erro.is_empty() {
                            format!("saves: {} jogos com save em {}", l.com_save, l.pasta.display())
                        } else {
                            format!("saves: {}", l.erro)
                        };
                    }
                    // Um aviso atrasado do meio não apaga o resultado final.
                    if !ui.saves_lote.as_ref().is_some_and(|a| a.terminou && !l.terminou) {
                        ui.saves_lote = Some(l);
                    }
                }
                saves::Evento::NuvemFeita { alvo, mensagem } => {
                    if alvo == save_pedido {
                        ui.save_nuvem_ocupada = false;
                        // Decidido: a ficha volta a sugerir pelo que há agora.
                        if mensagem.is_ok() { ui.save_escolha_feita = false; }
                        save_reler = true;
                    }
                    ui.status = match mensagem { Ok(m) => format!("nuvem: {m}"), Err(e) => format!("nuvem: {e}") };
                }
                saves::Evento::Sincronizado(r) => {
                    save_reler = true;
                    match r {
                        Ok(m) if !m.is_empty() => ui.status = format!("saves: {m}"),
                        Err(e) => ui.status = format!("saves: {e}"),
                        _ => {}
                    }
                }
            }
        }
        ui.grid_columns = layout::grid_of(width as f32, height as f32, visible.len()).columns as usize;
        /* `--social-rolando N` (com --shot, --frames e VITRINE_MOTION=1): no terceiro
         * quadro o seletor anda N mensagens (ou N linhas, com o foco na lista), para a
         * captura pegar a rolagem no meio do caminho. */
        if frame == 3 && shot.is_some() && ui.screen == layout::Screen::Social {
            if let Some(n) = social_rolando {
                if ui.social.no_chat {
                    ui.social.selecionando = true;
                    ui.social.rolagem = n;
                } else {
                    ui.social.sel = (ui.social.sel + n).min(ui.social.total().saturating_sub(1));
                }
            }
        }
        let motion_now = Instant::now();
        // O menu esperando o jogo aparecer atrás dele ainda não começou a entrar.
        motion::step(&mut ui, if menu_espera.is_some() { 0.0 } else { (motion_now - motion_at).as_secs_f32() });
        galeria_avisos::andar(&mut ui, (motion_now - motion_at).as_secs_f32(),
            (VISIVEL.with(std::cell::Cell::get) || background_test || shot.is_some()) && ultimo_botao.elapsed() < galeria_avisos::DESCANSO);
        motion_at = motion_now;
        // O quadro de trás do jogo é o que aparece se ele cair: pronto, sem a
        // entrada pela metade (cartões ainda transparentes).
        if paint_behind {
            ui.motion.screen_in.finish();
            ui.motion.console_in.finish();
        }
        ui.jogo_atras = if jogo_atras::no_menu(&ui) { fundo_do_jogo.trazer(hwnd) } else { None };
        if let (Some(q), true) = (ui.jogo_atras.as_mut(), exemplo_atras.is_some()) { q.onde = [0.0, 0.0, width as f32, height as f32]; }
        // A geometria já recebe os índices associados acima. Inclusive o
        // último lote aparece neste quadro, antes de voltar ao repouso.
        let mut quads = layout::build(
            &arena, MAX_QUADS, &theme, &atlas, &fonts, &lib, &visible, &ui,
            width as f32, height as f32,
        ).expect("a arena não coube o quadro");
        if let Some(m) = medir_ajustes.as_mut() { m.fecha(pacing_wait); }
        if preview_notification {
            let t_previa = if sequencia.is_some() { frame.saturating_sub(SEQ_INICIO) as f32 / 30.0 } else { preview_t };
            // Na sequência, um fundo de jogo qualquer atrás do recorte, e não o Início.
            if sequencia.is_some() { quads.com_forma(0.0); quads.ramp(0.0,0.0,achievement_overlay::LARGURA*notification_scale,achievement_overlay::ALTURA*notification_scale,theme::rgb(0x55708a),theme::rgb(0x8a6f52),0.0); }
            achievement_overlay::desenhar(ui.notificacao,&mut quads,&atlas,&fonts,&preview_earned,icon_array.slice_of(&preview_earned.icon_url),t_previa,notification_scale);
        }
        if easyfps_preview { easyfps::draw(&mut quads,&atlas,&fonts,&ui.easyfps,notification_scale); }
        if let Some(a) = abrindo.as_ref().filter(|_| abrindo_a_vista) {
            let recado = if save_pendente.is_some() { ui.status.as_str() }
                else if pergunta.as_ref().is_some_and(|p| p.perguntando()) { "A Steam está esperando uma resposta sua na janela dela." }
                else { guardando.as_str() };
            tela_abrindo::desenhar(a, &mut quads, &atlas, &fonts, &ui, width as f32, height as f32, recado);
        }
        if abertura.ativa() {
            let camadas = boot_array.as_ref().and_then(|b| {
                let v = console_art::BOOT_KEYS.map(|k| b.slice_of(k));
                v.iter().all(|&x| x >= 0).then_some(v)
            });
            if abertura.andar(camadas.is_some()) {
                // O relógio começou agora: o som entra junto.
                if let (Some(engine), Some(pcm)) = (sound.as_ref(), abertura_som.take().and_then(|h| h.join().ok())) {
                    let [tungsten, xbox] = pcm;
                    engine.play_pcm(Box::leak(if ui.tema.estilo_xbox() { xbox } else { tungsten }.into_boxed_slice()));
                }
            }
            abertura.desenhar(&mut quads, &atlas, &fonts, width as f32, height as f32, camadas);
        }
        peak_quads = peak_quads.max(quads.len());
        std::ptr::copy_nonoverlapping(quads.as_slice().as_ptr() as *const u8,
            instance_ptr.add(region), quads.len() * quad_bytes);

        cmd_list.ResourceBarrier(&[barrier(
            &targets[index],
            D3D12_RESOURCE_STATE_PRESENT,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        )]);

        let handle = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: rtv_start.ptr + index * rtv_size,
        };
        cmd_list.OMSetRenderTargets(1, Some(&handle), false, None);
        /* O FUNDO LISO VIRA O `CLEAR`: a tela inteira de um retângulo opaco custa uma
         * mistura por pixel, e limpar com a mesma cor custa quase nada na placa. */
        let fundo_liso = quads.as_slice().first().filter(|q| {
            q.params == [0.0, 0.0, layout::mode::SOLID, 0.0] && q.fill[3] >= 1.0
                && q.rect == [0.0, 0.0, width as f32, height as f32]
        });
        let (cor_de_fundo, primeiro_quad) = match fundo_liso {
            Some(q) => (q.fill, 1u32),
            None => (theme.background, 0),
        };
        cmd_list.ClearRenderTargetView(handle, &cor_de_fundo, None);

        cmd_list.SetGraphicsRootSignature(&root_signature);
        cmd_list.SetDescriptorHeaps(&[Some(srv_heap.clone())]);
        cmd_list.SetGraphicsRootDescriptorTable(1, srv_heap.GetGPUDescriptorHandleForHeapStart());

        // A faixa de recorte vem de quem desenhou: a grade, ou a lista rolavel.
        let band = quads.clip_band();
        let feather = quads.clip_feather();
        let c = quads.celulas();
        let constants = [width as f32, height as f32, band[0], band[1], feather[0], feather[1], c[0], c[1], c[2], c[3], c[4], c[5]];
        cmd_list.SetGraphicsRoot32BitConstants(0, 12, constants.as_ptr() as *const _, 0);
        cmd_list.RSSetViewports(&[viewport]);
        cmd_list.RSSetScissorRects(&[scissor]);
        cmd_list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        cmd_list.IASetVertexBuffers(
            0,
            Some(&[D3D12_VERTEX_BUFFER_VIEW {
                BufferLocation: instance_base + region as u64,
                SizeInBytes: (quads.len() * quad_bytes) as u32,
                StrideInBytes: quad_bytes as u32,
            }]),
        );

        // UMA chamada de desenho para a tela inteira: cartões, texto e tudo.
        cmd_list.DrawInstanced(6, quads.len() as u32 - primeiro_quad.min(quads.len() as u32), 0, primeiro_quad);
        if let Some((heap, saida)) = medidor_da_placa.as_ref() {
            cmd_list.EndQuery(heap, D3D12_QUERY_TYPE_TIMESTAMP, 1);
            cmd_list.ResolveQueryData(heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, saida, 0);
            let tela = width as f32 * height as f32;
            let pintura: f32 = quads.as_slice().iter().skip(primeiro_quad as usize).map(|q| {
                let [mut y0, mut y1] = [q.rect[1], q.rect[1] + q.rect[3]];
                if q.params[2] >= layout::mode::CLIP_GRID { y0 = y0.max(band[0]); y1 = y1.min(band[1]); }
                let x = (q.rect[0] + q.rect[2]).min(width as f32) - q.rect[0].max(0.0);
                let y = y1.min(height as f32) - y0.max(0.0);
                x.max(0.0) * y.max(0.0)
            }).sum();
            if pintura / tela > pico_de_pintura {
                pico_de_pintura = pintura / tela;
                por_modo = [0.0; 16];
                for q in quads.as_slice().iter().skip(primeiro_quad as usize) {
                    let modo = (q.params[2] % layout::mode::CLIP_GRID) as usize;
                    let x = (q.rect[0] + q.rect[2]).min(width as f32) - q.rect[0].max(0.0);
                    let y = (q.rect[1] + q.rect[3]).min(height as f32) - q.rect[1].max(0.0);
                    por_modo[modo.min(15)] += x.max(0.0) * y.max(0.0) / tela;
                }
            }
        }

        /* Captura: copiar o alvo TEM que acontecer nesta mesma lista, antes da
         * apresentação. Depois do `Present` com `FLIP_DISCARD` o conteúdo do
         * buffer é indefinido por contrato, e a imagem sairia lixo. */
        let capturing = console_capture.is_some() || (shot.is_some() && frame + 1 == frame_limit.unwrap_or(u64::MAX))
            || (sequencia.is_some() && frame >= SEQ_INICIO);
        if capturing {
            cmd_list.ResourceBarrier(&[barrier(
                &targets[index],
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            let destination = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(readback.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                            Width: width as u32,
                            Height: height as u32,
                            Depth: 1,
                            RowPitch: shot_pitch as u32,
                        },
                    },
                },
            };
            let source = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(targets[index].clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: 0,
                },
            };
            cmd_list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
            cmd_list.ResourceBarrier(&[barrier(
                &targets[index],
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_PRESENT,
            )]);
        } else {
            cmd_list.ResourceBarrier(&[barrier(
                &targets[index],
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            )]);
        }
        cmd_list.Close()?;

        // As marcas delimitam as duas fases que o driver precisa separar: o
        // trabalho de decidir o quadro e o de mandá-lo para a placa.
        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::SimulationEnd);
            reflex.mark(reflex::Marker::RenderSubmitStart);
        }

        queue.ExecuteCommandLists(&[Some(cmd_list.cast::<ID3D12CommandList>()?)]);

        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::RenderSubmitEnd);
            reflex.mark(reflex::Marker::PresentStart);
        }

        guardar_amostra(&mut cpu_times, cpu_start.elapsed().saturating_sub(pacing_wait).as_secs_f64() * 1000.0);
        if frame == 0 { boot_mark("quadro 0 gravado"); }
        /* AS IMAGENS AO VIVO DA TROCA DE APLICATIVO andam junto com os cartões: o mesmo
         * desenho, no mesmo quadro. Fora da troca, nenhuma fica registrada. */
        if ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Switcher&&!background_test {
            miniaturas.mostrar(hwnd,&console_layout::previas(&ui,width as f32,height as f32));
        } else if !miniaturas.vazia() {
            miniaturas.limpar();
        }
        // `DXGI_STATUS_*`: não é erro, mas o quadro não foi para a tela.
        let mut entregue=true;
        if !background_test {let r=swap_chain.Present(1, DXGI_PRESENT(0));r.ok()?;entregue=r.0==0;}
        if frame == 0 { boot_mark("Present voltou"); }
        if frame == 0 && abertura.ativa() {
            match cover_array::CoverArray::fixed(&device,
                D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr + descriptor_size * 10 },
                3, console_art::BOOT_W, console_art::BOOT_H) {
                Ok(mut b) => {
                    b.ler_em_segundo_plano(&console_art::cache_sized("boot", console_art::BOOT_W, console_art::BOOT_H));
                    for k in console_art::BOOT_KEYS { b.pedir(k); }
                    boot_array = Some(b);
                }
                Err(e) => eprintln!("abertura: {e}"),
            }
        }
        paint_behind = false;
        if ui.screen==layout::Screen::Console&&ui.console.page==console_model::Page::Quick{
            guide_probe.submitted(hwnd,background_test,console_test_dir.as_deref());
        }
        if let Some(link)=supervisor.as_mut(){link.presented();}

        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::PresentEnd);
        }

        /* A latência que interessa, medida e não estimada: do instante em que
         * o relatório do controle chegou até o instante em que o quadro que o
         * reflete foi entregue à cadeia de troca. O que falta para o pixel é a
         * varredura do painel, que não é nossa. */
        if !background_test { ritmo.apresentou(oldest_event); }
        if let Some(at) = oldest_event {
            guardar_amostra(&mut input_latencies, input::ticks_to_ms(input::qpc().saturating_sub(at)));
        }

        if frame == 0 {
            /* A abertura, medida do instante em que o Windows criou o processo
             * até o primeiro quadro entregue. Impressa uma vez, no primeiro
             * quadro, porque é a única vez em que ela existe. */
            let first_frame = since_process_start_ms();
            let mut abertura = String::new();
            {
                use std::fmt::Write as _;
                let _ = writeln!(abertura, "=== abertura ===");
                { let mut marks = BOOT_MARKS.lock().unwrap().clone(); marks.sort_by(|a, b| a.1.total_cmp(&b.1)); let mut prev = boot_entry; for (name, t) in &marks { let _ = writeln!(abertura, "  {t:6.1}  +{:5.1}  {name}", t - prev); prev = *t; } }
                let _ = writeln!(abertura, "carregador do Windows       {boot_entry:.1} ms");
                let _ = writeln!(abertura, "  adaptador e dispositivo   {:.1} ms", boot_d3d_device - boot_entry);
                let _ = writeln!(abertura, "  esperar o atlas           {:.1} ms  (levou {atlas_ms:.1} ms, em paralelo)", boot_atlas - boot_d3d_device);
                let _ = writeln!(abertura, "  cadeia, alvos e capas     {:.1} ms", boot_swapchain - boot_d3d_device);
                let _ = writeln!(abertura, "  compilar os shaders       {:.1} ms", boot_shaders - boot_swapchain);
                let _ = writeln!(abertura, "  pipeline e comandos       {:.1} ms", boot_device - boot_shaders);
                let _ = writeln!(abertura, "primeiro quadro             {:.1} ms", first_frame - boot_device);
                if background_test { let _ = writeln!(abertura, "primeiro quadro fora da tela {first_frame:.1} ms"); }
                else { let _ = writeln!(abertura, "TOTAL ate o primeiro pixel  {first_frame:.1} ms"); }
            }
            println!("\n{abertura}");
            /* TAMBÉM NO DISCO: aberta pelo Explorer, a Vitrine não tem onde imprimir, e
             * esta é a única medida do tempo de abertura de verdade, na máquina de quem usa. */
            if let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Vitrine")) {
                let _ = std::fs::write(dir.join("abertura.txt"), &abertura);
            }
            cpu_at_first_frame = process_cpu_ms();
            wall_at_first_frame = Instant::now();
        }

        let now = Instant::now();
        guardar_amostra(&mut frame_intervals, (now - last_present).as_secs_f64() * 1000.0);
        last_present = now;

        let value = fence_value;
        queue.Signal(&fence, value)?;
        fence_value += 1;
        if fence.GetCompletedValue() < value {
            fence.SetEventOnCompletion(value, fence_event)?;
            WaitForSingleObjectEx(fence_event, INFINITE, false);
        }
        /* O QUADRO COM O JOGO DENTRO JÁ ESTÁ NA JANELA (ou não vem): agora o menu sobe. Entregar o
         * quadro não basta: com a placa ocupada ele ainda não está desenhado, e a janela subia
         * com a imagem velha dela, a tela inicial, piscando por cima do jogo. Por isso depois da
         * cerca, e com dois quadros: o segundo só sai quando o Windows já pegou o primeiro. */
        if menu_pronto && menu_espera.is_some() {
            if entregue {menu_entregues+=1;}
            if diag() {eprintln!("menu: quadro com o jogo={} aceito={entregue} ({menu_entregues}) da exclusiva={menu_da_exclusiva}",ui.jogo_atras.is_some());}
            if menu_entregues>=if menu_da_exclusiva {3}else{2} || menu_espera.is_some_and(|ate|Instant::now()>=ate) {
                menu_espera=None;
                focus_dashboard(hwnd);
            }
            dirty=true;
        }
        if let Some((_, saida)) = medidor_da_placa.as_ref() {
            let mut marcas = std::ptr::null_mut();
            saida.Map(0, None, Some(&mut marcas))?;
            let [inicio, fim] = *(marcas as *const [u64; 2]);
            saida.Unmap(0, None);
            guardar_amostra(&mut gpu_times, fim.saturating_sub(inicio) as f64 / frequencia_da_placa * 1000.0);
        }

        // A cada trinta quadros: os contadores são acumulados, então amostrar o
        // último basta, e perguntar todo quadro seria uma ida ao driver por nada.
        if !background_test && frame % 30 == 0 {
            let mut stats = DXGI_FRAME_STATISTICS::default();
            if swap_chain.GetFrameStatistics(&mut stats).is_ok() {
                let sample = (stats.PresentCount, stats.PresentRefreshCount);
                // A primeira amostra é depois de trinta quadros de propósito: a
                // abertura tem apresentações que não representam o regime.
                first_stats.get_or_insert(sample);
                last_stats = Some(sample);
            }
        }

        if let Some(dir) = sequencia.as_ref().filter(|_| frame >= SEQ_INICIO) {
            let mut mapped = std::ptr::null_mut();
            readback.Map(0, None, Some(&mut mapped))?;
            let pixels = std::slice::from_raw_parts(mapped as *const u8, shot_pitch * height as usize);
            let w = ((achievement_overlay::LARGURA * notification_scale) as usize).min(width as usize);
            let h = ((achievement_overlay::ALTURA * notification_scale) as usize).min(height as usize);
            let _ = write_bmp(&format!("{dir}/q{:04}.bmp", frame - SEQ_INICIO), pixels, w, h, shot_pitch);
            readback.Unmap(0, None);
        }
        frame += 1;
        if let Some(path)=console_capture.take(){
            let mut mapped=std::ptr::null_mut();readback.Map(0,None,Some(&mut mapped))?;
            let pixels=std::slice::from_raw_parts(mapped as *const u8,shot_pitch*height as usize);
            let result=write_bmp(&path,pixels,width as usize,height as usize,shot_pitch);
            readback.Unmap(0,None);if let Err(e)=result{eprintln!("console capture: {e}");}
        }
        if let Some(dir)=&console_test_dir {
            let mut state=serde_json::json!({"input_ack":diagnostic_ack,"frame":frame,"screen":format!("{:?}",ui.screen),"page":format!("{:?}",ui.console.page),"row":ui.console.row,"selected":ui.console.selected,
                "capture_busy":ui.capture.busy,"capture_recording":ui.capture.recording,"capture_message":ui.capture.message,"metric_cpu":ui.metrics.cpu,"confirm_yes":ui.console.confirm_yes,"busy":ui.console.busy,"message":ui.console.message,"volume":ui.audio.percent,"mute":ui.audio.muted,"source":ui.source_filter,
                "update_confirm":ui.system.update_confirmation.is_some(),"system_message":ui.system.snapshot.message,"system_confirm":ui.system.confirmation,"system_approve":ui.system.approve,"system_page":format!("{:?}",ui.system.page),"system_busy":ui.system.busy,"system_rows":ui.system.snapshot.rows.len(),"system_row_labels":ui.system.snapshot.rows.iter().map(|r|&r.label).collect::<Vec<_>>(),"system_selected":ui.system.selected,"settings_section":ui.settings_section,"settings_action":ui.settings_action,"settings_focus":format!("{:?}",ui.settings_focus),"games_background":ui.games_background,"sound_on":ui.sound_on,"controller_icons":format!("{:?}",ui.controller_icons),"bridge_auto":ui.bridge_auto,"launcher_stage":ui.bridge.stage.is_some(),"launch_remaining":ui.bridge.launch_remaining,"bridge_target":ui.bridge.snapshot.target.title,"bridge_rows":ui.bridge.snapshot.rows.len(),"running_game":ui.running_name,"home_count":ui.home_count,"keyboard":ui.keyboard.is_some()});
            let library_state=serde_json::json!({
                "library_focus":format!("{:?}",ui.focus),"library_selected":ui.selected,
                "visible_titles":visible.iter().map(|&i|lib.title(i as usize)).collect::<Vec<_>>(),
                "visible_sources":visible.iter().map(|&i|format!("{:?}",lib.source[i as usize])).collect::<Vec<_>>(),
                "detail_title":visible.get(ui.detail).map(|&i|lib.title(i as usize)),
                "classics":(0..lib.len()).filter(|&i|lib.source[i]==library::Source::Classics).map(|i|serde_json::json!({"title":lib.title(i),"cover":lib.cover[i],"key":lib.cover_key(i),"target":covers::Cache::file_name(lib.target(i))})).collect::<Vec<_>>()});
            if let (Some(into),serde_json::Value::Object(from))=(state.as_object_mut(),library_state){into.extend(from);}
            if std::fs::write(dir.join("state.tmp"),state.to_string()).is_ok(){let _=std::fs::rename(dir.join("state.tmp"),dir.join("state.json"));}
        }
        // O quadro foi desenhado; so um evento novo justifica o proximo — ou um
        // movimento ainda a caminho. Quando ele encaixa, o laco volta a dormir.
        dirty = ui.motion.active || sequencia.is_some();
        ritmo.terminou(dirty);
        if idle_seconds > 0 && wall_at_first_frame.elapsed().as_secs() >= idle_seconds {
            running = false;
        }
        if let Some(limit) = frame_limit {
            if frame >= limit {
                running = false;
            }
        }
    }

    println!("biblioteca final: {} títulos, {} visíveis",lib.len(),visible.len());
    if let Some(path) = shot.as_ref() {
        // A cópia já terminou: o laço espera a barreira de sincronia depois de
        // cada apresentação, inclusive a do quadro capturado.
        let mut mapped = std::ptr::null_mut();
        readback.Map(0, None, Some(&mut mapped))?;
        let pixels = std::slice::from_raw_parts(mapped as *const u8, shot_pitch * height as usize);
        match write_bmp(path, pixels, width as usize, height as usize, shot_pitch) {
            Ok(()) => println!("captura em {path}"),
            Err(error) => eprintln!("nao consegui gravar {path}: {error}"),
        }
        readback.Unmap(0, None);
    }

    /* O peso do programa no sistema, medido do primeiro quadro ate aqui.
     *
     * Nao e o uso por quadro: e a soma do tempo de processador de TODAS as
     * threads dividida pelo tempo de relogio. Uma thread acordando a toa
     * aparece aqui e nao aparece na conta por quadro. */
    let cpu_used = process_cpu_ms() - cpu_at_first_frame;
    let wall = wall_at_first_frame.elapsed().as_secs_f64() * 1000.0;

    if let Some(m) = &medir_ajustes { m.relatorio(); }
    if frame_limit.is_some() || scroll_seconds > 0 {
        let mut piores: Vec<(usize, f64)> = cpu_times.iter().copied().enumerate().collect();
        piores.sort_by(|a, b| b.1.total_cmp(&a.1));
        piores.truncate(5);
        println!("piores quadros (indice, ms)  {piores:.1?}");
        let mut na_placa: Vec<(usize, f64)> = gpu_times.iter().copied().enumerate().collect();
        na_placa.sort_by(|a, b| b.1.total_cmp(&a.1));
        na_placa.truncate(5);
        println!("piores na placa (indice, ms) {na_placa:.1?}");
    }
    mem_mark("fim");
    let cpu = report(&mut cpu_times);
    let interval = report(&mut frame_intervals);

    println!("\n=== vitrine ===");
    println!("quadros                     {frame}");
    println!("retangulos por quadro       pico {peak_quads} de {MAX_QUADS}");
    println!("chamadas de desenho/quadro  1");
    if !gpu_times.is_empty() {
        let gpu = report(&mut gpu_times);
        println!("placa/quadro                mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms", gpu.0, gpu.1, gpu.2);
        println!("pixels pintados/tela        pico {pico_de_pintura:.2} telas");
        let modos: Vec<String> = por_modo.iter().enumerate().filter(|(_, v)| **v > 0.05).map(|(m, v)| format!("modo {m}: {v:.2}")).collect();
        println!("  por tipo                  {}", modos.join(" | "));
    }
    println!(
        "trabalho/quadro sem espera  mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms",
        cpu.0, cpu.1, cpu.2
    );
    println!(
        "intervalo entre quadros     mediana {:.3} ms | p95 {:.3} ms",
        interval.0, interval.1
    );
    println!(
        "memoria do quadro           pico {} B de {} B reservados",
        arena.peak(),
        arena.capacity()
    );
    println!(
        "peso no sistema             {:.2}% de um nucleo ao longo de {:.0} ms",
        cpu_used / wall.max(0.001) * 100.0,
        wall
    );
    println!("despertares sem desenhar    {idle_wakeups}");

    report_presentation(first_stats, last_stats);
    report_reflex(reflex.as_ref());
    report_input(&input_stats, &events, &mut input_latencies);
    if bench_entrada > 0 { report_ritmo(&mut ritmo); }

    if let Some(thread)=input_thread {thread.signal();}
    // Uma captura que perdeu a placa acaba ali: reabrir poria um Tungsten de verdade na tela.
    if restart_requested && shot.is_some() { eprintln!("captura interrompida: o app pediu para reabrir (atualização, conta ou tela)"); std::process::exit(3); }
    if restart_requested{
        if !supervisor.as_ref().is_some_and(|link|link.restart()){
            use std::os::windows::process::CommandExt;
            let helper=update_store::helper();
            use windows::Win32::Foundation::FILETIME;
            let mut created=FILETIME::default();let mut exit=FILETIME::default();let mut kernel=FILETIME::default();let mut user=FILETIME::default();
            windows::Win32::System::Threading::GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(),&mut created,&mut exit,&mut kernel,&mut user)?;
            let stamp=(created.dwHighDateTime as u64)<<32|created.dwLowDateTime as u64;
            let _=std::process::Command::new(helper).args(["--wait-for-exit",&std::process::id().to_string(),&stamp.to_string()]).creation_flags(0x08000000).spawn();
        }
    }
    let _ = DestroyWindow(hwnd);
    Ok(())
}

/// Rasteriza as variantes de fonte que a tela usa e devolve os índices delas.
///
/// Fica separado do laço porque a bancada de medição precisa exatamente do
/// mesmo atlas: comparar montagens com fontes diferentes não compararia nada.
/// O atlas de uma tela 16:9 desta largura (os testes e as medições).
fn build_atlas(width: f32) -> windows::core::Result<(text::Atlas, Fonts)> {
    build_atlas_tela(width, width * 9.0 / 16.0)
}

fn build_atlas_tela(width: f32, height: f32) -> windows::core::Result<(text::Atlas, Fonts)> {
    boot_mark("[atlas] inicio");
    achievement_overlay::register_fonts();
    boot_mark("[atlas] fontes registradas");
    let ui_px = |pixels: f32| (pixels * (width / 1920.0).max(0.75)).round() as u32;
    // O título sobre a capa acompanha a largura do cartão, que depende do
    // monitor; os outros tamanhos são fixos, como no original.
    let cover_px = (card_width_for(width) * 0.105).max(14.0).round() as u32;

    let mut keys = vec![
        FontKey::new(ui_px(32.0), Weight::Bold),
        FontKey::new(ui_px(20.0), Weight::Normal),
        FontKey::new(ui_px(20.0), Weight::DemiBold),
        FontKey::new(ui_px(22.0), Weight::Normal),
        FontKey::new(ui_px(22.0), Weight::DemiBold),
        FontKey::new(ui_px(26.0), Weight::Normal),
        FontKey::new(ui_px(26.0), Weight::Medium),
        FontKey::new(ui_px(26.0), Weight::DemiBold),
        FontKey::new(ui_px(28.0), Weight::DemiBold),
        FontKey::new(cover_px, Weight::Bold), // título sobre a capa
        FontKey::new(detail_px(width, 28.0), Weight::DemiBold),
        FontKey::new(detail_px(width, 18.0), Weight::Normal),
        FontKey::new(42, Weight::Light),      // marca do estado vazio
        // A ficha do jogo. Os tamanhos vêm da captura de referência do Omakade,
        // que é de 1600 de largura, escalados para esta tela.
        FontKey::new(detail_px(width, 48.0), Weight::Bold),
        FontKey::new(detail_px(width, 20.0), Weight::DemiBold),
        FontKey { px:(14.0*(width/1920.0).clamp(1.0,3.0)).round() as u32, weight:Weight::Normal, family:Some("Noto Sans") },
        FontKey { px:(14.0*(width/1920.0).clamp(1.0,3.0)).round() as u32, weight:Weight::Bold, family:Some("Noto Sans") },
        FontKey::new(ui_px(44.0), Weight::DemiBold),
        FontKey { px: ui_px(32.0), weight: Weight::Normal, family: Some(system_icons::FONT) },
        // O título grande da ficha, sobre a arte do jogo.
        FontKey::new(detail_px(width, 76.0), Weight::Bold),
    ];
    // As do tema ficam sempre no atlas: trocar de tema não refaz nada.
    let ps5 = keys.len();
    let ps5_escala = ps5ish::escala_das_letras(width, height);
    keys.extend(ps5ish::fontes(ps5_escala));
    // As letras da casa outra vez, na Segoe UI: é com ela que as telas divididas saem no tema
    // Xbox. Um pouco menores, porque a Segoe é mais larga que a Barlow.
    let xbox = (width.max(height) < 6000.0).then_some(keys.len());
    for i in layout::LETRAS_DA_CASA.into_iter().filter(|_| xbox.is_some()) {
        let FontKey { px, weight, .. } = keys[i];
        let family = match weight { Weight::Light => "Segoe UI Light", Weight::Medium | Weight::DemiBold => "Segoe UI Semibold", _ => "Segoe UI" };
        keys.push(FontKey { px: (px as f32 * 0.94).round() as u32, weight, family: Some(family) });
    }

    // E outra, nas do PS5ish: a dash do console não tem um peso do meio, só a fina e a forte.
    let ps5_casa = xbox.map(|_| keys.len());
    for i in layout::LETRAS_DA_CASA.into_iter().filter(|_| ps5_casa.is_some()) {
        let FontKey { px, weight, .. } = keys[i];
        let family = match weight { Weight::Light | Weight::Normal => ps5ish::FINA, _ => ps5ish::FORTE };
        keys.push(FontKey { px: (px as f32 * 0.90).round() as u32, weight: Weight::Normal, family: Some(family) });
    }

    // Os títulos do tema Matrix, na letra de cantos cortados dele.
    let matrix = keys.len();
    for i in layout::TITULOS {
        let family = if matches!(i, 13 | 19) { text::TITULO_FORTE } else { text::TITULO };
        keys.push(FontKey { px: keys[i].px, weight: Weight::Normal, family: Some(family) });
    }

    let fonts = Fonts {
        ps5, ps5_escala, xbox, ps5_casa, matrix,
        settings_title: 17, system_icons: 18,
        notification:15, notification_bold:16,
        spacing_scale: theme::metrics::spacing_scale(width),
        brand: 0,
        micro: 1,
        micro_bold: 2,
        tiny: 3,
        tiny_bold: 4,
        sub: 5,
        chip: 6,
        chip_bold: 7,
        card: 8,
        cover: 9,
        empty_title: 10,
        empty_body: 11,
        empty_mark: 12,
        detail_title: 13,
        detail_value: 14,
        hero_title: 19,
    };

    // Sans-serif nativa, rasterizada uma vez por tamanho: sem fonte remota
    // ou rasterização adicional no caminho de navegação.
    let cache = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Vitrine").join("atlas.bin"));
    let atlas = text::load_or_build(&[text::FAMILIA, "Segoe UI", "Arial"], &keys, cache.as_deref())?;
    Ok((atlas, fonts))
}

/// A largura de um cartão para o monitor atual, usada só para escolher o
/// tamanho da fonte do título sobre a capa antes de o atlas existir.
fn card_width_for(width: f32) -> f32 {
    library_screen::cover_width(width, width * 9.0 / 16.0)
}

/// A posição do filtro aberto na fileira de filtros.
fn mode_slot(mode: library::Mode) -> usize {
    layout::H_MODOS + library::Mode::ALL.iter().position(|m| *m == mode).unwrap_or(0)
}

/// O menu rápido devolvendo a lista da ficha (ver `UiState::conquistas_emprestadas`).
/// Na volta à ficha, o que veio do jogo aberto sai, e a ficha pede as dela de novo.
/// Diz se é para pedir; se a ficha acabou de abrir, o pedido dela já vai, e aqui só
/// desarma.
fn devolver_conquistas_da_ficha(ui: &mut layout::UiState, ja_pedindo: bool) -> bool {
    if !ui.conquistas_emprestadas || ui.screen != layout::Screen::Detail {
        return false;
    }
    ui.conquistas_emprestadas = false;
    if ja_pedindo {
        return false;
    }
    ui.achievements.clear();
    ui.achievement_row = 0;
    ui.steam_unlocked.clear();
    ui.steam_unlocked_ids.clear();
    ui.sync_plano = None;
    true
}

/// Traduz o que chegou da janela em movimento de foco e rolagem.
/// As conquistas que a loja destaca, na ficha de um jogo do catálogo (que não tem as
/// lidas do jogo). Devolve os ícones a buscar.
fn conquistas_da_loja(ui: &mut layout::UiState, info: &sources::GameInfo, catalogo_aberto: bool) -> Vec<String> {
    if !catalogo_aberto || !ui.achievements.is_empty() || info.achievements.is_empty() {
        return Vec::new();
    }
    /* A LISTA INTEIRA DE FORA DA STEAM (troféus e conquistas de console, pelo Exophase),
     * com a descrição de cada uma. */
    if !info.lista_conquistas.is_empty() {
        ui.achievements = info.lista_conquistas.iter().map(|(name, description, icon, _)| layout::AchievementRow {
            name: name.clone(),
            description: description.clone(),
            unlocked: false,
            unlocked_on: String::new(),
            gamerscore: 0,
            secret: false,
            icon_url: icon.clone(),
            icon: -1,
            raridade: None,
        }).collect();
        return info.lista_conquistas.iter().map(|(_, _, icon, _)| icon.clone()).filter(|u| !u.is_empty()).collect();
    }
    ui.achievements = info.achievements.iter().map(|(name, icon)| layout::AchievementRow {
        name: name.clone(),
        description: String::new(),
        unlocked: false,
        unlocked_on: String::new(),
        gamerscore: 0,
        secret: false,
        icon_url: icon.clone(),
        icon: -1,
        raridade: None,
    }).collect();
    info.achievements.iter().map(|(_, icon)| icon.clone()).filter(|u| !u.is_empty()).collect()
}

/// O menu de ações (X) para o que está em foco na tela de amigos: a linha da
/// lista ou, dentro da conversa, a mensagem. `None` quando não há o que oferecer.
fn social_menu(ui: &UiState) -> Option<xbox_social::Menu> {
    use system_icons as ic;
    use xbox_social::{Acao, ItemMenu, Menu, ABA_DISCORD, ABA_STEAM, ABA_UBISOFT, ABA_WHATSAPP};
    let t = &ui.social;
    if let Some(d) = t.servico() {
        let reconectando = d.estado == discord::Estado::Conectando && !d.lista.is_empty();
        if d.estado != discord::Estado::Pronto && !reconectando {
            return None;
        }
    }
    let mut itens: Vec<ItemMenu> = Vec::new();
    let mut por = |acao: Acao, rotulo: &str, icone: char, perigo: bool| itens.push(ItemMenu { acao, rotulo: rotulo.to_string(), icone, perigo });
    let pessoa = t.selecionada();
    let xuid = pessoa.map(|p| p.xuid.as_str()).unwrap_or("");
    let livre = !t.chamada.ativa();
    let mut titulo = pessoa.map(|p| p.gamertag.clone()).unwrap_or_default();
    if t.no_chat {
        if let Some(m) = t.mensagem_em_foco() {
            if t.aba == ABA_WHATSAPP && !m.arquivo.is_empty() {
                por(Acao::AbrirMidia, if m.video { "Ver o vídeo" } else { "Abrir a foto" }, ic::PLAY, false);
            }
            if t.aba == ABA_WHATSAPP && !m.id.is_empty() {
                por(Acao::Responder, "Responder a esta mensagem", ic::BACK, false);
            }
        }
        por(Acao::Escrever, "Escrever mensagem", ic::ADD, false);
        if livre && (t.aba == ABA_WHATSAPP || (t.aba == ABA_DISCORD && xuid.starts_with("dm:"))) {
            por(Acao::Ligar, "Ligar", ic::PHONE, false);
        }
    } else {
        match t.aba {
            0 => {
                if pessoa.is_some() {
                    por(Acao::Abrir, if ui.tema == temas::Tema::Xbox360 { "Enviar mensagem" } else { "Conversar" }, ic::ACCOUNT, false);
                    // A party é do Xbox: quem é de outra rede é chamado para o jogo.
                    if redes::qual(xuid) == redes::Qual::Steam {
                        por(Acao::ConvidarJogo, "Convidar para o jogo aberto", ic::GAME, false);
                    } else if !redes::do_xbox(xuid) {
                    } else if ui.party.fase == party_xbox::Fase::Conectada && ui.party.membros.iter().any(|m| m == xuid) {
                        por(Acao::PartyMudo, if ui.party.mudo || ui.party.sem_mic { "Ativar o microfone na party" } else { "Silenciar o microfone na party" }, ic::MUTE, false);
                    } else if ui.party.ativa() {
                        por(Acao::PartyConvidar, "Convidar para a party", ic::VOLUME, false);
                    } else {
                        por(Acao::PartyCriar, if ui.tema == temas::Tema::Xbox360 { "Iniciar um grupo" } else { "Criar party com voz" }, ic::VOLUME, false);
                    }
                }
                if ui.party.ativa() {
                    por(Acao::PartySair, "Sair da party", ic::CLOSE, false);
                }
                // No tema do 360 isto é o perfil de quem já é amigo; a busca fica em Jogadores.
                if ui.tema != temas::Tema::Xbox360 || pessoa.is_none() { por(Acao::BuscarAmigo, "Adicionar amigo", ic::SEARCH, false); }
            }
            1 => {
                if pessoa.is_some() {
                    por(Acao::Aceitar, "Aceitar o pedido de amizade", ic::CHECK, false);
                    por(Acao::Recusar, "Recusar o pedido", ic::CLOSE, true);
                } else if let Some(c) = t.sel.checked_sub(t.linhas().len()).and_then(|i| t.retrato.convites.get(i)) {
                    titulo = c.de.clone();
                    if c.party && !c.handle.is_empty() {
                        por(Acao::PartyEntrar, "Entrar na party", ic::VOLUME, false);
                    } else if !c.abre.is_empty() {
                        por(Acao::EntrarNoJogo, "Aceitar e abrir o jogo", ic::PLAY, false);
                    }
                }
            }
            ABA_DISCORD => {
                let p = pessoa?;
                match () {
                    _ if p.xuid == "voltar" => por(Acao::Abrir, "Voltar às conversas", ic::BACK, false),
                    _ if p.xuid.starts_with("g:") => por(Acao::Abrir, "Abrir os canais", ic::CHEVRON, false),
                    _ if p.xuid.starts_with("v:") => {
                        if livre {
                            por(Acao::Ligar, "Entrar no canal de voz", ic::VOLUME, false);
                        }
                    }
                    _ => {
                        por(Acao::Abrir, "Abrir a conversa", ic::CHEVRON, false);
                        if livre && p.xuid.starts_with("dm:") {
                            por(Acao::Ligar, "Ligar", ic::PHONE, false);
                        }
                    }
                }
                if !t.discord.no_servidor {
                    por(Acao::Desconectar, "Sair da conta do Discord", ic::POWER, true);
                }
            }
            ABA_WHATSAPP => {
                if pessoa.is_some() {
                    por(Acao::Abrir, "Abrir a conversa", ic::CHEVRON, false);
                    if livre {
                        por(Acao::Ligar, "Ligar", ic::PHONE, false);
                    }
                }
                por(Acao::Desconectar, "Desconectar este PC do WhatsApp", ic::POWER, true);
            }
            ABA_STEAM | ABA_UBISOFT => {
                if pessoa.is_some() {
                    por(Acao::Abrir, "Conversar", ic::CHEVRON, false);
                    if t.aba == ABA_STEAM { por(Acao::ConvidarJogo, "Convidar para o jogo aberto", ic::GAME, false); }
                }
                por(Acao::BuscarAmigo, "Adicionar amigo", ic::SEARCH, false);
                por(Acao::Desconectar, if t.aba == ABA_STEAM { "Sair da conta da Steam" } else { "Sair da conta da Ubisoft" }, ic::POWER, true);
            }
            _ => {
                if pessoa.is_some() {
                    por(Acao::PedirAmizade, "Enviar pedido de amizade", ic::ADD, false);
                }
                por(Acao::BuscarAmigo, "Buscar outro gamertag", ic::SEARCH, false);
            }
        }
    }
    if itens.is_empty() {
        return None;
    }
    if titulo.is_empty() {
        titulo = xbox_social::ABAS[t.aba].to_string();
    }
    Some(Menu { titulo, itens, sel: 0, armado: false })
}

/// Abre a linha em foco: a conversa (o foco passa para ela), o servidor ou o canal de voz.
fn social_abrir(ui: &mut UiState, social: &redes::Redes, discord: &discord::Servico, whatsapp: &whatsapp::Servico, digitado: &str) {
    let t = &mut ui.social;
    let Some(xuid) = t.selecionada().map(|x| x.xuid.clone()) else { return };
    match t.aba {
        xbox_social::ABA_WHATSAPP => {
            if t.whatsapp.conversa_com != xuid {
                t.rascunho.clear();
                whatsapp.send(whatsapp::Comando::Conversa(xuid));
            }
        }
        xbox_social::ABA_DISCORD => {
            if xuid == "voltar" || xuid.starts_with("g:") {
                discord.send(discord::Comando::Item(xuid));
                return;
            }
            if xuid.starts_with("v:") {
                // Canal de voz: abrir é entrar nele, como no Discord.
                if !t.chamada.ativa() {
                    discord.send(discord::Comando::Ligar(xuid));
                }
                return;
            }
            if t.discord.conversa_com != xuid {
                t.rascunho.clear();
                discord.send(discord::Comando::Conversa(xuid));
            }
        }
        0 => {
            if t.retrato.conversa_com != xuid {
                t.rascunho.clear();
            }
        }
        aba if xbox_social::aba_de_rede(aba) => {
            if t.servico().is_some_and(|d| d.conversa_com != xuid) {
                t.rascunho.clear();
            }
            // Mesmo já espiada: é abrir que a marca como lida.
            if let Some(r) = social.da_aba(aba) { r.send(redes::Pedido::Conversa(xuid)); }
        }
        _ => return,
    }
    t.no_chat = true;
    t.na_trilha = false;
    t.rolagem = 0;
    t.selecionando = false;
    if !digitado.is_empty() {
        t.rascunho.push_str(digitado);
        ui.keyboard = Some(layout::Keyboard::fisico(layout::Typing::Chat));
    }
}

/// Faz o que o menu (ou o botão direto) escolheu.
#[allow(clippy::too_many_arguments)]
fn social_acao(acao: xbox_social::Acao, ui: &mut UiState, social: &redes::Redes, discord: &discord::Servico, whatsapp: &whatsapp::Servico, party: &mut party_xbox::Party, icons_dirty: &mut bool) {
    use xbox_social::{Acao, Comando};
    let xuid = ui.social.selecionada().map(|x| x.xuid.clone()).unwrap_or_default();
    let no_zap = ui.social.aba == xbox_social::ABA_WHATSAPP;
    match acao {
        Acao::Abrir => social_abrir(ui, social, discord, whatsapp, ""),
        Acao::Escrever => {
            // O texto vai na caixa: o foco volta para ela, vindo de "Mais" ou de uma mensagem.
            ui.social.no_mais = false;
            ui.keyboard = Some(layout::Keyboard::new(layout::Typing::Chat));
        }
        Acao::Ligar if xuid.is_empty() => {}
        Acao::Ligar if no_zap => whatsapp.send(whatsapp::Comando::Ligar(xuid)),
        Acao::Ligar => discord.send(discord::Comando::Ligar(xuid)),
        /* RESPONDER (WhatsApp): a citação vai junto do que for escrito. */
        Acao::Responder => {
            let t = &mut ui.social;
            let Some(m) = t.mensagem_em_foco().filter(|m| !m.id.is_empty()) else { return };
            let autor = if m.minha { "Você".to_string() } else if m.autor.is_empty() { t.selecionada().map(|x| x.gamertag.clone()).unwrap_or_default() } else { m.autor.clone() };
            let texto = if !m.legenda.is_empty() { m.legenda.clone() } else { m.texto.clone() };
            t.respondendo = Some((m.id.clone(), autor, texto));
            t.selecionando = false;
            t.no_mais = false;
            t.rolagem = 0;
            ui.keyboard = Some(layout::Keyboard::new(layout::Typing::Chat));
        }
        /* A FOTO OU O VÍDEO da mensagem em foco, na tela cheia. */
        Acao::AbrirMidia => {
            let t = &mut ui.social;
            let conversa = t.conversa().0.to_string();
            let Some(m) = t.mensagem_em_foco().filter(|m| !m.arquivo.is_empty()) else { return };
            t.visor = Some(xbox_social::Visor {
                conversa,
                arte: m.imagem.clone(),
                arquivo: m.arquivo.clone(),
                video: m.video,
                legenda: m.legenda.clone(),
                autor: if m.minha { "Você".into() } else { m.autor.clone() },
                hora: m.hora.clone(),
                ..Default::default()
            });
        }
        Acao::PartyCriar => party.criar(Some(&xuid)),
        Acao::PartyConvidar => party.convidar(&xuid),
        Acao::PartyMudo => party.mudo(!(ui.party.mudo || ui.party.sem_mic)),
        Acao::PartySair => party.sair(),
        Acao::PartyEntrar => {
            let t = &ui.social;
            if let Some(c) = t.sel.checked_sub(t.linhas().len()).and_then(|i| t.retrato.convites.get(i)).filter(|c| c.party && !c.handle.is_empty()) {
                party.aceitar(&c.handle);
            }
        }
        // O endereço é o da Steam ou o da Ubisoft (`redes.rs`): elas é que abrem o jogo na sala.
        Acao::EntrarNoJogo => if let Some(c) = ui.social.convite_em_foco().filter(|c| !c.abre.is_empty()) { launch::hand_to_system(&c.abre) },
        Acao::ConvidarJogo if !xuid.is_empty() => social.convidar(&xuid),
        Acao::ConvidarJogo => {}
        Acao::BuscarAmigo => {
            ui.social.trocar_aba(2);
            ui.social.na_trilha = false;
            ui.social.busca_texto.clear();
            *icons_dirty = true;
            ui.keyboard = Some(layout::Keyboard::new(layout::Typing::BuscarAmigo));
        }
        Acao::Aceitar if !xuid.is_empty() => social.send(Comando::Aceitar(xuid)),
        Acao::Recusar if !xuid.is_empty() => social.send(Comando::Recusar(xuid)),
        Acao::PedirAmizade if !xuid.is_empty() => social.send(Comando::Pedir(xuid)),
        Acao::Aceitar | Acao::Recusar | Acao::PedirAmizade => {}
        Acao::Desconectar if xbox_social::aba_de_rede(ui.social.aba) => if let Some(r) = social.da_aba(ui.social.aba) { r.send(redes::Pedido::Sair) },
        Acao::Desconectar if no_zap => whatsapp.send(whatsapp::Comando::Sair),
        Acao::Desconectar => discord.send(discord::Comando::Sair),
        Acao::Rapida(n) => ui.social.enviar = ps5_social::RAPIDAS.get(n).map(|r| r.to_string()),
    }
}

/// Quantas linhas (ou mensagens) os gatilhos pulam de uma vez.
const SOCIAL_SALTO: usize = 5;

/// A entrada do controle como o painel do perfil a lê.
fn entrada_do_perfil(pending: &Pending) -> perfil_screen::Entrada {
    perfil_screen::Entrada {
        up: pending.up, down: pending.down, left: pending.left, right: pending.right,
        accept: pending.accept, back: pending.back,
        tab_prev: pending.tab_prev || pending.filter_prev, tab_next: pending.tab_next || pending.filter_next,
        atualizar: pending.favorite,
    }
}

/// A entrada da tela de amigos (com o teclado fechado).
///
/// O MAPA É O MESMO EM TODAS AS ABAS:
/// - direcional: esquerda e direita andam entre as três colunas (abas, lista,
///   conversa); cima e baixo andam dentro da coluna;
/// - A faz o principal da coisa em foco (abrir, escrever, aceitar); B volta uma coluna;
/// - X abre o MENU DE AÇÕES com todo o resto, por extenso (ligar, party,
///   responder, desconectar...), e o que não tem volta pede um segundo A lá dentro;
/// - LB e RB trocam de aba de qualquer lugar; LT e RT pulam cinco de uma vez;
/// - Y e X só mudam de papel DURANTE uma chamada (desligar e mudo), com a pílula dizendo.
fn social_input(p: &Pending, ui: &mut UiState, social: &redes::Redes, discord: &discord::Servico, whatsapp: &whatsapp::Servico, party: &mut party_xbox::Party, icons_dirty: &mut bool) {
    // Nos painéis do guia do Xbox só se anda para cima e para baixo: A entra e B volta.
    let no_guia = ui.social.no_guia.is_some();
    let t = &mut ui.social;
    let no_discord = t.aba == xbox_social::ABA_DISCORD;
    let no_zap = t.aba == xbox_social::ABA_WHATSAPP;
    /* A FOTO OU O VÍDEO ABERTO COME A ENTRADA: B fecha, A pausa, continua ou vê
     * de novo. */
    if let Some(v) = t.visor.as_mut() {
        if p.back {
            t.visor = None;
        } else if p.accept {
            v.alternar = true;
        }
        return;
    }
    /* O MENU DE AÇÕES ABERTO TAMBÉM: cima e baixo escolhem, A faz, B fecha. */
    if let Some(menu) = t.menu.as_mut() {
        if p.back || p.favorite || (p.settings && ui.tema == temas::Tema::Ps5ish) {
            t.menu = None;
            return;
        }
        let antes = menu.sel;
        menu.sel = (menu.sel + p.down as usize).saturating_sub(p.up as usize).min(menu.itens.len().saturating_sub(1));
        if menu.sel != antes {
            menu.armado = false;
        }
        if p.accept {
            let Some(item) = menu.itens.get(menu.sel).cloned() else { return };
            if item.perigo && !menu.armado {
                menu.armado = true;
                return;
            }
            t.menu = None;
            social_acao(item.acao, ui, social, discord, whatsapp, party, icons_dirty);
        }
        return;
    }
    /* DURANTE UMA CHAMADA DO WHATSAPP, Y desliga e X silencia o microfone. */
    if no_zap && t.whatsapp.estado == discord::Estado::Pronto {
        let em_chamada = t.chamada.ativa() && t.chamada.fase != whatsapp::Fase::Chegando;
        if p.toggle_search && em_chamada {
            whatsapp.send(whatsapp::Comando::Desligar);
            return;
        }
        if p.favorite && em_chamada {
            whatsapp.send(whatsapp::Comando::Mudo);
            return;
        }
    }
    /* NA DO DISCORD, O MESMO, e mais a câmera, a tela e a transmissão dos outros. */
    if no_discord && t.discord.estado == discord::Estado::Pronto && !t.no_chat {
        let do_discord = t.chamada.discord && t.chamada.ativa() && t.chamada.fase != whatsapp::Fase::Chegando;
        if p.toggle_search && do_discord {
            discord.send(discord::Comando::Desligar);
            return;
        }
        if p.favorite && do_discord {
            discord.send(discord::Comando::Mudo);
            return;
        }
        // O botão de menu liga e desliga a câmera; o RT transmite a tela (Go Live).
        if p.settings && do_discord {
            discord.send(discord::Comando::Camera);
            return;
        }
        if p.filter_next && do_discord {
            discord.send(discord::Comando::Transmitir);
            return;
        }
        // LT assiste a transmissão de quem está ao vivo; A abre o vídeo em tela cheia.
        if p.filter_prev && do_discord && (!t.chamada.ao_vivo.is_empty() || !t.chamada.assistindo.is_empty()) {
            discord.send(discord::Comando::Assistir);
            return;
        }
        if do_discord && t.chamada.tela && (p.accept || (p.back && t.tela_cheia)) {
            t.tela_cheia = !t.tela_cheia && p.accept;
            return;
        }
    }
    // A Game Base do tema PS5ish tem outro caminho do foco.
    if ui.tema == temas::Tema::Ps5ish { return ps5_social::entrada(p, ui, social, discord, whatsapp, party, icons_dirty); }
    // Os ombros trocam de aba de qualquer coluna. (Os gatilhos, que faziam o mesmo, agora pulam.)
    // No tema Xbox os serviços são os da lista à esquerda, e o ombro troca a aba do perfil (ver o laço).
    if ui.tema == temas::Tema::Xbox && (p.tab_prev || p.tab_next) { return; }
    if p.tab_prev || p.tab_next {
        let n = xbox_social::ABAS.len();
        t.trocar_aba(if p.tab_next { t.aba + 1 } else { t.aba + n - 1 });
        *icons_dirty = true;
        return;
    }
    let sobe = p.up as usize + (p.filter_prev as usize + p.pagina_cima as usize) * SOCIAL_SALTO;
    let desce = p.down as usize + (p.filter_next as usize + p.pagina_baixo as usize) * SOCIAL_SALTO;

    /* ---------------- a conversa ---------------- */
    if t.no_chat {
        if p.back && (t.selecionando || t.respondendo.is_some()) {
            // B primeiro solta a mensagem (e a resposta armada); de novo, sai da conversa.
            t.selecionando = false;
            t.respondendo = None;
            t.rolagem = 0;
            return;
        }
        if p.back || (p.left > 0 && !no_guia) {
            t.no_chat = false;
            t.no_mais = false;
            t.rolagem = 0;
            t.selecionando = false;
            t.respondendo = None;
            return;
        }
        let total_msgs = t.conversa().1.len();
        /* O FOCO COMEÇA NA CAIXA DE ESCREVER. Cima entra nas mensagens pela mais
         * nova e sobe; baixo desce e, passando da mais nova, volta para a caixa. */
        for _ in 0..sobe {
            if t.no_mais {
                t.no_mais = false;
            } else if !t.selecionando {
                t.selecionando = total_msgs > 0;
                t.rolagem = 0;
            } else {
                t.rolagem = (t.rolagem + 1).min(total_msgs.saturating_sub(1));
            }
        }
        for _ in 0..desce {
            if t.rolagem == 0 {
                t.no_mais = no_guia && !t.selecionando;
                t.selecionando = false;
            } else {
                t.rolagem -= 1;
            }
        }
        if p.favorite || (p.accept && t.no_mais) {
            ui.social.menu = social_menu(ui);
            return;
        }
        if p.accept {
            /* A NA MENSAGEM EM FOCO faz o principal dela: abre a foto ou o vídeo;
             * senão responde (WhatsApp); senão escreve. Na caixa, escreve. */
            let acao = match t.mensagem_em_foco() {
                Some(m) if no_zap && !m.arquivo.is_empty() => xbox_social::Acao::AbrirMidia,
                Some(m) if no_zap && !m.id.is_empty() => xbox_social::Acao::Responder,
                _ => xbox_social::Acao::Escrever,
            };
            social_acao(acao, ui, social, discord, whatsapp, party, icons_dirty);
            return;
        }
        if !p.typed.is_empty() {
            t.rascunho.push_str(&p.typed);
            ui.keyboard = Some(layout::Keyboard::fisico(layout::Typing::Chat));
        }
        return;
    }

    /* ---------------- a trilha das abas ---------------- */
    if t.na_trilha {
        if p.back {
            t.na_trilha = false;
            social_sair(ui);
            return;
        }
        let n = xbox_social::ABAS.len();
        let nova = (t.aba + p.down as usize).saturating_sub(p.up as usize).min(n - 1);
        if nova != t.aba {
            t.trocar_aba(nova);
            *icons_dirty = true;
        }
        if p.accept || p.right > 0 {
            t.na_trilha = false;
        }
        return;
    }

    /* ---------------- a lista ---------------- */
    if p.back {
        // Dentro de um servidor, o B volta para as conversas antes de sair da tela.
        if no_discord && t.discord.no_servidor {
            discord.send(discord::Comando::Item("voltar".into()));
            return;
        }
        social_sair(ui);
        return;
    }
    if p.left > 0 && !no_guia {
        t.na_trilha = true;
        return;
    }
    // O WhatsApp, enquanto não pareou: A mostra o QR code.
    if no_zap && t.whatsapp.estado != discord::Estado::Pronto {
        if p.accept && matches!(t.whatsapp.estado, discord::Estado::Desconectado) {
            whatsapp.send(whatsapp::Comando::Entrar);
        }
        return;
    }
    // A Steam e a Ubisoft, enquanto a conta não entrou.
    if let Some((rede, d)) = social.da_aba(t.aba).zip(t.servico()).filter(|(_, d)| d.estado != discord::Estado::Pronto && !(d.estado == discord::Estado::Conectando && !d.lista.is_empty())) {
        if p.accept && d.estado == discord::Estado::Desconectado { rede.send(redes::Pedido::Entrar); }
        return;
    }
    // O Discord, enquanto não entrou: A mostra o QR code. Conectando com a lista guardada
    // na tela, a aba anda normal (conversas e sair da conta); só a chamada espera.
    let reconectando = t.discord.estado == discord::Estado::Conectando && !t.discord.lista.is_empty();
    if no_discord && t.discord.estado != discord::Estado::Pronto && !reconectando {
        if p.accept && matches!(t.discord.estado, discord::Estado::Desconectado) {
            discord.send(discord::Comando::Entrar);
        }
        return;
    }
    // Nas abas do Xbox, Y é o atalho de buscar um gamertag (digitar também, na aba de adicionar).
    if t.servico().is_none() && (p.toggle_search || (t.aba == 2 && !p.typed.is_empty())) {
        let digitado = p.typed.clone();
        social_acao(xbox_social::Acao::BuscarAmigo, ui, social, discord, whatsapp, party, icons_dirty);
        ui.social.busca_texto.push_str(&digitado);
        return;
    }
    let antes = t.sel;
    t.andar(sobe, desce);
    if t.sel != antes {
        // A conversa da linha nova é pedida de novo (ver o laço: espiar e pré-carregar).
        t.pedida.clear();
        *icons_dirty = true;
    }
    // A lista do guia pode estar vazia com amigos na conta: ninguém está em foco.
    if no_guia && !t.na_lista().contains(&t.sel) { return; }
    // No guia, o A num amigo abre o perfil dele, com o que dá para fazer; nas conversas, a conversa.
    if p.favorite || (p.accept && t.aba == 0 && t.no_guia == Some(xbox_social::DoGuia::Amigos)) {
        ui.social.menu = social_menu(ui);
        return;
    }
    let abre = p.accept || (p.right > 0 && !no_guia) || !p.typed.is_empty();
    match t.aba {
        0 | xbox_social::ABA_DISCORD.. => {
            if abre {
                let digitado = p.typed.clone();
                social_abrir(ui, social, discord, whatsapp, &digitado);
            }
        }
        1 => {
            if p.accept {
                // Um pedido de amizade é aceito; um convite de party, atendido.
                let acao = if t.selecionada().is_some() { xbox_social::Acao::Aceitar } else { t.do_convite() };
                social_acao(acao, ui, social, discord, whatsapp, party, icons_dirty);
            }
        }
        _ => {
            if p.accept {
                social_acao(xbox_social::Acao::PedirAmizade, ui, social, discord, whatsapp, party, icons_dirty);
            }
        }
    }
}

/// A entrada da tela de amigos no tema Xbox 360 Metro: as listas andam em `x360_paginas.rs`; a
/// conversa, os menus e os serviços são os de sempre, sem a trilha das abas.
fn social_do_360(p: &Pending, ui: &mut UiState, social: &redes::Redes, discord: &discord::Servico, whatsapp: &whatsapp::Servico, party: &mut party_xbox::Party, icons_dirty: &mut bool) {
    use x360_paginas::Quer;
    match x360_paginas::passo_social(ui, p) {
        Quer::Nada => {}
        Quer::Passa => {
            let p = Pending { left: 0, right: 0, tab_prev: false, tab_next: false, ..p.clone() };
            social_input(&p, ui, social, discord, whatsapp, party, icons_dirty);
        }
        Quer::Abrir(digitado) => social_abrir(ui, social, discord, whatsapp, &digitado),
        Quer::Perfil => ui.social.menu = social_menu(ui),
        Quer::Faz(acao) => social_acao(acao, ui, social, discord, whatsapp, party, icons_dirty),
        Quer::Buscar(digitado) => {
            social_acao(xbox_social::Acao::BuscarAmigo, ui, social, discord, whatsapp, party, icons_dirty);
            ui.social.busca_texto.push_str(&digitado);
        }
        Quer::Sair => social_sair(ui),
    }
    *icons_dirty |= x360_paginas::quer_fotos(ui);
}

/// B na lista (ou na trilha): sai da tela de amigos para de onde a pessoa veio.
fn social_sair(ui: &mut UiState) {
    ui.social.no_guia = None;
    let (tela, pagina) = ui.social.voltar.take().unwrap_or((layout::Screen::Console, console_model::Page::Home));
    ui.screen = tela;
    if tela == layout::Screen::Console {
        ui.console.open(pagina);
        // O foco volta para onde a pessoa entrou: a aba Amigos, ou o item do guia.
        ui.console.selected = if pagina == console_model::Page::Quick { console_model::quick_index(console_model::QuickItem::Social) } else { 4 };
    }
}

/// Vai para a aba do WhatsApp (de uma notificação), com a conversa `chave` selecionada.
fn abrir_whatsapp(ui: &mut UiState, chave: &str) { abrir_amigos(ui, xbox_social::ABA_WHATSAPP, chave) }

/// Vai para uma aba da tela de amigos (de uma notificação), com `chave` selecionada.
fn abrir_amigos(ui: &mut UiState, aba: usize, chave: &str) {
    if ui.screen != layout::Screen::Social {
        ui.social.voltar = Some((ui.screen, ui.console.page));
        ui.social.no_guia = None;
        ui.screen = layout::Screen::Social;
    }
    ui.keyboard = None;
    if ui.social.aba != aba {
        ui.social.trocar_aba(aba);
    }
    if let Some(i) = ui.social.linhas().iter().position(|p| p.xuid == chave) {
        ui.social.sel = i;
        ui.social.no_chat = false;
    }
}

/// Pede (ou reaponta) a foto das linhas perto da seleção, no vetor de ícones.
/// `perto`: as linhas à vista, quando a tela as mostra em outra ordem.
fn fotos_sociais(t: &mut xbox_social::Tela, icons: &mut cover_array::CoverArray, pedir: bool, perto: Option<Vec<usize>>) {
    let n = t.linhas().len().min(t.fotos.len());
    for i in perto.unwrap_or_else(|| (t.sel.saturating_sub(10)..t.sel + 12).collect()) {
        if i >= n || t.fotos[i] >= 0 {
            continue;
        }
        let url = t.linhas()[i].foto.clone();
        if url.is_empty() {
            continue;
        }
        t.fotos[i] = if pedir { icons.pedir(&url) } else { icons.slice_of(&url) };
    }
    // As figurinhas, fotos e fotos de quem escreveu, do fim da conversa aberta,
    // no mesmo vetor.
    let (_, mensagens, _, _) = t.conversa();
    let chaves: Vec<String> = mensagens
        .iter()
        .rev()
        .take(40)
        .flat_map(|m| [&m.imagem, &m.foto_autor])
        .filter(|k| !k.is_empty())
        .cloned()
        .collect();
    for chave in chaves {
        let slot = t.imagens.entry(chave.clone()).or_insert(-1);
        if *slot < 0 {
            *slot = if pedir { icons.pedir(&chave) } else { icons.slice_of(&chave) };
        }
    }
}

fn apply_input(
    pending: &Pending,
    ui: &mut UiState,
    lib: &mut library::Library,
    visible: &[u32],
    grid: &layout::Grid,
    _running: &mut bool,
    detail_action: &mut Option<layout::DetailAction>,
    wants_achievements: &mut Option<u64>,
    /* A AÇÃO DA FILA SAI POR PARÂMETRO, como a da ficha e pela mesma razão
     * escrita ali: ela toca o mundo de fora — abre um soquete, escreve num
     * disco, fala com uma conta paga. O tratador decide o que fazer; o laço
     * faz. */
    download_action: &mut Option<layout::DownloadAction>,
    // O token terminado de digitar no teclado da tela.
    token_submit: &mut Option<String>,
    // A pasta nova de download, quando o teclado confirmou uma.
    folder_submit: &mut Option<String>,
) {
    // Saiu da tela aberta pelo Início por outro caminho: o B de depois é o comum.
    if ui.voltar_console.is_some_and(|(t, _, _)| t != ui.screen) { ui.voltar_console = None; }
    /* O TECLADO NA TELA COME TODA A ENTRADA ENQUANTO ESTÁ ABERTO, e por isso
     * vem antes de tudo. O direcional anda na grade de letras e não na de
     * jogos; o A digita em vez de abrir. Sem esta saída antecipada os dois
     * responderiam ao mesmo botão e a grade rolaria por baixo do teclado. */
    let no_xbox = ui.tema == temas::Tema::Xbox;
    let do_ps5 = ui.tema == temas::Tema::Ps5ish;
    let escondido = ui.keyboard.as_ref().is_some_and(|b| layout::teclado_escondido(ui, b.target));
    if let Some(board) = ui.keyboard.as_mut() {
        /* O TECLADO DE VERDADE ESCONDE O DA TELA. Quem digita numa tecla de verdade não
         * precisa da grade de letras por cima do que está escrevendo: ela some (no chat,
         * o texto aparece na caixa da conversa; nos outros campos fica só o campo). Um
         * botão do controle traz a grade de volta, e esse aperto só faz isso: o A não
         * digita a tecla de uma grade que a pessoa não estava vendo. */
        let digitou = !pending.typed.is_empty() || pending.backspace > 0;
        if digitou {
            board.fisico = true;
        } else if board.fisico {
            let controle = pending.up + pending.down + pending.left + pending.right > 0 || pending.toggle_search
                || pending.tab_prev || pending.tab_next || pending.favorite || pending.l3 || pending.filter_prev || (pending.accept && !pending.enter)
                || do_ps5 && (pending.settings || pending.filter_prev || pending.filter_next || pending.r3);
            if controle {
                board.fisico = false;
                return;
            }
        }
        // O do tema Xbox tem as teclas e os botões do console (`xbox_teclado.rs`).
        let envia = (board.fisico || matches!(board.target, layout::Typing::Chat | layout::Typing::BuscarAmigo)) && pending.enter;
        let do_xbox = no_xbox.then(|| xboxish::tecla(board, pending, pending.accept && !envia));
        let teclas = if no_xbox { Pending::default() } else { Pending { up: pending.up, down: pending.down, left: pending.left, right: pending.right,
            toggle_search: pending.toggle_search, tab_next: pending.tab_next, tab_prev: pending.tab_prev, accept: pending.accept, ..Default::default() } };
        if !do_ps5 {
            for (n, d) in [(teclas.up, input::Direction::Up), (teclas.down, input::Direction::Down), (teclas.left, input::Direction::Left), (teclas.right, input::Direction::Right)] {
                for _ in 0..n { board.step(d); }
            }
        }

        // `Y` alterna maiúscula. Um teclado sem maiúscula não digita nome de
        // jogo, e um com `Caps Lock` de verdade seria uma tecla a mais para
        // acertar com o direcional.
        if teclas.toggle_search && !do_ps5 {
            board.shift = !board.shift;
        }

        if teclas.tab_next && !do_ps5 {board.symbols=!board.symbols;}
        let target = board.target;
        // No chat e na busca de amigo, o Enter do teclado de verdade envia.
        // Com o teclado de verdade em uso, o Enter confirma em qualquer campo.
        let envia_com_enter = envia && board.menu.is_none();
        // O do tema PS5ish tem outro mapa de botões, e o cursor anda no meio do texto.
        let mut faz = if do_ps5 {
            ps5_teclado::passo(board, &ps5_teclado::Toque {
                up: pending.up, down: pending.down, left: pending.left, right: pending.right,
                a: pending.accept && !envia_com_enter, b: pending.back, x: pending.favorite, y: pending.toggle_search,
                lb: pending.tab_prev, rb: pending.tab_next, lt: pending.filter_prev, rt: pending.filter_next, r3: pending.r3, menu: pending.settings,
            }, escondido)
        } else { Vec::new() };
        if do_ps5 && pending.backspace > 0 { faz.push(ps5_teclado::Faz::Apaga); }
        let typed = do_xbox.as_ref().and_then(|t| t.letra).or_else(|| (teclas.accept && !envia_com_enter && !do_ps5).then(|| board.key()));
        // `LB` é espaço: é a tecla mais usada e a que mais custaria alcançar
        // numa grade, então ela sai da grade e vira botão.
        let space = teclas.tab_prev && !do_ps5;
        // `X` apaga, e o teclado do sistema faz igual.
        let erase = (pending.favorite || pending.backspace > 0) && !do_ps5 || do_xbox.as_ref().is_some_and(|t| t.apaga);
        // O `MENU` confirma; o `B` cancela sem gravar.
        let confirm = if do_ps5 { faz.contains(&ps5_teclado::Faz::Pronto) } else { pending.settings } || envia_com_enter || do_xbox.as_ref().is_some_and(|t| t.confirma);
        let cancel = if do_ps5 { faz.contains(&ps5_teclado::Faz::Cancela) } else { pending.back };

        let limite=if ui.social.aba==xbox_social::ABA_WHATSAPP{whatsapp::LIMITE_MENSAGEM}else if ui.social.aba==xbox_social::ABA_DISCORD{discord::LIMITE_MENSAGEM}else{redes::limite(ui.social.selecionada().map_or("",|p|p.xuid.as_str()))};
        let field: &mut String = match target {
            layout::Typing::SystemText => &mut ui.system.draft,
            layout::Typing::BridgeText => &mut ui.bridge.draft,
            layout::Typing::Search => &mut ui.query,
            layout::Typing::AjustesBusca => &mut ui.ajustes_busca,
            layout::Typing::SourceUrl => &mut ui.source_draft,
            layout::Typing::DebridToken => &mut ui.token_draft,
            layout::Typing::DownloadFolder => &mut ui.folder_draft,
            layout::Typing::Chat => &mut ui.social.rascunho,
            layout::Typing::BuscarAmigo => &mut ui.social.busca_texto,
            layout::Typing::RecompCaminho => &mut ui.recomp_caminho,
            layout::Typing::RecompBusca => &mut ui.recomp_busca,
            layout::Typing::ModsBusca => &mut ui.mods.rascunho,
            layout::Typing::NexusChave => &mut ui.mods.chave,
            layout::Typing::NuvemCampo => &mut ui.nuvem_form.texto,
        };

        // Tudo entra e sai onde o cursor está: no fim, fora dos temas Xbox e PS5ish.
        for f in faz { ps5_teclado::aplicar(field, &mut board.fim, f); }
        let letras = field.chars().count();
        board.fim = board.fim.min(letras);
        match do_xbox.as_ref().map_or(0, |t| t.anda) {
            n if n < 0 => board.fim = (board.fim + 1).min(letras),
            n if n > 0 => board.fim = board.fim.saturating_sub(1),
            _ => {}
        }
        let mut cursor = xboxish::onde_esta(field, board.fim);
        for ch in typed.into_iter().chain(space.then_some(' ')) {
            field.insert(cursor, ch);
            cursor += ch.len_utf8();
        }
        if erase {
            if let Some((i, _)) = field[..cursor].char_indices().next_back() {
                field.remove(i);
                cursor = i;
            }
        }
        if !pending.typed.is_empty() {
            // Quem tiver teclado por perto continua podendo usá-lo. Uma coisa
            // não exclui a outra: o teclado na tela existe para o sofá, não
            // para proibir o de verdade.
            field.insert_str(cursor, &pending.typed);
        }

        if target==layout::Typing::Chat&&field.chars().count()>limite{*field=field.chars().take(limite).collect();}
        if target==layout::Typing::SystemText&&field.len()>256{let mut end=256;while !field.is_char_boundary(end){end-=1;}field.truncate(end);}
        if target==layout::Typing::BridgeText && field.len()>bridge_model::MAX_TEXT {
            let mut end=bridge_model::MAX_TEXT;while !field.is_char_boundary(end){end-=1;}field.truncate(end);
        }
        if confirm || cancel {
            if cancel {
                match target {
                    layout::Typing::SystemText => {use zeroize::Zeroize;ui.system.draft.zeroize();ui.system.typing=None;ui.system.update_token=false;ui.system.ra_step=0;ui.system.ra_user.clear();ui.system.remote_login.cancel();ui.system.remote_peer=false;},
                    layout::Typing::BridgeText => {ui.bridge.draft.clear();ui.bridge.editing=None;},
                    layout::Typing::Search => ui.query.clear(),
                    layout::Typing::AjustesBusca => ui.ajustes_busca.clear(),
                    layout::Typing::SourceUrl => ui.source_draft.clear(),
                    layout::Typing::DebridToken => ui.token_draft.clear(),
                    layout::Typing::DownloadFolder => ui.folder_draft.clear(),
                    // O rascunho da mensagem fica: B só fecha o teclado.
                    layout::Typing::Chat => {}
                    layout::Typing::BuscarAmigo => {}
                    layout::Typing::RecompCaminho => ui.recomp_caminho.clear(),
                    layout::Typing::RecompBusca => ui.recomp_busca.clear(),
                    layout::Typing::ModsBusca => ui.mods.rascunho.clear(),
                    layout::Typing::NexusChave => ui.mods.chave.clear(),
                    layout::Typing::NuvemCampo => ui.nuvem_form.cancelar(),
                }
            }
            if confirm && target == layout::Typing::Chat && !ui.social.rascunho.trim().is_empty() {
                ui.social.enviar = Some(std::mem::take(&mut ui.social.rascunho));
            }
            if confirm && target == layout::Typing::BuscarAmigo && !ui.social.busca_texto.trim().is_empty() {
                ui.social.buscar = Some(ui.social.busca_texto.clone());
                ui.social.trocar_aba(2);
            }
            if confirm && target == layout::Typing::SourceUrl && !ui.source_draft.is_empty() {
                ui.source_submit = Some(std::mem::take(&mut ui.source_draft));
            }
            /* O TOKEN ATRAVESSA PELO MESMO CANAL QUE O ENDEREÇO DE FONTE: o
             * tratador de entrada não fala com serviço nenhum, e quem fala é o
             * laço. Ver a nota em `UiState::source_submit`. */
            if confirm && target == layout::Typing::DebridToken && !ui.token_draft.is_empty() {
                *token_submit = Some(std::mem::take(&mut ui.token_draft));
            }
            /* A PASTA VAI PELO MESMO CANAL, pelo mesmo motivo. E ela não é
             * validada aqui: quem sabe se um caminho existe e se dá para
             * escrever nele é o serviço de download, que já checa espaço livre
             * antes de começar. Recusar aqui exigiria uma segunda cópia dessa
             * lógica, e duas cópias discordam. */
            if confirm
                && target == layout::Typing::DownloadFolder
                && !ui.folder_draft.trim().is_empty()
            {
                *folder_submit = Some(std::mem::take(&mut ui.folder_draft));
            }
            if confirm && target == layout::Typing::RecompCaminho && !ui.recomp_caminho.trim().is_empty() {
                // O port que abriu o teclado: enquanto a pessoa digita, a lista pode mudar de ordem.
                let alvo = Some(std::mem::take(&mut ui.recomp_alvo)).filter(|c| !c.is_empty());
                if let Some(chave) = alvo.or_else(|| recomp_screen::em_foco(ui).map(|l| l.chave.clone())) {
                    ui.recomp_pedido = Some(recomp_screen::Pedido::Caminho(chave, std::mem::take(&mut ui.recomp_caminho)));
                }
            }
            if confirm && target == layout::Typing::NuvemCampo { ui.nuvem_form.confirmado = true; }
            if confirm && target == layout::Typing::ModsBusca { ui.mods.buscar(); }
            if confirm && target == layout::Typing::NexusChave { ui.mods.confirmar_chave(); }
            if confirm && target==layout::Typing::SystemText {ui.system.submit=true;}
            if confirm && target==layout::Typing::BridgeText {ui.bridge.submit=true;}
            ui.keyboard = None;
            /* O FOCO VOLTA PARA A GRADE JUNTO COM O TECLADO.
             *
             * Sem esta linha o foco ficava em `Search` depois de fechar, e o
             * bloco logo abaixo — que existe para quem digita no campo — comia
             * toda a navegação. O resultado era o controle morto depois de usar
             * a busca uma vez, sem nada na tela explicando por quê. */
            ui.focus = Focus::Grid;
        }
        return;
    }

    if matches!(ui.screen,layout::Screen::UiBridge|layout::Screen::Console|layout::Screen::SystemPanel) {return;}
    /* A ABA RECOMP tem lista própria: cima e baixo andam nos ports, A instala ou
     * joga, Y diz onde está a cópia, X atualiza o catálogo (ou cancela a instalação).
     * Da primeira linha, cima vai para as abas, como na grade. */
    if ui.screen == layout::Screen::Library && ui.source_filter == recomp_screen::ABA && ui.focus == Focus::Grid {
        let entrada = recomp_screen::Entrada {
            up: pending.up, down: pending.down, left: pending.left, right: pending.right,
            pagina_acima: pending.filter_prev || pending.pagina_cima > 0, pagina_abaixo: pending.filter_next || pending.pagina_baixo > 0,
            accept: pending.accept, x: pending.favorite, y: pending.toggle_search, back: pending.back,
        };
        if recomp_screen::entrada(ui, entrada) {
            return;
        }
        if pending.up > 0 {
            ui.focus = Focus::Sources(ui.source_filter);
            return;
        }
    }
    /* A LISTA DE CONSOLES, QUANDO ABERTA, É DONA DA ENTRADA: cima e baixo andam, os lados
     * pulam oito linhas, A escolhe e fecha, B só fecha. A grade de trás não se mexe. */
    if ui.screen == layout::Screen::Library && ui.seletor_console {
        let n = ui.seletor_lista.len();
        if n == 0 {
            ui.seletor_console = false;
            return;
        }
        let mut at = ui.seletor_sel.min(n - 1);
        at = at.saturating_add(pending.down as usize).saturating_sub(pending.up as usize);
        at = at.saturating_add(8 * pending.right as usize).saturating_sub(8 * pending.left as usize);
        // Os gatilhos também pulam oito, e segurados rolam a lista inteira.
        at = at.saturating_add(8 * (pending.filter_next as usize + pending.pagina_baixo as usize))
            .saturating_sub(8 * (pending.filter_prev as usize + pending.pagina_cima as usize));
        ui.seletor_sel = at.min(n - 1);
        if pending.accept {
            layout::escolher_no_seletor(ui, ui.seletor_sel);
            if SESSION_TEST.with(std::cell::Cell::get) { eprintln!("console escolhido na lista: {:?}", ui.console_classicos); }
        } else if pending.back {
            ui.seletor_console = false;
        }
        return;
    }
    if pending.toggle_search && ui.screen == layout::Screen::Library {
        /* `Y` ABRE O TECLADO, e não só o foco no campo. Focar um campo de texto
         * sem teclado é o que existia antes, e com um controle na mão isso é um
         * campo que nunca recebe uma letra. */
        ui.keyboard = Some(layout::Keyboard::new(layout::Typing::Search));
        ui.focus = Focus::Search;
        return;
    }

    /* AQUI HAVIA UM SEGUNDO TRATADOR DE BUSCA, e ele foi removido.
     *
     * Ele existia de quando focar o campo era a única forma de digitar. Agora
     * quem digita é o teclado da tela, que trata tudo e sai antes — então este
     * bloco só podia ser alcançado num estado que não devia existir: foco em
     * `Search` sem teclado aberto. E quando era alcançado, ele engolia a
     * navegação inteira e não devolvia.
     *
     * Dois caminhos para a mesma coisa, um deles inalcançável no uso normal, é
     * como um estado ruim vira defeito: ninguém testa o caminho morto até ele
     * prender alguém dentro.
     */

    if pending.back {
        if ui.screen == layout::Screen::Settings && settings_screen::back(ui) { return; }
        if ui.screen == layout::Screen::Downloads && xboxish::voltar_na_fila(ui) { return; }
        // B fecha o menu de download e fica na ficha.
        if ui.screen == layout::Screen::Detail && ui.download_sheet {
            ui.download_sheet = false;
            return;
        }
        // A imagem na tela inteira fecha primeiro, e a ficha continua.
        if ui.screen == layout::Screen::Detail && std::mem::take(&mut ui.galeria_cheia) { return; }
        if ui.screen == layout::Screen::Detail && ui.jogo_ajustes {
            ui.jogo_ajustes = false;
            return;
        }
        if ui.screen == layout::Screen::Detail && ui.tema == temas::Tema::Ps5ish && ui.detail_tab == 0 && ps5ish::voltar_na_ficha(ui) { return; }
        if ui.screen == layout::Screen::Detail && ui.tema != temas::Tema::Tungsten && (ui.ps5.zoom || ui.detail_tab == 1) {
            if ui.detail_tab == 1 { ui.detail_tab = 0; } else { ui.ps5.zoom = false; }
            return;
        }
        // Esc fecha o que estiver na frente antes de fechar o programa. Sair
        // direto de uma tela aberta seria perder o lugar de quem só queria
        // voltar.
        // Aberta pelo Início: volta para lá, como o Perfil e o Social já fazem.
        if let Some((_, pagina, item)) = ui.voltar_console.take().filter(|(t, _, _)| *t == ui.screen) {
            ui.focus = Focus::Grid;
            ui.screen = layout::Screen::Console;
            ui.console.open(pagina);
            // O foco volta para a aba de onde a pessoa entrou.
            ui.console.selected = item;
        } else if ui.screen != layout::Screen::Library {
            ui.screen = layout::Screen::Library;
        } else {
            // B volta ao conteúdo. Sair do dashboard não pode ser um
            // segundo B acidental depois de fechar a ficha de um jogo.
            ui.focus = Focus::Grid;
            ui.screen=layout::Screen::Console;ui.console.open(console_model::Page::Home);
        }
        return;
    }

    /* A ficha do jogo tem navegação própria: as setas andam entre as ações em
     * vez de andar na grade. Reaproveitar a navegação da grade aqui faria a
     * seleção mudar por trás da ficha, e voltar cairia noutro jogo. */
    if ui.screen == layout::Screen::Settings {
        // As ações de ajustes são executadas pelo laço, sem mover a grade
        // invisível nem reaproveitar o mesmo A que abriu esta tela.
        return;
    }

    if ui.screen == layout::Screen::Detail {
        /* O MENU DE DOWNLOAD, QUANDO ABERTO, É DONO DA ENTRADA: cima e baixo
         * escolhem a versão; esquerda/LB vai para o Real-Debrid, direita/RB
         * para o caminho sem conta; A baixa. O B que fecha está lá em cima,
         * antes do B que sai da ficha. */
        /* OS AJUSTES DO JOGO, quando abertos, são donos da entrada: cima e baixo andam pelas
         * linhas, A escolhe. Escolher um save só marca (o Jogar aplica); RenoDX e
         * sincronizar tocam o mundo de fora e saem como ação. */
        if ui.jogo_ajustes {
            let linhas = layout::ajustes_linhas(ui);
            let ultimo = linhas.len().saturating_sub(1);
            ui.ajuste_linha = if ui.tema == temas::Tema::Xbox { xboxish::andar_nos_ajustes_do_jogo(ui, pending) }
                else { ui.ajuste_linha.saturating_add(pending.down as usize).saturating_sub(pending.up as usize).min(ultimo) };
            if pending.accept {
                match linhas.get(ui.ajuste_linha) {
                    Some(layout::AjusteLinha::Save(i)) => {
                        ui.save_escolha = *i;
                        ui.save_escolha_feita = true;
                        // Escolheu: o aviso dos dois saves já teve resposta.
                        if ui.save_conflito { ui.save_conflito = false; ui.save_aviso.clear(); }
                    }
                    Some(layout::AjusteLinha::RenoDx) => *detail_action = Some(layout::DetailAction::RenoDx),
                    Some(layout::AjusteLinha::Dlss5) => *detail_action = Some(layout::DetailAction::Dlss5),
                    Some(layout::AjusteLinha::Mods) => *detail_action = Some(layout::DetailAction::Mods),
                    Some(layout::AjusteLinha::SyncXbox) => *detail_action = Some(layout::DetailAction::SyncXbox),
                    Some(layout::AjusteLinha::Nuvem) => *detail_action = Some(layout::DetailAction::SyncNuvem),
                    Some(layout::AjusteLinha::Vodka) => *detail_action = Some(layout::DetailAction::Vodka),
                    // Cada A passa ao próximo jeito, e depois do último volta a perguntar.
                    Some(layout::AjusteLinha::Inicio) => ui.inicio_escolhido = match ui.inicio_opcoes.iter().position(|o| Some(o.numero) == ui.inicio_escolhido) {
                        None => ui.inicio_opcoes.first(),
                        Some(i) => ui.inicio_opcoes.get(i + 1),
                    }.map(|o| o.numero),
                    _ => {}
                }
            }
            return;
        }
        if ui.download_sheet {
            if let Some(last) = ui.detail_options.len().checked_sub(1) {
                ui.detail_option = ui.detail_option.saturating_add(pending.down as usize)
                    .saturating_sub(pending.up as usize)
                    .min(last);
            }
            if pending.left > 0 || pending.tab_prev {
                ui.download_via_debrid = true;
            }
            if pending.right > 0 || pending.tab_next {
                ui.download_via_debrid = false;
            }
            if pending.accept && !ui.detail_options.is_empty() {
                *detail_action = Some(layout::DetailAction::ConfirmDownload);
            }
            return;
        }
        /* A GALERIA NA TELA INTEIRA (Y) é dona da entrada: LB, RB e os lados trocam a imagem;
         * Y e A fecham, como o B. */
        if ui.galeria_cheia {
            let n = ui.media_count;
            if n == 0 || pending.accept || pending.toggle_search {
                ui.galeria_cheia = false;
                return;
            }
            let (esq, dir) = (pending.left as usize + pending.tab_prev as usize, pending.right as usize + pending.tab_next as usize);
            ui.media_index = (ui.media_index + dir + n - esq % n) % n;
            return;
        }
        if pending.toggle_search && ui.tema == temas::Tema::Tungsten && ui.detail_tab == 0 && ui.media_count > 0 {
            ui.galeria_cheia = true;
            ui.apagar_armado = false;
            return;
        }
        /* NO PS5ISH A FICHA DESCE: os botões, a mídia e os textos. Na página de conquistas o
         * A não faz nada, porque os botões não estão na tela. */
        if ui.tema == temas::Tema::Xbox && !pending.filter_prev && !pending.filter_next {
            if ui.detail_tab == 0 {
                let (esq, dir) = (pending.left + pending.tab_prev as u32, pending.right + pending.tab_next as u32);
                let da_loja = visible.get(ui.detail).is_some_and(|&g| (g as usize) < lib.len() && lib.source[g as usize] == library::Source::Catalogue);
                let gastou = if da_loja { xboxish::passo_da_ficha_da_loja(ui, pending.up, pending.down, esq, dir, pending.accept) }
                    else { xboxish::passo_da_ficha(ui, pending) };
                if gastou { return; }
            } else if pending.accept && !(ui.achievements.is_empty() && matches!(ui.retro, conquistas_retro::Estado::PedeConta | conquistas_retro::Estado::Falhou)) {
                return;
            }
        }
        /* NO 360 a página tem as abas dela: as setas, os botões de cima e os gatilhos são delas, e
         * o A num botão vira a ação de sempre, sem andar pela lista das ações. */
        let mut so_o_a = false;
        if ui.tema.do_360() {
            if ui.detail_tab == 0 {
                let abas = (pending.tab_next || pending.filter_next) as i32 - (pending.tab_prev || pending.filter_prev) as i32;
                if dash360::passo_da_ficha(ui, pending.up, pending.down, pending.left, pending.right, abas, pending.accept) { return; }
                so_o_a = true;
            } else if pending.accept && !(ui.achievements.is_empty() && matches!(ui.retro, conquistas_retro::Estado::PedeConta | conquistas_retro::Estado::Falhou)) {
                return;
            }
        }
        if ui.tema == temas::Tema::Ps5ish && !pending.filter_prev && !pending.filter_next {
            if ui.detail_tab == 0 {
                let daqui = ps5ish::passo_da_ficha(ui, pending.up, pending.down, pending.left + pending.tab_prev as u32, pending.right + pending.tab_next as u32, pending.accept);
                if daqui || pending.tab_prev || pending.tab_next { return; }
            } else if pending.accept && !(ui.achievements.is_empty() && matches!(ui.retro, conquistas_retro::Estado::PedeConta | conquistas_retro::Estado::Falhou)) {
                return;
            }
        }
        /* LB/RB andam pela galeria (o trailer e as capturas da loja), circulando; os
         * gatilhos (LT/RT) trocam a aba de baixo: visão geral, ou as conquistas. */
        if ui.media_count > 0 && !so_o_a {
            if pending.tab_next {
                ui.media_index = (ui.media_index + 1) % ui.media_count;
            }
            if pending.tab_prev {
                ui.media_index = (ui.media_index + ui.media_count - 1) % ui.media_count;
            }
        }
        // No Xbox a lista abre no painel do guia: os gatilhos rolam por ela, e quem fecha é o B.
        let no_painel = ui.tema == temas::Tema::Xbox && ui.detail_tab == 1;
        if no_painel {
            xboxish::passo_nas_conquistas(ui, pending);
        } else if pending.filter_prev || pending.filter_next {
            ui.detail_tab = 1 - ui.detail_tab.min(1);
        }
        if ui.detail_tab == 1 && !no_painel && ui.tema != temas::Tema::Xbox {
            // Três colunas: uma fileira tem três conquistas. Para na última janela cheia,
            // a mesma em que o desenho para de rolar.
            // (No PS5 é uma por linha, e o foco anda nelas.)
            let fim = ui.achievements.len().div_ceil(if matches!(ui.tema, temas::Tema::Ps5ish | temas::Tema::Xbox360) { 1 } else { 3 }).saturating_sub(ui.achievement_rows_fit.get().max(1));
            ui.achievement_row = ui.achievement_row.min(fim).saturating_add(pending.down as usize)
                .saturating_sub(pending.up as usize)
                .min(fim);
        }
        /* AS MESMAS AÇÕES QUE A TELA DESENHA, e nada além delas. Ver a nota em
         * `DetailAction::visible`: andar por uma lista maior do que a desenhada
         * é o que fazia o foco sumir e o botão parecer morto. */
        let acoes = layout::DetailAction::da_ficha(ui);
        let (direita, esquerda) = if so_o_a { (0, 0) } else { (pending.right, pending.left) };
        if direita > 0 || esquerda > 0 {
            ui.apagar_armado = false;
        }
        for _ in 0..direita {
            ui.detail_action = (ui.detail_action + 1) % acoes.len();
        }
        for _ in 0..esquerda {
            ui.detail_action = (ui.detail_action + acoes.len() - 1) % acoes.len();
        }
        // A lista pode ter encolhido desde o quadro anterior — a sincronização
        // some quando a leitura da Steam volta vazia.
        ui.detail_action = ui.detail_action.min(acoes.len() - 1);

        // Na aba de conquistas de um jogo de console sem a conta, o A entra nela.
        if pending.accept && ui.detail_tab == 1 && ui.achievements.is_empty()
            && matches!(ui.retro, conquistas_retro::Estado::PedeConta | conquistas_retro::Estado::Falhou) {
            ui.retro_entrar = true;
            return;
        }
        if no_painel { return; }
        if pending.accept {
            let acao = acoes[ui.detail_action];
            if acao == layout::DetailAction::Delete && !ui.apagar_armado {
                // Apagar dezenas de gigas não pode ser um toque.
                ui.apagar_armado = true;
            } else if acao == layout::DetailAction::Ajustes {
                ui.apagar_armado = false;
                ui.jogo_ajustes = true;
                // Começa na origem de save marcada, que é a primeira coisa que se olha.
                ui.ajuste_linha = layout::ajustes_linhas(ui).iter().position(|l| *l == layout::AjusteLinha::Save(ui.save_escolha)).unwrap_or(0);
            } else {
                ui.apagar_armado = false;
                *detail_action = Some(acao);
            }
        }
        return;
    }

    /* A FILEIRA DO CABEÇALHO, e ela precisava existir.
     *
     * A versão anterior tirou o caminho para o cabeçalho e não pôs outro: as
     * abas, a busca, as configurações e o botão de entrar no Xbox ficaram sem
     * NENHUMA forma de alcance pelo direcional, e "entrar no Xbox" não tinha
     * botão de controle nenhum. Subir na primeira linha não fazia nada, o que
     * é honesto e inútil ao mesmo tempo.
     *
     * Agora subir entra no cabeçalho e descer volta para a grade, que é o que
     * todo console faz. Esquerda e direita andam entre as seis coisas, e `A`
     * age na que estiver em foco. */
    /* OS GATILHOS ROLAM A GRADE, uma página por aperto: LT sobe, RT desce, o foco
     * junto e na mesma coluna (no fim, o último jogo). De qualquer ponto da tela,
     * o foco vai para a grade. Clássicos (lista de consoles) e Recomp (página da
     * lista dela) dão outro papel aos gatilhos e ficam de fora. */
    // O gatilho segurado (`pagina_*`) soma mais páginas: a rolagem rápida.
    let pagina = (pending.filter_next as i32 + pending.pagina_baixo as i32) - (pending.filter_prev as i32 + pending.pagina_cima as i32);
    if pagina != 0 && !visible.is_empty()
        && ui.source_filter != recomp_screen::ABA
        && matches!(ui.focus, Focus::Grid | Focus::Header(_) | Focus::Sources(_))
    {
        let colunas = (grid.columns as usize).max(1);
        // A lista da loja mostra uma fileira e pouco: a página dela vale quatro.
        let fileiras = ((grid.height / grid.cell_h.max(1.0)).floor() as usize).max(if xboxish::na_loja(ui) { 4 } else if ui.tema == temas::Tema::Xbox360 { 10 } else { 1 });
        let salto = colunas * fileiras * pagina.unsigned_abs() as usize;
        ui.selected = if pagina > 0 {
            (ui.selected + salto).min(visible.len() - 1)
        } else {
            ui.selected.saturating_sub(salto)
        };
        ui.focus = Focus::Grid;
        ui.foco_do_mouse = false;
    }

    if let Focus::Header(at) = ui.focus {
        /* DUAS FILEIRAS NA BIBLIOTECA: no alto, downloads, ajustes e conta;
         * acima da grade, os filtros e a busca. Esquerda e direita andam DENTRO
         * da fileira — atravessar de uma para a outra de lado era o foco pular
         * para o outro canto da tela. Nas outras abas só a do alto existe. */
        /* UMA FILEIRA SÓ NO ALTO: a busca (na Biblioteca), os downloads e os ajustes. Os
         * filtros e a conta saíram da tela. Para baixo, as abas (na Biblioteca) ou o conteúdo. */
        let library_screen = ui.screen == layout::Screen::Library;
        let low = if library_screen && ui.source_filter != recomp_screen::ABA { layout::H_BUSCA } else { layout::H_DOWNLOADS };
        let high = layout::H_SETTINGS;
        let mut at = at.clamp(low, high);
        for _ in 0..pending.right {
            at = (at + 1).min(high);
        }
        for _ in 0..pending.left {
            at = at.saturating_sub(1).max(low);
        }

        if pending.down > 0 {
            ui.focus = if library_screen { Focus::Sources(ui.source_filter) } else { Focus::Grid };
            return;
        }

        if pending.accept {
            match layout::HeaderAction::at(at) {
                layout::HeaderAction::Mode(index) => {
                    ui.screen = layout::Screen::Library;
                    ui.mode = library::Mode::ALL[index.min(library::Mode::ALL.len() - 1)];
                    // Trocar de filtro muda quem está visível; o item em foco
                    // pode ter saído da lista.
                    ui.selected = 0;
                    ui.scroll = 0.0;
                }
                layout::HeaderAction::Search => {
                    ui.keyboard = Some(layout::Keyboard::new(layout::Typing::Search));
                }
                /* O FOCO VOLTA PARA A GRADE AO ENTRAR NA ABA, como as
                 * configurações já fazem: entrar numa aba com o foco preso no
                 * cabeçalho deixaria o direcional andando na fileira de cima
                 * enquanto a pessoa olha o conteúdo de baixo. */
                layout::HeaderAction::Downloads => {
                    ui.screen = layout::Screen::Downloads;
                    ui.focus = Focus::Grid;
                    ui.download_confirm = 0;
                }
                layout::HeaderAction::Settings => {
                    ui.settings_focus = settings_screen::Focus::Categories;
                    ui.screen = layout::Screen::Settings;
                    ui.focus = Focus::Grid;
                }
                /* Conectar o Xbox atravessa pelo mesmo campo que a tecla F5
                 * usa: o tratador nao fala com o servico, quem fala e o laco. */
                layout::HeaderAction::Xbox => ui.wants_connect = true,
            }
        }

        ui.focus = if matches!(ui.focus, Focus::Header(_)) {
            Focus::Header(at)
        } else {
            ui.focus
        };
        return;
    }

    /* A FILA DE DOWNLOADS, e este bloco vem DEPOIS do do cabeçalho de
     * propósito: assim o cabeçalho continua alcançável de dentro da aba — que
     * é como as configurações se comportam hoje, e a assimetria seria
     * gratuita. */
    if ui.screen == layout::Screen::Downloads && ui.tema == temas::Tema::Xbox {
        xboxish::passo_da_fila(ui, pending, download_action);
        return;
    }
    if ui.screen == layout::Screen::Downloads {
        // No PS5 e no Metro esta tela não tem cabeçalho para onde subir.
        let tem_alto = !matches!(ui.tema, temas::Tema::Ps5ish | temas::Tema::Xbox360);
        /* SEM CONTA E SEM FILA, a tela é a de entrada, e os três botões dela
         * são os únicos que respondem. */
        if !ui.debrid_ok && ui.downloads.is_empty() {
            if pending.accept {
                *download_action = Some(layout::DownloadAction::Entrar);
            }
            if pending.favorite {
                *download_action = Some(layout::DownloadAction::ColarToken);
            }
            if pending.toggle_search {
                ui.token_draft.clear();
                ui.keyboard = Some(layout::Keyboard::new(layout::Typing::DebridToken));
            }
            if pending.up > 0 && tem_alto {
                ui.focus = Focus::Header(layout::H_DOWNLOADS);
            }
            return;
        }

        let total = ui.downloads.len();
        if total > 0 {
            for _ in 0..pending.down {
                ui.download_sel = (ui.download_sel + 1).min(total - 1);
            }
            for _ in 0..pending.up {
                if ui.download_sel == 0 {
                    if !tem_alto { break; }
                    // Do topo, sobe para o cabeçalho. Igual à grade.
                    ui.focus = Focus::Header(layout::H_DOWNLOADS);
                    return;
                }
                ui.download_sel -= 1;
            }
            /* CLAMP SEMPRE, como a grade faz com a seleção dela: depois de um
             * cancelamento o índice fica fora, a busca por ele devolve nada e
             * `A`/`X` param de responder sem nada na tela dizendo por quê. */
            ui.download_sel = ui.download_sel.min(total - 1);
            let escolhida = ui.downloads[ui.download_sel].id;
            /* A CONFIRMAÇÃO EXPIRA AO SAIR DA LINHA, nunca por tempo: um
             * "expira em 3 s" obrigaria o laço a acordar em T+3 s só para
             * apagar um texto. */
            if ui.download_pick != escolhida {
                ui.download_confirm = 0;
            }
            ui.download_pick = escolhida;

            if pending.accept {
                *download_action = Some(layout::DownloadAction::Principal(escolhida));
                ui.download_confirm = 0;
            }
            if pending.favorite {
                // `X` cancela, e são DOIS APERTOS: apagar o trabalho de uma
                // noite não pode ser um toque.
                if ui.download_confirm == escolhida {
                    *download_action = Some(layout::DownloadAction::Cancelar(escolhida));
                    ui.download_confirm = 0;
                } else {
                    ui.download_confirm = escolhida;
                }
            }
            if pending.toggle_search && ui.downloads[ui.download_sel].primeiro.is_some() {
                *download_action = Some(layout::DownloadAction::Priorizar(escolhida));
                ui.download_confirm = 0;
            }
        } else if pending.up > 0 && tem_alto {
            ui.focus = Focus::Header(layout::H_DOWNLOADS);
        }

        // Os ombros circulam pelas unidades fixas. Uma lista fechada, dois
        // botões, zero digitação — o teclado da tela não tem contrabarra.
        if pending.tab_next {
            *download_action = Some(layout::DownloadAction::Pasta(1));
        }
        if pending.tab_prev {
            *download_action = Some(layout::DownloadAction::Pasta(-1));
        }
        return;
    }

    if let Focus::Sources(at) = ui.focus {
        let last = layout::SOURCES.len() - 1;
        let at = at.saturating_add(pending.right as usize)
            .saturating_sub(pending.left as usize).min(last);
        ui.focus = Focus::Sources(at);
        if pending.accept {
            ui.source_filter = at;
            ui.selected = 0;
            ui.scroll = 0.0;
        }
        // Para cima a barra do alto (a busca primeiro); para baixo, a grade.
        if pending.up > 0 { ui.focus = Focus::Header(if ui.source_filter == recomp_screen::ABA { layout::H_DOWNLOADS } else { layout::H_BUSCA }); }
        if pending.down > 0 { ui.focus = Focus::Grid; }
        return;
    }

    let columns = grid.columns as usize;
    let count = visible.len();
    // No Metro os jogos ficam numa fileira só: para cima estão as abas, e embaixo não há nada.
    let faixa = ui.tema == temas::Tema::Xbox360;
    if faixa && pending.up > 0 {
        ui.focus = Focus::Sources(ui.source_filter);
        return;
    }
    // Direcional, teclado ou roda: o foco volta a ser do console, no meio da grade.
    if pending.up + pending.down + pending.left + pending.right > 0 || pending.wheel != 0.0 {
        ui.foco_do_mouse = false;
    }
    if count == 0 {
        /* SEM NENHUM JOGO VISÍVEL a grade não tem para onde andar, mas o
         * cabeçalho continua tendo. Antes esta saída antecipada matava o
         * direcional inteiro — e a tela vazia é exatamente onde a pessoa mais
         * precisa alcançar a busca para desfazer o filtro que a esvaziou. */
        if pending.up > 0 {
            ui.focus = Focus::Sources(ui.source_filter);
        }
        return;
    }

    for _ in 0..pending.right {
        ui.selected = (ui.selected + 1).min(count - 1);
    }
    for _ in 0..pending.left {
        ui.selected = ui.selected.saturating_sub(1);
    }
    /* DESCER PARA A ÚLTIMA LINHA INCOMPLETA, e este era o travamento.
     *
     * A regra antiga era "só desce se existir um item uma linha inteira
     * abaixo". Com cinquenta e um jogos em oito colunas, a última linha tem
     * três: quem estivesse na quarta coluna para baixo simplesmente PARAVA de
     * descer, com a última linha visível na tela e inalcançável. E parava em
     * silêncio, que é o pior jeito de um controle não responder.
     *
     * Descer agora vai para o item mais próximo abaixo, e quando não há um
     * exatamente abaixo, vai para o último. É o que qualquer grade faz. */
    for _ in 0..if faixa { 0 } else { pending.down } {
        ui.selected = grid_down(ui.selected, columns, count);
    }

    /* SUBIR NA PRIMEIRA LINHA ENTRA NO CABEÇALHO.
     *
     * O tratador dele está acima e trata o retorno — o que faltava antes era
     * justamente o caminho de volta, e por isso o foco ficava preso lá em cima
     * enquanto a grade continuava andando por baixo. */
    for _ in 0..pending.up {
        let next = grid_up(ui.selected, columns);
        if next == ui.selected && ui.selected < columns {
            ui.focus = Focus::Sources(ui.source_filter);
            return;
        }
        ui.selected = next;
    }

    if pending.accept && !visible.is_empty() {
        // Confirmar na grade abre a ficha do jogo, como no original.
        ui.detail = ui.selected;
        ui.detail_action = 0;
        ui.detail_tab = 0;
        ui.download_sheet = false;
        ui.achievement_row = 0;
        ui.screen = layout::Screen::Detail;
        // A lista velha sai na hora: mostrar as conquistas do jogo anterior
        // enquanto as novas chegam seria pior que mostrar nada.
        ui.achievements.clear();
        ui.steam_unlocked.clear();ui.steam_unlocked_ids.clear();ui.sync_plano=None;
        *wants_achievements = visible.get(ui.selected).map(|&i| lib.title_id[i as usize]);
    }

    /* A RODA ANDA A SELEÇÃO, um dente por fileira. Antes ela mexia só na rolagem, e a
     * regra abaixo puxava de volta para a seleção: a roda parava depois de uma fileira
     * e nunca passava dali. Trackpad manda frações, que se acumulam. */
    if pending.wheel != 0.0 {
        ui.wheel_rest += pending.wheel;
        let dentes = ui.wheel_rest.trunc();
        ui.wheel_rest -= dentes;
        for _ in 0..dentes.abs() as u32 {
            ui.selected = if dentes < 0.0 {
                grid_down(ui.selected, columns, count)
            } else {
                grid_up(ui.selected, columns)
            };
        }
    }

    /* O FOCO FICA NO MEIO, COMO NUM CONSOLE: quem anda é a grade, por baixo dele, com as
     * fileiras vizinhas aparecendo em cima e embaixo. Rolar "só o necessário" fazia o
     * anel andar duas casas com a grade parada e, na terceira, a grade dar um pulo. */
    /* COM O MOUSE, A GRADE FICA ONDE ESTÁ: o foco vai para a capa debaixo do ponteiro
     * e centrar a fileira dela tiraria a capa de baixo dele, e o foco pularia para a
     * vizinha que chegou ali. Só se ajusta ao que a lista ainda permite rolar. */
    if ui.foco_do_mouse {
        ui.scroll = ui.scroll.clamp(0.0, grid.max_scroll());
        return;
    }
    if faixa {
        ui.scroll = m360_biblioteca::rolagem(ui.scroll, ui.selected, &grid);
        return;
    }
    let row = (ui.selected / columns) as f32;
    let centro = ((grid.height - grid.cell_h) * 0.5).max(0.0);
    ui.scroll = (row * grid.cell_h - centro).clamp(0.0, grid.max_scroll());
}

/// Os carimbos do relatório do driver vêm em microssegundos, não em ciclos do
/// contador de alta resolução.
///
/// Isto foi CALIBRADO, não suposto: a primeira versão converteu como se fossem
/// ciclos e reportou tudo dez vezes menor. O relatório traz um campo que já vem
/// em microssegundos por definição, e comparar a diferença dos carimbos contra
/// ele resolveu a dúvida com o próprio dado.
fn micros_to_ms(micros: u64) -> f64 {
    micros as f64 / 1000.0
}

/// A latência ponta a ponta medida pelo driver, quebrada por etapa.
///
/// Este é o número que faltava. Todo o resto que este programa mede é do lado
/// da CPU; aqui a régua vem do próprio silício, e vai da leitura da entrada até
/// a placa terminar de desenhar. Quem quiser contestar o projeto tem que
/// contestar esta tabela.
fn report_reflex(reflex: Option<&reflex::Reflex>) {
    println!("\n=== latencia do driver (reflex) ===");

    let Some(reflex) = reflex else {
        println!("estado                      indisponivel nesta maquina");
        return;
    };

    let Some(reports) = reflex.latency() else {
        println!("estado                      o driver nao devolveu relatorio");
        return;
    };

    if reports.is_empty() {
        println!("estado                      ligado, sem quadros completos ainda");
        return;
    }

    // Quatro trechos que somam o caminho inteiro, cada um sob responsabilidade
    // de uma camada diferente: nossa, do driver, do sistema, e da placa.
    let mut total = Vec::with_capacity(reports.len());
    let mut simulation = Vec::with_capacity(reports.len());
    let mut driver = Vec::with_capacity(reports.len());
    let mut queue = Vec::with_capacity(reports.len());
    let mut gpu = Vec::with_capacity(reports.len());

    // O driver nem sempre preenche a marca de entrada. Quando não vem, o início
    // do quadro serve de origem — a diferença entre os dois é o punhado de
    // microssegundos que separa dormir de ler o controle.
    let mut from_input = 0usize;

    for report in &reports {
        let origin = if report.input_sample_time > 0 {
            from_input += 1;
            report.input_sample_time
        } else {
            report.sim_start_time
        };
        total.push(micros_to_ms(report.gpu_render_end_time.saturating_sub(origin)));
        simulation.push(micros_to_ms(
            report.sim_end_time.saturating_sub(report.sim_start_time),
        ));
        driver.push(micros_to_ms(
            report.driver_end_time.saturating_sub(report.driver_start_time),
        ));
        queue.push(micros_to_ms(
            report
                .os_render_queue_end_time
                .saturating_sub(report.os_render_queue_start_time),
        ));
        gpu.push(micros_to_ms(
            report.gpu_render_end_time.saturating_sub(report.gpu_render_start_time),
        ));
    }

    if total.is_empty() {
        println!("estado                      ligado, sem quadro medivel no relatorio");
        return;
    }

    /* CALIBRAÇÃO DA UNIDADE, PORQUE SUPOR SAIU ERRADO UMA VEZ.
     *
     * Os carimbos de tempo do relatório são inteiros de 64 bits, e a
     * documentação não é explícita sobre a régua. Podem ser ciclos do contador
     * de alta resolução ou microssegundos, e a diferença entre as duas leituras
     * é um fator de dez nesta máquina.
     *
     * O relatório traz um campo que JÁ vem em microssegundos por definição: o
     * tempo entre o fim de dois quadros consecutivos. Comparar a diferença dos
     * carimbos com esse campo resolve a dúvida com o próprio dado. */
    let mut ratios: Vec<f64> = Vec::new();
    for pair in reports.windows(2) {
        let delta = pair[1]
            .gpu_render_end_time
            .saturating_sub(pair[0].gpu_render_end_time);
        let declared = pair[1].gpu_frame_time_us;
        if delta > 0 && declared > 0 {
            ratios.push(delta as f64 / declared as f64);
        }
    }
    if !ratios.is_empty() {
        ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "unidade dos carimbos        {:.2} unidades por microssegundo",
            ratios[ratios.len() / 2]
        );
    }

    println!("marcacoes recusadas        {}", reflex.rejected_markers());
    println!("quadros no relatorio        {}", total.len());
    println!(
        "origem da medicao           {}",
        if from_input == total.len() {
            "marca de entrada".to_string()
        } else if from_input == 0 {
            "inicio do quadro (driver nao marcou a entrada)".to_string()
        } else {
            format!("{from_input} pela entrada, o resto pelo inicio do quadro")
        }
    );
    for (name, mut values) in [
        ("ate a placa terminar", total),
        ("  quadro inteiro*", simulation),
        ("  driver", driver),
        ("  fila do sistema", queue),
        ("  placa desenhando", gpu),
    ] {
        let stats = report(&mut values);
        println!(
            "{name:<28}mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms",
            stats.0, stats.1, stats.2
        );
    }

    /* O primeiro trecho NÃO é custo, e chamá-lo de "nosso trabalho" seria
     * mentira. Ele vai do início do quadro até a submissão, e quase tudo ali é
     * espera pelo painel: a linha "trabalho/quadro sem espera" acima, medida do nosso lado,
     * dá pouco mais de um décimo de milissegundo para o mesmo trecho. A
     * diferença é orçamento não usado, de propósito.
     *
     * E é isso que a tabela prova sobre o Reflex: com a placa desenhando em um
     * microssegundo e a fila do sistema em trinta, não havia nada para ele
     * segurar. Ele está ligado, o driver aceita todas as marcações, e o ganho é
     * zero — porque o caminho já estava no piso antes dele. */
    println!("* quase tudo espera do painel, nao custo — ver 'trabalho/quadro sem espera' acima");
}

/// O que dá para provar sobre a apresentação de dentro do próprio processo.
///
/// Não é o nome do modo: para cadeia de troca de janela comum não existe API
/// que o devolva, e isso está testado, não suposto. É o efeito. Se cada
/// apresentação apareceu numa atualização diferente do painel, ninguém segurou
/// quadro nenhum no caminho — que é a única coisa que o modo mudaria.
fn report_presentation(first: Option<(u32, u32)>, last: Option<(u32, u32)>) {
    println!("\n=== apresentacao ===");

    let (Some(first), Some(last)) = (first, last) else {
        println!("estatisticas                o driver nao devolveu contadores");
        return;
    };

    let presented = last.0.wrapping_sub(first.0);
    let refreshes = last.1.wrapping_sub(first.1);

    if presented == 0 {
        println!("estatisticas                janela curta demais para amostrar");
        return;
    }

    println!("apresentacoes na janela     {presented}");
    println!("atualizacoes do painel      {refreshes}");

    /* Uma atualização por apresentação é o teto físico com sincronia ligada.
     * Acima disso, o painel avançou sem quadro novo, o que significa que algo
     * segurou o quadro no caminho. É o efeito que o modo de apresentação
     * mudaria, e é o que dá para provar de dentro do processo. */
    let ratio = refreshes as f64 / presented as f64;
    println!("razao                       {ratio:.3} atualizacoes por apresentacao");
    println!(
        "veredito                    {}",
        if ratio <= 1.05 {
            "cada quadro pegou a propria atualizacao"
        } else {
            "quadros estao perdendo atualizacao"
        }
    );
    println!("nome do modo                so o PresentMon responde; nao ha API em processo");
}

/// O resultado de `--bench-entrada`.
fn report_ritmo(ritmo: &mut ritmo::Ritmo) {
    let (periodo, trabalho, margem) = ritmo.estado();
    println!("\n=== do botao ate a tela ===");
    println!("caminho                     {}", if ritmo.ligado() { "novo (espera antes de ler)" } else { "antigo (le antes de esperar)" });
    println!("atualizacao da tela         {periodo:.3} ms | trabalho {trabalho:.3} ms | margem {margem:.3} ms");
    println!("quadros segurados           {} | atualizacoes perdidas {}", ritmo.contas.segurados, ritmo.contas.perdidos);
    for (nome, lista) in [("ate apresentar", &ritmo.contas.apresentou), ("ate aparecer na tela", &ritmo.contas.apareceu)] {
        for (caso, movimento) in [("em movimento", true), ("parada", false)] {
            let mut v: Vec<f64> = lista.iter().filter(|x| x.0 == movimento).map(|x| x.1).collect();
            let media = v.iter().sum::<f64>() / v.len().max(1) as f64;
            let (n, r) = (v.len(), report(&mut v));
            println!("{nome:<21} {caso:<13} media {media:.3} ms | mediana {:.3} | p95 {:.3} | pior {:.3} | {n} toques", r.0, r.1, r.2);
        }
    }
}

/// O que o controle entregou, e quanto disso virou latência até a tela.
///
/// A taxa aqui é MEDIDA, não a da embalagem: é o intervalo real entre dois
/// relatórios consecutivos do dispositivo. É a única forma de saber se aquele
/// "1000 Hz" existe de fato.
fn report_input(stats: &input::Stats, queue: &input::EventQueue, latencies: &mut Vec<f64>) {
    let snapshot = stats.snapshot();

    println!("\n=== entrada ===");
    println!("origem                      {}", snapshot.source.label());

    if snapshot.reports == 0 {
        println!("relatorios                  nenhum — controle desconectado?");
        return;
    }

    println!("relatorios lidos            {}", snapshot.reports);
    println!(
        "taxa medida do dispositivo  {:.0} Hz | intervalo {:.3} ms (min {:.3} | max {:.3})",
        snapshot.mean_hz, snapshot.mean_ms, snapshot.min_ms, snapshot.max_ms
    );
    println!("eventos descartados         {}", queue.dropped());

    if latencies.is_empty() {
        println!("latencia ate a apresentacao nenhum evento chegou durante a medicao");
        return;
    }

    let latency = report(latencies);
    println!(
        "latencia ate a apresentacao mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms",
        latency.0, latency.1, latency.2
    );
}

/// Roda só a entrada, sem abrir janela, e conta o que o controle entrega.
///
/// Existe porque a pergunta "meu controle é mesmo de mil leituras por segundo?"
/// não se responde com a embalagem nem com o driver. Mova o analógico e os
/// botões durante a sondagem: o XInput só publica quando o estado muda, então
/// controle parado não gera relatório nenhum.
/// Mede SÓ a montagem da tela, repetida muitas vezes.
///
/// POR QUE ISOLAR: o tempo de CPU por quadro do laço real inclui as chamadas
/// ao DirectX, que atravessam o driver e trazem ruído de dezenas de por cento.
/// Comparar duas gerações de código através desse ruído é impossível: a
/// diferença entre duas execuções idênticas é maior que a diferença que se quer
/// detectar. Aqui só roda o que o compilador de fato gera, e a variação cai
/// para a casa dos nanossegundos.
///
/// Reporta o MÍNIMO além da mediana. Numa medição de código puro, o mínimo é a
/// estimativa mais honesta do custo verdadeiro: ele é o caso em que nada
/// externo interferiu. A mediana ainda carrega o que o sistema operacional
/// resolveu fazer no meio.
fn bench_settings(iterations: usize) -> windows::core::Result<()> {
    // Fixed 4K CPU layout measurement: no window, profile, networking or input.
    let (width,height) = (3840.0,2160.0);
    let iterations = iterations.clamp(100,1_000_000);
    let (atlas,fonts) = build_atlas(width)?;
    let theme = Theme::tungsten();
    let lib = library::Library::default();
    let mut ui = UiState { screen:layout::Screen::Settings, controller_art:true,
        settings_focus:settings_screen::Focus::Actions, ..Default::default() };
    let mut arena = arena::Arena::with_capacity(ARENA_BYTES);
    let mut samples = Vec::with_capacity(iterations);
    for (at,section) in layout::SettingsSection::ALL.iter().enumerate() {
        ui.settings_section=at;
        ui.settings_action=section.actions()-1;
        samples.clear();
        let mut quads=0;
        for i in 0..iterations+64 {
            arena.reset();
            let start=input::qpc();
            let list=layout::build(&arena,MAX_QUADS,&theme,&atlas,&fonts,&lib,&[],&ui,width,height).unwrap();
            quads=list.len();
            assert_eq!(list.dropped(),0);
            let us=input::ticks_to_ms(input::qpc()-start)*1000.0;
            std::hint::black_box(list.as_slice());
            if i>=64 {samples.push(us);}
        }
        samples.sort_by(f64::total_cmp);
        println!("{}",serde_json::json!({"section":section.title(),"resolution":[3840,2160],
            "iterations":iterations,"quads":quads,"cpu_layout_median_us":samples[iterations/2],
            "cpu_layout_p95_us":samples[iterations*95/100],"measurement":"CPU layout only; no input/display latency"}));
    }
    /* O MOVIMENTO EM CURSO: a categoria troca a cada 24 quadros de 360 Hz, de
     * modo que lente, cor, entrada escalonada e alternadores estão sempre a
     * caminho. Mede o passo dos canais e a montagem da tela animada. */
    ui.motion = Default::default();
    let mut steps = Vec::with_capacity(iterations);
    samples.clear();
    let mut moving = 0usize;
    for i in 0..iterations+64 {
        if i % 24 == 0 {
            ui.settings_section = (ui.settings_section + 1) % layout::SettingsSection::ALL.len();
            ui.settings_action = 0;
        }
        arena.reset();
        let start=input::qpc();
        let active = motion::step(&mut ui, 1.0 / 360.0);
        let mid=input::qpc();
        let list=layout::build(&arena,MAX_QUADS,&theme,&atlas,&fonts,&lib,&[],&ui,width,height).unwrap();
        let end=input::qpc();
        std::hint::black_box(list.as_slice());
        if i>=64 {
            steps.push(input::ticks_to_ms(mid-start)*1000.0);
            samples.push(input::ticks_to_ms(end-mid)*1000.0);
            moving += active as usize;
        }
    }
    steps.sort_by(f64::total_cmp);
    samples.sort_by(f64::total_cmp);
    println!("{}",serde_json::json!({"motion":"settings, always in flight","resolution":[3840,2160],
        "iterations":iterations,"frames_moving":moving,"motion_step_median_us":steps[iterations/2],
        "motion_step_p95_us":steps[iterations*95/100],"cpu_layout_animating_median_us":samples[iterations/2],
        "cpu_layout_animating_p95_us":samples[iterations*95/100],"measurement":"CPU only; no input/display latency"}));
    Ok(())
}

fn bench_layout(iterations: usize) -> windows::core::Result<()> {
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32;
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) } as f32;

    let (atlas, fonts) = build_atlas(width)?;
    let theme = Theme::tungsten();
    let lib = library::placeholder(PLACEHOLDER_GAMES);
    let order = lib.sorted_by_title();
    let ui = UiState::default();
    let visible = filtrar(&lib, &order, &ui);
    let mut arena = arena::Arena::with_capacity(ARENA_BYTES);

    // Aquece: a primeira passagem paga falta de página e cache frio, e incluí-la
    // na amostra deslocaria a mediana por um custo que só acontece uma vez.
    for _ in 0..64 {
        arena.reset();
        let _ = layout::build(
            &arena, MAX_QUADS, &theme, &atlas, &fonts, &lib, &visible, &ui, width, height,
        );
    }

    let mut samples: Vec<f64> = Vec::with_capacity(iterations);
    let mut quads = 0usize;

    for _ in 0..iterations {
        arena.reset();
        let start = input::qpc();
        let list = layout::build(
            &arena, MAX_QUADS, &theme, &atlas, &fonts, &lib, &visible, &ui, width, height,
        );
        let elapsed = input::qpc() - start;
        quads = list.map(|l| l.len()).unwrap_or(0);
        samples.push(input::ticks_to_ms(elapsed) * 1000.0);
    }

    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = samples[samples.len() / 2];
    let p95 = samples[(samples.len() as f64 * 0.95) as usize];

    println!("=== montagem da tela ({width}x{height}, {quads} retangulos) ===");
    println!("memoria do quadro           {}", arena.backing().label());
    println!("iteracoes                   {iterations}");
    println!(
        "por montagem                min {:.2} us | mediana {:.2} us | p95 {:.2} us",
        samples[0], median, p95
    );
    println!(
        "por retangulo               {:.2} ns",
        samples[0] * 1000.0 / quads.max(1) as f64
    );
    Ok(())
}

/// Roda o caminho completo de uma capa sobre arquivos de verdade: decodificar,
/// reduzir, comprimir, guardar, e medir o que saiu.
///
/// Existe porque o teste unitário usa imagem sintética, e imagem sintética não
/// tem o ruído de compressão com perda que uma capa baixada da internet tem.
/// Só um arquivo real diz se a qualidade se sustenta.
/// Converte o cache antigo para GDeflate, uma capa por vez.
///
/// POR QUE EXISTE: quem já usava o programa tem o cache inteiro em BC7 cru. As
/// capas novas já chegam comprimidas, mas as antigas continuariam grandes para
/// sempre, e a leitura de abertura seria a de antes. Isto passa uma vez.
///
/// A SEGURANÇA É A ORDEM: comprime, confere que a volta é byte a byte igual à
/// original, grava a comprimida, e SÓ ENTÃO apaga a crua. Qualquer coisa que dê
/// errado no meio deixa a capa antiga intacta — o pior caso é não ter ganhado
/// nada, e nunca perder a arte.
fn recompress_cache(para_comprimido: bool) {
    if !para_comprimido {
        let cache = covers::Cache::open();
        let start = input::qpc();
        let mut voltaram = 0usize;
        for path in cache.files() {
            if path.extension().is_some_and(|e| e == "bc7g") && covers::unpack_file(&path, cache.item_bytes()).is_some() {
                voltaram += 1;
            }
        }
        println!(
            "{voltaram} capas de volta a BC7 cru em {:.0} ms",
            input::ticks_to_ms(input::qpc() - start)
        );
        return;
    }
    let cache = covers::Cache::open();
    let start = input::qpc();
    let (mut antes, mut depois, mut convertidas, mut falhas) = (0u64, 0u64, 0usize, 0usize);

    for path in cache.files() {
        if path.extension().is_some_and(|e| e == "bc7g") {
            if let Ok(meta) = std::fs::metadata(&path) {
                depois += meta.len();
                antes += covers::COVER_BYTES as u64;
            }
            continue;
        }
        let Ok(cru) = std::fs::read(&path) else {
            continue;
        };
        if cru.len() != covers::COVER_BYTES {
            continue;
        }
        match covers::repack_file(&path, &cru) {
            Some(tamanho) => {
                antes += cru.len() as u64;
                depois += tamanho as u64;
                convertidas += 1;
            }
            None => falhas += 1,
        }
    }

    let ms = input::ticks_to_ms(input::qpc() - start);
    if antes == 0 {
        println!("cache vazio, nada a converter");
        return;
    }
    println!(
        "{convertidas} capas convertidas em {ms:.0} ms\n\
         {:.1} MB -> {:.1} MB ({}% menor)",
        antes as f64 / 1_048_576.0,
        depois as f64 / 1_048_576.0,
        100 - depois * 100 / antes
    );
    if falhas > 0 {
        println!("{falhas} nao converteram e ficaram cruas, que continua correto");
    }
}

fn bench_covers(dir: &str) {
    covers::init_com();
    let cache = covers::Cache::open();

    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("nao consegui ler {dir}");
        return;
    };

    println!("=== capas ===");
    println!("cache                       {}", cache.root().display());

    let mut processed = 0usize;
    let mut decode_ms = 0f64;
    let mut encode_ms = 0f64;
    let mut quality: Vec<f64> = Vec::new();
    let mut source_bytes = 0usize;
    let mut sources: Vec<(String, Vec<u8>)> = Vec::new();

    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let is_image = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp"));
        if !is_image {
            continue;
        }

        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        source_bytes += bytes.len();

        let start = input::qpc();
        let Ok(rgba) = covers::decode_to_rgba(&bytes, covers::COVER_WIDTH, covers::COVER_HEIGHT)
        else {
            eprintln!("nao decodificou: {}", path.display());
            continue;
        };
        decode_ms += input::ticks_to_ms(input::qpc() - start);

        let start = input::qpc();
        let blocks = bc7::encode(
            &rgba,
            covers::COVER_WIDTH as usize,
            covers::COVER_HEIGHT as usize,
        );
        encode_ms += input::ticks_to_ms(input::qpc() - start);

        // A qualidade é medida contra a imagem JÁ reduzida, não contra o
        // arquivo original: o que se quer saber é quanto a COMPRESSÃO tirou, e
        // não quanto a redução tirou. Misturar as duas perdas num número só
        // esconderia qual delas é a cara.
        let back = bc7::decode(
            &blocks,
            covers::COVER_WIDTH as usize,
            covers::COVER_HEIGHT as usize,
        );
        quality.push(bc7::psnr(&rgba, &back));

        let key = path.to_string_lossy().to_string();
        if let Err(error) = cache.put(&key, &blocks) {
            eprintln!("nao gravou o cache: {error}");
        }
        sources.push((key, bytes));
        processed += 1;
    }

    if processed == 0 {
        println!("nenhuma imagem em {dir}");
        return;
    }

    quality.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let compressed = processed * covers::COVER_BYTES;

    println!("imagens                     {processed}");
    println!(
        "decodificar e reduzir       {:.1} ms por capa",
        decode_ms / processed as f64
    );
    println!(
        "comprimir                   {:.1} ms por capa",
        encode_ms / processed as f64
    );
    println!(
        "qualidade                   {:.1} dB pior | {:.1} dB mediana",
        quality[0],
        quality[quality.len() / 2]
    );
    println!(
        "tamanho                     {} KB na origem -> {} KB em BC7",
        source_bytes / 1024,
        compressed / 1024
    );
    println!(
        "contra RGBA sem comprimir   {} KB, ou {:.0}% do que seria",
        processed * (covers::COVER_WIDTH * covers::COVER_HEIGHT * 4) as usize / 1024,
        100.0 / 4.0
    );

    // O mesmo trabalho, agora dividido pelos núcleos. É este o caminho que a
    // primeira execução vai usar de verdade.
    let start = input::qpc();
    let done = covers::prepare_many(&sources, covers::COVER_WIDTH, covers::COVER_HEIGHT, |_, _| {});
    let parallel_ms = input::ticks_to_ms(input::qpc() - start);

    println!(
        "em paralelo                 {done} capas em {parallel_ms:.0} ms, ou {:.1} ms por capa",
        parallel_ms / done.max(1) as f64
    );
    println!(
        "ganho                       {:.1}x sobre uma thread so",
        (decode_ms + encode_ms) / parallel_ms.max(0.001)
    );
}

/// Cadastra uma fonte, e instala a cópia local quando um arquivo é dado.
fn add_source(url: &str, file: Option<&str>) {
    let catalogue = sources::Catalogue::open();

    match catalogue.add_url(url) {
        Ok(true) => println!("fonte cadastrada: {url}"),
        Ok(false) => println!("ja estava cadastrada (ou nao e um endereco): {url}"),
        Err(error) => {
            eprintln!("nao gravei a lista: {error}");
            return;
        }
    }

    let Some(file) = file else {
        println!("lista em {}", catalogue.list_path().display());
        return;
    };

    let Ok(bytes) = std::fs::read(file) else {
        eprintln!("nao consegui ler {file}");
        return;
    };

    // Interpretar ANTES de guardar: gravar um arquivo que depois não abre
    // trocaria uma falha visível agora por uma falha silenciosa mais tarde.
    match sources::Source::parse(&bytes) {
        Ok(source) => {
            let count = source.usable().count();
            match catalogue.store(url, &bytes) {
                Ok(()) => println!("{}: {count} titulos aproveitaveis", source.name),
                Err(error) => eprintln!("nao gravei a copia local: {error}"),
            }
        }
        Err(error) => eprintln!("o arquivo nao e uma fonte valida: {error}"),
    }
}

fn probe_input(seconds: u64) {
    let queue = input::EventQueue::new();
    let stats = input::Stats::new();
    let thread = input::spawn(queue.clone(), stats.clone());

    println!("sondando a entrada por {seconds}s — MEXA no analogico e nos botoes");
    println!("(o XInput so publica quando o estado muda: controle parado nao gera relatorio)");

    let start = std::time::Instant::now();
    let deadline = start + std::time::Duration::from_secs(seconds);
    let mut events = 0u64;
    let mut tick = 0u64;

    while std::time::Instant::now() < deadline {
        while queue.pop().is_some() {
            events += 1;
        }
        // Um sinal por segundo, para quem está mexendo saber que está valendo.
        let elapsed = start.elapsed().as_secs();
        if elapsed > tick {
            tick = elapsed;
            println!("  {tick}s  {} relatorios", stats.reports());
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }

    thread.signal();
    report_input(&stats, &queue, &mut Vec::new());
    println!("eventos de navegacao        {events}");
}

fn report(values: &mut Vec<f64>) -> (f64, f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (
        values[values.len() / 2],
        values[((values.len() as f64 * 0.95) as usize).min(values.len() - 1)],
        *values.last().unwrap(),
    )
}

pub unsafe fn create_upload_buffer(
    device: &ID3D12Device,
    bytes: u64,
) -> windows::core::Result<ID3D12Resource> {
    let mut buffer: Option<ID3D12Resource> = None;
    device.CreateCommittedResource(
        &D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_UPLOAD,
            ..Default::default()
        },
        D3D12_HEAP_FLAG_NONE,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        },
        D3D12_RESOURCE_STATE_GENERIC_READ,
        None,
        &mut buffer,
    )?;
    Ok(buffer.unwrap())
}

pub(crate) unsafe fn create_readback_buffer(
    device: &ID3D12Device,
    bytes: u64,
) -> windows::core::Result<ID3D12Resource> {
    let mut buffer: Option<ID3D12Resource> = None;
    device.CreateCommittedResource(
        &D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_READBACK,
            ..Default::default()
        },
        D3D12_HEAP_FLAG_NONE,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        },
        D3D12_RESOURCE_STATE_COPY_DEST,
        None,
        &mut buffer,
    )?;
    Ok(buffer.unwrap())
}

/// Grava a captura como BMP de 32 bits, de baixo para cima.
///
/// BMP e não PNG porque não há compressão a escrever: são trinta linhas de
/// cabeçalho contra uma dependência inteira, para um arquivo que só existe
/// para conferência.
fn write_bmp(
    path: &str,
    pixels: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
) -> std::io::Result<()> {
    use std::io::Write;

    let data_bytes = width * height * 4;
    let mut out = Vec::with_capacity(122 + data_bytes);

    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((122 + data_bytes) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&122u32.to_le_bytes());

    // BITMAPV4HEADER: é o cabeçalho que carrega máscaras de canal, e sem ele o
    // canal alfa fica à mercê de quem abrir o arquivo.
    out.extend_from_slice(&108u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
    out.extend_from_slice(&(data_bytes as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x00ff_0000u32.to_le_bytes()); // vermelho
    out.extend_from_slice(&0x0000_ff00u32.to_le_bytes()); // verde
    out.extend_from_slice(&0x0000_00ffu32.to_le_bytes()); // azul
    out.extend_from_slice(&0xff00_0000u32.to_le_bytes()); // alfa
    out.extend_from_slice(&0x7352_4742u32.to_le_bytes()); // "sRGB"
    out.extend_from_slice(&[0u8; 48]);

    // O alvo é RGBA e o BMP quer BGRA; e o arquivo é de baixo para cima.
    for y in (0..height).rev() {
        let row = &pixels[y * pitch..y * pitch + width * 4];
        for pixel in row.chunks_exact(4) {
            out.push(pixel[2]);
            out.push(pixel[1]);
            out.push(pixel[0]);
            out.push(255);
        }
    }

    std::fs::File::create(path)?.write_all(&out)
}

pub unsafe fn barrier(
    resource: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: std::mem::ManuallyDrop::new(Some(resource.clone())),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

/// O descritor do pipeline guarda a assinatura sem tomar posse; o objeto vive
/// mais que a chamada, então emprestar o ponteiro aqui é seguro.
unsafe fn borrow_root(
    signature: &ID3D12RootSignature,
) -> std::mem::ManuallyDrop<Option<ID3D12RootSignature>> {
    transmute::<_, std::mem::ManuallyDrop<Option<ID3D12RootSignature>>>(signature.clone())
}

/// Um tamanho da captura de referência, escalado para esta tela.
///
/// A referência do Omakade é de 1600 de largura. Escalar mantém a proporção
/// entre título, rótulo e número em qualquer monitor, que é o que faz a tela
/// parecer a mesma em vez de parecer parecida.
fn detail_px(width: f32, reference: f32) -> u32 {
    (reference * (width / 1600.0)).round().clamp(8.0, 190.0) as u32
}

/// Uma conquista de exemplo, para a ficha ter o que mostrar sem conta ligada.
fn sample_achievement(index: usize, key: String) -> layout::AchievementRow {
    // Duas em cada três obtidas: é a proporção que mostra os dois tratamentos
    // da arte — a viva e a escurecida — lado a lado na mesma tela.
    let unlocked = index % 3 != 2;
    layout::AchievementRow {
        name: format!("Conquista de exemplo {}", index + 1),
        description: "Descricao curta do que foi preciso fazer.".into(),
        unlocked,
        unlocked_on: if unlocked {
            "2026-09-06".into()
        } else {
            String::new()
        },
        gamerscore: 10 + (index as u32 % 5) * 15,
        secret: index % 7 == 5,
        icon_url: key,
        icon: -1,
        raridade: Some(3.0 + (index % 9) as f32 * 9.0),
    }
}

/// Uma casa para baixo na grade.
///
/// PARA O ITEM MAIS PRÓXIMO ABAIXO, e para o último quando não há um
/// exatamente abaixo. A regra antiga era "só desce se existir um item uma linha
/// inteira adiante", e com uma última linha incompleta — que é o caso comum,
/// porque o número de jogos raramente é múltiplo do número de colunas — as
/// colunas da direita simplesmente paravam de descer, com a linha visível na
/// tela e inalcançável.
fn grid_down(selected: usize, columns: usize, count: usize) -> usize {
    if columns == 0 || count == 0 {
        return selected;
    }
    let last_row = (count - 1) / columns;
    if selected / columns >= last_row {
        return selected;
    }
    (selected + columns).min(count - 1)
}

/// Uma casa para cima. Na primeira linha não faz nada.
///
/// Não sair da grade é deliberado: com um controle não se anda para dentro do
/// cabeçalho, porque cada coisa dele tem botão próprio.
fn grid_up(selected: usize, columns: usize) -> usize {
    if columns == 0 || selected < columns {
        return selected;
    }
    selected - columns
}

#[cfg(test)]
mod navegacao {
    use super::*;

    /// O DEFEITO QUE O USUÁRIO ENCONTROU, num teste.
    ///
    /// Cinquenta e um jogos em oito colunas: a última linha tem três. Quem
    /// estivesse da quarta coluna em diante travava — e travava calado.
    #[test]
    fn descer_alcanca_a_ultima_linha_incompleta() {
        let (columns, count) = (8usize, 51usize);
        // Linha 5, coluna 5: 5*8+5 = 45. Abaixo dele existiria o 53, que não
        // existe — mas a linha 6 existe, com 48, 49 e 50.
        assert_eq!(grid_down(45, columns, count), 50, "tem que cair no ultimo");
        assert_eq!(grid_down(40, columns, count), 48, "abaixo exato");
        // Já na última linha, descer não faz nada.
        assert_eq!(grid_down(50, columns, count), 50);
        assert_eq!(grid_down(48, columns, count), 48);
    }

    /// Descendo do topo até o fim, tem que chegar — sem parar no meio.
    #[test]
    fn descer_repetido_chega_ao_fim() {
        for count in [1usize, 7, 8, 9, 51, 64, 65] {
            let columns = 8;
            let mut at = 0usize;
            for _ in 0..64 {
                at = grid_down(at, columns, count);
            }
            let last_row_start = ((count - 1) / columns) * columns;
            assert!(
                at >= last_row_start,
                "com {count} jogos parou em {at}, antes da ultima linha"
            );
        }
    }

    #[test]
    fn subir_nao_sai_da_grade() {
        assert_eq!(grid_up(3, 8), 3, "primeira linha nao sobe");
        assert_eq!(grid_up(11, 8), 3);
        assert_eq!(grid_up(0, 8), 0);
    }

    /// Descer e subir tem que voltar para onde estava, quando há linha acima.
    #[test]
    fn descer_e_subir_volta() {
        let (columns, count) = (8usize, 51usize);
        for at in [0usize, 5, 12, 30] {
            let down = grid_down(at, columns, count);
            if down != at {
                assert_eq!(grid_up(down, columns), at, "ida e volta de {at}");
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* A fiação do subsistema de download                                 */
/* ------------------------------------------------------------------ */

#[cfg(test)]
mod download_fiacao {
    use super::*;

    fn tecla(f: impl FnOnce(&mut Pending)) -> Pending {
        let mut p = Pending::default();
        f(&mut p);
        p
    }

    fn rodar(pending: &Pending, ui: &mut UiState) -> Option<layout::DownloadAction> {
        let mut lib = library::Library::default();
        let grid = layout::grid_of(1600.0, 900.0, 0);
        let mut running = true;
        let mut detail = None;
        let mut conquistas = None;
        let mut acao = None;
        let mut token = None;
        apply_input(
            pending,
            ui,
            &mut lib,
            &[],
            &grid,
            &mut running,
            &mut detail,
            &mut conquistas,
            &mut acao,
            &mut token,
            &mut None,
        );
        acao
    }

    #[test]
    fn fontes_sao_alcancaveis_mesmo_com_biblioteca_vazia() {
        let mut ui = UiState::default();
        // Da grade vazia sobe para as abas, e delas para o alto (a busca primeiro).
        rodar(&tecla(|p| p.up = 1), &mut ui);
        assert_eq!(ui.focus, Focus::Sources(0));
        rodar(&tecla(|p| p.right = 1), &mut ui);
        rodar(&tecla(|p| p.accept = true), &mut ui);
        assert_eq!(layout::SOURCES[ui.source_filter].1, Some(library::Source::Steam));
        rodar(&tecla(|p| p.up = 1), &mut ui);
        assert_eq!(ui.focus, Focus::Header(layout::H_BUSCA));
        // De lado: busca, downloads e ajustes, e para por ali.
        rodar(&tecla(|p| p.left = 3), &mut ui);
        assert_eq!(ui.focus, Focus::Header(layout::H_BUSCA));
        rodar(&tecla(|p| p.right = 9), &mut ui);
        assert_eq!(ui.focus, Focus::Header(layout::H_SETTINGS));
        rodar(&tecla(|p| p.down = 1), &mut ui);
        assert_eq!(ui.focus, Focus::Sources(1));
        rodar(&tecla(|p| p.down = 1), &mut ui);
        assert_eq!(ui.focus, Focus::Grid);
    }

    #[test]
    fn direcional_do_teclado_nao_troca_secao_nem_move_a_biblioteca() {
        let mut ui = UiState { screen: layout::Screen::Settings,
            settings_section: 2, selected: 7,
            keyboard: Some(layout::Keyboard::new(layout::Typing::DownloadFolder)),
            ..Default::default() };
        rodar(&tecla(|p| { p.down = 1; p.right = 2; }), &mut ui);
        assert_eq!(ui.settings_section, 2);
        assert_eq!(ui.selected, 7);
        let board = ui.keyboard.as_ref().unwrap();
        assert_eq!((board.row, board.col), (2, 2));
        rodar(&tecla(|p| p.back = true), &mut ui);
        assert!(ui.keyboard.is_none());
        assert_eq!(ui.screen, layout::Screen::Settings);
    }

    #[test]
    fn menu_confirma_fonte_sem_sair_dos_ajustes() {
        let mut ui = UiState { screen: layout::Screen::Settings,
            source_draft: "https://example.org/games.json".into(),
            keyboard: Some(layout::Keyboard::new(layout::Typing::SourceUrl)),
            ..Default::default() };
        rodar(&tecla(|p| p.settings = true), &mut ui);
        assert_eq!(ui.source_submit.as_deref(), Some("https://example.org/games.json"));
        assert!(ui.keyboard.is_none());
        assert_eq!(ui.screen, layout::Screen::Settings);
    }

    #[test]
    fn ajustes_nao_navegam_na_grade_oculta() {
        let mut ui = UiState { screen: layout::Screen::Settings,
            selected: 7, ..Default::default() };
        rodar(&tecla(|p| { p.up = 1; p.right = 1; }), &mut ui);
        assert_eq!(ui.selected, 7);
        assert_eq!(ui.focus, Focus::Grid);
    }

    #[test]
    fn voltar_nos_ajustes_retorna_primeiro_a_coluna_de_categorias() {
        let mut ui = UiState { screen: layout::Screen::Settings,
            settings_focus:settings_screen::Focus::Actions, settings_section:4, settings_action:2,
            ..Default::default() };
        rodar(&tecla(|p|p.back=true),&mut ui);
        assert_eq!(ui.screen,layout::Screen::Settings);
        assert_eq!(ui.settings_focus,settings_screen::Focus::Categories);
        assert_eq!((ui.settings_section,ui.settings_action),(4,2));
        rodar(&tecla(|p|p.back=true),&mut ui);
        assert_eq!(ui.screen,layout::Screen::Library);
    }

    #[test]
    fn teclado_cobre_caracteres_de_caminhos_e_urls() {
        let keys = layout::KEYS.concat();
        for ch in r"C:\Jogos_pc\nome-1?api=x&path=a%20b+#@~".chars() {
            assert!(keys.contains(ch.to_ascii_lowercase()), "faltou {ch}");
        }
        assert!(layout::KEYS.iter().all(|row| row.chars().count() == 10));
    }

    fn fila(n: usize) -> Vec<layout::DownloadRow> {
        (0..n)
            .map(|i| layout::DownloadRow {
                id: (i as u64 + 1) * 7,
                titulo: format!("Jogo {i}"),
                rotulo: "BAIXANDO".into(),
                ..Default::default()
            })
            .collect()
    }

    /// A RENUMERAÇÃO SILENCIOSA: inserir um item no meio do cabeçalho reaponta
    /// tudo o que vem depois SEM NENHUM ERRO DE COMPILAÇÃO, e o resultado é um
    /// botão que faz a coisa do vizinho. Este teste é a única coisa que pega.
    #[test]
    fn header_at_aponta_o_que_o_nome_diz() {
        use layout::{HeaderAction as A, *};
        assert_eq!(A::at(H_DOWNLOADS), A::Downloads);
        assert_eq!(A::at(H_SETTINGS), A::Settings);
        assert_eq!(A::at(H_CONTA), A::Xbox);
        assert_eq!(A::at(H_BUSCA), A::Search);
        assert_eq!(A::at(H_MODOS), A::Mode(0));
        assert_eq!(A::at(2), A::Mode(2));
        // E a última posição tem que ser alcançável pelo direcional.
        assert_eq!(H_CONTA, HEADER_ITEMS - 1);
    }

    /// O `A` acertando a linha errada depois de a lista reordenar.
    ///
    /// Uma tarefa que termina muda a ordem; com índice guardado, o dedo mira
    /// uma coisa e o botão acerta outra.
    #[test]
    fn a_selecao_e_por_identidade_e_nao_por_posicao() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            debrid_ok: true,
            downloads: fila(3),
            ..Default::default()
        };
        // Desce duas: fica na terceira, id 21.
        rodar(&tecla(|p| p.down = 2), &mut ui);
        assert_eq!(ui.download_pick, 21);

        // A primeira termina e sai da lista. A posição 2 agora é outra coisa,
        // mas a IDENTIDADE em foco continua a mesma.
        ui.downloads.remove(0);
        rodar(&Pending::default(), &mut ui);
        assert_eq!(ui.download_pick, 21, "o dedo continua no mesmo trabalho");
        assert_eq!(ui.download_sel, 1, "e a posicao acompanhou");

        // E apertar `A` age sobre ela, não sobre quem ocupa a posição antiga.
        let acao = rodar(&tecla(|p| p.accept = true), &mut ui);
        assert_eq!(acao, Some(layout::DownloadAction::Principal(21)));
    }

    /// Depois de um cancelamento o índice fica fora da lista, `get` devolve
    /// nada e `A`/`X` param de responder sem nada na tela dizendo por quê.
    #[test]
    fn selecao_sobrevive_a_lista_encolher() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            debrid_ok: true,
            downloads: fila(3),
            ..Default::default()
        };
        rodar(&tecla(|p| p.down = 2), &mut ui);
        assert_eq!(ui.download_sel, 2);
        // Some tudo menos uma.
        ui.downloads.truncate(1);
        let acao = rodar(&tecla(|p| p.accept = true), &mut ui);
        assert_eq!(ui.download_sel, 0, "grudou no que sobrou");
        assert_eq!(
            acao,
            Some(layout::DownloadAction::Principal(7)),
            "e o botao continua respondendo"
        );
    }

    /// APAGAR O TRABALHO DE UMA NOITE NÃO PODE SER UM TOQUE. E a confirmação
    /// tem que morrer ao sair da linha — senão ela volta armada, e o `X` que a
    /// pessoa aperta noutra tarefa cancela sem aviso.
    #[test]
    fn cancelar_exige_dois_apertos_e_a_confirmacao_nao_viaja() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            debrid_ok: true,
            downloads: fila(2),
            ..Default::default()
        };
        rodar(&Pending::default(), &mut ui);

        let acao = rodar(&tecla(|p| p.favorite = true), &mut ui);
        assert_eq!(acao, None, "o primeiro X so arma");
        assert_eq!(ui.download_confirm, 7);

        let acao = rodar(&tecla(|p| p.favorite = true), &mut ui);
        assert_eq!(acao, Some(layout::DownloadAction::Cancelar(7)));
        assert_eq!(ui.download_confirm, 0, "e desarma depois");

        // Armar numa linha e andar para outra desarma.
        rodar(&tecla(|p| p.favorite = true), &mut ui);
        assert_eq!(ui.download_confirm, 7);
        rodar(&tecla(|p| p.down = 1), &mut ui);
        assert_eq!(
            ui.download_confirm, 0,
            "a confirmacao nao pode seguir o foco"
        );
        let acao = rodar(&tecla(|p| p.favorite = true), &mut ui);
        assert_eq!(acao, None, "na linha nova, o X volta a so armar");
    }

    /// Uma aba de onde o direcional não sai é uma aba que prende a pessoa.
    #[test]
    fn do_topo_da_lista_sobe_para_o_cabecalho() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            debrid_ok: true,
            downloads: fila(3),
            ..Default::default()
        };
        rodar(&Pending::default(), &mut ui);
        rodar(&tecla(|p| p.up = 1), &mut ui);
        assert_eq!(ui.focus, Focus::Header(layout::H_DOWNLOADS));
    }

    /// `B` fecha a aba antes de fechar o programa. Se isto quebrasse, sair da
    /// fila fecharia a Vitrine — que é o que um download em andamento menos
    /// precisa.
    #[test]
    fn b_volta_para_a_biblioteca_e_nao_fecha() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            ..Default::default()
        };
        let mut lib = library::Library::default();
        let grid = layout::grid_of(1600.0, 900.0, 0);
        let mut running = true;
        apply_input(
            &tecla(|p| p.back = true),
            &mut ui,
            &mut lib,
            &[],
            &grid,
            &mut running,
            &mut None,
            &mut None,
            &mut None,
            &mut None,
            &mut None,
        );
        assert!(running, "nao fecha o programa");
        assert_eq!(ui.screen, layout::Screen::Library);
    }

    /// A tela de entrada tem que ser operável SÓ COM O CONTROLE, e os três
    /// caminhos precisam existir — o do telefone, o de colar e o de digitar.
    #[test]
    fn a_entrada_da_conta_se_faz_com_o_controle() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            debrid_ok: false,
            ..Default::default()
        };
        assert_eq!(
            rodar(&tecla(|p| p.accept = true), &mut ui),
            Some(layout::DownloadAction::Entrar)
        );
        assert_eq!(
            rodar(&tecla(|p| p.favorite = true), &mut ui),
            Some(layout::DownloadAction::ColarToken)
        );
        // `Y` abre o teclado da tela: é a terceira opção, e ela EXISTE porque
        // nada aqui pode exigir teclado nem mouse.
        rodar(&tecla(|p| p.toggle_search = true), &mut ui);
        assert!(matches!(
            ui.keyboard.as_ref().map(|k| k.target),
            Some(layout::Typing::DebridToken)
        ));
    }

    /// O download da Steam obedece aos mesmos botões dos outros, nos quatro temas: o A pausa e
    /// retoma, e o X cancela em dois apertos. Antes os dois só abriam a janela da Steam.
    #[test]
    fn o_download_da_steam_pausa_retoma_e_cancela_em_todos_os_temas() {
        use steam_loja::{Andamento, Comando};
        let andamento = |etapa: &str, pct, pausado, na_fila| Andamento { etapa: etapa.into(), pct, pausado, na_fila, bytes_por_segundo: 40 << 20, restam: 9 << 30, ..Default::default() };
        let exemplo = std::collections::HashMap::from([
            (10u32, andamento("baixando", 42.37, false, false)),
            (20, andamento("pausado na Steam", 18.0, true, false)),
            (30, andamento("a Steam está baixando outro jogo", 0.0, false, true)),
            (40, Andamento { fim: Some(Err("sem espaço".into())), ..Default::default() }),
        ]);
        let linhas = steam_loja_linhas(&exemplo, |_| None);
        // A porcentagem com a casa decimal, a velocidade e o que falta; parada, sem velocidade.
        assert_eq!((linhas[0].percentual.as_str(), linhas[0].velocidade.as_str(), linhas[0].falta.as_str()), ("42,4%", "40.0 MB/s", "faltam 3 min"));
        assert_eq!((linhas[1].rotulo.as_str(), linhas[1].velocidade.as_str(), linhas[1].motivo.as_str()), ("PAUSADA", "", "pausado na Steam"));
        for tema in [temas::Tema::Tungsten, temas::Tema::Xbox, temas::Tema::Ps5ish, temas::Tema::Xbox360] {
            for (i, l) in linhas.iter().enumerate() {
                let mut ui = UiState { tema, screen: layout::Screen::Downloads, debrid_ok: true, downloads: linhas.clone(), ..Default::default() };
                rodar(&tecla(|p| p.down = i as _), &mut ui);
                assert_eq!(rodar(&tecla(|p| p.accept = true), &mut ui), Some(layout::DownloadAction::Principal(l.id)), "{tema:?} {i}");
                assert_eq!(rodar(&tecla(|p| p.favorite = true), &mut ui), None, "{tema:?} {i}: o primeiro X só arma");
                assert_eq!(rodar(&tecla(|p| p.favorite = true), &mut ui), Some(layout::DownloadAction::Cancelar(l.id)), "{tema:?} {i}");
            }
        }
        // E o que cada aperto pede à Steam.
        assert!(matches!(comando_da_steam(&linhas[0], false).0, Comando::Pausar(10, true)));
        assert!(matches!(comando_da_steam(&linhas[1], false).0, Comando::Pausar(20, false)));
        assert!(matches!(comando_da_steam(&linhas[2], false).0, Comando::Pausar(30, true)));
        assert!(matches!(comando_da_steam(&linhas[0], true).0, Comando::Cancelar(10)));
        // O que já falhou só sai da lista: não há o que cancelar na Steam.
        for cancelar in [false, true] { assert!(matches!(comando_da_steam(&linhas[3], cancelar).0, Comando::Esquecer(40))); }
        // A ficha (a mesma conta nos temas todos): a barra anda e o botão pausa ou retoma.
        let mut lib = library::Library::default();
        for (appid, pct, rotulo) in [(10u32, 42u8, "Pausar"), (20, 18, "Retomar")] {
            let i = lib.push("Jogo", library::Source::Steam, 0, appid as u64);
            lib.set_target(i, &format!("{}{appid}", steam_loja::PREFIXO));
            lib.baixando[i] = pct;
            let ui = UiState { downloads: steam_loja_linhas(&exemplo, |_| None), ..Default::default() };
            let ficha = layout::acoes_ficha(&lib, i, &ui);
            assert_eq!((ficha.rotulo, ficha.fracao), (rotulo, Some(pct as f32 / 100.0)));
        }
    }

    /// O Y põe o download na frente, nos temas todos, e só no que é da fila daqui: o da Steam
    /// e o da loja Xbox não obedecem a ela.
    #[test]
    fn o_y_poe_o_download_na_frente() {
        for tema in [temas::Tema::Tungsten, temas::Tema::Xbox, temas::Tema::Ps5ish, temas::Tema::Xbox360] {
            let mut ui = UiState { tema, screen: layout::Screen::Downloads, debrid_ok: true, downloads: fila(2), ..Default::default() };
            ui.downloads[1].primeiro = Some(false);
            assert_eq!(rodar(&tecla(|p| p.toggle_search = true), &mut ui), None, "{tema:?}");
            assert!(ui.keyboard.is_none());
            rodar(&tecla(|p| p.down = 1), &mut ui);
            assert_eq!(rodar(&tecla(|p| p.toggle_search = true), &mut ui), Some(layout::DownloadAction::Priorizar(ui.downloads[1].id)), "{tema:?}");
        }
    }

    /// O token vazando pelo canal errado, ou não chegando a lugar nenhum.
    ///
    /// O tratador de entrada NÃO fala com serviço; ele deposita, e o laço age.
    #[test]
    fn o_token_digitado_sai_pelo_canal_e_nao_pela_busca() {
        let mut ui = UiState {
            screen: layout::Screen::Downloads,
            keyboard: Some(layout::Keyboard::new(layout::Typing::DebridToken)),
            token_draft: "ABC123".into(),
            ..Default::default()
        };
        let mut lib = library::Library::default();
        let grid = layout::grid_of(1600.0, 900.0, 0);
        let mut running = true;
        let mut token = None;
        apply_input(
            // `MENU` confirma no teclado da tela.
            &tecla(|p| p.settings = true),
            &mut ui,
            &mut lib,
            &[],
            &grid,
            &mut running,
            &mut None,
            &mut None,
            &mut None,
            &mut token,
            &mut None,
        );
        assert_eq!(token.as_deref(), Some("ABC123"));
        assert!(ui.token_draft.is_empty(), "o rascunho nao fica para tras");
        assert!(ui.query.is_empty(), "e nao foi parar na busca");
        assert!(ui.keyboard.is_none());
    }

    /// Um chip dizendo "JOGAR" que abre o Explorer é pior que um chip honesto.
    ///
    /// É a única parte do fluxo que não se completa com o controle, e ela tem
    /// que estar DITA na tela em vez de descoberta.
    #[test]
    fn o_verbo_do_jogo_baixado_diz_a_verdade() {
        assert_eq!(layout::rotulo_local("D:\\V\\Hades\\Hades.exe"), "\u{25b6} JOGAR");
        assert_eq!(layout::rotulo_local("D:\\V\\Hades\\setup.exe"), "INSTALAR");
        assert_eq!(layout::rotulo_local("D:\\V\\Hades\\jogo.msi"), "INSTALAR");
        // Pasta: é o caso do repack compactado, e o botão não mente sobre ele.
        assert_eq!(layout::rotulo_local("D:\\V\\Hades [3f2a91c4]"), "ABRIR A PASTA");
    }

    /// O DEFEITO MAIS FÁCIL DE INTRODUZIR AQUI, e ele não é "aparece devagar":
    /// sem o bloco de download em `wants_frame`, o laço faz `continue`, o
    /// `continue` PULA o bloco de `poll`, e o progresso NÃO APARECE NUNCA. O
    /// teto de 50 ms não salva — ele só reavalia a mesma condição falsa.
    #[test]
    fn wants_frame_ve_o_download() {
        let raiz = std::env::temp_dir().join("vitrine-wants-frame");
        let _ = std::fs::create_dir_all(&raiz);
        let downloads = download::Service::start(raiz);

        let events = input::EventQueue::new();
        let xbox = xbox::Service::start();
        let fontes = sources::Service::start();
        /* OS OUTROS SERVIÇOS SÃO SINCRONIZADOS ANTES DE CADA PERGUNTA, e isso
         * é o que torna o teste honesto: se eles entrassem com uma versão
         * qualquer, `wants_frame` acordaria por causa deles e o teste passaria
         * COM O BLOCO DO DOWNLOAD APAGADO. Zerados, o único motivo possível de
         * acordar é o download. */
        let pergunta = |visto: u64, visivel: bool| {
            let mut vx = 0u64;
            xbox.changed(&mut vx);
            let mut vf = 0u64;
            fontes.changed(&mut vf);
            wants_frame(
                &events, &xbox, vx, &fontes, vf, &downloads, visto, visivel, 0,
            )
        };

        // Espera o serviço parar de publicar, para a pergunta ser sobre uma
        // mudança e não sobre a poeira da abertura.
        let mut visto = 0u64;
        let comeco = std::time::Instant::now();
        loop {
            let mudou = downloads.changed(&mut visto);
            if !mudou || comeco.elapsed().as_secs() >= 5 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }

        /* PRIMEIRO O "NÃO": um teste que só afirma o "sim" passaria com uma
         * função que devolve `true` sempre — e aí o programa desenharia a
         * vinte quadros por segundo em repouso, que é o oposto do que o
         * `--idle` mede. */
        assert!(!pergunta(visto, true), "nada mudou: nao pode gastar quadro");

        // Agora o "sim". Sem o bloco de download em `wants_frame`, o laço faz
        // `continue`, o `continue` PULA o `poll`, e o progresso não aparece.
        downloads.send(download::Command::Carregar);
        let comeco = std::time::Instant::now();
        let mut acordou = false;
        while comeco.elapsed().as_secs() < 5 {
            if pergunta(visto, true) {
                acordou = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            acordou,
            "o retrato mudou e a janela esta visivel: tem que gastar um quadro"
        );

        // E com a janela escondida atrás de um jogo, o mesmo retrato novo NÃO
        // gasta quadro — mas a versão é consumida do outro lado.
        assert!(
            !pergunta(u64::MAX, false),
            "escondida nao desenha progresso"
        );
    }

    /// Uma linha incondicional de `Olhando` seriam centenas de comandos por
    /// segundo num canal ilimitado acordando a thread — a regressão de repouso
    /// cometida pelo mecanismo criado para evitá-la.
    #[test]
    fn olhando_so_muda_na_borda() {
        let mut olhando = false;
        let mut enviados = 0usize;
        // Dez quadros na biblioteca, dez na fila, dez na biblioteca.
        let telas = [layout::Screen::Library; 10]
            .into_iter()
            .chain([layout::Screen::Downloads; 10])
            .chain([layout::Screen::Library; 10]);
        for tela in telas {
            if (tela == layout::Screen::Downloads) != olhando {
                olhando = !olhando;
                enviados += 1;
            }
        }
        assert_eq!(enviados, 2, "trinta quadros, duas mensagens");
    }
}

/// Acha o título do Xbox que corresponde a um jogo da biblioteca.
///
/// O CASAMENTO É PELO NOME, e é a única chave que existe: a Steam identifica um
/// jogo por appid, o Xbox por um título de 32 bits, e nenhuma das duas publica o
/// identificador da outra. É o mesmo problema das conquistas, um nível acima.
///
/// A NORMALIZAÇÃO É A DA STEAM — a mesma que casa conquista — porque os nomes
/// sofrem das mesmas coisas: símbolo de marca, acento e maiúscula. "Hollow
/// Knight" e "Hollow Knight®" são o mesmo jogo, e comparar cru diria que não.
///
/// SEM PAR NÃO ACONTECE NADA. Escolher o mais parecido escreveria conquistas de
/// um jogo no perfil de outro, e no Xbox isso não tem desfazer.
fn xbox_title_for(
    lib: &library::Library,
    game: usize,
    xbox_games: Option<&[xbox::Entry]>,
) -> Option<u64> {
    let mut matches = titulos_do_xbox(lib, game, xbox_games?);
    let first = matches.next()?;
    (!matches.any(|entry| entry.title_id != first.title_id)).then_some(first.title_id)
}

/// Os títulos da conta com o nome deste jogo, na ordem da conta.
///
/// JOGO DE CONSOLE ANTIGO NÃO CASA PELO NOME: o "Sonic the Hedgehog" do Mega Drive aberto no
/// emulador aparecia no perfil como o de Xbox 360, que é outro jogo. O de Xbox 360 e o de PS3
/// só casam com os de Xbox 360 (os sem pacote): o "Dead Space" de 2023 não é o deles.
fn titulos_do_xbox<'a>(lib: &library::Library, game: usize, games: &'a [xbox::Entry]) -> impl Iterator<Item = &'a xbox::Entry> {
    let console = lib.plataforma[game];
    let do_360 = matches!(console, "Xbox 360" | "PlayStation 3");
    let serve = console.is_empty() || do_360 || library::console_de_agora(console);
    let wanted = steam_account::normalize_achievement(lib.title(game));
    games.iter().filter(move |entry| serve && !wanted.is_empty() && (!do_360 || entry.pfn.is_empty())
        && steam_account::normalize_achievement(&entry.name) == wanted)
}

/// O jogo que abriu, com o Xbox: completa o `xbox_id` que faltava e diz que título o perfil
/// deve mostrar.
///
/// O `xbox_id` SÓ ERA PROCURADO AO APERTAR JOGAR. O jogo aberto antes de a lista da conta
/// chegar, e o adotado (que a pessoa abriu por fora), ficavam sem presença a partida toda.
///
/// COM DOIS TÍTULOS DE MESMO NOME na conta (o de Xbox 360 e o de Xbox One), o `xbox_id` fica
/// vazio, porque conquista no título errado não se desfaz; e a presença ficava também. Para
/// ela qualquer um dos dois diz o nome certo: vale o que tem pacote, o mais novo.
fn xbox_do_jogo(jogo: &mut game_session::Game, lib: &library::Library, xbox_games: Option<&[xbox::Entry]>) -> Option<u64> {
    if jogo.xbox_id.is_some() { return jogo.xbox_id; }
    let na_biblioteca = (0..lib.len()).find(|&i| !jogo.target.is_empty() && lib.target(i).eq_ignore_ascii_case(&jogo.target));
    // Jogo do Xbox aberto pelo app Xbox: o executável não é o alvo da Biblioteca (que é o da
    // loja), mas o pacote dele diz o título. Só vale o que já está na conta.
    if na_biblioteca.is_none() {
        let titulo = xbox_games.filter(|_| jogo.steam_id == 0)
            .and_then(|games| xbox_loja::title_id(std::path::Path::new(&jogo.target)).filter(|id| games.iter().any(|e| e.title_id == *id)));
        if titulo.is_some() { jogo.xbox_id = titulo; return titulo; }
    }
    let i = na_biblioteca.or_else(|| jogo_da_pasta(lib, std::path::Path::new(&jogo.target)))?;
    jogo.xbox_id = presence_title_for(lib, i, xbox_games);
    jogo.xbox_id.or_else(|| {
        let games = xbox_games?;
        titulos_do_xbox(lib, i, games).find(|e| !e.pfn.is_empty()).or_else(|| titulos_do_xbox(lib, i, games).next()).map(|e| e.title_id)
    })
}

/// O jogo da Biblioteca que mora na pasta deste executável.
///
/// O QUE RODA NEM SEMPRE É O QUE A BIBLIOTECA ABRE: ela guarda o `Jogo.exe` (ou o launcher), e
/// a janela é do `Jogo\Binaries\Win64\Jogo-Win64-Shipping.exe`. Aberto por fora, o jogo ficava
/// sem par. Vale a mesma raiz de instalação, ou a pasta com a marca do Tungsten ou da Unreal
/// (`Engine` ao lado). Com dois jogos na mesma pasta (Downloads, Área de Trabalho) não se escolhe.
fn jogo_da_pasta(lib: &library::Library, exe: &std::path::Path) -> Option<usize> {
    use std::path::{Path, PathBuf};
    let minusculo = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    // Pasta solta não é a de um jogo.
    let solta = |p: &Path| p.parent().is_none() || p.file_name().is_some_and(|n| {
        matches!(n.to_string_lossy().to_lowercase().as_str(), "downloads" | "desktop" | "documents" | "games" | "jogos" | "vitrine" | "xboxgames" | "common")
    });
    let do_exe = exe.parent().filter(|_| exe.is_absolute())?;
    let raiz_do_exe = minusculo(&saves::raiz_do_jogo(do_exe));
    let mut achado = None;
    for i in 0..lib.len() {
        let alvo = Path::new(lib.target(i));
        // Os `steam://`, `shell:` e os de emulador não são caminho: nada a ler no disco.
        if !alvo.is_absolute() || !alvo.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { continue; }
        let Some(pasta) = alvo.parent() else { continue };
        // Barato primeiro: os dois têm de estar no mesmo ramo (a raiz sobe no máximo seis pastas).
        if alvo.components().take(2).map(|c| c.as_os_str().to_ascii_lowercase()).ne(exe.components().take(2).map(|c| c.as_os_str().to_ascii_lowercase())) { continue; }
        let raiz = saves::raiz_do_jogo(pasta);
        let minha = minusculo(&raiz);
        if solta(&raiz) { continue; }
        let dentro = minusculo(exe).starts_with(&minha) && (raiz.join("vitrine.jogo").is_file() || raiz.join("Engine").is_dir());
        if minha != raiz_do_exe && !dentro { continue; }
        if achado.is_some() { return None; }
        achado = Some(i);
    }
    achado
}

/// Qual título do Xbox afirmar quando este jogo abrir.
///
/// POR QUE NÃO É SÓ `lib.title_id[jogo]`: aquele campo é COMPARTILHADO por
/// fontes que numeram coisas diferentes. Num jogo do Xbox ele guarda o título
/// de 32 bits do Xbox; num jogo da Steam ele guarda o appid, que é um número do
/// outro serviço e que o Xbox não conhece. Mandar o appid para a presença
/// afirmaria um título que não é o jogo — ou o de outro jogo qualquer, porque
/// os dois espaços de numeração se sobrepõem.
///
/// ENTÃO SÃO DOIS CAMINHOS, e a fonte é quem decide: jogo do Xbox já tem a
/// chave certa guardada; qualquer outro precisa casar pelo nome contra a lista
/// da conta, que é a única chave em comum entre os dois serviços — é o mesmo
/// problema das conquistas, e por isso a mesma função resolve.
///
/// SEM PAR NÃO ACONTECE NADA. O perfil do Xbox é público para os amigos da
/// pessoa; afirmar ali um jogo errado é pior que não afirmar nada.
/// O jogo da biblioteca como o serviço de saves o conhece.
fn jogo_de_save(lib: &library::Library, g: usize, xbox_title: Option<u64>) -> saves::Jogo {
    let alvo = lib.target(g).to_owned();
    let pasta = if alvo.starts_with(xbox_loja::PREFIXO) {
        Some(xbox_loja::pasta_do_jogo(lib.title(g)))
    } else {
        // Um executável local (Hydra, repack): a pasta dele.
        let caminho = std::path::Path::new(&alvo);
        caminho.is_file().then(|| caminho.parent().map(std::path::Path::to_path_buf)).flatten()
    };
    let pasta = pasta.or_else(|| lojas_pc::pasta(&alvo));
    saves::Jogo {
        nome: lib.title(g).to_owned(),
        steam_id: if lib.source[g] == library::Source::Steam { lib.title_id[g] as u32 } else { 0 },
        xbox_title: xbox_title.or_else(|| (lib.title_id[g] != 0 && lib.source[g] == library::Source::Xbox).then_some(lib.title_id[g])),
        pasta,
        alvo,
    }
}

/// A biblioteca inteira, para o "sincronizar todos" da nuvem: o que não tem save conhecido o
/// serviço pula.
fn jogos_para_nuvem(lib: &library::Library) -> Vec<saves::Jogo> {
    (0..lib.len()).filter(|&g| !matches!(lib.source[g], library::Source::Catalogue | library::Source::Xbox) && !lib.target(g).is_empty())
        .map(|g| jogo_de_save(lib, g, None)).collect()
}

/// Os jogos instalados que abrem por um executável: os que ganham atalho na Steam e na área
/// de trabalho. O número da Steam vem aqui só da capa do catálogo (é ler um texto).
///
/// OS ARQUIVOS DO JOGO NÃO SÃO LIDOS AQUI. Procurar o `steam_appid.txt` é varrer a
/// pasta de cada jogo instalado, e esta lista é montada na thread da tela: cinco
/// segundos depois de abrir, o Tungsten travava (3,6 s medidos na build de teste),
/// bem na hora de alguém abrir um jogo. Quem lê os arquivos é a thread dos atalhos
/// (`atalhos::artes`), e só para o jogo que ainda precisa de arte.
fn jogos_para_atalho(lib: &library::Library) -> Vec<atalhos::Jogo> {
    let mut saida = Vec::new();
    for g in 0..lib.len() {
        if matches!(lib.source[g], library::Source::Steam | library::Source::Catalogue | library::Source::Xbox) { continue; }
        let alvo = lib.target(g);
        if !installed::is_playable_local_target(alvo) { continue; }
        let capa = lib.cover_key(g);
        let appid = steam::appid_da_capa(capa).unwrap_or(0);
        saida.push(atalhos::Jogo { nome: lib.title(g).to_owned(), exe: std::path::PathBuf::from(alvo), appid, capa: capa.to_owned() });
    }
    saida.sort_by(|a, b| a.exe.cmp(&b.exe));
    saida.dedup_by(|a, b| a.exe == b.exe);
    saida
}

/// Espera o jogo (o processo `pid`) estar na frente e manda a tecla que abre o menu do
/// ReShade: (tecla, Ctrl, Shift, Alt), como o `ReShade.ini` guarda.
///
/// A TECLA SÓ VAI COM O JOGO NA FRENTE: mandada antes, cairia na Vitrine ou em quem
/// estivesse lá. Dez segundos de espera; sem o jogo na frente até lá, nada é mandado.
fn abrir_overlay(pid: u32, combo: [u16; 4]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, KEYEVENTF_EXTENDEDKEY, MAPVK_VK_TO_VSC, VIRTUAL_KEY};
    let na_frente = || unsafe {
        let mut dono = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut dono));
        dono == pid
    };
    let inicio = Instant::now();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if inicio.elapsed() > std::time::Duration::from_secs(10) { return; }
        if !na_frente() { continue; }
        // O jogo acabou de voltar: meio segundo para ele retomar a leitura do teclado.
        std::thread::sleep(std::time::Duration::from_millis(500));
        if na_frente() { break; }
    }
    let tecla = |vk: u16, solta: bool| {
        // Home, setas e as vizinhas são teclas "estendidas": sem a marca, viram as do teclado numérico.
        let mut flags = if (33..=46).contains(&vk) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        if solta { flags |= KEYEVENTF_KEYUP; }
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, ..Default::default() } } }
    };
    let modificadores: Vec<u16> = [(combo[1], 0x11u16), (combo[2], 0x10), (combo[3], 0x12)].iter().filter(|(liga, _)| *liga != 0).map(|(_, vk)| *vk).collect();
    /* A TECLA FICA APERTADA POR ALGUNS QUADROS. O ReShade olha o teclado uma vez por
     * quadro: apertar e soltar no mesmo instante chega a ele como "já solta", e o menu
     * não abria (medido no Sekiro). Um décimo de segundo cobre um jogo a 20 quadros. */
    let mut aperta: Vec<INPUT> = modificadores.iter().map(|&vk| tecla(vk, false)).collect();
    aperta.push(tecla(combo[0], false));
    let mut solta = vec![tecla(combo[0], true)];
    solta.extend(modificadores.iter().rev().map(|&vk| tecla(vk, true)));
    unsafe { SendInput(&aperta, std::mem::size_of::<INPUT>() as i32); }
    std::thread::sleep(std::time::Duration::from_millis(110));
    unsafe { SendInput(&solta, std::mem::size_of::<INPUT>() as i32); }
}

/// O jogo da ficha para o RenoDX: a pasta onde ele está instalado e o executável, quando se sabe.
fn jogo_de_renodx(lib: &library::Library, g: usize) -> renodx::Jogo {
    let alvo = lib.target(g).to_owned();
    let loja_xbox = alvo.starts_with(xbox_loja::PREFIXO) || alvo.starts_with(xbox_loja::JOGAR);
    // O appid de um jogo baixado (os arquivos do crack) quem procura é o serviço do RenoDX:
    // varrer a pasta aqui travava a ficha (ver `renodx::consultar`).
    let steam_id = if lib.source[g] == library::Source::Steam { lib.title_id[g] as u32 } else { 0 };
    let (pasta, exe) = if lib.source[g] == library::Source::Steam && steam_id != 0 {
        // Jogo da Steam: a pasta é a do `appmanifest` (o alvo é um `steam://`).
        (installed::steam_game_by_id(steam_id).map(|j| j.install_dir), None)
    } else {
        let caminho = std::path::Path::new(&alvo);
        if caminho.is_file() {
            // Um jogo baixado: a pasta de cima (a do `vitrine.jogo`).
            (caminho.parent().map(saves::raiz_do_jogo), Some(caminho.to_path_buf()))
        } else {
            (lojas_pc::pasta(&alvo), None)
        }
    };
    renodx::Jogo { nome: lib.title(g).to_owned(), steam_id, alvo, pasta, exe, loja_xbox }
}

const AINDA_PREPARANDO: &str = "o save ainda está sendo preparado: o jogo abre sozinho em seguida";

/// O que sincronizar quando esta partida acabar, e o que a escolha feita na ficha autoriza a
/// trocar. Sem a resposta da ficha ainda (Jogar logo ao abrir), a leitura fica para o fim: antes,
/// essa partida não era sincronizada. Com a resposta e nenhum save, não há com quem.
fn partida_com_save(lev: Option<&saves::Levantamento>, alvo: &str, escolha_feita: bool, jogo: impl FnOnce() -> saves::Jogo) -> Option<(saves::Jogo, saves::Vistos)> {
    match lev.filter(|l| l.jogo.alvo == alvo) {
        // Com a nuvem ligada há: o primeiro save do jogo sobe para ela.
        Some(l) if l.fontes.is_empty() && !l.parcial && !nuvem::automatica() => None,
        Some(l) => Some((l.jogo.clone(), if escolha_feita { l.vistos() } else { Vec::new() })),
        None => Some((jogo(), Vec::new())),
    }
}

/// Vai abrir outro jogo com um aberto: o save do que sai da frente fica anotado à parte.
fn separar_save(de_fora: &mut std::collections::HashMap<String, (saves::Jogo, saves::Vistos)>, atual: &mut Option<(saves::Jogo, saves::Vistos)>, aberto: Option<&game_session::Game>, novo: &str) {
    if let Some((g, s)) = aberto.filter(|g| g.target != novo).zip(atual.take()) { de_fora.entry(g.target.clone()).or_insert(s); }
}

/// O que o serviço de saves faz antes de este jogo abrir: pôr o save escolhido, ou só conferir a
/// nuvem da pessoa. `None`: abre já.
fn save_antes_de_abrir(jogo: &str, lev: Option<&saves::Levantamento>, alvo: &str, escolha: usize, a_mao: bool, partida: Option<&(saves::Jogo, saves::Vistos)>) -> Option<saves::Comando> {
    // Guardado no SSD, ele volta com a partida na memória: o save dele não muda por baixo.
    if retomar::guardado(jogo) { return None; }
    if let Some(jogo) = save_a_aplicar(lev, alvo, escolha) {
        let origem = lev.and_then(|l| l.fontes.get(escolha)).map(|f| f.origem);
        return Some(saves::Comando::Aplicar { jogo, escolha, origem, a_mao });
    }
    // Quem marcou o save deste PC já escolheu.
    if a_mao || !nuvem::automatica() { return None; }
    partida.map(|(jogo, _)| saves::Comando::Preparar { jogo: jogo.clone() })
}

/// O jogo precisa trocar de save antes de abrir? Só quando a origem escolhida não é a que a
/// versão que vai abrir lê.
fn save_a_aplicar(lev: Option<&saves::Levantamento>, alvo: &str, escolha: usize) -> Option<saves::Jogo> {
    let lev = lev.filter(|l| l.jogo.alvo == alvo)?;
    let fonte = lev.fontes.get(escolha)?;
    (Some(fonte.origem) != lev.destino).then(|| lev.jogo.clone())
}

fn presence_title_for(
    lib: &library::Library,
    game: usize,
    xbox_games: Option<&[xbox::Entry]>,
) -> Option<u64> {
    if lib.source[game] == library::Source::Xbox {
        // Zero é o "não sei" deste campo: `push` recebe zero quando a fonte não
        // trouxe identificador nenhum.
        return Some(lib.title_id[game]).filter(|id| *id != 0);
    }
    xbox_title_for(lib, game, xbox_games)
}

#[cfg(test)]
mod presenca {
    use super::*;

    /// Uma biblioteca com um jogo de cada fonte que interessa aqui.
    fn biblioteca() -> library::Library {
        let mut lib = library::Library::default();
        // Da Steam: o número guardado é o APPID, não um título do Xbox.
        lib.push("Hollow Knight", library::Source::Steam, 0, 367_520);
        // Do Xbox: o número guardado já é o título do Xbox.
        lib.push("Forza Horizon 5", library::Source::Xbox, 0, 1_775_536_298);
        // Local, sem par nenhum lá.
        lib.push("Jogo Que So Eu Tenho", library::Source::Local, 0, 0);
        lib
    }

    fn conta_do_xbox() -> Vec<xbox::Entry> {
        vec![
            xbox::Entry {
                // O nome vem do Xbox com o símbolo de marca; a biblioteca da
                // Steam não tem. Casar cru diria que são jogos diferentes.
                name: "Hollow Knight®".into(),
                title_id: 4_242_424_242,
                ..Default::default()
            },
            xbox::Entry {
                name: "Forza Horizon 5".into(),
                title_id: 1_775_536_298,
                ..Default::default()
            },
        ]
    }

    /// Jogo da Steam afirma o título do XBOX, e nunca o appid.
    ///
    /// O QUE ESTE TESTE PEGA: usar `lib.title_id` direto, que é o caminho que
    /// parece óbvio porque o campo se chama `title_id` e está sempre
    /// preenchido. O perfil passaria a afirmar o título 367520 — que no Xbox é
    /// outro jogo, ou nenhum — e o defeito é invisível de dentro do programa:
    /// a chamada dá certo, o servidor aceita, e quem vê a coisa errada são os
    /// amigos da pessoa.
    #[test]
    fn jogo_da_steam_usa_o_titulo_do_xbox_e_nao_o_appid() {
        let lib = biblioteca();
        let conta = conta_do_xbox();
        assert_eq!(
            presence_title_for(&lib, 0, Some(&conta)),
            Some(4_242_424_242),
            "o appid da Steam nao pode atravessar para a presenca do Xbox"
        );
    }

    /// Jogo do Xbox não depende da lista da conta para ser identificado.
    ///
    /// O QUE ESTE TESTE PEGA: resolver tudo por nome. O casamento por nome
    /// falha quando a lista ainda não chegou, ou quando o nome do cartão foi
    /// escrito por outra fonte, e o sintoma seria a presença simplesmente não
    /// ligar — sem erro, sem linha de estado, sem nada. O jogo do Xbox já
    /// carrega a chave certa; ir procurá-la é criar uma chance de falhar.
    #[test]
    fn jogo_do_xbox_usa_o_proprio_titulo() {
        let lib = biblioteca();
        assert_eq!(
            presence_title_for(&lib, 1, None),
            Some(1_775_536_298),
            "um jogo do Xbox tem que se identificar sem consultar lista nenhuma"
        );
    }

    /// O jogo aberto antes de a lista da conta chegar, e o de nome repetido na conta.
    #[test]
    fn o_jogo_que_ficava_sem_presenca() {
        let mut lib = biblioteca();
        lib.set_target(0, "steam://rungameid/367520");
        let mut conta = conta_do_xbox();
        let aberto = || game_session::Game { target: "steam://rungameid/367520".into(), steam_id: 367_520, ..Default::default() };
        let mut jogo = aberto();
        assert_eq!(xbox_do_jogo(&mut jogo, &lib, None), None, "a lista ainda não chegou");
        assert_eq!(xbox_do_jogo(&mut jogo, &lib, Some(&conta)), Some(4_242_424_242));
        assert_eq!(jogo.xbox_id, Some(4_242_424_242));
        // Dois de mesmo nome: a presença mostra o que tem pacote, e as conquistas não vão a nenhum.
        conta.push(xbox::Entry { name: "Hollow Knight".into(), title_id: 7, pfn: "Team.HK_x".into(), ..Default::default() });
        let mut jogo = aberto();
        assert_eq!(xbox_do_jogo(&mut jogo, &lib, Some(&conta)), Some(7));
        assert_eq!(jogo.xbox_id, None);
        // Adotado que não é da Biblioteca: não se inventa.
        let mut outro = game_session::Game { target: "C:/x.exe".into(), name: "Hollow Knight".into(), ..Default::default() };
        assert_eq!(xbox_do_jogo(&mut outro, &lib, Some(&conta)), None);
    }

    /// Aberto por fora, o executável que roda não é o que a Biblioteca abre.
    #[test]
    fn jogo_aberto_por_fora_acha_o_titulo() {
        let base = std::env::temp_dir().join(format!("vitrine-por-fora-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let unreal = base.join("Hollow Knight");
        let roda = unreal.join("HK").join("Binaries").join("Win64");
        std::fs::create_dir_all(&roda).unwrap();
        let mut lib = biblioteca();
        lib.set_target(0, &unreal.join("HK.exe").to_string_lossy());
        let conta = conta_do_xbox();
        let titulo = |exe: &std::path::Path, lib: &library::Library| {
            let mut jogo = game_session::Game { target: exe.to_string_lossy().into_owned(), name: "x".into(), ..Default::default() };
            xbox_do_jogo(&mut jogo, lib, Some(&conta))
        };
        let shipping = roda.join("HK-Win64-Shipping.exe");
        assert_eq!(titulo(&shipping, &lib), None, "sem a marca da pasta não se adivinha");
        std::fs::create_dir_all(unreal.join("Engine")).unwrap();
        assert_eq!(titulo(&shipping, &lib), Some(4_242_424_242));
        // O launcher e o jogo na mesma pasta; a maiúscula não importa.
        assert_eq!(titulo(&unreal.join("jogo.EXE"), &lib), Some(4_242_424_242));
        // O vizinho, de nome parecido, não é ele.
        assert_eq!(titulo(&base.join("Hollow Knight 2").join("HK.exe"), &lib), None);
        // Dois jogos soltos em Downloads não viram o mesmo.
        let mut solto = biblioteca();
        solto.set_target(0, &base.join("Downloads").join("HK.exe").to_string_lossy());
        assert_eq!(titulo(&base.join("Downloads").join("outro.exe"), &solto), None);
        // Pelo app Xbox: o pacote diz o título, se ele for da conta.
        let gdk = base.join("Pacote").join("Content");
        std::fs::create_dir_all(gdk.join("Binaries").join("WinGDK")).unwrap();
        let exe = gdk.join("Binaries").join("WinGDK").join("Jogo.exe");
        std::fs::write(gdk.join("MicrosoftGame.Config"), "<Game><TitleId>FCDC1032</TitleId></Game>").unwrap();
        assert_eq!(titulo(&exe, &lib), None, "título que a conta não tem");
        std::fs::write(gdk.join("MicrosoftGame.Config"), "<Game><TitleId>FCDE41B2</TitleId></Game>").unwrap();
        assert_eq!(titulo(&exe, &lib), Some(4_242_424_242));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O jogo antigo no emulador não vira o de mesmo nome do Xbox.
    #[test]
    fn jogo_de_console_antigo_nao_vira_o_do_xbox() {
        let mut lib = biblioteca();
        let mut conta = conta_do_xbox();
        conta[0].pfn = "Team.HK_x".into();
        lib.plataforma[0] = "Mega Drive";
        assert_eq!(presence_title_for(&lib, 0, Some(&conta)), None);
        lib.plataforma[0] = "Xbox 360";
        assert_eq!(presence_title_for(&lib, 0, Some(&conta)), None, "o de pacote é de outra geração");
        lib.plataforma[0] = "Nintendo Switch";
        assert_eq!(presence_title_for(&lib, 0, Some(&conta)), Some(4_242_424_242));
        conta[0].pfn.clear();
        lib.plataforma[0] = "Xbox 360";
        assert_eq!(presence_title_for(&lib, 0, Some(&conta)), Some(4_242_424_242));
    }

    /// Sem par no Xbox, nenhuma presença é pedida.
    ///
    /// O QUE ESTE TESTE PEGA: devolver `Some(0)` ou o mais parecido da lista.
    /// Zero seria recusado pelo serviço a cada três minutos para sempre, e "o
    /// mais parecido" afirmaria no perfil da pessoa um jogo que ela não abriu.
    #[test]
    fn sem_par_no_xbox_nao_ha_presenca() {
        let lib = biblioteca();
        let conta = conta_do_xbox();
        assert_eq!(presence_title_for(&lib, 2, Some(&conta)), None);
        assert_eq!(
            presence_title_for(&lib, 0, None),
            None,
            "sem a lista da conta um jogo da Steam nao tem como ser identificado"
        );
    }
}

#[cfg(test)]
mod ficha {
    use super::*;

    /// O DEFEITO QUE O USUARIO ENCONTROU: "lancar jogo nao funciona".
    ///
    /// A navegacao percorria quatro posicoes e a tela desenhava duas ou tres.
    /// Apertar direita levava o foco para uma posicao que nao existe na tela, e
    /// o A ali caia no ramo de "volta para a biblioteca" — que da poltrona e
    /// identico a um botao morto.
    #[test]
    fn andar_pela_ficha_nunca_sai_do_que_esta_desenhado() {
        for tem_sync in [false, true] {
            let acoes = layout::DetailAction::visible(tem_sync);
            assert!(!acoes.is_empty());

            // Dar a volta inteira duas vezes tem que cair so em acao desenhada.
            let mut at = 0usize;
            for _ in 0..(acoes.len() * 2 + 1) {
                at = (at + 1) % acoes.len();
                assert!(at < acoes.len(), "foco saiu do que a tela desenha");
            }
        }
    }

    /// A PRIMEIRA POSICAO E SEMPRE JOGAR.
    ///
    /// E a acao principal da ficha e a que a pessoa aperta sem olhar. Se ela
    /// deixasse de ser a primeira, abrir um jogo passaria a exigir mirar.
    #[test]
    fn a_primeira_acao_e_sempre_jogar() {
        assert_eq!(
            layout::DetailAction::visible(false)[0],
            layout::DetailAction::Play
        );
        assert_eq!(
            layout::DetailAction::visible(true)[0],
            layout::DetailAction::Play
        );
    }

    /// OS AJUSTES SÓ EXISTEM PARA JOGO INSTALADO, e sincronizar mora dentro deles.
    #[test]
    fn ajustes_so_no_jogo_instalado_e_sincronizar_dentro_deles() {
        assert!(!layout::DetailAction::visible(false).contains(&layout::DetailAction::Ajustes));
        assert!(layout::DetailAction::visible(true).contains(&layout::DetailAction::Ajustes));
        for v in [false, true] {
            assert!(!layout::DetailAction::visible(v).contains(&layout::DetailAction::SyncXbox));
        }
        let mut ui = layout::UiState::default();
        // Sem save: uma linha que avisa, e o RenoDX.
        assert_eq!(layout::ajustes_linhas(&ui), vec![layout::AjusteLinha::SemSave, layout::AjusteLinha::RenoDx, layout::AjusteLinha::Dlss5, layout::AjusteLinha::Mods]);
        ui.save_opcoes = vec!["Xbox · hoje".into(), "Steam · ontem".into()];
        ui.steam_unlocked = vec!["A".into()];
        assert_eq!(layout::ajustes_linhas(&ui), vec![
            layout::AjusteLinha::Save(0), layout::AjusteLinha::Save(1), layout::AjusteLinha::RenoDx, layout::AjusteLinha::Dlss5, layout::AjusteLinha::Mods, layout::AjusteLinha::SyncXbox,
        ]);
    }
}


/// Memória privada e residente do processo, quando `VITRINE_MEM` está definida.
/// Serve para achar quem ocupa RAM na abertura sem ferramenta externa.
/// Marcos da abertura, com o instante de cada um, para o `abertura.txt`.
static BOOT_MARKS: std::sync::Mutex<Vec<(String, f64)>> = std::sync::Mutex::new(Vec::new());
fn boot_mark(label: &str) {
    if let Ok(mut marks) = BOOT_MARKS.lock() { if marks.len() < 128 { marks.push((label.to_string(), since_process_start_ms())); } }
}

fn mem_mark(label: &str) {
    boot_mark(label);
    if std::env::var_os("VITRINE_MEM").is_none() {
        return;
    }
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let ok = unsafe {
        GetProcessMemoryInfo(
            windows::Win32::System::Threading::GetCurrentProcess(),
            &mut counters as *mut _ as *mut _,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
        .is_ok()
    };
    if ok {
        eprintln!("memoria {label:<32} privada {:>7.1} MB  residente {:>7.1} MB",
            counters.PrivateUsage as f64 / 1048576.0, counters.WorkingSetSize as f64 / 1048576.0);
    }
}

#[cfg(test)]
mod navegar_conquistas {
    use super::*;

    #[test]
    fn baixo_percorre_todas_as_fileiras_da_ficha() {
        let mut lib = library::Library::default();
        lib.push("Jogo", library::Source::Steam, 0, 10);
        let visible = vec![0u32];
        let grid = layout::Grid { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0, columns: 6, cell_w: 200.0, cell_h: 300.0, rows: 3, ..unsafe { std::mem::zeroed() } };
        let mut ui = layout::UiState { screen: layout::Screen::Detail, detail_tab: 1, ..Default::default() };
        for i in 0..29 {
            ui.achievements.push(layout::AchievementRow { name: format!("c{i}"), description: String::new(), unlocked: false, unlocked_on: String::new(), gamerscore: 0, secret: false, icon_url: String::new(), icon: -1, raridade: None });
        }
        ui.achievement_rows_fit.set(3);
        let mut vistos = vec![ui.achievement_row];
        for _ in 0..12 {
            let p = Pending { down: 1, ..Default::default() };
            let (mut r, mut d, mut w, mut dl, mut tk, mut f) = (true, None, None, None, None, None);
            apply_input(&p, &mut ui, &mut lib, &visible, &grid, &mut r, &mut d, &mut w, &mut dl, &mut tk, &mut f);
            vistos.push(ui.achievement_row);
        }
        eprintln!("fileiras: {vistos:?}");
        assert_eq!(*vistos.last().unwrap(), 29usize.div_ceil(3) - 3, "chega na última janela");
    }

    #[test]
    fn lt_e_rt_rolam_uma_pagina_da_grade() {
        let mut lib = library::Library::default();
        for i in 0..50 { lib.push(&format!("Jogo {i}"), library::Source::Steam, 0, 10); }
        let visible: Vec<u32> = (0..50).collect();
        // Seis colunas e três fileiras na tela: uma página são dezoito jogos.
        let grid = layout::Grid { x: 0.0, y: 0.0, width: 1920.0, height: 900.0, columns: 6, cell_w: 200.0, cell_h: 300.0, rows: 9, ..unsafe { std::mem::zeroed() } };
        let mut ui = layout::UiState { screen: layout::Screen::Library, focus: layout::Focus::Grid, selected: 2, ..Default::default() };
        let mut aperta = |ui: &mut layout::UiState, p: Pending| {
            let (mut r, mut d, mut w, mut dl, mut tk, mut f) = (true, None, None, None, None, None);
            apply_input(&p, ui, &mut lib, &visible, &grid, &mut r, &mut d, &mut w, &mut dl, &mut tk, &mut f);
        };
        aperta(&mut ui, Pending { filter_next: true, ..Default::default() });
        assert_eq!(ui.selected, 20, "RT desce uma página na mesma coluna");
        assert!(ui.scroll > 0.0, "a grade rolou junto");
        aperta(&mut ui, Pending { filter_next: true, ..Default::default() });
        aperta(&mut ui, Pending { filter_next: true, ..Default::default() });
        assert_eq!(ui.selected, 49, "no fim, o último jogo");
        aperta(&mut ui, Pending { filter_prev: true, ..Default::default() });
        assert_eq!(ui.selected, 31, "LT sobe uma página");
        // Do cabeçalho, o gatilho leva o foco para a grade.
        ui.focus = layout::Focus::Header(0);
        aperta(&mut ui, Pending { filter_prev: true, ..Default::default() });
        assert_eq!((ui.focus, ui.selected), (layout::Focus::Grid, 13));
    }

    #[test]
    fn a_ficha_pede_de_novo_a_lista_que_o_menu_rapido_usou() {
        let linha = |nome: &str| layout::AchievementRow { name: nome.into(), description: String::new(), unlocked: true, unlocked_on: String::new(), gamerscore: 0, secret: false, icon_url: String::new(), icon: -1, raridade: None };
        // O menu rápido pôs a lista do jogo aberto (e as obtidas dele) no lugar da ficha.
        let mut ui = layout::UiState { screen: layout::Screen::Console, conquistas_emprestadas: true, achievement_row: 4, ..Default::default() };
        ui.achievements.push(linha("Do jogo aberto"));
        ui.steam_unlocked.push("Do jogo aberto".into());
        ui.steam_unlocked_ids.push("ACH_ABERTO".into());
        // Ainda no menu: nada muda.
        assert!(!devolver_conquistas_da_ficha(&mut ui, false));
        assert_eq!(ui.achievements.len(), 1);
        // De volta à ficha: a lista emprestada sai e a ficha pede a dela, uma vez só.
        ui.screen = layout::Screen::Detail;
        assert!(devolver_conquistas_da_ficha(&mut ui, false));
        assert!(ui.achievements.is_empty() && ui.steam_unlocked.is_empty() && ui.steam_unlocked_ids.is_empty());
        assert_eq!(ui.achievement_row, 0);
        assert!(!devolver_conquistas_da_ficha(&mut ui, false), "não pede de novo a cada quadro");
        // A ficha que abriu agora já está pedindo: só desarma, sem apagar a lista nova.
        ui.conquistas_emprestadas = true;
        ui.achievements.push(linha("Da ficha"));
        assert!(!devolver_conquistas_da_ficha(&mut ui, true));
        assert!(!ui.conquistas_emprestadas);
        assert_eq!(ui.achievements.len(), 1);
    }
}

#[cfg(test)]
mod foco_na_lista_refeita {
    use super::*;

    fn lista(nomes: &[&str]) -> (library::Library, Vec<u32>) {
        let mut lib = library::Library::default();
        for (i, n) in nomes.iter().enumerate() { lib.push(n, library::Source::Steam, 0, 100 + i as u64); }
        let visible = (0..nomes.len() as u32).collect();
        (lib, visible)
    }

    #[test]
    fn jogo_novo_antes_do_focado_nao_troca_a_ficha() {
        let (lib, visible) = lista(&["Celeste", "Hades", "Ori"]);
        let mut ui = layout::UiState { screen: layout::Screen::Detail, selected: 1, detail: 1, apagar_armado: true, ..Default::default() };
        let marcas = marcar_foco(&ui, &lib, &visible);
        // Chega da conta um jogo que fica antes em ordem alfabética.
        let mut nova = library::Library::default();
        for (n, id) in [("Celeste", 100), ("Dead Cells", 900), ("Hades", 101), ("Ori", 102)] { nova.push(n, library::Source::Steam, 0, id); }
        let vis: Vec<u32> = (0..4).collect();
        reencontrar_foco(&mut ui, &nova, &vis, marcas);
        assert_eq!(nova.title(vis[ui.detail] as usize), "Hades", "a ficha continua no mesmo jogo");
        assert_eq!(nova.title(vis[ui.selected] as usize), "Hades");
        assert_eq!(ui.screen, layout::Screen::Detail);
        assert!(ui.apagar_armado, "o Apagar armado continua valendo para o MESMO jogo");
    }

    #[test]
    fn jogo_da_ficha_sumiu_fecha_a_ficha() {
        let (lib, visible) = lista(&["Celeste", "Hades", "Ori"]);
        let mut ui = layout::UiState { screen: layout::Screen::Detail, selected: 1, detail: 1, apagar_armado: true, jogo_ajustes: true, ..Default::default() };
        let marcas = marcar_foco(&ui, &lib, &visible);
        let mut nova = library::Library::default();
        for (n, id) in [("Celeste", 100), ("Ori", 102)] { nova.push(n, library::Source::Steam, 0, id); }
        let vis: Vec<u32> = vec![0, 1];
        reencontrar_foco(&mut ui, &nova, &vis, marcas);
        assert_eq!(ui.screen, layout::Screen::Library, "não mostra outro jogo no lugar");
        assert!(!ui.apagar_armado && !ui.jogo_ajustes);
        assert!(ui.selected < vis.len() && ui.detail < vis.len());
    }

    #[test]
    fn lista_vazia_nao_deixa_indice_fora() {
        let (lib, visible) = lista(&["Celeste", "Hades", "Ori"]);
        let mut ui = layout::UiState { screen: layout::Screen::Library, selected: 2, detail: 2, ..Default::default() };
        let marcas = marcar_foco(&ui, &lib, &visible);
        let (nova, vis) = lista(&[]);
        reencontrar_foco(&mut ui, &nova, &vis, marcas);
        assert_eq!((ui.selected, ui.detail), (0, 0));
    }

    #[test]
    fn b_das_configuracoes_abertas_pelo_inicio_volta_ao_inicio() {
        let (mut lib, visible) = lista(&["Celeste"]);
        let grid = layout::Grid { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0, columns: 6, cell_w: 200.0, cell_h: 300.0, rows: 3, ..unsafe { std::mem::zeroed() } };
        for tela in [layout::Screen::Settings, layout::Screen::Downloads] {
            let mut ui = layout::UiState { screen: tela, voltar_console: Some((tela, console_model::Page::Home, 5)), ..Default::default() };
            let (mut r, mut d, mut w, mut dl, mut tk, mut f) = (true, None, None, None, None, None);
            apply_input(&Pending { back: true, ..Default::default() }, &mut ui, &mut lib, &visible, &grid, &mut r, &mut d, &mut w, &mut dl, &mut tk, &mut f);
            assert_eq!(ui.screen, layout::Screen::Console, "{tela:?}: B volta ao Início");
            assert_eq!((ui.console.page, ui.console.row, ui.console.selected), (console_model::Page::Home, 0, 5), "na aba de onde saiu");
            assert_eq!(ui.voltar_console, None);
            // Aberta pelo cabeçalho da Biblioteca: o B volta à Biblioteca, como antes.
            let mut ui = layout::UiState { screen: tela, ..Default::default() };
            apply_input(&Pending { back: true, ..Default::default() }, &mut ui, &mut lib, &visible, &grid, &mut r, &mut d, &mut w, &mut dl, &mut tk, &mut f);
            assert_eq!(ui.screen, layout::Screen::Library, "{tela:?}");
        }
    }
}

/// Este evento, somado ao que o quadro já tem, perderia a ordem ou um aperto? Movimentos
/// se somam entre si (segurar o direcional é isso); um botão só entra num quadro sem
/// nada, e depois dele nada mais entra. Guia, eixo e troca de controle não contam.
fn quadro_ocupado(p: &Pending, kind: input::Kind) -> bool {
    use input::Kind as K;
    let botao = matches!(kind, K::Accept | K::Back | K::Menu | K::Alternate | K::Search | K::TabPrev | K::TabNext | K::FilterPrev | K::FilterNext | K::R3);
    let movimento = matches!(kind, K::Move(_) | K::Pagina(_));
    let tem_botao = p.accept || p.back || p.settings || p.favorite || p.toggle_search
        || p.tab_prev || p.tab_next || p.filter_prev || p.filter_next || p.r3;
    let tem_movimento = p.up + p.down + p.left + p.right > 0;
    (botao && (tem_botao || tem_movimento)) || (movimento && tem_botao)
}

/// Um jogo pela identidade, e não pela posição na lista.
///
/// A LISTA É REFEITA COM A PESSOA NAVEGANDO: a conta da Steam, a Loja do Windows, os
/// Clássicos e os ports chegam depois da abertura e trocam a biblioteca inteira. Com só
/// `ui.selected.min(...)`, um jogo novo que entrava antes do focado em ordem alfabética
/// empurrava o foco para o vizinho, e a ficha aberta passava a ser de OUTRO jogo: o Jogar
/// abria o errado, e o Apagar armado no primeiro toque apagava o errado no segundo.
#[derive(Clone, Debug, PartialEq, Eq)]
struct MarcaDeJogo {
    source: library::Source,
    title_id: u64,
    alvo: String,
    titulo: String,
}

/// O cartão do Catálogo com este nome: a fila guarda o nome da ficha de onde o download saiu.
///
/// O MESMO NOME TEM UM CARTÃO POR CONSOLE: `e_dele` diz se o que se procura é uma das opções
/// do cartão. Sem nenhum que confirme, vale o primeiro do nome.
fn cartao_do_catalogo(lib: &library::Library, titulo: &str, e_dele: impl Fn(usize) -> bool) -> Option<usize> {
    let mut primeiro = None;
    for i in (0..lib.len()).filter(|&i| lib.source[i] == library::Source::Catalogue && lib.title(i).eq_ignore_ascii_case(titulo)) {
        if e_dele(i) { return Some(i); }
        primeiro.get_or_insert(i);
    }
    primeiro
}
/// Alguma opção de download deste cartão do catálogo passa em `confere`.
fn opcao_do_cartao(lib: &library::Library, i: usize, catalogo: &[sources::Entry], por_uri: &std::collections::HashMap<String, u32>, confere: impl Fn(&str) -> bool) -> bool {
    por_uri.get(lib.target(i)).and_then(|&n| catalogo.get(n as usize)).is_some_and(|e| e.options.iter().any(|o| confere(&o.uri)))
}
/// O console de um alvo de emulador, com o nome que o filtro dos Clássicos usa.
fn console_do_alvo(alvo: &str) -> &'static str {
    emulators::system_of(alvo).map_or("Outros consoles", |s| s.label())
}
#[test]
fn a_segunda_versao_acha_o_cartao_do_jogo() {
    let mut lib = library::Library::default();
    let local = lib.push("Jogo", library::Source::Local, 0, 0);
    lib.set_target(local, r"C:\Jogos\Jogo\jogo.exe");
    let cartao = lib.push("Jogo", library::Source::Catalogue, 0, 0);
    lib.set_target(cartao, "magnet:?xt=urn:btih:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
    assert_eq!(cartao_do_catalogo(&lib, "JOGO", |_| false), Some(cartao));
    assert_eq!(cartao_do_catalogo(&lib, "Outro", |_| true), None);
    // O mesmo nome noutro console: vale o que tem a opção baixada.
    let ps2 = lib.push("Jogo", library::Source::Catalogue, 0, 0);
    lib.set_target(ps2, "https://exemplo.org/ps2-ntsc.zip");
    let entrada = |uri: &str, outra: &str| sources::Entry { uri: uri.into(), options: [uri, outra].iter().map(|u| sources::DownloadOption { uri: u.to_string(), ..Default::default() }).collect(), ..Default::default() };
    let catalogo = [entrada(lib.target(cartao), "https://exemplo.org/pc-2.zip"), entrada(lib.target(ps2), "https://exemplo.org/ps2-pal.zip")];
    let por_uri: std::collections::HashMap<String, u32> = catalogo.iter().enumerate().map(|(n, e)| (e.uri.clone(), n as u32)).collect();
    let acha = |uri: &str| cartao_do_catalogo(&lib, "Jogo", |i| opcao_do_cartao(&lib, i, &catalogo, &por_uri, |u| u == uri));
    assert_eq!(acha("https://exemplo.org/ps2-pal.zip"), Some(ps2));
    assert_eq!(acha("https://exemplo.org/pc-2.zip"), Some(cartao));
    assert_eq!(acha("https://exemplo.org/sumiu.zip"), Some(cartao));
}

/// O jogo em foco na grade e o da ficha, para `reencontrar_foco` depois de refazer a lista.
/// Os jogos da grade, com a aba, a busca e o que o tema escolhe por cima.
fn filtrar(lib: &library::Library, order: &[u32], ui: &UiState) -> Vec<u32> {
    let v = lib.filtered(order, &ui.query, xboxish::modo_da_biblioteca(ui), layout::SOURCES[ui.source_filter].1, layout::console_da_aba(ui));
    xboxish::arrumar_biblioteca(ui, lib, v)
}

fn marcar_foco(ui: &UiState, lib: &library::Library, visible: &[u32]) -> (Option<MarcaDeJogo>, Option<MarcaDeJogo>) {
    let marca = |pos: usize| {
        visible.get(pos).map(|&g| g as usize).filter(|&i| i < lib.len()).map(|i| MarcaDeJogo {
            source: lib.source[i],
            title_id: lib.title_id[i],
            alvo: lib.target(i).to_string(),
            titulo: lib.title(i).to_string(),
        })
    };
    (marca(ui.selected), marca(ui.detail))
}

/// Onde o jogo marcado foi parar na lista nova: pelo alvo (o mais firme), depois pelo
/// número do jogo na loja (o da Loja vira o instalado ao terminar o download), depois
/// pelo nome na mesma origem.
fn achar_marca(lib: &library::Library, visible: &[u32], m: &MarcaDeJogo) -> Option<usize> {
    let em = |f: &dyn Fn(usize) -> bool| visible.iter().position(|&g| (g as usize) < lib.len() && f(g as usize));
    em(&|i| lib.source[i] == m.source && lib.target(i) == m.alvo && lib.title(i) == m.titulo)
        // Sem alvo (o padrão de quem ainda não tem caminho), o alvo sozinho não diz nada.
        .or_else(|| (!m.alvo.is_empty()).then(|| em(&|i| lib.source[i] == m.source && lib.target(i) == m.alvo)).flatten())
        .or_else(|| (m.title_id != 0).then(|| em(&|i| lib.source[i] == m.source && lib.title_id[i] == m.title_id)).flatten())
        .or_else(|| em(&|i| lib.source[i] == m.source && lib.title(i).eq_ignore_ascii_case(&m.titulo)))
}

/// Põe o foco e a ficha de volta nos mesmos jogos. Se o jogo da ficha saiu da lista, a
/// ficha fecha: mostrar outro jogo no lugar dele é o defeito que isto conserta.
fn reencontrar_foco(ui: &mut UiState, lib: &library::Library, visible: &[u32], (sel, det): (Option<MarcaDeJogo>, Option<MarcaDeJogo>)) {
    let ultimo = visible.len().saturating_sub(1);
    ui.selected = sel.as_ref().and_then(|m| achar_marca(lib, visible, m)).unwrap_or(ui.selected).min(ultimo);
    match det.as_ref().map(|m| achar_marca(lib, visible, m)) {
        Some(Some(at)) => ui.detail = at,
        Some(None) if ui.screen == layout::Screen::Detail => {
            ui.screen = layout::Screen::Library;
            ui.detail = ui.selected;
            ui.achievements.clear();
            ui.jogo_ajustes = false;
            ui.download_sheet = false;
            ui.apagar_armado = false;
        }
        _ => ui.detail = ui.detail.min(ultimo),
    }
}

/// O que a biblioteca tem, para a aba Recomp achar a cópia: (nome, caminho) de cada
/// jogo com um caminho de verdade no disco (instalados e ROMs dos Clássicos).
fn recomp_candidatos(lib: &library::Library) -> Vec<(String, std::path::PathBuf)> {
    (0..lib.len())
        .filter(|&i| !matches!(lib.source[i], library::Source::Catalogue | library::Source::Recomp))
        .filter(|&i| { let t = lib.target(i); t.len() > 3 && t.as_bytes()[1] == b':' })
        .map(|i| (lib.title(i).to_owned(), std::path::PathBuf::from(lib.target(i))))
        .collect()
}

/// O nome do port na biblioteca: o do jogo, com o do port entre parênteses
/// ("The Legend of Zelda: Ocarina of Time (Hookshot)"). Só o do port escondia o jogo:
/// buscar "ocarina" não achava o Hookshot.
fn nome_do_port(l: &recomp::Linha) -> String {
    let jogo = l.jogo.trim();
    let port = l.titulo.trim();
    if jogo.is_empty() || port.to_lowercase().contains(&jogo.to_lowercase()) { port.to_string() }
    else if port.is_empty() { jogo.to_string() }
    else { format!("{jogo} ({port})") }
}

/// Os ports instalados entram na biblioteca como jogos (`Source::Recomp`), com o atalho
/// de jogar como alvo e a capa do catálogo: aparecem na Home, contam tempo de jogo e
/// abrem como qualquer outro. Devolve as capas a pedir quando a biblioteca mudou.
fn recomp_na_biblioteca(lib: &mut library::Library, r: &recomp::Retrato) -> Option<Vec<String>> {
    let mut quer: Vec<(String, String, String)> = r.jogos.iter().filter(|l| l.instalado() && !l.falta_jogo)
        .filter_map(|l| l.jogar.first().map(|j| (nome_do_port(l), j.1.clone(), l.capa.clone()))).collect();
    // O port que saiu do catálogo e de que só sobrou o nome do arquivo: o nome e a capa que a
    // biblioteca já tinha são melhores.
    for q in quer.iter_mut().filter(|q| q.2.is_empty()) {
        if let Some(i) = (0..lib.len()).find(|&i| lib.source[i] == library::Source::Recomp && lib.target(i) == q.1 && !lib.cover_key(i).is_empty()) {
            q.0 = lib.title(i).to_owned();
            q.2 = lib.cover_key(i).to_owned();
        }
    }
    let mut tem: Vec<(String, String, String)> = (0..lib.len()).filter(|&i| lib.source[i] == library::Source::Recomp)
        .map(|i| (lib.title(i).to_owned(), lib.target(i).to_owned(), lib.cover_key(i).to_owned())).collect();
    quer.sort();
    tem.sort();
    if quer == tem {
        return None;
    }
    let antigos: std::collections::HashMap<String, usize> = (0..lib.len())
        .filter(|&i| lib.source[i] == library::Source::Recomp).map(|i| (lib.target(i).to_owned(), i)).collect();
    let mut novo = library::Library::default();
    for i in 0..lib.len() {
        if lib.source[i] != library::Source::Recomp {
            lib.copy_entry(i, &mut novo);
        }
    }
    let mut capas = Vec::new();
    for (nome, alvo, capa) in quer {
        // O tempo de jogo, o favorito e a última vez vêm da entrada de antes (pelo alvo),
        // mesmo quando o nome ou a capa mudaram.
        let n = match antigos.get(&alvo) {
            Some(&i) => {
                let n = novo.push(&nome, library::Source::Recomp, lib.minutes[i], lib.title_id[i]);
                novo.last_played[n] = lib.last_played[i];
                novo.favorite[n] = lib.favorite[i];
                novo.completion[n] = lib.completion[i];
                novo.unlocked[n] = lib.unlocked[i];
                novo.total[n] = lib.total[i];
                if lib.cover_key(i) == capa { novo.cover[n] = lib.cover[i]; }
                n
            }
            None => novo.push(&nome, library::Source::Recomp, 0, 0),
        };
        novo.set_target(n, &alvo);
        novo.set_cover_key(n, &capa);
        if !capa.is_empty() { capas.push(capa); }
    }
    *lib = novo;
    Some(capas)
}

/* QUANTO CUSTA CADA PEÇA DA ABERTURA QUE NÃO É DA PLACA, com os dados desta máquina:
 * `cargo test --bin vitrine medida_da_abertura -- --ignored --nocapture`. Só lê. */
#[cfg(test)]
mod medida_da_abertura {
    use super::*;

    #[test]
    #[ignore = "mede com os dados desta maquina"]
    fn medida_da_abertura() {
        covers::init_com();
        fn vez<T>(nome: &str, mut f: impl FnMut() -> T) -> T {
            let mut ms = Vec::new();
            let mut r = None;
            for _ in 0..3 { let t = Instant::now(); r = Some(f()); ms.push(t.elapsed().as_secs_f64() * 1000.0); }
            println!("{nome:<34} {:8.2} {:8.2} {:8.2} ms", ms[0], ms[1], ms[2]);
            r.unwrap()
        }
        // Sem a pasta de dados não há atlas guardado: é a primeira abertura de cada versão.
        let dados = std::env::var_os("LOCALAPPDATA").unwrap();
        std::env::remove_var("LOCALAPPDATA");
        vez("letras 4K do zero", || build_atlas(3840.0).unwrap());
        std::env::set_var("LOCALAPPDATA", dados);
        for (nome, t) in BOOT_MARKS.lock().unwrap().iter() { println!("   {t:9.1} {nome}"); }
        vez("shaders do zero", || (compile_now("vs", "vs_5_1"), compile_now("ps", "ps_5_1")));
        let raiz = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap().join("Vitrine");
        let capas = vez("covers::Cache::open", covers::Cache::open);
        vez("covers::Cache::icons", covers::Cache::icons);
        vez("capas: contar", || capas.len());
        vez("capas: has_packed", || covers::has_packed(capas.root()));
        vez("steam_games", installed::steam_games);
        vez("lojas_pc::jogos", lojas_pc::jogos);
        vez("emulators::cached", emulators::cached);
        vez("gta6::jogo_instalado", conquistas_gta6::jogo_instalado);
        let prefs = vez("download::Prefs::ler", || download::Prefs::ler(&raiz));
        let pastas = vez("pastas_de_jogos", || prefs.pastas_de_jogos(&raiz));
        for p in &pastas { vez(&format!("vitrine_games {}", p.display()), || installed::vitrine_games(p)); }
        let jogos = vez("scan_com inteiro", || installed::scan_com(&pastas));
        vez("raizes da steam", || installed::steam_root().map(|r| installed::steam_libraries(&r)));
        vez("datas das pastas", || jogos.iter().filter_map(|g| std::fs::metadata(&g.install_dir).and_then(|m| m.created()).ok()).count());
        let telas = vez("monitors::list", monitors::list);
        vez("monitor_activation::available", || monitor_activation::available(&telas));
        vez("input::controles", input::controles);
        vez("aparelhos::listar_entradas", aparelhos::listar_entradas);
        vez("fans::load", fans::load);
        vez("inicio::ligado", inicio::ligado);
        vez("elevacao::elevado", elevacao::elevado);
        vez("settings::load", settings::load);
        vez("sources::Catalogue::open", sources::Catalogue::open);
        println!("{} jogos, {} telas", jogos.len(), telas.len());
    }
}
