//! Os ícones do tema PS5ish, no traço fino da dash do console.
//!
//! A FONTE É DA CASA: `assets/console/icones/tungsten-ps.ttf`, montada por
//! `assets/console/fonte-icone/icones_ps.py` com desenhos do Phosphor Icons (MIT) e alguns
//! feitos aqui. Nenhum deles é o símbolo de alguém. Vai dentro do executável e é registrada
//! só neste processo (`text.rs`).
#![allow(dead_code)]

pub const FONT: &str = "Tungsten PS Icones";
pub const ARQUIVO: &[u8] = include_bytes!("../assets/console/icones/tungsten-ps.ttf");

pub const CASA: char = '\u{e101}';
pub const PILHA: char = '\u{e102}';
pub const SINO: char = '\u{e103}';
pub const BASE: char = '\u{e104}';
pub const NOTA: char = '\u{e105}';
pub const BAIXAR: char = '\u{e106}';
pub const SOM: char = '\u{e107}';
pub const MUDO: char = '\u{e108}';
pub const MIC: char = '\u{e109}';
pub const CONTROLE: char = '\u{e10a}';
pub const ENERGIA: char = '\u{e10b}';
pub const AMIGOS: char = '\u{e10c}';
pub const TROFEU: char = '\u{e10d}';
pub const MEGAFONE: char = '\u{e10e}';
pub const CAPTURA: char = '\u{e10f}';
pub const DISCO: char = '\u{e110}';
pub const TENDENCIA: char = '\u{e111}';
pub const LADRILHOS: char = '\u{e112}';
pub const COMETA: char = '\u{e113}';
pub const GLOBO: char = '\u{e114}';
pub const CUBO: char = '\u{e115}';
pub const TELA: char = '\u{e116}';
pub const PESSOA: char = '\u{e117}';
pub const STATUS: char = '\u{e118}';
pub const ROSTO: char = '\u{e119}';
pub const SAIR: char = '\u{e11a}';
pub const RELOGIO: char = '\u{e11b}';
pub const ORDEM: char = '\u{e11c}';
pub const GRADE: char = '\u{e11d}';
pub const FINOS: char = '\u{e11e}';
pub const PONTOS: char = '\u{e11f}';
pub const SETA: char = '\u{e120}';
pub const GUARDAR: char = '\u{e121}';
pub const CELULAR: char = '\u{e122}';
pub const ESCUDO: char = '\u{e123}';
pub const PALETA: char = '\u{e124}';
pub const NUVEM: char = '\u{e125}';
pub const ELO: char = '\u{e126}';
pub const FOTO: char = '\u{e127}';
pub const GRAVAR: char = '\u{e128}';
pub const PARAR: char = '\u{e129}';
pub const TOCAR: char = '\u{e12a}';
pub const VENTO: char = '\u{e12b}';
pub const MEDIDOR: char = '\u{e12c}';
pub const FECHAR: char = '\u{e12d}';
pub const CORACAO: char = '\u{e12e}';
pub const CORACAO_CHEIO: char = '\u{e12f}';
pub const CERTO: char = '\u{e130}';
pub const LUPA: char = '\u{e131}';
pub const ENGRENAGEM: char = '\u{e132}';
pub const APPS: char = '\u{e133}';
pub const FLIPER: char = '\u{e134}';
pub const CADEADO: char = '\u{e135}';
pub const CAMADAS: char = '\u{e136}';
pub const PASTA: char = '\u{e137}';
pub const MAIS: char = '\u{e138}';
pub const GIRAR: char = '\u{e139}';
pub const DESLIGAR: char = '\u{e13a}';
pub const REINICIO: char = '\u{e13b}';
pub const ENTRADA: char = '\u{e13c}';
pub const NIVEL_DO_MIC: char = '\u{e13d}';
pub const PAUSA: char = '\u{e13e}';
pub const PROXIMA: char = '\u{e13f}';
pub const ANTERIOR: char = '\u{e140}';
pub const SILENCIO: char = '\u{e141}';
pub const MAIUSCULA: char = '\u{e142}';
pub const MAIUSCULA_CHEIA: char = '\u{e143}';
pub const TRAVADA: char = '\u{e144}';
pub const ESPACO: char = '\u{e145}';
pub const APAGAR: char = '\u{e146}';
pub const PARA_DIREITA: char = '\u{e147}';
pub const PARA_BAIXO: char = '\u{e148}';
pub const PARA_ESQUERDA: char = '\u{e149}';
pub const PARA_CIMA: char = '\u{e14a}';
pub const TRIANGULO: char = '\u{e14b}';
pub const QUADRADO: char = '\u{e14c}';
pub const FONE: char = '\u{e14d}';
pub const BALOES: char = '\u{e14e}';
pub const GRUPO: char = '\u{e14f}';

pub const GLYPHS: &[char] = &[
    CASA, PILHA, SINO, BASE, NOTA, BAIXAR, SOM, MUDO, MIC, CONTROLE,
    ENERGIA, AMIGOS, TROFEU, MEGAFONE, CAPTURA, DISCO, TENDENCIA, LADRILHOS, COMETA, GLOBO,
    CUBO, TELA, PESSOA, STATUS, ROSTO, SAIR, RELOGIO, ORDEM, GRADE, FINOS,
    PONTOS, SETA, GUARDAR, CELULAR, ESCUDO, PALETA, NUVEM, ELO, FOTO, GRAVAR,
    PARAR, TOCAR, VENTO, MEDIDOR, FECHAR, CORACAO, CORACAO_CHEIO, CERTO, LUPA, ENGRENAGEM,
    APPS, FLIPER, CADEADO, CAMADAS, PASTA, MAIS, GIRAR,
    DESLIGAR, REINICIO, ENTRADA, NIVEL_DO_MIC, PAUSA, PROXIMA, ANTERIOR, SILENCIO,
    MAIUSCULA, MAIUSCULA_CHEIA, TRAVADA, ESPACO, APAGAR, PARA_DIREITA, PARA_BAIXO, PARA_ESQUERDA, PARA_CIMA, TRIANGULO, QUADRADO, FONE, BALOES, GRUPO,
];
