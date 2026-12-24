//! A troca de aplicativo e as páginas que se abrem dela no tema Xbox Series: o gerenciador de
//! tarefas e os apps; e as duas do guia que o console não tem, as ventoinhas e o desempenho.
//!
//! A TROCA É A DO MODO XBOX DO WINDOWS (a "visão de tarefas" em tela cheia), que é quem responde
//! a segurar o botão Xbox: os ícones entre o LB e o RB no alto, com a chapa clara no de agora, o
//! cartão no meio com o anel verde, a faixa do nome em cima e a dos botões embaixo, o vizinho
//! menor do lado, e a barra de ponta a ponta no pé. As proporções vieram de uma foto dela.
//!
//! O console não tem as outras páginas: elas usam as peças das Configurações dele.

use super::{avisos, config::{Botao, Marca, CH, CW, FUNDO_P, X0}, *};
use crate::{
    console_layout::Cartao,
    ps5ish::{D48, M40, N18, S50},
};

const TEXTO: Color = argb(0xfff5f5f5);
const CINZA: Color = argb(0xffaeaeae);
const BLOCO: Color = argb(0xff2b2b2b);
const BLOCO_FOCO: Color = argb(0xff454545);
const TRILHA: Color = argb(0xff4d4d4d);
const VIVO: Color = argb(0xff6ccb5f);

/* ------------------------------------------------------------------ */
/* Troca de aplicativo                                                 */
/* ------------------------------------------------------------------ */

/// O cartão do meio, o tamanho do vizinho e o vão entre os dois.
const GRANDE: (f32, f32) = (880.0, 648.0);
const MENOR: f32 = 0.58;
const VAO: f32 = 210.0;
/// A faixa do nome e a dos botões, no cartão do meio.
const TOPO_C: f32 = 84.0;
const PE_C: f32 = 69.0;
const MEIO_C: f32 = 540.0;

/// Onde a imagem ao vivo de um cartão fica: entre a faixa do nome e a dos botões, em 16:9.
fn imagem(c: &Cartao, s: f32) -> [f32; 4] { [c.x, c.y + TOPO_C * s * c.k, c.w, c.h - (TOPO_C + PE_C) * s * c.k] }

fn cartoes(w: f32, h: f32, n: usize, pos: f32) -> Vec<Cartao> {
    let s = regua(w, h).s;
    let primeiro = GRANDE.0 * (0.5 + MENOR * 0.5) + VAO;
    let depois = GRANDE.0 * MENOR + 64.0;
    (0..n).filter_map(|i| {
        let d = i as f32 - pos;
        let a = d.abs();
        let perto = 1.0 - a.min(1.0);
        let k = mix(MENOR, 1.0, perto);
        let longe = if a <= 1.0 { a * primeiro } else { primeiro + (a - 1.0) * depois } * s;
        let (cw, ch) = (GRANDE.0 * k * s, GRANDE.1 * k * s);
        let x = w * 0.5 + longe * d.signum() - cw * 0.5;
        (x + cw >= 0.0 && x <= w).then_some(Cartao { i, x, y: MEIO_C * s - ch * 0.5, w: cw, h: ch, topo: TOPO_C * s * k, k, perto })
    }).collect()
}

/// O cartão do carrossel, animado; com o foco na barra, o de onde a pessoa desceu.
fn no_meio(ui: &UiState) -> f32 {
    let c = &ui.console;
    ui.motion.list.get(if c.row == 1 { c.pick } else { c.selected }.min(ui.janelas.len()) as f32)
}

/// (janela, retângulo, opacidade) de cada imagem ao vivo, para `alternar::Miniaturas::mostrar`.
pub fn previas(ui: &UiState, w: f32, h: f32) -> Vec<(usize, [f32; 4], f32)> {
    let (s, p) = (regua(w, h).s, chegou(ui));
    cartoes(w, h, ui.janelas.len() + 1, no_meio(ui)).iter().filter(|c| c.i > 0)
        .filter_map(|c| Some((ui.janelas.get(c.i - 1)?.hwnd, imagem(c, s), p * mix(0.72, 1.0, c.perto)))).collect()
}

fn chegou(ui: &UiState) -> f32 { if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.18) } }

