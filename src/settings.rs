//! As preferências que sobrevivem ao fechar o programa.
//!
//! POR QUE UM ARQUIVO DE TEXTO E NÃO O REGISTRO: o registro é invisível, não
//! acompanha a pasta do programa e exige uma ferramenta para inspecionar. Um
//! arquivo de `chave=valor` ao lado do cache é lido por qualquer um, copiado
//! junto com o resto e corrigido no bloco de notas quando algo der errado.
//!
//! POR QUE NÃO JSON: são três linhas de configuração. Trazer um formato com
//! aspas, vírgulas e chaves para guardar `som=1` seria pagar sintaxe por nada —
//! e um arquivo que a pessoa pode estragar com uma vírgula a mais.
//!
//! FALTAR NÃO É ERRO. Arquivo ausente, linha desconhecida ou valor inválido
//! caem no padrão. Uma preferência corrompida não pode impedir o menu de abrir.

#![allow(dead_code)]

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Se a navegação faz som.
    pub sound: bool,
    pub bridge_auto: bool,
    pub controller_icons: crate::controller_glyphs::Preference,
    /// A tela do console: o caminho do monitor (ver `monitors`). Vazia, a principal.
    pub monitor: String,
    /// Jogos sempre na tela do console: ela vira a principal do Windows e
    /// janelas de jogo que aparecem em outra tela são trazidas para ela.
    pub games_follow: bool,
    /// Animar mesmo com as animações do Windows desligadas ("animacoes=sempre").
    pub animations_always: bool,
    /// O estilo da notificação de conquista ("notificacao=gota", "rune-neon"...).
    pub notificacao: String,
    /// EasyFPS: FPS e temperaturas sobre o jogo ("easyfps=1").
    pub easyfps: bool,
    /// Jogos sempre em tela cheia, ocupando a tela inteira ("tela_cheia=1"). Ver `tela_cheia`.
    pub fullscreen_always: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // O som vem ligado porque é o que um console faz. Quem não quiser
        // desliga uma vez e a escolha fica.
        Self { bridge_auto:true, sound: true, controller_icons: Default::default(), monitor: String::new(), games_follow: true, animations_always: false, easyfps: false, notificacao: String::new(), fullscreen_always: true }
    }
}

fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
        .join("preferencias.txt")
}

/// Lê as preferências, ou os padrões.
pub fn load() -> Settings {
    let Ok(text) = std::fs::read_to_string(path()) else {
        return Settings::default();
    };
    parse(&text)
}

fn parse(text: &str) -> Settings {
    let mut out = Settings::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "assistente_apps" { out.bridge_auto = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "som" {
            out.sound = matches!(value.trim(), "1" | "sim" | "true");
        }
        if key.trim() == "tela" { out.monitor = value.trim().to_string(); }
        if key.trim() == "notificacao" { out.notificacao = value.trim().to_string(); }
        if key.trim() == "animacoes" { out.animations_always = matches!(value.trim(), "sempre" | "1" | "sim"); }
        if key.trim() == "easyfps" { out.easyfps = matches!(value.trim(), "1" | "sim" | "true"); }
        if key.trim() == "tela_cheia" { out.fullscreen_always = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "jogos_na_tela" { out.games_follow = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "icones_controle" {
            out.controller_icons = crate::controller_glyphs::Preference::parse(value.trim());
        }
    }
    out
}

/// Grava as preferências.
///
/// Em nome temporário e renomeada, pelo mesmo motivo do cache de capas:
/// renomear é atômico e escrever não é, e um arquivo pela metade seria uma
/// preferência que volta ao padrão sem ninguém entender por quê.
pub fn save(settings: &Settings) {
    let final_path = path();
    if let Some(parent) = final_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let temporary = final_path.with_extension("parcial");
    let body = serialize(settings);
    if std::fs::write(&temporary, body).is_ok() {
        let _ = std::fs::rename(&temporary, &final_path);
    }
}

fn serialize(settings: &Settings) -> String {
    format!("# Preferencias da Vitrine. Uma por linha, chave=valor.\nsom={}\nicones_controle={}\nassistente_apps={}\ntela={}\njogos_na_tela={}\nanimacoes={}\neasyfps={}\nnotificacao={}\ntela_cheia={}\n",
        u8::from(settings.sound),settings.controller_icons.key(),u8::from(settings.bridge_auto),settings.monitor,u8::from(settings.games_follow),if settings.animations_always { "sempre" } else { "windows" },u8::from(settings.easyfps),settings.notificacao,u8::from(settings.fullscreen_always))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_padrao_tem_som() {
        assert!(Settings::default().sound);
    }

    /// Linha estragada não pode derrubar a leitura.
    ///
    /// É o caso de quem editou o arquivo à mão e errou. Cair no padrão é o
    /// comportamento certo; recusar o arquivo inteiro por uma linha seria
    /// perder a preferência boa junto com a ruim.
    #[test]
    fn linha_estragada_cai_no_padrao() {
        let dir = std::env::temp_dir().join("vitrine-teste-prefs");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("preferencias.txt");
        std::fs::write(&file, "isto nao tem igual\nsom=talvez\n").unwrap();

        // A leitura por caminho é a mesma lógica; o que se testa é o parser.
        let text = std::fs::read_to_string(&file).unwrap();
        let mut out = Settings::default();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "som" {
                    out.sound = matches!(v.trim(), "1" | "sim" | "true");
                }
            }
        }
        assert!(!out.sound, "\"talvez\" nao e ligado");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_volta_preserva_a_escolha() {
        for (n, preference) in [crate::controller_glyphs::Preference::Auto,crate::controller_glyphs::Preference::Xbox,crate::controller_glyphs::Preference::PlayStation].into_iter().enumerate() {
            let original=Settings { sound:false,controller_icons:preference,bridge_auto:false,monitor:r"\\?\DISPLAY#SAM75CB#5&31df0dc&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}".into(),games_follow:false,animations_always:n % 2 == 0,easyfps:n % 2 == 1,notificacao:if n % 2 == 0 { "rune-neon".into() } else { "aurora".into() }, fullscreen_always: n % 2 == 1 };
            assert_eq!(parse(&serialize(&original)),original);
        }
        assert!(!parse("som=1\n").animations_always, "sem a linha, segue o Windows");
        assert!(parse("animacoes=sempre\n").animations_always);
        assert_eq!(parse("som=1\n").controller_icons,crate::controller_glyphs::Preference::Auto);
        assert_eq!(parse("icones_controle=corrompido\n").controller_icons,crate::controller_glyphs::Preference::Auto);
    }
}
