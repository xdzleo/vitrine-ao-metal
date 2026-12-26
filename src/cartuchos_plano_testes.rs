//! A Steam de mentira: uma pasta com `userdata`, `grid` e o plugin, montada e desmontada em cada
//! teste. Nada aqui toca na Steam deste PC.

use super::*;
use crate::cartuchos_abrir::id_do_alvo;
use crate::cartuchos_preparo::Conquista;

struct Mentira { dir: PathBuf, steam: PathBuf, raiz: PathBuf, shell: PathBuf, somas: Somas }

impl Mentira {
    fn nova(nome: &str, com_plugin: bool) -> Self {
        let dir = std::env::temp_dir().join(format!("matrix-plano-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let steam = dir.join("Steam");
        std::fs::create_dir_all(steam.join("userdata").join("77").join("config").join("grid")).unwrap();
        if com_plugin {
            std::fs::create_dir_all(plugin::pasta_do_plugin(&steam)).unwrap();
            std::fs::write(plugin::pasta_do_plugin(&steam).join("plugin.json"), r#"{"name":"steam-cartridges","version":"1"}"#).unwrap();
            std::fs::create_dir_all(plugin::pasta_dos_dados(&steam)).unwrap();
        }
        Self { raiz: dir.join("Vitrine"), shell: dir.join("Matrix").join("vitrine_shell.exe"), somas: Somas::default(), steam, dir }
    }
    fn config(&self) -> PathBuf { self.steam.join("userdata").join("77").join("config") }
    fn grid(&self, nome: &str) -> PathBuf { self.config().join("grid").join(nome) }
    fn vdf(&self) -> PathBuf { self.config().join("shortcuts.vdf") }
    fn plano(&mut self, prontos: &[Pronto], desligar: bool) -> Plano {
        let l = Lugar { steam: &self.steam, raiz: &self.raiz, shell: &self.shell };
        planejar(&l, prontos, &Livro::ler(&self.raiz), &mut self.somas, desligar)
    }
    /// Uma volta inteira, e a conferência de que a seguinte não tem o que fazer.
    fn levar(&mut self, prontos: &[Pronto]) -> Plano {
        let p = self.plano(prontos, false);
        executar(&self.raiz, &p, &Livro::ler(&self.raiz)).unwrap();
        let de_novo = self.plano(prontos, false);
        assert!(de_novo.nada(&Livro::ler(&self.raiz)), "a segunda volta não pode ter trabalho: {:?} {:?}", de_novo.gravar.iter().map(|g| &g.0).collect::<Vec<_>>(), de_novo.apagar);
        p
    }
    fn desfazer(&mut self) {
        let p = self.plano(&[], true);
        executar(&self.raiz, &p, &Livro::ler(&self.raiz)).unwrap();
        assert!(Livro::ler(&self.raiz).vazio(), "{:?}", Livro::ler(&self.raiz));
    }
    fn atalhos(&self) -> Vec<Vec<(String, Valor)>> {
        let Ok(b) = std::fs::read(self.vdf()) else { return Vec::new() };
        let r = crate::atalhos::ler_vdf(&b).unwrap();
        let Valor::Mapa(l) = &r[0].1 else { panic!() };
        assert!(l.iter().enumerate().all(|(n, (k, _))| *k == n.to_string()), "a fila tem de ser 0, 1, 2…");
        l.iter().map(|(_, v)| match v { Valor::Mapa(e) => e.clone(), _ => panic!() }).collect()
    }
    fn por_atalhos(&self, lista: Vec<Vec<(String, Valor)>>) {
        let l = lista.into_iter().enumerate().map(|(n, e)| (n.to_string(), Valor::Mapa(e))).collect();
        std::fs::write(self.vdf(), crate::atalhos::gravar_vdf(&[("shortcuts".into(), Valor::Mapa(l))])).unwrap();
    }
    fn dado(&self, nome: &str) -> Value { std::fs::read(plugin::pasta_dos_dados(&self.steam).join(nome)).ok().map(|b| serde_json::from_slice(&b).unwrap()).unwrap_or_default() }
    fn por_dado(&self, nome: &str, v: Value) { std::fs::write(plugin::pasta_dos_dados(&self.steam).join(nome), v.to_string()).unwrap(); }

    fn pronto(&self, titulo: &str, steam: u32) -> Pronto {
        let alvo = format!("D:\\Jogos\\{titulo}\\jogo.exe");
        let jogo = Jogo { id: id_do_alvo(&alvo), alvo, titulo: titulo.into(), minutos: 90, ultimo: 1_700_000_000, ..Default::default() };
        let pasta = pasta_do_jogo(&self.raiz, &jogo.id);
        std::fs::create_dir_all(pasta.join("conquistas")).unwrap();
        let mut f = Preparado::default();
        f.fixa = steam == 0;
        f.ficha = ficha::Ficha { nome: titulo.into(), descricao: "Uma aventura.".into(), desenvolvedoras: vec!["Estúdio".into()], distribuidoras: vec!["Casa".into()], lancamento: 1_000_000_000, categorias: vec![2, 28], steam, ..Default::default() };
        for (vaga, _) in ficha::ARTES {
            let arq = format!("{vaga}.{}", if vaga == "logo" { "png" } else { "jpg" });
            std::fs::write(pasta.join(&arq), format!("{titulo} {vaga}")).unwrap();
            f.artes.insert(vaga.into(), arq);
        }
        Pronto { jogo, ficha: Arc::new(f), escolhidas: BTreeSet::new() }
    }
    fn com_conquistas(&self, mut x: Pronto) -> Pronto {
        let f = Arc::make_mut(&mut x.ficha);
        for (n, obtida) in [(1, Some(1_650_000_000)), (2, Some(0)), (3, None)] {
            let id = format!("cabc{n}");
            std::fs::write(pasta_do_jogo(&self.raiz, &x.jogo.id).join("conquistas").join(format!("{id}.png")), format!("icone {n}")).unwrap();
            f.conquistas.push(Conquista { id, nome: format!("Feito {n}"), descricao: "Faça.".into(), secreta: n == 3, raridade: Some(12.34), obtida, icone: String::new() });
        }
        x
    }
}
impl Drop for Mentira { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }

fn com(appid: u32, nome: &str, exe: &str, marca: Option<&str>) -> Vec<(String, Valor)> {
    let mut e = entrada_nova(appid);
    por(&mut e, "AppName", Valor::Texto(nome.into()));
    por(&mut e, "Exe", Valor::Texto(format!("\"{exe}\"")));
    if let Some(m) = marca { por(&mut e, "tags", Valor::Mapa(vec![("0".into(), Valor::Texto(m.into()))])); }
    e
}

#[test]
fn liga_e_desliga_e_a_steam_volta_a_ser_a_mesma() {
    let mut m = Mentira::nova("ida", true);
    let mut da_pessoa = com(0x9000_0001, "Meu programa", r"C:\coisas\programa.exe", Some("Favoritos"));
    da_pessoa.push(("CampoNovo".into(), Valor::Bruto(7, vec![1, 2, 3, 4, 5, 6, 7, 8])));
    // Um nome gravado por outro programa, que nem é UTF-8.
    let mut estranho = com(0x9000_0002, "", r"C:\coisas\outro.exe", None);
    por(&mut estranho, "AppName", Valor::Bruto(1, vec![b'J', 0xE9, 0]));
    m.por_atalhos(vec![da_pessoa, estranho]);
    std::fs::write(m.grid("2415919105p.png"), "arte da pessoa").unwrap();
    m.por_dado("library_metadata.json", json!({ "2415919105": { "appid": 2415919105u32, "title": "Meu programa", "custom_override": true } }));
    let antes = std::fs::read(m.vdf()).unwrap();
    let dados_antes = m.dado("library_metadata.json");

    let jogos = [m.pronto("Hades", 1145360), m.com_conquistas(m.pronto("Chrono Trigger", 0))];
    let p = m.levar(&jogos);
    assert_eq!((p.levados.len(), p.mudaram.len(), p.problemas.len()), (2, 2, 0));
    let atalhos = m.atalhos();
    assert_eq!(atalhos.len(), 4);
    let (h, id) = (&atalhos[2], &jogos[0].jogo.id);
    let appid = inteiro(h, "appid");
    assert!(appid & 0x8000_0000 != 0);
    assert_eq!(texto(h, "AppName"), "Hades");
    assert_eq!(texto(h, "LaunchOptions"), format!("--jogo {id}"));
    assert_eq!(texto(h, "Exe"), format!("\"{}\"", m.shell.display()));
    assert_eq!(inteiro(h, "LastPlayTime"), 1_700_000_000);
    assert_eq!(texto(h, "icon"), m.grid(&format!("{appid}_icon.jpg")).display().to_string());
    assert!(matches!(campo(h, "tags"), Some(Valor::Mapa(t)) if t.is_empty()), "nenhuma coleção inventada");
    for (sufixo, vaga) in [("p.jpg", "em_pe"), (".jpg", "deitada"), ("_hero.jpg", "fundo"), ("_logo.png", "logo"), ("_icon.jpg", "icone")] {
        assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}{sufixo}"))).unwrap(), format!("Hades {vaga}"));
    }
    assert!(m.grid(&format!("{appid}.json")).is_file());

    // O plugin: o da loja só com a ligação; o clássico com a ficha fixada e o pacote.
    let (c, cid) = (inteiro(&atalhos[3], "appid").to_string(), &jogos[1].jogo.id);
    let liga = m.dado("steam_store.json");
    assert_eq!((&liga["mappings"][appid.to_string()]["steam_appid"], &liga["mappings"][appid.to_string()]["source"]), (&json!(1145360), &json!("search")));
    assert!(liga["mappings"].get(&c).is_none() && liga["rejected"].is_object());
    let fichas = m.dado("library_metadata.json");
    assert_eq!((&fichas[&c]["custom_override"], &fichas[&c]["title"], &fichas[appid.to_string()]["custom_override"]), (&json!(true), &json!("Chrono Trigger"), &json!(false)));
    assert_eq!(m.dado("game_choices.json")[&c]["kind"], "validated");
    assert_eq!(m.dado("pack_choices.json")[&c], json!(format!("m{cid}")));
    let pacote = m.dado(&format!("packs/m{cid}.json"));
    assert_eq!((pacote["achievements"].as_array().unwrap().len(), &pacote["achievements"][0]["rarity"]), (3, &json!(12.3)));
    assert!(!pacote["exe"][0].as_str().unwrap().contains("vitrine_shell"), "senão o pacote valeria para todos os atalhos do Matrix");
    assert!(plugin::pasta_dos_dados(&m.steam).join(format!("packs/m{cid}/2.png")).is_file());
    assert_eq!(m.dado("playtime.json")["games"][&c], json!({ "base": 90, "sessions": [], "last": 1_700_000_000, "source": "matrix" }));

    m.desfazer();
    assert_eq!(std::fs::read(m.vdf()).unwrap(), antes, "os atalhos voltam byte a byte");
    assert_eq!(m.dado("library_metadata.json"), dados_antes);
    let sobra: Vec<_> = std::fs::read_dir(m.config().join("grid")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(sobra, ["2415919105p.png"]);
    let dados: Vec<_> = std::fs::read_dir(plugin::pasta_dos_dados(&m.steam)).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| n != "packs").collect();
    assert_eq!(dados, ["library_metadata.json"], "os arquivos que só tinham coisa nossa vão embora");
    assert_eq!(std::fs::read_dir(plugin::pasta_dos_dados(&m.steam).join("packs")).unwrap().count(), 0);
    assert!(std::fs::read_dir(m.raiz.join("cartuchos").join("copias")).unwrap().count() >= 2);
}

#[test]
fn jogo_que_sai_leva_so_o_dele() {
    let mut m = Mentira::nova("sai", true);
    let (a, b) = (m.com_conquistas(m.pronto("A", 0)), m.com_conquistas(m.pronto("B", 0)));
    m.levar(&[a.clone(), b.clone()]);
    let appid = inteiro(&m.atalhos()[1], "appid");
    let p = m.levar(&[b.clone()]);
    assert!(p.mudaram.contains(&a.jogo.id));
    let ficou = m.atalhos();
    assert_eq!((ficou.len(), inteiro(&ficou[0], "appid")), (1, appid));
    assert_eq!(m.dado("library_metadata.json").as_object().unwrap().len(), 1);
    assert!(!plugin::pasta_dos_dados(&m.steam).join(format!("packs/m{}", a.jogo.id)).exists());
    // Voltou: o mesmo número, então as coleções da pessoa continuam valendo.
    m.levar(&[a.clone(), b]);
    assert_eq!(inteiro(&m.atalhos()[1], "appid"), numero_novo(&a.jogo.id, &HashSet::new()));
}

#[test]
fn o_que_a_pessoa_mudou_na_steam_fica() {
    let mut m = Mentira::nova("mudou", true);
    let x = m.pronto("Hades", 0);
    m.levar(&[x.clone()]);
    let mut e = m.atalhos().remove(0);
    let appid = inteiro(&e, "appid");
    por(&mut e, "AppName", Valor::Texto("Meu Hades".into()));
    por(&mut e, "tags", Valor::Mapa(vec![("0".into(), Valor::Texto("Favoritos".into()))]));
    m.por_atalhos(vec![e]);
    // Trocou a capa (com outra extensão), apagou o logo e reescreveu a ficha no plugin.
    std::fs::remove_file(m.grid(&format!("{appid}p.jpg"))).unwrap();
    std::fs::write(m.grid(&format!("{appid}p.png")), "capa da pessoa").unwrap();
    std::fs::remove_file(m.grid(&format!("{appid}_logo.png"))).unwrap();
    let mut fichas = m.dado("library_metadata.json");
    fichas[appid.to_string()]["description"] = "O meu texto.".into();
    m.por_dado("library_metadata.json", fichas.clone());

    let mut novo = x.clone();
    Arc::make_mut(&mut novo.ficha).ficha.nome = "Hades (nome novo)".into();
    Arc::make_mut(&mut novo.ficha).ficha.descricao = "Texto novo do Matrix.".into();
    m.levar(&[novo.clone()]);
    let e = m.atalhos().remove(0);
    assert_eq!(texto(&e, "AppName"), "Meu Hades");
    assert!(matches!(campo(&e, "tags"), Some(Valor::Mapa(t)) if t.len() == 1));
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}p.png"))).unwrap(), "capa da pessoa");
    assert!(!m.grid(&format!("{appid}p.jpg")).exists() && !m.grid(&format!("{appid}_logo.png")).exists());
    assert_eq!(m.dado("library_metadata.json"), fichas);

    // Escolheu outra capa NO MATRIX depois: vale a última escolha.
    std::fs::write(pasta_do_jogo(&m.raiz, &x.jogo.id).join("em_pe.jpg"), "escolhida no Matrix").unwrap();
    novo.escolhidas.insert("em_pe".into());
    m.levar(&[novo]);
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}p.jpg"))).unwrap(), "escolhida no Matrix");
    assert!(!m.grid(&format!("{appid}p.png")).exists(), "duas capas na mesma vaga, e a Steam pegaria qualquer uma");
    m.desfazer();
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}p.png"))).unwrap(), "capa da pessoa", "a arte dela volta");
    assert_eq!(m.dado("library_metadata.json"), fichas, "a ficha que ela escreveu não é nossa para apagar");
}

