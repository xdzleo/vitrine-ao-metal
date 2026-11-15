//! Os pictogramas do Tungsten, rasterizados uma vez no atlas de texto.
//!
//! A FONTE É DA CASA: `assets/console/icones/tungsten-icons.ttf`, montada por
//! `assets/console/fonte-icone/icones_fonte.py` com desenhos do Phosphor Icons
//! (MIT) — sólidos para o que é objeto, traço grosso para o que é só traço. Ela
//! vai dentro do executável e é registrada só neste processo (`text.rs`).
//!
//! CADA GLIFO FICA NO CÓDIGO QUE O SEGOE FLUENT ICONS USAVA, com as mesmas
//! métricas. Sem a fonte, o Segoe do Windows desenha no lugar, e nada muda de
//! lugar na tela. Continua sem bitmap gerado, sem rede, sem rasterizar por
//! quadro e sem chamada de desenho a mais.
pub const FONT: &str = "Tungsten Icons";
/// A do Windows, com os mesmos códigos: entra se a da casa não registrar.
pub const RESERVA: &str = "Segoe Fluent Icons";
pub const ARQUIVO: &[u8] = include_bytes!("../assets/console/icones/tungsten-icons.ttf");
pub const LINK: char = '\u{e71b}';
pub const CLOUD: char = '\u{e753}';
pub const DOWNLOAD: char = '\u{e896}';
pub const VOLUME: char = '\u{e767}';
pub const GAME: char = '\u{e7fc}';
pub const APPS: char = '\u{e71d}';
pub const ACCOUNT: char = '\u{e77b}';
pub const SETTINGS: char = '\u{e713}';
pub const LIBRARY: char = '\u{e8f1}';
pub const ADD: char = '\u{e710}';
pub const REFRESH: char = '\u{e72c}';
pub const PHONE: char = '\u{e8ea}';
pub const KEY: char = '\u{e72e}';
pub const FOLDER: char = '\u{e8b7}';
pub const MONITOR: char = '\u{e7f4}';
pub const POWER: char = '\u{e7e8}';
pub const CHEVRON: char = '\u{e76c}';
pub const CHECK: char = '\u{e73e}';
pub const BACK: char = '\u{e72b}';
pub const PLAY: char = '\u{e768}';
pub const RESTORE: char = '\u{e777}';
pub const WIFI: char = '\u{e701}';
pub const SHOP: char = '\u{e719}';
pub const HOME: char = '\u{e80f}';
pub const MUTE: char = '\u{e74f}';
pub const CLOSE: char = '\u{e711}';
pub const CAMERA: char = '\u{e722}';
pub const VIDEO: char = '\u{e714}';
pub const STOP: char = '\u{e71a}';
pub const SPEED: char = '\u{ec4a}';
pub const SEARCH: char = '\u{e721}';
pub const HEART: char = '\u{eb51}';
pub const HEART_FILL: char = '\u{eb52}';
pub const STAR: char = '\u{e735}';
pub const CALENDAR: char = '\u{e787}';
pub const CLOCK: char = '\u{e823}';
pub const PEOPLE: char = '\u{e716}';
pub const TAG: char = '\u{e8ec}';
/// Frio (Segoe "Frigid"): as ventoinhas.
pub const COOL: char = '\u{e9ca}';
/// Gota: a bomba do water cooler.
pub const DROP: char = '\u{eb42}';
pub const GLYPHS: &[char] = &[
    COOL, DROP,
    LINK, CLOUD, DOWNLOAD, VOLUME, GAME, APPS, ACCOUNT, SETTINGS, LIBRARY, ADD, REFRESH, PHONE,
    KEY, FOLDER, MONITOR, POWER, CHEVRON, CHECK, BACK, PLAY, RESTORE, WIFI, SHOP, HOME, MUTE,
    CLOSE, CAMERA, VIDEO, STOP, SPEED, SEARCH, HEART, HEART_FILL, STAR, CALENDAR, CLOCK, PEOPLE, TAG,
];