impl Tela<'_, '_, '_> {
    /// O ícone de um programa, ou a inicial dele numa chapa.
    fn icone_do_app(&mut self, slot: i32, nome: &str, x: f32, y: f32, d: f32) {
        let s = self.r.s;
        if slot >= 0 { return self.list.icon(x * s, y * s, d * s, d * s, slot as u32, d * 0.08 * s); }
        self.ret(x, y, d, d, d * 0.08, argb(0xff4a4a4a));
        let l: String = nome.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        let k = d / 52.0;
        let lw = self.mede(S26, &l) * k;
        self.menor(S26, k, x + (d - lw) * 0.5, y + d * 0.5, &l, d, TEXTO);
    }
    /// O do cartão `i`: 0 é o Tungsten.
    fn icone_da_troca(&mut self, i: usize, x: f32, y: f32, d: f32) {
        let (ui, s) = (self.ui, self.r.s);
        if i > 0 { if let Some(j) = ui.janelas.get(i - 1) { self.icone_do_app(j.slot, &j.titulo, x, y, d); } return; }
        self.list.push(layout::Quad { rect: [x * s, y * s, d * s, d * s], fill: [1.0; 4], params: [d * 0.16 * s, 0.0, 8.0, 0.0], uv: [0.0, 0.0, 1.0, 1.0], ..Default::default() });
    }
    /// Uma dica de letra no anel branco, como a troca escreve embaixo do cartão.
    fn dica_branca(&mut self, x: f32, cy: f32, letra: &str, texto: &str, k: f32) -> f32 {
        let s = self.r.s;
        let d = 40.0 * k;
        self.list.bordered(x * s, (cy - d * 0.5) * s, d * s, d * s, alpha(BRANCO, 0.0), BRANCO, 3.0 * k * s, d * 0.5 * s);
        let lw = self.mede(N18, letra) * 1.12 * k;
        self.menor(N18, 1.12 * k, x + (d - lw) * 0.5, cy + 0.5, letra, d, BRANCO);
        let tw = self.menor(S26, 1.12 * k, x + d + 10.0 * k, cy, texto, 400.0, BRANCO);
        if let Some(b) = crate::controller_glyphs::Button::parse(letra) {
            self.list.alvo((x - 8.0) * s, (cy - 28.0 * k) * s, (d + tw + 26.0 * k) * s, 56.0 * k * s, layout::Gesto::Botao(b));
        }
        d + 10.0 * k + tw
    }
}

