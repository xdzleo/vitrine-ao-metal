//! `--medir-ajustes <ms>`: a entrada nas Configurações medida no laço de verdade.
//!
//! Só em teste (`--background-test`). O tempo é o do processador, do começo da volta até o
//! quadro montado: a placa e a espera pela vez do quadro ficam de fora.
use std::time::{Duration, Instant};

const DEPOIS: Duration = Duration::from_secs(20);
const PASSO: Duration = Duration::from_millis(1000);

pub struct Medida {
    quando: Duration,
    inicio: Instant,
    entrou: Option<Instant>,
    volta: Option<Instant>,
    logica: Option<Instant>,
    passos: u32,
    voltas: Vec<(f64, [f64; 2])>,
    antes: Vec<(f64, [f64; 2])>,
}

impl Medida {
    pub fn dos_argumentos() -> Option<Self> {
        let ms = std::env::args().skip_while(|a| a != "--medir-ajustes").nth(1)?.parse().ok()?;
        Some(Self { quando: Duration::from_millis(ms), inicio: Instant::now(), entrou: None, volta: None, logica: None, passos: 0, voltas: Vec::new(), antes: Vec::new() })
    }

    /// O começo da volta; verdadeiro quando a medida acabou.
    pub fn comeca(&mut self) -> bool {
        self.fecha(Duration::ZERO);
        self.volta = Some(Instant::now());
        self.entrou.is_some_and(|t| t.elapsed() > DEPOIS)
    }

    /// Os serviços já rodaram: daqui em diante é a entrada e a tela.
    pub fn servicos_prontos(&mut self) { self.logica = Some(Instant::now()); }

    pub fn chegou_a_hora(&self) -> bool { Instant::now() >= self.acorda() }

    /// Dentro delas, a vez de passar para a próxima categoria.
    pub fn proxima(&mut self) -> bool {
        let sim = self.entrou.is_some() && self.chegou_a_hora();
        if sim { self.passos += 1; println!("ajustes: categoria {} aos {:.0} ms", self.passos, self.entrou.unwrap().elapsed().as_secs_f64() * 1000.0); }
        sim
    }

    /// A hora de abrir as Configurações, uma vez só.
    pub fn entrar(&mut self) -> bool {
        let sim = self.entrou.is_none() && self.chegou_a_hora();
        if sim { self.entrou = Some(Instant::now()); }
        sim
    }

    pub fn acorda(&self) -> Instant { self.entrou.map_or(self.inicio + self.quando, |t| t + PASSO * (self.passos + 1)) }

    pub fn fecha(&mut self, espera: Duration) {
        let (Some(volta), logica) = (self.volta.take(), self.logica.take()) else { return };
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let agora = Instant::now();
        let servicos = ms(logica.unwrap_or(agora) - volta);
        let resto = logica.map_or(0.0, |l| ms((agora - l).saturating_sub(espera)));
        match self.entrou {
            Some(t) => self.voltas.push((ms(agora - t), [servicos, resto])),
            None => self.antes.push((ms(agora - self.inicio), [servicos, resto])),
        }
    }

    pub fn relatorio(&self) {
        let pior = |v: &mut dyn Iterator<Item = f64>| v.fold(0.0f64, f64::max);
        println!("ajustes: {} voltas antes (pior {:.2} ms), {} depois (pior {:.2} ms)", self.antes.len(), pior(&mut self.antes.iter().map(|v| v.1[0] + v.1[1])),
            self.voltas.len(), pior(&mut self.voltas.iter().map(|v| v.1[0] + v.1[1])));
        if let Some((_, [s, r])) = self.voltas.first() { println!("ajustes: a volta da entrada {:.2} ms (servicos {s:.2}, tela {r:.2})", s + r); }
        for (t, [s, r]) in self.antes.iter().filter(|v| v.1[0] + v.1[1] > 2.0) { println!("ajustes: antes, aos {t:8.1} ms  {:7.2} ms (servicos {s:.2}, tela {r:.2})", s + r); }
        for (t, [s, r]) in self.voltas.iter().filter(|v| v.1[0] + v.1[1] > 2.0) { println!("ajustes: +{t:8.1} ms  {:7.2} ms (servicos {s:.2}, tela {r:.2})", s + r); }
    }
}
