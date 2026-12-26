//! O tema Xbox 360 Metro: a dash de 2011 a 2012 do Xbox 360, a dos blocos e das abas.
//!
//! As medidas do Início, das abas, dos blocos, do foco e da faixa "meus jogos" são as do console
//! de verdade, tiradas de gravações dele na régua de 1280×720 (ver `pano360.rs`): lugar, tamanho,
//! letra, cor, sombra e o tempo de cada movimento. O guia também segue o do console. A página do
//! jogo parte do DashX360, de zivvoz (https://github.com/ZivvoZ/dashx360).
//!
//! NADA DA MICROSOFT VEM EMBUTIDO: os desenhos dos blocos são nossos (`m360_icones.rs`) e o fundo
//! é uma conta (`fundo_padrao`). Quem baixa o pacote do DashX360 pelas Configurações (ver
//! `dashx.rs`) vê os ícones, os sons, os fundos e o vídeo da abertura dele no lugar.
//!
//! O que é daqui: o Início, o guia (o menu rápido) e a página do jogo. Cada aperto devolve as
//! mesmas `Action` do console: o laço principal não ganha outro caminho de abrir jogo nem ajustes.

use std::cell::Cell;

use crate::{
    console_model::{Action, Input, Page, PowerAction},
    controller_glyphs::Button,
    dashx, glass,
    layout::{self, DetailAction, Fonts, QuadList, Screen, SettingsSection, UiState},
    library::{Library, Source},
    m360_icones::{self, D},
    m360_painel,
    pano360::{self, cobrir, falta, sai, Anima, Fam::*, Pano, NADA, PRETO},
    ps5ish::{argb, BRANCO},
    ps5ish_folha::{ler_foto, ler_peca, Lugar, Peca},
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color, Theme},
    x360_paginas,
};

/// Quantos jogos recentes o Início guarda (`home_games`).
pub const VAGAS: usize = 8;

/* ------------------------------------------------------------------ */
/* Cores                                                              */
/* ------------------------------------------------------------------ */

/// O verde chapado dos blocos do console.
pub(crate) const VERDE: Color = argb(0xff008a00);
/// O quase branco das legendas e das dicas.
pub(crate) const CLARO: Color = argb(0xffededed);
pub(crate) const AMARELO: Color = argb(0xffe2b72c);

/* ------------------------------------------------------------------ */
/* As imagens                                                          */
/* ------------------------------------------------------------------ */

/// Os desenhos dos blocos, na ordem de `ICOS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Ico {
    Bandeja, Pino, Relogio, MeusJogos, Loja, Buscar, MeusApps, Downloads, Som, Tela, Amigos, Atividade, Fundos, Entrar,
    Sistema, Perfil, Preferencias, Controle, Conta, Privacidade, Desligar, Avatares,
}
const N_ICO: usize = Ico::Avatares as usize + 1;

/// O arquivo do pacote (se ele tem um), o tamanho em que o original o desenha e o nosso desenho,
/// de quando o pacote não está.
struct Origem { arquivo: &'static str, corte: Option<[u32; 4]>, caixa: (f32, f32), nosso: Option<D> }
const fn origem(arquivo: &'static str, lado: f32, nosso: D) -> Origem { Origem { arquivo, corte: None, caixa: (lado, lado), nosso: Some(nosso) } }

const ICOS: [Origem; N_ICO] = [
    origem("Misc/disc-tray.png", 74.0, D::Disco),
    Origem { arquivo: "Misc/pin.png", corte: Some([574, 274, 392, 392]), caixa: (44.0, 44.0), nosso: Some(D::Pino) },
    origem("", 0.0, D::Relogio),
    origem("Tiles/Marketplace/mygames.png", 72.0, D::Controle),
    origem("Tiles/Marketplace/game_marketplace.png", 58.0, D::Sacola),
    origem("", 0.0, D::Lupa),
    origem("Tiles/Marketplace/my_video_apps_custom.png", 80.0, D::Apps),
    origem("Tiles/Marketplace/apps_marketplace.png", 58.0, D::Baixar),
    origem("Tiles/Marketplace/music_marketplace.png", 58.0, D::Som),
    origem("", 0.0, D::Tela),
    origem("Tiles/Social/friends.png", 44.0, D::Pessoa),
    origem("", 0.0, D::Feed),
    origem("", 0.0, D::Pincel),
    origem("Tiles/Social/sign_in_or_out.png", 44.0, D::Entrar),
    origem("Misc/SettingsIcons/system.png", 81.0, D::Console),
    origem("", 0.0, D::Perfil),
    origem("Misc/SettingsIcons/preferences.png", 81.0, D::Lista),
    origem("Misc/SettingsIcons/kinect.png", 81.0, D::Controle),
    origem("Misc/SettingsIcons/account.png", 81.0, D::Conta),
    origem("Misc/SettingsIcons/privacy.png", 81.0, D::Cadeado),
    origem("Misc/SettingsIcons/turnoff.png", 81.0, D::Desligar),
    Origem { arquivo: "Tiles/Social/transparent_avatars.png", corte: None, caixa: (300.0, 256.0), nosso: None },
];

/// Os fundos entram no tamanho dos arquivos do original.
const FUNDO_W: u32 = 1280;
const FUNDO_H: u32 = 720;

/// As imagens do tema, na ordem em que `Imagens::de` as espera.
pub fn pecas(s: f32) -> Vec<Option<Peca>> {
    let tema = crate::temas::Tema::Xbox360;
    let mut v: Vec<Option<Peca>> = Vec::new();
    let mut lidos: Vec<std::path::PathBuf> = Vec::new();
    for (tela, _) in dashx::TELAS {
        // Uma pasta só com o fundo do Início o repete nas outras: não vale quatro cópias.
        let arq = dashx::imagem_do_fundo(tema, tela).filter(|a| !lidos.contains(a));
        v.push(arq.as_ref().and_then(|a| ler_foto(a, FUNDO_W, FUNDO_H)));
        lidos.extend(arq);
    }
    v.push(Some(Peca { w: 640, h: 360, px: fundo_padrao(640, 360) }));
    v.push(Some(Peca { w: 64, h: 64, px: brilho_do_foco(64) }));
    v.push(Some(Peca { w: 96, h: 96, px: veu_da_ficha(96) }));
    for o in &ICOS {
        let caixa = ((o.caixa.0 * 1.5 * s).round() as u32, (o.caixa.1 * 1.5 * s).round() as u32);
        v.push(Some(o.arquivo).filter(|a| !a.is_empty()).and_then(|a| dashx::arquivo(tema, a)).and_then(|a| ler_peca(&a, o.corte, caixa)));
    }
    let lado = (m360_icones::CAIXA * 1.5 * s).round() as u32;
    v.extend(m360_icones::TODOS.map(|d| Some(m360_icones::desenhar(d, lado))));
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct Imagens {
    /// O fundo escolhido, para cada tela do original; sem nenhum, o padrão.
    fundos: [Option<Lugar>; 4],
    padrao: Lugar,
    /// O claro que cai do canto do bloco em foco.
    brilho: Lugar,
    veu: Lugar,
    icones: [Option<Lugar>; N_ICO],
    nossos: [Option<Lugar>; m360_icones::TODOS.len()],
}

impl Imagens {
    pub fn de(l: Vec<Option<Lugar>>) -> Imagens {
        let um = |k: usize| l.get(k).copied().flatten();
        let fundos = std::array::from_fn(|k| um(k).or_else(|| um(0)));
        Imagens {
            fundos, padrao: um(4).unwrap_or_default(), brilho: um(5).unwrap_or_default(), veu: um(6).unwrap_or_default(),
            icones: std::array::from_fn(|k| um(7 + k)), nossos: std::array::from_fn(|k| um(7 + N_ICO + k)),
        }
    }
}

fn mistura(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }

/// Um ruído de meio tom, para o degradê não sair em faixas.
fn graos(x: usize, y: usize) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    ((n ^ (n >> 12)) & 0xffff) as f32 / 65535.0 - 0.5
}

/// O fundo do console, de 20 em 20 linhas das 720: só de cima para baixo, sem claro nos cantos.
const FUNDO: [[f32; 3]; 37] = [
    [66.6, 66.6, 68.6], [68.3, 68.3, 70.3], [71.4, 71.4, 73.4], [73.9, 73.9, 75.9], [77.3, 77.3, 79.3], [81.1, 81.1, 83.1], [85.1, 85.1, 87.1], [89.0, 88.8, 91.4],
    [93.3, 93.3, 95.3], [97.2, 97.2, 99.2], [101.9, 101.7, 104.4], [107.7, 107.7, 109.7], [114.6, 114.6, 116.6], [121.8, 121.8, 123.8], [129.1, 129.1, 131.1], [137.1, 135.8, 138.1],
    [144.8, 142.8, 145.8], [151.4, 149.4, 152.5], [159.3, 157.3, 160.3], [167.3, 165.3, 168.3], [173.6, 171.5, 174.5], [181.6, 179.6, 182.6], [186.2, 184.2, 187.3], [189.2, 187.5, 190.0],
    [191.5, 191.2, 191.6], [193.6, 193.6, 193.6], [194.8, 194.8, 194.8], [193.0, 193.0, 193.0], [188.6, 188.5, 188.6], [183.7, 183.2, 183.9], [178.6, 176.9, 179.5], [172.6, 170.6, 173.6],
    [167.7, 165.7, 168.7], [162.3, 160.3, 163.3], [157.0, 155.0, 158.0], [151.6, 149.6, 152.6], [147.3, 145.3, 148.3],
];

fn fundo_padrao(w: usize, h: usize) -> Vec<u8> {
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32 * (FUNDO.len() - 1) as f32;
        let k = (v as usize).min(FUNDO.len() - 2);
        for x in 0..w {
            let n = graos(x, y);
            for c in [2, 1, 0] { px.push((mistura(FUNDO[k][c], FUNDO[k + 1][c], v - k as f32) + n).round().clamp(0.0, 255.0) as u8); }
            px.push(255);
        }
    }
    px
}

/// O claro do bloco em foco: branco a 0,31 no canto de cima à esquerda, que some em reta para a
/// direita e, duas vezes mais depressa, para baixo.
fn brilho_do_foco(d: usize) -> Vec<u8> {
    let mut px = Vec::with_capacity(d * d * 4);
    for y in 0..d {
        for x in 0..d {
            let (u, v) = ((x as f32 + 0.5) / d as f32, (y as f32 + 0.5) / d as f32);
            let a = ((0.313 - 0.23 * u - 0.465 * v).max(0.0) * 255.0 + graos(x, y) * 0.5).round().clamp(0.0, 255.0) as u8;
            px.extend([a; 4]);
        }
    }
    px
}

/// O escuro por cima da arte na página do jogo: #663D3400, #33000000 no meio e #AA000000.
fn veu_da_ficha(d: usize) -> Vec<u8> {
    let mut px = Vec::with_capacity(d * d * 4);
    for y in 0..d {
        for x in 0..d {
            let t = (x + y) as f32 / (2 * d - 2) as f32;
            let (a, k) = if t < 0.5 { (mistura(0.4, 0.2, t * 2.0), 1.0 - t * 2.0) } else { (mistura(0.2, 2.0 / 3.0, t * 2.0 - 1.0), 0.0) };
            for c in [0.0, 52.0, 61.0] { px.push((c * k * a).round() as u8); }
            px.push((a * 255.0).round() as u8);
        }
    }
    px
}

/* ------------------------------------------------------------------ */
/* As listas de jogos                                                 */
/* ------------------------------------------------------------------ */

pub(crate) const TODOS: &str = "Todos";
const INSTALADOS: &str = "Instalados";
pub(crate) const FAVORITOS: &str = "Favoritos";
pub(crate) const CLASSICOS: &str = "Clássicos";
pub(crate) const RECENTES: &str = "Jogados recentemente";
const MAIS: &str = "Mais jogados";

/// As listas da biblioteca, refeitas com ela (`refresh_home`): só as que têm jogo, em ordem de
/// nome, menos os recentes e os mais jogados, na ordem deles.
pub fn montar_listas(lib: &Library, order: &[u32]) -> Vec<(&'static str, Vec<u32>)> {
    let meus: Vec<u32> = order.iter().copied().filter(|&i| (i as usize) < lib.len() && lib.source[i as usize] != Source::Catalogue).collect();
    let so = |f: &dyn Fn(usize) -> bool| -> Vec<u32> { meus.iter().copied().filter(|&i| f(i as usize)).collect() };
    let mut recentes = so(&|i| lib.last_played[i] > 0);
    recentes.sort_by_key(|&i| std::cmp::Reverse(lib.last_played[i as usize]));
    recentes.truncate(50);
    let mut mais = so(&|i| lib.minutes[i] > 0);
    mais.sort_by_key(|&i| std::cmp::Reverse(lib.minutes[i as usize]));
    [
        (TODOS, meus.clone()),
        (FAVORITOS, so(&|i| lib.favorite[i])),
        (RECENTES, recentes),
        (INSTALADOS, so(&|i| lib.instalado(i))),
        (MAIS, mais),
        (CLASSICOS, so(&|i| lib.source[i] == Source::Classics)),
        ("Local", so(&|i| lib.source[i] == Source::Local)),
        ("Recomp", so(&|i| lib.source[i] == Source::Recomp)),
        ("Steam", so(&|i| lib.source[i] == Source::Steam)),
        ("Xbox", so(&|i| lib.source[i] == Source::Xbox)),
    ].into_iter().filter(|(nome, jogos)| *nome == TODOS || !jogos.is_empty()).collect()
}

pub(crate) fn lista<'a>(ui: &'a UiState, nome: &str) -> &'a [u32] {
    ui.x360_listas.iter().find(|l| l.0 == nome).map_or(&[], |l| &l.1)
}

/// Os jogos dos blocos: os últimos jogados, e depois os outros.
pub(crate) fn vitrine(ui: &UiState) -> Vec<u32> {
    let mut v: Vec<u32> = Vec::with_capacity(16);
    for &g in lista(ui, RECENTES).iter().chain(lista(ui, INSTALADOS)).chain(lista(ui, TODOS)) {
        if v.len() == 16 { break; }
        if !v.contains(&g) { v.push(g); }
    }
    v
}

/* ------------------------------------------------------------------ */
/* As abas e os blocos                                                */
/* ------------------------------------------------------------------ */

const ABAS: [&str; 8] = ["bing", "início", "social", "jogos", "tv e filmes", "música", "apps", "configurações"];
const BING: usize = 0;
const INICIO: usize = 1;
const SOCIAL: usize = 2;
const JOGOS: usize = 3;
const VIDEO: usize = 4;
const MUSICA: usize = 5;
const APPS: usize = 6;
const AJUSTES: usize = 7;

/// Onde cada página começa e acaba, todas centradas: o vizinho espia da borda da tela por aqui.
const LADOS: [(f32, f32); 8] = [(198.0, 976.5), (229.0, 1051.0), (207.5, 1072.5), (164.0, 1116.0), (197.5, 1083.5), (197.5, 1083.5), (197.5, 1083.5), (240.3, 1039.7)];
/// Quanto da página vizinha aparece em cada borda.
const ESPIA: f32 = 71.0;
/// O bloco pequeno, o vão e as três fileiras.
const BW: f32 = 174.0;
const BH: f32 = 130.0;
const VAO: f32 = 4.0;
const FILEIRAS: [f32; 3] = [181.0, 315.0, 449.0];
/// Quanto o bloco em foco cresce, em torno do meio dele.
const CRESCE: f32 = 0.075;

/// O que um bloco faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alvo {
    Bandeja, Pinos, Recentes, MeusJogos, MaisJogados, Jogo(u32),
    /// O último jogo, direto: o disco que está no console.
    Jogar(u32),
    Amigos, Atividade, Fundos, Entrar, Apps, App(usize), Catalogo, Downloads, Buscar, Perfil,
    Secao(SettingsSection), Desligar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cara {
    /// O desenho branco no verde.
    Icone(Ico),
    /// O desenho pequeno, no canto de cima à direita.
    Canto(Ico),
    /// A arte de um jogo com a legenda na faixa escura.
    Arte(u32),
    /// Idem, com o disco no canto: o jogo que o primeiro bloco abre.
    Disco(u32),
    /// O cartão claro com a capa e o nome.
    Cartao(u32),
    /// O cartão claro com o nome em verde e o que dizer do jogo.
    Texto(u32),
    /// O cartão claro com o controle, que abre a lista dos mais jogados.
    Lista,
    /// O ícone de um programa.
    App,
    /// A caixa de busca.
    Busca,
}

#[derive(Clone, Debug)]
struct Bloco { r: [f32; 4], alvo: Alvo, cara: Cara, nome: String }

pub(crate) fn jogando(ui: &UiState) -> bool {
    !ui.running_name.is_empty()
}

/// Um bloco de `cols` colunas por `lins` fileiras na coluna `c` e na fileira `l`, a partir de `x0`.
fn casa(x0: f32, c: usize, l: usize, cols: usize, lins: usize) -> [f32; 4] {
    let (n, m) = (cols as f32, lins as f32);
    [x0 + c as f32 * (BW + VAO), FILEIRAS[l], n * BW + (n - 1.0) * VAO, m * BH + (m - 1.0) * VAO]
}

/// O primeiro bloco do Início: o jogo aberto, o último jogado ou, sem nenhum, a bandeja.
fn do_disco(ui: &UiState) -> (Alvo, Cara, Option<u32>) {
    if jogando(ui) {
        let g = Some(ui.home_running).filter(|&g| g != u32::MAX);
        return (Alvo::Bandeja, g.map_or(Cara::Icone(Ico::Bandeja), Cara::Disco), g);
    }
    match lista(ui, RECENTES).first() {
        Some(&g) => (Alvo::Jogar(g), Cara::Disco(g), Some(g)),
        None => (Alvo::Bandeja, Cara::Icone(Ico::Bandeja), None),
    }
}

/// Os jogos dos blocos de arte do Início e da aba de jogos: o do disco não se repete.
fn dos_blocos(ui: &UiState) -> Vec<u32> {
    let disco = do_disco(ui).2;
    let mut v = vitrine(ui);
    if v.len() > 1 { v.retain(|&g| Some(g) != disco); }
    v
}

