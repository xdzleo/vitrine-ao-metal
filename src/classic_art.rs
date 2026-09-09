//! Installed Classics artwork. Metadata reads happen during discovery, image work
//! in the sources worker. Neither network nor image decoding enters the frame loop.
//! Format offsets were checked against Xenia's xex2_info.h/stfs_xbox.h and
//! disc_image_device.cc; see docs/CLASSICS-ART.md. No fuzzy cross-platform search.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PREFIX: &str = "vitrine-classic-art:v1:";
const MAX_IMAGE: usize = 8 * 1024 * 1024;
const UNITY: &str = "https://xboxunity.net/Resources/Lib";

#[derive(Debug, Serialize, Deserialize)]
enum Artwork {
    Local {
        path: PathBuf,
        bytes: u64,
        modified: u128,
    },
    Xbox360(u32),
}

pub fn is_key(key: &str) -> bool {
    key.starts_with(PREFIX)
}

fn encode(art: &Artwork) -> String {
    format!(
        "{PREFIX}{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(art).unwrap_or_default())
    )
}

fn decode(key: &str) -> Option<Artwork> {
    if key.len() > 32768 {
        return None;
    }
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(key.strip_prefix(PREFIX)?).ok()?).ok()
}

fn local(path: &Path) -> Option<Artwork> {
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_IMAGE as u64 {
        return None;
    }
    Some(Artwork::Local {
        path: path.canonicalize().ok()?,
        bytes: meta.len(),
        modified: meta
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    })
}

/// Sidecars are tied to a ROM basename. Generic cover.jpg is only used beside
/// default.xex / PS3_GAME, never for all ROMs in a shared folder.
pub fn key(game: &crate::emulators::Game) -> String {
    use crate::emulators::System;
    if !game.rom.is_file() {
        return String::new();
    }
    for extension in ["cover.png", "cover.jpg", "cover.jpeg", "png", "jpg", "jpeg"] {
        if let Some(art) = local(&game.rom.with_extension(extension)) {
            return encode(&art);
        }
    }
    let parent = game.rom.parent().unwrap_or(Path::new(""));
    let per_game = match game.system {
        System::Ps3
            if parent
                .file_name()
                .is_some_and(|v| v.eq_ignore_ascii_case("USRDIR")) =>
        {
            parent.parent()
        }
        System::Xbox360
            if game
                .rom
                .file_name()
                .is_some_and(|v| v.eq_ignore_ascii_case("default.xex")) =>
        {
            Some(parent)
        }
        _ => None,
    };
    if let Some(root) = per_game {
        for name in ["cover.png", "cover.jpg", "cover.jpeg"] {
            if let Some(art) = local(&root.join(name)) {
                return encode(&art);
            }
        }
        if game.system == System::Ps3 {
            if let Some(art) = local(&root.join("ICON0.PNG")) {
                return encode(&art);
            }
        }
    }
    if game.system == System::Xbox360 {
        if let Some(id) = title_id(&game.rom) {
            return encode(&Artwork::Xbox360(id));
        }
    }
    String::new()
}

