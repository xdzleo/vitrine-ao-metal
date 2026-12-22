//! BATERIA DOS APARELHOS SEM FIO: controle, mouse, teclado e fone, na barra do console, no
//! menu rápido e em Configurações › Controle e aparelhos, com aviso quando está acabando.
//!
//! NÃO HÁ UM JEITO SÓ DE PERGUNTAR. O Windows só guarda a bateria do que é Bluetooth; os
//! receptores USB falam cada um a sua língua. As fontes, e de onde veio o que se sabe:
//! - GameSir: ver `bateria_controle` (medido no aparelho).
//! - Logitech (receptores Unifying, Bolt e Lightspeed, e o que liga por cabo): HID++, o
//!   protocolo que a própria Logitech publica. Os números das funções foram conferidos na
//!   libratbag (licença MIT).
//! - Mouse com receptor 1D57:FA60 (Attack Shark, Delux e parecidos): ele mesmo conta a carga
//!   a cada ~2 s, sem perguntar. Formato documentado pelos projetos attack-shark-x11-battery e
//!   Attack-Shark-Battery-KDE (licença MIT).
//! - DualSense e DualShock 4: a carga vem no relatório de botões. Posições conferidas na SDL
//!   (licença zlib).
//! - Bluetooth: a propriedade de bateria que o Windows mostra nas Configurações dele.
//! - Controle de Xbox sem fio: XInput, que só diz "vazia, baixa, média ou cheia".
//!
//! SÓ LEITURA: nada aqui muda ajuste de aparelho. Os pedidos do HID++ são de consulta, e o
//! DualSense por Bluetooth no modo simples (sem a carga) fica como está: trocar o modo dele
//! atrapalharia o jogo que está lendo o controle.
//!
//! QUEM DORME NÃO RESPONDE. Um mouse parado desliga o rádio: a última carga continua valendo
//! por `VALIDADE`, marcada como "dormindo". Silêncio nunca vira 0%.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_FriendlyName, DEVPROPKEY, DEVPROPTYPE};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForMultipleObjects, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::aparelhos::{self, Aparelho};

/// Alguma carga mudou: a janela acorda e redesenha.
pub const WM_BATERIA: u32 = WM_APP + 41;
/// A carga muda devagar.
const INTERVALO: Duration = Duration::from_secs(30);
/// Por quanto tempo vale a última carga de um aparelho que parou de responder.
const VALIDADE: Duration = Duration::from_secs(30 * 60);
/// O aparelho Logitech que respondeu descansa por este tempo antes da próxima pergunta.
const DESCANSO: Duration = Duration::from_secs(85);
/// Sem ninguém mexer no PC por este tempo, os Logitech não são perguntados: eles dormem, e a
/// pergunta gastaria a bateria que se quer medir.
const PARADO: Duration = Duration::from_secs(10 * 60);
/// Avisa ao cruzar cada um destes, uma vez por descarga.
const LIMITES: [u8; 3] = [20, 10, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Controle,
    Mouse,
    Teclado,
    Fone,
    Outro,
}

impl Tipo {
    pub fn nome(self) -> &'static str {
        match self {
            Tipo::Controle => "Controle",
            Tipo::Mouse => "Mouse",
            Tipo::Teclado => "Teclado",
            Tipo::Fone => "Fone",
            Tipo::Outro => "Aparelho",
        }
    }
}

impl From<aparelhos::Tipo> for Tipo {
    fn from(t: aparelhos::Tipo) -> Self {
        match t {
            aparelhos::Tipo::Controle => Tipo::Controle,
            aparelhos::Tipo::Teclado => Tipo::Teclado,
            aparelhos::Tipo::Mouse => Tipo::Mouse,
        }
    }
}

/// Um aparelho com a carga conhecida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Identidade entre uma leitura e outra.
    pub chave: String,
    /// O pedaço do caminho do Raw Input que diz "é este" ("vid_1d57&pid_fa60", ou o endereço
    /// Bluetooth), para achar a linha dele nas Configurações.
    pub casa: String,
    pub nome: String,
    pub tipo: Tipo,
    pub porcento: u8,
    pub carregando: bool,
    /// O aparelho só diz "baixa, média, cheia": o número é um palpite.
    pub aproximado: bool,
    /// Parou de responder: é a última carga que ele contou.
    pub dormindo: bool,
}

impl Item {
    /// "82%", ou "~60%" quando o aparelho não diz o número.
    pub fn texto(&self) -> String {
        format!("{}{}%", if self.aproximado { "~" } else { "" }, self.porcento)
    }

    /// "82% de bateria", "82%, carregando", "82% na última leitura (dormindo)".
    pub fn frase(&self) -> String {
        let mut f = self.texto();
        let _ = if self.dormindo {
            write!(f, " na última leitura (dormindo)")
        } else if self.carregando {
            write!(f, ", carregando")
        } else {
            write!(f, " de bateria")
        };
        f
    }

    /// "Mouse · MX Master 3S"; sem repetir quando o nome já diz o que é ("Fone Bluetooth").
    pub fn titulo(&self) -> String {
        titulo(self.tipo.nome(), &self.nome)
    }
}

pub fn titulo(tipo: &str, nome: &str) -> String {
    if nome.to_lowercase().starts_with(&tipo.to_lowercase()) { nome.to_owned() } else { format!("{tipo} · {nome}") }
}

/// Uma carga que cruzou um limite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub titulo: String,
    pub texto: String,
}

#[derive(Default)]
struct Retrato {
    itens: Vec<Item>,
    avisos: Vec<Aviso>,
}

static RETRATO: Mutex<Retrato> = Mutex::new(Retrato { itens: Vec::new(), avisos: Vec::new() });
static VERSAO: AtomicU32 = AtomicU32::new(0);

/// As cargas, se mudaram desde `versao`. Barato: é chamado a cada volta do laço.
pub fn novidade(versao: &mut u32) -> Option<Vec<Item>> {
    let v = VERSAO.load(Ordering::Acquire);
    if v == *versao {
        return None;
    }
    *versao = v;
    Some(RETRATO.lock().unwrap_or_else(|e| e.into_inner()).itens.clone())
}

/// Os avisos de bateria fraca ainda não mostrados.
pub fn avisos() -> Vec<Aviso> {
    std::mem::take(&mut RETRATO.lock().unwrap_or_else(|e| e.into_inner()).avisos)
}

