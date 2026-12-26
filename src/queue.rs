//! A fila de downloads: a parte que decide, sem tocar em nada.
//!
//! POR QUE ESTE MÓDULO NÃO TEM NENHUM `use` ALÉM DE `std`: sem rede, sem
//! tokio, sem relógio de parede, sem `fs`. O tempo, o espaço livre no disco e
//! os tamanhos de arquivo ENTRAM POR PARÂMETRO. É isto, e só isto, que torna
//! escrevíveis os testes de `Travada`, de `Esperando{SemEspaco}` e do
//! escalonador sem injeção, sem simulacro e sem esperar dois minutos de
//! relógio de verdade.
//!
//! O CRITÉRIO PARA ISTO EXISTIR SEPARADO é o mesmo do módulo de simultaneidade
//! do Hydra: é a parte que, errada, NÃO DÁ ERRO NENHUM — dá uma fila que não
//! anda, e o sintoma aparece minutos depois, longe da causa. Um escalonador
//! misturado com soquete e disco é um escalonador que ninguém consegue provar.
//!
//! O QUE MORA AQUI: estados, transições, a vaga, os relógios, o resumo que a
//! tela compara, a decisão de retomada por `Range`, e o saneamento de tudo o
//! que vem de fonte de terceiro (título, endereço, arquivo de tarefa).
//!
//! O QUE NÃO MORA AQUI: qualquer coisa que fale com o mundo. Ver `download.rs`.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/* ------------------------------------------------------------------ */
/* Números que a fila usa, e a razão de cada um                       */
/* ------------------------------------------------------------------ */

/// Teto absoluto de transferências ao mesmo tempo.
///
/// Não existe "tudo": cada torrent abre centenas de conexões, e o que passa disto pesa no
/// roteador sem baixar mais.
pub const MAX_SIMULTANEOS: usize = 5;

/// Quantas de fábrica. Com o link da casa como gargalo, juntas ou em ordem a última termina na
/// mesma hora; mas um torrent de poucos pares não enche o link sozinho, e os outros parados na
/// fila deixavam banda sobrando. Quem quer o primeiro logo põe 1 em Configurações > Downloads.
pub const PADRAO_SIMULTANEOS: usize = 3;

/// Quanto tempo o Real-Debrid pode ficar sem andar antes de a tarefa ser
/// declarada travada. Trinta minutos: um magnético frio no RD demora, e um
/// teto curto transformaria "está demorando" em "falhou" na frente da pessoa.
pub const PARADO_RD_S: u64 = 30 * 60;

/// Quanto tempo uma transferência pode ficar sem receber um byte antes de
/// virar espera de rede. Sessenta segundos: é longo o bastante para não reagir
/// a um engasgo e curto o bastante para a barra não ficar mostrando
/// "18,4 MB/s" de uma transferência morta — que é o sintoma que a publicação
/// de meio em meio segundo existe para evitar.
pub const PARADO_S: u64 = 60;

/// A escada de espera entre tentativas, em segundos.
///
/// A falha mais provável de um download de 60 GB é o soquete cair no minuto
/// 47, então ela precisava existir por escrito. Cinco degraus e acabou: um
/// programa que tenta para sempre é um programa que nunca dorme.
pub const ESPERAS_S: [u64; 4] = [5, 20, 60, 300];

/// Quantas vezes o Real-Debrid insiste com a INTERNET caída antes de a tarefa passar para
/// o torrent (uns 45 minutos). Quatro eram seis minutos e meio: uma queda à noite, e quem
/// paga a conta acordava com tudo no torrent.
pub const TENTATIVAS_SEM_REDE: u8 = 12;

/// De quanto em quanto o arquivo é confirmado no prato, e portanto de quanto
/// em quanto a retomada é truncada.
///
/// O NTFS registra o TAMANHO do arquivo antes de os dados chegarem ao disco.
/// Depois de uma queda de energia — e esta máquina cai, com Kernel-Power 41
/// registrado — a cauda pode não estar lá, e o arquivo fica do tamanho certo
/// com um buraco no meio, que só falha horas depois. O último múltiplo de
/// 8 MiB é o último ponto que foi confirmado; custa reescrever no máximo isso
/// por queda.
pub const SINCRONIZA_BYTES: u64 = 8 * 1024 * 1024;

/// Folga exigida no volume além do que falta baixar.
pub const FOLGA_DISCO: u64 = 512 * 1024 * 1024;

/// Quantas tarefas prontas ficam na lista e no disco.
///
/// Sem teto, a tela de fila vira um cemitério e a pasta de tarefas cresce sem
/// fim. Dez é o que cabe na tela sem rolar muito.
pub const PRONTAS_GUARDADAS: usize = 10;

/* ------------------------------------------------------------------ */
/* Estado                                                             */
/* ------------------------------------------------------------------ */

/// Por que uma tarefa parou.
///
/// FECHADO, E NÃO UMA `String`, porque é o que permite decidir "isso espera"
/// contra "isso precisa de gente" sem casar texto. A frase é reconstruída na
/// hora de mostrar; a classe é o que sobrevive ao fechar o programa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    SemEspaco,
    Rede,
    ServidorRecusou(u16),
    ContaRecusada,
    DebridCheio,
    SemSeeders,
    ArquivoSumiu,
    SemCaminho,
    /// A resposta era uma página HTML, não o arquivo. Não volta sozinho:
    /// cai para o próximo caminho.
    Pagina,
    Cancelada,
}

impl Why {
    pub fn frase(self) -> &'static str {
        match self {
            Why::SemEspaco => "sem espaço no disco",
            Why::Rede => "a rede caiu",
            Why::ServidorRecusou(_) => "o servidor recusou",
            Why::ContaRecusada => "a conta do Real-Debrid recusou",
            Why::DebridCheio => "sua conta do Real-Debrid está cheia",
            Why::SemSeeders => "ninguém tem isso para te dar",
            Why::ArquivoSumiu => "um arquivo sumiu do disco (o antivírus pode ter apagado)",
            Why::SemCaminho => "acabaram os caminhos",
            Why::Pagina => "o endereço abriu uma página, não o arquivo",
            Why::Cancelada => "você cancelou",
        }
    }

    /// Isto volta sozinho, ou precisa de gente?
    ///
    /// Disco cheio e rede caída são condições do MUNDO: às 3 h alguém apaga um
    /// filme e a tarefa volta. Conta recusada não volta sozinha nunca.
    pub fn espera(self) -> bool {
        matches!(
            self,
            Why::SemEspaco | Why::Rede | Why::DebridCheio | Why::ServidorRecusou(_)
        )
    }

    /// A etiqueta curta que vai para o disco. Um caractere por classe seria
    /// ilegível no bloco de notas, que é onde a pessoa vai olhar.
    fn tag(self) -> String {
        match self {
            Why::SemEspaco => "sem_espaco".into(),
            Why::Rede => "rede".into(),
            Why::ServidorRecusou(code) => format!("servidor:{code}"),
            Why::ContaRecusada => "conta".into(),
            Why::DebridCheio => "debrid_cheio".into(),
            Why::SemSeeders => "sem_seeders".into(),
            Why::ArquivoSumiu => "arquivo_sumiu".into(),
            Why::SemCaminho => "sem_caminho".into(),
            Why::Pagina => "pagina".into(),
            Why::Cancelada => "cancelada".into(),
        }
    }

    fn de_tag(tag: &str) -> Option<Self> {
        if let Some(code) = tag.strip_prefix("servidor:") {
            return Some(Why::ServidorRecusou(code.parse().unwrap_or(0)));
        }
        Some(match tag {
            "sem_espaco" => Why::SemEspaco,
            "rede" => Why::Rede,
            "conta" => Why::ContaRecusada,
            "debrid_cheio" => Why::DebridCheio,
            "sem_seeders" => Why::SemSeeders,
            "arquivo_sumiu" => Why::ArquivoSumiu,
            "sem_caminho" => Why::SemCaminho,
            "pagina" => Why::Pagina,
            "cancelada" => Why::Cancelada,
            _ => return None,
        })
    }
}

/// Em que pé uma tarefa está.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Fila,
    /// O Real-Debrid está montando o torrent do lado dele.
    ///
    /// NÃO OCUPA A VAGA LOCAL, e essa é a única vantagem real desta fila sobre
    /// a da referência: enquanto a tarefa 1 desce por HTTP, as 2, 3 e 4 já
    /// estão sendo preparadas nos servidores deles, de graça, em paralelo. Ela
    /// consome vaga NO REAL-DEBRID, que é outro recurso, com teto próprio
    /// vindo de `/torrents/activeCount` em vez de um número inventado.
    Preparando {
        /// Quando o `progress` do outro lado mudou pela última vez. É daqui
        /// que sai o `Travada` — e é por isso que não é "quando começou": um
        /// torrent que anda devagar não é um torrent travado.
        desde: u64,
        ultimo_poll: u64,
        progresso_la: u8,
    },
    Transferindo,
    Esperando {
        ate: u64,
        why: Why,
    },
    Travada {
        why: Why,
    },
    Pausada,
    Pronta,
    Falhou {
        why: Why,
    },
    /// A pessoa escolheu mandar para outro programa. Nem pronta, nem falhada:
    /// entregue, e daqui em diante não sabemos de nada. Mesma honestidade do
    /// `launch::Started::Blind`.
    Entregue,
}

impl State {
    /// Só isto ocupa a vaga local. Ver a invariante 1 do desenho.
    pub fn ocupa_vaga(&self) -> bool {
        matches!(self, State::Transferindo)
    }

    /// Isto merece um relógio?
    ///
    /// `Fila` FICA DE FORA, e não por esquecimento: quem está na fila é
    /// escolhido pelo escalonador logo depois de QUALQUER transição, de forma
    /// síncrona, e não por temporizador. Incluí-la faria uma tarefa que só
    /// pode ser entregue ao sistema — e que portanto fica parada em `Fila`
    /// para sempre, esperando a pessoa apertar — girar um relógio a noite
    /// inteira sem nada mudar. Que é exatamente o "laço que acorda à toa" que
    /// esta casa proíbe.
    pub fn merece_relogio(&self) -> bool {
        matches!(
            self,
            State::Transferindo | State::Preparando { .. } | State::Esperando { .. }
        )
    }

    /// Isto conta no número do chip do cabeçalho?
    ///
    /// SEPARADO DE `merece_relogio` DE PROPÓSITO: uma tarefa na fila está
    /// acontecendo do ponto de vista de quem olha, mesmo não precisando de
    /// temporizador. Usar a mesma pergunta para as duas coisas faria o chip
    /// dizer "DOWNLOADS" com três tarefas esperando vaga.
    pub fn ativa(&self) -> bool {
        matches!(
            self,
            State::Fila | State::Transferindo | State::Preparando { .. } | State::Esperando { .. }
        )
    }

    /// A etiqueta curta que vai para o `.tarefa`.
    ///
    /// `Transferindo` NÃO É GRAVADO como tal: um estado que só existe com o
    /// processo vivo não sobrevive a ele, então ele desce ao disco como
    /// `fila`, que é o que a abertura faria com ele de qualquer jeito.
    fn tag(&self) -> String {
        match self {
            State::Fila | State::Transferindo | State::Preparando { .. } => "fila".into(),
            State::Esperando { why, .. } => format!("esperando|{}", why.tag()),
            State::Travada { why } => format!("travada|{}", why.tag()),
            State::Pausada => "pausada".into(),
            State::Pronta => "pronta".into(),
            State::Falhou { why } => format!("falhou|{}", why.tag()),
            State::Entregue => "entregue".into(),
        }
    }

    /// Um número por variante, para o resumo. Escrito à mão e não derivado
    /// porque o resumo tem que mudar quando o MOTIVO muda, não só a variante.
    fn ordinal(&self) -> u64 {
        match self {
            State::Fila => 1,
            State::Preparando { progresso_la, .. } => 2 + u64::from(*progresso_la) * 16,
            State::Transferindo => 3,
            State::Esperando { why, .. } => 4 + why_ord(*why) * 16,
            State::Travada { why } => 5 + why_ord(*why) * 16,
            State::Pausada => 6,
            State::Pronta => 7,
            State::Falhou { why } => 8 + why_ord(*why) * 16,
            State::Entregue => 9,
        }
    }
}

fn why_ord(why: Why) -> u64 {
    match why {
        Why::SemEspaco => 1,
        Why::Rede => 2,
        Why::ServidorRecusou(code) => 3 + u64::from(code) * 16,
        Why::ContaRecusada => 4,
        Why::DebridCheio => 5,
        Why::SemSeeders => 6,
        Why::ArquivoSumiu => 7,
        Why::SemCaminho => 8,
        Why::Cancelada => 9,
        Why::Pagina => 10,
    }
}

/// Um caminho possível para conseguir os bytes.
///
/// Falhar um degrau NÃO falha a tarefa: ela cai para o seguinte, e o motivo
/// fica acumulado. Acabaram os degraus, aí sim `Falhou{SemCaminho}` — com os
/// motivos de cada um, em vez de uma frase genérica.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Degrau {
    /// Baixar direto do endereço, por HTTP com `Range`.
    Direto,
    /// Motor BitTorrent isolado, iniciado somente durante a transferência.
    Torrent,
    /// Passar pelo Real-Debrid: ele vira o torrent num link HTTP retomável.
    Debrid,
    /// Mandar para outro programa (`launch::hand_to_system`).
    ///
    /// NUNCA É AUTOMÁTICO: abrir outro programa tira a pessoa da Vitrine,
    /// então é item de ação explícita.
    Entregar,
}

impl Degrau {
    pub fn frase(self) -> &'static str {
        match self {
            Degrau::Direto => "direto",
            Degrau::Torrent => "torrent",
            Degrau::Debrid => "pelo Real-Debrid",
            Degrau::Entregar => "entregando ao sistema",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Degrau::Direto => "direto",
            Degrau::Torrent => "torrent",
            Degrau::Debrid => "debrid",
            Degrau::Entregar => "entregar",
        }
    }

    fn de_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "direto" => Degrau::Direto,
            "torrent" => Degrau::Torrent,
            "debrid" => Degrau::Debrid,
            "entregar" => Degrau::Entregar,
            _ => return None,
        })
    }
}

