//! Baixar e configurar os emuladores sozinho, das publicações oficiais.
//!
//! DE ONDE VEM CADA UM (só o canal oficial de cada projeto, nunca um espelho):
//! - DuckStation: `stenzek/duckstation`, release `latest`, o `.zip` x64;
//! - PCSX2: `PCSX2/pcsx2`, a última estável, o `.7z` Qt de Windows;
//! - RPCS3: `RPCS3/rpcs3-binaries-win`, a última, o `.7z`;
//! - Xenia Canary: `xenia-canary/xenia-canary-releases`, a última, o `.zip`;
//! - Ryujinx: o mesmo endereço que o atualizador do próprio Ryujinx consulta;
//! - Lichii (Switch 2): `zortos293/Lichii`, a última, o `lichii-windows-x86_64.zip`.
//!
//! O QUE A VITRINE NÃO BAIXA: BIOS do PlayStation e chaves/firmware do Switch.
//! São da Sony e da Nintendo e precisam vir do console de quem joga; a tela diz
//! onde colocar. O firmware do PS3 é diferente: a Sony o distribui de graça no
//! próprio servidor de atualização, e é de lá que ele vem.
//!
//! CADA EMULADOR FICA PORTÁTIL na sua pasta (`Emuladores\<nome>`): configuração,
//! BIOS e jogos salvos ao lado do executável, sem espalhar nada pelo usuário.
//! Atualizar descompacta numa pasta à parte e só então mescla por cima, então
//! o que a pessoa configurou continua.
use crate::emulators::System;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn pasta() -> PathBuf {
    crate::emulators::directory().join("Emuladores")
}

fn http(url: &str) -> Result<Vec<u8>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("Vitrine")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?;
        let resposta = client.get(url).send().await.map_err(|e| format!("sem conexão: {e}"))?;
        if !resposta.status().is_success() {
            return Err(format!("o servidor respondeu {}", resposta.status()));
        }
        resposta.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string())
    })
}

/* --------------------------------------------------------------- versões */

/// Uma versão publicada de um emulador: o nome dela e quando saiu (ISO, "" se o canal
/// não diz). Os que publicam sempre na mesma etiqueta ("latest") são ditos pela data.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Versao {
    pub versao: String,
    pub data: String,
}

/// O que se sabe das últimas versões, guardado para a tela não esperar a rede.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Ultimas {
    /// Quando foi conferido, em segundos desde 1970.
    quando: u64,
    versoes: std::collections::BTreeMap<String, Versao>,
}

