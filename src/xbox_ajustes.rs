//! As Configurações do tema Xbox Series: a página de entrada, com as categorias à esquerda e
//! os blocos, as páginas de cada bloco, e as do sistema (`system_panel`).
//!
//! AS MEDIDAS são de 1920×1080, lidas de capturas do console: "Geral" e "Sistema" para a
//! entrada; "Atualizações", "Recursos remotos", "Opções de energia", "Rede" e "Dispositivos de
//! armazenamento" para as páginas.
//!
//! O QUE É DAQUI: a forma e o caminho do foco. As seções, as linhas e o que cada uma faz são
//! as de sempre (`settings_screen`), e o laço executa a mesma linha que executaria nos outros
//! temas: `navegar` devolve o índice dela. O que o console põe numa página e aqui é de outra
//! (a resolução na página da TV, por exemplo) é uma ligação: `LIGAS` e `extras`.

use super::{
    guia::{APPS, BAIXO, CABOS, CANTO_USO, CONSOLE, DISCOS, ENERGIA, REDE, REMOTO, SINO, SUBIR},
    *,
};
use crate::{
    galeria_avisos,
    layout::SettingsSection as Secao,
    ps5ish::{D48, D80, M26, M48, N18, R46},
    settings_screen::{self as lista, EstadoTela, Focus as Coluna, Linha, Ponta},
    system_panel::{Page as Pagina, EXTRA},
};

/* ------------------------------------------------------------------ */
/* Medidas e cores                                                     */
/* ------------------------------------------------------------------ */

pub(super) const FUNDO_P: Color = argb(0xff1f1f1f);
const FIO: Color = argb(0xff4d4d4d);
const BLOCO: Color = argb(0xff313131);
const BLOCO_FOCO: Color = argb(0xff454545);
/// O cartão que só informa, e o botão que não serve agora.
const CARTAO: Color = argb(0xff2a2a2a);
const DESLIGADO: Color = argb(0xff232323);
const NOME_DESLIGADO: Color = argb(0xff595959);
const CINZA: Color = argb(0xffaeaeae);
const TEXTO: Color = argb(0xfff5f5f5);
const ERRO: Color = argb(0xffff8a7a);

/// A coluna das categorias: até onde ela vai, a primeira linha e o passo.
const TRILHO: f32 = 481.0;
const LINHA_Y: f32 = 210.0;
const LINHA_P: f32 = 68.0;
/// Os blocos da entrada: o canto, o tamanho e o passo.
const BX: f32 = 570.0;
const BY: f32 = 190.0;
const BW: f32 = 438.0;
const BH: f32 = 132.0;
const BPX: f32 = 454.0;
const BPY: f32 = 148.0;
/// Os botões das páginas.
pub(super) const X0: f32 = 112.0;
pub(super) const Y0: f32 = 265.0;
pub(super) const CW: f32 = 438.0;
pub(super) const CH: f32 = 98.0;
pub(super) const PX: f32 = 510.0;
pub(super) const PY: f32 = 114.0;
/// Quantos botões uma coluna tem: embaixo deles ainda cabe a explicação.
pub(super) const LINHAS: usize = 5;
/// Quantas colunas a página mostra inteiras; a quarta aparece cortada na borda.
pub(super) const COLUNAS: usize = 3;
/// O passo das linhas de texto.
pub(super) const ENTRELINHA: f32 = 34.6;
/// A página da rede é maior e mais baixa: onde ela começa.
const REDE_X: f32 = 150.0;
const REDE_Y: f32 = 337.0;
/// As unidades de disco: o cartão e o passo.
const DX: f32 = 716.0;
const DY: f32 = 205.0;
const DW: f32 = 1050.0;
const DH: f32 = 268.0;
const DP: f32 = 284.0;
/// Os dois cartões de "Opções de energia", e a coluna do lado deles.
const EP: f32 = 454.0;
const EH: f32 = 632.0;
const EX: f32 = 1075.0;

/* ------------------------------------------------------------------ */
/* As categorias                                                       */
/* ------------------------------------------------------------------ */

/// Para onde um bloco leva. `Parte` é uma seção que o console divide em mais de uma página.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vai { Secao(Secao), Parte(Secao, Parte), Sistema(Pagina) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Parte { Lojas, Saves, Sons, Movimento }

impl Vai {
    fn secao(self) -> Secao { match self { Vai::Secao(s) | Vai::Parte(s, _) => s, Vai::Sistema(_) => Secao::Sistema } }
}

type Bloco = (&'static str, char, Vai);

const CATEGORIAS: [(&str, &[Bloco]); 6] = [
    ("Geral", &[
        ("Configurações de rede", REDE, Vai::Sistema(Pagina::Network)),
        ("Personalização", PINCEL, Vai::Secao(Secao::Temas)),
        ("Opções de TV e vídeo", CABOS, Vai::Secao(Secao::Tela)),
        ("Segurança do Windows", icon::KEY, Vai::Secao(Secao::Seguranca)),
        ("Volume e saída de áudio", icon::VOLUME, Vai::Secao(Secao::Som)),
        ("Opções de energia", ENERGIA, Vai::Sistema(Pagina::Boot)),
    ]),
    ("Conta", &[
        ("Entrada e contas", icon::ACCOUNT, Vai::Secao(Secao::Xbox)),
        ("Lojas vinculadas", icon::SHOP, Vai::Parte(Secao::Xbox, Parte::Lojas)),
        ("Real-Debrid", icon::CLOUD, Vai::Secao(Secao::Debrid)),
        ("Saves na nuvem", SUBIR, Vai::Secao(Secao::Nuvem)),
    ]),
    ("Sistema", &[
        ("Informações do console", CONSOLE, Vai::Secao(Secao::Sistema)),
        ("Dispositivos de armazenamento", DISCOS, Vai::Sistema(Pagina::Storage)),
        ("Atualizações", icon::DOWNLOAD, Vai::Sistema(Pagina::Updates)),
        ("Backup e transferência", SUBIR, Vai::Parte(Secao::Xbox, Parte::Saves)),
        ("Pasta de downloads", icon::FOLDER, Vai::Secao(Secao::Downloads)),
        ("Clássicos", icon::LIBRARY, Vai::Secao(Secao::Emulators)),
    ]),
    ("Dispositivos e conexões", &[
        ("Controles e aparelhos", CONTROLE, Vai::Secao(Secao::Controle)),
        ("Recursos remotos", icon::PHONE, Vai::Secao(Secao::Celular)),
        ("Jogo remoto", REMOTO, Vai::Sistema(Pagina::Remote)),
    ]),
    ("Preferências", &[
        ("Notificações", SINO, Vai::Secao(Secao::Notificacoes)),
        ("Aplicativos", APPS, Vai::Secao(Secao::Aplicativos)),
        ("Fontes do catálogo", icon::LINK, Vai::Secao(Secao::Fontes)),
    ]),
    ("Acessibilidade", &[
        ("Áudio", icon::VOLUME, Vai::Parte(Secao::Som, Parte::Sons)),
        ("Movimento", icon::SPEED, Vai::Parte(Secao::Som, Parte::Movimento)),
    ]),
];

/// As ligações de uma página para outra, com números depois dos das linhas.
const LIGA: usize = 1000;
const L_AUDIO: usize = LIGA;
const L_RESOLUCAO: usize = LIGA + 1;
const L_REMOTO: usize = LIGA + 2;
const L_ENERGIA: usize = LIGA + 3;
const L_VERSAO: usize = LIGA + 4;
const L_CONTROLES: usize = LIGA + 5;
const LIGAS: [(&str, &str, Vai); 6] = [
    ("Saída de áudio", "Escolha onde ouvir os jogos e a mídia: a TV, o fone ou outra saída ligada.", Vai::Sistema(Pagina::Audio)),
    ("Resolução", "Escolha a resolução e a taxa de atualização da tela do console.", Vai::Sistema(Pagina::Display)),
    ("Jogo remoto", "Jogue neste console de outro lugar, ou entre em outro computador.", Vai::Sistema(Pagina::Remote)),
    ("Opções de energia", "Escolha o que abre no login, reinicie ou desligue o console.", Vai::Sistema(Pagina::Boot)),
    ("Atualizações", "Veja se há uma versão nova do Matrix.", Vai::Sistema(Pagina::Updates)),
    ("Controles e aparelhos", "Veja o que está ligado e em que tela cada aparelho funciona.", Vai::Secao(Secao::Controle)),
];
fn liga(i: usize) -> Option<&'static (&'static str, &'static str, Vai)> { i.checked_sub(LIGA).and_then(|k| LIGAS.get(k)) }

/// A linha em foco é uma ligação, e não uma das linhas da seção.
pub fn ligacao(i: usize) -> bool { liga(i).is_some() }

/// O que as páginas do sistema têm além das linhas delas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra { Reler, Remoto, Pasta, Fila, Inicio, Energia(PowerAction) }

fn extras(p: Pagina) -> &'static [(&'static str, Extra)] {
    match p {
        Pagina::Network => &[
            ("Testar conexão de rede", Extra::Reler),
            ("Testar jogo remoto", Extra::Remoto),
        ],
        Pagina::Storage => &[
            ("Pasta de downloads", Extra::Pasta),
            ("Fila de downloads", Extra::Fila),
        ],
        Pagina::Boot => &[
            ("Iniciar com o Windows", Extra::Inicio),
            ("Reiniciar agora", Extra::Energia(PowerAction::Restart)),
            ("Desligar agora", Extra::Energia(PowerAction::Shutdown)),
        ],
        _ => &[],
    }
}

/// O que a opção em foco faz, quando ela não é uma linha do painel.
pub fn extra_do_sistema(ui: &UiState) -> Option<Extra> {
    extras(ui.system.page).get(ui.system.selected.checked_sub(EXTRA)?).map(|e| e.1)
}

/// Leva a outra página a partir de uma do sistema.
pub fn seguir_extra(ui: &mut UiState, e: Extra) {
    match e {
        Extra::Remoto => abrir(ui, Vai::Sistema(Pagina::Remote)),
        Extra::Pasta => { ui.screen = Screen::Settings; abrir(ui, Vai::Secao(Secao::Downloads)); }
        _ => {}
    }
}

#[derive(Clone, Debug)]
pub struct Ajustes {
    /// O foco está nas categorias, e não nos blocos.
    trilho: bool,
    cat: usize,
    bloco: usize,
    /// O resultado da busca em foco.
    achado: usize,
    /// As Configurações estavam na tela no quadro anterior.
    dentro: bool,
    /// A seção de quando elas saíram da tela: outra, na volta, foi pedida por quem as abriu.
    saida: usize,
    /// Quantas colunas a página rolou (nas unidades de disco, quantas linhas).
    desliza: Corrida,
}

impl Default for Ajustes {
    fn default() -> Self { Ajustes { trilho: true, cat: 0, bloco: 0, achado: 0, dentro: false, saida: 0, desliza: Corrida::em(0.0) } }
}

impl Ajustes {
    /// O que muda o foco, e o que muda a página.
    pub(super) fn marca(&self) -> u64 { mistura(&[self.trilho as u64, self.cat as u64, self.bloco as u64, self.achado as u64]) }
}

/// A página que está na tela, para a entrada dela acender.
pub(super) fn pagina(ui: &UiState) -> u64 {
    match ui.screen {
        Screen::Settings if ui.settings_focus == Coluna::Actions => { let (c, b) = lugar(ui); 1000 + 100 * c as u64 + b as u64 }
        Screen::Settings if buscando(ui) => 50,
        Screen::Settings => 1 + lugar(ui).0 as u64,
        Screen::SystemPanel => 100 + ui.system.page as u64,
        _ => 0,
    }
}

