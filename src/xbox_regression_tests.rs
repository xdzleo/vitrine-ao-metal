use super::*;

#[test]
fn session_validation_must_match_the_connected_account() {
    use crate::xbox_session::Health;
    let same = validate::ValidatedProfile { gamertag: Some("Example".into()), xuid: Some("123".into()) };
    assert_eq!(checked_account_health("123", Some(&same)), Health::Validated);
    assert_eq!(checked_account_health("456", Some(&same)), Health::Rejected);
    assert_eq!(checked_account_health("123", None), Health::Rejected);
    assert_eq!(checked_account_health("", None), Health::Rejected);
}
use crate::library::{Library, Source, Completion};

#[test]
fn perfil_peoplehub_preserva_nome_foto_e_pontuacao_do_xuid() {
    let profile = serde_json::from_str(include_str!("../vendor/xau-rs/tests/fixtures/profile_full.json")).unwrap();
    let mut out = Snapshot::default();
    apply_profile(&mut out,&profile,"2535447442375878");
    assert_eq!(out.gamertag.as_deref(),Some("DrierSolid3013"));
    assert_eq!(out.gamerscore,"0");
    assert!(out.avatar_url.starts_with("https://"));
    let f = ficha_de(&profile, "2535447442375878").unwrap();
    assert_eq!((f.gamerscore, f.estrelas), (0, 5));
    assert!(ficha_de(&profile, "1").is_none(), "nunca a de outra pessoa");
}

#[test]
fn resposta_de_outro_xuid_ou_parcial_nao_apaga_perfil() {
    let mut out = Snapshot { gamertag:Some("MeuNome".into()), gamerscore:"123456".into(),avatar_url:"https://example.invalid/me.png".into(),..Default::default() };
    let wrong = serde_json::from_str(r#"{"people":[{"xuid":"other","gamertag":"Wrong","gamerScore":"10"}]}"#).unwrap();
    apply_profile(&mut out,&wrong,"me");
    let partial = serde_json::from_str(r#"{"people":[{"xuid":"me","gamertag":"MeuNomeNovo","gamerScore":"invalid"}]}"#).unwrap();
    apply_profile(&mut out,&partial,"me");
    assert_eq!(out.gamertag.as_deref(),Some("MeuNomeNovo"));
    assert_eq!(out.gamerscore,"123456");
    assert_eq!(out.avatar_url,"https://example.invalid/me.png");
}

#[test]
fn atualizacao_xbox_nao_apaga_steam_alvos_ou_favoritos() {
    let mut lib = Library::default();
    let steam = lib.push("Steam",Source::Steam,180,42);
    lib.favorite[steam]=true; lib.completion[steam]=Completion::Playing;
    lib.set_target(steam,"steam://rungameid/42"); lib.set_cover_key(steam,"steam-cover"); lib.cover[steam]=7;
    let old=lib.push("Xbox",Source::Xbox,0,42); lib.favorite[old]=true;
    let games=vec![Entry{title_id:42,name:"Xbox".into(),launch_target:"shell:appsFolder\\installed!Game".into(),unlocked:3,total:12,..Default::default()}];
    merge_library(&mut lib,&games,true);
    assert_eq!(lib.len(),2); assert_eq!(lib.target(0),"steam://rungameid/42");
    assert_eq!(lib.cover[0],7); assert!(lib.favorite[0]); assert!(lib.favorite[1]);
    assert_eq!(lib.unlocked[1],3); assert_eq!(lib.total[1],12);
    merge_library(&mut lib,&games,true);
    assert_eq!(lib.len(),2);
    merge_library(&mut lib,&[],false);
    assert_eq!(lib.len(),1); assert_eq!(lib.source[0],Source::Steam);
}

#[test]
fn troca_de_conta_nao_herda_favorito_xbox() {
    let mut lib=Library::default(); let i=lib.push("Jogo",Source::Xbox,0,9); lib.favorite[i]=true;
    merge_library(&mut lib,&[Entry{title_id:9,name:"Jogo".into(),launch_target:"shell:appsFolder\\installed!Game".into(),..Default::default()}],false);
    assert!(!lib.favorite[0]);
}

#[test]
fn conquista_usa_icone_e_recompensa_corretos() {
    let a=serde_json::from_str(r#"{"id":"12","name":"Segredo","isSecret":true,"progressState":"Achieved","description":"Descrição","mediaAssets":[{"type":"Other","url":"https://example.invalid/other"},{"type":"Icon","url":"https://example.invalid/icon"}],"rewards":[{"type":"Gamerscore","value":"25"}],"progression":{"timeUnlocked":"2026-09-07T10:00:00Z"}}"#).unwrap();
    let out=map_achievement(a);
    assert_eq!(out.icon_url,"https://example.invalid/icon"); assert_eq!(out.gamerscore,25);
    assert!(out.unlocked); assert!(!out.secret); assert_eq!(out.unlocked_on,"2026-09-07");
}

#[test]
fn historico_xbox_so_adiciona_instalacao_confirmada() {
    let mut lib=Library::default();
    lib.push("Steam instalado",Source::Steam,0,10);
    let history = [
        Entry { title_id:20,name:"Só na conta".into(),pfn:"PackageClaimedByAPI".into(),..Default::default() },
        Entry { title_id:30,name:"Instalado".into(),launch_target:"shell:appsFolder\\LocalGame!StartGame".into(),..Default::default() }
    ];
    merge_library(&mut lib,&history,true);
    assert_eq!(lib.len(),2);
    assert_eq!(lib.title(1),"Instalado");
    assert_eq!(lib.target(1),"shell:appsFolder\\LocalGame!StartGame");
    assert!(!lib.title_id.contains(&20));
}

#[test]
fn biblioteca_favoritos_e_recentes_nao_misturam_catalogo() {
    use crate::library::Mode;
    let mut lib=Library::default();
    for source in [Source::Steam,Source::Xbox,Source::Local,Source::Catalogue] {
        let i=lib.push("Jogo",source,60,0); lib.favorite[i]=true;
    }
    let order=lib.sorted_by_title();
    for mode in [Mode::All,Mode::Favorites,Mode::Recent] {
        assert_eq!(lib.filtered(&order,"",mode,None,None).len(),3);
        assert_eq!(lib.filtered(&order,"",mode,Some(Source::Catalogue),None),vec![3]);
    }
}
