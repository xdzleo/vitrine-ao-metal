//! As telas de sistema do tema PS5ish: as Configurações e a lista de troféus, nas medidas da
//! tela do console (ver `ps5ish.rs` para a régua e as peças, e `ps5_guia.rs` para o botão PS).

use crate::{
    layout::{self, Fonts, QuadList, SettingsSection, UiState},
    library::Library,
    ps5_icones as ic,
    ps5ish::*,
    settings_screen as ajuste,
    text::Atlas,
    theme::{alpha, Theme},
};

/* ------------------------------------------------------------------ */
/* As Configurações                                                    */
/* ------------------------------------------------------------------ */

/// Quantas categorias a lista mostra de uma vez, e quantas linhas a página delas.
pub(crate) const CATEGORIAS: usize = 8;
pub(crate) const LINHAS: usize = 7;

fn icone_da(secao: SettingsSection) -> char {
    use SettingsSection as S;
    match secao {
        S::Fontes => ic::ELO,
        S::Debrid => ic::NUVEM,
        S::Downloads => ic::DISCO,
        S::Som => ic::SOM,
        S::Notificacoes => ic::SINO,
        S::Temas => ic::PALETA,
        S::Controle => ic::CONTROLE,
        S::Aplicativos => ic::APPS,
        S::Xbox => ic::AMIGOS,
        S::Nuvem => ic::NUVEM,
        S::Celular => ic::CELULAR,
        S::Sistema => ic::ENGRENAGEM,
        S::Emulators => ic::FLIPER,
        S::Tela => ic::TELA,
        S::Seguranca => ic::ESCUDO,
    }
}

/// O começo da janela de uma lista que mostra `cabem` de `total`, com o foco em `sel`: ele só
/// empurra a lista quando chega perto da ponta.
pub(crate) fn janela(sel: usize, cabem: usize, total: usize) -> f32 {
    sel.saturating_sub(cabem.saturating_sub(3)).min(total.saturating_sub(cabem)) as f32
}

pub fn ajustes(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.list.fundo_de_luz(w, h);
        t.diz(F46, 96.0, 105.0, "Configurações", TEXTO);
        let secao = SettingsSection::ALL[ui.settings_section.min(SettingsSection::ALL.len() - 1)];
        let coluna = ui.motion.column.get(if ui.settings_focus == ajuste::Focus::Actions { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
        let recado = ajuste::recado(secao, ui);
        if !recado.is_empty() {
            let rw = t.mede(F21, recado).min(900.0);
            t.diz_ate(F21, t.r.w - 96.0 - rw, 105.0, recado, 900.0, AMARELO);
        }
        if coluna < 0.5 { categorias(t, 1.0 - coluna * 2.0); } else { pagina_da_secao(t, secao, coluna * 2.0 - 1.0); }
        let dica = if coluna > 0.5 { sem_o_obvio(ajuste::legenda(secao, ui)) } else { String::new() };
        crate::ps5_trofeus::dicas(t, &dica);
    });
}

/// A lista das categorias, de um lado ao outro.
fn categorias(t: &mut Tela, p: f32) {
    let ui = t.ui;
    let s = t.r.s;
    let total = SettingsSection::ALL.len();
    let sel = ui.settings_section.min(total - 1);
    let rola = ui.ps5.rola_ajustes.agora(ROLAR);
    let at = t.list.mark();
    let alto = CATEGORIAS as f32 * 98.0;
    t.list.set_clip_band(180.0 * s, (188.0 + alto + 6.0) * s);
    t.list.recorte(true);
    for (i, secao) in SettingsSection::ALL.iter().enumerate() {
        let y = 185.0 + (i as f32 - rola) * 98.0;
        if y < 60.0 || y > 190.0 + alto { continue; }
        let foco = i == sel;
        if !foco && i + 1 != sel { t.ret(396.0, y + 97.0, 1204.0, 1.5, 0.0, alpha(BRANCO, 0.10)); }
        t.icone(icone_da(*secao), 348.0, y + 49.0, 42.0, BRANCO);
        t.diz(F30, 396.0, y + 49.0, secao.title(), TEXTO);
        if foco { moldura(t, 298.0, y, 1324.0, 98.0); }
        t.list.alvo_foco(298.0 * s, y * s, 1324.0 * s, 98.0 * s, foco, |ui, i| { if ui.settings_section != i { ui.settings_action = 0; } ui.settings_section = i; ui.settings_focus = ajuste::Focus::Categories; }, i);
    }
    t.list.recorte(false);
    polegar(t, 1629.0, 186.0, alto, rola, CATEGORIAS, total);
    t.list.shift_fade(at, 0.0, 0.0, p);
}

