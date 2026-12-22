//! Original Valve Steam Input glyphs for Xbox/PlayStation, sampled from resident BC7.
pub use crate::controller_family::{Family, Preference};

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 512;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button { Accept, Back, Alternate, Search, LeftShoulder, RightShoulder,
    LeftTrigger, RightTrigger, Menu, View, Dpad }

impl Button {
    /// A letra e a cor do anel com que o console escreve este botão (tema Xbox).
    pub fn do_console(self) -> Option<(&'static str, u32)> {
        Some(match self {
            Self::Accept => ("A", 0xff86c06c), Self::Back => ("B", 0xffdf7a72),
            Self::Alternate => ("X", 0xff76a9dc), Self::Search => ("Y", 0xffd9b766), _ => return None,
        })
    }
    pub fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "A" => Self::Accept, "B" => Self::Back, "X" => Self::Alternate, "Y" => Self::Search,
            "LB" => Self::LeftShoulder, "RB" => Self::RightShoulder,
            "LT" => Self::LeftTrigger, "RT" => Self::RightTrigger,
            "MENU" => Self::Menu, "VIEW" => Self::View, "DPAD" => Self::Dpad, _ => return None,
        })
    }
    pub fn uv(self, family: Family) -> [f32;4] {
        let slot = self as u32 + if family == Family::PlayStation {16} else {0};
        let x = (slot%8) as f32 / 8.0;
        let y = (slot/8) as f32 / 4.0;
        // Sample only this PNG: rings/trigger art can reach the cell edge.
        // Half-texel bounds prevent linear filtering into the adjacent button.
        let hx = 0.5 / WIDTH as f32;
        let hy = 0.5 / HEIGHT as f32;
        [x+hx,y+hy,x+1.0/8.0-hx,y+1.0/4.0-hy]
    }
    pub fn fallback(self, family: Family) -> &'static str {
        let values = if family == Family::PlayStation {
            ["×","○","□","△","L1","R1","L2","R2","Options","Create","↕"]
        } else { ["A","B","X","Y","LB","RB","LT","RT","Menu","View","↕"] };
        values[self as usize]
    }
}

/// Borrowed tokens; no string allocation when laying out button prompts.
pub fn pieces(text: &str) -> impl Iterator<Item=(&str, Option<Button>)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() { return None; }
        if let Some(tail) = rest.strip_prefix('[') {
            if let Some((token,after)) = tail.split_once(']') {
                if let Some(button) = Button::parse(token) { rest=after; return Some((token,Some(button))); }
            }
            rest=tail;
            return Some(("[",None));
        }
        let end=rest.find('[').unwrap_or(rest.len());
        let (plain,after)=rest.split_at(end); rest=after; Some((plain,None))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn simbolos_seguem_o_controle_e_a_escolha_manual() {
        assert_eq!(Family::from_usb(0x054c),Family::PlayStation);
        assert_eq!(Family::from_usb(0x045e),Family::Xbox);
        assert_eq!(Preference::Auto.resolve(Family::PlayStation),Family::PlayStation);
        assert_eq!(Preference::PlayStation.resolve(Family::Xbox),Family::PlayStation);
        assert_eq!(Preference::Xbox.next().next(),Preference::Auto);
    }
    #[test] fn atalhos_preservam_texto_e_nao_confundem_x_com_cruz() {
        let p=pieces("[A] Abrir  [X] Favoritar  [LB]/[RB] Fontes").collect::<Vec<_>>();
        assert_eq!(p[0].1,Some(Button::Accept));
        assert_eq!(p[2].1,Some(Button::Alternate));
        assert_eq!(Button::Alternate.fallback(Family::PlayStation),"□");
        assert_eq!(pieces("[desconhecido]").map(|(s,_)|s).collect::<String>(),"[desconhecido]");
        for family in [Family::Xbox,Family::PlayStation] {
            for (_,button) in &p {
                if let Some(button)=button { assert!(button.uv(family).iter().all(|v| (0.0..=1.0).contains(v))); }
            }
        }
    }

    #[test] fn trocar_controle_muda_a_arte_sem_mover_os_atalhos_em_4k() {
        let (atlas,fonts)=crate::build_atlas(3840.0).unwrap();
        let font=atlas.font(fonts.micro);
        let mut slots=[crate::layout::Quad::default();256];
        let mut ui=crate::layout::UiState {controller_art:true,..Default::default()};
        let prompt="[A] Abrir   [X] Favoritar   [LB][RB] Fontes";
        let (xbox_width,xbox_uvs)={
            let mut list=crate::layout::QuadList::new(&mut slots);
            let width=list.prompt(font,&ui,10.0,10.0,prompt,[1.0;4]);
            let uvs=list.as_slice().iter().filter(|q|q.params[2]==9.0).map(|q|q.uv).collect::<Vec<_>>();
            (width,uvs)
        };
        ui.controller=Family::PlayStation;
        let mut list=crate::layout::QuadList::new(&mut slots);
        let width=list.prompt(font,&ui,10.0,10.0,prompt,[1.0;4]);
        let sony_uvs=list.as_slice().iter().filter(|q|q.params[2]==9.0).map(|q|q.uv).collect::<Vec<_>>();
        assert_eq!(width,xbox_width);
        assert_eq!(xbox_uvs.len(),4);
        assert_eq!(sony_uvs.len(),4);
        assert_eq!(sony_uvs[0],Button::Accept.uv(Family::PlayStation));
        assert_eq!(sony_uvs[1],Button::Alternate.uv(Family::PlayStation));
        assert_ne!(xbox_uvs,sony_uvs);
    }
}