/// O controle que a cápsula do perfil mostra: o primeiro acordado, senão o primeiro.
pub fn controle(itens: &[Item]) -> Option<&Item> {
    let mut c = itens.iter().filter(|i| i.tipo == Tipo::Controle);
    c.clone().find(|i| !i.dormindo).or_else(|| c.next())
}

/// A carga do aparelho `a` da lista `todos`.
pub fn do_aparelho<'a>(a: &Aparelho, todos: &[Aparelho], itens: &'a [Item]) -> Option<&'a Item> {
    let tipo = Tipo::from(a.tipo);
    let mut dele = itens.iter().filter(|i| i.tipo == tipo && !i.casa.is_empty() && a.id.contains(i.casa.as_str()));
    if let Some(i) = dele.clone().find(|i| !i.dormindo).or_else(|| dele.next()) {
        return Some(i);
    }
    // O controle vem do GameInput, sem o caminho: com um só de cada lado, é ele.
    if tipo != Tipo::Controle || todos.iter().filter(|x| x.tipo == a.tipo).count() != 1 {
        return None;
    }
    let mut c = itens.iter().filter(|i| i.tipo == Tipo::Controle);
    c.next().filter(|_| c.next().is_none())
}

/// As cargas que não são de nenhum aparelho da lista (o fone, um segundo mouse).
pub fn sem_linha<'a>(todos: &'a [Aparelho], itens: &'a [Item]) -> impl Iterator<Item = &'a Item> + 'a {
    itens.iter().filter(move |i| !todos.iter().any(|a| do_aparelho(a, todos, itens).is_some_and(|x| x.chave == i.chave)))
}

/// `--baterias-exemplo` (só com `--shot`): um aparelho de cada.
pub fn de_exemplo() -> Vec<Item> {
    let item = |chave: &str, casa: &str, nome: &str, tipo, porcento, carregando, dormindo| Item {
        chave: chave.into(), casa: casa.into(), nome: nome.into(), tipo, porcento, carregando, aproximado: false, dormindo,
    };
    vec![
        item("ex:1", "", "Controle GameSir", Tipo::Controle, 82, false, false),
        item("ex:2", "vid_1d57&pid_fa60", "Mouse sem fio", Tipo::Mouse, 14, false, false),
        item("ex:3", "vid_046d&pid_c548", "MX Keys S", Tipo::Teclado, 55, false, true),
        item("ex:4", "", "Fone Bluetooth", Tipo::Fone, 60, true, false),
    ]
}

/* ------------------------------------------------------------------ */
/*  A memória entre as rodadas                                         */
/* ------------------------------------------------------------------ */

/// O que uma rodada de perguntas achou.
#[derive(Default)]
struct Rodada {
    itens: Vec<Item>,
    /// Os receptores que estão ligados no PC, tenham respondido ou não.
    receptores: Vec<String>,
}

struct Lembrado {
    item: Item,
    visto: Instant,
    /// O receptor que guarda este aparelho; vazio quando quem lê sabe se ele saiu.
    receptor: String,
    /// O menor limite já avisado nesta descarga (101 = nenhum).
    avisado: u8,
    /// A leitura anterior também estava fraca assim: uma leitura solta não avisa.
    antes: u8,
}

#[derive(Default)]
struct Memoria(Vec<Lembrado>);

impl Memoria {
    /// Junta a rodada ao que já se sabia. Devolve a lista para a tela e os avisos.
    fn juntar(&mut self, r: Rodada, agora: Instant) -> (Vec<Item>, Vec<Aviso>) {
        let mut avisos = Vec::new();
        for l in &mut self.0 {
            l.item.dormindo = true;
        }
        for item in r.itens {
            let receptor = receptor_da_chave(&item.chave).to_owned();
            let l = match self.0.iter().position(|l| l.item.chave == item.chave) {
                Some(i) => &mut self.0[i],
                None => {
                    self.0.push(Lembrado { item: item.clone(), visto: agora, receptor, avisado: 101, antes: 101 });
                    self.0.last_mut().unwrap()
                }
            };
            l.visto = agora;
            if let Some(a) = l.avisar(&item) {
                avisos.push(a);
            }
            l.item = item;
        }
        self.0.retain(|l| {
            !l.item.dormindo || (!l.receptor.is_empty() && r.receptores.contains(&l.receptor) && agora.saturating_duration_since(l.visto) < VALIDADE)
        });
        let mut itens: Vec<Item> = self.0.iter().map(|l| l.item.clone()).collect();
        itens.sort_by(|a, b| (a.tipo as u8, &a.nome, &a.chave).cmp(&(b.tipo as u8, &b.nome, &b.chave)));
        (itens, avisos)
    }
}

impl Lembrado {
    fn avisar(&mut self, novo: &Item) -> Option<Aviso> {
        let p = novo.porcento;
        let antes = std::mem::replace(&mut self.antes, p);
        // Foi para o carregador, ou trocou de pilha: a próxima descarga avisa de novo.
        if novo.carregando || (self.avisado <= 100 && p > self.avisado.saturating_add(10)) {
            self.avisado = 101;
        }
        if novo.carregando {
            self.antes = 101;
            return None;
        }
        let limite = LIMITES.iter().rev().copied().find(|l| p <= *l)?;
        if limite >= self.avisado || antes > LIMITES[0] {
            return None;
        }
        self.avisado = limite;
        let titulo = if limite <= 5 { "Bateria quase no fim" } else { "Bateria fraca" };
        Some(Aviso { titulo: titulo.into(), texto: format!("{} está com {}. Coloque para carregar.", novo.nome, novo.texto()) })
    }
}

/// As chaves de quem mora num receptor são "receptor|vaga".
fn receptor_da_chave(chave: &str) -> &str {
    chave.split_once('|').map_or("", |(r, _)| r)
}

/* ------------------------------------------------------------------ */
/*  O que cada aparelho responde                                       */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Carga {
    porcento: u8,
    carregando: bool,
    aproximado: bool,
}

fn carga(porcento: u8, carregando: bool) -> Carga {
    Carga { porcento: porcento.min(100), carregando, aproximado: false }
}