/// De quanto em quanto tempo as versões são conferidas de novo.
const VALIDADE: u64 = 6 * 3600;

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn ler<T: serde::de::DeserializeOwned + Default>(nome: &str) -> T {
    std::fs::read(pasta().join(nome)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn gravar<T: serde::Serialize>(nome: &str, v: &T) {
    let _ = std::fs::create_dir_all(pasta());
    let _ = std::fs::write(pasta().join(nome), serde_json::to_vec_pretty(v).unwrap_or_default());
}

/// As versões que o Tungsten instalou, por emulador.
fn instaladas() -> std::collections::BTreeMap<String, Versao> {
    ler("instaladas.json")
}

fn anotar_instalada(nome: &str, v: &Versao) {
    let mut i = instaladas();
    i.insert(nome.to_string(), v.clone());
    gravar("instaladas.json", &i);
    // O que acabou de ser instalado é, por definição, a última que se conhece.
    let mut u: Ultimas = ler("ultimas.json");
    u.versoes.insert(nome.to_string(), v.clone());
    gravar("ultimas.json", &u);
}

/// Já passou do prazo de conferir as versões de novo?
pub fn versoes_vencidas() -> bool {
    agora().saturating_sub(ler::<Ultimas>("ultimas.json").quando) > VALIDADE
}

/// Pergunta a cada canal oficial qual é a última versão, todos ao mesmo tempo, e guarda.
/// Fala com a rede: nunca na thread que desenha.
pub fn conferir_versoes() {
    let mut u: Ultimas = ler("ultimas.json");
    let achadas: Vec<(String, Versao)> = std::thread::scope(|s| {
        let mut fios: Vec<_> = System::STANDALONE.into_iter()
            .map(|system| s.spawn(move || publicado(system).ok().map(|(_, _, v)| (system.emulator().to_string(), v))))
            .collect();
        fios.push(s.spawn(|| retroarch_version().ok().map(|v| ("RetroArch".to_string(), Versao { versao: v, data: String::new() }))));
        fios.into_iter().filter_map(|f| f.join().ok().flatten()).collect()
    });
    // Sem rede nada chega: a data não anda, e a próxima abertura tenta de novo.
    if achadas.is_empty() {
        return;
    }
    u.versoes.extend(achadas);
    u.quando = agora();
    gravar("ultimas.json", &u);
}

/// "2026-10-18T09:30:00Z" em segundos desde 1970.
fn segundos(iso: &str) -> Option<u64> {
    let n = |a: usize, b: usize| iso.get(a..b)?.parse::<i64>().ok();
    let (ano, mes, dia) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, m, s) = (n(11, 13).unwrap_or(0), n(14, 16).unwrap_or(0), n(17, 19).unwrap_or(0));
    // Dias desde 1970 pelo calendário civil (Howard Hinnant).
    let a = if mes <= 2 { ano - 1 } else { ano };
    let era = a.div_euclid(400);
    let yoe = a - era * 400;
    let doy = (153 * (if mes > 2 { mes - 3 } else { mes + 9 }) + 2) / 5 + dia - 1;
    let dias = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    u64::try_from(dias * 86400 + h * 3600 + m * 60 + s).ok()
}

/// A versão instalada de um emulador ("" quando não foi o Tungsten que o instalou) e a
/// nova, se há uma atualização pendente.
///
/// COMO SE SABE, SEM A ANOTAÇÃO: um emulador instalado antes de o Tungsten anotar versões
/// (ou escolhido à mão) não diz qual é. Aí vale a data: se o executável chegou a este PC
/// antes de a última versão ser publicada, há uma mais nova.
pub fn atualizacao(nome: &str, exe: &Path) -> (String, Option<String>) {
    let ultimas: Ultimas = ler("ultimas.json");
    let ultima = ultimas.versoes.get(nome);
    let nossa = exe.starts_with(pasta());
    let instalada = instaladas().get(nome).filter(|_| nossa).cloned();
    match (instalada, ultima) {
        (Some(i), Some(u)) => {
            let nova = (!u.versao.is_empty() && u.versao != i.versao).then(|| u.versao.clone());
            (i.versao, nova)
        }
        (Some(i), None) => (i.versao, None),
        (None, Some(u)) => {
            let chegou = exe.metadata().ok().and_then(|m| m.created().or_else(|_| m.modified()).ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
            let nova = match (chegou, segundos(&u.data)) {
                (Some(c), Some(p)) if c < p => Some(u.versao.clone()),
                _ => None,
            };
            (String::new(), nova)
        }
        (None, None) => (String::new(), None),
    }
}

/// Endereço do pacote mais recente, um nome para o arquivo e a versão dele.
fn publicado(system: System) -> Result<(String, String, Versao), String> {
    if system == System::Switch {
        let json: serde_json::Value =
            serde_json::from_slice(&http("https://update.ryujinx.app/latest/query?os=win&arch=x64&rc=stable")?)
                .map_err(|_| "resposta inesperada do Ryujinx")?;
        let url = json["download_url"].as_str().ok_or("o Ryujinx não informou o pacote")?;
        // A versão vem no campo dela ou, na falta, no nome do pacote ("ryujinx-1.3.3-win_x64.zip").
        let versao = ["tag", "version", "tag_name"].iter().find_map(|c| json[*c].as_str()).map(str::to_string)
            .or_else(|| url.rsplit('/').next().and_then(|n| n.split('-').find(|p| p.chars().next().is_some_and(|c| c.is_ascii_digit()))).map(str::to_string))
            .unwrap_or_default();
        return Ok((url.to_string(), "ryujinx.zip".into(), Versao { versao, data: String::new() }));
    }
    let repo = match system {
        System::Ps1 => "stenzek/duckstation",
        System::Ps2 => "PCSX2/pcsx2",
        System::Ps3 => "RPCS3/rpcs3-binaries-win",
        System::Xbox360 => "xenia-canary/xenia-canary-releases",
        System::Switch2 => "zortos293/Lichii",
        _ => return Err("este console é do RetroArch".into()),
    };
    let json: serde_json::Value =
        serde_json::from_slice(&http(&format!("https://api.github.com/repos/{repo}/releases/latest"))?)
            .map_err(|_| "resposta inesperada do GitHub")?;
    let serve = |nome: &str| -> bool {
        let n = nome.to_ascii_lowercase();
        match system {
            System::Ps1 => n == "duckstation-windows-x64-release.zip",
            System::Ps2 => n.ends_with("-windows-x64-qt.7z"),
            System::Ps3 => n.ends_with(".7z") && n.contains("win64"),
            System::Xbox360 => n.starts_with("xenia_canary_windows") && n.ends_with(".zip"),
            System::Switch2 => n == "lichii-windows-x86_64.zip",
            _ => false,
        }
    };
    let etiqueta = json["tag_name"].as_str().unwrap_or_default();
    let (url, nome, data) = json["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|a| {
            let nome = a["name"].as_str()?;
            let data = a["updated_at"].as_str().or(json["published_at"].as_str()).unwrap_or_default();
            serve(nome).then(|| (a["browser_download_url"].as_str().map(str::to_string), nome.to_string(), data.to_string()))
        })
        .and_then(|(url, nome, data)| url.map(|u| (u, nome, data)))
        .ok_or_else(|| format!("a última versão do {} não tem pacote para Windows", system.emulator()))?;
    // Uma etiqueta que nunca muda ("latest", "preview") não diz a versão: a data diz.
    // Nem uma que é o código inteiro do commit ("build-a90588e7ee8d…", do RPCS3).
    let fixa = etiqueta.is_empty() || !etiqueta.chars().any(|c| c.is_ascii_digit()) || etiqueta.len() > 16;
    let versao = if fixa { data.chars().take(10).collect() } else { etiqueta.to_string() };
    Ok((url, nome, Versao { versao, data }))
}

/// Endereço do pacote mais recente e um nome para o arquivo.
fn pacote(system: System) -> Result<(String, String), String> {
    publicado(system).map(|(url, arquivo, _)| (url, arquivo))
}

/// Move o conteúdo de `de` para dentro de `para`, substituindo arquivo por
/// arquivo e mantendo o que só existe em `para` (configuração, BIOS, saves).
fn mesclar(de: &Path, para: &Path) -> Result<(), String> {
    std::fs::create_dir_all(para).map_err(|e| e.to_string())?;
    for entrada in std::fs::read_dir(de).map_err(|e| e.to_string())?.flatten() {
        let origem = entrada.path();
        let destino = para.join(entrada.file_name());
        if origem.is_dir() {
            mesclar(&origem, &destino)?;
            let _ = std::fs::remove_dir(&origem);
        } else {
            if destino.is_file() {
                std::fs::remove_file(&destino)
                    .map_err(|e| format!("{} está em uso: feche o emulador ({e})", destino.display()))?;
            }
            std::fs::rename(&origem, &destino).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// O primeiro programa (`.exe`, `.dll`) de `para` que a mescla trocaria e está aberto.
///
/// ANTES DE MEXER EM QUALQUER COISA: a mescla parava no primeiro arquivo em uso, com metade
/// da versão nova já por cima da antiga, e o emulador aberto na hora da atualização não
/// abria mais depois de fechado.
fn em_uso(de: &Path, para: &Path) -> Option<PathBuf> {
    for entrada in std::fs::read_dir(de).ok()?.flatten() {
        let (origem, destino) = (entrada.path(), para.join(entrada.file_name()));
        if origem.is_dir() {
            if let Some(p) = em_uso(&origem, &destino) {
                return Some(p);
            }
        } else if destino.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("dll"))
            && destino.is_file()
            // 32 (em uso por outro processo) e 5 (o executável aberto): nenhum outro erro conta.
            && std::fs::OpenOptions::new().write(true).open(&destino).is_err_and(|e| matches!(e.raw_os_error(), Some(32 | 5)))
            && !destino.metadata().is_ok_and(|m| m.permissions().readonly())
        {
            return Some(destino);
        }
    }
    None
}

/// O executável do sistema dentro da pasta, o mais raso primeiro.
pub fn achar_executavel(raiz: &Path, system: System) -> Option<PathBuf> {
    let mut achados = Vec::new();
    let mut fila = vec![(raiz.to_path_buf(), 0)];
    while let Some((dir, nivel)) = fila.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for entrada in entradas.flatten() {
            let p = entrada.path();
            if p.is_dir() {
                if nivel < 3 {
                    fila.push((p, nivel + 1));
                }
            } else if crate::emulators::profile(&p) == Some(system) {
                achados.push((nivel, p));
            }
        }
    }
    achados.sort();
    achados.into_iter().next().map(|(_, p)| p)
}

/// Onde a BIOS (ou as chaves) deste emulador ficam, na instalação portátil.
pub fn pasta_bios(system: System, exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    match system {
        System::Ps1 | System::Ps2 => Some(dir.join("bios")),
        System::Switch => Some(dir.join("portable").join("system")),
        System::Switch2 => Some(dir.join("user").join("keys")),
        _ => None,
    }
}

/// `None`: o sistema não precisa de nada além do emulador.
pub fn bios_pronta(system: System, exe: &Path) -> Option<bool> {
    let pasta = pasta_bios(system, exe)?;
    Some(match system {
        System::Switch | System::Switch2 => pasta.join("prod.keys").is_file(),
        _ => std::fs::read_dir(&pasta).is_ok_and(|mut e| e.any(|f| f.is_ok_and(|f| f.path().is_file()))),
    })
}

pub fn frase_bios(system: System, exe: &Path) -> String {
    let Some(pasta) = pasta_bios(system, exe) else { return String::new() };
    match (system, bios_pronta(system, exe)) {
        (_, Some(true)) => String::new(),
        (System::Switch, _) => format!(
            "Falta o prod.keys (e o firmware) do seu Switch em {}.",
            pasta.display()
        ),
        (System::Switch2, _) => format!(
            "Falta o prod.keys do seu Switch 2 em {} (o firmware entra pelo Lichii, em Tools). Os jogos ficam numa pasta chamada \"Switch 2\".",
            pasta.display()
        ),
        _ => format!("Falta a BIOS do seu {}: coloque o arquivo em {}.", system.label(), pasta.display()),
    }
}

/// Baixa, descompacta e deixa pronto. Devolve o executável.
pub fn instalar(system: System, aviso: &dyn Fn(String)) -> Result<PathBuf, String> {
    let nome = system.emulator();
    aviso(format!("Procurando a versão mais recente do {nome}…"));
    let (url, arquivo, versao) = publicado(system)?;
    let destino = pasta().join(nome);
    let novo = pasta().join(format!(".{nome}-novo"));
    let _ = std::fs::remove_dir_all(&novo);
    std::fs::create_dir_all(&novo).map_err(|e| e.to_string())?;
    let pacote = novo.join(&arquivo);
    aviso(format!("Baixando o {nome}…"));
    crate::download::baixar_uma_vez(&url, &pacote, 0).map_err(|e| format!("{nome}: {e}"))?;
    aviso(format!("Descompactando o {nome}…"));
    let fim = crate::hatch::extrair(&pacote, &novo, &Arc::new(crate::hatch::Progresso::default()));
    if fim != crate::hatch::Fim::Ok {
        let _ = std::fs::remove_dir_all(&novo);
        return Err(format!("{nome}: {}", fim.frase()));
    }
    let _ = std::fs::remove_file(&pacote);
    if let Some(p) = em_uso(&novo, &destino) {
        let _ = std::fs::remove_dir_all(&novo);
        return Err(format!("{} está em uso: feche o {nome} e tente de novo", p.display()));
    }
    mesclar(&novo, &destino)?;
    let _ = std::fs::remove_dir_all(&novo);
    let exe = achar_executavel(&destino, system)
        .ok_or_else(|| format!("o pacote do {nome} não trouxe o executável esperado"))?;
    let dir = exe.parent().unwrap_or(&destino).to_path_buf();
    // Modo portátil: cada emulador procura este marcador ao lado do executável.
    match system {
        System::Ps1 | System::Xbox360 => {
            let _ = std::fs::write(dir.join("portable.txt"), b"");
        }
        System::Ps2 => {
            let _ = std::fs::write(dir.join("portable.ini"), b"");
        }
        System::Switch => {
            let _ = std::fs::create_dir_all(dir.join("portable").join("system"));
        }
        // Lichii: a pasta `user` ao lado do executável deixa tudo portátil.
        System::Switch2 => {
            let _ = std::fs::create_dir_all(dir.join("user").join("keys"));
        }
        _ => {}
    }
    if let Some(bios) = pasta_bios(system, &exe) {
        let _ = std::fs::create_dir_all(bios);
    }
    /* ANTES DA PRIMEIRA ABERTURA, que no PS3 é a do firmware: o RPCS3 grava os padrões
     * dele nela. */
    aviso(format!("Configurando o {nome}…"));
    if let Err(e) = crate::emu_config::preparar(system, &exe) {
        aviso(format!("{nome} instalado, mas não deu para configurar: {e}"));
    }
    if system == System::Ps3 && !firmware_ps3_pronto(&exe) {
        if let Err(e) = firmware_ps3(&exe, aviso) {
            aviso(format!("RPCS3 instalado, mas o firmware não: {e}"));
        }
    }
    anotar_instalada(nome, &versao);
    Ok(exe)
}

pub fn firmware_ps3_pronto(exe: &Path) -> bool {
    exe.parent().is_some_and(|d| d.join("dev_flash").join("sys").join("external").is_dir())
}

/// O firmware oficial do PS3, do servidor de atualização da Sony.
fn firmware_ps3(exe: &Path, aviso: &dyn Fn(String)) -> Result<(), String> {
    aviso("Baixando o firmware do PS3 do servidor da Sony…".into());
    let lista = String::from_utf8_lossy(&http(
        "http://fus01.ps3.update.playstation.net/update/ps3/list/us/ps3-updatelist.txt",
    )?)
    .into_owned();
    let url = lista
        .split(';')
        .filter_map(|campo| campo.trim().strip_prefix("CDN="))
        .find(|u| u.ends_with("PS3UPDAT.PUP"))
        .ok_or("a Sony não informou o firmware")?
        .to_string();
    let pup = exe.parent().ok_or("pasta do RPCS3")?.join("PS3UPDAT.PUP");
    crate::download::baixar_uma_vez(&url, &pup, 0)?;
    aviso("Instalando o firmware no RPCS3…".into());
    use std::os::windows::process::CommandExt;
    let mut filho = std::process::Command::new(exe)
        // Sem janela nenhuma: no modo headless o RPCS3 instala sem perguntar e sai.
        .arg("--headless")
        .arg("--installfw")
        .arg(&pup)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| e.to_string())?;
    /* NUNCA ESPERAR PARA SEMPRE: uma janela de erro do RPCS3 não fecha com o
     * controle. Firmware no lugar, ele tem alguns segundos para sair sozinho;
     * passou do prazo, sai à força. */
    let inicio = std::time::Instant::now();
    let mut pronto_em: Option<std::time::Instant> = None;
    let status = loop {
        if let Ok(Some(status)) = filho.try_wait() {
            break format!("{status}");
        }
        if pronto_em.is_none() && firmware_ps3_pronto(exe) {
            pronto_em = Some(std::time::Instant::now());
        }
        let estourou = inicio.elapsed() > std::time::Duration::from_secs(600)
            || pronto_em.is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(20));
        if estourou {
            let _ = filho.kill();
            let _ = filho.wait();
            break "parado pelo Matrix".into();
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    if firmware_ps3_pronto(exe) {
        let _ = std::fs::remove_file(&pup);
        Ok(())
    } else {
        Err(format!("o RPCS3 terminou ({status}) sem instalar; abra o RPCS3 e use Arquivo → Instalar firmware com {}", pup.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Com o emulador aberto, nada é trocado: nem os arquivos que viriam antes dele.
    #[test]
    fn emulador_aberto_nao_fica_pela_metade() {
        use std::os::windows::fs::OpenOptionsExt;
        let raiz = std::env::temp_dir().join(format!("vitrine-emu-uso-{}", std::process::id()));
        let (de, para) = (raiz.join("de"), raiz.join("para"));
        for d in [&de, &para] {
            std::fs::create_dir_all(d.join("sub")).unwrap();
            std::fs::write(d.join("a.txt"), b"x").unwrap();
            std::fs::write(d.join("sub").join("emu.exe"), b"x").unwrap();
        }
        assert_eq!(em_uso(&de, &para), None);
        let aberto = std::fs::OpenOptions::new().read(true).share_mode(1).open(para.join("sub").join("emu.exe")).unwrap();
        assert_eq!(em_uso(&de, &para), Some(para.join("sub").join("emu.exe")));
        drop(aberto);
        assert_eq!(em_uso(&de, &para), None);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn a_data_iso_vira_segundos() {
        assert_eq!(segundos("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(segundos("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(segundos("2026-11-11T15:30:10Z"), Some(1_794_411_010));
        assert_eq!(segundos("2026-11-11"), Some(1_794_355_200));
        assert_eq!(segundos("latest"), None);
    }

    /// As versões de verdade, dos canais oficiais (fala com a rede).
    #[test]
    #[ignore]
    fn versoes_de_verdade() {
        conferir_versoes();
        let u: Ultimas = ler("ultimas.json");
        let config = crate::emulators::Config::load();
        for (nome, v) in &u.versoes { println!("ultima {nome}: {} ({})", v.versao, v.data) }
        for system in System::STANDALONE {
            let exe = config.setups.iter().find(|s| s.system == system).map(|s| s.executable.clone()).unwrap_or_default();
            println!("{} · {} · {:?}", system.emulator(), exe.display(), atualizacao(system.emulator(), &exe));
        }
        println!("RetroArch · {:?}", atualizacao("RetroArch", &config.retroarch));
        assert!(u.versoes.len() >= 5, "quase todos os canais responderam");
    }

    /// Baixa o Lichii de verdade (release oficial) numa pasta temporária e confere o
    /// executável e o modo portátil. `-- --ignored lichii_de_verdade`.
    #[test]
    #[ignore]
    fn lichii_de_verdade() {
        let (url, arquivo) = pacote(System::Switch2).expect("pacote");
        println!("{url}");
        assert!(url.ends_with("/lichii-windows-x86_64.zip"));
        let raiz = std::env::temp_dir().join(format!("vitrine-lichii-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let zip = raiz.join(&arquivo);
        crate::download::baixar_uma_vez(&url, &zip, 0).unwrap();
        let fim = crate::hatch::extrair(&zip, &raiz, &Arc::new(crate::hatch::Progresso::default()));
        assert!(fim == crate::hatch::Fim::Ok);
        let exe = achar_executavel(&raiz, System::Switch2).expect("lichii.exe");
        println!("{}", exe.display());
        assert!(exe.file_name().unwrap().eq_ignore_ascii_case("lichii.exe"));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O núcleo do PSP e os dados dele, do buildbot, numa pasta temporária.
    #[test]
    #[ignore = "baixa o núcleo do PSP de verdade"]
    fn nucleo_do_psp_de_verdade() {
        let raiz = std::env::temp_dir().join(format!("vitrine-psp-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let exe = raiz.join("retroarch.exe");
        std::fs::write(&exe, b"x").unwrap();
        instalar_nucleo(System::Psp, &exe, &|m| println!("{m}")).unwrap();
        assert!(crate::retro::core_path(&exe, "ppsspp").metadata().unwrap().len() > 1_000_000);
        assert!(raiz.join("system/PPSSPP/ppge_atlas.zim").is_file());
        assert!(crate::emulators::Config { setups: Vec::new(), retroarch: exe }.ready(System::Psp));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Rede de verdade: `VITRINE_RETRO_REAL=1 LOCALAPPDATA=<pasta fora da Temp>`.
    #[test]
    #[ignore = "baixa o RetroArch, os núcleos e capas reais"]
    fn retroarch_instala_acha_roms_e_capas() {
        use crate::emulators::{Config, System};
        assert!(std::env::var_os("VITRINE_RETRO_REAL").is_some());
        let exe = instalar_retroarch(&|m| eprintln!("{m}")).unwrap();
        for core in crate::retro::cores() {
            assert!(crate::retro::core_path(&exe, core).is_file(), "núcleo {core}");
        }
        let jogos = crate::emulators::downloads_root();
        let rom = |pasta: &str, nome: &str, bytes: &[u8]| {
            let d = jogos.join(pasta);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(nome), bytes).unwrap();
        };
        rom("Mario", "Super Mario Bros. (World).nes", b"NES\x1a");
        rom("SMW", "Super Mario World (USA).sfc", &[0; 512]);
        rom("SM64", "Super Mario 64 (USA).z64", &[0; 512]);
        rom("Emerald", "Pokemon - Emerald Version (USA, Europe).gba", &[0; 512]);
        let mut md = vec![0u8; 0x400];
        md[0x100..0x104].copy_from_slice(b"SEGA");
        rom("Sonic", "Sonic The Hedgehog (USA, Europe).bin", &md);
        let mut sat = vec![0u8; 0x10000];
        sat[..15].copy_from_slice(b"SEGA SEGASATURN");
        rom("Nights", "Nights into Dreams... (USA).iso", &sat);
        rom("PC", "Instalador.iso", &[0; 0x10000]);
        let config = Config { setups: Vec::new(), retroarch: exe.clone() };
        let games = crate::emulators::scan(&config);
        for g in &games {
            eprintln!("{:?}  {}", g.system, g.name);
        }
        let sistemas: Vec<System> = games.iter().map(|g| g.system).collect();
        for s in [System::Nes, System::Snes, System::N64, System::GameBoyAdvance, System::Genesis, System::Saturn] {
            assert!(sistemas.contains(&s), "faltou {s:?}");
        }
        assert_eq!(games.len(), 6, "o ISO de PC não pode entrar");
        let args = crate::emulators::arguments(System::Snes, &exe, &games[0].rom);
        assert_eq!(args[0], "-L");
        assert!(std::path::Path::new(&args[1]).is_file());
        let keys: Vec<String> = games.iter().map(crate::classic_art::key).collect();
        let cache = crate::emulators::directory().join("capas-teste");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let got = rt.block_on(crate::classic_art::fetch(&keys, cache.clone(), |a, b| eprintln!("capa {a}/{b}")));
        for (g, k) in games.iter().zip(&keys) {
            eprintln!("{:?} {} : {}", g.system, g.name, if crate::covers::Cache::at(cache.clone()).get(k).is_some() { "CAPA" } else { "sem capa" });
        }
        assert_eq!(got, games.len());
    }

    /// Rede de verdade: `VITRINE_EMU_REAL=1 LOCALAPPDATA=<pasta descartável>`.
    #[test]
    #[ignore = "baixa os emuladores oficiais; rodar à mão com LOCALAPPDATA descartável"]
    fn baixa_e_configura_cada_emulador() {
        assert!(std::env::var_os("VITRINE_EMU_REAL").is_some());
        let only = std::env::var("VITRINE_EMU_SO").unwrap_or_default();
        for system in System::STANDALONE {
            if !only.is_empty() && !format!("{system:?}").eq_ignore_ascii_case(&only) {
                continue;
            }
            let exe = instalar(system, &|m| eprintln!("{m}")).unwrap();
            eprintln!("{system:?} -> {}  {}", exe.display(), frase_bios(system, &exe));
            assert_eq!(crate::emulators::profile(&exe), Some(system));
        }
    }

    #[test]
    fn mesclar_preserva_o_que_so_existe_no_destino() {
        let base = std::env::temp_dir().join(format!("vitrine-mesclar-{}", std::process::id()));
        let (de, para) = (base.join("de"), base.join("para"));
        std::fs::create_dir_all(de.join("sub")).unwrap();
        std::fs::create_dir_all(para.join("bios")).unwrap();
        std::fs::write(de.join("emu.exe"), b"novo").unwrap();
        std::fs::write(de.join("sub/a.dll"), b"a").unwrap();
        std::fs::write(para.join("emu.exe"), b"velho").unwrap();
        std::fs::write(para.join("bios/scph.bin"), b"bios").unwrap();
        mesclar(&de, &para).unwrap();
        assert_eq!(std::fs::read(para.join("emu.exe")).unwrap(), b"novo");
        assert_eq!(std::fs::read(para.join("sub/a.dll")).unwrap(), b"a");
        assert_eq!(std::fs::read(para.join("bios/scph.bin")).unwrap(), b"bios");
        std::fs::remove_dir_all(base).unwrap();
    }
}

/* ------------------------------------------------------------------ */
/* RetroArch                                                          */
/* ------------------------------------------------------------------ */

const BUILDBOT: &str = "https://buildbot.libretro.com";

/// A versão estável mais nova listada no buildbot (`1.22.2/`).
fn retroarch_version() -> Result<String, String> {
    let page = String::from_utf8_lossy(&http(&format!("{BUILDBOT}/stable/"))?).into_owned();
    let mut best: Option<(Vec<u32>, String)> = None;
    for part in page.split(['"', '>', '<']) {
        let v = part.trim_end_matches('/');
        let nums: Option<Vec<u32>> = v.split('.').map(|n| n.parse().ok()).collect();
        if let Some(nums) = nums.filter(|n| n.len() == 3) {
            if best.as_ref().is_none_or(|(b, _)| nums > *b) {
                best = Some((nums, v.to_string()));
            }
        }
    }
    best.map(|(_, v)| v).ok_or_else(|| "o libretro não listou nenhuma versão".into())
}

/// Troca (ou acrescenta) uma linha `chave = "valor"` do retroarch.cfg.
pub(crate) fn set_cfg(cfg: &Path, key: &str, value: &str) {
    let text = std::fs::read_to_string(cfg).unwrap_or_default();
    let line = format!("{key} = \"{value}\"");
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.split('=').next().is_some_and(|k| k.trim() == key) {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        out.push(line);
    }
    let _ = std::fs::write(cfg, out.join("\n") + "\n");
}

/// RetroArch portátil em `Emuladores\RetroArch` e um núcleo por console.
pub fn instalar_retroarch(aviso: &dyn Fn(String)) -> Result<PathBuf, String> {
    aviso("Procurando a versão estável do RetroArch…".into());
    let versao = retroarch_version()?;
    let destino = pasta().join("RetroArch");
    let novo = pasta().join(".RetroArch-novo");
    let _ = std::fs::remove_dir_all(&novo);
    std::fs::create_dir_all(&novo).map_err(|e| e.to_string())?;
    let pacote = novo.join("RetroArch.7z");
    aviso(format!("Baixando o RetroArch {versao}…"));
    crate::download::baixar_uma_vez(
        &format!("{BUILDBOT}/stable/{versao}/windows/x86_64/RetroArch.7z"),
        &pacote,
        0,
    )
    .map_err(|e| format!("RetroArch: {e}"))?;
    aviso("Descompactando o RetroArch…".into());
    let fim = crate::hatch::extrair(&pacote, &novo, &Arc::new(crate::hatch::Progresso::default()));
    if fim != crate::hatch::Fim::Ok {
        let _ = std::fs::remove_dir_all(&novo);
        return Err(format!("RetroArch: {}", fim.frase()));
    }
    let _ = std::fs::remove_file(&pacote);
    mesclar(&novo, &destino)?;
    let _ = std::fs::remove_dir_all(&novo);
    let exe = crate::retro::find_retroarch(&destino).ok_or("o pacote do RetroArch não trouxe o retroarch.exe")?;
    anotar_instalada("RetroArch", &Versao { versao: versao.clone(), data: String::new() });
    let dir = exe.parent().unwrap_or(&destino).to_path_buf();
    let cores_dir = dir.join("cores");
    std::fs::create_dir_all(&cores_dir).map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(dir.join("system"));
    let cores = crate::retro::cores();
    let mut falhas = Vec::new();
    for (n, core) in cores.iter().enumerate() {
        aviso(format!("Baixando os núcleos ({}/{}): {core}…", n + 1, cores.len()));
        if let Err(e) = baixar_nucleo(core, &cores_dir) {
            falhas.push(format!("{core} ({e})"));
        }
    }
    let cfg = dir.join("retroarch.cfg");
    set_cfg(&cfg, "libretro_directory", ":\\cores");
    set_cfg(&cfg, "system_directory", ":\\system");
    /* TELA CHEIA, E SEM PAUSAR QUANDO PERDE O FOCO: é a Vitrine que fica por
     * cima ao apertar o botão do guia, e o jogo não deve congelar sozinho. Isso e a
     * resolução dos núcleos 3D saem do `emu_config`. */
    if let Err(e) = crate::emu_config::preparar(System::Snes, &exe) {
        aviso(format!("RetroArch instalado, mas não deu para configurar: {e}"));
    }
    // Conquistas: a conta do RetroAchievements e o log que a Vitrine lê.
    crate::conquistas_extra::configure_retroarch(&exe);
    if !falhas.is_empty() {
        aviso(format!("RetroArch instalado; núcleos que não vieram: {}", falhas.join(", ")));
    }
    Ok(exe)
}

/// Só o núcleo de um console, num RetroArch que já está instalado.
pub fn instalar_nucleo(system: System, retroarch: &Path, aviso: &dyn Fn(String)) -> Result<(), String> {
    let core = crate::retro::info(system).ok_or("este console não é do RetroArch")?.core;
    let cores = retroarch.parent().ok_or("pasta do RetroArch inválida")?.join("cores");
    std::fs::create_dir_all(&cores).map_err(|e| e.to_string())?;
    aviso(format!("Baixando o núcleo do {}…", system.label()));
    baixar_nucleo(core, &cores).map_err(|e| format!("RetroArch, {core}: {e}"))?;
    if let Err(e) = crate::emu_config::preparar(system, retroarch) {
        aviso(format!("Núcleo instalado, mas não deu para configurar: {e}"));
    }
    Ok(())
}

/// As fontes e os textos que o núcleo do PSP procura em `system\PPSSPP`, do mesmo buildbot.
fn dados_do_psp(cores_dir: &Path) -> Result<(), String> {
    let system = cores_dir.parent().ok_or("pasta do RetroArch inválida")?.join("system");
    if system.join("PPSSPP").join("ppge_atlas.zim").is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(&system).map_err(|e| e.to_string())?;
    let pacote = system.join("PPSSPP.zip");
    crate::download::baixar_uma_vez(&format!("{BUILDBOT}/assets/system/PPSSPP.zip"), &pacote, 0)?;
    let fim = crate::hatch::extrair(&pacote, &system, &Arc::new(crate::hatch::Progresso::default()));
    let _ = std::fs::remove_file(&pacote);
    if fim == crate::hatch::Fim::Ok { Ok(()) } else { Err(fim.frase().to_string()) }
}

/// `<núcleo>_libretro.dll` do buildbot (a mais recente), direto em `cores`.
fn baixar_nucleo(core: &str, cores_dir: &Path) -> Result<(), String> {
    if core == "ppsspp" {
        dados_do_psp(cores_dir)?;
    }
    let zip_path = cores_dir.join(format!("{core}_libretro.dll.zip"));
    crate::download::baixar_uma_vez(
        &format!("{BUILDBOT}/nightly/windows/x86_64/latest/{core}_libretro.dll.zip"),
        &zip_path,
        0,
    )?;
    let resultado = (|| -> Result<(), String> {
        let file = std::fs::File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let alvo = format!("{core}_libretro.dll");
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            if entry.name().rsplit('/').next() == Some(alvo.as_str()) {
                let temp = cores_dir.join(format!("{alvo}.novo"));
                let mut out = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                drop(out);
                let final_path = cores_dir.join(&alvo);
                let _ = std::fs::remove_file(&final_path);
                return std::fs::rename(&temp, &final_path).map_err(|e| e.to_string());
            }
        }
        Err("pacote sem a dll".into())
    })();
    let _ = std::fs::remove_file(&zip_path);
    resultado
}
