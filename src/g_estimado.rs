//! O G ESTIMADO DE UM JOGO: até onde os 10% que mais jogaram costumam chegar. Num jogo de
//! 1000 G em que eles fizeram 800, "G estimado 800": é o placar que dá para esperar sem se
//! matar, tirando o que quase ninguém faz.
//!
//! A CONTA. O Xbox diz quantos por cento dos jogadores têm cada conquista, e não o placar de
//! cada jogador. Uma conquista que 10% ou mais têm é uma que os 10% da frente têm; a soma do
//! placar delas é a estimativa. (Supõe que quem tem as raras tem as comuns também. É quase
//! sempre assim, mas é o motivo de a tela dizer "estimado".)
//!
//! DE ONDE VEM A PORCENTAGEM. A varredura do perfil não a traz; a consulta de um jogo, sim.
//! A thread do Xbox pergunta os que faltam um de cada vez, devagar (ver `PASSO`), e o
//! resultado fica em `%LOCALAPPDATA%\Vitrine\g-estimado.json`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::perfil::{Conquista, Perfil};

/// Os da frente: os 10% que mais fizeram no jogo.
const DA_FRENTE: f32 = 10.0;
/// Sem a porcentagem de mais do que isto do placar, o jogo não é estimado.
const SEM_PORCENTAGEM: f32 = 0.2;

/// Entre um jogo e outro. O Xbox aceita uns 150 pedidos a cada 5 minutos por conta: um a cada
/// 4 s usa metade, e o resto fica para o que a pessoa abrir.
pub const PASSO: Duration = Duration::from_secs(4);
/// Sem nada a buscar (ou sem conta, ou com um jogo aberto).
pub const OCIOSO: Duration = Duration::from_secs(60);
/// O jogo cuja consulta falhou espera isto.
const DE_NOVO: Duration = Duration::from_secs(6 * 3600);
/// As porcentagens andam devagar.
const VALIDADE_DIAS: u32 = 60;

/// O G estimado de um jogo, das conquistas dele (placar e porcentagem). `None` sem
/// porcentagem bastante. Tudo em zero é o serviço que não a mandou, não um jogo impossível.
pub fn do_jogo(conquistas: impl IntoIterator<Item = (u32, Option<f32>)>) -> Option<u32> {
    let (mut soma, mut sem, mut total, mut alguma) = (0u32, 0u32, 0u32, false);
    for (gs, pct) in conquistas {
        total += gs;
        match pct.filter(|p| *p >= 0.0) {
            Some(p) => {
                alguma |= p > 0.0;
                if p >= DA_FRENTE { soma += gs; }
            }
            None => sem += gs,
        }
    }
    (alguma && total > 0 && sem as f32 <= total as f32 * SEM_PORCENTAGEM).then_some(soma)
}

pub fn da_lista(lista: &[Conquista]) -> Option<u32> {
    do_jogo(lista.iter().map(|c| (c.gs, c.pct())))
}

/// Um jogo no arquivo. `g` vazio: o Xbox respondeu, sem porcentagem que preste.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
struct Guardado {
    g: Option<u32>,
    /// Dias desde 1970.
    dia: u32,
}

/// Título → G estimado, para a tela.
pub type Mapa = HashMap<u64, u32>;

#[derive(Default)]
struct Estado {
    guardados: HashMap<u64, Guardado>,
    /// O que a tela lê: refeito só quando algo muda.
    mapa: Arc<Mapa>,
    falhas: HashMap<u64, Instant>,
    ultima_falha: Option<Instant>,
    /// As porcentagens que chegaram e ainda não foram para o perfil: título → (conquista, %).
    chegaram: HashMap<u64, Vec<(String, f32)>>,
    /// Os perguntados nesta sessão, para não repetir.
    perguntados: std::collections::HashSet<u64>,
    /// O perfil de onde as listas já foram lidas (o endereço dele).
    lido: usize,
    por_gravar: usize,
}

impl Estado {
    fn anotar(&mut self, title_id: u64, g: Option<u32>, dia: u32) {
        self.falhas.remove(&title_id);
        self.guardados.insert(title_id, Guardado { g, dia });
        self.por_gravar += 1;
    }

    fn refazer_mapa(&mut self) {
        self.mapa = Arc::new(self.guardados.iter().filter_map(|(id, guardado)| Some((*id, guardado.g?))).collect());
    }

    /// As listas do perfil que já têm porcentagem (os jogos de 360, os que a pessoa abriu).
    fn absorver(&mut self, perfil: &Perfil, dia: u32) -> bool {
        let mut mudou = false;
        for j in &perfil.jogos {
            if self.guardados.contains_key(&j.title_id) { continue; }
            if let Some(g) = da_lista(&j.conquistas) {
                self.anotar(j.title_id, Some(g), dia);
                mudou = true;
            }
        }
        mudou
    }