/// Um arquivo dentro de uma tarefa.
///
/// Um repack em `part1.rar`/`part2.rar` é UM torrent e VÁRIOS links do lado do
/// Real-Debrid. Usar só o primeiro — que é o que a referência faz — baixa um
/// terço e diz "pronto".
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Slot {
    pub nome: String,
    pub bytes: u64,
    pub pronto: bool,
    /// `ETag` ou `Last-Modified` do outro lado, para a retomada saber se está
    /// continuando o MESMO arquivo. Vazio quando o servidor não deu nenhum.
    pub validador: String,
}

/// Uma tarefa inteira.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub titulo: String,
    pub uri: String,
    pub pasta: PathBuf,
    pub state: State,
    pub degraus: Vec<Degrau>,
    pub degrau: usize,
    /// O `id` do torrent do lado do Real-Debrid, quando já existe.
    ///
    /// TRATADO COMO DICA E NÃO COMO VERDADE: não se sabe quanto tempo um
    /// registro sobrevive lá (os 30 dias documentados são dos LINKS, não do
    /// torrent). `Resource not found` no `info` refaz o `addMagnet` em vez de
    /// falhar a tarefa.
    pub debrid_id: String,
    pub slots: Vec<Slot>,
    /// Zero quer dizer "ainda não sei" — para magnético o tamanho só existe
    /// depois do primeiro `/torrents/info`. É por isso que a checagem de
    /// espaço mora na transição `Preparando → Transferindo` e não na admissão:
    /// checar na admissão é uma checagem vazia no caminho principal.
    pub total: u64,
    pub criada: u64,
    pub tentativas: u8,
    pub caiu: Vec<(Degrau, Why)>,
    /// A pessoa mandou baixar este na frente. No máximo um (ver `Queue::priorizar`).
    pub primeiro: bool,
}

impl Job {
    /// O slot que está na vez.
    ///
    /// DERIVADO, NUNCA PERSISTIDO: um índice guardado numa lista cuja ordem
    /// pode mudar aponta o deslocamento do `.parcial` para o fluxo errado —
    /// arquivo do tamanho certo, miolo trocado, e nenhuma conferência de
    /// tamanho reprova isso. É a mesma família de "tabelas de saltos são
    /// posicionais".
    pub fn atual(&self) -> Option<usize> {
        self.slots.iter().position(|slot| !slot.pronto)
    }

    /// Bytes dos slots já terminados. O que falta do slot corrente vem do
    /// disco, não daqui.
    pub fn feitos(&self) -> u64 {
        self.slots
            .iter()
            .filter(|slot| slot.pronto)
            .map(|slot| slot.bytes)
            .sum()
    }

    pub fn degrau_atual(&self) -> Option<Degrau> {
        self.degraus.get(self.degrau).copied()
    }

    /// Parada de vez, esperando gente: pedir o mesmo endereço de novo recomeça do primeiro
    /// caminho. A TRAVADA E A QUE SOBROU EM "ENTREGAR" CONTAM: de fora, o Baixar da ficha
    /// não fazia nada com elas.
    pub fn parada(&self) -> bool {
        matches!(
            self.state,
            State::Falhou { .. } | State::Entregue | State::Pausada | State::Travada { .. }
        ) || (self.state == State::Fila && self.degrau_atual() == Some(Degrau::Entregar))
    }

    /// Outra lista de caminhos, do começo. Os arquivos conhecidos são de UM caminho: trocando
    /// o primeiro, eles saem (o que já está no disco fica).
    pub fn trocar_degraus(&mut self, degraus: Vec<Degrau>) {
        if self.degrau_atual() != degraus.first().copied() {
            self.esquecer_arquivos();
        }
        self.degraus = degraus;
        self.degrau = 0;
    }

    fn esquecer_arquivos(&mut self) {
        self.slots.clear();
        self.debrid_id.clear();
        self.total = 0;
    }

    /// Esta tarefa pode sair da fila sozinha agora?
    ///
    /// ISTO EXISTE PARA A FILA NÃO TRAVAR ATRÁS DE QUEM NÃO ANDA — que é o
    /// defeito mais caro deste subsistema e o que mais custa a aparecer. Duas
    /// tarefas não podem ser escolhidas:
    ///
    /// - a que está no degrau `Entregar`, porque entregar ao sistema NUNCA é
    ///   automático (abrir outro programa tira a pessoa da Vitrine): ela
    ///   espera um aperto, e se fosse escolhida ficaria à frente das outras
    ///   para sempre;
    /// - a que ainda não tem arquivo nenhum, porque ninguém sabe o que baixar.
    ///   Um trabalho do Real-Debrid só ganha arquivos quando o `info` responde
    ///   `downloaded`; até lá ele mora em `Preparando`, que não ocupa vaga.
    pub fn pode_comecar(&self) -> bool {
        self.degrau_atual()==Some(Degrau::Torrent) || (!self.slots.is_empty() && self.degrau_atual() != Some(Degrau::Entregar))
    }

    /// O arquivo do slot corrente, com a extensão de trabalho.
    pub fn parcial(&self) -> Option<PathBuf> {
        let slot = self.slots.get(self.atual()?)?;
        Some(self.pasta.join(format!("{}.parcial", slot.nome)))
    }

    /// Quanto ainda falta, quando se sabe o total.
    pub fn restante(&self, no_disco: u64) -> u64 {
        self.total.saturating_sub(self.feitos() + no_disco)
    }
}

/* ------------------------------------------------------------------ */
/* A fila                                                             */
/* ------------------------------------------------------------------ */

/// A fila inteira, e a única vaga de transferência.
pub struct Queue {
    jobs: Vec<Job>,
    /// Quem está com a vaga. PRIVADO de propósito: assim "liberar sem puxar o
    /// próximo" não é expressável, e a fila não pode travar para sempre atrás
    /// de um trabalho que já não existe.
    vaga: Option<u64>,
    /// Quantas transferências ao mesmo tempo. Ver `slots_from`.
    teto: usize,
}

impl Default for Queue {
    fn default() -> Self {
        Self::nova()
    }
}

impl Queue {
    pub fn nova() -> Self {
        Self {
            jobs: Vec::new(),
            vaga: None,
            teto: 1,
        }
    }

    pub fn com_teto(teto: usize) -> Self {
        Self {
            jobs: Vec::new(),
            vaga: None,
            teto: teto.clamp(1, MAX_SIMULTANEOS),
        }
    }

    pub fn set_teto(&mut self, teto: usize) {
        self.teto = teto.clamp(1, MAX_SIMULTANEOS);
    }

    pub fn teto(&self) -> usize {
        self.teto
    }

    pub fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    pub fn get(&self, id: u64) -> Option<&Job> {
        self.jobs.iter().find(|job| job.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }

    pub fn adotar(&mut self, jobs: Vec<Job>) {
        self.jobs = jobs;
        self.vaga = None;
    }

    /// Quantas transferências estão de fato correndo.
    pub fn transferindo(&self) -> usize {
        self.jobs
            .iter()
            .filter(|job| job.state.ocupa_vaga())
            .count()
    }

    /// Enfileira, ou devolve o id que já existe para este endereço.
    ///
    /// DEVOLVER O EXISTENTE NÃO É ZELO: dois trabalhos sobre o mesmo endereço
    /// são dois escritores no mesmo `.parcial`, e chegar lá custa apertar `A`
    /// duas vezes.
    pub fn enfileirar(
        &mut self,
        titulo: &str,
        uri: &str,
        raiz: &Path,
        tem_debrid: bool,
        agora: u64,
    ) -> u64 {
        let (id, _) = identidade(uri);
        if let Some(existente) = self.jobs.iter_mut().find(|job| job.id == id) {
            /* Pedir de novo o que falhou é pedir para tentar de novo. Deixar
             * em `Falhou` faria o `A` na ficha não fazer nada visível — e um
             * botão que não responde parece um programa quebrado. */
            if existente.parada() {
                existente.uri = uri.trim().to_owned();
                existente.trocar_degraus(degraus_de(uri, tem_debrid));
                existente.state = State::Fila;
                existente.degrau = 0;
                existente.tentativas = 0;
                existente.caiu.clear();
                existente.primeiro = false;
            }
            return id;
        }

        let degraus = degraus_de(uri, tem_debrid);
        self.jobs.push(Job {
            id,
            titulo: titulo.to_string(),
            uri: uri.trim().to_owned(),
            pasta: raiz.join(folder_name(titulo, id)),
            state: State::Fila,
            degraus,
            degrau: 0,
            debrid_id: String::new(),
            slots: Vec::new(),
            total: 0,
            criada: agora,
            tentativas: 0,
            caiu: Vec::new(),
            primeiro: false,
        });
        id
    }

    /// Quem deve começar agora.
    ///
    /// Só olha `Fila`. `Esperando` com prazo vencido volta para `Fila` em
    /// `tique`, e não aqui: duas funções decidindo a mesma coisa é como uma
    /// delas fica para trás.
    pub fn proxima(&self) -> Option<u64> {
        if self.transferindo() >= self.teto {
            return None;
        }
        let pronta = |job: &&Job| job.state == State::Fila && job.pode_comecar();
        self.jobs
            .iter()
            .filter(pronta)
            .find(|job| job.primeiro)
            .or_else(|| self.jobs.iter().find(pronta))
            .map(|job| job.id)
    }

    /// Põe este na frente dos outros, ou tira. Devolve as tarefas que mudaram.
    pub fn priorizar(&mut self, id: u64, sim: bool) -> Vec<u64> {
        let mut mudou = Vec::new();
        for job in &mut self.jobs {
            let vale = sim && job.id == id;
            if job.primeiro != vale {
                job.primeiro = vale;
                mudou.push(job.id);
            }
        }
        mudou
    }

    /// Quem tem que dar a vaga ao primeiro da fila: ele espera, e todas estão com outros.
    /// O último a entrar na fila é quem sai.
    pub fn quem_cede(&self) -> Option<u64> {
        let espera = self.jobs.iter().any(|j| j.primeiro && j.state == State::Fila && j.pode_comecar());
        if !espera || self.transferindo() < self.teto {
            return None;
        }
        self.jobs.iter().rev().find(|j| j.state == State::Transferindo && !j.primeiro).map(|j| j.id)
    }

    /// O executor toma a vaga ANTES de qualquer `await`, e confere o teto ELE
    /// MESMO.
    ///
    /// Confiar na admissão é confiar no segundo caminho que alguém acrescenta
    /// daqui a seis meses e esquece de checar — que é exatamente o defeito
    /// registrado na referência, onde `startDownload` não olha o teto.
    pub fn tomar_a_vaga(&mut self, id: u64) -> bool {
        if self.transferindo() >= self.teto {
            return false;
        }
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
            return false;
        };
        if job.state.ocupa_vaga() {
            return false;
        }
        job.state = State::Transferindo;
        self.vaga = Some(id);
        true
    }