fn blocos(ui: &UiState, aba: usize) -> Vec<Bloco> {
    let mut v = Vec::new();
    let mut por = |r: [f32; 4], alvo, cara, nome: String| v.push(Bloco { r, alvo, cara, nome });
    match aba {
        BING => por([377.0, 301.0, 585.0, 62.0], Alvo::Buscar, Cara::Busca, String::new()),
        INICIO => {
            let x = LADOS[INICIO].0;
            let (alvo, cara, _) = do_disco(ui);
            por(casa(x, 0, 0, 1, 1), alvo, cara, match alvo { Alvo::Jogar(_) => String::new(), _ if jogando(ui) => format!("Voltar a {}", ui.running_name), _ => "Abrir bandeja".into() });
            por(casa(x, 0, 1, 1, 1), Alvo::Pinos, Cara::Icone(Ico::Pino), "Meus pins".into());
            por(casa(x, 0, 2, 1, 1), Alvo::Recentes, Cara::Icone(Ico::Relogio), "Recentes".into());
            // O destaque de 466, dois de 231 embaixo dele e a coluna da direita.
            let meia = (466.0 - VAO) * 0.5;
            let casas = [
                [x + 178.0, FILEIRAS[0], 466.0, 264.0], [x + 178.0, FILEIRAS[2], meia, BH], [x + 178.0 + meia + VAO, FILEIRAS[2], meia, BH],
                [x + 648.0, FILEIRAS[0], BW, BH], [x + 648.0, FILEIRAS[1], BW, BH], [x + 648.0, FILEIRAS[2], BW, BH],
            ];
            for (g, r) in dos_blocos(ui).into_iter().zip(casas) { por(r, Alvo::Jogo(g), Cara::Arte(g), String::new()); }
        }
        SOCIAL => {
            let x = LADOS[SOCIAL].0;
            for (n, (alvo, ico, nome)) in [(Alvo::Amigos, Ico::Amigos, "Amigos"), (Alvo::Atividade, Ico::Atividade, "Atividade"), (Alvo::Fundos, Ico::Fundos, "Temas"), (Alvo::Entrar, Ico::Entrar, "Entrar ou sair")].into_iter().enumerate() {
                por([x, 181.0 + 100.0 * n as f32, BW, 96.8], alvo, Cara::Canto(ico), nome.into());
            }
        }
        JOGOS | VIDEO | MUSICA | APPS => {
            let x = LADOS[aba].0;
            let apps = (Alvo::Apps, Ico::MeusApps, "Meus aplicativos");
            let buscar = (Alvo::Buscar, Ico::Buscar, "Buscar jogos");
            let coluna = match aba {
                JOGOS => [(Alvo::MeusJogos, Ico::MeusJogos, "Meus jogos"), (Alvo::Catalogo, Ico::Loja, "Loja de jogos"), buscar],
                VIDEO => [apps, (Alvo::Secao(SettingsSection::Tela), Ico::Tela, "Tela"), buscar],
                MUSICA => [apps, (Alvo::Secao(SettingsSection::Som), Ico::Som, "Som do PC"), buscar],
                _ => [apps, (Alvo::Downloads, Ico::Downloads, "Downloads"), buscar],
            };
            for (n, (alvo, ico, nome)) in coluna.into_iter().enumerate() { por(casa(x, 0, n, 1, 1), alvo, Cara::Icone(ico), nome.into()); }
            if aba == JOGOS {
                // A de 2012: quatro artes de 266 por 197 e a coluna dos cartões claros.
                let (cx, cy, dx) = (x + BW + VAO, FILEIRAS[0], x + BW + VAO + 2.0 * (266.0 + VAO));
                let arte = |c: f32, l: f32| [cx + c * (266.0 + VAO), cy + l * (197.0 + VAO), 266.0, 197.0];
                let casas = [arte(0.0, 0.0), arte(1.0, 0.0), arte(0.0, 1.0), arte(1.0, 1.0), [dx, FILEIRAS[0], 234.0, BH], [dx, FILEIRAS[1], 234.0, BH]];
                // Depois dos seis do Início; com poucos jogos, dá a volta.
                let jogos = dos_blocos(ui);
                for (n, r) in casas.into_iter().enumerate().take(jogos.len()) {
                    let g = jogos[(n + 6) % jogos.len()];
                    por(r, Alvo::Jogo(g), match n { 4 => Cara::Cartao(g), 5 => Cara::Texto(g), _ => Cara::Arte(g) }, String::new());
                }
                por([dx, FILEIRAS[2], 234.0, BH], Alvo::MaisJogados, Cara::Lista, "Mais jogados".into());
            } else {
                // Dois grandes em cima e quatro pequenos embaixo.
                let casas = [casa(x, 1, 0, 2, 2), casa(x, 3, 0, 2, 2), casa(x, 1, 2, 1, 1), casa(x, 2, 2, 1, 1), casa(x, 3, 2, 1, 1), casa(x, 4, 2, 1, 1)];
                let quais = [VIDEO, MUSICA, APPS].iter().position(|&a| a == aba).unwrap_or(0);
                for (&k, r) in ui.x360.programas[quais].iter().zip(casas) {
                    let Some(a) = ui.pc.apps.get(k) else { continue };
                    por(r, Alvo::App(k), Cara::App, a.nome.clone());
                }
            }
        }
        _ => {
            use SettingsSection as S;
            for (n, (alvo, ico, nome)) in [
                (Alvo::Secao(S::Sistema), Ico::Sistema, "Sistema"), (Alvo::Perfil, Ico::Perfil, "Perfil"),
                (Alvo::Secao(S::Temas), Ico::Preferencias, "Preferências"), (Alvo::Secao(S::Controle), Ico::Controle, "Controle"),
                (Alvo::Secao(S::Xbox), Ico::Conta, "Conta"), (Alvo::Secao(S::Seguranca), Ico::Privacidade, "Segurança"),
                (Alvo::Secao(S::Tela), Ico::Tela, "Tela"), (Alvo::Desligar, Ico::Desligar, "Desligar"),
            ].into_iter().enumerate() {
                let (c, l) = ((n % 4) as f32, (n / 4) as f32);
                por([LADOS[AJUSTES].0 + c * 200.9, 181.0 + l * 201.0, 196.9, 197.0], alvo, Cara::Icone(ico), nome.into());
            }
        }
    }
    v
}

/// O bloco para onde a seta leva, pela posição na tela.
fn vizinho(b: &[Bloco], de: usize, dx: i32, dy: i32) -> Option<usize> {
    let a = b.get(de)?.r;
    let mut melhor: Option<(f32, usize)> = None;
    for (n, c) in b.iter().enumerate() {
        let r = c.r;
        // Quanto ele está adiante, e quanto ele sai da linha do de agora.
        let (adiante, fora, meio) = if dx != 0 {
            let d = if dx > 0 { r[0] - (a[0] + a[2]) } else { a[0] - (r[0] + r[2]) };
            (d, (r[1] - (a[1] + a[3])).max(a[1] - (r[1] + r[3])).max(0.0), (r[1] + r[3] * 0.5 - a[1] - a[3] * 0.5).abs())
        } else {
            let d = if dy > 0 { r[1] - (a[1] + a[3]) } else { a[1] - (r[1] + r[3]) };
            (d, (r[0] - (a[0] + a[2])).max(a[0] - (r[0] + r[2])).max(0.0), (r[0] + r[2] * 0.5 - a[0] - a[2] * 0.5).abs())
        };
        if n == de || adiante < -6.0 { continue; }
        let custo = adiante.max(0.0) + fora * 4.0 + meio * 0.2;
        // No empate (dois blocos quase à mesma distância), o primeiro: o de cima ou da esquerda.
        if melhor.is_none_or(|m| custo < m.0 - 1.0) { melhor = Some((custo, n)); }
    }
    // De lado, só o que está na mesma altura: o de outra linha é da página vizinha.
    melhor.filter(|&(_, n)| {
        let r = b[n].r;
        dy != 0 || (r[1] < a[1] + a[3] && a[1] < r[1] + r[3])
    }).map(|m| m.1)
}

/* ------------------------------------------------------------------ */
/* Os programas                                                       */
/* ------------------------------------------------------------------ */

const DE_VIDEO: &[&str] = &["youtube", "netflix", "prime video", "amazon prime", "disney", "hbo", "max", "globoplay", "crunchyroll", "twitch", "stremio", "plex", "kodi", "vlc", "apple tv", "paramount", "star+", "mpc", "media player", "filmes e tv", "movies"];
const DE_MUSICA: &[&str] = &["spotify", "deezer", "apple music", "youtube music", "tidal", "amazon music", "soundcloud", "foobar", "winamp", "musicbee", "itunes", "aimp", "media player", "groove"];
const DE_REDE: &[&str] = &["chrome", "edge", "firefox", "opera", "brave", "vivaldi", "zen"];
const DE_USO: &[&str] = &["discord", "whatsapp", "telegram", "steam", "epic games", "battle.net", "ea app", "ubisoft", "gog", "fotos", "photos", "obs", "explorador", "explorer", "loja", "store"];

/// Os programas de cada aba, dos mais do assunto dela aos outros.
fn separar_programas(nomes: &[String]) -> [Vec<usize>; 3] {
    let baixos: Vec<String> = nomes.iter().map(|n| n.to_lowercase()).collect();
    let casa = |n: &str, chaves: &[&str]| chaves.iter().position(|c| n == *c || n.starts_with(&format!("{c} ")) || n.ends_with(&format!(" {c}")) || (c.len() > 4 && n.contains(c)));
    let escolher = |grupos: &[&[&str]]| -> Vec<usize> {
        let mut v: Vec<(usize, usize, usize)> = baixos.iter().enumerate()
            .filter(|(_, n)| !["uninstall", "desinstalar", "readme", "help", "ajuda", "manual"].iter().any(|r| n.contains(r)))
            .map(|(i, n)| grupos.iter().enumerate().find_map(|(g, c)| casa(n, c).map(|p| (g, p, i))).unwrap_or((9, 0, i))).collect();
        v.sort();
        v.into_iter().map(|x| x.2).take(6).collect()
    };
    [escolher(&[DE_VIDEO, DE_REDE, DE_USO]), escolher(&[DE_MUSICA, DE_REDE, DE_USO]), escolher(&[DE_REDE, DE_USO, DE_VIDEO])]
}

/* ------------------------------------------------------------------ */
/* Estado                                                             */
/* ------------------------------------------------------------------ */

/// O que o guia tem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Retomar, Conquistas, Dlss5, Guardados, Overlay, Capturar, Gravar, Fechar,
    Inicio, Biblioteca, Catalogo, Downloads, Amigos, Perfil, Conta, Volume, Mudo, EasyFps, Ventoinhas, Ajustes, Temas, Energia, Apps, Tarefas, Area,
    /* só no guia do Metro */
    Pontos, Atividade, Grupo, Mensagens, Conversas, Ultimo, Recentes, Video, Musica,
}

/// Como a faixa "meus jogos" está em ordem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ordem { Titulos, Recentes, MaisJogados }
impl Ordem {
    fn nome(self) -> &'static str { match self { Ordem::Titulos => "títulos", Ordem::Recentes => "jogados recentemente", Ordem::MaisJogados => "mais jogados" } }
    fn outra(self) -> Ordem { match self { Ordem::Titulos => Ordem::Recentes, Ordem::Recentes => Ordem::MaisJogados, Ordem::MaisJogados => Ordem::Titulos } }
}

/// As abas da página do jogo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parte { Geral, Detalhes, Extras, Galeria }

#[derive(Clone, Debug)]
pub struct Estado {
    aba: usize,
    /// O bloco em foco de cada aba.
    focos: [usize; 8],
    /// A página que está na tela; no meio da troca, entre duas.
    pos: Anima,
    /// O bloco em foco, o de antes, e há quanto tempo trocou.
    foco: (usize, usize),
    antes: (usize, usize),
    foco_t: f32,
    /// Há quanto tempo a aba social está aberta: as conquistas entram uma a uma.
    festa_t: f32,
    /// Os programas das abas de vídeo, música e aplicativos (posições em `ui.pc.apps`).
    pub(crate) programas: [Vec<usize>; 3],
    programas_de: usize,

    /* a faixa "meus jogos" */
    faixa: bool,
    faixa_nome: &'static str,
    faixa_itens: Vec<u32>,
    faixa_sel: usize,
    /// O jogo em foco: a lista refeita não tira o foco dele.
    faixa_jogo: u32,
    /// O foco no alto: 0 "mostrar", 1 "ordenar".
    faixa_alto: Option<usize>,
    ordem: Ordem,
    faixa_t: f32,
    faixa_pos: Anima,

    /* os fundos */
    fundos: Option<usize>,
    fundos_lista: Vec<(String, String)>,
    fundos_t: f32,

    /* o guia */
    guia_aba: usize,
    guia_sel: [usize; 4],
    no_guia: bool,
    guia_t: f32,
    guia_troca: (f32, f32),
    guia_linha: (usize, f32),
    /// As páginas que o guia abre: a Comunidade, o perfil e as conquistas.
    pub(crate) pag: x360_paginas::Estado,
    /// A placa já tem um quadro do avatar.
    pub(crate) avatar_pronto: bool,
    /// A lista da página de sistema aberta (`m360_painel.rs`).
    pub(crate) painel: m360_painel::Rolagem,

    /* a página do jogo */
    pub(crate) parte: Parte,
    pub(crate) botao: usize,
    pub(crate) extra: usize,
    pub(crate) descricao: usize,
    pub(crate) descricao_fim: Cell<usize>,
    pub(crate) ficha_t: f32,
    pub(crate) parte_t: (f32, f32),
    botao_t: (usize, usize, f32),
}

const FAZ_TEMPO: f32 = 99.0;

impl Default for Estado {
    fn default() -> Self {
        Estado {
            aba: INICIO, focos: [0; 8], pos: Anima::em(INICIO as f32), foco: (INICIO, 0), antes: (INICIO, 0), foco_t: FAZ_TEMPO, festa_t: 0.0,
            programas: Default::default(), programas_de: usize::MAX,
            faixa: false, faixa_nome: TODOS, faixa_itens: Vec::new(), faixa_sel: 0, faixa_jogo: u32::MAX, faixa_alto: None, ordem: Ordem::Titulos, faixa_t: 0.0, faixa_pos: Anima::em(0.0),
            fundos: None, fundos_lista: Vec::new(), fundos_t: 0.0,
            guia_aba: G_CASA, guia_sel: [0; 4], no_guia: false, guia_t: 0.0, guia_troca: (FAZ_TEMPO, 1.0), guia_linha: (0, FAZ_TEMPO), pag: Default::default(), avatar_pronto: false, painel: Default::default(),
            parte: Parte::Geral, botao: 0, extra: 0, descricao: 0, descricao_fim: Cell::new(0), ficha_t: 0.0, parte_t: (FAZ_TEMPO, 1.0), botao_t: (0, 0, FAZ_TEMPO),
        }
    }
}

/// O avatar que a tela mostra agora: na aba social, no perfil ou no editor.
pub fn avatar_a_vista(ui: &UiState, vivo: bool) -> Option<crate::avatar::Pedido> {
    if ui.tema != crate::temas::Tema::Xbox360 { return None; }
    let e = &ui.x360;
    let na_aba = ui.screen == Screen::Console && ui.console.page == Page::Home && !e.faixa && (e.aba == SOCIAL || (e.pos.v() - SOCIAL as f32).abs() < 0.99);
    let (giro, vista) = x360_paginas::avatar_a_vista(ui).or(na_aba.then_some((0.0, crate::avatar::Vista::Festa)))?;
    Some(crate::avatar::Pedido { giro, vista, vivo })
}

/// O guia aberto: o menu rápido deste tema.
pub fn no_guia(ui: &UiState) -> bool {
    ui.screen == Screen::Console && ui.console.page == Page::Quick
}

/// O jogo em foco no Início (na faixa ou num bloco).
pub fn jogo_em_foco(ui: &UiState) -> Option<u32> {
    let e = &ui.x360;
    if e.faixa { return e.faixa_itens.get(e.faixa_sel).copied().filter(|_| e.faixa_alto.is_none()); }
    match blocos(ui, e.aba).get(e.focos[e.aba]).map(|b| b.alvo) { Some(Alvo::Jogo(g) | Alvo::Jogar(g)) => Some(g), _ => None }
}

/// O jogo do bloco grande: a arte dele vai inteira para a placa.
pub fn destaque(ui: &UiState) -> u32 {
    let e = &ui.x360;
    // Nas outras abas fica o do Início: voltar a ele não espera a arte de novo.
    let aba = if e.aba == JOGOS { JOGOS } else { INICIO };
    blocos(ui, aba).iter().find_map(|b| match b.alvo { Alvo::Jogo(g) if b.r[3] > 190.0 => Some(g), _ => None }).unwrap_or(u32::MAX)
}

/// A faixa refeita: a lista dela na ordem escolhida, com o foco no mesmo jogo.
fn refazer_faixa(ui: &mut UiState) {
    let nome = ui.x360.faixa_nome;
    let mut v = lista(ui, nome).to_vec();
    let por = match ui.x360.ordem { Ordem::Titulos => None, Ordem::Recentes => Some(RECENTES), Ordem::MaisJogados => Some(MAIS) };
    if let Some(por) = por {
        let vez: std::collections::HashMap<u32, usize> = lista(ui, por).iter().enumerate().map(|(n, &g)| (g, n)).collect();
        v.sort_by_key(|g| vez.get(g).copied().unwrap_or(usize::MAX));
    } else if matches!(nome, RECENTES | MAIS) {
        let vez: std::collections::HashMap<u32, usize> = lista(ui, TODOS).iter().enumerate().map(|(n, &g)| (g, n)).collect();
        v.sort_by_key(|g| vez.get(g).copied().unwrap_or(usize::MAX));
    }
    let e = &mut ui.x360;
    if v.get(e.faixa_sel) != Some(&e.faixa_jogo) {
        if let Some(p) = v.iter().position(|&g| g == e.faixa_jogo) { e.faixa_sel = p; }
    }
    e.faixa_sel = e.faixa_sel.min(v.len().saturating_sub(1));
    e.faixa_jogo = v.get(e.faixa_sel).copied().unwrap_or(u32::MAX);
    e.faixa_itens = v;
}

fn abrir_faixa(ui: &mut UiState, nome: &'static str) {
    let e = &mut ui.x360;
    (e.faixa, e.faixa_nome, e.faixa_sel, e.faixa_jogo, e.faixa_alto, e.faixa_t) = (true, nome, 0, u32::MAX, None, 0.0);
    e.ordem = match nome { RECENTES => Ordem::Recentes, MAIS => Ordem::MaisJogados, _ => Ordem::Titulos };
    e.faixa_pos.pular(0.0);
    refazer_faixa(ui);
}

/// O Início apareceu, ou as listas foram refeitas: o foco nunca fica num lugar que sumiu.
pub fn chegar(ui: &mut UiState) {
    if ui.x360.programas_de != ui.pc.apps.len() {
        let nomes: Vec<String> = ui.pc.apps.iter().map(|a| a.nome.clone()).collect();
        (ui.x360.programas, ui.x360.programas_de) = (separar_programas(&nomes), nomes.len());
    }
    let aba = ui.x360.aba.min(ABAS.len() - 1);
    let quantos = blocos(ui, aba).len();
    ui.x360.aba = aba;
    ui.x360.focos[aba] = ui.x360.focos[aba].min(quantos.saturating_sub(1));
    if ui.x360.faixa { refazer_faixa(ui); }
}

/// Os jogos de que vale ter o cartão: os dos blocos, e os da faixa em volta do foco.
pub fn a_vista(ui: &UiState) -> Vec<u32> {
    // O do disco, os seis do Início e os seis da aba de jogos.
    do_disco(ui).2.into_iter().chain(dos_blocos(ui).into_iter().take(12)).collect()
}

/// Os jogos de que vale ter a capa: os da faixa em volta do foco.
pub fn capas(ui: &UiState) -> &[u32] {
    let e = &ui.x360;
    if !e.faixa { return &[]; }
    let n = e.faixa_itens.len();
    &e.faixa_itens[e.faixa_sel.saturating_sub(8).min(n)..(e.faixa_sel + 16).min(n)]
}

/// O que o foco é agora, para o som saber o que mudou (`xboxish::ouvido`).
pub fn pulso(ui: &UiState) -> u64 {
    let e = &ui.x360;
    let partes = [
        e.focos[e.aba.min(7)], e.faixa_sel, e.faixa_alto.map_or(0, |a| a + 1), e.faixa_nome.len() + e.ordem as usize * 100, e.fundos.map_or(0, |s| s + 1),
        if no_guia(ui) { e.guia_sel[e.guia_aba.min(G_AJUSTES)] } else { 0 }, e.botao, e.extra, e.descricao, e.parte as usize, x360_paginas::marca(ui) as usize, m360_painel::marca(ui) as usize,
    ];
    partes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &p| (h ^ p as u64).wrapping_mul(0x100_0000_01b3))
}

/// A aba de agora, no Início ou no guia.
pub fn aba_de_agora(ui: &UiState) -> (u8, usize) {
    if no_guia(ui) { (12, ui.x360.guia_aba) } else { (11, ui.x360.aba) }
}

/// Quantos painéis há por cima da página do Início.
pub fn camadas(ui: &UiState) -> u8 {
    if x360_paginas::aberta(ui) { return x360_paginas::camadas(ui); }
    if ui.screen != Screen::Console || ui.console.page != Page::Home { return 0; }
    ui.x360.faixa as u8 + ui.x360.fundos.is_some() as u8
}

/// Avança o que o tempo muda. Devolve se ainda há o que andar.
pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    let pagina = x360_paginas::animar(ui, dt) | m360_painel::animar(ui, dt);
    let guia = no_guia(ui);
    let console = ui.screen == Screen::Console;
    let em_pagina_do_guia = console && !matches!(ui.console.page, Page::Home | Page::Quick | Page::Switcher | Page::Tarefas | Page::Apps);
    let no_inicio = console && ui.console.page == Page::Home;
    let parado = ui.motion.reduced;
    let n_faixa = ui.x360.faixa_sel as f32;
    let e = &mut ui.x360;
    let dt = if parado { FAZ_TEMPO } else { dt };

    // O guia abre sempre na aba do meio; voltando de uma página dele, na linha de onde saiu.
    if guia && !e.no_guia { (e.guia_aba, e.guia_sel, e.guia_t) = (G_CASA, [0; 4], 0.0); }
    e.no_guia = guia || em_pagina_do_guia || (e.no_guia && !console);
    let mut anda = false;
    let mut correr = |t: &mut f32, fim: f32, vale: bool| {
        if vale && *t < fim { *t += dt; anda = true; }
    };
    correr(&mut e.guia_t, 0.65, guia);
    correr(&mut e.guia_troca.0, 0.2, guia);
    correr(&mut e.guia_linha.1, 0.12, guia);
    if ui.screen != Screen::Detail {
        (e.parte, e.botao, e.extra, e.descricao, e.ficha_t) = (Parte::Geral, 0, 0, 0, 0.0);
    } else {
        correr(&mut e.ficha_t, 0.45, true);
        correr(&mut e.parte_t.0, 0.2, true);
        correr(&mut e.botao_t.2, 0.16, true);
    }
    if e.faixa { correr(&mut e.faixa_t, 0.45, no_inicio); }
    if e.fundos.is_some() { correr(&mut e.fundos_t, 0.32, no_inicio); }

    if e.pos.alvo() != e.aba as f32 { e.pos.ir(e.aba as f32, 0.52, curva_da_pagina); }
    if no_inicio { anda |= e.pos.passar(dt); }
    let agora = (e.aba, e.focos[e.aba.min(7)]);
    if agora != e.foco { (e.antes, e.foco, e.foco_t) = (e.foco, agora, 0.0); }
    if e.foco_t < FOCO_DURA && no_inicio { e.foco_t += dt; anda = true; }
    if e.aba != SOCIAL { e.festa_t = 0.0; } else if e.festa_t < 0.9 && no_inicio { e.festa_t += dt; anda = true; }

    // A faixa: cinco cartões à vista, e o foco anda até a ponta antes de ela rolar.
    let (de, cabem) = (e.faixa_pos.alvo(), 5.0);
    let para = if n_faixa < de { n_faixa } else if n_faixa > de + cabem - 1.0 { n_faixa - cabem + 1.0 } else { de };
    let para = para.min((e.faixa_itens.len() as f32 - cabem).max(0.0));
    if para != de { e.faixa_pos.ir(para, 0.23, sai); }
    if no_inicio { anda |= e.faixa_pos.passar(dt); }
    anda || pagina
}

