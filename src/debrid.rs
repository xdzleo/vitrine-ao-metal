//! O cliente do Real-Debrid: um magnético entra, um endereço HTTP sai.
//!
//! O QUE ELE É: o serviço pago que baixa o torrent pela gente e devolve um
//! link HTTP comum, retomável por `Range`. Do lado do enxame a Vitrine é puro
//! consumo. O caminho alternativo de torrent local fica em `torrent.rs`.
//!
//! O QUE ESTE ARQUIVO EVITA, e cada item é um defeito medido na referência:
//!
//! 1. **Os dez estados de um torrent não são iguais entre si.** A referência
//!    devolve `null` para tudo que não é `downloaded`, e a tela diz "não está
//!    em cache" tanto para `downloading` (espere) quanto para `dead` (ninguém
//!    tem isso). Aqui `dead` vira `SemSeeders` com frase própria.
//! 2. **O erro é lido do CORPO, não do status HTTP.** O fio manda
//!    `{"error":"bad_token","error_code":8}` — medido — enquanto a tabela da
//!    documentação mostra "Bad token". Casar pela frase não casa, e mapear por
//!    status faz um 401 virar `"Request failed with status code 401"` na tela.
//! 3. **O `hash` é comparado em minúsculas dos dois lados, e a listagem é
//!    paginada.** Sem a caixa, toda retomada re-adiciona o torrent; sem a
//!    paginação, o mesmo defeito entra pela outra porta numa conta com
//!    histórico. Nenhum dos dois foi medido contra uma conta real: normalizar
//!    custa uma chamada de método e torna a pergunta irrelevante.
//! 4. **Todos os links viram arquivos.** `links[0]` só seria certo por
//!    acidente: um repack em `part1.rar`/`part2.rar` baixaria um terço e diria
//!    "pronto".
//! 5. **O 401 é falha DE CONTA, não de tarefa.** O cliente entra em estado
//!    `SemToken` e NENHUMA requisição nova sai até o token mudar. A
//!    documentação avisa que insistir deixa a conta "blocked for undefined
//!    amount of time".
//!
//! NUNCA REIMPLEMENTE `/torrents/instantAvailability`. Ele responde
//! `403 {"error":"disabled_endpoint","error_code":37}` e continua na
//! documentação DENTRO DE UM COMENTÁRIO HTML — quem for reescrever isto
//! olhando a doc vai encontrá-lo. Não existe mais pergunta barata "está em
//! cache?", e é por isso que `Preparando` é estado de primeira classe.
//!
//! O TOKEN NUNCA APARECE EM LUGAR NENHUM. Ele não entra em `Debug`, não entra
//! em mensagem de erro e não entra em nada que a tela mostre. Ver o `impl
//! std::fmt::Debug` escrito à mão logo abaixo do `Client`.

#![allow(dead_code)]

use std::time::Duration;

/// A raiz da API. Versão no caminho, como a documentação manda.
const BASE: &str = "https://api.real-debrid.com/rest/1.0";
/// A raiz do fluxo de autorização, que é OUTRA — não é `rest/1.0`.
const OAUTH: &str = "https://api.real-debrid.com/oauth/v2";

/// O identificador público que aplicativos de código aberto usam.
///
/// A documentação diz textualmente que ele pode ter limites mais apertados que
/// os do serviço "due to poorly designed apps using it", e que vale para os
/// escopos `unrestrict, torrents, downloads, user` — que são exatamente os
/// quatro de que precisamos.
///
/// NÃO FOI VERIFICADO NESTA MÁQUINA. Se ele não valer, a tela cai na mensagem
/// do Real-Debrid e os outros dois caminhos de entrada (colar e digitar)
/// continuam existindo — que é por que ele não é o único.
pub const CLIENT_ID_ABERTO: &str = "X245A4XAIBGVM";

/// Espaçamento mínimo entre DUAS requisições quaisquer ao Real-Debrid.
///
/// A documentação diz 250 por minuto = 4,16/s = 240 ms, e diz que "all refused
/// requests will return HTTP 429 and WILL COUNT in the limit". Uso 250 ms pela
/// margem: estourar não me dá um 429 que passa, me dá um 429 que ALIMENTA o
/// castigo, e a doc avisa que insistir deixa a conta "blocked for undefined
/// amount of time".
///
/// NÃO EXISTE CABEÇALHO DE ORÇAMENTO RESTANTE — medido: a resposta traz
/// `X-Served-By` e nada de `X-RateLimit-*` nem `Retry-After`. Não dá para
/// perguntar quanto sobrou, só espaçar.
const ESPACO_MS: u64 = 250;

/// Quanto tempo esperar uma resposta da API.
///
/// A referência não tem prazo NENHUM em nenhuma das seis chamadas dela, e o
/// resultado é uma tela que fica "preparando" para sempre quando a rede some
/// no meio. Trinta segundos é generoso para uma resposta de JSON pequeno.
const PRAZO_S: u64 = 30;

/* ------------------------------------------------------------------ */
/* Erros                                                              */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Erro {
    /// Não chegou a haver resposta: DNS, TLS, soquete.
    Rede(String),
    /// Houve resposta, e ela foi não.
    Recusado { http: u16, code: i32, msg: String },
    /// Sem token, ou o token não vale mais. FALHA DE CONTA.
    SemToken,
    /// A conta existe e não é paga. `addMagnet` e `selectFiles` são premium.
    NaoPremium,
    /// Conta trancada ou permissão negada. FALHA DE CONTA.
    Bloqueada,
    /// Bateu no ritmo. Espere; NÃO insista.
    Devagar,
    /// A conta já tem torrents demais em andamento do lado deles.
    Cheia,
    /// O torrent não existe mais do lado deles. Não é falha: refaça o
    /// `addMagnet`, porque o `id` guardado é dica e não verdade.
    NaoAchei,
}

impl Erro {
    /// Isto passa sozinho?
    ///
    /// O SERVIDOR DELES FORA DO AR TAMBÉM PASSA: um 502 no meio da noite contava como "não", e
    /// a tarefa largava o Real-Debrid na primeira vez. Dos códigos, os que falam de agora
    /// (erro interno, serviço ou hospedagem fora, limite do dia), e não do arquivo.
    pub fn transitorio(&self) -> bool {
        match self {
            Erro::Rede(_) | Erro::Devagar | Erro::Cheia | Erro::NaoAchei => true,
            Erro::Recusado { http, code: 0, .. } => *http >= 500,
            Erro::Recusado { code, .. } => matches!(code, -1 | 6 | 17 | 18 | 19 | 23 | 25 | 36),
            _ => false,
        }
    }

    /// Isto é problema da CONTA e não desta tarefa?
    ///
    /// A distinção não é acadêmica: falha de conta derruba TODAS as tarefas do
    /// degrau do Real-Debrid de uma vez e cala o cliente, em vez de fazer cada
    /// tarefa descobrir sozinha — que é como um laço de retentativa faz a
    /// conta ser bloqueada por tempo indefinido.
    pub fn de_conta(&self) -> bool {
        matches!(
            self,
            Erro::SemToken | Erro::NaoPremium | Erro::Bloqueada
        )
    }

