//! O PERFIL DO XBOX INTEIRO, BAIXADO: todos os jogos da conta e todas as conquistas de
//! cada um, como a aba "Jogos" do perfil no console.
//!
//! COMO BAIXA (o mesmo caminho do `xau scan`): a lista de títulos do histórico (TitleHub)
//! dá, por jogo, conquistas obtidas e totais e o placar; a varredura do perfil
//! (`achievements?unlockedOnly=false`, paginada e em paralelo pelo xau-core) traz TODAS
//! as conquistas de TODOS os jogos de uma vez — as obtidas com data, as que faltam também.
//! São poucas páginas de mil em vez de uma consulta por jogo.
//!
//! O QUE FICA GUARDADO: `%LOCALAPPDATA%\Vitrine\perfil-xbox.json`. O painel abre na hora
//! com o que já foi baixado e se atualiza por cima quando a varredura nova termina.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Uma conquista no perfil.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Conquista {
    pub id: String,
    pub nome: String,
    pub descricao: String,
    pub obtida: bool,
    /// "2025-03-14" quando obtida.
    pub data: String,
    /// O instante como o Xbox o disse, em UTC: põe em ordem as do mesmo dia. Vazio nos
    /// perfis guardados antes de ele existir.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub instante: String,
    pub gs: u32,
    pub secreta: bool,
    pub icone: String,
    /// Quantos por cento dos jogadores têm, quando o Xbox diz.
    pub raridade: f32,
}

impl Conquista {
    /// Quantos por cento dos jogadores têm; `None` quando o Xbox não disse.
    pub fn pct(&self) -> Option<f32> {
        (self.raridade >= 0.0).then_some(self.raridade)
    }
}

/// Um jogo do perfil, com o resumo e a lista inteira de conquistas.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Jogo {
    pub title_id: u64,
    pub nome: String,
    pub imagem: String,
    pub obtidas: u32,
    pub total: u32,
    pub gs: u32,
    pub gs_total: u32,
    /// "2025-03-14T20:11:00Z": a última vez que jogou. Ordena a lista.
    pub ultimo: String,
    /// O console, nos jogos do RetroAchievements ("Super Nintendo"). Vazio no Xbox.
    pub plataforma: String,
    /// Jogo de Xbox 360: a lista vem do serviço antigo, só com as obtidas.
    pub x360: bool,
    pub conquistas: Vec<Conquista>,
}

impl Jogo {
    /// 0 a 100, pelo placar (como o console); sem placar, pelas conquistas.
    pub fn porcento(&self) -> u32 {
        if self.gs_total > 0 {
            (self.gs as u64 * 100 / self.gs_total as u64) as u32
        } else if self.total > 0 {
            (self.obtidas as u64 * 100 / self.total as u64) as u32
        } else {
            0
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Perfil {
    pub xuid: String,
    pub gamertag: String,
    pub gamerscore: String,
    pub avatar: String,
    /// Quando foi baixado, "07/11/2026 14:02".
    pub baixado_em: String,
    pub jogos: Vec<Jogo>,
    /// A conta do RetroAchievements e os jogos dela. Vazios sem conta.
    pub retro_usuario: String,
    pub retro: Vec<Jogo>,
}

impl Perfil {
    pub fn conquistas_obtidas(&self) -> u32 {
        self.jogos.iter().map(|j| j.obtidas).sum()
    }
    pub fn completos(&self) -> usize {
        self.jogos.iter().filter(|j| j.total > 0 && j.obtidas >= j.total).count()
    }
}

fn arquivo() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("perfil-xbox.json")
}

fn arquivo_varredura() -> PathBuf {
    arquivo().with_extension("scan_cache")
}

/// O perfil guardado. Com `xuid`, só se for desta conta.
pub fn carregar(xuid: &str) -> Option<Perfil> {
    let texto = std::fs::read_to_string(arquivo()).ok()?;
    let mut p: Perfil = serde_json::from_str(&texto).ok()?;
    sem_listas_de_360_velhas(&mut p.jogos);
    (xuid.is_empty() || p.xuid.is_empty() || p.xuid == xuid).then_some(p)
}

/// O número de um jogo de Xbox 360 que está no perfil guardado, pelo nome. O perfil escreve "DBZ"
/// onde o resto do mundo escreve "Dragon Ball Z".
pub fn numero_do_360(nome: &str) -> Option<u32> { no_perfil_do_360(&carregar("")?.jogos, nome) }

fn no_perfil_do_360(jogos: &[Jogo], nome: &str) -> Option<u32> {
    let chave = |n: &str| n.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>().replace("dbz", "dragonballz");
    let quero = Some(chave(nome)).filter(|c| !c.is_empty())?;
    jogos.iter().find(|j| j.x360 && chave(&j.nome) == quero).and_then(|j| u32::try_from(j.title_id).ok())
}

/// As listas de 360 guardadas antes de `lista_360` vinham com TODAS as conquistas obtidas e
/// a data-padrão de 2002 (a do catálogo): saem, e voltam certas quando o jogo for aberto ou
/// o perfil baixado de novo. A lista nova nunca guarda essa data.
fn sem_listas_de_360_velhas(jogos: &mut [Jogo]) {
    for j in jogos.iter_mut().filter(|j| j.x360 && j.conquistas.iter().any(|c| c.data.starts_with(DATA_DO_CATALOGO))) {
        j.conquistas.clear();
    }
}

/// A "data de obtenção" que o catálogo de 360 põe em toda conquista (o lançamento do Xbox
/// Live): não é data de nada.
const DATA_DO_CATALOGO: &str = "2002-11-15";

/// O fuso deste computador (`None`) ou um dado (o teste).
type Fuso<'a> = Option<&'a windows::Win32::System::Time::TIME_ZONE_INFORMATION>;

/// O dia ("aaaa-mm-dd") de um instante do Xbox ("2026-12-21T01:30:00.0000000Z", em UTC) NO
/// FUSO DESTE COMPUTADOR. Cortar o texto no `T` dava o dia de Londres: no Brasil, toda
/// conquista ganha depois das 21h aparecia com a data do dia seguinte.
pub fn dia_local(instante: &str) -> String {
    dia_no_fuso(instante, None)
}

fn dia_no_fuso(instante: &str, fuso: Fuso) -> String {
    let cru = instante.split('T').next().unwrap_or("");
    // Sem data de verdade (ver quem chama): fica como veio, para ser reconhecida.
    if cru.starts_with("0001") || cru.starts_with(DATA_DO_CATALOGO) {
        return cru.to_owned();
    }
    let local = || {
        let n: Vec<u16> = instante.split(['-', 'T', ':', '.', 'Z', '+']).take(6).map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let [ano, mes, dia, hora, minuto, segundo] = n[..] else { return None };
        let utc = windows::Win32::Foundation::SYSTEMTIME { wYear: ano, wMonth: mes, wDay: dia, wHour: hora, wMinute: minuto, wSecond: segundo, ..Default::default() };
        no_fuso(&utc, fuso)
    };
    local().map_or_else(|| cru.to_owned(), |l| format!("{:04}-{:02}-{:02}", l.wYear, l.wMonth, l.wDay))
}

fn no_fuso(utc: &windows::Win32::Foundation::SYSTEMTIME, fuso: Fuso) -> Option<windows::Win32::Foundation::SYSTEMTIME> {
    let mut local = Default::default();
    unsafe { windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime(fuso.map(|f| f as *const _), utc, &mut local).ok()? };
    Some(local)
}

/// "dd/mm/aaaa" de segundos Unix, no fuso deste computador.
pub fn dia_br(segundos: u64) -> String {
    dia_br_no_fuso(segundos, None)
}

fn hora_local(segundos: u64, fuso: Fuso) -> Option<windows::Win32::Foundation::SYSTEMTIME> {
    use windows::Win32::{Foundation::FILETIME, System::Time::FileTimeToSystemTime};
    let ticks = segundos.saturating_add(11_644_473_600).saturating_mul(10_000_000);
    let mut utc = Default::default();
    let lido = unsafe { FileTimeToSystemTime(&FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 }, &mut utc) };
    lido.ok().and_then(|()| no_fuso(&utc, fuso))
}

fn dia_br_no_fuso(segundos: u64, fuso: Fuso) -> String {
    match hora_local(segundos, fuso) {
        Some(l) => format!("{:02}/{:02}/{:04}", l.wDay, l.wMonth, l.wYear),
        None => String::new(),
    }
}

/// A conquista do Xbox One/Series foi tirada da conta (`isRevoked`): não conta como obtida.
pub(crate) fn revogada(a: &xau_core::models::Achievement) -> bool {
    a.is_revoked.as_deref().is_some_and(|r| r.eq_ignore_ascii_case("true") || r == "1")
}

pub fn guardar(p: &Perfil) {
    let caminho = arquivo();
    if let Some(pasta) = caminho.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    if let Ok(json) = serde_json::to_vec(p) {
        let tmp = caminho.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(tmp, caminho);
        }
    }
}

