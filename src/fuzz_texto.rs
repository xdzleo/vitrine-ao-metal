//! Estresse das funções que mexem com nomes e textos de fora (jogos, arquivos, catálogos,
//! links). Com `panic = "abort"` no build de release, um panic em qualquer uma delas fecha o
//! painel inteiro: foi assim com a tradução árabe do DRIVE Rally na 1.19.10. Aqui cada
//! função recebe milhares de textos que misturam os marcadores que ela procura com letras
//! de mais de um byte, e a primeira entrada que a derruba é mostrada.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// Pedaços que as funções procuram, e letras que mudam de tamanho em bytes ou ao virar
/// minúscula (İ, K de Kelvin, ẞ), combinantes e o caractere de troca do `from_utf8_lossy`.
const PEDACOS: &[&str] = &[
    "a", "Z", "x", "0", "1", "9", " ", "  ", "-", "_", ".", ",", ":", ";", "/", "\\", "[", "]", "(", ")",
    "\"", "'", "=", "&", "#", "%", "%2", "%zz", "?", "*", "\n", "\r\n", "\t", "<", ">", "!",
    " v1.2", " v", "-v3", " build ", " repack", " - ", " – ", " — ", " [", " (", ")", ", The", " aka ",
    " edition", " Edition", "1998 Edition", "Download ", "2024 - ", " + ", "DLC", " update ",
    "&#x41;", "&#65;", "&amp;", "&#xZZ;", "&;", "xt=urn:btih:", "magnet:?", "btih:", "https://", "http://",
    "steam://rungameid/", "file:///", "C:\\", "0100A0D004FB0800", "0400486024DEC000", "[v131072]",
    ".nsp", ".xci", ".zip", ".exe", ".bin", "fg-01.bin", "setup.exe", "Installation process succeeded",
    "=\"", "\"\"", "{", "}", "[[", "]]", "$Number$", "$Number%05d$", "api_name", "HAC-", "PublisherDisplayName=\"",
    "é", "ü", "ç", "ã", "ا", "ع", "ب", "日本", "語", "🎮", "👍🏽", "İ", "\u{212A}", "ẞ", "ǅ", "ﬀ",
    "\u{0301}", "\u{FFFD}", "\u{200B}", "\u{FEFF}", "Ω", "ß", "Σ", "ς",
];