/// Uma curva dada por pontos igualmente espaçados, medidos quadro a quadro no console.
fn pelos_pontos(v: &[f32], x: f32) -> f32 {
    let p = x.clamp(0.0, 1.0) * (v.len() - 1) as f32;
    let k = (p as usize).min(v.len() - 2);
    mistura(v[k], v[k + 1], p - k as f32)
}

/// A página do console: arranca, faz quatro quintos do caminho em 0,2 s e assenta devagar.
fn curva_da_pagina(x: f32) -> f32 {
    pelos_pontos(&[0.0, 0.046, 0.20, 0.438, 0.644, 0.771, 0.906, 0.94, 0.962, 0.9755, 0.985, 0.9936, 0.996, 1.0], x)
}

/// Quanto dura a troca do foco: o bloco novo cresce enquanto o outro volta.
const FOCO_DURA: f32 = 0.28;
fn foco_chega(t: f32) -> f32 { pelos_pontos(&[0.0, 0.12, 0.25, 0.43, 0.75, 0.81, 0.94, 1.0], t / FOCO_DURA) }
fn foco_sai(t: f32) -> f32 { 1.0 - pelos_pontos(&[0.0, 0.25, 0.43, 0.62, 0.88, 0.94, 1.0, 1.0], t / FOCO_DURA) }

/* ------------------------------------------------------------------ */
/* O controle no Início                                               */
/* ------------------------------------------------------------------ */

fn ir_para_aba(ui: &mut UiState, aba: usize) {
    if aba < ABAS.len() { ui.x360.aba = aba; }
    chegar(ui);
}

/// Troca de aba pela seta: o foco cai no bloco da borda por onde se entrou, na mesma altura.
fn passar_de_pagina(ui: &mut UiState, dx: i32) -> bool {
    let aba = ui.x360.aba as i32 + dx;
    if !(0..ABAS.len() as i32).contains(&aba) { return false; }
    let meio = |r: [f32; 4]| r[1] + r[3] * 0.5;
    let y = blocos(ui, ui.x360.aba).get(ui.x360.focos[ui.x360.aba]).map_or(360.0, |b| meio(b.r));
    ir_para_aba(ui, aba as usize);
    let v = blocos(ui, aba as usize);
    let borda = |b: &Bloco| if dx > 0 { b.r[0] } else { -(b.r[0] + b.r[2]) };
    let primeira = v.iter().map(borda).fold(f32::MAX, f32::min);
    let achado = v.iter().enumerate().filter(|(_, b)| borda(b) < primeira + 60.0)
        .min_by(|a, b| (meio(a.1.r) - y).abs().total_cmp(&(meio(b.1.r) - y).abs())).map(|x| x.0);
    if let Some(k) = achado { ui.x360.focos[aba as usize] = k; }
    true
}

/// Uma página do console aberta daqui: o B dela volta direto para o Início.
pub(crate) fn direto(ui: &mut UiState, p: Page) {
    ui.console.open(p);
    ui.console.direto_do_inicio = true;
}

pub(crate) fn agir(ui: &mut UiState, alvo: Alvo) -> Action {
    match alvo {
        Alvo::Bandeja if jogando(ui) => return Action::Resume,
        // O disco daqui são os jogos dos consoles; sem nenhum, a biblioteca inteira.
        Alvo::Bandeja => { let nome = if lista(ui, CLASSICOS).is_empty() { TODOS } else { CLASSICOS }; abrir_faixa(ui, nome); }
        Alvo::Pinos => abrir_faixa(ui, FAVORITOS),
        Alvo::Recentes => abrir_faixa(ui, RECENTES),
        Alvo::MeusJogos => abrir_faixa(ui, TODOS),
        Alvo::MaisJogados => abrir_faixa(ui, MAIS),
        Alvo::Jogo(jogo) => return Action::Abrir { jogo, jogar: false },
        Alvo::Jogar(jogo) => return Action::Abrir { jogo, jogar: true },
        Alvo::Amigos => return conversas(ui, 0),
        Alvo::Atividade => return fazer(ui, Item::Atividade),
        Alvo::Fundos => {
            let lista: Vec<(String, String)> = std::iter::once((String::new(), "Padrão".to_string())).chain(dashx::fundos(ui.tema)).collect();
            let atual = dashx::fundo_escolhido();
            let e = &mut ui.x360;
            (e.fundos, e.fundos_lista, e.fundos_t) = (Some(lista.iter().position(|f| f.0 == atual).unwrap_or(0)), lista, 0.0);
        }
        Alvo::Entrar if ui.gamertag.is_some() => return perfil(ui, true),
        Alvo::Entrar => return secao(ui, SettingsSection::Xbox),
        Alvo::Apps => { direto(ui, Page::Apps); return Action::ListaDeApps; }
        Alvo::App(i) => return if i < ui.pc.apps.len() { Action::AbrirApp(i) } else { Action::None },
        Alvo::Catalogo => return Action::Catalogue,
        Alvo::Downloads => return Action::Downloads,
        Alvo::Buscar => return Action::Buscar,
        Alvo::Perfil => return perfil(ui, true),
        Alvo::Secao(s) => return secao(ui, s),
        Alvo::Desligar => { direto(ui, Page::Power); }
    }
    Action::None
}

pub(crate) fn secao(ui: &mut UiState, s: SettingsSection) -> Action {
    ui.settings_section = SettingsSection::ALL.iter().position(|&t| t == s).unwrap_or(0);
    ui.settings_action = 0;
    Action::Settings
}

/// Um passo do controle no Início. `menu`: o Start (o ≡). `aberto`: o jogo em foco é o que
/// está rodando.
pub fn passo(ui: &mut UiState, i: Input, menu: bool, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    chegar(ui);
    if ui.x360.fundos.is_some() { return passo_dos_fundos(ui, i); }
    if ui.x360.faixa { return passo_da_faixa(ui, i, menu, aberto); }

    // Os botões de cima e os gatilhos trocam de aba.
    let troca = (i.tab_next || i.filter_next) as i32 - (i.tab_prev || i.filter_prev) as i32;
    if troca != 0 {
        ir_para_aba(ui, (ui.x360.aba as i32 + troca).clamp(0, ABAS.len() as i32 - 1) as usize);
        return Action::None;
    }
    if i.back {
        ir_para_aba(ui, INICIO);
        return Action::None;
    }
    let (dx, dy) = (i.right as i32 - i.left as i32, i.down as i32 - i.up as i32);
    if dx != 0 || dy != 0 {
        for _ in 0..dx.unsigned_abs().min(8) {
            let aba = ui.x360.aba;
            match vizinho(&blocos(ui, aba), ui.x360.focos[aba], dx.signum(), 0) {
                Some(k) => ui.x360.focos[aba] = k,
                // A seta segurada para na página nova: ninguém passa por três abas sem ver.
                None => { passar_de_pagina(ui, dx.signum()); break; }
            }
        }
        for _ in 0..dy.unsigned_abs().min(8) {
            let aba = ui.x360.aba;
            if let Some(k) = vizinho(&blocos(ui, aba), ui.x360.focos[aba], 0, dy.signum()) { ui.x360.focos[aba] = k; }
        }
        return Action::None;
    }
    let alvo = blocos(ui, ui.x360.aba).get(ui.x360.focos[ui.x360.aba]).map(|b| b.alvo);
    match alvo {
        Some(a) if i.accept => agir(ui, a),
        Some(Alvo::Jogo(_)) if i.alternate && aberto => Action::Resume,
        Some(Alvo::Jogo(jogo)) if i.alternate => Action::Abrir { jogo, jogar: true },
        Some(Alvo::Bandeja) if i.alternate && jogando(ui) => { direto(ui, Page::Confirm(PowerAction::CloseGame)); Action::None }
        Some(Alvo::Jogar(jogo)) if i.alternate || menu => Action::Abrir { jogo, jogar: false },
        Some(Alvo::Jogo(jogo)) if menu => Action::Abrir { jogo, jogar: false },
        _ if menu => Action::Settings,
        _ => Action::None,
    }
}

/// Quantos cartões um gatilho pula na faixa.
const PULO: i64 = 10;

fn passo_da_faixa(ui: &mut UiState, i: Input, menu: bool, aberto: bool) -> Action {
    if i.back {
        if ui.x360.faixa_alto.take().is_none() { ui.x360.faixa = false; }
        return Action::None;
    }
    let outra = i.tab_next as i32 - i.tab_prev as i32;
    if outra != 0 { mostrar_outra(ui, outra); return Action::None; }
    if let Some(k) = ui.x360.faixa_alto {
        // As duas ficam lado a lado: a seta anda entre elas, o A troca, e embaixo estão os jogos.
        let k = (k + i.right as usize).min(1).saturating_sub(i.left as usize);
        ui.x360.faixa_alto = (i.down == 0).then_some(k);
        if i.accept && i.down == 0 { if k == 0 { mostrar_outra(ui, 1); } else { mudar_ordem(ui); } }
        return Action::None;
    }
    if i.up > 0 { ui.x360.faixa_alto = Some(0); return Action::None; }
    let anda = i.right as i64 - i.left as i64 + PULO * (i.filter_next as i64 - i.filter_prev as i64) + PULO * (i.pagina_baixo as i64 - i.pagina_cima as i64);
    let e = &mut ui.x360;
    if anda != 0 {
        let fim = e.faixa_itens.len().saturating_sub(1) as i64;
        e.faixa_sel = (e.faixa_sel as i64 + anda).clamp(0, fim) as usize;
        e.faixa_jogo = e.faixa_itens.get(e.faixa_sel).copied().unwrap_or(u32::MAX);
        return Action::None;
    }
    match e.faixa_itens.get(e.faixa_sel).copied() {
        Some(_) if i.alternate && aberto => Action::Resume,
        Some(jogo) if i.accept || i.alternate || menu => Action::Abrir { jogo, jogar: i.alternate },
        None if menu => Action::Settings,
        _ => Action::None,
    }
}

fn mostrar_outra(ui: &mut UiState, passo: i32) {
    let n = ui.x360_listas.len() as i32;
    if n == 0 { return; }
    let k = ui.x360_listas.iter().position(|l| l.0 == ui.x360.faixa_nome).map_or(0, |k| (k as i32 + passo).rem_euclid(n));
    let alto = ui.x360.faixa_alto;
    let t = ui.x360.faixa_t;
    abrir_faixa(ui, ui.x360_listas[k as usize].0);
    // A lista troca no lugar: a entrada da faixa não se repete.
    (ui.x360.faixa_alto, ui.x360.faixa_t) = (alto, t);
}

fn mudar_ordem(ui: &mut UiState) {
    let e = &mut ui.x360;
    (e.ordem, e.faixa_sel, e.faixa_jogo) = (e.ordem.outra(), 0, u32::MAX);
    refazer_faixa(ui);
}

fn passo_dos_fundos(ui: &mut UiState, i: Input) -> Action {
    let Some(sel) = ui.x360.fundos else { return Action::None };
    let fim = ui.x360.fundos_lista.len().saturating_sub(1);
    let sel = (sel + i.down as usize).min(fim).saturating_sub(i.up as usize);
    ui.x360.fundos = Some(sel);
    if i.accept { escolher_fundo(ui, sel); }
    if i.accept || i.back { ui.x360.fundos = None; }
    Action::None
}

fn escolher_fundo(ui: &mut UiState, sel: usize) {
    if let Some(f) = ui.x360.fundos_lista.get(sel).filter(|_| dashx::ligado(ui.tema)) {
        dashx::escolher_fundo(&f.0);
        ui.pacote.imagens = dashx::carimbo(ui.tema);
    }
}

/* ------------------------------------------------------------------ */
/* O desenho do Início                                                */
/* ------------------------------------------------------------------ */

fn imagens(ui: &UiState) -> Option<&Imagens> {
    ui.ps5_folha.as_ref().and_then(|o| o.metro.as_deref())
}

/// Um dos desenhos, com o meio em (`cx`, `cy`); `k` encolhe os nossos (o do canto é menor).
fn desenho(p: &mut Pano, i: Ico, cx: f32, cy: f32, k: f32, op: f32) {
    let Some(m) = imagens(p.ui()) else { return };
    let o = &ICOS[i as usize];
    match (m.icones[i as usize], o.nosso) {
        (Some(l), _) => { let lado = o.caixa.0; p.imagem(l, cx - lado * 0.5, cy - lado * 0.5, lado, lado, op); }
        (None, Some(d)) => nosso(p, d, cx, cy, m360_icones::CAIXA * k, op),
        _ => {}
    }
}

/// Um dos nossos, numa caixa de `lado`.
pub(crate) fn nosso(p: &mut Pano, d: D, cx: f32, cy: f32, lado: f32, op: f32) {
    if let Some(l) = imagens(p.ui()).and_then(|m| m.nossos[d as usize]) { p.imagem(l, cx - lado * 0.5, cy - lado * 0.5, lado, lado, op); }
}

/// O verde dos blocos, chapado.
pub(crate) fn verde(p: &mut Pano, x: f32, y: f32, w: f32, h: f32) { p.ret(x, y, w, h, 0.0, VERDE); }

/// O claro do bloco em foco, por cima do que ele tem.
pub(crate) fn brilho(p: &mut Pano, x: f32, y: f32, w: f32, h: f32, op: f32) {
    if op > 0.01 { if let Some(m) = imagens(p.ui()) { p.folha(m.brilho.dentro(), x, y, w, h, op); } }
}

/// O fundo de uma das telas do original, cobrindo a tela inteira.
pub(crate) fn papel(p: &mut Pano, tela: dashx::Tela) {
    let r = p.t.r;
    let (w, h) = (r.w * r.s, r.h * r.s);
    let Some(m) = imagens(p.ui()) else { p.t.list.rect(0.0, 0.0, w, h, argb(0xff666b6d), 0.0); return };
    let k = dashx::TELAS.iter().position(|t| t.0 == tela).unwrap_or(0);
    match m.fundos[k] {
        Some(l) => {
            p.t.list.folha(0.0, 0.0, w, h, cobrir(l.dentro(), 16.0 / 9.0, w / h.max(1.0)), 1.0);
            p.tudo(alpha(PRETO, 0.2));
        }
        None => p.t.list.folha(0.0, 0.0, w, h, m.padrao.dentro(), 1.0),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| corpo_do_inicio(&mut Pano::novo(list, atlas, fonts, ui, w, h), lib, true));
}

/// `vivo`: o Início é a tela da frente (no guia, ele fica por baixo).
pub(crate) fn corpo_do_inicio(p: &mut Pano, lib: &Library, vivo: bool) {
    let ui = p.ui();
    if ui.x360.faixa {
        papel(p, dashx::Tela::Jogos);
        faixa(p, lib, vivo);
        return;
    }
    papel(p, dashx::Tela::Inicio);
    let pos = ui.x360.pos.v();
    for aba in (0..ABAS.len()).filter(|&a| a != ui.x360.aba).chain([ui.x360.aba]) {
        let d = aba as f32 - pos;
        if d.abs() < 2.0 { pagina(p, lib, aba, d, vivo); }
    }
    cabecalho(p, vivo);
    rodape(p, vivo);
    if ui.x360.fundos.is_some() { menu_dos_fundos(p); }
}

/// Onde a página está quando falta `d` para ela ser a da frente: ela desliza uma tela inteira,
/// e em repouso espia 104 na borda.
fn deslize(aba: usize, d: f32) -> f32 {
    let (ini, fim) = LADOS[aba];
    if d == 0.0 { return 0.0; }
    let espia = if d < 0.0 { ESPIA - fim } else { 1280.0 - ESPIA - ini };
    if d.abs() <= 1.0 { espia * d.abs() } else { espia + (d.abs() - 1.0) * 1280.0 * d.signum() }
}

fn pagina(p: &mut Pano, lib: &Library, aba: usize, d: f32, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    let ox = p.ox;
    let dx = deslize(aba, d);
    p.ox += dx;
    let de = p.marca();
    let b = blocos(ui, aba);
    let na_frente = aba == e.aba;
    let longe = d.abs().min(1.0);
    if aba == BING { o_bing(p, lib); }
    if aba == SOCIAL { festa(p); }
    // O em foco vai por último: ele cresce por cima dos vizinhos.
    let foco = e.focos[aba].min(b.len().saturating_sub(1));
    for k in (0..b.len()).filter(|&k| k != foco).chain([foco]) {
        let Some(bl) = b.get(k) else { continue };
        let cresce = if (aba, k) == e.foco { foco_chega(e.foco_t) } else if (aba, k) == e.antes { foco_sai(e.foco_t) } else { 0.0 };
        desenhar_bloco(p, lib, bl, if na_frente { cresce } else { 0.0 }, longe);
        if vivo && na_frente && e.fundos.is_none() {
            p.alvo_foco(bl.r[0], bl.r[1], bl.r[2], bl.r[3], k == foco, |ui, i| { let a = ui.x360.aba; ui.x360.focos[a] = i; }, k);
        }
    }
    p.apagar(de, 0.0, 0.0, 1.0 - 0.49 * longe);
    p.ox = ox;
    // A página que espia troca de aba no clique.
    if vivo && !na_frente && d.abs() <= 1.0 && e.fundos.is_none() {
        let (ini, fim) = p.lados();
        let (x, w) = if d < 0.0 { (ini, ESPIA - ini) } else { (1280.0 - ESPIA, fim - 1280.0 + ESPIA) };
        p.alvo_agir(x, 177.0, w, 400.0, ir_para_aba, aba);
    }
}

/// A legenda dos blocos: a letra, o espaço entre elas e a altura de uma linha.
const LEGENDA: (pano360::Fam, f32) = (Dash, 18.67);
const LEG_LINHA: f32 = 24.7;