/// Idade do arquivo guardado, em segundos; `None` se não existe.
pub fn idade() -> Option<u64> {
    let m = std::fs::metadata(arquivo()).ok()?.modified().ok()?;
    Some(m.elapsed().map(|d| d.as_secs()).unwrap_or(0))
}

pub fn conquista_de(a: &xau_core::models::Achievement) -> Conquista {
    // REVOGADA NÃO É OBTIDA, como na ficha (`xbox::map_achievement`): o perfil a contava.
    let obtida = a.progress_state.eq_ignore_ascii_case("Achieved") && !revogada(a);
    let gs = a
        .rewards
        .iter()
        .find(|r| r.ty.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("Gamerscore")))
        .and_then(|r| r.value.as_deref())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let icone = a
        .media_assets
        .iter()
        .find(|m| m.ty.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("Icon")) && m.url.is_some())
        .or_else(|| a.media_assets.iter().find(|m| m.url.is_some()))
        .and_then(|m| m.url.clone())
        .unwrap_or_default();
    let data = if obtida {
        a.progression.as_ref().and_then(|p| p.time_unlocked.as_deref()).map(dia_local).unwrap_or_default()
    } else {
        String::new()
    };
    let secreta = a.is_secret && !obtida;
    Conquista {
        id: a.id.clone(),
        nome: a.name.clone(),
        descricao: if obtida { a.description.clone() } else { a.locked_description.clone().filter(|d| !d.is_empty()).or_else(|| a.description.clone()) }.unwrap_or_default(),
        obtida,
        // A data "0001-01-01" é como o Xbox diz "sem data".
        instante: if data.is_empty() || data.starts_with("0001") { String::new() } else { a.progression.as_ref().and_then(|p| p.time_unlocked.clone()).unwrap_or_default() },
        data: if data.starts_with("0001") { String::new() } else { data },
        gs,
        secreta,
        icone,
        raridade: a.rarity.as_ref().and_then(|r| r.current_percentage.as_deref()).and_then(|p| p.parse().ok()).unwrap_or(-1.0),
    }
}

/// Junta o resumo dos títulos com as conquistas da varredura.
///
/// O resumo manda nas contagens (é o que o console mostra); a varredura entra com a lista.
/// Jogo que só aparece na varredura (sem resumo) entra com as contagens tiradas dela.
/// Fica fora o que não tem conquista nenhuma (aplicativos, demos).
pub fn montar(titulos: Vec<Jogo>, varredura: Vec<(u64, String, Conquista)>) -> Vec<Jogo> {
    let mut por_titulo: HashMap<u64, (String, Vec<Conquista>)> = HashMap::new();
    for (id, nome, c) in varredura {
        let e = por_titulo.entry(id).or_insert_with(|| (nome, Vec::new()));
        e.1.push(c);
    }
    let mut jogos = Vec::with_capacity(titulos.len());
    for mut j in titulos {
        if let Some((_, lista)) = por_titulo.remove(&j.title_id) {
            j.conquistas = lista;
        }
        if j.total == 0 && !j.conquistas.is_empty() {
            j.total = j.conquistas.len() as u32;
            j.obtidas = j.conquistas.iter().filter(|c| c.obtida).count() as u32;
            j.gs_total = j.conquistas.iter().map(|c| c.gs).sum();
            j.gs = j.conquistas.iter().filter(|c| c.obtida).map(|c| c.gs).sum();
        }
        jogos.push(j);
    }
    for (id, (nome, lista)) in por_titulo {
        if id == 0 || lista.is_empty() {
            continue;
        }
        let ultimo = lista.iter().filter(|c| c.obtida).map(|c| c.data.clone()).max().unwrap_or_default();
        jogos.push(Jogo {
            title_id: id,
            nome,
            obtidas: lista.iter().filter(|c| c.obtida).count() as u32,
            total: lista.len() as u32,
            gs: lista.iter().filter(|c| c.obtida).map(|c| c.gs).sum(),
            gs_total: lista.iter().map(|c| c.gs).sum(),
            ultimo,
            conquistas: lista,
            ..Default::default()
        });
    }
    jogos.retain(|j| j.total > 0);
    for j in &mut jogos {
        ordenar_conquistas(&mut j.conquistas);
    }
    // Como no console: o jogado por último no alto.
    jogos.sort_by(|a, b| b.ultimo.cmp(&a.ultimo).then_with(|| a.nome.cmp(&b.nome)));
    jogos
}

/// As obtidas primeiro, a mais recente na frente; depois as que faltam, as secretas no fim.
pub fn ordenar_conquistas(lista: &mut [Conquista]) {
    lista.sort_by(|a, b| b.obtida.cmp(&a.obtida).then(b.data.cmp(&a.data)).then(b.instante.cmp(&a.instante)).then(a.secreta.cmp(&b.secreta)));
}