/// O quadro do receptor 1D57:FA60: `03 xx 40|41 <estado> <porcento>`; estado 1 na bateria,
/// 2 cheia no cabo, 3 carregando. O `xx` muda com o modelo. Quando o rádio falha ele manda o
/// terceiro byte 01 com tudo zerado: isso não é 0% de bateria.
fn quadro_fa60(r: &[u8]) -> Option<Carga> {
    match *r {
        [0x03, _, 0x40 | 0x41, estado @ 1..=3, p @ 0..=100, ..] => Some(carga(p, estado != 1)),
        _ => None,
    }
}

/// DualSense: relatório 0x01 no cabo, 0x31 no Bluetooth completo (um byte a mais na frente).
/// O 0x01 curto do Bluetooth simples não traz a carga.
fn relatorio_dualsense(r: &[u8]) -> Option<Carga> {
    let b = match r.first()? {
        0x01 if r.len() >= 64 => r[53],
        0x31 if r.len() >= 55 => r[54],
        _ => return None,
    };
    let nivel = ((b & 0x0F) * 10 + 5).min(100);
    match b >> 4 {
        0 => Some(carga(nivel, false)),
        1 => Some(carga(nivel, true)),
        2 => Some(carga(100, true)),
        _ => None,
    }
}

/// DualShock 4: 0x01 no cabo e no adaptador, 0x11 a 0x19 no Bluetooth completo.
fn relatorio_dualshock4(r: &[u8]) -> Option<Carga> {
    let b = match r.first()? {
        // O adaptador sem controle manda tudo zerado; com controle os direcionais ficam no meio.
        0x01 if r.len() >= 64 && r[1..5] != [0; 4] => r[30],
        0x11..=0x19 if r.len() >= 33 => r[32],
        _ => return None,
    };
    let n = b & 0x0F;
    if b & 0x10 == 0 {
        return Some(carga((n * 10 + 5).min(100), false));
    }
    match n {
        0..=10 => Some(carga((n * 10 + 5).min(100), true)),
        11 => Some(carga(100, true)),
        _ => None,
    }
}

/// Os recursos de bateria do HID++ 2.0, do melhor para o pior, com a função que lê a carga.
const RECURSOS: [(u16, u8); 3] = [(0x1004, 1), (0x1000, 0), (0x1001, 0)];

/// A resposta de um dos `RECURSOS`.
fn recurso_de_bateria(recurso: u16, p: &[u8]) -> Option<Carga> {
    if p.len() < 3 {
        return None;
    }
    match recurso {
        // Bateria unificada: porcento, faixa (1 crítica, 2 baixa, 4 boa, 8 cheia) e estado.
        0x1004 => {
            let carregando = matches!(p[2], 1..=3);
            if (1..=100).contains(&p[0]) {
                return Some(carga(p[0], carregando));
            }
            // Os que não medem o porcento só mandam a faixa.
            let palpite = match p[1] {
                f if f & 8 != 0 => 100,
                f if f & 4 != 0 => 60,
                f if f & 2 != 0 => 15,
                f if f & 1 != 0 => 5,
                _ => return None,
            };
            Some(Carga { porcento: palpite, carregando, aproximado: true })
        }
        // Porcento, próximo nível, estado (1, 2 e 4 carregando; 3 cheia). Carregando, vários
        // mandam 0 no porcento: não é leitura.
        0x1000 => {
            let porcento = if p[2] == 3 { 100 } else { p[0] };
            (1..=100).contains(&porcento).then(|| carga(porcento, matches!(p[2], 1..=4)))
        }
        // Tensão em mV; o bit alto do estado diz que está no carregador.
        0x1001 => {
            let mv = u16::from_be_bytes([p[0], p[1]]);
            (2500..=5000).contains(&mv).then(|| Carga { porcento: porcento_da_tensao(mv), carregando: p[2] & 0x80 != 0, aproximado: true })
        }
        _ => None,
    }
}

/// Uma célula de lítio comum, em linha reta entre os pontos.
fn porcento_da_tensao(mv: u16) -> u8 {
    const CURVA: [(u16, u8); 7] = [(3500, 0), (3650, 10), (3750, 30), (3850, 55), (3950, 75), (4050, 90), (4150, 100)];
    if mv <= CURVA[0].0 {
        return 0;
    }
    for p in CURVA.windows(2) {
        let ((a, pa), (b, pb)) = (p[0], p[1]);
        if mv <= b {
            return pa + ((mv - a) as u32 * (pb - pa) as u32 / (b - a) as u32) as u8;
        }
    }
    100
}

/// Aparelhos antigos (HID++ 1.0): registro 0x0D (porcento) ou 0x07 (faixa de 1 a 7).
fn registro_de_bateria(registro: u8, p: &[u8]) -> Option<Carga> {
    if p.len() < 3 {
        return None;
    }
    match registro {
        0x0D => {
            let porcento = p[0] & 0x7F;
            (1..=100).contains(&porcento).then(|| carga(porcento, matches!(p[2] >> 6, 1 | 2)))
        }
        0x07 => {
            let palpite = match p[0] { 1 | 2 => 5, 3 | 4 => 15, 5 | 6 => 60, 7 => 100, _ => return None };
            Some(Carga { porcento: palpite, carregando: matches!(p[1], 0x21 | 0x22 | 0x24..=0x26), aproximado: true })
        }
        _ => None,
    }
}

/// O que o aparelho Logitech diz que é (recurso 0x0005, função 2).
fn tipo_logitech(n: u8) -> Tipo {
    match n {
        0 | 2 => Tipo::Teclado,
        3..=5 => Tipo::Mouse,
        8 => Tipo::Fone,
        11 | 12 => Tipo::Controle,
        _ => Tipo::Outro,
    }
}

/* ---- a conversa HID++ ---- */

/// A marca dos nossos pedidos (o aparelho a devolve): separa a resposta que pedimos da que o
/// G HUB ou o Options+ pediram ao mesmo tempo.
const MARCA: u8 = 0x0B;
/// O próprio receptor, ou o aparelho ligado direto por cabo.
const DIRETO: u8 = 0xFF;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Resposta {
    Ok(Vec<u8>),
    /// Erro do HID++ 1.0 (o número dele).
    Erro1(u8),
    /// Erro do HID++ 2.0.
    Erro2(u8),
    Silencio,
}

