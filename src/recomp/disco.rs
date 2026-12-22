//! Extrair a imagem de disco da pessoa para os ports que leem os arquivos soltos: discos de
//! Xbox e Xbox 360 (XDVDFS, "XISO") e de PlayStation 2 / PSP (ISO 9660). Só leitura: a imagem
//! nunca é alterada. Os nomes são conferidos para nada cair fora da pasta de destino.
//!
//! PORTADO DO RECOMPLAUNCHER (github.com/elripalda/RecompLauncher, GPL-3.0-or-later):
//! `src-tauri/src/extract.rs`, sem a leitura de um arquivo só do topo do disco. Antes a aba
//! pedia a pasta já extraída para estes ports, e a imagem de PS2 passava pelo `tar` do Windows.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const SECTOR: u64 = 2048;
/// Nenhum disco tem tanto: uma imagem estragada (ou feita para isso) em que uma pasta aponta
/// para a de cima multiplicaria as entradas até acabar a memória.
const TETO: usize = 400_000;

fn demais() -> io::Error {
    io::Error::other("A imagem está estragada: a lista de arquivos dela não termina.")
}

struct Entry {
    path: PathBuf,
    offset: u64,
    size: u64,
    /// Os pedaços seguintes de um arquivo gravado em vários (ISO 9660, acima de 4 GB): (onde, bytes).
    mais: Vec<(u64, u64)>,
}

impl Entry {
    fn novo(path: PathBuf, offset: u64, size: u64) -> Entry {
        Entry { path, offset, size, mais: Vec::new() }
    }
    fn total(&self) -> u64 {
        self.size + self.mais.iter().map(|m| m.1).sum::<u64>()
    }
}

fn read_at(f: &mut File, at: u64, len: usize) -> io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(at))?;
    let mut b = vec![0u8; len];
    f.read_exact(&mut b)?;
    Ok(b)
}

/// A name from the disc that's safe as one part of a path.
fn safe(name: &str) -> Option<String> {
    let n = name.trim_end_matches(['.', ' ']);
    if n.is_empty() || n == "." || n == ".." || n.contains(['/', '\\', ':', '\0']) || n.chars().any(|c| (c as u32) < 32) {
        return None;
    }
    Some(n.to_string())
}

fn u32le(b: &[u8], i: usize) -> u64 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as u64
}

/// Where an Xbox or Xbox 360 image's file system starts (the game partition on 360 discs).
fn xdvdfs_base(f: &mut File) -> Option<(u64, u64, u64)> {
    for part in [0u64, 0x2080000, 0xFD90000, 0x18300000] {
        let Ok(d) = read_at(f, part + 32 * SECTOR, 28) else { continue };
        if &d[..20] == b"MICROSOFT*XBOX*MEDIA" {
            return Some((part, u32le(&d, 20), u32le(&d, 24)));
        }
    }
    None
}