fn be(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn le(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn valid_id(id: u32) -> Option<u32> {
    (id != 0 && id != u32::MAX).then_some(id)
}

fn read_at(file: &mut File, offset: u64, size: usize, limit: usize) -> Option<Vec<u8>> {
    if size > limit || offset.checked_add(size as u64)? > file.metadata().ok()?.len() {
        return None;
    }
    let mut bytes = vec![0; size];
    file.seek(SeekFrom::Start(offset)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn xex_id(file: &mut File, base: u64, length: u64) -> Option<u32> {
    if length < 24 {
        return None;
    }
    let h = read_at(file, base, 24, 24)?;
    if &h[..3] != b"XEX" || !b"21%-?0".contains(&h[3]) {
        return None;
    }
    let header_size = be(&h, 8)? as u64;
    let count = be(&h, 20)? as usize;
    if count > 4096 || header_size > length || header_size < 24 + count as u64 * 8 {
        return None;
    }
    let entries = read_at(file, base.checked_add(24)?, count * 8, 32768)?;
    for entry in entries.chunks_exact(8) {
        if be(entry, 0)? == 0x0004_0006 {
            let offset = be(entry, 4)? as u64;
            if offset < 24 + count as u64 * 8 || offset.checked_add(24)? > header_size {
                return None;
            }
            return valid_id(be(&read_at(file, base.checked_add(offset)?, 24, 24)?, 12)?);
        }
    }
    None
}

/// Root directory only, iterative and bounded: corrupt links cannot recurse,
/// loop forever, or make an ISO-sized allocation. All extents stay inside file.
fn disc_xex(root: &[u8]) -> Option<(u32, u32)> {
    let mut pending = vec![0usize];
    let mut seen = HashSet::new();
    while let Some(at) = pending.pop() {
        if !seen.insert(at) || seen.len() > 8192 {
            return None;
        }
        let node = root.get(at..at.checked_add(14)?)?;
        let name = root.get(at + 14..at + 14 + node[13] as usize)?;
        if node[12] & 0x10 == 0 && name.eq_ignore_ascii_case(b"default.xex") {
            return Some((le(node, 4)?, le(node, 8)?));
        }
        for field in [0, 2] {
            let ordinal = u16::from_le_bytes([node[field], node[field + 1]]) as usize;
            if ordinal != 0 {
                pending.push(ordinal * 4);
            }
        }
    }
    None
}

fn title_id(path: &Path) -> Option<u32> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let magic = read_at(&mut file, 0, 4, 4)?;
    if &magic[..3] == b"XEX" {
        return xex_id(&mut file, 0, size);
    }
    if matches!(magic.as_slice(), b"CON " | b"LIVE" | b"PIRS") {
        // XContentHeader 0x344 + metadata execution info 0x10 + title id 0x0c.
        if size < 0x971a {
            return None;
        }
        return valid_id(be(&read_at(&mut file, 0x360, 4, 4)?, 0)?);
    }
    // XGD2/XGD3 and extracted XDVDFS. Deliberately not original-Xbox XGD1.
    for base in [0u64, 0x0208_0000, 0x0fd9_0000] {
        let Some(desc) = read_at(&mut file, base + 0x10000, 28, 28) else {
            continue;
        };
        if &desc[..20] != b"MICROSOFT*XBOX*MEDIA" {
            continue;
        }
        let start = base.checked_add(le(&desc, 20)? as u64 * 2048)?;
        let root = read_at(&mut file, start, le(&desc, 24)? as usize, 256 * 1024)?;
        let (sector, length) = disc_xex(&root)?;
        let at = base.checked_add(sector as u64 * 2048)?;
        if at.checked_add(length as u64)? > size {
            return None;
        }
        return xex_id(&mut file, at, length as u64);
    }
    None
}

fn number(value: &serde_json::Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse::<f64>().ok())
        .filter(|v| v.is_finite())
}
fn pick_cover(data: &[u8]) -> Option<u32> {
    let value: serde_json::Value = serde_json::from_slice(data).ok()?;
    value
        .get("Covers")?
        .as_array()?
        .iter()
        .filter_map(|item| {
            let id = item
                .get("CoverID")
                .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))?;
            if id == 0 || id > u32::MAX as u64 {
                return None;
            }
            Some((
                id as u32,
                number(&item["Official"]).unwrap_or(0.0) == 1.0,
                number(&item["Rating"]).unwrap_or(0.0),
                item["UploadedDate"].as_str().unwrap_or(""),
            ))
        })
        .max_by(|a, b| {
            a.1.cmp(&b.1)
                .then(a.2.total_cmp(&b.2))
                .then(a.3.cmp(b.3))
                .then(a.0.cmp(&b.0))
        })
        .map(|row| row.0)
}

