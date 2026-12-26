//! As telas do tema PS5 fora do Início: o perfil, os downloads, o gerenciador de tarefas e os
//! apps.
//!
//! O perfil é o do console (a visão geral com quatro cartões e as abas). As outras não existem
//! lá: usam as peças das telas de sistema dele, que são o facho de luz, o título no alto à
//! esquerda e as linhas separadas por um fio, com a moldura no foco. A navegação de cada uma é a
//! de sempre; só a visão geral do perfil tem a sua (`passo_do_perfil`).

use crate::console_model::Action;
use crate::layout::{DownloadRow, Focus, QuadList, Screen, UiState};
use crate::library::Library;
use crate::perfil_screen::ABA_RECENTES;
use crate::ps5_console::{janela, moldura, polegar};
use crate::ps5_icones as ic;
use crate::ps5_trofeus as tr;
use crate::ps5ish::*;
use crate::ps5ish_folha::Img;
use crate::text::Atlas;
use crate::theme::{alpha, Color};
use crate::Fonts;

/// Quantas linhas cada lista mostra inteiras.
const DOWNLOADS: usize = 5;
const PROGRAMAS: usize = 7;
const APPS: usize = 7;

/// O fundo do perfil é liso, como o do console, e os cartões são quase pretos.
const LISO: Color = argb(0xff1b1c1f);
const CARTAO: (Color, Color) = (argb(0xff0d0e13), argb(0xff0a0b0e));

/// Até onde a lista da tela aberta rolou: `ps5ish::animar` leva a página até aqui.
pub(crate) fn rolagem(ui: &UiState) -> Option<f32> {
    use crate::console_model::Page;
    Some(match ui.screen {
        Screen::Social => crate::ps5_social::rolagem(ui),
        Screen::Downloads => janela(ui.download_sel, DOWNLOADS, ui.downloads.len()),
        Screen::Console if ui.console.page == Page::Tarefas => janela(ui.console.selected, PROGRAMAS, ui.pc.resumo.programas.len()),
        Screen::Console if ui.console.page == Page::Apps => janela(ui.console.selected, APPS, ui.pc.apps.len()),
        _ => return None,
    })
}

/// Qual página de qual tela está aberta: mudou, ela entra e a lista começa no lugar.
pub(crate) fn pagina(ui: &UiState) -> u64 {
    use crate::console_model::Page;
    match ui.screen {
        Screen::Console if ui.console.page == Page::Tarefas => 2,
        Screen::Console if ui.console.page == Page::Apps => 3,
        Screen::Social => crate::ps5_social::pagina(ui),
        Screen::Perfil => 4 + ui.ps5.perfil_geral as u64 + 2 * ui.perfil.aba as u64 + 8 * ui.perfil.jogo.map_or(0, |j| j as u64 + 1),
        _ => 0,
    }
}

/* ------------------------------------------------------------------ */
/* As peças                                                            */
/* ------------------------------------------------------------------ */

/// O título da tela e, à direita dele, uma linha.
fn alto(t: &mut Tela, titulo: &str, direita: &str) {
    t.diz(F46, 96.0, 105.0, titulo, TEXTO);
    let w = t.mede(F24, direita).min(1000.0);
    t.diz_ate(F24, t.r.w - 96.0 - w, 105.0, direita, 1001.0, alpha(TEXTO, 0.70));
}

/// Os atalhos no pé, à direita, como o console escreve os dele.
fn atalhos(t: &mut Tela, dica: &str) {
    tr::dicas(t, dica);
}

/// Uma lista de linhas iguais: onde começa, o passo e quantas cabem.
struct Lista { x: f32, topo: f32, passo: f32, cabem: usize }

