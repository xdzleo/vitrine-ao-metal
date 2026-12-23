//! A aba Recomp da Biblioteca: o desenho e o controle. O serviço está em `recomp.rs`.
//!
//! UMA LISTA COM A CAPA DE CADA PORT E UM PAINEL, no lugar da grade: o que importa antes de
//! instalar é o que o port pede, onde está a cópia e quanto falta, e isso não cabe embaixo
//! de uma capa. A capa vem do catálogo do RecompLauncher e passa pelo mesmo cache das
//! outras. Instalado, o port também entra na biblioteca como qualquer jogo (com a Home e o
//! tempo de jogo); aqui ele continua com "Jogar".
//!
//! SÃO MAIS DE MIL PORTS: os lados trocam a plataforma, os gatilhos pulam uma página e o Y
//! busca pelo nome do port, do jogo ou da plataforma.
//!
//! INSTALAR PEDE CONFIRMAÇÃO, sempre: o setup é um programa do projeto, roda com a
//! permissão da Vitrine (administrador) e pode instalar ferramentas. A pessoa vê isso
//! antes, com o nome do repositório.
//!
//! O JOGO NÃO É BAIXADO por aqui: o port usa a cópia que a pessoa já tem (achada na
//! biblioteca da Vitrine, na Steam, no registro ou nas pastas de sempre, ou digitada).

use crate::{
    console_layout::text,
    glass,
    layout::{QuadList, UiState},
    library_screen::{self, Frame},
    recomp::{Linha, Modo},
    text::Atlas,
    theme::{alpha, Color},
    xboxish::Tecla,
};

/// O índice da aba Recomp em `layout::SOURCES`.
pub const ABA: usize = 5;

/// Quantas linhas os gatilhos pulam.
const PAGINA: usize = 6;
pub const INSTALADOS: &str = "Instalados";

/// O que a aba pede ao laço (que é quem fala com o serviço e com a sessão de jogo).
#[derive(Clone, Debug, PartialEq)]
pub enum Pedido {
    Construir(String),
    Cancelar(String),
    Atualizar,
    Caminho(String, String),
    Jogar(String),
    /// Põe o jogo na fila de downloads, pelo endereço de uma fonte do Catálogo. O port é
    /// instalado quando o jogo chega; `instalar`: já agora (ele só pede a cópia no menu dele).
    Baixar { chave: String, titulo: String, uri: String, instalar: bool },
}

/// A ação de quando a cópia falta e as fontes do Catálogo a têm.
pub const BAIXAR: &str = "Baixar o jogo";
const ONDE: &str = "Dizer onde está a cópia";
/// A cópia está dada, e o port ainda pede outra coisa (a atualização, o segundo disco, as chaves).
const OUTRO: &str = "Dizer onde está o que falta";
/// Só o jogo falta num port já instalado: a cópia vai para a pasta em que ele a espera.
const PREPARAR: &str = "Preparar o jogo";
/// O port instalado que ainda não recebeu a cópia e a pede na janela dele.
const ABRIR: &str = "Abrir e dar a cópia";

const VERDE: Color = [0.435, 0.792, 0.541, 1.0];

/// A situação de um port, em palavras e cor.
pub fn situacao(l: &Linha) -> (String, Color) {
    if l.construindo {
        let (n, t) = l.passo;
        let texto = match l.fracao {
            Some(f) if f > 0.0 => format!("Instalando {:.0}%", f * 100.0),
            None if t > 0 => format!("Instalando {n}/{t}"),
            _ => "Instalando".into(),
        };
        return (texto, layout_accent());
    }
    if !l.erro.is_empty() && !l.instalado() && !l.cancelada() {
        return ("Falhou".into(), glass::DANGER);
    }
    if sem_a_copia(l) {
        return ("Falta a cópia".into(), glass::SOFT);
    }
    // O port está na pasta e o jogo não: dizer "Instalado" aqui é o que parecia mentira.
    if l.instalado() && l.falta_jogo {
        return ("Falta o jogo".into(), glass::SOFT);
    }
    if l.atualizar() {
        return ("Atualizar".into(), layout_accent());
    }
    if l.instalado() {
        return ("Instalado".into(), VERDE);
    }
    if l.sem_manifesto {
        return ("Sem dados".into(), glass::FAINT);
    }
    if l.sem_windows {
        return (if l.motivo.is_empty() { "Sem versão pronta para Windows" } else { "Fora do Tungsten" }.into(), glass::FAINT);
    }
    if l.copia.is_empty() && l.precisa_copia {
        return ("Falta a cópia".into(), glass::SOFT);
    }
    if l.precisa_copia && !l.falta_arquivo.is_empty() {
        return ("Falta um arquivo".into(), glass::SOFT);
    }
    ("Pronto para instalar".into(), glass::TEXT)
}

fn layout_accent() -> Color {
    crate::layout::HOME_ACCENT
}

/// Instalado, mas a cópia que o jogo lê a cada abertura não está mais onde estava.
fn sem_a_copia(l: &Linha) -> bool {
    l.instalado() && l.joga_com_copia && l.copia.is_empty()
}

/// O que o A faz na linha, para o painel e o rodapé.
pub fn acao(l: &Linha) -> &'static str {
    if l.construindo {
        ""
    } else if sem_a_copia(l) {
        ONDE
    } else if l.instalado() && l.falta_jogo && l.espera_arquivos && l.copia.is_empty() {
        // A pasta do jogo está vazia e não há cópia: não há o que jogar ainda.
        ONDE
    } else if l.instalado() && l.falta_jogo && l.espera_arquivos {
        PREPARAR
    } else if l.atualizar() {
        "Atualizar"
    } else if l.instalado() && l.falta_jogo {
        // O port pede a cópia na janela dele: abrir é o passo que falta, não "jogar".
        ABRIR
    } else if l.instalado() {
        "Jogar"
    } else if l.sem_manifesto || l.sem_windows {
        ""
    } else if l.copia.is_empty() && l.precisa_copia {
        ONDE
    } else if l.precisa_copia && !l.falta_arquivo.is_empty() {
        OUTRO
    } else {
        "Instalar"
    }
}

/// As fontes têm a cópia deste port, e ele ainda não tem uma? (As ofertas são as da linha
/// em foco: quem as procura é o laço, a cada troca de foco.)
fn ha_ofertas(ui: &UiState, l: &Linha) -> bool {
    l.copia.is_empty() && (!l.instalado() || l.falta_jogo || sem_a_copia(l)) && !ui.recomp_ofertas.is_empty() && em_foco(ui).is_some_and(|f| f.chave == l.chave)
}

/// O jogo deste port está na fila de downloads, a caminho.
fn esperando(ui: &UiState, l: &Linha) -> bool {
    l.copia.is_empty() && !l.construindo && (!l.instalado() || l.falta_jogo || sem_a_copia(l)) && ui.recomp_esperando.contains(&l.chave)
}

/// A ação do A nesta linha, contando com as fontes: baixar o jogo em vez de digitar o caminho.
pub fn acao_em(ui: &UiState, l: &Linha) -> &'static str {
    match acao(l) {
        ONDE if ha_ofertas(ui, l) => BAIXAR,
        a => a,
    }
}

/// A situação da linha, contando com a fila de downloads.
pub fn situacao_em(ui: &UiState, l: &Linha) -> (String, Color) {
    if esperando(ui, l) && l.erro.is_empty() {
        return ("Baixando o jogo".into(), layout_accent());
    }
    situacao(l)
}

/// O que o Y faz na confirmação. O port com instalador próprio pode já estar instalado, em outra
/// pasta: é ali que a pessoa diz onde (o mesmo campo aceita o caminho da cópia).
fn no_y(l: &Linha) -> Option<&'static str> {
    if l.modo == Modo::Instalador && !l.instalado() { Some("Já instalei: dizer onde") }
    else if l.precisa_copia || !l.copia.is_empty() { Some("Trocar a cópia") }
    else { None }
}

/// Abre o teclado para a pessoa dizer um caminho deste port.
fn pedir_caminho(ui: &mut UiState, chave: &str, texto: String) {
    ui.recomp_alvo = chave.to_string();
    ui.recomp_caminho = texto;
    ui.keyboard = Some(crate::layout::Keyboard::new(crate::layout::Typing::RecompCaminho));
}