/// `longe`: quanto falta para a página ser a da frente. A que espia fica mais escura, e os
/// desenhos e as letras dela, mais fracos.
fn desenhar_bloco(p: &mut Pano, lib: &Library, b: &Bloco, cresce: f32, longe: f32) {
    let [x, y, w, h] = b.r;
    let busca = b.cara == Cara::Busca;
    if cresce > 0.0 && !busca {
        (p.px, p.py, p.e) = (x + w * 0.5, y + h * 0.5, 1.0 + CRESCE * cresce);
        p.sombra_do_foco(x, y, w, h, cresce);
    }
    let fraco = 1.0 - 0.23 * longe;
    let cor = alpha(CLARO, fraco);
    let max = w - 18.0;
    let titulo = |g: u32| if (g as usize) < lib.len() { lib.title(g as usize) } else { "" };
    let (mut nome, mut linhas) = (b.nome.clone(), 1);
    match b.cara {
        Cara::Cartao(_) | Cara::Texto(_) | Cara::Lista => return cartao_claro(p, lib, b, cresce, longe),
        Cara::Icone(ico) | Cara::Canto(ico) => {
            p.ret(x, y, w, h, 0.0, mistura_cor(VERDE, argb(0xff006e00), longe));
            brilho(p, x, y, w, h, cresce);
            match b.cara {
                Cara::Canto(_) => { let (dx, dy, k) = no_canto(ico); desenho(p, ico, x + w - dx, y + dy, k, fraco); }
                _ => desenho(p, ico, x + w * 0.5 - 0.4, y + if h > 150.0 { 88.3 } else { 55.1 }, 1.0, fraco),
            }
            linhas = 2;
        }
        Cara::App => {
            p.desce(x, y, w, h, argb(0xff3b4144), argb(0xff1b1f21));
            let lado = if h > 200.0 { 120.0 } else { 58.0 };
            let (cx, cy) = (x + w * 0.5, y + (h - 32.0) * 0.5);
            let slot = match b.alvo { Alvo::App(k) => p.ui().pc.apps.get(k).map_or(-1, |a| a.slot), _ => -1 };
            if slot >= 0 {
                let r = [p.x(cx - lado * 0.5), p.y(cy - lado * 0.5), p.l(lado)];
                p.t.list.icone_solto(r[0], r[1], r[2], slot as u32);
            } else { nosso(p, D::Apps, cx, cy, lado, fraco); }
        }
        Cara::Busca => {
            p.ret(x, y, w, h, 0.0, argb(0xa6202224));
            if cresce > 0.0 { p.borda(x, y, w, h, 0.0, NADA, alpha(CLARO, cresce), 3.0); }
            p.dash((DashLeve, 32.0), x + 20.0, y + 42.0, "buscar", alpha(CLARO, 0.6 * fraco));
            nosso(p, D::Lupa, x + w - 35.0, y + h * 0.5, 38.0, fraco);
            return;
        }
        Cara::Arte(g) | Cara::Disco(g) => {
            let ui = p.ui();
            p.arte(lib, g, x, y, w, h, 1.0);
            // O bloco grande tem a arte inteira do jogo, quando ela já chegou.
            if h > 190.0 && destaque(ui) == g {
                let v = ui.motion.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
                if v > 0.001 {
                    let r = [p.x(x), p.y(y), p.l(w), p.l(h)];
                    p.t.list.arte_cheia(r[0], r[1], r[2], r[3], v);
                }
            }
            if nome.is_empty() { nome = if matches!(b.alvo, Alvo::Jogar(_)) { format!("Jogar {}", titulo(g)) } else { titulo(g).to_string() }; }
            // Só o grande e o do disco têm duas linhas.
            linhas = if w > 300.0 || matches!(b.cara, Cara::Disco(_)) { 2 } else { 1 };
        }
    }
    let texto = p.quebra_dash(LEGENDA, &nome, max, linhas);
    let pe = y + h - 9.0;
    if !matches!(b.cara, Cara::Icone(_) | Cara::Canto(_)) {
        let alto = 32.0 + LEG_LINHA * texto.len().saturating_sub(1) as f32;
        p.ret(x, y + h - alto, w, alto, 0.0, alpha(PRETO, 0.64));
        brilho(p, x, y, w, h, cresce);
        if matches!(b.cara, Cara::Disco(_)) { nosso(p, D::Disco, x + w - 27.0, y + 26.0, 53.0, fraco); }
    }
    for (n, li) in texto.iter().enumerate() { p.dash(LEGENDA, x + 9.8, pe - LEG_LINHA * (texto.len() - 1 - n) as f32, li, cor); }
    p.e = 1.0;
}

/// Um dos cartões claros da aba de jogos: a capa com o nome, o nome com o que dizer dele, ou o
/// controle que abre a lista dos mais jogados.
fn cartao_claro(p: &mut Pano, lib: &Library, b: &Bloco, cresce: f32, longe: f32) {
    let ([x, y, w, h], fraco) = (b.r, 1.0 - 0.23 * longe);
    let tinta = |c: u32| alpha(argb(c), fraco);
    p.ret(x, y, w, h, 0.0, mistura_cor(argb(0xffebebeb), argb(0xffb4b4b4), longe));
    let titulo = |g: u32| if (g as usize) < lib.len() { lib.title(g as usize) } else { "" };
    match b.cara {
        Cara::Cartao(g) => {
            let i = g as usize;
            if i < lib.len() { p.capa(lib, i, x + 8.7, y + 9.0, 81.0, 111.5); }
            for (n, li) in p.quebra_dash(LEGENDA, titulo(g), w - 98.0 - 8.0, 4).iter().enumerate() { p.dash(LEGENDA, x + 98.0, y + 25.2 + 24.0 * n as f32, li, tinta(0xff484848)); }
        }
        Cara::Texto(g) => {
            let i = g as usize;
            let mut base = y + 25.2;
            let nome = p.quebra_dash(LEGENDA, titulo(g), w - 18.0, 2);
            for li in &nome { p.dash(LEGENDA, x + 9.4, base, li, tinta(0xff52b329)); base += 24.0; }
            let diz = if i >= lib.len() { String::new() } else if lib.minutes[i] > 0 { format!("{} de jogo até agora", tempo(lib.minutes[i])) } else if lib.instalado(i) { "Instalado e pronto para jogar".into() } else { "Na sua conta, ainda sem baixar".into() };
            for li in p.quebra_dash(LEGENDA, &diz, w - 18.0, 4 - nome.len()) { p.dash(LEGENDA, x + 9.4, base, &li, tinta(0xff484848)); base += 24.0; }
        }
        _ => {
            nosso(p, D::ControleCinza, x + 107.0, y + 55.0, 66.0, fraco);
            // O sinal de feito, no pé do controle.
            p.ret(x + 121.0, y + 57.0, 29.0, 29.0, 14.5, mistura_cor(argb(0xffebebeb), argb(0xffb4b4b4), longe));
            p.borda(x + 123.0, y + 59.0, 25.0, 25.0, 12.5, NADA, tinta(0xff6a6a6a), 2.6);
            p.glifo(icon::CHECK, x + 135.5, y + 71.5, 14.0, tinta(0xff6a6a6a));
            p.ret(x, y + h - 32.0, w, 32.0, 0.0, alpha(PRETO, 0.64));
            p.dash(LEGENDA, x + 9.8, y + h - 9.0, &b.nome, alpha(CLARO, fraco));
        }
    }
    brilho(p, x, y, w, h, cresce);
    p.e = 1.0;
}

/// Onde o desenho do canto fica, da borda da direita e do alto, e quanto ele encolhe: no console
/// o meio de cada um cai a 24 da borda, seja qual for o tamanho dele.
fn no_canto(i: Ico) -> (f32, f32, f32) {
    match i {
        Ico::Amigos => (20.1, 25.7, 0.6),
        Ico::Atividade => (24.1, 24.0, 0.6),
        Ico::Entrar => (24.4, 23.6, 0.64),
        _ => (23.8, 23.7, 0.56),
    }
}

fn mistura_cor(a: Color, b: Color, t: f32) -> Color { std::array::from_fn(|k| mistura(a[k], b[k], t)) }

/// A página do bing: o balão verde com uma sugestão, em cima da caixa.
fn o_bing(p: &mut Pano, lib: &Library) {
    let g = do_disco(p.ui()).2.or_else(|| vitrine(p.ui()).first().copied());
    let nome = g.filter(|&g| (g as usize) < lib.len()).map_or("um jogo".to_string(), |g| format!("“{}”", lib.title(g as usize)));
    let frase = p.corta_dash(LEGENDA, &format!("procure por {nome}"), 480.0);
    let w = p.mede_dash(LEGENDA, &frase) + 34.0;
    let fim = 962.0;
    p.ret(fim - w, 244.0, w, 37.0, 0.0, VERDE);
    // A ponta do balão, que desce até a caixa.
    for n in 0..18 { p.ret(fim - 21.0, 281.0 + n as f32, 10.0 * (1.0 - n as f32 / 18.0), 1.0, 0.0, VERDE); }
    p.dash(LEGENDA, fim - w + 17.0, 269.0, &frase, CLARO);
    p.dash((DashLeve, 48.0), LADOS[BING].0, 349.0, "bing", CLARO);
}

/// O Início está aberto: as imagens das últimas conquistas sobem já aqui, para estarem prontas
/// quando a pessoa chegar na aba social.
pub fn quer_ultimas(ui: &UiState) -> bool {
    ui.tema == crate::temas::Tema::Xbox360 && ui.screen == Screen::Console && ui.console.page == Page::Home
}

/// As artes de conquistas e jogos que este tema mostra fora do painel do perfil.
pub fn artes_de_fora(ui: &UiState) -> Option<Vec<String>> {
    if quer_ultimas(ui) { Some(ui.perfil.ultimas.clone()) } else { x360_paginas::artes_da_ficha(ui) }
}

/// A aba social ao lado dos blocos: quem está jogando, os pontos, as últimas conquistas e o convite.
fn festa(p: &mut Pano) {
    let ui = p.ui();
    if !ui.x360.avatar_pronto && matches!(crate::avatar::fase(), crate::avatar::Fase::Baixando(_) | crate::avatar::Fase::Falhou) {
        // Enquanto as peças do avatar não chegam, o desenho parado.
        if let Some(l) = imagens(ui).and_then(|m| m.icones[Ico::Avatares as usize]) { p.imagem(l, 440.0, 222.0, 300.0, 256.0, 0.96); }
    }
    // Tudo aqui é o console assentado, medido em 274,9 s da captura dele: a página chega maior e
    // volta, e as medidas de antes eram do meio dessa volta.
    p.dash((Dash, 28.7), 423.5, 244.7, ui.perfil.nome(ui.gamertag.as_deref()).unwrap_or("Xbox LIVE"), CLARO);
    let pontos = ui.perfil.pontos(&ui.gamerscore);
    if !pontos.is_empty() {
        let w = p.dash((DashLeve, 27.2), 424.0, 275.2, pontos, alpha(CLARO, 0.8));
        nosso(p, D::Pontos, 424.0 + w + 18.5, 264.3, 35.0, 0.85);
    }
    // As últimas conquistas, a mais nova primeiro.
    for (k, s) in ui.perfil.ultimas.iter().map(|u| ui.perfil.slot(u)).enumerate().filter(|&(_, s)| s >= 0) {
        // Cada uma nasce no lugar, uma depois da outra, na diagonal.
        let (col, lin) = ((k % 3) as f32, (k / 3) as f32);
        let nasce = sai(((ui.x360.festa_t - 0.3 - 0.055 * (col + lin) - 0.015 * lin) / 0.24).clamp(0.0, 1.0));
        if nasce <= 0.0 { continue; }
        let de = p.marca();
        let (cx, cy, l) = (441.8 + 33.9 * col, 308.7 + 33.9 * lin, 31.4 * nasce);
        let r = [p.x(cx - l * 0.5), p.y(cy - l * 0.5), p.l(l)];
        p.t.list.icon(r[0], r[1], r[2], r[2], s as u32, 0.0);
        p.apagar(de, 0.0, 0.0, nasce);
    }
    let amigos = ui.social.retrato.amigos.iter().filter(|a| a.online).count();
    let texto = match amigos {
        0 => "O Xbox é mais divertido com amigos.".to_string(),
        1 => "1 amigo está online agora.".to_string(),
        n => format!("{n} amigos estão online agora."),
    };
    for (n, li) in p.quebra_dash((DashLeve, 27.4), &texto, 290.0, 4).iter().enumerate() {
        p.dash((DashLeve, 27.4), 743.6, 338.1 + 38.0 * n as f32, li, alpha(CLARO, 0.8));
    }
    // O avatar fica na frente do nome e das conquistas, com os pés em 543.
    if ui.x360.avatar_pronto {
        let h = 413.3;
        let r = [p.x(574.0 - h * crate::avatar::ASPECTO * 0.5), p.y(193.3), p.l(h * crate::avatar::ASPECTO), p.l(h)];
        p.t.list.avatar(r, 1.0);
    }
}

/// Onde cada aba fica com a `aba` acesa: (a esquerda, a largura do nome). O lugar é o do nome
/// aceso, com o apagado no meio dele: acender não empurra os vizinhos. A fila anda para a
/// esquerda quando a acesa passa do meio, até a última encostar na margem.
fn lugares_das_abas(p: &Pano, aba: usize) -> [(f32, f32); 8] {
    const MARGEM: f32 = 1085.0;
    const FOLGA: f32 = 36.0;
    const INICIO_X: f32 = 153.1;
    let larg: [f32; 8] = std::array::from_fn(|k| p.mede_dash(letra_da_aba(true), ABAS[k]));
    let fim = INICIO_X + larg.iter().sum::<f32>() + FOLGA * 7.0;
    let meio = INICIO_X + larg[..aba].iter().sum::<f32>() + FOLGA * aba as f32 + larg[aba] * 0.5;
    let mut x = INICIO_X - (meio - 640.0).min(fim - MARGEM).max(0.0);
    std::array::from_fn(|k| { let de = x; x += larg[k] + FOLGA; (de, larg[k]) })
}

fn letra_da_aba(acesa: bool) -> (pano360::Fam, f32) { if acesa { (Dash, 32.0) } else { (DashLeve, 32.0) } }

fn cabecalho(p: &mut Pano, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    // O nome acende na hora; a fila anda com a página.
    let (daqui, pos) = (lugares_das_abas(p, e.aba), e.pos.v());
    let falta = (pos - e.aba as f32).abs().min(1.0);
    let de_la = lugares_das_abas(p, if falta > 0.0 { e.antes.0.min(ABAS.len() - 1) } else { e.aba });
    for (k, (x, w)) in daqui.into_iter().enumerate() {
        let x = mistura(x, de_la[k].0, falta);
        let l = letra_da_aba(k == e.aba);
        if k == e.aba { p.dash_com_sombra(l, x, 151.8, ABAS[k], CLARO, 0.3); }
        else { p.dash(l, x - 0.8 + (w - p.mede_dash(l, ABAS[k])) * 0.5, 151.3, ABAS[k], alpha(BRANCO, 0.33)); }
        if vivo && e.fundos.is_none() { p.alvo_agir(x - 8.0, 118.0, w + 16.0, 44.0, ir_para_aba, k); }
    }

    // Quem está jogando; na aba social, os amigos, as mensagens e os pontos.
    const FOTO: f32 = 1156.2;
    let l = (Dash, 18.4);
    foto(p, FOTO, 39.0, 32.0);
    let mut x = FOTO - 10.8;
    let pontos = ui.perfil.pontos(&ui.gamerscore);
    if e.aba == SOCIAL && !pontos.is_empty() {
        nosso(p, D::Pontos, x - 8.5, 55.8, 23.5, 1.0);
        x = p.dash_na_direita(l, x - 24.5, 62.0, pontos, CLARO);
        let online = ui.social.retrato.amigos.iter().filter(|a| a.online).count();
        for (d, n, larg) in [(D::Carta, x360_paginas::por_ler(ui), 20.0), (D::Pessoa, online, 13.0)] {
            x = p.dash_na_direita(l, x - 21.5, 62.0, &n.to_string(), CLARO) - 7.0;
            // A pessoa não está no meio da caixa dela.
            let (lado, dx) = if d == D::Carta { (27.7, 0.0) } else { (33.5, 2.3) };
            nosso(p, d, x - larg * 0.5 + dx, 55.0, lado, 1.0);
            x -= larg;
        }
    } else {
        x = p.dash_na_direita(l, x, 62.0, ui.gamertag.as_deref().unwrap_or("Entrar"), CLARO);
    }
    if vivo && e.fundos.is_none() {
        p.alvo_agir(x, 36.0, FOTO + 32.0 - x, 38.0, |ui, _| { let (a, k) = if ui.gamertag.is_some() { (AJUSTES, 1) } else { (SOCIAL, 3) }; ir_para_aba(ui, a); ui.x360.focos[a] = k; }, 0);
    }
}

/// A foto do jogador.
pub(crate) fn foto(p: &mut Pano, x: f32, y: f32, d: f32) {
    let r = [p.x(x), p.y(y), p.l(d)];
    p.ret(x, y, d, d, 0.0, VERDE);
    match p.ui().avatar {
        a if a >= 0 => p.t.list.icon(r[0], r[1], r[2], r[2], a as u32, 0.0),
        _ => p.glifo(icon::ACCOUNT, x + d * 0.5, y + d * 0.5, d * 0.62, BRANCO),
    }
}

/// As dicas de baixo, no lugar em que o console as põe.
pub(crate) fn dicas(p: &mut Pano, v: &[(Button, &str)]) { p.dicas_dash(92.7, 660.0, v); }

fn rodape(p: &mut Pano, vivo: bool) {
    let ui = p.ui();
    if !vivo || ui.x360.fundos.is_some() { return; }
    let e = &ui.x360;
    let mut v = vec![(Button::Accept, "Selecionar")];
    match blocos(ui, e.aba).get(e.focos[e.aba]).map(|b| b.alvo) {
        Some(Alvo::Jogo(_)) => v.push((Button::Alternate, "Jogar")),
        Some(Alvo::Jogar(_)) => v = vec![(Button::Accept, "Jogar"), (Button::Alternate, "Detalhes do jogo")],
        Some(Alvo::Bandeja) if jogando(ui) => v.push((Button::Alternate, "Fechar o jogo")),
        _ => {}
    }
    if e.aba != INICIO { v.push((Button::Back, "Início")); }
    dicas(p, &v);
    if ui.pc.apps.is_empty() && matches!(e.aba, VIDEO | MUSICA | APPS) {
        p.dash(LEGENDA, 385.0, 380.0, "Lendo os aplicativos do PC…", alpha(CLARO, 0.8));
    }
}

/* ---------------- a faixa "meus jogos" ---------------- */

/// O cartão da caixa do jogo: onde o primeiro começa, o passo de um ao outro e o tamanho.
pub(crate) const CARTAO_X: f32 = 100.6;
pub(crate) const CARTAO_Y: f32 = 181.6;
pub(crate) const CARTAO_PASSO: f32 = 228.0;
pub(crate) const CARTAO_W: f32 = 223.6;
pub(crate) const CARTAO_H: f32 = 397.4;

fn faixa(p: &mut Pano, lib: &Library, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    let t = e.faixa_t;
    let (ini, fim) = p.lados();

    /* o que está à mostra, e em que ordem: lado a lado, em cima dos cartões */
    let de = p.marca();
    for (n, (rotulo, valor)) in [("mostrar", e.faixa_nome.to_lowercase()), ("ordenar", e.ordem.nome().to_string())].into_iter().enumerate() {
        let x = 259.2 * n as f32;
        let foco = e.faixa_alto == Some(n);
        if foco { verde(p, x + 92.0, 97.0, 244.0, 65.0); brilho(p, x + 92.0, 97.0, 244.0, 65.0, 1.0); }
        nosso(p, D::Seta, x + 109.8, 114.0, 24.0, if foco { 1.0 } else { 0.85 });
        p.dash((Dash, 18.67), x + 123.5, 121.2, rotulo, alpha(CLARO, if foco { 1.0 } else { 0.85 }));
        let valor = p.corta_dash((DashLeve, 25.1), &valor, 230.0);
        p.dash((DashLeve, 25.1), x + 101.2, 151.4, &valor, alpha(CLARO, if foco { 1.0 } else { 0.8 }));
        if vivo { p.alvo_foco(x + 92.0, 97.0, 244.0, 65.0, foco, |ui, i| ui.x360.faixa_alto = Some(i), n); }
    }
    p.apagar(de, -24.0 * falta(t, 0.24, 0.04), 0.0, sai((t - 0.04) / 0.24));

    /* à direita: o nome da página, e em que jogo se está */
    let de = p.marca();
    const DIREITA: f32 = 1183.0;
    let titulo = match e.faixa_nome { TODOS => "Meus jogos", FAVORITOS => "Meus pins", RECENTES => "Recentes", outro => outro };
    p.dash_na_direita((Dash, 34.1), DIREITA, 113.2, titulo, CLARO);
    let n = e.faixa_itens.len();
    let conta = if n == 0 { "nenhum".to_string() } else { format!("{} de {n}", e.faixa_sel + 1) };
    p.dash_na_direita((Dash, 18.4), DIREITA, 142.0, &conta, CLARO);
    p.apagar(de, 42.0 * falta(t, 0.26, 0.06), 0.0, sai((t - 0.06) / 0.26));

    /* os cartões */
    let de = p.marca();
    if n == 0 {
        let frase = if e.faixa_nome == FAVORITOS { "Nenhum jogo favorito ainda. Na página de um jogo, escolha Favoritar e ele aparece aqui." } else { "Nenhum jogo aqui ainda." };
        for (k, li) in p.quebra_dash((DashLeve, 27.4), frase, 900.0, 3).iter().enumerate() { p.dash((DashLeve, 27.4), 101.2, 338.1 + 38.0 * k as f32, li, CLARO); }
    }
    let pos = e.faixa_pos.v();
    let meio = pos.max(0.0) as usize;
    let foco = Some(e.faixa_sel).filter(|&k| e.faixa_alto.is_none() && k < n);
    // O em foco por último: ele cresce por cima dos vizinhos.
    for k in (meio.saturating_sub(8)..(meio + 16).min(n)).filter(|&k| Some(k) != foco).chain(foco) {
        let x = CARTAO_X + (k as f32 - pos) * CARTAO_PASSO;
        if x <= ini - CARTAO_W || x >= fim { continue; }
        let g = e.faixa_itens[k] as usize;
        if g >= lib.len() { continue; }
        cartao(p, lib, g, x, foco == Some(k), 0.0);
        if vivo {
            p.alvo_foco(x, CARTAO_Y, CARTAO_W, CARTAO_H, foco == Some(k), |ui, i| {
                let e = &mut ui.x360;
                (e.faixa_alto, e.faixa_sel, e.faixa_jogo) = (None, i, e.faixa_itens.get(i).copied().unwrap_or(u32::MAX));
            }, k);
        }
    }
    p.apagar(de, 168.0 * falta(t, 0.36, 0.035), 0.0, sai((t - 0.035) / 0.2));

    if vivo {
        let de = p.marca();
        let mut v = vec![(Button::Accept, if e.faixa_alto.is_some() { "Trocar" } else { "Selecionar" }), (Button::Back, "Voltar")];
        if foco.is_some() { v.push((Button::Alternate, "Jogar")); }
        v.extend([(Button::LeftShoulder, ""), (Button::RightShoulder, "Mostrar"), (Button::LeftTrigger, ""), (Button::RightTrigger, "Rolar rápido")]);
        dicas(p, &v);
        p.apagar(de, 0.0, 28.0 * falta(t, 0.21, 0.145), sai((t - 0.145) / 0.21));
    }
}

