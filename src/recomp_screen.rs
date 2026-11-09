//! A aba Recomp da Biblioteca: o desenho e o controle. O serviço está em `recomp.rs`.
//!
//! UMA LISTA E UM PAINEL, no lugar da grade de capas: os ports ainda não instalados
//! não têm capa nem executável, e o que importa antes de instalar é o que a build pede,
//! onde está a cópia e quanto falta. Instalado, o port também entra na biblioteca como
//! qualquer jogo (com a Home e o tempo de jogo); aqui ele continua com "Jogar".
//!
//! INSTALAR PEDE CONFIRMAÇÃO, sempre: o setup é um script do repositório do port, roda
//! com a permissão da Vitrine (administrador) e pode instalar Python, CMake e as
//! ferramentas do Visual Studio. A pessoa vê isso antes, com o nome do repositório.
//!
//! O JOGO NÃO É BAIXADO por aqui: a build usa a cópia que a pessoa já tem (achada na
//! biblioteca da Vitrine, na Steam, no registro ou nas pastas de sempre, ou digitada).

use crate::{
    console_layout::text,
    glass,
    layout::{QuadList, UiState},
    library_screen::{self, Frame},
    motion::mix_color,
    recomp::Linha,
    text::Atlas,
    theme::{alpha, Color},
};

/// O índice da aba Recomp em `layout::SOURCES`.
pub const ABA: usize = 5;

/// O que a aba pede ao laço (que é quem fala com o serviço e com a sessão de jogo).
#[derive(Clone, Debug, PartialEq)]
pub enum Pedido {
    Construir(String),
    Cancelar(String),
    Atualizar,
    Caminho(String, String),
    Jogar(String),
}

const VERDE: Color = [0.55, 0.92, 0.68, 1.0];

/// A situação de um port, em palavras e cor.
pub fn situacao(l: &Linha) -> (String, Color) {
    if l.construindo {
        let (n, t) = l.passo;
        return (if t > 0 { format!("Instalando {n}/{t}") } else { "Instalando".into() }, layout_accent());
    }
    if !l.erro.is_empty() && !l.instalado() {
        return ("Falhou".into(), glass::DANGER);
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
        return ("Sem versão pronta para Windows".into(), glass::FAINT);
    }
    if l.copia.is_empty() && l.precisa_copia {
        return ("Falta a cópia".into(), glass::SOFT);
    }
    ("Pronto para instalar".into(), glass::TEXT)
}

fn layout_accent() -> Color {
    crate::layout::HOME_ACCENT
}

/// O que o A faz na linha, para o painel e o rodapé.
pub fn acao(l: &Linha) -> &'static str {
    if l.construindo {
        ""
    } else if l.atualizar() {
        "Atualizar"
    } else if l.instalado() {
        "Jogar"
    } else if l.sem_manifesto || l.sem_windows {
        ""
    } else if l.copia.is_empty() && l.precisa_copia {
        "Dizer onde está a cópia"
    } else {
        "Instalar"
    }
}

/// O controle da aba. Devolve `true` quando tratou a entrada (o resto da Biblioteca não age).
#[allow(clippy::too_many_arguments)]
pub fn entrada(ui: &mut UiState, up: u32, down: u32, accept: bool, x: bool, y: bool, back: bool) -> bool {
    let total = ui.recomp.jogos.len();
    if ui.recomp_aviso {
        if back {
            ui.recomp_aviso = false;
        } else if accept {
            if let Some(l) = ui.recomp.jogos.get(ui.recomp_sel) {
                ui.recomp_pedido = Some(Pedido::Construir(l.repo.clone()));
            }
            ui.recomp_aviso = false;
        }
        return true;
    }
    if back {
        return false;
    }
    if total == 0 {
        if x {
            ui.recomp_pedido = Some(Pedido::Atualizar);
        }
        return up == 0;
    }
    if up > 0 && ui.recomp_sel == 0 {
        // Para cima, da primeira linha, vai para as abas: como a grade.
        return false;
    }
    ui.recomp_sel = ui.recomp_sel.saturating_sub(up as usize).saturating_add(down as usize).min(total - 1);
    let l = ui.recomp.jogos[ui.recomp_sel].clone();
    if x {
        ui.recomp_pedido = Some(if l.construindo { Pedido::Cancelar(l.repo.clone()) } else { Pedido::Atualizar });
    }
    if y && !l.construindo {
        ui.recomp_caminho = l.copia.clone();
        ui.keyboard = Some(crate::layout::Keyboard::new(crate::layout::Typing::RecompCaminho));
    }
    if accept {
        match acao(&l) {
            "Jogar" => ui.recomp_pedido = Some(Pedido::Jogar(l.repo.clone())),
            "Instalar" | "Atualizar" => ui.recomp_aviso = true,
            "Dizer onde está a cópia" => {
                ui.recomp_caminho.clear();
                ui.keyboard = Some(crate::layout::Keyboard::new(crate::layout::Typing::RecompCaminho));
            }
            _ => {}
        }
    }
    true
}

