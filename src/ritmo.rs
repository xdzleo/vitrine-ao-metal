//! O RITMO DO QUADRO: ler o controle o mais tarde que ainda dá tempo.
//!
//! É a ideia do Reflex (e do Reflex 2, que relê a câmera na beira da tela) no que ela
//! serve a uma tela 2D. Aqui não há câmera para redistorcer a imagem pronta; em
//! compensação o quadro inteiro custa uma fração de milissegundo, então em vez de
//! corrigir a imagem depois, ela é DESENHADA depois:
//!
//! 1. A cadeia de troca libera a vez (o quadro anterior apareceu na tela). Essa espera
//!    vem ANTES de ler o controle. Antes vinha depois, e um botão apertado durante ela
//!    só entrava no quadro seguinte.
//! 2. Com a tela em movimento, o quadro ainda teria quase uma atualização inteira de
//!    folga, esperando na fila com uma leitura velha. Essa folga é dormida antes de ler:
//!    o quadro começa na hora de ficar pronto logo antes da atualização da tela.
//!
//! PARADO, NADA DISSO ESPERA: o botão acorda o laço e o quadro sai na hora.
//!
//! COM G-SYNC, QUEM SEGURA É O REFLEX. A imagem vai direta à tela, a tela espera o quadro, e
//! o Reflex mantém o ritmo um pouco abaixo do máximo dela (327 de 360 Hz). A vez então já
//! está livre quando o Reflex devolve, e o passo 2 não entra: não há fila a encurtar, e
//! segurar ali seria só atraso. O ganho vem todo de ler o controle DEPOIS do Reflex.
//!
//! ONDE A TELA ESTÁ vem da própria cadeia: ela libera a vez no instante em que o quadro
//! anterior aparece. `GetFrameStatistics` diria o mesmo, mas há máquina em que ele responde
//! "certo" com tudo zerado (RTX 5090, driver 621), e aí nada seria segurado.
//!
//! QUANTO RESERVAR é medido, não suposto: o trabalho dos últimos quadros mais uma margem,
//! e a margem cresce sozinha quando a tela pula uma atualização (ver `Margem`).

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObjectEx, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
    TIMER_ALL_ACCESS,
};

use crate::input::{qpc, qpc_frequency};

/// Quanto antes da hora o relógio acorda; o resto é girado. O relógio de alta resolução do
/// Windows costuma errar dezenas de microssegundos, mas chega a 0,85 ms (medido): com 250 us
/// de giro, todo quadro perdido era um despertar atrasado. Só custa CPU com a tela em movimento.
const GIRO_US: u64 = 800;
/// A margem de partida e o teto dela.
const MARGEM_US: u64 = 500;
const MARGEM_MAX_US: u64 = 6000;
/// Esperas seguidas pela cadeia que dizem que é a tela quem dita o ritmo (ver `segurar`).
const ESPERAS: u32 = 3;
/// Quadros limpos até a margem tentar encolher um pouco.
const LIMPOS: u32 = 7200;

fn us(v: u64) -> u64 {
    v * qpc_frequency() / 1_000_000
}

/// Uma atualização da tela em ciclos do contador. 0: frequência desconhecida.
fn periodo_de(hz: u32) -> u64 {
    if hz > 1 { qpc_frequency() / hz as u64 } else { 0 }
}

/// A hora de começar o quadro para ele ficar pronto `reserva` antes da próxima atualização.
/// `None`: já passou da hora, é começar agora. Tudo em ciclos do contador.
fn largada(agora: u64, vblank: u64, periodo: u64, reserva: u64) -> Option<u64> {
    if periodo == 0 || vblank == 0 || reserva >= periodo {
        return None;
    }
    let passados = agora.saturating_sub(vblank) / periodo;
    // Um retrato velho não diz mais onde a tela está: o período é quase certo, não certo.
    if passados > 8 {
        return None;
    }
    let hora = (vblank + (passados + 1) * periodo).saturating_sub(reserva);
    (hora > agora).then_some(hora)
}

/// O custo do quadro, do fim da espera até a placa terminar: sobe na hora e desce devagar,
/// para um quadro pesado (capas subindo) não ser esquecido no seguinte.
#[derive(Default)]
struct Trabalho(u64);

impl Trabalho {
    fn anotar(&mut self, novo: u64) {
        self.0 = if novo >= self.0 { novo } else { self.0 - (self.0 - novo) / 16 };
    }
}