pub fn alternar(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let s = t.r.s;
        // O fundo da visão de tarefas: o papel de parede tão desfocado que sobra só a cor dele.
        t.list.ramp(0.0, 0.0, w, h, argb(0xff31354a), argb(0xff474f74), 0.0);
        t.list.glow(w * 0.42, h * 0.78, w * 0.55, h * 0.60, alpha(argb(0xff6a76a8), 0.30));
        let at = t.list.mark();
        let (n, barra, pos) = (ui.janelas.len() + 1, ui.console.row == 1, no_meio(ui));

        /* ---------------- o alto ---------------- */
        const LADO: f32 = 108.0;
        let passo = (1240.0 / n as f32).min(LADO);
        let (x0, cy) = ((t.r.w - passo * n as f32) * 0.5, 72.0);
        t.ret(x0 + pos * passo, cy - LADO * 0.5, passo, LADO, 4.0, alpha(BRANCO, if barra { 0.08 } else { 0.17 }));
        for i in 0..n {
            let x = x0 + passo * i as f32;
            let d = 48.0f32.min(passo - 8.0);
            t.icone_da_troca(i, x + (passo - d) * 0.5, cy - d * 0.5, d);
            t.list.alvo_foco(x * s, (cy - LADO * 0.5) * s, passo * s, LADO * s, !barra && ui.console.selected == i, |ui, i| (ui.console.row, ui.console.selected) = (0, i), i);
        }
        t.legenda(x0 - 72.0, cy, "[LB]");
        t.legenda(x0 + passo * n as f32 + 34.0, cy, "[RB]");
        // A hora grande, e o que o console mostra ao lado dela.
        let hora = ui.console_clock.clone();
        let hw = t.mede(S50, &hora) * 0.80;
        let mut x = t.r.w - 34.0 - hw;
        t.menor(S50, 0.80, x, cy, &hora, 400.0, BRANCO);
        x -= 22.0;
        if let Some(b) = ui.controle_bateria {
            let cor = if b.porcento <= 20 && !b.carregando { argb(0xffff8a7a) } else { BRANCO };
            t.ret(x - 4.0, cy - 4.0, 4.0, 8.0, 1.5, cor);
            t.list.bordered((x - 38.0) * s, (cy - 11.0) * s, 34.0 * s, 22.0 * s, alpha(cor, 0.0), cor, 2.4 * s, 4.5 * s);
            t.ret(x - 33.0, cy - 6.0, (24.0 * b.porcento.min(100) as f32 / 100.0).max(2.0), 12.0, 1.0, if b.carregando { VIVO } else { cor });
            x -= 38.0 + 16.0;
        }
        if ui.audio.available { t.fino(if ui.audio.muted { icon::MUTE } else { icon::VOLUME }, x - 17.0, cy, 34.0, BRANCO); }

        /* ---------------- os cartões ---------------- */
        let mut l = cartoes(w, h, n, pos);
        // O do meio por cima dos vizinhos.
        l.sort_by(|a, b| a.perto.total_cmp(&b.perto));
        for c in &l {
            let (x, y, cw, ch, k) = (c.x / s, c.y / s, c.w / s, c.h / s, c.k);
            let foco = !barra && ui.console.selected == c.i;
            t.ret(x, y, cw, ch, 12.0 * k, argb(0xff14171a));
            t.list.alvo_foco(c.x, c.y, c.w, c.h, foco, |ui, i| (ui.console.row, ui.console.selected) = (0, i), c.i);
            let meia = y + TOPO_C * k * 0.5;
            let d = 46.0 * k;
            t.icone_da_troca(c.i, x + 22.0 * k, meia - d * 0.5, d);
            let nome = if c.i == 0 { "Matrix" } else { ui.janelas.get(c.i - 1).map_or("", |j| j.titulo.as_str()) };
            t.menor(S26, 1.30 * k, x + 84.0 * k, meia, nome, cw - 110.0 * k, BRANCO);
            // Por baixo da imagem ao vivo: o ícone grande, que aparece quando o Windows não dá uma.
            let [ix, iy, iw, ih] = imagem(c, s).map(|v| v / s);
            t.ret(ix, iy, iw, ih, 0.0, argb(0xff0c0e10));
            let g = 150.0 * k;
            t.icone_da_troca(c.i, ix + (iw - g) * 0.5, iy + (ih - g) * 0.5 - if c.i == 0 { 26.0 * k } else { 0.0 }, g);
            if c.i == 0 {
                let r = if ui.running_name.is_empty() { "Voltar para o Matrix" } else { ui.running_name.as_str() };
                let rw = (t.mede(R26, r) * k).min(iw - 40.0);
                t.menor(R26, k, ix + (iw - rw) * 0.5, iy + ih * 0.5 + 90.0 * k, r, iw - 40.0, CINZA);
            }
            if c.perto > 0.99 {
                let py = y + ch - PE_C * 0.5;
                let lw = t.dica_branca(x + 32.0, py, "A", "Selecionar", 1.0);
                if c.i > 0 { t.dica_branca(x + 32.0 + lw + 36.0, py, "X", "Fechar", 1.0); }
            }
            if foco && c.perto > 0.01 {
                // O verde vivo da visão de tarefas, colado no cartão.
                for f in 0..10 { t.list.bordered((x - 9.0 - f as f32) * s, (y - 9.0 - f as f32) * s, (cw + 18.0 + f as f32 * 2.0) * s, (ch + 18.0 + f as f32 * 2.0) * s, alpha(FOCO, 0.0), alpha(FOCO, 0.30 * c.perto * (1.0 - f as f32 / 10.0)), s, (18.0 + f as f32) * s); }
                t.list.bordered((x - 9.0) * s, (y - 9.0) * s, (cw + 18.0) * s, (ch + 18.0) * s, alpha(FOCO, 0.0), alpha(argb(0xff5ad168), c.perto), 7.0 * s, 18.0 * s);
            }
        }
        if n == 1 {
            let a = "Nenhum outro aplicativo aberto";
            let aw = t.mede(R26, a);
            t.fala(R26, (t.r.w - aw) * 0.5, 915.0, a, alpha(BRANCO, 0.75));
        }

        /* ---------------- a barra do pé ---------------- */
        let (bx, by, bw, bh) = (28.0, t.r.h - 112.0, t.r.w - 56.0, 104.0);
        t.list.bordered(bx * s, by * s, bw * s, bh * s, alpha(argb(0xff1b1d29), 0.86), alpha(BRANCO, 0.22), 1.6 * s, 9.0 * s);
        let nomes = crate::console_model::BARRA_DA_TROCA;
        let larg = nomes.map(|n| 100.0 + t.mede(S26, n));
        let mut x = (t.r.w - larg.iter().sum::<f32>() - 12.0 * (nomes.len() - 1) as f32) * 0.5;
        for (i, nome) in nomes.into_iter().enumerate() {
            let foco = barra && ui.console.selected == i;
            // O modo de agora fica com a chapa e o traço verde, mesmo sem o foco.
            if i == 0 || foco { t.ret(x, by + 14.0, larg[i], 76.0, 7.0, alpha(BRANCO, if foco { 0.20 } else { 0.09 })); }
            if i == 0 { t.ret(x + larg[i] * 0.5 - 15.0, by + 80.0, 30.0, 6.0, 3.0, argb(0xff5ad168)); }
            let cy = by + if i == 0 { 48.0 } else { 52.0 };
            match i {
                0 => t.icone_da_troca(0, x + 22.0, cy - 17.0, 34.0),
                1 => for (a, b) in [(0.0, 0.0), (17.5, 0.0), (0.0, 17.5), (17.5, 17.5)] { t.ret(x + 22.0 + a, cy - 17.0 + b, 15.5, 15.5, 1.0, BRANCO); },
                crate::console_model::NA_BARRA_TAREFAS => t.fino(icon::SPEED, x + 39.0, cy, 34.0, BRANCO),
                _ => t.fino(icon::APPS, x + 39.0, cy, 34.0, BRANCO),
            }
            t.fala(S26, x + 74.0, cy, nome, BRANCO);
            if foco { t.borda(x, by + 14.0, larg[i], 76.0, 7.0, 8.0); }
            t.list.alvo_foco(x * s, by * s, larg[i] * s, bh * s, foco, |ui, i| (ui.console.row, ui.console.selected) = (1, i), i);
            x += larg[i] + 12.0;
        }
        let p = chegou(ui);
        if p < 1.0 { t.list.shift_fade(at, 0.0, 0.0, p); }
    });
}

/* ------------------------------------------------------------------ */
/* Listas: o gerenciador de tarefas e os apps                          */
/* ------------------------------------------------------------------ */

/// A lista das duas páginas: a primeira linha, a altura, o passo e a largura.
const LY: f32 = 212.0;
const LH: f32 = 92.0;
const LP: f32 = 104.0;
const LW: f32 = 1130.0;
/// A coluna da direita, com o que se sabe do que está em foco.
const DX: f32 = X0 + LW + 90.0;

/// Quantas linhas cabem acima das dicas, e as que estão à vista.
fn janela(rh: f32, n: usize, sel: usize) -> std::ops::Range<usize> {
    let cabem = (((rh - 140.0 - LY + LP - LH) / LP) as usize).max(1);
    let primeira = sel.saturating_sub(cabem.saturating_sub(2)).min(n.saturating_sub(cabem));
    primeira..(primeira + cabem).min(n)
}