    pub fn frase(&self) -> String {
        match self {
            Erro::Rede(_) => "não consegui falar com o Real-Debrid".into(),
            Erro::Recusado { msg, .. } if !msg.is_empty() => {
                format!("o Real-Debrid recusou: {msg}")
            }
            Erro::Recusado { http, .. } => format!("o Real-Debrid recusou ({http})"),
            Erro::SemToken => "sua conta do Real-Debrid precisa entrar de novo".into(),
            Erro::NaoPremium => "esta conta do Real-Debrid não é premium".into(),
            Erro::Bloqueada => "sua conta do Real-Debrid está trancada".into(),
            Erro::Devagar => "muitos pedidos ao Real-Debrid; esperando".into(),
            Erro::Cheia => "sua conta do Real-Debrid está cheia".into(),
            Erro::NaoAchei => "o Real-Debrid não tem mais esse torrent".into(),
        }
    }
}

/// Interpreta uma recusa a partir do CORPO, e só usa o status como desempate.
///
/// A tabela numérica é a autoridade porque a documentação diz textualmente
/// que "the error message is meant to be human-readable, while the numeric
/// codes should be used by your application".
pub fn parse_error(http: u16, body: &[u8]) -> Erro {
    let valor: serde_json::Value = serde_json::from_slice(body).unwrap_or(serde_json::Value::Null);
    let code = valor
        .get("error_code")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0) as i32;
    let msg = valor
        .get("error")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();

    match code {
        // 8 bad_token. Medido no fio: o campo `error` vem em caixa baixa com
        // sublinhado, e não como a frase "Bad token" da tabela.
        8 => return Erro::SemToken,
        9 | 14 => return Erro::Bloqueada,
        // 5 slow_down e 34 too many requests. NÃO SE SABE qual dos dois o 429
        // do ritmo global traz — nenhuma fonte mediu isso —, então os dois
        // levam ao mesmo lugar e o status 429 também.
        5 | 34 => return Erro::Devagar,
        7 => return Erro::NaoAchei,
        21 => return Erro::Cheia,
        20 => return Erro::NaoPremium,
        _ => {}
    }

    match http {
        401 => Erro::SemToken,
        // A doc escreve a razão do 403 como "account locked, NOT PREMIUM" em
        // exatamente três lugares — `addMagnet`, `addTorrent` e `selectFiles`
        // — e só "account locked" no resto. Não dá para separar os dois pelo
        // corpo sem uma conta free para medir, e chamar de "não premium" é o
        // palpite útil: é o que manda a pessoa conferir a assinatura.
        /* ...MAS SÓ QUANDO O CORPO NÃO DISSE NADA. Um arquivo bloqueado (35, `infringing_file`)
         * vem com número próprio, e lido como "conta não é premium" tirava do Real-Debrid
         * TODAS as tarefas da fila por causa de uma. */
        403 if code == 0 => Erro::NaoPremium,
        404 => Erro::NaoAchei,
        429 => Erro::Devagar,
        _ => Erro::Recusado { http, code, msg },
    }
}

/* ------------------------------------------------------------------ */
/* Modelos                                                            */
/* ------------------------------------------------------------------ */

/// Os dez estados de um torrent do lado deles.
///
/// SÃO DEZ E NÃO DOIS. A distinção entre eles é a diferença entre esperar em
/// vão e escolher outra fonte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    MagnetConversion,
    MagnetError,
    WaitingFilesSelection,
    Queued,
    Downloading,
    Downloaded,
    Compressing,
    Uploading,
    Error,
    Virus,
    Dead,
    /// Um estado que não estava na lista. Tratado como "espere": inventar
    /// falha para um nome desconhecido seria desistir de um torrent que talvez
    /// esteja indo bem.
    Desconhecido,
}

impl Status {
    pub fn de_texto(texto: &str) -> Self {
        match texto {
            "magnet_conversion" => Status::MagnetConversion,
            "magnet_error" => Status::MagnetError,
            "waiting_files_selection" => Status::WaitingFilesSelection,
            "queued" => Status::Queued,
            "downloading" => Status::Downloading,
            "downloaded" => Status::Downloaded,
            "compressing" => Status::Compressing,
            "uploading" => Status::Uploading,
            "error" => Status::Error,
            "virus" => Status::Virus,
            "dead" => Status::Dead,
            _ => Status::Desconhecido,
        }
    }

    /// Acabou mal e não adianta esperar.
    pub fn terminal_ruim(self) -> bool {
        matches!(
            self,
            Status::MagnetError | Status::Error | Status::Virus | Status::Dead
        )
    }

    /// A frase que a linha da fila mostra.
    pub fn frase(self) -> &'static str {
        match self {
            Status::MagnetConversion => "LENDO O MAGNÉTICO",
            Status::MagnetError => "O MAGNÉTICO NÃO PRESTA",
            Status::WaitingFilesSelection => "ESCOLHENDO OS ARQUIVOS",
            Status::Queued => "NA FILA DO REAL-DEBRID",
            Status::Downloading => "PREPARANDO NO REAL-DEBRID",
            Status::Downloaded => "PRONTO NO REAL-DEBRID",
            Status::Compressing => "EMPACOTANDO NO REAL-DEBRID",
            Status::Uploading => "GUARDANDO NO REAL-DEBRID",
            Status::Error => "O REAL-DEBRID FALHOU",
            Status::Virus => "RECUSADO: VIRUS",
            Status::Dead => "SEM SEEDERS",
            Status::Desconhecido => "PREPARANDO NO REAL-DEBRID",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileRow {
    pub id: u32,
    pub path: String,
    pub bytes: u64,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct Info {
    pub id: String,
    pub filename: String,
    /// Sempre em minúsculas, dos dois lados. Ver o item 3 do cabeçalho.
    pub hash: String,
    pub bytes: u64,
    pub progress: u8,
    pub status: Status,
    pub seeders: u32,
    pub arquivos: Vec<FileRow>,
    pub links: Vec<String>,
}

impl Default for Info {
    fn default() -> Self {
        Self {
            id: String::new(),
            filename: String::new(),
            hash: String::new(),
            bytes: 0,
            progress: 0,
            status: Status::Desconhecido,
            seeders: 0,
            arquivos: Vec::new(),
            links: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Unrestricted {
    pub filename: String,
    pub filesize: u64,
    /// O endereço HTTP final. NUNCA GRAVADO EM DISCO: ele morre em 30 dias
    /// "without any uptime guarantee" e dá acesso à conta paga.
    pub download: String,
    pub validador: String,
}

#[derive(Clone, Debug, Default)]
pub struct Conta {
    pub username: String,
    pub premium: bool,
    /// Segundos restantes de assinatura.
    pub segundos: u64,
}

/// Interpreta o corpo de `/torrents/info/{id}`.
///
/// PURA, sobre bytes, para ser testada com JSON gravado — sem conta, sem rede.
///
/// A documentação renderiza este esquema envolto em `[ ... ]`, como se
/// devolvesse um array; duas implementações independentes desserializam UM
/// objeto. Aqui aceitamos os dois: um array de um elemento é lido como o
/// elemento. Custa três linhas e fecha a dúvida que não dá para medir sem
/// conta.
pub fn parse_info(body: &[u8]) -> Result<Info, &'static str> {
    let bruto: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "a resposta não é um JSON")?;
    let valor = match &bruto {
        serde_json::Value::Array(itens) => itens.first().ok_or("lista vazia")?,
        outro => outro,
    };
    if !valor.is_object() {
        return Err("a resposta não é um objeto");
    }
    Ok(info_de_valor(valor))
}

/// Interpreta o corpo de `/torrents` — a listagem.
pub fn parse_lista(body: &[u8]) -> Result<Vec<Info>, &'static str> {
    let bruto: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "a resposta não é um JSON")?;
    let itens = bruto.as_array().ok_or("a listagem não é um array")?;
    Ok(itens.iter().map(info_de_valor).collect())
}

fn info_de_valor(valor: &serde_json::Value) -> Info {
    let texto = |chave: &str| {
        valor
            .get(chave)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let numero = |chave: &str| {
        valor
            .get(chave)
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0)
    };

    let arquivos = valor
        .get("files")
        .and_then(serde_json::Value::as_array)
        .map(|lista| {
            lista
                .iter()
                .map(|item| FileRow {
                    id: item.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32,
                    path: item
                        .get("path")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    bytes: item
                        .get("bytes")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0),
                    selected: item
                        .get("selected")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0)
                        == 1,
                })
                .collect()
        })
        .unwrap_or_default();