    /// O jogo tem a estimativa, mas a lista dele no perfil está sem a porcentagem: sem ela a tela
    /// de troféus do tema PS5 não sabe o que é ouro, prata ou bronze.
    fn falta_no_perfil(&self, j: &crate::perfil::Jogo) -> bool {
        !self.perguntados.contains(&j.title_id) && !j.conquistas.is_empty() && j.conquistas.iter().all(|c| c.raridade <= 0.0)
    }

    /// Põe no perfil as porcentagens que chegaram. `true` se alguma entrou.
    fn completar(&mut self, perfil: &mut Perfil) -> bool {
        let mut mudou = false;
        for j in &mut perfil.jogos {
            let Some(lista) = self.chegaram.remove(&j.title_id) else { continue };
            let sabidas: HashMap<&str, f32> = lista.iter().map(|(id, r)| (id.as_str(), *r)).collect();
            for c in &mut j.conquistas {
                if let Some(r) = sabidas.get(c.id.as_str()) { mudou |= c.raridade != *r; c.raridade = *r; }
            }
        }
        self.chegaram.clear();
        mudou
    }

    /// O próximo jogo a perguntar (título, 360): na ordem do perfil, o jogado por último primeiro.
    fn proximo(&self, perfil: &Perfil, dia: u32) -> Option<(u64, bool)> {
        perfil.jogos.iter()
            .filter(|j| self.guardados.get(&j.title_id).is_none_or(|g| dia.saturating_sub(g.dia) > VALIDADE_DIAS || (g.g.is_some() && self.falta_no_perfil(j))))
            .find(|j| self.falhas.get(&j.title_id).is_none_or(|f| f.elapsed() > DE_NOVO))
            .map(|j| (j.title_id, j.x360))
    }
}

fn estado() -> MutexGuard<'static, Option<Estado>> {
    static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
    let mut e = ESTADO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if e.is_none() {
        let guardados = std::fs::read(arquivo()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut novo = Estado { guardados, ..Default::default() };
        novo.refazer_mapa();
        *e = Some(novo);
    }
    e
}

fn com<R>(f: impl FnOnce(&mut Estado) -> R) -> R {
    f(estado().as_mut().expect("aberto em `estado`"))
}

fn arquivo() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("g-estimado.json")
}

fn hoje() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as u32)
}

/// O que a tela mostra.
pub fn atuais() -> Arc<Mapa> {
    com(|e| e.mapa.clone())
}

/// A lista nova de um jogo, com as porcentagens.
pub fn anotar(title_id: u64, estimado: Option<u32>) {
    com(|e| {
        e.anotar(title_id, estimado, hoje());
        e.refazer_mapa();
    });
}

/// A lista de um jogo, que a fila perguntou: a estimativa e, para o perfil, as porcentagens.
pub fn chegou(title_id: u64, lista: &[Conquista]) {
    com(|e| {
        e.perguntados.insert(title_id);
        e.anotar(title_id, da_lista(lista), hoje());
        e.refazer_mapa();
        let sabidas: Vec<(String, f32)> = lista.iter().filter(|c| c.raridade > 0.0).map(|c| (c.id.clone(), c.raridade)).collect();
        if !sabidas.is_empty() { e.chegaram.insert(title_id, sabidas); }
    });
}

pub fn completar(perfil: &mut Perfil) -> bool { com(|e| e.completar(perfil)) }
pub fn tem_porcentagens() -> bool { com(|e| !e.chegaram.is_empty()) }

pub fn falhou(title_id: u64) {
    com(|e| {
        e.falhas.insert(title_id, Instant::now());
        e.ultima_falha = Some(Instant::now());
    });
}

/// Lê do perfil o que ele já sabe (uma vez por perfil). `true` se a tela tem o que mudar.
pub fn absorver(perfil: &Arc<Perfil>) -> bool {
    com(|e| {
        let endereco = Arc::as_ptr(perfil) as usize;
        if std::mem::replace(&mut e.lido, endereco) == endereco { return false; }
        let mudou = e.absorver(perfil, hoje());
        if mudou { e.refazer_mapa(); }
        mudou
    })
}

pub fn proximo(perfil: &Perfil) -> Option<(u64, bool)> {
    com(|e| {
        // Uma falha costuma ser a rede: espera um pouco, em vez de reprovar a fila inteira.
        if e.ultima_falha.is_some_and(|f| f.elapsed() < OCIOSO - PASSO) { return None; }
        e.proximo(perfil, hoje())
    })
}