fn trilho_da_lista(t: &mut Tela, r: &std::ops::Range<usize>, n: usize) {
    if n <= r.len() { return; }
    let alto = LP * r.len() as f32 - (LP - LH);
    let pega = (alto * r.len() as f32 / n as f32).max(36.0);
    t.ret(X0 + LW + 22.0, LY, 4.0, alto, 2.0, argb(0xff333333));
    t.ret(X0 + LW + 22.0, LY + (alto - pega) * r.start as f32 / (n - r.len()) as f32, 4.0, pega, 2.0, argb(0xff8c8c8c));
}

/// Um número do PC inteiro na coluna da direita: o nome, o valor e a barra.
fn medidor(t: &mut Tela, y: f32, nome: &str, valor: &str, parte: f32) {
    let larg = (t.r.w - DX - 98.0).max(200.0);
    t.fala(S26, DX, y, nome, TEXTO);
    t.fala_ate(R26, DX, y + 36.0, valor, larg, CINZA);
    t.ret(DX, y + 66.0, larg, 8.0, 4.0, TRILHA);
    if parte > 0.0 { t.ret(DX, y + 66.0, (larg * parte.min(1.0)).max(8.0), 8.0, 4.0, FOCO); }
}

fn pagina(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32, corpo: impl FnOnce(&mut Tela)) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.list.rect(0.0, 0.0, w, h, FUNDO_P, 0.0);
        let at = t.list.mark();
        corpo(t);
        t.chega(at);
        t.relogio(t.r.w - 98.0, 80.0);
    });
}

/// O GERENCIADOR DE TAREFAS: um programa por linha, os aplicativos antes, o mais pesado no alto.
/// O A pergunta antes de encerrar.
pub fn tarefas(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let r = &ui.pc.resumo;
    let n = r.programas.len();
    let sel = ui.console.selected.min(n.saturating_sub(1));
    pagina(list, atlas, fonts, ui, w, h, |t| {
        let s = t.r.s;
        t.titulo_da_pagina(X0 - 1.0, 88.0, "Sistema", "Gerenciador de tarefas");
        let (cpu, mem) = (X0 + LW - 250.0, X0 + LW - 28.0);
        for (nome, fim) in [("CPU", cpu), ("Memória", mem)] { let lw = t.mede(R20, nome); t.fala(R20, fim - lw, LY - 30.0, nome, CINZA); }
        t.fala(R20, X0 + 104.0, LY - 30.0, "Programa", CINZA);
        if n == 0 { t.fala(R26, X0, LY + 20.0, if ui.pc.carregando { "Lendo os programas abertos…" } else { "Nada para mostrar" }, CINZA); }
        let vista = janela(t.r.h, n, sel);
        let mut anel = None;
        for (pos, i) in vista.clone().enumerate() {
            let g = &r.programas[i];
            let (y, foco) = (LY + LP * pos as f32, i == sel);
            let cy = y + LH * 0.5;
            t.ret(X0, y, LW, LH, 3.0, if foco { BLOCO_FOCO } else { BLOCO });
            if foco { anel = Some(y); }
            let slot = ui.pc.icones.get(&crate::painel_pc::chave_do_exe(&g.caminho)).copied().unwrap_or(-1);
            t.icone_do_app(slot, &g.nome, X0 + 22.0, cy - 29.0, 58.0);
            let cor = if g.protegido { argb(0xff8a8a8a) } else { TEXTO };
            let larg = cpu - 130.0 - (X0 + 104.0);
            t.fala_ate(R26, X0 + 104.0, y + 32.0, &g.nome, larg, cor);
            let mut sub = if g.app { if g.titulo.is_empty() { "Aplicativo".to_string() } else { g.titulo.clone() } } else { "Em segundo plano".to_string() };
            if g.pids.len() > 1 { sub = format!("{sub}  •  {} processos", g.pids.len()); }
            if g.protegido { sub = format!("{sub}  •  do sistema"); }
            t.fala_ate(R20, X0 + 104.0, y + 64.0, &sub, larg, CINZA);
            for (texto, fim) in [(format!("{:.1}%", g.cpu).replace('.', ","), cpu), (crate::painel_pc::memoria(g.memoria), mem)] {
                let lw = t.mede(R26, &texto);
                t.fala(R26, fim - lw, cy, &texto, cor);
            }
            t.list.alvo_foco(X0 * s, y * s, LW * s, LH * s, foco, |ui, i| (ui.console.selected, ui.console.confirm_yes) = (i, false), i);
        }
        if let Some(y) = anel { t.borda(X0, y, LW, LH, 8.0, 5.0); }
        trilho_da_lista(t, &vista, n);

        if r.memoria_total > 0 {
            medidor(t, LY + 16.0, "CPU", &format!("{:.0}% em uso", r.cpu), r.cpu / 100.0);
            medidor(t, LY + 146.0, "Memória", &format!("{} de {}", crate::painel_pc::memoria(r.memoria_usada), crate::painel_pc::memoria(r.memoria_total)), r.memoria_usada as f32 / r.memoria_total as f32);
            t.fala(S26, DX, LY + 276.0, "Processos", TEXTO);
            t.fala(R26, DX, LY + 312.0, &r.quantos.to_string(), CINZA);
        }
        let larg = (t.r.w - DX - 98.0).max(200.0);
        t.corrido(R26, DX, LY + 396.0, &ui.pc.mensagem, larg, 5, TEXTO);
        let protegido = r.programas.get(sel).is_none_or(|g| g.protegido);
        t.dica(if protegido { "[B] Voltar" } else { "[A] Encerrar   [B] Voltar" });
    });
    if let Some(g) = r.programas.get(sel).filter(|_| avisos::perguntando(ui)) {
        list.cores_exatas(|list| {
            let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
            avisos::pergunta(t, w, h, &format!("Encerrar {}?", g.nome), &["O que não foi salvo nele pode se perder.".into()]);
        });
    }
}