    /// A ÚNICA função que tira alguém da vaga — e ela sempre puxa o próximo.
    ///
    /// Liberar sem puxar não é expressável porque `vaga` é privado e só esta
    /// função a escreve. Na referência essa sequência estava repetida em
    /// quatro métodos, cada um zerando um subconjunto diferente do estado, e
    /// esquecer um deixava a fila parada em silêncio.
    pub fn ceder_a_vaga(&mut self, id: u64, novo: State, _agora: u64) -> Option<u64> {
        if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
            job.state = novo;
        }
        if self.vaga == Some(id) {
            self.vaga = None;
        }
        self.proxima()
    }

    pub fn set_state(&mut self, id: u64, novo: State) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
            return false;
        };
        /* Sair de `Transferindo` por este caminho também solta a vaga. Sem
         * isto haveria um segundo jeito de mudar de estado que esquece a vaga,
         * e a fila travaria atrás de quem já saiu. */
        let soltava = job.state.ocupa_vaga() && !novo.ocupa_vaga();
        job.state = novo;
        if soltava && self.vaga == Some(id) {
            self.vaga = None;
        }
        true
    }

    pub fn remover(&mut self, id: u64) -> bool {
        let antes = self.jobs.len();
        self.jobs.retain(|job| job.id != id);
        if self.vaga == Some(id) {
            self.vaga = None;
        }
        self.jobs.len() != antes
    }

    /// Este degrau não deu; vai para o próximo.
    ///
    /// Devolve `true` quando ainda há caminho. Sem caminho, a tarefa vira
    /// `Falhou{SemCaminho}` com todos os motivos guardados — em vez de uma
    /// frase genérica que não diz o que tentar.
    pub fn cair_de_degrau(&mut self, id: u64, why: Why, agora: u64) -> bool {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
            return false;
        };
        if let Some(atual) = job.degraus.get(job.degrau).copied() {
            job.caiu.push((atual, why));
        }
        job.degrau += 1;
        job.tentativas = 0;
        /* OS ARQUIVOS ERAM DO CAMINHO QUE FALHOU. O slot do direto, sobrando, fazia o
         * Real-Debrid nem ser pedido (ele só prepara quem ainda não tem arquivo): a reserva
         * nunca funcionava. E os prontos do Real-Debrid somavam na conta do torrent. */
        job.esquecer_arquivos();
        let tem_mais = job.degrau < job.degraus.len();
        let novo = if tem_mais {
            State::Fila
        } else {
            State::Falhou {
                why: Why::SemCaminho,
            }
        };
        self.ceder_a_vaga(id, novo, agora);
        tem_mais
    }

    /// A tarefa falhou de um jeito que espera: agenda a próxima tentativa.
    ///
    /// O contador vive no `Job` e é persistido. Ele ZERA quando 8 MiB novos
    /// chegam ao disco — e não a cada byte: um servidor que entrega 1 KB e cai
    /// reiniciaria o contador para sempre.
    ///
    /// REDE CAÍDA E DISCO CHEIO NÃO SÃO CULPA DO CAMINHO. Sem outro caminho que baixe,
    /// desistir no quarto erro (seis minutos e meio) fazia uma queda de internet à noite
    /// terminar em "não baixa por aqui" em TODA a fila. Continua tentando de cinco em cinco
    /// minutos. E com o disco cheio trocar de caminho não abre espaço nenhum.
    pub fn tentar_de_novo(&mut self, id: u64, why: Why, agora: u64) -> Option<u64> {
        let job = self.jobs.iter_mut().find(|job| job.id == id)?;
        let n = job.tentativas;
        let outro_baixa = job.degraus.get(job.degrau + 1).is_some_and(|d| *d != Degrau::Entregar);
        let teto = match why {
            Why::SemEspaco => u8::MAX,
            // O site ou o Real-Debrid fora do ar (0 é ele dizendo "agora não") também volta.
            Why::Rede | Why::ServidorRecusou(0 | 500..) if !outro_baixa => u8::MAX,
            Why::Rede if job.degrau_atual() == Some(Degrau::Debrid) => TENTATIVAS_SEM_REDE,
            _ => ESPERAS_S.len() as u8,
        };
        if n >= teto {
            // Teto de tentativas gasto: o caminho seguinte, não mais insistência.
            self.cair_de_degrau(id, why, agora);
            return None;
        }
        job.tentativas += 1;
        let ate = agora + ESPERAS_S[(n as usize).min(ESPERAS_S.len() - 1)];
        self.ceder_a_vaga(id, State::Esperando { ate, why }, agora);
        Some(ate)
    }

    /// Roda todos os relógios de uma vez e devolve o prazo mais próximo.
    ///
    /// UM `sleep` SÓ, e não um temporizador por tarefa: o laço da thread dorme
    /// até o menor prazo, e `None` quer dizer que não há nada que mereça
    /// relógio — e aí a espera não tem teto, que é o que preserva o repouso
    /// medido de 0,16% a 0,31% de um núcleo.
    ///
    /// `ultimo_byte` é quando o último byte da transferência corrente chegou.
    pub fn tique(&mut self, agora: u64, ultimo_byte: u64) -> Option<u64> {
        // Primeiro os vencidos, depois o próximo prazo — nesta ordem, senão o
        // prazo devolvido seria o de alguém que já devia ter saído da espera.
        let mut acordar: Vec<u64> = Vec::new();
        let mut travar: Vec<u64> = Vec::new();
        let mut sem_rede: Vec<u64> = Vec::new();

        for job in &self.jobs {
            match &job.state {
                State::Esperando { ate, .. } if agora >= *ate => acordar.push(job.id),
                State::Preparando { desde, .. } if agora.saturating_sub(*desde) >= PARADO_RD_S => {
                    travar.push(job.id)
                }
                State::Transferindo
                    if agora.saturating_sub(ultimo_byte) >= PARADO_S && ultimo_byte > 0 =>
                {
                    sem_rede.push(job.id)
                }
                _ => {}
            }
        }

        for id in acordar {
            self.ceder_a_vaga(id, State::Fila, agora);
        }
        for id in travar {
            /* TRAVADA DEVOLVE A VAGA — e ela nem a ocupava, porque
             * `Preparando` não ocupa. O que importa é que uma tarefa que não
             * anda não segura a fila atrás dela nem a vaga do Real-Debrid. */
            self.ceder_a_vaga(
                id,
                State::Travada {
                    why: Why::ServidorRecusou(0),
                },
                agora,
            );
        }
        for id in sem_rede {
            self.tentar_de_novo(id, Why::Rede, agora);
        }

        self.proximo_prazo(agora, ultimo_byte)
    }

    /// O prazo absoluto mais próximo, ou `None` quando nada tem relógio.
    pub fn proximo_prazo(&self, agora: u64, ultimo_byte: u64) -> Option<u64> {
        let mut menor: Option<u64> = None;
        let mut considerar = |t: u64| {
            menor = Some(menor.map_or(t, |m: u64| m.min(t)));
        };
        for job in &self.jobs {
            match &job.state {
                State::Esperando { ate, .. } => considerar(*ate),
                State::Preparando { desde, .. } => considerar(desde + PARADO_RD_S),
                State::Transferindo => {
                    considerar(if ultimo_byte > 0 { ultimo_byte } else { agora } + PARADO_S)
                }
                _ => {}
            }
        }
        menor
    }

    /// Há algo que mereça relógio?
    ///
    /// Falso com a fila só de `Pronta`/`Pausada`/`Falhou`/`Entregue`. É o que
    /// impede o programa de acordar à toa depois que a fila esvaziou.
    pub fn should_tick(&self) -> bool {
        self.jobs.iter().any(|job| job.state.merece_relogio())
    }

    /// Cabe no volume?
    ///
    /// POR VOLUME, e não global. Uma bandeira global pararia downloads que iam
    /// para outro disco — que é um dos poucos jeitos de parar uma fila sem
    /// nada na tela dizendo por quê. O livre medido entra por parâmetro: este
    /// módulo não toca disco.
    pub fn cabe(&self, id: u64, livre_no_volume: u64, ja_no_disco: u64) -> bool {
        let Some(job) = self.get(id) else {
            return false;
        };
        // Total desconhecido não é motivo para recusar: exige só a folga.
        if job.total == 0 {
            return livre_no_volume >= FOLGA_DISCO;
        }
        let falta = job.restante(ja_no_disco);
        livre_no_volume >= falta.saturating_add(FOLGA_DISCO)
    }

    /// Muda quando muda QUALQUER coisa que o cabeçalho mostra: estados, ordem,
    /// contagem. NÃO inclui bytes.
    ///
    /// É o que se compara com a biblioteca na frente. Sem ele, uma Vitrine
    /// baixando desenharia dois quadros por segundo para redesenhar um número
    /// que não mudou.
    pub fn digest_estrutural(&self) -> u64 {
        let mut hash = FNV_BASE;
        for job in &self.jobs {
            hash = fnv_u64(hash, job.id);
            hash = fnv_u64(hash, job.state.ordinal());
            hash = fnv_u64(hash, job.degrau as u64);
            hash = fnv_u64(hash, u64::from(job.primeiro));
            hash = fnv_u64(hash, job.slots.len() as u64);
            hash = fnv_u64(hash, job.atual().map_or(u64::MAX, |i| i as u64));
        }
        hash
    }

    /// Inclui bytes. É o que vale enquanto alguém está olhando a fila.
    pub fn digest_visivel(&self, feitos: &[(u64, u64)]) -> u64 {
        let mut hash = self.digest_estrutural();
        for (id, bytes) in feitos {
            hash = fnv_u64(hash, *id);
            hash = fnv_u64(hash, *bytes);
        }
        hash
    }

    /// Deixa no máximo `PRONTAS_GUARDADAS` prontas, as mais novas.
    ///
    /// Devolve os ids que saíram, para quem cuida do disco apagar os `.tarefa`
    /// correspondentes. A tela de fila não pode virar um cemitério.
    ///
    /// `protegidas` NÃO SAEM: uma pronta que ainda descompacta (ou que parou no meio e
    /// espera o "A tenta de novo") sumiria da tela com o trabalho pela metade, e o jogo
    /// nunca chegaria à biblioteca.
    pub fn podar_prontas(&mut self, protegidas: &[u64]) -> Vec<u64> {
        let mut prontas: Vec<(u64, u64)> = self
            .jobs
            .iter()
            .filter(|job| job.state == State::Pronta && !protegidas.contains(&job.id))
            .map(|job| (job.criada, job.id))
            .collect();
        if prontas.len() <= PRONTAS_GUARDADAS {
            return Vec::new();
        }
        prontas.sort_unstable();
        let sair: Vec<u64> = prontas[..prontas.len() - PRONTAS_GUARDADAS]
            .iter()
            .map(|(_, id)| *id)
            .collect();
        self.jobs.retain(|job| !sair.contains(&job.id));
        sair
    }

    /// A ordem em que a tela mostra: ativas, fila, esperando, travadas,
    /// falhas, prontas.
    pub fn ordem_da_tela(&self) -> Vec<u64> {
        let peso = |state: &State| match state {
            State::Transferindo => 0u8,
            State::Preparando { .. } => 1,
            State::Fila => 2,
            State::Esperando { .. } => 3,
            State::Travada { .. } => 4,
            State::Pausada => 5,
            State::Falhou { .. } => 6,
            State::Entregue => 7,
            State::Pronta => 8,
        };
        let mut ids: Vec<(u8, bool, u64, u64)> = self
            .jobs
            .iter()
            .map(|job| (peso(&job.state), !job.primeiro, job.criada, job.id))
            .collect();
        ids.sort_by_key(|&(peso, depois, criada, _)| (peso, depois, criada));
        ids.into_iter().map(|(.., id)| id).collect()
    }
}

/* ------------------------------------------------------------------ */
/* Funções puras que erram em silêncio                                */
/* ------------------------------------------------------------------ */

const FNV_BASE: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_u64(hash: u64, value: u64) -> u64 {
    fnv_bytes(hash, &value.to_le_bytes())
}

/// O identificador da tarefa, e o endereço canônico dela.
///
/// O MESMO HASH DE `covers::Cache::file_name` — FNV-1a de 64 bits — porque
/// esta casa já tem um jeito de derivar nome estável de chave, e um segundo
/// seria uma segunda coisa para conferir.
///
/// O magnético é canonizado para `btih:<hash minúsculo>`: o mesmo torrent
/// aparece em fontes diferentes com trackers diferentes, e sem canonizar o
/// mesmo jogo entra na fila duas vezes com dois escritores no mesmo arquivo.
pub fn identidade(uri: &str) -> (u64, String) {
    let uri = uri.trim();
    let canonica = match infohash_de_magnet(uri) {
        Some(hash) => format!("btih:{hash}"),
        None => uri.to_string(),
    };
    (fnv_bytes(FNV_BASE, canonica.as_bytes()), canonica)
}

/// O infohash de um magnético, em hexadecimal minúsculo de 40 caracteres.
///
/// Aceita base32 de 32 caracteres, que é a outra forma que aparece em fontes
/// de catálogo. Devolve `None` para qualquer coisa que não seja magnético —
/// esta função não erra, ela só não reconhece.
pub fn infohash_de_magnet(uri: &str) -> Option<String> {
    if !uri.to_ascii_lowercase().starts_with("magnet:") {
        return None;
    }
    let baixo = uri.to_ascii_lowercase();
    let inicio = baixo.find("xt=urn:btih:")? + "xt=urn:btih:".len();
    let resto = &baixo[inicio..];
    let fim = resto.find('&').unwrap_or(resto.len());
    let bruto = &resto[..fim];

    if bruto.len() == 40 && bruto.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(bruto.to_string());
    }
    if bruto.len() == 32 {
        return base32_para_hex(&uri[inicio..inicio + 32]);
    }
    None
}

/// Base32 (RFC 4648, sem preenchimento) para hexadecimal minúsculo.
///
/// Escrito à mão porque são vinte linhas e trazer uma caixa inteira para
/// decodificar 32 caracteres uma vez por tarefa seria pagar uma dependência
/// por nada.
fn base32_para_hex(texto: &str) -> Option<String> {
    let mut bits: u32 = 0;
    let mut n = 0u32;
    let mut saida = String::with_capacity(40);
    for ch in texto.chars() {
        let valor = match ch.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u32 - 'A' as u32,
            c @ '2'..='7' => c as u32 - '2' as u32 + 26,
            _ => return None,
        };
        bits = (bits << 5) | valor;
        n += 5;
        if n >= 8 {
            n -= 8;
            let byte = ((bits >> n) & 0xff) as u8;
            saida.push_str(&format!("{byte:02x}"));
        }
    }
    (saida.len() == 40).then_some(saida)
}

/// O que um endereço de fonte consegue fazer aqui. Uma decisão só, usada pela
/// fila e pela auditoria das fontes, para as duas nunca discordarem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Magnético, `btih:` ou `.torrent`: torrent nativo, e Real-Debrid se houver conta.
    Torrent,
    /// Hospedagem que o Real-Debrid abre e que direto devolve página de espera.
    DebridOnly,
    /// Hospedagem com resolvedor nativo (`resolve_native`): vira arquivo direto.
    Native,
    /// Página de hospedagem sem resolvedor e fora do Real-Debrid. Baixar
    /// direto gravaria HTML com nome de jogo; só resta entregar ao navegador.
    Unsupported,
    /// Endereço HTTP comum. A transferência ainda recusa resposta em HTML.
    Direct,
}

/// Domínios que o Real-Debrid aceita em `unrestrict/link`, dos que aparecem
/// nas fontes. Conferido em `GET /rest/1.0/hosts/domains` (público) em 20/10/2026.
const DEBRID_HOSTS: &[&str] = &[
    "1fichier.com", "megadl.fr", "mediafire.com", "mega.nz", "mega.co.nz",
    "rapidgator.net", "rapidgator.asia", "send.cm", "uptobox.com", "uptobox.eu", "uptobox.fr",
];

/// Hospedagens de página que o Real-Debrid NÃO aceita e que não têm
/// resolvedor aqui. O Hydra resolve algumas pelo próprio servidor (datanodes,
/// vikingfile) ou com o token ofuscado do site (gofile) — caminhos que não
/// estão abertos a outro cliente.
const LANDING_HOSTS: &[&str] = &[
    "gofile.io", "datanodes.to", "vikingfile.com", "vik1ngfile.site", "rootz.so",
    "buzzheavier.com", "bzzhr.to", "qiwi.gg", "krakenfiles.com", "megaup.net", "upload.ee",
    "akirabox.com", "megadb.net", "filekeeper.net", "files.fm", "filecrypt.co",
    "fuckingfast.co", "pixeldrain.com", "t.me", "1337x.to", "tapochek.net", "rutor.info",
];