    let links = valor
        .get("links")
        .and_then(serde_json::Value::as_array)
        .map(|lista| {
            lista
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    Info {
        id: texto("id"),
        filename: texto("filename"),
        // MINÚSCULAS SEMPRE, DOS DOIS LADOS. Não se sabe em que caixa o
        // Real-Debrid devolve; normalizar torna a pergunta irrelevante.
        hash: texto("hash").to_ascii_lowercase(),
        bytes: if numero("bytes") > 0 {
            numero("bytes")
        } else {
            // `bytes` é "size of SELECTED files only" e só faz sentido depois
            // do `selectFiles`. Antes disso, o total é o `original_bytes`.
            numero("original_bytes")
        },
        progress: numero("progress").min(100) as u8,
        status: Status::de_texto(&texto("status")),
        seeders: numero("seeders") as u32,
        arquivos,
        links,
    }
}

pub fn parse_unrestrict(body: &[u8]) -> Result<Unrestricted, &'static str> {
    let valor: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "a resposta não é um JSON")?;
    let download = valor
        .get("download")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    if download.is_empty() {
        return Err("o Real-Debrid não devolveu endereço");
    }
    Ok(Unrestricted {
        filename: valor
            .get("filename")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        filesize: valor
            .get("filesize")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        download,
        validador: String::new(),
    })
}

pub fn parse_conta(body: &[u8]) -> Result<Conta, &'static str> {
    let valor: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "a resposta não é um JSON")?;
    let tipo = valor
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let segundos = valor
        .get("premium")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    Ok(Conta {
        username: valor
            .get("username")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        /* OS DOIS CRITÉRIOS JUNTOS. `type` diz o plano e `premium` diz quantos
         * segundos sobram; uma conta que expirou ontem ainda pode vir com
         * `type: "premium"` e zero segundo. Checar isto ANTES de gastar um
         * `addMagnet` troca um 403 ambíguo — que também pode ser conta
         * TRANCADA, coisa completamente diferente — por uma frase certa. */
        premium: tipo == "premium" && segundos > 0,
        segundos,
    })
}

/// `{"nb": int, "limit": int}` de `/torrents/activeCount`.
///
/// ESTE É O JEITO CERTO DE SABER O TETO, em vez de inventar um número. Uma
/// requisição barata trocando um 503 ambíguo por uma frase.
pub fn parse_active_count(body: &[u8]) -> (u32, u32) {
    let valor: serde_json::Value = serde_json::from_slice(body).unwrap_or(serde_json::Value::Null);
    let n = |chave: &str| {
        valor
            .get(chave)
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32
    };
    (n("nb"), n("limit"))
}

/* ------------------------------------------------------------------ */
/* Ritmo                                                              */
/* ------------------------------------------------------------------ */

/// O portão que espaça as requisições.
///
/// Não é um balde de fichas: é um espaçamento simples entre duas requisições
/// QUAISQUER. Um balde deixaria uma rajada passar e é justamente a rajada que
/// a documentação diz que alimenta o castigo.
struct Gate {
    ultima: std::sync::Mutex<Option<std::time::Instant>>,
}

impl Gate {
    fn novo() -> Self {
        Self {
            ultima: std::sync::Mutex::new(None),
        }
    }

    /// Quanto falta esperar antes da próxima requisição.
    ///
    /// Devolve a duração em vez de dormir para o dono decidir COMO esperar —
    /// e para o cálculo poder ser testado sem relógio de verdade.
    fn falta(&self) -> Duration {
        let guard = self
            .ultima
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *guard {
            Some(quando) => {
                let passou = quando.elapsed();
                let alvo = Duration::from_millis(ESPACO_MS);
                alvo.checked_sub(passou).unwrap_or(Duration::ZERO)
            }
            None => Duration::ZERO,
        }
    }

    fn marcar(&self) {
        let mut guard = self
            .ultima
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = Some(std::time::Instant::now());
    }
}

/* ------------------------------------------------------------------ */
/* O cliente                                                          */
/* ------------------------------------------------------------------ */

pub struct Client {
    /// A CREDENCIAL. Nunca sai daqui: não entra em `Debug`, não entra em erro,
    /// não entra em nada que a tela mostre.
    token: String,
    http: reqwest::Client,
    base: String,
    serial: tokio::sync::Mutex<()>,
    gate: Gate,
    /// Ligado ao primeiro 401. Enquanto estiver ligado, NENHUMA requisição sai.
    ///
    /// Sem esta trava, o laço de retentativa que existe para a rede vira um
    /// laço de autenticação — e a documentação diz que isso deixa a conta
    /// "blocked for undefined amount of time".
    calado: std::sync::atomic::AtomicBool,
}

/// O `Debug` é escrito à mão de propósito.
///
/// O derivado imprimiria o token na primeira vez que alguém pusesse um
/// `{:?}` num diagnóstico — e um token de API dá acesso à conta paga inteira.
impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("debrid::Client")
            .field("token", &"<omitido>")
            .field("calado", &self.calado.load(std::sync::atomic::Ordering::Relaxed))
            .finish()
    }
}