fn numero(s: Secao) -> usize { Secao::ALL.iter().position(|x| *x == s).unwrap_or(0) }
fn secao(ui: &UiState) -> Secao { Secao::ALL[ui.settings_section.min(Secao::ALL.len() - 1)] }
fn para((c, b): (usize, usize)) -> Vai { CATEGORIAS[c].1[b].2 }
fn todos() -> impl Iterator<Item = (usize, usize)> { CATEGORIAS.iter().enumerate().flat_map(|(c, (_, l))| (0..l.len()).map(move |b| (c, b))) }

/// A categoria e o bloco em foco. A seção e a linha são do laço (ele as troca por fora): se
/// elas não são do bloco guardado, vale o bloco que as tem.
fn lugar(ui: &UiState) -> (usize, usize) {
    let (a, s) = (&ui.xbox.ajustes, secao(ui));
    let aberta = ui.settings_focus == Coluna::Actions;
    let tem = |v: Vai| v.secao() == s && if aberta { !matches!(v, Vai::Sistema(_)) && colunas(v, ui).iter().any(|c| c.1.contains(&ui.settings_action)) } else { true };
    let guardado = (a.cat, a.bloco);
    if CATEGORIAS.get(a.cat).is_some_and(|c| a.bloco < c.1.len()) && tem(para(guardado)) { return guardado; }
    todos().find(|&l| !matches!(para(l), Vai::Sistema(_)) && tem(para(l))).unwrap_or_else(|| achar(Vai::Secao(s)))
}

fn achar(v: Vai) -> (usize, usize) { todos().find(|&l| para(l) == v).unwrap_or((0, 0)) }

fn guardar(ui: &mut UiState, (cat, bloco): (usize, usize)) {
    let s = numero(para((cat, bloco)).secao());
    if s != ui.settings_section { ui.settings_action = 0; }
    ui.settings_section = s;
    (ui.xbox.ajustes.cat, ui.xbox.ajustes.bloco) = (cat, bloco);
}

/* ------------------------------------------------------------------ */
/* As colunas de cada página                                           */
/* ------------------------------------------------------------------ */

