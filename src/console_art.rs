//! Arte estática do console: preparada em BC7 e residente antes do primeiro quadro.
use crate::covers::Cache;
use std::path::Path;

pub const WIDTH: u32 = 1536;
pub const BACK_HEIGHT: u32 = 864;
pub const SYMBOL_HEIGHT: u32 = 1024;
pub const KEY: &str = "console-v1";
/// A textura da abertura (ver `abertura.rs`): três camadas de 1024x640.
pub const BOOT_W: u32 = 1024;
pub const BOOT_H: u32 = 640;
pub const BOOT_KEYS: [&str; 3] = ["boot-metal", "boot-luz", "boot-ordem"];

pub fn cache(name: &str, height: u32) -> Cache {
    cache_sized(name, WIDTH, height)
}

pub fn cache_sized(name: &str, width: u32, height: u32) -> Cache {
    let root = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned))
        .unwrap_or_default().join("assets").join("console").join(name);
    Cache::sized(root, (width * height) as usize)
}

/// Ferramenta de preparação; não é executada na abertura normal do aplicativo.
pub fn prepare(root: &Path) -> Result<(), String> {
    crate::covers::init_com();
    // Controllers have true RGBA transparency: scripts/controller-glyphs.py
    // prepares their BC7 with texconv. The cover encoder below is opaque.
    for (name, width, height) in [("ambient", WIDTH, BACK_HEIGHT), ("symbols", WIDTH, SYMBOL_HEIGHT)] {
        let input = std::fs::read(root.join(format!("{name}.png"))).map_err(|e| e.to_string())?;
        let rgba = crate::covers::decode_to_rgba(&input, width, height).map_err(|e| e.to_string())?;
        let blocks = crate::bc7::encode(&rgba, width as usize, height as usize);
        let output = Cache::sized(root.join(name), (width * height) as usize);
        output.put(KEY, &blocks).map_err(|e| e.to_string())?;
        println!("{name}: {} bytes BC7", blocks.len());
    }
    let data = std::fs::read(root.join("brand.png")).map_err(|e|e.to_string())?;
    let rgba = crate::covers::decode_to_rgba(&data,128,128).map_err(|e|e.to_string())?;
    Cache::sized(root.join("brand"),128*128).put(KEY,&crate::bc7::encode(&rgba,128,128)).map_err(|e|e.to_string())?;
    // A abertura: o metal, a luz do filamento e a ordem em que ele acende.
    let boot = Cache::sized(root.join("boot"), (BOOT_W * BOOT_H) as usize);
    for key in BOOT_KEYS {
        let data = std::fs::read(root.join(format!("{key}.png"))).map_err(|e| e.to_string())?;
        let rgba = crate::covers::decode_to_rgba(&data, BOOT_W, BOOT_H).map_err(|e| e.to_string())?;
        boot.put(key, &crate::bc7::encode(&rgba, BOOT_W as usize, BOOT_H as usize)).map_err(|e| e.to_string())?;
    }
    Ok(())
}
