//! Os troféus do PS3 (RPCS3) e as conquistas do Xbox 360 (Xenia): os dois emuladores as
//! guardam num arquivo do jogo, e é esse arquivo que o Tungsten lê enquanto se joga.
//!
//! - RPCS3: `dev_hdd0/home/<usuário>/trophy/<jogo>/TROPUSR.DAT` diz quais foram ganhos; ao
//!   lado, `TROPCONF.SFM` (XML) tem nome e descrição e `TROP005.PNG`, o ícone.
//! - Xenia: `content/<perfil>/FFFE07D1/00010000/<perfil>/<jogo>.gpd`, um XDBF com tudo
//!   dentro, gravado na hora em que a conquista sai.
//!
//! Nada daqui vai para a Steam nem para o Xbox: é só o aviso na tela.
use crate::achievement_watch::Earned;
use crate::emulators::System;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Uma imagem deste PC no lugar de um endereço. Só vale dentro da pasta do Tungsten
/// (ver `do_disco`): os endereços também vêm de listas de terceiros.
const PREFIXO: &str = "arquivo:";

/// `None`: não é uma imagem do disco. `Some(None)`: é, mas não pode ou não deu para ler.
pub fn do_disco(url: &str) -> Option<Option<Vec<u8>>> {
    let caminho = Path::new(url.strip_prefix(PREFIXO)?);
    let dentro = caminho.starts_with(crate::emulators::directory())
        && !caminho.components().any(|c| matches!(c, std::path::Component::ParentDir));
    let cabe = || caminho.metadata().is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024);
    Some((dentro && cabe()).then(|| std::fs::read(caminho).ok()).flatten())
}

fn pastas(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())
}

/// A pasta Documentos de verdade (a que o Windows diz, também quando o OneDrive a levou),
/// a mesma que o Xenia, o PCSX2 e o DuckStation usam.
pub(crate) fn documentos() -> Option<PathBuf> {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
    let conhecida = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok().and_then(|p| {
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0.cast()));
            s
        })
    };
    conhecida
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Documents")))
}

/// Onde o Xenia guarda os perfis: ao lado do executável no modo portátil (`portable.txt`, o
/// que o Tungsten instala); sem ele, em Documentos\Xenia, que é onde fica o Xenia que a pessoa
/// instalou por conta própria (e que o Tungsten não muda). Antes só a pasta do executável era
/// olhada, e esse Xenia nunca dava aviso nem lista de conquistas.
pub(crate) fn raiz_xenia(dir: &Path) -> PathBuf {
    if dir.join("portable.txt").is_file() {
        return dir.to_path_buf();
    }
    documentos().map(|d| d.join("Xenia")).filter(|p| p.is_dir()).unwrap_or_else(|| dir.to_path_buf())
}

/// O `dev_hdd0` do RPCS3: ao lado do executável, a não ser que o `config/vfs.yml` diga outro
/// lugar. MUITA GENTE O MUDA DE DISCO (os jogos instalados moram nele), e os troféus iam junto:
/// a pasta ao lado do executável ficava vazia, sem aviso e sem lista.
pub(crate) fn dev_hdd0(dir: &Path) -> PathBuf {
    let padrao = dir.join("dev_hdd0");
    let Some(texto) = ["config/vfs.yml", "vfs.yml"].iter().find_map(|n| std::fs::read_to_string(dir.join(n)).ok()) else {
        return padrao;
    };
    let valor = |chave: &str| {
        texto.lines().find_map(|l| {
            let v = l.trim().strip_prefix(chave)?.trim_start().strip_prefix(':')?;
            Some(v.trim().trim_matches(['"', '\'']).to_string())
        })
    };
    // `$(EmulatorDir)` vazio é a pasta do executável; com barra no fim, como o RPCS3 a usa.
    let mut emulador = valor("$(EmulatorDir)").filter(|v| !v.is_empty()).unwrap_or_else(|| dir.display().to_string());
    if !emulador.ends_with(['/', '\\']) {
        emulador.push('/');
    }
    match valor("/dev_hdd0/").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v.replace("$(EmulatorDir)", &emulador)),
        None => PathBuf::from(emulador).join("dev_hdd0"),
    }
}