/// OS APPS: tudo o que o Menu Iniciar mostra, em ordem alfabética.
pub fn apps(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let l = &ui.pc.apps;
    let n = l.len();
    let sel = ui.console.selected.min(n.saturating_sub(1));
    pagina(list, atlas, fonts, ui, w, h, |t| {
        let s = t.r.s;
        t.titulo_da_pagina(X0 - 1.0, 88.0, "Meus jogos e apps", "Apps");
        t.fala(R20, X0, LY - 30.0, &if n == 0 { String::new() } else { format!("{} {} neste PC", com_pontos(&n.to_string()), if n == 1 { "app" } else { "apps" }) }, CINZA);
        if n == 0 { t.fala(R26, X0, LY + 20.0, if ui.pc.carregando { "Lendo o Menu Iniciar…" } else { "Nenhum app encontrado" }, CINZA); }
        let vista = janela(t.r.h, n, sel);
        let mut anel = None;
        for (pos, i) in vista.clone().enumerate() {
            let (a, y, foco) = (&l[i], LY + LP * pos as f32, i == sel);
            t.ret(X0, y, LW, LH, 3.0, if foco { BLOCO_FOCO } else { BLOCO });
            if foco { anel = Some(y); }
            t.icone_do_app(a.slot, &a.nome, X0 + 22.0, y + 17.0, 58.0);
            t.fala_ate(R26, X0 + 104.0, y + LH * 0.5, &a.nome, LW - 140.0, TEXTO);
            t.list.alvo_clique(X0 * s, y * s, LW * s, LH * s, foco, |ui, i| ui.console.selected = i, i);
        }
        if let Some(y) = anel { t.borda(X0, y, LW, LH, 8.0, 5.0); }
        trilho_da_lista(t, &vista, n);
        if let Some(a) = l.get(sel) {
            t.icone_do_app(a.slot, &a.nome, DX, LY, 160.0);
            let larg = (t.r.w - DX - 98.0).max(200.0);
            let mut y = LY + 206.0;
            for linha in t.quebra(M40, &a.nome, larg * 1.2, 3) { t.menor(M40, 0.85, DX, y, &linha, larg, TEXTO); y += 44.0; }
            t.fala_ate(R26, DX, y + 4.0, &format!("{} de {n}", sel + 1), larg, CINZA);
        }
        t.dica(if n > 0 { "[A] Abrir   [B] Voltar" } else { "[B] Voltar" });
    });
}

/* ------------------------------------------------------------------ */
/* Ventoinhas e desempenho                                             */
/* ------------------------------------------------------------------ */

/// AS VENTOINHAS: a bomba e as fans numa coluna, com a barra de cada uma, e os canais do chip ao lado.
pub fn ventoinhas(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    const W: f32 = 620.0;
    const H: f32 = 150.0;
    let v = &ui.fans_view;
    pagina(list, atlas, fonts, ui, w, h, |t| {
        let s = t.r.s;
        t.titulo_da_pagina(X0 - 1.0, 88.0, "Sistema", "Ventoinhas");
        t.rotulo_da_coluna(X0, "Velocidade");
        for (k, (nome, valor)) in [("Bomba (Water Pump e AIO Pump)", ui.fans_choice.pump), ("Todas as fans", ui.fans_choice.fans)].into_iter().enumerate() {
            let (y, foco) = (265.0 + (H + 16.0) * k as f32, ui.console.selected == k);
            t.ret(X0, y, W, H, 3.0, if foco { argb(0xff454545) } else { argb(0xff313131) });
            t.fala_ate(R26, X0 + 22.0, y + 34.0, nome, W - 44.0, TEXTO);
            t.fala(R26, X0 + 22.0, y + 72.0, &crate::fans::label(valor), CINZA);
            // O controle deslizante do console: a trilha, o que já foi e a bolinha.
            let (x, larg, cy) = (X0 + 22.0, W - 44.0, y + 116.0);
            let cheio = larg * valor.min(100) as f32 / 100.0;
            t.ret(x, cy - 3.0, larg, 6.0, 3.0, argb(0xff6a6a6a));
            t.ret(x, cy - 3.0, cheio, 6.0, 3.0, FOCO);
            t.ret(x + (cheio - 13.0).clamp(0.0, larg - 26.0), cy - 13.0, 26.0, 26.0, 13.0, BRANCO);
            if foco { t.borda(X0, y, W, H, 8.0, 5.0); }
            t.list.alvo_clique(X0 * s, y * s, W * s, H * s, foco, |ui, i| ui.console.selected = i, k);
        }
        let nota = "Os lados mudam de 5 em 5%. O A alterna entre o automático da BIOS e um valor fixo. Ao fechar o Matrix, tudo volta ao automático.";
        let y = t.corrido(R26, X0, 634.0, nota, W, 5, CINZA);
        t.corrido(R26, X0, y + 24.0, &v.note, W, 5, argb(0xffffd34d));

        // Os canais do chip, como o estado da rede nas Configurações.
        let x = X0 + W + 80.0;
        let larg = (t.r.w - x - 98.0).min(900.0);
        t.fala_ate(S26, x, 224.0, if v.chip.is_empty() { "Canais" } else { &v.chip }, larg, TEXTO);
        if v.channels.is_empty() { t.fala(R26, x, 284.0, "Lendo os sensores…", CINZA); }
        for (k, (nome, rpm, pct, bomba, nosso)) in v.channels.iter().enumerate() {
            let y = 284.0 + 58.0 * k as f32;
            if y > t.r.h - 170.0 { break; }
            let cor = if *nosso { TEXTO } else { CINZA };
            t.fino(if *bomba { icon::DROP } else { icon::COOL }, x + 14.0, y, 30.0, cor);
            t.fala_ate(R26, x + 48.0, y, nome, larg - 400.0, TEXTO);
            let rw = t.mede(R26, rpm);
            t.fala(R26, x + larg - 130.0 - rw, y, rpm, CINZA);
            let pw = t.mede(R26, pct);
            t.fala(R26, x + larg - pw, y, pct, cor);
            t.ret(x, y + 28.0, larg, 1.0, 0.0, argb(0xff3a3a3a));
        }
        t.dica("[A] Automático ou fixo   [B] Voltar");
    });
}