/// As últimas `n` conquistas da conta, a mais nova na frente: o ícone de cada uma. É a grade
/// que o Xbox 360 mostra ao lado do avatar. As de 360 não têm ícone e ficam de fora.
///
/// `daqui` são as que o Tungsten viu sair (`celular::conquistas_recentes`, já em ordem): as
/// mais novas que o perfil baixado entram na frente, porque ele ainda não sabe delas.
pub fn ultimas_conquistas(p: Option<&Perfil>, daqui: &[crate::celular::Recente], n: usize) -> Vec<String> {
    let baixado = p.map(|p| em_ordem(&p.baixado_em)).unwrap_or_default();
    let mut out: Vec<String> = daqui.iter().filter(|r| !r.icone.is_empty() && minuto_local(r.quando / 1000) > baixado).map(|r| r.icone.clone()).take(n).collect();
    let mut do_xbox: Vec<&Conquista> = p.into_iter().flat_map(|p| &p.jogos).flat_map(|j| &j.conquistas).filter(|c| c.obtida && !c.icone.is_empty() && !c.data.is_empty()).collect();
    do_xbox.sort_by(|a, b| b.data.cmp(&a.data).then_with(|| b.instante.cmp(&a.instante)));
    for c in do_xbox {
        if out.len() >= n { break; }
        if !out.contains(&c.icone) { out.push(c.icone.clone()); }
    }
    out
}

/// "23/12/2026 23:56" (`agora`) como "2026-12-23 23:56", que se compara como texto.
fn em_ordem(quando: &str) -> String {
    let (dia, hora) = quando.split_once(' ').unwrap_or((quando, ""));
    let mut d = dia.split('/');
    match (d.next(), d.next(), d.next()) {
        (Some(d), Some(m), Some(a)) => format!("{a}-{m}-{d} {hora}"),
        _ => String::new(),
    }
}

