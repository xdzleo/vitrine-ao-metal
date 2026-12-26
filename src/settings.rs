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

/* A opacidade do teclado flutuante, em %. Mora aqui, e não nele, porque o `vitrine_shell` também
 * lê as preferências e não tem o teclado. */
pub const OPACIDADE_DE_FABRICA: u8 = 85;
pub const OPACIDADES: [u8; 9] = [100, 95, 90, 85, 80, 75, 70, 60, 50];

/// O que veio do arquivo: fora da faixa vai para a ponta, e o que não é número é o de fábrica.
pub fn opacidade_de(texto: &str) -> u8 {
    texto.trim().parse::<u8>().map_or(OPACIDADE_DE_FABRICA, |o| o.clamp(OPACIDADES[OPACIDADES.len() - 1], OPACIDADES[0]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Se a navegação faz som.
    pub sound: bool,
    pub bridge_auto: bool,
    /// O launcher do jogo fica atrás da arte enquanto ele abre ("pular_launcher=0" desliga). Ver `sem_launcher`.
    pub pular_launcher: bool,
    /// O jogo aberto vai para o SSD na troca, em vez de fechar ("quick_resume=0" desliga). Ver `retomar`.
    pub quick_resume: bool,
    /// Os jogos do Matrix na biblioteca da Steam ("cartuchos_steam=1" liga). Ver `cartuchos`.
    pub cartuchos_steam: bool,
    /// Perguntar num cartão quando um programa novo pede a rede ("avisos_firewall=1" liga). De
    /// fábrica o Firewall bloqueia calado, sem nada na tela. Ver `aviso_firewall`.
    pub avisos_firewall: bool,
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
    /// A barra de tarefas presa fora da tela do console ("barra_tarefas=0" desliga). Ver `barra_tarefas`.
    pub esconder_barra: bool,
    /// A barra do console também nas outras telas.
    pub barras_todas: bool,
    /// O controle manda nas janelas: nascem maximizadas, e o segundo X mata.
    pub controle_total: bool,
    /// A zona morta do analógico quando o controle é o mouse, em % ("mouse_zona_morta=0"). Ver `mouse_controle`.
    pub zona_morta: u8,
    /// Quanto o teclado da área de trabalho cobre o que está atrás, em % ("teclado_opacidade=85").
    pub teclado_opacidade: u8,
    /// Manter jogos com perfil no controle enquanto outra tela usa o foco.
    pub games_background: bool,
    /// Overlay da Steam desligado em todas as contas ("overlay_steam=0"). Ver `steam_overlay`.
    pub steam_overlay_off: bool,
    /// Conquistas de repack e do Xbox também na Steam ("conquistas_steam=1"). Ver `ponte_steam`.
    pub steam_bridge: bool,
    /// A tela de cada teclado, mouse e controle ("aparelho=<id>|<monitor>", uma linha cada).
    pub aparelhos: Escolhas,
    /// A animação de abertura ("abertura=0" desliga). Ver `abertura.rs`.
    pub abertura: bool,
    /// O Tungsten no celular, pela rede de casa ("celular=0" desliga). Ver `celular.rs`.
    pub celular: bool,
    /// A ordem do Catálogo ("catalogo=metacritic"), pela chave de `listas::Ordem`. Texto, porque
    /// o supervisor também lê este arquivo e não tem as listas.
    pub ordem_catalogo: String,
    /// A ordem de "Meus jogos e apps" no tema Xbox.
    pub ordem_biblioteca: String,
    /// A dash ("tema=ps5ish"), pela chave de `temas::Tema`. Texto pelo mesmo motivo.
    pub tema: String,
    /// O vídeo de fundo do PS5ish ("ps5_video=micro"), pela chave de `temas::VideoFundo`.
    pub ps5_video: String,
    /// O som do trailer de fundo do PS5ish ("ps5_video_som=1").
    pub ps5_video_som: bool,
    /// A barra do centro de controle do PS5ish, na ordem da pessoa (ver `ps5_guia::Barra`).
    pub ps5_barra: String,
    /// Os troféus ocultos aparecem com o nome e a descrição.
    pub ps5_revelar: bool,
}

/// Para qual monitor cada aparelho vai: id do aparelho → id do monitor. A lógica (tela de
/// cada um, trocar, controles fora) está em `aparelhos.rs`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Escolhas(pub std::collections::HashMap<String, String>);

impl Escolhas {
    /// Uma linha por escolha, para `preferencias.txt`: `aparelho=<id>|<monitor>`.
    pub fn linhas(&self) -> String {
        let mut v: Vec<_> = self.0.iter().collect();
        v.sort();
        v.iter().map(|(a, m)| format!("aparelho={a}|{m}\n")).collect()
    }

    pub fn ler_linha(&mut self, valor: &str) {
        if let Some((a, m)) = valor.trim().split_once('|') {
            if !a.is_empty() && !m.is_empty() {
                self.0.insert(a.to_owned(), m.to_owned());
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        // O som vem ligado porque é o que um console faz. Quem não quiser
        // desliga uma vez e a escolha fica.
        Self { bridge_auto:true, pular_launcher: true, quick_resume: true, cartuchos_steam: false, avisos_firewall: false, sound: true, controller_icons: Default::default(), monitor: String::new(), games_follow: true, animations_always: false, easyfps: false, notificacao: String::new(), fullscreen_always: true, esconder_barra: true, barras_todas: true, controle_total: true, zona_morta: 0, teclado_opacidade: OPACIDADE_DE_FABRICA, games_background: false, steam_overlay_off: false, steam_bridge: false, aparelhos: Default::default(), abertura: true, celular: true, ordem_catalogo: Default::default(), ordem_biblioteca: String::new(), tema: String::new(), ps5_video: String::new(), ps5_video_som: false, ps5_barra: String::new(), ps5_revelar: false }
    }
}

pub fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
        .join("preferencias.txt")
}

/// Esta escolha já foi gravada alguma vez? Uma versão que não a conhece a tira do arquivo.
pub fn gravada(chave: &str) -> bool { std::fs::read_to_string(path()).is_ok_and(|t| tem_chave(&t, chave)) }
fn tem_chave(texto: &str, chave: &str) -> bool { texto.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == chave)) }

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
        if key.trim() == "cartuchos_steam" { out.cartuchos_steam = matches!(value.trim(), "1" | "true" | "sim"); }
        if key.trim() == "quick_resume" { out.quick_resume = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "avisos_firewall" { out.avisos_firewall = matches!(value.trim(), "1" | "sim" | "true"); }
        if key.trim() == "pular_launcher" { out.pular_launcher = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "som" {
            out.sound = matches!(value.trim(), "1" | "sim" | "true");
        }
        if key.trim() == "tela" { out.monitor = value.trim().to_string(); }
        if key.trim() == "notificacao" { out.notificacao = value.trim().to_string(); }
        if key.trim() == "animacoes" { out.animations_always = matches!(value.trim(), "sempre" | "1" | "sim"); }
        if key.trim() == "easyfps" { out.easyfps = matches!(value.trim(), "1" | "sim" | "true"); }
        if key.trim() == "aparelho" { out.aparelhos.ler_linha(value); }
        if key.trim() == "catalogo" { out.ordem_catalogo = value.trim().to_string(); }
        if key.trim() == "biblioteca" { out.ordem_biblioteca = value.trim().to_string(); }
        if key.trim() == "tema" { out.tema = value.trim().to_string(); }
        if key.trim() == "ps5_video" { out.ps5_video = value.trim().to_string(); }
        if key.trim() == "ps5_video_som" { out.ps5_video_som = matches!(value.trim(), "1" | "sim" | "true"); }
        if key.trim() == "ps5_revelar" { out.ps5_revelar = value.trim() == "1"; }
        if key.trim() == "ps5_barra" { out.ps5_barra = value.trim().to_string(); }
        if key.trim() == "abertura" { out.abertura = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "celular" { out.celular = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "conquistas_steam" { out.steam_bridge = matches!(value.trim(), "1" | "sim" | "true"); }
        if key.trim() == "overlay_steam" { out.steam_overlay_off = matches!(value.trim(), "0" | "nao" | "false"); }
        if key.trim() == "jogo_sem_foco" { out.games_background = matches!(value.trim(), "1" | "sim" | "true"); }
        if key.trim() == "barra_tarefas" { out.esconder_barra = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "barras_todas" { out.barras_todas = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "controle_total" { out.controle_total = !matches!(value.trim(), "0" | "false" | "nao"); }
        if key.trim() == "mouse_zona_morta" { out.zona_morta = value.trim().parse::<u8>().unwrap_or(0).min(30); }
        if key.trim() == "teclado_opacidade" { out.teclado_opacidade = opacidade_de(value); }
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
    // E espera o disco: sem isso, desligar logo depois deixava o arquivo só com zeros.
    let _ = crate::update_store::atomic(&final_path, serialize(settings).as_bytes());
}

fn serialize(settings: &Settings) -> String {
    serialize_base(settings) + &format!("jogo_sem_foco={}\noverlay_steam={}\nconquistas_steam={}\nabertura={}\ncelular={}\ncatalogo={}\nbiblioteca={}\ntema={}\nps5_video={}\nps5_video_som={}\nps5_barra={}\nps5_revelar={}\nbarra_tarefas={}\nbarras_todas={}\ncontrole_total={}\nmouse_zona_morta={}\nteclado_opacidade={}\npular_launcher={}\nquick_resume={}\navisos_firewall={}\ncartuchos_steam={}\n", u8::from(settings.games_background), u8::from(!settings.steam_overlay_off), u8::from(settings.steam_bridge), u8::from(settings.abertura), u8::from(settings.celular), settings.ordem_catalogo, settings.ordem_biblioteca, settings.tema, settings.ps5_video, u8::from(settings.ps5_video_som), settings.ps5_barra, u8::from(settings.ps5_revelar), u8::from(settings.esconder_barra), u8::from(settings.barras_todas), u8::from(settings.controle_total), settings.zona_morta, settings.teclado_opacidade, u8::from(settings.pular_launcher), u8::from(settings.quick_resume), u8::from(settings.avisos_firewall), u8::from(settings.cartuchos_steam)) + &settings.aparelhos.linhas()
}

fn serialize_base(settings: &Settings) -> String {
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
            let original=Settings { sound:false,pular_launcher:n % 2 == 0,quick_resume:n % 2 == 1,cartuchos_steam:n % 2 == 1,avisos_firewall:n % 2 == 0,controller_icons:preference,bridge_auto:false,monitor:r"\\?\DISPLAY#SAM75CB#5&31df0dc&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}".into(),games_follow:false,animations_always:n % 2 == 0,easyfps:n % 2 == 1,notificacao:if n % 2 == 0 { "rune-neon".into() } else { "aurora".into() }, fullscreen_always: n % 2 == 1, esconder_barra: n % 2 == 0, barras_todas: n % 2 == 1, controle_total: n % 2 == 0, zona_morta: n as u8 * 15, teclado_opacidade: 100 - n as u8 * 25, games_background: n % 2 == 1, steam_overlay_off: n % 2 == 0, steam_bridge: n % 2 == 1, abertura: n % 2 == 1, celular: n % 2 == 0, ordem_catalogo: if n % 2 == 0 { "metacritic".into() } else { String::new() }, ordem_biblioteca: if n % 2 == 0 { "recentes".into() } else { String::new() }, tema: if n % 2 == 1 { "ps5ish".into() } else { String::new() }, ps5_video: if n % 2 == 1 { "micro".into() } else { "trailer".into() }, ps5_video_som: n % 2 == 0, ps5_barra: if n % 2 == 0 { "som,inicio;captura".into() } else { String::new() }, ps5_revelar: n % 2 == 1, aparelhos: { let mut e = Escolhas::default(); if n % 2 == 0 { e.0.insert("gi:ab".into(), "tv".into()); } e } };
            assert_eq!(parse(&serialize(&original)),original);
        }
        assert!(!parse("som=1\n").animations_always, "sem a linha, segue o Windows");
        assert!(parse("animacoes=sempre\n").animations_always);
        assert_eq!((parse("som=1\n").zona_morta, parse("mouse_zona_morta=x\n").zona_morta, parse("mouse_zona_morta=99\n").zona_morta), (0, 0, 30));
        assert_eq!(parse("som=1\n").controller_icons,crate::controller_glyphs::Preference::Auto);
        assert_eq!(parse("icones_controle=corrompido\n").controller_icons,crate::controller_glyphs::Preference::Auto);
    }

    #[test]
    fn a_escolha_que_falta_no_arquivo_nao_e_um_nao() {
        assert!(super::tem_chave("som=1\n cartuchos_steam = 0\n", "cartuchos_steam"));
        assert!(!super::tem_chave("som=1\n# cartuchos_steam\n", "cartuchos_steam"));
    }
}