/// A moldura do foco das listas do sistema: a linha de luz em volta, e a luz que desce por ela.
pub(crate) fn moldura(t: &mut Tela, x: f32, y: f32, w: f32, h: f32) {
    t.varrida(x, y, w, h, 6.0);
    t.anel(x, y, w, h, 0.0, 6.0, 3.0);
}
pub(crate) fn polegar(t: &mut Tela, x: f32, y: f32, alto: f32, rola: f32, cabem: usize, total: usize) {
    if total <= cabem { return; }
    let parte = (alto * cabem as f32 / total as f32).max(60.0);
    t.ret(x, y + (alto - parte) * (rola / (total - cabem) as f32).clamp(0.0, 1.0), 5.0, parte, 2.5, alpha(BRANCO, 0.42));
}

/// Dentro de uma categoria: as outras à esquerda, o estado e as opções à direita.
fn pagina_da_secao(t: &mut Tela, secao: SettingsSection, p: f32) {
    let ui = t.ui;
    let s = t.r.s;
    let at = t.list.mark();
    let rola = ui.ps5.rola_ajustes.agora(ROLAR);
    t.list.set_clip_band(180.0 * s, 1000.0 * s);
    t.list.recorte(true);
    for (i, outra) in SettingsSection::ALL.iter().enumerate() {
        let cy = 234.0 + (i as f32 - rola) * 98.0;
        if !(150.0..1040.0).contains(&cy) { continue; }
        t.diz_ate(F30, 196.0, cy, outra.title(), 400.0, if *outra == secao { BRANCO } else { alpha(TEXTO, 0.38) });
        t.list.alvo_foco(170.0 * s, (cy - 49.0) * s, 440.0 * s, 98.0 * s, false, |ui, i| { (ui.settings_section, ui.settings_action) = (i, 0); }, i);
    }
    t.list.recorte(false);

    let entra = ui.motion.section_in.ease(0.0, crate::motion::SECTION_IN);
    let miolo = t.list.mark();
    let (estado, detalhe) = ajuste::estado(secao, ui);
    t.diz_ate(F30, 656.0, 207.0, &estado, if secao == SettingsSection::Controle { 760.0 } else { 1076.0 }, TEXTO);
    if secao == SettingsSection::Controle {
        // Como os botões ficam com os símbolos escolhidos.
        let corpo = t.atlas.font(t.fonts.chip);
        t.list.prompt(corpo, ui, 1450.0 * s, 192.0 * s, "[A]  [B]  [X]  [Y]", TEXTO);
    }
    for (n, l) in t.quebra(F21, &detalhe, 1076.0, 2).iter().enumerate() { t.diz(F21, 656.0, 247.0 + n as f32 * 30.0, l, alpha(TEXTO, 0.62)); }

    let quantas = ajuste::action_count(secao, ui);
    let sel = ui.settings_action.min(quantas.saturating_sub(1));
    let rola = ui.ps5.rola_linhas.agora(ROLAR);
    let topo = 313.0;
    let alto = LINHAS as f32 * 98.0;
    t.list.set_clip_band((topo - 4.0) * s, (topo + alto + 4.0) * s);
    t.list.recorte(true);
    for i in 0..quantas {
        let y = topo + (i as f32 - rola) * 98.0;
        if y < topo - 98.0 || y > topo + alto { continue; }
        let foco = i == sel;
        let l = ajuste::linha_pronta(secao, i, ui);
        let cor = if l.perigo { VERMELHO } else { TEXTO };
        if !foco && i + 1 != sel { t.ret(748.0, y + 97.0, 984.0, 1.5, 0.0, alpha(BRANCO, 0.10)); }
        t.simbolo(l.glifo, 700.0, y + 49.0, 32.0, cor);
        let fim = match l.fim { ajuste::End::Toggle(_) => 1636.0, ajuste::End::Radio(_) => 1670.0, _ => 1690.0 } - if l.barra.is_some() { 260.0 } else { 0.0 };
        if l.detalhe.is_empty() {
            t.diz_ate(F30, 748.0, y + 48.0, &l.titulo, fim - 748.0, cor);
        } else {
            t.diz_ate(F30, 748.0, y + 33.0, &l.titulo, fim - 748.0, cor);
            t.diz_ate(F21, 748.0, y + 70.0, &l.detalhe, fim - 748.0, alpha(if l.perigo { VERMELHO } else { TEXTO }, 0.60));
        }
        if let Some(f) = l.barra { barra(t, 1470.0, y + 45.0, 220.0, 8.0, f, AZUL); }
        match l.fim {
            ajuste::End::Toggle(on) => t.chave(1660.0, y + 49.0, on),
            ajuste::End::Radio(on) => {
                t.list.bordered(1698.0 * s, (y + 32.0) * s, 34.0 * s, 34.0 * s, alpha(BRANCO, if on { 1.0 } else { 0.0 }), alpha(BRANCO, if on { 1.0 } else { 0.45 }), 2.0 * s, 17.0 * s);
                if on { t.icone(ic::CERTO, 1715.0, y + 49.0, 24.0, ESCURO); }
            }
            ajuste::End::Nada => {}
            _ => t.icone(ic::SETA, 1718.0, y + 49.0, 24.0, alpha(TEXTO, 0.45)),
        }
        if foco { moldura(t, 646.0, y, 1112.0, 98.0); }
        t.list.alvo_clique(646.0 * s, y * s, 1112.0 * s, 98.0 * s, foco, |ui, i| { ui.settings_focus = ajuste::Focus::Actions; ui.settings_action = i; }, i);
    }
    t.list.recorte(false);
    polegar(t, 1776.0, topo, alto, rola, LINHAS, quantas);
    t.list.shift_fade(miolo, 0.0, (1.0 - entra) * 24.0 * s, entra);
    t.list.shift_fade(at, 0.0, 0.0, p);
}