impl Client {
    pub fn new(token: String) -> Self {
        Self {
            token,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(PRAZO_S))
                .build()
                .unwrap_or_default(),
            base: BASE.into(),
            serial: tokio::sync::Mutex::new(()),
            gate: Gate::novo(),
            calado: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Um cliente que fala com outro endereço (um que não responde, por exemplo).
    #[cfg(test)]
    pub fn em(token: &str, base: &str) -> Self {
        Self { base: base.into(), ..Self::new(token.into()) }
    }

    pub fn tem_token(&self) -> bool {
        !self.token.trim().is_empty()
    }

    pub fn calado(&self) -> bool {
        self.calado.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Volta a falar. Só quem TROCA o token pode fazer isso.
    pub fn destravar(&self) {
        self.calado
            .store(false, std::sync::atomic::Ordering::Release);
    }

    /// Manda uma requisição, respeitando o portão de ritmo e a mudez.
    ///
    /// Devolve `(status, corpo)`; interpretar é de quem chamou.
    async fn cru(
        &self,
        metodo: reqwest::Method,
        url: String,
        forma: Option<Vec<(&str, String)>>,
    ) -> Result<(u16, Vec<u8>), Erro> {
        self.cru_body(metodo,url,forma,None).await
    }
    async fn cru_body(&self,metodo:reqwest::Method,url:String,forma:Option<Vec<(&str,String)>>,body:Option<Vec<u8>>)->Result<(u16,Vec<u8>),Erro>{
        let _serial = self.serial.lock().await;
        if !self.tem_token() {
            return Err(Erro::SemToken);
        }
        if self.calado() {
            return Err(Erro::SemToken);
        }

        // O portão é conferido de novo depois de dormir porque outra tarefa
        // pode ter passado enquanto a gente dormia — a espera é do relógio, a
        // exclusão é do `marcar`.
        loop {
            let falta = self.gate.falta();
            if falta.is_zero() {
                break;
            }
            tokio::time::sleep(falta).await;
        }
        self.gate.marcar();

        let mut pedido = self
            .http
            .request(metodo, url)
            .header("Authorization", format!("Bearer {}", self.token));
        if let Some(campos) = forma {
            /* `.form(...)` emite o `Content-Type` certo
             * (`application/x-www-form-urlencoded`) e codifica os valores. A
             * referência manda a string já montada, o que faz o axios NÃO
             * emitir `Content-Type` nenhum — funciona por tolerância do
             * servidor, e depender de tolerância é uma escolha, não um acaso
             * que se herda. */
            pedido = pedido.form(&campos);
        }

        if let Some(bytes)=body{pedido=pedido.header("Content-Type","application/x-bittorrent").body(bytes);}
        let mut resposta = pedido
            .send()
            .await
            .map_err(|erro| Erro::Rede(sem_segredo(&erro.to_string())))?;
        let status = resposta.status().as_u16();
        let mut corpo = Vec::new();
        while let Some(chunk) = resposta.chunk().await.map_err(|_| Erro::Rede("Resposta incompleta".into()))? {
            if corpo.len() + chunk.len() > 8 * 1024 * 1024 {
                return Err(Erro::Rede("Resposta excede o limite".into()));
            }
            corpo.extend_from_slice(&chunk);
        }

        if status == 401 {
            /* O 401 CALA O CLIENTE. Todas as tarefas do degrau do Real-Debrid
             * caem para o seguinte e nenhuma requisição nova sai até o token
             * mudar. É o único jeito de o programa não se auto-bloquear. */
            self.calado
                .store(true, std::sync::atomic::Ordering::Release);
            return Err(Erro::SemToken);
        }
        Ok((status, corpo))
    }

    async fn get(&self, caminho: &str) -> Result<Vec<u8>, Erro> {
        let (status, corpo) = self
            .cru(reqwest::Method::GET, format!("{}{caminho}", self.base), None)
            .await?;
        if (200..300).contains(&status) {
            Ok(corpo)
        } else {
            Err(parse_error(status, &corpo))
        }
    }

    /// `GET /user`.
    pub async fn user(&self) -> Result<Conta, Erro> {
        let corpo = self.get("/user").await?;
        parse_conta(&corpo).map_err(|msg| Erro::Recusado {
            http: 200,
            code: 0,
            msg: msg.to_string(),
        })
    }

    /// `GET /torrents/activeCount` — `(usados, teto)`.
    pub async fn active_count(&self) -> Result<(u32, u32), Erro> {
        let corpo = self.get("/torrents/activeCount").await?;
        Ok(parse_active_count(&corpo))
    }

    /// Procura um torrent já existente na conta pelo infohash.
    ///
    /// PAGINA ATÉ ACHAR OU ACABAR, e não é detalhe: sem isso, numa conta com
    /// histórico o hash não está na primeira página, toda retomada re-adiciona
    /// o torrent e come vaga de `activeCount` — o mesmo defeito que a
    /// comparação em minúsculas evita, entrando pela outra porta.
    pub async fn find_by_hash(&self, hash: &str) -> Result<Option<String>, Erro> {
        let alvo = hash.to_ascii_lowercase();
        // O teto de páginas existe para o laço ter fim mesmo se o servidor
        // devolver a mesma página para sempre. Vinte páginas de 100 são 2000
        // torrents — mais que qualquer conta razoável.
        for pagina in 1..=20u32 {
            let corpo = self
                .get(&format!("/torrents?limit=100&page={pagina}"))
                .await?;
            let lista = parse_lista(&corpo).unwrap_or_default();
            if lista.is_empty() {
                return Ok(None);
            }
            // O que morreu lá (sem seeders, erro) não serve: achá-lo de novo a cada pedido
            // fazia a tarefa falhar para sempre sem nunca tentar um torrent novo.
            if let Some(achado) = lista.iter().find(|info| info.hash == alvo && !info.status.terminal_ruim()) {
                return Ok(Some(achado.id.clone()));
            }
        }
        Ok(None)
    }

    /// `PUT /torrents/addTorrent`, with bounded external metadata.
    pub async fn add_torrent_url(&self,url:&str)->Result<String,Erro>{
        if !self.tem_token() || self.calado() {return Err(Erro::SemToken);}
        // No Authorization header is sent to the external metadata host.
        let mut response=self.http.get(url).send().await.map_err(|_|Erro::Rede("Falha ao ler metadados do torrent".into()))?;
        if !response.status().is_success(){return Err(Erro::Rede("Fonte de metadados indisponível".into()));}
        let mut bytes=Vec::new();while let Some(chunk)=response.chunk().await.map_err(|_|Erro::Rede("Metadados incompletos".into()))? {
            if bytes.len()+chunk.len()>4*1024*1024{return Err(Erro::Recusado{http:400,code:30,msg:"Metadados do torrent excedem o limite".into()});}bytes.extend_from_slice(&chunk);
        }
        let (status,body)=self.cru_body(reqwest::Method::PUT,format!("{}/torrents/addTorrent", self.base),None,Some(bytes)).await?;
        if !(200..300).contains(&status){return Err(parse_error(status,&body));}
        serde_json::from_slice::<serde_json::Value>(&body).ok().and_then(|v|v["id"].as_str().map(str::to_owned))
            .ok_or_else(||Erro::Rede("Resposta de torrent inválida".into()))
    }

    pub async fn add_magnet(&self, magnet: &str) -> Result<String, Erro> {
        let (status, corpo) = self
            .cru(
                reqwest::Method::POST,
                format!("{}/torrents/addMagnet", self.base),
                Some(vec![("magnet", magnet.to_string())]),
            )
            .await?;
        if !(200..300).contains(&status) {
            return Err(parse_error(status, &corpo));
        }
        let valor: serde_json::Value =
            serde_json::from_slice(&corpo).unwrap_or(serde_json::Value::Null);
        valor
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .ok_or(Erro::Recusado {
                http: status,
                code: 0,
                msg: "sem id na resposta".into(),
            })
    }

    /// `POST /torrents/selectFiles/{id}`.
    ///
    /// 204 e 202 são AMBOS sucesso: o 202 é o `31 Action already done`, que em
    /// HTTP é 2xx e na semântica deles é "já foi feito". Tratá-lo como falha
    /// faria toda retomada de um torrent já selecionado parecer erro.
    pub async fn select(&self, id: &str, ids: &[u32]) -> Result<(), Erro> {
        let lista = if ids.is_empty() {
            String::from("all")
        } else {
            ids.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        let (status, corpo) = self
            .cru(
                reqwest::Method::POST,
                format!("{}/torrents/selectFiles/{id}", self.base),
                Some(vec![("files", lista)]),
            )
            .await?;
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(parse_error(status, &corpo))
        }
    }

    /// `GET /torrents/info/{id}`.
    pub async fn info(&self, id: &str) -> Result<Info, Erro> {
        let corpo = self.get(&format!("/torrents/info/{id}")).await?;
        parse_info(&corpo).map_err(|msg| Erro::Recusado {
            http: 200,
            code: 0,
            msg: msg.to_string(),
        })
    }

    /// `POST /unrestrict/link` — o link restrito vira endereço HTTP direto.
    pub async fn unrestrict(&self, link: &str) -> Result<Unrestricted, Erro> {
        let (status, corpo) = self
            .cru(
                reqwest::Method::POST,
                format!("{}/unrestrict/link", self.base),
                Some(vec![("link", link.to_string())]),
            )
            .await?;
        if !(200..300).contains(&status) {
            return Err(parse_error(status, &corpo));
        }
        parse_unrestrict(&corpo).map_err(|msg| Erro::Recusado {
            http: status,
            code: 0,
            msg: msg.to_string(),
        })
    }

    /// `DELETE /torrents/delete/{id}`.
    ///
    /// O ÚNICO PONTO EM QUE ESTE PROGRAMA APAGA ALGO DO LADO DELES, e o
    /// critério é numérico: só quando a conta está quase cheia. Apagar sempre
    /// jogaria fora o registro que faz a segunda tentativa ser instantânea;
    /// não apagar nunca deixaria N tarefas antigas trancando o caminho.
    pub async fn delete(&self, id: &str) -> Result<(), Erro> {
        let (status, corpo) = self
            .cru(
                reqwest::Method::DELETE,
                format!("{}/torrents/delete/{id}", self.base),
                None,
            )
            .await?;
        if (200..300).contains(&status) || status == 404 {
            Ok(())
        } else {
            Err(parse_error(status, &corpo))
        }
    }
}

/// Tira de uma mensagem de erro qualquer coisa que pareça credencial.
///
/// A biblioteca de HTTP põe a URL na mensagem, e uma URL pode carregar
/// `auth_token=` (a API aceita o token por parâmetro). Esta função é a última
/// barreira antes de um texto virar linha na tela.
pub fn sem_segredo(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(pos) = resto.find("auth_token=") {
        saida.push_str(&resto[..pos]);
        saida.push_str("auth_token=<omitido>");
        let depois = &resto[pos + "auth_token=".len()..];
        let fim = depois
            .find(|c: char| c == '&' || c.is_whitespace())
            .unwrap_or(depois.len());
        resto = &depois[fim..];
    }
    saida.push_str(resto);
    saida
}

/* ------------------------------------------------------------------ */
/* Entrada pelo fluxo de dispositivo                                  */
/* ------------------------------------------------------------------ */

/// O que a tela mostra enquanto espera a pessoa autorizar no telefone.
#[derive(Clone, Debug, Default)]
pub struct Device {
    pub device_code: String,
    /// O código curto que a pessoa digita. É o que aparece grande na tela.
    pub user_code: String,
    pub intervalo: u64,
    pub expira_em: u64,
}

pub fn parse_device(body: &[u8]) -> Result<Device, &'static str> {
    let valor: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "a resposta não é um JSON")?;
    let texto = |chave: &str| {
        valor
            .get(chave)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let device_code = texto("device_code");
    let user_code = texto("user_code");
    if device_code.is_empty() || user_code.is_empty() {
        return Err("o Real-Debrid não devolveu código");
    }
    Ok(Device {
        device_code,
        user_code,
        // Cinco segundos é o padrão da própria RD quando o campo não vem. Um
        // padrão menor seria pedir para levar 429 no laço de espera.
        intervalo: valor
            .get("interval")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(5)
            .max(1),
        expira_em: valor
            .get("expires_in")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1800),
    })
}