/// O DLSS 5 DO JOGO: um ajuste por linha, com a barra ou a chave dele, e a linha em foco por
/// extenso no pé (ver `dlss5.rs`). O jogo fica à vista ao lado: é olhando para ele que se ajusta.
pub fn dlss5(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    const W: f32 = 800.0;
    let vazia = crate::dlss5::Vista::default();
    let d = ui.dlss5.as_ref().unwrap_or(&vazia);
    let n = d.linhas.len();
    let sel = ui.console.selected.min(n.saturating_sub(1));
    let por_cima = crate::jogo_atras::desenhar(list, ui, w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let s = t.r.s;
        if por_cima {
            t.list.ramp(0.0, 0.0, (X0 + W + 180.0) * s, h, alpha(argb(0xff101010), 0.94), alpha(argb(0xff101010), 0.0), 0.0);
            t.list.rect(0.0, 0.0, w, 150.0 * s, alpha(argb(0xff101010), 0.5), 0.0);
        } else {
            t.list.rect(0.0, 0.0, w, h, FUNDO_P, 0.0);
        }
        let at = t.list.mark();
        t.titulo_da_pagina(X0 - 1.0, 88.0, if ui.running_name.is_empty() { "Jogo" } else { &ui.running_name }, "DLSS 5");
        let vista = janela(t.r.h, n, sel);
        let mut anel = None;
        for (pos, i) in vista.clone().enumerate() {
            let (l, y, foco) = (&d.linhas[i], LY + LP * pos as f32, i == sel);
            let cy = y + LH * 0.5;
            t.ret(X0, y, W, LH, 3.0, if foco { BLOCO_FOCO } else { BLOCO });
            if foco { anel = Some(y); }
            t.fala_ate(R26, X0 + 28.0, cy, l.id.nome(), 290.0, TEXTO);
            let fim = X0 + W - 28.0;
            let lw = t.mede(R26, &l.valor);
            t.fala(R26, fim - lw, cy, &l.valor, if l.ligada == Some(false) { CINZA } else { TEXTO });
            if let Some(f) = l.fracao {
                let (x, larg) = (X0 + 330.0, 270.0);
                t.ret(x, cy - 3.0, larg, 6.0, 3.0, argb(0xff6a6a6a));
                t.ret(x, cy - 3.0, larg * f, 6.0, 3.0, FOCO);
                t.ret(x + (larg * f - 13.0).clamp(0.0, larg - 26.0), cy - 13.0, 26.0, 26.0, 13.0, BRANCO);
            }
            t.list.alvo_clique(X0 * s, y * s, W * s, LH * s, foco, |ui, i| ui.console.selected = i, i);
        }
        if let Some(y) = anel { t.borda(X0, y, W, LH, 8.0, 5.0); }
        if n > vista.len() {
            let alto = LP * vista.len() as f32 - (LP - LH);
            let pega = (alto * vista.len() as f32 / n as f32).max(36.0);
            t.ret(X0 + W + 22.0, LY, 4.0, alto, 2.0, argb(0xff4a4a4a));
            t.ret(X0 + W + 22.0, LY + (alto - pega) * vista.start as f32 / (n - vista.len()) as f32, 4.0, pega, 2.0, argb(0xffb0b0b0));
        }
        if let Some(l) = d.linhas.get(sel) {
            // A chapa acaba acima da caixa das dicas.
            let x = X0 + W + 70.0;
            let larg = (t.r.w - x - 98.0).max(300.0);
            let dentro = larg - 56.0;
            let explica = t.quebra(R26, l.id.explica(), dentro, 4);
            let aviso = t.quebra(R20, &d.aviso, dentro, 4);
            let quando = l.quando();
            let alto = 84.0 + explica.len() as f32 * 35.0 + if quando.is_empty() { 0.0 } else { 46.0 } + if aviso.is_empty() { 0.0 } else { 12.0 + aviso.len() as f32 * 28.0 };
            let mut y = t.r.h - 150.0 - alto;
            t.ret(x, y, larg, alto, 3.0, BLOCO);
            y += 36.0;
            t.fala_ate(S26, x + 28.0, y, l.id.nome(), dentro, TEXTO);
            y += 42.0;
            for li in &explica { t.fala(R26, x + 28.0, y, li, CINZA); y += 35.0; }
            if !quando.is_empty() { t.fala_ate(R26, x + 28.0, y + 8.0, quando, dentro, if l.na_hora { argb(0xff5ad168) } else { argb(0xffffd34d) }); y += 46.0; }
            y += 8.0;
            for li in &aviso { t.fala(R20, x + 28.0, y, li, CINZA); y += 28.0; }
            let lados = if quando.is_empty() { "" } else { "[DPAD] Mudar   " };
            t.dica(&format!("{lados}[A] {}   [B] Voltar", l.no_a()));
        } else {
            t.dica("[B] Voltar");
        }
        t.chega(at);
        t.relogio(t.r.w - 98.0, 80.0);
    });
}