type Colunas = Vec<(&'static str, Vec<usize>)>;

/// Os grupos de uma página: o título e as linhas dela (os índices de `settings_screen`).
fn grupos(v: Vai, ui: &UiState) -> Colunas {
    let s = v.secao();
    let n = lista::action_count(s, ui);
    let t = crate::temas::Tema::TODOS.len();
    let telas = lista::screen_choices(ui).len();
    match v {
        Vai::Sistema(_) => Vec::new(),
        Vai::Parte(_, Parte::Lojas) => vec![("Lojas", vec![2, 3])],
        Vai::Parte(_, Parte::Saves) => vec![("Backup", vec![lista::XBOX_SAVES_TODOS])],
        Vai::Parte(_, Parte::Sons) => vec![("Áudio", vec![0])],
        Vai::Parte(_, Parte::Movimento) => vec![("Movimento", vec![2, 3])],
        Vai::Secao(s) => match s {
            Secao::Fontes => vec![("Catálogo", (0..lista::FONTES_ACTIONS).collect()), ("Suas fontes", (lista::FONTES_ACTIONS..n).collect())],
            Secao::Debrid => vec![("Conta", (0..n).collect())],
            Secao::Downloads => vec![("Local", vec![0]), ("Fila", vec![lista::DOWNLOADS_JUNTOS])],
            Secao::Som => vec![("Áudio dos alto-falantes", vec![1, L_AUDIO]), ("Avançado", vec![0])],
            Secao::Notificacoes => vec![("", (0..n).collect())],
            Secao::Controle => vec![("Botões", vec![0, 1, 2]), ("Jogo na TV", vec![3]), ("Mouse e teclado do controle", vec![lista::CONTROLE_ZONA, lista::CONTROLE_TECLADO]), ("Aparelhos ligados", (lista::CONTROLE_FIXAS..n).collect())],
            Secao::Aplicativos => vec![("Launchers", vec![0, 1, 4]), ("Jogos", vec![5]), ("Steam", vec![2, 3]), ("Jogos do Matrix na Steam", vec![6, 7, 8])],
            Secao::Xbox => vec![("Perfil", vec![0, 1, 4]), ("Contas guardadas", (lista::XBOX_ACTIONS..n).collect())],
            Secao::Nuvem => vec![("Onde guardar", (0..lista::NUVEM_AUTOMATICO).collect()), ("Sincronização", vec![lista::NUVEM_AUTOMATICO, lista::NUVEM_TODOS]), ("Avançado", vec![lista::NUVEM_CREDENCIAL, lista::NUVEM_SAIR])],
            Secao::Celular => vec![("", vec![0]), ("", vec![L_REMOTO, L_CONTROLES, L_ENERGIA])],
            Secao::Sistema => vec![("", vec![0]), ("", vec![3, L_VERSAO, L_ENERGIA, 2])],
            Secao::Emulators => vec![("Emuladores", (0..n).collect())],
            Secao::Tela => vec![("Tela", (0..telas).chain([L_RESOLUCAO]).collect()), ("Jogos", vec![telas, telas + 1]), ("Avançado", (telas + 2..n).collect())],
            Secao::Seguranca => vec![("Proteções", vec![0, 1, 2]), ("Hypervisor", vec![3, 4])],
            Secao::Temas => vec![("Tema", (0..t).collect()), ("Fundo do Início", vec![t, t + 1]), ("Abertura e sons", (t + 2..n).collect())],
        },
    }
}

/// Os grupos em colunas de até `LINHAS`; o que sobra segue na coluna do lado, sem título.
fn em_colunas(grupos: Colunas) -> Colunas {
    let mut v = Vec::new();
    for (titulo, itens) in grupos {
        for (k, parte) in itens.chunks(LINHAS).enumerate() { v.push((if k == 0 { titulo } else { "" }, parte.to_vec())); }
    }
    v
}

fn colunas(v: Vai, ui: &UiState) -> Colunas { em_colunas(grupos(v, ui)) }

/// As colunas de uma página do sistema: as linhas do painel e as opções a mais (`extras`).
fn do_sistema(ui: &UiState) -> Colunas {
    let linhas = &ui.system.snapshot.rows;
    let todas: Vec<usize> = (0..linhas.len()).collect();
    let mais: Vec<usize> = (0..extras(ui.system.page).len()).map(|k| EXTRA + k).collect();
    let v = match ui.system.page {
        Pagina::Boot => todas.into_iter().map(|i| ("", vec![i])).chain([("", mais)]).collect(),
        Pagina::Storage => vec![("", mais), ("", todas)],
        Pagina::Network => { let mut v = vec![("", mais)]; v.extend(em_colunas(vec![("", todas)])); v }
        Pagina::Updates => {
            // Como no console, o que não serve agora não aparece; só a versão nova diz que não há.
            let serve = |chave: &str| linhas.iter().position(|l| l.key == chave && (l.enabled || chave == "download"));
            let de = |chaves: &[&str]| chaves.iter().filter_map(|c| serve(c)).collect::<Vec<_>>();
            vec![("Atualizações", de(&["download", "apply", "check", "rollback"])), ("Chave do GitHub", de(&["token", "forget"]))]
        }
        Pagina::Display => em_colunas(vec![("Escolha a resolução da tela", todas)]),
        Pagina::Audio => em_colunas(vec![("Saída dos jogos e da mídia", todas)]),
        Pagina::Emulators | Pagina::Remote => em_colunas(vec![("", todas)]),
    };
    v.into_iter().filter(|c| !c.1.is_empty()).collect()
}

fn onde(c: &Colunas, acao: usize) -> (usize, usize) {
    c.iter().enumerate().find_map(|(k, (_, l))| l.iter().position(|a| *a == acao).map(|n| (k, n))).unwrap_or((0, 0))
}

/// A opção para onde o direcional leva: cima e baixo na coluna, os lados entre elas. Uma lista
/// que segue na coluna do lado também segue por baixo.
fn andar(c: &Colunas, acao: usize, cima: u32, baixo: u32, esquerda: u32, direita: u32) -> usize {
    if c.is_empty() { return acao; }
    let (mut k, l) = onde(c, acao);
    let k2 = k.saturating_add(direita as usize).saturating_sub(esquerda as usize).min(c.len() - 1);
    if k2 != k { return c[k2].1[l.min(c[k2].1.len() - 1)]; }
    let mut l = l as i64 + baixo as i64 - cima as i64;
    let segue = |a: usize, b: usize| c[a].1.last().map(|v| v + 1) == c[b].1.first().copied() && c[a].1.len() == LINHAS && c[b].0.is_empty();
    while l < 0 && k > 0 && segue(k - 1, k) { k -= 1; l += c[k].1.len() as i64; }
    while l >= c[k].1.len() as i64 && k + 1 < c.len() && segue(k, k + 1) { l -= c[k].1.len() as i64; k += 1; }
    c[k].1[l.clamp(0, c[k].1.len() as i64 - 1) as usize]
}

/// O que um botão mostra embaixo do nome: o valor de agora, quando há um.
fn valor(s: Secao, i: usize, ui: &UiState, l: &Linha) -> String {
    let comeco = |t: &str| t.split(" · ").next().unwrap_or("").to_string();
    match (s, i) {
        (_, L_RESOLUCAO) => crate::monitors::index_of(&ui.monitors, &ui.monitor_id).map(|k| &ui.monitors[k]).map_or(String::new(), |m| format!("{} × {} · {} Hz", m.width(), m.height(), m.hz)),
        (_, i) if i >= LIGA => String::new(),
        (Secao::Fontes, i) if i >= lista::FONTES_ACTIONS => match ui.sources.get(i - lista::FONTES_ACTIONS) {
            Some(f) if f.cached => format!("{} jogos", com_pontos(&f.titles.to_string())),
            Some(f) if f.protected => "Pede verificação".into(),
            Some(f) if !f.problem.is_empty() => "Falhou".into(),
            _ => "Ainda não baixada".into(),
        },
        (Secao::Debrid, 0) if ui.debrid_ok => "Conectada".into(),
        (Secao::Downloads, lista::DOWNLOADS_JUNTOS) => if ui.download_juntos == 1 { "1 por vez".into() } else { format!("Até {}", ui.download_juntos) },
        (Secao::Downloads, _) if !ui.download_pasta.is_empty() => ui.download_pasta.clone(),
        (Secao::Som, 1) if ui.audio.available => if ui.audio.muted { "Mudo".into() } else { format!("{}%", ui.audio.percent) },
        // Uma explicação comprida não é valor: ela já aparece inteira do lado.
        (Secao::Controle, i) if i >= 4 => Some(comeco(&l.detalhe)).filter(|v| v.chars().count() <= 30).unwrap_or_default(),
        (Secao::Xbox, 0) => ui.gamertag.clone().unwrap_or_default(),
        (Secao::Xbox, 2) => ui.loja_conta.clone(),
        (Secao::Xbox, 3) => ui.steam_conta.clone(),
        (Secao::Xbox, i) if i >= lista::XBOX_ACTIONS => comeco(&l.detalhe),
        (Secao::Tela, i) if i < lista::screen_choices(ui).len() => comeco(&l.detalhe).replace("Não detectada agora", "Não detectada"),
        _ => String::new(),
    }
}

/// O nome, a explicação e a ponta de uma opção da página, seja uma linha ou uma ligação.
fn opcao(s: Secao, i: usize, ui: &UiState) -> Linha {
    match liga(i) {
        Some(l) => Linha { titulo: l.0.into(), detalhe: l.1.into(), ponta: Ponta::Abre, erro: false },
        None if s == Secao::Celular => Linha { titulo: "Ativar recursos remotos".into(), ..lista::linha(s, i, ui) },
        None => lista::linha(s, i, ui),
    }
}

/* ------------------------------------------------------------------ */
/* A busca                                                             */
/* ------------------------------------------------------------------ */

/// Quantos resultados cabem embaixo do título.
const ACHADOS: usize = 10;

struct Achado { nome: String, glifo: char, lugar: (usize, usize), linha: Option<usize> }

fn buscando(ui: &UiState) -> bool { ui.settings_focus == Coluna::Categories && !ui.ajustes_busca.trim().is_empty() }

fn simples(t: &str) -> String { t.chars().flat_map(|c| c.to_lowercase()).map(crate::sources::sem_acento).collect() }

/// Os outros nomes por que se procura uma página, já sem acento.
const TAMBEM: [(&str, &str); 19] = [
    ("Configurações de rede", "wifi wi-fi internet cabo conexao"),
    ("Personalização", "tema cor fundo abertura intro aparencia"),
    ("Opções de TV e vídeo", "tela monitor imagem hz 4k"),
    ("Segurança do Windows", "senha antivirus defender protecao"),
    ("Volume e saída de áudio", "som sons mudo fone alto-falante"),
    ("Opções de energia", "desligar reiniciar suspender inicio modo console"),
    ("Entrada e contas", "xbox perfil login gamertag entrar"),
    ("Lojas vinculadas", "steam epic gog amazon"),
    ("Real-Debrid", "debrid nuvem"),
    ("Informações do console", "versao sistema windows sobre"),
    ("Dispositivos de armazenamento", "disco hd ssd espaco usb unidade"),
    ("Atualizações", "versao atualizar update"),
    ("Backup e transferência", "saves jogos salvos nuvem copia"),
    ("Clássicos", "emuladores roms retro"),
    ("Controles e aparelhos", "botoes teclado mouse joystick"),
    ("Recursos remotos", "celular telefone codigo"),
    ("Notificações", "conquistas avisos"),
    ("Áudio", "som sons"),
    ("Movimento", "animacao trailer"),
];

/// As páginas e as opções com o que a pessoa digitou no nome; depois, as páginas que ela pode
/// conhecer por outra palavra.
fn achados(ui: &UiState) -> Vec<Achado> {
    let q = simples(ui.ajustes_busca.trim());
    if q.is_empty() { return Vec::new(); }
    let mut v: Vec<Achado> = todos().filter(|&l| simples(CATEGORIAS[l.0].1[l.1].0).contains(&q))
        .map(|l| Achado { nome: CATEGORIAS[l.0].1[l.1].0.into(), glifo: CATEGORIAS[l.0].1[l.1].1, lugar: l, linha: None }).collect();
    for l in todos() {
        let p = para(l);
        for i in colunas(p, ui).into_iter().flat_map(|c| c.1).filter(|i| *i < LIGA) {
            if v.len() >= ACHADOS { break; }
            let nome = opcao(p.secao(), i, ui).titulo;
            if simples(&nome).contains(&q) && !v.iter().any(|a| a.nome == nome) { v.push(Achado { nome, glifo: CATEGORIAS[l.0].1[l.1].1, lugar: l, linha: Some(i) }); }
        }
    }
    for l in todos() {
        let (nome, glifo, _) = CATEGORIAS[l.0].1[l.1];
        let serve = TAMBEM.iter().any(|t| t.0 == nome && t.1.split(' ').any(|p| p.starts_with(&q)));
        if serve && !v.iter().any(|a| a.lugar == l && a.linha.is_none()) { v.push(Achado { nome: nome.into(), glifo, lugar: l, linha: None }); }
    }
    v.truncate(ACHADOS);
    v
}

/// O B sai da busca antes de sair das Configurações.
pub fn sair_da_busca(ui: &mut UiState) -> bool {
    let havia = buscando(ui);
    ui.ajustes_busca.clear();
    ui.xbox.ajustes.achado = 0;
    havia
}

/* ------------------------------------------------------------------ */
/* Navegação                                                           */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn navegar(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceita: bool, antes: bool, depois: bool) -> Option<usize> {
    ui.settings_section = ui.settings_section.min(Secao::ALL.len() - 1);
    let (mut cat, mut bloco) = lugar(ui);
    let anda = |v: usize, menos: u32, mais: u32, n: usize| v.saturating_add(mais as usize).saturating_sub(menos as usize).min(n.max(1) - 1);
    // Nos blocos, na última linha pode faltar o da direita: o foco fica no que há.
    let na_grade = |v: usize, n: usize| {
        let novo = anda(v / 2, cima, baixo, n.div_ceil(2)) * 2 + anda(v % 2, esquerda, direita, 2);
        if novo < n { novo } else if baixo > 0 { n.max(1) - 1 } else { v }
    };

    if buscando(ui) {
        let v = achados(ui);
        ui.xbox.ajustes.achado = na_grade(ui.xbox.ajustes.achado.min(v.len().max(1) - 1), v.len());
        if let Some(a) = v.get(ui.xbox.ajustes.achado).filter(|_| aceita) {
            sair_da_busca(ui);
            guardar(ui, a.lugar);
            ui.xbox.ajustes.trilho = false;
            abrir(ui, para(a.lugar));
            if let Some(i) = a.linha { ui.settings_action = i; }
        }
        return None;
    }
    if ui.settings_focus == Coluna::Categories {
        if antes || depois {
            cat = (cat + if depois { 1 } else { CATEGORIAS.len() - 1 }) % CATEGORIAS.len();
            guardar(ui, (cat, 0));
            return None;
        }
        if ui.xbox.ajustes.trilho {
            let nova = anda(cat, cima, baixo, CATEGORIAS.len());
            if nova != cat { bloco = 0; }
            guardar(ui, (nova, bloco));
            if direita > 0 || aceita { ui.xbox.ajustes.trilho = false; }
            return None;
        }
        if esquerda > 0 && bloco % 2 == 0 {
            guardar(ui, (cat, bloco));
            ui.xbox.ajustes.trilho = true;
            return None;
        }
        bloco = na_grade(bloco, CATEGORIAS[cat].1.len());
        guardar(ui, (cat, bloco));
        if aceita { abrir(ui, para((cat, bloco))); }
        return None;
    }

    let v = para((cat, bloco));
    if antes || depois {
        // Só pelas páginas daqui: as do sistema têm as próprias.
        let todas: Vec<_> = todos().filter(|&l| !matches!(para(l), Vai::Sistema(_) | Vai::Secao(Secao::Emulators))).collect();
        let k = todas.iter().position(|l| *l == (cat, bloco)).unwrap_or(0);
        let nova = todas[(k + if depois { 1 } else { todas.len() - 1 }) % todas.len()];
        guardar(ui, nova);
        entrar(ui, nova);
        return None;
    }
    guardar(ui, (cat, bloco));
    ui.xbox.ajustes.trilho = false;
    let acao = ui.settings_action;
    if v == Vai::Secao(Secao::Notificacoes) {
        // Pela esquerda não se sai: no console, quem volta é o B.
        if let Some(i) = galeria_avisos::navegar(acao, cima, baixo, esquerda, direita) { ui.settings_action = i; }
    } else {
        ui.settings_action = andar(&colunas(v, ui), acao, cima, baixo, esquerda, direita);
    }
    if ui.settings_action != acao { desarmar(ui); }
    if !aceita { return None; }
    if let Some(l) = liga(ui.settings_action) {
        abrir(ui, l.2);
        return None;
    }
    Some(ui.settings_action)
}

fn desarmar(ui: &mut UiState) {
    ui.source_remove_armed.clear();
    ui.seguranca_armada = None;
}

/// Abre a página: as do sistema são do laço, que vê `abrir` e pede as linhas dela.
fn abrir(ui: &mut UiState, v: Vai) {
    match v {
        Vai::Secao(Secao::Emulators) => abrir(ui, Vai::Sistema(Pagina::Emulators)),
        Vai::Sistema(p) => {
            ui.system.page = p;
            // Na rede o foco começa nas opções; o resto começa na primeira linha.
            ui.system.selected = if p == Pagina::Network { EXTRA } else { 0 };
            ui.system.snapshot = crate::system_panel::Snapshot { page: p, ..Default::default() };
            ui.system.abrir = Some(p);
        }
        v => { guardar(ui, achar(v)); entrar(ui, achar(v)); }
    }
}

fn entrar(ui: &mut UiState, l: (usize, usize)) {
    desarmar(ui);
    ui.settings_focus = Coluna::Actions;
    // Na escolha em uso, quando a página é de escolher uma.
    let (v, s) = (para(l), para(l).secao());
    let c = colunas(v, ui);
    let primeira = c.first().and_then(|c| c.1.first()).copied().unwrap_or(0);
    ui.settings_action = c.first().and_then(|c| c.1.iter().copied().find(|i| s != Secao::Notificacoes && opcao(s, *i, ui).ponta == Ponta::Escolhe(true))).unwrap_or(primeira);
    ui.xbox.ajustes.trilho = false;
}

/// O direcional nas páginas do sistema.
pub fn andar_no_sistema(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32) {
    if cima + baixo + esquerda + direita == 0 { return; }
    ui.system.selected = andar(&do_sistema(ui), ui.system.selected, cima, baixo, esquerda, direita);
}

/// Só nas capturas: `categoria,bloco` põe o foco na entrada.
pub fn ajustes_por_captura(ui: &mut UiState, onde: &str) {
    let v: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    // `?energia` mostra a busca.
    if let Some(b) = onde.strip_prefix('?') { ui.ajustes_busca = b.into(); }
    let cat = v.first().copied().unwrap_or(0).min(CATEGORIAS.len() - 1);
    let bloco = v.get(1).copied();
    ui.settings_focus = Coluna::Categories;
    guardar(ui, (cat, bloco.unwrap_or(0).min(CATEGORIAS[cat].1.len() - 1)));
    (ui.xbox.ajustes.trilho, ui.xbox.ajustes.dentro) = (bloco.is_none(), true);
    // Um terceiro número abre o bloco, com o foco nessa opção.
    if let Some(n) = v.get(2) {
        let l = lugar(ui);
        abrir(ui, para(l));
        if ui.system.abrir.is_none() { ui.settings_action = colunas(para(l), ui).into_iter().flat_map(|c| c.1).nth(*n).unwrap_or(0); }
    }
}

/// O tempo daqui. Devolve se a página ainda desliza.
pub(super) fn animar(ui: &mut UiState, dt: f32) -> bool {
    let dentro = matches!(ui.screen, Screen::Settings | Screen::SystemPanel);
    if dentro && !ui.xbox.ajustes.dentro {
        // Cada visita começa em "Geral", como no console, a não ser que quem abriu peça um lugar.
        ui.xbox.ajustes.trilho = ui.settings_focus == Coluna::Categories;
        if ui.screen == Screen::SystemPanel { guardar(ui, achar(Vai::Sistema(ui.system.page))); }
        else if ui.settings_focus == Coluna::Categories && ui.settings_section == ui.xbox.ajustes.saida { guardar(ui, (0, 0)); }
        ui.xbox.ajustes.desliza = Corrida::em(0.0);
    }
    ui.xbox.ajustes.dentro = dentro;
    if !dentro {
        ui.xbox.ajustes.saida = ui.settings_section;
        if !ui.ajustes_busca.is_empty() { sair_da_busca(ui); }
        return false;
    }
    if ui.screen == Screen::SystemPanel && ui.system.page == Pagina::Storage && ha_jogos(ui) {
        let (l, n) = (ui.system.selected, ui.system.snapshot.rows.len());
        // Os botões da esquerda não mexem na lista; dela, a vizinha de baixo está sempre à vista.
        let fim = |i: usize| { let (y, h) = lugar_na_lista(ui, i); y + h };
        let alvo = if l >= n { ui.xbox.ajustes.desliza.agora(ROLAR) } else { (fim((l + 1).min(n - 1)) - CABE_NA_LISTA).max(0.0) / DP };
        if ui.motion.reduced || l >= n { ui.xbox.ajustes.desliza = Corrida::em(alvo); return false; }
        return ui.xbox.ajustes.desliza.ir(alvo, dt, ROLAR);
    }
    let (em, total, cabem) = match ui.screen {
        Screen::SystemPanel => {
            let c = do_sistema(ui);
            let (k, l) = onde(&c, ui.system.selected);
            match ui.system.page {
                // As unidades rolam para baixo; o foco nos botões da esquerda não as mexe.
                Pagina::Storage => (if k == 0 { 0 } else { l }, ui.system.snapshot.rows.len(), 3),
                Pagina::Network => (k, c.len(), 2),
                Pagina::Boot => (0, 0, 1),
                _ => (k, c.len(), COLUNAS),
            }
        }
        _ if ui.settings_focus == Coluna::Actions && secao(ui) != Secao::Notificacoes => {
            let c = colunas(para(lugar(ui)), ui);
            (onde(&c, ui.settings_action).0, c.len(), COLUNAS)
        }
        _ => (0, 0, COLUNAS),
    };
    let alvo = em.saturating_sub(cabem - 1).min(total.saturating_sub(cabem)) as f32;
    if ui.motion.reduced { ui.xbox.ajustes.desliza = Corrida::em(alvo); return false; }
    ui.xbox.ajustes.desliza.ir(alvo, dt, ROLAR)
}

/* ------------------------------------------------------------------ */
/* Desenho                                                             */
/* ------------------------------------------------------------------ */

/// O que um botão das páginas mostra.
#[derive(Clone, Copy, Default)]
pub(super) struct Botao<'a> {
    pub nome: &'a str,
    pub valor: &'a str,
    pub marca: Marca,
    pub apagado: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Marca { #[default] Nenhuma, Caixa(bool), Uso, Abre }

impl Tela<'_, '_, '_> {
    /// O título de uma página: a categoria forte e o nome liso do lado.
    pub(super) fn titulo_da_pagina(&mut self, x: f32, cy: f32, forte: &str, nome: &str) {
        let w = self.menor(M48, 1.0, x, cy, forte, 900.0, TEXTO);
        self.menor(D48, 1.0, x + w + 19.0, cy, nome, self.r.w - x * 2.0 - w, TEXTO);
    }

    /// O nome de uma coluna de botões.
    pub(super) fn rotulo_da_coluna(&mut self, x: f32, nome: &str) { self.fala_ate(R26, x - 1.0, 224.0, nome, PX - 40.0, TEXTO); }

    pub(super) fn botao_da_pagina(&mut self, x: f32, y: f32, b: Botao, foco: bool) {
        let cor = if b.apagado { NOME_DESLIGADO } else { TEXTO };
        self.ret(x, y, CW, CH, 3.0, if foco { BLOCO_FOCO } else if b.apagado { DESLIGADO } else { BLOCO });
        let larg = if matches!(b.marca, Marca::Caixa(_) | Marca::Abre) { CW - 92.0 } else { CW - 44.0 };
        if !b.valor.is_empty() {
            self.fala_ate(R26, x + 22.0, y + 28.0, b.nome, larg, cor);
            self.fala_ate(R26, x + 22.0, y + 73.0, b.valor, larg, if b.apagado { NOME_DESLIGADO } else { CINZA });
        } else {
            let l = self.quebra(R26, b.nome, larg, 2);
            for (k, t) in l.iter().enumerate() { self.fala(R26, x + 22.0, y + if l.len() == 1 { 51.0 } else { 34.0 + ENTRELINHA * k as f32 }, t, cor); }
        }
        match b.marca {
            Marca::Caixa(v) => self.caixinha(x + 384.0, y + 35.0, v, cor),
            Marca::Uso => self.fino(CANTO_USO, x + CW - 27.5, y + 27.5, 55.0, TEXTO),
            Marca::Abre => self.fino(BAIXO, x + 400.0, y + 48.0, 30.0, cor),
            Marca::Nenhuma => {}
        }
        if foco { self.borda(x, y, CW, CH, 8.0, 5.0); }
    }

    pub(super) fn caixinha(&mut self, x: f32, y: f32, v: bool, cor: Color) {
        let s = self.r.s;
        self.list.bordered(x * s, y * s, 32.0 * s, 32.0 * s, alpha(BRANCO, 0.0), cor, 2.0 * s, 3.0 * s);
        if v { self.fino(icon::CHECK, x + 16.0, y + 16.5, 25.0, cor); }
    }

    /// Um texto corrido, com `cy` na primeira linha. Devolve onde a linha seguinte cairia.
    pub(super) fn corrido(&mut self, k: usize, x: f32, cy: f32, t: &str, larg: f32, max: usize, cor: Color) -> f32 {
        if t.is_empty() { return cy; }
        let l = self.quebra(k, t, larg, max.max(1));
        for (n, t) in l.iter().enumerate() { self.fala(k, x, cy + ENTRELINHA * n as f32, t, cor); }
        cy + ENTRELINHA * l.len() as f32
    }

    /// O nome e, embaixo, o valor em cinza, como nos cartões do console.
    fn par(&mut self, x: f32, cy: f32, nome: &str, valor: &str) {
        self.fala_ate(R26, x, cy, nome, CW - 44.0, TEXTO);
        self.fala_ate(R26, x, cy + ENTRELINHA, valor, CW - 44.0, CINZA);
    }

    /// A caixa preta do canto de baixo, com o que os outros botões fazem.
    pub(super) fn dica(&mut self, texto: &str) {
        // As que não cabem saem: primeiro as que só dizem como andar, depois as do fim.
        let mut partes: Vec<&str> = texto.split("   ").filter(|p| !p.is_empty()).collect();
        while partes.len() > 1 {
            let at = self.list.mark();
            let w = self.legenda(0.0, 0.0, &partes.join("   "));
            self.list.apagar(at);
            if w + 52.5 <= self.r.w - 160.0 { break; }
            let sai = partes.iter().position(|p| p.starts_with("[DPAD]")).or_else(|| partes.iter().position(|p| ["[LT]", "[RT]"].iter().any(|b| p.starts_with(b))))
                .or_else(|| partes.iter().position(|p| ["[LB]", "[RB]"].iter().any(|b| p.starts_with(b)))).unwrap_or(partes.len() - 2);
            partes.remove(sai);
        }
        if partes.is_empty() { return; }
        let texto = &partes.join("   ");
        self.legendas(self.r.w - 98.0, self.r.h - 120.0, 56.0, argb(0xff070707), 3.0, texto);
    }

    /// Uma caixa de legendas que acaba em `x_fim`: cada botão no anel de traço fino do console,
    /// na cor dele, e o que ele faz. Os ombros, e os símbolos do PlayStation, seguem com o
    /// desenho de sempre.
    pub(super) fn legendas(&mut self, x_fim: f32, y: f32, h: f32, fundo: Color, raio: f32, texto: &str) {
        let at = self.list.mark();
        let lw = self.legenda(0.0, 0.0, texto);
        self.list.apagar(at);
        let x = x_fim - lw - 52.5;
        self.ret(x, y, lw + 52.5, h, raio, fundo);
        self.legenda(x + 19.5, y + h * 0.5, texto);
    }

    pub(super) fn legenda(&mut self, x: f32, cy: f32, texto: &str) -> f32 {
        use crate::controller_glyphs::{pieces, Button, Family};
        let (s, ui) = (self.r.s, self.ui);
        let familia = ui.controller_icons.resolve(ui.controller);
        let mut pen = x;
        let mut aberto: Option<(Button, f32)> = None;
        // Um alvo do mouse por botão, com o texto dele (como em `prompt`).
        let fecha = |t: &mut Self, a: &mut Option<(Button, f32)>, fim: f32| if let Some((b, de)) = a.take() {
            t.list.alvo((de - 8.0) * s, (cy - 28.0) * s, (fim - de + 16.0) * s, 56.0 * s, crate::layout::Gesto::Botao(b));
        };
        for (plano, botao) in pieces(texto) {
            let Some(b) = botao else {
                let t = plano.trim();
                if !t.is_empty() {
                    let lw = self.mede(R26, t);
                    self.fala(R26, pen + 18.5, cy + 1.0, t, BRANCO);
                    pen += 18.5 + lw;
                    fecha(self, &mut aberto, pen);
                }
                continue;
            };
            if pen > x { pen += if aberto.is_some() { 10.0 } else { 34.0 }; }
            fecha(self, &mut aberto, pen - 10.0);
            aberto = Some((b, pen));
            if let Some((letra, cor)) = b.do_console().filter(|_| familia == Family::Xbox) {
                let cor = argb(cor);
                self.list.bordered(pen * s, (cy - 16.0) * s, 32.0 * s, 32.0 * s, alpha(cor, 0.0), cor, 2.2 * s, 16.0 * s);
                let lw = self.mede(N18, letra) * 0.92;
                self.menor(N18, 0.92, pen + 16.0 - lw * 0.5, cy + 0.5, letra, 40.0, cor);
                pen += 32.0;
            } else if ui.controller_art {
                self.list.controller_icon(ui, b, pen * s, (cy - 19.0) * s, 38.0 * s, BRANCO);
                pen += 38.0;
            } else {
                let nome = b.fallback(familia);
                self.fala(R26, pen, cy + 1.0, nome, BRANCO);
                pen += self.mede(R26, nome);
            }
        }
        fecha(self, &mut aberto, pen);
        pen - x
    }

    /// A página que chega: acende subindo de leve.
    pub(super) fn chega(&mut self, at: usize) {
        let p = if self.ui.motion.reduced { 1.0 } else { trecho(self.ui.xbox.tela_t, 0.0, 0.20) };
        if p < 1.0 { self.list.shift_fade(at, 0.0, (1.0 - p) * 22.0 * self.r.s, p); }
    }

    /// A explicação da opção em foco: na coluna vaga do lado; sem uma, embaixo da coluna dela.
    /// Devolve o lugar da linha seguinte quando ainda cabe mais texto, na coluna vaga.
    fn explica(&mut self, colunas: usize, (k, n): (usize, usize), rola: f32, texto: &str, cor: Color) -> Option<(f32, f32, f32)> {
        if colunas < COLUNAS {
            let x = X0 + PX * colunas as f32 + 70.0;
            let larg = (self.r.w - x - 90.0).clamp(300.0, 560.0);
            let y = self.corrido(R26, x, 284.0, texto, larg, 8, cor);
            return Some((x, if texto.is_empty() { y } else { y + ENTRELINHA }, larg));
        }
        let base = Y0 + PY * n.saturating_sub(1) as f32 + CH + 34.0;
        let cabem = ((940.0 - base) / ENTRELINHA).floor().max(1.0) as usize + 1;
        self.corrido(R26, X0 + PX * (k as f32 - rola) + 14.0, base, texto, CW - 14.0, cabem, cor);
        None
    }
}

#[allow(clippy::too_many_arguments)]
pub fn ajustes(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    let mut galeria = false;
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO_P, 0.0);
        if ui.settings_focus == Coluna::Categories { entrada(t); return; }
        let at = t.list.mark();
        galeria = pagina_da_secao(t);
        t.chega(at);
    });
    // A vitrine das notificações é a mesma dos outros temas, no lugar das colunas.
    if galeria {
        let m = &ui.motion;
        galeria_avisos::desenhar(list, atlas, fonts, ui, w, h, m.action_scroll.get(galeria_avisos::rolagem(ui.settings_action) as f32), 0.0, 1.0, 1.0);
    }
}

