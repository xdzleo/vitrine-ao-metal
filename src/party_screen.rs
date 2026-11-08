//! A PÍLULA DA PARTY DO XBOX, por cima de qualquer tela enquanto a party existe: quem
//! está nela, se o áudio conectou e como está o microfone. Na tela de amigos ela diz
//! também os botões (X convida ou liga/desliga o microfone, Y sai).
use crate::{
    console_layout::text,
    glass,
    layout::{Fonts, QuadList, Screen, UiState},
    library_screen::frame,
    party_xbox::Fase,
    settings_screen::symbol,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Theme},
};

/// O nome de quem está na party: o gamertag da lista de amigos, ou "Jogador Xbox".
fn nome(ui: &UiState, xuid: &str) -> String {
    ui.social.retrato.amigos.iter().find(|p| p.xuid == xuid).map(|p| p.gamertag.clone()).unwrap_or_else(|| "Jogador Xbox".into())
}

/// O texto da pílula (separado para o teste).
pub fn linha(ui: &UiState) -> Option<(String, String)> {
    let p = &ui.party;
    let titulo = match p.fase {
        Fase::Nenhuma => return None,
        Fase::Erro if p.erro.is_empty() => return None,
        Fase::Erro => format!("Party do Xbox: {}", p.erro),
        Fase::Conectando => "Party do Xbox · conectando o áudio...".to_string(),
        Fase::Conectada => {
            let nomes: Vec<String> = p.membros.iter().map(|x| nome(ui, x)).collect();
            if nomes.is_empty() {
                "Party do Xbox · só você · convide com X em um amigo".to_string()
            } else {
                format!("Party do Xbox · {}", nomes.join(", "))
            }
        }
    };
    let mic = if p.fase != Fase::Conectada {
        String::new()
    } else if p.sem_mic {
        "sem microfone: você só ouve".into()
    } else if p.mudo {
        "microfone desligado".into()
    } else {
        "microfone ligado".into()
    };
    Some((titulo, mic))
}

pub fn por_cima(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let Some((titulo, mic)) = linha(ui) else { return };
    let s = frame(width, height).s;
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let icons = atlas.font(fonts.system_icons);
    let cor = match ui.party.fase {
        Fase::Erro => theme.red,
        Fase::Conectando => theme.yellow,
        _ => theme.green,
    };
    let dica = if ui.screen == Screen::Social && ui.party.ativa() { "[Y] Sair da party" } else { "" };
    let h = 68.0 * s;
    let dot = 40.0 * s;
    let tw = body.measure(&titulo).min(620.0 * s);
    let mw = if mic.is_empty() { 0.0 } else { micro.measure(&mic) + 24.0 * s };
    let dw = if dica.is_empty() { 0.0 } else { micro.measure(dica) + 28.0 * s };
    let w = 14.0 * s + dot + 16.0 * s + tw + mw + dw + 26.0 * s;
    let (x, y) = ((width - w) * 0.5, 104.0 * s);
    list.glass(x, y, w, h, alpha(glass::INK, 0.9), alpha(cor, 0.75), 1.6 * s, h * 0.5);
    let (bx, by) = (x + 14.0 * s, y + (h - dot) * 0.5);
    list.rect(bx, by, dot, dot, alpha(cor, 0.9), dot * 0.5);
    let glifo = if ui.party.sem_mic || ui.party.mudo { icon::MUTE } else { icon::VOLUME };
    symbol(list, icons, glifo, bx + dot * 0.22, by + dot * 0.22, dot * 0.56, glass::TEXT);
    let mut tx = bx + dot + 16.0 * s;
    text(list, body, tx, y + (h - body.line_height) * 0.5, &titulo, tw + 1.0, glass::TEXT);
    tx += tw + 24.0 * s;
    let my = y + (h - micro.line_height) * 0.5;
    if !mic.is_empty() {
        list.text(micro, tx, my, &mic, glass::SOFT);
        tx += mw;
    }
    if !dica.is_empty() {
        list.prompt(micro, ui, tx + 4.0 * s, my, dica, glass::SOFT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::party_xbox::Estado;

    #[test]
    fn a_pilula_diz_quem_esta_e_o_microfone() {
        let mut ui = UiState::default();
        assert_eq!(linha(&ui), None);
        ui.party = Estado { fase: Fase::Conectando, ..Default::default() };
        assert!(linha(&ui).unwrap().0.contains("conectando"));
        ui.party = Estado { fase: Fase::Conectada, membros: vec!["123".into()], sem_mic: true, mudo: true, ..Default::default() };
        let (t, m) = linha(&ui).unwrap();
        assert_eq!(t, "Party do Xbox · Jogador Xbox");
        assert_eq!(m, "sem microfone: você só ouve");
        ui.party.sem_mic = false;
        ui.party.mudo = false;
        assert_eq!(linha(&ui).unwrap().1, "microfone ligado");
        ui.party = Estado { fase: Fase::Erro, erro: "O áudio da party caiu.".into(), ..Default::default() };
        assert_eq!(linha(&ui).unwrap().0, "Party do Xbox: O áudio da party caiu.");
    }
}