/// Passo 1: pede o código que a pessoa vai digitar no telefone.
pub async fn device_code(http: &reqwest::Client) -> Result<Device, Erro> {
    let url = format!("{OAUTH}/device/code?client_id={CLIENT_ID_ABERTO}&new_credentials=yes");
    let resposta = http
        .get(url)
        .send()
        .await
        .map_err(|e| Erro::Rede(sem_segredo(&e.to_string())))?;
    let status = resposta.status().as_u16();
    let corpo = resposta
        .bytes()
        .await
        .map_err(|e| Erro::Rede(sem_segredo(&e.to_string())))?;
    if !(200..300).contains(&status) {
        return Err(parse_error(status, &corpo));
    }
    parse_device(&corpo).map_err(|msg| Erro::Recusado {
        http: status,
        code: 0,
        msg: msg.to_string(),
    })
}

/// Passo 2: pergunta se a pessoa já autorizou.
///
/// `Ok(None)` quer dizer "ainda não" — que é o caso normal e NÃO é erro. Tratar
/// "ainda não" como falha faria a tela desistir no primeiro segundo.
pub async fn device_credentials(
    http: &reqwest::Client,
    device_code: &str,
) -> Result<Option<(String, String)>, Erro> {
    let url =
        format!("{OAUTH}/device/credentials?client_id={CLIENT_ID_ABERTO}&code={device_code}");
    let resposta = http
        .get(url)
        .send()
        .await
        .map_err(|e| Erro::Rede(sem_segredo(&e.to_string())))?;
    let status = resposta.status().as_u16();
    let corpo = resposta
        .bytes()
        .await
        .map_err(|e| Erro::Rede(sem_segredo(&e.to_string())))?;
    if status == 403 || status == 400 {
        // "authorization_pending" chega assim. Ainda não é não.
        return Ok(None);
    }
    if !(200..300).contains(&status) {
        return Err(parse_error(status, &corpo));
    }
    Ok(parse_credentials(&corpo))
}