fn entrada(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let (cat, bloco) = lugar(ui);
    let busca = buscando(ui);
    let trilho = ui.xbox.ajustes.trilho && !busca;
    t.ret(TRILHO - 1.0, 0.0, 2.0, t.r.h, 0.0, FIO);

    /* ---------------- a coluna ---------------- */
    t.fino(ENGRENAGEM, 126.0, 85.0, 42.0, argb(0xffc8c8c8));
    t.avatar(160.0, 66.0, 38.0);
    // O número do fim do gamertag é menor e cinza.
    let (nome, sufixo) = ui.gamertag.as_deref().map_or(("Perfil local", ""), |g| g.find('#').map_or((g, ""), |i| g.split_at(i)));
    let lw = t.fala_ate(R26, 214.0, 86.0, nome, 240.0, BRANCO);
    t.fala_ate(R20, 214.0 + lw + 1.0, 88.0, sufixo, 60.0, CINZA);
    for (i, (nome, _)) in CATEGORIAS.iter().enumerate() {
        let cy = LINHA_Y + LINHA_P * i as f32;
        if i == cat && !busca {
            t.ret(0.0, cy - 34.0, 474.0, 64.0, 0.0, if trilho { BLOCO_FOCO } else { BLOCO });
            t.ret(474.0, cy - 34.0, 8.0, 64.0, 0.0, VERDE);
        }
        t.fala_ate(R26, 109.0, cy, nome, 350.0, TEXTO);
        if i == cat && trilho { t.borda(8.0, cy - 26.0, 458.0, 48.0, 8.0, 3.0); }
        t.list.alvo_foco(0.0, (cy - 34.0) * s, 474.0 * s, LINHA_P * s, i == cat && trilho, |ui, i| { sair_da_busca(ui); guardar(ui, (i, 0)); ui.xbox.ajustes.trilho = true; }, i);
    }

    /* ---------------- os blocos, ou o que a busca achou ---------------- */
    let at = t.list.mark();
    if busca {
        let v = achados(ui);
        let aqui = ui.xbox.ajustes.achado.min(v.len().max(1) - 1);
        t.menor(D48, 1.0, 528.0, 89.0, &format!("Resultados de “{}”", ui.ajustes_busca.trim()), t.r.w - 640.0, BRANCO);
        if v.is_empty() { t.fala(R26, BX, BY + 26.0, "Nenhuma configuração com esse nome.", TEXTO); }
        for (i, a) in v.iter().enumerate() {
            let de = if a.linha.is_some() { CATEGORIAS[a.lugar.0].1[a.lugar.1].0 } else { CATEGORIAS[a.lugar.0].0 };
            um_bloco(t, i, a.glifo, &a.nome, de, i == aqui, |ui, i| ui.xbox.ajustes.achado = i);
        }
        if !v.is_empty() { t.borda(BX + BPX * (aqui % 2) as f32, BY + BPY * (aqui / 2) as f32, BW, BH, 8.0, 5.0); }
    } else {
        t.menor(D48, 1.0, 528.0, 89.0, CATEGORIAS[cat].0, 900.0, BRANCO);
        for (i, (nome, glifo, _)) in CATEGORIAS[cat].1.iter().enumerate() {
            um_bloco(t, i, *glifo, nome, "", !trilho && i == bloco, |ui, i| { let c = lugar(ui).0; guardar(ui, (c, i.min(CATEGORIAS[c].1.len() - 1))); ui.xbox.ajustes.trilho = false; });
        }
        if !trilho { t.borda(BX + BPX * (bloco % 2) as f32, BY + BPY * (bloco / 2) as f32, BW, BH, 8.0, 5.0); }
        t.chega(at);
    }
    if ui.keyboard.is_none() { t.dica(if busca { "[Y] Buscar   [B] Limpar" } else { "[Y] Buscar" }); }
}