#[test]
fn atalho_apagado_na_steam_nao_volta() {
    let mut m = Mentira::nova("apagado", true);
    let (a, b) = (m.pronto("A", 0), m.pronto("B", 0));
    m.levar(&[a.clone(), b.clone()]);
    let appid = inteiro(&m.atalhos()[0], "appid");
    let resto = m.atalhos().split_off(1);
    m.por_atalhos(resto);
    let p = m.levar(&[a.clone(), b.clone()]);
    assert_eq!((m.atalhos().len(), p.dispensados.len(), p.levados.len()), (1, 1, 1));
    assert!(!m.grid(&format!("{appid}p.jpg")).exists(), "a arte dele não fica para trás");
    assert!(m.dado("library_metadata.json").get(appid.to_string()).is_none());
    // Desligar e ligar de novo é começar do zero.
    m.desfazer();
    m.levar(&[a, b]);
    assert_eq!(m.atalhos().len(), 2);
}

#[test]
fn o_atalho_antigo_do_matrix_vira_este_e_volta_a_ser_o_de_antes() {
    let mut m = Mentira::nova("antigo", true);
    let x = m.pronto("Hollow Knight", 367520);
    let appid = 0x9abc_def0u32;
    let mut velho = com(appid, "Hollow Knight (Repack)", &x.jogo.alvo, Some("Tungsten"));
    por(&mut velho, "LastPlayTime", Valor::Int(1_800_000_000));
    m.por_atalhos(vec![velho.clone()]);
    for s in ["p.jpg", ".jpg", "_hero.jpg", "_icon.jpg"] { std::fs::write(m.grid(&format!("{appid}{s}")), format!("velha {s}")).unwrap(); }
    std::fs::write(m.grid(&format!("{appid}.json")), serde_json::to_vec_pretty(&posicao_padrao()).unwrap()).unwrap();
    // O logo a pessoa trocou, outro dia.
    std::fs::write(m.grid(&format!("{appid}_logo.png")), "logo da pessoa").unwrap();
    let f = std::fs::File::options().write(true).open(m.grid(&format!("{appid}_logo.png"))).unwrap();
    f.set_modified(SystemTime::now() + std::time::Duration::from_secs(9000)).unwrap();
    drop(f);
    let antes = std::fs::read(m.vdf()).unwrap();

    m.levar(&[x.clone()]);
    let e = m.atalhos();
    assert_eq!(e.len(), 1, "não vira dois");
    assert_eq!((inteiro(&e[0], "appid"), texto(&e[0], "AppName"), inteiro(&e[0], "LastPlayTime")), (appid, "Hollow Knight", 1_800_000_000));
    assert!(texto(&e[0], "LaunchOptions").starts_with("--jogo "));
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}p.jpg"))).unwrap(), "Hollow Knight em_pe");
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}_logo.png"))).unwrap(), "logo da pessoa");

    m.desfazer();
    assert_eq!(std::fs::read(m.vdf()).unwrap(), antes);
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}p.jpg"))).unwrap(), "velha p.jpg");
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}_logo.png"))).unwrap(), "logo da pessoa");
    assert!(m.grid(&format!("{appid}.json")).is_file());
}

