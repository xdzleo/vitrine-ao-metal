//! A tela de mods do Nexus Mods, aberta pelos Ajustes do jogo: o desenho e o controle.
//! O serviço (a lista, a conta, o download e a instalação) está em `nexus.rs`.
//!
//! UMA LISTA E UM PAINEL, como a aba Recomp: antes de instalar, o que importa é o que o
//! mod faz, quem fez e quanta gente usa, e isso não cabe embaixo de uma miniatura.
//!
//! TUDO PELO CONTROLE: cima e baixo andam, os gatilhos pulam uma página, os ombros
//! trocam a ordem (mais endossados, mais baixados, atualizados, novos), os lados passam
//! as fotos do mod em foco, Y busca pelo nome, A instala ou remove, X liga a conta. A lista vem do site aos poucos: chegar
//! perto do fim pede a página seguinte.
//!
//! REMOVER PEDE DOIS APERTOS: o primeiro só arma, como apagar um jogo.
//!
//! A INSTALAÇÃO PODE PERGUNTAR: quais arquivos do mod, ou as opções do instalador dele
//! (FOMOD), um passo por vez. A pergunta abre numa folha por cima da lista: cima e baixo
//! andam, A marca, X (ou o botão no fim) continua, B cancela a instalação.

use std::collections::HashMap;

use crate::{
    console_layout::text,
    glass,
    layout::{Fonts, QuadList, UiState},
    library_screen::{footer, frame, top_bar, FOOT_GAP, FOOT_H},
    motion::mix_color,
    nexus::{Escolha, Mod, Ordem, Pergunta, Retrato},
    settings_screen::symbol,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color, Theme},
};

/// Quantas linhas os gatilhos pulam.
const SALTO: usize = 6;
/// A cor do Nexus (o laranja deles), para a tela ter cara de lugar.
const LARANJA: Color = glass::BRASA;
const VERDE: Color = [0.435, 0.792, 0.541, 1.0];

/// O que a tela pede ao laço (que é quem fala com o serviço).
#[derive(Clone, Debug, PartialEq)]
pub enum Pedido {
    Listar { busca: String, ordem: Ordem, de: usize },
    Instalar(u32),
    /// Parar a instalação em curso.
    Cancelar,
    Remover(u32),
    Chave(String),
    /// Ler a galeria de fotos do mod (os lados do direcional).
    Fotos(u32),
    /// A resposta da pergunta `n` da instalação: as marcas por grupo, ou `None` (cancelar).
    Responder(u64, Option<Vec<Vec<bool>>>),
    /// Abrir a janela do login no site do Nexus.
    EntrarNoSite,
    Sair,
}

/// O estado da tela. `r` é o retrato do serviço; o resto é navegação.
#[derive(Clone, Default)]
pub struct Tela {
    pub r: Retrato,
    pub sel: usize,
    /// A busca que vale (a que foi pedida ao site).
    pub busca: String,
    /// O que o teclado está escrevendo: a busca e a chave da conta.
    pub rascunho: String,
    pub chave: String,
    pub ordem: usize,
    /// Endereço da miniatura → fatia no vetor de capas.
    pub fatias: HashMap<String, i32>,
    pub pedidos: Vec<Pedido>,
    /// Até onde a lista já foi pedida (para não pedir a mesma página duas vezes).
    pedido_de: usize,
    /// O mod cuja remoção está armada (o segundo A remove).
    pub remover: Option<u32>,
    /// Cancelar a instalação está armado (o segundo A cancela).
    pub cancelar: bool,
    /// O jogo desta tela (o alvo na biblioteca).
    alvo: String,
    /// O aviso da própria tela (a área de transferência vazia, por exemplo).
    pub aviso: String,
    /// A pergunta da instalação: as marcas (por grupo), a linha em foco (a última é o
    /// botão de continuar), de qual pergunta são e qual já foi respondida.
    pub marcas: Vec<Vec<bool>>,
    pub foco: usize,
    pergunta_n: u64,
    respondida: u64,
    /// A foto à mostra (índice na galeria) e de qual mod ela é: trocar de mod volta à capa.
    foto: usize,
    foto_de: u32,
    /// O mod cuja galeria foi pedida pelo direcional: quando chegar, já passa uma foto.
    foto_espera: Option<(u32, isize)>,
}

/// A entrada de um quadro, já reduzida ao que a tela usa.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entrada {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    pub pagina_acima: bool,
    pub pagina_abaixo: bool,
    pub ordem_antes: bool,
    pub ordem_depois: bool,
    pub accept: bool,
    pub x: bool,
    pub y: bool,
    pub back: bool,
    /// O botão Menu: entrar no site do Nexus (para as fotos 18+).
    pub menu: bool,
}

impl Tela {
    /// Abre para outro jogo: a navegação recomeça; a conta e as miniaturas ficam.
    pub fn abrir(&mut self, alvo: &str, jogo: &str) {
        self.alvo = alvo.to_string();
        self.r.jogo = jogo.to_string();
        self.r.instalados.clear();
        self.r.fotos.clear();
        self.r.fotos_buscando.clear();
        self.foto_espera = None;
        self.foto_de = 0;
        self.cancelar = false;
        self.sel = 0;
        self.busca.clear();
        self.rascunho.clear();
        self.ordem = 0;
        self.pedido_de = 0;
        self.remover = None;
        self.aviso.clear();
        self.pedidos.clear();
        self.r.mods.clear();
        self.r.total = 0;
        self.r.dominio.clear();
        self.r.aviso.clear();
        self.r.resultado.clear();
        self.r.procurando = true;
        self.r.carregando = true;
    }

    pub fn ordem(&self) -> Ordem {
        Ordem::TODAS[self.ordem.min(Ordem::TODAS.len() - 1)]
    }

    pub fn em_foco(&self) -> Option<&Mod> {
        self.r.mods.get(self.sel)
    }

    /// O retrato novo do serviço. O foco fica no mesmo mod, não na mesma linha.
    pub fn receber(&mut self, r: Retrato) {
        let foco = self.em_foco().map(|m| m.id);
        if r.alvo == self.alvo || self.alvo.is_empty() {
            self.r = r;
        } else {
            /* O RETRATO AINDA É DO JOGO ANTERIOR (o serviço estava no meio da lista dele): os
             * mods dele apareciam na tela deste, e um A ali instalava, na pasta deste jogo, o mod
             * de mesmo número. Do outro só vale o que não é de jogo nenhum. */
            let meu = std::mem::take(&mut self.r);
            self.r = Retrato {
                conta: r.conta, tem_chave: r.tem_chave, andamento: r.andamento, ultimo: r.ultimo, pergunta: r.pergunta,
                site_logado: r.site_logado, entrando_no_site: r.entrando_no_site, ..meu
            };
        }
        self.cancelar &= self.r.andamento.is_some();
        if let Some(i) = foco.and_then(|id| self.r.mods.iter().position(|m| m.id == id)) {
            self.sel = i;
        }
        self.sel = self.sel.min(self.r.mods.len().saturating_sub(1));
        if let Some((id, passo)) = self.foto_espera.filter(|(id, _)| !self.r.fotos_buscando.contains(id)) {
            self.foto_espera = None;
            match self.r.fotos.get(&id).map(Vec::len).unwrap_or(0) {
                0 => self.aviso = sem_fotos(self.r.mods.iter().any(|m| m.id == id && m.adulto), self.r.site_logado).into(),
                1 => self.aviso = "Este mod só tem a foto de capa.".into(),
                n if self.em_foco().is_some_and(|m| m.id == id) => {
                    self.foto = passo.rem_euclid(n as isize) as usize;
                    self.foto_de = id;
                }
                _ => {}
            }
        }
        if let Some(p) = self.r.pergunta.as_ref().filter(|p| p.n != self.pergunta_n) {
            self.pergunta_n = p.n;
            self.marcas = p.grupos.iter().map(|g| g.opcoes.iter().map(|o| o.marcada).collect()).collect();
            self.foco = p.grupos.iter().flat_map(|g| g.opcoes.iter()).position(|o| !o.travada).unwrap_or(0);
            self.aviso.clear();
        }
        if !self.r.carregando && self.pedido_de > self.r.mods.len() {
            // A página pedida não veio (erro, ou o site tinha menos): pode pedir de novo.
            self.pedido_de = self.r.mods.len();
        }
    }