pub fn parse_credentials(body: &[u8]) -> Option<(String, String)> {
    let valor: serde_json::Value = serde_json::from_slice(body).ok()?;
    let id = valor.get("client_id")?.as_str()?.to_string();
    let secret = valor.get("client_secret")?.as_str()?.to_string();
    (!id.is_empty() && !secret.is_empty()).then_some((id, secret))
}

#[derive(Clone, Debug, Default)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expira_em: u64,
}

pub fn parse_tokens(body: &[u8]) -> Result<Tokens, &'static str> {
    let valor: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "a resposta não é um JSON")?;
    let access = valor
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    if access.is_empty() {
        return Err("o Real-Debrid não devolveu token");
    }
    Ok(Tokens {
        access,
        refresh: valor
            .get("refresh_token")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        expira_em: valor
            .get("expires_in")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
    })
}

/// Passo 3 e também a renovação: é a MESMA requisição, trocando o `code`.
///
/// Escrever duas funções para o mesmo endereço seria duas chances de errar o
/// `grant_type`, que é o campo mais fácil de errar aqui.
pub async fn token(
    http: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    code: &str,
    renovando: bool,
) -> Result<Tokens, Erro> {
    let campos = vec![
        ("client_id", client_id.to_string()),
        ("client_secret", client_secret.to_string()),
        ("code", code.to_string()),
        (
            "grant_type",
            String::from("http://oauth.net/grant_type/device/1.0"),
        ),
    ];
    let _ = renovando;
    let resposta = http
        .post(format!("{OAUTH}/token"))
        .form(&campos)
        .send()
        .await
        .map_err(|e| Erro::Rede(sem_segredo(&e.to_string())))?;
    let status = resposta.status().as_u16();
    let corpo = resposta
        .bytes()
        .await
        .map_err(|e| Erro::Rede(sem_segredo(&e.to_string())))?;
    if !(200..300).contains(&status) {
        return Err(parse_error(status, &corpo));
    }
    parse_tokens(&corpo).map_err(|msg| Erro::Recusado {
        http: status,
        code: 0,
        msg: msg.to_string(),
    })
}

/* ------------------------------------------------------------------ */
/* Testes                                                             */
/* ------------------------------------------------------------------ */

#[cfg(test)]
mod tests {
    use super::*;