/// Gerador fixo (xorshift): a mesma rodada sempre, para a falha poder ser repetida.
struct Sorteio(u64);
impl Sorteio {
    fn proximo(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn texto(&mut self) -> String {
        let n = (self.proximo() % 40) as usize;
        (0..n).map(|_| PEDACOS[(self.proximo() % PEDACOS.len() as u64) as usize]).collect()
    }
}

type Alvo = (&'static str, Box<dyn Fn(&str, &str)>);

fn alvos() -> Vec<Alvo> {
    macro_rules! um {
        ($nome:expr, |$a:ident| $corpo:expr) => {
            ($nome, Box::new(|$a: &str, _b: &str| { let _ = $corpo; }) as Box<dyn Fn(&str, &str)>)
        };
    }
    macro_rules! dois {
        ($nome:expr, |$a:ident, $b:ident| $corpo:expr) => {
            ($nome, Box::new(|$a: &str, $b: &str| { let _ = $corpo; }) as Box<dyn Fn(&str, &str)>)
        };
    }
    vec![
        um!("emulators::switch_extra", |a| crate::emulators::switch_extra_publico(a)),
        um!("emulators::system_of", |a| crate::emulators::system_of(a)),
        um!("aparelhos::id_do_caminho", |a| crate::aparelhos::id_do_caminho(a)),
        um!("atalhos::nome_base", |a| crate::atalhos::nome_base(a).len()),
        um!("bridge_model::bounded", |a| crate::bridge_model::bounded(a, 7)),
        um!("classic_art::is_key", |a| crate::classic_art::is_key(a)),
        um!("crack_hv::respondido", |a| crate::crack_hv::respondido(a, false)),
        um!("debrid::sem_segredo", |a| crate::debrid::sem_segredo(a)),
        um!("deep_link::fontes_do_link", |a| crate::deep_link::fontes_do_link(a)),
        um!("download_cli::valid_uri", |a| crate::download_cli::valid_uri(a)),
        um!("extras_console::ler_conquistas", |a| crate::extras_console::ler_conquistas(a).len()),
        um!("hatch::primeira_parte", |a| crate::hatch::primeira_parte(a)),
        um!("instalador::sucesso_no_log", |a| crate::instalador::sucesso_no_log(a)),
        um!("instalador::extra", |a| { let _ = crate::instalador::extra(a); }),
        um!("instalador::ultimo_extra", |a| crate::instalador::ultimo_extra(a)),
        um!("instalador::faltou_arquivo_temporario", |a| crate::instalador::faltou_arquivo_temporario(a)),
        um!("instalador::componentes_do_inf", |a| crate::instalador::componentes_do_inf(a)),
        um!("instalador::extra_de_sistema", |a| crate::instalador::extra_de_sistema(a)),
        um!("instalador::pasta_do_log", |a| crate::instalador::pasta_do_log(a)),
        um!("instalador::nao_e_o_jogo", |a| crate::instalador::nao_e_o_jogo(a)),
        um!("installed::parse_vdf", |a| crate::installed::parse_vdf(a).len()),
        um!("installed::is_playable_local_target", |a| crate::installed::is_playable_local_target(a)),
        um!("launch::e_endereco", |a| crate::launch::e_endereco(a)),
        um!("launchbox_fichas::plataforma_do_codigo", |a| crate::launchbox_fichas::plataforma_do_codigo(a)),
        um!("launchbox_fichas::data_por_extenso", |a| crate::launchbox_fichas::data_por_extenso(a)),
        um!("layout::rotulo_local", |a| crate::layout::rotulo_local(a)),
        um!("layout::cover_colors", |a| { let _ = crate::layout::cover_colors(a); }),
        um!("library::console_do_codigo", |a| crate::library::console_do_codigo(a)),
        um!("mods_screen::parece_chave", |a| crate::mods_screen::parece_chave(a)),
        um!("perfil::miniatura", |a| crate::perfil::miniatura(a)),
        um!("processos::protegido", |a| crate::processos::protegido(a)),
        um!("queue::identidade", |a| crate::queue::identidade(a)),
        um!("queue::infohash_de_magnet", |a| crate::queue::infohash_de_magnet(a)),
        um!("queue::route_of", |a| { let _ = crate::queue::route_of(a); }),
        um!("queue::degraus_de", |a| crate::queue::degraus_de(a, true).len()),
        um!("queue::debrid_serve", |a| crate::queue::debrid_serve(a)),
        um!("queue::slots_from", |a| crate::queue::slots_from(a)),
        um!("queue::wanted_file", |a| crate::queue::wanted_file(a)),
        um!("queue::parse", |a| crate::queue::parse(a).is_ok()),
        dois!("recomp::casa", |a, b| crate::recomp::casa(a, b)),
        dois!("recomp::parece", |a, b| crate::recomp::parece(a, b)),
        um!("recomp::passo_da_linha", |a| crate::recomp::passo_da_linha(a)),
        um!("renodx::normalizar", |a| crate::renodx::normalizar(a)),
        um!("renodx::sem_edicao", |a| crate::renodx::sem_edicao(a)),
        um!("renodx::ler_mods_md", |a| crate::renodx::ler_mods_md(a).len()),
        um!("renodx::tecla_do_overlay", |a| crate::renodx::tecla_do_overlay(a)),
        um!("sources::local_path", |a| crate::sources::local_path(a)),
        um!("steam::normalize", |a| crate::steam::normalize(a)),
        um!("steam::strip_repack_noise", |a| crate::steam::strip_repack_noise(a)),
        um!("steam::chave", |a| crate::steam::chave(a)),
        um!("steam::candidatos", |a| crate::steam::candidatos(a)),
        um!("steam::sem_prefixo", |a| crate::steam::sem_prefixo(a)),
        dois!("steam::mesmo_jogo", |a, b| crate::steam::mesmo_jogo(a, b)),
        um!("steam::appid_da_capa", |a| crate::steam::appid_da_capa(a)),
        um!("steam_account::normalize_achievement", |a| crate::steam_account::normalize_achievement(a)),
        dois!("steam_overlay::com_valor", |a, b| crate::steam_overlay::com_valor(a, b)),
        um!("update_store::version", |a| crate::update_store::version(a).is_ok()),
        um!("update_store::file_name", |a| crate::update_store::file_name(a)),
        um!("xbox_loja::pasta_do_jogo", |a| crate::xbox_loja::pasta_do_jogo(a)),
        um!("xbox_loja::pagina_no_app_xbox", |a| crate::xbox_loja::pagina_no_app_xbox(a)),
        um!("xbox_social::hora_local", |a| crate::xbox_social::hora_local(a)),
        um!("xbox_windows::falha_de_rede", |a| crate::xbox_windows::falha_de_rede(a)),
        um!("conquistas_extra::parse_community", |a| crate::conquistas_extra::parse_community_publico(a)),
    ]
}

#[test]
fn nenhuma_funcao_de_texto_derruba_o_painel() {
    let rodadas: usize = std::env::var("VITRINE_FUZZ_RODADAS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut falhas = Vec::new();
    for (nome, f) in alvos() {
        let mut s = Sorteio(0x9E37_79B9_7F4A_7C15 ^ nome.len() as u64);
        for _ in 0..rodadas {
            let (a, b) = (s.texto(), s.texto());
            if catch_unwind(AssertUnwindSafe(|| f(&a, &b))).is_err() {
                // A mensagem do panic, com a linha, para o relatório.
                std::panic::set_hook(Box::new(|info| eprintln!("    {info}")));
                eprintln!("{nome}({a:?}, {b:?}):");
                let _ = catch_unwind(AssertUnwindSafe(|| f(&a, &b)));
                std::panic::set_hook(Box::new(|_| {}));
                falhas.push(nome);
                break;
            }
        }
    }
    std::panic::set_hook(anterior);
    assert!(falhas.is_empty(), "funções que caíram: {falhas:?}");
}