    /// A pergunta que a instalação está esperando (e que ainda não foi respondida).
    pub fn pergunta(&self) -> Option<&Pergunta> {
        self.r.pergunta.as_ref().filter(|p| p.n != self.respondida && p.n == self.pergunta_n)
    }

    /// O controle da folha da pergunta.
    fn responder(&mut self, p: &Pergunta, e: Entrada) {
        let linhas: Vec<(usize, usize)> = p.grupos.iter().enumerate().flat_map(|(g, grupo)| (0..grupo.opcoes.len()).map(move |o| (g, o))).collect();
        let n = linhas.len();
        if e.up + e.down > 0 {
            self.aviso.clear();
        }
        self.foco = self.foco.min(n).saturating_add(e.down as usize).saturating_sub(e.up as usize).min(n);
        if e.pagina_abaixo { self.foco = n }
        if e.pagina_acima { self.foco = 0 }
        if e.back {
            self.respondida = p.n;
            self.pedidos.push(Pedido::Responder(p.n, None));
        } else if e.x || (e.accept && self.foco == n) {
            // Cada grupo com o mínimo que ele pede.
            let falta = p.grupos.iter().zip(&self.marcas).find(|(g, m)| {
                let marcadas = m.iter().filter(|x| **x).count();
                let ha_escolha = g.opcoes.iter().any(|o| !o.travada);
                ha_escolha && match g.tipo { Escolha::Uma => marcadas != 1, Escolha::AoMenosUma => marcadas == 0, _ => false }
            });
            match falta {
                Some((g, _)) => self.aviso = format!("Falta escolher em \"{}\".", if g.nome.is_empty() { "opções" } else { &g.nome }),
                None => {
                    self.respondida = p.n;
                    self.aviso.clear();
                    self.pedidos.push(Pedido::Responder(p.n, Some(self.marcas.clone())));
                }
            }
        } else if e.accept {
            let (g, o) = linhas[self.foco];
            let (grupo, opcao) = (&p.grupos[g], &p.grupos[g].opcoes[o]);
            let Some(m) = self.marcas.get_mut(g).filter(|m| m.len() == grupo.opcoes.len()) else { return };
            if opcao.travada {
                self.aviso = if m[o] { "Esta opção é obrigatória.".into() } else { "Esta opção não serve para a sua instalação.".into() };
                return;
            }
            /* GRUPO DE UMA SÓ COM UMA OBRIGATÓRIA JÁ MARCADA: marcar outra deixava duas
             * marcadas, o "Continuar" dizia "falta escolher" para sempre e, sem como
             * desmarcar, a instalação só saía pelo cancelar. */
            if matches!(grupo.tipo, Escolha::Uma | Escolha::AteUma) && grupo.opcoes.iter().zip(m.iter()).any(|(op, marcada)| op.travada && *marcada) {
                self.aviso = "Este grupo só aceita uma opção, e a obrigatória já está marcada.".into();
                return;
            }
            self.aviso.clear();
            let livres = |m: &mut Vec<bool>| for (i, x) in m.iter_mut().enumerate() { if !grupo.opcoes[i].travada { *x = false; } };
            match grupo.tipo {
                Escolha::Uma => { livres(m); m[o] = true; }
                Escolha::AteUma => { let era = m[o]; livres(m); m[o] = !era; }
                Escolha::AoMenosUma | Escolha::Livre => m[o] = !m[o],
                Escolha::Todas => {}
            }
        }
    }

    fn listar_do_inicio(&mut self) {
        self.sel = 0;
        self.pedido_de = 0;
        self.remover = None;
        self.pedidos.push(Pedido::Listar { busca: self.busca.clone(), ordem: self.ordem(), de: 0 });
    }

    /// O teclado confirmou a busca.
    pub fn buscar(&mut self) {
        let nova = self.rascunho.trim().to_string();
        if nova != self.busca {
            self.busca = nova;
            self.listar_do_inicio();
        }
    }

    /// O teclado confirmou a chave da conta.
    pub fn confirmar_chave(&mut self) {
        let chave = std::mem::take(&mut self.chave);
        if !chave.trim().is_empty() {
            self.pedidos.push(Pedido::Chave(chave.trim().to_string()));
        }
    }

    /// As miniaturas das linhas perto da tela (as que valem baixar agora), e a foto à
    /// mostra do mod em foco com as duas vizinhas (para a troca não esperar).
    pub fn capas_perto(&self) -> Vec<String> {
        let de = self.sel.saturating_sub(SALTO + 2);
        let mut v: Vec<String> = self.r.mods.iter().skip(de).take(SALTO * 3 + 4).map(|m| m.miniatura.clone()).filter(|u| !u.is_empty()).collect();
        if let Some((m, fotos)) = self.em_foco().and_then(|m| Some((m, self.r.fotos.get(&m.id)?))) {
            let (n, i) = (fotos.len(), self.foto_atual(m));
            for k in [i, i + 1, i + n.saturating_sub(1)] {
                if let Some(u) = fotos.get(k % n.max(1)).filter(|u| !v.contains(u)) {
                    v.push(u.clone());
                }
            }
        }
        v
    }

    /// O índice da foto à mostra do mod (0, a capa, quando o foco acabou de chegar nele).
    fn foto_atual(&self, m: &Mod) -> usize {
        if self.foto_de == m.id { self.foto } else { 0 }
    }

    /// Passa as fotos do mod em foco; a galeria é lida na primeira vez que se pede.
    fn passar_foto(&mut self, passo: isize) {
        let Some(m) = self.em_foco().cloned() else { return };
        match self.r.fotos.get(&m.id).map(Vec::len) {
            Some(n) if n > 1 => {
                self.foto = (self.foto_atual(&m) as isize + passo).rem_euclid(n as isize) as usize;
                self.foto_de = m.id;
            }
            Some(1) => self.aviso = "Este mod só tem a foto de capa.".into(),
            Some(_) if m.adulto && !self.r.site_logado => self.aviso = sem_fotos(true, false).into(),
            // Veio vazia (a rede, o navegador que não abriu): o aperto tenta de novo.
            _ => {
                self.foto_espera = Some((m.id, passo));
                if !self.r.fotos_buscando.contains(&m.id) {
                    self.pedidos.push(Pedido::Fotos(m.id));
                }
            }
        }
    }