/// Um relatório que chegou é a resposta do pedido (`alvo`, `sub`, `endereco`)?
fn resposta_hidpp(r: &[u8], alvo: u8, sub: u8, endereco: u8) -> Option<Resposta> {
    if r.len() < 7 || !matches!(r[0], 0x10 | 0x11) || r[1] != alvo {
        return None;
    }
    if r[2] == 0x8F && r[3] == sub && r[4] == endereco {
        return Some(Resposta::Erro1(r[5]));
    }
    if r[2] == 0xFF && r[3] == sub && r[4] == endereco {
        return Some(Resposta::Erro2(r[5]));
    }
    (r[2] == sub && r[3] == endereco).then(|| Resposta::Ok(r[4..].to_vec()))
}

/// Quem conversa: os dois canais do receptor, ou um de mentira nos testes.
trait Conversa {
    fn pedir(&mut self, alvo: u8, sub: u8, endereco: u8, p: [u8; 3]) -> Resposta;

    /// Uma função de um recurso do HID++ 2.0 (o recurso já pelo índice dele no aparelho).
    fn funcao(&mut self, alvo: u8, indice: u8, funcao: u8, p: [u8; 3]) -> Resposta {
        self.pedir(alvo, indice, funcao << 4 | MARCA, p)
    }

    /// Em que índice o aparelho guarda o recurso; `Ok(0)` quando não tem.
    fn indice(&mut self, alvo: u8, recurso: u16) -> Result<u8, Resposta> {
        let [a, b] = recurso.to_be_bytes();
        match self.funcao(alvo, 0, 0, [a, b, 0]) {
            Resposta::Ok(p) => Ok(p.first().copied().unwrap_or(0)),
            outra => Err(outra),
        }
    }
}

/// Como ler a carga de um aparelho Logitech já conhecido.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Como {
    Recurso { recurso: u16, indice: u8, funcao: u8 },
    Registro(u8),
    /// Responde, mas não conta a bateria (aparelho com fio).
    NaoConta,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Vaga {
    como: Como,
    nome: String,
    tipo: Tipo,
}

/// O que há numa vaga do receptor.
#[derive(Debug, PartialEq, Eq)]
enum Achado {
    /// Ninguém pareado, dormindo ou desligado: tenta na próxima.
    Ninguem,
    /// Não é um aparelho: é o próprio receptor.
    Receptor,
    Aparelho(Vaga),
}

fn descobrir(c: &mut dyn Conversa, alvo: u8) -> Achado {
    let mut como = Como::NaoConta;
    for (recurso, funcao) in RECURSOS {
        match c.indice(alvo, recurso) {
            Ok(0) => {}
            Ok(indice) => {
                como = Como::Recurso { recurso, indice, funcao };
                break;
            }
            // "Não conheço este pedido": fala o HID++ 1.0. O receptor também responde assim.
            Err(Resposta::Erro1(1)) if alvo == DIRETO => return Achado::Receptor,
            Err(Resposta::Erro1(1)) => {
                let registro = [0x0D, 0x07].into_iter().find(|r| matches!(c.pedir(alvo, 0x81, *r, [0; 3]), Resposta::Ok(_)));
                return Achado::Aparelho(Vaga { como: registro.map_or(Como::NaoConta, Como::Registro), nome: "Aparelho Logitech".into(), tipo: Tipo::Outro });
            }
            Err(_) => return Achado::Ninguem,
        }
    }
    let (nome, tipo) = nome_logitech(c, alvo).unwrap_or(("Aparelho Logitech".into(), Tipo::Outro));
    Achado::Aparelho(Vaga { como, nome, tipo })
}

/// Recurso 0x0005: função 0 o tamanho do nome, 1 um pedaço dele, 2 o tipo.
fn nome_logitech(c: &mut dyn Conversa, alvo: u8) -> Option<(String, Tipo)> {
    let indice = c.indice(alvo, 0x0005).ok().filter(|i| *i != 0)?;
    let tipo = match c.funcao(alvo, indice, 2, [0; 3]) {
        Resposta::Ok(p) => tipo_logitech(*p.first()?),
        _ => Tipo::Outro,
    };
    let Resposta::Ok(p) = c.funcao(alvo, indice, 0, [0; 3]) else { return None };
    let tamanho = (*p.first()? as usize).min(48);
    let mut nome: Vec<u8> = Vec::new();
    while nome.len() < tamanho {
        let Resposta::Ok(p) = c.funcao(alvo, indice, 1, [nome.len() as u8, 0, 0]) else { break };
        let falta = tamanho - nome.len();
        let pedaco: Vec<u8> = p.into_iter().take(falta).take_while(|b| *b != 0).collect();
        if pedaco.is_empty() {
            break;
        }
        nome.extend(pedaco);
    }
    let nome = String::from_utf8_lossy(&nome).trim().to_owned();
    Some((if nome.is_empty() { format!("{} Logitech", tipo.nome()) } else { nome }, tipo))
}

/// A carga de um aparelho conhecido; `Err` quando ele não respondeu.
fn carga_logitech(c: &mut dyn Conversa, alvo: u8, como: &Como) -> Result<Option<Carga>, Resposta> {
    let r = match como {
        Como::Recurso { indice, funcao, .. } => c.funcao(alvo, *indice, *funcao, [0; 3]),
        Como::Registro(r) => c.pedir(alvo, 0x81, *r, [0; 3]),
        Como::NaoConta => return Ok(None),
    };
    match (r, como) {
        (Resposta::Ok(p), Como::Recurso { recurso, .. }) => Ok(recurso_de_bateria(*recurso, &p)),
        (Resposta::Ok(p), Como::Registro(r)) => Ok(registro_de_bateria(*r, &p)),
        (outra, _) => Err(outra),
    }
}

/// O que se sabe de um receptor Logitech entre as rodadas.
#[derive(Default)]
struct Logitech {
    vagas: HashMap<u8, Vaga>,
    itens: Vec<Item>,
    quando: Option<Instant>,
}

