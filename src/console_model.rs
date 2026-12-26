//! Controller-only console navigation. No Win32 calls, I/O or rendering here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Home,
    Quick,
    Power,
    Performance,
    /// As ventoinhas: a bomba e os fans (linha 0 e 1).
    Fans,
    /// Os ajustes do DLSS 5 do jogo aberto (ver `dlss5.rs`): uma linha para cada um.
    Dlss5,
    /// Os jogos guardados no SSD (ver `retomar.rs`): o A volta para um, o X fecha. `confirm_yes`
    /// é o "Fechar?" armado na linha em foco.
    Guardados,
    Confirm(PowerAction),
    /// As conquistas do jogo aberto, por cima dele.
    Achievements,
    /// A troca de aplicativo: o botão Xbox/PS segurado, como no modo Xbox do Windows.
    /// Fileira 0: os cartões (o da Tungsten primeiro, depois as janelas abertas, da
    /// mais recente para a mais antiga). Fileira 1: a barra de baixo (Tungsten, área de
    /// trabalho, gerenciador de tarefas e apps; ver `BARRA_DA_TROCA`). Na fileira 1,
    /// `pick` guarda o cartão de onde a pessoa desceu.
    Switcher,
    /// O gerenciador de tarefas, aberto pela barra da troca: os programas e encerrar.
    /// `confirm_yes` é o "Encerrar?" armado na linha em foco.
    Tarefas,
    /// Os apps do Menu Iniciar, numa lista: o A abre.
    Apps,
}