    /// O controle da tela. `colar`: lê a área de transferência (só é chamado no X).
    pub fn entrada(&mut self, e: Entrada, colar: impl FnOnce() -> Option<String>) -> Option<crate::layout::Typing> {
        if let Some(p) = self.pergunta().cloned() {
            self.responder(&p, e);
            return None;
        }
        if e.up + e.down + e.left + e.right > 0 || e.back || e.x || e.y || e.menu || e.pagina_acima || e.pagina_abaixo || e.ordem_antes || e.ordem_depois {
            self.cancelar = false;
        }
        let mexeu = e.up + e.down + e.left + e.right > 0 || e.pagina_acima || e.pagina_abaixo || e.ordem_antes || e.ordem_depois || e.y || e.x || e.back;
        if mexeu {
            self.remover = None;
            self.aviso.clear();
        }
        if e.back {
            if !self.busca.is_empty() {
                // B desfaz a busca antes de sair.
                self.busca.clear();
                self.rascunho.clear();
                self.listar_do_inicio();
            } else {
                self.pedidos.push(Pedido::Sair);
            }
            return None;
        }
        if e.menu {
            self.remover = None;
            self.aviso.clear();
            if !self.r.entrando_no_site { self.pedidos.push(Pedido::EntrarNoSite); }
            return None;
        }
        if e.x {
            // A chave tem dezenas de caracteres: colar é o caminho; digitar é o que sobra.
            return match colar().map(|t| t.trim().to_string()).filter(|t| parece_chave(t)) {
                Some(chave) => {
                    self.pedidos.push(Pedido::Chave(chave));
                    None
                }
                None => {
                    self.aviso = "A área de transferência não tem uma chave do Nexus: digite, ou copie em nexusmods.com (sua conta, aba API) e aperte X.".into();
                    self.chave.clear();
                    Some(crate::layout::Typing::NexusChave)
                }
            };
        }
        // Cancelar o que está instalando vale em qualquer jogo, com ou sem lista na tela.
        if e.accept && self.r.andamento.is_some() {
            if std::mem::replace(&mut self.cancelar, true) {
                self.cancelar = false;
                self.pedidos.push(Pedido::Cancelar);
            }
            return None;
        }
        if self.r.dominio.is_empty() {
            return None;
        }
        if e.y {
            self.rascunho = self.busca.clone();
            return Some(crate::layout::Typing::ModsBusca);
        }
        if e.left + e.right > 0 {
            self.passar_foto(e.right as isize - e.left as isize);
            return None;
        }
        let passo = e.ordem_depois as isize - e.ordem_antes as isize;
        if passo != 0 {
            self.ordem = (self.ordem as isize + passo).rem_euclid(Ordem::TODAS.len() as isize) as usize;
            self.listar_do_inicio();
            return None;
        }
        let n = self.r.mods.len();
        if n == 0 {
            return None;
        }
        let sobe = e.up as usize + if e.pagina_acima { SALTO } else { 0 };
        let desce = e.down as usize + if e.pagina_abaixo { SALTO } else { 0 };
        self.sel = self.sel.min(n - 1).saturating_sub(sobe).saturating_add(desce).min(n - 1);
        // Perto do fim do que já veio: a página seguinte.
        if self.sel + SALTO + 2 >= n && n < self.r.total && !self.r.acabou && !self.r.carregando && self.pedido_de <= n
            // A lista na tela é a da ordem e da busca que valem (a nova pode estar a caminho).
            && self.r.lista_de.0 == self.busca && self.r.lista_de.1 == self.ordem() {
            self.pedido_de = n + 1;
            self.pedidos.push(Pedido::Listar { busca: self.busca.clone(), ordem: self.ordem(), de: n });
        }
        if e.accept {
            let id = self.r.mods[self.sel].id;
            if self.r.instalados.contains_key(&id) {
                if self.remover == Some(id) {
                    self.remover = None;
                    self.pedidos.push(Pedido::Remover(id));
                } else {
                    self.remover = Some(id);
                }
            } else if !self.r.tem_chave {
                self.aviso = "Para baixar, ligue a sua conta Nexus Mods: copie a chave em nexusmods.com (sua conta, aba API) e aperte X.".into();
            } else {
                self.pedidos.push(Pedido::Instalar(id));
            }
        }
        None
    }

    pub(crate) fn legendas(&self) -> String {
        if self.pergunta().is_some() {
            return "[A] Marcar   [DPAD] Navegar   [X] Continuar   [B] Cancelar a instalação".into();
        }
        let mut s = String::new();
        if self.r.andamento.is_some() {
            s.push_str(if self.cancelar { "[A] Confirmar: cancelar a instalação   " } else { "[A] Cancelar a instalação   " });
        } else if let Some(m) = self.em_foco() {
            if self.remover == Some(m.id) {
                s.push_str("[A] Confirmar a remoção   ");
            } else if self.r.instalados.contains_key(&m.id) {
                s.push_str("[A] Remover   ");
            } else {
                s.push_str(&format!("[A] {}   ", self.acao_instalar(m)));
            }
        }
        if !self.r.dominio.is_empty() {
            s.push_str("[DPAD] Lados: fotos   [Y] Buscar   [LB] [RB] Ordem   [LT][RT] Página   ");
        }
        s.push_str(if self.r.tem_chave { "[X] Trocar a conta   " } else { "[X] Colar a chave da conta   " });
        if !self.r.site_logado && !self.r.entrando_no_site { s.push_str("[MENU] Entrar no site   "); }
        s.push_str(if self.busca.is_empty() { "[B] Voltar" } else { "[B] Limpar a busca" });
        s
    }
}

impl Tela {
    /// As dependências do mod que serão baixadas junto (as que ainda não estão instaladas).
    fn dependencias_a_baixar(&self, m: &Mod) -> usize {
        m.requisitos.iter().filter(|q| q.automatico() && !self.r.instalados.contains_key(&q.id)).count()
    }

    fn acao_instalar(&self, m: &Mod) -> String {
        match self.dependencias_a_baixar(m) {
            0 => "Baixar e instalar".to_string(),
            1 => "Baixar e instalar, com 1 dependência".to_string(),
            n => format!("Baixar e instalar, com {n} dependências"),
        }
    }
}

/// Uma pergunta de instalador com opções, só para as capturas da folha.
pub fn pergunta_de_exemplo() -> Pergunta {
    use crate::nexus::{GrupoP, OpcaoP};
    let op = |nome: &str, descricao: &str, marcada: bool, travada: bool| OpcaoP { nome: nome.into(), descricao: descricao.into(), marcada, travada };
    Pergunta {
        n: u64::MAX,
        titulo: "Improved Perfect Guard".into(),
        sub: "Instalador do mod · passo 1 de 2 · Versão".into(),
        grupos: vec![
            GrupoP { nome: "Janela da defesa".into(), tipo: Escolha::Uma, opcoes: vec![
                op("Padrão do mod", "A janela da defesa perfeita um pouco maior que a do jogo. É a versão que o autor recomenda para a primeira vez.", true, false),
                op("Generosa", "A maior janela.", false, false),
                op("Só o atraso menor", "Mantém a janela do jogo.", false, false),
            ] },
            GrupoP { nome: "Extras".into(), tipo: Escolha::Livre, opcoes: vec![
                op("Arquivos base", "", true, true),
                op("Compatível com a expansão Overture", "", true, false),
                op("Sem o efeito de faísca", "", false, false),
            ] },
        ],
    }
}

/// O pedaço da capa guardada onde está a arte de verdade.
///
/// O cache de capas compõe a arte horizontal numa capa em retrato (512 por 768): a arte
/// nítida numa faixa, sobre um fundo borrado, com as bordas dissolvidas e um reflexo
/// embaixo (`capa_bonita`). A miniatura do mod é só a faixa, sem as bordas dissolvidas.
fn recorte() -> [f32; 4] {
    const W: f32 = crate::covers::COVER_WIDTH as f32;
    const H: f32 = crate::covers::COVER_HEIGHT as f32;
    let alta = W * 9.0 / 16.0;
    let topo = H * 0.40 - alta * 0.5;
    [0.0, (topo + BORDA) / H, 1.0, (topo + alta - BORDA) / H]
}

/// O quanto das bordas de cima e de baixo da arte fica de fora (elas se dissolvem no
/// fundo), em pixels da capa guardada.
const BORDA: f32 = 20.0;
/// A proporção da miniatura na tela: a largura inteira da arte pela altura que sobra.
pub(crate) const PROPORCAO: f32 = 512.0 / (288.0 - 2.0 * BORDA);

/// A página do mod tem uma versão mais nova que a instalada? O arquivo e a página raramente
/// escrevem a versão igual ("1.0" e "v1.0.0"): comparando os dois textos, o mod recém-instalado
/// já aparecia com outra versão "disponível". Vale a da página no dia da instalação.
fn tem_versao_nova(i: &crate::nexus::Instalado, m: &Mod) -> bool {
    let reduzida = |v: &str| {
        let mut p: Vec<String> = v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '_', ' ']).map(|p| p.trim_start_matches('0').to_lowercase()).collect();
        while p.last().is_some_and(String::is_empty) { p.pop(); }
        p
    };
    let antes = if i.pagina.is_empty() { &i.versao } else { &i.pagina };
    !antes.is_empty() && !m.versao.is_empty() && !i.versao.is_empty() && reduzida(antes) != reduzida(&m.versao)
}

/// Parece uma chave pessoal do Nexus? (Não é conferida aqui: quem confere é o site.)
pub fn parece_chave(t: &str) -> bool {
    (40..=400).contains(&t.len()) && !t.chars().any(|c| c.is_whitespace() || c.is_control()) && !t.contains("://")
}

/// 247362 → "247 mil"; 20189372 → "20,2 mi".
pub fn compacto(n: u64) -> String {
    if n >= 1_000_000 {
        let d = n / 100_000;
        if d >= 1000 { format!("{} mi", d / 10) } else { format!("{},{} mi", d / 10, d % 10) }
    } else if n >= 10_000 {
        format!("{} mil", n / 1000)
    } else if n >= 1000 {
        format!("{},{} mil", n / 1000, (n % 1000) / 100)
    } else {
        n.to_string()
    }
}