/// As linhas à vista, com o fio entre elas, a moldura no foco e a rolagem. `passar`: o mouse
/// por cima já leva o foco; senão, só o clique. O fim da linha chega ao desenho dela.
#[allow(clippy::too_many_arguments)]
fn linhas(t: &mut Tela, l: Lista, total: usize, sel: usize, passar: bool, ir: fn(&mut UiState, usize), mut desenha: impl FnMut(&mut Tela, usize, f32, f32)) {
    let s = t.r.s;
    let fim = t.r.w - 160.0;
    let rola = t.ui.ps5.rola_linhas.agora(ROLAR).min(total.saturating_sub(l.cabem) as f32);
    let alto = l.cabem as f32 * l.passo;
    t.list.set_clip_band((l.topo - 5.0) * s, (l.topo + alto + 5.0) * s);
    t.list.recorte(true);
    for i in 0..total {
        let y = l.topo + (i as f32 - rola) * l.passo;
        if y <= l.topo - l.passo || y >= l.topo + alto { continue; }
        let foco = i == sel;
        if !foco && i + 1 != sel { t.ret(l.x + 20.0, y + l.passo - 1.0, fim - l.x - 40.0, 1.5, 0.0, alpha(BRANCO, 0.10)); }
        desenha(t, i, y, fim - 24.0);
        if foco { moldura(t, l.x, y, fim - l.x, l.passo); }
        if passar { t.list.alvo_foco(l.x * s, y * s, (fim - l.x) * s, l.passo * s, foco, ir, i); } else { t.list.alvo_clique(l.x * s, y * s, (fim - l.x) * s, l.passo * s, foco, ir, i); }
    }
    t.list.recorte(false);
    polegar(t, fim + 32.0, l.topo, alto, rola, l.cabem, total);
}

/// O aviso no meio da tela: o ícone, a frase e a explicação.
pub(crate) fn vazio(t: &mut Tela, g: char, titulo: &str, frase: &str) {
    let (cx, cy) = (t.r.w * 0.5, t.r.h * 0.46);
    t.icone(g, cx, cy - 90.0, 88.0, alpha(TEXTO, 0.55));
    let w = t.mede(F38, titulo);
    t.diz(F38, cx - w * 0.5, cy, titulo, TEXTO);
    for (n, l) in t.quebra(F24, frase, 1200.0, 3).iter().enumerate() {
        let w = t.mede(F24, l);
        t.diz(F24, cx - w * 0.5, cy + 54.0 + 38.0 * n as f32, l, alpha(TEXTO, 0.65));
    }
}

/// Uma imagem do vetor de ícones, ou a placa com o ícone no lugar dela.
fn imagem(t: &mut Tela, slot: i32, x: f32, y: f32, d: f32, sem: char) {
    let s = t.r.s;
    if slot >= 0 {
        t.list.icon(x * s, y * s, d * s, d * s, slot as u32, 6.0 * s);
    } else {
        t.ret(x, y, d, d, 6.0, alpha(BRANCO, 0.10));
        t.icone(sem, x + d * 0.5, y + d * 0.5, d * 0.5, alpha(BRANCO, 0.55));
    }
}

/// O texto encostado à direita em `fim`. Devolve a largura.
fn direita(t: &mut Tela, k: usize, fim: f32, cy: f32, v: &str, cor: Color) -> f32 {
    let w = t.mede(k, v);
    t.diz(k, fim - w, cy, v, cor);
    w
}

/// O que não está vazio, numa linha só.
fn juntar(partes: &[&str]) -> String {
    partes.iter().filter(|v| !v.is_empty()).copied().collect::<Vec<_>>().join("  ·  ")
}

/// O estado vem do serviço em caixa alta ("BAIXANDO").
fn em_frase(estado: &str) -> String {
    let mut c = estado.chars();
    let junto: String = c.next().into_iter().chain(c.flat_map(char::to_lowercase)).collect();
    junto.replace("real-debrid", "Real-Debrid")
}

/// O miolo sobe e acende quando a tela, a aba ou o jogo muda.
fn entra(t: &mut Tela, de: usize) {
    let (ui, s) = (t.ui, t.r.s);
    if ui.motion.reduced { return; }
    let p = seno(trecho(ui.ps5.tela_t, 0.0, 0.28));
    if p < 1.0 { t.list.shift_fade(de, 0.0, (1.0 - p) * 24.0 * s, p); }
}

/* ------------------------------------------------------------------ */
/* Os downloads                                                        */
/* ------------------------------------------------------------------ */