/// Os botões da barra de baixo da troca de aplicativo, na ordem da tela.
pub const BARRA_DA_TROCA: [&str; 4] = ["Matrix", "Área de trabalho", "Gerenciador de tarefas", "Apps"];
/// Onde cada página aberta pela barra fica nela (o B volta para o botão de onde saiu).
pub const NA_BARRA_TAREFAS: usize = 2;
pub const NA_BARRA_APPS: usize = 3;
/// Quantas linhas o direcional para os lados pula nas listas do PC.
pub const PULO_DA_LISTA: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerAction {
    Shutdown,
    Restart,
    Exit,
    CloseGame,
    /// Esconde a Tungsten; o botão Xbox/PS a traz de volta.
    Hide,
    /// O modo de repouso (o "Suspender" do Windows). Não fecha nada: sem confirmação.
    Repouso,
}
/// O que os painéis do centro de controle do tema PS5ish pedem ao PC (ver `guia_pc.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoGuia {
    /// Usar a saída de som desta linha da lista.
    Saida(usize),
    MicMudo,
    MicNivel(i8),
    /// A música que toca no PC: 0 toca ou pausa, 1 a próxima, -1 a anterior.
    Musica(i8),
    /// Abrir a última captura.
    Foto,
    /// A ordem da barra mudou: gravar.
    Gravar,
}
impl PowerAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shutdown => "Desligar console",
            Self::Restart => "Reiniciar console",
            Self::Exit => "Encerrar Matrix",
            Self::CloseGame => "Fechar jogo",
            Self::Hide => "Minimizar Matrix",
            Self::Repouso => "Modo de repouso",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Library,
    Catalogue,
    /// A Biblioteca já na aba do Xbox: os jogos da conta e do Game Pass.
    GamePass,
    Downloads,
    Settings,
    Apps,
    /// Os amigos do Xbox e o chat.
    Friends,
    /// O painel do perfil: todos os jogos e conquistas (a foto no topo).
    Profile,
    Resume,
    Game(usize),
    /// Abrir o jogo sem passar pela ficha (o botão Jogar do tema PS5ish).
    Jogar(usize),
    /// Idem, pelo índice na biblioteca: os grupos do tema Xbox não são a prateleira.
    Abrir { jogo: u32, jogar: bool },
    /// No PS5ish: tocar ou parar o trailer de fundo, e o som dele.
    VideoTocar,
    VideoSom,
    /// A Biblioteca, já com o teclado da busca.
    Buscar,
    /// Início: passar para a capa ao lado, com a arte na tela inteira (-1 ou 1).
    Capa(i8),
    /// Início: trocar a lista da prateleira (-1 ou 1).
    Prateleira(i8),
    Volume(i8),
    Mute,
    Screenshot,
    Record,
    /// Voltar ao jogo e abrir o menu do ReShade dele.
    Overlay,
    Power(PowerAction),
    Previous,
    /// Liga ou desliga o EasyFPS (página de desempenho).
    EasyFps,
    /// Ventoinhas: muda o % de uma linha (0 = bomba, 1 = fans) pelos lados.
    FanAdjust { row: u8, delta: i8 },
    /// Ventoinhas: o A de uma linha, entre o automático da BIOS e um % fixo.
    FanToggle(u8),
    /// DLSS 5: os lados numa linha, e o A nela.
    Dlss5Mudar { linha: u8, delta: i8 },
    Dlss5Acionar(u8),
    /// Quick resume: o A na linha (guardar o jogo aberto, ou voltar para um guardado), e fechar o
    /// guardado dela, já confirmado.
    Guardado(u8),
    FecharGuardado(u8),
    /// Abriu a página de conquistas: carregar as do jogo aberto.
    Achievements,
    /// Troca de aplicativo: ir para o cartão. 0 é a própria Tungsten; `n` é a janela
    /// `n - 1` da lista.
    Switch(usize),
    /// Troca de aplicativo: pedir para fechar a janela do cartão (nunca o 0).
    CloseWindow(usize),
    /// Troca de aplicativo: a área de trabalho do Windows (a Tungsten se esconde).
    Desktop,
    /// Abriu o gerenciador de tarefas: ler os programas.
    Tarefas,
    /// Abriu a lista de apps: ler o Menu Iniciar.
    ListaDeApps,
    /// Gerenciador de tarefas: encerrar o programa da linha (já confirmado).
    Encerrar(usize),
    /// Lista de apps: abrir o app da linha.
    AbrirApp(usize),
    /// O B de uma das páginas da barra: de volta à troca (a lista de janelas é lida de novo).
    VoltarATroca,
    /// Um pedido dos painéis do centro de controle (tema PS5ish).
    Guia(DoGuia),
}
/// As opções do menu rápido, na ordem da tela. EasyFPS e Social sobem para
/// logo depois do som: com sete linhas à vista, no fim da lista eles ficavam
/// escondidos atrás da rolagem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickItem {
    Resume,
    /// O menu do ReShade dentro do jogo (RenoDX, DLSS), pelo controle.
    Overlay,
    /// O submenu do DLSS 5 do jogo aberto.
    Dlss5,
    /// Os jogos guardados no SSD.
    Guardados,
    Home,
    Volume,
    Mute,
    EasyFps,
    Fans,
    Social,
    /// As conquistas do jogo aberto.
    Achievements,
    Settings,
    CloseGame,
    Power,
    Screenshot,
    Record,
}
pub const QUICK_ITEMS: [QuickItem; 16] = [
    QuickItem::Resume,
    QuickItem::Home,
    QuickItem::Volume,
    QuickItem::Mute,
    QuickItem::EasyFps,
    QuickItem::Fans,
    QuickItem::Social,
    // Depois dos sete de sempre (o som abre no volume, o EasyFPS e o Social ficam à vista).
    QuickItem::Achievements,
    QuickItem::Guardados,
    QuickItem::Dlss5,
    QuickItem::Overlay,
    QuickItem::Settings,
    QuickItem::CloseGame,
    QuickItem::Power,
    QuickItem::Screenshot,
    QuickItem::Record,
];
/// A posição de uma opção no menu rápido.
pub fn quick_index(item: QuickItem) -> usize {
    QUICK_ITEMS.iter().position(|i| *i == item).unwrap_or(0)
}
/// O passo das ventoinhas nos lados do direcional, em % (o `vitrine_shell` também usa
/// este arquivo, sem o módulo das ventoinhas).
pub const FAN_STEP: i32 = 5;
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    pub accept: bool,
    pub back: bool,
    /// LB e RB: na página inicial, andam pelas abas do menu do alto.
    pub tab_prev: bool,
    pub tab_next: bool,
    /// X no Xbox, quadrado no PlayStation: na troca de aplicativo, fecha a janela.
    pub alternate: bool,
    /// Y no Xbox, triângulo no PlayStation: no guia do Xbox 360, o Início.
    pub y: bool,
    /// LT e RT: no Início, trocam a lista da prateleira.
    pub filter_prev: bool,
    pub filter_next: bool,
    /// LT e RT segurados: quantas páginas a mais.
    pub pagina_cima: u32,
    pub pagina_baixo: u32,
    /// Quantas janelas a troca de aplicativo tem, sem contar a da Tungsten.
    pub windows: usize,
    /// As duas respostas da confirmação uma embaixo da outra (Xbox 360 Metro).
    pub respostas_em_lista: bool,
    /// Quantas linhas a lista da página tem (gerenciador de tarefas, apps, DLSS 5).
    pub linhas: usize,
    /// O jogo aberto tem DLSS 5: o menu rápido abre o submenu dele.
    pub dlss5: bool,
    /// O quick resume está ligado, ou há jogo guardado: o menu rápido abre a lista deles.
    pub guardados: bool,
}
#[derive(Clone, Debug, Default)]
pub struct State {
    pub page: Page,
    pub row: usize,
    pub selected: usize,
    /// A capa da prateleira que ficou em destaque ao sair dela: o destaque da Home
    /// continua nela, e o A do destaque abre esse jogo.
    pub pick: usize,
    pub confirm_yes: bool,
    pub busy: bool,
    pub message: String,
    /// A energia foi aberta pelo ícone do Início, e não pelo menu rápido: o B volta lá.
    pub energia_do_inicio: bool,
    /// A página (uma confirmação de energia, o EasyFPS) foi aberta direto por um cartão do
    /// Início, sem lista no meio (o Menu do Xbox 360): o B e o "não" voltam ao Início. Toda
    /// outra abertura (`open`) a desfaz.
    pub direto_do_inicio: bool,
    /// Início com a arte do jogo na tela inteira (LB e RB).
    pub cheia: bool,
}
impl State {
    pub fn open(&mut self, page: Page) {
        self.page = page;
        self.row = 0;
        self.selected = 0;
        self.pick = 0;
        self.cheia = false;
        self.confirm_yes = false;
        self.busy = false;
        self.message.clear();
        self.direto_do_inicio = false;
    }
    /// A lista da troca de aplicativo mudou (uma janela fechou, a lista foi lida de
    /// novo): o foco fica dentro dela já, sem esperar o próximo botão. Sem isso, fechar o
    /// último cartão deixava o carrossel indo para um lugar vazio.
    pub fn janelas_mudaram(&mut self, windows: usize) {
        if self.page != Page::Switcher {
            return;
        }
        if self.row == 0 {
            self.selected = self.selected.min(windows);
        } else {
            self.pick = self.pick.min(windows);
        }
    }
    /// O "não" (ou o B) de uma confirmação: de volta à lista dela, na mesma linha.
    fn sair_da_confirmacao(&mut self, action: PowerAction) {
        if self.direto_do_inicio {
            self.open(Page::Home);
        } else if action == PowerAction::CloseGame {
            self.open(Page::Quick);
            self.selected = quick_index(QuickItem::CloseGame);
        } else {
            self.open(Page::Power);
            self.selected = match action {
                PowerAction::Restart => 1,
                PowerAction::Exit => 2,
                _ => 0,
            };
        }
    }
    pub fn step(&mut self, input: Input, games: usize, playing: bool) -> Action {
        use Action::*;
        /* OCUPADO NÃO PRENDE: o pedido (fechar o jogo, desligar) segue sozinho, mas se a
         * resposta nunca vier (o jogo travado, o Windows calado) o B ainda sai. Antes o
         * menu engolia todo botão até a resposta, e a pessoa ficava presa na confirmação. */
        if self.busy {
            if !input.back {
                return None;
            }
            self.busy = false;
        }
        if input.back {
            if self.direto_do_inicio && self.page != Page::Home {
                self.open(Page::Home);
                return None;
            }
            match self.page {
                Page::Home => {
                    self.cheia = false;
                    return None;
                }
                Page::Quick => return if playing { Resume } else { Previous },
                /* O B VOLTA PARA ONDE A PESSOA VEIO, com o item de onde ela saiu em foco.
                 * A energia aberta pelo Início caía no menu rápido, e mais um B levava à
                 * Biblioteca: o Início ficava a três apertos de distância. */
                Page::Power if self.energia_do_inicio => {
                    self.open(Page::Home);
                    self.selected = 6;
                }
                Page::Power => {
                    self.open(Page::Quick);
                    self.selected = quick_index(QuickItem::Power);
                }
                Page::Performance => {
                    self.open(Page::Quick);
                    self.selected = quick_index(QuickItem::EasyFps);
                }
                Page::Fans => {
                    self.open(Page::Quick);
                    self.selected = quick_index(QuickItem::Fans);
                }
                Page::Dlss5 => {
                    self.open(Page::Quick);
                    self.selected = quick_index(QuickItem::Dlss5);
                }
                // Com o "Fechar?" armado, o B só desarma.
                Page::Guardados if self.confirm_yes => self.confirm_yes = false,
                Page::Guardados => {
                    self.open(Page::Quick);
                    self.selected = quick_index(QuickItem::Guardados);
                }
                Page::Achievements => {
                    self.open(Page::Quick);
                    self.selected = quick_index(QuickItem::Achievements);
                }
                Page::Confirm(action) => self.sair_da_confirmacao(action),
                // O B fecha a troca e volta para o que estava na frente, como no Xbox.
                Page::Switcher => return if playing { Resume } else { Previous },
                // Com o "Encerrar?" armado, o B só desarma.
                Page::Tarefas if self.confirm_yes => self.confirm_yes = false,
                Page::Tarefas | Page::Apps => {
                    let botao = if self.page == Page::Tarefas { NA_BARRA_TAREFAS } else { NA_BARRA_APPS };
                    self.open(Page::Switcher);
                    self.row = 1;
                    self.selected = botao;
                    return VoltarATroca;
                }
            }
            return None;
        }
        match self.page {
            Page::Home => {
                /* LB E RB PASSAM DE JOGO EM JOGO, com a arte na tela inteira; LT e RT trocam
                 * a lista da prateleira. Quem tem a biblioteca (e sabe o que vem depois da
                 * última capa) é o laço. */
                let lado = input.tab_next as i8 - input.tab_prev as i8;
                if lado != 0 {
                    return Capa(lado);
                }
                let lista = input.filter_next as i8 - input.filter_prev as i8;
                if lista != 0 {
                    return Prateleira(lista);
                }
                if self.cheia {
                    // Para cima ou para baixo, a Home volta; para os lados, a próxima capa.
                    let lado = (input.right > 0) as i8 - (input.left > 0) as i8;
                    if input.up > 0 || input.down > 0 {
                        self.cheia = false;
                    } else if input.accept && self.selected < games {
                        return Game(self.selected);
                    } else if lado != 0 {
                        return Capa(lado);
                    }
                    return None;
                }
                let previous = self.row;
                self.row = (self.row.saturating_add(input.down as usize))
                    .min(if games > 0 { 2 } else { 1 })
                    .saturating_sub(input.up as usize);
                if self.row != previous {
                    if previous == 2 {
                        self.pick = self.selected;
                    }
                    self.selected = if self.row == 2 { self.pick.min(games.saturating_sub(1)) } else { 0 };
                }
                let count = match self.row {
                    0 => 8,
                    1 => 1,
                    _ => games,
                };
                self.selected = (self.selected.saturating_add(input.right as usize))
                    .min(count.saturating_sub(1))
                    .saturating_sub(input.left as usize);
                if input.accept && self.row == 0 && self.selected == 6 {
                    self.open(Page::Power);
                    self.energia_do_inicio = true;
                    return None;
                }
                if input.accept {
                    return match self.row {
                        0 => [Library, Catalogue, Downloads, Apps, Friends, Settings, None, Profile][self.selected],
                        1 => {
                            if playing {
                                Resume
                            } else if games > 0 {
                                Game(self.pick.min(games - 1))
                            } else {
                                Library
                            }
                        }
                        _ => Game(self.selected),
                    };
                }
            }
            Page::Quick => {
                self.selected = (self.selected.saturating_add(input.down as usize))
                    .min(QUICK_ITEMS.len() - 1)
                    .saturating_sub(input.up as usize);
                let item = QUICK_ITEMS[self.selected];
                if item == QuickItem::Volume {
                    let delta = (input.right.min(20) as i32 - input.left.min(20) as i32) * 5;
                    if delta != 0 {
                        return Volume(delta.clamp(-100, 100) as i8);
                    }
                }
                if input.accept {
                    match item {
                        QuickItem::Resume => return if playing { Resume } else { None },
                        QuickItem::Home => self.open(Page::Home),
                        QuickItem::Volume | QuickItem::Mute => return Mute,
                        QuickItem::Settings => return Settings,
                        QuickItem::CloseGame => {
                            if playing {
                                self.open(Page::Confirm(PowerAction::CloseGame));
                            }
                        }
                        QuickItem::Power => {
                            self.open(Page::Power);
                            self.energia_do_inicio = false;
                        }
                        QuickItem::Overlay if playing => return Overlay,
                        QuickItem::Dlss5 if playing && input.dlss5 => self.open(Page::Dlss5),
                        QuickItem::Guardados if input.guardados => self.open(Page::Guardados),
                        QuickItem::Achievements if playing => {
                            self.open(Page::Achievements);
                            return Achievements;
                        }
                        QuickItem::Screenshot if playing => return Screenshot,
                        QuickItem::Record if playing => return Record,
                        QuickItem::EasyFps => self.open(Page::Performance),
                        QuickItem::Fans => self.open(Page::Fans),
                        QuickItem::Social => return Friends,
                        _ => {}
                    }
                }
            }
            Page::Performance => {
                if input.accept { return EasyFps; }
            },
            // A rolagem da lista mora no laço principal (depende de quantas cabem na tela).
            Page::Achievements => {}
            Page::Fans => {
                self.selected = (self.selected.saturating_add(input.down as usize)).min(1).saturating_sub(input.up as usize);
                let row = self.selected as u8;
                let delta = (input.right.min(20) as i32 - input.left.min(20) as i32) * FAN_STEP;
                if delta != 0 {
                    return FanAdjust { row, delta: delta.clamp(-100, 100) as i8 };
                }
                if input.accept { return FanToggle(row); }
            }
            Page::Dlss5 => {
                self.selected = self.selected.saturating_add(input.down as usize).saturating_sub(input.up as usize).min(input.linhas.saturating_sub(1));
                if input.linhas == 0 { return None; }
                let linha = self.selected as u8;
                let delta = input.right.min(20) as i8 - input.left.min(20) as i8;
                if delta != 0 { return Dlss5Mudar { linha, delta }; }
                if input.accept { return Dlss5Acionar(linha); }
            }
            Page::Guardados => {
                let antes = self.selected;
                self.selected = self.selected.saturating_add(input.down as usize).saturating_sub(input.up as usize).min(input.linhas.saturating_sub(1));
                // Andou: o "Fechar?" era da outra linha.
                if self.selected != antes { self.confirm_yes = false; }
                if input.linhas == 0 { return None; }
                let linha = self.selected as u8;
                if input.accept { return if std::mem::take(&mut self.confirm_yes) { FecharGuardado(linha) } else { Guardado(linha) }; }
                if input.alternate { self.confirm_yes = true; }
            }
            Page::Power => {
                self.selected = (self.selected.saturating_add(input.down as usize))
                    .min(3)
                    .saturating_sub(input.up as usize);
                // Minimizar não perde nada: sem confirmação.
                if input.accept && self.selected == 3 {
                    return Power(PowerAction::Hide);
                }
                if input.accept {
                    self.open(Page::Confirm(
                        [
                            PowerAction::Shutdown,
                            PowerAction::Restart,
                            PowerAction::Exit,
                        ][self.selected],
                    ));
                }
            }
            Page::Switcher => {
                let cartoes = input.windows + 1;
                self.janelas_mudaram(input.windows);
                if self.row == 1 && input.up > 0 {
                    self.row = 0;
                    self.selected = self.pick;
                } else if self.row == 0 && input.down > 0 {
                    self.row = 1;
                    self.pick = self.selected;
                    self.selected = 0;
                }
                if self.row == 0 {
                    /* OS OMBROS DÃO A VOLTA NAS PONTAS, o direcional para nelas: é o que
                     * as abas fazem no Início. */
                    let passo = input.tab_next as i32 - input.tab_prev as i32;
                    if passo != 0 {
                        self.selected = (self.selected as i32 + passo).rem_euclid(cartoes as i32) as usize;
                    }
                    self.selected = (self.selected.saturating_add(input.right as usize))
                        .min(cartoes - 1)
                        .saturating_sub(input.left as usize);
                    if input.accept {
                        return Switch(self.selected);
                    }
                    if input.alternate && self.selected > 0 {
                        return CloseWindow(self.selected);
                    }
                } else {
                    let n = BARRA_DA_TROCA.len();
                    self.selected = (self.selected.saturating_add(input.right as usize)).min(n - 1).saturating_sub(input.left as usize);
                    // Os ombros dão a volta pela barra.
                    let passo = input.tab_next as i32 - input.tab_prev as i32;
                    if passo != 0 {
                        self.selected = (self.selected as i32 + passo).rem_euclid(n as i32) as usize;
                    }
                    if input.accept {
                        return match self.selected {
                            0 => Switch(0),
                            1 => Desktop,
                            NA_BARRA_TAREFAS => {
                                self.open(Page::Tarefas);
                                Tarefas
                            }
                            _ => {
                                self.open(Page::Apps);
                                ListaDeApps
                            }
                        };
                    }
                }
            }
            Page::Tarefas | Page::Apps => {
                let antes = self.selected;
                let ultimo = input.linhas.saturating_sub(1);
                self.selected = self.selected
                    .saturating_add(input.down as usize + input.right as usize * PULO_DA_LISTA)
                    .saturating_sub(input.up as usize + input.left as usize * PULO_DA_LISTA)
                    .min(ultimo);
                if self.page == Page::Tarefas {
                    // Andou: o "Encerrar?" era da outra linha.
                    if self.selected != antes {
                        self.confirm_yes = false;
                    }
                    if (input.accept || input.alternate) && input.linhas > 0 {
                        if self.confirm_yes {
                            self.confirm_yes = false;
                            return Encerrar(self.selected);
                        }
                        self.confirm_yes = true;
                    }
                } else if input.accept && input.linhas > 0 {
                    return AbrirApp(self.selected);
                }
            }
            Page::Confirm(action) => {
                // No Metro as duas respostas ficam uma embaixo da outra.
                let lista = input.respostas_em_lista;
                if input.left > 0 || lista && input.up > 0 {
                    self.confirm_yes = false;
                }
                if input.right > 0 || lista && input.down > 0 {
                    self.confirm_yes = true;
                }
                if input.accept {
                    if self.confirm_yes {
                        self.busy = true;
                        return Power(action);
                    } else {
                        self.sair_da_confirmacao(action);
                    }
                }
            }
        }
        if self.page == Page::Home && self.row == 0 && self.selected == 6 && input.accept {
            self.open(Page::Power);
            self.energia_do_inicio = true;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    /// O submenu do DLSS 5: só abre com o jogo tendo, os lados mudam a linha, o A a aciona, e o B
    /// volta para o item do menu.
    #[test]
    fn o_submenu_do_dlss5_se_usa_so_pelo_controle() {
        let mut s = State::default();
        s.open(Page::Quick);
        s.selected = quick_index(QuickItem::Dlss5);
        let a = Input { accept: true, ..Default::default() };
        assert_eq!((s.step(a, 0, true), s.page), (Action::None, Page::Quick));
        s.step(Input { dlss5: true, ..a }, 0, true);
        assert_eq!(s.page, Page::Dlss5);
        let i = Input { dlss5: true, linhas: 4, ..Default::default() };
        assert_eq!(s.step(Input { down: 9, ..i }, 0, true), Action::None);
        assert_eq!(s.selected, 3);
        assert_eq!(s.step(Input { left: 2, ..i }, 0, true), Action::Dlss5Mudar { linha: 3, delta: -2 });
        s.step(Input { up: 2, ..i }, 0, true);
        assert_eq!(s.step(Input { accept: true, ..i }, 0, true), Action::Dlss5Acionar(1));
        // Sem linhas (o jogo acabou de fechar), nada é pedido.
        assert_eq!(s.step(Input { accept: true, ..Default::default() }, 0, true), Action::None);
        s.step(Input { back: true, ..i }, 0, true);
        assert_eq!((s.page, s.selected), (Page::Quick, quick_index(QuickItem::Dlss5)));
    }

    /// O quick resume: o A volta para o jogo; fechar um guardado pede o X e depois o A.
    #[test]
    fn os_guardados_se_usam_so_pelo_controle_e_nenhum_fecha_sem_querer() {
        let mut s = State::default();
        s.open(Page::Quick);
        s.selected = quick_index(QuickItem::Guardados);
        let a = Input { accept: true, linhas: 3, ..Default::default() };
        s.step(a, 0, false);
        assert_eq!(s.page, Page::Quick, "desligado e sem guardados, não abre");
        s.step(Input { guardados: true, ..a }, 0, false);
        assert_eq!(s.page, Page::Guardados);
        let (x, b) = (Input { accept: false, alternate: true, ..a }, Input { accept: false, back: true, ..a });
        assert_eq!(s.step(Input { accept: false, down: 1, ..a }, 0, false), Action::None);
        assert_eq!(s.step(a, 0, false), Action::Guardado(1));
        assert_eq!((s.step(x, 0, false), s.confirm_yes), (Action::None, true));
        s.step(b, 0, false);
        assert_eq!((s.page, s.confirm_yes), (Page::Guardados, false), "o B só desarma");
        s.step(x, 0, false);
        s.step(Input { accept: false, down: 1, ..a }, 0, false);
        assert!(!s.confirm_yes, "mudar de linha desarma");
        s.step(x, 0, false);
        assert_eq!((s.step(a, 0, false), s.confirm_yes), (Action::FecharGuardado(2), false));
        s.step(b, 0, false);
        assert_eq!((s.page, s.selected), (Page::Quick, quick_index(QuickItem::Guardados)));
    }

    #[test]
    fn a_barra_da_troca_abre_o_gerenciador_e_os_apps_e_o_b_volta_no_botao() {
        use super::*;
        let mut s = State::default();
        s.open(Page::Switcher);
        let k = |i: Input| Input { windows: 2, ..i };
        s.step(k(Input { down: 1, ..Default::default() }), 0, false);
        assert_eq!((s.row, s.selected), (1, 0));
        // Os quatro botões; RB dá a volta.
        s.step(k(Input { right: 9, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 3);
        s.step(k(Input { tab_next: true, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 0);
        s.step(k(Input { tab_prev: true, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 3);
        assert_eq!(s.step(k(Input { accept: true, ..Default::default() }), 0, false), Action::ListaDeApps);
        assert_eq!(s.page, Page::Apps);
        // Na lista: desce, pula oito, para no fim; o A abre a linha.
        let l = |i: Input| Input { linhas: 20, ..i };
        s.step(l(Input { down: 2, ..Default::default() }), 0, false);
        s.step(l(Input { right: 1, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 10);
        s.step(l(Input { down: 99, ..Default::default() }), 0, false);
        assert_eq!(s.step(l(Input { accept: true, ..Default::default() }), 0, false), Action::AbrirApp(19));
        // O B volta para a troca, no botão Apps.
        assert_eq!(s.step(l(Input { back: true, ..Default::default() }), 0, false), Action::VoltarATroca);
        assert_eq!((s.page, s.row, s.selected), (Page::Switcher, 1, NA_BARRA_APPS));
        s.step(k(Input { left: 1, ..Default::default() }), 0, false);
        assert_eq!(s.step(k(Input { accept: true, ..Default::default() }), 0, false), Action::Tarefas);
        assert_eq!(s.page, Page::Tarefas);
    }

    #[test]
    fn encerrar_pede_confirmacao_e_andar_desarma() {
        use super::*;
        let mut s = State::default();
        s.open(Page::Tarefas);
        let l = |i: Input| Input { linhas: 5, ..i };
        // O primeiro A arma; o segundo encerra.
        assert_eq!(s.step(l(Input { accept: true, ..Default::default() }), 0, false), Action::None);
        assert!(s.confirm_yes);
        // Andou: desarmou, e o A seguinte só arma de novo.
        s.step(l(Input { down: 1, ..Default::default() }), 0, false);
        assert!(!s.confirm_yes);
        s.step(l(Input { alternate: true, ..Default::default() }), 0, false);
        // O B desarma sem sair.
        assert_eq!(s.step(l(Input { back: true, ..Default::default() }), 0, false), Action::None);
        assert_eq!((s.page, s.confirm_yes), (Page::Tarefas, false));
        s.step(l(Input { accept: true, ..Default::default() }), 0, false);
        assert_eq!(s.step(l(Input { accept: true, ..Default::default() }), 0, false), Action::Encerrar(1));
        // Lista vazia: nada arma.
        let mut v = State::default();
        v.open(Page::Tarefas);
        v.step(Input { accept: true, ..Default::default() }, 0, false);
        assert!(!v.confirm_yes);
        // O B sem nada armado volta à troca, no botão do gerenciador.
        assert_eq!(v.step(Input { back: true, ..Default::default() }, 0, false), Action::VoltarATroca);
        assert_eq!((v.page, v.row, v.selected), (Page::Switcher, 1, NA_BARRA_TAREFAS));
    }
    #[test]
    fn b_da_energia_volta_para_onde_abriu() {
        let mut s = State::default();
        // Pelo ícone do Início: Desligar, confirmação, B, B → o Início, no ícone.
        s.step(Input { right: 6, ..Default::default() }, 3, false);
        s.step(Input { accept: true, ..Default::default() }, 3, false);
        assert_eq!(s.page, Page::Power);
        s.step(Input { accept: true, ..Default::default() }, 3, false);
        assert_eq!(s.page, Page::Confirm(PowerAction::Shutdown));
        s.step(Input { back: true, ..Default::default() }, 3, false);
        assert_eq!(s.page, Page::Power);
        s.step(Input { back: true, ..Default::default() }, 3, false);
        assert_eq!((s.page, s.row, s.selected), (Page::Home, 0, 6));
        // Pelo menu rápido: volta ao menu rápido, na linha da energia.
        s.open(Page::Quick);
        s.selected = quick_index(QuickItem::Power);
        s.step(Input { accept: true, ..Default::default() }, 3, false);
        assert_eq!(s.page, Page::Power);
        s.step(Input { back: true, ..Default::default() }, 3, false);
        assert_eq!((s.page, s.selected), (Page::Quick, quick_index(QuickItem::Power)));
    }

    #[test]
    fn b_sai_da_confirmacao_mesmo_esperando_resposta() {
        let mut s = State::default();
        s.open(Page::Confirm(PowerAction::CloseGame));
        s.confirm_yes = true;
        assert_eq!(s.step(Input { accept: true, ..Default::default() }, 3, true), Action::Power(PowerAction::CloseGame));
        assert!(s.busy);
        assert_eq!(s.step(Input { accept: true, ..Default::default() }, 3, true), Action::None, "não pede duas vezes");
        s.step(Input { back: true, ..Default::default() }, 3, true);
        assert!(!s.busy);
        assert_eq!(s.page, Page::Quick, "o B saiu da confirmação");
    }

    use super::*;
    #[test]
    fn troca_de_aplicativo_anda_escolhe_e_fecha() {
        let mut s = State::default();
        s.open(Page::Switcher);
        let k = |i: Input| Input { windows: 3, ..i };
        // O cartão da Tungsten é o primeiro, e ele não fecha.
        assert_eq!(s.step(k(Input { alternate: true, ..Default::default() }), 0, false), Action::None);
        s.step(k(Input { right: 2, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 2);
        assert_eq!(s.step(k(Input { alternate: true, ..Default::default() }), 0, false), Action::CloseWindow(2));
        // O direcional para na ponta; o RB dá a volta.
        s.step(k(Input { right: 9, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 3);
        s.step(k(Input { tab_next: true, ..Default::default() }), 0, false);
        assert_eq!(s.selected, 0);
        s.step(k(Input { tab_prev: true, ..Default::default() }), 0, false);
        assert_eq!(s.step(k(Input { accept: true, ..Default::default() }), 0, false), Action::Switch(3));
        // Desce para a barra, escolhe a área de trabalho, sobe de volta no mesmo cartão.
        s.step(k(Input { down: 1, ..Default::default() }), 0, false);
        assert_eq!((s.row, s.selected, s.pick), (1, 0, 3));
        assert_eq!(s.step(k(Input { accept: true, ..Default::default() }), 0, false), Action::Switch(0));
        s.step(k(Input { right: 1, ..Default::default() }), 0, false);
        assert_eq!(s.step(k(Input { accept: true, ..Default::default() }), 0, false), Action::Desktop);
        s.step(k(Input { up: 1, ..Default::default() }), 0, false);
        assert_eq!((s.row, s.selected), (0, 3));
        // A janela focada fechou: o foco vai para a última que sobrou.
        s.step(Input { windows: 1, ..Default::default() }, 0, false);
        assert_eq!(s.selected, 1);
        // O B volta ao jogo, ou à tela de antes.
        assert_eq!(s.step(Input { back: true, ..Default::default() }, 0, true), Action::Resume);
        assert_eq!(s.step(Input { back: true, ..Default::default() }, 0, false), Action::Previous);
    }
    #[test]
    fn repeated_back_never_exits_even_with_accept_or_confirm_selected(){
        for page in [Page::Home,Page::Quick,Page::Power,Page::Performance,Page::Confirm(PowerAction::Exit),Page::Confirm(PowerAction::CloseGame)] {
            for playing in [false,true] {
                let mut state=State::default();state.open(page);state.confirm_yes=true;
                for _ in 0..100 {
                    let action=state.step(Input{back:true,accept:true,..Default::default()},5,playing);
                    assert!(!matches!(action,Action::Power(_)));
                }
            }
        }
    }
    #[test]
    fn capture_and_metrics_require_an_explicit_selection(){
        let mut s=State::default();s.open(Page::Quick);s.selected=quick_index(QuickItem::Screenshot);
        let accept=Input{accept:true,..Default::default()};
        assert_eq!(s.step(accept,0,false),Action::None);
        assert_eq!(s.step(accept,0,true),Action::Screenshot);
        s.selected=quick_index(QuickItem::Record);assert_eq!(s.step(accept,0,true),Action::Record);
        s.step(Input{down:100,..Default::default()},0,true);assert_eq!(s.selected,QUICK_ITEMS.len()-1);
        s.selected=quick_index(QuickItem::Social);
        assert_eq!(s.step(accept,0,true),Action::Friends,"Social no guia abre os amigos");
        s.selected=quick_index(QuickItem::EasyFps);
        assert_eq!(s.step(accept,0,true),Action::None);assert_eq!(s.page,Page::Performance);
        assert_eq!(s.step(accept,0,true),Action::EasyFps,"A na página de desempenho liga o EasyFPS");
        s.step(Input{back:true,..Default::default()},0,true);assert_eq!(s.page,Page::Quick);
    }
    #[test]
    fn easyfps_e_social_aparecem_sem_rolar_o_menu_rapido() {
        // Sete linhas ficam à vista; os dois têm de estar entre elas.
        assert!(quick_index(QuickItem::EasyFps) < 7);
        assert!(quick_index(QuickItem::Social) < 7);
        assert_eq!(quick_index(QuickItem::Volume), 2, "a configuração de som abre o guia no volume");
    }
    #[test]
    fn lb_e_rb_passam_as_capas_em_tela_cheia() {
        let rb = Input { tab_next: true, ..Default::default() };
        let mut s = State::default();
        // De qualquer fileira. Quem anda é o laço: aqui só sai o pedido.
        for row in 0..3 {
            s.row = row;
            assert_eq!(s.step(rb, 6, false), Action::Capa(1));
            assert_eq!(s.step(Input { tab_prev: true, ..Default::default() }, 6, true), Action::Capa(-1));
        }
        assert_eq!(s.step(Input { filter_next: true, ..Default::default() }, 6, false), Action::Prateleira(1));
        assert_eq!(s.step(Input { filter_prev: true, ..Default::default() }, 0, false), Action::Prateleira(-1));
        // Na tela cheia: os lados passam, A abre, B e o direcional para baixo só fecham.
        (s.row, s.selected, s.cheia) = (2, 3, true);
        assert_eq!(s.step(Input { right: 1, ..Default::default() }, 6, false), Action::Capa(1));
        assert_eq!(s.step(Input { accept: true, ..Default::default() }, 6, false), Action::Game(3));
        assert_eq!(s.step(Input { back: true, ..Default::default() }, 6, false), Action::None);
        assert_eq!((s.cheia, s.row, s.selected), (false, 2, 3), "volta na mesma capa");
        s.cheia = true;
        s.step(Input { down: 1, ..Default::default() }, 6, false);
        assert_eq!((s.cheia, s.selected), (false, 3));
        s.cheia = true;
        s.open(Page::Quick);
        assert!(!s.cheia);
    }

    #[test]
    fn power_needs_separate_explicit_confirmation_and_dispatches_once() {
        let mut s = State::default();
        s.open(Page::Power);
        assert_eq!(
            s.step(
                Input {
                    accept: true,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::None
        );
        assert_eq!(s.page, Page::Confirm(PowerAction::Shutdown));
        assert!(!s.confirm_yes);
        s.step(
            Input {
                accept: true,
                ..Default::default()
            },
            0,
            false,
        );
        assert_eq!(s.page, Page::Power);
        s.step(
            Input {
                accept: true,
                ..Default::default()
            },
            0,
            false,
        );
        assert_eq!(
            s.step(
                Input {
                    right: 1,
                    accept: true,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::Power(PowerAction::Shutdown)
        );
        assert_eq!(
            s.step(
                Input {
                    accept: true,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::None
        );
    }
    #[test]
    fn guide_menu_back_resumes_only_an_active_game() {
        let mut s = State::default();
        s.open(Page::Quick);
        assert_eq!(
            s.step(
                Input {
                    back: true,
                    ..Default::default()
                },
                0,
                true
            ),
            Action::Resume
        );
        assert_eq!(
            s.step(
                Input {
                    back: true,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::Previous
        );
        assert_eq!(
            s.step(
                Input {
                    accept: true,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::None
        );
    }
    #[test]
    fn empty_home_and_navigation_stay_in_bounds() {
        let mut s = State::default();
        s.step(
            Input {
                down: 100,
                right: 100,
                ..Default::default()
            },
            0,
            false,
        );
        assert_eq!((s.row, s.selected), (1, 0));
        assert_eq!(
            s.step(
                Input {
                    accept: true,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::Library
        );
        s.open(Page::Home);
        s.step(
            Input {
                down: 2,
                right: 100,
                ..Default::default()
            },
            6,
            false,
        );
        assert_eq!(s.selected, 5);
        assert_eq!(
            s.step(
                Input {
                    accept: true,
                    ..Default::default()
                },
                6,
                false
            ),
            Action::Game(5)
        );
    }
    #[test]
    fn a_home_tem_amigos_antes_das_configuracoes_energia_e_o_perfil_no_fim() {
        let mut s = State::default();
        let accept = Input { accept: true, ..Default::default() };
        s.selected = 4;
        assert_eq!(s.step(accept, 0, false), Action::Friends);
        s.selected = 5;
        assert_eq!(s.step(accept, 0, false), Action::Settings);
        // O último item é a foto do perfil: A abre o painel do perfil.
        s.step(Input { right: 100, ..Default::default() }, 0, false);
        assert_eq!(s.selected, 7);
        assert_eq!(s.step(accept, 0, false), Action::Profile);
        s.selected = 6;
        s.step(accept, 0, false);
        assert_eq!(s.page, Page::Power);
    }
    #[test]
    fn volume_is_an_explicit_bounded_command() {
        let mut s = State::default();
        s.open(Page::Quick);
        s.selected = 2;
        assert_eq!(
            s.step(
                Input {
                    right: 1,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::Volume(5)
        );
        assert_eq!(
            s.step(
                Input {
                    left: 100,
                    ..Default::default()
                },
                0,
                false
            ),
            Action::Volume(-100)
        );
    }
}