fn milhares(n: usize) -> String {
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

/// `2026-10-26` → `26/10/2026`.
fn data(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    match p.as_slice() {
        [a, m, d] if a.len() == 4 => format!("{d}/{m}/{a}"),
        _ => d.to_string(),
    }
}

/// A miniatura do mod (16:9), ou a inicial dele enquanto ela não chega.
///
#[allow(clippy::too_many_arguments)]
fn miniatura(list: &mut QuadList, fonte: &crate::text::Font, t: &Tela, m: &Mod, x: f32, y: f32, w: f32, h: f32, raio: f32) {
    foto(list, fonte, t, m, &m.miniatura, x, y, w, h, raio)
}

/// Uma foto do mod pelo endereço; enquanto ela não chega, a capa do mod fica no lugar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn foto(list: &mut QuadList, fonte: &crate::text::Font, t: &Tela, m: &Mod, url: &str, x: f32, y: f32, w: f32, h: f32, raio: f32) {
    let pronta = |u: &str| t.fatias.get(u).copied().filter(|s| *s >= 0 && !u.is_empty());
    match pronta(url).or_else(|| pronta(&m.miniatura)) {
        Some(fatia) => list.cover_uv(x, y, w, h, fatia as u32, raio, recorte()),
        None => {
            list.rect(x, y, w, h, crate::layout::cover_colors(&m.nome).0, raio);
            let inicial: String = m.nome.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
            if fonte.line_height <= h {
                list.text(fonte, x + (w - fonte.measure(&inicial)) * 0.5, y + (h - fonte.line_height) * 0.5, &inicial, alpha(glass::TEXT, 0.75));
            }
        }
    }
}

/// A conta do Nexus, e o que ela deixa fazer.
pub(crate) fn conta(r: &Retrato) -> String {
    let conta = match (&r.conta, r.tem_chave) {
        (Some(c), _) if c.premium => format!("{} · Premium: baixa direto", c.nome),
        (Some(c), _) => format!("{} · conta gratuita: o download passa por um clique no site", c.nome),
        (None, true) => "Conta ligada".to_string(),
        (None, false) => "Sem conta ligada: dá para ver tudo; para baixar, aperte X".to_string(),
    };
    if r.entrando_no_site { format!("{conta} · entrando no site…") } else if r.site_logado { format!("{conta} · logado no site") } else { conta }
}

/// Quantos mods há, e a busca que vale.
pub(crate) fn resumo(t: &Tela) -> String {
    let r = &t.r;
    if r.dominio.is_empty() {
        String::new()
    } else if !t.busca.is_empty() {
        format!("Busca: {} · {} mods no Nexus Mods", t.busca, milhares(r.total))
    } else {
        format!("{} mods no Nexus Mods{}", milhares(r.total), if r.carregando { " · carregando…" } else { "" })
    }
}

/// O que dizer enquanto não há lista, ou quando ela é vazia.
pub(crate) fn sem_mods(t: &Tela) -> (&str, &str) {
    let r = &t.r;
    if r.procurando {
        ("Procurando este jogo no Nexus Mods…", "Só um instante.")
    } else if r.dominio.is_empty() {
        ("Sem mods por aqui", if r.aviso.is_empty() { "Este jogo não tem página no Nexus Mods." } else { &r.aviso })
    } else if r.carregando {
        ("Carregando os mods…", "A lista vem do site do Nexus Mods.")
    } else if !r.aviso.is_empty() {
        ("Não consegui ler a lista", &r.aviso)
    } else if !t.busca.is_empty() {
        ("Nenhum mod com esse nome", "Aperte B para limpar a busca, ou Y para buscar outra coisa.")
    } else {
        ("Nenhum mod para este jogo", "O Nexus Mods ainda não tem mods publicados para ele.")
    }
}

/// O endereço da foto à mostra: a da galeria, ou a capa.
pub(crate) fn foto_a_mostra<'a>(t: &'a Tela, m: &'a Mod) -> &'a str {
    t.r.fotos.get(&m.id).and_then(|g| g.get(t.foto_atual(m))).map(String::as_str).unwrap_or(m.miniatura.as_str())
}

/// Qual foto é, de quantas, ou que a galeria está vindo.
pub(crate) fn marca_da_foto(t: &Tela, m: &Mod) -> String {
    if t.r.fotos_buscando.contains(&m.id) { return "Buscando as fotos…".to_string(); }
    t.r.fotos.get(&m.id).filter(|g| g.len() > 1).map(|g| format!("{} / {}", t.foto_atual(m) + 1, g.len())).unwrap_or_default()
}

pub(crate) const INSTALADO_EM: &str = "Instalado em";

/// O que se sabe do mod, um campo por linha.
pub(crate) fn campos(t: &Tela, m: &Mod) -> Vec<(&'static str, String)> {
    let r = &t.r;
    let instalado = r.instalados.get(&m.id);
    let versao = match instalado {
        Some(i) if tem_versao_nova(i, m) => format!("{} instalada · {} disponível", i.versao, m.versao),
        Some(i) if !i.versao.is_empty() => format!("{} instalada", i.versao),
        _ => m.versao.clone(),
    };
    let mut v = vec![("Versão", versao), ("Atualizado", data(&m.atualizado))];
    if let Some(i) = instalado {
        v.push((INSTALADO_EM, format!("{} · {} {}", i.onde, i.arquivos.len(), if i.arquivos.len() == 1 { "arquivo" } else { "arquivos" })));
    }
    let precisa: Vec<String> = m.requisitos.iter().map(|q| {
        if r.instalados.contains_key(&q.id) && q.automatico() { format!("{} (já instalado)", q.nome) }
        else if q.automatico() { q.nome.clone() }
        else if q.outro_jogo { format!("{} (de outro jogo)", q.nome) }
        else { format!("{} (de fora do Nexus)", q.nome) }
    }).collect();
    v.push(("Precisa de", precisa.join(" · ")));
    v.push(("Página", format!("nexusmods.com/{}/mods/{}", r.dominio, m.id)));
    v.retain(|c| !c.1.is_empty());
    v
}

/// O tom de um recado, que cada tema pinta com as cores dele.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tom { Neutro, Alerta, Erro, Bom }

/// O que a tela tem a dizer do mod em foco: o aviso, a remoção armada ou o fim da última ação.
pub(crate) fn recado<'a>(t: &'a Tela, m: &Mod) -> (&'a str, Tom) {
    if !t.aviso.is_empty() {
        (&t.aviso, Tom::Neutro)
    } else if t.remover == Some(m.id) {
        ("Aperte A de novo para remover: os arquivos do mod saem e o que ele sobrescreveu volta.", Tom::Alerta)
    } else if t.r.resultado.is_empty() && !t.r.aviso.is_empty() {
        // A página seguinte da lista não veio.
        (&t.r.aviso, Tom::Erro)
    } else {
        (&t.r.resultado, if t.r.erro { Tom::Erro } else { Tom::Bom })
    }
}

/// Quantas opções de um grupo valem, em palavras.
pub(crate) fn quantas(tipo: Escolha) -> &'static str {
    match tipo {
        Escolha::Uma => "escolha uma",
        Escolha::AteUma => "uma, ou nenhuma",
        Escolha::AoMenosUma => "ao menos uma",
        Escolha::Livre => "quantas quiser",
        Escolha::Todas => "todas vão",
    }
}