/// Um bloco da entrada. `de` diz de que página é um resultado da busca.
fn um_bloco(t: &mut Tela, i: usize, glifo: char, nome: &str, de: &str, foco: bool, ir: fn(&mut UiState, usize)) {
    let (x, y, s) = (BX + BPX * (i % 2) as f32, BY + BPY * (i / 2) as f32, t.r.s);
    t.ret(x, y, BW, BH, 3.0, if foco { BLOCO_FOCO } else { BLOCO });
    t.fino(glifo, x + 52.0, y + 67.0, if super::DA_CASA.contains(&glifo) { 42.0 } else { 36.0 }, BRANCO);
    if de.is_empty() {
        let l = t.quebra(R26, nome, BW - 124.0, 2);
        for (k, n) in l.iter().enumerate() { t.fala(R26, x + 100.0, y + 68.0 + (k as f32 - (l.len() - 1) as f32 * 0.5) * ENTRELINHA, n, TEXTO); }
    } else {
        t.fala_ate(R26, x + 100.0, y + 50.0, nome, BW - 124.0, TEXTO);
        t.fala_ate(R26, x + 100.0, y + 50.0 + ENTRELINHA, de, BW - 124.0, CINZA);
    }
    t.list.alvo_foco(x * s, y * s, BW * s, BH * s, foco, ir, i);
}

/// Este console, para a página de informações: lido uma vez, que nada disso muda com ele ligado.
fn deste_console() -> &'static [String; 2] {
    static C: std::sync::OnceLock<[String; 2]> = std::sync::OnceLock::new();
    C.get_or_init(|| [std::env::var("COMPUTERNAME").unwrap_or_default(), crate::console_boot::windows()])
}

/// O cartão de informações por cima do primeiro botão, em duas das páginas. Devolve o alto do
/// botão que fica embaixo dele.
fn cartao(t: &mut Tela, s: Secao) -> Option<f32> {
    let ui = t.ui;
    match s {
        Secao::Sistema => {
            t.ret(X0, Y0, CW, 453.0, 3.0, CARTAO);
            let tela = valor(Secao::Tela, L_RESOLUCAO, ui, &opcao(Secao::Tela, L_RESOLUCAO, ui));
            let [nome, windows] = deste_console();
            let pares = [("Nome do console", nome.as_str()), ("Versão do Matrix", env!("CARGO_PKG_VERSION")), ("Versão do Windows", windows.as_str()), ("Tela", tela.as_str())];
            for (k, (n, v)) in pares.into_iter().enumerate() { t.par(X0 + 23.0, 308.0 + 90.0 * k as f32, n, v); }
            Some(737.0)
        }
        Secao::Celular => {
            t.ret(X0, Y0, CW, 490.0, 3.0, CARTAO);
            let mut y = t.corrido(R26, X0 + 24.0, 307.0, "Com os recursos remotos ligados, você entra neste console pelo celular a qualquer momento.", CW - 48.0, 4, TEXTO) + ENTRELINHA;
            for l in ["• Ligue o Matrix e abra jogos", "• Troque de tela, de som e de volume", "• Baixe jogos e acompanhe os downloads", "• O celular precisa estar na mesma rede do console"] { y = t.corrido(R26, X0 + 24.0, y, l, CW - 48.0, 2, TEXTO); }
            Some(773.0)
        }
        _ => None,
    }
}

/// Uma seção aberta. Devolve se a vitrine das notificações entra no lugar das colunas.
fn pagina_da_secao(t: &mut Tela) -> bool {
    let ui = t.ui;
    let (cat, bloco) = lugar(ui);
    let (nome, _, v) = CATEGORIAS[cat].1[bloco];
    let s = v.secao();
    t.titulo_da_pagina(111.0, 88.0, CATEGORIAS[cat].0, nome);
    let (estado, detalhe) = lista::estado(s, ui);
    let recado = lista::recado(s, ui);

    if s == Secao::Notificacoes {
        let l = lista::linha(s, ui.settings_action, ui);
        t.rotulo_da_coluna(X0, "Conquista desbloqueada");
        let y = t.corrido(S26, 111.0, 305.0, &l.titulo, 400.0, 2, TEXTO);
        let y = t.corrido(R26, 111.0, y, &l.detalhe, 400.0, 6, TEXTO);
        t.corrido(R26, 111.0, y + ENTRELINHA, &estado, 400.0, 3, CINZA);
        return true;
    }

    let c = colunas(v, ui);
    let foco = onde(&c, ui.settings_action);
    let rola = ui.xbox.ajustes.desliza.agora(ROLAR);
    let no_cartao = cartao(t, s);
    let linhas: Vec<Vec<(usize, Linha)>> = c.iter().map(|(_, l)| l.iter().map(|&i| (i, opcao(s, i, ui))).collect()).collect();
    for (k, (titulo, _)) in c.iter().enumerate() {
        let x = X0 + PX * (k as f32 - rola);
        if x > t.r.w || x + CW < 0.0 { continue; }
        t.rotulo_da_coluna(x, titulo);
        for (n, (i, l)) in linhas[k].iter().enumerate() {
            let y = no_cartao.filter(|_| k == 0).unwrap_or(Y0 + PY * n as f32);
            let v = valor(s, *i, ui, l);
            let marca = match l.ponta { Ponta::Liga(v) => Marca::Caixa(v), Ponta::Escolhe(true) => Marca::Uso, _ if *i == L_RESOLUCAO => Marca::Abre, _ => Marca::Nenhuma };
            t.botao_da_pagina(x, y, Botao { nome: &l.titulo, valor: &v, marca, apagado: false }, (k, n) == foco);
            if s == Secao::Xbox && *i == lista::XBOX_SAVES_TODOS {
                if let Some(q) = ui.saves_lote.as_ref().filter(|q| q.erro.is_empty() && !q.terminou && q.total > 0) {
                    t.ret(x, y + CH - 6.0, CW, 6.0, 0.0, argb(0xff616161));
                    t.ret(x, y + CH - 6.0, CW * (q.feitos as f32 / q.total as f32).min(1.0), 6.0, 0.0, FOCO);
                }
            }
            let e = t.r.s;
            t.list.alvo_clique(x * e, y * e, CW * e, CH * e, (k, n) == foco, |ui, i| { ui.settings_focus = Coluna::Actions; ui.settings_action = i; }, *i);
        }
    }

    if let Some((_, l)) = linhas.get(foco.0).and_then(|c| c.get(foco.1)) {
        let resto = t.explica(c.len(), (foco.0, linhas[foco.0].len()), rola, &l.detalhe, if l.erro { ERRO } else { TEXTO });
        if let Some((x, y, larg)) = resto {
            match s {
                // O que se digita no celular, bem à vista.
                Secao::Celular if ui.celular_ligado && !ui.celular_endereco.is_empty() => {
                    t.par(x, y + 10.0, "Abra no celular", &ui.celular_endereco);
                    t.par(x, y + 100.0, "Código", &ui.celular_codigo);
                }
                // O volume e a caixinha já dizem como o som está.
                Secao::Sistema | Secao::Som => {}
                Secao::Celular if !ui.celular_ligado => {}
                _ => {
                    // Como a página está agora: o console põe em negrito, com o resto em cinza.
                    let y = t.corrido(S26, x, y + 10.0, &estado, larg, 2, TEXTO);
                    if detalhe != l.detalhe { t.corrido(R26, x, y + 10.0, &detalhe, larg, 5, CINZA); }
                }
            }
        }
        if v == Vai::Secao(Secao::Controle) && foco.0 == 0 {
            // Como os botões ficam com os símbolos escolhidos.
            let y = Y0 + PY * 3.0 + if c.len() < COLUNAS { 20.0 } else { 100.0 };
            t.legenda(X0 + 14.0 - PX * rola, y + 18.0, "[A] [B] [X] [Y]");
        }
    }
    if !recado.is_empty() { t.fala_ate(R26, 111.0, t.r.h - 92.0, recado, 1260.0, CINZA); }
    let armada = !ui.source_remove_armed.is_empty() || ui.seguranca_armada.is_some();
    t.dica(match s {
        _ if armada => "[B] Cancelar",
        Secao::Fontes if ui.settings_action >= lista::FONTES_ACTIONS => "[X] Remover",
        Secao::Tela => match lista::estado_da_tela(ui, ui.settings_action) {
            Some(EstadoTela::Ligada) => "[X] Desligar tela",
            Some(EstadoTela::Desligada) => "[X] Ligar tela",
            _ => "",
        },
        _ => "",
    });
    false
}