/// O título do teclado: o que este caminho é.
pub fn titulo_do_caminho(ui: &UiState) -> &'static str {
    match ui.recomp.jogos.iter().find(|l| l.chave == ui.recomp_alvo) {
        Some(l) if l.modo == Modo::Instalador && !l.instalado() => "Onde o jogo foi instalado, ou a sua cópia dele",
        Some(l) if !l.instalado() && !l.copia.is_empty() && !l.falta_arquivo.is_empty() => "Onde está o arquivo que falta",
        _ => "Onde está a sua cópia do jogo",
    }
}

/// O port da folha aberta, se ainda é o que está em foco (a lista muda de ordem sozinha quando uma
/// instalação termina ou o catálogo chega).
fn da_folha(ui: &UiState) -> Option<Linha> {
    em_foco(ui).filter(|l| ui.recomp_alvo.is_empty() || ui.recomp_alvo == l.chave).cloned()
}

/// Os filtros da aba, com quantos ports cada um tem: tudo, os instalados e as plataformas
/// (as com mais ports primeiro).
pub fn filtros(ui: &UiState) -> Vec<(String, usize)> {
    let jogos = &ui.recomp.jogos;
    let mut por: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for l in jogos {
        *por.entry(l.plataforma.as_str()).or_default() += 1;
    }
    let mut plataformas: Vec<(String, usize)> = por.into_iter().filter(|(p, _)| !p.is_empty()).map(|(p, n)| (p.to_string(), n)).collect();
    plataformas.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut v = vec![(String::new(), jogos.len()), (INSTALADOS.to_string(), jogos.iter().filter(|l| l.instalado()).count())];
    v.extend(plataformas);
    v
}

/// Os ports que passam pelo filtro e pela busca, na ordem do serviço.
pub fn visiveis(ui: &UiState) -> Vec<usize> {
    let busca: Vec<String> = ui.recomp_busca.to_lowercase().split_whitespace().map(str::to_string).collect();
    let filtro = ui.recomp_filtro.as_str();
    ui.recomp.jogos.iter().enumerate()
        .filter(|(_, l)| match filtro {
            "" => true,
            INSTALADOS => l.instalado() || l.construindo,
            p => l.plataforma == p,
        })
        .filter(|(_, l)| busca.iter().all(|b| l.busca.contains(b.as_str())))
        .map(|(i, _)| i)
        .collect()
}

/// O port em foco.
pub fn em_foco(ui: &UiState) -> Option<&Linha> {
    visiveis(ui).get(ui.recomp_sel).and_then(|&i| ui.recomp.jogos.get(i))
}

/// Põe em foco o port desta chave, se ele está à vista (a lista muda de ordem quando um
/// port termina de instalar).
pub fn focar(ui: &mut UiState, chave: &str) {
    if let Some(k) = visiveis(ui).iter().position(|&i| ui.recomp.jogos[i].chave == chave) {
        ui.recomp_sel = k;
    }
}

/// As capas das linhas na tela e das vizinhas, a em foco primeiro: o que o laço pede ao
/// cache de capas.
pub fn capas_perto(ui: &UiState) -> Vec<String> {
    let v = visiveis(ui);
    let sel = ui.recomp_sel.min(v.len().saturating_sub(1));
    let (de, ate) = (sel.saturating_sub(PAGINA * 2), (sel + PAGINA * 3).min(v.len()));
    let mut capas: Vec<String> = Vec::new();
    for k in std::iter::once(sel).chain(de..ate) {
        if let Some(l) = v.get(k).and_then(|&i| ui.recomp.jogos.get(i)) {
            if !l.capa.is_empty() && !capas.contains(&l.capa) {
                capas.push(l.capa.clone());
            }
        }
    }
    capas
}

fn trocar_filtro(ui: &mut UiState, passo: isize) {
    let f = filtros(ui);
    // Plataforma sem nenhum port não aparece; os instalados, só quando há algum.
    let nomes: Vec<&str> = f.iter().filter(|(n, q)| n.is_empty() || *q > 0).map(|(n, _)| n.as_str()).collect();
    let agora = nomes.iter().position(|n| *n == ui.recomp_filtro).unwrap_or(0) as isize;
    let novo = (agora + passo).rem_euclid(nomes.len().max(1) as isize) as usize;
    ui.recomp_filtro = nomes.get(novo).copied().unwrap_or("").to_string();
    ui.recomp_sel = 0;
}

/// A entrada de um quadro, para a aba.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entrada {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    /// Os gatilhos: uma página para cima e para baixo.
    pub pagina_acima: bool,
    pub pagina_abaixo: bool,
    pub accept: bool,
    pub x: bool,
    pub y: bool,
    pub back: bool,
}

/// O controle da aba. Devolve `true` quando tratou a entrada (o resto da Biblioteca não age).
pub fn entrada(ui: &mut UiState, e: Entrada) -> bool {
    if let Some(folha) = ui.recomp_ajustes.as_mut() {
        // Cima e baixo escolhem a linha; esquerda e direita mudam o valor, que já é gravado.
        folha.mover(e.down as isize - e.up as isize);
        let lado = e.right as isize - e.left as isize;
        if lado != 0 {
            folha.mudar(lado.signum());
        }
        if e.back || e.x {
            ui.recomp_ajustes = None;
        }
        return true;
    }
    if ui.recomp_baixar {
        let foco = da_folha(ui);
        let n = ui.recomp_ofertas.len();
        let Some(l) = foco.filter(|_| n > 0) else {
            ui.recomp_baixar = false;
            return true;
        };
        ui.recomp_oferta = ui.recomp_oferta.min(n - 1).saturating_sub(e.up as usize).saturating_add(e.down as usize).min(n - 1);
        if e.back {
            ui.recomp_baixar = false;
        } else if e.accept {
            let o = ui.recomp_ofertas[ui.recomp_oferta].clone();
            ui.recomp_pedido = Some(Pedido::Baixar { chave: l.chave.clone(), titulo: o.title, uri: o.uri, instalar: !l.precisa_copia });
            ui.recomp_baixar = false;
        } else if e.y {
            // Já tem a cópia: diz onde ela está, como antes.
            ui.recomp_baixar = false;
            pedir_caminho(ui, &l.chave, String::new());
        }
        return true;
    }
    if ui.recomp_aviso {
        // No tema Xbox as respostas têm foco: o A vale o botão da que está acesa.
        let e = if crate::xboxish::perguntando(ui) {
            let r = crate::xboxish::responder(ui, e.left, e.right, e.accept);
            Entrada { accept: r == Some(Tecla::A), x: e.x || r == Some(Tecla::X), y: e.y || r == Some(Tecla::Y), back: e.back || r == Some(Tecla::B), ..e }
        } else { e };
        let foco = da_folha(ui);
        if e.back || foco.is_none() {
            ui.recomp_aviso = false;
        } else if let Some(l) = foco.as_ref().filter(|l| e.x && l.atualizar()) {
            // Atualizar não é obrigatório: sem internet, ou com pressa, a versão instalada abre.
            ui.recomp_pedido = Some(Pedido::Jogar(l.chave.clone()));
            ui.recomp_aviso = false;
        } else if e.x && foco.as_ref().is_some_and(|l| ha_ofertas(ui, l)) {
            // O jogo pede a cópia no menu dele: dá para já deixá-la baixando.
            ui.recomp_aviso = false;
            ui.recomp_baixar = true;
            ui.recomp_oferta = 0;
        } else if e.accept {
            if let Some(l) = foco {
                ui.recomp_pedido = Some(Pedido::Construir(l.chave));
            }
            ui.recomp_aviso = false;
        } else if let Some(l) = foco.filter(|l| e.y && no_y(l).is_some()) {
            // Trocar a cópia antes de instalar: a confirmação mostra qual vai ser usada.
            ui.recomp_aviso = false;
            let texto = if l.modo == Modo::Instalador { String::new() } else { l.copia.clone() };
            pedir_caminho(ui, &l.chave, texto);
        }
        return true;
    }
    if e.back {
        // B desfaz a busca antes de sair da aba.
        if !ui.recomp_busca.is_empty() {
            ui.recomp_busca.clear();
            ui.recomp_sel = 0;
            return true;
        }
        return false;
    }
    if e.y {
        ui.keyboard = Some(crate::layout::Keyboard::new(crate::layout::Typing::RecompBusca));
        return true;
    }
    if e.left + e.right > 0 {
        trocar_filtro(ui, e.right as isize - e.left as isize);
        return true;
    }
    let v = visiveis(ui);
    let total = v.len();
    if total == 0 {
        if e.x {
            ui.recomp_pedido = Some(Pedido::Atualizar);
        }
        return e.up == 0;
    }
    if e.up > 0 && ui.recomp_sel == 0 {
        // Para cima, da primeira linha, vai para as abas: como a grade.
        return false;
    }
    let sobe = e.up as usize + if e.pagina_acima { PAGINA } else { 0 };
    let desce = e.down as usize + if e.pagina_abaixo { PAGINA } else { 0 };
    ui.recomp_sel = ui.recomp_sel.min(total - 1).saturating_sub(sobe).saturating_add(desce).min(total - 1);
    let l = ui.recomp.jogos[v[ui.recomp_sel]].clone();
    if e.x {
        if l.construindo {
            ui.recomp_pedido = Some(Pedido::Cancelar(l.chave.clone()));
        } else if tem_ajustes(&l) {
            // No port instalado, o X abre os ajustes dele (o catálogo se atualiza nas outras linhas).
            abrir_ajustes(ui, &l);
        } else {
            ui.recomp_pedido = Some(Pedido::Atualizar);
        }
    }
    if e.accept {
        match acao_em(ui, &l) {
            BAIXAR => {
                ui.recomp_alvo = l.chave.clone();
                ui.recomp_baixar = true;
                ui.recomp_oferta = 0;
            }
            "Jogar" | ABRIR => ui.recomp_pedido = Some(Pedido::Jogar(l.chave.clone())),
            "Instalar" | "Atualizar" => {
                ui.recomp_alvo = l.chave.clone();
                ui.recomp_aviso = true;
            }
            // Só o jogo falta: sem confirmação, nada é baixado de novo.
            PREPARAR => ui.recomp_pedido = Some(Pedido::Construir(l.chave.clone())),
            ONDE | OUTRO => pedir_caminho(ui, &l.chave, String::new()),
            _ => {}
        }
    }
    true
}