pub fn draw(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let f = frame(width, height);
    let s = f.s;
    glass::backdrop(list, width, height);
    top_bar(list, theme, atlas, fonts, ui, f);
    let t = &ui.mods;
    let r = &t.r;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    let destaque = LARANJA;
    let bottom = height - (FOOT_GAP + FOOT_H + 18.0) * s;

    /* ---------------- o cabeçalho: onde estou, de que jogo, a conta ---------------- */
    let top = 128.0 * s;
    text(list, title, f.x, top, &r.jogo, f.w * 0.56, glass::TEXT);
    let conta = conta(r);
    let cw = micro.measure(&conta).min(f.w * 0.42);
    let cx = f.x + f.w - cw;
    text(list, micro, cx, top + 4.0 * s, &conta, cw, if r.tem_chave { VERDE } else { glass::SOFT });
    symbol(list, icons, icon::ACCOUNT, cx - 30.0 * s, top + 2.0 * s, 22.0 * s, if r.tem_chave { VERDE } else { glass::FAINT });

    // A ordem (as quatro, com a que vale acesa), o total e a busca.
    let oy = top + title.line_height + 16.0 * s;
    let mut ox = f.x;
    for (i, o) in Ordem::TODAS.iter().enumerate() {
        let rotulo = o.rotulo();
        let w = body.measure(rotulo);
        let acesa = i == t.ordem;
        list.text(body, ox, oy, rotulo, if acesa { glass::TEXT } else { glass::SOFT });
        if acesa {
            list.rect(ox, oy + body.line_height + 5.0 * s, w, 5.0 * s, LARANJA, 2.5 * s);
        }
        ox += w + 36.0 * s;
    }
    let resumo = resumo(t);
    let resumo = body.elide(&resumo, f.x + f.w - ox);
    list.text(body, f.x + f.w - body.measure(&resumo), oy, &resumo, if t.busca.is_empty() { glass::SOFT } else { destaque });

    let y0 = oy + body.line_height + 34.0 * s;
    let altura = bottom - y0;
    let lista_w = 780.0 * s;
    let painel_x = f.x + lista_w + 40.0 * s;
    let painel_w = f.w - lista_w - 40.0 * s;

    /* ---------------- sem lista: procurando, sem página, sem resultado ---------------- */
    if r.mods.is_empty() {
        let (titulo, dica) = sem_mods(t);
        text(list, title, f.x, y0 + 40.0 * s, titulo, f.w, glass::TEXT);
        for (i, linha) in body.wrap(dica, f.w, 2).iter().enumerate() {
            list.text(body, f.x, y0 + 50.0 * s + title.line_height + i as f32 * (body.line_height + 4.0 * s), linha, glass::SOFT);
        }
        if !t.aviso.is_empty() || !r.resultado.is_empty() {
            let (msg, cor) = if !t.aviso.is_empty() { (&t.aviso, glass::SOFT) } else { (&r.resultado, if r.erro { glass::DANGER } else { VERDE }) };
            text(list, micro, f.x, y0 + 190.0 * s, msg, f.w, cor);
        }
        // A pergunta da instalação também aqui: sem desenhá-la, os botões iam para uma folha que
        // ninguém via, e o B de voltar cancelava a instalação.
        if let Some(p) = t.pergunta() {
            folha(list, atlas, fonts, t, p, f, width, height);
        }
        footer(list, atlas, fonts, ui, f, height, LARANJA, &t.legendas());
        return;
    }

    /* ---------------- a lista ---------------- */
    let passo = 102.0 * s;
    let linha_h = 94.0 * s;
    let cabem = ((altura / passo).floor() as usize).max(1);
    let n = r.mods.len();
    let sel = t.sel.min(n - 1);
    let primeiro = sel.saturating_sub(cabem.saturating_sub(1)).min(n.saturating_sub(cabem));
    for (k, m) in r.mods.iter().enumerate().skip(primeiro).take(cabem) {
        let y = y0 + (k - primeiro) as f32 * passo;
        let e = if k == sel { 1.0 } else { 0.0 };
        glass::lens(list, f.x, y, lista_w, linha_h, 22.0 * s, e);
        list.alvo_clique(f.x, y, lista_w, linha_h, k == sel, |ui, i| ui.mods.sel = i, k);
        let mh = linha_h - 16.0 * s;
        let mw = mh * PROPORCAO;
        miniatura(list, body, t, m, f.x + 8.0 * s, y + 8.0 * s, mw, mh, 12.0 * s);
        let tx = f.x + 8.0 * s + mw + 20.0 * s;
        let instalado = r.instalados.contains_key(&m.id);
        let andando = r.andamento.as_ref().filter(|a| a.id == m.id);
        let baixando = andando.is_some();
        let (rotulo, cor) = if let Some(a) = andando {
            (if a.fracao >= 0.0 { format!("{:.0}%", a.fracao.clamp(0.0, 1.0) * 100.0) } else { "Instalando…".to_string() }, destaque)
        } else if instalado {
            ("Instalado".to_string(), VERDE)
        } else {
            (compacto(m.endossos), glass::SOFT)
        };
        let cor = glass::letra(cor, e);
        let rw = micro_bold.measure(&rotulo);
        let rx = f.x + lista_w - rw - 24.0 * s;
        let ry = y + (linha_h - micro_bold.line_height) * 0.5;
        list.text(micro_bold, rx, ry, &rotulo, cor);
        let glifo = if baixando { icon::DOWNLOAD } else if instalado { icon::CHECK } else { icon::HEART };
        symbol(list, icons, glifo, rx - 28.0 * s, ry + 1.0 * s, 20.0 * s, cor);
        let largura = rx - 40.0 * s - tx;
        text(list, body, tx, y + 16.0 * s, &m.nome, largura, glass::letra(glass::TEXT, e));
        // A barra do download na própria linha, como na tela de Downloads.
        if let Some(a) = andando {
            // No lugar da segunda linha (autor e categoria), no meio dela.
            let (bx, bw, by) = (tx, largura, y + 16.0 * s + body.line_height + 6.0 * s + (micro.line_height - 5.0 * s) * 0.5);
            let v = a.fracao.clamp(0.0, 1.0);
            if e > 0.5 {
                glass::trilho(list, bx, by, bw, 5.0 * s, v, LARANJA, 1.0);
            } else {
                glass::filamento(list, bx, by, bw, 5.0 * s, v);
            }
        }
        let mut sub = Vec::new();
        if m.adulto { sub.push("18+".to_string()) }
        if !m.autor.is_empty() { sub.push(m.autor.clone()) }
        if !m.categoria.is_empty() { sub.push(m.categoria.clone()) }
        if !baixando { text(list, micro, tx, y + 16.0 * s + body.line_height + 6.0 * s, &sub.join(" · "), largura, glass::letra(glass::SOFT, e)); }
    }
    // Onde a pessoa está na lista (do total do site, não só do que já veio).
    let total = r.total.max(n);
    if total > cabem {
        let trilho = altura - 8.0 * s;
        let (bx, alto) = (f.x + lista_w + 16.0 * s, (trilho * cabem as f32 / total as f32).max(28.0 * s));
        list.rect(bx, y0, 4.0 * s, trilho, alpha(glass::WHITE, 0.08), 2.0 * s);
        list.rect(bx, y0 + (trilho - alto) * primeiro as f32 / (total - cabem) as f32, 4.0 * s, alto, alpha(glass::WHITE, 0.45), 2.0 * s);
    }

    /* ---------------- o painel do mod em foco ---------------- */
    let m = &r.mods[sel];
    glass::panel(list, painel_x, y0, painel_w, altura, 28.0 * s, s);
    let px = painel_x + 36.0 * s;
    let pw = painel_w - 72.0 * s;
    // A miniatura grande, até onde a largura e a altura do painel deixam.
    let ih = (altura * 0.34).min(pw * 0.52 / PROPORCAO);
    let iw = ih * PROPORCAO;
    let url = foto_a_mostra(t, m);
    foto(list, title, t, m, url, px, y0 + 32.0 * s, iw, ih, 16.0 * s);
    // Qual foto é, de quantas (ou que a galeria está vindo), no canto da foto.
    let marca = marca_da_foto(t, m);
    if !marca.is_empty() {
        let mw = micro_bold.measure(&marca) + 28.0 * s;
        let mh = micro_bold.line_height + 12.0 * s;
        list.rect(px + iw - mw - 10.0 * s, y0 + 32.0 * s + ih - mh - 10.0 * s, mw, mh, alpha(glass::INK, 0.78), mh * 0.5);
        list.text(micro_bold, px + iw - mw - 10.0 * s + 14.0 * s, y0 + 32.0 * s + ih - mh - 10.0 * s + 6.0 * s, &marca, glass::TEXT);
    }
    let ix = px + iw + 28.0 * s;
    let il = pw - iw - 28.0 * s;
    let mut y = y0 + 34.0 * s;
    let etiqueta = match (m.categoria.is_empty(), m.adulto) {
        (false, true) => format!("{} · 18+", m.categoria),
        (false, false) => m.categoria.clone(),
        (true, true) => "18+".to_string(),
        (true, false) => String::new(),
    };
    for linha in title.wrap(&m.nome, il, 2) {
        list.text(title, ix, y, &linha, glass::TEXT);
        y += title.line_height + 2.0 * s;
    }
    y += 6.0 * s;
    let mut quem = Vec::new();
    if !m.autor.is_empty() { quem.push(format!("por {}", m.autor)) }
    if !etiqueta.is_empty() { quem.push(etiqueta) }
    if !quem.is_empty() {
        text(list, body, ix, y, &quem.join(" · "), il, glass::SOFT);
        y += body.line_height + 12.0 * s;
    }
    // Os números: endossos e downloads.
    let numero = |list: &mut QuadList, x: f32, y: f32, glifo: char, valor: &str, nome: &str| -> f32 {
        symbol(list, icons, glifo, x, y + 2.0 * s, 24.0 * s, glass::SOFT);
        let w = list.text(body, x + 34.0 * s, y, valor, glass::TEXT);
        let w2 = list.text(micro, x + 34.0 * s + w + 8.0 * s, y + (body.line_height - micro.line_height) * 0.6, nome, glass::SOFT);
        34.0 * s + w + 8.0 * s + w2 + 30.0 * s
    };
    if y + body.line_height <= y0 + 32.0 * s + ih {
        let w = numero(list, ix, y, icon::HEART, &compacto(m.endossos), "endossos");
        if w + 220.0 * s <= il {
            numero(list, ix + w, y, icon::DOWNLOAD, &compacto(m.downloads), "downloads");
        } else if y + body.line_height * 2.0 + 6.0 * s <= y0 + 32.0 * s + ih {
            numero(list, ix, y + body.line_height + 6.0 * s, icon::DOWNLOAD, &compacto(m.downloads), "downloads");
        }
    }

    // Embaixo da miniatura: o que o mod faz e os campos.
    let pe = y0 + altura - 128.0 * s;
    let mut y = y0 + 32.0 * s + ih + 26.0 * s;
    for linha in body.wrap(&m.resumo, pw, 5) {
        if y + body.line_height > pe - 8.0 * s { break }
        list.text(body, px, y, &linha, glass::SOFT);
        y += body.line_height + 4.0 * s;
    }
    y += 14.0 * s;
    let rotulo_w = 190.0 * s;
    let campo = |list: &mut QuadList, y: &mut f32, rotulo: &str, valor: &str, cor: Color| {
        if valor.is_empty() || *y + body.line_height > pe - 8.0 * s {
            return;
        }
        list.text(micro, px, *y + (body.line_height - micro.line_height) * 0.5, rotulo, glass::SOFT);
        text(list, body, px + rotulo_w, *y, valor, pw - rotulo_w, cor);
        *y += body.line_height + 8.0 * s;
    };
    for (rotulo, valor) in campos(t, m) {
        campo(list, &mut y, rotulo, &valor, match rotulo { INSTALADO_EM => VERDE, "Página" => glass::SOFT, _ => glass::TEXT });
    }

    // O pé do painel: o andamento, o que a última ação disse, ou o que o A faz.
    let andamento = r.andamento.as_ref();
    if let Some(a) = andamento {
        let nome = if a.nome.is_empty() { r.mods.iter().find(|x| x.id == a.id).map(|x| x.nome.as_str()).unwrap_or("mod") } else { a.nome.as_str() };
        glass::filamento(list, px, pe, pw, 10.0 * s, a.fracao.max(0.0));
        // À direita, sobre a barra: a porcentagem e a velocidade.
        let mut medida = String::new();
        if a.fracao >= 0.0 { medida = format!("{:.0}%", a.fracao.clamp(0.0, 1.0) * 100.0); }
        if a.bytes_por_segundo > 0 { medida.push_str(&format!("  ·  {:.1} MB/s", a.bytes_por_segundo as f64 / 1_048_576.0)); }
        let mw = micro_bold.measure(&medida);
        if !medida.is_empty() { list.text(micro_bold, px + pw - mw, pe + 22.0 * s, &medida, LARANJA); }
        text(list, micro_bold, px, pe + 22.0 * s, nome, pw - mw - 16.0 * s, glass::TEXT);
        let etapa = if t.cancelar { "Aperte A de novo para cancelar a instalação." } else { a.etapa.as_str() };
        for (i, linha) in micro.wrap(etapa, pw, 2).iter().enumerate() {
            list.text(micro, px, pe + 22.0 * s + micro_bold.line_height + 6.0 * s + i as f32 * (micro.line_height + 2.0 * s), linha, glass::SOFT);
        }
    } else {
        let (msg, tom) = recado(t, m);
        let cor = match tom { Tom::Neutro => glass::SOFT, Tom::Alerta => destaque, Tom::Erro => glass::DANGER, Tom::Bom => VERDE };
        let linhas = micro.wrap(msg, pw, 3);
        for (i, linha) in linhas.iter().enumerate() {
            list.text(micro, px, pe + i as f32 * (micro.line_height + 2.0 * s), linha, cor);
        }
        let acao = if t.remover == Some(m.id) {
            "[A] Confirmar a remoção"
        } else if r.instalados.contains_key(&m.id) {
            "[A] Remover"
        } else if r.tem_chave {
            "[A] Baixar e instalar"
        } else {
            "[X] Ligar a conta para baixar"
        };
        list.prompt(body, ui, px, y0 + altura - 30.0 * s - body.line_height, acao, glass::TEXT);
    }

    if let Some(p) = t.pergunta() {
        folha(list, atlas, fonts, t, p, f, width, height);
    }
    footer(list, atlas, fonts, ui, f, height, LARANJA, &t.legendas());
}