/// O que o cartão diz de um jogo do Catálogo: a nota, quando a ordem é por ela, e o preço.
fn da_loja(ui: &UiState, lib: &Library, g: usize) -> String {
    let nota = match lib.selo[g] { 0 => String::new(), n if ui.ordem_catalogo == crate::listas::Ordem::Avaliacoes => format!("{n}%"), n => format!("Nota {n}") };
    let preco = crate::precos::valendo(&ui.precos, lib.appid[g]).map_or_else(String::new, |p| if p.desconto.is_empty() { p.agora.clone() } else { format!("{} ({})", p.agora, p.desconto) });
    let junto = [nota, preco].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · ");
    if junto.is_empty() { "No catálogo".into() } else { junto }
}

/// O cartão de um jogo: a capa, o nome, como ele está logo abaixo e, no canto, o controle de quem
/// já dá para jogar. `filme`: quanto do vídeo da loja já cobre a capa.
pub(crate) fn cartao(p: &mut Pano, lib: &Library, g: usize, x: f32, foco: bool, filme: f32) {
    const PAPEL: Color = argb(0xffeaeaea);
    const TINTA: Color = argb(0xff333333);
    const CINZA: Color = argb(0xff6b6b6b);
    if foco {
        (p.px, p.py, p.e) = (x + CARTAO_W * 0.5, CARTAO_Y + CARTAO_H * 0.5, 1.08);
        p.sombra_do_foco(x, CARTAO_Y, CARTAO_W, CARTAO_H, 1.0);
    }
    p.ret(x, CARTAO_Y, CARTAO_W, CARTAO_H, 0.0, PAPEL);
    p.capa(lib, g, x + 9.4, CARTAO_Y + 9.4, 204.6, 279.7);
    if filme > 0.0 {
        let r = [p.x(x + 9.4), p.y(CARTAO_Y + 9.4), p.l(204.6), p.l(279.7)];
        p.t.list.media(r[0], r[1], r[2], r[3], filme, 0.5, 0.0);
    }
    let nome = p.quebra_dash(LEGENDA, lib.title(g), CARTAO_W - 16.0, 2);
    for (n, li) in nome.iter().enumerate() {
        p.dash(LEGENDA, x + 8.2, 494.1 + LEG_LINHA * n as f32, li, TINTA);
    }
    let vindo = lib.vindo(g);
    let sub = if let Some(q) = vindo { format!("Baixando · {q}%") } else if lib.minutes[g] > 0 { tempo(lib.minutes[g]) } else if lib.instalado(g) { "Pronto para jogar".into() }
        else if lib.source[g] == crate::library::Source::Catalogue { da_loja(p.ui(), lib, g) } else { "Não instalado".into() };
    let sub = p.corta_dash(LEGENDA, &sub, CARTAO_W - 16.0);
    p.dash(LEGENDA, x + 8.2, 494.1 + LEG_LINHA * nome.len() as f32 + 1.0, &sub, CINZA);
    if lib.instalado(g) { nosso(p, D::ControleCinza, x + 203.0, 561.5, 37.0, 1.0); }
    if lib.favorite[g] { p.glifo(icon::HEART_FILL, x + if lib.instalado(g) { 168.0 } else { 203.0 }, 561.5, 18.0, CINZA); }
    if let Some(q) = vindo {
        p.ret(x + 9.4, CARTAO_Y + 284.1, 204.6, 5.0, 0.0, argb(0xffc8c8c8));
        p.ret(x + 9.4, CARTAO_Y + 284.1, 204.6 * q as f32 / 100.0, 5.0, 0.0, VERDE);
    }
    p.e = 1.0;
}

/* ---------------- os fundos ---------------- */

/// Quantas linhas o menu dos fundos mostra.
const LINHAS_DO_MENU: usize = 6;

fn menu_dos_fundos(p: &mut Pano) {
    let ui = p.ui();
    let e = &ui.x360;
    let (Some(sel), n) = (e.fundos, e.fundos_lista.len()) else { return };
    p.tudo(argb(0x88000000));
    layout::alvos_cobrir();
    let de = p.marca();
    let (x, y, w, h) = (182.0, 120.0, 420.0, 430.0);
    p.ret(x, y, w, h, 0.0, argb(0xf6f7f7f7));
    p.ret(x, y, w, 68.0, 0.0, argb(0xfffdfdfd));
    p.diz((Normal, 25.0), x + 24.0, y + 34.0, "Escolha um tema", argb(0xff666666));
    let ini = sel.saturating_sub(LINHAS_DO_MENU - 1).min(n.saturating_sub(LINHAS_DO_MENU));
    let escolhido = dashx::fundo_escolhido();
    for (l, k) in (ini..n.min(ini + LINHAS_DO_MENU)).enumerate() {
        let ly = y + 68.0 + 58.0 * l as f32;
        let foco = k == sel;
        p.ret(x, ly, w, 58.0, 0.0, if foco { VERDE } else { argb(0xfff4f4f4) });
        if !foco { p.ret(x, ly + 57.0, w, 1.0, 0.0, argb(0xffd5d5d5)); }
        let (pasta, nome) = &e.fundos_lista[k];
        let cor = if foco { BRANCO } else { argb(0xff2b2b2b) };
        p.diz_ate((Normal, 24.0), x + 24.0, ly + 29.0, nome, w - 80.0, cor);
        if *pasta == escolhido { p.glifo(icon::CHECK, x + w - 28.0, ly + 29.0, 18.0, cor); }
        p.alvo_foco(x, ly, w, 58.0, foco, |ui, i| ui.x360.fundos = Some(i), k);
    }
    if n <= 1 {
        p.paragrafo((Normal, 17.0), x + 24.0, y + 68.0 + 58.0 + 20.0, "Os outros fundos vêm com o pacote do DashX360. Baixe em Configurações, Temas.", w - 48.0, 24.0, 4, argb(0xff666666));
    }
    p.apagar(de, 64.0 * falta(e.fundos_t, 0.285, 0.015), 0.0, sai((e.fundos_t - 0.015) / 0.2));
    p.dicas(112.0, 692.0, 18.0, 15.0, 13.0, BRANCO, &[(Button::Accept, "Selecionar"), (Button::Back, "Voltar")]);
}

/* ------------------------------------------------------------------ */
/* O guia                                                             */
/* ------------------------------------------------------------------ */

/// Quantas linhas o painel mostra.
const LINHAS_DO_GUIA: usize = 7;
const G_JOGOS: usize = 0;
/// A do meio, com o nome da pessoa: o guia abre nela.
const G_CASA: usize = 1;
const G_MIDIA: usize = 2;
const G_AJUSTES: usize = 3;

/// Os itens de cada uma das quatro abas do guia, na ordem do console. O que só o Tungsten tem
/// fica na linha do que o PC não tem: o EasyFPS na das Configurações da Família, as Ventoinhas
/// na do Kinect, o Catálogo na dos códigos.
fn itens(ui: &UiState, aba: usize) -> Vec<Item> {
    use Item::*;
    let jogo = jogando(ui);
    match aba {
        G_JOGOS => {
            let mut v = vec![Pontos, Recentes, Biblioteca, Downloads, Catalogo, Apps, Tarefas];
            if jogo && ui.overlay_jogo { v.insert(1, Overlay); }
            if jogo && ui.dlss5.is_some() { v.insert(1, Dlss5); }
            if ui.tem_quick_resume { v.insert(1, Guardados); }
            v
        }
        G_CASA => {
            let mut v = vec![if jogo { Fechar } else { Inicio }, Amigos, Grupo, Mensagens, Atividade, Conversas];
            if jogo { v.push(Retomar); } else if ultimo(ui).is_some() { v.push(Ultimo); }
            v
        }
        G_MIDIA => {
            let mut v = vec![Video, Musica];
            if jogo { v.extend([Capturar, Gravar]); }
            v.extend([Area, Volume, Mudo]);
            v
        }
        _ => vec![Perfil, Temas, EasyFps, Ajustes, Conta, Ventoinhas, Energia],
    }
}

/// O último jogo jogado: o "disco" que está na bandeja.
fn ultimo(ui: &UiState) -> Option<u32> { lista(ui, RECENTES).first().copied() }

/// O nome do item no guia, o valor à direita e o desenho dele.
fn no_guia_diz(ui: &UiState, lib: &Library, item: Item) -> (String, String, Option<char>) {
    let s = |n: &str| (n.to_string(), String::new(), None);
    let com = |n: &str, k: usize, g: char| (n.to_string(), k.to_string(), Some(g));
    let so = &ui.social;
    match item {
        Item::Pontos => ("Conquistas".into(), ui.gamerscore.clone(), Some(pano360::G)),
        Item::Biblioteca => s("Meus jogos"),
        Item::Recentes => s("Recentes"),
        Item::Downloads => ("Downloads ativos".into(), if ui.downloads_ativos > 0 { ui.downloads_ativos.to_string() } else { String::new() }, None),
        Item::Fechar => s("Sair do jogo"),
        Item::Amigos => com("Amigos", so.retrato.amigos.iter().filter(|a| a.online).count(), pano360::PESSOA),
        Item::Grupo => com("Grupo", if ui.party.ativa() { ui.party.membros.len() + 1 } else { 0 }, pano360::PESSOAS),
        Item::Mensagens => com("Mensagens", so.retrato.amigos.iter().filter(|a| a.nao_lida).count(), pano360::CARTA),
        Item::Atividade => ("Atividade".into(), String::new(), Some(pano360::SINAL)),
        Item::Conversas => {
            let n = so.discord.lista.iter().chain(&so.whatsapp.lista).filter(|p| p.nao_lida).count();
            ("Chat".into(), if n > 0 { n.to_string() } else { String::new() }, Some(pano360::BALAO))
        }
        Item::Ultimo => (format!("Jogar {}", ultimo(ui).filter(|&g| (g as usize) < lib.len()).map_or("de novo", |g| lib.title(g as usize))), String::new(), None),
        Item::Video => s("Vídeos"),
        Item::Musica => s("Músicas"),
        Item::Area => s("Área de trabalho do Windows"),
        Item::Volume => s("Volume"),
        Item::Perfil => s("Perfil"),
        Item::Temas => s("Preferências"),
        Item::Ajustes => s("Configurações do sistema"),
        Item::Conta => s("Gerenciamento da conta"),
        Item::Energia => s("Desligar o console"),
        _ => { let (_, nome, valor) = rotulo(ui, item); (nome, valor, None) }
    }
}

/// O item responde agora? (O mesmo critério do menu rápido.)
pub(crate) fn pode(ui: &UiState, item: Item) -> bool {
    match item {
        Item::Retomar | Item::Fechar => jogando(ui),
        Item::Capturar | Item::Gravar => jogando(ui) && !ui.capture.busy,
        Item::Volume | Item::Mudo => ui.audio.available,
        Item::Overlay => jogando(ui) && ui.overlay_jogo,
        Item::Dlss5 => jogando(ui) && ui.dlss5.is_some(),
        Item::Guardados => ui.tem_quick_resume,
        Item::Conquistas => jogando(ui) && matches!(ui.conquistas_estado, Some(Ok(()))),
        _ => true,
    }
}

/// O ícone, o nome e o valor à direita dele.
pub(crate) fn rotulo(ui: &UiState, item: Item) -> (char, String, String) {
    let s = |g: char, n: &str| (g, n.to_string(), String::new());
    match item {
        Item::Retomar => (icon::PLAY, format!("Voltar a {}", ui.running_name), String::new()),
        Item::Conquistas => s(icon::STAR, "Conquistas"),
        Item::Overlay => s(icon::MONITOR, "Overlay do jogo"),
        Item::Dlss5 => (icon::MONITOR, "DLSS 5".into(), ui.dlss5.as_ref().map(|d| d.resumo().to_lowercase()).unwrap_or_default()),
        Item::Guardados => (icon::REFRESH, "Quick resume".into(), crate::retomar::resumo()),
        Item::Capturar => s(icon::CAMERA, "Capturar imagem"),
        Item::Gravar => if ui.capture.recording { s(icon::STOP, "Parar a gravação") } else { s(icon::VIDEO, "Gravar vídeo") },
        Item::Fechar => s(icon::CLOSE, "Fechar o jogo"),
        Item::Inicio => s(icon::HOME, "Início do Xbox"),
        Item::Biblioteca => s(icon::LIBRARY, "Biblioteca"),
        Item::Catalogo => s(icon::SHOP, "Catálogo"),
        Item::Downloads => (icon::DOWNLOAD, "Downloads".into(), if ui.downloads_ativos > 0 { ui.downloads_ativos.to_string() } else { String::new() }),
        Item::Amigos => {
            let n = ui.social.retrato.amigos.iter().filter(|a| a.online).count();
            (icon::PEOPLE, "Amigos e chat".into(), if n > 0 { n.to_string() } else { String::new() })
        }
        Item::Perfil => (icon::ACCOUNT, "Meu perfil".into(), if ui.gamerscore.is_empty() { String::new() } else { format!("{} G", ui.gamerscore) }),
        Item::Conta => s(icon::KEY, "Entrar ou sair"),
        Item::Volume => (icon::VOLUME, "Volume".into(), if ui.audio.muted { "mudo".into() } else { format!("{}%", ui.audio.percent.min(100)) }),
        Item::Mudo => if ui.audio.muted { s(icon::VOLUME, "Reativar o som") } else { s(icon::MUTE, "Silenciar") },
        Item::EasyFps => (icon::SPEED, "EasyFPS".into(), if ui.easyfps_on { "ligado".into() } else { String::new() }),
        Item::Ventoinhas => s(icon::COOL, "Ventoinhas"),
        Item::Ajustes => s(icon::SETTINGS, "Configurações"),
        Item::Temas => s('\u{e790}', "Temas"),
        Item::Energia => s(icon::POWER, "Energia"),
        Item::Apps => s(icon::APPS, "Aplicativos"),
        Item::Tarefas => s(icon::MONITOR, "Gerenciador de tarefas"),
        Item::Area => s('\u{e7f4}', "Área de trabalho"),
        Item::Pontos => s(icon::STAR, "Conquistas"),
        Item::Atividade => s(icon::STAR, "Atividade"),
        Item::Grupo => s(icon::PEOPLE, "Grupo"),
        Item::Mensagens => s(icon::PEOPLE, "Mensagens"),
        Item::Conversas => s(icon::PEOPLE, "Discord, WhatsApp, Steam"),
        Item::Ultimo => s(icon::PLAY, "Jogar de novo"),
        Item::Recentes => s(icon::LIBRARY, "Recentes"),
        Item::Video => s(icon::VIDEO, "Vídeos"),
        Item::Musica => s(icon::VOLUME, "Músicas"),
    }
}

fn aba_do_guia(ui: &UiState, k: usize) -> String {
    match k {
        G_JOGOS => "Jogos e aplicativos".into(),
        G_CASA => ui.gamertag.clone().unwrap_or_else(|| "Início".into()),
        G_MIDIA => "Mídia".into(),
        _ => "Configurações".into(),
    }
}

fn trocar_aba_do_guia(ui: &mut UiState, k: usize) {
    let e = &mut ui.x360;
    let k = k.min(G_AJUSTES);
    if k == e.guia_aba { return; }
    e.guia_troca = (0.0, if k > e.guia_aba { 1.0 } else { -1.0 });
    e.guia_aba = k;
}

/// Um passo do controle no guia.
pub fn passo_do_guia(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    if i.back { return if aberto { Action::Resume } else { Action::Previous }; }
    // Os dois do rodapé valem em qualquer linha.
    if i.y { return fazer(ui, Item::Inicio); }
    if i.alternate { return fazer(ui, Item::Conta); }
    let aba = ui.x360.guia_aba.min(G_AJUSTES);
    let fim = itens(ui, aba).len() - 1;
    let antes = ui.x360.guia_sel[aba].min(fim);
    let sel = (antes + i.down as usize).min(fim).saturating_sub(i.up as usize);
    ui.x360.guia_sel[aba] = sel;
    if sel != antes { ui.x360.guia_linha = (sel, 0.0); }
    let item = itens(ui, aba)[sel];
    // No volume, os lados são dele: as abas ficam nos botões de cima.
    let lados = i.right.min(20) as i32 - i.left.min(20) as i32;
    if item == Item::Volume && lados != 0 { return Action::Volume((lados * 5).clamp(-100, 100) as i8); }
    let troca = lados.signum() + (i.tab_next || i.filter_next) as i32 - (i.tab_prev || i.filter_prev) as i32;
    if troca != 0 {
        trocar_aba_do_guia(ui, (aba as i32 + troca.signum()).clamp(0, G_AJUSTES as i32) as usize);
        return Action::None;
    }
    if i.accept { fazer(ui, item) } else { Action::None }
}

/// A lista de conversas, na aba pedida.
fn conversas(ui: &mut UiState, aba: usize) -> Action {
    if aba == 0 { return comunidade(ui, x360_paginas::AMIGOS); }
    if ui.social.aba != aba { ui.social.trocar_aba(aba); }
    Action::Friends
}

/// Os amigos do Xbox, na aba pedida da Comunidade.
fn comunidade(ui: &mut UiState, com: usize) -> Action {
    x360_paginas::comunidade(ui, com);
    Action::Friends
}

/// O perfil: a página da pessoa, ou (sem `meu`) direto a lista de conquistas dele.
fn perfil(ui: &mut UiState, meu: bool) -> Action {
    x360_paginas::abrir_perfil(ui, meu);
    Action::Profile
}

/// O Início numa das abas dele.
fn inicio_na_aba(ui: &mut UiState, aba: usize) {
    ui.console.open(Page::Home);
    (ui.x360.faixa, ui.x360.fundos) = (false, None);
    ir_para_aba(ui, aba);
}

/// O A num item do guia.
pub(crate) fn fazer(ui: &mut UiState, item: Item) -> Action {
    if !pode(ui, item) { return Action::None; }
    let c = &mut ui.console;
    match item {
        Item::Retomar => return Action::Resume,
        Item::Conquistas => { c.open(Page::Achievements); return Action::Achievements; }
        Item::Overlay => return Action::Overlay,
        Item::Dlss5 => c.open(Page::Dlss5),
        Item::Guardados => c.open(Page::Guardados),
        Item::Capturar => return Action::Screenshot,
        Item::Gravar => return Action::Record,
        Item::Fechar => c.open(Page::Confirm(PowerAction::CloseGame)),
        Item::Inicio => c.open(Page::Home),
        Item::Biblioteca => return Action::Library,
        Item::Catalogo => return Action::Catalogue,
        Item::Downloads => return Action::Downloads,
        Item::Amigos => return comunidade(ui, x360_paginas::AMIGOS),
        Item::Perfil => return perfil(ui, true),
        Item::Conta => return secao(ui, SettingsSection::Xbox),
        Item::Volume | Item::Mudo => return Action::Mute,
        Item::EasyFps => c.open(Page::Performance),
        Item::Ventoinhas => c.open(Page::Fans),
        Item::Ajustes => return Action::Settings,
        Item::Temas => return secao(ui, SettingsSection::Temas),
        Item::Energia => { c.open(Page::Power); c.energia_do_inicio = false; }
        Item::Apps => { direto(ui, Page::Apps); return Action::ListaDeApps; }
        Item::Tarefas => { direto(ui, Page::Tarefas); return Action::Tarefas; }
        Item::Area => return Action::Desktop,
        // Com um jogo aberto, as dele; sem, o perfil com todos.
        Item::Pontos if pode(ui, Item::Conquistas) => return fazer(ui, Item::Conquistas),
        Item::Pontos => { ui.perfil.aba = 0; return perfil(ui, false); }
        Item::Atividade => { ui.perfil.aba = crate::perfil_screen::ABA_RECENTES; return perfil(ui, false); }
        Item::Grupo => return comunidade(ui, x360_paginas::GRUPO),
        Item::Mensagens => return comunidade(ui, x360_paginas::MENSAGENS),
        Item::Conversas => {
            use crate::{discord::Estado::Pronto, xbox_social::{ABA_DISCORD, ABA_WHATSAPP}};
            let so = &ui.social;
            let aba = if so.whatsapp.estado == Pronto && so.discord.estado != Pronto { ABA_WHATSAPP } else { ABA_DISCORD };
            return conversas(ui, aba);
        }
        Item::Ultimo => return ultimo(ui).map_or(Action::None, |jogo| Action::Abrir { jogo, jogar: true }),
        Item::Recentes => { inicio_na_aba(ui, INICIO); abrir_faixa(ui, RECENTES); }
        Item::Video => inicio_na_aba(ui, VIDEO),
        Item::Musica => inicio_na_aba(ui, MUSICA),
    }
    Action::None
}