/// O console não escreve no pé que um botão entra e o outro volta: ficam só os atalhos que a
/// tela não mostra de outro jeito.
fn sem_o_obvio(legenda: &str) -> String {
    legenda.split("     ").filter(|p| !["[A]", "[B]", "[DPAD]"].iter().any(|o| p.starts_with(o))).collect::<Vec<_>>().join("     ")
}

/* ------------------------------------------------------------------ */
/* Os troféus de um jogo                                               */
/* ------------------------------------------------------------------ */

/// A lista de troféus, por cima da página do jogo ou do jogo aberto (ver `ps5_trofeus.rs`).
/// `p`: quanto ela já entrou. O foco é `achievement_row`.
#[allow(clippy::too_many_arguments)]
pub fn trofeus(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, titulo: &str, capa: Option<(&Library, usize)>, na_ficha: bool, le: bool, w: f32, h: f32, p: f32) {
    use crate::ps5_trofeus as tr;
    let r = regua(w, h);
    let s = r.s;
    let at = list.mark();
    // Uma por fileira, e o foco chega na última.
    ui.achievement_rows_fit.set(1);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.fundo_de_luz(w, h);
        layout::alvos_cobrir();
        tr::lista(t, tr::De::Jogo, titulo, capa.map_or(tr::Capa::Nada, |(lib, i)| tr::Capa::Jogo(lib, i)), w, h);
        if !ui.achievements.is_empty() { return; }
        // Os recados de sempre: lendo, sem conta, sem conquistas.
        if !na_ficha {
            let (msg, dica) = if ui.conquistas_lendo { ("Lendo os troféus…", "A lista aparece aqui em instantes.") } else { ("Nenhum troféu para mostrar", if ui.conquistas_aviso.is_empty() { "Este jogo não tem conquistas conhecidas." } else { ui.conquistas_aviso.as_str() }) };
            t.diz(F30, 172.0, 300.0, msg, TEXTO);
            t.diz_ate(F24, 172.0, 350.0, dica, 1500.0, alpha(TEXTO, 0.65));
        } else {
            tr::dicas(t, "[LT] [RT] Voltar ao jogo");
        }
    });
    if ui.achievements.is_empty() && na_ficha {
        layout::detail_achievements(list, theme, atlas, fonts, ui, le, 172.0 * s, 220.0 * s, (r.w - 344.0) * s, (r.h - 330.0) * s, crate::glass::BRASA, w / 1600.0);
    }
    if p < 1.0 { list.shift_fade(at, (1.0 - p) * 60.0 * s, 0.0, p); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_janela_da_lista_acompanha_o_foco() {
        assert_eq!([0, 5, 6, 13].map(|s| janela(s, 8, 14)), [0.0, 0.0, 1.0, 6.0]);
        assert_eq!(janela(2, 8, 3), 0.0);
    }
}