/// Perdas em 64 quadros que dizem que a margem está curta.
const PERDAS: u32 = 2;

/// A folga além do trabalho medido. Cresce quando as atualizações perdidas se juntam e só
/// encolhe depois de muito tempo limpa: encolher sempre seria perder quadros a cada poucos
/// segundos só para descobrir de novo onde é o limite.
///
/// UMA PERDA SOZINHA NÃO É CULPA DA ESPERA: uns 0,4% dos quadros se perdem com ou sem ela
/// (medido). Duas em 64 já são: com outra janela por cima, o compositor do Windows quer o
/// quadro mais cedo, e a margem de partida perdia 3%. Crescendo, ela chega sozinha ao ponto
/// em que nada é segurado, que é o comportamento de antes, só que com a leitura mais fresca.
struct Margem {
    valor: u64,
    limpos: u32,
    /// Os últimos 64 quadros segurados, um bit por perda.
    historia: u64,
}

impl Margem {
    fn perdeu(&mut self) {
        self.historia = self.historia << 1 | 1;
        if self.historia.count_ones() < PERDAS {
            return;
        }
        self.historia = 0;
        self.valor = (self.valor + self.valor / 2).min(us(MARGEM_MAX_US));
        self.limpos = 0;
    }
    fn limpo(&mut self) {
        self.historia <<= 1;
        self.limpos += 1;
        if self.limpos >= LIMPOS {
            self.valor = (self.valor - self.valor / 10).max(us(MARGEM_US));
            self.limpos = 0;
        }
    }
}

/// O que a bancada lê no fim.
#[derive(Default)]
pub struct Contas {
    pub segurados: u64,
    pub perdidos: u64,
    /// Do botão até a apresentação e até a imagem na tela, em ms: (em movimento, ms).
    pub apresentou: Vec<(bool, f64)>,
    pub apareceu: Vec<(bool, f64)>,
}

pub struct Ritmo {
    cadeia: HANDLE,
    relogio: HANDLE,
    /// Esperar a vez antes da leitura e segurar o quadro. Desligado, é o caminho antigo
    /// (para comparar: `VITRINE_RITMO=antigo`).
    ligado: bool,
    /// A cadeia já liberou a vez e o quadro ainda não saiu. O objeto da cadeia conta as
    /// vezes: esperar por ele de novo sem apresentar travaria o laço.
    vez: bool,
    /// Este quadro já foi segurado; e o anterior, que é o que acabou de aparecer.
    segurou: bool,
    segurou_antes: bool,
    /// Quando o trabalho do quadro começou.
    comecou: u64,
    /// O quadro anterior deixou movimento a caminho: este é continuação dele.
    seguido: bool,
    trabalho: Trabalho,
    margem: Margem,
    /// A frequência que a tela anunciou (o `periodo` é afinado a partir dela).
    hz: u32,
    periodo: u64,
    /// A última atualização vista (o instante em que a cadeia liberou a vez).
    vblank: u64,
    /// Quantos quadros seguidos esperaram pela cadeia.
    esperas: u32,
    /// A bancada: o botão que o último quadro apresentado leva (instante, em movimento).
    pub medir: bool,
    esperando: Option<(u64, bool)>,
    pub contas: Contas,
}