/// Segundos Unix como "2026-12-23 23:56", no fuso deste computador.
fn minuto_local(segundos: u64) -> String {
    match hora_local(segundos, None) {
        Some(l) => format!("{:04}-{:02}-{:02} {:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute),
        None => String::new(),
    }
}

/// A capa da loja Microsoft em 256 px (26 KB em vez de ~100 KB) e por https.
pub fn miniatura(url: &str) -> String {
    if url.contains("store-images.s-microsoft.com") && !url.contains('?') {
        format!("{}?w=256&h=256&q=90&format=jpg", url.replacen("http://", "https://", 1))
    } else {
        url.to_owned()
    }
}

/// Os jogos do resumo de títulos (TitleHub).
pub fn jogos_dos_titulos(lista: &xau_core::models::TitlesList) -> Vec<Jogo> {
    lista
        .titles
        .iter()
        .filter_map(|t| {
            let id: u64 = t.title_id.as_deref()?.parse().ok()?;
            let a = t.achievement.as_ref();
            Some(Jogo {
                title_id: id,
                nome: t.name.clone().unwrap_or_default(),
                imagem: miniatura(t.display_image.as_deref().unwrap_or("")),
                obtidas: a.map_or(0, |a| a.current_achievements.max(0) as u32),
                total: a.map_or(0, |a| a.total_achievements.max(0) as u32),
                gs: a.map_or(0, |a| a.current_gamerscore.max(0) as u32),
                gs_total: a.map_or(0, |a| a.total_gamerscore.max(0) as u32),
                ultimo: t.title_history.as_ref().and_then(|h| h.last_time_played.clone()).unwrap_or_default(),
                conquistas: Vec::new(),
                plataforma: String::new(),
                x360: t.devices.iter().any(|d| d.eq_ignore_ascii_case("Xbox360")),
            })
        })
        .collect()
}

/// Baixa o perfil inteiro: o Xbox (com sessão) e o RetroAchievements (com conta).
/// `progresso(0..=100, etapa)` é chamado a cada passo. O que já estava guardado de uma
/// parte fica quando a outra não pôde ser baixada.
pub async fn baixar_tudo(
    xbox: Option<(std::sync::Arc<xau_core::xbox::XboxClient>, String)>,
    progresso: impl Fn(u8, &str) + Send + Sync + Clone + 'static,
) -> Result<Perfil, String> {
    let xuid = xbox.as_ref().map(|x| x.1.clone()).unwrap_or_default();
    let mut perfil = carregar(&xuid).unwrap_or_default();
    let retro_antes = perfil.retro.clone();
    let mut erro = None;
    let ra = crate::conquistas_extra::ra_session();
    // Com as duas contas, o Xbox vai de 0 a 80% e o RetroAchievements de 80 a 100.
    let teto = if ra.is_some() { 80u8 } else { 100 };
    if let Some((client, xuid)) = xbox {
        let p = progresso.clone();
        match baixar(&client, &xuid, move |pct, etapa| p((pct as u32 * teto as u32 / 100) as u8, etapa)).await {
            Ok(x) => {
                let (retro_usuario, retro) = (std::mem::take(&mut perfil.retro_usuario), std::mem::take(&mut perfil.retro));
                perfil = Perfil { retro_usuario, retro, ..x };
            }
            Err(e) => erro = Some(format!("Xbox: {e}")),
        }
    }
    match ra {
        Some(sessao) => {
            let p = progresso.clone();
            match baixar_retro(&sessao, retro_antes, move |pct, etapa| p(teto + (pct as u32 * (100 - teto) as u32 / 100) as u8, etapa)).await {
                Ok(jogos) => {
                    perfil.retro_usuario = sessao.user.clone();
                    perfil.retro = jogos;
                }
                Err(e) => erro = Some(e),
            }
        }
        None => {
            perfil.retro_usuario.clear();
            perfil.retro.clear();
        }
    }
    if perfil.jogos.is_empty() && perfil.retro.is_empty() {
        return Err(erro.unwrap_or_else(|| "entre na conta do Xbox ou do RetroAchievements".into()));
    }
    if let Some(e) = erro {
        eprintln!("perfil: {e}");
    }
    perfil.baixado_em = agora();
    guardar(&perfil);
    progresso(100, "pronto");
    Ok(perfil)
}

/// Só o Xbox.
async fn baixar(
    client: &xau_core::xbox::XboxClient,
    xuid: &str,
    progresso: impl Fn(u8, &str) + Send + Sync + Clone + 'static,
) -> Result<Perfil, xau_core::Error> {
    progresso(2, "lendo o perfil");
    let mut perfil = Perfil { xuid: xuid.to_owned(), ..Default::default() };
    if let Ok(p) = client.get_profile(xuid).await {
        if let Some(pessoa) = p.people.iter().find(|p| p.xuid.as_deref() == Some(xuid)) {
            perfil.gamertag = pessoa.gamertag.clone().or_else(|| pessoa.unique_modern_gamertag.clone()).unwrap_or_default();
            perfil.gamerscore = pessoa.gamer_score.clone().unwrap_or_default();
            perfil.avatar = pessoa.display_pic_raw.clone().unwrap_or_default();
        }
    }
    progresso(5, "lendo a lista de jogos");
    let titulos = jogos_dos_titulos(&client.get_games_list(xuid).await?);

    progresso(10, "baixando as conquistas");
    // A varredura ocupa 10..80%; o que ela não traz (jogos de 360, jogos sem nada obtido)
    // vem jogo a jogo em 80..98%.
    let p2 = progresso.clone();
    let todas = client
        .get_all_unlocked_achievements_with_progress_resumable(
            xuid,
            false,
            Some(move |feitas: usize, total: Option<i64>| {
                if let Some(total) = total.filter(|t| *t > 0) {
                    let pct = 10 + (feitas as u64 * 70 / total as u64).min(70) as u8;
                    p2(pct, "baixando as conquistas");
                }
            }),
            Some(arquivo_varredura()),
        )
        .await?;
    // 80, e não mais: `completar` vai de 80 a 98 (com 92 a barra voltava para trás).
    progresso(80, "organizando");
    let varredura: Vec<(u64, String, Conquista)> = todas
        .iter()
        .map(|a| {
            let t = a.title_associations.first();
            let id = t.and_then(|t| t.id.as_deref()).and_then(|i| i.parse().ok()).unwrap_or(0);
            (id, t.and_then(|t| t.name.clone()).unwrap_or_default(), conquista_de(a))
        })
        .collect();
    drop(todas);
    perfil.jogos = montar(titulos, varredura);
    reaproveitar(&mut perfil.jogos, carregar(xuid).map(|p| p.jogos).unwrap_or_default());
    completar(client, xuid, &mut perfil.jogos, &progresso).await;
    progresso(100, "pronto");
    Ok(perfil)
}

/// Conquista de Xbox 360 (serviço antigo, sem ícone próprio): a do catálogo do jogo e,
/// obtida, a da lista da conta (com a data de verdade).
fn conquista_360(a: &xau_core::models::Xbox360Achievement, ganha: Option<&xau_core::models::Xbox360Achievement>) -> Conquista {
    let obtida = ganha.is_some();
    let data = ganha.map(|g| dia_local(&g.time_unlocked)).unwrap_or_default();
    let (texto, como) = (&a.description, &a.locked_description);
    // Trancada mostra como ganhar; obtida, o texto dela (como `conquista_de`). Sem um, o outro.
    let descricao = if obtida { if texto.is_empty() { como } else { texto } } else if como.is_empty() { texto } else { como };
    let raridade = a.rarity.as_ref().or(ganha.and_then(|g| g.rarity.as_ref()));
    Conquista {
        id: a.id.to_string(),
        nome: a.name.clone(),
        descricao: descricao.clone(),
        obtida,
        data: if data.starts_with("0001") || data.starts_with(DATA_DO_CATALOGO) { String::new() } else { data },
        gs: a.gamerscore.max(0) as u32,
        secreta: a.is_secret && !obtida,
        icone: String::new(),
        instante: String::new(),
        raridade: raridade.and_then(|r| r.current_percentage.as_deref()).and_then(|p| p.parse().ok()).unwrap_or(-1.0),
    }
}

/// A lista de um jogo de Xbox 360: o catálogo (`titleachievements`) com as obtidas da conta
/// por cima. O CATÁLOGO NÃO DIZ O QUE A CONTA TEM: toda conquista vem `unlocked: false` e
/// "obtida" em 2002-11-15. Cada uma era marcada obtida: Gears of War com 57 de 57 na lista e
/// 15 na contagem; no perfil da conta, 256 dos 326 jogos de 360 assim.
pub fn lista_360(catalogo: &[xau_core::models::Xbox360Achievement], obtidas: &[xau_core::models::Xbox360Achievement]) -> Vec<Conquista> {
    let ganhas: HashMap<i64, &xau_core::models::Xbox360Achievement> = obtidas.iter().filter(|a| a.unlocked).map(|a| (a.id, a)).collect();
    let no_catalogo: std::collections::HashSet<i64> = catalogo.iter().map(|a| a.id).collect();
    let mut lista: Vec<Conquista> = catalogo.iter().map(|a| conquista_360(a, ganhas.get(&a.id).copied())).collect();
    // Obtida que o catálogo não trouxe (ele falhou, ou veio cortado) entra assim mesmo.
    lista.extend(obtidas.iter().filter(|g| g.unlocked && !no_catalogo.contains(&g.id)).map(|g| conquista_360(g, Some(g))));
    lista
}

/// Os jogos que a varredura deixou sem lista, um a um: o serviço novo (lista inteira,
/// com as que faltam) e, vazio, o do Xbox 360 (as obtidas).
async fn completar(client: &xau_core::xbox::XboxClient, xuid: &str, jogos: &mut [Jogo], progresso: &(impl Fn(u8, &str) + Send + Sync)) {
    // Sem nada obtido, a lista vem quando a pessoa abrir o jogo (`lista_do_jogo`).
    let faltam: Vec<usize> = (0..jogos.len()).filter(|&i| jogos[i].conquistas.is_empty() && jogos[i].obtidas > 0).collect();
    let total = faltam.len().max(1);
    let mut feitos = 0usize;
    // Seis de cada vez: o serviço de conquistas conta pedidos por conta.
    for lote in faltam.chunks(6) {
        let pedidos = lote.iter().map(|&i| lista_do_jogo(client, xuid, jogos[i].title_id, jogos[i].x360));
        let listas = join_all(pedidos).await;
        for (&i, lista) in lote.iter().zip(listas) {
            jogos[i].conquistas = lista;
        }
        feitos += lote.len();
        progresso(80 + (feitos * 18 / total) as u8, "completando os jogos de 360 e os sem conquista");
    }
}

/// Jogo sem lista na varredura cuja contagem não mudou desde o último download: a lista
/// guardada vale (é o caso de quase todo jogo de 360, que só vem um a um).
///
/// E A PORCENTAGEM DE JOGADORES FICA: a varredura não a traz (só a consulta de um jogo), e
/// cada download novo apagava a que já se sabia.
pub fn reaproveitar(jogos: &mut [Jogo], antes: Vec<Jogo>) {
    let mut antes: HashMap<u64, Jogo> = antes.into_iter().map(|j| (j.title_id, j)).collect();
    for j in jogos.iter_mut() {
        let Some(velho) = antes.remove(&j.title_id) else { continue };
        if j.conquistas.is_empty() {
            if velho.obtidas == j.obtidas && velho.gs == j.gs && !velho.conquistas.is_empty() {
                j.conquistas = velho.conquistas;
            }
        } else if j.conquistas.iter().all(|c| c.raridade <= 0.0) {
            let sabidas: HashMap<&str, f32> = velho.conquistas.iter().filter(|c| c.raridade > 0.0).map(|c| (c.id.as_str(), c.raridade)).collect();
            for c in &mut j.conquistas {
                if let Some(r) = sabidas.get(c.id.as_str()) { c.raridade = *r; }
            }
        }
    }
}

/// A lista de um jogo, sozinha: o serviço certo primeiro, o outro se vier vazio.
pub async fn lista_do_jogo(client: &xau_core::xbox::XboxClient, xuid: &str, title_id: u64, x360: bool) -> Vec<Conquista> {
    let id = title_id.to_string();
    for antigo in if x360 { [true, false] } else { [false, true] } {
        let lista: Vec<Conquista> = if antigo {
            // Sem a lista do que a conta obteve, nada: o catálogo sozinho diria tudo trancado.
            let Ok(obtidas) = client.get_unlocked_achievements_for_360_title(xuid, &id).await else { continue };
            let catalogo = client.get_achievements_for_360_title(xuid, &id).await.map(|r| r.achievements).unwrap_or_default();
            lista_360(&catalogo, &obtidas.achievements)
        } else {
            client.get_achievements_for_title(xuid, &id).await.map(|r| r.achievements.iter().map(conquista_de).collect()).unwrap_or_default()
        };
        if !lista.is_empty() {
            let mut lista = lista;
            ordenar_conquistas(&mut lista);
            return lista;
        }
    }
    Vec::new()
}

/// Espera todos os futuros, na ordem (sem o crate `futures`).
async fn join_all<F: std::future::Future>(futuros: impl Iterator<Item = F>) -> Vec<F::Output> {
    let mut fixados: Vec<std::pin::Pin<Box<F>>> = futuros.map(Box::pin).collect();
    let mut saidas: Vec<Option<F::Output>> = (0..fixados.len()).map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut pronto = true;
        for (f, saida) in fixados.iter_mut().zip(saidas.iter_mut()) {
            if saida.is_none() {
                match f.as_mut().poll(cx) {
                    std::task::Poll::Ready(v) => *saida = Some(v),
                    std::task::Poll::Pending => pronto = false,
                }
            }
        }
        if pronto { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    })
    .await;
    saidas.into_iter().map(|s| s.expect("pronto")).collect()
}