/// A folha da pergunta da instalação: os grupos, as opções com a marca de cada uma, o
/// botão de continuar e, embaixo, o que a opção em foco faz.
#[allow(clippy::too_many_arguments)]
fn folha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, t: &Tela, p: &Pergunta, f: crate::library_screen::Frame, width: f32, height: f32) {
    let s = f.s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    list.rect(0.0, 0.0, width, height, alpha(glass::INK, 0.78), 0.0);
    let w = 1280.0 * s;
    let h = (height - (FOOT_GAP + FOOT_H + 60.0) * s - 70.0 * s).min(860.0 * s);
    let x = ((width - w) * 0.5).round();
    let y = 70.0 * s;
    list.rect(x, y, w, h, glass::CHAPA, 30.0 * s);
    let lx = x + 44.0 * s;
    let lw = w - 88.0 * s;
    text(list, title, lx, y + 32.0 * s, &p.titulo, lw, glass::TEXT);
    text(list, micro, lx, y + 32.0 * s + title.line_height, &p.sub, lw, glass::SOFT);

    // As linhas, em ordem: a etiqueta de cada grupo, as opções dele e, no fim, o botão.
    enum Linha<'a> { Grupo(&'a str, Escolha), Opcao(usize, usize, usize), Botao(usize) }
    let mut linhas: Vec<(Linha, f32, f32)> = Vec::new();
    let (grupo_h, opcao_h, botao_h) = (micro_bold.line_height + 26.0 * s, 62.0 * s, 66.0 * s);
    let (mut yy, mut k) = (0.0f32, 0usize);
    for (g, grupo) in p.grupos.iter().enumerate() {
        linhas.push((Linha::Grupo(&grupo.nome, grupo.tipo), yy, grupo_h));
        yy += grupo_h;
        for o in 0..grupo.opcoes.len() {
            linhas.push((Linha::Opcao(g, o, k), yy, opcao_h));
            yy += opcao_h + 6.0 * s;
            k += 1;
        }
    }
    yy += 10.0 * s;
    linhas.push((Linha::Botao(k), yy, botao_h));
    let foco = t.foco.min(k);

    // A janela das linhas: rola o que for preciso para a linha em foco caber.
    let area_y = y + 32.0 * s + title.line_height + micro.line_height + 14.0 * s;
    let pe_h = micro.line_height * 3.0 + 40.0 * s;
    let area_h = y + h - pe_h - area_y;
    let (foco_y, foco_h) = linhas.iter().find_map(|(l, ly, lh)| match l {
        Linha::Opcao(_, _, i) | Linha::Botao(i) if *i == foco => Some((*ly, *lh)),
        _ => None,
    }).unwrap_or((0.0, 0.0));
    // O grupo da opção em foco fica à vista junto com ela.
    let rola = (foco_y + foco_h - area_h).max(0.0).min((foco_y - grupo_h).max(0.0));
    let mut descricao = "";
    for (linha, ly, lh) in &linhas {
        let ty = area_y + ly - rola;
        if ty < area_y - 1.0 || ty + lh > area_y + area_h + 1.0 {
            continue;
        }
        match linha {
            Linha::Grupo(nome, tipo) => {
                let como = quantas(*tipo);
                let rotulo = if nome.is_empty() { como.to_string() } else { format!("{nome} · {como}") };
                list.text(micro_bold, lx, ty + 16.0 * s, &rotulo, glass::SOFT);
            }
            Linha::Opcao(g, o, i) => {
                let (grupo, opcao) = (&p.grupos[*g], &p.grupos[*g].opcoes[*o]);
                let marcada = t.marcas.get(*g).and_then(|m| m.get(*o)).copied().unwrap_or(opcao.marcada);
                let focada = *i == foco;
                list.rect(lx, ty, lw, *lh, glass::CHAPA_ALTA, 16.0 * s);
                let e = if focada { 1.0 } else { 0.0 };
                glass::lens(list, lx, ty, lw, *lh, 16.0 * s, e);
                if focada {
                    descricao = opcao.descricao.as_str();
                }
                list.alvo_clique(lx, ty, lw, *lh, focada, |ui, i| ui.mods.foco = i, *i);
                // A marca: redonda quando só uma cabe, quadrada quando são várias.
                let d = 28.0 * s;
                let (mx, my) = (lx + 20.0 * s, ty + (lh - d) * 0.5);
                let raio = if matches!(grupo.tipo, Escolha::Uma | Escolha::AteUma) { d * 0.5 } else { 8.0 * s };
                let cor = glass::letra(if opcao.travada { glass::FAINT } else { LARANJA }, e);
                list.bordered(mx, my, d, d, if marcada { cor } else { glass::INK_CLEAR }, if marcada { cor } else { glass::letra(glass::SOFT, e) }, 1.6 * s, raio);
                if marcada {
                    symbol(list, icons, icon::CHECK, mx + 6.0 * s, my + 6.0 * s, d - 12.0 * s, mix_color(glass::TINTA, LARANJA, e));
                }
                let tx = mx + d + 20.0 * s;
                let nota = if !opcao.travada { "" } else if marcada { "obrigatória" } else { "indisponível" };
                let nw = if nota.is_empty() { 0.0 } else { micro.measure(nota) + 30.0 * s };
                text(list, body, tx, ty + (lh - body.line_height) * 0.5, &opcao.nome, lx + lw - tx - 20.0 * s - nw, glass::letra(if opcao.travada && !marcada { glass::FAINT } else { glass::TEXT }, e));
                if !nota.is_empty() {
                    list.text(micro, lx + lw - nw, ty + (lh - micro.line_height) * 0.5, nota, glass::letra(glass::SOFT, e));
                }
            }
            Linha::Botao(i) => {
                let focada = *i == foco;
                let rotulo = "Continuar";
                let bw = body.measure(rotulo) + 96.0 * s;
                list.rect(lx, ty, bw, *lh, if focada { LARANJA } else { glass::MORNO }, lh * 0.5);
                list.alvo_clique(lx, ty, bw, *lh, focada, |ui, i| ui.mods.foco = i, *i);
                list.text(body, lx + 48.0 * s, ty + (lh - body.line_height) * 0.5, rotulo, if focada { glass::TINTA } else { glass::TEXT });
            }
        }
    }
    // O pé: o aviso (o que falta escolher), ou o que a opção em foco faz.
    let py = y + h - pe_h + 8.0 * s;
    list.rect(lx, py - 10.0 * s, lw, 1.0 * s, alpha(glass::WHITE, 0.10), 0.0);
    let (msg, cor) = if !t.aviso.is_empty() { (t.aviso.as_str(), glass::DANGER) } else { (descricao, glass::SOFT) };
    for (i, linha) in micro.wrap(msg, lw, 3).iter().enumerate() {
        list.text(micro, lx, py + i as f32 * (micro.line_height + 2.0 * s), linha, cor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nexus::PAGINA;

    fn tela(n: usize, total: usize) -> Tela {
        let mut t = Tela::default();
        t.r.dominio = "jogo".into();
        t.r.total = total;
        t.r.tem_chave = true;
        t.r.mods = (0..n).map(|i| Mod { id: i as u32 + 1, nome: format!("Mod {i}"), ..Default::default() }).collect();
        t
    }

    #[test]
    fn os_numeros_cabem_na_linha() {
        assert_eq!(compacto(999), "999");
        assert_eq!(compacto(1_500), "1,5 mil");
        assert_eq!(compacto(247_362), "247 mil");
        assert_eq!(compacto(20_189_372), "20,1 mi");
        assert_eq!(compacto(120_000_000), "120 mi");
        assert_eq!(data("2026-10-26"), "26/10/2026");
    }

    #[test]
    fn chegar_perto_do_fim_pede_a_pagina_seguinte_uma_vez() {
        let mut t = tela(PAGINA, 100);
        let desce = Entrada { pagina_abaixo: true, ..Default::default() };
        for _ in 0..3 { t.entrada(desce, || None); }
        assert!(t.pedidos.is_empty(), "longe do fim, nada");
        for _ in 0..3 { t.entrada(desce, || None); }
        assert_eq!(t.pedidos, vec![Pedido::Listar { busca: String::new(), ordem: Ordem::Endossos, de: PAGINA }]);
        // A lista toda já veio: não pede mais.
        let mut t = tela(12, 12);
        for _ in 0..5 { t.entrada(desce, || None); }
        assert!(t.pedidos.is_empty());
        assert_eq!(t.sel, 11);
    }

    #[test]
    fn instalar_remover_e_a_conta() {
        let mut t = tela(3, 3);
        let a = Entrada { accept: true, ..Default::default() };
        t.entrada(a, || None);
        assert_eq!(t.pedidos, vec![Pedido::Instalar(1)]);
        // Instalado: o primeiro A só arma; andar desarma; dois seguidos removem.
        t.pedidos.clear();
        t.r.instalados.insert(1, Default::default());
        t.entrada(a, || None);
        assert!(t.pedidos.is_empty() && t.remover == Some(1));
        t.entrada(Entrada { down: 1, ..Default::default() }, || None);
        assert_eq!(t.remover, None);
        t.entrada(Entrada { up: 1, ..Default::default() }, || None);
        t.entrada(a, || None);
        t.entrada(a, || None);
        assert_eq!(t.pedidos, vec![Pedido::Remover(1)]);
        // Sem conta: o A explica, não pede nada.
        t.pedidos.clear();
        t.r.tem_chave = false;
        t.entrada(Entrada { down: 1, ..Default::default() }, || None);
        t.entrada(a, || None);
        assert!(t.pedidos.is_empty() && t.aviso.contains("aperte X"));
        // X com a chave copiada liga; sem nada que pareça chave, abre o teclado.
        let chave = "a".repeat(64);
        assert_eq!(t.entrada(Entrada { x: true, ..Default::default() }, || Some(format!(" {chave}\n"))), None);
        assert_eq!(t.pedidos, vec![Pedido::Chave(chave)]);
        assert_eq!(t.entrada(Entrada { x: true, ..Default::default() }, || Some("https://exemplo.com".into())), Some(crate::layout::Typing::NexusChave));
    }

    #[test]
    fn a_pergunta_da_instalacao_se_responde_pelo_controle() {
        use crate::nexus::{GrupoP, OpcaoP};
        let op = |nome: &str, marcada: bool, travada: bool| OpcaoP { nome: nome.into(), marcada, travada, ..Default::default() };
        let mut r = tela(3, 3).r;
        r.pergunta = Some(Pergunta {
            n: 7,
            titulo: "Mod".into(),
            sub: "Passo 1 de 1".into(),
            grupos: vec![
                GrupoP { nome: "Resolução".into(), tipo: Escolha::Uma, opcoes: vec![op("2K", false, false), op("4K", true, false)] },
                GrupoP { nome: "Extras".into(), tipo: Escolha::AoMenosUma, opcoes: vec![op("Base", true, true), op("Patch", false, false)] },
            ],
        });
        let mut t = Tela::default();
        t.receber(r.clone());
        assert_eq!((t.marcas.clone(), t.foco), (vec![vec![false, true], vec![true, false]], 0));
        let a = Entrada { accept: true, ..Default::default() };
        let desce = Entrada { down: 1, ..Default::default() };
        // Só uma cabe: marcar o 2K desmarca o 4K. A travada não muda.
        t.entrada(a, || None);
        assert_eq!(t.marcas[0], vec![true, false]);
        t.entrada(desce, || None);
        t.entrada(desce, || None);
        t.entrada(a, || None);
        assert_eq!(t.marcas[1], vec![true, false]);
        assert!(t.pedidos.is_empty() && t.aviso.contains("obrigatória"));
        t.entrada(desce, || None);
        t.entrada(a, || None);
        assert_eq!(t.marcas[1], vec![true, true]);
        // O botão do fim responde, e a folha some mesmo que o retrato velho volte.
        t.entrada(desce, || None);
        t.entrada(a, || None);
        assert_eq!(t.pedidos, vec![Pedido::Responder(7, Some(vec![vec![true, false], vec![true, true]]))]);
        t.receber(r.clone());
        assert!(t.pergunta().is_none());
        // B cancela a instalação, sem sair da tela.
        let mut t = Tela::default();
        t.receber(r);
        t.entrada(Entrada { back: true, ..Default::default() }, || None);
        assert_eq!(t.pedidos, vec![Pedido::Responder(7, None)]);
    }

    /// O serviço ainda respondia do jogo anterior: a lista dele não entra na tela deste.
    #[test]
    fn a_lista_do_jogo_anterior_nao_entra_na_tela_deste() {
        let mut t = Tela::default();
        t.abrir("steam://a", "Jogo A");
        let mut a = tela(3, 3).r;
        a.alvo = "steam://a".into();
        t.receber(a.clone());
        assert_eq!(t.r.mods.len(), 3);
        t.abrir("steam://b", "Jogo B");
        a.andamento = Some(crate::nexus::Andamento { id: 9, ..Default::default() });
        t.receber(a);
        assert!(t.r.mods.is_empty() && t.r.dominio.is_empty() && t.r.jogo == "Jogo B" && t.r.procurando);
        assert!(t.r.andamento.is_some(), "a instalação em curso continua à vista");
        // O A não instala nada; com uma instalação em curso, dois apertos a cancelam.
        let aperta = Entrada { accept: true, ..Default::default() };
        t.entrada(aperta, || None);
        assert!(t.pedidos.is_empty() && t.cancelar);
        t.entrada(Entrada { down: 1, ..Default::default() }, || None);
        assert!(!t.cancelar, "andar desarma");
        t.entrada(aperta, || None);
        t.entrada(aperta, || None);
        assert_eq!(t.pedidos, vec![Pedido::Cancelar]);
    }

    #[test]
    fn a_pagina_seguinte_espera_a_lista_da_ordem_que_vale() {
        let mut t = tela(PAGINA, 100);
        t.entrada(Entrada { ordem_depois: true, ..Default::default() }, || None);
        t.pedidos.clear();
        // Ainda é a lista da ordem anterior: descer nela não pede a página da nova.
        let desce = Entrada { pagina_abaixo: true, ..Default::default() };
        for _ in 0..6 { t.entrada(desce, || None); }
        assert!(t.pedidos.is_empty());
        t.r.lista_de.1 = Ordem::Downloads;
        t.entrada(desce, || None);
        assert_eq!(t.pedidos.len(), 1);
        // O site não tem mais nada, apesar do total: para de pedir.
        let mut t = tela(12, 13);
        t.r.acabou = true;
        for _ in 0..5 { t.entrada(desce, || None); }
        assert!(t.pedidos.is_empty());
    }

    #[test]
    fn a_versao_nova_e_a_da_pagina_e_nao_a_do_arquivo() {
        let m = |v: &str| Mod { versao: v.into(), ..Default::default() };
        let i = |versao: &str, pagina: &str| crate::nexus::Instalado { versao: versao.into(), pagina: pagina.into(), ..Default::default() };
        assert!(!tem_versao_nova(&i("1.0", ""), &m("v1.0.0")));
        assert!(!tem_versao_nova(&i("3", "2.5"), &m("2.5")), "o arquivo diz outra coisa, a página não mudou");
        assert!(tem_versao_nova(&i("3", "2.5"), &m("2.6")));
        assert!(tem_versao_nova(&i("1.0", ""), &m("1.1")));
        assert!(!tem_versao_nova(&i("1.0", "1.0"), &m("")));
    }

    #[test]
    fn a_galeria_que_veio_vazia_se_pede_de_novo() {
        let mut t = tela(1, 1);
        t.r.fotos.insert(1, Vec::new());
        t.entrada(Entrada { right: 1, ..Default::default() }, || None);
        assert_eq!(std::mem::take(&mut t.pedidos), vec![Pedido::Fotos(1)]);
        // Menos a de mod 18+ sem login: ali o que falta é entrar no site.
        t.r.mods[0].adulto = true;
        t.entrada(Entrada { right: 1, ..Default::default() }, || None);
        assert!(t.pedidos.is_empty() && t.aviso.contains("MENU"));
    }

    #[test]
    fn os_lados_passam_as_fotos_do_mod() {
        let mut t = tela(3, 3);
        let direita = Entrada { right: 1, ..Default::default() };
        // A primeira vez pede a galeria; apertar de novo enquanto ela vem não pede outra.
        t.entrada(direita, || None);
        assert_eq!(std::mem::take(&mut t.pedidos), vec![Pedido::Fotos(1)]);
        let mut r = t.r.clone();
        r.fotos_buscando.insert(1);
        t.receber(r.clone());
        t.entrada(direita, || None);
        assert!(t.pedidos.is_empty());
        // Chegou: já mostra a segunda (o aperto que pediu vale).
        r.fotos_buscando.clear();
        r.fotos.insert(1, vec!["a".into(), "b".into(), "c".into()]);
        t.receber(r);
        let m = t.r.mods[0].clone();
        assert_eq!(t.foto_atual(&m), 1);
        t.entrada(direita, || None);
        t.entrada(direita, || None);
        assert_eq!(t.foto_atual(&m), 0, "da ultima volta para a primeira");
        t.entrada(Entrada { left: 1, ..Default::default() }, || None);
        assert_eq!(t.foto_atual(&m), 2);
        assert!(t.capas_perto().contains(&"c".to_string()));
        // Outro mod começa na capa dele.
        t.entrada(Entrada { down: 1, ..Default::default() }, || None);
        assert_eq!(t.foto_atual(&t.r.mods[1].clone()), 0);
    }

    #[test]
    fn a_ordem_e_a_busca_recomecam_a_lista() {
        let mut t = tela(30, 90);
        t.sel = 7;
        t.entrada(Entrada { ordem_depois: true, ..Default::default() }, || None);
        assert_eq!((t.sel, t.pedidos.pop()), (0, Some(Pedido::Listar { busca: String::new(), ordem: Ordem::Downloads, de: 0 })));
        t.rascunho = " reshade ".into();
        t.buscar();
        assert_eq!(t.pedidos.pop(), Some(Pedido::Listar { busca: "reshade".into(), ordem: Ordem::Downloads, de: 0 }));
        // B limpa a busca antes de sair.
        t.entrada(Entrada { back: true, ..Default::default() }, || None);
        assert_eq!(t.pedidos.pop(), Some(Pedido::Listar { busca: String::new(), ordem: Ordem::Downloads, de: 0 }));
        t.entrada(Entrada { back: true, ..Default::default() }, || None);
        assert_eq!(t.pedidos.pop(), Some(Pedido::Sair));
    }
}

/// Por que a galeria não veio. A de mod 18+ o site do Nexus só mostra a quem está logado
/// nele com conteúdo adulto ligado; nas outras, falta um navegador ou o site recusou.
fn sem_fotos(adulto: bool, logado: bool) -> &'static str {
    if adulto && !logado {
        "As fotos de mod 18+ o Nexus só mostra a quem está logado no site. Aperte MENU para entrar."
    } else if adulto {
        "O Nexus não mostrou as fotos 18+: ligue \"conteúdo adulto\" nas configurações da sua conta no site."
    } else {
        "Não consegui ler as fotos deste mod (precisa do Chrome ou do Edge instalado)."
    }
}