/// O guia já no volume (as Configurações mandam para cá).
pub fn abrir_no_som(ui: &mut UiState) {
    let volume = itens(ui, G_MIDIA).iter().position(|&i| i == Item::Volume).unwrap_or(0);
    (ui.x360.guia_aba, ui.x360.guia_sel[G_MIDIA], ui.x360.no_guia) = (G_MIDIA, volume, true);
}

/// O guia, por cima do Início escurecido.
#[allow(clippy::too_many_arguments)]
pub fn guia(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        if crate::jogo_atras::desenhar(p.t.list, ui, w, h) {
            p.tudo(alpha(PRETO, 0.58 * sai(ui.x360.guia_t / 0.2)));
        } else {
            corpo_do_inicio(p, lib, false);
            p.tudo(argb(0xe6000000));
        }
        layout::alvos_cobrir();
        painel_do_guia(p, lib);
    });
}

/// As medidas do guia, na régua de 1280×720, tiradas de uma captura direta do console em 1080p.
/// É a da dash de 2010: do guia de 2012 não há captura boa, e a armação dele é a mesma.
mod medidas {
    use crate::pano360::Fam;
    pub const X: f32 = 365.2;
    pub const Y: f32 = 202.2;
    pub const W: f32 = 548.6;
    pub const H: f32 = 315.8;
    pub const FAIXA: f32 = 62.8;
    pub const FECHADA: f32 = 45.0;
    pub const LINHA: f32 = 42.0;
    pub const TEXTO: (Fam, f32) = (Fam::Normal, 23.5);
    pub const DE_PE: (Fam, f32) = (Fam::Normal, 22.0);
}

/// Os nomes das abas aparecem depois que elas saem.
fn nomes_do_guia(t: f32) -> f32 { sai((t - 0.26) / 0.12) }

/// As abas fechadas, dos dois lados do painel. `abre`: 1 atrás dele, 0 no lugar.
fn faixas_fechadas(p: &mut Pano, aba: usize, abre: f32, t: f32) {
    use medidas::*;
    let ui = p.ui();
    if abre >= 1.0 { return; }
    for k in (0..=G_AJUSTES).filter(|&k| k != aba) {
        let antes = k < aba;
        let n = if antes { aba - k } else { k - aba } as f32;
        let x = if antes { X - FECHADA * n } else { X + W + FECHADA * (n - 1.0) } + if antes { 1.0 } else { -1.0 } * n * FECHADA * abre;
        p.ret(x, Y, FECHADA, H, 0.0, argb(0xff495561));
        // Um fio claro na borda de fora e a sombra do que está por cima, na de dentro.
        let (fora, dentro) = if antes { (x, x + FECHADA - 9.0) } else { (x + FECHADA - 1.5, x) };
        p.ret(fora, Y, 1.5, H, 0.0, argb(0xff566470));
        let (a, b) = (argb(0x003a434c), argb(0xff3c454e));
        if antes { p.ao_lado(dentro, Y, 9.0, H, a, b); } else { p.ao_lado(dentro, Y, 9.0, H, b, a); }
        let nome = p.corta_solto(DE_PE, &aba_do_guia(ui, k), H - 34.0);
        p.solto_de_pe(DE_PE, x + FECHADA * 0.5, Y + 16.0, &nome, alpha(argb(0xfff2f4f5), nomes_do_guia(t)));
        p.alvo_agir(x, Y, FECHADA, H, trocar_aba_do_guia, k);
    }
}

/// O painel do guia, nas medidas do console de verdade (e não nas do DashX360): a aba aberta é
/// a faixa clara com a lista, SEMPRE no meio da tela, e as fechadas são as faixas escuras, todas
/// à vista, cada uma do seu lado. Foram lidas em quadros de vídeos do console.
fn painel_do_guia(p: &mut Pano, lib: &Library) {
    use medidas::*;
    let ui = p.ui();
    let e = &ui.x360;
    let t = e.guia_t;
    let aba = e.guia_aba.min(G_AJUSTES);
    let de = p.marca();
    (p.px, p.py) = (640.0, Y + H * 0.5);
    p.e = 0.86 + 0.14 * sai(t / 0.2);

    /* o alto: o nome, a foto no meio, o controle e a hora */
    let claro = argb(0xffe8eaeb);
    p.solto((Normal, 24.0), X, Y - 31.0, "Guia Xbox", claro);
    foto(p, 616.0, Y - 54.9, 48.0);
    p.solto_na_direita((Normal, 22.0), X + W, Y - 16.2, &ui.console_clock, claro);
    p.desenho(pano360::ANEL, X + W - 12.5, Y - 43.5, 34.0, argb(0xffa9aeb0));
    p.desenho(pano360::ANEL_ACESO, X + W - 12.5, Y - 43.5, 34.0, argb(0xff8fdc1e));
    if let Some(b) = ui.controle_bateria {
        let (x, y) = (X + W - 61.5, Y - 49.5);
        p.borda(x, y, 26.0, 12.0, 2.0, NADA, claro, 1.5);
        p.ret(x + 26.0, y + 3.5, 2.5, 5.0, 0.0, claro);
        for n in 0..4 {
            if b.porcento as usize > n * 25 { p.ret(x + 3.0 + 5.2 * n as f32, y + 3.0, 4.2, 6.0, 0.0, claro); }
        }
    }

    /* As abas fechadas saem de trás do painel depois que ele abre; paradas, ficam por cima da
     * lista, que desliza por baixo delas na troca. */
    let abre = falta(t, 0.17, 0.16);
    if abre > 0.0 { faixas_fechadas(p, aba, abre, t); }

    /* a aba aberta: a faixa com o nome dela e a lista */
    let (lx, lw) = (X + FAIXA, W - FAIXA);
    p.desce(lx, Y, lw, H, argb(0xfff1f5f7), argb(0xffc9d1d3));
    let dentro = p.marca();
    let v = itens(ui, aba);
    let sel = e.guia_sel[aba].min(v.len() - 1);
    let ini = (sel + 1).saturating_sub(LINHAS_DO_GUIA);
    if aba == G_MIDIA {
        // O tocador fica no pé, separado da lista.
        let y = Y + 5.0 * LINHA;
        if v.len() < LINHAS_DO_GUIA { p.ret(lx, y - 1.0, lw, 1.0, 0.0, argb(0x4a4a5358)); }
    }
    for (n, &item) in v.iter().enumerate().skip(ini).take(LINHAS_DO_GUIA) {
        let vaga = match item { Item::Volume => 5, Item::Mudo => 6, _ => n - ini };
        let y = Y + LINHA * vaga as f32;
        let cy = y + LINHA * 0.5;
        let foco = n == sel;
        if foco {
            p.desce(lx, y, lw, LINHA, argb(0xff0c8a0c), argb(0xff077207));
        } else {
            p.ret(lx, y + LINHA - 1.0, lw, 1.0, 0.0, argb(0x4a4a5358));
            p.ret(lx, y + LINHA, lw, 1.0, 0.0, argb(0x50ffffff));
        }
        let (nome, valor, desenho) = no_guia_diz(ui, lib, item);
        let forca = if pode(ui, item) { 1.0 } else { 0.4 };
        let cor = alpha(if foco { BRANCO } else { argb(0xff1d2225) }, forca);
        let mut fim = lx + lw - 16.0;
        if let Some(g) = desenho {
            // O disco do G ocupa a célula inteira; os outros já vêm no tamanho.
            p.desenho(g, lx + lw - 24.0, y + LINHA * 0.5, if g == pano360::G { 24.0 } else { 34.0 }, cor);
            fim = lx + lw - 48.0;
        }
        let jogo = match item { Item::Ultimo => ultimo(ui), Item::Retomar => Some(ui.home_running), _ => None };
        if let Some(g) = jogo.map(|g| g as usize).filter(|&g| g < lib.len()) {
            // Sem arte, o controle: o nome não cabe numa capa deste tamanho.
            if lib.cover[g] >= 0 { p.capa(lib, g, lx + lw - 36.0, y + 5.0, 24.0, 32.0); } else { p.glifo(icon::GAME, lx + lw - 24.0, y + LINHA * 0.5, 24.0, cor); }
            fim = lx + lw - 46.0;
        }
        if item == Item::Volume {
            let a = &ui.audio;
            let texto = if a.muted { "mudo".to_string() } else { format!("{}%", a.percent.min(100)) };
            p.solto_na_direita(TEXTO, fim, cy, &texto, cor);
            let (bw, cheio) = (190.0, if a.muted { 0.0 } else { a.percent.min(100) as f32 / 100.0 });
            let bx = fim - 72.0 - bw;
            p.ret(bx, cy - 3.0, bw, 6.0, 0.0, alpha(cor, 0.25 * forca));
            p.ret(bx, cy - 3.0, bw * cheio, 6.0, 0.0, if foco { cor } else { alpha(argb(0xff0a7d0a), forca) });
            fim = bx;
        } else if !valor.is_empty() {
            fim -= p.solto_na_direita(TEXTO, fim, cy, &valor, cor) + 12.0;
        }
        let nome = p.corta_solto(TEXTO, &nome, fim - lx - 15.0);
        p.solto(TEXTO, lx + 15.0, cy, &nome, cor);
        p.alvo_foco(lx, y, lw, LINHA, foco, |ui, i| { let a = ui.x360.guia_aba.min(G_AJUSTES); ui.x360.guia_sel[a] = i; }, n);
    }
    // Há mais linhas embaixo: a setinha do pé do painel.
    if ini + LINHAS_DO_GUIA < v.len() { p.glifo('\u{e70d}', lx + lw - 24.0, Y + H - 10.5, 13.0, argb(0xff565d63)); }
    let entra = sai((t - 0.24) / 0.14);
    let (tt, lado) = e.guia_troca;
    p.apagar(dentro, 22.0 * lado * falta(tt, 0.155, 0.0), 0.0, entra * sai(tt / 0.15));
    p.desce(X, Y, FAIXA, H, argb(0xffd3d8dc), argb(0xffb2b7bc));
    p.ret(X + FAIXA - 2.0, Y, 2.0, H, 0.0, argb(0x40ffffff));
    let nome = p.corta_solto(DE_PE, &aba_do_guia(ui, aba), H - 34.0);
    p.solto_de_pe(DE_PE, X + FAIXA * 0.5, Y + 16.0, &nome, alpha(argb(0xff565d63), nomes_do_guia(t)));
    if abre <= 0.0 { faixas_fechadas(p, aba, 0.0, t); }

    /* o rodapé, alinhado com a faixa clara */
    p.dicas_soltas(X, Y + H + 20.8, 21.4, 19.0, 15.5, claro, &[(Button::Accept, "Selecionar"), (Button::Back, "Voltar"),
        (Button::Alternate, if ui.gamertag.is_some() { "Sair" } else { "Entrar" }), (Button::Search, "Início do Xbox")]);
    let recado = [&ui.audio.message, &ui.console.message, &ui.capture.message].into_iter().find(|m| !m.is_empty());
    if let Some(m) = recado { p.diz_ate((Normal, 17.0), X, Y + H + 56.0, m, W, AMARELO); }
    p.e = 1.0;
    p.apagar(de, 0.0, 0.0, (t / 0.07).min(1.0));
}

/* ------------------------------------------------------------------ */
/* A página do jogo                                                   */
/* ------------------------------------------------------------------ */

/// Os botões da visão geral: os da ficha (`DetailAction::visible_com`) e as conquistas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opcao { Acao(usize), Conquistas }

fn acoes(ui: &UiState) -> Vec<DetailAction> {
    DetailAction::da_ficha(ui)
}

/// Do principal aos outros; as conquistas depois do favorito.
pub(crate) fn opcoes(ui: &UiState) -> Vec<Opcao> {
    let mut v: Vec<Opcao> = (0..acoes(ui).len()).map(Opcao::Acao).collect();
    v.insert(v.len().min(2), Opcao::Conquistas);
    v
}

pub(crate) fn partes(ui: &UiState) -> Vec<Parte> {
    let mut v = vec![Parte::Geral, Parte::Detalhes, Parte::Extras];
    if ui.media_count > 0 { v.push(Parte::Galeria); }
    v
}

pub(crate) fn nome_da_parte(p: Parte) -> &'static str {
    match p { Parte::Geral => "visão geral", Parte::Detalhes => "detalhes", Parte::Extras => "extras", Parte::Galeria => "galeria" }
}

/// Os blocos de "extras": as conquistas, a galeria e o que se sabe do tempo do jogo.
pub(crate) fn extras(ui: &UiState, lib: Option<(&Library, usize)>) -> Vec<(String, String, Option<Parte>)> {
    let a = &ui.achievements;
    let feitas = a.iter().filter(|a| a.unlocked).count();
    let mut v = vec![("Conquistas".to_string(), if a.is_empty() { "Ver a lista".into() } else { format!("{feitas} de {}", a.len()) }, None)];
    if ui.media_count > 0 { v.push(("Galeria".into(), format!("{} imagens e vídeos", ui.media_count), Some(Parte::Galeria))); }
    if let Some(i) = ui.detail_info.as_ref() {
        for (rotulo, dura) in i.hltb.iter().take(3) { v.push((rotulo.clone(), format!("Dura {dura}"), Some(Parte::Extras))); }
    }
    if let Some((lib, j)) = lib {
        let vez = ui.play_history.get(lib.target(j)).map(|p| p.label.clone()).unwrap_or_else(|| "Nunca".into());
        v.push(("Última vez".into(), vez, Some(Parte::Extras)));
    } else {
        v.push(Default::default());
    }
    v.truncate(6);
    v
}

pub(crate) fn trocar_parte(ui: &mut UiState, k: usize) {
    let v = partes(ui);
    let nova = v[k.min(v.len() - 1)];
    let antes = v.iter().position(|&x| x == ui.x360.parte).unwrap_or(0);
    if nova == ui.x360.parte { return; }
    ui.apagar_armado = false;
    let e = &mut ui.x360;
    (e.parte, e.parte_t, e.botao, e.extra, e.descricao) = (nova, (0.0, if k > antes { 1.0 } else { -1.0 }), 0, 0, 0);
}

/// A página do jogo acabou de abrir pelo Início: do botão principal. `abriu`: o jogo foi
/// achado e a página está na tela.
pub fn abriu_a_ficha(ui: &mut UiState, _abriu: bool) {
    let e = &mut ui.x360;
    (e.parte, e.botao, e.extra, e.descricao, e.ficha_t, e.botao_t) = (Parte::Geral, 0, 0, 0, 0.0, (0, 0, FAZ_TEMPO));
}

/// O controle na página do jogo. `abas`: os botões de cima e os gatilhos. Devolve `true` quando
/// resolveu aqui; `false` quando o A vale a ação `ui.detail_action`, que o laço executa como
/// sempre.
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, abas: i32, aceitar: bool) -> bool {
    passo_da_ficha_em(ui, 2, cima, baixo, esquerda, direita, abas, aceitar)
}

/// Idem, com os botões e os extras em `colunas` colunas: duas aqui, uma na Blades.
#[allow(clippy::too_many_arguments)]
pub(crate) fn passo_da_ficha_em(ui: &mut UiState, colunas: usize, cima: u32, baixo: u32, esquerda: u32, direita: u32, abas: i32, aceitar: bool) -> bool {
    let v = partes(ui);
    let k = v.iter().position(|&p| p == ui.x360.parte).unwrap_or(0);
    ui.x360.parte = v[k];
    if ui.ps5.zoom {
        // A imagem na tela inteira: os lados trocam, e o A fecha.
        andar_na_galeria(ui, direita as i32 - esquerda as i32 + abas);
        if aceitar { ui.ps5.zoom = false; }
        return true;
    }
    if abas != 0 {
        trocar_parte(ui, (k as i32 + abas.signum()).clamp(0, v.len() as i32 - 1) as usize);
        return true;
    }
    // Uma grade de `n` em fileiras de `c`: a seta anda nela e, passando da borda, troca de aba.
    let grade = |s: usize, n: usize, c: usize| -> Option<usize> {
        let (mut col, mut lin) = ((s % c) as i32 + direita as i32 - esquerda as i32, (s / c) as i32);
        lin = (lin + baixo as i32 - cima as i32).clamp(0, (n as i32 - 1) / c as i32);
        if col < 0 || col >= c as i32 { return None; }
        if lin * c as i32 + col >= n as i32 { if direita > 0 { return None; } col = (n as i32 - 1) % c as i32; }
        Some((lin * c as i32 + col) as usize)
    };
    let sair = |ui: &mut UiState| {
        let para = if direita > 0 { k + 1 } else { k.wrapping_sub(1) };
        if para < v.len() { trocar_parte(ui, para); }
    };
    match ui.x360.parte {
        Parte::Geral => {
            let ops = opcoes(ui);
            let antes = ui.x360.botao.min(ops.len() - 1);
            let Some(b) = grade(antes, ops.len(), colunas) else { sair(ui); return true };
            if b != antes {
                ui.apagar_armado = false;
                ui.x360.botao_t = (b, antes, 0.0);
            }
            ui.x360.botao = b;
            if !aceitar { return true; }
            match ops[b] {
                Opcao::Conquistas => { (ui.detail_tab, ui.achievement_row) = (1, 0); true }
                Opcao::Acao(k) => { ui.detail_action = k; false }
            }
        }
        Parte::Detalhes => {
            if direita > 0 || esquerda > 0 { sair(ui); return true; }
            let fim = ui.x360.descricao_fim.get();
            ui.x360.descricao = (ui.x360.descricao + baixo as usize).min(fim).saturating_sub(cima as usize);
            true
        }
        Parte::Extras => {
            let x = extras(ui, None);
            let Some(b) = grade(ui.x360.extra.min(x.len() - 1), x.len(), colunas) else { sair(ui); return true };
            ui.x360.extra = b;
            if aceitar {
                match x[b].2 {
                    None => (ui.detail_tab, ui.achievement_row) = (1, 0),
                    Some(Parte::Galeria) => trocar_parte(ui, 3),
                    _ => {}
                }
            }
            true
        }
        Parte::Galeria => {
            let lado = direita as i32 - esquerda as i32;
            // Na primeira imagem, a esquerda volta para a aba de antes.
            if lado < 0 && ui.media_index == 0 { sair(ui); return true; }
            andar_na_galeria(ui, lado);
            if aceitar && ui.media_ready { ui.ps5.zoom = true; }
            true
        }
    }
}

fn andar_na_galeria(ui: &mut UiState, passo: i32) {
    let n = ui.media_count as i32;
    if n > 0 && passo != 0 { ui.media_index = (ui.media_index as i32 + passo).clamp(0, n - 1) as usize; }
}

#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, _: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    // As conquistas, os ajustes e o baixar são telas do painel do console (`m360_painel`), que
    // toma a tela inteira: na volta delas a página já está pronta, sem restos por cima.
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        fundo_da_ficha(p, lib, jogo);
        corpo_da_ficha(p, lib, jogo, true);
    });
}