    /// O corpo medido no fio, em 06/09/2026, com token inválido.
    const CORPO_401: &[u8] = br#"{
	"error": "bad_token",
	"error_code": 8
}"#;

    /// Empacotar os dez estados em "não está em cache": a pessoa espera para
    /// sempre por um torrent que ninguém tem.
    #[test]
    fn status_ruim_nao_e_igual_a_esperando() {
        for ruim in ["dead", "virus", "error", "magnet_error"] {
            assert!(
                Status::de_texto(ruim).terminal_ruim(),
                "{ruim} nao pode ser tratado como espere"
            );
        }
        for espere in [
            "queued",
            "downloading",
            "compressing",
            "uploading",
            "magnet_conversion",
            "waiting_files_selection",
        ] {
            assert!(
                !Status::de_texto(espere).terminal_ruim(),
                "{espere} e espera, nao falha"
            );
        }
        assert!(!Status::de_texto("downloaded").terminal_ruim());
        // Nome novo do outro lado não pode virar falha inventada.
        assert_eq!(Status::de_texto("coisa_nova"), Status::Desconhecido);
        assert!(!Status::Desconhecido.terminal_ruim());
        // E `dead` tem frase PRÓPRIA — é o ponto todo da distinção.
        assert_eq!(Status::Dead.frase(), "SEM SEEDERS");
    }

    /// Mapear por status HTTP, que é como um 401 vira "Request failed with
    /// status code 401" na tela.
    ///
    /// O caso que só o corpo resolve: um 403 cujo corpo diz `bad_token` é
    /// falha de TOKEN, não de assinatura — e a ação da pessoa é outra.
    #[test]
    fn erro_e_lido_do_corpo_e_nao_do_http() {
        assert_eq!(
            parse_error(403, br#"{"error":"bad_token","error_code":8}"#),
            Erro::SemToken,
            "o corpo manda"
        );
        assert_eq!(parse_error(401, CORPO_401), Erro::SemToken);
        assert_eq!(
            parse_error(403, br#"{"error":"account_locked","error_code":14}"#),
            Erro::Bloqueada
        );
        assert_eq!(
            parse_error(503, br#"{"error":"too_many_active_downloads","error_code":21}"#),
            Erro::Cheia
        );
        // Sem corpo interpretável, o status é o desempate — e só aí.
        assert_eq!(parse_error(403, b"nao e json"), Erro::NaoPremium);
        // Um arquivo bloqueado é problema do arquivo, e não da conta.
        let bloqueado = parse_error(403, br#"{"error":"infringing_file","error_code":35}"#);
        assert!(!bloqueado.de_conta() && !bloqueado.transitorio(), "{bloqueado:?}");
        // O servidor deles fora do ar passa; o arquivo que saiu da hospedagem, não.
        assert!(parse_error(502, b"<html>").transitorio());
        assert!(parse_error(503, br#"{"error":"service_unavailable","error_code":25}"#).transitorio());
        assert!(!parse_error(503, br#"{"error":"file_unavailable","error_code":24}"#).transitorio());
        assert_eq!(parse_error(429, b""), Erro::Devagar);
        // 5 e 34: não se sabe qual o 429 traz; os dois levam ao mesmo lugar.
        assert_eq!(
            parse_error(200, br#"{"error":"slow_down","error_code":5}"#),
            Erro::Devagar
        );
        assert_eq!(
            parse_error(200, br#"{"error":"too_many_requests","error_code":34}"#),
            Erro::Devagar
        );
    }

    /// Confundir falha de conta com falha de tarefa: a tarefa cai de degrau
    /// sozinha e a pessoa nunca sabe que precisa entrar de novo.
    #[test]
    fn falha_de_conta_e_diferente_de_falha_passageira() {
        assert!(Erro::SemToken.de_conta());
        assert!(Erro::NaoPremium.de_conta());
        assert!(Erro::Bloqueada.de_conta());
        assert!(!Erro::SemToken.transitorio());

        assert!(Erro::Devagar.transitorio());
        assert!(Erro::Cheia.transitorio());
        assert!(Erro::Rede(String::new()).transitorio());
        assert!(!Erro::Devagar.de_conta());
        // `NaoAchei` é passageiro DE PROPÓSITO: o id guardado é dica, e refazer
        // o addMagnet é a resposta certa — falhar a tarefa não é.
        assert!(Erro::NaoAchei.transitorio());
    }

    /// O laço de retentativa que faz o Real-Debrid bloquear a conta por tempo
    /// indefinido.
    ///
    /// Não dá para contar requisições sem rede, mas dá para provar o que as
    /// impede: depois do 401 o cliente fica calado, e calado significa que
    /// `cru` sai antes de montar qualquer pedido.
    #[test]
    fn quatro_zero_um_cala_o_cliente() {
        let c = Client::new("nao-importa".into());
        assert!(!c.calado(), "comeca falando");
        c.calado
            .store(true, std::sync::atomic::Ordering::Release);
        assert!(c.calado());
        // E só trocar o token destrava.
        c.destravar();
        assert!(!c.calado());
    }

    /// Um token vazio não pode gerar requisição nenhuma: seria pedir 401 de
    /// graça, e 401 repetido é o que bloqueia a conta.
    #[test]
    fn sem_token_nao_ha_requisicao() {
        let c = Client::new(String::new());
        assert!(!c.tem_token());
        let c = Client::new("   ".into());
        assert!(!c.tem_token(), "so espaco nao e token");
    }

    /// O token vazando para a tela num diagnóstico.
    #[test]
    fn o_token_nunca_aparece() {
        let c = Client::new("SEGREDOABCDEF123".into());
        let texto = format!("{c:?}");
        assert!(!texto.contains("SEGREDOABCDEF123"), "{texto}");
        assert!(texto.contains("omitido"));

        // E a limpeza de mensagem de rede, que é o outro caminho de vazamento:
        // a API aceita o token por parâmetro de URL.
        let sujo = "erro em https://api.real-debrid.com/rest/1.0/user?auth_token=SEGREDO&x=1";
        let limpo = sem_segredo(sujo);
        assert!(!limpo.contains("SEGREDO"), "{limpo}");
        assert!(limpo.contains("<omitido>"));
        assert!(limpo.contains("&x=1"), "o resto da mensagem fica: {limpo}");
    }

    /// O `find` estrito: toda retomada re-adiciona o torrent e come vaga da
    /// conta. Não se sabe em que caixa o Real-Debrid devolve o `hash`.
    #[test]
    fn hash_em_maiuscula_casa() {
        let corpo = br#"[{"id":"AAA","hash":"A1B2C3D4E5F60718293A4B5C6D7E8F9012345678","status":"downloaded"}]"#;
        let lista = parse_lista(corpo).unwrap();
        assert_eq!(lista[0].hash, "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678");
        let alvo = "A1B2C3D4E5F60718293A4B5C6D7E8F9012345678".to_ascii_lowercase();
        assert_eq!(lista[0].hash, alvo, "os dois lados em minuscula");
    }

    /// `links[0]`: um repack multiparte baixa um terço e diz "pronto".
    #[test]
    fn todos_os_links_viram_arquivos() {
        let corpo = br#"{
            "id":"XYZ","filename":"Hades II","hash":"aa","bytes":300,"progress":100,
            "status":"downloaded","added":"2026-09-06",
            "files":[{"id":1,"path":"/Hades.part1.rar","bytes":100,"selected":1},
                     {"id":2,"path":"/Hades.part2.rar","bytes":100,"selected":1},
                     {"id":3,"path":"/Sample/amostra.mkv","bytes":100,"selected":0}],
            "links":["https://rd/a","https://rd/b"]
        }"#;
        let info = parse_info(corpo).unwrap();
        assert_eq!(info.links.len(), 2, "os DOIS links, nao o primeiro");
        assert_eq!(info.status, Status::Downloaded);
        assert_eq!(info.arquivos.len(), 3);
        assert_eq!(info.arquivos[2].selected, false);
    }

    /// A documentação renderiza o esquema do `info` envolto em `[ ... ]`, como
    /// se fosse um array; duas implementações independentes leem um objeto.
    /// Aceitar os dois fecha a dúvida que não dá para medir sem conta.
    #[test]
    fn info_aceita_objeto_e_array_de_um() {
        let objeto = br#"{"id":"A","status":"queued","hash":"BB"}"#;
        let array = br#"[{"id":"A","status":"queued","hash":"BB"}]"#;
        assert_eq!(parse_info(objeto).unwrap().id, "A");
        assert_eq!(parse_info(array).unwrap().id, "A");
        assert!(parse_info(b"[]").is_err());
        assert!(parse_info(b"nada disso").is_err());
    }

    /// `bytes` é "size of SELECTED files only" e vale zero antes do
    /// `selectFiles`. Usar zero como total faria a barra ficar em 0% e a
    /// checagem de disco achar que qualquer coisa cabe.
    #[test]
    fn total_cai_no_original_antes_da_selecao() {
        let corpo = br#"{"id":"A","status":"waiting_files_selection","bytes":0,
                         "original_bytes":61000000000,"hash":"aa"}"#;
        assert_eq!(parse_info(corpo).unwrap().bytes, 61_000_000_000);
    }

    /// Conta expirada com `type: "premium"` e zero segundo passaria por paga —
    /// e o `addMagnet` levaria um 403 que a tela não sabe explicar.
    #[test]
    fn conta_expirada_nao_e_premium() {
        let paga = br#"{"username":"joao","type":"premium","premium":864000}"#;
        assert!(parse_conta(paga).unwrap().premium);
        let vencida = br#"{"username":"joao","type":"premium","premium":0}"#;
        assert!(!parse_conta(vencida).unwrap().premium, "zero segundo nao vale");
        let gratis = br#"{"username":"joao","type":"free","premium":0}"#;
        assert!(!parse_conta(gratis).unwrap().premium);
    }

    /// Inventar um teto de torrents ativos em vez de perguntar. O erro de
    /// estourar é ambíguo; o número não é.
    #[test]
    fn o_teto_da_conta_vem_da_conta() {
        assert_eq!(parse_active_count(br#"{"nb":3,"limit":12}"#), (3, 12));
        // Resposta estragada não pode virar "tem vaga": zero e zero significa
        // cheio, que é o lado seguro.
        assert_eq!(parse_active_count(b"lixo"), (0, 0));
    }

    /// Guardar uma URL que morre em 30 dias e dá acesso à conta paga.
    #[test]
    fn unrestrict_sem_download_e_erro() {
        let bom = br#"{"filename":"a.rar","filesize":100,"download":"https://x/a.rar"}"#;
        assert_eq!(parse_unrestrict(bom).unwrap().download, "https://x/a.rar");
        // A referência manda `link=undefined` e segue; aqui isto é erro.
        let vazio = br#"{"filename":"a.rar","filesize":100}"#;
        assert!(parse_unrestrict(vazio).is_err());
    }

    /// "Ainda não autorizou" tratado como falha faria a tela desistir no
    /// primeiro segundo do fluxo de entrada.
    #[test]
    fn codigo_de_dispositivo_tem_padroes_seguros() {
        let corpo = br#"{"device_code":"DDDD","user_code":"AB3K9F"}"#;
        let d = parse_device(corpo).unwrap();
        assert_eq!(d.user_code, "AB3K9F");
        assert_eq!(d.intervalo, 5, "sem `interval`, cinco segundos");
        assert!(d.expira_em >= 60);
        // Intervalo zero viraria um laço de requisições — e 429 conta no
        // castigo.
        let rapido = br#"{"device_code":"D","user_code":"U","interval":0}"#;
        assert_eq!(parse_device(rapido).unwrap().intervalo, 1);
        assert!(parse_device(br#"{"user_code":"U"}"#).is_err());
    }

    #[test]
    fn credenciais_e_tokens_saem_do_json() {
        assert_eq!(
            parse_credentials(br#"{"client_id":"CI","client_secret":"CS"}"#),
            Some(("CI".into(), "CS".into()))
        );
        assert_eq!(parse_credentials(br#"{"error":"authorization_pending"}"#), None);
        let t = parse_tokens(br#"{"access_token":"AT","refresh_token":"RT","expires_in":3600}"#)
            .unwrap();
        assert_eq!(t.access, "AT");
        assert_eq!(t.refresh, "RT");
        assert!(parse_tokens(br#"{"error":"x"}"#).is_err());
    }

    /// Sem espaçamento, uma rajada de pedidos leva 429 — e a documentação diz
    /// que requisição recusada CONTA no limite, isto é, insistir prolonga o
    /// castigo em vez de abrir o portão.
    #[test]
    fn o_portao_espaca_as_requisicoes() {
        let gate = Gate::novo();
        assert!(gate.falta().is_zero(), "a primeira nao espera");
        gate.marcar();
        let falta = gate.falta();
        assert!(!falta.is_zero(), "a segunda espera");
        assert!(
            falta <= Duration::from_millis(ESPACO_MS),
            "e espera no maximo o espacamento"
        );
        assert!(
            ESPACO_MS >= 240,
            "240 ms e o teto exato de 250 por minuto; menos que isso e estourar"
        );
    }
    #[test]
    fn local_protocol_auth_hoster_torrent_and_stop_on_401() {
        use std::{io::{Read,Write},net::TcpListener,time::Instant};
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base=format!("http://{}",listener.local_addr().unwrap());
        let server=std::thread::spawn(move || {
            let mut requests=Vec::new();let deadline=Instant::now()+Duration::from_secs(15);
            while requests.len()<7 {
                let (mut socket,_)=match listener.accept(){Ok(v)=>v,Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>{
                    assert!(Instant::now()<deadline,"Missing protocol request");std::thread::sleep(Duration::from_millis(2));continue;
                },Err(e)=>panic!("{e}")};
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut request=Vec::new();let split=loop{let mut buf=[0u8;2048];let n=socket.read(&mut buf).unwrap();assert!(n>0);request.extend_from_slice(&buf[..n]);
                    assert!(request.len()<16384);if let Some(at)=request.windows(4).position(|w|w==b"\r\n\r\n"){break at+4;}};
                let header=String::from_utf8_lossy(&request[..split]).to_ascii_lowercase();
                let length=header.lines().find_map(|l|l.strip_prefix("content-length:").and_then(|v|v.trim().parse::<usize>().ok())).unwrap_or(0);
                while request.len()<split+length{let mut buf=[0u8;2048];let n=socket.read(&mut buf).unwrap();assert!(n>0);request.extend_from_slice(&buf[..n]);}
                let number=requests.len();let (status,body)=match number{
                    0=>(200,r#"{"username":"fixture","type":"premium","premium":3600}"#),
                    1=>(200,r#"{"filename":"fixture.bin","filesize":64,"download":"https://fixture.invalid/file"}"#),
                    2=>(200,"d4:infod4:name7:fixtureee"),
                    3|4=>(201,r#"{"id":"fixture-id"}"#),
                    5=>(204,""),_ =>(401,r#"{"error":"bad_token","error_code":8}"#)
                };
                requests.push((header,request[split..split+length].to_vec()));
                write!(socket,"HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            }requests
        });
        let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let mut client=Client::new("test-only-secret".into());client.base=base.clone();
            client.http=reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build().unwrap();
            assert!(client.user().await.unwrap().premium);
            assert_eq!(client.unrestrict("https://host.invalid/a?x=1&y=2").await.unwrap().filename,"fixture.bin");
            assert_eq!(client.add_torrent_url(&format!("{base}/metadata")).await.unwrap(),"fixture-id");
            assert_eq!(client.add_magnet("magnet:?xt=urn:btih:0123456789012345678901234567890123456789").await.unwrap(),"fixture-id");
            client.select("fixture-id",&[]).await.unwrap();
            assert_eq!(client.user().await.unwrap_err(),Erro::SemToken);
            assert_eq!(client.user().await.unwrap_err(),Erro::SemToken);
            assert!(!format!("{client:?}").contains("test-only-secret"));
        });
        let requests=server.join().unwrap();assert_eq!(requests.len(),7);
        for (i,(headers,_)) in requests.iter().enumerate(){assert_eq!(headers.contains("authorization: bearer test-only-secret"),i!=2);}
        assert!(requests[1].0.starts_with("post /unrestrict/link "));
        assert_eq!(String::from_utf8_lossy(&requests[1].1),"link=https%3A%2F%2Fhost.invalid%2Fa%3Fx%3D1%26y%3D2");
        assert!(requests[3].0.starts_with("put /torrents/addtorrent "));
        assert_eq!(requests[3].1,b"d4:infod4:name7:fixtureee");
        assert_eq!(requests[5].1,b"files=all");
    }


    /// CONTRA O SERVIDOR DE VERDADE, sem conta: o pedido do código que a
    /// pessoa digita no celular (o client_id público que o código dizia nunca
    /// ter sido verificado) e um `/user` com token obviamente falso, que tem
    /// de virar falha de CONTA (`SemToken`) e não um erro genérico.
    #[test]
    #[ignore = "Acessa api.real-debrid.com; não usa conta nem token real"]
    fn real_debrid_live_device_code_and_bad_token() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap();
            let device = device_code(&http).await.expect("device/code com o client_id aberto");
            assert!(!device.user_code.is_empty() && !device.device_code.is_empty());
            assert!(device.intervalo >= 1 && device.expira_em > 0);
            println!("device_code ok: user_code tem {} caracteres, intervalo {}s, expira em {}s",
                device.user_code.len(), device.intervalo, device.expira_em);
            // Ninguém autorizou: "ainda não" e nunca erro.
            assert_eq!(device_credentials(&http, &device.device_code).await, Ok(None));
            let client = Client::new("token-falso-de-teste-vitrine".into());
            let conta = client.user().await;
            println!("user com token falso: {conta:?}");
            assert!(matches!(conta, Err(Erro::SemToken)), "{conta:?}");
        });
    }

}