impl Logitech {
    fn rodada(&mut self, c: &mut dyn Conversa, receptor: &str, casa: &str) -> Vec<Item> {
        // Ligado direto (cabo) responde como ele mesmo; o receptor manda procurar nas vagas.
        let direto = match self.vagas.get(&DIRETO) {
            Some(_) => true,
            None => match descobrir(c, DIRETO) {
                Achado::Aparelho(v) => {
                    self.vagas.insert(DIRETO, v);
                    true
                }
                _ => false,
            },
        };
        let mut out = Vec::new();
        for alvo in if direto { DIRETO..=DIRETO } else { 1..=6 } {
            if !self.vagas.contains_key(&alvo) {
                if let Achado::Aparelho(v) = descobrir(c, alvo) {
                    self.vagas.insert(alvo, v);
                }
            }
            let Some(v) = self.vagas.get(&alvo) else { continue };
            match carga_logitech(c, alvo, &v.como) {
                Ok(Some(b)) => out.push(Item {
                    chave: format!("{receptor}|{alvo}"),
                    casa: casa.into(),
                    nome: v.nome.clone(),
                    tipo: v.tipo,
                    porcento: b.porcento,
                    carregando: b.carregando,
                    aproximado: b.aproximado,
                    dormindo: false,
                }),
                Ok(None) => {}
                // 8 = ninguém nesta vaga; erro do 2.0 = os índices mudaram: é outro aparelho.
                Err(Resposta::Erro1(8) | Resposta::Erro1(1) | Resposta::Erro2(_)) => {
                    self.vagas.remove(&alvo);
                }
                Err(_) => {}
            }
        }
        out
    }
}

/* ------------------------------------------------------------------ */
/*  Os caminhos                                                        */
/* ------------------------------------------------------------------ */

/// O fabricante e o modelo no caminho HID: "vid_046d&pid_c548" no USB, "vid&0002054c_pid&0ce6"
/// no Bluetooth (os quatro primeiros são de onde vem o número).
fn vid_pid(caminho: &str) -> Option<(u16, u16)> {
    let hex = |marca: &str, pular: usize| {
        let i = caminho.find(marca)? + marca.len() + pular;
        u16::from_str_radix(caminho.get(i..i + 4)?, 16).ok()
    };
    match hex("vid_", 0) {
        Some(v) => Some((v, hex("pid_", 0)?)),
        None => Some((hex("vid&", 4)?, hex("pid&", 0)?)),
    }
}

/// O aparelho sem a coleção: "vid_046d&pid_c548&mi_02#7&1a2b". O receptor da Logitech abre
/// uma coleção para os pedidos curtos e outra para os compridos.
fn grupo(caminho: &str) -> String {
    let mut partes = caminho.trim_start_matches(r"\\?\").split('#').skip(1);
    let modelo = partes.next().unwrap_or("");
    let modelo = modelo.find("&col").map_or(modelo, |i| &modelo[..i]);
    let instancia = partes.next().unwrap_or("");
    // "7&1a2b&0&0001": o último número é a coleção.
    let instancia = instancia.rsplit_once('&').map_or(instancia, |(a, _)| a);
    format!("{modelo}#{instancia}")
}

/// O endereço Bluetooth numa identidade do Windows: doze dígitos sozinhos. Os doze finais de
/// um GUID de serviço ("…-00805f9b34fb") não são.
fn endereco_bt(instancia: &str) -> Option<String> {
    let b = instancia.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_hexdigit() {
            i += 1;
            continue;
        }
        let fim = b[i..].iter().position(|c| !c.is_ascii_hexdigit()).map_or(b.len(), |n| i + n);
        let solto = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'-');
        let acaba = fim == b.len() || !b[fim].is_ascii_alphanumeric();
        if fim - i == 12 && solto && acaba {
            return Some(instancia[i..fim].to_ascii_lowercase());
        }
        i = fim;
    }
    None
}

/// O tipo de um aparelho Bluetooth: pelo que o Windows recebe dele (teclado ou mouse), pela
/// classe que ele anuncia, pelo serviço de fone, e por fim pelo nome.
fn tipo_bluetooth(entrada: Option<Tipo>, classe: u32, voz: bool, nome: &str) -> Tipo {
    let n = nome.to_lowercase();
    if ["controller", "controle", "gamepad", "dualsense", "dualshock", "joy-con", "8bitdo", "gamesir"].iter().any(|p| n.contains(p)) {
        return Tipo::Controle;
    }
    let (maior, menor) = (classe >> 8 & 0x1F, classe >> 2 & 0x3F);
    match maior {
        4 => return Tipo::Fone,
        5 if matches!(menor & 0x0F, 1 | 2) => return Tipo::Controle,
        5 if menor & 0x10 != 0 => return Tipo::Teclado,
        5 if menor & 0x20 != 0 => return Tipo::Mouse,
        _ => {}
    }
    if let Some(t) = entrada {
        return t;
    }
    if voz || ["buds", "headset", "headphone", "fone", "airpods", "earbuds"].iter().any(|p| n.contains(p)) {
        return Tipo::Fone;
    }
    Tipo::Outro
}

/* ------------------------------------------------------------------ */
/*  A linha de execução                                                */
/* ------------------------------------------------------------------ */

/// Pergunta em segundo plano e avisa a janela quando alguma carga muda.
pub fn iniciar(hwnd: HWND) {
    let janela = hwnd.0 as isize;
    let _ = std::thread::Builder::new().name("baterias".into()).spawn(move || {
        let mut fontes = Fontes::default();
        let mut memoria = Memoria::default();
        loop {
            let rodada = unsafe { fontes.perguntar() };
            let (itens, avisos) = memoria.juntar(rodada, Instant::now());
            if publicar(itens, avisos) {
                unsafe {
                    let _ = PostMessageW(HWND(janela as *mut _), WM_BATERIA, WPARAM(0), LPARAM(0));
                }
            }
            std::thread::sleep(INTERVALO);
        }
    });
}

fn publicar(itens: Vec<Item>, avisos: Vec<Aviso>) -> bool {
    let mut r = RETRATO.lock().unwrap_or_else(|e| e.into_inner());
    let mudou = r.itens != itens;
    let avisou = !avisos.is_empty();
    r.avisos.extend(avisos);
    if mudou {
        r.itens = itens;
        VERSAO.fetch_add(1, Ordering::Release);
    }
    mudou || avisou
}

#[derive(Default)]
struct Fontes {
    logitech: HashMap<String, Logitech>,
}

impl Fontes {
    unsafe fn perguntar(&mut self) -> Rodada {
        let mut r = Rodada::default();
        let caminhos = caminhos_hid();
        self.gamesir(&caminhos, &mut r);
        self.fa60(&caminhos, &mut r);
        self.sony(&caminhos, &mut r);
        self.logitech(&caminhos, &mut r);
        let antes = r.itens.len();
        r.itens.extend(bluetooth(&caminhos));
        // O controle de Xbox por Bluetooth aparece nos dois; o Windows sabe o número certo.
        let ja = r.itens[antes..].iter().filter(|i| i.tipo == Tipo::Controle).count();
        r.itens.extend(xinput().into_iter().skip(ja));
        r
    }