impl Ritmo {
    pub fn new(cadeia: HANDLE, hz: u32) -> Self {
        let relogio = unsafe {
            CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).unwrap_or_default()
        };
        Self {
            cadeia,
            relogio,
            ligado: std::env::var("VITRINE_RITMO").as_deref() != Ok("antigo"),
            vez: false,
            segurou: false,
            segurou_antes: false,
            comecou: 0,
            seguido: false,
            trabalho: Trabalho::default(),
            margem: Margem { valor: us(MARGEM_US), limpos: 0, historia: 0 },
            hz,
            periodo: periodo_de(hz),
            vblank: 0,
            esperas: 0,
            medir: false,
            esperando: None,
            contas: Contas::default(),
        }
    }

    pub fn ligado(&self) -> bool {
        self.ligado
    }

    /// A tela mudou de modo (outra frequência na mesma resolução, outro monitor). O
    /// período só se afina dentro de 5%: preso ao do início, de 60 para 144 Hz o quadro
    /// era segurado pelos 16,7 ms velhos, saía duas atualizações e meia depois e a tela
    /// andava a uns 48 quadros, com atraso, sem nunca contar perda (ver `atualizou`).
    /// A mesma frequência mantém o período já afinado.
    pub fn trocar_hz(&mut self, hz: u32) {
        if hz == self.hz {
            return;
        }
        self.hz = hz;
        self.periodo = periodo_de(hz);
        // O último vblank visto é da tela antiga: até a próxima espera, nada é segurado.
        self.vblank = 0;
        self.esperas = 0;
    }

    pub fn tem_a_vez(&self) -> bool {
        self.vez
    }

    /// Espera a cadeia liberar a vez. `false`: não liberou em 50 ms (a tela está coberta ou
    /// apagada), e quem chama segue a vida.
    pub fn esperar_a_vez(&mut self) -> bool {
        if self.vez {
            return true;
        }
        let antes = qpc();
        self.vez = unsafe { WaitForSingleObjectEx(self.cadeia, 50, false) } == WAIT_OBJECT_0;
        let agora = qpc();
        // Só uma espera de verdade diz quando a tela atualizou: com a vez já livre, a
        // atualização foi em algum momento do passado.
        if self.vez && agora - antes > us(60) {
            self.esperas = self.esperas.saturating_add(1);
            self.atualizou(agora);
        } else {
            self.esperas = 0;
        }
        self.comecou = agora;
        self.vez
    }

    /// A tela atualizou agora, com o quadro anterior.
    fn atualizou(&mut self, agora: u64) {
        if let Some((at, movimento)) = self.esperando.take() {
            self.contas.apareceu.push((movimento, crate::input::ticks_to_ms(agora.saturating_sub(at))));
        }
        let passou = agora.saturating_sub(self.vblank);
        self.vblank = agora;
        if !self.seguido || self.periodo == 0 {
            return;
        }
        if passou > self.periodo * 3 / 2 {
            self.contas.perdidos += 1;
            // Só a espera aprende com o erro: um quadro que nem foi segurado atrasou por
            // outro motivo.
            if self.segurou_antes {
                self.margem.perdeu();
            }
        } else {
            self.margem.limpo();
            // "59 Hz" costuma ser 59,94: o período de verdade é afinado pelos instantes vistos.
            if passou.abs_diff(self.periodo) < self.periodo / 20 {
                self.periodo = (self.periodo * 63 + passou) / 64;
            }
        }
    }

    /// Antes de ler o controle: com movimento na tela, dorme a folga do quadro. Só quando é a
    /// cadeia que vem segurando os quadros: se a vez já estava livre, não há fila nenhuma
    /// (G-Sync com o Reflex no comando), e esperar mais seria atraso puro.
    pub fn segurar(&mut self) {
        if self.seguido && !self.segurou && self.esperas >= ESPERAS {
            let reserva = self.trabalho.0 + self.margem.valor;
            if let Some(hora) = largada(qpc(), self.vblank, self.periodo, reserva) {
                self.dormir_ate(hora);
                self.contas.segurados += 1;
                self.segurou = true;
            }
        }
        self.comecou = qpc();
    }

    fn dormir_ate(&self, hora: u64) {
        let giro = us(GIRO_US);
        let agora = qpc();
        if !self.relogio.is_invalid() && hora > agora + giro {
            // Negativo é "daqui a", em passos de 100 ns.
            let daqui = -(((hora - agora - giro) * 10_000_000 / qpc_frequency()) as i64);
            unsafe {
                if SetWaitableTimer(self.relogio, &daqui, 0, None, None, false).is_ok() {
                    WaitForSingleObjectEx(self.relogio, INFINITE, false);
                }
            }
        }
        // Sem o relógio, girar o período inteiro gastaria um núcleo: aí não segura.
        if !self.relogio.is_invalid() {
            while qpc() < hora {
                std::hint::spin_loop();
            }
        }
    }

    /// O quadro foi entregue à cadeia. `botao`: o instante do botão mais velho que ele mostra.
    pub fn apresentou(&mut self, botao: Option<u64>) {
        self.vez = false;
        self.segurou_antes = std::mem::take(&mut self.segurou);
        if self.medir {
            if let Some(at) = botao {
                let agora = qpc();
                // Para casar com o PresentMon, que conta no mesmo relógio.
                eprintln!("toque {at} {agora} {}", self.seguido as u8);
                self.contas.apresentou.push((self.seguido, crate::input::ticks_to_ms(agora.saturating_sub(at))));
            }
            self.esperando = botao.map(|at| (at, self.seguido));
        }
    }

    /// A placa terminou o quadro. `continua`: há movimento a caminho, o próximo vem em seguida.
    pub fn terminou(&mut self, continua: bool) {
        self.trabalho.anotar(qpc().saturating_sub(self.comecou));
        self.seguido = continua;
    }

    /// Uma linha para as bancadas: (período, trabalho, margem), em ms.
    pub fn estado(&self) -> (f64, f64, f64) {
        let ms = crate::input::ticks_to_ms;
        (ms(self.periodo), ms(self.trabalho.0), ms(self.margem.valor))
    }
}