/// O DESEMPENHO: a chave dos números sobre o jogo, e as leituras de agora.
pub fn desempenho(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    pagina(list, atlas, fonts, ui, w, h, |t| {
        let s = t.r.s;
        t.titulo_da_pagina(X0 - 1.0, 88.0, "Sistema", "Desempenho");
        t.rotulo_da_coluna(X0, "Sobre o jogo");
        t.botao_da_pagina(X0, 265.0, Botao { nome: "FPS e temperaturas", valor: "", marca: Marca::Caixa(ui.easyfps_on), apagado: false }, true);
        t.list.alvo_foco(X0 * s, 265.0 * s, CW * s, CH * s, true, |_, _| {}, 0);
        let y = t.corrido(R26, X0, 410.0, "Ligado, os números ficam no canto do jogo quando você volta para ele.", CW, 4, CINZA);
        t.corrido(R26, X0, y + 24.0, &ui.easyfps_status, CW, 4, TEXTO);
        let x = X0 + 510.0;
        let larg = (t.r.w - x - 98.0).min(900.0);
        t.fala_ate(S26, x, 224.0, if ui.running_name.is_empty() { "Agora" } else { &ui.running_name }, larg, TEXTO);
        let ligue = || "Ligue para medir".to_string();
        let (fps, temps) = if ui.easyfps_on && !ui.easyfps.fps.is_empty() {
            (format!("{} FPS  •  {}", ui.easyfps.fps, ui.easyfps.detail), format!("{}  •  {}", ui.easyfps.gpu, ui.easyfps.cpu))
        } else { (ligue(), ligue()) };
        for (k, (nome, valor)) in [("FPS do jogo", fps), ("Temperatura e uso", temps), ("CPU e memória do jogo", format!("{}  •  {}", ui.metrics.cpu, ui.metrics.memory))].iter().enumerate() {
            let y = 284.0 + 100.0 * k as f32;
            t.fala(R26, x, y, nome, TEXTO);
            t.fala_ate(R26, x, y + 36.0, valor, larg, CINZA);
        }
        t.dica("[A] Ligar ou desligar   [B] Voltar");
    });
}

/* ------------------------------------------------------------------ */
/* As janelas de fora                                                  */
/* ------------------------------------------------------------------ */

/// Os botões de uma janela de fora, em lista: o que o controle não alcança dentro dela. Com a
/// janela enquadrada, a moldura e o que cada botão faz nela.
pub fn ponte(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.list.rect(0.0, 0.0, w, h, FUNDO_P, 0.0);
        if ui.bridge.stage.is_some() { enquadrada(t) } else { controles(t) }
    });
}

/// O mesmo gesto fecha qualquer janela de fora: fica sempre à vista, no canto de cima.
fn como_fechar(t: &mut Tela, minimiza: bool) {
    let dicas = if minimiza { "[MENU] Minimizar   [LB] [RB] Fechar janela" } else { "[LB] [RB] Fechar janela" };
    t.legendas(t.r.w - 98.0, 60.0, 56.0, argb(0xff070707), 3.0, dicas);
}

fn enquadrada(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let Some(palco) = &ui.bridge.stage else { return };
    let abrindo = ui.bridge.launch_remaining;
    let nome = if abrindo.is_none() || ui.bridge.launch_name.is_empty() { &palco.title } else { &ui.bridge.launch_name };
    t.menor(D48, 0.85, X0, 76.0, nome, t.r.w - 900.0, BRANCO);
    let sub = abrindo.map_or("Controlado por aqui".to_string(), |r| format!("Abrindo: {r} s"));
    t.fala(R26, X0, 122.0, &sub, argb(0xffaeaeae));
    como_fechar(t, true);
    let [x, y, lw, lh] = palco.rect;
    if lw > 0.0 && lh > 0.0 {
        let p = 4.0 * s;
        t.list.rect(x - p, y - p, lw + p * 2.0, lh + p * 2.0, argb(0xff454545), 4.0 * s);
        t.list.rect(x, y, lw, lh, argb(0xff000000), 0.0);
    }
    let dicas = if palco.mouse { "[DPAD] Setas   [A] Clicar   [B] Voltar   [X] Esc" } else { "[DPAD] Selecionar   [A] Confirmar   [B] Esc   [X] Espaço" };
    t.dica(dicas);
    let nota = if abrindo.is_some() { "O controle volta ao jogo quando ele abrir. Se não abrir até o fim da contagem, a tentativa é cancelada." } else { "O botão Xbox volta ao Matrix." };
    let larg = t.r.w - 98.0 - X0 - 900.0;
    t.corrido(R26, X0, t.r.h - 100.0, nota, larg.max(500.0), 2, argb(0xffaeaeae));
}