/// Grava a cada tantos jogos; `tudo` (a fila acabou, ou parou) grava o que houver. `true` se
/// gravou: é quando a tela também é avisada, e não a cada jogo (cada aviso refaz o quadro).
pub fn guardar(tudo: bool) -> bool {
    let json = com(|e| {
        if e.por_gravar == 0 || (!tudo && e.por_gravar < 15) { return None; }
        e.por_gravar = 0;
        serde_json::to_vec(&e.guardados).ok()
    });
    let Some(json) = json else { return false };
    let caminho = arquivo();
    if let Some(pasta) = caminho.parent() { let _ = std::fs::create_dir_all(pasta); }
    let tmp = caminho.with_extension("tmp");
    if std::fs::write(&tmp, json).is_ok() { let _ = std::fs::rename(tmp, caminho); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perfil::Jogo;

    fn jogo(id: u64, conquistas: &[(u32, f32)]) -> Jogo {
        Jogo { title_id: id, total: conquistas.len() as u32, conquistas: conquistas.iter().map(|&(gs, raridade)| Conquista { gs, raridade, ..Default::default() }).collect(), ..Default::default() }
    }

    #[test]
    fn e_o_placar_do_que_dez_por_cento_fizeram() {
        assert_eq!(do_jogo([(300, Some(80.0)), (500, Some(10.0)), (200, Some(9.9))]), Some(800));
        assert_eq!(do_jogo([(1000, Some(3.0))]), Some(0), "ninguém da frente fez nada");
        assert_eq!(do_jogo([(1000, Some(60.0))]), Some(1000), "nunca passa do jogo inteiro");
    }

    #[test]
    fn sem_porcentagem_nao_inventa() {
        assert_eq!(do_jogo([]), None);
        assert_eq!(do_jogo([(10, None), (20, None)]), None);
        assert_eq!(do_jogo([(10, Some(0.0)), (20, Some(0.0))]), None, "tudo em zero: o serviço não mandou");
        assert_eq!(do_jogo([(50, Some(30.0)), (50, None)]), None, "falta metade");
        assert_eq!(do_jogo([(90, Some(30.0)), (10, None)]), Some(90), "falta pouco");
        assert_eq!(do_jogo([(0, Some(30.0))]), None, "sem placar nenhum");
        assert_eq!(da_lista(&jogo(1, &[(10, -1.0)]).conquistas), None);
    }

    #[test]
    fn as_porcentagens_vao_para_a_lista_do_perfil() {
        let mut e = Estado::default();
        let mut p = Perfil { jogos: vec![jogo(1, &[(10, -1.0), (20, -1.0)]), jogo(2, &[(10, 25.0)])], ..Default::default() };
        for (n, c) in p.jogos[0].conquistas.iter_mut().enumerate() { c.id = n.to_string(); }
        e.anotar(1, Some(10), 100);
        e.anotar(2, Some(10), 100);
        assert_eq!(e.proximo(&p, 100), Some((1, false)), "tem a estimativa, mas a lista está sem a porcentagem");
        e.perguntados.insert(1);
        assert_eq!(e.proximo(&p, 100), None, "uma vez por sessão");
        e.chegaram.insert(1, vec![("1".into(), 4.5)]);
        assert!(e.completar(&mut p));
        assert_eq!(p.jogos[0].conquistas.iter().map(|c| c.raridade).collect::<Vec<_>>(), [-1.0, 4.5]);
        assert!(!e.completar(&mut p), "só uma vez");
        assert_eq!(p.jogos[1].conquistas[0].raridade, 25.0);
    }

    #[test]
    fn a_fila_pergunta_so_o_que_falta_e_na_ordem() {
        let mut e = Estado::default();
        let p = Perfil { jogos: vec![jogo(1, &[(10, -1.0)]), jogo(2, &[(10, 25.0)]), jogo(3, &[])], ..Default::default() };
        assert!(e.absorver(&p, 100), "o 2 já veio com a porcentagem");
        assert!(!e.absorver(&p, 100));
        assert_eq!(e.proximo(&p, 100), Some((1, false)));
        // Falhou: passa para o próximo, sem travar a fila.
        e.falhas.insert(1, Instant::now());
        assert_eq!(e.proximo(&p, 100), Some((3, false)));
        // Respondeu sem porcentagem: não pergunta de novo, e a tela não mostra nada.
        e.anotar(3, None, 100);
        assert_eq!(e.proximo(&p, 100), None);
        e.refazer_mapa();
        assert_eq!(*e.mapa, Mapa::from([(2, 10)]));
        // Velho: pergunta de novo, e o número antigo continua na tela até lá.
        assert_eq!(e.proximo(&p, 100 + VALIDADE_DIAS + 1), Some((2, false)));
        assert!(e.mapa.contains_key(&2));
    }
}