fn host_matches(host: &str, list: &[&str]) -> bool {
    list.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

pub fn route_of(uri: &str) -> Route {
    let baixo = uri.trim().to_ascii_lowercase();
    if baixo.starts_with("magnet:")
        || baixo.starts_with("btih:")
        || baixo.split(['?', '#']).next().unwrap_or("").ends_with(".torrent")
    {
        return Route::Torrent;
    }
    let Some(host) = reqwest::Url::parse(&baixo)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .and_then(|u| u.host_str().map(str::to_string))
    else {
        return Route::Unsupported;
    };
    if host_matches(&host, DEBRID_HOSTS) {
        Route::DebridOnly
    } else if resolve_native(uri).is_some() {
        Route::Native
    } else if host_matches(&host, LANDING_HOSTS) || host.starts_with("paste") {
        Route::Unsupported
    } else {
        Route::Direct
    }
}

/// Hospedagens cujo arquivo sai do endereço da página sem rede nenhuma.
/// PixelDrain publica a API: `/u/{id}` é a página, `/api/file/{id}?download`
/// é o arquivo.
pub fn resolve_native(uri: &str) -> Option<String> {
    let url = reqwest::Url::parse(uri.trim()).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    if host == "pixeldrain.com" || host == "www.pixeldrain.com" {
        let mut parts = url.path_segments()?;
        if parts.next()? == "u" {
            let id = parts.next()?;
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Some(format!("https://pixeldrain.com/api/file/{id}?download"));
            }
        }
    }
    None
}

/// Que caminhos existem para este endereço.
pub fn degraus_de(uri: &str, tem_debrid: bool) -> Vec<Degrau> {
    let mut degraus = Vec::with_capacity(3);
    match route_of(uri) {
        Route::Direct | Route::Native => {
            degraus.push(Degrau::Direto);
            if tem_debrid {
                degraus.push(Degrau::Debrid);
            }
        }
        Route::DebridOnly => {
            if tem_debrid {
                degraus.push(Degrau::Debrid);
            }
        }
        Route::Torrent => {
            if tem_debrid {
                degraus.push(Degrau::Debrid);
            }
            degraus.push(Degrau::Torrent);
        }
        Route::Unsupported => {}
    }
    degraus.push(Degrau::Entregar);
    degraus
}

/// O nome é o começo de um conjunto compactado?
///
/// Mora aqui, e não no `hatch`, porque o `vitrine_cli` compila este arquivo sem ele.
pub fn primeira_parte(nome: &str) -> bool {
    // `.parcial` é download em andamento; o diário do HatchZip não é arquivo.
    if nome.ends_with(".parcial") || nome.contains(".hatchzip") {
        return false;
    }
    if let Some(base) = nome.strip_suffix(".rar") {
        // `x.part01.rar` só vale como parte 1; `x.rar` sozinho vale.
        return match base.rsplit_once(".part") {
            Some((_, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                n.trim_start_matches('0') == "1"
            }
            _ => true,
        };
    }
    if nome.ends_with(".zip") || nome.ends_with(".7z") {
        return true;
    }
    // Volumes numerados de zip/7z: só o `.001`.
    nome.ends_with(".7z.001") || nome.ends_with(".zip.001")
}

/// Os degraus quando a pessoa escolheu o caminho no menu de download.
///
/// Pelo Real-Debrid, ele vai para o topo e os outros ficam de reserva: se a
/// conta recusar o link, o torrent ou o direto ainda tentam. Sem ele, ele sai
/// da lista: quem escolheu "sem conta" não quer o link passando pela conta.
pub fn degraus_por(uri: &str, tem_debrid: bool, pelo_debrid: bool) -> Vec<Degrau> {
    let mut degraus = degraus_de(uri, tem_debrid);
    match degraus.iter().position(|d| *d == Degrau::Debrid) {
        Some(at) if pelo_debrid => {
            let debrid = degraus.remove(at);
            degraus.insert(0, debrid);
        }
        Some(at) => {
            degraus.remove(at);
        }
        None => {}
    }
    degraus
}

/// O Real-Debrid serve para este endereço? (o menu só oferece quando serve)
pub fn debrid_serve(uri: &str) -> bool {
    !matches!(route_of(uri), Route::Unsupported)
}

/// O nome da pasta de um título, saneado e carimbado com o id.
///
/// O CARIMBO NÃO É ENFEITE: sem ele, dois repacks com noventa caracteres
/// iguais de prefixo truncam para a mesma pasta e viram dois escritores no
/// mesmo `.parcial` — que é justamente a corrupção que o dedup por endereço
/// jurava ter fechado. Título de fonte de catálogo é texto de terceiro.
pub fn folder_name(titulo: &str, id: u64) -> String {
    let mut limpo = String::with_capacity(titulo.len());
    for ch in titulo.chars() {
        // Os proibidos pelo Windows, mais os de controle.
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (ch as u32) < 0x20 {
            limpo.push('-');
        } else {
            limpo.push(ch);
        }
    }
    /* `..` vira caminho para fora da pasta. Já não sobra `/` nem `\` depois da
     * troca acima, mas um título de terceiro com pontos consecutivos ainda
     * pode virar `..` num caminho relativo — trocar é mais barato que provar
     * que não dá. */
    let limpo = limpo.replace("..", "-");
    // Ponto e espaço no fim: o Windows aceita criar e depois não acha.
    let limpo = limpo.trim().trim_end_matches(['.', ' ']).trim().to_string();

    /* Oitenta caracteres deixa espaço para o carimbo e para o nome do arquivo
     * dentro, sem chegar perto do teto de caminho do Windows. O corte é por
     * CARACTERE e não por byte: cortar no meio de um acento produziria um nome
     * que nem existe. */
    let base: String = limpo.chars().take(80).collect();
    let base = base.trim_end().trim_end_matches(['.', ' ']).to_string();
    let base = if base.is_empty() {
        String::from("sem titulo")
    } else {
        base
    };

    /* O CARIMBO USA A METADE ALTA DO ID, e não os oito primeiros hexadecimais
     * do texto: as duas metades do FNV são igualmente boas para separar, e
     * pegar a alta é uma operação em vez de uma formatação intermediária. */
    format!("{base} [{:08x}]", id >> 32)
}

/// Quantas transferências ao mesmo tempo, a partir do que estava escrito.
///
/// OS DOIS LADOS DO SILÊNCIO: um `0` lido literalmente congela a fila para
/// sempre; lixo lido como infinito abre vinte downloads. Vazio, ausente, zero,
/// negativo e lixo caem todos no padrão, e o teto é `MAX_SIMULTANEOS`.
pub fn slots_from(raw: &str) -> usize {
    raw.trim()
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .map(|n| n as usize)
        .unwrap_or(PADRAO_SIMULTANEOS)
        .min(MAX_SIMULTANEOS)
}

/// Este arquivo do torrent vale a pena?
///
/// Amostra, `.nfo` e `.txt` fora: cada arquivo selecionado custa um link e uma
/// chamada de desbloqueio ao Real-Debrid, e nenhum deles é o jogo.
pub fn wanted_file(caminho: &str) -> bool {
    let baixo = caminho.to_ascii_lowercase();
    let nome = baixo.rsplit(['/', '\\']).next().unwrap_or(&baixo);
    if baixo.contains("/sample") || baixo.contains("\\sample") || nome.starts_with("sample") {
        return false;
    }
    if nome.contains("sample.") {
        return false;
    }
    !matches!(
        nome.rsplit('.').next().unwrap_or(""),
        "nfo" | "txt" | "url" | "srt" | "jpg" | "png" | "sfv"
    )
}

/// Quais arquivos de um torrent pedir ao Real-Debrid.
///
/// JOGO SOLTO PRECISA DE TUDO. O corte de `wanted_file` é para release compactada: num jogo
/// que já vem em pasta, o `.png` é textura, o `.txt` é o `steam_appid.txt`, e a pasta
/// `Samples` é som. Sem eles o download dizia "pronto" e o jogo não abria.
pub fn escolher_arquivos(caminhos: &[&str]) -> Vec<bool> {
    let compactado = caminhos.iter().any(|c| {
        let nome = c.rsplit(['/', '\\']).next().unwrap_or(c).to_ascii_lowercase();
        primeira_parte(&nome) || nome.ends_with(".iso") || (nome.ends_with(".exe") && nome.starts_with("setup"))
    });
    let solto = !compactado && caminhos.iter().any(|c| c.to_ascii_lowercase().ends_with(".exe"));
    caminhos.iter().map(|c| solto || wanted_file(c)).collect()
}

/// O ponto de retomada seguro para um `.parcial` deste tamanho.
///
/// Ver `SINCRONIZA_BYTES`: o tamanho cru não prova que os bytes chegaram ao
/// prato; o último múltiplo confirmado prova.
pub fn corte_sincronizado(tamanho: u64) -> u64 {
    tamanho - (tamanho % SINCRONIZA_BYTES)
}

/// Na abertura, TODOS os ativos voltam para a fila.
///
/// NÃO SÓ O PRIMEIRO: fechar com um baixando e dois na fila e retomar um
/// deixaria dois parados sem erro e sem nada na tela dizendo por quê — que é o
/// defeito que a referência levou tempo para achar. `Pausada` continua
/// pausada: é decisão de gente e sobrevive a queda de energia.
pub fn on_boot(jobs: &mut [Job]) {
    for job in jobs.iter_mut() {
        // Upgrade old queues without starting completed or explicitly handed-off jobs.
        if !matches!(job.state,State::Pronta|State::Entregue) && !job.degraus.contains(&Degrau::Torrent)
            && degraus_de(&job.uri,false).contains(&Degrau::Torrent) {
            let index=job.degraus.iter().position(|d|*d==Degrau::Entregar).unwrap_or(job.degraus.len());
            job.degraus.insert(index,Degrau::Torrent);
            if job.degrau>index {job.degrau+=1;}
        }
        if matches!(job.state, State::Transferindo | State::Preparando { .. }) {
            job.state = State::Fila;
        }
        // Espera com prazo do mundo velho não faz sentido no mundo novo: o
        // relógio de "tento de novo em 48 s" era de horas atrás.
        if let State::Esperando { why, .. } = job.state {
            job.state = if why.espera() {
                State::Fila
            } else {
                State::Falhou { why }
            };
        }
        /* ABERTURA NOVA, CONTA NOVA. As tentativas gastas ontem valiam hoje: o Tungsten abre
         * com o Windows, a rede ainda não subiu, e o primeiro erro já derrubava o caminho. */
        job.tentativas = 0;
        // E quem ficou só com "entregar" depois de os caminhos falharem tenta todos de novo.
        if job.state == State::Fila && job.degrau > 0 && job.degrau_atual() == Some(Degrau::Entregar) {
            job.degrau = 0;
        }
    }
}

/* ------------------------------------------------------------------ */
/* Texto: um arquivo por tarefa                                       */
/* ------------------------------------------------------------------ */

/// Um texto por tarefa, prontos para gravar.
///
/// UM ARQUIVO POR TAREFA E NÃO UM ÍNDICE ÚNICO, pelo mesmo raciocínio já
/// escrito no cache de capas: escrita parcial num índice único corrompe a fila
/// inteira; arquivos separados perdem no máximo a tarefa que estava sendo
/// escrita. E texto e não JSON pelo motivo das preferências: uma linha
/// estragada perde UMA tarefa, não a fila.
pub fn render(jobs: &[Job]) -> Vec<(u64, String)> {
    jobs.iter()
        .filter(|job| !matches!(job.state, State::Entregue))
        .map(|job| (job.id, render_one(job)))
        .collect()
}

pub fn render_one(job: &Job) -> String {
    let mut out = String::with_capacity(512);
    out.push_str("# Uma tarefa da Vitrine. chave=valor, uma por linha.\n");
    out.push_str("# Linha estranha e ignorada; arquivo estragado perde SO esta tarefa.\n");
    out.push_str("versao=1\n");
    out.push_str(&format!("id={:016x}\n", job.id));
    out.push_str(&format!("titulo={}\n", uma_linha(&job.titulo)));
    out.push_str(&format!("uri={}\n", uma_linha(&job.uri)));
    out.push_str(&format!("pasta={}\n", job.pasta.to_string_lossy()));
    out.push_str(&format!("estado={}\n", job.state.tag()));
    out.push_str(&format!(
        "degraus={}\n",
        job.degraus
            .iter()
            .map(|d| d.tag())
            .collect::<Vec<_>>()
            .join(",")
    ));
    out.push_str(&format!("degrau={}\n", job.degrau));
    out.push_str(&format!("debrid_id={}\n", uma_linha(&job.debrid_id)));
    out.push_str(&format!("total={}\n", job.total));
    out.push_str(&format!("criada={}\n", job.criada));
    out.push_str(&format!("tentativas={}\n", job.tentativas));
    if job.primeiro {
        out.push_str("primeiro=1\n");
    }
    out.push_str("# Um `arq=` por arquivo, NA ORDEM em que serao baixados. A ordem E a\n");
    out.push_str("# identidade; nao existe indice do arquivo corrente gravado.\n");
    for slot in &job.slots {
        out.push_str(&format!(
            "arq={}|{}|{}|{}\n",
            u8::from(slot.pronto),
            slot.bytes,
            uma_linha(&slot.nome),
            uma_linha(&slot.validador)
        ));
    }
    out
}

/// Quebra de linha vira espaço. Um nome de arquivo com `\n` dentro
/// transformaria uma tarefa em duas linhas soltas na próxima leitura.
fn uma_linha(texto: &str) -> String {
    texto.replace(['\n', '\r'], " ")
}

/// Lê uma tarefa gravada.
///
/// Erro aqui descarta UMA tarefa e vira uma linha no relatório; a fila abre
/// igual. Regra da casa: erro nunca derruba a abertura.
pub fn parse(texto: &str) -> Result<Job, &'static str> {
    let mut id = 0u64;
    let mut titulo = String::new();
    let mut uri = String::new();
    let mut pasta = PathBuf::new();
    let mut estado = String::from("fila");
    let mut degraus = Vec::new();
    let mut degrau = 0usize;
    let mut debrid_id = String::new();
    let mut total = 0u64;
    let mut criada = 0u64;
    let mut tentativas = 0u8;
    let mut slots = Vec::new();
    let mut primeiro = false;

    for linha in texto.lines() {
        let linha = linha.trim();
        if linha.is_empty() || linha.starts_with('#') {
            continue;
        }
        let Some((chave, valor)) = linha.split_once('=') else {
            continue;
        };
        let valor = valor.trim();
        match chave.trim() {
            "id" => id = u64::from_str_radix(valor, 16).unwrap_or(0),
            "titulo" => titulo = valor.to_string(),
            "uri" => uri = valor.to_string(),
            "pasta" => pasta = PathBuf::from(valor),
            "estado" => estado = valor.to_string(),
            "degraus" => {
                degraus = valor.split(',').filter_map(Degrau::de_tag).collect();
            }
            "degrau" => degrau = valor.parse().unwrap_or(0),
            "debrid_id" => debrid_id = valor.to_string(),
            "total" => total = valor.parse().unwrap_or(0),
            "criada" => criada = valor.parse().unwrap_or(0),
            "primeiro" => primeiro = valor == "1",
            "tentativas" => tentativas = valor.parse().unwrap_or(0),
            "arq" => {
                let mut campos = valor.splitn(4, '|');
                let pronto = campos.next().unwrap_or("0") == "1";
                let bytes = campos.next().unwrap_or("0").parse().unwrap_or(0);
                let nome = campos.next().unwrap_or("").to_string();
                let validador = campos.next().unwrap_or("").to_string();
                if !nome.is_empty() {
                    slots.push(Slot {
                        nome,
                        bytes,
                        pronto,
                        validador,
                    });
                }
            }
            _ => {}
        }
    }

    if id == 0 || uri.is_empty() {
        return Err("tarefa sem identidade");
    }
    if degraus.is_empty() {
        degraus.push(Degrau::Entregar);
    }
    if degrau >= degraus.len() {
        degrau = degraus.len() - 1;
    }

    let (tag, why) = match estado.split_once('|') {
        Some((tag, resto)) => (tag.to_string(), Why::de_tag(resto)),
        None => (estado.clone(), None),
    };
    /* A FRASE NÃO É PERSISTIDA, A CLASSE É. Um "sem rede" de ontem mostrado
     * hoje como se fosse agora é pior que campo vazio; "sem seeders" precisa
     * sobreviver ao fechar. Guardar a classe dá as duas coisas. */
    let state = match tag.as_str() {
        "pausada" => State::Pausada,
        "pronta" => State::Pronta,
        "entregue" => State::Entregue,
        "falhou" => State::Falhou {
            why: why.unwrap_or(Why::SemCaminho),
        },
        "travada" => State::Travada {
            why: why.unwrap_or(Why::Rede),
        },
        // Espera com prazo de outra sessão não faz sentido; volta para a fila.
        "esperando" => State::Fila,
        _ => State::Fila,
    };

    Ok(Job {
        id,
        titulo,
        uri,
        pasta,
        state,
        degraus,
        degrau,
        debrid_id,
        slots,
        total,
        criada,
        tentativas,
        caiu: Vec::new(),
        primeiro,
    })
}