fn cor_do_estado(d: &DownloadRow) -> Color {
    match d.cor { 1 => VERDE, 2 => AMARELO, 3 => alpha(TEXTO, 0.55), _ => AZUL }
}

pub fn downloads(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.list.fundo_de_luz(w, h);
        let at = t.list.mark();
        let pasta = if ui.download_pasta.is_empty() { "Pasta padrão" } else { ui.download_pasta.as_str() };
        alto(t, "Downloads", &juntar(&[pasta, &ui.download_livre]));
        let recado = if ui.download_conta.is_empty() { &ui.download_status } else { &ui.download_conta };
        t.diz_ate(F21, 96.0, 158.0, recado, 1300.0, alpha(TEXTO, 0.62));

        if ui.downloads.is_empty() {
            if ui.debrid_ok {
                vazio(t, ic::BAIXAR, "Nada baixando agora", "Escolha um jogo na loja e aperte Baixar: ele aparece aqui.");
                atalhos(t, "[LB] [RB] Pasta");
            } else {
                conta(t);
                atalhos(t, "[A] Entrar com código     [X] Colar chave     [Y] Digitar chave");
            }
            return entra(t, at);
        }
        let sel = ui.download_sel.min(ui.downloads.len() - 1);
        linhas(t, Lista { x: 172.0, topo: 218.0, passo: 152.0, cabem: DOWNLOADS }, ui.downloads.len(), sel, false,
            |ui, i| {
                ui.focus = Focus::Grid;
                ui.download_sel = i;
                if let Some(id) = ui.downloads.get(i).map(|l| l.id) { ui.download_pick = id; }
                ui.download_confirm = 0;
            },
            |t, i, y, fim| um_download(t, lib, &ui.downloads[i], y, fim));
        let com_y = ui.downloads[sel].do_y().map_or(String::new(), |y| format!("     [Y] {y}"));
        let com_y = format!("[A] Pausar ou retomar     [X] Cancelar{com_y}     [LB] [RB] Pasta");
        atalhos(t, if ui.downloads[sel].na_steam() { "[A] Abrir na Steam     [LB] [RB] Pasta" } else if ui.download_confirm != 0 { "[X] De novo para cancelar     [A] Manter" } else { &com_y });
        entra(t, at);
    });
}

fn um_download(t: &mut Tela, lib: &Library, d: &DownloadRow, y: f32, fim: f32) {
    let jogo = (!d.alvo.is_empty()).then(|| (0..lib.len()).find(|&i| lib.target(i) == d.alvo)).flatten().filter(|&i| lib.cover[i] >= 0);
    match (jogo, t.ui.fila_capas.get(&d.id).copied()) {
        (Some(i), _) => t.capa(lib, i, 192.0, y + 18.0, 116.0, 116.0, 6.0),
        (None, Some(f)) => t.capa_da_fatia(f, 192.0, y + 18.0, 116.0, 116.0, 6.0),
        (None, None) => {
            t.ret(192.0, y + 18.0, 116.0, 116.0, 6.0, alpha(BRANCO, 0.08));
            t.icone(if d.cor == 1 { ic::CERTO } else { ic::BAIXAR }, 250.0, y + 76.0, 46.0, alpha(BRANCO, 0.75));
        }
    }
    let x = 336.0;
    // À direita: quanto já veio e quanto falta; o pronto só ganha o sinal.
    let mut livre = fim;
    if d.cor == 1 {
        t.icone(ic::CERTO, fim - 18.0, y + 48.0, 34.0, VERDE);
        livre -= 60.0;
    } else if !d.percentual.is_empty() && (d.fracao > 0.0 || d.rotulo == "INSTALANDO") {
        livre -= direita(t, F30, fim, y + 46.0, &d.percentual, TEXTO) + 30.0;
    }
    t.diz_ate(F30, x, y + 46.0, &d.titulo, livre - x, TEXTO);
    let mut livre = fim;
    if !d.falta.is_empty() { livre -= direita(t, F21, fim, y + 88.0, &d.falta, alpha(TEXTO, 0.70)) + 30.0; }
    let ex = x + t.diz(F21, x, y + 88.0, &em_frase(&d.rotulo), cor_do_estado(d)) + 22.0;
    let arquivo = if d.arquivos.1 > 1 { format!("arquivo {} de {}", d.arquivos.0, d.arquivos.1) } else { String::new() };
    t.diz_ate(F21, ex, y + 88.0, &juntar(&[&d.motivo, &d.velocidade, &d.tamanho, &arquivo, &d.caminho]), livre - ex, alpha(TEXTO, 0.62));
    if d.cor != 1 { barra(t, x, y + 118.0, fim - x, 6.0, d.fracao, cor_do_estado(d)); }
}

