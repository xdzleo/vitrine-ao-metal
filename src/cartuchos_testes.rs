use super::*;

fn completo() -> Estado {
    Estado {
        ligado: true,
        deteccao: Deteccao { steam: Some("C:/Steam".into()), millennium: true, plugin: Some("1".into()), ligado: true, boas_vindas: true },
        levados: 12,
        ..Default::default()
    }
}

#[test]
fn a_frase_diz_o_que_falta() {
    let mut e = completo();
    assert_eq!(e.frase(), "12 jogos na Steam");
    e.pendentes = 1;
    assert_eq!(e.frase(), "1 jogo espera a Steam fechar");
    e.pendentes = 0;
    e.deteccao.boas_vindas = false;
    assert_eq!(e.frase(), "12 jogos na Steam; falta terminar as boas-vindas do Steam Cartridges, dentro da Steam");
    e.deteccao.ligado = false;
    assert!(e.frase().contains("falta ligar"));
    e.deteccao.plugin = None;
    assert!(e.frase().contains("falta instalar o Steam Cartridges") && e.nome_do_botao_do_plugin() == "Instalar o Steam Cartridges");
    e.deteccao.millennium = false;
    assert!(e.frase().contains("falta o Millennium") && e.nome_do_botao_do_plugin() == "Instalar o Millennium");
    e.deteccao = Deteccao::default();
    e.levados = 0;
    assert_eq!(e.frase(), "Não achei a Steam neste PC", "começa com maiúscula mesmo com acento depois");
    e.problema = Some("algo deu errado".into());
    assert_eq!(e.frase(), "Algo deu errado");
    let d = Estado::default();
    assert!(!d.frase().contains("Desligado"));
    assert!(Estado { falta_tirar: true, ..d }.frase().contains("quando ela fechar"));
}