/* ------------------------------------------------------------ RetroAchievements
 *
 * Pela mesma porta do RetroArch (`dorequest.php`, usuário + token da conta guardada),
 * sem a chave da API web: `allprogress` diz, console a console, quantas conquistas a
 * pessoa tem em cada jogo; `patch` traz o jogo (nome, ícone) e a lista; `unlocks` diz
 * quais foram obtidas (normal e hardcore). O `startsession`, que traria as datas, fica
 * de fora: ele marca a pessoa como jogando aquele jogo no site. */

const RA: &str = "https://retroachievements.org/dorequest.php";
const RA_MIDIA: &str = "https://media.retroachievements.org";

/// Os consoles do RetroAchievements (identificador e nome).
pub const RA_CONSOLES: &[(u32, &str)] = &[
    (1, "Mega Drive"), (2, "Nintendo 64"), (3, "Super Nintendo"), (4, "Game Boy"), (5, "Game Boy Advance"),
    (6, "Game Boy Color"), (7, "NES"), (8, "PC Engine"), (9, "Sega CD"), (10, "32X"), (11, "Master System"),
    (12, "PlayStation"), (13, "Atari Lynx"), (14, "Neo Geo Pocket"), (15, "Game Gear"), (16, "GameCube"),
    (17, "Atari Jaguar"), (18, "Nintendo DS"), (19, "Wii"), (21, "PlayStation 2"), (23, "Odyssey 2"),
    (24, "Pokémon Mini"), (25, "Atari 2600"), (27, "Arcade"), (28, "Virtual Boy"), (29, "MSX"),
    (33, "SG-1000"), (37, "Amstrad CPC"), (38, "Apple II"), (39, "Saturn"), (40, "Dreamcast"), (41, "PSP"),
    (43, "3DO"), (44, "ColecoVision"), (45, "Intellivision"), (46, "Vectrex"), (47, "PC-8800"), (49, "PC-FX"),
    (51, "Atari 7800"), (53, "WonderSwan"), (56, "Neo Geo CD"), (57, "Channel F"), (63, "Supervision"),
    (69, "Mega Duck"), (71, "Arduboy"), (72, "WASM-4"), (73, "Arcadia 2001"), (74, "VC 4000"),
    (75, "Elektor TV Games"), (76, "PC Engine CD"), (77, "Atari Jaguar CD"), (78, "Nintendo DSi"), (80, "Uzebox"),
];

fn ra_url(s: &crate::conquistas_extra::RaSession, pedido: &str) -> String {
    let cod = |t: &str| t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    format!("{RA}?r={pedido}&u={}&t={}", cod(&s.user), cod(&s.token))
}

async fn ra_json(http: &reqwest::Client, url: &str) -> Result<serde_json::Value, String> {
    let mut ultima = String::new();
    // O servidor recusa quem pede rápido demais (429): espera e tenta de novo.
    for tentativa in 0..4u64 {
        match http.get(url).send().await {
            Ok(r) if r.status().as_u16() == 429 || r.status().is_server_error() => {
                ultima = format!("RetroAchievements respondeu {}", r.status().as_u16());
                tokio::time::sleep(std::time::Duration::from_millis(800 * (tentativa + 1))).await;
            }
            Ok(r) => {
                let bytes = r.bytes().await.map_err(|_| "sem conexão com o RetroAchievements".to_string())?;
                let j: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| "resposta inesperada do RetroAchievements".to_string())?;
                if j["Success"].as_bool() == Some(false) {
                    return Err(format!("RetroAchievements: {}", j["Error"].as_str().unwrap_or("recusou o pedido")));
                }
                return Ok(j);
            }
            Err(_) => {
                ultima = "sem conexão com o RetroAchievements".into();
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        }
    }
    Err(ultima)
}

/// `allprogress`: jogo → (conquistas, obtidas, obtidas no hardcore). O PHP manda `[]`
/// quando não há nada e um objeto chaveado pelo jogo quando há.
pub fn ra_progresso(j: &serde_json::Value) -> Vec<(u32, u32, u32, u32)> {
    let num = |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0) as u32;
    let mut out = Vec::new();
    if let Some(mapa) = j["Response"].as_object() {
        for (id, v) in mapa {
            let Ok(id) = id.parse::<u32>() else { continue };
            let (total, normal, hard) = (num(&v["Achievements"]), num(&v["Unlocked"]), num(&v["UnlockedHardcore"]));
            if normal.max(hard) > 0 {
                out.push((id, total, normal, hard));
            }
        }
    }
    out.sort();
    out
}