/// As legendas do rodapé, conforme a linha em foco.
pub fn legendas(ui: &UiState) -> String {
    if ui.recomp_aviso {
        return "[A] Instalar   [B] Cancelar".into();
    }
    let Some(l) = ui.recomp.jogos.get(ui.recomp_sel) else {
        return "[X] Atualizar o catálogo   [LB] [RB] Abas".into();
    };
    let a = acao(l);
    let mut s = String::new();
    if !a.is_empty() {
        s.push_str(&format!("[A] {a}   "));
    }
    if l.construindo {
        s.push_str("[X] Cancelar a instalação   ");
    } else {
        // Sem cópia, o A já é "dizer onde está": o Y repetiria a mesma coisa.
        if a != "Dizer onde está a cópia" {
            s.push_str("[Y] Onde está a cópia   ");
        }
        s.push_str("[X] Atualizar o catálogo   ");
    }
    s.push_str("[LB] [RB] Abas");
    s
}

/// A aba inteira, abaixo das abas da Biblioteca.
pub fn draw(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, ui: &UiState, f: Frame, height: f32, light: Color) {
    let s = f.s;
    let top = 236.0 * s;
    let bottom = height - (library_screen::FOOT_GAP + library_screen::FOOT_H + 18.0) * s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let r = &ui.recomp;

    // O cabeçalho da aba: o que é, quantos, e o aviso do catálogo.
    list.tracked_text(micro_bold, f.x, top, "PORTS POR RECOMPILAÇÃO", mix_color(light, glass::WHITE, 0.45), 2.0 * s);
    let instalados = r.jogos.iter().filter(|l| l.instalado()).count();
    let resumo = if r.jogos.is_empty() {
        if r.carregando { "Lendo o catálogo do recomp-launcher…".to_string() } else { "Catálogo vazio".to_string() }
    } else {
        format!("{} jogos · {} instalados{}", r.jogos.len(), instalados, if r.carregando { " · atualizando o catálogo…" } else { "" })
    };
    text(list, micro, f.x, top + 30.0 * s, &resumo, 640.0 * s, glass::SOFT);
    if !r.aviso.is_empty() {
        text(list, micro, f.x + 680.0 * s, top + 30.0 * s, &r.aviso, f.w - 680.0 * s, glass::FAINT);
    }

    let y0 = top + 74.0 * s;
    let lista_w = 640.0 * s;
    let painel_x = f.x + lista_w + 40.0 * s;
    let painel_w = f.w - lista_w - 40.0 * s;
    let altura = bottom - y0;

    if r.jogos.is_empty() {
        glass::panel(list, f.x, y0, f.w, 220.0 * s, 28.0 * s, s);
        text(list, title, f.x + 48.0 * s, y0 + 50.0 * s, if r.carregando { "Preparando o catálogo" } else { "Nenhum port por aqui" }, f.w - 96.0 * s, glass::TEXT);
        text(list, body, f.x + 48.0 * s, y0 + 120.0 * s,
            "Os jogos do recomp-launcher aparecem aqui. Aperte X para buscar de novo.", f.w - 96.0 * s, glass::SOFT);
        return;
    }

    // A lista, com a janela que acompanha a seleção.
    let passo = 84.0 * s;
    let linha_h = 74.0 * s;
    let cabem = ((altura / passo).floor() as usize).max(1);
    let primeiro = ui.recomp_sel.saturating_sub(cabem.saturating_sub(1)).min(r.jogos.len().saturating_sub(cabem));
    for (k, l) in r.jogos.iter().enumerate().skip(primeiro).take(cabem) {
        let y = y0 + (k - primeiro) as f32 * passo;
        let foco = k == ui.recomp_sel && !ui.recomp_aviso;
        glass::panel(list, f.x, y, lista_w, linha_h, linha_h * 0.5, s);
        if k == ui.recomp_sel {
            glass::lens(list, f.x, y, lista_w, linha_h, linha_h * 0.5, if foco { 1.0 } else { 0.5 }, light, s);
        }
        let (rotulo, cor) = situacao(l);
        let rw = micro_bold.measure(&rotulo);
        text(list, body, f.x + 30.0 * s, y + 12.0 * s, &l.titulo, lista_w - rw - 90.0 * s, glass::TEXT);
        text(list, micro, f.x + 30.0 * s, y + 44.0 * s, &l.plataforma, lista_w - rw - 90.0 * s, glass::FAINT);
        list.text(micro_bold, f.x + lista_w - rw - 30.0 * s, y + (linha_h - micro_bold.line_height) * 0.5, &rotulo, cor);
    }

    // O painel do port em foco.
    let Some(l) = r.jogos.get(ui.recomp_sel) else { return };
    glass::panel(list, painel_x, y0, painel_w, altura, 28.0 * s, s);
    let px = painel_x + 44.0 * s;
    let pw = painel_w - 88.0 * s;
    let mut y = y0 + 36.0 * s;
    list.tracked_text(micro_bold, px, y, &l.plataforma.to_uppercase(), mix_color(light, glass::WHITE, 0.45), 2.0 * s);
    y += 34.0 * s;
    text(list, title, px, y, &l.titulo, pw, glass::TEXT);
    y += title.line_height + 14.0 * s;
    if !l.nota.is_empty() {
        for linha in body.wrap(&l.nota, pw, 3) {
            list.text(body, px, y, &linha, glass::SOFT);
            y += body.line_height + 2.0 * s;
        }
        y += 14.0 * s;
    }

    let rotulo_w = 220.0 * s;
    let campo = |list: &mut QuadList, y: &mut f32, rotulo: &str, valor: &str, cor: Color| {
        list.text(micro_bold, px, *y + 4.0 * s, rotulo, glass::FAINT);
        text(list, body, px + rotulo_w, *y, valor, pw - rotulo_w, cor);
        *y += body.line_height + 14.0 * s;
    };
    if !l.precisa.is_empty() {
        campo(list, &mut y, "A BUILD PRECISA", &l.precisa, glass::TEXT);
    }
    let copia = if l.copia.is_empty() {
        "Não achada · aperte Y para dizer onde está".to_string()
    } else {
        format!("{} ({})", l.copia, l.origem)
    };
    let copia = if l.copia.is_empty() && !l.precisa_copia { "Escolhida no menu do jogo, na primeira abertura".to_string() } else { copia };
    campo(list, &mut y, "SUA CÓPIA", &copia, if l.copia.is_empty() { glass::SOFT } else { glass::TEXT });
    if !l.situacao_port.is_empty() {
        campo(list, &mut y, "SITUAÇÃO", &l.situacao_port, glass::TEXT);
    }
    let versao = match (l.tag.is_empty(), l.construido.is_empty()) {
        (false, false) if l.tag != l.construido => format!("{} instalada · {} disponível", l.construido, l.tag),
        (_, false) => format!("{} instalada", l.construido),
        (false, true) => format!("{} disponível", l.tag),
        (true, true) => "—".to_string(),
    };
    campo(list, &mut y, "VERSÃO", &versao, glass::TEXT);
    campo(list, &mut y, "CÓDIGO", &format!("github.com/{}", l.repo), glass::SOFT);

    // Andamento da instalação, ou o erro, no pé do painel.
    let pe = y0 + altura - 150.0 * s;
    if l.construindo {
        let (n, t) = l.passo;
        let fr = if t > 0 { (n as f32 / t as f32).clamp(0.0, 1.0) } else { 0.0 };
        let bw = pw;
        list.rect(px, pe, bw, 10.0 * s, alpha(glass::WHITE, 0.12), 5.0 * s);
        if fr > 0.0 {
            list.rect(px, pe, bw * fr, 10.0 * s, light, 5.0 * s);
        }
        text(list, body, px, pe + 26.0 * s, &l.etapa, pw, glass::TEXT);
        text(list, micro, px, pe + 26.0 * s + body.line_height + 6.0 * s,
            "Dá para sair da aba e até do Tungsten: a instalação continua e o registro fica guardado.", pw, glass::FAINT);
    } else if !l.erro.is_empty() {
        for (i, linha) in micro.wrap(&l.erro, pw, 3).iter().enumerate() {
            list.text(micro, px, pe + i as f32 * (micro.line_height + 2.0 * s), linha, glass::DANGER);
        }
    } else {
        let a = acao(l);
        if !a.is_empty() {
            let dica = format!("[A] {a}");
            list.prompt(body, ui, px, pe + 40.0 * s, &dica, glass::TEXT);
        }
    }

    if ui.recomp_aviso {
        aviso(list, atlas, fonts, ui, l, f, height, light);
    }
}