impl Drop for Ritmo {
    fn drop(&mut self) {
        if !self.relogio.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.relogio);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_largada_cai_antes_da_proxima_atualizacao() {
        // Período 1000, reserva 300: a partir do vblank em 5000, a hora é 5700.
        assert_eq!(largada(5010, 5000, 1000, 300), Some(5700));
        assert_eq!(largada(5699, 5000, 1000, 300), Some(5700));
        // Passou da hora: começa já, sem pular para a atualização seguinte.
        assert_eq!(largada(5700, 5000, 1000, 300), None);
        assert_eq!(largada(5990, 5000, 1000, 300), None);
        // O retrato pode ser de algumas atualizações atrás.
        assert_eq!(largada(8100, 5000, 1000, 300), Some(8700));
    }

    #[test]
    fn sem_base_confiavel_nao_segura() {
        assert_eq!(largada(5010, 0, 1000, 300), None, "nenhum vblank visto");
        assert_eq!(largada(5010, 5000, 0, 300), None, "período desconhecido");
        assert_eq!(largada(5010, 5000, 1000, 1000), None, "o quadro custa a atualização inteira");
        assert_eq!(largada(15_000, 5000, 1000, 300), None, "retrato velho demais");
        // O relógio da tela à frente do nosso (retrato do futuro) não estoura a conta.
        assert_eq!(largada(4900, 5000, 1000, 300), Some(5700));
    }

    #[test]
    fn nunca_segura_mais_que_uma_atualizacao() {
        for agora in 5000..9000u64 {
            if let Some(h) = largada(agora, 5000, 1000, 300) {
                assert!(h > agora && h - agora < 1000, "agora={agora} hora={h}");
            }
        }
    }

    #[test]
    fn a_troca_de_frequencia_chega_ao_ritmo() {
        let mut r = Ritmo::new(HANDLE::default(), 60);
        assert_eq!(r.periodo, periodo_de(60));
        // Afinado pelos instantes vistos (59,94): a mesma frequência não desfaz.
        r.periodo = qpc_frequency() * 1001 / 60_000;
        r.vblank = 1234;
        r.trocar_hz(60);
        assert_eq!((r.periodo, r.vblank), (qpc_frequency() * 1001 / 60_000, 1234));
        r.trocar_hz(144);
        assert_eq!(r.periodo, periodo_de(144));
        assert_eq!(r.vblank, 0, "o vblank da tela antiga não serve de base");
        // Sem base, segurar não dorme nada.
        (r.seguido, r.esperas) = (true, ESPERAS);
        let antes = qpc();
        r.segurar();
        assert!(!r.segurou && qpc() - antes < us(2000));
        r.trocar_hz(0);
        assert_eq!(r.periodo, 0);
    }

    #[test]
    fn o_trabalho_sobe_na_hora_e_desce_devagar() {
        let mut t = Trabalho::default();
        t.anotar(1600);
        assert_eq!(t.0, 1600);
        t.anotar(0);
        assert_eq!(t.0, 1500);
        t.anotar(5000);
        assert_eq!(t.0, 5000);
    }

    #[test]
    fn a_margem_cresce_com_perda_e_tem_teto() {
        let mut m = Margem { valor: us(MARGEM_US), limpos: 0, historia: 0 };
        // Perdas espalhadas (1%) são do Windows, não da espera.
        for i in 0..LIMPOS / 2 { if i % 100 == 0 { m.perdeu() } else { m.limpo() } }
        assert_eq!(m.valor, us(MARGEM_US));
        // Juntas, são da margem.
        for _ in 0..PERDAS { m.perdeu(); }
        assert!(m.valor > us(MARGEM_US));
        for _ in 0..200 { m.perdeu(); }
        assert_eq!(m.valor, us(MARGEM_MAX_US));
        for _ in 0..LIMPOS { m.limpo(); }
        assert!(m.valor < us(MARGEM_MAX_US));
    }
}