/// As respostas da confirmação, e o botão que cada uma vale.
pub fn respostas(ui: &UiState, l: &Linha) -> Vec<(&'static str, Tecla)> {
    let mut v = vec![(if l.atualizar() { "Atualizar" } else { "Instalar" }, Tecla::A)];
    if let Some(t) = no_y(l) { v.push((t, Tecla::Y)) }
    if l.atualizar() { v.push(("Jogar sem atualizar", Tecla::X)) } else if ha_ofertas(ui, l) { v.push(("Baixar o jogo", Tecla::X)) }
    v.push(("Cancelar", Tecla::B));
    v
}

/// Abre a folha de ajustes desta linha.
pub fn abrir_ajustes(ui: &mut UiState, l: &Linha) {
    let jogar = l.jogar.first().map(|j| j.1.clone()).unwrap_or_default();
    ui.recomp_ajustes = crate::recomp::abrir_ajustes(&l.chave, &l.titulo, &jogar, &ui.recomp.raiz);
    if ui.recomp_ajustes.is_none() {
        ui.status = "Não achei os ajustes deste port no catálogo guardado; atualize o catálogo e tente de novo.".into();
    }
}

/// O port está instalado e o perfil dele diz como mudar os ajustes.
fn tem_ajustes(l: &Linha) -> bool {
    l.tem_ajustes && l.instalado()
}

/// As legendas do rodapé, conforme a linha em foco.
pub fn legendas(ui: &UiState) -> String {
    if ui.recomp_ajustes.is_some() {
        return "[DPAD] Escolher e mudar   [B] Fechar".into();
    }
    if ui.recomp_baixar {
        return "[A] Baixar e instalar   [DPAD] Escolher   [Y] Já tenho a cópia   [B] Cancelar".into();
    }
    if ui.recomp_aviso {
        return em_foco(ui).map(|l| botoes_do_aviso(ui, l)).unwrap_or_else(|| "[B] Cancelar".into());
    }
    let mut s = String::new();
    if let Some(l) = em_foco(ui) {
        let a = acao_em(ui, l);
        if !a.is_empty() {
            s.push_str(&format!("[A] {a}   "));
        }
        if l.construindo {
            s.push_str("[X] Cancelar a instalação   ");
        }
    }
    s.push_str("[Y] Buscar   ");
    if !ui.recomp_busca.is_empty() {
        s.push_str("[B] Limpar a busca   ");
    }
    s.push_str("[DPAD] Lados: plataforma   [LT][RT] Página   ");
    if em_foco(ui).is_some_and(tem_ajustes) {
        s.push_str("[X] Ajustes do jogo");
    } else if !em_foco(ui).is_some_and(|l| l.construindo) {
        s.push_str("[X] Atualizar o catálogo");
    }
    s.trim_end().to_string()
}

/// Os botões da confirmação.
fn botoes_do_aviso(ui: &UiState, l: &Linha) -> String {
    let y = no_y(l).map(|t| format!("   [Y] {t}")).unwrap_or_default();
    let x = if l.atualizar() { "   [X] Jogar sem atualizar" } else if ha_ofertas(ui, l) { "   [X] Baixar o jogo" } else { "" };
    format!("[A] {}{x}{y}   [B] Cancelar", if l.atualizar() { "Atualizar" } else { "Instalar" })
}

pub(crate) fn milhares(n: usize) -> String {
    let t = n.to_string();
    let mut s = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            s.push('.');
        }
        s.push(c);
    }
    s
}

/// `2026-11-11` → `11/11/2026`.
fn data(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    match p.as_slice() {
        [a, m, d] if a.len() == 4 => format!("{d}/{m}/{a}"),
        _ => d.to_string(),
    }
}

/// Quantos ports há, quantos estão instalados e o recado do catálogo.
pub(crate) fn resumo(ui: &UiState) -> String {
    let r = &ui.recomp;
    let resumo = if r.jogos.is_empty() {
        if r.carregando { "Lendo os catálogos…".to_string() } else { "Catálogo vazio".to_string() }
    } else {
        let instalados = r.jogos.iter().filter(|l| l.instalado() && !l.falta_jogo).count();
        format!("{} ports · {} instalado{}{}", milhares(r.jogos.len()), instalados, if instalados == 1 { "" } else { "s" }, if r.carregando { " · atualizando o catálogo…" } else { "" })
    };
    if r.aviso.is_empty() { resumo } else { format!("{resumo} · {}", r.aviso) }
}

/// O que dizer quando a lista está vazia.
pub(crate) fn sem_ports(ui: &UiState) -> (&'static str, &'static str) {
    if ui.recomp.jogos.is_empty() {
        (if ui.recomp.carregando { "Preparando o catálogo" } else { "Nenhum port por aqui" }, "Os ports do recomp-launcher e do RecompLauncher aparecem aqui. Aperte X para buscar de novo.")
    } else if !ui.recomp_busca.is_empty() {
        ("Nenhum port com esse nome", "Aperte B para limpar a busca, ou os lados para trocar a plataforma.")
    } else {
        ("Nenhum port neste filtro", "Aperte os lados para trocar a plataforma.")
    }
}