/// Sem conta do Real-Debrid e sem fila: o código para digitar no telefone.
fn conta(t: &mut Tela) {
    let ui = t.ui;
    let (cx, y) = (t.r.w * 0.5, t.r.h * 0.34);
    let meio = |t: &mut Tela, k: usize, cy: f32, v: &str, cor: Color| {
        let w = t.mede(k, v);
        t.diz(k, cx - w * 0.5, cy, v, cor);
    };
    meio(t, F46, y, "Conectar o Real-Debrid", TEXTO);
    meio(t, F24, y + 66.0, "No telefone, abra real-debrid.com/device e digite o código:", alpha(TEXTO, 0.70));
    let codigo: String = if ui.device_code.is_empty() { "- - - - - -".into() } else { ui.device_code.chars().flat_map(|c| [c, ' ']).collect() };
    meio(t, F60, y + 180.0, codigo.trim_end(), if ui.device_code.is_empty() { alpha(TEXTO, 0.30) } else { BRANCO });
}

/* ------------------------------------------------------------------ */
/* O gerenciador de tarefas e os apps                                  */
/* ------------------------------------------------------------------ */

/// O ícone de um programa, ou a inicial dele.
fn icone_do_programa(t: &mut Tela, slot: Option<i32>, nome: &str, x: f32, cy: f32) {
    let s = t.r.s;
    match slot.filter(|v| *v >= 0) {
        Some(v) => t.list.icon(x * s, (cy - 28.0) * s, 56.0 * s, 56.0 * s, v as u32, 10.0 * s),
        None => {
            t.ret(x, cy - 28.0, 56.0, 56.0, 10.0, alpha(BRANCO, 0.10));
            let letra: String = nome.chars().take(1).flat_map(char::to_uppercase).collect();
            let w = t.mede(N29, &letra);
            t.diz(N29, x + 28.0 - w * 0.5, cy, &letra, TEXTO);
        }
    }
}