/// O que vem por cima da página do jogo: as conquistas, e as folhas de ajuste e de baixar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn conquistas_da_ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32, aba: f32, pagina: usize) {
    let s = crate::ps5ish::regua(w, h);
    if aba > 0.0 {
        let de = list.mark();
        list.cores_exatas(|list| {
            let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
            p.tudo(argb(0xd9000000));
            p.diz((Leve, 32.0), 70.0, 66.0, "conquistas", BRANCO);
            let nome = p.corta((Leve, 27.0), lib.title(jogo), 700.0);
            p.na_direita((Leve, 27.0), 1210.0, 66.0, &nome, BRANCO);
            p.dicas(70.0, 692.0, 18.0, 15.0, 13.0, BRANCO, &[(Button::Back, "Voltar"), (Button::Dpad, "Rolar")]);
        });
        let le = lib.source[jogo] != Source::Catalogue || ui.retro == crate::conquistas_retro::Estado::Pronto;
        layout::detail_achievements(list, theme, atlas, fonts, ui, le, 80.0 * s.s, 160.0 * s.s, (s.w - 160.0) * s.s, (s.h - 160.0 - 90.0) * s.s, glass::BRASA, w / 1600.0);
        list.shift_fade(de, (1.0 - aba) * 60.0 * s.s, 0.0, aba);
    }
    layout::folhas_da_ficha(list, atlas, fonts, lib, jogo, ui, w, h, pagina);
}

/// A arte do jogo por baixo de um amarelo-escuro, como no original.
fn fundo_da_ficha(p: &mut Pano, lib: &Library, jogo: usize) {
    let ui = p.ui();
    p.tudo(argb(0xff6e6410));
    let (ini, fim) = p.lados();
    let (topo, pe) = p.alturas();
    let v = ui.motion.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
    if v < 0.999 { p.arte(lib, jogo as u32, ini, topo, fim - ini, pe - topo, 0.46 * (1.0 - v)); }
    if v > 0.001 {
        let (w, h) = (p.t.r.w * p.t.r.s, p.t.r.h * p.t.r.s);
        p.t.list.arte_cheia(0.0, 0.0, w, h, 0.46 * v);
    }
    p.tudo(argb(0xaa1a1f12));
    if let Some(m) = imagens(ui) { p.folha(m.veu.dentro(), ini, topo, fim - ini, pe - topo, 1.0); }
}

pub(crate) fn tempo(minutos: u32) -> String {
    match minutos {
        0 => "Não jogado".into(),
        m if m < 60 => format!("{m} min"),
        m if m < 6000 => format!("{} h {} min", m / 60, m % 60),
        m => format!("{} h", m / 60),
    }
}

/// A imagem da galeria na tela inteira. Devolve se ela está aberta.
pub(crate) fn ampliada(p: &mut Pano) -> bool {
    let ui = p.ui();
    if !ui.ps5.zoom || ui.x360.parte != Parte::Galeria { return false; }
    p.tudo(PRETO);
    let (w, h) = (p.t.r.w * p.t.r.s, p.t.r.h * p.t.r.s);
    if ui.media_ready {
        // Inteira na tela: 16:9, sem cortar numa tela mais larga ou mais alta.
        let (mw, mh) = (w.min(h * 16.0 / 9.0), h.min(w * 9.0 / 16.0));
        p.t.list.media((w - mw) * 0.5, (h - mh) * 0.5, mw, mh, 1.0, 0.5, 0.0);
    }
    true
}

/// O que está escrito num botão da página do jogo.
pub(crate) fn nome_da_opcao(ui: &UiState, lib: &Library, jogo: usize, o: Opcao, principal: &str) -> String {
    match o {
        Opcao::Conquistas => "Conquistas".into(),
        Opcao::Acao(0) => principal.to_string(),
        Opcao::Acao(k) => match acoes(ui).get(k) {
            Some(DetailAction::Favorite) if lib.favorite[jogo] => "Desfavoritar".into(),
            Some(DetailAction::Favorite) => "Favoritar".into(),
            Some(DetailAction::Atualizar) => "Atualizar".into(),
            Some(DetailAction::EntrarNaLoja) => "Entrar na Loja".into(),
            Some(DetailAction::SemConta) => "Baixar sem a conta".into(),
            Some(DetailAction::Delete) if ui.apagar_armado => "Aperte de novo para apagar".into(),
            Some(DetailAction::Delete) => "Apagar o jogo".into(),
            Some(DetailAction::Ajustes) => "Ajustes do jogo".into(),
            _ => String::new(),
        },
    }
}

fn corpo_da_ficha(p: &mut Pano, lib: &Library, jogo: usize, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    let t = e.ficha_t;
    if ampliada(p) { return; }

    /* as abas e o nome */
    let de = p.marca();
    let mut x = 153.1;
    for (k, parte) in partes(ui).into_iter().enumerate() {
        // As mesmas letras e lugares das abas do Início: a apagada no meio do lugar da acesa.
        let (l, nome) = (letra_da_aba(parte == e.parte), nome_da_parte(parte));
        let w = p.mede_dash(letra_da_aba(true), nome);
        if parte == e.parte { p.dash_com_sombra(l, x, 151.8, nome, CLARO, 0.3); }
        else { p.dash(l, x - 0.8 + (w - p.mede_dash(l, nome)) * 0.5, 151.3, nome, alpha(BRANCO, 0.45)); }
        if vivo { p.alvo_agir(x - 8.0, 118.0, w + 16.0, 44.0, trocar_parte, k); }
        x += w + 36.0;
    }
    p.apagar(de, -42.0 * falta(t, 0.27, 0.055), 0.0, sai((t - 0.055) / 0.27));
    let de = p.marca();
    // O nome no lugar do "My Games" da faixa.
    let titulo = p.corta_dash((Dash, 34.1), lib.title(jogo), 900.0);
    p.dash_na_direita((Dash, 34.1), 1183.0, 91.2, &titulo, CLARO);
    p.apagar(de, 48.0 * falta(t, 0.28, 0.08), 0.0, sai((t - 0.08) / 0.28));

    let de = p.marca();
    match e.parte {
        Parte::Geral => visao_geral(p, lib, jogo, vivo),
        Parte::Detalhes => detalhes(p, lib, jogo),
        Parte::Extras => parte_extras(p, lib, jogo, vivo),
        Parte::Galeria => galeria(p),
    }
    let (tp, lado) = e.parte_t;
    let entrada = if e.parte == Parte::Geral { 118.0 } else { 90.0 } * falta(t, 0.28, 0.095);
    p.apagar(de, entrada + 46.0 * lado * falta(tp, 0.18, 0.0), 0.0, sai((t - 0.095) / 0.2) * (0.6 + 0.4 * sai(tp / 0.13)));

    if vivo {
        let de = p.marca();
        let mut v = vec![(Button::Accept, "Selecionar"), (Button::Back, "Voltar"), (Button::LeftShoulder, ""), (Button::RightShoulder, "Abas")];
        if e.parte == Parte::Detalhes { v.remove(0); }
        if e.parte == Parte::Galeria { v[0].1 = "Tela inteira"; }
        dicas(p, &v);
        p.apagar(de, 0.0, 26.0 * falta(t, 0.21, 0.19), sai((t - 0.19) / 0.21));
    }
}

/// Uma linha da página do jogo na letra da dash, cortada em `max`, com o meio em `cy`.
fn escreve(p: &mut Pano, l: pano360::Letra, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 {
    let t = p.corta_dash(l, t, max);
    p.dash(l, x, cy + l.1 * 0.36, &t, cor)
}

/// Um texto em várias linhas de `lh`, a partir de `y`. Devolve onde ele acaba.
#[allow(clippy::too_many_arguments)]
fn corrido(p: &mut Pano, l: pano360::Letra, x: f32, y: f32, t: &str, larg: f32, lh: f32, max: usize, cor: Color) -> f32 {
    let linhas = p.quebra_dash(l, t, larg, max);
    for (n, li) in linhas.iter().enumerate() { p.dash(l, x, y + lh * n as f32 + l.1, li, cor); }
    y + lh * linhas.len() as f32
}

const TEXTO_MENOR: pano360::Letra = (Dash, 18.4);
const TEXTO_MAIOR: pano360::Letra = (Dash, 24.4);

fn visao_geral(p: &mut Pano, lib: &Library, jogo: usize, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    let info = ui.detail_info.as_ref();
    const LARGO: f32 = 163.0;
    const ALTO: f32 = 98.0;
    let (gx, gy) = (160.0, 184.0);

    /* a arte, no meio */
    let (bx, by, bw, bh) = (gx + 330.0 + 8.0, gy + 8.0, 314.0, 184.0);
    p.arte(lib, jogo as u32, bx, by - 8.0, bw, bh + 10.0, 1.0);

    /* embaixo dela: a nota dos jogadores, o tempo, os gêneros */
    let mut y = by + bh + 22.0;
    if let Some(i) = info.filter(|i| i.reviews_total > 0) {
        let cheias = (i.reviews_pct as f32 / 20.0).round() as usize;
        for k in 0..5 { p.glifo(icon::STAR, bx + 9.0 + 19.0 * k as f32, y, 17.0, if k < cheias { argb(0xff6cc04a) } else { argb(0x55ffffff) }); }
        escreve(p, TEXTO_MENOR, bx + 104.0, y, &format!("{} avaliações", milhar(i.reviews_total)), 210.0, alpha(CLARO, 0.85));
        y += 25.0;
    }
    let mut linhas = vec![if lib.minutes[jogo] > 0 { format!("Jogado: {}", tempo(lib.minutes[jogo])) } else { "Ainda não jogado".into() }];
    if let Some(i) = info {
        if !i.genres.is_empty() { linhas.push(i.genres.clone()); }
        match i.controller { 2 => linhas.push("Feito para o controle".into()), 1 => linhas.push("Controle: suporte parcial".into()), _ => {} }
        if let Some(d) = i.hltb.first() { linhas.push(format!("{}: {}", d.0, d.1)); }
    }
    for txt in linhas { escreve(p, TEXTO_MENOR, bx + 1.0, y, &txt, 314.0, CLARO); y += 24.7; }

    /* à direita: a nota da crítica e a ficha */
    let ix = 1280.0 - 94.0 - 310.0;
    let de = p.marca();
    let mut iy = 188.0;
    if let Some(i) = info.filter(|i| i.metacritic > 0) {
        p.ret(ix, iy, 54.0, 70.0, 0.0, argb(0xe8ffffff));
        p.no_meio((Meia, 24.0), ix + 27.0, iy + 30.0, &i.metacritic.to_string(), argb(0xff2d2d2d));
        p.no_meio((Normal, 13.0), ix + 27.0, iy + 56.0, "crítica", argb(0xff2d2d2d));
        let frase = if i.meta_frase.is_empty() { "Nota do Metacritic" } else { i.meta_frase.as_str() };
        corrido(p, TEXTO_MENOR, ix + 68.0, iy + 8.0, frase, 240.0, 24.7, 2, CLARO);
        iy += 92.0;
    }
    let plataforma = if lib.plataforma[jogo].is_empty() { "PC (Windows)" } else { lib.plataforma[jogo].as_ref() };
    let vazio = String::new();
    let (lanc, dev, publ) = info.map_or((&vazio, &vazio, &vazio), |i| (if i.release.is_empty() { &i.year } else { &i.release }, &i.developers, &i.publishers));
    for (rotulo, valor) in [("Lançamento", lanc.as_str()), ("Desenvolvedora", dev.as_str()), ("Distribuidora", publ.as_str()), ("Plataforma", plataforma)] {
        if valor.is_empty() { continue; }
        escreve(p, TEXTO_MENOR, ix, iy + 8.0, rotulo, 310.0, alpha(CLARO, 0.66));
        escreve(p, TEXTO_MAIOR, ix, iy + 36.0, valor, 310.0, CLARO);
        iy += 66.0;
    }
    p.apagar(de, 58.0 * falta(e.ficha_t, 0.285, 0.145), 0.0, 1.0);

    /* os botões, em duas colunas; o em foco por cima */
    let a = layout::acoes_ficha(lib, jogo, ui);
    let ops = opcoes(ui);
    let foco = e.botao.min(ops.len() - 1);
    for n in (0..ops.len()).filter(|&n| n != foco).chain([foco]) {
        // Blocos como os da dash: vão de 4, a legenda a 9 do pé, e o foco 7,5% maior.
        let (x, y) = (gx + (LARGO + VAO) * (n % 2) as f32, gy + (ALTO + VAO) * (n / 2) as f32);
        let (b, antes, t) = e.botao_t;
        let c = if !vivo { 0.0 } else if n == foco { if b == n { sai(t / 0.145) } else { 1.0 } } else if n == antes { 1.0 - sai(t / 0.12) } else { 0.0 };
        (p.px, p.py, p.e) = (x + LARGO * 0.5, y + ALTO * 0.5, 1.0 + CRESCE * c);
        if c > 0.0 { p.sombra_do_foco(x, y, LARGO, ALTO, c); }
        verde(p, x, y, LARGO, ALTO);
        let nome = nome_da_opcao(ui, lib, jogo, ops[n], &a.rotulo);
        let linhas = p.quebra_dash(LEGENDA, &nome, LARGO - 18.0, 3);
        for (k, li) in linhas.iter().enumerate() { p.dash(LEGENDA, x + 9.5, y + ALTO - 11.0 - LEG_LINHA * (linhas.len() - 1 - k) as f32, li, CLARO); }
        if let (Opcao::Acao(0), Some(f)) = (ops[n], a.fracao) {
            p.ret(x, y + ALTO - 5.0, LARGO, 5.0, 0.0, argb(0x80000000));
            p.ret(x, y + ALTO - 5.0, LARGO * f.clamp(0.0, 1.0), 5.0, 0.0, BRANCO);
        }
        brilho(p, x, y, LARGO, ALTO, c);
        p.e = 1.0;
        if vivo { p.alvo_foco(x, y, LARGO, ALTO, n == foco, |ui, i| { ui.apagar_armado = false; ui.x360.botao = i; }, n); }
    }

    /* embaixo dos botões: o preço e o que o principal não diz */
    let mut y = gy + (ALTO + VAO) * ops.len().div_ceil(2) as f32 + 24.0;
    let instalado = lib.source[jogo] != Source::Catalogue;
    if let Some(pr) = crate::precos::valendo(&ui.precos, lib.appid[jogo]).filter(|p| !instalado && !p.agora.is_empty()) {
        let w = escreve(p, TEXTO_MAIOR, gx, y, &pr.agora, 200.0, CLARO);
        if !pr.desconto.is_empty() { escreve(p, TEXTO_MAIOR, gx + w + 12.0, y, &pr.desconto, 110.0, argb(0xff6cc04a)); }
        y += 28.0;
    }
    if !a.legenda.is_empty() { corrido(p, TEXTO_MENOR, gx, y - 10.0, &a.legenda, 326.0, 24.7, 3, alpha(CLARO, 0.85)); }
}

/// 12345 → "12.345".
pub(crate) fn milhar(n: u32) -> String {
    let t = n.to_string();
    let mut v = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) { v.push('.'); }
        v.push(c);
    }
    v
}

fn detalhes(p: &mut Pano, lib: &Library, jogo: usize) {
    let ui = p.ui();
    let (x, y) = (198.0, 188.0);
    let vazia = crate::sources::GameInfo::default();
    let i = ui.detail_info.as_ref().unwrap_or(&vazia);
    let coluna = |p: &mut Pano, x: f32, larg: f32, titulo: &str, linhas: &[(&str, String)]| {
        escreve(p, TEXTO_MAIOR, x, y + 12.0, titulo, larg, argb(0xff8fd46a));
        let mut cy = y + 48.0;
        for (rotulo, valor) in linhas.iter().filter(|l| !l.1.is_empty()) {
            escreve(p, TEXTO_MENOR, x, cy, rotulo, larg, alpha(CLARO, 0.66));
            cy += 14.0;
            cy = corrido(p, (Dash, 20.4), x, cy, valor, larg, 26.0, 2, CLARO) + 24.0;
        }
    };
    let quando = if i.release.is_empty() { i.year.clone() } else { i.release.clone() };
    let plataforma = if lib.plataforma[jogo].is_empty() { "PC (Windows)".to_string() } else { lib.plataforma[jogo].to_string() };
    coluna(p, x, 225.0, "sobre o jogo", &[("Desenvolvedora", i.developers.clone()), ("Distribuidora", i.publishers.clone()), ("Gêneros", i.genres.clone())]);
    let controle = ["", "Suporte parcial", "Suporte completo"][i.controller.min(2) as usize].to_string();
    let conquistas = if i.achievements_total > 0 { i.achievements_total.to_string() } else { String::new() };
    coluna(p, x + 240.0, 255.0, "no seu PC", &[("Lançamento", quando), ("Plataforma", plataforma), ("Controle", controle), ("Conquistas", conquistas)]);

    /* a descrição, rolando */
    let (dx, larg) = (x + 510.0, 1280.0 - 94.0 - x - 510.0);
    escreve(p, TEXTO_MAIOR, dx, y + 12.0, "descrição", larg, argb(0xff8fd46a));
    let linhas = p.quebra_dash(TEXTO_MENOR, if i.description.is_empty() { "Sem descrição." } else { &i.description }, larg, 200);
    let cabem = 15usize;
    let fim = linhas.len().saturating_sub(cabem);
    ui.x360.descricao_fim.set(fim);
    let de = ui.x360.descricao.min(fim);
    for (n, li) in linhas.iter().skip(de).take(cabem).enumerate() { p.dash(TEXTO_MENOR, dx, y + 52.0 + 26.0 * n as f32, li, CLARO); }
    if fim > 0 {
        let h = 26.0 * cabem as f32;
        p.ret(dx + larg + 14.0, y + 34.0, 3.0, h, 0.0, argb(0x44ffffff));
        let parte = cabem as f32 / linhas.len() as f32;
        p.ret(dx + larg + 14.0, y + 34.0 + h * (1.0 - parte) * de as f32 / fim as f32, 3.0, h * parte, 0.0, BRANCO);
    }
}

fn parte_extras(p: &mut Pano, lib: &Library, jogo: usize, vivo: bool) {
    let ui = p.ui();
    let v = extras(ui, Some((lib, jogo)));
    let foco = ui.x360.extra.min(v.len() - 1);
    for n in (0..v.len()).filter(|&n| n != foco).chain([foco]) {
        let (x, y) = (228.0 + 404.0 * (n % 2) as f32, 184.0 + 104.0 * (n / 2) as f32);
        if n == foco && vivo {
            (p.px, p.py, p.e) = (x + 200.0, y + 50.0, 1.04);
            p.sombra_do_foco(x, y, 400.0, 100.0, 1.0);
        }
        // O que só informa é cinza; o que abre alguma coisa é verde.
        if v[n].2 == Some(Parte::Extras) { p.ret(x, y, 400.0, 100.0, 0.0, argb(0xff3d4543)); } else { verde(p, x, y, 400.0, 100.0); }
        escreve(p, (DashLeve, 27.4), x + 18.0, y + 36.0, &v[n].0, 364.0, CLARO);
        escreve(p, TEXTO_MENOR, x + 18.0, y + 70.0, &v[n].1, 364.0, alpha(CLARO, 0.85));
        if n == foco && vivo { brilho(p, x, y, 400.0, 100.0, 1.0); }
        p.e = 1.0;
        if vivo { p.alvo_foco(x, y, 400.0, 100.0, n == foco, |ui, i| ui.x360.extra = i, n); }
    }
}