/// A versão instalada e a disponível, a data e o tamanho.
pub(crate) fn versao(l: &Linha) -> String {
    let versao = match (l.tag.is_empty(), l.construido.is_empty()) {
        (false, false) if l.tag != l.construido => format!("{} instalada · {} disponível", l.construido, l.tag),
        (_, false) => format!("{} instalada", l.construido),
        (false, true) => l.tag.clone(),
        (true, true) => String::new(),
    };
    [versao, if l.lancado.is_empty() { String::new() } else { data(&l.lancado) }, l.tamanho.clone()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Por que não há cópia na linha, ou de onde ela vem.
pub(crate) fn sem_copia(ui: &UiState, l: &Linha) -> String {
    if esperando(ui, l) {
        "Baixando das suas fontes · acompanhe em Downloads".to_string()
    } else if !l.copia_sumiu.is_empty() {
        format!("Não está mais em {}{}", l.copia_sumiu, if acao(l) == ONDE { " · aperte A para dizer onde está" } else { "" })
    } else if ha_ofertas(ui, l) {
        let n = ui.recomp_ofertas.len();
        format!("Não achada · as suas fontes têm {n} {}", if n == 1 { "opção para baixar" } else { "opções para baixar" })
    } else if l.instalado() && l.falta_jogo && l.espera_arquivos {
        "Não achada · o port está pronto e espera os arquivos do jogo; aperte A para dizer onde está".to_string()
    } else if l.instalado() && l.falta_jogo {
        "Não achada · o port pede a cópia na janela dele, ao abrir".to_string()
    } else if l.precisa_copia {
        "Não achada · aperte A para dizer onde está".to_string()
    } else if l.modo == Modo::Instalador {
        "O instalador do projeto pede, na janela dele".to_string()
    } else if !l.sem_windows && !l.sem_manifesto {
        "O jogo pede, no menu dele, na primeira abertura".to_string()
    } else {
        String::new()
    }
}

/// O que a pessoa faz à mão antes de jogar, numerado.
pub(crate) fn passos(l: &Linha) -> String { l.passos.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect::<Vec<_>>().join("  ") }

/// O repositório, as estrelas e a licença.
pub(crate) fn projeto(l: &Linha) -> String {
    let mut v = vec![format!("github.com/{}", l.repo)];
    if l.estrelas > 0 { v.push(format!("{} estrelas", milhares(l.estrelas as usize))) }
    if !l.licenca.is_empty() { v.push(l.licenca.clone()) }
    v.join(" · ")
}

/// A capa do port, ou a inicial dele enquanto ela não chega.
#[allow(clippy::too_many_arguments)]
pub(crate) fn capa(list: &mut QuadList, fonte: &crate::text::Font, ui: &UiState, l: &Linha, x: f32, y: f32, w: f32, h: f32, raio: f32) {
    match ui.recomp_fatias.get(&l.capa).copied().filter(|s| *s >= 0 && !l.capa.is_empty()) {
        Some(fatia) => list.cover(x, y, w, h, fatia as u32, raio),
        None => {
            list.rect(x, y, w, h, crate::layout::cover_colors(&l.titulo).0, raio);
            let inicial: String = l.titulo.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
            if fonte.line_height <= h {
                list.text(fonte, x + (w - fonte.measure(&inicial)) * 0.5, y + (h - fonte.line_height) * 0.5, &inicial, alpha(glass::TEXT, 0.75));
            }
        }
    }
}

/// A aba inteira, abaixo das abas da Biblioteca.
pub fn draw(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, ui: &UiState, f: Frame, height: f32, light: Color) {
    let s = f.s;
    let top = 216.0 * s;
    let bottom = height - (library_screen::FOOT_GAP + library_screen::FOOT_H + 18.0) * s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let r = &ui.recomp;
    let v = visiveis(ui);
    let sel = ui.recomp_sel.min(v.len().saturating_sub(1));

    // O cabeçalho da aba: o que é, quantos, o filtro e a busca.
    let resumo = resumo(ui);
    // Uma linha: o filtro à esquerda, com a busca; o resumo e o aviso à direita.
    let filtro = if ui.recomp_filtro.is_empty() { "Todas as plataformas" } else { ui.recomp_filtro.as_str() };
    let mut fx = f.x;
    fx += list.prompt(body, ui, fx, top, &format!("< {filtro} · {} >", milhares(v.len())), glass::TEXT) + 36.0 * s;
    if !ui.recomp_busca.is_empty() {
        let largura = 420.0 * s;
        text(list, body, fx, top, &format!("Busca: {}", ui.recomp_busca), largura, light);
        fx += body.measure(&ui.recomp_busca).min(largura) + 120.0 * s;
    }
    let resumo = micro.elide(&resumo, f.x + f.w - fx);
    list.text(micro, f.x + f.w - micro.measure(&resumo), top + (body.line_height - micro.line_height) * 0.5, &resumo, glass::SOFT);

    let y0 = top + body.line_height + 24.0 * s;
    let lista_w = 700.0 * s;
    let painel_x = f.x + lista_w + 40.0 * s;
    let painel_w = f.w - lista_w - 40.0 * s;
    let altura = bottom - y0;

    if v.is_empty() {
        let (titulo, dica) = sem_ports(ui);
        text(list, title, f.x, y0 + 40.0 * s, titulo, f.w, glass::TEXT);
        text(list, body, f.x, y0 + 40.0 * s + title.line_height + 10.0 * s, dica, f.w, glass::SOFT);
        return;
    }

    // A lista, com a janela que acompanha a seleção: a capa, o nome, o jogo e a situação.
    let passo = 94.0 * s;
    let linha_h = 86.0 * s;
    let cabem = ((altura / passo).floor() as usize).max(1);
    let primeiro = sel.saturating_sub(cabem.saturating_sub(1)).min(v.len().saturating_sub(cabem));
    for (k, l) in v.iter().map(|&i| &r.jogos[i]).enumerate().skip(primeiro).take(cabem) {
        let y = y0 + (k - primeiro) as f32 * passo;
        let foco = k == sel && !ui.recomp_aviso && !ui.recomp_baixar;
        let e = if foco { 1.0 } else if k == sel { 0.5 } else { 0.0 };
        glass::lens(list, f.x, y, lista_w, linha_h, 22.0 * s, e);
        let (ch, cw) = (linha_h - 12.0 * s, (linha_h - 12.0 * s) * 2.0 / 3.0);
        capa(list, body, ui, l, f.x + 10.0 * s, y + 6.0 * s, cw, ch, 8.0 * s);
        let tx = f.x + 10.0 * s + cw + 18.0 * s;
        list.alvo_clique(f.x, y, lista_w, linha_h, k == sel && ui.focus == crate::layout::Focus::Grid, |ui, i| { ui.focus = crate::layout::Focus::Grid; ui.recomp_sel = i; }, k);
        let (rotulo, cor) = situacao_em(ui, l);
        let rw = micro_bold.measure(&rotulo);
        let largura = lista_w - (tx - f.x) - rw - 48.0 * s;
        text(list, body, tx, y + 14.0 * s, &l.titulo, largura, glass::letra(glass::TEXT, e));
        let sub = if l.jogo.is_empty() || l.jogo == l.titulo { l.plataforma.clone() } else { format!("{} · {}", l.plataforma, l.jogo) };
        text(list, micro, tx, y + 50.0 * s, &sub, largura, glass::letra(glass::SOFT, e));
        list.text(micro_bold, f.x + lista_w - rw - 24.0 * s, y + (linha_h - micro_bold.line_height) * 0.5, &rotulo, glass::letra(cor, e));
    }
    // Onde a pessoa está na lista.
    if v.len() > cabem {
        let trilho = altura - 8.0 * s;
        let (bx, alto) = (f.x + lista_w + 14.0 * s, (trilho * cabem as f32 / v.len() as f32).max(28.0 * s));
        list.rect(bx, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
        list.rect(bx, y0 + (trilho - alto) * primeiro as f32 / (v.len() - cabem) as f32, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
    }

    // O painel do port em foco: a capa, o que é e o que pede.
    let Some(l) = v.get(sel).map(|&i| &r.jogos[i]) else { return };
    glass::panel(list, painel_x, y0, painel_w, altura, 28.0 * s, s);
    let px = painel_x + 40.0 * s;
    let pw = painel_w - 80.0 * s;
    let (cw, ch) = (164.0 * s, 246.0 * s);
    capa(list, title, ui, l, px, y0 + 34.0 * s, cw, ch, 14.0 * s);

    // À direita da capa: plataforma, nome, jogo e autor, e a descrição.
    let ix = px + cw + 32.0 * s;
    let iw = pw - cw - 32.0 * s;
    let mut y = y0 + 36.0 * s;
    text(list, title, ix, y, &l.titulo, iw, glass::TEXT);
    y += title.line_height + 8.0 * s;
    let mut quem = vec![l.plataforma.clone()];
    quem.retain(|p| !p.is_empty());
    if !l.jogo.is_empty() && l.jogo != l.titulo { quem.push(l.jogo.clone()) }
    if !l.autor.is_empty() { quem.push(format!("por {}", l.autor)) }
    if !quem.is_empty() {
        text(list, body, ix, y, &quem.join(" · "), iw, glass::SOFT);
        y += body.line_height + 10.0 * s;
    }
    let cabem_linhas = (((y0 + 34.0 * s + ch) - y) / (micro.line_height + 3.0 * s)).floor().max(0.0) as usize;
    for linha in micro.wrap(&l.nota, iw, cabem_linhas.min(6)) {
        list.text(micro, ix, y, &linha, glass::SOFT);
        y += micro.line_height + 3.0 * s;
    }

    // Embaixo da capa: os campos, até onde o pé do painel deixa.
    let pe = y0 + altura - 104.0 * s;
    let mut y = y0 + 34.0 * s + ch + 20.0 * s;
    let rotulo_w = 190.0 * s;
    let campo = |list: &mut QuadList, y: &mut f32, rotulo: &str, valor: &str, cor: Color, linhas: usize| {
        if valor.is_empty() || *y + body.line_height > pe - 8.0 * s {
            return;
        }
        list.text(micro, px, *y + (body.line_height - micro.line_height) * 0.5, rotulo, glass::SOFT);
        for linha in body.wrap(valor, pw - rotulo_w, linhas) {
            if *y + body.line_height > pe - 8.0 * s { break }
            list.text(body, px + rotulo_w, *y, &linha, cor);
            *y += body.line_height + 2.0 * s;
        }
        *y += 6.0 * s;
    };
    campo(list, &mut y, "Versão", &versao(l), glass::TEXT, 1);
    if l.sem_windows && !l.motivo.is_empty() {
        campo(list, &mut y, "Instalação", &l.motivo, glass::SOFT, 2);
    }
    campo(list, &mut y, "Precisa", &l.precisa, glass::TEXT, 4);
    if l.copia.is_empty() {
        campo(list, &mut y, "Sua cópia", &sem_copia(ui, l), glass::SOFT, 2);
    } else if y + body.line_height <= pe - 8.0 * s {
        // O caminho mostra o fim (o nome do arquivo), que é o que distingue uma cópia da outra.
        list.text(micro, px, y + (body.line_height - micro.line_height) * 0.5, "Sua cópia", glass::SOFT);
        let largura = pw - rotulo_w;
        let mut visto: String = l.copia.clone();
        while body.measure(&visto) > largura && visto.chars().count() > 8 {
            visto = format!("…{}", visto.chars().skip(if visto.starts_with('…') { 3 } else { 2 }).collect::<String>());
        }
        list.text(body, px + rotulo_w, y, &visto, glass::TEXT);
        y += body.line_height + 2.0 * s;
        if y + micro.line_height <= pe - 8.0 * s {
            list.text(micro, px + rotulo_w, y, &l.origem, glass::FAINT);
            y += micro.line_height + 2.0 * s;
        }
        // Quem pede a cópia é a janela do jogo (ou do instalador): o caminho vai pronto para colar.
        if !l.precisa_copia && !l.instalado() && y + micro.line_height <= pe - 8.0 * s {
            let como = if l.modo == Modo::Instalador { "O instalador do projeto pede a cópia: o caminho vai copiado, cole com Ctrl+V" } else { "O jogo pede a cópia na primeira abertura: o caminho vai copiado, cole com Ctrl+V" };
            text(list, micro, px + rotulo_w, y, como, pw - rotulo_w, glass::FAINT);
            y += micro.line_height + 2.0 * s;
        }
        y += 6.0 * s;
    }
    if !l.falta_arquivo.is_empty() && !l.instalado() {
        campo(list, &mut y, "Ainda falta", &l.falta_arquivo, glass::TEXT, 2);
    }
    let outros = l.arquivos.iter().map(|(r, p)| format!("{r}: {}", std::path::Path::new(p).file_name().map(|n| n.to_string_lossy()).unwrap_or_default())).collect::<Vec<_>>().join(" · ");
    campo(list, &mut y, "Também dado", &outros, glass::SOFT, 2);
    // O que a pessoa faz à mão antes de jogar, como o RecompLauncher mostra na página do jogo.
    campo(list, &mut y, "Antes de jogar", &passos(l), glass::SOFT, 4);
    campo(list, &mut y, "Situação", &l.situacao_port, glass::TEXT, 1);
    campo(list, &mut y, "Atenção", &l.aviso, glass::SOFT, 3);
    campo(list, &mut y, "Projeto", &projeto(l), glass::SOFT, 2);

    // Andamento da instalação, ou o erro, no pé do painel.
    if l.construindo {
        let (n, t) = l.passo;
        let fr = l.fracao.unwrap_or(if t > 0 { n as f32 / t as f32 } else { 0.0 }).clamp(0.0, 1.0);
        glass::filamento(list, px, pe, pw, 10.0 * s, fr);
        text(list, body, px, pe + 24.0 * s, &l.etapa, pw, glass::TEXT);
        text(list, micro, px, pe + 24.0 * s + body.line_height + 6.0 * s,
            "Dá para sair da aba: a instalação continua e o registro fica guardado.", pw, glass::FAINT);
    } else if !l.erro.is_empty() {
        for (i, linha) in micro.wrap(&l.erro, pw, 4).iter().enumerate() {
            list.text(micro, px, pe + i as f32 * (micro.line_height + 2.0 * s), linha, glass::DANGER);
        }
    } else {
        let a = acao_em(ui, l);
        if !a.is_empty() {
            list.prompt(body, ui, px, pe + 28.0 * s, &format!("[A] {a}"), glass::TEXT);
        }
    }

    folhas(list, atlas, fonts, ui, l, f, height);
}

/// A folha aberta por cima da lista: os ajustes do port, de onde baixar, ou a confirmação.
pub(crate) fn folhas(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, ui: &UiState, l: &Linha, f: Frame, height: f32) {
    if let Some(folha) = ui.recomp_ajustes.as_ref() {
        folha_ajustes(list, atlas, fonts, folha, f, height);
    } else if ui.recomp_baixar && !ui.recomp_ofertas.is_empty() {
        folha_baixar(list, atlas, fonts, ui, l, f, height);
    } else if ui.recomp_aviso && da_folha(ui).is_some() {
        aviso(list, atlas, fonts, ui, l, f, height);
    }
}

/// O que a folha de ajustes diz embaixo: o erro, por que a linha está apagada, ou o que ela faz.
pub(crate) fn ajuda_dos_ajustes(folha: &crate::recomp::FolhaAjustes) -> String {
    let foco = folha.linhas.get(folha.sel);
    if !folha.aviso.is_empty() {
        folha.aviso.clone()
    } else if foco.is_some_and(|l| !l.ativo) {
        "Este ajuste só vale com outra opção ligada ou desligada (por exemplo, o tamanho da janela fora da tela cheia).".to_string()
    } else {
        let ajuda = foco.map(|l| l.ajuda.clone()).unwrap_or_default();
        if ajuda.is_empty() { "Cada mudança já é gravada no arquivo de ajustes do jogo e vale na próxima abertura.".to_string() } else { ajuda }
    }
}

/// A folha de ajustes do port: uma linha por ajuste, o valor à direita entre setas, e a
/// explicação do que está em foco embaixo. Como a página do jogo no RecompLauncher.
fn folha_ajustes(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, folha: &crate::recomp::FolhaAjustes, f: Frame, height: f32) {
    const VISIVEIS: usize = 7;
    let s = f.s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    list.rect(0.0, 0.0, f.x * 2.0 + f.w, height, alpha(glass::INK, 0.76), 0.0);
    let w = 1240.0 * s;
    let linha_h = 64.0 * s;
    let n = folha.linhas.len();
    let mostra = n.min(VISIVEIS);
    let h = 44.0 * s + title.line_height + 26.0 * s + mostra as f32 * (linha_h + 8.0 * s) + 14.0 * s + 3.0 * (micro.line_height + 2.0 * s) + 40.0 * s;
    let x = f.x + (f.w - w) * 0.5;
    let y = ((height - h) * 0.5).max(0.0);
    list.rect(x, y, w, h, glass::CHAPA, 32.0 * s);
    let px = x + 52.0 * s;
    let pw = w - 104.0 * s;
    text(list, title, px, y + 44.0 * s, &format!("Ajustes de {}", folha.titulo), pw, glass::TEXT);
    let mut ly = y + 44.0 * s + title.line_height + 26.0 * s;
    let primeiro = folha.sel.saturating_sub(VISIVEIS - 1).min(n.saturating_sub(mostra));
    for (i, l) in folha.linhas.iter().enumerate().skip(primeiro).take(mostra) {
        let foco = i == folha.sel;
        list.rect(px, ly, pw, linha_h, glass::CHAPA_ALTA, 18.0 * s);
        let e = if foco { 1.0 } else { 0.0 };
        glass::lens(list, px, ly, pw, linha_h, 18.0 * s, e);
        let cor = glass::letra(if l.ativo { glass::TEXT } else { glass::FAINT }, e);
        let ty = ly + (linha_h - body.line_height) * 0.5;
        let rotulo = if l.grupo.is_empty() { l.rotulo.clone() } else { format!("{} · {}", l.grupo, l.rotulo) };
        text(list, body, px + 24.0 * s, ty, &rotulo, pw * 0.5, cor);
        let valor = if foco && l.ativo { format!("<  {}  >", l.valor) } else { l.valor.clone() };
        let valor = body.elide(&valor, pw * 0.44);
        list.text(body, px + pw - 24.0 * s - body.measure(&valor), ty, &valor, glass::letra(if l.ativo { glass::SOFT } else { glass::FAINT }, e));
        ly += linha_h + 8.0 * s;
    }
    ly += 6.0 * s;
    let embaixo = ajuda_dos_ajustes(folha);
    for (i, linha) in micro.wrap(&embaixo, pw, 3).iter().enumerate() {
        list.text(micro, px, ly + i as f32 * (micro.line_height + 2.0 * s), linha, if folha.aviso.is_empty() { glass::FAINT } else { glass::DANGER });
    }
    if n > mostra {
        let lugar = format!("{} de {n}", folha.sel + 1);
        list.text(micro, px + pw - micro.measure(&lugar), y + 44.0 * s + (title.line_height - micro.line_height) * 0.5, &lugar, glass::FAINT);
    }
}

/// A folha de baixar o jogo: as opções que as fontes do Catálogo têm, para a pessoa ver
/// o título, a fonte e o tamanho de cada uma e escolher qual é a cópia que o port pede.
#[allow(clippy::too_many_arguments)]
fn folha_baixar(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, ui: &UiState, l: &Linha, f: Frame, height: f32) {
    const VISIVEIS: usize = 5;
    let s = f.s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    list.rect(0.0, 0.0, f.x * 2.0 + f.w, height, alpha(glass::INK, 0.76), 0.0);
    let w = 1240.0 * s;
    let linha_h = 76.0 * s;
    let n = ui.recomp_ofertas.len();
    let mostra = n.min(VISIVEIS);
    let precisa = body.wrap(&format!("O port pede: {}", if l.precisa.is_empty() { &l.jogo } else { &l.precisa }), w - 104.0 * s, 2);
    let h = 44.0 * s + title.line_height + 16.0 * s + precisa.len() as f32 * (body.line_height + 2.0 * s) + 18.0 * s
        + mostra as f32 * (linha_h + 8.0 * s) + 18.0 * s + micro.line_height + 22.0 * s + body.line_height + 44.0 * s;
    let x = f.x + (f.w - w) * 0.5;
    let y = ((height - h) * 0.5).max(0.0);
    list.rect(x, y, w, h, glass::CHAPA, 32.0 * s);
    let px = x + 52.0 * s;
    let pw = w - 104.0 * s;
    let jogo = if l.jogo.is_empty() { &l.titulo } else { &l.jogo };
    text(list, title, px, y + 44.0 * s, &format!("Baixar {jogo}"), pw, glass::TEXT);
    let mut ty = y + 44.0 * s + title.line_height + 16.0 * s;
    for linha in &precisa {
        list.text(body, px, ty, linha, glass::SOFT);
        ty += body.line_height + 2.0 * s;
    }
    ty += 18.0 * s;
    let sel = ui.recomp_oferta.min(n - 1);
    let primeira = sel.saturating_sub(VISIVEIS / 2).min(n - mostra);
    for (k, o) in ui.recomp_ofertas.iter().enumerate().skip(primeira).take(mostra) {
        list.rect(px, ty, pw, linha_h, glass::CHAPA_ALTA, 18.0 * s);
        let e = if k == sel { 1.0 } else { 0.0 };
        list.alvo_foco(px, ty, pw, linha_h, k == sel, |ui, i| ui.recomp_oferta = i, k);
        if k == sel {
            glass::lens(list, px, ty, pw, linha_h, 18.0 * s, 1.0);
        }
        text(list, body, px + 22.0 * s, ty + 8.0 * s, &o.title, pw - 44.0 * s, glass::letra(glass::TEXT, e));
        let sub: Vec<&str> = [o.source.as_str(), o.size.as_str(), o.date.as_str()].into_iter().filter(|p| !p.is_empty()).collect();
        text(list, micro, px + 22.0 * s, ty + 8.0 * s + body.line_height + 2.0 * s, &sub.join(" · "), pw - 44.0 * s, glass::letra(glass::SOFT, e));
        ty += linha_h + 8.0 * s;
    }
    ty += 10.0 * s;
    let depois = if l.precisa_copia {
        "O jogo entra na fila de Downloads; quando chegar, o port é instalado com ele."
    } else {
        "O jogo entra na fila de Downloads e o port é instalado agora; ele pede a cópia no menu dele."
    };
    text(list, micro, px, ty, &format!("{} de {n} · {depois}", sel + 1), pw, glass::FAINT);
    list.prompt(body, ui, px, y + h - 44.0 * s - body.line_height, "[A] Baixar e instalar   [Y] Já tenho a cópia   [B] Cancelar", glass::TEXT);
}

/// O que a confirmação diz: o que vai rodar, com que permissão, e de onde vem o jogo.
pub(crate) fn textos_do_aviso(l: &Linha) -> [String; 4] {
    let repo = &l.repo;
    let o_que = match l.modo {
        Modo::Ocarina => format!("O Tungsten baixa o instalador oficial (github.com/{repo}) e compila o jogo com as ferramentas portáteis do pacote."),
        Modo::Codigo => format!("O Tungsten baixa o código do port (github.com/{repo}) e roda o script de setup dele, com a permissão de administrador do Tungsten."),
        Modo::Pacote => format!("O Tungsten baixa o pacote pronto para Windows da release do projeto (github.com/{repo}) e o abre na pasta do port. Nada é compilado."),
        Modo::Instalador => format!("O Tungsten baixa o pacote da release (github.com/{repo}) e abre o instalador do próprio projeto, com a permissão de administrador do Tungsten. Siga as etapas na janela dele."),
        Modo::Preparo => format!("O Tungsten baixa o pacote da release (github.com/{repo}) e roda o preparo do projeto, sem janela: ele baixa as próprias ferramentas e monta o jogo no seu PC a partir da sua cópia."),
    };
    let detalhe = match l.modo {
        Modo::Ocarina => "Experimental. Usa sua cópia 1.1.1; reserve 40 GB livres e de 30 minutos a 2 horas. A janela do instalador mostra o andamento.".to_string(),
        Modo::Codigo => "O script pode instalar Python, CMake e as ferramentas de compilação do Visual Studio, e leva de alguns minutos a algumas horas.".to_string(),
        Modo::Preparo if l.aviso.is_empty() => "Pode levar de alguns minutos a mais de uma hora e pedir dezenas de GB livres enquanto trabalha.".to_string(),
        _ if !l.aviso.is_empty() => l.aviso.clone(),
        _ if !l.situacao_port.is_empty() => format!("Situação do projeto: {}.", l.situacao_port),
        _ => String::new(),
    };
    let copia = if l.modo == Modo::Ocarina && l.copia.is_empty() {
        "A atualização reutiliza os arquivos já convertidos da sua instalação.".to_string()
    } else if !l.copia.is_empty() {
        // Só o fim do caminho: o nome do arquivo é o que diz qual cópia é.
        let fim: String = { let n = l.copia.chars().count(); if n > 96 { format!("…{}", l.copia.chars().skip(n - 95).collect::<String>()) } else { l.copia.clone() } };
        if l.precisa_copia || l.modo == Modo::Ocarina {
            format!("Os arquivos do jogo vêm da sua cópia: {fim}")
        } else if l.modo == Modo::Instalador {
            format!("O instalador do projeto pede a sua cópia na janela dele. Achei esta: {fim}. O caminho vai para a área de transferência: é só colar (Ctrl+V) lá.")
        } else {
            format!("O jogo pede a sua cópia no menu dele, na primeira abertura. Achei esta: {fim}. Ao abrir o jogo, o caminho vai para a área de transferência: é só colar (Ctrl+V).")
        }
    } else if l.modo == Modo::Instalador {
        "O instalador do projeto pede a sua cópia do jogo na janela dele.".to_string()
    } else {
        "Os arquivos do jogo vêm da sua cópia, escolhida no menu do jogo na primeira abertura.".to_string()
    };
    // As ferramentas de terceiros que o preparo só baixa com o aceite da licença.
    let aceites = if l.modo == Modo::Preparo && !l.aceites.is_empty() { format!("Ao instalar, você aceita baixar: {}.", l.aceites.join(", ")) } else { String::new() };
    [o_que, detalhe, copia, aceites]
}

/// A confirmação antes de instalar: o que vai rodar e com que permissão.
#[allow(clippy::too_many_arguments)]
fn aviso(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, ui: &UiState, l: &Linha, f: Frame, height: f32) {
    let s = f.s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    list.rect(0.0, 0.0, f.x * 2.0 + f.w, height, alpha(glass::INK, 0.76), 0.0);
    let w = 1120.0 * s;
    let pw = w - 104.0 * s;
    // A altura é a do texto: a folha não sobra vazia embaixo de um aviso curto.
    let partes: Vec<Vec<String>> = textos_do_aviso(l).iter().filter(|p| !p.is_empty()).map(|p| body.wrap(p, pw, 3).into_iter().map(|l| l.to_string()).collect()).collect();
    let texto_h: f32 = partes.iter().map(|p| p.len() as f32 * (body.line_height + 2.0 * s) + 12.0 * s).sum();
    let h = 44.0 * s + title.line_height + 22.0 * s + texto_h + 34.0 * s + body.line_height + 44.0 * s;
    let x = f.x + (f.w - w) * 0.5;
    let y = (height - h) * 0.5;
    list.rect(x, y, w, h, glass::CHAPA, 32.0 * s);
    let px = x + 52.0 * s;
    let verbo = if l.atualizar() { "Atualizar" } else { "Instalar" };
    text(list, title, px, y + 44.0 * s, &format!("{verbo} {}?", l.titulo), pw, glass::TEXT);
    let mut ty = y + 44.0 * s + title.line_height + 22.0 * s;
    for parte in &partes {
        for linha in parte {
            list.text(body, px, ty, linha, glass::SOFT);
            ty += body.line_height + 2.0 * s;
        }
        ty += 12.0 * s;
    }
    list.prompt(body, ui, px, y + h - 44.0 * s - body.line_height, &botoes_do_aviso(ui, l), glass::TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linha() -> Linha {
        Linha { chave: "sp00nznet/racer".into(), repo: "sp00nznet/racer".into(), titulo: "Star Wars Episode I: Racer".into(), plataforma: "Nintendo 64".into(),
            busca: "star wars episode i: racer nintendo 64".into(), copia: r"D:\ROMs\racer.z64".into(), tag: "v0.4.0".into(), precisa_copia: true, ..Default::default() }
    }

    /// O port na pasta sem o jogo não diz "Instalado" nem oferece "Jogar".
    #[test]
    fn port_sem_o_jogo_nao_aparece_instalado() {
        let base = Linha { construido: "v0.4.0".into(), jogar: vec![("x".into(), "x.exe".into())], ..linha() };
        assert_eq!((situacao(&base).0.as_str(), acao(&base)), ("Instalado", "Jogar"));
        let sem = Linha { falta_jogo: true, ..base.clone() };
        assert_eq!((situacao(&sem).0.as_str(), acao(&sem)), ("Falta o jogo", ABRIR));
        // Com a pasta à espera dos arquivos e a cópia achada sozinha, o A já prepara.
        let espera = Linha { espera_arquivos: true, ..sem.clone() };
        assert_eq!(acao(&espera), PREPARAR);
        assert_eq!(acao(&Linha { copia: String::new(), ..espera }), ONDE);
    }

    fn a() -> Entrada {
        Entrada { accept: true, ..Default::default() }
    }

    /// No tema Xbox o A vale o botão em foco: em "Cancelar" ele não instala.
    #[test]
    fn a_confirmacao_do_xbox_responde_pelo_botao_em_foco() {
        let mut ui = UiState { tema: crate::temas::Tema::Xbox, screen: crate::layout::Screen::Library, source_filter: ABA, ..Default::default() };
        ui.recomp.jogos = vec![linha()];
        ui.recomp_aviso = true;
        entrada(&mut ui, Entrada { right: 9, ..Default::default() });
        assert!(ui.recomp_aviso);
        entrada(&mut ui, a());
        assert_eq!((ui.recomp_aviso, ui.recomp_pedido.is_none()), (false, true));
        // Sem mexer nos lados, o A é o "Instalar".
        crate::xboxish::animar(&mut ui, 0.016);
        ui.recomp_aviso = true;
        entrada(&mut ui, a());
        assert!(matches!(ui.recomp_pedido, Some(Pedido::Construir(_))));
    }

    #[test]
    fn a_acao_segue_a_situacao() {
        let mut l = linha();
        assert_eq!(acao(&l), "Instalar");
        l.copia.clear();
        assert_eq!(acao(&l), "Dizer onde está a cópia");
        l.construido = "v0.4.0".into();
        l.jogar = vec![("Racer".into(), r"C:\x\Racer.exe".into())];
        assert_eq!(acao(&l), "Jogar");
        l.tag = "v0.5.0".into();
        assert_eq!(acao(&l), "Atualizar");
        l.construindo = true;
        assert_eq!(acao(&l), "");
        assert!(situacao(&l).0.starts_with("Instalando"));
        l.fracao = Some(0.37);
        assert_eq!(situacao(&l).0, "Instalando 37%");
    }

    #[test]
    fn sem_copia_e_com_fontes_o_a_baixa_o_jogo() {
        let mut ui = UiState::default();
        let mut l = linha();
        l.copia.clear();
        ui.recomp.jogos = vec![l.clone()];
        let o = |t: &str| crate::layout::CatalogueOption { title: t.into(), uri: format!("magnet:{t}"), ..Default::default() };
        ui.recomp_ofertas = vec![o("Racer (N64)"), o("Racer [Repack]")];
        assert_eq!(acao_em(&ui, &l), BAIXAR);
        entrada(&mut ui, a());
        assert!(ui.recomp_baixar && ui.keyboard.is_none(), "o A abre a folha, não o teclado");
        entrada(&mut ui, Entrada { down: 1, ..Default::default() });
        assert_eq!(ui.recomp_oferta, 1);
        entrada(&mut ui, Entrada { down: 1, ..Default::default() });
        assert_eq!(ui.recomp_oferta, 1, "para na última");
        entrada(&mut ui, a());
        assert_eq!(ui.recomp_pedido, Some(Pedido::Baixar { chave: l.chave.clone(), titulo: "Racer [Repack]".into(), uri: "magnet:Racer [Repack]".into(), instalar: false }));
        assert!(!ui.recomp_baixar);
        // A caminho: a linha diz que o jogo está baixando.
        ui.recomp_esperando.insert(l.chave.clone());
        assert_eq!(situacao_em(&ui, &l).0, "Baixando o jogo");
        // Y na folha: a pessoa já tem a cópia e diz onde.
        ui.recomp_pedido = None;
        entrada(&mut ui, a());
        entrada(&mut ui, Entrada { y: true, ..Default::default() });
        assert!(!ui.recomp_baixar && ui.keyboard.is_some() && ui.recomp_pedido.is_none());
        // Sem ofertas, tudo como antes.
        ui.recomp_ofertas.clear();
        assert_eq!(acao_em(&ui, &l), "Dizer onde está a cópia");
    }

    #[test]
    fn instalar_sempre_passa_pela_confirmacao() {
        let mut ui = UiState::default();
        ui.recomp.jogos = vec![linha()];
        assert!(entrada(&mut ui, a()));
        assert!(ui.recomp_aviso, "o primeiro A só abre a confirmação");
        assert_eq!(ui.recomp_pedido, None);
        assert!(entrada(&mut ui, Entrada { back: true, ..Default::default() }));
        assert!(!ui.recomp_aviso, "B fecha sem instalar");
        assert_eq!(ui.recomp_pedido, None);
        entrada(&mut ui, a());
        entrada(&mut ui, a());
        assert_eq!(ui.recomp_pedido, Some(Pedido::Construir("sp00nznet/racer".into())));
        // Na confirmação, o Y troca a cópia em vez de instalar.
        ui.recomp_pedido = None;
        entrada(&mut ui, a());
        entrada(&mut ui, Entrada { y: true, ..Default::default() });
        assert!(!ui.recomp_aviso && ui.keyboard.is_some() && ui.recomp_pedido.is_none());
        assert_eq!(ui.recomp_caminho, r"D:\ROMs\racer.z64");
    }

    #[test]
    fn sem_copia_abre_o_teclado_e_x_cancela_a_instalacao() {
        let mut ui = UiState::default();
        let mut l = linha();
        l.copia.clear();
        ui.recomp.jogos = vec![l];
        entrada(&mut ui, a());
        assert!(ui.keyboard.is_some());
        ui.keyboard = None;
        ui.recomp.jogos[0].construindo = true;
        entrada(&mut ui, Entrada { x: true, ..Default::default() });
        assert_eq!(ui.recomp_pedido, Some(Pedido::Cancelar("sp00nznet/racer".into())));
    }

    /// A lista muda de ordem com a confirmação aberta: o A não instala o port que caiu no lugar.
    #[test]
    fn a_confirmacao_e_do_port_que_a_abriu() {
        let mut ui = UiState::default();
        let outro = Linha { chave: "outro".into(), ..linha() };
        ui.recomp.jogos = vec![linha(), outro];
        entrada(&mut ui, a());
        assert!(ui.recomp_aviso && ui.recomp_alvo == "sp00nznet/racer");
        ui.recomp.jogos.swap(0, 1);
        entrada(&mut ui, a());
        assert!(ui.recomp_pedido.is_none() && !ui.recomp_aviso, "a folha era de outro port");
    }

    #[test]
    fn o_que_falta_a_copia_que_sumiu_e_o_instalador() {
        // A cópia está dada e ainda falta a atualização.
        let mut l = Linha { falta_arquivo: "A atualização 1.1".into(), ..linha() };
        assert_eq!((situacao(&l).0.as_str(), acao(&l)), ("Falta um arquivo", OUTRO));
        let mut ui = UiState::default();
        ui.recomp.jogos = vec![l.clone()];
        entrada(&mut ui, a());
        assert!(ui.keyboard.is_some() && ui.recomp_caminho.is_empty() && ui.recomp_alvo == l.chave);
        // Instalado, e a cópia que o jogo abre saiu do lugar.
        l = Linha { construido: "v0.4.0".into(), jogar: vec![("x".into(), "x.exe".into())], joga_com_copia: true, copia: String::new(), ..linha() };
        assert_eq!((situacao(&l).0.as_str(), acao(&l)), ("Falta a cópia", ONDE));
        l.copia = "x.iso".into();
        assert_eq!(acao(&l), "Jogar");
        // Há versão nova: dá para jogar a que está instalada.
        l.tag = "v9".into();
        ui = UiState::default();
        ui.recomp.jogos = vec![l.clone()];
        entrada(&mut ui, a());
        assert!(legendas(&ui).contains("[X] Jogar sem atualizar"));
        entrada(&mut ui, Entrada { x: true, ..Default::default() });
        assert_eq!(ui.recomp_pedido, Some(Pedido::Jogar(l.chave.clone())));
        // O instalador do projeto já rodou por fora: a confirmação tem onde dizer.
        let i = Linha { modo: Modo::Instalador, precisa_copia: false, ..linha() };
        ui = UiState::default();
        ui.recomp.jogos = vec![i];
        entrada(&mut ui, a());
        assert!(legendas(&ui).contains("[Y] Já instalei: dizer onde"));
        entrada(&mut ui, Entrada { y: true, ..Default::default() });
        assert!(ui.keyboard.is_some() && ui.recomp_caminho.is_empty());
        // Cancelada não é falha.
        let mut c = Linha { erro: "Instalação cancelada.".into(), ..linha() };
        assert_eq!(situacao(&c).0, "Pronto para instalar");
        c.erro = "deu ruim".into();
        assert_eq!(situacao(&c).0, "Falhou");
    }

    #[test]
    fn filtro_busca_e_pagina() {
        let mut ui = UiState::default();
        let mut jogos = Vec::new();
        for i in 0..20 {
            let (plataforma, nome) = if i % 2 == 0 { ("Nintendo 64", "Zelda") } else { ("Xbox 360", "Sonic") };
            jogos.push(Linha { chave: format!("p{i}"), titulo: format!("{nome} {i}"), plataforma: plataforma.into(), busca: format!("{nome} {i} {plataforma}").to_lowercase(), ..Default::default() });
        }
        jogos[3].construido = "v1".into();
        jogos[3].jogar = vec![("Sonic 3".into(), r"C:\s.exe".into())];
        jogos.push(Linha { chave: "gba".into(), titulo: "Metroid".into(), plataforma: "Game Boy Advance".into(), busca: "metroid game boy advance".into(), ..Default::default() });
        ui.recomp.jogos = jogos;
        let nomes: Vec<String> = filtros(&ui).into_iter().map(|(n, q)| format!("{n}:{q}")).collect();
        assert_eq!(nomes, [":21", "Instalados:1", "Nintendo 64:10", "Xbox 360:10", "Game Boy Advance:1"]);

        // Os gatilhos pulam uma página, e param nas pontas.
        entrada(&mut ui, Entrada { pagina_abaixo: true, ..Default::default() });
        assert_eq!(ui.recomp_sel, PAGINA);
        entrada(&mut ui, Entrada { pagina_abaixo: true, down: 1, ..Default::default() });
        entrada(&mut ui, Entrada { pagina_abaixo: true, ..Default::default() });
        entrada(&mut ui, Entrada { pagina_abaixo: true, ..Default::default() });
        assert_eq!(ui.recomp_sel, 20);
        assert_eq!(em_foco(&ui).map(|l| l.chave.as_str()), Some("gba"));

        // Os lados trocam o filtro e voltam ao começo; o filtro dá a volta.
        entrada(&mut ui, Entrada { right: 1, ..Default::default() });
        assert_eq!((ui.recomp_filtro.as_str(), ui.recomp_sel, visiveis(&ui).len()), (INSTALADOS, 0, 1));
        assert_eq!(em_foco(&ui).map(|l| l.chave.as_str()), Some("p3"));
        entrada(&mut ui, Entrada { right: 1, ..Default::default() });
        assert_eq!((ui.recomp_filtro.as_str(), visiveis(&ui).len()), ("Nintendo 64", 10));
        entrada(&mut ui, Entrada { left: 3, ..Default::default() });
        assert_eq!(ui.recomp_filtro, "Game Boy Advance");
        entrada(&mut ui, Entrada { right: 1, ..Default::default() });
        assert_eq!(ui.recomp_filtro, "");

        // A busca junta as palavras; B limpa a busca antes de sair da aba.
        ui.recomp_busca = "360 sonic 1".into();
        assert_eq!(visiveis(&ui).len(), 6, "Sonic 1, 11, 13, 15, 17 e 19");
        ui.recomp_sel = 4;
        assert_eq!(capas_perto(&ui), Vec::<String>::new(), "sem capa, nada a pedir");
        assert!(entrada(&mut ui, Entrada { back: true, ..Default::default() }));
        assert!(ui.recomp_busca.is_empty() && ui.recomp_sel == 0);
        assert!(!entrada(&mut ui, Entrada { back: true, ..Default::default() }), "sem busca, B é da Biblioteca");
        focar(&mut ui, "p7");
        assert_eq!(ui.recomp_sel, 7);
        assert_eq!((milhares(1496), milhares(999), data("2026-11-11")), ("1.496".into(), "999".into(), "11/11/2026".into()));
    }
}