pub fn tarefas(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    use crate::painel_pc::memoria;
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let (pc, r) = (&ui.pc, &ui.pc.resumo);
        t.list.fundo_de_luz(w, h);
        let at = t.list.mark();
        alto(t, "Gerenciador de tarefas", &if r.programas.is_empty() { String::new() } else { format!("{} processos", r.quantos) });
        // Os dois medidores, como o do armazenamento do console: o nome, o valor e a barra.
        let fim = t.r.w - 160.0;
        let meio = (172.0 + fim) * 0.5;
        if r.memoria_total > 0 {
            let lw = meio - 202.0;
            for (x, nome, valor, f) in [
                (172.0, "Processador", format!("{:.0}%", r.cpu), r.cpu / 100.0),
                (meio + 30.0, "Memória", format!("{} de {}", memoria(r.memoria_usada), memoria(r.memoria_total)), r.memoria_usada as f32 / r.memoria_total as f32),
            ] {
                t.diz(F24, x, 190.0, nome, TEXTO);
                direita(t, F21, x + lw, 190.0, &valor, alpha(TEXTO, 0.75));
                barra(t, x, 218.0, lw, 8.0, f, AZUL);
            }
        }
        let n = r.programas.len();
        if n == 0 {
            vazio(t, ic::MEDIDOR, if pc.carregando { "Um instante…" } else { "Nada para mostrar" }, if pc.carregando { "Lendo os programas abertos." } else { "" });
            return entra(t, at);
        }
        let sel = ui.console.selected.min(n - 1);
        let armado = ui.console.confirm_yes;
        linhas(t, Lista { x: 152.0, topo: 262.0, passo: 98.0, cabem: PROGRAMAS }, n, sel, true, |ui, i| { ui.console.selected = i; ui.console.confirm_yes = false; }, |t, i, y, fim| {
            let g = &r.programas[i];
            let arma = armado && i == sel;
            let forca = if g.protegido { 0.50 } else { 1.0 };
            if arma { t.ret(152.0, y, fim + 24.0 - 152.0, 98.0, 6.0, alpha(VERMELHO, 0.18)); }
            icone_do_programa(t, pc.icones.get(&crate::painel_pc::chave_do_exe(&g.caminho)).copied(), &g.nome, 174.0, y + 49.0);
            direita(t, F24, fim, y + 49.0, &memoria(g.memoria), alpha(TEXTO, forca));
            direita(t, F24, fim - 200.0, y + 49.0, &format!("{:.1}%", g.cpu).replace('.', ","), alpha(if g.cpu >= 25.0 { AMARELO } else { TEXTO }, forca));
            let largo = fim - 360.0 - 256.0;
            t.diz_ate(F30, 256.0, y + 33.0, &g.nome, largo, alpha(TEXTO, forca));
            let sub = if arma {
                "Encerrar? O que não foi salvo pode se perder".to_string()
            } else {
                let tipo = if !g.app { "Em segundo plano" } else if g.titulo.is_empty() { "Aplicativo" } else { g.titulo.as_str() };
                let quantos = if g.pids.len() > 1 { format!("{} processos", g.pids.len()) } else { String::new() };
                juntar(&[tipo, &quantos, if g.protegido { "do sistema" } else { "" }])
            };
            t.diz_ate(F21, 256.0, y + 70.0, &sub, largo, if arma { VERMELHO } else { alpha(TEXTO, forca * 0.60) });
        });
        if !pc.mensagem.is_empty() { t.diz_ate(F21, 172.0, t.r.h - 40.0, &pc.mensagem, 1100.0, AMARELO); }
        atalhos(t, if armado { "[A] Encerrar     [B] Cancelar" } else if r.programas[sel].protegido { "" } else { "[A] Encerrar" });
        entra(t, at);
    });
}

pub fn apps(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let pc = &ui.pc;
        t.list.fundo_de_luz(w, h);
        let at = t.list.mark();
        let n = pc.apps.len();
        alto(t, "Todos os apps", &if n == 0 { String::new() } else { n.to_string() });
        if n == 0 {
            vazio(t, ic::APPS, if pc.carregando { "Um instante…" } else { "Nenhum app encontrado" }, if pc.carregando { "Lendo o Menu Iniciar." } else { "" });
            return entra(t, at);
        }
        let sel = ui.console.selected.min(n - 1);
        linhas(t, Lista { x: 298.0, topo: 200.0, passo: 98.0, cabem: APPS }, n, sel, false, |ui, i| ui.console.selected = i, |t, i, y, fim| {
            let a = &pc.apps[i];
            icone_do_programa(t, Some(a.slot), &a.nome, 320.0, y + 49.0);
            t.diz_ate(F30, 402.0, y + 49.0, &a.nome, fim - 402.0, TEXTO);
        });
        entra(t, at);
    });
}

/* ------------------------------------------------------------------ */
/* O perfil                                                            */
/* ------------------------------------------------------------------ */

/// Os cartões da visão geral.
const CARTOES: usize = 4;
/// As abas: a visão geral e as de `perfil_screen`.
const ABAS: [&str; 4] = ["Visão geral", "Troféus", "RetroAchievements", "Recentes"];

/// Abriu o perfil: começa na visão geral.
pub fn abrir_perfil(ui: &mut UiState) { (ui.ps5.perfil_geral, ui.ps5.perfil_sel) = (true, 0); }