/// As páginas do sistema (rede, energia, armazenamento, atualizações, áudio…).
pub fn sistema(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO_P, 0.0);
        let at = t.list.mark();
        match ui.system.page {
            Pagina::Network => rede(t),
            Pagina::Storage => armazenamento(t),
            Pagina::Boot => energia(t),
            _ => do_painel(t),
        }
        t.chega(at);
        if ui.system.pergunta() { confirmar(t, w, h); }
    });
}

fn alvo(t: &mut Tela, x: f32, y: f32, w: f32, h: f32, foco: bool, i: usize) {
    let s = t.r.s;
    t.list.alvo_clique(x * s, y * s, w * s, h * s, foco, |ui, i| ui.system.selected = i, i);
}

/// O recado do painel, ou que ele ainda está lendo.
fn recado(ui: &UiState) -> &str {
    if ui.system.busy && ui.system.snapshot.message.is_empty() { "Consultando o sistema…" } else { ui.system.snapshot.message.as_str() }
}

/// As que são só colunas de opções: a resolução, a saída de áudio, as versões, os emuladores e
/// o jogo remoto.
fn do_painel(t: &mut Tela) {
    let ui = t.ui;
    let (forte, nome) = match ui.system.page {
        Pagina::Display => ("Geral", "Resolução"),
        Pagina::Audio => ("Geral", "Saída de áudio"),
        Pagina::Emulators => ("Sistema", "Clássicos"),
        p => { let (c, b) = achar(Vai::Sistema(p)); (CATEGORIAS[c].0, CATEGORIAS[c].1[b].0) }
    };
    t.titulo_da_pagina(111.0, 88.0, forte, nome);
    let linhas = &ui.system.snapshot.rows;
    let c = do_sistema(ui);
    let rola = ui.xbox.ajustes.desliza.agora(ROLAR);
    // Nas escolhas e nas versões o botão leva só o nome: o resto é explicação.
    let so_nome = matches!(ui.system.page, Pagina::Updates | Pagina::Display | Pagina::Audio);
    let cabe = |t: &Tela, v: &str| t.mede(R26, v) <= CW - 44.0;
    for (k, (titulo, itens)) in c.iter().enumerate() {
        let x = X0 + PX * (k as f32 - rola);
        if x > t.r.w || x + CW < 0.0 { continue; }
        t.rotulo_da_coluna(x, titulo);
        for (n, &i) in itens.iter().enumerate() {
            let (y, l, foco) = (Y0 + PY * n as f32, &linhas[i], i == ui.system.selected);
            let em_uso = so_nome && l.detail.starts_with("Em uso");
            let nome = if l.key == "download" && !l.enabled { "Nenhuma atualização disponível" } else { l.label.as_str() };
            let valor = if so_nome || !cabe(t, &l.detail) { "" } else { l.detail.as_str() };
            t.botao_da_pagina(x, y, Botao { nome, valor, marca: if em_uso { Marca::Uso } else { Marca::Nenhuma }, apagado: !l.enabled }, foco);
            alvo(t, x, y, CW, CH, foco, i);
        }
    }
    let foco = onde(&c, ui.system.selected);
    let mut texto = String::new();
    if let Some(l) = linhas.get(ui.system.selected) {
        let com_valor = !so_nome && !l.detail.is_empty() && cabe(t, &l.detail);
        // O nome que não coube no botão vai inteiro aqui.
        if t.quebra(R26, &l.label, CW - 44.0, 9).len() > if com_valor { 1 } else { 2 } { texto = format!("{} ", l.label); }
        // A marca do canto já diz qual está em uso.
        if !com_valor && l.detail != "Em uso" { texto += &l.detail; }
    }
    let aviso = recado(ui);
    match t.explica(c.len(), (foco.0, c.get(foco.0).map_or(0, |c| c.1.len())), rola, texto.trim(), TEXTO) {
        Some((x, y, larg)) => { t.corrido(R26, x, y, aviso, larg, 8, CINZA); }
        None => { t.fala_ate(R26, 111.0, t.r.h - 92.0, aviso, 1260.0, CINZA); }
    }
    if matches!(ui.system.page, Pagina::Emulators | Pagina::Remote | Pagina::Audio) { t.dica("[X] Atualizar"); }
}

/// "Rede": as opções, as redes sem fio e, à direita, como a ligação está.
fn rede(t: &mut Tela) {
    let ui = t.ui;
    let linhas = &ui.system.snapshot.rows;
    t.menor(D80, 0.85, REDE_X + 1.0, 241.0, "Rede", 600.0, TEXTO);
    let rola = ui.xbox.ajustes.desliza.agora(ROLAR);
    for (k, (_, itens)) in do_sistema(ui).iter().enumerate() {
        let coluna = k as f32 - rola;
        // A terceira coluna é a do estado: as redes não passam por cima dela.
        if !(-1.2..=1.05).contains(&coluna) { continue; }
        for (n, &i) in itens.iter().enumerate() {
            let (x, y, foco) = (REDE_X + PX * coluna, REDE_Y + PY * n as f32, i == ui.system.selected);
            let b = match i.checked_sub(EXTRA) {
                Some(e) => Botao { nome: extras(Pagina::Network)[e].0, ..Default::default() },
                None => { let l = &linhas[i]; Botao { nome: &l.label, valor: &l.detail, apagado: !l.enabled, ..Default::default() } }
            };
            t.botao_da_pagina(x, y, b, foco);
            alvo(t, x, y, CW, CH, foco, i);
        }
    }
    let x = REDE_X + PX * 2.0;
    let larg = (t.r.w - x - 60.0).max(300.0);
    t.fala(S26, x, 357.0, "Estado atual da rede", TEXTO);
    let mut y = 421.0;
    if let Some(l) = linhas.iter().find(|l| l.detail.starts_with("Conectado")) {
        t.fala_ate(R26, x, y, &l.label, 390.0, CINZA);
        t.fino(icon::WIFI, x + 419.0, y, 34.0, TEXTO);
        y += 50.0;
    }
    // Com internet e sem rede sem fio, a ligação é pelo cabo.
    if y < 422.0 && recado(ui).starts_with("Internet") { t.fino(CABOS, x + 419.0, y, 34.0, TEXTO); }
    for parte in recado(ui).split(" · ") { y = t.corrido(R26, x, y, parte, larg, 4, CINZA) + 17.4; }
}

/// "519,7 GB", e de mil para cima "1,8 TB".
fn espaco(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    if gb >= 1000.0 { format!("{:.1} TB", gb / 1024.0).replace('.', ",") } else { crate::queue::tamanho(bytes) }
}

/// "35,2%".
fn por_cento(parte: f64) -> String { format!("{parte:.1}%").replace('.', ",") }

/// A altura das unidades e a de um jogo, quando a lista tem jogos: com os cartões grandes do
/// console, eles só apareceriam depois de rolar.
const UNIDADE: f32 = 132.0;
const JOGO: f32 = 92.0;
const VAO: f32 = 10.0;
const CABE_NA_LISTA: f32 = 820.0;

fn ha_jogos(ui: &UiState) -> bool { ui.system.snapshot.rows.len() > ui.system.snapshot.discos.len() }

/// Onde a linha começa, sem contar a rolagem, e a altura dela.
fn lugar_na_lista(ui: &UiState, i: usize) -> (f32, f32) {
    if !ha_jogos(ui) { return (DP * i as f32, DH); }
    let nd = ui.system.snapshot.discos.len();
    if i < nd { return ((UNIDADE + VAO) * i as f32, UNIDADE); }
    ((UNIDADE + VAO) * nd as f32 + 14.0 + (JOGO + VAO) * (i - nd) as f32, JOGO)
}