    unsafe fn gamesir(&self, caminhos: &[String], r: &mut Rodada) {
        for c in caminhos.iter().filter(|c| c.contains("vid_3537")) {
            // O receptor com o controle desligado responde 0%: não há carga para mostrar.
            if let Some(b) = crate::bateria_controle::ler(c).filter(|b| b.porcento > 0 || b.carregando) {
                r.itens.push(Item {
                    chave: "gamesir".into(), casa: String::new(), nome: "Controle GameSir".into(), tipo: Tipo::Controle,
                    porcento: b.porcento, carregando: b.carregando, aproximado: false, dormindo: false,
                });
                return;
            }
        }
    }

    unsafe fn fa60(&self, caminhos: &[String], r: &mut Rodada) {
        for c in caminhos.iter().filter(|c| vid_pid(c) == Some((0x1D57, 0xFA60)) && c.contains("&mi_02")) {
            let Some(mut porta) = Porta::abrir(c, false) else { continue };
            if (porta.pagina, porta.uso) != (0x000A, 0) {
                continue;
            }
            let receptor = grupo(c);
            r.receptores.push(receptor.clone());
            // Acordado, ele fala a cada ~2 s.
            if let Some(b) = porta.escutar(Duration::from_millis(4500), quadro_fa60) {
                let nome = porta.produto().filter(|n| !generico(n)).unwrap_or_else(|| "Mouse sem fio".into());
                r.itens.push(Item {
                    chave: format!("{receptor}|mouse"), casa: "vid_1d57&pid_fa60".into(), nome, tipo: Tipo::Mouse,
                    porcento: b.porcento, carregando: b.carregando, aproximado: false, dormindo: false,
                });
            }
        }
    }

    unsafe fn sony(&self, caminhos: &[String], r: &mut Rodada) {
        for c in caminhos {
            let (nome, ler): (&str, fn(&[u8]) -> Option<Carga>) = match vid_pid(c) {
                Some((0x054C, 0x0CE6)) => ("DualSense", relatorio_dualsense),
                Some((0x054C, 0x0DF2)) => ("DualSense Edge", relatorio_dualsense),
                Some((0x054C, 0x05C4 | 0x09CC | 0x0BA0)) => ("DualShock 4", relatorio_dualshock4),
                _ => continue,
            };
            let Some(mut porta) = Porta::abrir(c, false) else { continue };
            // Só a coleção do controle (página 1, uso 5).
            if (porta.pagina, porta.uso) != (0x0001, 0x0005) {
                continue;
            }
            if let Some(b) = porta.escutar(Duration::from_millis(300), ler) {
                r.itens.push(Item {
                    chave: format!("sony:{}", grupo(c)), casa: String::new(), nome: nome.into(), tipo: Tipo::Controle,
                    porcento: b.porcento, carregando: b.carregando, aproximado: false, dormindo: false,
                });
            }
        }
    }

    unsafe fn logitech(&mut self, caminhos: &[String], r: &mut Rodada) {
        let mut grupos: Vec<(String, Vec<&String>)> = Vec::new();
        for c in caminhos.iter().filter(|c| c.contains("vid_046d&")) {
            let g = grupo(c);
            match grupos.iter_mut().find(|x| x.0 == g) {
                Some(x) => x.1.push(c),
                None => grupos.push((g, vec![c])),
            }
        }
        self.logitech.retain(|g, _| grupos.iter().any(|x| x.0 == *g));
        let parado = parado_ha();
        for (g, caminhos) in grupos {
            let conhecido = self.logitech.get(&g);
            let folga = conhecido.and_then(|l| l.quando).is_some_and(|q| q.elapsed() < DESCANSO);
            if folga || (parado > PARADO && conhecido.is_some_and(|l| !l.itens.is_empty())) {
                r.receptores.push(g.clone());
                r.itens.extend(self.logitech[&g].itens.iter().cloned());
                continue;
            }
            let Some(mut canal) = Canal::abrir(&caminhos) else { continue };
            r.receptores.push(g.clone());
            let casa = vid_pid(caminhos[0]).map(|(v, p)| format!("vid_{v:04x}&pid_{p:04x}")).unwrap_or_default();
            let l = self.logitech.entry(g.clone()).or_default();
            l.itens = l.rodada(&mut canal, &g, &casa);
            l.quando = (!l.itens.is_empty()).then(Instant::now);
            r.itens.extend(l.itens.iter().cloned());
        }
    }
}

/// O nome que o receptor dá a si mesmo não diz nada do mouse.
pub fn generico(nome: &str) -> bool {
    let n = nome.to_lowercase();
    n.is_empty() || ["2.4g", "receiver", "dongle", "wireless device", "usb device"].iter().any(|p| n.contains(p))
}

/// Há quanto tempo ninguém mexe no mouse nem no teclado.
unsafe fn parado_ha() -> Duration {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !GetLastInputInfo(&mut i).as_bool() {
        return Duration::ZERO;
    }
    Duration::from_millis(GetTickCount().wrapping_sub(i.dwTime) as u64)
}

/// Os caminhos de todas as coleções HID ligadas, em minúsculas.
unsafe fn caminhos_hid() -> Vec<String> {
    let guid = HidD_GetHidGuid();
    let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return Vec::new() };
    let mut out = Vec::new();
    for index in 0.. {
        let mut interface = SP_DEVICE_INTERFACE_DATA { cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        if SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut interface).is_err() {
            break;
        }
        let mut required = 0u32;
        let _ = SetupDiGetDeviceInterfaceDetailW(set, &interface, None, 0, Some(&mut required), None);
        if required == 0 {
            continue;
        }
        let mut buffer = vec![0u64; (required as usize).div_ceil(8)];
        let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        (*detail).cbSize = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
        if SetupDiGetDeviceInterfaceDetailW(set, &interface, Some(detail), required, None, None).is_ok() {
            out.push(PCWSTR::from_raw((*detail).DevicePath.as_ptr()).to_string().unwrap_or_default().to_ascii_lowercase());
        }
    }
    let _ = SetupDiDestroyDeviceInfoList(set);
    out
}

/* ---- uma coleção HID aberta ---- */