/// A visão geral anda aqui, e as abas passam por ela. `None`: a entrada é das listas de sempre.
pub fn passo_do_perfil(ui: &mut UiState, e: crate::perfil_screen::Entrada) -> Option<Action> {
    let p = &mut ui.perfil;
    if e.back { return None; }
    if !ui.ps5.perfil_geral {
        if p.jogo.is_some() || !((e.tab_prev && p.aba == 0) || (e.tab_next && p.aba == ABA_RECENTES)) { return None; }
        ui.ps5.perfil_geral = true;
        return Some(Action::None);
    }
    // O botão de atualizar é o de sempre.
    if e.atualizar { return None; }
    if e.tab_prev || e.tab_next {
        ui.ps5.perfil_geral = false;
        p.aba = if e.tab_next { 0 } else { ABA_RECENTES };
        return Some(Action::None);
    }
    ui.ps5.perfil_sel = (ui.ps5.perfil_sel + e.right as usize).saturating_sub(e.left as usize).min(CARTOES - 1);
    if !e.accept { return Some(Action::None); }
    Some(match ui.ps5.perfil_sel {
        0 => { (ui.ps5.perfil_geral, p.aba) = (false, 0); Action::None }
        3 => Action::Friends,
        _ => Action::Library,
    })
}

/// Os três jogos com mais tempo, do maior para o menor.
pub fn mais_jogados(lib: &Library) -> Vec<u32> {
    let mut v: Vec<u32> = Vec::with_capacity(4);
    for i in (0..lib.len()).filter(|&i| lib.minutes[i] > 0) {
        let em = v.iter().position(|&j| lib.minutes[j as usize] < lib.minutes[i]).unwrap_or(v.len());
        if em < 3 { v.insert(em, i as u32); v.truncate(3); }
    }
    v
}

pub fn perfil(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let p = &ui.perfil;
        let geral = ui.ps5.perfil_geral;
        if geral {
            t.list.fundo_diagonal(w, h, LISO, LISO);
            cabeca_do_perfil(t);
            let at = t.list.mark();
            visao_geral(t, lib);
            entra(t, at);
            return atalhos(t, "[X] Atualizar   [LB] [RB] Trocar de aba");
        }
        // Os troféus são outro lugar, como no console: a tela inteira é deles.
        t.list.fundo_de_luz(w, h);
        let at = t.list.mark();
        if let Some(j) = p.jogo_aberto() {
            tr::lista(t, tr::De::Perfil, &j.nome, tr::Capa::Fatia(p.slot(&j.imagem)), w, h);
            if j.conquistas.is_empty() { vazio(t, ic::TROFEU, "Um instante…", "Baixando os troféus deste jogo."); }
        } else if p.aba == ABA_RECENTES {
            tr::lista(t, tr::De::Recentes, "Troféus recentes", tr::Capa::Nada, w, h);
            if p.recentes.is_empty() {
                vazio(t, ic::TROFEU, "Nenhum troféu recente", "Os que você ganhar jogando pelo Matrix aparecem aqui, do mais novo para o mais antigo.");
                atalhos(t, "[LB] [RB] Trocar de lista");
            }
        } else {
            tr::jogos(t, w, h);
        }
        entra(t, at);
    });
}

fn cabeca_do_perfil(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let p = &ui.perfil;
    let dados = p.dados.as_deref();
    let foto = dados.map_or(-1, |d| p.slot(&d.avatar));
    if foto >= 0 { t.list.icon(94.0 * s, 74.0 * s, 60.0 * s, 60.0 * s, foto as u32, 30.0 * s); } else { t.minha_foto(94.0, 74.0, 60.0); }
    t.bolinha_da_conta(147.0, 127.0);
    let nome = dados.map(|d| d.gamertag.as_str()).filter(|n| !n.is_empty()).or(ui.gamertag.as_deref()).unwrap_or("Seu perfil");
    // O nome do console vem com as letras afastadas (acima de 4K a letra é ampliada, e vai junta).
    let f = t.letra(F46);
    if (s / t.fonts.ps5_escala.max(0.01) - 1.0).abs() < 0.001 {
        t.list.tracked_text(f, 172.0 * s, (104.0 * s - f.line_height * 0.5).round(), nome, TEXTO, 6.0 * s);
    } else {
        t.diz(F46, 172.0, 104.0, nome, TEXTO);
    }
    let mut x = 172.0;
    for (n, nome) in ABAS.iter().enumerate() {
        let w = t.mede(F30, nome);
        t.diz(F30, x, 197.0, nome, if n == 0 { BRANCO } else { alpha(TEXTO, 0.38) });
        t.list.alvo_agir((x - 28.0) * s, 167.0 * s, (w + 56.0) * s, 60.0 * s, |ui, n| { ui.ps5.perfil_geral = n == 0; if n > 0 { ui.perfil.aba = n - 1; } }, n);
        x += w + 66.0;
    }
    tr::recado_do_perfil(t, x, 197.0);
}