/// A confirmação antes de instalar: o que vai rodar e com que permissão.
#[allow(clippy::too_many_arguments)]
fn aviso(list: &mut QuadList, atlas: &Atlas, fonts: &crate::layout::Fonts, ui: &UiState, l: &Linha, f: Frame, height: f32, light: Color) {
    let s = f.s;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    list.shade(0.0, 0.0, f.x * 2.0 + f.w, height, alpha(glass::INK, 0.72), 0.0);
    let w = 1120.0 * s;
    let h = 470.0 * s;
    let x = f.x + (f.w - w) * 0.5;
    let y = (height - h) * 0.5;
    glass::panel(list, x, y, w, h, 32.0 * s, s);
    glass::lens(list, x, y, w, h, 32.0 * s, 0.35, light, s);
    let px = x + 52.0 * s;
    let pw = w - 104.0 * s;
    let verbo = if l.atualizar() { "Atualizar" } else { "Instalar" };
    text(list, title, px, y + 44.0 * s, &format!("{verbo} {}?", l.titulo), pw, glass::TEXT);
    let mut ty = y + 44.0 * s + title.line_height + 22.0 * s;
    let partes = [
        if l.instalador_ocarina {
            format!("O Tungsten baixa o instalador oficial (github.com/{}) e compila o jogo com as ferramentas portáteis do pacote.", l.repo)
        } else if l.situacao_port.is_empty() {
            format!("O Tungsten baixa o código do port (github.com/{}) e roda o script de setup dele, com a permissão de administrador do Tungsten.", l.repo)
        } else {
            format!("O Tungsten baixa o pacote pronto para Windows da release do projeto (github.com/{}). Nada é compilado.", l.repo)
        },
        if l.instalador_ocarina {
            "Experimental. Usa sua cópia 1.1.1; reserve 40 GB livres e de 30 minutos a 2 horas. A janela do instalador mostra o andamento.".to_string()
        } else if l.situacao_port.is_empty() {
            "O script pode instalar Python, CMake e as ferramentas de compilação do Visual Studio, e leva de alguns minutos a algumas horas.".to_string()
        } else {
            format!("Situação do projeto: {}.", l.situacao_port)
        },
        if l.instalador_ocarina && l.copia.is_empty() {
            "A atualização reutiliza os arquivos já convertidos da sua instalação.".to_string()
        } else if l.copia.is_empty() {
            "Os arquivos do jogo vêm da sua cópia, escolhida no menu do jogo na primeira abertura.".to_string()
        } else {
            format!("Os arquivos do jogo vêm da sua cópia: {}.", l.copia)
        },
    ];
    for parte in &partes {
        for linha in body.wrap(parte, pw, 3) {
            list.text(body, px, ty, &linha, glass::SOFT);
            ty += body.line_height + 2.0 * s;
        }
        ty += 12.0 * s;
    }
    list.prompt(body, ui, px, y + h - 44.0 * s - body.line_height, &format!("[A] {verbo}   [B] Cancelar"), glass::TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linha() -> Linha {
        Linha { repo: "sp00nznet/racer".into(), titulo: "Star Wars Episode I: Racer".into(), copia: r"D:\ROMs\racer.z64".into(), tag: "v0.4.0".into(), precisa_copia: true, ..Default::default() }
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
    }

    #[test]
    fn instalar_sempre_passa_pela_confirmacao() {
        let mut ui = UiState::default();
        ui.recomp.jogos = vec![linha()];
        assert!(entrada(&mut ui, 0, 0, true, false, false, false));
        assert!(ui.recomp_aviso, "o primeiro A só abre a confirmação");
        assert_eq!(ui.recomp_pedido, None);
        assert!(entrada(&mut ui, 0, 0, false, false, false, true));
        assert!(!ui.recomp_aviso, "B fecha sem instalar");
        assert_eq!(ui.recomp_pedido, None);
        entrada(&mut ui, 0, 0, true, false, false, false);
        entrada(&mut ui, 0, 0, true, false, false, false);
        assert_eq!(ui.recomp_pedido, Some(Pedido::Construir("sp00nznet/racer".into())));
    }

    #[test]
    fn sem_copia_abre_o_teclado_e_x_cancela_a_instalacao() {
        let mut ui = UiState::default();
        let mut l = linha();
        l.copia.clear();
        ui.recomp.jogos = vec![l];
        entrada(&mut ui, 0, 0, true, false, false, false);
        assert!(ui.keyboard.is_some());
        ui.keyboard = None;
        ui.recomp.jogos[0].construindo = true;
        entrada(&mut ui, 0, 0, false, true, false, false);
        assert_eq!(ui.recomp_pedido, Some(Pedido::Cancelar("sp00nznet/racer".into())));
    }
}