/// Uma unidade no cartão baixo: a rosca, o nome e o espaço.
fn unidade_baixa(t: &mut Tela, y: f32, larg: f32, nome: &str, disco: (u64, u64), nota: &str) {
    let (s, d, cx, cy) = (t.r.s, 96.0, DX + 76.0, y + UNIDADE * 0.5);
    let usado = if disco.1 > 0 { 1.0 - disco.0 as f64 / disco.1 as f64 } else { 0.0 };
    t.list.arco((cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, 5.0 * s, 2.0, argb(0xff7f7f7f));
    t.list.arco((cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, 5.0 * s, usado as f32, FOCO);
    let texto = format!("{:.0}%", usado * 100.0);
    let lw = t.mede(R26, &texto);
    t.fala(R26, cx - lw * 0.5, cy + 1.0, &texto, TEXTO);
    let (x, cabe) = (DX + 152.0, larg - 176.0);
    t.fala_ate(S26, x, y + if nota.is_empty() { 48.0 } else { 32.0 }, nome, cabe, TEXTO);
    t.fala_ate(R26, x, y + if nota.is_empty() { 84.0 } else { 66.0 }, &format!("{} livres de {}", espaco(disco.0), espaco(disco.1)), cabe, TEXTO);
    t.fala_ate(R26, x, y + 100.0, nota, cabe, CINZA);
}

/// Um jogo: a capa, o nome, de onde ele é e onde está, e à direita o tamanho com a barra de peso.
fn jogo_na_lista(t: &mut Tela, y: f32, larg: f32, l: &crate::system_panel::Row, parte: f32) {
    let (tamanho, resto) = l.detail.split_once(" · ").unwrap_or(("", l.detail.as_str()));
    let cor = if l.enabled { TEXTO } else { NOME_DESLIGADO };
    let lw = t.mede(S26, tamanho);
    let (barra, fim) = (220.0, DX + larg - 24.0);
    t.fala(S26, fim - lw, y + 32.0, tamanho, cor);
    t.ret(fim - barra, y + 60.0, barra, 8.0, 4.0, argb(0xff5a5a5a));
    if parte > 0.0 { t.ret(fim - barra, y + 60.0, (barra * parte.min(1.0)).max(8.0), 8.0, 4.0, FOCO); }
    // A capa quadrada, colada no canto como nos cartões do console.
    let capa = t.ui.system.capas.get(&crate::jogos_no_disco::id_da_linha(&l.key)).copied().filter(|c| *c >= 0);
    match capa {
        Some(c) => t.capa_da_fatia(c, DX, y, JOGO, JOGO, 3.0),
        None => { t.ret(DX, y, JOGO, JOGO, 3.0, argb(0xff1f1f1f)); t.fino(CONTROLE, DX + JOGO * 0.5, y + JOGO * 0.5, 34.0, CINZA); }
    }
    let (x, cabe) = (DX + JOGO + 22.0, larg - JOGO - 22.0 - barra - 54.0);
    t.fala_ate(S26, x, y + 30.0, &l.label, cabe, cor);
    t.fala_ate(R26, x, y + 63.0, resto, cabe, CINZA);
}

fn armazenamento(t: &mut Tela) {
    let ui = t.ui;
    let (linhas, discos) = (&ui.system.snapshot.rows, &ui.system.snapshot.discos);
    t.titulo_da_pagina(136.0, 98.0, "Gerenciar", "Dispositivos de armazenamento");
    for (k, e) in extras(Pagina::Storage).iter().enumerate() {
        let (y, foco) = (DY + 80.0 * k as f32, ui.system.selected == EXTRA + k);
        t.ret(138.0, y, 506.0, 64.0, 3.0, if foco { BLOCO_FOCO } else { BLOCO });
        t.fala_ate(R26, 158.0, y + 34.0, e.0, 460.0, TEXTO);
        if foco { t.borda(138.0, y, 506.0, 64.0, 8.0, 5.0); }
        alvo(t, 138.0, y, 506.0, 64.0, foco, EXTRA + k);
    }
    t.fala_ate(S26, 137.0, 456.0, "Escolha onde ficam os próximos jogos.", 510.0, TEXTO);
    let mut y = 512.0;
    let com_jogos = ha_jogos(ui);
    for p in ["Aperte A numa unidade para baixar nela daqui em diante. Os jogos que você já tem continuam onde estão.",
        if com_jogos { "Aperte A num jogo para apagá-lo do disco: antes disso, o Matrix pergunta." } else { "Para usar uma unidade externa, ligue o USB e abra esta página de novo: ela aparece na lista." }] { y = t.corrido(R26, 137.0, y, p, 500.0, 5, TEXTO) + 20.4; }
    // O texto de sempre do painel diz o mesmo; o resultado de uma escolha é novo.
    let aviso = recado(ui).split(" · Aperte A").next().unwrap_or("");
    if aviso != crate::system_panel::SOBRE_UNIDADES { t.corrido(R26, 137.0, y, aviso, 500.0, 6, CINZA); }

    let rola = ui.xbox.ajustes.desliza.agora(ROLAR);
    let do_windows = std::env::var("SystemDrive").unwrap_or_default().to_lowercase();
    let dos_downloads = ui.download_pasta.to_lowercase();
    let larg = DW.min(t.r.w - DX - 100.0);
    for (i, l) in linhas.iter().enumerate() {
        let ((topo, alto), foco) = (lugar_na_lista(ui, i), i == ui.system.selected);
        let y = DY + topo - DP * rola;
        if y > t.r.h || y + alto < 170.0 { continue; }
        let at = t.list.mark();
        t.ret(DX, y, larg, alto, 3.0, if foco { argb(0xff383838) } else { BLOCO });
        let some = |t: &mut Tela| if y < DY - 1.0 { let some = 1.0 - ((DY - y) / alto.min(120.0)).min(1.0); t.list.shift_fade(at, 0.0, 0.0, some); };
        if com_jogos {
            if let Some(&disco) = discos.get(i) {
                let (raiz, nome) = l.label.split_once("  ").unwrap_or((l.label.as_str(), ""));
                let letra = raiz.trim_end_matches('\\');
                let raiz = raiz.to_lowercase();
                let mut notas = Vec::new();
                if !dos_downloads.is_empty() && dos_downloads.starts_with(&raiz) { notas.push("Instala aqui por padrão"); }
                if !do_windows.is_empty() && raiz.starts_with(&do_windows) { notas.push("Unidade do Windows"); }
                unidade_baixa(t, y, larg, &if nome.is_empty() { format!("Disco local ({letra})") } else { format!("{nome} ({letra})") }, disco, &notas.join(" · "));
            } else { jogo_na_lista(t, y, larg, l, crate::jogos_no_disco::peso(&ui.system.snapshot, i).parte); }
            if foco { t.borda(DX, y, larg, alto, 8.0, 5.0); }
            some(t);
            alvo(t, DX, y, larg, alto, foco, i);
            continue;
        }
        let (raiz, nome) = l.label.split_once("  ").unwrap_or((l.label.as_str(), ""));
        let letra = raiz.trim_end_matches('\\');
        let (cx, cy, s) = (DX + 149.0, y + 134.5, t.r.s);
        if let Some(&(livre, total)) = discos.get(i).filter(|d| d.1 > 0) {
            let usado = 1.0 - livre as f64 / total as f64;
            let d = 208.0;
            t.list.arco((cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, 7.0 * s, 2.0, argb(0xff7f7f7f));
            t.list.arco((cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, 7.0 * s, usado as f32, FOCO);
            let texto = por_cento(usado * 100.0);
            let lw = t.mede(R46, &texto);
            t.fala(R46, cx - lw * 0.5, cy + 2.0, &texto, TEXTO);
        }
        let x = DX + 304.0;
        let cabe = larg - 330.0;
        t.fala_ate(S26, x, y + 44.0, &if nome.is_empty() { format!("Disco local ({letra})") } else { format!("{nome} ({letra})") }, cabe, TEXTO);
        let espaco = discos.get(i).map_or(String::new(), |d| format!("{} livres de {}", espaco(d.0), espaco(d.1)));
        t.fala_ate(R26, x, y + 79.5, &espaco, cabe, TEXTO);
        t.fala_ate(R26, x, y + 114.5, "Jogos e apps", cabe, TEXTO);
        let mut e = y + 191.5;
        let raiz = raiz.to_lowercase();
        if !dos_downloads.is_empty() && dos_downloads.starts_with(&raiz) { t.fala_ate(R26, x, e, "Instala aqui por padrão", cabe, TEXTO); e += 35.0; }
        if !do_windows.is_empty() && raiz.starts_with(&do_windows) { t.fala_ate(R26, x, e, "Unidade do Windows", cabe, TEXTO); }
        if foco { t.borda(DX, y, larg, DH, 8.0, 5.0); }
        // A que sai por cima some antes de chegar ao título.
        some(t);
        alvo(t, DX, y, larg, DH, foco, i);
    }
    if linhas.is_empty() { t.corrido(R26, DX, DY + 20.0, recado(ui), larg, 3, CINZA); }
}

/// "Opções de energia": os dois cartões do que abre no login, e a coluna de ligar e desligar.
fn energia(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let (sel, ativo) = (ui.system.selected, ui.system.snapshot.ativo);
    let (c, b) = achar(Vai::Sistema(Pagina::Boot));
    t.titulo_da_pagina(111.0, 88.0, CATEGORIAS[c].0, CATEGORIAS[c].1[b].0);
    t.rotulo_da_coluna(X0, "Escolha o que abre quando você entra");
    let cartoes: [(char, &str, &[&str]); 2] = [
        (CONTROLE, "Matrix (modo console)", &["O Matrix abre no lugar da área de trabalho", "Do login direto para os jogos, só com o controle", "Suas contas, jogos e arquivos continuam iguais", "Vale a partir do próximo login"]),
        (icon::MONITOR, "Área de trabalho", &["O Windows abre como sempre", "O Matrix abre quando você quiser, ou junto com o Windows", "Bom para um PC que também é de trabalho"]),
    ];
    for (k, (glifo, nome, itens)) in cartoes.into_iter().enumerate() {
        let (x, foco) = (X0 + EP * k as f32, sel == k);
        if k == 0 {
            t.list.ramp(x * s, Y0 * s, CW * s, EH * s, argb(0xff273b44), argb(0xff314f41), 3.0 * s);
            t.list.shade(x * s, Y0 * s, CW * s, EH * s, alpha(argb(0xff1f282b), 0.95), 3.0 * s);
        } else {
            t.ret(x, Y0, CW, EH, 3.0, BLOCO);
        }
        t.fino(glifo, x + 40.0, Y0 + 40.0, 36.0, TEXTO);
        t.fala_ate(S26, x + 24.0, Y0 + 96.0, nome, CW - 40.0, TEXTO);
        let mut y = Y0 + 139.0;
        for l in itens { y = t.corrido(R26, x + 24.0, y, &format!("• {l}"), CW - 40.0, 3, TEXTO) + 10.4; }
        if ativo == Some(k == 0) {
            t.ret(x, Y0 + 541.0, CW, 91.0, 0.0, argb(0xff404040));
            let lw = t.mede(M26, "ATIVO") + 38.0;
            let ini = x + (CW - lw) * 0.5;
            t.fino(icon::CHECK, ini + 12.0, Y0 + 587.0, 26.0, TEXTO);
            t.fala(M26, ini + 38.0, Y0 + 588.0, "ATIVO", TEXTO);
        }
        if foco { t.borda(x, Y0, CW, EH, 8.0, 5.0); }
        alvo(t, x, Y0, CW, EH, foco, k);
    }

    t.fala(R26, EX - 1.0, 279.0, "Início junto com o Windows:", TEXTO);
    t.fala(R26, EX - 1.0, 318.0, if ui.inicia_com_windows { "Ligado" } else { "Desligado" }, TEXTO);
    if ui.inicia_com_windows { t.list.ramp(EX * s, 358.0 * s, CW * s, 8.0 * s, argb(0xff85efd2), FOCO, 4.0 * s); } else { t.ret(EX, 358.0, CW, 8.0, 4.0, FIO); }
    t.fala(R26, EX - 1.0, 643.0, "Desligar o console", TEXTO);
    for (k, (e, y)) in extras(Pagina::Boot).iter().zip([422.0, 686.0, 800.0]).enumerate() {
        let foco = sel == EXTRA + k;
        let marca = if e.1 == Extra::Inicio { Marca::Caixa(ui.inicia_com_windows) } else { Marca::Nenhuma };
        t.botao_da_pagina(EX, y, Botao { nome: e.0, marca, ..Default::default() }, foco);
        alvo(t, EX, y, CW, CH, foco, EXTRA + k);
    }
    // O estado de sempre já está nos cartões; o resto (um erro, o que acabou de mudar) é recado.
    let aviso = recado(ui);
    if !crate::console_boot::de_sempre(aviso) { t.corrido(R26, 111.0, t.r.h - 120.0, aviso, 1400.0, 2, CINZA); }
}

/// A pergunta por cima da página: a faixa do console, com os dois botões.
fn confirmar(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    let (titulo, texto, sim) = if let Some(a) = ui.system.energia {
        (if a == PowerAction::Restart { "Reiniciar agora?" } else { "Desligar agora?" }.to_string(), "Salve seu progresso. Os aplicativos abertos recebem o pedido de encerramento.".to_string(), "Confirmar")
    } else { ui.system.texto_da_pergunta() };
    let alto = 540.0;
    let y = (t.r.h - alto) * 0.5;
    avisos::faixa_no_meio(t, w, h, y, alto);
    avisos::titulo_da_faixa(t, y + 104.0, &titulo);
    t.corrido(R26, avisos::MX, y + 194.0, &texto.replace('\n', " "), (t.r.w - avisos::MX * 2.0).min(1500.0), 4, TEXTO);
    let mut x = avisos::MX;
    for (k, nome) in ["Cancelar", sim].into_iter().enumerate() {
        x += avisos::botao(t, x, y + alto - 176.0, nome, ui.system.approve == (k == 1), |ui, i| ui.system.approve = i == 1, k) + 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{system_panel::{Action, Row, Snapshot}, temas::Tema};

    fn ui() -> UiState { UiState { tema: Tema::Xbox, screen: Screen::Settings, ..Default::default() } }
    fn anda(ui: &mut UiState, c: u32, b: u32, e: u32, d: u32, a: bool) -> Option<usize> { navegar(ui, c, b, e, d, a, false, false) }
    fn no_painel(p: Pagina, chaves: &[(&str, bool)]) -> UiState {
        let mut u = ui();
        u.screen = Screen::SystemPanel;
        u.system.page = p;
        u.system.snapshot = Snapshot { page: p, rows: chaves.iter().map(|(k, e)| Row { key: k.to_string(), label: k.to_string(), detail: String::new(), action: Action::Boot(true), enabled: *e }).collect(), ..Default::default() };
        u
    }

    #[test]
    fn o_titulo_das_paginas_esta_no_atlas() {
        for nome in CATEGORIAS.iter().map(|c| c.0).chain(CATEGORIAS.iter().flat_map(|c| c.1).map(|b| b.0)).chain(["Gerenciar", "Resultados de “”"]) {
            for c in nome.chars() { assert!(crate::xboxish::DA_LOJA.contains(c), "{c} de {nome}"); }
        }
    }

    #[test]
    fn toda_secao_tem_um_bloco_e_toda_linha_esta_numa_coluna() {
        let mut u = ui();
        u.sources = vec![Default::default(); 13];
        u.loja_contas = vec!["a".into(), "b".into()];
        u.xbox_contas = vec!["c".into()];
        for s in Secao::ALL {
            assert_eq!(para(achar(Vai::Secao(s))), Vai::Secao(s), "{s:?} sem bloco");
            let mut v: Vec<usize> = todos().map(para).filter(|v| v.secao() == s && !matches!(v, Vai::Sistema(_))).flat_map(|v| colunas(v, &u)).flat_map(|c| c.1).filter(|i| *i < LIGA).collect();
            v.sort_unstable();
            v.dedup();
            // "Configurações do console" leva ao painel, e aqui cada página dele é um bloco.
            let falta = if s == Secao::Sistema { 1 } else { usize::MAX };
            assert_eq!(v, (0..lista::action_count(s, &u)).filter(|i| *i != falta).collect::<Vec<_>>(), "{s:?}");
        }
        for v in todos().map(para) { assert!(colunas(v, &u).iter().all(|c| !c.1.is_empty() && c.1.len() <= LINHAS), "{v:?}"); }
        for p in Pagina::ALL {
            let ligado = todos().map(para).chain(LIGAS.iter().map(|l| l.2)).any(|v| v == Vai::Sistema(p) || (p == Pagina::Emulators && v == Vai::Secao(Secao::Emulators)));
            assert!(ligado, "{p:?} sem caminho");
        }
    }

    #[test]
    fn cada_visita_comeca_em_geral() {
        let mut u = ui();
        animar(&mut u, 0.016);
        assert_eq!((lugar(&u), u.xbox.ajustes.trilho), ((0, 0), true));
        // Andou até outra categoria, saiu e voltou.
        anda(&mut u, 0, 3, 0, 0, false);
        animar(&mut u, 0.016);
        assert_eq!(lugar(&u).0, 3);
        u.screen = Screen::Library;
        animar(&mut u, 0.016);
        u.screen = Screen::Settings;
        animar(&mut u, 0.016);
        assert_eq!(lugar(&u), (0, 0));
        // Quem abre pedindo uma seção cai nela.
        u.screen = Screen::Library;
        animar(&mut u, 0.016);
        (u.screen, u.settings_section) = (Screen::Settings, numero(Secao::Celular));
        animar(&mut u, 0.016);
        assert_eq!(para(lugar(&u)), Vai::Secao(Secao::Celular));
        // Uma página do sistema aberta de fora: o B volta ao bloco dela.
        u.screen = Screen::Library;
        animar(&mut u, 0.016);
        (u.screen, u.system.page) = (Screen::SystemPanel, Pagina::Updates);
        animar(&mut u, 0.016);
        u.screen = Screen::Settings;
        animar(&mut u, 0.016);
        assert_eq!(para(lugar(&u)), Vai::Sistema(Pagina::Updates));
    }

    #[test]
    fn das_categorias_aos_blocos_e_a_uma_linha() {
        let mut u = ui();
        ajustes_por_captura(&mut u, "0");
        assert_eq!(anda(&mut u, 0, 0, 0, 0, true), None);
        assert!(!u.xbox.ajustes.trilho && u.settings_focus == Coluna::Categories);
        // O da direita é a Personalização.
        assert_eq!(anda(&mut u, 0, 0, 0, 1, false), None);
        assert_eq!(anda(&mut u, 0, 0, 0, 0, true), None);
        assert_eq!((secao(&u), u.settings_focus), (Secao::Temas, Coluna::Actions));
        // Abre na escolha em uso.
        assert_eq!(Tema::TODOS[u.settings_action], Tema::Xbox);
        assert_eq!(anda(&mut u, 0, 0, 0, 0, true), Some(u.settings_action));
        // Para o lado troca de coluna, e não sai da página.
        anda(&mut u, 0, 0, 0, 1, false);
        assert_eq!(u.settings_action, Tema::TODOS.len() + 1);
        anda(&mut u, 0, 0, 9, 0, false);
        assert_eq!(u.settings_focus, Coluna::Actions);
        assert!(lista::back(&mut u) && u.settings_focus == Coluna::Categories);
        assert_eq!(lugar(&u), (0, 1));
        assert!(!lista::back(&mut u));
    }

    #[test]
    fn o_bloco_da_rede_abre_o_painel_na_pagina_dela() {
        let mut u = ui();
        ajustes_por_captura(&mut u, "0,0");
        assert_eq!(anda(&mut u, 0, 0, 0, 0, true), None);
        assert_eq!((u.system.abrir.take(), u.system.page, u.system.selected), (Some(Pagina::Network), Pagina::Network, EXTRA));
        // De volta, o foco está no mesmo bloco.
        assert_eq!((u.settings_focus, lugar(&u)), (Coluna::Categories, (0, 0)));
        // E uma seção trocada por fora leva o foco para o bloco dela.
        u.settings_section = numero(Secao::Fontes);
        assert_eq!(CATEGORIAS[lugar(&u).0].0, "Preferências");
    }

    #[test]
    fn uma_ligacao_abre_a_outra_pagina_e_volta_para_ela() {
        let mut u = ui();
        ajustes_por_captura(&mut u, "0,2");
        anda(&mut u, 0, 0, 0, 0, true);
        u.settings_action = L_RESOLUCAO;
        assert_eq!(anda(&mut u, 0, 0, 0, 0, true), None);
        assert_eq!(u.system.abrir.take(), Some(Pagina::Display));
        assert_eq!((secao(&u), u.settings_focus, u.settings_action, lugar(&u)), (Secao::Tela, Coluna::Actions, L_RESOLUCAO, (0, 2)));
        // Os clássicos não têm página própria: o bloco já abre o painel.
        ajustes_por_captura(&mut u, "2,5");
        anda(&mut u, 0, 0, 0, 0, true);
        assert_eq!(u.system.abrir.take(), Some(Pagina::Emulators));
        assert_eq!(u.settings_focus, Coluna::Categories);
    }

    #[test]
    fn uma_tela_que_some_nao_tira_o_foco_da_ligacao() {
        let mut u = ui();
        (u.settings_section, u.settings_focus, u.settings_action) = (numero(Secao::Tela), Coluna::Actions, L_RESOLUCAO);
        lista::trocar_telas(&mut u, vec![Default::default(); 2]);
        lista::trocar_telas(&mut u, Vec::new());
        assert_eq!(u.settings_action, L_RESOLUCAO);
    }

    #[test]
    fn a_linha_pedida_por_fora_abre_na_pagina_que_a_tem() {
        let mut u = ui();
        (u.settings_section, u.settings_focus, u.settings_action) = (numero(Secao::Xbox), Coluna::Actions, 2);
        assert_eq!(para(lugar(&u)), Vai::Parte(Secao::Xbox, Parte::Lojas));
        u.settings_action = lista::XBOX_SAVES_TODOS;
        assert_eq!(para(lugar(&u)), Vai::Parte(Secao::Xbox, Parte::Saves));
        assert_eq!(anda(&mut u, 0, 0, 0, 0, true), Some(lista::XBOX_SAVES_TODOS));
        u.settings_action = 0;
        assert_eq!(para(lugar(&u)), Vai::Secao(Secao::Xbox));
    }

    #[test]
    fn a_busca_acha_paginas_e_opcoes_sem_acento() {
        let mut u = ui();
        ajustes_por_captura(&mut u, "0");
        u.ajustes_busca = "energia".into();
        assert_eq!(achados(&u)[0].nome, "Opções de energia");
        u.ajustes_busca = "ANIMACAO".into();
        let v = achados(&u);
        assert_eq!((v[0].nome.as_str(), v[0].linha), ("Animação de abertura", Some(3)));
        anda(&mut u, 0, 0, 0, 0, true);
        assert_eq!((secao(&u), u.settings_focus, u.settings_action), (Secao::Som, Coluna::Actions, 3));
        assert_eq!(para(lugar(&u)), Vai::Parte(Secao::Som, Parte::Movimento));
        // Por outra palavra: "som" está nas opções como "Sons".
        u.settings_focus = Coluna::Categories;
        u.ajustes_busca = "som".into();
        assert_eq!(achados(&u)[0].nome, "Volume e saída de áudio");
        u.ajustes_busca = "Wi-Fi".into();
        assert_eq!(achados(&u)[0].nome, "Configurações de rede");
        for t in TAMBEM { assert!(CATEGORIAS.iter().any(|c| c.1.iter().any(|b| b.0 == t.0)), "{} não é página", t.0); }
        // O B limpa a busca antes de sair.
        u.settings_focus = Coluna::Categories;
        u.ajustes_busca = "zzzz".into();
        assert!(achados(&u).is_empty());
        assert_eq!(anda(&mut u, 0, 3, 0, 2, true), None);
        assert!(lista::back(&mut u) && u.ajustes_busca.is_empty());
        assert!(!lista::back(&mut u));
    }

    #[test]
    fn nas_paginas_do_sistema_o_lado_troca_de_coluna() {
        let mut u = no_painel(Pagina::Display, &[("m", true); 12]);
        let mut vai = |de: usize, c, b, e, d| { u.system.selected = de; andar_no_sistema(&mut u, c, b, e, d); u.system.selected };
        assert_eq!(vai(1, 0, 0, 0, 1), 6);
        assert_eq!(vai(9, 0, 0, 0, 1), 11);
        assert_eq!(vai(6, 0, 0, 1, 0), 1);
        // A lista segue na coluna do lado também por baixo e por cima.
        assert_eq!(vai(4, 0, 1, 0, 0), 5);
        assert_eq!(vai(5, 1, 0, 0, 0), 4);
        assert_eq!(vai(2, 0, 90, 0, 0), 11);
        let mut u = no_painel(Pagina::Display, &[]);
        andar_no_sistema(&mut u, 0, 3, 0, 3);
        assert_eq!(u.system.selected, 0);
    }

    #[test]
    fn a_energia_vai_dos_cartoes_aos_botoes() {
        let mut u = no_painel(Pagina::Boot, &[("a", true), ("b", true)]);
        andar_no_sistema(&mut u, 0, 0, 0, 1);
        assert_eq!((u.system.selected, extra_do_sistema(&u)), (1, None));
        andar_no_sistema(&mut u, 0, 0, 0, 1);
        assert_eq!(extra_do_sistema(&u), Some(Extra::Inicio));
        andar_no_sistema(&mut u, 0, 9, 0, 0);
        assert_eq!(extra_do_sistema(&u), Some(Extra::Energia(PowerAction::Shutdown)));
        andar_no_sistema(&mut u, 0, 0, 5, 0);
        assert_eq!(u.system.selected, 0);
    }

    #[test]
    fn o_espaco_passa_a_tb_como_no_console() {
        assert_eq!(espaco(802 << 30), "802,0 GB");
        assert_eq!(espaco(1863 << 30), "1,8 TB");
        assert_eq!(espaco(1000 << 30), "1,0 TB");
    }

    #[test]
    fn as_atualizacoes_so_mostram_o_que_serve() {
        let u = no_painel(Pagina::Updates, &[("check", true), ("token", true), ("download", false), ("apply", false), ("rollback", false), ("forget", false)]);
        assert_eq!(do_sistema(&u), vec![("Atualizações", vec![2, 0]), ("Chave do GitHub", vec![1])]);
    }

    #[test]
    fn nenhuma_sequencia_sai_das_linhas() {
        let mut u = ui();
        let mut n = 7u64;
        for _ in 0..20_000 {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let k = (n >> 33) % 13;
            navegar(&mut u, (k == 0) as u32, (k == 1) as u32, (k == 2) as u32, (k == 3) as u32, k == 4 || k == 5, k == 6, k == 7);
            u.system.abrir = None;
            if k == 8 { lista::back(&mut u); }
            if k == 9 && u.settings_focus == Coluna::Categories { u.ajustes_busca = ["s", "ção", "xyz"][(n >> 40) as usize % 3].into(); }
            let s = secao(&u);
            assert!(u.settings_action < lista::action_count(s, &u) || liga(u.settings_action).is_some(), "{s:?} {}", u.settings_action);
            let (c, b) = lugar(&u);
            assert!(b < CATEGORIAS[c].1.len());
        }
    }
}