fn galeria(p: &mut Pano) {
    let ui = p.ui();
    let (x, y, w, h) = (240.0, 182.0, 757.0, 426.0);
    p.ret(x, y, w, h, 0.0, argb(0x66000000));
    if ui.media_ready {
        let r = [p.x(x), p.y(y), p.l(w), p.l(h)];
        p.t.list.media(r[0], r[1], r[2], r[3], ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 0.0);
    } else {
        let aviso = match ui.media_status { 3 => "Esta imagem não abriu.", _ => "Carregando…" };
        { let meio = p.mede_dash((DashLeve, 27.4), aviso) * 0.5; p.dash((DashLeve, 27.4), x + w * 0.5 - meio, y + h * 0.5 + 9.0, aviso, CLARO); }
    }
    let tipo = if ui.media_has_trailer && ui.media_index == 0 { "trailer" } else { "imagem" };
    p.dash_na_direita(TEXTO_MENOR, x + w, y - 9.4, &format!("{tipo} {} de {}", ui.media_index + 1, ui.media_count), CLARO);
    for (dx, g) in [(-34.0, '\u{e76b}'), (w + 34.0, icon::CHEVRON)] { p.glifo(g, x + dx, y + h * 0.5, 24.0, argb(0xaaffffff)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temas::Tema;

    fn i() -> Input { Input::default() }

    fn ui(listas: &[(&'static str, usize)]) -> UiState {
        let mut ui = UiState { tema: Tema::Xbox360, ..Default::default() };
        ui.x360_listas = listas.iter().enumerate().map(|(k, &(n, q))| (n, (k as u32 * 100..k as u32 * 100 + q as u32).collect())).collect();
        ui.audio.available = true;
        ui.screen = Screen::Console;
        ui.console.open(Page::Home);
        chegar(&mut ui);
        ui
    }

    fn programa(nome: &str) -> crate::painel_pc::App {
        crate::painel_pc::App { nome: nome.into(), id: nome.into(), icone: String::new(), slot: -1 }
    }

    #[test]
    fn os_blocos_de_cada_aba_ficam_na_tela_e_nao_se_cobrem() {
        let mut u = ui(&[(TODOS, 40)]);
        u.pc.apps = (0..12).map(|k| programa(&format!("App {k}"))).collect();
        chegar(&mut u);
        for aba in 0..ABAS.len() {
            let b = blocos(&u, aba);
            assert!(!b.is_empty(), "{}", ABAS[aba]);
            for (n, a) in b.iter().enumerate() {
                let r = a.r;
                assert!(r[0] >= LADOS[aba].0 - 20.0 && r[0] + r[2] <= LADOS[aba].1 + 1.0, "{} {n}: {r:?}", ABAS[aba]);
                assert!(r[1] >= 146.0 && r[1] + r[3] <= 648.0, "{} {n}: {r:?}", ABAS[aba]);
                for c in &b[n + 1..] {
                    let q = c.r;
                    assert!(r[0] + r[2] <= q[0] + 1.0 || q[0] + q[2] <= r[0] + 1.0 || r[1] + r[3] <= q[1] + 1.0 || q[1] + q[3] <= r[1] + 1.0, "{} {r:?} {q:?}", ABAS[aba]);
                }
            }
        }
        // As medidas do original: o destaque do Início e a vizinha espiando na borda.
        assert_eq!(blocos(&u, INICIO)[3].r, [407.0, 181.0, 466.0, 264.0]);
        // A aba de jogos de 2012: a coluna, quatro artes iguais e os três cartões claros.
        let b = blocos(&u, JOGOS);
        assert_eq!((b.len(), b[3].r, b[6].r, b[9].r), (10, [342.0, 181.0, 266.0, 197.0], [612.0, 382.0, 266.0, 197.0], [882.0, 449.0, 234.0, 130.0]));
        assert!((LADOS[JOGOS].0 + LADOS[JOGOS].1 - 1280.0).abs() < 0.1);
        assert_eq!(LADOS[INICIO].1 + deslize(INICIO, -1.0), ESPIA);
        assert_eq!(LADOS[SOCIAL].0 + deslize(SOCIAL, 1.0), 1280.0 - ESPIA);
        assert_eq!(deslize(JOGOS, 0.0), 0.0);
    }

    #[test]
    fn todo_bloco_se_alcanca_com_as_setas() {
        let mut u = ui(&[(TODOS, 40)]);
        u.pc.apps = (0..12).map(|k| programa(&format!("App {k}"))).collect();
        chegar(&mut u);
        for aba in 0..ABAS.len() {
            let b = blocos(&u, aba);
            let mut vistos = vec![false; b.len()];
            let mut fila = vec![0];
            while let Some(k) = fila.pop() {
                if std::mem::replace(&mut vistos[k], true) { continue; }
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { fila.extend(vizinho(&b, k, dx, dy)); }
            }
            assert!(vistos.iter().all(|&v| v), "{}: {vistos:?}", ABAS[aba]);
        }
        // No Início: da bandeja à direita está o destaque; embaixo dela, os pins.
        let b = blocos(&u, INICIO);
        assert_eq!((vizinho(&b, 0, 1, 0), vizinho(&b, 0, 0, 1), vizinho(&b, 0, -1, 0)), (Some(3), Some(1), None));
        assert_eq!(vizinho(&b, 3, 0, 1), Some(4));
    }

    #[test]
    fn as_setas_na_borda_e_os_botoes_de_cima_trocam_de_aba() {
        let mut u = ui(&[(TODOS, 40)]);
        assert_eq!(u.x360.aba, INICIO);
        passo(&mut u, Input { left: 1, ..i() }, false, false);
        assert_eq!(u.x360.aba, BING);
        passo(&mut u, Input { left: 5, ..i() }, false, false);
        assert_eq!(u.x360.aba, BING, "a primeira aba é a ponta");
        passo(&mut u, Input { right: 9, ..i() }, false, false);
        assert_eq!(u.x360.aba, INICIO, "a seta segurada para na página nova");
        passo(&mut u, Input { tab_next: true, ..i() }, false, false);
        passo(&mut u, Input { filter_next: true, ..i() }, false, false);
        assert_eq!(u.x360.aba, JOGOS, "na ordem da dash de 2012");
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert_eq!(u.x360.aba, INICIO, "o B volta ao Início");
    }

    #[test]
    fn cada_bloco_leva_ao_seu_canto() {
        let mut u = ui(&[(TODOS, 40), (FAVORITOS, 3)]);
        for (alvo, acao) in [(Alvo::Amigos, Action::Friends), (Alvo::Catalogo, Action::Catalogue), (Alvo::Downloads, Action::Downloads), (Alvo::Buscar, Action::Buscar),
            (Alvo::Perfil, Action::Profile), (Alvo::Jogo(7), Action::Abrir { jogo: 7, jogar: false }), (Alvo::App(0), Action::None)] {
            assert_eq!(agir(&mut u, alvo), acao, "{alvo:?}");
        }
        assert_eq!(agir(&mut u, Alvo::Secao(SettingsSection::Temas)), Action::Settings);
        assert_eq!(SettingsSection::ALL[u.settings_section], SettingsSection::Temas);
        assert_eq!((agir(&mut u, Alvo::Apps), u.console.page, u.console.direto_do_inicio), (Action::ListaDeApps, Page::Apps, true));
        u.console.open(Page::Home);
        agir(&mut u, Alvo::Desligar);
        assert!(u.console.page == Page::Power && u.console.direto_do_inicio);
        u.console.open(Page::Home);
        // A bandeja: sem jogo aberto, os jogos; com um, volta para ele, e o X o fecha.
        assert_eq!(agir(&mut u, Alvo::Bandeja), Action::None);
        assert!(u.x360.faixa);
        u.x360.faixa = false;
        u.running_name = "Jogo".into();
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false, false), Action::Resume);
        passo(&mut u, Input { alternate: true, ..i() }, false, false);
        assert_eq!(u.console.page, Page::Confirm(PowerAction::CloseGame));
    }

    #[test]
    fn a_faixa_rola_filtra_ordena_e_segue_o_jogo() {
        let mut u = ui(&[(TODOS, 60), (FAVORITOS, 3), (RECENTES, 0)]);
        u.x360_listas[2].1 = vec![9, 4];
        agir(&mut u, Alvo::MeusJogos);
        passo(&mut u, Input { right: 3, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(3));
        passo(&mut u, Input { filter_next: true, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(13));
        passo(&mut u, Input { pagina_baixo: 9, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(59), "o gatilho segurado vai até o fim");
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, false, false), Action::Abrir { jogo: 59, jogar: true });
        // Um jogo novo entra antes dele: o foco fica no mesmo.
        u.x360_listas[0].1.insert(0, 500);
        chegar(&mut u);
        assert_eq!((jogo_em_foco(&u), u.x360.faixa_sel), (Some(59), 60));
        // No alto: a ordem põe os recentes na frente; "mostrar" passa pelas listas.
        passo(&mut u, Input { up: 1, ..i() }, false, false);
        assert_eq!((u.x360.faixa_alto, jogo_em_foco(&u)), (Some(0), None));
        passo(&mut u, Input { right: 1, ..i() }, false, false);
        assert_eq!(u.x360.faixa_alto, Some(1), "os dois ficam lado a lado");
        passo(&mut u, Input { accept: true, ..i() }, false, false);
        assert_eq!(&u.x360.faixa_itens[..3], &[9, 4, 500]);
        passo(&mut u, Input { left: 1, ..i() }, false, false);
        passo(&mut u, Input { accept: true, ..i() }, false, false);
        assert_eq!((u.x360.faixa_nome, u.x360.faixa_itens.len()), (FAVORITOS, 3));
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert!(u.x360.faixa && u.x360.faixa_alto.is_none());
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert!(!u.x360.faixa);
        // Uma lista vazia abre com o aviso, e nada nela prende.
        u.x360_listas.retain(|l| l.0 == TODOS);
        agir(&mut u, Alvo::Pinos);
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false, false), Action::None);
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert!(!u.x360.faixa);
    }

    #[test]
    fn as_listas_sao_as_da_biblioteca() {
        let mut lib = Library::default();
        for (nome, fonte, vez, minutos) in [("B", Source::Steam, 5, 10), ("A", Source::Local, 9, 0), ("C", Source::Catalogue, 0, 0), ("D", Source::Steam, 0, 90)] {
            let k = lib.push(nome, fonte, minutos, 0);
            (lib.minutes[k], lib.last_played[k]) = (minutos, vez);
        }
        let v = montar_listas(&lib, &[1, 0, 2, 3]);
        let de = |n: &str| v.iter().find(|l| l.0 == n).map(|l| l.1.clone());
        assert_eq!(de(TODOS), Some(vec![1, 0, 3]), "o catálogo fica fora");
        assert_eq!(de(RECENTES), Some(vec![1, 0]));
        assert_eq!(de(MAIS), Some(vec![3, 0]));
        assert_eq!(de(FAVORITOS), None);
    }

    #[test]
    fn os_programas_vao_para_a_aba_deles() {
        let nomes: Vec<String> = ["Calculadora", "Spotify", "Netflix", "Google Chrome", "Desinstalar Kodi", "YouTube Music", "3DMark", "VLC media player"].map(String::from).to_vec();
        let [v, m, a] = separar_programas(&nomes);
        assert_eq!(nomes[v[0]], "YouTube Music");
        assert!(v[..3].iter().any(|&k| nomes[k] == "Netflix") && v[..3].iter().any(|&k| nomes[k] == "VLC media player"));
        assert_eq!(nomes[m[0]], "Spotify");
        assert_eq!(nomes[a[0]], "Google Chrome");
        assert!([&v, &m, &a].iter().all(|l| l.len() <= 6 && l.iter().all(|&k| nomes[k] != "Desinstalar Kodi")));
    }

    /// Cem mil apertos ao acaso no Início, na faixa, no guia e na página do jogo, com as listas,
    /// os programas e o jogo aberto mudando.
    #[test]
    fn nenhuma_sequencia_deixa_o_foco_no_vazio() {
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut u = ui(&[(TODOS, 40), (FAVORITOS, 3)]);
        for _ in 0..100_000 {
            if sorte(40) == 0 {
                let n = sorte(5) as usize;
                u.x360_listas = (0..n).map(|k| ([TODOS, FAVORITOS, INSTALADOS, RECENTES, "Steam"][k], (0..sorte(30) as u32 + if k == 0 { 0 } else { 1 }).collect())).collect();
                chegar(&mut u);
            }
            if sorte(60) == 0 { u.pc.apps = (0..sorte(9)).map(|k| programa(&format!("App {k}"))).collect(); }
            if sorte(60) == 0 { u.running_name = if sorte(2) == 0 { String::new() } else { "Jogo".into() }; u.overlay_jogo = sorte(2) == 0; }
            if sorte(50) == 0 { (u.detail_ajustavel, u.detail_apagavel, u.media_count) = (sorte(2) == 0, sorte(2) == 0, sorte(4) as usize); }
            u.media_index = u.media_index.min(u.media_count.saturating_sub(1));
            let qual = sorte(16);
            let e = Input { up: (qual == 0) as u32, down: (qual == 1) as u32, left: (qual == 2) as u32 * 3, right: (qual == 3) as u32 * 2, accept: qual == 4, back: qual == 5, alternate: qual == 6, y: qual == 12, tab_next: qual == 7, tab_prev: qual == 8, filter_next: qual == 9, filter_prev: qual == 10, pagina_baixo: (qual == 11) as u32, ..i() };
            let aberto = jogando(&u);
            match u.screen {
                Screen::Detail => {
                    if qual == 5 { u.screen = Screen::Console; (u.detail_tab, u.ps5.zoom) = (0, false); }
                    else if !passo_da_ficha(&mut u, e.up, e.down, e.left, e.right, e.tab_next as i32 - e.tab_prev as i32, e.accept) {
                        assert!(e.accept && u.detail_action < acoes(&u).len(), "ação {} de {}", u.detail_action, acoes(&u).len());
                    }
                    assert!(partes(&u).contains(&u.x360.parte));
                    if sorte(30) == 0 { u.screen = Screen::Console; }
                }
                _ if u.console.page == Page::Quick => {
                    let a = passo_do_guia(&mut u, e, aberto);
                    if matches!(a, Action::Resume | Action::Screenshot | Action::Record | Action::Overlay) { assert!(aberto, "{a:?} sem jogo"); }
                    assert!(u.x360.guia_aba <= G_AJUSTES);
                    if u.console.page != Page::Quick || matches!(a, Action::Resume | Action::Previous) { u.console.open(Page::Home); }
                }
                _ => {
                    u.console.open(Page::Home);
                    let menu = sorte(12) == 0;
                    let a = passo(&mut u, e, menu, aberto);
                    let x = &u.x360;
                    assert!(x.focos[x.aba] < blocos(&u, x.aba).len());
                    if x.faixa { assert!(x.faixa_sel < x.faixa_itens.len().max(1)); }
                    if let Action::Abrir { jogo, .. } = a {
                        assert!(u.x360_listas.iter().any(|l| l.1.contains(&jogo)), "{jogo} fora das listas");
                        u.screen = Screen::Detail;
                        abriu_a_ficha(&mut u, true);
                    }
                    if let Action::AbrirApp(k) = a { assert!(k < u.pc.apps.len()); }
                    if sorte(20) == 0 { u.console.open(Page::Quick); }
                    if u.console.page != Page::Quick { u.console.open(Page::Home); }
                }
            }
            animar(&mut u, 0.016);
            let _ = (a_vista(&u), capas(&u).len(), destaque(&u), pulso(&u));
        }
    }

    #[test]
    fn o_guia_tem_tudo_o_que_o_menu_rapido_tem() {
        let mut u = ui(&[(TODOS, 4)]);
        u.running_name = "Jogo".into();
        u.overlay_jogo = true;
        u.dlss5 = Some(crate::dlss5::Vista::exemplo());
        u.tem_quick_resume = true;
        u.conquistas_estado = Some(Ok(()));
        let (mut acoes, mut paginas) = (Vec::new(), Vec::new());
        for aba in 0..=G_AJUSTES {
            for sel in 0..itens(&u, aba).len() {
                u.console.open(Page::Quick);
                (u.x360.guia_aba, u.x360.guia_sel[aba]) = (aba, sel);
                acoes.push(passo_do_guia(&mut u, Input { accept: true, ..i() }, true));
                paginas.push(u.console.page);
            }
        }
        for a in [Action::Resume, Action::Library, Action::Mute, Action::Friends, Action::Achievements, Action::Overlay, Action::Settings, Action::Screenshot, Action::Record,
            Action::Profile, Action::Downloads, Action::Catalogue, Action::Desktop, Action::ListaDeApps, Action::Tarefas] {
            assert!(acoes.contains(&a), "{a:?} sumiu do guia");
        }
        for p in [Page::Home, Page::Performance, Page::Fans, Page::Power, Page::Achievements, Page::Confirm(PowerAction::CloseGame), Page::Apps, Page::Tarefas, Page::Dlss5, Page::Guardados] {
            assert!(paginas.contains(&p), "{p:?} sumiu do guia");
        }
        u.console.open(Page::Quick);
        abrir_no_som(&mut u);
        assert_eq!(passo_do_guia(&mut u, Input { right: 2, ..i() }, true), Action::Volume(10));
        passo_do_guia(&mut u, Input { tab_next: true, ..i() }, true);
        assert_eq!(u.x360.guia_aba, G_AJUSTES, "os botões de cima trocam de aba mesmo no volume");
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, true), Action::Resume);
        assert_eq!(passo_do_guia(&mut u, Input { alternate: true, ..i() }, true), Action::Settings);
        passo_do_guia(&mut u, Input { y: true, ..i() }, true);
        assert_eq!(u.console.page, Page::Home, "o Y do rodapé leva ao Início");
        u.console.open(Page::Quick);
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, false), Action::Previous);
    }

    #[test]
    fn voltar_de_uma_pagina_do_guia_cai_no_mesmo_item_e_abrir_de_novo_comeca_no_meio() {
        let mut u = ui(&[(TODOS, 4)]);
        let ir = |u: &mut UiState, p| { u.console.open(p); animar(u, 0.016); };
        ir(&mut u, Page::Quick);
        assert_eq!(u.x360.guia_aba, G_CASA);
        (u.x360.guia_aba, u.x360.guia_sel[3]) = (3, 2);
        ir(&mut u, Page::Fans);
        ir(&mut u, Page::Quick);
        assert_eq!((u.x360.guia_aba, u.x360.guia_sel[3]), (3, 2));
        ir(&mut u, Page::Home);
        ir(&mut u, Page::Quick);
        assert_eq!((u.x360.guia_aba, u.x360.guia_sel[3]), (G_CASA, 0));
    }

    #[test]
    fn os_botoes_da_pagina_do_jogo_sao_os_da_ficha() {
        let mut u = ui(&[(TODOS, 4)]);
        u.screen = Screen::Detail;
        (u.detail_ajustavel, u.detail_apagavel, u.media_count) = (true, true, 3);
        let mut feitas = vec![false; acoes(&u).len()];
        for n in 0..opcoes(&u).len() {
            u.x360.botao = n;
            if !passo_da_ficha(&mut u, 0, 0, 0, 0, 0, true) { feitas[u.detail_action] = true; } else { assert_eq!(u.detail_tab, 1); u.detail_tab = 0; }
        }
        assert!(feitas.iter().all(|&f| f), "{feitas:?}");
        // Sair do Apagar desarma o segundo aperto.
        let apagar = opcoes(&u).iter().position(|o| matches!(o, Opcao::Acao(k) if acoes(&u)[*k] == DetailAction::Delete)).unwrap();
        (u.x360.botao, u.apagar_armado) = (apagar, true);
        passo_da_ficha(&mut u, 1, 0, 0, 0, 0, false);
        assert!(!u.apagar_armado);
        // As abas: pelos botões de cima e pela borda; a galeria anda e abre na tela inteira.
        for p in [Parte::Detalhes, Parte::Extras, Parte::Galeria, Parte::Galeria] {
            passo_da_ficha(&mut u, 0, 0, 0, 0, 1, false);
            assert_eq!(u.x360.parte, p);
        }
        passo_da_ficha(&mut u, 0, 0, 0, 1, 0, false);
        assert_eq!(u.media_index, 1);
        u.media_ready = true;
        passo_da_ficha(&mut u, 0, 0, 0, 0, 0, true);
        assert!(u.ps5.zoom);
        passo_da_ficha(&mut u, 0, 0, 0, 9, 0, false);
        assert_eq!(u.media_index, 2);
        passo_da_ficha(&mut u, 0, 0, 0, 0, 0, true);
        assert!(!u.ps5.zoom);
        // A galeria que some não prende a página numa aba que não existe.
        u.media_count = 0;
        passo_da_ficha(&mut u, 0, 0, 0, 0, 0, false);
        assert_eq!(u.x360.parte, Parte::Geral);
    }

    #[test]
    fn as_imagens_calculadas_tem_as_cores_do_original() {
        let (w, h) = (64, 36);
        let px = fundo_padrao(w, h);
        assert_eq!(px.len(), w * h * 4);
        let de = |x: usize, y: usize| &px[(y * w + x) * 4..][..4];
        // O degradê medido na 17559: escuro em cima, claro a dois terços, e meio cinza no pé.
        for (y, cor) in [(0, 68), (25, 194), (h - 1, 148)] { assert!(de(w - 1, y)[1].abs_diff(cor) < 5, "{y}: {:?}", de(w - 1, y)); }
        // O claro do foco nasce no canto de cima à esquerda e some antes do outro.
        let v = brilho_do_foco(32);
        assert!(v[0] > 60 && v[v.len() - 4] == 0);
        // O véu é multiplicado pelo alfa: nenhum canal passa dele.
        assert!(veu_da_ficha(16).chunks(4).all(|p| p[..3].iter().all(|&c| c <= p[3])));
        assert_eq!(milhar(1_234_567), "1.234.567");
    }

    #[test]
    fn todo_bloco_tem_um_desenho_nosso() {
        // Só a arte dos avatares não tem um: sem o pacote, o lugar dela fica com o texto.
        assert_eq!(ICOS.iter().filter(|o| o.nosso.is_none()).count(), 1);
        let n = m360_icones::TODOS.len();
        for (k, d) in m360_icones::TODOS.iter().enumerate() { assert_eq!(*d as usize, k, "a ordem dos {n}"); }
    }
}