#[test]
fn o_atalho_antigo_fora_da_biblioteca_ganha_a_ficha_e_abre_como_antes() {
    let mut m = Mentira::nova("soficha", true);
    let exe = m.dir.join("Recomp").join("burst.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, "x").unwrap();
    let exe = exe.display().to_string();
    let appid = 0x9abc_0001u32;
    let sumido = com(0x9abc_0002, "Sumiu", r"C:\nao\existe.exe", Some("Tungsten"));
    let da_pessoa = com(0x9abc_0003, "Dela", &std::env::current_exe().unwrap().display().to_string(), None);
    m.por_atalhos(vec![com(appid, "Burst Limit (Burst Limit Recompiled)", &exe, Some("Tungsten")), sumido, da_pessoa]);
    let antes = std::fs::read(m.vdf()).unwrap();

    let achados = dos_atalhos_antigos(&m.steam, &Livro::ler(&m.raiz));
    assert_eq!(achados.len(), 1, "{achados:?}");
    assert_eq!((achados[0].titulo.as_str(), achados[0].alvo.as_str(), achados[0].so_ficha), ("Burst Limit (Burst Limit Recompiled)", exe.as_str(), true));
    let mut x = m.com_conquistas(m.pronto("Burst Limit", 0));
    let de = pasta_do_jogo(&m.raiz, &x.jogo.id);
    x.jogo = achados[0].clone();
    std::fs::rename(de, pasta_do_jogo(&m.raiz, &x.jogo.id)).unwrap();
    m.levar(&[x.clone()]);
    let e = m.atalhos();
    assert_eq!(e.len(), 3);
    assert_eq!((texto(&e[0], "AppName"), texto(&e[0], "Exe"), texto(&e[0], "LaunchOptions")), ("Burst Limit", format!("\"{exe}\"").as_str(), ""));
    assert_eq!(m.dado("library_metadata.json")[appid.to_string()]["title"], "Burst Limit");
    assert!(m.dado(&format!("packs/m{}.json", x.jogo.id)).is_object(), "com as conquistas");
    // O nome limpo não muda quem ele é na volta seguinte.
    assert_eq!(dos_atalhos_antigos(&m.steam, &Livro::ler(&m.raiz)), achados);
    assert_eq!(Livro::ler(&m.raiz).nome_antigo(&x.jogo.id).as_deref(), Some("Burst Limit (Burst Limit Recompiled)"));
    // Voltou à biblioteca: passa a abrir pelo Matrix; saiu de novo: abre direto outra vez.
    let mut de_volta = x.clone();
    de_volta.jogo.so_ficha = false;
    m.levar(&[de_volta]);
    assert!(texto(&m.atalhos()[0], "LaunchOptions").starts_with("--jogo "));
    m.levar(&[x.clone()]);
    assert_eq!(texto(&m.atalhos()[0], "Exe"), format!("\"{exe}\""));
    m.desfazer();
    assert_eq!(std::fs::read(m.vdf()).unwrap(), antes);
    // Sem o atalho, nenhum é criado.
    m.por_atalhos(Vec::new());
    m.levar(&[x]);
    assert!(m.atalhos().is_empty());
}

#[test]
fn nativo_sem_logo_perde_o_logo_que_o_matrix_pos() {
    let mut m = Mentira::nova("semlogo", true);
    let mut x = m.pronto("AOT 2", 601050);
    let mut f = (*x.ficha).clone();
    f.artes.remove("logo");
    x.ficha = Arc::new(f.clone());
    let appid = 0x9abc_def1u32;
    m.por_atalhos(vec![com(appid, "AOT 2", &x.jogo.alvo, Some("Tungsten"))]);
    for s in ["p.jpg", ".jpg", "_hero.jpg", "_logo.png"] { std::fs::write(m.grid(&format!("{appid}{s}")), format!("velha {s}")).unwrap(); }
    let logo = m.grid(&format!("{appid}_logo.png"));
    m.levar(&[x.clone()]);
    assert!(logo.is_file(), "sem certeza, fica");
    m.desfazer();
    f.sem_logo = true;
    x.ficha = Arc::new(f);
    m.levar(&[x]);
    assert!(!logo.exists());
    m.desfazer();
    assert_eq!(std::fs::read_to_string(&logo).unwrap(), "velha _logo.png");
}

#[test]
fn o_atalho_da_pessoa_nao_muda_e_nao_ganha_um_segundo() {
    let mut m = Mentira::nova("dela", true);
    let x = m.pronto("Hades", 0);
    let appid = 0x8000_1234u32;
    m.por_atalhos(vec![com(appid, "hadezinho", &x.jogo.alvo.to_uppercase(), None)]);
    std::fs::write(m.grid(&format!("{appid}p.png")), "dela").unwrap();
    m.por_dado("library_metadata.json", json!({ appid.to_string(): { "title": "palpite do plugin" } }));
    let antes = std::fs::read(m.vdf()).unwrap();
    m.levar(&[x]);
    assert_eq!(std::fs::read(m.vdf()).unwrap(), antes);
    assert_eq!(std::fs::read_to_string(m.grid(&format!("{appid}p.png"))).unwrap(), "dela");
    assert!(m.grid(&format!("{appid}_hero.jpg")).is_file(), "o vazio é preenchido");
    assert_eq!(m.dado("library_metadata.json")[appid.to_string()]["title"], "palpite do plugin");
    m.desfazer();
    assert_eq!(std::fs::read(m.vdf()).unwrap(), antes);
    assert!(!m.grid(&format!("{appid}_hero.jpg")).exists());
}

#[test]
fn arquivo_que_nao_se_entende_nao_e_tocado() {
    let mut m = Mentira::nova("estranho", true);
    for ruim in [b"\0shortcuts\0\x09\x08\x08".to_vec(), b"\0shortcuts\0\x08\x08sobra".to_vec(), b"texto".to_vec()] {
        std::fs::write(m.vdf(), &ruim).unwrap();
        let p = m.plano(&[m.pronto("Hades", 0)], false);
        assert_eq!((p.problemas.len(), p.levados.len()), (1, 0));
        assert!(!p.gravar.iter().any(|(c, _)| c.starts_with(m.config())));
    }
    std::fs::remove_file(m.vdf()).unwrap();
    // O mesmo com os dados do plugin.
    m.por_dado("steam_store.json", json!({}));
    std::fs::write(plugin::pasta_dos_dados(&m.steam).join("library_metadata.json"), "{ pela met").unwrap();
    let x = m.pronto("Hades", 0);
    let p = m.levar(&[x]);
    assert!(p.problemas.iter().any(|p| p.contains("library_metadata.json")));
    assert_eq!(std::fs::read_to_string(plugin::pasta_dos_dados(&m.steam).join("library_metadata.json")).unwrap(), "{ pela met");
}

#[test]
fn queda_no_meio_se_acerta_na_volta_seguinte() {
    let mut m = Mentira::nova("queda", true);
    let (a, b) = (m.com_conquistas(m.pronto("A", 0)), m.pronto("B", 77));
    m.levar(&[a.clone()]);
    let jogos = [a, b];
    // Para cada ponto possível da queda: o livro já diz "no meio" e só `n` arquivos saíram.
    let total = m.plano(&jogos, false).gravar.len();
    assert!(total > 5);
    for n in 0..total {
        let antigo = Livro::ler(&m.raiz);
        let p = m.plano(&jogos, false);
        trocar(&m.raiz.join("cartuchos.json"), &De::Bytes(serde_json::to_vec(&Livro::junto(&antigo, &p.livro)).unwrap())).unwrap();
        for (lugar, de) in p.gravar.iter().take(n) { trocar(lugar, de).unwrap(); }
        let p = m.levar(&jogos);
        assert_eq!((p.levados.len(), p.dispensados.len()), (2, 0), "queda depois de {n}");
        m.levar(&jogos[..1]);
    }
    m.desfazer();
    assert!(m.atalhos().is_empty());
    assert_eq!(std::fs::read_dir(m.config().join("grid")).unwrap().count(), 0);
}

#[test]
fn sem_o_plugin_vao_os_atalhos_e_as_artes() {
    let mut m = Mentira::nova("semplugin", false);
    let x = m.com_conquistas(m.pronto("Hades", 1145360));
    m.levar(&[x.clone()]);
    assert_eq!(m.atalhos().len(), 1);
    assert!(!m.steam.join("millennium").exists(), "nada de pasta de plugin que não existe");
    // Instalado depois: a ficha vai na volta seguinte.
    std::fs::create_dir_all(plugin::pasta_do_plugin(&m.steam)).unwrap();
    std::fs::write(plugin::pasta_do_plugin(&m.steam).join("plugin.json"), "{}").unwrap();
    m.levar(&[x]);
    assert_eq!(m.dado("steam_store.json")["mappings"].as_object().unwrap().len(), 1);
}

#[test]
fn icone_que_chega_depois_muda_o_texto_do_pacote() {
    let mut m = Mentira::nova("icone", true);
    let j = m.com_conquistas(m.pronto("Hades", 1145360));
    m.levar(std::slice::from_ref(&j));
    let arquivo = format!("packs/m{}.json", j.jogo.id);
    let antes = m.dado(&arquivo);
    std::fs::write(pasta_do_jogo(&m.raiz, &j.jogo.id).join("conquistas/cabc1.png"), "um ícone bem maior").unwrap();
    m.levar(&[j]);
    let depois = m.dado(&arquivo);
    assert_eq!(antes["achievements"], depois["achievements"]);
    assert_ne!(antes["exe"], depois["exe"], "é pelo texto que o plugin sabe que o pacote mudou");
    let campos: Vec<&String> = depois.as_object().unwrap().keys().collect();
    assert!(campos.iter().all(|c| ["id", "exe", "files", "achievements", "icons"].contains(&c.as_str())), "um campo a mais e o plugin recusa o pacote: {campos:?}");
}

#[test]
fn a_lista_que_o_plugin_guardou_e_esquecida_quando_o_pacote_muda() {
    assert_eq!(revisao(b"abc"), "0b885c8b");
    let mut m = Mentira::nova("guardada", true);
    let j = m.com_conquistas(m.pronto("Hades", 1145360));
    m.levar(std::slice::from_ref(&j));
    let chave = format!("pack_m{}", j.jogo.id);
    let texto = std::fs::read(plugin::pasta_dos_dados(&m.steam).join(format!("packs/m{}.json", j.jogo.id))).unwrap();
    // Como o plugin grava: a nossa, a de um pacote da pessoa e a de um jogo da Steam.
    let guardadas = json!({ "version": 2,
        "schemas": { &chave: { "icons": 3, "pack_rev": revisao(&texto) }, "pack_dela": { "pack_rev": "1" }, "620": { "total": 5 } },
        "shortcuts": { "11": { "unlocks": { "cabc1": { "unlocked_time": 5 } }, "source": "pack", "schema_appid": &chave }, "12": { "unlocks": {}, "source": "pack", "schema_appid": "pack_dela" }, "13": { "unlocks": [], "schema_appid": 620 } } });
    m.por_dado("achievements.json", guardadas.clone());
    m.levar(std::slice::from_ref(&j));
    assert_eq!(m.dado("achievements.json"), guardadas, "nada mudou: a lista dele serve");

    std::fs::write(pasta_do_jogo(&m.raiz, &j.jogo.id).join("conquistas/cabc1.png"), "a imagem do Xbox").unwrap();
    m.levar(&[j]);
    let depois = m.dado("achievements.json");
    assert_eq!(depois["schemas"], json!({ "pack_dela": { "pack_rev": "1" }, "620": { "total": 5 } }));
    assert_eq!(depois["shortcuts"]["11"], json!({ "unlocks": { "cabc1": { "unlocked_time": 5 } } }), "solto da lista, com o que foi obtido");
    assert_eq!((&depois["shortcuts"]["12"], &depois["shortcuts"]["13"]), (&guardadas["shortcuts"]["12"], &guardadas["shortcuts"]["13"]));

    m.por_dado("achievements.json", guardadas);
    m.desfazer();
    let fim = m.dado("achievements.json");
    assert_eq!(fim["schemas"], depois["schemas"]);
    assert_eq!(fim["shortcuts"].as_object().unwrap().keys().collect::<Vec<_>>(), ["12", "13"], "só a do nosso sai");
}

#[test]
fn da_loja_com_conquistas_fica_com_a_linha_delas() {
    let mut m = Mentira::nova("linha22", true);
    let jogos = [m.com_conquistas(m.pronto("Hades", 1145360)), m.pronto("Teeworlds", 380840)];
    m.levar(&jogos);
    let fichas = m.dado("library_metadata.json");
    let da = |i: usize| &fichas[numero_novo(&jogos[i].jogo.id, &HashSet::new()).to_string()];
    assert_eq!((&da(0)["custom_override"], &da(0)["steam_appid"]), (&json!(true), &json!(1145360)), "senão o plugin a troca por uma sem a 22");
    assert!(da(0)["store_category_ids"].as_array().unwrap().contains(&json!(22)));
    assert_eq!(da(1)["custom_override"], false, "sem conquistas, segue a loja");
}

#[test]
fn o_que_a_pessoa_disse_no_plugin_vale() {
    let mut m = Mentira::nova("plugin", true);
    let (a, b) = (m.pronto("A", 111), m.pronto("B", 222));
    let (na, nb) = (numero_novo(&a.jogo.id, &HashSet::new()).to_string(), numero_novo(&b.jogo.id, &HashSet::new()).to_string());
    m.por_dado("steam_store.json", json!({ "version": 1, "mappings": [], "rejected": { &na: [111] }, "applied_artwork": { "1": { "x": 1 } } }));
    m.por_dado("playtime.json", json!({ "version": 1, "games": { &nb: { "base": 5000, "sessions": [], "last": 9, "source": "manual" } } }));
    m.levar(&[a.clone(), b.clone()]);
    let liga = m.dado("steam_store.json");
    assert!(liga["mappings"].get(&na).is_none() && liga["mappings"].get(&nb).is_some());
    assert_eq!(liga["applied_artwork"], json!({ "1": { "x": 1 } }));
    assert_eq!(m.dado("library_metadata.json")[&na]["custom_override"], true, "sem a ligação, a ficha é a que vale");
    assert_eq!(m.dado("playtime.json")["games"][&nb]["base"], 5000);
    // Escolhido pela pessoa no Matrix: a recusa antiga não vale mais.
    let mut a2 = a.clone();
    Arc::make_mut(&mut a2.ficha).escolhido = true;
    m.levar(&[a2, b]);
    assert_eq!(m.dado("steam_store.json")["mappings"][&na]["source"], "manual");
    m.desfazer();
    assert_eq!(m.dado("playtime.json")["games"][&nb]["base"], 5000);
    assert_eq!(m.dado("steam_store.json")["rejected"], json!({ &na: [111] }));
}

#[test]
fn o_tempo_de_jogo_nao_conta_duas_vezes() {
    let mut m = Mentira::nova("tempo", true);
    let mut x = m.pronto("A", 0);
    m.levar(&[x.clone()]);
    let k = numero_novo(&x.jogo.id, &HashSet::new()).to_string();
    // A Steam abriu o jogo por 30 minutos; o plugin e o Matrix contaram os mesmos 30.
    let mut t = m.dado("playtime.json");
    t["games"][&k]["sessions"] = json!([[1_700_010_000, 1_700_011_800]]);
    t["games"][&k]["last"] = json!(1_700_011_800);
    m.por_dado("playtime.json", t);
    (x.jogo.minutos, x.jogo.ultimo) = (120, 1_700_011_800);
    m.levar(&[x.clone()]);
    assert_eq!(m.dado("playtime.json")["games"][&k]["base"], 90);
    // O Matrix contou mais 60 por fora.
    x.jogo.minutos = 180;
    m.levar(&[x]);
    assert_eq!(m.dado("playtime.json")["games"][&k]["base"], 150);
}

#[test]
fn registros_se_fundem_sem_perder_o_do_plugin() {
    let v = |t: &str| serde_json::from_str::<Value>(t).unwrap();
    let antes = [v(r#"{"title":"A","genres":[],"velho":1}"#)];
    // O Lua grava lista vazia como mapa, e o plugin acrescenta campos.
    let atual = v(r#"{"title":"A","genres":{},"velho":1.0,"fetched_at":7}"#);
    assert_eq!(fundir(Some(&atual), &antes, Some(&v(r#"{"title":"B","genres":[]}"#))), Fusao::Grava(v(r#"{"title":"B","genres":{},"fetched_at":7}"#)));
    assert_eq!(fundir(Some(&atual), &antes, None), Fusao::Apaga);
    let mexido = v(r#"{"title":"Outro","genres":{},"velho":1}"#);
    assert_eq!(fundir(Some(&mexido), &antes, Some(&antes[0])), Fusao::Fica);
    assert_eq!(fundir(Some(&mexido), &antes, None), Fusao::Fica);
    assert_eq!(fundir(None, &antes, None), Fusao::Fica);
}

#[test]
fn obtidas_so_grava_quando_muda() {
    let m = Mentira::nova("obtidas", false);
    let x = m.com_conquistas(m.pronto("A", 0));
    assert!(gravar_obtidas(&m.raiz, &x) && !gravar_obtidas(&m.raiz, &x));
    let v: Value = serde_json::from_slice(&std::fs::read(obtidas(&m.raiz, &x.jogo.id)).unwrap()).unwrap();
    assert_eq!(v, json!({ "achievements": { "cabc1": 1_650_000_000, "cabc2": true } }));
}

/// O arquivo de atalhos deste PC volta byte a byte (só leitura): `MATRIX_VDF=<arquivo>`.
#[test]
#[ignore = "lê um arquivo de fora"]
fn o_arquivo_de_verdade_vai_e_volta() {
    let b = std::fs::read(std::env::var_os("MATRIX_VDF").expect("MATRIX_VDF")).unwrap();
    assert_eq!(crate::atalhos::gravar_vdf(&crate::atalhos::ler_vdf(&b).unwrap()), b);
}