fn xdvdfs_list(f: &mut File, base: u64, sector: u64, size: u64, dir: &Path, depth: u32, out: &mut Vec<Entry>) -> io::Result<()> {
    if depth > 32 || size == 0 || size > 64 << 20 {
        return Ok(());
    }
    let t = read_at(f, base + sector * SECTOR, size as usize)?;
    let mut pos = 0usize;
    while pos + 14 <= t.len() {
        if t[pos] == 0xFF && t[pos + 1] == 0xFF {
            pos = (pos / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let nl = t[pos + 13] as usize;
        if nl == 0 || pos + 14 + nl > t.len() {
            break;
        }
        let (start, len, attr) = (u32le(&t, pos + 4), u32le(&t, pos + 8), t[pos + 12]);
        let name = String::from_utf8_lossy(&t[pos + 14..pos + 14 + nl]).to_string();
        if out.len() > TETO { return Err(demais()) }
        if let Some(n) = safe(&name) {
            let p = dir.join(&n);
            if attr & 0x10 != 0 {
                xdvdfs_list(f, base, start, len, &p, depth + 1, out)?;
                out.push(Entry::novo(p, u64::MAX, 0));
            } else {
                out.push(Entry::novo(p, base + start * SECTOR, len));
            }
        }
        pos = (pos + 14 + nl + 3) & !3;
    }
    Ok(())
}

fn iso_list(f: &mut File, lba: u64, size: u64, dir: &Path, depth: u32, out: &mut Vec<Entry>) -> io::Result<()> {
    if depth > 32 || size == 0 || size > 64 << 20 {
        return Ok(());
    }
    let d = read_at(f, lba * SECTOR, size as usize)?;
    let mut i = 0usize;
    // O registro anterior disse que o arquivo continua no seguinte.
    let mut continua: Option<usize> = None;
    while i < d.len() {
        let len = d[i] as usize;
        if len == 0 {
            i = (i / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        if i + 33 > d.len() || i + len > d.len() {
            break;
        }
        let nl = d[i + 32] as usize;
        let raw = &d[i + 33..(i + 33 + nl).min(d.len())];
        let (start, sz, flags) = (u32le(&d, i + 2), u32le(&d, i + 10), d[i + 25]);
        // `first`: num registro curto de uma imagem estragada o nome chega vazio, e `raw[0]`
        // derrubava o Tungsten.
        if !(nl == 1 && matches!(raw.first(), Some(0 | 1))) {
            if out.len() > TETO { return Err(demais()) }
            let name = String::from_utf8_lossy(raw).split(';').next().unwrap_or("").to_string();
            if let Some(n) = safe(&name) {
                let p = dir.join(&n);
                if flags & 0x02 != 0 {
                    iso_list(f, start, sz, &p, depth + 1, out)?;
                    out.push(Entry::novo(p, u64::MAX, 0));
                } else {
                    /* ARQUIVO EM VÁRIOS PEDAÇOS (acima de 4 GB): cada um é um registro com o
                     * mesmo nome. Lidos como arquivos separados, o último ficava por cima dos
                     * outros e o jogo recebia só o fim. */
                    match continua.filter(|&k| out[k].path == p) {
                        Some(k) => out[k].mais.push((start * SECTOR, sz)),
                        None => { out.push(Entry::novo(p, start * SECTOR, sz)); continua = Some(out.len() - 1) }
                    }
                    if flags & 0x80 == 0 { continua = None }
                }
            }
        }
        i += len;
    }
    Ok(())
}

/// What's on the image: every file and folder, by `kind` ("xdvdfs" or "iso9660").
fn list(image: &Path, kind: &str) -> io::Result<Vec<Entry>> {
    let mut f = File::open(image)?;
    let mut out = vec![];
    match kind {
        "xdvdfs" => {
            let (base, sector, size) = xdvdfs_base(&mut f).ok_or_else(|| io::Error::other("Essa imagem não é de um disco de Xbox ou Xbox 360."))?;
            xdvdfs_list(&mut f, base, sector, size, Path::new(""), 0, &mut out)?;
        }
        "iso9660" => {
            let pvd = read_at(&mut f, 16 * SECTOR, 2048)?;
            if &pvd[1..6] != b"CD001" {
                return Err(io::Error::other("Essa imagem não é um disco que dá para extrair (ISO 9660)."));
            }
            let root = &pvd[156..190];
            iso_list(&mut f, u32le(root, 2), u32le(root, 10), Path::new(""), 0, &mut out)?;
        }
        _ => return Err(io::Error::other("Não sei extrair esse tipo de imagem.")),
    }
    Ok(out)
}

/// O arquivo está na raiz da imagem? `None`: não dá para ler a imagem (compactada, crua, de
/// outro tipo), e a dúvida não é um "não".
pub fn tem(image: &Path, kind: &str, nome: &str) -> Option<bool> {
    let l = list(image, kind).ok()?;
    let quer = nome.trim_start_matches(['/', '\\']).replace('/', "\\");
    Some(l.iter().any(|e| e.path.to_string_lossy().eq_ignore_ascii_case(&quer)))
}

/// How much unpacking takes, for checking there's room first.
pub fn size(image: &Path, kind: &str) -> io::Result<u64> {
    Ok(list(image, kind)?.iter().map(Entry::total).sum())
}

/// Unpacks the image into `dest`. `progress(done, total)` is called as it goes; `stop()` true
/// ends it early (with an error). `manter`: um arquivo do mesmo tamanho que já está lá fica (a
/// pasta veio desta mesma imagem); de outra, seria misturar dois discos.
pub fn unpack(image: &Path, kind: &str, dest: &Path, manter: bool, progress: &dyn Fn(u64, u64), stop: &dyn Fn() -> bool) -> io::Result<u64> {
    let entries = list(image, kind)?;
    let total: u64 = entries.iter().map(Entry::total).sum();
    let mut f = File::open(image)?;
    std::fs::create_dir_all(dest)?;
    let mut buf = vec![0u8; 4 << 20];
    let (mut done, mut last) = (0u64, std::time::Instant::now());
    for e in entries.iter().filter(|e| e.offset == u64::MAX) {
        std::fs::create_dir_all(dest.join(&e.path))?;
    }
    for e in entries.iter().filter(|e| e.offset != u64::MAX) {
        let to = dest.join(&e.path);
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p)?;
        }
        // Already there from an earlier unpack, the same size: kept.
        if manter && std::fs::metadata(&to).map(|m| m.len() == e.total()).unwrap_or(false) {
            done += e.total();
            continue;
        }
        let mut out = io::BufWriter::new(File::create(&to)?);
        for (onde, bytes) in std::iter::once((e.offset, e.size)).chain(e.mais.iter().copied()) {
            f.seek(SeekFrom::Start(onde))?;
            let mut left = bytes;
            while left > 0 {
                if stop() {
                    return Err(io::Error::other("Parado."));
                }
                let n = left.min(buf.len() as u64) as usize;
                f.read_exact(&mut buf[..n])?;
                out.write_all(&buf[..n])?;
                left -= n as u64;
                done += n as u64;
                if last.elapsed().as_millis() >= 100 {
                    last = std::time::Instant::now();
                    progress(done, total);
                }
            }
        }
        out.flush()?;
    }
    progress(total, total);
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny Xbox disc image: default.xex and media/a.bin.
    fn xiso(path: &Path) {
        let mut img = vec![0u8; 64 * 2048];
        let vd = 32 * 2048;
        img[vd..vd + 20].copy_from_slice(b"MICROSOFT*XBOX*MEDIA");
        img[vd + 20..vd + 24].copy_from_slice(&40u32.to_le_bytes());
        img[vd + 24..vd + 28].copy_from_slice(&2048u32.to_le_bytes());
        let ent = |img: &mut Vec<u8>, at: usize, start: u32, size: u32, attr: u8, name: &str| {
            img[at..at + 4].copy_from_slice(&[0, 0, 0, 0]);
            img[at + 4..at + 8].copy_from_slice(&start.to_le_bytes());
            img[at + 8..at + 12].copy_from_slice(&size.to_le_bytes());
            img[at + 12] = attr;
            img[at + 13] = name.len() as u8;
            img[at + 14..at + 14 + name.len()].copy_from_slice(name.as_bytes());
        };
        let root = 40 * 2048;
        for b in &mut img[root..root + 2048] {
            *b = 0xFF;
        }
        ent(&mut img, root, 44, 5, 0x20, "default.xex");
        ent(&mut img, root + 28, 41, 2048, 0x10, "media");
        ent(&mut img, root + 48, 44, 1, 0x20, "..");
        let sub = 41 * 2048;
        for b in &mut img[sub..sub + 2048] {
            *b = 0xFF;
        }
        ent(&mut img, sub, 45, 3, 0x20, "a.bin");
        img[44 * 2048..44 * 2048 + 5].copy_from_slice(b"XEX2!");
        img[45 * 2048..45 * 2048 + 3].copy_from_slice(b"abc");
        std::fs::write(path, img).unwrap();
    }

    #[test]
    fn unpacks_xbox_images() {
        let d = std::env::temp_dir().join(format!("vitrine-xiso-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let img = d.join("game.iso");
        xiso(&img);
        assert_eq!(size(&img, "xdvdfs").unwrap(), 8);
        let out = d.join("out");
        unpack(&img, "xdvdfs", &out, true, &|_, _| {}, &|| false).unwrap();
        assert_eq!(std::fs::read(out.join("default.xex")).unwrap(), b"XEX2!");
        assert_eq!(std::fs::read(out.join("media/a.bin")).unwrap(), b"abc");
        assert!(!d.join("out/..").join("x").exists());
        assert!(unpack(&img, "iso9660", &out, true, &|_, _| {}, &|| false).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unpacks_iso9660() {
        let d = std::env::temp_dir().join(format!("vitrine-iso-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut img = vec![0u8; 24 * 2048];
        let pvd = 16 * 2048;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        let rec = |img: &mut Vec<u8>, at: usize, lba: u32, size: u32, flags: u8, name: &[u8]| -> usize {
            let len = 33 + name.len() + (name.len() + 1) % 2;
            img[at] = len as u8;
            img[at + 2..at + 6].copy_from_slice(&lba.to_le_bytes());
            img[at + 10..at + 14].copy_from_slice(&size.to_le_bytes());
            img[at + 25] = flags;
            img[at + 32] = name.len() as u8;
            img[at + 33..at + 33 + name.len()].copy_from_slice(name);
            len
        };
        rec(&mut img, pvd + 156, 18, 2048, 2, &[0]);
        let mut at = 18 * 2048;
        at += rec(&mut img, at, 18, 2048, 2, &[0]);
        at += rec(&mut img, at, 18, 2048, 2, &[1]);
        at += rec(&mut img, at, 20, 4, 0, b"SYSTEM.CNF;1");
        rec(&mut img, at, 19, 2048, 2, b"DATA");
        rec(&mut img, 19 * 2048, 21, 2, 0, b"X.BIN;1");
        img[20 * 2048..20 * 2048 + 4].copy_from_slice(b"BOOT");
        img[21 * 2048..21 * 2048 + 2].copy_from_slice(b"ok");
        let iso = d.join("ps2.iso");
        std::fs::write(&iso, img).unwrap();
        let out = d.join("out");
        unpack(&iso, "iso9660", &out, true, &|_, _| {}, &|| false).unwrap();
        assert_eq!(std::fs::read(out.join("SYSTEM.CNF")).unwrap(), b"BOOT");
        assert_eq!(std::fs::read(out.join("DATA/X.BIN")).unwrap(), b"ok");
        assert_eq!((tem(&iso, "iso9660", "system.cnf"), tem(&iso, "iso9660", "SCUS_971.01"), tem(&iso, "xdvdfs", "x")), (Some(true), Some(false), None));

        // O mesmo tamanho, outro conteúdo: de outra imagem, tudo é escrito de novo.
        std::fs::write(out.join("SYSTEM.CNF"), b"velh").unwrap();
        unpack(&iso, "iso9660", &out, true, &|_, _| {}, &|| false).unwrap();
        assert_eq!(std::fs::read(out.join("SYSTEM.CNF")).unwrap(), b"velh");
        unpack(&iso, "iso9660", &out, false, &|_, _| {}, &|| false).unwrap();
        assert_eq!(std::fs::read(out.join("SYSTEM.CNF")).unwrap(), b"BOOT");

        // Um arquivo em dois pedaços (como os de mais de 4 GB) sai um só, na ordem.
        let mut img = std::fs::read(&iso).unwrap();
        let rec = |img: &mut Vec<u8>, at: usize, lba: u32, size: u32, flags: u8, name: &[u8]| -> usize {
            let len = 33 + name.len() + (name.len() + 1) % 2;
            img[at] = len as u8;
            img[at + 2..at + 6].copy_from_slice(&lba.to_le_bytes());
            img[at + 10..at + 14].copy_from_slice(&size.to_le_bytes());
            img[at + 25] = flags;
            img[at + 32] = name.len() as u8;
            img[at + 33..at + 33 + name.len()].copy_from_slice(name);
            len
        };
        let n = rec(&mut img, 19 * 2048, 20, 4, 0x80, b"G.BIN;1");
        rec(&mut img, 19 * 2048 + n, 21, 2, 0, b"G.BIN;1");
        std::fs::write(&iso, img).unwrap();
        assert_eq!(size(&iso, "iso9660").unwrap(), 10);
        unpack(&iso, "iso9660", &out, false, &|_, _| {}, &|| false).unwrap();
        assert_eq!(std::fs::read(out.join("DATA/G.BIN")).unwrap(), b"BOOTok");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Imagem estragada: um registro que acaba bem no fim da pasta, com nome de um byte que
    /// não está lá. Antes `raw[0]` derrubava o Tungsten (panic = abort).
    #[test]
    fn imagem_estragada_nao_derruba() {
        let d = std::env::temp_dir().join(format!("vitrine-iso-ruim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut img = vec![0u8; 20 * 2048];
        let pvd = 16 * 2048;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        img[pvd + 156 + 2..pvd + 156 + 6].copy_from_slice(&18u32.to_le_bytes());
        img[pvd + 156 + 10..pvd + 156 + 14].copy_from_slice(&33u32.to_le_bytes());
        img[18 * 2048] = 33;
        img[18 * 2048 + 32] = 1;
        let iso = d.join("ruim.iso");
        std::fs::write(&iso, img).unwrap();
        assert_eq!(size(&iso, "iso9660").unwrap(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