fn visao_geral(t: &mut Tela, lib: &Library) {
    let (ui, s) = (t.ui, t.r.s);
    let (y, cw, ch) = (298.0, 370.0, 456.0);
    for k in 0..CARTOES {
        let x = 172.0 + 402.0 * k as f32;
        let foco = ui.ps5.perfil_sel == k;
        t.list.ramp(x * s, y * s, cw * s, ch * s, CARTAO.0, CARTAO.1, 0.0);
        let pe = |t: &mut Tela, nome: &str, valor: &str| {
            t.diz(F24, x + 32.0, y + 368.0, nome, alpha(TEXTO, 0.70));
            t.diz(F24, x + 32.0, y + 406.0, valor, TEXTO);
        };
        match k {
            0 => {
                let r = ui.ps5.resumo.get().copied().unwrap_or_default();
                // No lugar do nível da PSN, o placar da conta.
                let placar = ui.perfil.dados.as_deref().map(|d| d.gamerscore.as_str()).filter(|g| !g.is_empty()).unwrap_or(&ui.gamerscore);
                let g = placar.parse::<u32>().map(milhar).unwrap_or_else(|_| placar.to_string());
                let gx = x + (cw - 68.0 - t.mede(F38, &g)) * 0.5;
                tr::no_meio(t, Img::NivelPerfil, gx + 27.0, y + 110.0, 1.0);
                t.diz(F38, gx + 68.0, y + 110.0, &g, TEXTO);
                for (n, (img, quantas)) in [Img::PlatinaPerfil, Img::OuroPerfil, Img::PrataPerfil, Img::BronzePerfil].into_iter().zip(r.tacas).enumerate() {
                    let cx = x + 64.0 + 80.0 * n as f32;
                    t.taca(img, cx, y + 196.0, 1.0);
                    let n = milhar(quantas);
                    let nw = t.mede(F21, &n);
                    t.diz(F21, cx - nw * 0.5, y + 236.0, &n, TEXTO);
                }
                pe(t, "Troféus obtidos:", &milhar(r.obtidos));
            }
            1 => {
                let tres = mais_jogados(lib);
                if tres.is_empty() {
                    for (n, l) in t.quebra(F21, "O tempo de cada jogo aparece aqui quando você jogar", cw - 64.0, 3).iter().enumerate() { t.diz(F21, x + 32.0, y + 60.0 + 30.0 * n as f32, l, alpha(TEXTO, 0.55)); }
                }
                for (n, i) in tres.into_iter().map(|i| i as usize).enumerate() {
                    let iy = y + 40.0 + 105.0 * n as f32;
                    t.capa(lib, i, x + 32.0, iy, 90.0, 90.0, 0.0);
                    let nome = t.quebra(F21, lib.title(i), cw - 160.0, 2);
                    for (l, v) in nome.iter().enumerate() { t.diz_ate(F21, x + 138.0, iy + 15.0 + 29.0 * l as f32, v, cw - 160.0, TEXTO); }
                    t.diz(F18, x + 138.0, iy + 15.0 + 29.0 * nome.len() as f32, &horas(lib.minutes[i]), alpha(TEXTO, 0.65));
                }
                t.diz(F24, x + 32.0, y + 406.0, "Mais jogados", alpha(TEXTO, 0.70));
            }
            2 => {
                for (n, i) in ui.home_games[..ui.home_count.min(3)].iter().map(|&i| i as usize).filter(|&i| i < lib.len()).enumerate() {
                    t.capa(lib, i, x + 32.0 + 108.0 * n as f32, y + 112.0, 90.0, 90.0, 0.0);
                }
                let meus = (0..lib.len()).filter(|&i| lib.source[i] != crate::library::Source::Catalogue).count();
                pe(t, "Jogos:", &milhar(meus as u32));
            }
            _ => {
                let todos = &ui.social.retrato.amigos;
                for (n, a) in todos.iter().filter(|a| a.online).chain(todos.iter().filter(|a| !a.online)).take(4).enumerate() {
                    t.foto_do_amigo(&a.foto, &a.gamertag, x + 48.0 + 65.0 * n as f32, y + 118.0, 80.0);
                }
                pe(t, "Amigos:", &milhar(todos.len() as u32));
            }
        }
        if foco { t.anel(x, y, cw, ch, 4.0, 6.0, 3.0); }
        t.list.alvo_foco(x * s, y * s, cw * s, ch * s, foco, |ui, k| ui.ps5.perfil_sel = k, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perfil_screen::Entrada;

    fn no_perfil() -> UiState {
        let mut ui = UiState { screen: Screen::Perfil, ..Default::default() };
        abrir_perfil(&mut ui);
        ui
    }

    /// As abas dão a volta passando pela visão geral, nos dois sentidos.
    #[test]
    fn as_abas_do_perfil_passam_pela_visao_geral() {
        let (antes, depois) = (Entrada { tab_prev: true, ..Default::default() }, Entrada { tab_next: true, ..Default::default() });
        let mut ui = no_perfil();
        assert_eq!(passo_do_perfil(&mut ui, depois), Some(Action::None));
        assert!(!ui.ps5.perfil_geral && ui.perfil.aba == 0);
        assert_eq!(passo_do_perfil(&mut ui, depois), None, "entre as listas, quem anda é a navegação de sempre");
        assert_eq!(passo_do_perfil(&mut ui, antes), Some(Action::None));
        assert!(ui.ps5.perfil_geral);
        passo_do_perfil(&mut ui, antes);
        assert!(!ui.ps5.perfil_geral && ui.perfil.aba == ABA_RECENTES);
        passo_do_perfil(&mut ui, depois);
        assert!(ui.ps5.perfil_geral);
    }

    #[test]
    fn os_cartoes_do_perfil_levam_ao_que_mostram() {
        let mut ui = no_perfil();
        let lados = |left, right, accept| Entrada { left, right, accept, ..Default::default() };
        assert_eq!(passo_do_perfil(&mut ui, lados(1, 0, false)), Some(Action::None));
        assert_eq!(ui.ps5.perfil_sel, 0, "da ponta não sai");
        assert_eq!(passo_do_perfil(&mut ui, lados(0, 9, true)), Some(Action::Friends));
        assert_eq!(ui.ps5.perfil_sel, 3);
        assert_eq!(passo_do_perfil(&mut ui, lados(1, 0, true)), Some(Action::Library));
        assert_eq!(passo_do_perfil(&mut ui, lados(9, 0, true)), Some(Action::None));
        assert!(!ui.ps5.perfil_geral && ui.perfil.aba == 0, "os troféus abrem a lista");
        // Voltar é sempre da tela, para sair ou fechar o jogo aberto.
        abrir_perfil(&mut ui);
        assert_eq!(passo_do_perfil(&mut ui, Entrada { back: true, ..Default::default() }), None);
    }

    #[test]
    fn os_mais_jogados_vem_do_maior_para_o_menor() {
        let mut lib = crate::library::placeholder(8);
        lib.minutes.iter_mut().for_each(|m| *m = 0);
        assert!(mais_jogados(&lib).is_empty(), "sem tempo nenhum não há mais jogado");
        (lib.minutes[2], lib.minutes[5], lib.minutes[1], lib.minutes[7]) = (30, 900, 60, 45);
        assert_eq!(mais_jogados(&lib), [5, 1, 7]);
    }

    #[test]
    fn o_estado_vira_frase() {
        assert_eq!(em_frase("BAIXANDO"), "Baixando");
        assert_eq!(em_frase("NO REAL-DEBRID"), "No Real-Debrid");
        assert_eq!(em_frase(""), "");
    }
}