#[test]
fn edicoes_vao_e_voltam_e_arquivo_estragado_nao_se_perde() {
    let raiz = std::env::temp_dir().join(format!("matrix-edicoes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    std::fs::create_dir_all(&raiz).unwrap();
    assert!(ler_edicoes(&raiz).is_empty());
    let e: BTreeMap<String, Edicao> = [("0123456789abcdef".to_string(), Edicao { nome: Some("Meu".into()), steam: Some(0), ..Default::default() })].into();
    gravar_edicoes(&raiz, &e).unwrap();
    assert_eq!(ler_edicoes(&raiz), e);
    std::fs::write(arquivo_das_edicoes(&raiz), "{ quebrado").unwrap();
    gravar_edicoes(&raiz, &e).unwrap();
    assert_eq!(std::fs::read_to_string(raiz.join("cartuchos-fichas.json.antigo")).unwrap(), "{ quebrado");
    // Limpar tira as fichas montadas, e só elas.
    let montada = raiz.join("cartuchos").join("0123456789abcdef");
    std::fs::create_dir_all(&montada).unwrap();
    std::fs::create_dir_all(raiz.join("cartuchos").join("copias")).unwrap();
    limpar(&raiz);
    assert!(!montada.exists() && raiz.join("cartuchos").join("copias").exists() && ler_edicoes(&raiz) == e);
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn disco_desligado_nao_e_jogo_apagado() {
    let livre = (b'D'..=b'Z').rev().map(|l| l as char).find(|l| !Path::new(&format!("{l}:\\")).exists()).unwrap();
    assert!(disco_fora(&format!("{livre}:\\Jogos\\a.exe")));
    let rom = |p: String| crate::emulators::target(&crate::emulators::Game { name: "a".into(), system: crate::emulators::System::Xbox360, rom: p.into() });
    assert!(disco_fora(&format!("xbox-jogar:{livre}:\\Jogos\\a.exe")));
    assert!(disco_fora(&rom(format!("{livre}:\\roms\\a.sfc"))));
    let daqui = rom(std::env::temp_dir().join("nao-existe.sfc").display().to_string());
    assert!(!disco_fora(&daqui));
    assert_eq!(saiu(&Jogo { alvo: daqui, ..Default::default() }), Some(true));
    assert!(!disco_fora(&std::env::temp_dir().join("nao-existe.exe").display().to_string()));
    assert!(!disco_fora("com.epicgames.launcher://apps/x") && !disco_fora(""));
}

#[test]
fn so_sai_da_steam_o_que_saiu_do_disco() {
    let j = |alvo: &str| Jogo { alvo: alvo.into(), ..Default::default() };
    let aqui = std::env::current_exe().unwrap().display().to_string();
    assert_eq!(saiu(&j(&aqui)), None, "existe, mas não veio na biblioteca: espera a carência");
    assert_eq!(saiu(&j(&format!("{aqui}.nao.exe"))), Some(true));
    assert_eq!(saiu(&j("uplay://launch/720/0")), None);
}

/// OS JOGOS DE VERDADE DESTE PC, numa Steam de mentira. Nada de verdade é escrito: a pasta do
/// Matrix é uma cópia (`LOCALAPPDATA` aponta para ela) e a Steam também (`MATRIX_STEAM`).
///
/// `MATRIX_CLASSICOS="Chrono Trigger|Super Nintendo;…"` acrescenta clássicos que não estão aqui.
#[test]
#[ignore = "precisa das cópias e da rede"]
fn fichas_dos_jogos_de_verdade() {
    use crate::cartuchos_ficha::{comparar, Veredito};
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    let steam = PathBuf::from(std::env::var_os("MATRIX_STEAM").expect("MATRIX_STEAM"));
    for p in [&local, &steam] { assert!(p.to_string_lossy().replace('/', "\\").to_lowercase().contains("vtmp\\cartridges"), "só com as cópias: {}", p.display()); }
    let raiz = local.join("Vitrine");
    let novo = |alvo: String, titulo: String, capa: String, appid: u32| Jogo { id: crate::cartuchos_abrir::id_do_alvo(&alvo), alvo, titulo, capa, appid, minutos: 95, ultimo: 1_766_000_000, ..Default::default() };
    let pastas = crate::download::Prefs::ler(&raiz).pastas_de_jogos(&raiz);
    let mut jogos: Vec<Jogo> = crate::installed::daqui(&pastas).into_iter()
        .filter(|g| g.target.contains("://") || crate::installed::is_playable_local_target(&g.target))
        .map(|g| { let n = crate::steam::appid_da_capa(&g.cover_url).unwrap_or(0); novo(g.target, g.name, g.cover_url, n) }).collect();
    for (_, nome, pasta, jogar) in crate::recomp::no_disco(&pastas) {
        let Some(exe) = jogar.first() else { continue };
        let mut j = novo(pasta.join(exe).display().to_string(), nome, String::new(), 0);
        j.port = true;
        jogos.push(j);
    }
    for c in std::env::var("MATRIX_CLASSICOS").unwrap_or_default().split(';').filter(|c| !c.is_empty()) {
        let (t, p) = c.split_once('|').unwrap();
        let mut j = novo(format!("vitrine-emu:teste|D:\\roms\\{t}.zip"), t.into(), String::new(), 0);
        j.plataforma = p.into();
        jogos.push(j);
    }
    let rede = Baixador::novo().unwrap();
    let pegar = |u: &str| rede.pegar(u);
    let real = crate::installed::steam_root();
    let fontes = Fontes::abrir(&raiz, real.as_deref(), &pegar);
    let (mut prontos, mut completos, mut casados) = (Vec::new(), 0, 0);
    for j in &jogos {
        let p = preparo::preparar(j, &Edicao::default(), &fontes);
        let falta = preparo::falta(&p);
        completos += falta.is_empty() as usize;
        casados += (p.ficha.steam != 0) as usize;
        println!("\n{} [{}]{}\n  -> {:?} steam={} duvida={} parcial={} conquistas={} obtidas={} artes={:?} logo={:?}\n  falta: {falta:?}", j.titulo, j.id, if j.port { " (port)" } else { "" },
            p.ficha.nome, p.ficha.steam, p.duvida, p.parcial, p.conquistas.len(), p.conquistas.iter().filter(|c| c.obtida.is_some()).count(), p.artes.values().collect::<Vec<_>>(), p.posicao);
        println!("  {} | {} | {} | {} | {:?}", p.ficha.desenvolvedoras.join(", "), p.ficha.distribuidoras.join(", "), crate::cartuchos_ficha::iso_da_data(p.ficha.lancamento), p.ficha.descricao, p.ficha.categorias);
        if p.ficha.steam != 0 {
            let r = crate::cartuchos_ficha::registro(&p.ficha, 1, p.fixa, !p.conquistas.is_empty());
            for c in comparar(&fontes.nativa(p.ficha.steam).unwrap(), &r).iter().filter(|c| c.veredito != Veredito::Igual) { println!("  {:?}: {} nativo={:?} nosso={:?}", c.veredito, c.nome, c.nativo, c.nosso); }
        }
        prontos.push(Pronto { jogo: j.clone(), ficha: Arc::new(p), escolhidas: Default::default() });
    }
    println!("\nTOTAL {} jogos, {completos} completos, {casados} casados com a loja", jogos.len());
    // E na Steam de mentira: põe, confere que a segunda volta não tem trabalho, e desfaz.
    let shell = PathBuf::from(r"C:\Matrix\vitrine_shell.exe");
    let lugar = Lugar { steam: &steam, raiz: &raiz, shell: &shell };
    let mut somas = plano::Somas::default();
    let livro = Livro::ler(&raiz);
    let p = plano::planejar(&lugar, &prontos, &livro, &mut somas, false);
    println!("levados {} problemas {:?} arquivos {} apagados {}", p.levados.len(), p.problemas, p.gravar.len(), p.apagar.len());
    for x in &prontos { plano::gravar_obtidas(&raiz, x); }
    plano::executar(&raiz, &p, &livro).unwrap();
    let livro = Livro::ler(&raiz);
    let p = plano::planejar(&lugar, &prontos, &livro, &mut somas, false);
    assert!(p.nada(&livro), "{:?} {:?}", p.gravar.iter().map(|g| &g.0).collect::<Vec<_>>(), p.apagar);
    if std::env::var_os("MATRIX_DESFAZER").is_some() {
        let p = plano::planejar(&lugar, &[], &livro, &mut somas, true);
        plano::executar(&raiz, &p, &livro).unwrap();
        assert!(Livro::ler(&raiz).vazio());
    }
}

/// Desfaz tudo numa cópia da Steam e dos dados deste PC (`MATRIX_STEAM` e `LOCALAPPDATA`).
#[test]
#[ignore = "precisa das cópias"]
fn desfazer_na_copia() {
    let raiz = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
    let steam = PathBuf::from(std::env::var_os("MATRIX_STEAM").expect("MATRIX_STEAM"));
    for p in [&raiz, &steam] { assert!(p.to_string_lossy().replace('/', "\\").to_lowercase().contains("vtmp\\cartridges"), "só com as cópias: {}", p.display()); }
    let livro = Livro::ler(&raiz);
    assert!(!livro.vazio());
    let shell = PathBuf::from(r"C:\Matrix\vitrine_shell.exe");
    let p = plano::planejar(&Lugar { steam: &steam, raiz: &raiz, shell: &shell }, &[], &livro, &mut plano::Somas::default(), true);
    assert!(p.problemas.is_empty(), "{:?}", p.problemas);
    plano::executar(&raiz, &p, &livro).unwrap();
    assert!(Livro::ler(&raiz).vazio(), "{:?}", Livro::ler(&raiz));
}

/// Os jogos que a biblioteca do Matrix tem agora, com as horas dela. O mesmo que `main` manda.
fn biblioteca_de_verdade(raiz: &Path) -> Vec<Jogo> {
    let pastas = crate::download::Prefs::ler(raiz).pastas_de_jogos(raiz);
    let jogado: serde_json::Value = std::fs::read(raiz.join("session.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let novo = |alvo: String, titulo: String, capa: String, port: bool| {
        let h = &jogado["history"][&alvo];
        let n = |k: &str| h[k].as_u64().unwrap_or(0);
        Jogo {
            id: crate::cartuchos_abrir::id_do_alvo(&alvo), plataforma: if alvo.starts_with("vitrine-emu:") { crate::console_do_alvo(&alvo).into() } else { String::new() },
            appid: crate::steam::appid_da_capa(&capa).unwrap_or(0), alvo, titulo, capa,
            minutos: (n("seconds") / 60) as u32, ultimo: n("last_played"), vezes: n("sessions"), port, so_ficha: false,
        }
    };
    let mut v: Vec<Jogo> = crate::installed::daqui(&pastas).into_iter()
        .filter(|g| g.target.contains(':') && !crate::installed::is_installer_target(&g.target))
        .map(|g| novo(g.target, g.name, g.cover_url, false)).collect();
    for (_, nome, pasta, jogar) in crate::recomp::no_disco(&pastas) {
        if let Some(exe) = jogar.first() { v.push(novo(pasta.join(exe).display().to_string(), nome, String::new(), true)); }
    }
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v.dedup_by(|a, b| a.id == b.id);
    v
}

/// NA STEAM DE VERDADE DESTE PC, só com o pedido escrito em `MATRIX_DE_VERDADE`:
/// `preparar` monta as fichas (não toca na Steam), `gravar` põe na Steam, `desfazer` tira. As
/// duas últimas só com ela fechada. `MATRIX_SHELL` é o `vitrine_shell.exe` dos atalhos.
#[test]
#[ignore = "mexe na Steam de verdade"]
fn levar_de_verdade() {
    let oque = std::env::var("MATRIX_DE_VERDADE").expect("MATRIX_DE_VERDADE");
    let raiz = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
    let steam = crate::installed::steam_root().unwrap();
    let shell = PathBuf::from(std::env::var_os("MATRIX_SHELL").expect("MATRIX_SHELL"));
    assert!(shell.is_file());
    let edicoes = ler_edicoes(&raiz);
    let rede = Baixador::novo().unwrap();
    let pegar = |u: &str| rede.pegar(u);
    let fontes = Fontes::abrir(&raiz, Some(&steam), &pegar);
    // Nos testes os ports leem uma pasta própria: ela recebe uma cópia do estado de verdade.
    let ports = std::env::temp_dir().join(format!("vitrine-recomp-dados-{}", std::process::id()));
    std::fs::create_dir_all(ports.join("estado")).unwrap();
    for e in std::fs::read_dir(raiz.join("recomp").join("estado")).into_iter().flatten().flatten() { std::fs::copy(e.path(), ports.join("estado").join(e.file_name())).unwrap(); }
    let mut biblioteca = biblioteca_de_verdade(&raiz);
    com_os_antigos(&raiz, Some(&steam), &mut biblioteca);
    let mut prontos: Vec<Pronto> = biblioteca.into_iter().map(|jogo| {
        let e = edicoes.get(&jogo.id).cloned().unwrap_or_default();
        let ficha = preparo::preparar(&jogo, &e, &fontes);
        println!("{} | {} | {} | steam {} | {} min, {} | {} de {} conquistas | falta {:?}", jogo.id, jogo.titulo, ficha.ficha.nome, ficha.ficha.steam, jogo.minutos, jogo.ultimo,
            ficha.conquistas.iter().filter(|c| c.obtida.is_some()).count(), ficha.conquistas.len(), preparo::falta(&ficha));
        Pronto { jogo, ficha: Arc::new(ficha), escolhidas: e.artes.keys().cloned().collect() }
    }).collect();
    com_xbox(&raiz, &mut prontos);
    let _ = std::fs::remove_dir_all(&ports);
    for x in &prontos { println!("tempo com o do Xbox: {} | {} min", x.ficha.ficha.nome, x.jogo.minutos); }
    let lugar = Lugar { steam: &steam, raiz: &raiz, shell: &shell };
    let (mut somas, livro) = (plano::Somas::default(), Livro::ler(&raiz));
    let p = plano::planejar(&lugar, &prontos, &livro, &mut somas, oque == "desfazer");
    println!("levados {} mudam {} problemas {:?}", p.levados.len(), p.mudaram.len(), p.problemas);
    for g in &p.gravar { println!("  grava {:?}", g.0); }
    for a in &p.apagar { println!("  apaga {a:?}"); }
    if oque == "preparar" { return; }
    assert!(!crate::steam_overlay::steam_aberta(), "feche a Steam antes");
    for x in &prontos { plano::gravar_obtidas(&raiz, x); }
    plano::executar(&raiz, &p, &livro).unwrap();
}