/// Uma coleção aberta, com no máximo uma leitura no ar. `ov` e `entrada` são escritos pelo
/// Windows enquanto a leitura está no ar: ficam no monte e só saem depois de cancelada.
struct Porta {
    handle: HANDLE,
    evento: HANDLE,
    ov: Box<OVERLAPPED>,
    entrada: Vec<u8>,
    lendo: bool,
    pagina: u16,
    uso: u16,
    saida: usize,
}

impl Porta {
    unsafe fn abrir(caminho: &str, escrever: bool) -> Option<Self> {
        let acesso = GENERIC_READ.0 | if escrever { GENERIC_WRITE.0 } else { 0 };
        let handle = CreateFileW(&HSTRING::from(caminho), acesso, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
        let Ok(evento) = CreateEventW(None, true, false, PCWSTR::null()) else {
            let _ = CloseHandle(handle);
            return None;
        };
        let mut p = Porta { handle, evento, ov: Box::default(), entrada: Vec::new(), lendo: false, pagina: 0, uso: 0, saida: 0 };
        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(handle, &mut preparsed).as_bool() {
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        let ok = HidP_GetCaps(preparsed, &mut caps).is_ok();
        HidD_FreePreparsedData(preparsed);
        if !ok || caps.InputReportByteLength == 0 {
            return None;
        }
        (p.pagina, p.uso, p.saida) = (caps.UsagePage, caps.Usage, caps.OutputReportByteLength as usize);
        p.entrada = vec![0; caps.InputReportByteLength as usize];
        Some(p)
    }

    unsafe fn produto(&self) -> Option<String> {
        let mut b = [0u16; 128];
        if !HidD_GetProductString(self.handle, b.as_mut_ptr() as *mut _, (b.len() * 2) as u32).as_bool() {
            return None;
        }
        let fim = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        Some(String::from_utf16_lossy(&b[..fim]).trim().to_owned())
    }

    /// Deixa uma leitura no ar. `false` quando o aparelho saiu.
    unsafe fn comecar(&mut self) -> bool {
        if self.lendo {
            return true;
        }
        let _ = ResetEvent(self.evento);
        *self.ov = OVERLAPPED { hEvent: self.evento, ..Default::default() };
        let r = ReadFile(self.handle, Some(&mut self.entrada), None, Some(&mut *self.ov));
        self.lendo = r.is_ok() || windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_IO_PENDING;
        self.lendo
    }

    /// O relatório da leitura que terminou (o evento dela disparou).
    unsafe fn colher(&mut self) -> Option<&[u8]> {
        let mut n = 0u32;
        self.lendo = false;
        GetOverlappedResult(self.handle, &*self.ov, &mut n, false).ok()?;
        self.entrada.get(..n as usize)
    }

    /// Lê até um relatório que `ler` entenda, ou acabar o prazo.
    unsafe fn escutar(&mut self, prazo: Duration, ler: fn(&[u8]) -> Option<Carga>) -> Option<Carga> {
        let ate = Instant::now() + prazo;
        loop {
            let falta = ate.saturating_duration_since(Instant::now());
            if falta.is_zero() || !self.comecar() || WaitForSingleObject(self.evento, falta.as_millis() as u32 + 1) != WAIT_OBJECT_0 {
                return None;
            }
            if let Some(c) = ler(self.colher()?) {
                return Some(c);
            }
        }
    }

    unsafe fn escrever(&self, dados: &[u8]) -> bool {
        let Ok(evento) = CreateEventW(None, true, false, PCWSTR::null()) else { return false };
        let mut ov = OVERLAPPED { hEvent: evento, ..Default::default() };
        let mut n = 0u32;
        let foi = WriteFile(self.handle, Some(dados), None, Some(&mut ov)).is_ok() || windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_IO_PENDING;
        let ok = foi && {
            if WaitForSingleObject(evento, 500) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.handle, Some(&ov));
            }
            GetOverlappedResult(self.handle, &ov, &mut n, true).is_ok()
        };
        let _ = CloseHandle(evento);
        ok
    }
}

impl Drop for Porta {
    fn drop(&mut self) {
        unsafe {
            if self.lendo {
                let mut n = 0u32;
                let _ = CancelIoEx(self.handle, Some(&*self.ov));
                let _ = GetOverlappedResult(self.handle, &*self.ov, &mut n, true);
            }
            let _ = CloseHandle(self.evento);
            let _ = CloseHandle(self.handle);
        }
    }
}

/// Os dois canais do HID++: pedidos curtos (7 bytes) e compridos (20). A resposta pode vir em
/// qualquer um deles.
struct Canal {
    curto: Option<Porta>,
    longo: Option<Porta>,
}

impl Canal {
    unsafe fn abrir(caminhos: &[&String]) -> Option<Self> {
        let mut c = Canal { curto: None, longo: None };
        for caminho in caminhos {
            // Teclado e mouse dão "acesso negado": passa para a próxima coleção.
            let Some(p) = Porta::abrir(caminho, true) else { continue };
            if !matches!(p.pagina, 0xFF00 | 0xFF43) {
                continue;
            }
            match (p.entrada.len(), p.saida) {
                (7, 7) if c.curto.is_none() => c.curto = Some(p),
                (20, 20) if c.longo.is_none() => c.longo = Some(p),
                _ => {}
            }
        }
        (c.curto.is_some() || c.longo.is_some()).then_some(c)
    }
}

impl Conversa for Canal {
    fn pedir(&mut self, alvo: u8, sub: u8, endereco: u8, p: [u8; 3]) -> Resposta {
        unsafe {
            for porta in [&mut self.curto, &mut self.longo].into_iter().flatten() {
                if !porta.comecar() {
                    return Resposta::Silencio;
                }
            }
            let mut pedido = [0u8; 20];
            pedido[..7].copy_from_slice(&[0x10, alvo, sub, endereco, p[0], p[1], p[2]]);
            let foi = match (&self.curto, &self.longo) {
                (Some(c), _) => c.escrever(&pedido[..7]),
                (None, Some(l)) => {
                    pedido[0] = 0x11;
                    l.escrever(&pedido)
                }
                _ => false,
            };
            if !foi {
                return Resposta::Silencio;
            }
            let ate = Instant::now() + Duration::from_millis(600);
            loop {
                let falta = ate.saturating_duration_since(Instant::now());
                let mut portas: Vec<&mut Porta> = [&mut self.curto, &mut self.longo].into_iter().flatten().collect();
                let eventos: Vec<HANDLE> = portas.iter().map(|p| p.evento).collect();
                if falta.is_zero() {
                    return Resposta::Silencio;
                }
                let qual = WaitForMultipleObjects(&eventos, false, falta.as_millis() as u32 + 1).0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
                let Some(porta) = portas.get_mut(qual) else { return Resposta::Silencio };
                match porta.colher().map(|r| resposta_hidpp(r, alvo, sub, endereco)) {
                    Some(Some(r)) => return r,
                    Some(None) => {}
                    None => return Resposta::Silencio,
                }
                if !porta.comecar() {
                    return Resposta::Silencio;
                }
            }
        }
    }
}