/// Os arquivos de conquista de todos os jogos deste emulador.
pub fn arquivos(system: System, dir: &Path) -> Vec<PathBuf> {
    match system {
        System::Ps3 => pastas(&dev_hdd0(dir).join("home"))
            .flat_map(|usuario| pastas(&usuario.join("trophy")).collect::<Vec<_>>())
            .map(|jogo| jogo.join("TROPUSR.DAT"))
            .filter(|p| p.is_file())
            .collect(),
        System::Xbox360 => pastas(&raiz_xenia(dir).join("content"))
            .flat_map(|perfil| {
                let x = perfil.file_name().unwrap_or_default().to_os_string();
                std::fs::read_dir(perfil.join("FFFE07D1/00010000").join(x)).into_iter().flatten().flatten().map(|e| e.path())
            })
            // `FFFE07D1.gpd` é o do painel: lista jogos, não conquistas.
            .filter(|p| {
                p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gpd"))
                    && !p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("FFFE07D1"))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// As já ganhas num arquivo. `None`: não deu para ler (no meio da gravação, por exemplo).
pub fn ganhas(system: System, arquivo: &Path) -> Option<HashSet<String>> {
    let dados = crate::update_store::read_bounded(arquivo, 32 * 1024 * 1024).ok()?;
    match system {
        System::Ps3 => trofeus(&dados),
        System::Xbox360 => Some(gpd(&dados)?.into_iter().filter(|c| c.ganha).map(|c| c.id.to_string()).collect()),
        _ => None,
    }
}

fn u32_em(d: &[u8], em: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(em..em.checked_add(4)?)?.try_into().ok()?))
}
fn u64_em(d: &[u8], em: usize) -> Option<u64> {
    Some(u64::from_be_bytes(d.get(em..em.checked_add(8)?)?.try_into().ok()?))
}

/* ------------------------------------------------------------- RPCS3 */

/// `TROPUSR.DAT`: cabeçalho de 48 bytes, tabelas de 32, e na tabela 6 uma linha de 0x70
/// bytes por troféu, com o número e o estado (0 trancado).
fn trofeus(d: &[u8]) -> Option<HashSet<String>> {
    if u32_em(d, 0)? != 0x818F_54AD {
        return None;
    }
    let mut out = HashSet::new();
    let mut achou = false;
    for t in 0..u32_em(d, 8)?.min(32) as usize {
        let em = 48 + t * 32;
        if u32_em(d, em)? != 6 {
            continue;
        }
        achou = true;
        let quantos = u32_em(d, em + 12)?.min(4096) as usize;
        let inicio = usize::try_from(u64_em(d, em + 16)?).ok()?;
        for n in 0..quantos {
            let linha = inicio.checked_add(n * 0x70)?;
            if u32_em(d, linha + 20)? != 0 {
                out.insert(u32_em(d, linha + 16)?.to_string());
            }
        }
    }
    achou.then_some(out)
}

/// O texto entre `<nome>` e `</nome>`, com as entidades do XML desfeitas.
fn campo(xml: &str, nome: &str) -> String {
    let abre = format!("<{nome}>");
    let Some(em) = xml.find(&abre) else { return String::new() };
    let texto = xml[em + abre.len()..].split("</").next().unwrap_or_default();
    texto
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

fn trofeu(arquivo: &Path, id: &str) -> Option<Earned> {
    let pasta = arquivo.parent()?;
    let numero: u32 = id.parse().ok()?;
    let xml = crate::update_store::read_bounded(&pasta.join("TROPCONF.SFM"), 4 * 1024 * 1024).ok()?;
    let xml = String::from_utf8_lossy(&xml).into_owned();
    let (titulo, detalhe, tipo) = xml
        .split("<trophy ")
        .skip(1)
        .find(|t| {
            let n = t.split_once("id=\"").and_then(|(_, r)| r.split('"').next());
            n.and_then(|n| n.trim().parse::<u32>().ok()) == Some(numero)
        })
        .map(|t| {
            let tipo = t.split_once("ttype=\"").and_then(|(_, r)| r.chars().next());
            (campo(t, "name"), campo(t, "detail"), tipo)
        })?;
    let metal = match tipo {
        Some('P') => "Platina",
        Some('G') => "Ouro",
        Some('S') => "Prata",
        Some('B') => "Bronze",
        _ => "",
    };
    let icone = pasta.join(format!("TROP{numero:03}.PNG"));
    Some(Earned {
        key: format!("ps3:{}:{id}", pasta.file_name()?.to_string_lossy()),
        title: titulo,
        description: [metal, detalhe.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
        icon_url: if icone.is_file() { format!("{PREFIXO}{}", icone.display()) } else { String::new() },
        xbox_title: None,
        xbox_account: String::new(),
        xbox_confirmed: false,
        gamerscore: 0,
    })
}

/* ------------------------------------------------------------- Xenia */

struct Conquista {
    id: u32,
    imagem: u32,
    pontos: u32,
    ganha: bool,
    /// O jogo pede para mostrá-la mesmo trancada (as sem isto são as secretas).
    mostra: bool,
    titulo: String,
    descricao: String,
}

/// As entradas de uma seção do XDBF: cabeçalho de 24 bytes, a tabela (18 por entrada), a
/// tabela dos livres (8 cada) e os dados.
fn xdbf(d: &[u8], secao: u16) -> Option<Vec<(u64, &[u8])>> {
    if d.get(..4)? != b"XDBF" {
        return None;
    }
    let (tabela, usadas, livres) = (u32_em(d, 8)? as usize, u32_em(d, 12)? as usize, u32_em(d, 16)? as usize);
    let base = 24usize.checked_add(tabela.checked_mul(18)?)?.checked_add(livres.checked_mul(8)?)?;
    let mut out = Vec::new();
    for n in 0..usadas.min(tabela) {
        let em = 24 + n * 18;
        if u16::from_be_bytes(d.get(em..em + 2)?.try_into().ok()?) != secao {
            continue;
        }
        let inicio = base.checked_add(u32_em(d, em + 10)? as usize)?;
        let dados = d.get(inicio..inicio.checked_add(u32_em(d, em + 14)? as usize)?)?;
        out.push((u64_em(d, em + 2)?, dados));
    }
    Some(out)
}

fn gpd(d: &[u8]) -> Option<Vec<Conquista>> {
    let mut out = Vec::new();
    for (chave, e) in xdbf(d, 1)? {
        // As listas de sincronia usam a mesma seção, com números fora da faixa.
        if chave > u32::MAX as u64 || u32_em(e, 0) != Some(0x1C) || e.len() < 0x1C {
            continue;
        }
        let textos: Vec<u16> = e[0x1C..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        let mut partes = textos.split(|&c| c == 0).map(|t| String::from_utf16_lossy(t).trim().to_string());
        out.push(Conquista {
            id: u32_em(e, 4)?,
            imagem: u32_em(e, 8)?,
            pontos: u32_em(e, 12)?,
            ganha: u32_em(e, 16)? & 0x2_0000 != 0,
            mostra: u32_em(e, 16)? & 0x8 != 0,
            titulo: partes.next().unwrap_or_default(),
            descricao: partes.next().unwrap_or_default(),
        });
    }
    Some(out)
}

fn do_xbox360(arquivo: &Path, id: &str) -> Option<Earned> {
    let dados = crate::update_store::read_bounded(arquivo, 32 * 1024 * 1024).ok()?;
    let c = gpd(&dados)?.into_iter().find(|c| c.id.to_string() == id)?;
    let jogo = arquivo.file_stem()?.to_string_lossy().into_owned();
    let icone = xdbf(&dados, 2)
        .unwrap_or_default()
        .into_iter()
        .find(|(n, _)| *n == c.imagem as u64)
        .and_then(|(_, png)| {
            let pasta = crate::emulators::directory().join("conquistas-dados").join("x360");
            std::fs::create_dir_all(&pasta).ok()?;
            let destino = pasta.join(format!("{jogo}-{}.png", c.imagem));
            std::fs::write(&destino, png).ok()?;
            Some(format!("{PREFIXO}{}", destino.display()))
        });
    Some(Earned {
        key: format!("x360:{jogo}:{id}"),
        title: c.titulo,
        description: c.descricao,
        icon_url: icone.unwrap_or_default(),
        xbox_title: None,
        xbox_account: String::new(),
        xbox_confirmed: false,
        gamerscore: c.pontos,
    })
}

/* ------------------------------------------------------------- a ficha */

/// A lista de um jogo que já abriu no emulador, com as ganhas na frente.
pub fn da_ficha(system: System, nomes: &[String]) -> Option<Vec<crate::layout::AchievementRow>> {
    let config = crate::emulators::Config::load();
    let dir = config.setups.iter().find(|s| s.system == system)?.executable.parent()?.to_path_buf();
    lista(system, &dir, nomes)
}

fn lista(system: System, dir: &Path, nomes: &[String]) -> Option<Vec<crate::layout::AchievementRow>> {
    let achados = arquivos(system, dir);
    let titulo = |p: &Path| match system {
        System::Ps3 => {
            let xml = crate::update_store::read_bounded(&p.parent()?.join("TROPCONF.SFM"), 4 * 1024 * 1024).ok()?;
            Some(campo(&String::from_utf8_lossy(&xml), "title-name"))
        }
        _ => {
            let d = crate::update_store::read_bounded(p, 32 * 1024 * 1024).ok()?;
            // Seção 5 (textos), o de número 0x8000 é o nome do jogo.
            let nome = xdbf(&d, 5)?.into_iter().find(|(n, _)| *n == 0x8000)?.1;
            let t: Vec<u16> = nome.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            Some(String::from_utf16_lossy(&t))
        }
    };
    let indice = achados.iter().enumerate().filter_map(|(n, p)| Some((n as u32, titulo(p)?))).collect();
    let arquivo = &achados[crate::conquistas_retro::achar(&indice, nomes)? as usize];
    let ja = ganhas(system, arquivo)?;
    // O número de cada uma, e se é secreta.
    let todas: Vec<(String, bool)> = match system {
        System::Ps3 => {
            let xml = crate::update_store::read_bounded(&arquivo.with_file_name("TROPCONF.SFM"), 4 * 1024 * 1024).ok()?;
            String::from_utf8_lossy(&xml)
                .split("<trophy ")
                .skip(1)
                .filter_map(|t| {
                    let n = t.split_once("id=\"")?.1.split('"').next()?.trim().parse::<u32>().ok()?;
                    let atributos = t.split('>').next().unwrap_or_default();
                    Some((n.to_string(), atributos.contains("hidden=\"yes\"")))
                })
                .collect()
        }
        _ => {
            let todas = gpd(&crate::update_store::read_bounded(arquivo, 32 * 1024 * 1024).ok()?)?;
            // Nenhuma com a marca: o arquivo não a traz, e não é o jogo inteiro que é secreto.
            let marca = todas.iter().any(|c| c.mostra);
            todas.iter().map(|c| (c.id.to_string(), marca && !c.mostra)).collect()
        }
    };
    let mut out: Vec<crate::layout::AchievementRow> = todas
        .iter()
        .map(|(id, secreta)| {
            let e = aviso(system, arquivo, id);
            crate::layout::AchievementRow {
                name: e.title,
                description: e.description,
                unlocked: ja.contains(id),
                secret: *secreta && !ja.contains(id),
                gamerscore: e.gamerscore,
                icon_url: e.icon_url,
                icon: -1,
                ..Default::default()
            }
        })
        .collect();
    out.sort_by_key(|l| !l.unlocked);
    Some(out)
}

/// O aviso de uma conquista que acabou de aparecer no arquivo.
pub fn aviso(system: System, arquivo: &Path, id: &str) -> Earned {
    let achado = if system == System::Ps3 { trofeu(arquivo, id) } else { do_xbox360(arquivo, id) };
    achado.filter(|e| !e.title.is_empty()).unwrap_or_else(|| Earned {
        key: format!("emu:{}:{id}", arquivo.display()),
        title: if system == System::Ps3 { "Troféu conquistado" } else { "Conquista desbloqueada" }.into(),
        description: String::new(),
        icon_url: String::new(),
        xbox_title: None,
        xbox_account: String::new(),
        xbox_confirmed: false,
        gamerscore: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tropusr(estados: &[(u32, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; 48 + 64];
        d[..4].copy_from_slice(&0x818F_54ADu32.to_be_bytes());
        d[8..12].copy_from_slice(&2u32.to_be_bytes());
        for (t, tipo) in [(0usize, 4u32), (1, 6)] {
            let em = 48 + t * 32;
            let quantos = if tipo == 6 { estados.len() as u32 } else { 0 };
            d[em..em + 4].copy_from_slice(&tipo.to_be_bytes());
            d[em + 12..em + 16].copy_from_slice(&quantos.to_be_bytes());
            d[em + 16..em + 24].copy_from_slice(&112u64.to_be_bytes());
        }
        for (id, estado) in estados {
            let mut l = vec![0u8; 0x70];
            l[..4].copy_from_slice(&6u32.to_be_bytes());
            l[16..20].copy_from_slice(&id.to_be_bytes());
            l[20..24].copy_from_slice(&estado.to_be_bytes());
            d.extend(l);
        }
        d
    }

    #[test]
    fn trofeu_do_ps3_com_nome_metal_e_icone() {
        let dir = std::env::temp_dir().join(format!("vitrine-ps3trof-{}", std::process::id()));
        let jogo = dir.join("dev_hdd0/home/00000001/trophy/NPWR00001_00");
        std::fs::create_dir_all(&jogo).unwrap();
        std::fs::write(jogo.join("TROPUSR.DAT"), tropusr(&[(0, 0), (1, 1), (12, 1)])).unwrap();
        let xml = r#"<trophyconf><title-name>Jogo Um</title-name><trophy id="000" hidden="no" ttype="P" pid="-01"><name>Tudo</name><detail>x</detail></trophy><trophy id="012" hidden="no" ttype="S" pid="000"><name>Luz &amp; Sombra</name><detail>Derrote o chefe</detail></trophy></trophyconf>"#;
        std::fs::write(jogo.join("TROPCONF.SFM"), xml).unwrap();
        let achados = arquivos(System::Ps3, &dir);
        assert_eq!(achados.len(), 1);
        assert_eq!(ganhas(System::Ps3, &achados[0]).unwrap(), HashSet::from(["1".to_string(), "12".to_string()]));
        let l = lista(System::Ps3, &dir, &["Jogo Um".into()]).unwrap();
        assert_eq!(l.iter().map(|l| (l.name.as_str(), l.unlocked)).collect::<Vec<_>>(), [("Luz & Sombra", true), ("Tudo", false)]);
        assert!(l.iter().all(|l| !l.secret));
        std::fs::write(jogo.join("TROPCONF.SFM"), xml.replace("hidden=\"no\"", "hidden=\"yes\"")).unwrap();
        let l = lista(System::Ps3, &dir, &["Jogo Um".into()]).unwrap();
        assert_eq!(l.iter().map(|l| (l.unlocked, l.secret)).collect::<Vec<_>>(), [(true, false), (false, true)], "a ganha não se esconde");
        std::fs::write(jogo.join("TROPCONF.SFM"), xml).unwrap();
        assert!(lista(System::Ps3, &dir, &["Outro".into()]).is_none());
        let a = aviso(System::Ps3, &achados[0], "12");
        assert_eq!((a.title.as_str(), a.description.as_str()), ("Luz & Sombra", "Prata · Derrote o chefe"));
        // Sem nome na lista, ainda avisa.
        assert_eq!(aviso(System::Ps3, &achados[0], "99").title, "Troféu conquistado");
        // Cortado no meio da gravação não vira "nenhum troféu".
        let inteiro = tropusr(&[(0, 1), (1, 1)]);
        assert_eq!(trofeus(&inteiro).map(|t| t.len()), Some(2));
        assert_eq!(trofeus(&inteiro[..130]), None);
        assert_eq!(trofeus(b""), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn conquista_do_xbox360_sai_do_gpd() {
        let conquista = |id: u32, flags: u32, titulo: &str, texto: &str| {
            let mut e = Vec::new();
            for v in [0x1Cu32, id, 7, 25, flags, 0, 0] {
                e.extend(v.to_be_bytes());
            }
            for t in [titulo, texto, "trancada"] {
                e.extend(t.encode_utf16().chain([0]).flat_map(u16::to_be_bytes));
            }
            e
        };
        let entradas = [
            (1u16, 5u64, conquista(5, 0x20000, "Começo", "Passe da fase 1")),
            (1, 6, conquista(6, 0, "Fim", "Zere")),
            (1, 0x1_0000_0000, vec![0; 16]),
            (3, 5, vec![1; 40]),
        ];
        let mut d = b"XDBF".to_vec();
        for v in [0x10000u32, 8, entradas.len() as u32, 2, 1] {
            d.extend(v.to_be_bytes());
        }
        let (mut tabela, mut dados) = (Vec::<u8>::new(), Vec::<u8>::new());
        for (secao, id, e) in &entradas {
            tabela.extend(secao.to_be_bytes());
            tabela.extend(id.to_be_bytes());
            tabela.extend((dados.len() as u32).to_be_bytes());
            tabela.extend((e.len() as u32).to_be_bytes());
            dados.extend(e);
        }
        tabela.resize(8 * 18 + 2 * 8, 0);
        d.extend(tabela);
        d.extend(dados);
        let lista = gpd(&d).unwrap();
        assert_eq!(lista.len(), 2);
        assert_eq!((lista[0].titulo.as_str(), lista[0].descricao.as_str()), ("Começo", "Passe da fase 1"));
        assert_eq!((lista[0].pontos, lista[0].ganha, lista[1].ganha), (25, true, false));
        assert!(gpd(&d[..60]).is_none() && gpd(b"lixo").is_none());
    }

    /// O `dev_hdd0` que a pessoa levou para outro disco, pelo `config/vfs.yml` do RPCS3.
    #[test]
    fn o_dev_hdd0_do_rpcs3_pode_estar_em_outro_disco() {
        let dir = std::env::temp_dir().join(format!("vitrine-rpcs3-vfs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).unwrap();
        assert_eq!(dev_hdd0(&dir), dir.join("dev_hdd0"), "sem vfs.yml");
        let vfs = |t: &str| std::fs::write(dir.join("config/vfs.yml"), t).unwrap();
        vfs("$(EmulatorDir): \"\"\n/dev_hdd0/: $(EmulatorDir)dev_hdd0/\n/dev_hdd1/: $(EmulatorDir)dev_hdd1/\n");
        assert_eq!(dev_hdd0(&dir), PathBuf::from(format!("{}/dev_hdd0/", dir.display())), "o padrão escrito por extenso");
        vfs("$(EmulatorDir): \"\"\n/dev_hdd0/: D:/PS3/dev_hdd0/\n");
        assert_eq!(dev_hdd0(&dir), PathBuf::from("D:/PS3/dev_hdd0/"));
        vfs("$(EmulatorDir): E:/RPCS3/\n/dev_hdd0/: $(EmulatorDir)hdd/\n");
        assert_eq!(dev_hdd0(&dir), PathBuf::from("E:/RPCS3/hdd/"));
        vfs("/dev_hdd0: x\n/dev_hdd0/: \"\"\n");
        assert_eq!(dev_hdd0(&dir), PathBuf::from(format!("{}/", dir.display())).join("dev_hdd0"), "vazio é o padrão");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// O Xenia portátil (o do Tungsten) guarda ao lado do executável; o outro, em Documentos.
    #[test]
    fn o_xenia_portatil_guarda_ao_lado_do_executavel() {
        let dir = std::env::temp_dir().join(format!("vitrine-xenia-raiz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let docs = documentos().map(|d| d.join("Xenia")).filter(|p| p.is_dir());
        assert_eq!(raiz_xenia(&dir), docs.unwrap_or_else(|| dir.clone()), "sem portable.txt");
        std::fs::write(dir.join("portable.txt"), b"").unwrap();
        assert_eq!(raiz_xenia(&dir), dir);
        let gpd = dir.join("content/E0000ABCDEF/FFFE07D1/00010000/E0000ABCDEF");
        std::fs::create_dir_all(&gpd).unwrap();
        std::fs::write(gpd.join("4D5307E6.gpd"), b"XDBF").unwrap();
        std::fs::write(gpd.join("FFFE07D1.gpd"), b"XDBF").unwrap();
        assert_eq!(arquivos(System::Xbox360, &dir), vec![gpd.join("4D5307E6.gpd")]);
        assert!(documentos().is_some_and(|d| d.is_absolute()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn imagem_do_disco_so_da_pasta_do_tungsten() {
        assert_eq!(do_disco("https://x/y.png"), None);
        assert_eq!(do_disco("arquivo:C:\\Windows\\win.ini"), Some(None));
        assert_eq!(do_disco("arquivo:\\\\servidor\\x\\y.png"), Some(None));
        let fuga = crate::emulators::directory().join("..\\..\\x.png");
        assert_eq!(do_disco(&format!("arquivo:{}", fuga.display())), Some(None));
    }
}