/// `patch` + os desbloqueios → o jogo com a lista. Só as conquistas oficiais (Flags 3).
pub fn ra_jogo(patch: &serde_json::Value, obtidas: &std::collections::HashSet<u64>, plataforma: &str) -> Jogo {
    let d = &patch["PatchData"];
    let mut conquistas: Vec<Conquista> = d["Achievements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["Flags"].as_u64().is_none_or(|f| f == 3))
        // O recado do serviço ("Unknown Emulator") no lugar de uma conquista.
        .filter(|a| a["ID"].as_u64().is_none_or(|id| id < crate::conquistas_extra::RECADO_DO_RA as u64))
        .map(|a| {
            let id = a["ID"].as_u64().unwrap_or(0);
            let obtida = obtidas.contains(&id);
            let badge = a["BadgeName"].as_str().unwrap_or("");
            Conquista {
                id: id.to_string(),
                nome: a["Title"].as_str().unwrap_or("").to_owned(),
                descricao: a["Description"].as_str().unwrap_or("").to_owned(),
                obtida,
                gs: a["Points"].as_u64().unwrap_or(0) as u32,
                icone: if badge.is_empty() { String::new() } else { format!("{RA_MIDIA}/Badge/{badge}{}.png", if obtida { "" } else { "_lock" }) },
                raridade: -1.0,
                ..Default::default()
            }
        })
        .collect();
    ordenar_conquistas(&mut conquistas);
    let icone = d["ImageIcon"].as_str().unwrap_or("");
    Jogo {
        title_id: d["ID"].as_u64().unwrap_or(0),
        nome: d["Title"].as_str().unwrap_or("").to_owned(),
        imagem: if icone.is_empty() { String::new() } else if icone.starts_with("http") { icone.to_owned() } else { format!("{RA_MIDIA}{icone}") },
        obtidas: conquistas.iter().filter(|c| c.obtida).count() as u32,
        total: conquistas.len() as u32,
        gs: conquistas.iter().filter(|c| c.obtida).map(|c| c.gs).sum(),
        gs_total: conquistas.iter().map(|c| c.gs).sum(),
        plataforma: plataforma.to_owned(),
        conquistas,
        ..Default::default()
    }
}

/// Um jogo do RetroAchievements com o que veio dos três pedidos (`None`: falhou).
///
/// PEDIDO QUE FALHOU NÃO VIRA "NADA OBTIDO". O servidor recusa quem pede rápido (429), e
/// depois das tentativas o `unlocks` que falhava dava o jogo com zero obtidas, gravado por
/// cima do certo. Agora fica o do download anterior, ou o jogo fica de fora até o próximo.
fn jogo_retro(patch: Option<serde_json::Value>, unlocks: [Option<serde_json::Value>; 2], plataforma: &str, antes: Option<&Jogo>) -> Option<Jogo> {
    let (Some(patch), [Some(normal), Some(hardcore)]) = (patch, unlocks) else { return antes.cloned() };
    let obtidas: std::collections::HashSet<u64> = [normal, hardcore].iter()
        .flat_map(|j| j["UserUnlocks"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_u64()).collect();
    Some(ra_jogo(&patch, &obtidas, plataforma))
}

async fn baixar_retro(
    sessao: &crate::conquistas_extra::RaSession,
    antes: Vec<Jogo>,
    progresso: impl Fn(u8, &str) + Send + Sync + Clone + 'static,
) -> Result<Vec<Jogo>, String> {
    use std::sync::Arc;
    let antes: Arc<HashMap<u64, Jogo>> = Arc::new(antes.into_iter().map(|j| (j.title_id, j)).collect());
    let http = reqwest::Client::builder()
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"), " (Windows; rcheevos)"))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    // Quatro pedidos de cada vez: o servidor do RetroAchievements é pequeno.
    let vagas = Arc::new(tokio::sync::Semaphore::new(4));
    progresso(1, "RetroAchievements: procurando seus jogos");
    let base = ra_url(sessao, "allprogress");
    let mut tarefas = tokio::task::JoinSet::new();
    for &(c, nome) in RA_CONSOLES {
        let (http, url, vagas) = (http.clone(), format!("{base}&c={c}"), vagas.clone());
        tarefas.spawn(async move {
            let _vaga = vagas.acquire_owned().await;
            (nome, ra_json(&http, &url).await)
        });
    }
    let mut jogados: Vec<(u32, &'static str)> = Vec::new();
    while let Some(r) = tarefas.join_next().await {
        let Ok((nome, r)) = r else { continue };
        // Conta recusada: o mesmo erro em todo console; para no primeiro.
        let j = r?;
        jogados.extend(ra_progresso(&j).into_iter().map(|(id, ..)| (id, nome)));
    }
    let total = jogados.len().max(1);
    let feitos = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut tarefas = tokio::task::JoinSet::new();
    for (id, plataforma) in jogados {
        let (http, feitos, progresso, vagas, antes) = (http.clone(), feitos.clone(), progresso.clone(), vagas.clone(), antes.clone());
        let urls = (ra_url(sessao, &format!("patch&g={id}")), ra_url(sessao, &format!("unlocks&g={id}&h=0")), ra_url(sessao, &format!("unlocks&g={id}&h=1")));
        tarefas.spawn(async move {
            let _vaga = vagas.acquire_owned().await;
            let patch = ra_json(&http, &urls.0).await.ok();
            let normal = ra_json(&http, &urls.1).await.ok();
            let hardcore = ra_json(&http, &urls.2).await.ok();
            let n = feitos.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            progresso((10 + n * 90 / total).min(99) as u8, "RetroAchievements: baixando as conquistas");
            jogo_retro(patch, [normal, hardcore], plataforma, antes.get(&(id as u64)))
        });
    }
    let mut jogos = Vec::new();
    while let Some(r) = tarefas.join_next().await {
        if let Ok(Some(j)) = r {
            if j.total > 0 {
                jogos.push(j);
            }
        }
    }
    // Sem datas pela porta do RetroArch: os mais completos no alto.
    jogos.sort_by(|a, b| b.porcento().cmp(&a.porcento()).then(b.obtidas.cmp(&a.obtidas)).then_with(|| a.nome.cmp(&b.nome)));
    progresso(100, "RetroAchievements: pronto");
    Ok(jogos)
}

fn agora() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:02}/{:02}/{} {:02}:{:02}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(obtida: bool, data: &str, gs: u32) -> Conquista {
        Conquista { obtida, data: data.into(), gs, ..Default::default() }
    }

    #[test]
    fn o_360_do_perfil_pelo_nome() {
        let j = |nome: &str, title_id, x360| Jogo { nome: nome.into(), title_id, x360, ..Default::default() };
        let perfil = [j("Dragon Ball Z: Burst Limit", 7, false), j("DBZ: BURST LIMIT", 1111558108, true), j("", 9, true)];
        assert_eq!(no_perfil_do_360(&perfil, "Dragon Ball Z: Burst Limit"), Some(0x4241_07DC));
        assert_eq!(no_perfil_do_360(&perfil, "Dragon Ball Z: Budokai"), None);
        assert_eq!(no_perfil_do_360(&perfil, " "), None);
    }

    /// A grade ao lado do avatar: conquistas, não capas; a mais nova primeiro, sem repetir.
    #[test]
    fn as_ultimas_conquistas_em_ordem() {
        let com = |icone: &str, data: &str, instante: &str| Conquista { icone: icone.into(), instante: instante.into(), ..c(true, data, 5) };
        let jogo = |conquistas: Vec<Conquista>| Jogo { imagem: "capa".into(), conquistas, ..Default::default() };
        let p = Perfil {
            baixado_em: "20/12/2026 12:00".into(),
            jogos: vec![
                jogo(vec![com("a", "2026-12-01", "2026-12-01T10:00:00Z"), com("b", "2026-12-01", "2026-12-01T18:00:00Z"), Conquista { icone: "falta".into(), ..c(false, "", 5) }]),
                jogo(vec![com("c", "2026-12-15", ""), com("", "2026-12-16", ""), com("a", "2025-01-01", "")]),
            ],
            ..Default::default()
        };
        // 19/12 e 22/12 de 2026, ao meio-dia UTC: a primeira o perfil baixado já traz.
        let r = |icone: &str, quando: u64| crate::celular::Recente { icone: icone.into(), quando, ..Default::default() };
        let daqui = [r("nova", 1_797_940_800_000), r("velha", 1_797_681_600_000)];
        assert_eq!(ultimas_conquistas(Some(&p), &daqui, 9), ["nova", "c", "b", "a"]);
        assert_eq!(ultimas_conquistas(Some(&p), &daqui, 2), ["nova", "c"]);
        assert!(ultimas_conquistas(None, &[], 9).is_empty());
    }

    #[test]
    fn junta_resumo_e_varredura() {
        let titulos = vec![
            Jogo { title_id: 1, nome: "Rally".into(), obtidas: 1, total: 2, gs: 600, gs_total: 1000, ultimo: "2025-01-01".into(), ..Default::default() },
            Jogo { title_id: 2, nome: "App".into(), ..Default::default() },
            Jogo { title_id: 3, nome: "COD".into(), obtidas: 1, total: 1, gs: 1000, gs_total: 1000, ultimo: "2025-06-01".into(), ..Default::default() },
        ];
        let varredura = vec![
            (1, "Rally".into(), c(false, "", 400)),
            (1, "Rally".into(), c(true, "2025-01-01", 600)),
            (9, "Só na varredura".into(), c(true, "2024-01-01", 50)),
        ];
        let jogos = montar(titulos, varredura);
        let nomes: Vec<_> = jogos.iter().map(|j| j.nome.as_str()).collect();
        assert_eq!(nomes, ["COD", "Rally", "Só na varredura"], "o jogado por último no alto; o app sem conquista sai");
        let rally = &jogos[1];
        assert_eq!(rally.porcento(), 60);
        assert!(rally.conquistas[0].obtida, "a obtida vem primeiro");
        let so = &jogos[2];
        assert_eq!((so.obtidas, so.total, so.gs), (1, 1, 50));
    }

    #[test]
    fn lista_guardada_so_vale_com_a_mesma_contagem() {
        let lista = vec![c(true, "2010-01-01", 10)];
        let mut jogos = vec![
            Jogo { title_id: 1, obtidas: 1, gs: 10, ..Default::default() },
            Jogo { title_id: 2, obtidas: 2, gs: 20, ..Default::default() },
        ];
        let antes = vec![
            Jogo { title_id: 1, obtidas: 1, gs: 10, conquistas: lista.clone(), ..Default::default() },
            Jogo { title_id: 2, obtidas: 1, gs: 10, conquistas: lista.clone(), ..Default::default() },
        ];
        reaproveitar(&mut jogos, antes);
        assert_eq!(jogos[0].conquistas, lista);
        assert!(jogos[1].conquistas.is_empty(), "ganhou conquista: baixa de novo");
    }

    #[test]
    fn a_varredura_nao_apaga_a_porcentagem_de_jogadores() {
        let com = |id: &str, raridade: f32| Conquista { id: id.into(), raridade, ..Default::default() };
        let mut jogos = vec![Jogo { title_id: 1, obtidas: 2, conquistas: vec![com("a", -1.0), com("nova", -1.0)], ..Default::default() }];
        // A contagem mudou (ganhou uma), e a porcentagem de antes ainda vale.
        reaproveitar(&mut jogos, vec![Jogo { title_id: 1, obtidas: 1, conquistas: vec![com("a", 12.5)], ..Default::default() }]);
        assert_eq!(jogos[0].conquistas[0].pct(), Some(12.5));
        assert_eq!(jogos[0].conquistas[1].pct(), None);
    }

    #[test]
    fn porcentagem_pelo_placar_ou_pelas_conquistas() {
        assert_eq!(Jogo { gs: 1000, gs_total: 1000, ..Default::default() }.porcento(), 100);
        assert_eq!(Jogo { obtidas: 3, total: 12, ..Default::default() }.porcento(), 25);
        assert_eq!(Jogo::default().porcento(), 0);
    }

    #[test]
    fn retroachievements_progresso_e_jogo() {
        let vazio: serde_json::Value = serde_json::from_str(r#"{"Success":true,"Response":[]}"#).unwrap();
        assert!(ra_progresso(&vazio).is_empty());
        let j: serde_json::Value = serde_json::from_str(r#"{"Success":true,"Response":{"228":{"Achievements":47,"Unlocked":5,"UnlockedHardcore":0},"1":{"Achievements":20,"Unlocked":0,"UnlockedHardcore":0}}}"#).unwrap();
        assert_eq!(ra_progresso(&j), vec![(228, 47, 5, 0)], "jogo sem nada obtido fica fora");
        let patch: serde_json::Value = serde_json::from_str(r#"{"Success":true,"PatchData":{"ID":228,"Title":"Super Metroid","ImageIcon":"/Images/000001.png","Achievements":[
            {"ID":1,"Title":"A","Description":"d","Points":10,"BadgeName":"111","Flags":3},
            {"ID":2,"Title":"B","Description":"d","Points":5,"BadgeName":"222","Flags":3},
            {"ID":101000001,"Title":"Warning: Unknown Emulator","Points":0,"BadgeName":"0","Flags":3},
            {"ID":3,"Title":"Nao oficial","Points":5,"BadgeName":"333","Flags":5}]}}"#).unwrap();
        let jogo = ra_jogo(&patch, &[2u64].into_iter().collect(), "Super Nintendo");
        assert_eq!((jogo.obtidas, jogo.total, jogo.gs, jogo.gs_total), (1, 2, 5, 15));
        assert_eq!(jogo.imagem, "https://media.retroachievements.org/Images/000001.png");
        assert_eq!(jogo.conquistas[0].nome, "B", "a obtida primeiro");
        assert!(jogo.conquistas[1].icone.ends_with("111_lock.png"), "a que falta tem o emblema apagado");
    }

    /// Xbox 360: o catálogo diz tudo trancado (e "obtida" em 2002); o que a conta tem vem da
    /// outra lista, com a data. As respostas são as gravadas pelo xbox-webapi-python.
    #[test]
    fn lista_de_360_junta_o_catalogo_com_as_obtidas() {
        let linha = |id: i64, unlocked: bool, quando: &str| -> xau_core::models::Xbox360Achievement {
            serde_json::from_value(serde_json::json!({"id": id, "titleId": 1297290392, "name": format!("C{id}"),
                "unlockedOnline": false, "unlocked": unlocked, "isSecret": id == 3, "gamerscore": 10,
                "description": "feito", "lockedDescription": "faça", "timeUnlocked": quando})).unwrap()
        };
        let catalogo: Vec<_> = (1..=3).map(|id| linha(id, false, "2002-11-15T00:00:00.0000000Z")).collect();
        let obtidas = vec![linha(2, true, "2014-04-12T14:05:02.0000000Z"), linha(9, true, "2015-01-01T12:00:00Z")];
        let lista = lista_360(&catalogo, &obtidas);
        let resumo: Vec<(&str, bool, &str, bool, &str)> = lista.iter().map(|c| (c.id.as_str(), c.obtida, c.data.as_str(), c.secreta, c.descricao.as_str())).collect();
        assert_eq!(resumo, vec![
            ("1", false, "", false, "faça"),
            ("2", true, "2014-04-12", false, "feito"),
            ("3", false, "", true, "faça"),
            ("9", true, "2015-01-01", false, "feito"),
        ]);
        assert!(lista_360(&catalogo, &[]).iter().all(|c| !c.obtida), "nada obtido: tudo trancado, e não tudo obtido");

        // A lista guardada pelo código antigo (tudo obtido em 2002) sai ao carregar.
        let velha = Jogo { title_id: 1, x360: true, obtidas: 1, conquistas: vec![c(true, "2002-11-15", 10), c(true, "2002-11-15", 10)], ..Default::default() };
        let nova = Jogo { title_id: 2, x360: true, obtidas: 1, conquistas: lista.clone(), ..Default::default() };
        let mut jogos = vec![velha, nova];
        sem_listas_de_360_velhas(&mut jogos);
        assert!(jogos[0].conquistas.is_empty() && jogos[1].conquistas == lista);
    }

    #[test]
    fn a_data_e_a_do_fuso_do_computador() {
        let brasil = windows::Win32::System::Time::TIME_ZONE_INFORMATION { Bias: 180, ..Default::default() };
        let dia = |t: &str| dia_no_fuso(t, Some(&brasil));
        assert_eq!(dia("2026-12-21T01:30:00.0000000Z"), "2026-12-20", "22h30 do dia 20");
        assert_eq!(dia("2027-01-01T02:59:59Z"), "2026-12-31");
        assert_eq!(dia("2026-12-21T15:00:00Z"), "2026-12-21");
        // Sem data de verdade: como veio, para quem chama reconhecer.
        assert_eq!(dia("0001-01-01T00:00:00.0000000Z"), "0001-01-01");
        assert_eq!(dia("2002-11-15T00:00:00.0000000Z"), DATA_DO_CATALOGO);
        assert_eq!((dia("2015-01-01"), dia(""), dia("lixo")), ("2015-01-01".into(), String::new(), "lixo".into()));
        // 1797814800 é 2026-12-21 01:00 UTC.
        assert_eq!(dia_br_no_fuso(1_797_814_800, Some(&brasil)), "20/12/2026");
        assert_eq!(dia_br_no_fuso(0, Some(&brasil)), "31/12/1969");
        assert_eq!(dia_br_no_fuso(u64::MAX, Some(&brasil)), "");
    }

    #[test]
    fn revogada_nao_conta_no_perfil() {
        let linha = |revogada: Option<&str>| -> xau_core::models::Achievement {
            serde_json::from_value(serde_json::json!({"id": "1", "name": "C", "progressState": "Achieved", "isRevoked": revogada})).unwrap()
        };
        assert!(conquista_de(&linha(None)).obtida);
        assert!(!conquista_de(&linha(Some("true"))).obtida);
    }

    /// RetroAchievements: o pedido que falhou não dá o jogo com nada obtido.
    #[test]
    fn retro_com_pedido_que_falhou_fica_o_de_antes() {
        let patch: serde_json::Value = serde_json::from_str(r#"{"Success":true,"PatchData":{"ID":228,"Title":"Super Metroid","Achievements":[
            {"ID":1,"Title":"A","Points":10,"Flags":3},{"ID":2,"Title":"B","Points":5,"Flags":3}]}}"#).unwrap();
        let unlocks = |ids: &str| -> Option<serde_json::Value> { serde_json::from_str(&format!(r#"{{"Success":true,"UserUnlocks":[{ids}]}}"#)).ok() };
        let certo = jogo_retro(Some(patch.clone()), [unlocks("1"), unlocks("2")], "Super Nintendo", None).unwrap();
        assert_eq!(certo.obtidas, 2, "as normais e as do hardcore");
        assert_eq!(jogo_retro(Some(patch.clone()), [unlocks("1"), None], "Super Nintendo", Some(&certo)), Some(certo.clone()));
        assert_eq!(jogo_retro(None, [unlocks("1"), unlocks("2")], "Super Nintendo", Some(&certo)), Some(certo));
        assert_eq!(jogo_retro(Some(patch), [None, None], "Super Nintendo", None), None, "sem o de antes, fica de fora até o próximo");
    }

    /// Só lê: a porcentagem de cada conquista dos títulos em `VITRINE_TITULOS` ("id,id"), um
    /// JSON por jogo em `VITRINE_SAIDA`. É com isto que se confere o `g_estimado`.
    #[test]
    #[ignore = "usa a conta guardada e fala com o Xbox"]
    fn porcentagens_de_verdade() {
        use std::io::Write;
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta guardada");
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let client = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
            let mut saida = std::fs::File::create(std::env::var_os("VITRINE_SAIDA").unwrap()).unwrap();
            for id in std::env::var("VITRINE_TITULOS").unwrap().split(',') {
                let (id, x360) = (id.trim_end_matches('x').parse().unwrap(), id.ends_with('x'));
                let lista = lista_do_jogo(&client, &xuid, id, x360).await;
                let pares: Vec<_> = lista.iter().map(|c| serde_json::json!([c.gs, c.raridade])).collect();
                writeln!(saida, "{}", serde_json::json!({"id": id, "c": pares})).unwrap();
            }
        });
    }

    /// Com a conta guardada: baixa o perfil inteiro e conta o que veio.
    #[test]
    #[ignore = "usa a conta guardada e fala com o Xbox"]
    fn baixa_o_perfil_de_verdade() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta guardada");
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let client = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
            let inicio = std::time::Instant::now();
            let p = baixar_tudo(Some((std::sync::Arc::new(client), xuid)), |pct, etapa| eprintln!("{pct:3}% {etapa}")).await.unwrap();
            let total: usize = p.jogos.iter().map(|j| j.conquistas.len()).sum();
            println!("{} ({} G): {} jogos, {} conquistas na lista, {} obtidas, {} completos, em {:.1}s",
                p.gamertag, p.gamerscore, p.jogos.len(), total, p.conquistas_obtidas(), p.completos(), inicio.elapsed().as_secs_f32());
            for j in p.jogos.iter().take(8) {
                println!("  {:<50} {:>3}/{:<3} {:>5}/{:<5} {:>3}%  lista {}", j.nome, j.obtidas, j.total, j.gs, j.gs_total, j.porcento(), j.conquistas.len());
            }
            let sem_lista = p.jogos.iter().filter(|j| j.conquistas.is_empty()).count();
            let sem_lista_com_obtidas = p.jogos.iter().filter(|j| j.conquistas.is_empty() && j.obtidas > 0).count();
            println!("jogos sem lista: {sem_lista} ({sem_lista_com_obtidas} com obtidas); de 360: {}", p.jogos.iter().filter(|j| j.x360).count());
        });
    }
}