/* ---- Bluetooth e XInput ---- */

/// As propriedades que o Windows guarda de um aparelho Bluetooth. Só a classe está no SDK; a
/// bateria e o "conectado" são as que a tela de Configurações do Windows usa.
const BT_BATERIA: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
const BT_CONECTADO: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
const BT_CLASSE: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x2BD67D8B_8BEB_48D5_87E0_6CDA3428040A), pid: 10 };

#[derive(Default, Clone, Debug)]
struct NoBt {
    nome: String,
    conectado: bool,
    bateria: Option<u8>,
    classe: u32,
    voz: bool,
}

unsafe fn bluetooth(hid: &[String]) -> Vec<Item> {
    let mut nos: HashMap<String, NoBt> = HashMap::new();
    for enumerador in ["BTHENUM", "BTHLE", "BTHLEDEVICE"] {
        let Ok(set) = SetupDiGetClassDevsW(None, &HSTRING::from(enumerador), None, DIGCF_PRESENT | DIGCF_ALLCLASSES) else { continue };
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, index, &mut data).is_err() {
                break;
            }
            let mut id = [0u16; 512];
            let mut n = 0u32;
            if SetupDiGetDeviceInstanceIdW(set, &data, Some(&mut id), Some(&mut n)).is_err() {
                continue;
            }
            let id = String::from_utf16_lossy(&id[..(n as usize).saturating_sub(1).min(id.len())]).to_ascii_lowercase();
            let Some(endereco) = endereco_bt(&id) else { continue };
            let propriedade = |chave: &DEVPROPKEY, b: &mut [u8]| -> Option<usize> {
                let (mut tipo, mut tamanho) = (DEVPROPTYPE::default(), 0u32);
                SetupDiGetDevicePropertyW(set, &data, chave, &mut tipo, Some(b), Some(&mut tamanho), 0).ok()?;
                Some((tamanho as usize).min(b.len()))
            };
            let no = nos.entry(endereco).or_default();
            let mut um = [0u8; 1];
            if propriedade(&BT_BATERIA, &mut um) == Some(1) && um[0] <= 100 {
                no.bateria = Some(um[0]);
            }
            no.voz |= id.contains("{0000111e") || id.contains("{0000110b");
            // O nó do próprio aparelho; os outros são os serviços dele.
            if id.contains("\\dev_") {
                no.conectado = propriedade(&BT_CONECTADO, &mut um) == Some(1) && um[0] != 0;
                let mut quatro = [0u8; 4];
                if propriedade(&BT_CLASSE, &mut quatro) == Some(4) {
                    no.classe = u32::from_le_bytes(quatro);
                }
                let mut b = [0u8; 512];
                let n = propriedade(&DEVPKEY_Device_FriendlyName, &mut b).unwrap_or(0);
                let letras: Vec<u16> = b[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                no.nome = String::from_utf16_lossy(&letras).trim().to_owned();
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    if !nos.values().any(|n| n.conectado && n.bateria.is_some()) {
        return Vec::new();
    }
    let entradas = aparelhos::listar_entradas();
    itens_bluetooth(nos, |endereco| {
        // Um teclado com atalhos de mouse aparece nos dois: vale o teclado.
        let mut dele = entradas.iter().filter(|a| a.id.contains(endereco)).map(|a| Tipo::from(a.tipo));
        let controle = hid.iter().any(|c| c.contains(endereco) && c.contains("&ig_"));
        if controle { Some(Tipo::Controle) } else { dele.clone().find(|t| *t == Tipo::Teclado).or_else(|| dele.next()) }
    })
}

/// O Windows guarda a última carga de quem já saiu: só vale a de quem está conectado.
fn itens_bluetooth(nos: HashMap<String, NoBt>, entrada: impl Fn(&str) -> Option<Tipo>) -> Vec<Item> {
    let mut out: Vec<Item> = nos
        .into_iter()
        .filter(|(_, n)| n.conectado)
        .filter_map(|(endereco, n)| {
            let porcento = n.bateria?;
            let tipo = tipo_bluetooth(entrada(&endereco), n.classe, n.voz, &n.nome);
            let nome = if n.nome.is_empty() { format!("{} Bluetooth", tipo.nome()) } else { n.nome };
            Some(Item { chave: format!("bt:{endereco}"), casa: endereco, nome, tipo, porcento, carregando: false, aproximado: false, dormindo: false })
        })
        .collect();
    out.sort_by(|a, b| a.chave.cmp(&b.chave));
    out
}

unsafe fn xinput() -> Vec<Item> {
    use windows::Win32::UI::Input::XboxController::*;
    (0..4u32)
        .filter_map(|slot| {
            let mut b = XINPUT_BATTERY_INFORMATION::default();
            if XInputGetBatteryInformation(slot, BATTERY_DEVTYPE_GAMEPAD, &mut b) != 0 {
                return None;
            }
            let c = carga_xinput(b.BatteryType.0, b.BatteryLevel.0)?;
            Some(Item {
                chave: format!("xinput:{slot}"), casa: String::new(), nome: if slot == 0 { "Controle Xbox".into() } else { format!("Controle Xbox {}", slot + 1) },
                tipo: Tipo::Controle, porcento: c.porcento, carregando: false, aproximado: true, dormindo: false,
            })
        })
        .collect()
}

/// Pilha (2) ou bateria (3); os outros são com fio, desconhecido ou nada ligado.
fn carga_xinput(tipo: u8, nivel: u8) -> Option<Carga> {
    if !matches!(tipo, 2 | 3) {
        return None;
    }
    let porcento = match nivel { 0 => 5, 1 => 20, 2 => 60, 3 => 100, _ => return None };
    Some(Carga { porcento, carregando: false, aproximado: true })
}

#[cfg(test)]
#[path = "baterias_testes.rs"]
mod testes;