fn controles(t: &mut Tela) {
    use crate::bridge_model::Action;
    let (ui, s) = (t.ui, t.r.s);
    let (b, r) = (&ui.bridge, &ui.bridge.snapshot);
    let (cinza, larg) = (argb(0xffaeaeae), 620.0);
    como_fechar(t, false);
    let mut y = 88.0;
    for l in t.quebra(D48, if b.crash { "O jogo encontrou um problema" } else { &r.target.title }, larg, 3) { t.fala(D48, X0 - 1.0, y, &l, BRANCO); y += 58.0; }
    y += 12.0;
    let exe = r.target.exe.rsplit(['\\', '/']).next().unwrap_or("");
    t.fala_ate(R26, X0, y, exe, larg, cinza);
    let ajuda = if b.crash { "O relatório original continua disponível no aplicativo." } else { "Escolha uma ação. O aplicativo continua aberto em segundo plano." };
    y = t.corrido(R26, X0, y + 60.0, ajuda, larg, 4, BRANCO);
    t.corrido(R26, X0, y + 24.0, if b.message.is_empty() { &r.error } else { &b.message }, larg, 5, argb(0xffffd34d));

    let (x, topo, passo, alto) = (X0 + larg + 90.0, 190.0, 92.0, 80.0);
    let lw = t.r.w - 98.0 - x;
    let fixos: &[&str] = if b.crash { &["Reiniciar jogo", "Voltar à biblioteca", "Ver janela original"] } else { &[] };
    let total = r.rows.len() + fixos.len();
    if total == 0 {
        t.fala(S26, x, topo + 20.0, "Nenhuma ação disponível", BRANCO);
        t.corrido(R26, x, topo + 62.0, "Use LB para o teclado ou RB para o mouse.", lw, 2, cinza);
    }
    let cabem = (((t.r.h - 200.0 - topo) / passo) as usize).max(1);
    let de = b.selected.saturating_sub(cabem - 1);
    for k in de..total.min(de + cabem) {
        let (y, foco) = (topo + passo * (k - de) as f32, k == b.selected);
        t.ret(x, y, lw, alto, 3.0, if foco { argb(0xff4a4a4a) } else { argb(0xff333333) });
        let linha = k.checked_sub(fixos.len()).map(|i| &r.rows[i]);
        let lado = match linha.map(|l| l.action) { Some(Action::Edit) => "Digitar", _ => "" };
        let nw = t.mede(R26, lado);
        t.fala_ate(R26, x + 24.0, y + alto * 0.5, linha.map_or_else(|| fixos[k], |l| l.name.as_str()), lw - 100.0 - nw, BRANCO);
        t.fala(R26, x + lw - 24.0 - nw, y + alto * 0.5, lado, cinza);
        if let Some(l) = linha.filter(|l| l.action == Action::Toggle) { t.caixinha(x + lw - 56.0, y + alto * 0.5 - 16.0, l.checked, BRANCO); }
        if foco { t.borda(x, y, lw, alto, 8.0, 5.0); }
        t.list.alvo_clique(x * s, y * s, lw * s, alto * s, foco, |ui, i| ui.bridge.selected = i, k);
    }
    if total > cabem { t.fala(R20, x, topo + passo * cabem as f32 + 16.0, &format!("{} de {total}{}", b.selected + 1, if r.truncated { " (lista parcial)" } else { "" }), cinza); }
    t.dica("[A] Selecionar   [B] Biblioteca   [X] Atualizar   [LB] Teclado   [RB] Mouse");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_imagem_ao_vivo_fica_dentro_do_cartao_e_em_16_por_9() {
        for (w, h) in [(1920.0, 1080.0), (3840.0, 2160.0), (1600.0, 1200.0), (3440.0, 1440.0)] {
            let s = regua(w, h).s;
            let l = cartoes(w, h, 5, 2.0);
            let c = l.iter().find(|c| c.i == 2).unwrap();
            assert!((c.x + c.w * 0.5 - w * 0.5).abs() < 0.5, "o do foco no meio");
            for c in &l {
                let [x, y, iw, ih] = imagem(c, s);
                assert!(x >= c.x - 0.1 && y > c.y && y + ih < c.y + c.h && x + iw <= c.x + c.w + 0.1);
                assert!((iw / ih - 16.0 / 9.0).abs() < 0.02, "{}", iw / ih);
            }
            // O vizinho não encosta no do meio, nem no anel dele.
            let v = l.iter().find(|c| c.i == 3).unwrap();
            assert!(v.x > c.x + c.w + 60.0 * s);
        }
    }

    #[test]
    fn a_linha_em_foco_esta_sempre_a_vista() {
        for rh in [1080.0, 1440.0] { for n in [1usize, 5, 7, 8, 40] { for sel in 0..n {
            let r = janela(rh, n, sel);
            assert!(r.contains(&sel) && r.end <= n, "{n} {sel} {r:?}");
        } } }
    }
}