async fn bounded_get(client: &reqwest::Client, url: String, limit: usize) -> Option<Vec<u8>> {
    // Same courtesy spacing as the existing XboxUnity integration, one request
    // at a time. Timeout includes body reads; no tokens/cookies are involved.
    tokio::time::sleep(Duration::from_millis(350)).await;
    let mut response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len().checked_add(chunk.len())? > limit {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

/// Runs on the sources worker, uses the same raw BC7 cache consumed by DX12 /
/// DirectStorage. Cached items do not create HTTP requests or decode images.
pub async fn fetch<F: FnMut(usize, usize)>(
    keys: &[String],
    root: PathBuf,
    mut progress: F,
) -> usize {
    let cache = crate::covers::Cache::at(root.clone());
    let mut seen = HashSet::new();
    let pending: Vec<_> = keys
        .iter()
        .filter(|k| is_key(k) && seen.insert(k.as_str()) && cache.get(k).is_none())
        .collect();
    if pending.is_empty() { return 0; }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 3
                && attempt.url().scheme() == "https"
                && matches!(
                    attempt.url().host_str(),
                    Some("xboxunity.net" | "www.xboxunity.net")
                )
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .ok();
    let mut ready = 0;
    for key in &pending {
        let Some(art) = decode(key) else { continue };
        let miss = root.join(format!(
            "{}.unity-retry",
            crate::covers::Cache::file_name(key)
        ));
        let bytes = match art {
            Artwork::Local {
                path,
                bytes,
                modified,
            } => {
                // Revalidate the stamp: never publish newer bytes under an old key.
                let path_copy = path.clone();
                tokio::task::spawn_blocking(move || {
                    let Artwork::Local {
                        bytes: current,
                        modified: stamp,
                        ..
                    } = local(&path_copy)?
                    else {
                        return None;
                    };
                    if current != bytes || stamp != modified {
                        return None;
                    }
                    let mut out = Vec::new();
                    File::open(path_copy)
                        .ok()?
                        .take(MAX_IMAGE as u64 + 1)
                        .read_to_end(&mut out)
                        .ok()?;
                    (out.len() as u64 == bytes).then_some(out)
                })
                .await
                .ok()
                .flatten()
            }
            Artwork::Xbox360(id) => {
                if miss
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| SystemTime::now().duration_since(t).ok())
                    .is_some_and(|elapsed| elapsed < Duration::from_secs(15 * 60))
                {
                    continue;
                }
                if let Some(client) = &client {
                    if let Some(id) = bounded_get(
                        client,
                        format!("{UNITY}/CoverInfo.php?titleid={id:08X}"),
                        1024 * 1024,
                    )
                    .await
                    .and_then(|b| pick_cover(&b))
                    {
                        bounded_get(
                            client,
                            format!("{UNITY}/Cover.php?size=large&cid={id}"),
                            MAX_IMAGE,
                        )
                        .await
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        };
        let Some(bytes) = bytes else {
            if matches!(decode(key), Some(Artwork::Xbox360(_))) {
                let _ = std::fs::write(&miss, []);
            }
            continue;
        };
        let jacket = matches!(decode(key), Some(Artwork::Xbox360(_)));
        let key_owned = (*key).clone();
        let cache_root = root.clone();
        let stored = tokio::task::spawn_blocking(move || {
            let _com = crate::covers::ImageCom::new();
            let rgba = crate::covers::decode_fitted(
                &bytes,
                crate::covers::COVER_WIDTH,
                crate::covers::COVER_HEIGHT,
                jacket,
            )
            .ok()?;
            let blocks = crate::bc7::encode(
                &rgba,
                crate::covers::COVER_WIDTH as usize,
                crate::covers::COVER_HEIGHT as usize,
            );
            crate::covers::Cache::at(cache_root)
                .put(&key_owned, &blocks)
                .ok()
        })
        .await
        .ok()
        .flatten()
        .is_some();
        if stored {
            ready += 1;
            let _ = std::fs::remove_file(&miss);
            progress(ready, pending.len());
        } else if jacket {
            let _ = std::fs::write(&miss, []);
        }
    }
    ready
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulators::{Game, System};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "vitrine-classic-art-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn xex(id: u32) -> Vec<u8> {
        let mut h = vec![0; 128];
        h[..4].copy_from_slice(b"XEX2");
        h[8..12].copy_from_slice(&128u32.to_be_bytes());
        h[20..24].copy_from_slice(&1u32.to_be_bytes());
        h[24..28].copy_from_slice(&0x40006u32.to_be_bytes());
        h[28..32].copy_from_slice(&64u32.to_be_bytes());
        h[76..80].copy_from_slice(&id.to_be_bytes());
        h
    }
    fn game(path: PathBuf, system: System) -> Game {
        Game {
            name: "Test title".into(),
            rom: path,
            system,
        }
    }

    #[test]
    fn xex_execution_info_big_endian_and_bounds() {
        let t = Temp::new();
        let mut data = xex(0x4d5307e6);
        let path = t.write("default.xex", &data);
        assert_eq!(title_id(&path), Some(0x4d5307e6));
        data[28..32].copy_from_slice(&0xfffffff0u32.to_be_bytes());
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
        data = xex(0);
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
        for length in 0..128 {
            std::fs::write(&path, &xex(42)[..length]).unwrap();
            assert_eq!(title_id(&path), None);
        }
        data = xex(42);
        data[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
    }

    #[test]
    fn god_reads_title_id_from_metadata_not_directory_name() {
        let t = Temp::new();
        let mut data = vec![0; 0x971a];
        data[..4].copy_from_slice(b"LIVE");
        data[0x360..0x364].copy_from_slice(&0x4d5307e6u32.to_be_bytes());
        let path = t.write("12345678/00007000/content", &data);
        assert_eq!(title_id(&path), Some(0x4d5307e6));
        data[..4].copy_from_slice(b"FAKE");
        std::fs::write(path.clone(), &data).unwrap();
        assert_eq!(title_id(&path), None);
    }

    #[test]
    fn iso_walks_root_links_and_validates_xex_extent() {
        let t = Temp::new();
        let mut data = vec![0; 0x13000];
        data[0x10000..0x10014].copy_from_slice(b"MICROSOFT*XBOX*MEDIA");
        data[0x10014..0x10018].copy_from_slice(&34u32.to_le_bytes());
        data[0x10018..0x1001c].copy_from_slice(&128u32.to_le_bytes());
        let root = &mut data[0x11000..0x11080];
        root[2..4].copy_from_slice(&8u16.to_le_bytes());
        root[13] = 1;
        root[14] = b'a';
        root[36..40].copy_from_slice(&36u32.to_le_bytes());
        root[40..44].copy_from_slice(&128u32.to_le_bytes());
        root[45] = 11;
        root[46..57].copy_from_slice(b"default.xex");
        data[0x12000..0x12080].copy_from_slice(&xex(0x4d5307e6));
        let path = t.write("game.iso", &data);
        assert_eq!(title_id(&path), Some(0x4d5307e6));
        data[0x11028..0x1102c].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
        let mut cycle = vec![0; 64];
        cycle[2] = 8;
        cycle[34] = 8;
        assert_eq!(disc_xex(&cycle), None);
        cycle[2] = 255;
        assert_eq!(disc_xex(&cycle), None);
    }

    #[test]
    fn local_art_is_per_game_and_does_not_change_launch_identity() {
        let t = Temp::new();
        let g = game(t.write("shared/A.chd", b"fixture"), System::Ps2);
        let launch = crate::emulators::target(&g);
        t.write("shared/cover.jpg", b"not for every ROM");
        assert!(key(&g).is_empty());
        t.write("shared/A.png", b"first");
        let first = key(&g);
        assert!(is_key(&first));
        t.write("shared/A.png", b"replacement with different size");
        assert_ne!(first, key(&g));
        assert_eq!(launch, crate::emulators::target(&g));
        let other = game(t.write("shared/B.chd", b"fixture"), System::Ps2);
        assert!(key(&other).is_empty());
        std::fs::remove_file(&g.rom).unwrap();
        assert!(key(&g).is_empty());
    }

    #[test]
    fn ps3_uses_game_icon_without_parent_directory_leakage() {
        let t = Temp::new();
        let g = game(
            t.write("One/PS3_GAME/USRDIR/EBOOT.BIN", b"fixture"),
            System::Ps3,
        );
        t.write("One/PS3_GAME/ICON0.PNG", b"game icon");
        assert!(matches!(decode(&key(&g)), Some(Artwork::Local { .. })));
        let other = game(
            t.write("Two/PS3_GAME/USRDIR/EBOOT.BIN", b"fixture"),
            System::Ps3,
        );
        assert!(key(&other).is_empty());
    }

    #[test]
    fn malformed_keys_and_cover_metadata_are_rejected() {
        assert!(decode("https://example.org/x.png").is_none());
        assert!(decode(&format!("{PREFIX}{}", "A".repeat(33000))).is_none());
        assert!(pick_cover(b"{\"Covers\":[{\"CoverID\":\"../secret\"}]}").is_none());
        let data = br#"{"Covers":[{"CoverID":"1","Official":"0","Rating":"5"},
            {"CoverID":"2","Official":"1","Rating":null,"UploadedDate":"2026"},
            {"CoverID":"3","Official":"1","Rating":"4","UploadedDate":"2020"}]}"#;
        assert_eq!(pick_cover(data), Some(3));
    }

    #[test]
    fn random_directory_bytes_never_panic() {
        let mut seed = 17u32;
        for length in 0..1024 {
            let bytes: Vec<u8> = (0..length)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 24) as u8
                })
                .collect();
            let _ = disc_xex(&bytes);
            let _ = pick_cover(&bytes);
        }
    }

    #[test]
    fn worker_imports_local_image_once_and_keeps_bc7_cache() {
        let t = Temp::new();
        let g = game(t.write("Game.chd", b"fixture"), System::Ps1);
        t.write("Game.png", &crate::covers::test_bitmap(32, 32));
        let key = key(&g);
        let cache = t.0.join("cache");
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut pulses = 0;
        assert_eq!(
            rt.block_on(fetch(&[key.clone(), key.clone()], cache.clone(), |_, _| {
                pulses += 1
            })),
            1
        );
        assert_eq!(pulses, 1);
        assert_eq!(
            crate::covers::Cache::at(cache.clone())
                .get(&key)
                .unwrap()
                .len(),
            crate::covers::COVER_BYTES
        );
        assert_eq!(
            rt.block_on(fetch(&[key.clone()], cache.clone(), |_, _| panic!(
                "cached image decoded again"
            ))),
            0
        );
        assert_eq!(
            crate::covers::Cache::at(cache).get(&key).unwrap().len(),
            crate::covers::COVER_BYTES
        );
    }
}