/* ------------------------------------------------------------------ */
/* Retomada por Range                                                 */
/* ------------------------------------------------------------------ */

/// O que fazer com uma resposta HTTP, dado o que já está no disco.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Retomada {
    Continuar { de: u64 },
    ComecarDoZero,
    Recusar(&'static str),
    /// O arquivo do outro lado não é mais o que começou a ser baixado (outro tamanho,
    /// outro validador). Emendar nunca: quem chama recusa, ou baixa do zero quando o
    /// esperado veio do próprio servidor (ver `transferir`).
    Mudou(&'static str),
}

/// Quem o arquivo do outro lado DEVERIA ser.
///
/// `bytes == 0` quer dizer desconhecido — primeira tentativa, nada gravado
/// ainda. `validador` vazio quer dizer que o servidor não deu nenhum.
#[derive(Clone, Debug, Default)]
pub struct Esperado {
    pub bytes: u64,
    pub validador: String,
}

/// Decide o que fazer com uma resposta, dado o disco E A IDENTIDADE ESPERADA.
///
/// PURA DE PROPÓSITO E COM A IDENTIDADE NA ASSINATURA: as decisões erradas
/// aqui produzem um arquivo DO TAMANHO CERTO com o conteúdo errado, e nenhuma
/// verificação posterior reprova isso. Sem `esperado` não dá para distinguir
/// "retomando o mesmo arquivo" de "mesmo deslocamento, arquivo diferente" — e
/// como o link do Real-Debrid é redesbloqueado a cada uso, o outro lado pode
/// ter mudado entre uma tentativa e a seguinte.
pub fn resume_action(
    local: u64,
    esperado: &Esperado,
    http: u16,
    content_range: Option<&str>,
    content_length: Option<u64>,
    content_encoding: Option<&str>,
    validador: Option<&str>,
) -> Retomada {
    /* 1. Corpo codificado. O deslocamento deixaria de ser em bytes DO ARQUIVO
     * e passaria a ser em bytes do fluxo comprimido — e o `Range` que a gente
     * mandou fala do arquivo. Isto fecha por dentro o mesmo buraco que o
     * cabeçalho `Accept-Encoding: identity` fecha por fora. */
    if let Some(enc) = content_encoding {
        if !enc.trim().is_empty() && !enc.trim().eq_ignore_ascii_case("identity") {
            return Retomada::Recusar("corpo codificado: o deslocamento não seria de bytes do arquivo");
        }
    }

    let anunciado = total_anunciado(content_range).or({
        // No 200 o `Content-Length` É o total; no 206 ele é só o pedaço.
        if http == 200 {
            content_length
        } else {
            None
        }
    });

    // 2. Tamanho diferente = outro arquivo. Retomar sobre ele produz um
    // Frankenstein que só falha horas depois, na hora de abrir o jogo.
    if esperado.bytes > 0 {
        if let Some(total) = anunciado {
            if total != esperado.bytes {
                return Retomada::Mudou("o arquivo do outro lado tem outro tamanho");
            }
        }
    }

    // 3. Validador diferente = o mesmo endereço, outro conteúdo.
    if !esperado.validador.is_empty() {
        if let Some(atual) = validador {
            if !atual.trim().is_empty() && atual.trim() != esperado.validador {
                return Retomada::Mudou("o arquivo do outro lado mudou");
            }
        }
    }

    match http {
        // 4. O servidor ignorou o `Range` e mandou o arquivo inteiro. Truncar e
        // recomeçar; NUNCA anexar — anexar deixa o arquivo maior, a conferência
        // de tamanho não reprova, e o jogo não abre.
        200 => {
            if local == 0 {
                Retomada::Continuar { de: 0 }
            } else {
                Retomada::ComecarDoZero
            }
        }
        206 => {
            let Some(de) = inicio_do_range(content_range) else {
                return Retomada::Recusar("206 sem Content-Range utilizavel");
            };
            if de != local {
                /* À frente abre um buraco de zeros no meio do arquivo — e um
                 * buraco de zeros passa em qualquer conferência de tamanho.
                 * Atrás trunca o que já estava certo. */
                return Retomada::Recusar("o corpo não começa onde o arquivo termina");
            }
            Retomada::Continuar { de }
        }
        // 5. Pedimos além do fim. Se o que está no disco tem exatamente o
        // tamanho esperado, o arquivo já está completo. SEM TAMANHO ESPERADO (o
        // download direto), vale o total do `Content-Range: bytes */N` do 416: um
        // `.parcial` completo com tamanho múltiplo de 8 MiB (o volume de 1000 MB de
        // um `.7z.001`) pede exatamente além do fim.
        416 => {
            let completo = local > 0
                && if esperado.bytes > 0 { local == esperado.bytes } else { anunciado == Some(local) };
            if completo {
                Retomada::Continuar { de: local }
            } else {
                Retomada::ComecarDoZero
            }
        }
        _ => Retomada::Recusar("o servidor recusou"),
    }
}

/// O tamanho do arquivo inteiro segundo a resposta: o `Z` do `Content-Range`, ou o
/// `Content-Length` de um 200 (no 206 ele é só o pedaço).
pub fn total_da_resposta(http: u16, content_range: Option<&str>, content_length: Option<u64>) -> Option<u64> {
    total_anunciado(content_range).or(if http == 200 { content_length } else { None }).filter(|t| *t > 0)
}

/// O `Z` de `bytes X-Y/Z`.
fn total_anunciado(content_range: Option<&str>) -> Option<u64> {
    let valor = content_range?;
    let barra = valor.rfind('/')?;
    valor[barra + 1..].trim().parse().ok()
}

/// O `X` de `bytes X-Y/Z`.
fn inicio_do_range(content_range: Option<&str>) -> Option<u64> {
    let valor = content_range?.trim();
    let resto = valor.strip_prefix("bytes")?.trim_start();
    let hifen = resto.find('-')?;
    resto[..hifen].trim().parse().ok()
}

/* ------------------------------------------------------------------ */
/* Formatação de números para a tela                                  */
/* ------------------------------------------------------------------ */

/// Bytes em texto curto, com vírgula decimal — a tela é em português.
///
/// AQUI E NÃO NO LAÇO DO QUADRO: `format!` aloca, e alocar no laço do quadro é
/// a única coisa que este programa não faz.
pub fn tamanho(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let (valor, unidade) = if b < KB * KB {
        (b / KB, "KB")
    } else if b < KB * KB * KB {
        (b / (KB * KB), "MB")
    } else {
        (b / (KB * KB * KB), "GB")
    };
    format!("{:.1} {unidade}", valor).replace('.', ",")
}

/// "faltam 51 min". Vazio quando não dá para saber — e não dá para saber é o
/// caso comum no começo, quando a velocidade ainda não estabilizou.
pub fn falta_texto(restante: u64, bytes_por_s: u64) -> String {
    if bytes_por_s == 0 || restante == 0 {
        return String::new();
    }
    let s = restante / bytes_por_s;
    if s < 90 {
        format!("faltam {s} s")
    } else if s < 90 * 60 {
        format!("faltam {} min", s / 60)
    } else {
        format!("faltam {} h", s / 3600)
    }
}

/* ------------------------------------------------------------------ */
/* Testes                                                             */
/* ------------------------------------------------------------------ */

#[cfg(test)]
mod tests {
    use super::*;

    fn raiz() -> PathBuf {
        PathBuf::from("D:\\Jogos\\Vitrine")
    }

    /// `n` tarefas PRONTAS PARA BAIXAR — com arquivo e num degrau que baixa.
    ///
    /// O arquivo não é enfeite do teste: sem ele, `pode_comecar` é falso e o
    /// escalonador nem olha para a tarefa. Ver `quem_espera_um_aperto_nao_tranca_a_fila`.
    fn fila_com(n: usize) -> Queue {
        let mut q = Queue::nova();
        for i in 0..n {
            let id = q.enfileirar(
                &format!("Jogo {i}"),
                &format!("https://exemplo/{i}.zip"),
                &raiz(),
                false,
                100,
            );
            q.get_mut(id).unwrap().slots.push(Slot {
                nome: format!("{i}.zip"),
                bytes: 1_000,
                pronto: false,
                validador: String::new(),
            });
            q.get_mut(id).unwrap().total = 1_000;
        }
        q
    }

    /* ---------------- retomada ---------------- */

    /// Retomar do tamanho CRU, e não do último ponto confirmado.
    ///
    /// Depois de uma queda de energia — e esta máquina cai — a cauda pode não
    /// estar no prato: o arquivo fica do tamanho certo com um buraco no meio,
    /// e isso só falha horas depois, na hora de abrir o jogo.
    #[test]
    fn retoma_do_ultimo_ponto_sincronizado() {
        let bruto = 100 * 1024 * 1024 + 3;
        assert_eq!(corte_sincronizado(bruto), 96 * 1024 * 1024);
        // Múltiplo exato não perde nada.
        assert_eq!(corte_sincronizado(96 * 1024 * 1024), 96 * 1024 * 1024);
        assert_eq!(corte_sincronizado(0), 0);
    }

    /// Escrever um buraco de zeros no meio do arquivo. Passa em QUALQUER
    /// conferência de tamanho, e é por isso que precisa ser pego aqui.
    #[test]
    fn corpo_a_frente_do_parcial_e_recusado() {
        let esperado = Esperado {
            bytes: 1000,
            validador: String::new(),
        };
        let r = resume_action(
            100,
            &esperado,
            206,
            Some("bytes 200-999/1000"),
            Some(800),
            None,
            None,
        );
        assert!(matches!(r, Retomada::Recusar(_)), "{r:?}");
    }

    /// Truncar o que já estava certo.
    #[test]
    fn corpo_mais_curto_que_o_parcial_e_recusado() {
        let esperado = Esperado {
            bytes: 1000,
            validador: String::new(),
        };
        let r = resume_action(
            500,
            &esperado,
            206,
            Some("bytes 300-999/1000"),
            Some(700),
            None,
            None,
        );
        assert!(matches!(r, Retomada::Recusar(_)), "{r:?}");
    }

    /// Anexar um corpo completo a um parcial: o arquivo fica maior, a
    /// conferência de tamanho não reprova, e o jogo não abre.
    #[test]
    fn duzentos_sobre_parcial_recomeca_e_nao_anexa() {
        let esperado = Esperado {
            bytes: 1000,
            validador: String::new(),
        };
        let r = resume_action(400, &esperado, 200, None, Some(1000), None, None);
        assert_eq!(r, Retomada::ComecarDoZero);
        // Sem nada no disco, o 200 é o caminho normal.
        let r = resume_action(0, &esperado, 200, None, Some(1000), None, None);
        assert_eq!(r, Retomada::Continuar { de: 0 });
    }

    /// A FALHA QUE A ASSINATURA SEM `esperado` NÃO CONSEGUE PEGAR.
    ///
    /// O link do Real-Debrid é redesbloqueado a cada uso, então o outro lado
    /// pode ter mudado entre uma tentativa e a seguinte. Mesmo deslocamento,
    /// arquivo diferente: o resultado é um arquivo do tamanho certo com dois
    /// miolos diferentes.
    #[test]
    fn mesmo_offset_arquivo_diferente_e_recusado() {
        let esperado = Esperado {
            bytes: 1000,
            validador: String::from("W/\"abc\""),
        };
        // Mesmo offset, total diferente.
        let r = resume_action(
            400,
            &esperado,
            206,
            Some("bytes 400-1499/1500"),
            Some(1100),
            None,
            None,
        );
        assert!(matches!(r, Retomada::Mudou(_)), "{r:?}");

        // Mesmo offset, mesmo total, validador diferente.
        let r = resume_action(
            400,
            &esperado,
            206,
            Some("bytes 400-999/1000"),
            Some(600),
            None,
            Some("W/\"xyz\""),
        );
        assert!(matches!(r, Retomada::Mudou(_)), "{r:?}");

        // Tudo igual: continua.
        let r = resume_action(
            400,
            &esperado,
            206,
            Some("bytes 400-999/1000"),
            Some(600),
            None,
            Some("W/\"abc\""),
        );
        assert_eq!(r, Retomada::Continuar { de: 400 });
    }

    /// O deslocamento deixar de ser em bytes do arquivo.
    #[test]
    fn corpo_codificado_e_recusado() {
        let esperado = Esperado {
            bytes: 1000,
            validador: String::new(),
        };
        let r = resume_action(
            400,
            &esperado,
            206,
            Some("bytes 400-999/1000"),
            Some(600),
            Some("gzip"),
            None,
        );
        assert!(matches!(r, Retomada::Recusar(_)), "{r:?}");
        // `identity` explícito é aceitável — é o que a gente pede.
        let r = resume_action(
            400,
            &esperado,
            206,
            Some("bytes 400-999/1000"),
            Some(600),
            Some("identity"),
            None,
        );
        assert_eq!(r, Retomada::Continuar { de: 400 });
    }

    /// 416 sobre arquivo completo é sucesso, não falha.
    #[test]
    fn quatrocentos_e_dezesseis_sobre_completo_aceita() {
        let esperado = Esperado {
            bytes: 1000,
            validador: String::new(),
        };
        assert_eq!(
            resume_action(1000, &esperado, 416, None, None, None, None),
            Retomada::Continuar { de: 1000 }
        );
        assert_eq!(
            resume_action(300, &esperado, 416, None, None, None, None),
            Retomada::ComecarDoZero
        );
    }

    /// O 416 do download direto, que não sabe o tamanho: o `Content-Range: bytes */N`
    /// diz. Completo, só falta o nome; maior que o arquivo, do zero (e nunca o corpo do
    /// 416 no lugar do jogo).
    #[test]
    fn quatrocentos_e_dezesseis_sem_tamanho_esperado() {
        let nada = Esperado::default();
        let oito = 8 * 1024 * 1024;
        assert_eq!(
            resume_action(oito, &nada, 416, Some(&format!("bytes */{oito}")), Some(120), None, None),
            Retomada::Continuar { de: oito }
        );
        assert_eq!(resume_action(oito, &nada, 416, Some("bytes */100"), Some(120), None, None), Retomada::ComecarDoZero);
        assert_eq!(resume_action(oito, &nada, 416, None, Some(120), None, None), Retomada::ComecarDoZero);
        assert_eq!(resume_action(0, &nada, 416, Some("bytes */0"), None, None, None), Retomada::ComecarDoZero);
        // O total da resposta: do `Content-Range`, ou do `Content-Length` só no 200.
        assert_eq!(total_da_resposta(206, Some("bytes 10-99/100"), Some(90)), Some(100));
        assert_eq!(total_da_resposta(200, None, Some(100)), Some(100));
        assert_eq!(total_da_resposta(206, None, Some(90)), None);
        assert_eq!(total_da_resposta(416, Some("bytes */100"), Some(30)), Some(100));
    }

    /* ---------------- escalonador ---------------- */

    /// Um escalonador que puxa enquanto houver fila. Invisível num link
    /// rápido; num lento vira três barras andando e nenhuma terminando.
    #[test]
    fn uma_transferencia_por_vez() {
        let mut q = fila_com(3);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        assert!(q.tomar_a_vaga(ids[0]));
        assert!(!q.tomar_a_vaga(ids[1]), "a segunda nao pode entrar");
        assert!(!q.tomar_a_vaga(ids[2]));
        assert_eq!(q.transferindo(), 1);
    }

    /// Contar `Preparando` no teto joga fora a única vantagem real sobre a
    /// referência: preparar quatro torrents no Real-Debrid enquanto um desce.
    #[test]
    fn preparacao_nao_ocupa_a_vaga() {
        let mut q = fila_com(4);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        assert!(q.tomar_a_vaga(ids[0]));
        for id in &ids[1..] {
            q.set_state(
                *id,
                State::Preparando {
                    desde: 100,
                    ultimo_poll: 100,
                    progresso_la: 0,
                },
            );
        }
        assert_eq!(q.transferindo(), 1, "so uma ocupa a vaga");
        assert!(q.should_tick(), "preparando merece relogio");
    }

    /// Liberar sem puxar. A fila trava para sempre atrás de um trabalho que já
    /// não existe, em silêncio — e é o defeito mais caro deste subsistema.
    #[test]
    fn ceder_a_vaga_sempre_puxa_o_proximo() {
        for terminal in [
            State::Pronta,
            State::Pausada,
            State::Falhou { why: Why::Rede },
            State::Entregue,
        ] {
            let mut q = fila_com(2);
            let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
            assert!(q.tomar_a_vaga(ids[0]));
            let proximo = q.ceder_a_vaga(ids[0], terminal.clone(), 200);
            assert_eq!(proximo, Some(ids[1]), "estado {terminal:?}");
        }
        // Cancelar (remover) também tem que liberar a vaga.
        let mut q = fila_com(2);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        assert!(q.tomar_a_vaga(ids[0]));
        assert!(q.remover(ids[0]));
        assert_eq!(q.proxima(), Some(ids[1]));
    }

    /// O segundo caminho que alguém acrescenta daqui a seis meses e esquece de
    /// checar o teto. Na referência isso é um defeito registrado.
    #[test]
    fn executor_recusa_sem_vaga() {
        let mut q = fila_com(2);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        assert!(q.tomar_a_vaga(ids[0]));
        assert!(!q.tomar_a_vaga(ids[0]), "nem o mesmo duas vezes");
        assert!(!q.tomar_a_vaga(ids[1]));
    }

    /// Uma tarefa parada segurando a vaga do Real-Debrid.
    ///
    /// ESCREVÍVEL SEM ESPERAR TRINTA MINUTOS porque o tempo entra por
    /// parâmetro — que é a razão de este módulo não ter relógio próprio.
    #[test]
    fn travada_devolve_a_vaga_e_a_proxima_comeca() {
        let mut q = fila_com(2);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        q.set_state(
            ids[0],
            State::Preparando {
                desde: 1_000,
                ultimo_poll: 1_000,
                progresso_la: 4,
            },
        );
        // Um segundo antes do prazo: nada muda.
        q.tique(1_000 + PARADO_RD_S - 1, 0);
        assert!(matches!(
            q.get(ids[0]).unwrap().state,
            State::Preparando { .. }
        ));
        // No prazo: trava e o próximo pode começar.
        q.tique(1_000 + PARADO_RD_S, 0);
        assert!(matches!(
            q.get(ids[0]).unwrap().state,
            State::Travada { .. }
        ));
        assert_eq!(q.proxima(), Some(ids[1]));
    }

    /// Sessenta segundos sem um byte com a barra mostrando "18,4 MB/s" de uma
    /// transferência morta.
    #[test]
    fn sem_byte_por_um_minuto_vira_espera_de_rede() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        assert!(q.tomar_a_vaga(id));
        q.tique(1_000 + PARADO_S - 1, 1_000);
        assert_eq!(q.get(id).unwrap().state, State::Transferindo);
        q.tique(1_000 + PARADO_S, 1_000);
        assert!(matches!(
            q.get(id).unwrap().state,
            State::Esperando { why: Why::Rede, .. }
        ));
        assert_eq!(q.transferindo(), 0, "a vaga voltou");
    }

    /// Disco cheio virando `Falhou`: a tarefa sai da fila e nunca volta
    /// sozinha. Disco cheio é condição do mundo — às 3 h alguém apaga um filme.
    #[test]
    fn sem_espaco_espera_e_nao_falha() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        let ate = q.tentar_de_novo(id, Why::SemEspaco, 1_000).unwrap();
        assert_eq!(ate, 1_000 + ESPERAS_S[0]);
        assert!(matches!(
            q.get(id).unwrap().state,
            State::Esperando {
                why: Why::SemEspaco,
                ..
            }
        ));
        // O prazo vence e ela volta para a fila sozinha.
        q.tique(ate, 0);
        assert_eq!(q.get(id).unwrap().state, State::Fila);
        assert!(Why::SemEspaco.espera(), "isto espera, nao precisa de gente");
    }

    /// A bandeira global que para downloads que iam para outro disco.
    #[test]
    fn espaco_e_por_volume() {
        let mut q = Queue::nova();
        let cheio = q.enfileirar("No C", "https://a/1.zip", Path::new("C:\\V"), false, 1);
        let sobrando = q.enfileirar("No D", "https://a/2.zip", Path::new("D:\\V"), false, 1);
        q.get_mut(cheio).unwrap().total = 10 * 1024 * 1024 * 1024;
        q.get_mut(sobrando).unwrap().total = 10 * 1024 * 1024 * 1024;

        // O volume do primeiro está cheio; o do segundo não.
        assert!(!q.cabe(cheio, 1024 * 1024, 0), "nao cabe no C");
        assert!(
            q.cabe(sobrando, 40 * 1024 * 1024 * 1024, 0),
            "cabe no D — e a medicao do C nao pode impedir"
        );
    }

    /// Os dois lados do silêncio: fila congelada por um `0` literal, e vinte
    /// downloads por lixo lido como infinito.
    #[test]
    fn zero_simultaneos_cai_no_padrao() {
        for entrada in ["", "0", "-2", "2,5", "tudo", "  ", "abc"] {
            assert_eq!(slots_from(entrada), PADRAO_SIMULTANEOS, "entrada {entrada:?}");
        }
        assert_eq!(slots_from("1"), 1);
        assert_eq!(slots_from("2"), 2);
        // Não existe "tudo": nove vira o teto, não nove.
        assert_eq!(slots_from("9"), MAX_SIMULTANEOS);
    }

    /// Tratar só o primeiro: dois downloads somem sem erro e sem nada na tela.
    #[test]
    fn on_boot_devolve_todos_a_fila() {
        let mut q = fila_com(3);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        q.tomar_a_vaga(ids[0]);
        q.set_state(
            ids[1],
            State::Preparando {
                desde: 1,
                ultimo_poll: 1,
                progresso_la: 0,
            },
        );
        q.set_state(ids[2], State::Pausada);

        let mut jobs: Vec<Job> = q.jobs().to_vec();
        on_boot(&mut jobs);
        assert_eq!(jobs[0].state, State::Fila);
        assert_eq!(jobs[1].state, State::Fila, "o segundo tambem");
        assert_eq!(jobs[2].state, State::Pausada, "pausada e decisao de gente");
    }

    /// O índice persistido apontando o `.parcial` para o fluxo errado.
    ///
    /// Reordenar os arquivos e recarregar tem que mudar QUEM É o arquivo
    /// corrente, porque a ordem É a identidade.
    #[test]
    fn arquivo_corrente_e_derivado_e_nao_lido() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        {
            let job = q.get_mut(id).unwrap();
            job.slots = vec![
                Slot {
                    nome: "a.rar".into(),
                    bytes: 10,
                    pronto: true,
                    validador: String::new(),
                },
                Slot {
                    nome: "b.rar".into(),
                    bytes: 20,
                    pronto: false,
                    validador: String::new(),
                },
            ];
        }
        let texto = render_one(q.get(id).unwrap());
        let lido = parse(&texto).unwrap();
        assert_eq!(lido.atual(), Some(1));
        assert_eq!(lido.slots[lido.atual().unwrap()].nome, "b.rar");

        // Agora com a ordem invertida no arquivo: o corrente muda junto.
        let invertido = texto.replace(
            "arq=1|10|a.rar|\narq=0|20|b.rar|",
            "arq=0|20|b.rar|\narq=1|10|a.rar|",
        );
        let lido = parse(&invertido).unwrap();
        assert_eq!(lido.atual(), Some(0));
        assert_eq!(lido.slots[0].nome, "b.rar");
        assert_eq!(lido.feitos(), 10, "o pronto conta, esteja onde estiver");
    }

    /// Um `Err` que descarta o arquivo inteiro em vez de uma tarefa.
    #[test]
    fn tarefa_estragada_perde_uma_e_nao_a_fila() {
        // Linha sem `=`, chave desconhecida e `arq` capenga não podem derrubar.
        let texto = "versao=1\nid=00000000deadbeef\nuri=magnet:?xt=urn:btih:aa\n\
                     isto nao tem igual\nfulano=1\narq=lixo\ntotal=xyz\n";
        let job = parse(texto).expect("uma linha estragada nao derruba a tarefa");
        assert_eq!(job.id, 0xdead_beef);
        assert_eq!(job.total, 0, "total ilegivel cai em zero");

        // Sem identidade, aí sim é erro — e o chamador perde SÓ esta.
        assert!(parse("versao=1\ntitulo=Nada\n").is_err());
    }

    /// Dois escritores no mesmo `.parcial`, alcançável apertando `A` duas
    /// vezes na ficha.
    #[test]
    fn dois_pedidos_do_mesmo_uri_viram_um() {
        let mut q = Queue::nova();
        let a = q.enfileirar("Hades II", "https://x/h.zip", &raiz(), false, 1);
        let b = q.enfileirar("Hades II", "https://x/h.zip", &raiz(), false, 2);
        assert_eq!(a, b);
        assert_eq!(q.jobs().len(), 1);

        // E o mesmo torrent vindo de duas fontes, com trackers diferentes,
        // também é UM: sem canonizar, seriam dois escritores no mesmo arquivo.
        let mut q = Queue::nova();
        let a = q.enfileirar(
            "X",
            "magnet:?xt=urn:btih:AABBCCDDEEFF00112233445566778899AABBCCDD&tr=udp://um",
            &raiz(),
            true,
            1,
        );
        let b = q.enfileirar(
            "X",
            "magnet:?xt=urn:btih:aabbccddeeff00112233445566778899aabbccdd&tr=udp://outro",
            &raiz(),
            true,
            1,
        );
        assert_eq!(a, b, "maiuscula, minuscula e tracker nao mudam o torrent");
        assert_eq!(q.jobs().len(), 1);
    }

    /// O truncamento em 80 caracteres juntando duas tarefas na mesma pasta —
    /// a corrupção que o dedup por endereço jurava ter fechado.
    #[test]
    fn pastas_de_titulos_parecidos_nao_colidem() {
        let prefixo = "A".repeat(90);
        let (id_a, _) = identidade("https://x/a.zip");
        let (id_b, _) = identidade("https://x/b.zip");
        let a = folder_name(&format!("{prefixo} um"), id_a);
        let b = folder_name(&format!("{prefixo} dois"), id_b);
        assert_ne!(a, b, "o carimbo do id e o que separa: {a} vs {b}");
        assert!(a.len() <= 100);
    }

    /// Título de terceiro virando caminho para fora da pasta.
    #[test]
    fn folder_name_recusa_dois_pontos() {
        let nome = folder_name("Marvel's Spider-Man: Miles", 1);
        assert!(!nome.contains(':'), "{nome}");
        assert!(nome.starts_with("Marvel's Spider-Man- Miles"));

        let escapa = folder_name("..\\..\\Windows", 2);
        assert!(!escapa.contains('\\'), "{escapa}");
        assert!(!escapa.contains(".."), "{escapa}");

        // Ponto e espaço no fim: o Windows aceita criar e depois não acha.
        let ponto = folder_name("Jogo. ", 3);
        assert!(!ponto.trim_end_matches(|c: char| c != ']').ends_with(". ["));
    }

    /// Amostra e lixo consomem um link e uma chamada de desbloqueio cada um.
    #[test]
    fn arquivo_indesejado_fica_de_fora() {
        assert!(wanted_file("Hades/Hades.part1.rar"));
        assert!(wanted_file("jogo.iso"));
        assert!(!wanted_file("Hades/Sample/amostra.mkv"));
        assert!(!wanted_file("leia-me.nfo"));
        assert!(!wanted_file("Hades/sample.mkv"));
        assert!(!wanted_file("capa.jpg"));
    }

    /* ---------------- publicação ---------------- */

    /// "Publica só quando bytes mudam": pausar nunca chegaria à tela.
    #[test]
    fn digest_muda_com_o_estado_e_nao_so_com_os_bytes() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        let antes = q.digest_estrutural();
        q.set_state(id, State::Pausada);
        assert_ne!(antes, q.digest_estrutural());
    }

    /// Publicar duas vezes por segundo com a biblioteca na frente, acordando o
    /// laço para redesenhar um número que não mudou.
    #[test]
    fn digest_estrutural_ignora_bytes() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        q.tomar_a_vaga(id);
        let estrutural = q.digest_estrutural();
        let visivel_a = q.digest_visivel(&[(id, 1_000)]);
        let visivel_b = q.digest_visivel(&[(id, 2_000)]);
        assert_eq!(estrutural, q.digest_estrutural(), "bytes nao mexem aqui");
        assert_ne!(visivel_a, visivel_b, "mas mexem no visivel");
    }

    /// O relógio armado para sempre depois que a fila esvaziou.
    #[test]
    fn should_tick_e_falso_sem_trabalho() {
        assert!(
            !Queue::nova().should_tick(),
            "fila vazia nao merece relogio"
        );
        let mut q = fila_com(3);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();

        /* SÓ `Fila` NÃO ARMA RELÓGIO, e este é o caso que mais parece defeito
         * e não é: quem está na fila é escolhido pelo escalonador logo depois
         * de qualquer transição, sem temporizador. Uma tarefa que só pode ser
         * entregue ao sistema fica em `Fila` esperando a pessoa apertar, e um
         * relógio ali seria a noite inteira acordando à toa. */
        assert!(!q.should_tick(), "so fila e o escalonador, nao o relogio");
        // Mas ela CONTA no chip: quem olha vê três coisas acontecendo.
        assert_eq!(q.jobs().iter().filter(|j| j.state.ativa()).count(), 3);

        q.tomar_a_vaga(ids[0]);
        assert!(q.should_tick(), "transferindo merece relogio");
        q.set_state(ids[0], State::Pronta);
        q.set_state(ids[1], State::Pausada);
        q.set_state(ids[2], State::Falhou { why: Why::Rede });
        assert!(!q.should_tick(), "so pronta/pausada/falhou nao merece");
        q.set_state(ids[0], State::Entregue);
        assert!(!q.should_tick());
    }

    /// O CASO DIFÍCIL, E NÃO O FÁCIL: "tudo pausado" é o único estado de
    /// repouso que já não tem relógio. `Esperando` TEM relógio na thread de
    /// trabalho e mesmo assim não pode gastar um quadro — porque o resumo
    /// estrutural não muda enquanto ninguém sai da espera.
    #[test]
    fn esperando_sessenta_segundos_nao_publica() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        let ate = q.tentar_de_novo(id, Why::SemEspaco, 1_000).unwrap();
        let inicial = q.digest_estrutural();
        for agora in 1_001..ate {
            q.tique(agora, 0);
            assert_eq!(
                q.digest_estrutural(),
                inicial,
                "nada mudou em {agora}: nao ha o que publicar"
            );
        }
        q.tique(ate, 0);
        assert_ne!(q.digest_estrutural(), inicial, "sair da espera publica");
    }

    /// O `A` acertando a linha errada, e o índice fora da lista deixando `A` e
    /// `X` mudos. A seleção é por id justamente por isso.
    #[test]
    fn selecao_sobrevive_a_lista_encolher() {
        let mut q = fila_com(3);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        let escolhido = ids[2];
        q.remover(ids[0]);
        let ordem = q.ordem_da_tela();
        let posicao = ordem.iter().position(|id| *id == escolhido);
        assert_eq!(posicao, Some(1), "o dedo continua no mesmo trabalho");
        assert!(q.get(escolhido).is_some());
    }

    /// Uma tarefa que termina reordena a lista; com índice, o dedo mira uma
    /// coisa e o `A` acerta outra.
    #[test]
    fn ordem_da_tela_poe_as_ativas_na_frente() {
        let mut q = fila_com(3);
        let ids: Vec<u64> = q.jobs().iter().map(|j| j.id).collect();
        q.set_state(ids[2], State::Transferindo);
        q.set_state(ids[0], State::Pronta);
        let ordem = q.ordem_da_tela();
        assert_eq!(ordem[0], ids[2], "a ativa vem primeiro");
        assert_eq!(*ordem.last().unwrap(), ids[0], "a pronta vem por ultimo");
    }

    /* ---------------- degraus ---------------- */

    /// As hospedagens que aparecem nas fontes da biblioteca do Hydra, cada
    /// uma no caminho que de fato funciona. Gofile não é aceito pelo
    /// Real-Debrid (conferido em `/hosts/domains`): mandar para lá era falha
    /// garantida; agora vai direto para o navegador.
    #[test]
    fn rotas_das_hospedagens_das_fontes() {
        assert_eq!(route_of("magnet:?xt=urn:btih:aa"), Route::Torrent);
        assert_eq!(route_of("https://x.org/a.torrent?dl=1"), Route::Torrent);
        assert_eq!(route_of("https://1fichier.com/?abc"), Route::DebridOnly);
        assert_eq!(route_of("https://www.mediafire.com/file/x/a.rar"), Route::DebridOnly);
        assert_eq!(route_of("https://mega.nz/file/x"), Route::DebridOnly);
        assert_eq!(route_of("https://pixeldrain.com/u/AbC123"), Route::Native);
        assert_eq!(route_of("https://pixeldrain.com/l/AbC123"), Route::Unsupported);
        for page in [
            "https://gofile.io/d/x", "https://datanodes.to/x", "https://vikingfile.com/f/x",
            "https://www.rootz.so/d/x", "https://buzzheavier.com/x", "https://qiwi.gg/file/x",
            "https://akirabox.com/x", "https://paste.fitgirl-repacks.site/?x", "ftp://a/b",
        ] {
            assert_eq!(route_of(page), Route::Unsupported, "{page}");
        }
        assert_eq!(route_of("https://archive.org/download/x/a.zip"), Route::Direct);
        assert_eq!(
            resolve_native("https://pixeldrain.com/u/AbC123").as_deref(),
            Some("https://pixeldrain.com/api/file/AbC123?download")
        );
        assert_eq!(resolve_native("https://pixeldrain.com/u/../x"), None);
        assert_eq!(degraus_de("https://gofile.io/d/x", true), vec![Degrau::Entregar]);
        assert_eq!(degraus_de("https://pixeldrain.com/u/AbC123", false), vec![Degrau::Direto, Degrau::Entregar]);
        assert_eq!(Why::de_tag(&Why::Pagina.tag()), Some(Why::Pagina));
        assert!(!Why::Pagina.espera(), "página não volta sozinha: cai de degrau");
    }

    /// Um magnético não tem caminho direto: baixar `magnet:` por HTTP é um
    /// erro garantido, e tentar seria gastar um degrau à toa.
    #[test]
    fn magnetico_nao_ganha_degrau_direto() {
        let d = degraus_de("magnet:?xt=urn:btih:aa", true);
        assert_eq!(d, vec![Degrau::Debrid, Degrau::Torrent, Degrau::Entregar]);
        // Sem conta paga, o motor local baixa dentro da Vitrine.
        let d = degraus_de("magnet:?xt=urn:btih:aa", false);
        assert_eq!(d, vec![Degrau::Torrent, Degrau::Entregar]);
        // HTTP comum tenta direto primeiro: é de graça e não gasta a conta.
        let d = degraus_de("https://algum/jogo.zip", true);
        assert_eq!(d, vec![Degrau::Direto, Degrau::Debrid, Degrau::Entregar]);
        /* Hospedagem que exige conta NÃO ganha degrau direto: baixar 1fichier
         * direto devolve uma página de espera em HTML — status 200, tamanho
         * certo, nenhum byte do jogo dentro. */
        let d = degraus_de("https://1fichier.com/?abc", true);
        assert_eq!(d, vec![Degrau::Debrid, Degrau::Entregar]);
    }

    /// O menu de download escolhe o caminho: pelo Real-Debrid ele vem
    /// primeiro e os outros ficam de reserva; sem ele, a conta fica de fora.
    #[test]
    fn escolha_do_menu_ordena_os_degraus() {
        let http = "https://algum/jogo.zip";
        assert_eq!(degraus_por(http, true, true), vec![Degrau::Debrid, Degrau::Direto, Degrau::Entregar]);
        assert_eq!(degraus_por(http, true, false), vec![Degrau::Direto, Degrau::Entregar]);
        let magnet = "magnet:?xt=urn:btih:aa";
        assert_eq!(degraus_por(magnet, true, false), vec![Degrau::Torrent, Degrau::Entregar]);
        // Pedir o Real-Debrid sem conta não inventa degrau.
        assert_eq!(degraus_por(magnet, false, true), vec![Degrau::Torrent, Degrau::Entregar]);
        assert!(debrid_serve("https://1fichier.com/?abc"));
        assert!(!debrid_serve("https://gofile.io/d/x"));
    }

    /// A FILA TRAVANDO ATRÁS DE QUEM NUNCA VAI ANDAR SOZINHO.
    ///
    /// Uma tarefa no degrau `Entregar` espera um aperto — entregar ao sistema
    /// nunca é automático. Se o escalonador a escolhesse, ela ficaria à frente
    /// de todas as outras para sempre, e a fila pararia sem NADA na tela
    /// dizendo por quê. O mesmo vale para quem ainda não tem arquivo nenhum.
    #[test]
    fn quem_espera_um_aperto_nao_tranca_a_fila() {
        let mut q = Queue::nova();
        // Hospedagem sem acesso direto/RD exige ação explícita.
        let parada = q.enfileirar("Hospedagem", "https://1fichier.com/?abc", &raiz(), false, 1);
        // A segunda é HTTP comum e tem arquivo.
        let anda = q.enfileirar("Direto", "https://x/a.zip", &raiz(), false, 2);
        q.get_mut(anda).unwrap().slots.push(Slot {
            nome: "a.zip".into(),
            bytes: 10,
            pronto: false,
            validador: String::new(),
        });

        assert_eq!(q.get(parada).unwrap().degrau_atual(), Some(Degrau::Entregar));
        assert!(!q.get(parada).unwrap().pode_comecar());
        assert_eq!(
            q.proxima(),
            Some(anda),
            "a de tras comeca; a da frente espera um aperto"
        );

        // E sem arquivo nenhum ninguém sabe o que baixar — também não é
        // escolhida, mesmo estando na fila com um degrau que baixa.
        let sem = q.enfileirar("Sem arquivo", "https://x/b.zip", &raiz(), false, 3);
        assert!(!q.get(sem).unwrap().pode_comecar());
    }

    /// Falhar um degrau falhando a tarefa inteira: a pessoa perderia o caminho
    /// de entregar ao sistema, que era o que ela já tinha antes.
    #[test]
    fn cair_de_degrau_nao_falha_a_tarefa() {
        let mut q = Queue::nova();
        let id = q.enfileirar("X", "https://a/b.zip", &raiz(), true, 1);
        assert!(q.tomar_a_vaga(id));

        assert!(q.cair_de_degrau(id, Why::ServidorRecusou(404), 10));
        assert_eq!(q.get(id).unwrap().state, State::Fila);
        assert_eq!(q.get(id).unwrap().degrau_atual(), Some(Degrau::Debrid));
        assert_eq!(q.transferindo(), 0, "cair de degrau devolve a vaga");

        assert!(q.cair_de_degrau(id, Why::ContaRecusada, 20));
        assert_eq!(q.get(id).unwrap().degrau_atual(), Some(Degrau::Entregar));

        // Acabaram os caminhos: aí sim falha, com os motivos guardados.
        assert!(!q.cair_de_degrau(id, Why::SemCaminho, 30));
        assert_eq!(
            q.get(id).unwrap().state,
            State::Falhou {
                why: Why::SemCaminho
            }
        );
        assert_eq!(q.get(id).unwrap().caiu.len(), 3, "os motivos ficam");
    }

    /// Um programa que tenta para sempre é um programa que nunca dorme.
    #[test]
    fn a_quinta_tentativa_cai_de_degrau() {
        let mut q = Queue::nova();
        let id = q.enfileirar("X", "https://a/b.zip", &raiz(), true, 1);
        for (n, espera) in ESPERAS_S.iter().enumerate() {
            let ate = q.tentar_de_novo(id, Why::Rede, 1_000).unwrap();
            assert_eq!(ate, 1_000 + espera, "tentativa {n}");
            q.set_state(id, State::Fila);
        }
        assert_eq!(q.get(id).unwrap().tentativas, 4);
        assert_eq!(q.tentar_de_novo(id, Why::Rede, 1_000), None);
        assert_eq!(
            q.get(id).unwrap().degrau_atual(),
            Some(Degrau::Debrid),
            "esgotou as tentativas: cai de degrau em vez de insistir"
        );
    }

    /// A internet caiu à noite: sem outro caminho que baixe, a tarefa espera ela voltar em
    /// vez de virar "não baixa por aqui". Com o Real-Debrid, espera bem mais que o direto.
    #[test]
    fn queda_de_rede_nao_esgota_o_ultimo_caminho() {
        let mut q = Queue::nova();
        let so_direto = q.enfileirar("X", "https://a/b.zip", &raiz(), false, 1);
        for n in 0..50 {
            let ate = q.tentar_de_novo(so_direto, Why::Rede, 1_000).expect("continua tentando");
            assert!(ate <= 1_000 + ESPERAS_S[3], "tentativa {n}");
            q.set_state(so_direto, State::Fila);
        }
        assert_eq!(q.get(so_direto).unwrap().degrau_atual(), Some(Degrau::Direto));
        let magnet = q.enfileirar("Y", "magnet:?xt=urn:btih:aa", &raiz(), true, 1);
        assert_eq!(q.get(magnet).unwrap().degrau_atual(), Some(Degrau::Debrid));
        for _ in 0..TENTATIVAS_SEM_REDE {
            assert!(q.tentar_de_novo(magnet, Why::Rede, 1).is_some());
        }
        assert!(q.tentar_de_novo(magnet, Why::Rede, 1).is_none());
        assert_eq!(q.get(magnet).unwrap().degrau_atual(), Some(Degrau::Torrent));
        // Disco cheio nunca troca de caminho: o disco é o mesmo.
        let cheio = q.enfileirar("Z", "https://a/c.zip", &raiz(), true, 1);
        for _ in 0..20 {
            assert!(q.tentar_de_novo(cheio, Why::SemEspaco, 1).is_some());
        }
        assert_eq!(q.get(cheio).unwrap().degrau_atual(), Some(Degrau::Direto));
    }

    /// O slot do direto sobrando deixava o Real-Debrid de reserva sem nunca ser pedido.
    #[test]
    fn trocar_de_caminho_esquece_os_arquivos_do_outro() {
        let mut q = Queue::nova();
        let id = q.enfileirar("X", "https://a/b.zip", &raiz(), true, 1);
        {
            let job = q.get_mut(id).unwrap();
            job.slots = vec![Slot { nome: "b.zip".into(), bytes: 10, ..Slot::default() }];
            job.total = 10;
        }
        assert!(q.cair_de_degrau(id, Why::Pagina, 1));
        let job = q.get(id).unwrap();
        assert_eq!(job.degrau_atual(), Some(Degrau::Debrid));
        assert!(job.slots.is_empty() && job.total == 0);
    }

    /// Baixar de novo o que travou, ou o que só sobrou entregar, recomeça do primeiro caminho.
    #[test]
    fn pedir_de_novo_recomeca_o_que_parou() {
        let mut q = Queue::nova();
        let uri = "magnet:?xt=urn:btih:aa";
        let id = q.enfileirar("X", uri, &raiz(), true, 1);
        q.set_state(id, State::Travada { why: Why::ServidorRecusou(0) });
        q.enfileirar("X", uri, &raiz(), true, 2);
        assert_eq!(q.get(id).unwrap().state, State::Fila);
        q.cair_de_degrau(id, Why::Rede, 3);
        q.cair_de_degrau(id, Why::SemSeeders, 3);
        assert_eq!(q.get(id).unwrap().degrau_atual(), Some(Degrau::Entregar));
        // Na abertura seguinte ela tenta sozinha...
        let mut jobs = q.jobs().to_vec();
        jobs[0].tentativas = 4;
        on_boot(&mut jobs);
        assert_eq!((jobs[0].degrau, jobs[0].tentativas), (0, 0));
        // ...e na mesma, quando a pessoa pede.
        q.enfileirar("X", uri, &raiz(), false, 4);
        assert_eq!(q.get(id).unwrap().degrau_atual(), Some(Degrau::Torrent));
        // A que já anda não é mexida.
        q.tomar_a_vaga(id);
        q.enfileirar("X", uri, &raiz(), true, 5);
        assert_eq!(q.get(id).unwrap().state, State::Transferindo);
    }

    /// Jogo em pasta vem inteiro; release compactada, sem amostra nem `.nfo`.
    #[test]
    fn jogo_solto_vem_inteiro_do_debrid() {
        let solto = ["J/Jogo.exe", "J/steam_appid.txt", "J/Data/textura.png", "J/Samples/tiro.wav"];
        assert_eq!(escolher_arquivos(&solto), [true; 4]);
        let release = ["R/jogo.part1.rar", "R/jogo.part2.rar", "R/jogo.nfo", "R/Sample/a.mkv"];
        assert_eq!(escolher_arquivos(&release), [true, true, false, false]);
        let repack = ["F/setup.exe", "F/fg-01.bin", "F/capa.jpg"];
        assert_eq!(escolher_arquivos(&repack), [true, true, false]);
    }

    /* ---------------- persistência ---------------- */

    /// A URL desbloqueada morre em 30 dias e dá acesso à conta paga.
    #[test]
    fn o_link_desbloqueado_nunca_e_persistido() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        {
            let job = q.get_mut(id).unwrap();
            job.debrid_id = "ABCDEF12345".into();
            job.slots.push(Slot {
                nome: "Hades.rar".into(),
                bytes: 100,
                pronto: false,
                validador: "W/\"abc\"".into(),
            });
        }
        let texto = render_one(q.get(id).unwrap());
        assert!(
            !texto.contains("real-debrid.com"),
            "nenhuma URL desbloqueada no disco:\n{texto}"
        );
        assert!(!texto.contains("download="));
        // O id do torrent é dica e pode ficar; ele não dá acesso a nada.
        assert!(texto.contains("debrid_id=ABCDEF12345"));
    }

    /// Um estado que só existe com o processo vivo não sobrevive a ele: gravar
    /// `Transferindo` faria a abertura acreditar numa transferência que não
    /// existe mais.
    #[test]
    fn transferindo_nao_e_gravado_como_transferindo() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        q.tomar_a_vaga(id);
        let texto = render_one(q.get(id).unwrap());
        assert!(texto.contains("estado=fila"), "{texto}");
        assert_eq!(parse(&texto).unwrap().state, State::Fila);
    }

    /// A frase da falha é reconstruída; a CLASSE sobrevive. Sem isso, ou "sem
    /// rede há três horas" parece fresco, ou "sem seeders" some ao fechar.
    #[test]
    fn a_classe_da_falha_sobrevive_e_a_frase_e_refeita() {
        let mut q = fila_com(1);
        let id = q.jobs()[0].id;
        q.set_state(
            id,
            State::Falhou {
                why: Why::SemSeeders,
            },
        );
        let texto = render_one(q.get(id).unwrap());
        assert!(
            !texto.contains("ninguém tem isso"),
            "a frase nao vai para o disco"
        );
        let lido = parse(&texto).unwrap();
        assert_eq!(
            lido.state,
            State::Falhou {
                why: Why::SemSeeders
            }
        );
        assert_eq!(Why::SemSeeders.frase(), "ninguém tem isso para te dar");
    }

    /// A volta completa tem que preservar tudo o que a fila precisa para
    /// continuar de onde parou.
    #[test]
    fn a_volta_pelo_disco_preserva_a_tarefa() {
        let mut q = Queue::nova();
        let id = q.enfileirar(
            "Hades II",
            "magnet:?xt=urn:btih:a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
            &raiz(),
            true,
            1_757_186_400,
        );
        {
            let job = q.get_mut(id).unwrap();
            job.total = 61 * 1024 * 1024 * 1024;
            job.degrau = 0;
            job.slots = vec![Slot {
                nome: "Hades.II.part1.rar".into(),
                bytes: 5_368_709_120,
                pronto: false,
                validador: "W/\"68689769-6a7c\"".into(),
            }];
        }
        let original = q.get(id).unwrap().clone();
        let lido = parse(&render_one(&original)).unwrap();
        assert_eq!(lido.id, original.id);
        assert_eq!(lido.uri, original.uri);
        assert_eq!(lido.pasta, original.pasta);
        assert_eq!(lido.degraus, original.degraus);
        assert_eq!(lido.slots, original.slots);
        assert_eq!(lido.total, original.total);
        assert_eq!(lido.criada, original.criada);
    }

    /// A tela de fila não pode virar um cemitério.
    #[test]
    fn prontas_antigas_saem_da_lista() {
        let mut q = Queue::nova();
        for i in 0..PRONTAS_GUARDADAS + 3 {
            let id = q.enfileirar(
                &format!("J{i}"),
                &format!("https://x/{i}.zip"),
                &raiz(),
                false,
                i as u64,
            );
            q.set_state(id, State::Pronta);
        }
        let saiu = q.podar_prontas(&[]);
        assert_eq!(saiu.len(), 3, "as tres mais velhas saem");
        assert_eq!(q.jobs().len(), PRONTAS_GUARDADAS);
    }

    /* ---------------- formatação ---------------- */

    #[test]
    fn tamanho_usa_virgula_decimal() {
        assert_eq!(tamanho(0), "0 B");
        assert_eq!(tamanho(1536), "1,5 KB");
        assert_eq!(tamanho(4 * 1024 * 1024 * 1024), "4,0 GB");
    }

    /// Mostrar "faltam 24 min" quando não se sabe é mentir. Vazio é honesto.
    #[test]
    fn falta_e_vazia_quando_nao_da_para_saber() {
        assert_eq!(falta_texto(1000, 0), "");
        assert_eq!(falta_texto(0, 1000), "");
        assert_eq!(falta_texto(120 * 1_000_000, 1_000_000), "faltam 2 min");
    }

    /// Base32 é a outra forma que aparece em fonte de catálogo; sem ela, o
    /// mesmo torrent entra duas vezes na fila.
    #[test]
    fn infohash_aceita_hex_e_base32() {
        let hex = "aabbccddeeff00112233445566778899aabbccdd";
        assert_eq!(
            infohash_de_magnet(&format!("magnet:?xt=urn:btih:{hex}")),
            Some(hex.to_string())
        );
        assert_eq!(
            infohash_de_magnet("magnet:?xt=urn:btih:VK54ZXPO74ABCIRTIRKWM54ITGVLXTO5")
                .map(|h| h.len()),
            Some(40)
        );
        assert_eq!(infohash_de_magnet("https://x/a.zip"), None);
        assert_eq!(infohash_de_magnet("magnet:?xt=urn:btih:curto"), None);
    }
    #[test]
    fn legacy_magnet_queue_gains_native_transport_without_restarting_finished_jobs(){
        let mut q=Queue::nova();let uri="magnet:?xt=urn:btih:0123456789012345678901234567890123456789&tr=https%3A%2F%2Ftracker.invalid";
        let id=q.enfileirar("fixture",uri,Path::new("C:/fixture"),false,0);
        let job=q.get_mut(id).unwrap();job.uri="btih:0123456789012345678901234567890123456789".into();job.degraus=vec![Degrau::Entregar];job.state=State::Pausada;
        on_boot(&mut q.jobs);assert_eq!(q.get(id).unwrap().degrau_atual(),Some(Degrau::Torrent));assert_eq!(q.get(id).unwrap().state,State::Pausada);
        q.enfileirar("fixture",uri,Path::new("C:/fixture"),false,1);assert_eq!(q.get(id).unwrap().uri,uri);
        let job=q.get_mut(id).unwrap();job.state=State::Pronta;job.degraus=vec![Degrau::Entregar];on_boot(&mut q.jobs);assert_eq!(q.get(id).unwrap().state,State::Pronta);assert_eq!(q.get(id).unwrap().degraus,vec![Degrau::Entregar]);
    }

}
