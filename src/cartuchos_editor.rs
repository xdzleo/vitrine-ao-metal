//! A ficha do jogo na Steam, editada pela pessoa dentro dos Ajustes do jogo.
//!
//! É UM MODO DA MESMA LISTA (`layout::ajustes_linhas`): cada tema desenha as linhas daqui como
//! já desenha as outras, com o mesmo controle. Aqui não há disco nem rede: quem grava e procura
//! é o laço, pelo `Faz` que cada aperto devolve.
//!
//! O QUE A PESSOA ESCREVE GANHA DO AUTOMÁTICO, e apagar o texto volta a ele.

use crate::cartuchos_ficha::{self as ficha, Edicao, Ficha, ARTES, CATEGORIAS};
use crate::cartuchos_preparo::{Achado, Preparado};
use crate::system_icons as ic;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linha {
    Nome, Jogo, Descricao, Desenvolvedora, Distribuidora, Lancamento, Categorias, Artes, Automatico,
    /// Dentro de "Jogo na loja da Steam".
    SteamAutomatico, Procurar, Achado(usize), ForaDaSteam,
    Categoria(u32),
    Arte(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pagina { #[default] Ficha, Jogo, Categorias, Artes }

/// O que o aperto pede ao laço.
#[derive(Clone, Debug, PartialEq)]
pub enum Faz { Nada, Escrever, Gravar, Procurar(String) }

#[derive(Clone, Debug, Default)]
pub struct Editor {
    /// O número do jogo (`cartuchos_abrir::id_do_alvo`).
    pub id: String,
    pub titulo: String,
    pub edicao: Edicao,
    /// O que o Matrix montou.
    pub montada: Option<Arc<Preparado>>,
    pub pagina: Pagina,
    pub achados: Vec<Achado>,
    /// O que foi perguntado à loja e ainda não teve resposta.
    pub procurando: Option<String>,
    /// O texto no teclado e a linha que ele vai preencher.
    pub rascunho: String,
    pub campo: Option<Linha>,
    /// Um valor recusado, dito na própria linha.
    pub recusa: Option<(Linha, &'static str)>,
}

impl Editor {
    pub fn novo(id: String, titulo: String, edicao: Edicao, montada: Option<Arc<Preparado>>) -> Self { Self { id, titulo, edicao, montada, ..Default::default() } }

    /// A ficha como vai ficar: a montada com o que a pessoa escreveu por cima.
    fn agora(&self) -> Ficha {
        let base = self.montada.as_ref().map(|m| m.ficha.clone()).unwrap_or_else(|| Ficha { nome: ficha::limpar_nome(&self.titulo), ..Default::default() });
        self.edicao.aplicar(base)
    }

    pub fn linhas(&self) -> Vec<Linha> {
        use Linha::*;
        match self.pagina {
            Pagina::Ficha => {
                let mut v = vec![Nome, Jogo, Descricao, Desenvolvedora, Distribuidora, Lancamento, Categorias, Artes];
                if !self.edicao.vazia() { v.push(Automatico); }
                v
            }
            Pagina::Jogo => [SteamAutomatico, Procurar].into_iter().chain((0..self.achados.len()).map(Achado)).chain([ForaDaSteam]).collect(),
            Pagina::Categorias => CATEGORIAS.iter().map(|(n, _)| Categoria(*n)).collect(),
            Pagina::Artes => (0..ARTES.len()).map(Arte).collect(),
        }
    }

    pub fn nome_da_pagina(&self) -> &'static str {
        match self.pagina { Pagina::Ficha => "Ficha na Steam", Pagina::Jogo => "Jogo na loja da Steam", Pagina::Categorias => "Categorias", Pagina::Artes => "Artes" }
    }

    fn editada(&self, l: Linha) -> bool {
        let e = &self.edicao;
        match l {
            Linha::Nome => e.nome.is_some(),
            Linha::Jogo => e.steam.is_some(),
            Linha::Descricao => e.descricao.is_some(),
            Linha::Desenvolvedora => e.desenvolvedora.is_some(),
            Linha::Distribuidora => e.distribuidora.is_some(),
            Linha::Lancamento => e.lancamento.is_some(),
            Linha::Categorias => e.categorias.is_some(),
            Linha::Artes => !e.artes.is_empty(),
            Linha::Arte(i) => e.artes.contains_key(ARTES[i].0),
            _ => false,
        }
    }

    /// O texto de uma linha: (título, detalhe, ícone, marcada).
    pub fn texto(&self, l: Linha) -> (String, String, char, Option<bool>) {
        let f = self.agora();
        let montada = self.montada.as_deref();
        let recusa = self.recusa.filter(|(de, _)| *de == l).map(|(_, r)| r.to_string());
        // O valor, e se foi a pessoa que escreveu.
        let valor = |v: String| recusa.clone().unwrap_or_else(|| match (v.is_empty(), self.editada(l)) {
            (true, _) => "Sem informação. A página na Steam fica sem esta parte".into(),
            (false, true) => format!("{v} · escrito por você"),
            (false, false) => v,
        });
        let linha = |titulo: &str, detalhe: String, icone: char| (titulo.to_string(), detalhe, icone, None);
        match l {
            Linha::Nome => linha("Nome", valor(f.nome), ic::GAME),
            Linha::Jogo => linha("Jogo na loja da Steam", match (self.edicao.steam, f.steam) {
                (Some(0), _) => "Fora da loja · escolhido por você".into(),
                (Some(n), s) if s != n => format!("Número {n} · escolhido por você"),
                (Some(_), _) => format!("{} · escolhido por você", self.nome_na_loja()),
                (None, 0) if montada.is_some_and(|m| m.duvida) => "Há mais de um jogo com este nome. Escolha qual é".into(),
                (None, 0) => "Não achei na loja. A ficha é a do Matrix".into(),
                (None, _) => format!("{} · achado sozinho", self.nome_na_loja()),
            }, ic::LINK),
            Linha::Descricao => linha("Descrição", valor(f.descricao), ic::LIBRARY),
            Linha::Desenvolvedora => linha("Desenvolvedora", valor(f.desenvolvedoras.join("; ")), ic::PEOPLE),
            Linha::Distribuidora => linha("Distribuidora", valor(f.distribuidoras.join("; ")), ic::PEOPLE),
            Linha::Lancamento => linha("Lançamento", valor(por_extenso(f.lancamento)), ic::CALENDAR),
            Linha::Categorias => linha("Categorias", valor(CATEGORIAS.iter().filter(|(n, _)| f.categorias.contains(n)).map(|(_, t)| *t).collect::<Vec<_>>().join(", ")), ic::TAG),
            Linha::Artes => {
                let n = ARTES.iter().filter(|(v, _)| montada.is_some_and(|m| m.artes.contains_key(*v)) || self.edicao.artes.contains_key(*v)).count();
                let suas = match self.edicao.artes.len() { 0 => String::new(), 1 => " · 1 escolhida por você".into(), n => format!(" · {n} escolhidas por você") };
                linha("Artes", format!("{n} de {}{suas}", ARTES.len()), ic::MONITOR)
            }
            Linha::Automatico => linha("Voltar tudo ao automático", "Apaga o que você escreveu e escolheu nesta ficha".into(), ic::REFRESH),
            Linha::SteamAutomatico => ("Achar sozinho".into(), "Usa a loja só quando não há dúvida de que é o mesmo jogo".into(), ic::REFRESH, Some(self.edicao.steam.is_none())),
            Linha::Procurar => {
                let detalhe = if self.procurando.is_some() { "Procurando…" } else { "Pelo nome, pelo número ou pelo endereço da página" };
                linha("Procurar na loja", recusa.unwrap_or_else(|| detalhe.into()), ic::SEARCH)
            }
            Linha::Achado(i) => match self.achados.get(i) {
                Some(a) => (if a.ano > 0 { format!("{} ({})", a.nome, a.ano) } else { a.nome.clone() }, format!("Número {} · ficha e artes oficiais", a.appid), ic::GAME, Some(self.edicao.steam == Some(a.appid))),
                None => linha("", String::new(), ic::GAME),
            },
            Linha::ForaDaSteam => ("Não está na loja".into(), "Usa a ficha montada pelo Matrix".into(), ic::CLOSE, Some(self.edicao.steam == Some(0))),
            Linha::Categoria(n) => {
                let on = f.categorias.contains(&n);
                (CATEGORIAS.iter().find(|(c, _)| *c == n).map(|c| c.1).unwrap_or_default().to_string(), if on { "Aparece na página do jogo" } else { "Não aparece" }.into(), ic::APPS, Some(on))
            }
            Linha::Arte(i) => {
                let (vaga, nome) = ARTES[i];
                let detalhe = recusa.unwrap_or_else(|| match self.edicao.artes.get(vaga) {
                    Some(de) => format!("{de} · escolhida por você"),
                    None if montada.is_some_and(|m| m.artes.contains_key(vaga)) => "Automática. Aperte A para usar outra imagem".into(),
                    None => "Sem imagem. Aperte A para pôr uma".into(),
                });
                linha(nome, detalhe, ic::MONITOR)
            }
        }
    }

    fn nome_na_loja(&self) -> String {
        let f = self.montada.as_ref().map(|m| &m.ficha);
        let n = self.edicao.steam.or(f.map(|f| f.steam)).unwrap_or(0);
        self.achados.iter().find(|a| a.appid == n).map(|a| a.nome.clone())
            // Com o nome mudado pela pessoa, o da ficha não é o da loja.
            .or_else(|| f.filter(|f| f.steam == n && self.edicao.nome.is_none()).map(|f| f.nome.clone()))
            .unwrap_or_else(|| format!("Número {n}"))
    }

    pub fn aceitar(&mut self, l: Linha) -> Faz {
        self.recusa = None;
        let f = self.agora();
        let escrever = |e: &mut Self, texto: String| { e.rascunho = texto; e.campo = Some(l); Faz::Escrever };
        match l {
            Linha::Nome => escrever(self, f.nome),
            Linha::Descricao => escrever(self, f.descricao),
            Linha::Desenvolvedora => escrever(self, f.desenvolvedoras.join("; ")),
            Linha::Distribuidora => escrever(self, f.distribuidoras.join("; ")),
            Linha::Lancamento => { let d = ficha::iso_da_data(f.lancamento); escrever(self, d.split('-').rev().collect::<Vec<_>>().join("/")) }
            Linha::Procurar => escrever(self, ficha::limpar_nome(&self.titulo)),
            Linha::Arte(i) => { let de = self.edicao.artes.get(ARTES[i].0).cloned().unwrap_or_default(); escrever(self, de) }
            Linha::Jogo => { self.pagina = Pagina::Jogo; Faz::Nada }
            Linha::Categorias => { self.pagina = Pagina::Categorias; Faz::Nada }
            Linha::Artes => { self.pagina = Pagina::Artes; Faz::Nada }
            Linha::Automatico => { self.edicao = Edicao::default(); Faz::Gravar }
            Linha::SteamAutomatico => { self.edicao.steam = None; Faz::Gravar }
            Linha::ForaDaSteam => { self.edicao.steam = Some(0); Faz::Gravar }
            Linha::Achado(i) => match self.achados.get(i) { Some(a) => { self.edicao.steam = Some(a.appid); Faz::Gravar } None => Faz::Nada },
            Linha::Categoria(n) => {
                let mut v: Vec<u32> = CATEGORIAS.iter().map(|c| c.0).filter(|c| f.categorias.contains(c)).collect();
                match v.iter().position(|c| *c == n) { Some(i) => { v.remove(i); } None => v.push(n) }
                self.edicao.categorias = Some(v);
                Faz::Gravar
            }
        }
    }

    /// B: a página de dentro volta para a ficha. `None`: já estava nela, e o editor fecha.
    pub fn voltar(&mut self) -> Option<Linha> {
        self.recusa = None;
        let de = match self.pagina { Pagina::Ficha => return None, Pagina::Jogo => Linha::Jogo, Pagina::Categorias => Linha::Categorias, Pagina::Artes => Linha::Artes };
        self.pagina = Pagina::Ficha;
        Some(de)
    }

    /// O texto foi confirmado no teclado. Vazio volta ao automático.
    pub fn digitado(&mut self) -> Faz {
        let Some(l) = self.campo.take() else { return Faz::Nada };
        let texto = std::mem::take(&mut self.rascunho).split_whitespace().collect::<Vec<_>>().join(" ");
        let posto = (!texto.is_empty()).then(|| texto.clone());
        let montada = self.montada.as_ref().map(|m| &m.ficha);
        // Confirmar sem mudar nada não é uma edição.
        if !self.editada(l) && self.edicao.aplicar(Ficha::default()) == Ficha::default() {
            let igual = match l { Linha::Nome => montada.map(|f| f.nome.clone()), Linha::Descricao => montada.map(|f| f.descricao.clone()), Linha::Desenvolvedora => montada.map(|f| f.desenvolvedoras.join("; ")), Linha::Distribuidora => montada.map(|f| f.distribuidoras.join("; ")), _ => None };
            if igual.is_some_and(|i| i == texto) { return Faz::Nada; }
        }
        let e = &mut self.edicao;
        match l {
            Linha::Nome => e.nome = posto,
            Linha::Descricao => e.descricao = posto,
            Linha::Desenvolvedora => e.desenvolvedora = posto,
            Linha::Distribuidora => e.distribuidora = posto,
            Linha::Lancamento => match (posto, ficha::data_digitada(&texto)) {
                (None, _) => e.lancamento = None,
                (_, Some(d)) => e.lancamento = Some(d),
                _ => { self.recusa = Some((l, "Não entendi a data. Escreva como 24/02/2017 ou 2017")); return Faz::Nada; }
            },
            Linha::Arte(i) => match posto {
                None => { e.artes.remove(ARTES[i].0); }
                Some(de) => {
                    let de = de.trim_matches('"').to_string();
                    if !de.starts_with("https://") && !std::path::Path::new(&de).is_file() {
                        self.recusa = Some((l, "Não achei esta imagem. Escreva o caminho dela no PC ou um endereço https://"));
                        return Faz::Nada;
                    }
                    e.artes.insert(ARTES[i].0.into(), de);
                }
            },
            Linha::Procurar => {
                if texto.is_empty() { return Faz::Nada; }
                self.procurando = Some(texto.clone());
                self.achados.clear();
                return Faz::Procurar(texto);
            }
            _ => return Faz::Nada,
        }
        Faz::Gravar
    }

    /// A loja respondeu a `texto` (`None`: não respondeu). A resposta de uma pergunta antiga não vale.
    pub fn chegaram(&mut self, texto: &str, achados: &Option<Vec<Achado>>) {
        if self.procurando.take_if(|p| *p == texto).is_none() { return; }
        self.recusa = match achados { None => Some((Linha::Procurar, "A loja da Steam não respondeu. Tente de novo")), Some(v) if v.is_empty() => Some((Linha::Procurar, "Nenhum jogo com este nome na loja")), _ => None };
        self.achados = achados.clone().unwrap_or_default();
    }

    pub fn titulo_do_teclado(&self) -> &'static str {
        match self.campo {
            Some(Linha::Nome) => "Nome na Steam",
            Some(Linha::Descricao) => "Descrição",
            Some(Linha::Desenvolvedora) => "Desenvolvedora",
            Some(Linha::Distribuidora) => "Distribuidora",
            Some(Linha::Lancamento) => "Data de lançamento",
            Some(Linha::Arte(i)) => ARTES[i].1,
            _ => "Procurar na loja da Steam",
        }
    }
    pub fn dica_do_teclado(&self) -> &'static str {
        match self.campo {
            Some(Linha::Lancamento) => "Exemplo: 24/02/2017 (vazio volta ao automático)...",
            Some(Linha::Arte(_)) => "Caminho no PC ou https:// (vazio volta à automática)...",
            Some(Linha::Desenvolvedora | Linha::Distribuidora) => "Mais de uma, separe com ; (vazio volta ao automático)...",
            Some(Linha::Procurar) => "Nome, número ou endereço da página...",
            _ => "Vazio volta ao automático...",
        }
    }
}

/// "24 de fev. de 2017", como a Steam em português escreve.
fn por_extenso(s: i64) -> String {
    const MESES: [&str; 12] = ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."];
    if s <= 0 { return String::new(); }
    let (a, m, d) = crate::sources::dia_civil(s.div_euclid(86_400));
    format!("{d} de {} de {a}", MESES[(m as usize).clamp(1, 12) - 1])
}

/// Uma ficha para as capturas de tela.
pub fn exemplo(titulo: &str) -> Editor {
    let mut p = Preparado::default();
    p.ficha = Ficha {
        nome: ficha::limpar_nome(titulo), descricao: "Desafie o deus dos mortos enquanto luta para sair do Submundo neste jogo de ação.".into(),
        desenvolvedoras: vec!["Supergiant Games".into()], distribuidoras: vec!["Supergiant Games".into()],
        lancamento: ficha::data_iso("2020-09-17"), categorias: vec![2, 28], steam: 1145360, ..Default::default()
    };
    for (vaga, _) in ARTES { p.artes.insert(vaga.into(), String::new()); }
    let edicao = Edicao { distribuidora: Some("Supergiant Games".into()), ..Default::default() };
    Editor::novo(String::new(), titulo.into(), edicao, Some(Arc::new(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut p = Preparado::default();
        p.ficha = Ficha { nome: "Hades".into(), descricao: "Fuja.".into(), desenvolvedoras: vec!["Supergiant".into()], lancamento: ficha::data_iso("2020-09-17"), categorias: vec![2, 23], steam: 1145360, ..Default::default() };
        p.artes.insert("em_pe".into(), "em_pe.jpg".into());
        Editor::novo("0123456789abcdef".into(), "Hades [FitGirl]".into(), Edicao::default(), Some(Arc::new(p)))
    }
    fn digita(e: &mut Editor, l: Linha, t: &str) -> Faz { assert_eq!(e.aceitar(l), Faz::Escrever); e.rascunho = t.into(); e.digitado() }

    #[test]
    fn escreve_e_volta_ao_automatico() {
        let mut e = editor();
        assert_eq!(e.aceitar(Linha::Nome), Faz::Escrever);
        assert_eq!(e.rascunho, "Hades", "o campo abre com o que está valendo");
        assert_eq!(e.digitado(), Faz::Nada, "confirmar sem mudar não é edição");
        assert!(e.edicao.vazia() && !e.linhas().contains(&Linha::Automatico));
        assert_eq!(digita(&mut e, Linha::Nome, "  Meu   Hades "), Faz::Gravar);
        assert_eq!(e.edicao.nome.as_deref(), Some("Meu Hades"));
        assert!(e.texto(Linha::Nome).1.contains("escrito por você") && e.linhas().contains(&Linha::Automatico));
        assert_eq!(digita(&mut e, Linha::Nome, ""), Faz::Gravar);
        assert!(e.edicao.vazia());
        assert!(e.texto(Linha::Distribuidora).1.starts_with("Sem informação"));
        assert_eq!(e.texto(Linha::Lancamento).1, "17 de set. de 2020");
    }

    #[test]
    fn data_e_imagem_ruins_sao_recusadas_na_linha() {
        let mut e = editor();
        assert_eq!(digita(&mut e, Linha::Lancamento, "ontem"), Faz::Nada);
        assert!(e.texto(Linha::Lancamento).1.contains("Não entendi") && e.edicao.vazia());
        assert_eq!(digita(&mut e, Linha::Lancamento, "24/02/2017"), Faz::Gravar);
        assert_eq!(e.edicao.lancamento.as_deref(), Some("2017-02-24"));
        assert_eq!(digita(&mut e, Linha::Arte(0), r"C:\nao\existe.png"), Faz::Nada);
        assert!(e.edicao.artes.is_empty() && e.texto(Linha::Arte(0)).1.contains("Não achei"));
        assert_eq!(digita(&mut e, Linha::Arte(0), "https://exemplo/x.png"), Faz::Gravar);
        assert!(e.texto(Linha::Artes).1.contains("1 escolhida por você"));
    }

    #[test]
    fn escolhe_o_jogo_da_loja() {
        let mut e = editor();
        assert!(e.texto(Linha::Jogo).1.contains("achado sozinho"));
        e.aceitar(Linha::Jogo);
        assert_eq!(digita(&mut e, Linha::Procurar, "Hades II"), Faz::Procurar("Hades II".into()));
        assert!(e.procurando.is_some());
        e.chegaram("outra coisa", &Some(Vec::new()));
        assert!(e.procurando.is_some(), "resposta de outra pergunta");
        e.chegaram("Hades II", &None);
        assert!(e.texto(Linha::Procurar).1.contains("não respondeu"));
        assert_eq!(digita(&mut e, Linha::Procurar, "Hades II"), Faz::Procurar("Hades II".into()));
        e.chegaram("Hades II", &Some(vec![Achado { appid: 1145350, nome: "Hades II".into(), ano: 2025 }]));
        assert_eq!(e.texto(Linha::Achado(0)).0, "Hades II (2025)");
        assert_eq!(e.aceitar(Linha::Achado(0)), Faz::Gravar);
        assert_eq!(e.edicao.steam, Some(1145350));
        assert_eq!(e.texto(Linha::Achado(0)).3, Some(true));
        assert_eq!(e.aceitar(Linha::ForaDaSteam), Faz::Gravar);
        assert_eq!(e.edicao.steam, Some(0));
        assert_eq!((e.voltar(), e.voltar()), (Some(Linha::Jogo), None));
    }

    #[test]
    fn categoria_liga_e_desliga_sem_mexer_nas_da_loja() {
        let mut e = editor();
        assert_eq!(e.texto(Linha::Categoria(2)).3, Some(true));
        e.aceitar(Linha::Categoria(2));
        e.aceitar(Linha::Categoria(1));
        assert_eq!(e.edicao.categorias, Some(vec![1]));
        assert_eq!(e.agora().categorias, [1, 23], "o selo que a tela não oferece fica");
    }
}
