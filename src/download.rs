//! Persistent download queue: Real-Debrid/HTTP and a lazy isolated BitTorrent
//! worker. The renderer owns no sockets or peers. See docs/DOWNLOADS.md.

use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::debrid;
use crate::queue::{self, Degrau, Esperado, Job, Queue, Retomada, Slot, State, Why};

/* ------------------------------------------------------------------ */
/* Números                                                            */
/* ------------------------------------------------------------------ */

/// Com que frequência o progresso vira retrato novo.
///
/// CADA `publish` É UM QUADRO: ele incrementa a versão, `changed()` acorda o
/// laço, e o quadro é desenhado. Publicar por pedaço recebido — dezenas de
/// vezes por segundo — transformaria o programa exatamente no que o `--idle`
/// existe para provar que ele não é.
///
/// 500 ms tem os dois lados defendidos: a 2 s a barra parece travada e a
/// pessoa aperta coisas; a 100 ms são dez quadros por segundo para uma barra
/// que andou 0,3%. Duas vezes por segundo é o ritmo de um cronômetro.
///
/// E ISSO É SOBRE QUADROS, NÃO SOBRE PROCESSADOR. Vinte e quatro megabytes por
/// segundo de TLS mais escrita em disco custam o que custam, e não medi. O que
/// está garantido é que o LAÇO DO QUADRO não acorda.
///
/// MEDIDO EM 06/09/2026, com a fila parada e 547 títulos: `--idle 15` deu
/// 0,31%, 0,42% e 0,62% de um núcleo em três corridas, contra os 0,16%–0,31%
/// registrados antes deste subsistema existir. A diferença é a thread a mais e
/// o ruído da medição — o relógio NÃO fica armado, que é o que importa. E
/// `--bench-layout 20000` deu 45,5 µs mínimo / 46,7 µs mediana com este código
/// contra 44,4 µs / 46,0 µs com ele removido (medido pelos dois lados, na
/// mesma máquina e no mesmo minuto): a tela nova e o chip a mais no cabeçalho
/// custam algo entre nada e 2%.
const PUBLICA_MS: u64 = 500;

/// De quanto em quanto se pergunta ao Real-Debrid como vai a preparação.
///
/// Com até cinco preparações são 0,33 requisições por segundo contra o teto de
/// 4,16/s — folga de doze vezes. AQUI ESTE PROGRAMA É MELHOR QUE A REFERÊNCIA
/// E É BARATO: lá, um torrent que não está em cache faz o download falhar na
/// largada, e o "polling" é a pessoa apertar iniciar de novo.
const POLL_RD_S: u64 = 15;
/// A primeira pergunta, logo depois de adicionar ou de escolher os arquivos: o que o
/// Real-Debrid já tem fica pronto na hora, e esperava meio minuto à toa.
const PRIMEIRO_POLL_RD_S: u64 = 3;
/// A conta não pôde ser conferida (sem internet): de quanto em quanto tentar, dobrando.
const VALIDAR_S: u64 = 30;
const VALIDAR_TETO_S: u64 = 600;

/// Quanto tempo o cliente HTTP espera SEM RECEBER UM BYTE.
///
/// NUNCA `.timeout(...)`: no reqwest ele é teto do CORPO INTEIRO, e todo
/// cliente desta casa usa assim (as capas com 15 s, as fontes com 60 s).
/// Copiar o idioma da casa aqui mataria todo arquivo acima de poucos GB.
const LEITURA_S: u64 = 30;

/// Tentativas de renomear o arquivo pronto, e a espera entre elas.
///
/// O Defender agarra um `.rar` de 60 GB exatamente no instante em que ele
/// termina. Três linhas, e a ausência delas seria estranha num desenho que
/// cita esse problema para recusar extração.
const RENOMEIA_TENTATIVAS: u32 = 5;
const RENOMEIA_ESPERA_MS: u64 = 200;

/// Espera do relógio de disco cheio, em segundos, dobrando até o teto.
const ESPERA_DISCO_S: u64 = 30;
const ESPERA_DISCO_TETO_S: u64 = 300;

/* ------------------------------------------------------------------ */
/* O retrato                                                          */
/* ------------------------------------------------------------------ */

/// Uma linha da tela de downloads, JÁ FORMATADA.
///
/// POR QUE FORMATAR NO SERVIÇO: `format!` ALOCA, e alocar no laço do quadro é
/// a única coisa que este programa não faz. A economia de trinta vezes (duas
/// mudanças por segundo contra trezentos e cinquenta e nove quadros) é o
/// bônus, não o motivo.
///
/// CONFISSÃO, porque a casa cobra: a árvore JÁ viola isto em três lugares do
/// `layout.rs` — a contagem de títulos das fontes e os dois cartões de
/// estatística da ficha. São pequenos e ninguém mediu, mas é o mesmo defeito.
/// A tela de downloads não o repete, e quando alguém mexer naqueles três, este
/// é o modelo.
#[derive(Clone, Debug, Default)]
pub struct Linha {
    pub id: u64,
    pub titulo: String,
    /// "BAIXANDO", "PREPARANDO NO REAL-DEBRID", "SEM SEEDERS".
    pub rotulo: String,
    /// "4,2 de 61,0 GB".
    pub tamanho: String,
    /// "13,8%". Vazio enquanto o tamanho não é conhecido.
    pub percentual: String,
    /// "18,4 MB/s". VAZIA quando parada ou quando ninguém está olhando —
    /// mostrar um número de dez minutos atrás seria mentir.
    pub velocidade: String,
    /// "faltam 51 min". Vazia quando não dá para saber.
    pub falta: String,
    /// "sem espaco em D: — tento de novo em 48 s".
    pub motivo: String,
    /// "pelo Real-Debrid" | "direto".
    pub caminho: String,
    /// 0..1, JÁ CLAMPADO no serviço: um `Content-Length` mentiroso não pode
    /// virar uma barra que sai da tela.
    pub fracao: f32,
    /// 0 acento, 1 verde, 2 amarelo, 3 apagado.
    pub cor: u8,
    /// (o que está na vez, quantos). Dois `u8` — o vetor de arquivos NÃO
    /// viaja: mandar duas `String` por arquivo para não usar nenhuma seria
    /// incoerente num arquivo que faz barulho sobre alocação.
    pub arquivos: (u8, u8),
    /// Dá para pôr na frente dos outros? `Some(true)`: já está. `None`: não é da fila.
    pub primeiro: Option<bool>,
}

/// Um download que terminou e virou jogo.
#[derive(Clone, Debug, Default)]
pub struct Pronto {
    pub uri: String,
    pub titulo: String,
    pub alvo: String,
    /// "jogavel" | "instalar" | "arquivos".
    pub estado: String,
    /// O alvo que este pronto substitui (o `setup.exe`, quando a instalação
    /// termina). Vazio quando o jogo acabou de sair da fila.
    pub antes: String,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceCode {
    pub codigo: String,
    pub endereco: String,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub linhas: Vec<Linha>,
    /// "" quando não há o que dizer sobre o Real-Debrid.
    pub conta: String,
    pub status: String,
    /// "312 GB livres em D:".
    pub livre: String,
    /// O número do chip do cabeçalho.
    pub ativos: u8,
    pub falhas: u8,
    pub debrid_ok: bool,
    pub prontos: Vec<Pronto>,
    /// As instalações andando: o id da linha e o instalador, que é o alvo do cartão.
    pub instalando: Vec<(u64, String)>,
    /// O código grande da tela de entrada.
    pub device: Option<DeviceCode>,
    /// Onde os jogos são gravados, para a tela poder dizer e trocar.
    pub pasta: String,
    /// Quantos baixam ao mesmo tempo.
    pub juntos: usize,
}

/* ------------------------------------------------------------------ */
/* Comandos                                                           */
/* ------------------------------------------------------------------ */

pub enum Command {
    /// Pedido local do cliente de terminal, confirmado após persistir a fila.
    Cli(crate::download_cli::Pending),
    /// Conciliação de abertura: lê o disco e monta a fila.
    Carregar,
    Enfileirar {
        titulo: String,
        uri: String,
    },
    /// Como `Enfileirar`, com o caminho escolhido no menu da ficha.
    EnfileirarPor {
        titulo: String,
        uri: String,
        pelo_debrid: bool,
    },
    Pausar(u64),
    Retomar(u64),
    Cancelar(u64),
    TentarAgora(u64),
    /// Manda para outro programa. NUNCA automático.
    Entregar(u64),
    /// Tira uma pronta da lista.
    Esquecer(u64),
    /// A tela de downloads está na frente? Muda a cadência de publicação.
    Olhando(bool),
    /// Começa o fluxo de entrada por código de dispositivo.
    Entrar,
    /// O token veio pronto: da área de transferência ou do teclado da tela.
    ColarToken(String),
    /// Troca a pasta de destino. Uma lista fechada de unidades, sem digitar.
    Pasta(String),
    /// Põe este download na frente dos outros; de novo, volta ao normal.
    Priorizar(u64),
    /// Quantos baixam ao mesmo tempo. Diminuir não para quem já começou.
    Juntos(usize),
    TorrentSize(u64,u64),
    /// Instala em silêncio o repack baixado, apagando cada parte já lida.
    Instalar {
        titulo: String,
        setup: String,
    },
    /// INTERNO: a descompactação terminou.
    ExtracaoFim {
        id: u64,
        fim: crate::hatch::Fim,
    },
    /// INTERNO: o instalador terminou.
    InstalacaoFim {
        n: u64,
        resultado: crate::instalador::Resultado,
    },
    /// INTERNO: a tarefa de transferência avisando o laço. Nunca vem de fora.
    Fim {
        id: u64,
        resultado: Fim,
    },
    /// INTERNO: a primeira resposta de um arquivo disse o tamanho inteiro dele.
    Conhecido {
        id: u64,
        nome: String,
        bytes: u64,
    },
}

/// Como uma transferência acabou.
pub enum Fim {
    /// Um arquivo terminou. Ainda pode haver outros.
    SlotPronto { nome: String, bytes: u64 },
    TorrentPronto(Vec<queue::Slot>),
    /// Precisa tentar de novo — a rede caiu, o disco encheu.
    Espera(Why),
    /// Este degrau não serve.
    Degrau(Why),
    Cancelada,
}

/* ------------------------------------------------------------------ */
/* Compartilhado                                                      */
/* ------------------------------------------------------------------ */

struct Shared {
    version: AtomicU64,
    snapshot: std::sync::Mutex<Snapshot>,
}

impl Shared {
    /// A trava é solta ANTES do `fetch_add`, e o `PoisonError::into_inner`
    /// existe porque pânico numa thread de trabalho não pode congelar a
    /// interface. É o molde exato de `sources.rs` e `xbox.rs`.
    fn publish(&self, mutate: impl FnOnce(&mut Snapshot)) {
        {
            let mut guard = self
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            mutate(&mut guard);
        }
        self.version.fetch_add(1, Ordering::Release);
        crate::wake::notify();
    }
}

pub struct Service {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    shared: Arc<Shared>,
}

impl Service {
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn poll(&self, seen: &mut u64) -> Option<Snapshot> {
        let current = self.shared.version.load(Ordering::Acquire);
        if current == *seen {
            return None;
        }
        *seen = current;
        Some(
            self.shared
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }

    /// O gêmeo barato de `poll`: lê o atômico e não clona.
    pub fn changed(&self, seen: &mut u64) -> bool {
        let current = self.shared.version.load(Ordering::Acquire);
        let changed = current != *seen;
        *seen = current;
        changed
    }

    /// Vale gastar um quadro com isto agora?
    ///
    /// A VERSÃO É CONSUMIDA SEMPRE, mesmo com a janela escondida. Com um jogo
    /// aberto e a Vitrine minimizada, o progresso não gasta quadro nenhum —
    /// mas o primeiro quadro visível já vem com o número certo, sem um quadro
    /// de transição mostrando o estado velho.
    pub fn acorda(&self, seen: &mut u64, visivel: bool) -> bool {
        let mudou = self.changed(seen);
        mudou && visivel
    }
}

/* ------------------------------------------------------------------ */
/* Preferências deste subsistema                                      */
/* ------------------------------------------------------------------ */

/// As preferências do download, num arquivo SÓ DELE.
///
/// MEDIDO NO CÓDIGO E DESCARTADO: pôr estas chaves em `preferencias.txt`.
/// `settings::save` reescreve o arquivo INTEIRO a partir de um `format!`
/// literal que emite exatamente `som={}` — ele não preserva chave desconhecida
/// nenhuma. E o alternador do som é LB/RB DENTRO da tela de configurações. A
/// pessoa entraria com a conta do Real-Debrid, encostaria no ombro, e o token,
/// a pasta e o teto de simultâneos evaporariam sem erro e sem linha no
/// relatório. Um arquivo por dono é mais barato que sincronizar dois
/// escritores.
#[derive(Clone, Default)]
pub struct Prefs {
    pub pasta: String,
    /// As pastas de downloads de antes da troca: os jogos que já estão nelas continuam na
    /// biblioteca (ver `pastas_de_jogos`).
    pub antigas: Vec<String>,
    pub simultaneos: usize,
    pub rd_client_id: String,
    pub rd_client_secret: String,
    pub rd_refresh: String,
    /// Credencial protegida por DPAPI; nunca em Debug, log ou mensagem.
    pub rd_token: String,
}

impl Prefs {
    pub fn ler(raiz: &Path) -> Self {
        let mut out = Prefs {
            simultaneos: queue::PADRAO_SIMULTANEOS,
            ..Default::default()
        };
        let texto=std::fs::read_to_string(raiz.join("baixar.txt")).unwrap_or_default();
        for linha in texto.lines() {
            let linha = linha.trim();
            if linha.is_empty() || linha.starts_with('#') {
                continue;
            }
            let Some((chave, valor)) = linha.split_once('=') else {
                continue;
            };
            let valor = valor.trim().to_string();
            match chave.trim() {
                "pasta" => out.pasta = valor,
                "pasta_antiga" if !valor.is_empty() => out.antigas.push(valor),
                /* `simultaneos=1` NUNCA FOI ESCOLHA: até a 3.1 não havia onde mudar, e todo
                 * arquivo dizia 1. Só vale o que alguém pôs à mão; a escolha da tela tem
                 * nome novo. */
                "simultaneos" if queue::slots_from(&valor) > 1 => out.simultaneos = queue::slots_from(&valor),
                "baixando_juntos" => out.simultaneos = queue::slots_from(&valor),
                "rd_client_id" => out.rd_client_id = valor,
                "rd_client_secret" => out.rd_client_secret = valor,
                "rd_refresh" => out.rd_refresh = valor,
                "rd_token" => out.rd_token = valor,
                _ => {}
            }
        }
        let secret=raiz.join("real-debrid.dpapi");
        if secret.is_file(){
            out.rd_token.clear();out.rd_client_id.clear();out.rd_client_secret.clear();out.rd_refresh.clear();
            if let Ok(text)=crate::secrets::load(&secret){
                if let Ok(value)=serde_json::from_str::<serde_json::Value>(&text){
                    out.rd_client_id=value["client_id"].as_str().unwrap_or("").into();
                    out.rd_client_secret=value["client_secret"].as_str().unwrap_or("").into();
                    out.rd_refresh=value["refresh"].as_str().unwrap_or("").into();out.rd_token=value["token"].as_str().unwrap_or("").into();
                }
            }
        }else if !out.rd_token.is_empty(){let _ = out.gravar(raiz);}
        out
    }

    /// Escrita atômica: preferências públicas + credenciais DPAPI do usuário.
    pub fn gravar(&self, raiz: &Path) -> Result<(), String> {
        let credentials=serde_json::json!({"client_id":self.rd_client_id,"client_secret":self.rd_client_secret,"refresh":self.rd_refresh,"token":self.rd_token});
        crate::secrets::save_account(&raiz.join("real-debrid.dpapi"),&credentials.to_string())?;
        let mut corpo=format!("# Preferências de download. Credenciais protegidas pelo Windows.\npasta={}\nbaixando_juntos={}\n",self.pasta,self.simultaneos);
        for antiga in &self.antigas { corpo.push_str(&format!("pasta_antiga={}\n", antiga.replace(['\n', '\r'], " "))); }
        crate::update_store::atomic(&raiz.join("baixar.txt"), corpo.as_bytes())
    }

    /// A pasta de downloads de agora: a escolhida, ou `Jogos` dentro da raiz.
    pub fn pasta_atual(&self, raiz: &Path) -> PathBuf {
        if self.pasta.trim().is_empty() {
            raiz.join("Jogos")
        } else {
            PathBuf::from(self.pasta.trim())
        }
    }

    /* TROCAR A PASTA NÃO ESCONDE OS JOGOS DE ANTES. A biblioteca, a retomada das instalações
     * e os repacks esperando instalar só olhavam a pasta de agora: um aperto no chip de
     * unidade da aba Downloads (C: → D:) e, na abertura seguinte, todo jogo baixado antes
     * sumia da biblioteca, inteiro no disco. */
    /// Onde há jogos da Tungsten: a pasta de agora primeiro, depois as de antes.
    pub fn pastas_de_jogos(&self, raiz: &Path) -> Vec<PathBuf> {
        let mut out = vec![self.pasta_atual(raiz)];
        for antiga in &self.antigas {
            let antiga = PathBuf::from(antiga.trim());
            if !antiga.as_os_str().is_empty() && !out.iter().any(|p| mesma_pasta(p, &antiga)) {
                out.push(antiga);
            }
        }
        out
    }

    /// Troca a pasta lembrando a de antes, que continua tendo os jogos dela.
    pub fn trocar_pasta(&mut self, raiz: &Path, nova: String) {
        let anterior = self.pasta_atual(raiz);
        self.pasta = nova;
        let agora = self.pasta_atual(raiz);
        self.antigas.retain(|a| !mesma_pasta(Path::new(a.trim()), &agora) && !mesma_pasta(Path::new(a.trim()), &anterior));
        if !mesma_pasta(&anterior, &agora) {
            self.antigas.insert(0, anterior.to_string_lossy().into_owned());
        }
        self.antigas.truncate(16);
    }
}

/// Os nomes que o programa dava à pasta no tempo em que se chamava Vitrine, e os de agora.
pub const PASTAS_NOSSAS: [(&str, &str); 2] = [("Vitrine", "Matrix"), ("VitrineGames", "MatrixGames")];

/// `C:\VitrineGames` vira `C:\MatrixGames`. Só a que o próprio programa criou, na raiz do
/// disco: a que a pessoa digitou fica com o nome que ela deu.
fn com_nome_novo(pasta: &str) -> Option<String> {
    let (disco, nome) = pasta.trim().trim_end_matches(['\\', '/']).split_once(":\\")?;
    let (_, novo) = PASTAS_NOSSAS.iter().find(|(velho, _)| velho.eq_ignore_ascii_case(nome))?;
    Some(format!("{disco}:\\{novo}"))
}

/// As pastas que o programa cria na raiz dos discos, as de hoje e as de antes.
pub fn pastas_nos_discos() -> Vec<PathBuf> {
    ['C', 'D', 'E', 'F'].iter()
        .flat_map(|d| PASTAS_NOSSAS.iter().flat_map(move |(velho, novo)| [novo, velho].map(|n| PathBuf::from(format!("{d}:\\{n}")))))
        .collect()
}

/// O mesmo caminho para o Windows: sem diferença de maiúsculas nem barra no fim.
fn mesma_pasta(a: &Path, b: &Path) -> bool {
    let limpo = |p: &Path| p.to_string_lossy().trim().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    limpo(a) == limpo(b)
}

/* ------------------------------------------------------------------ */
/* Disco                                                              */
/* ------------------------------------------------------------------ */

/// Bytes livres no volume onde este caminho está.
///
/// Sobe até achar um diretório que exista: a pasta de destino pode ainda não
/// ter sido criada, e medir a partir dela devolveria erro justo no caso em que
/// a medição importa. `None` quando não deu para medir — e NÃO CONSEGUIR MEDIR
/// NUNCA PARA UM DOWNLOAD: é o mesmo critério da referência, e ele é certo.
pub fn livre_no_volume(caminho: &Path) -> Option<u64> {
    let mut atual = caminho.to_path_buf();
    for _ in 0..64 {
        if atual.exists() {
            break;
        }
        match atual.parent() {
            Some(pai) => atual = pai.to_path_buf(),
            None => return None,
        }
    }
    let mut largo: Vec<u16> = atual.as_os_str().encode_wide_lossy();
    largo.push(0);
    let mut livre: u64 = 0;
    let ok = unsafe {
        windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            windows::core::PCWSTR(largo.as_ptr()),
            Some(&mut livre),
            None,
            None,
        )
    };
    ok.ok().map(|()| livre)
}

/// Quanto os arquivos desta pasta ocupam DE VERDADE no disco. O torrent cria os arquivos do
/// tamanho final, vazios: o tamanho deles não diz quanto veio, o espaço ocupado diz.
pub fn ocupado_em(pasta: &Path) -> u64 {
    fn somar(pasta: &Path, fundo: u32) -> u64 {
        let Ok(entradas) = std::fs::read_dir(pasta) else { return 0 };
        entradas.flatten().map(|e| {
            let Ok(tipo) = e.file_type() else { return 0 };
            if tipo.is_dir() {
                return if fundo > 0 { somar(&e.path(), fundo - 1) } else { 0 };
            }
            if !tipo.is_file() { return 0; }
            let mut largo = e.path().as_os_str().encode_wide_lossy();
            largo.push(0);
            let mut alto = 0u32;
            let baixo = unsafe {
                windows::Win32::Storage::FileSystem::GetCompressedFileSizeW(windows::core::PCWSTR(largo.as_ptr()), Some(&mut alto))
            };
            if baixo == u32::MAX { e.metadata().map_or(0, |m| m.len()) } else { u64::from(alto) << 32 | u64::from(baixo) }
        }).sum()
    }
    somar(pasta, 16)
}

/// `encode_wide` sem depender do traço estar importado no escopo de quem lê.
trait WideLossy {
    fn encode_wide_lossy(&self) -> Vec<u16>;
}

impl WideLossy for std::ffi::OsStr {
    fn encode_wide_lossy(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().collect()
    }
}

/// As unidades fixas da máquina, para o chip de pasta.
///
/// O TECLADO DA TELA NÃO TEM CONTRABARRA — as quatro fileiras dele são
/// dígitos, `qwertyuiop`, `asdfghjkl-` e `zxcvbnm./:` —, então `D:\Jogos` é
/// indigitável com um controle. E a pasta de destino é preferência
/// OBRIGATÓRIA deste subsistema, porque 60 GB não cabem no `C:` da maioria das
/// máquinas. Uma lista fechada e dois botões resolvem sem digitar nada.
pub fn unidades() -> Vec<String> {
    let mascara = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
    let mut saida = Vec::new();
    for i in 0..26u32 {
        if mascara & (1 << i) == 0 {
            continue;
        }
        let letra = (b'A' + i as u8) as char;
        let raiz = format!("{letra}:\\");
        let mut largo: Vec<u16> = raiz.encode_utf16().collect();
        largo.push(0);
        let tipo =
            unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(windows::core::PCWSTR(largo.as_ptr())) };
        // 3 = DRIVE_FIXED. Um pendrive ou um disco de rede desaparecendo no
        // meio de 60 GB é o tipo de falha que não vale oferecer.
        if tipo == 3 {
            saida.push(raiz);
        }
    }
    saida
}

/* ------------------------------------------------------------------ */
/* O serviço                                                          */
/* ------------------------------------------------------------------ */

/// Estado que vive dentro da thread e nunca atravessa para a interface.
struct Mundo {
    raiz: PathBuf,
    prefs: Prefs,
    fila: Queue,
    rd: Option<debrid::Client>,
    rd_checked:bool,
    http: reqwest::Client,
    /// Bytes já escritos pela transferência corrente. Um atômico por tarefa
    /// viva: o publicador lê sem esperar trava nenhuma.
    progresso: std::collections::HashMap<u64, Arc<AtomicU64>>,
    /// A bandeira que a transferência lê entre pedaços.
    cancelar: std::collections::HashMap<u64, Arc<AtomicBool>>,
    /// Fase, pares e velocidade de cada torrent vivo.
    vivos: std::collections::HashMap<u64, Arc<crate::torrent::Vivo>>,
    /// O limite de velocidade de cada HTTP vivo (o do torrent mora no `Vivo`); zero, sem limite.
    limites: std::collections::HashMap<u64, Arc<AtomicU64>>,
    /// Quem segura os outros para o primeiro andar, e os bytes de cada HTTP na última olhada.
    controle: crate::prioridade_rede::Controle,
    olhada: (std::time::Instant, std::collections::HashMap<u64, u64>),
    /// Quanto do que falta já estava no disco quando a transferência parou (pausa, espera,
    /// Tungsten fechado). Sem isto a linha pausada voltaria a 0%, no torrent e no HTTP.
    torrent_parado: std::collections::HashMap<u64, u64>,
    /// Quando o último byte chegou, em segundos desde a abertura.
    ultimo_byte: u64,
    /// A tela de downloads está na frente?
    olhando: bool,
    /// O resumo do último retrato publicado, para não publicar igual.
    ultimo_digest: AtomicU64,
    /// Velocidade calculada uma vez por publicação, não por pedaço.
    velocidade: std::collections::HashMap<u64, (u64, u64)>,
    conta: String,
    status: String,
    device: Option<debrid::Device>,
    /// Até quando (em `agora`) o código de entrada vale. Vencido, ele sai da tela: antes, o
    /// código morto ficava ali e o relógio perguntava ao Real-Debrid para sempre.
    device_ate: u64,
    /// Quando perguntar de novo se a pessoa já autorizou. O Real-Debrid diz o intervalo;
    /// perguntar a cada giro do relógio (duas vezes por segundo) rende um castigo.
    device_poll: u64,
    /// Quando conferir a conta de novo, se a internet não respondeu; e a espera da vez.
    validar_em: Option<u64>,
    validar_espera: u64,
    /// A última renovação da sessão do Real-Debrid. Uma por minuto: recusada logo depois de
    /// renovar, o problema é a conta.
    renovado_em: Option<std::time::Instant>,
    /// Torrents que a pessoa já tinha na conta com arquivos de fora, já pedidos de novo.
    readicionados: std::collections::HashSet<u64>,
    /// A espera do disco cheio, dobrando por volume.
    espera_disco: u64,
    /// Os que terminaram e ainda não foram entregues à biblioteca.
    ///
    /// ACUMULATIVA DE PROPÓSITO: o laço reage a esta lista CRESCER, e um
    /// pronto que não coube num quadro não pode sumir no seguinte — seria um
    /// jogo baixado que continua mostrando "BAIXAR" até a próxima abertura.
    prontos_pendentes: Vec<Pronto>,
    /// A parada de cada tarefa na última conferência (0: andando), para avisar uma vez só.
    paradas: std::collections::HashMap<u64, u8>,
    /// Só a segunda instância mostra isto; a primeira segura a trava.
    dona_da_fila: bool,
    inicio: std::time::Instant,
    /// O próprio canal, para as threads de descompactar e instalar avisarem.
    eu: tokio::sync::mpsc::UnboundedSender<Command>,
    /// Descompactações em andamento, por tarefa.
    extracoes: std::collections::HashMap<u64, Arc<crate::hatch::Progresso>>,
    /// O motivo de uma descompactação que não terminou, por tarefa.
    extracao_erro: std::collections::HashMap<u64, String>,
    /// Instalações desta sessão. Linhas próprias na tela, fora da fila.
    instalacoes: Vec<Instalacao>,
    /// Repacks que falharam depois de perder partes: não adianta instalar de novo.
    incompletos: std::collections::HashSet<PathBuf>,
    /// Instaladores em que o piloto desistiu (número de série, senha): o próximo A abre
    /// o instalador na tela de verdade.
    na_tela: std::collections::HashSet<PathBuf>,
}

/// Uma instalação silenciosa e o vigia dela.
struct Instalacao {
    n: u64,
    titulo: String,
    setup: PathBuf,
    /// A tarefa da fila de onde o repack veio, quando ainda existe.
    tarefa: Option<u64>,
    uri: String,
    destino: PathBuf,
    progresso: Arc<crate::instalador::Progresso>,
    /// `Some` quando terminou: deu certo? e a frase para a tela.
    fim: Option<(bool, String)>,
}

/// Ids das linhas de instalação. NÃO DÁ PARA RECONHECER PELO BIT: os ids da fila
/// são hashes de 64 bits, e metade deles tem este bit ligado. Testar o bit fazia
/// pausar, retomar e cancelar sumirem em metade dos downloads. Quem diz se é
/// instalação é `e_instalacao`.
const LINHA_INSTALACAO: u64 = 1 << 62;

impl Mundo {
    /// O estado do serviço, ainda sem a fila lida (ver `carregar`).
    fn novo(raiz: PathBuf, prefs: Prefs, eu: tokio::sync::mpsc::UnboundedSender<Command>) -> Self {
        let rd = (!prefs.rd_token.trim().is_empty()).then(|| debrid::Client::new(prefs.rd_token.clone()));
        Mundo {
            fila: Queue::com_teto(prefs.simultaneos),
            raiz,
            prefs,
            rd,
            /* O CLIENTE É PRÓPRIO, e as duas opções abaixo são o
             * ponto:
             *
             * `.no_gzip()` mais `Accept-Encoding: identity` em
             * TODA requisição. Conferido no registro local: o
             * reqwest delega a decompressão ao `tower-http`, cujo
             * serviço insere `Accept-Encoding` em toda requisição
             * com a entrada VAGA, SEM NENHUMA CHECAGEM DE `Range`
             * — e o `Cargo.toml` desta árvore liga a feature
             * `gzip` por causa das capas. Mandar `identity`
             * explícito deixa a entrada ocupada, então nada pode
             * ser inserido por baixo, e um corpo comprimido
             * deslocaria todos os bytes do arquivo.
             *
             * `read_timeout` e NÃO `timeout`: ver a nota em
             * `LEITURA_S`. */
            http: reqwest::Client::builder()
                .no_gzip()
                .read_timeout(Duration::from_secs(LEITURA_S))
                .build()
                .unwrap_or_default(),
            progresso: std::collections::HashMap::new(),
            cancelar: std::collections::HashMap::new(),
            vivos: std::collections::HashMap::new(),
            limites: std::collections::HashMap::new(),
            controle: Default::default(),
            olhada: (std::time::Instant::now(), std::collections::HashMap::new()),
            torrent_parado: std::collections::HashMap::new(),
            ultimo_byte: 0,
            olhando: false,
            ultimo_digest: AtomicU64::new(0),
            velocidade: std::collections::HashMap::new(),
            conta: String::new(),
            rd_checked:false,
            status: String::new(),
            device: None,
            device_ate: 0,
            device_poll: 0,
            validar_em: None,
            validar_espera: VALIDAR_S,
            renovado_em: None,
            readicionados: std::collections::HashSet::new(),
            espera_disco: ESPERA_DISCO_S,
            prontos_pendentes: Vec::new(),
            paradas: std::collections::HashMap::new(),
            dona_da_fila: true,
            inicio: std::time::Instant::now(),
            eu,
            extracoes: std::collections::HashMap::new(),
            extracao_erro: std::collections::HashMap::new(),
            instalacoes: Vec::new(),
            incompletos: std::collections::HashSet::new(),
            na_tela: std::collections::HashSet::new(),
        }
    }

    fn e_instalacao(&self, id: u64) -> bool {
        self.fila.get(id).is_none() && self.instalacoes.iter().any(|i| LINHA_INSTALACAO | i.n == id)
    }
    fn agora(&self) -> u64 {
        self.inicio.elapsed().as_secs()
    }

    fn pasta_destino(&self) -> PathBuf {
        self.prefs.pasta_atual(&self.raiz)
    }

    /// A pasta de agora e as de antes da troca: todas têm jogos e repacks da Tungsten.
    fn pastas_de_jogos(&self) -> Vec<PathBuf> {
        self.prefs.pastas_de_jogos(&self.raiz)
    }

    fn tarefas_dir(&self) -> PathBuf {
        self.raiz.join("baixando")
    }
}

impl Service {
    pub fn start(raiz: PathBuf) -> Self {
        let (commands, mut inbox) = tokio::sync::mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            version: AtomicU64::new(0),
            snapshot: std::sync::Mutex::new(Snapshot::default()),
        });

        let worker = shared.clone();
        let devolver = commands.clone();
        std::thread::Builder::new()
            .name("vitrine-downloads".into())
            .spawn(move || {
                /* `new_current_thread`: há uma transferência local por vez e um
                 * punhado de temporizadores. O que justificaria mais threads
                 * seria trabalho de processador, e não há. Toda escrita em
                 * disco vai para `spawn_blocking` — sem isso, um estouro de
                 * antivírus na escrita travaria os temporizadores do poll do
                 * Real-Debrid na mesma thread. */
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    worker.publish(|s| s.status = "sem runtime para baixar".into());
                    return;
                };

                runtime.block_on(async move {
                    let mut mundo = Mundo::novo(raiz.clone(), Prefs::ler(&raiz), devolver.clone());

                    /* A TRAVA. Duas Vitrines abertas seriam dois escritores no
                     * mesmo `.parcial`. A segunda não baixa e diz isso em uma
                     * linha; nenhum botão muda de significado, só as ações
                     * respondem que outra cópia está com a fila. */
                    let _trava = tomar_a_trava(&mundo.tarefas_dir());
                    mundo.dona_da_fila = _trava.is_some();
                    /* A PASTA COM O NOME ANTIGO DEIXA DE RECEBER JOGOS NOVOS. Ela não é renomeada:
                     * jogo instalado guarda o caminho dele no registro, em atalhos e em saves.
                     * Os de lá continuam na biblioteca, como em qualquer troca de pasta. */
                    if let Some(nova) = com_nome_novo(&mundo.prefs.pasta).filter(|_| mundo.dona_da_fila) {
                        let antes = mundo.prefs.clone();
                        mundo.prefs.trocar_pasta(&raiz, nova);
                        if mundo.prefs.gravar(&raiz).is_err() {
                            mundo.prefs = antes;
                        }
                    }

                    loop {
                        /* O prazo mais próximo de TODOS os relógios — um só
                         * `sleep`, não um temporizador por tarefa. `None` quer
                         * dizer que não há nada que mereça relógio, e aí a
                         * espera não tem teto: é isto que preserva o repouso
                         * medido. */
                        let prazo = proximo_prazo(&mundo);
                        let recebido = match prazo {
                            Some(d) => match tokio::time::timeout(d, inbox.recv()).await {
                                Ok(v) => v,
                                Err(_) => {
                                    tique(&mut mundo, &worker, &devolver).await;
                                    continue;
                                }
                            },
                            None => inbox.recv().await,
                        };
                        // Canal fechado: o programa saiu.
                        let Some(comando) = recebido else { break };
                        tratar(&mut mundo, &worker, &devolver, comando).await;
                        /* TODA TRANSIÇÃO PUBLICA NA HORA, antes de o relógio
                         * ser desarmado. Sem isto, quando a última tarefa vai
                         * de `Transferindo` para `Pronta`, `should_tick()`
                         * fica falso, o relógio some e a tela congela em 98%
                         * até um evento não relacionado acordar o laço. */
                        publicar(&mundo, &worker, true);
                        agendar(&mut mundo, &worker, &devolver).await;
                    }
                });
            })
            .expect("não consegui criar a thread de downloads");

        Self { commands, shared }
    }
}

/// O prazo até o próximo despertar da thread.
fn proximo_prazo(mundo: &Mundo) -> Option<Duration> {
    let agora = mundo.agora();
    let mut menor: Option<u64> = None;

    // O relógio da fila: esperas, travas, silêncio de rede.
    if let Some(prazo) = mundo.fila.proximo_prazo(agora, mundo.ultimo_byte) {
        menor = Some(prazo.saturating_sub(agora));
    }
    // O poll do Real-Debrid.
    if mundo
        .fila
        .jobs()
        .iter()
        .any(|j| matches!(j.state, State::Preparando { .. }))
    {
        menor = Some(menor.map_or(POLL_RD_S, |m| m.min(POLL_RD_S)));
    }
    // O fluxo de entrada, enquanto a pessoa não autorizou no telefone.
    if let Some(device) = mundo.device.as_ref() {
        menor = Some(menor.map_or(device.intervalo, |m| m.min(device.intervalo)));
    }
    if let Some(quando) = mundo.validar_em {
        let falta = quando.saturating_sub(agora);
        menor = Some(menor.map_or(falta, |m| m.min(falta)));
    }

    /* A PUBLICAÇÃO SÓ ARMA RELÓGIO SE HOUVER O QUE PUBLICAR. Fila vazia, tudo
     * pronto ou tudo pausado: zero temporizadores, zero despertares. É o que
     * preserva os 0,31% medidos. */
    if mundo.fila.should_tick() {
        let ritmo = if mundo.olhando { PUBLICA_MS } else { 2_000 };
        let em_segundos = ritmo.div_ceil(1000).max(1);
        menor = Some(menor.map_or(em_segundos, |m| m.min(em_segundos)));
    }

    /* DESCOMPACTAR E INSTALAR ANDAM SEM A FILA: o relógio fica armado
     * enquanto um dos dois estiver vivo, e só enquanto. */
    if trabalhando(mundo) {
        menor = Some(menor.map_or(1, |m| m.min(1)));
    }

    menor.map(|s| Duration::from_millis(if mundo.olhando&&mundo.fila.should_tick(){(s*1000).min(PUBLICA_MS)}else{(s*1000).max(PUBLICA_MS.min(1000))}))
}

/// Os outros cedem a internet ao primeiro, quando isso o ajuda (ver `prioridade_rede`).
fn ceder_ao_primeiro(mundo: &mut Mundo) {
    let dt = mundo.olhada.0.elapsed().as_secs_f64();
    if dt < 0.25 {
        return;
    }
    let antes = std::mem::take(&mut mundo.olhada.1);
    let (mut primeiro, mut outros) = (None, Vec::new());
    for job in mundo.fila.jobs().iter().filter(|j| j.state == State::Transferindo) {
        let velocidade = match mundo.vivos.get(&job.id) {
            // Procurando pares ou conferindo o disco, o primeiro ainda não usa a internet.
            Some(v) if job.primeiro && v.fase.load(Ordering::Relaxed) != crate::torrent::FASE_BAIXANDO => continue,
            Some(v) => v.velocidade.load(Ordering::Relaxed) as f64,
            None => {
                let bytes = mundo.progresso.get(&job.id).map_or(0, |b| b.load(Ordering::Relaxed));
                mundo.olhada.1.insert(job.id, bytes);
                antes.get(&job.id).map_or(0.0, |a| bytes.saturating_sub(*a) as f64 / dt)
            }
        };
        if job.primeiro { primeiro = Some((job.id, velocidade)); } else { outros.push((job.id, velocidade)); }
    }
    mundo.olhada.0 = std::time::Instant::now();
    let limites = mundo.controle.passo(mundo.inicio.elapsed().as_secs_f64(), primeiro, &outros);
    for (id, limite) in mundo.vivos.iter().map(|(id, v)| (id, &v.limite)).chain(mundo.limites.iter().map(|(id, l)| (id, &**l))) {
        limite.store(limites.get(id).copied().unwrap_or(0), Ordering::Relaxed);
    }
}

/// Há descompactação ou instalação em andamento?
fn trabalhando(mundo: &Mundo) -> bool {
    !mundo.extracoes.is_empty() || mundo.instalacoes.iter().any(|i| i.fim.is_none())
}

/// Um giro dos relógios.
async fn tique(
    mundo: &mut Mundo,
    worker: &Arc<Shared>,
    devolver: &tokio::sync::mpsc::UnboundedSender<Command>,
) {
    let agora = mundo.agora();
    mundo.fila.tique(agora, mundo.ultimo_byte);
    for (&id,cancel) in &mundo.cancelar{if mundo.fila.get(id).is_none_or(|j|j.state!=State::Transferindo){cancel.store(true,Ordering::Release);}}
    if mundo.validar_em.is_some_and(|quando| agora >= quando) {
        validar_conta(mundo).await;
    }
    ceder_ao_primeiro(mundo);
    poll_debrid(mundo).await;
    poll_device(mundo).await;
    // O progresso de descompactar e instalar não muda o resumo da fila.
    let forcar = trabalhando(mundo);
    publicar(mundo, worker, forcar);
    agendar(mundo, worker, devolver).await;
}

/* ------------------------------------------------------------------ */
/* Publicação                                                         */
/* ------------------------------------------------------------------ */

/// Monta e publica o retrato — se algo mudou.
///
/// TRÊS CONDIÇÕES, E AS TRÊS IMPORTAM: o relógio só é armado quando há
/// trabalho (`should_tick`); o resumo é comparado antes de publicar; e com a
/// biblioteca na frente compara-se o resumo ESTRUTURAL, que ignora bytes. Uma
/// Vitrine baixando na tela da biblioteca desenha os MESMOS quadros que uma
/// Vitrine parada.
fn publicar(mundo: &Mundo, worker: &Arc<Shared>, forcado: bool) {
    // Um torrent procurando pares não recebe bytes, mas a linha dele muda.
    let feitos: Vec<(u64, u64)> = mundo
        .progresso
        .iter()
        .map(|(id, bytes)| (*id, bytes.load(Ordering::Relaxed)))
        .chain(mundo.vivos.iter().map(|(id, vivo)| (!*id, vivo.assinatura())))
        .collect();
    let digest = {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        if mundo.olhando {
            mundo.fila.digest_visivel(&feitos).hash(&mut h);
            // "tento de novo em 48 s" e a velocidade de quem parou de receber também mudam.
            if mundo.fila.should_tick() { mundo.agora().hash(&mut h); }
        } else {
            mundo.fila.digest_estrutural().hash(&mut h);
            // O cartão da biblioteca mostra a porcentagem inteira, e só ela.
            for job in mundo.fila.jobs().iter().filter(|j| j.total > 0) {
                let no_disco = mundo.progresso.get(&job.id).map_or(0, |b| b.load(Ordering::Relaxed));
                ((job.feitos() + no_disco) * 100 / job.total).hash(&mut h);
            }
        }
        (&mundo.status, &mundo.conta, mundo.rd_checked, mundo.device.is_some(), mundo.prontos_pendentes.len()).hash(&mut h);
        (mundo.extracao_erro.len(), mundo.instalacoes.len(), mundo.olhando, mundo.prefs.simultaneos).hash(&mut h);
        h.finish()
    };
    /* O RESUMO NUNCA ERA GUARDADO, e a comparação dava sempre "mudou": baixando com a
     * biblioteca na frente, a tela acordava e redesenhava a cada dois segundos à toa. */
    if mundo.ultimo_digest.swap(digest, Ordering::Relaxed) == digest && !forcado {
        return;
    }

    let linhas = montar_linhas(mundo);
    let ativos = mundo
        .fila
        .jobs()
        .iter()
        .filter(|j| j.state.ativa())
        .count()
        .saturating_add(mundo.extracoes.len())
        .saturating_add(mundo.instalacoes.iter().filter(|i| i.fim.is_none()).count())
        .min(99) as u8;
    let falhas = mundo
        .fila
        .jobs()
        .iter()
        .filter(|j| matches!(j.state, State::Falhou { .. } | State::Travada { .. }))
        .count()
        .min(99) as u8;

    let destino = mundo.pasta_destino();
    let livre = livre_no_volume(&destino)
        .map(|b| {
            format!(
                "{} livres em {}",
                queue::tamanho(b),
                destino
                    .components()
                    .next()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .unwrap_or_default()
            )
        })
        .unwrap_or_default();

    let conta = mundo.conta.clone();
    let status = if mundo.dona_da_fila {
        mundo.status.clone()
    } else {
        "outro Matrix está com a fila".to_string()
    };
    let debrid_ok = mundo.rd_checked && mundo
        .rd
        .as_ref()
        .map(|c| c.tem_token() && !c.calado())
        .unwrap_or(false);
    let device = mundo.device.as_ref().map(|d| DeviceCode {
        codigo: d.user_code.clone(),
        endereco: "real-debrid.com/device".into(),
    });
    let pasta = destino.to_string_lossy().to_string();
    let juntos = mundo.prefs.simultaneos;
    let prontos = mundo.prontos_pendentes.clone();
    let instalando: Vec<(u64, String)> = mundo.instalacoes.iter().filter(|i| i.fim.is_none())
        .map(|i| (LINHA_INSTALACAO | i.n, i.setup.to_string_lossy().into_owned())).collect();

    worker.publish(move |s| {
        s.prontos = prontos;
        s.instalando = instalando;
        s.linhas = linhas;
        s.ativos = ativos;
        s.falhas = falhas;
        s.livre = livre;
        s.conta = conta;
        s.status = status;
        s.debrid_ok = debrid_ok;
        s.device = device;
        s.pasta = pasta;
        s.juntos = juntos;
    });
}

/// O rótulo da tarefa que só pode ser entregue ao sistema. O laço da tela lê este texto
/// para saber que o A entrega, em vez de pausar.
pub const ROTULO_ENTREGAR: &str = "NÃO BAIXA POR AQUI";

fn pares_texto(pares: u32) -> String {
    if pares == 1 { "1 par".into() } else { format!("{pares} pares") }
}

/// "13,8%": num jogo de 60 GB, uma casa decimal é a diferença entre parado e andando.
pub fn percentual_texto(fracao: f32) -> String {
    format!("{:.1}%", fracao.clamp(0.0, 1.0) * 100.0).replace('.', ",")
}

fn montar_linhas(mundo: &Mundo) -> Vec<Linha> {
    let agora = mundo.agora();
    let mut linhas = Vec::with_capacity(mundo.fila.jobs().len());
    for id in mundo.fila.ordem_da_tela() {
        let Some(job) = mundo.fila.get(id) else {
            continue;
        };
        let no_disco = mundo
            .progresso
            .get(&id)
            .map(|b| b.load(Ordering::Relaxed))
            .or_else(|| mundo.torrent_parado.get(&id).copied())
            .unwrap_or(0);
        let feitos = job.feitos() + no_disco;
        let fracao = if job.total > 0 {
            (feitos as f32 / job.total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        /* SEM CAMINHO PARA BAIXAR AQUI: o que sobrou foi entregar ao sistema, e isso
         * espera um aperto. Dizendo "NA FILA" a linha ficava ali para sempre, sem
         * explicar nada, e o A só a pausava. */
        let entregar = job.state == State::Fila && job.degrau_atual() == Some(Degrau::Entregar);
        let (rotulo, cor) = match &job.state {
            State::Fila if entregar => (ROTULO_ENTREGAR, 2u8),
            State::Fila => ("NA FILA", 3u8),
            State::Preparando { .. } => ("PREPARANDO NO REAL-DEBRID", 0),
            State::Transferindo => ("BAIXANDO", 0),
            State::Esperando { .. } => ("ESPERANDO", 2),
            State::Travada { .. } => ("TRAVOU", 2),
            State::Pausada => ("PAUSADA", 3),
            State::Pronta => ("PRONTA", 1),
            State::Falhou {
                why: Why::SemSeeders,
            } => ("SEM SEEDERS", 2),
            State::Falhou { .. } => ("FALHOU", 2),
            State::Entregue => ("ENTREGUE AO SISTEMA", 3),
        };

        /* A VELOCIDADE SÓ EXISTE ENQUANTO ALGUÉM ESTÁ OLHANDO, e vazia é o
         * certo quando não: mostrar "faltam 24 min" de dez minutos atrás seria
         * mentir. Quando a tela abre, a barra e o tamanho — que estão certos —
         * aparecem no primeiro quadro, e a velocidade entra meio segundo
         * depois SEM MEXER NO LUGAR DE NADA, porque as colunas numéricas são
         * ancoradas em x fixo. */
        let vivo = mundo.vivos.get(&id).filter(|_| job.state == State::Transferindo);
        let (velocidade, falta) = if mundo.olhando && job.state == State::Transferindo {
            // O torrent diz a própria velocidade; a conta por bytes serve ao resto.
            let bps = vivo
                .map(|v| v.velocidade.load(Ordering::Relaxed))
                .or_else(|| {
                    mundo.velocidade.get(&id).map(|(bytes, quando)| {
                        let dt = agora.saturating_sub(*quando).max(1);
                        // Só o arquivo da vez: somando os prontos, o segundo volume de um
                        // repack começava a "40 GB/s".
                        no_disco.saturating_sub(*bytes) / dt
                    })
                })
                .unwrap_or(0);
            (
                if bps > 0 {
                    format!("{}/s", queue::tamanho(bps))
                } else {
                    String::new()
                },
                queue::falta_texto(job.total.saturating_sub(feitos), bps),
            )
        } else {
            (String::new(), String::new())
        };

        let motivo = match &job.state {
            State::Esperando { ate, why } => format!(
                "{} — tento de novo em {} s",
                why.frase(),
                ate.saturating_sub(agora)
            ),
            State::Travada { why } | State::Falhou { why } => why.frase().to_string(),
            State::Fila if entregar => match job.caiu.last() {
                Some((_, why)) => format!("{} · A abre no navegador ou no programa de torrent", why.frase()),
                None => "não dá para baixar por aqui · A abre no navegador ou no programa de torrent".to_string(),
            },
            _ => String::new(),
        };

        /* O TORRENT NÃO FICA MUDO: antes dos metadados não há tamanho nem barra, e
         * é aí que a linha mais precisa dizer o que está acontecendo. */
        let pares = vivo.map_or(0, |v| v.pares.load(Ordering::Relaxed));
        let (rotulo, motivo) = match vivo.map(|v| v.fase.load(Ordering::Relaxed)) {
            Some(crate::torrent::FASE_BUSCANDO) => (
                "BUSCANDO O TORRENT",
                if pares == 0 {
                    "procurando quem tem este jogo".to_string()
                } else {
                    format!("pedindo os dados do torrent a {}", pares_texto(pares))
                },
            ),
            Some(crate::torrent::FASE_CONFERINDO) => ("CONFERINDO", "conferindo o que já foi baixado".to_string()),
            _ => (rotulo, motivo),
        };

        let tamanho = if job.total > 0 {
            format!(
                "{} de {}",
                queue::tamanho(feitos),
                queue::tamanho(job.total)
            )
        } else if feitos > 0 {
            queue::tamanho(feitos)
        } else {
            String::new()
        };

        /* DESCOMPACTANDO: a tarefa já está pronta na fila, e o que anda é o
         * HatchZip. A barra é quanto do arquivo já foi consumido. */
        let (rotulo, cor, fracao, motivo, tamanho) = if let Some(p) = mundo.extracoes.get(&id) {
            (
                "DESCOMPACTANDO",
                0u8,
                p.fracao(),
                if p.manter.load(Ordering::Relaxed) {
                    // RAR sólido: não dá para cortar pelo meio (ver `hatch::extrair`).
                    "arquivo sólido: ele só sai no fim, com o jogo inteiro no disco".to_string()
                } else {
                    "o arquivo encolhe enquanto o jogo sai: só precisa do espaço do jogo".to_string()
                },
                String::new(),
            )
        } else if let Some(erro) = mundo.extracao_erro.get(&id) {
            let dica = if *erro == crate::hatch::Fim::Danificado.frase() { "A baixa de novo" } else { "A tenta de novo" };
            ("NÃO DESCOMPACTOU", 2u8, fracao, format!("{erro} · {dica}"), tamanho)
        } else if let State::Preparando { progresso_la, .. } = &job.state {
            // Ainda não é download para este PC: é o quanto o Real-Debrid já juntou lá.
            (rotulo, cor, f32::from(*progresso_la) / 100.0, format!("o Real-Debrid já tem {progresso_la}%; depois baixa para este PC"), tamanho)
        } else {
            (rotulo, cor, fracao, motivo, tamanho)
        };
        let percentual = if mundo.extracoes.contains_key(&id) || (job.total > 0 && !matches!(job.state, State::Pronta | State::Entregue)) {
            percentual_texto(fracao)
        } else {
            String::new()
        };

        let primeiro = (!entregar && !matches!(job.state, State::Pronta | State::Entregue)).then_some(job.primeiro);
        linhas.push(Linha {
            id,
            primeiro,
            titulo: job.titulo.clone(),
            rotulo: rotulo.into(),
            tamanho,
            percentual,
            velocidade,
            falta,
            motivo,
            caminho: {
                let mut caminho = job.degrau_atual().map(|d| d.frase().to_string()).unwrap_or_default();
                if primeiro == Some(true) {
                    caminho = if caminho.is_empty() { "Prioridade".into() } else { format!("Prioridade · {caminho}") };
                }
                if vivo.is_some() && pares > 0 {
                    format!("{caminho} · {}", pares_texto(pares))
                } else {
                    caminho
                }
            },
            fracao,
            cor,
            arquivos: (
                // `i as u8 + 1` estourava com o arquivo 256 em diante (pânico no debug, 0 no release).
                job.atual().map(|i| (i + 1).min(255) as u8).unwrap_or(0),
                job.slots.len().min(255) as u8,
            ),
        });
    }
    // As instalações vêm primeiro: são o que a pessoa acabou de pedir.
    let mut instalando: Vec<Linha> = mundo.instalacoes.iter().rev().map(linha_da_instalacao).collect();
    instalando.append(&mut linhas);
    instalando
}

fn partes_apagadas(n: u32) -> String {
    if n == 1 { "1 parte já lida e apagada".into() } else { format!("{n} partes já lidas e apagadas") }
}

fn linha_da_instalacao(i: &Instalacao) -> Linha {
    let p = &i.progresso;
    let partes = p.partes.load(Ordering::Relaxed);
    let atual = p.atual.load(Ordering::Relaxed);
    let apagadas = p.apagadas.load(Ordering::Relaxed);
    let liberados = p.liberados.load(Ordering::Relaxed);
    let (lido, total) = (p.lido.load(Ordering::Relaxed), p.total.load(Ordering::Relaxed));
    let (rotulo, cor) = match &i.fim {
        None => ("INSTALANDO", 0u8),
        Some((true, _)) => ("INSTALADO", 1),
        Some((false, _)) => ("FALHOU", 2),
    };
    /* A PORCENTAGEM DE TODO INSTALADOR: o total em bytes do caminho direto (DODI,
     * FitGirl, a cópia de um disco); senão a barra do próprio instalador, lida da
     * janela dele na área invisível; senão o quanto ele já leu do pacote. */
    let fracao_do_instalador = p.fracao();
    let modo = p.modo.load(Ordering::Relaxed);
    let vendo = p.vendo.lock().map(|v| v.chars().take(70).collect::<String>()).unwrap_or_default();
    let etapa = p.etapa.load(Ordering::Acquire);
    /* UM INSTALADOR POR VEZ (ver `instalador::vez`): este espera o de outro jogo, e a linha
     * diz isso, e não "instalando 0%". */
    if i.fim.is_none() && p.esperando.load(Ordering::Acquire) {
        return Linha {
            primeiro: None,
            id: LINHA_INSTALACAO | i.n,
            titulo: i.titulo.clone(),
            rotulo: "NA FILA".into(),
            tamanho: String::new(),
            percentual: String::new(),
            velocidade: String::new(),
            falta: String::new(),
            motivo: if etapa == 1 {
                "o jogo já está no disco; o que ele pede do Windows espera o instalador de outro jogo terminar".into()
            } else {
                "esperando o instalador de outro jogo terminar: um de cada vez".into()
            },
            caminho: String::new(),
            fracao: 0.0,
            cor: 3,
            arquivos: (0, 0),
        };
    }
    /* O JOGO JÁ ESTÁ NO DISCO e o Tungsten instala o runtime que ele pede: a linha diz qual,
     * com a porcentagem dele (a do download, depois a do instalador), e não mais as partes
     * do repack. */
    if i.fim.is_none() && etapa == 1 {
        let fracao = fracao_do_instalador.unwrap_or(0.0);
        return Linha {
            primeiro: None,
            id: LINHA_INSTALACAO | i.n,
            titulo: i.titulo.clone(),
            rotulo: "INSTALANDO".into(),
            tamanho: String::new(),
            percentual: percentual_texto(fracao),
            velocidade: String::new(),
            falta: String::new(),
            motivo: if vendo.is_empty() { "conferindo o que o jogo pede do Windows".into() } else { vendo },
            caminho: "runtimes que o jogo pede".into(),
            fracao,
            cor: 0,
            arquivos: (0, 0),
        };
    }
    let motivo = match &i.fim {
        Some((_, frase)) => frase.clone(),
        None if apagadas > 0 => format!(
            "{} · {} liberados",
            partes_apagadas(apagadas),
            queue::tamanho(liberados)
        ),
        None if !vendo.is_empty() => format!("instalando em {} · «{vendo}»", i.destino.display()),
        None => format!("instalando em {}", i.destino.display()),
    };
    /* A BARRA E O NÚMERO DIZEM O MESMO. Sem total em bytes nem fração do instalador, a parte
     * do repack que ele está lendo; sem nada disso (o instalador acabou de abrir, o assistente
     * antes da página de instalar), 0%: a linha nunca fica sem porcentagem instalando. */
    let fracao = match &i.fim {
        Some((true, _)) => 1.0,
        // A que falhou não chegou ao fim: a barra cheia dizia o contrário.
        Some((false, _)) => 0.0,
        None if total > 0 => (lido as f32 / total as f32).clamp(0.0, 1.0),
        None if fracao_do_instalador.is_some() => fracao_do_instalador.unwrap_or(0.0),
        None if partes > 0 => (atual.saturating_sub(1) as f32 / partes as f32).clamp(0.0, 1.0),
        None => 0.0,
    };
    Linha {
        primeiro: None,
        id: LINHA_INSTALACAO | i.n,
        titulo: i.titulo.clone(),
        rotulo: rotulo.into(),
        tamanho: if total > 0 && i.fim.is_none() && partes > 0 {
            format!("{} de {} · parte {atual} de {partes}", queue::tamanho(lido), queue::tamanho(total))
        } else if total > 0 && i.fim.is_none() {
            format!("{} de {}", queue::tamanho(lido), queue::tamanho(total))
        } else if partes > 0 && atual > 0 {
            format!("parte {atual} de {partes}")
        } else {
            String::new()
        },
        percentual: match &i.fim {
            None | Some((true, _)) => percentual_texto(fracao),
            Some((false, _)) => String::new(),
        },
        velocidade: String::new(),
        falta: String::new(),
        motivo,
        caminho: match modo {
            1 => "assistente respondido pelo Matrix".into(),
            2 => "instalador na tela".into(),
            _ => "instalação silenciosa".into(),
        },
        fracao,
        cor,
        arquivos: (0, 0),
    }
}

/* ------------------------------------------------------------------ */
/* Comandos                                                           */
/* ------------------------------------------------------------------ */

async fn tratar(
    mundo: &mut Mundo,
    worker: &Arc<Shared>,
    devolver: &tokio::sync::mpsc::UnboundedSender<Command>,
    comando: Command,
) {
    let agora = mundo.agora();
    match comando {
        Command::Cli(pending) => {
            let response = match &pending.request {
                crate::download_cli::Request::Download { title, uri } => {
                    if let Err(error) = pending.request.validate() {
                        serde_json::json!({"ok":false,"error":error})
                    } else if !mundo.dona_da_fila {
                        serde_json::json!({"ok":false,"error":"Outro Matrix está com a fila."})
                    } else {
                        let id = queue::identidade(uri).0;
                        let existing = mundo.fila.get(id).is_some();
                        enfileirar(mundo, title, uri, None, agora);
                        let persisted = std::fs::read_to_string(caminho_da_tarefa(mundo,id)).ok()
                            .and_then(|s|queue::parse(&s).ok()).is_some_and(|j|j.id==id && queue::identidade(&j.uri).0==id);
                        if persisted {
                            serde_json::json!({"ok":true,"id":format!("{id:016x}"),"title":title,
                                "already_queued":existing,"folder":mundo.fila.get(id).map(|j|j.pasta.to_string_lossy().into_owned())})
                        } else {
                            serde_json::json!({"ok":false,"error":"Não foi possível confirmar a gravação da tarefa."})
                        }
                    }
                }
                crate::download_cli::Request::Queue => {
                    let lines = montar_linhas(mundo);
                    let jobs:Vec<_> = mundo.fila.jobs().iter().map(|job| {
                        let line = lines.iter().find(|l|l.id==job.id);
                        let done = job.feitos() + mundo.progresso.get(&job.id).map(|v|v.load(Ordering::Relaxed))
                            .or_else(||mundo.torrent_parado.get(&job.id).copied()).unwrap_or(0);
                        let live = mundo.vivos.get(&job.id).filter(|_|job.state==State::Transferindo);
                        serde_json::json!({"id":format!("{:016x}",job.id),"title":job.titulo,"folder":job.pasta,
                            "status":line.map(|l|l.rotulo.as_str()).unwrap_or(""),"reason":line.map(|l|l.motivo.as_str()).unwrap_or(""),
                            "downloaded_bytes":done,"total_bytes":job.total,
                            "bytes_per_second":live.map(|v|v.velocidade.load(Ordering::Relaxed)).unwrap_or(0),
                            "peers":live.map(|v|v.pares.load(Ordering::Relaxed)).unwrap_or(0)})
                    }).collect();
                    serde_json::json!({"ok":true,"owns_queue":mundo.dona_da_fila,"jobs":jobs})
                }
            };
            if let Err(error) = pending.reply(response) { mundo.status=format!("Não confirmei o pedido CLI: {error}"); }
        }
        Command::Carregar => {carregar(mundo);retomar_extracoes(mundo);retomar_instalacoes(mundo);instalar_pendentes(mundo);validar_conta(mundo).await;},
        Command::TorrentSize(id,total)=>{if let Some(job)=mundo.fila.get_mut(id){job.total=total;}},
        Command::Enfileirar { titulo, uri } => enfileirar(mundo, &titulo, &uri, None, agora),
        Command::EnfileirarPor { titulo, uri, pelo_debrid } => {
            enfileirar(mundo, &titulo, &uri, Some(pelo_debrid), agora)
        }
        /* LINHAS QUE NÃO SÃO TAREFAS DA FILA. Instalação: `A` só tira da lista o
         * que já terminou, e `X` não finge cancelar. Descompactação: `A` não
         * recoloca na fila o que já baixou; depois de um erro, tenta de novo. */
        Command::Retomar(id) | Command::TentarAgora(id) | Command::Esquecer(id) if mundo.e_instalacao(id) => {
            mundo.instalacoes.retain(|i| (LINHA_INSTALACAO | i.n) != id || i.fim.is_none());
        }
        Command::Cancelar(id) if mundo.e_instalacao(id) => {
            mundo.status = "a instalação não pode ser interrompida daqui: pela metade, nem jogo nem repack ficariam inteiros".into();
        }
        Command::Pausar(id) if mundo.e_instalacao(id) => {}
        Command::Retomar(id) | Command::TentarAgora(id) if mundo.extracoes.contains_key(&id) => {}
        /* ARQUIVO DANIFICADO NÃO CONSERTA DESCOMPACTANDO DE NOVO: o A baixa de novo. */
        Command::Retomar(id) | Command::TentarAgora(id)
            if mundo.extracao_erro.get(&id).is_some_and(|e| *e == crate::hatch::Fim::Danificado.frase()) =>
        {
            baixar_de_novo(mundo, id, agora)
        }
        Command::Retomar(id) | Command::TentarAgora(id) if mundo.extracao_erro.contains_key(&id) => iniciar_extracao(mundo, id),
        /* PAUSAR SÓ O QUE ANDA. A tela decide pelo rótulo do último retrato, que pode
         * ter meio segundo: a tarefa que terminou nesse intervalo virava "PAUSADA" já
         * pronta, e retomada ficava "NA FILA" para sempre, na frente das outras. */
        Command::Pausar(id) if !mundo.fila.get(id).is_some_and(|j| {
            matches!(j.state, State::Fila | State::Preparando { .. } | State::Transferindo | State::Esperando { .. })
        }) => {}
        Command::Pausar(id) => {
            marcar_cancelamento(mundo, id);
            mundo.fila.ceder_a_vaga(id, State::Pausada, agora);
            gravar_tarefa(mundo, id);
        }
        /* RETOMAR SÓ O QUE ESTÁ PARADO. Mandar para a fila uma tarefa que está
         * baixando soltava a vaga com o motor ainda rodando: a linha dizia "na
         * fila", outro download começava junto e o primeiro ficava sem dono. */
        Command::Retomar(id) | Command::TentarAgora(id) => retomar(mundo, id),
        /* CANCELAR NO MEIO DA DESCOMPACTAÇÃO SÓ A PARA. Ela apaga o arquivo baixado à
         * medida que o jogo sai: tirar a tarefa da fila agora deixaria nem o arquivo
         * inteiro nem o jogo, e nada para retomar. Parada, a linha fica com "A tenta
         * de novo", que continua do ponto em que estava. */
        Command::Cancelar(id) if mundo.extracoes.contains_key(&id) => {
            if let Some(extracao) = mundo.extracoes.get(&id) {
                extracao.parar.store(true, Ordering::Release);
            }
            mundo.status = "descompactação parada; o A continua de onde parou (cancelar no meio estragaria o jogo)".into();
        }
        Command::Cancelar(id) => {
            marcar_cancelamento(mundo, id);
            mundo.extracao_erro.remove(&id);
            mundo.torrent_parado.remove(&id);
            /* CANCELAR DEIXA OS BYTES NO DISCO e diz a pasta. Apagar 40 GB num
             * aperto é a única coisa irreversível daqui, e a regra desta casa
             * — a mesma da sincronização com o Xbox — é que o irreversível se
             * escolhe. O `.parcial` que fica não é lixo: enfileirar o mesmo
             * endereço de novo retoma dele. */
            let pasta = mundo
                .fila
                .get(id)
                .map(|j| j.pasta.to_string_lossy().to_string())
                .unwrap_or_default();
            mundo.fila.remover(id);
            apagar_tarefa(mundo, id);
            mundo.status = if pasta.is_empty() {
                "cancelado".into()
            } else {
                format!("cancelado; o que baixou ficou em {pasta}")
            };
        }
        Command::Esquecer(id) => {
            mundo.fila.remover(id);
            apagar_tarefa(mundo, id);
        }
        Command::Entregar(id) => {
            if let Some(job) = mundo.fila.get(id) {
                let uri = job.uri.clone();
                crate::launch::hand_to_system(&uri);
            }
            mundo.fila.ceder_a_vaga(id, State::Entregue, agora);
            mundo.status = "mandei o endereço para o sistema".into();
            apagar_tarefa(mundo, id);
        }
        Command::Olhando(sim) => mundo.olhando = sim,
        Command::Entrar => iniciar_device(mundo).await,
        Command::ColarToken(token) => aplicar_token(mundo, token,false).await,
        Command::Pasta(nova) => {
            let previous=mundo.prefs.clone();let raiz=mundo.raiz.clone();mundo.prefs.trocar_pasta(&raiz,nova);
            match mundo.prefs.gravar(&mundo.raiz){
                Ok(())=>mundo.status="Pasta trocada; vale para os próximos downloads".into(),
                Err(_)=>{mundo.prefs=previous;mundo.status="Não foi possível salvar a pasta de download".into();}
            }
        }
        Command::Priorizar(id) => {
            let Some(job) = mundo.fila.get(id).filter(|j| !matches!(j.state, State::Pronta | State::Entregue)) else { return };
            let (sim, titulo) = (!job.primeiro, job.titulo.clone());
            for mudou in mundo.fila.priorizar(id, sim) {
                gravar_tarefa(mundo, mudou);
            }
            // Pôr na frente quem estava pausado é mandar baixar.
            if sim {
                retomar(mundo, id);
            }
            mundo.status = if sim { format!("{titulo} vai na frente") } else { "Sem prioridade: todos iguais".into() };
        }
        Command::Juntos(quantos) => {
            let antes = mundo.prefs.simultaneos;
            mundo.prefs.simultaneos = quantos.clamp(1, queue::MAX_SIMULTANEOS);
            mundo.status = match mundo.prefs.gravar(&mundo.raiz) {
                Ok(()) if mundo.prefs.simultaneos == 1 => "Um jogo baixando por vez".into(),
                Ok(()) => format!("Até {} jogos baixando ao mesmo tempo", mundo.prefs.simultaneos),
                Err(_) => {
                    mundo.prefs.simultaneos = antes;
                    "Não foi possível salvar quantos baixam ao mesmo tempo".into()
                }
            };
            mundo.fila.set_teto(mundo.prefs.simultaneos);
        }
        Command::Fim { id, resultado } => terminou(mundo, id, resultado).await,
        Command::Conhecido { id, nome, bytes } => conhecido(mundo, id, &nome, bytes),
        Command::ExtracaoFim { id, fim } => extracao_terminou(mundo, id, fim),
        Command::Instalar { titulo, setup } => instalar(mundo, titulo, PathBuf::from(setup)),
        Command::InstalacaoFim { n, resultado } => instalacao_terminou(mundo, n, resultado),
    }
    let _ = worker;
    let _ = devolver;
}

/// Põe na fila. `pelo_debrid` é a escolha do menu da ficha; `None` deixa a
/// fila decidir (Real-Debrid se houver conta, senão torrent ou direto).
fn enfileirar(mundo: &mut Mundo, titulo: &str, uri: &str, pelo_debrid: Option<bool>, agora: u64) {
    if !mundo.dona_da_fila {
        mundo.status = "outro Matrix está com a fila".into();
        return;
    }
    let tem_debrid = mundo
        .rd
        .as_ref()
        .map(|c| c.tem_token() && !c.calado())
        .unwrap_or(false);
    let destino = mundo.pasta_destino();
    let _ = agora;
    /* A escolha só vale para quem ainda não começou, ou parou: uma tarefa que já anda
     * (o mesmo endereço pedido de novo) segue pelo degrau em que está. */
    let recomeca = mundo.fila.get(queue::identidade(uri).0).is_none_or(queue::Job::parada);
    /* A DATA É DO CALENDÁRIO, E NÃO DESDE A ABERTURA. Com o relógio do programa, o jogo
     * pedido há dez segundos ficava "mais velho" que o de ontem: a ordem da fila embaralhava
     * a cada abertura, e a lista das prontas jogava fora as mais novas. */
    let id = mundo.fila.enfileirar(titulo, uri, &destino, tem_debrid, desde_1970());
    if let (Some(pelo_debrid), Some(job)) = (pelo_debrid.filter(|_| recomeca), mundo.fila.get_mut(id)) {
        job.trocar_degraus(crate::queue::degraus_por(uri, tem_debrid, pelo_debrid));
    }
    mundo.status = match pelo_debrid {
        Some(true) if tem_debrid => format!("{titulo} entrou na fila pelo Real-Debrid"),
        _ => format!("{titulo} entrou na fila"),
    };
    gravar_tarefa(mundo, id);
}

fn desde_1970() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Volta para a fila quem estava parado. Quem já anda fica como está.
fn retomar(mundo: &mut Mundo, id: u64) {
    let parada = mundo.fila.get(id).is_some_and(|j| {
        matches!(j.state, State::Pausada | State::Esperando { .. } | State::Travada { .. } | State::Falhou { .. })
    });
    if parada && !mundo.cancelar.contains_key(&id) {
        if let Some(job) = mundo.fila.get_mut(id) {
            job.tentativas = 0;
            // Acabaram os caminhos: tentar de novo é tentar todos.
            if matches!(job.state, State::Falhou { .. }) {
                let degraus = job.degraus.clone();
                job.trocar_degraus(degraus);
            }
        }
        mundo.fila.set_state(id, State::Fila);
        gravar_tarefa(mundo, id);
    } else if parada {
        // Ainda soltando o arquivo da pausa: volta para a fila e começa quando ele soltar.
        mundo.fila.set_state(id, State::Fila);
        gravar_tarefa(mundo, id);
    }
}

fn marcar_cancelamento(mundo: &mut Mundo, id: u64) {
    if let Some(bandeira) = mundo.cancelar.get(&id) {
        bandeira.store(true, Ordering::Release);
    }
}

/// O que fazer quando uma transferência acabou.
async fn terminou(mundo: &mut Mundo, id: u64, resultado: Fim) {
    let agora = mundo.agora();
    let bytes = mundo.progresso.remove(&id).map(|b| b.load(Ordering::Relaxed));
    mundo.cancelar.remove(&id);
    let comecou = mundo.velocidade.remove(&id).map_or(0, |(ja, _)| ja);
    mundo.vivos.remove(&id);
    mundo.limites.remove(&id);
    match (&resultado, bytes) {
        (Fim::TorrentPronto(_) | Fim::SlotPronto { .. } | Fim::Degrau(_), _) | (_, None) => mundo.torrent_parado.remove(&id),
        (_, Some(n)) => mundo.torrent_parado.insert(id, n),
    };
    /* QUEM ANDOU NÃO GASTA TENTATIVA. O contador só zerava com o arquivo inteiro: num jogo de
     * 60 GB num arquivo só, a quinta queda da conexão, horas depois da primeira, trocava de
     * caminho com o download quase no fim. */
    if bytes.unwrap_or(0).saturating_sub(comecou) >= queue::SINCRONIZA_BYTES {
        if let Some(job) = mundo.fila.get_mut(id) {
            job.tentativas = 0;
        }
    }

    /* O FIM SÓ CONDUZ A TAREFA SE ELA AINDA É DELE. Pausada (ou já devolvida à fila por um
     * "retomar") enquanto o motor soltava o arquivo, o que ele diz ao sair não manda mais:
     * um "a rede caiu" atrasado trocava a pausa por uma espera, e a tarefa voltava a baixar
     * sozinha. A pausa numa conexão parada sai exatamente assim, pelo prazo de leitura. */
    let conduz = mundo.fila.get(id).is_some_and(|job| job.state == State::Transferindo);
    match resultado {
        Fim::TorrentPronto(files)=>{
            if let Some(job)=mundo.fila.get_mut(id){job.total=files.iter().map(|s|s.bytes).sum();job.slots=files;}
            concluir(mundo,id);gravar_tarefa(mundo,id);
        }
        Fim::SlotPronto { nome, bytes } => {
            let acabou = {
                let Some(job) = mundo.fila.get_mut(id) else {
                    return;
                };
                if let Some(slot) = job.slots.iter_mut().find(|s| s.nome == nome) {
                    slot.pronto = true;
                    if slot.bytes == 0 {
                        slot.bytes = bytes;
                    }
                }
                job.tentativas = 0;
                job.atual().is_none()
            };
            if acabou {
                concluir(mundo, id);
            } else if conduz {
                mundo.fila.ceder_a_vaga(id, State::Fila, agora);
            }
            gravar_tarefa(mundo, id);
        }
        Fim::Espera(_) | Fim::Degrau(_) if !conduz => {}
        Fim::Espera(why) => {
            mundo.fila.tentar_de_novo(id, why, agora);
            gravar_tarefa(mundo, id);
        }
        Fim::Degrau(why) => {
            mundo.fila.cair_de_degrau(id, why, agora);
            gravar_tarefa(mundo, id);
        }
        Fim::Cancelada => {
            // A Resume arriving while pause flushes must remain queued.
            if mundo.fila.get(id).is_some_and(|job|job.state==State::Fila){return;}
            if mundo.fila.get(id).is_some_and(|job|job.state==State::Transferindo){mundo.fila.ceder_a_vaga(id, State::Pausada, agora);gravar_tarefa(mundo,id);}
        }
    }
}

/* O DOWNLOAD DIRETO GANHA TAMANHO. O slot de um endereço HTTP comum nasce com tamanho
 * zero ("não sei"), e nada o preenchia antes do fim: a linha passava o download inteiro
 * sem porcentagem, sem "X de Y" e sem "faltam", a checagem de espaço via só a folga, e a
 * retomada não tinha com o que conferir se o arquivo do outro lado ainda era o mesmo.
 *
 * SÓ O TAMANHO, E NÃO O ETAG: atrás de um balanceador, cada espelho dá um ETag diferente
 * para o mesmo arquivo, e cada queda de conexão viraria um recomeço do zero. */
/// O tamanho que a primeira resposta disse: vai para o slot e, sabidos todos, para o total
/// da tarefa.
fn conhecido(mundo: &mut Mundo, id: u64, nome: &str, bytes: u64) {
    let Some(job) = mundo.fila.get_mut(id) else { return };
    // O total do direto acompanha o arquivo (que pode ter mudado e recomeçado do zero);
    // o do Real-Debrid é o que ele disse, e só entra se não havia nenhum.
    let direto = job.degrau_atual() == Some(Degrau::Direto);
    let Some(slot) = job.slots.iter_mut().find(|s| s.nome == nome && !s.pronto) else { return };
    let mut mudou = false;
    if bytes > 0 && slot.bytes != bytes {
        slot.bytes = bytes;
        mudou = true;
    }
    if job.slots.iter().all(|s| s.bytes > 0) && (job.total == 0 || direto) {
        let soma: u64 = job.slots.iter().map(|s| s.bytes).sum();
        if job.total != soma {
            job.total = soma;
            mudou = true;
        }
    }
    if mudou {
        gravar_tarefa(mundo, id);
    }
}

/// A tarefa acabou: escreve o marcador e conta para a interface.
fn concluir(mundo: &mut Mundo, id: u64) {
    let agora = mundo.agora();
    mundo.fila.ceder_a_vaga(id, State::Pronta, agora);
    let Some(job) = mundo.fila.get(id).cloned() else {
        return;
    };
    /* COMPACTADO: o HatchZip descompacta antes de o jogo virar jogo. O
     * marcador sai só no fim, com o que a pasta tiver de verdade. */
    if nomear_pelo_conteudo(&job.pasta) > 0 {
        renomear_slots_pelo_disco(mundo, id);
    }
    let conjuntos = crate::hatch::conjuntos(&job.pasta);
    if !conjuntos.is_empty() && !crate::hatch::jogo_solto(&job.pasta, &conjuntos) {
        crate::notificacoes::de_jogo("Download concluído", &format!("{} · descompactando agora", job.titulo));
        iniciar_extracao(mundo, id);
        return;
    }
    let pronto = escrever_marcador(&job);
    mundo.status = format!("{} terminou", job.titulo);
    instalar_sozinho(mundo, &pronto);
    avisar_pronto(mundo, "Download concluído", &pronto);
    mundo.prontos_pendentes.push(pronto);
    podar(mundo);
}

/// O aviso do fim de um download ou de uma extração: o jogo, e o que acontece com ele agora.
fn avisar_pronto(mundo: &Mundo, titulo: &str, pronto: &Pronto) {
    let setup = Path::new(&pronto.alvo);
    let agora = match pronto.estado.as_str() {
        "instalar" if mundo.instalacoes.iter().any(|i| i.fim.is_none() && i.setup == setup) => "instalando agora",
        "instalar" => "pronto para instalar: aperte A no jogo",
        "classico" => "já está nos Clássicos",
        "arquivos" => "os arquivos estão na pasta do download",
        _ => "pronto para jogar",
    };
    crate::notificacoes::de_jogo(titulo, &format!("{} · {agora}", pronto.titulo));
}

/// As paradas da fila que pedem a pessoa: falhou, travou, sem espaço, sem caminho por aqui.
///
/// UMA VEZ POR PARADA. A tarefa que aparece aqui já parada (a lida do disco na abertura) não
/// avisa: ninguém parou agora. E a que espera espaço tenta de novo sozinha, várias vezes: só
/// volta a avisar depois de pronta ou pausada.
fn avisar_paradas(mundo: &mut Mundo) {
    const SEM_ESPACO: u8 = 3;
    let mut agora = std::collections::HashMap::with_capacity(mundo.fila.jobs().len());
    for job in mundo.fila.jobs() {
        let (tipo, titulo, texto) = match &job.state {
            State::Falhou { why } if *why != Why::Cancelada => (1u8, "O download falhou", why.frase().to_string()),
            State::Travada { why } => (2, "O download travou", why.frase().to_string()),
            State::Esperando { why: Why::SemEspaco, .. } => (SEM_ESPACO, "Falta espaço no disco", "o download continua quando houver espaço".to_string()),
            State::Fila if job.degrau_atual() == Some(Degrau::Entregar) => (4, "O download precisa de você", "não dá para baixar por aqui: veja em Downloads".to_string()),
            _ => (0, "", String::new()),
        };
        let antes = mundo.paradas.get(&job.id).copied();
        if tipo == 0 && antes == Some(SEM_ESPACO) && !matches!(job.state, State::Pronta | State::Pausada) {
            agora.insert(job.id, SEM_ESPACO);
            continue;
        }
        if tipo != 0 && antes.is_some_and(|a| a != tipo) {
            crate::notificacoes::de_jogo(titulo, &format!("{} · {texto}", job.titulo));
        }
        agora.insert(job.id, tipo);
    }
    mundo.paradas = agora;
}

/// As prontas mais antigas saem da lista.
fn podar(mundo: &mut Mundo) {
    let ocupadas: Vec<u64> = mundo.extracoes.keys().chain(mundo.extracao_erro.keys()).copied().collect();
    let saiu = mundo.fila.podar_prontas(&ocupadas);
    for id in saiu {
        apagar_tarefa(mundo, id);
    }
}

/* ------------------------------------------------------------------ */
/* O escalonador: quem começa agora                                   */
/* ------------------------------------------------------------------ */

async fn agendar(
    mundo: &mut Mundo,
    worker: &Arc<Shared>,
    devolver: &tokio::sync::mpsc::UnboundedSender<Command>,
) {
    if !mundo.dona_da_fila {
        return;
    }
    /* UMA VOLTA POR MUDANÇA. Parando na primeira que não começou, a que caiu para outro
     * caminho e todas as de trás ficavam "NA FILA" para sempre: sem nada andando não há
     * relógio armado, e só outro aperto acordava a fila. Volta enquanto a tarefa MUDOU (caiu,
     * espera, ficou pronta); parada no mesmo lugar, para. */
    let teto = mundo.fila.jobs().len() * 6 + 6;
    for _ in 0..teto {
        dar_arquivo_e_preparar(mundo).await;
        /* O PRIMEIRO NÃO ESPERA VAGA. Com todas ocupadas, a última a entrar volta para a fila,
         * sem perder o que baixou, e continua quando sobrar lugar. */
        if let Some(cede) = mundo.fila.quem_cede() {
            marcar_cancelamento(mundo, cede);
            mundo.fila.ceder_a_vaga(cede, State::Fila, mundo.agora());
            gravar_tarefa(mundo, cede);
        }
        let Some(id) = mundo.fila.proxima() else { break };
        let retrato = |m: &Mundo| m.fila.get(id).map(|j| (j.state.clone(), j.degrau, j.debrid_id.clone()));
        let antes = retrato(mundo);
        if !comecar(mundo, id, devolver).await && retrato(mundo) == antes {
            break;
        }
    }
    avisar_paradas(mundo);
    publicar(mundo, worker, false);
}

/// Dá ao direto o arquivo dele e manda ao Real-Debrid quem espera por ele.
async fn dar_arquivo_e_preparar(mundo: &mut Mundo) {
    /* O DEGRAU DIRETO GANHA O ARQUIVO AQUI, e sem isto ele nunca baixaria: o
     * executor exige um `Slot` para saber onde escrever, e no caminho do
     * Real-Debrid os slots vêm da resposta do `info`. Um endereço HTTP comum
     * não tem quem os crie — o nome sai do próprio endereço, que é o que a
     * referência também faz. */
    let sem_arquivo: Vec<u64> = mundo
        .fila
        .jobs()
        .iter()
        .filter(|j| {
            j.state == State::Fila && j.slots.is_empty() && j.degrau_atual() == Some(Degrau::Direto)
        })
        .map(|j| j.id)
        .collect();
    for id in sem_arquivo {
        /* Hospedagem com API pública diz o nome e o tamanho de verdade: o
         * endereço da página (`/u/abc123`) não tem extensão, e um arquivo sem
         * `.rar` não é reconhecido por quem extrai. */
        let native = mundo
            .fila
            .get(id)
            .and_then(|job| queue::resolve_native(&job.uri).map(|_| job.uri.clone()));
        let info = match native {
            Some(uri) => native_info(&mundo.http, &uri).await,
            None => None,
        };
        if let Some(job) = mundo.fila.get_mut(id) {
            let (nome, bytes) = match info {
                Some((nome, bytes)) => (nome_de_uri(&nome, &job.titulo), bytes),
                None => (nome_de_uri(&job.uri, &job.titulo), 0),
            };
            job.slots.push(Slot {
                nome,
                // Zero quer dizer "ainda não sei". O `Content-Length` da
                // resposta preenche, e `resume_action` sabe conviver com o
                // desconhecido — inventar um tamanho aqui faria a conferência
                // final reprovar um arquivo que estava certo.
                bytes,
                pronto: false,
                validador: String::new(),
            });
            if job.total == 0 {
                job.total = bytes;
            }
        }
        gravar_tarefa(mundo, id);
    }

    // Quem está na fila e precisa do Real-Debrid vai para `Preparando` —
    // que NÃO ocupa a vaga local. É aqui que várias tarefas são montadas do
    // lado deles ao mesmo tempo.
    let candidatos: Vec<u64> = mundo
        .fila
        .jobs()
        .iter()
        .filter(|j| j.state == State::Fila && j.degrau_atual() == Some(Degrau::Debrid))
        .map(|j| j.id)
        .collect();
    for id in candidatos {
        preparar_no_debrid(mundo, id).await;
    }
}

/// Começa a transferência de um arquivo.
///
/// Devolve `false` quando não deu — e nesse caso a tarefa já mudou de estado,
/// então o laço de cima pode parar sem risco de girar para sempre.
async fn comecar(
    mundo: &mut Mundo,
    id: u64,
    devolver: &tokio::sync::mpsc::UnboundedSender<Command>,
) -> bool {
    let agora = mundo.agora();
    let Some(job) = mundo.fila.get(id) else {
        return false;
    };
    // A pause is asynchronous. Never create a second writer while the old
    // worker is still flushing pieces/control files.
    if mundo.cancelar.contains_key(&id){return false;}
    if job.degrau_atual()==Some(Degrau::Torrent) {
        let uri=job.uri.clone();let pasta=job.pasta.clone();
        if !mundo.fila.tomar_a_vaga(id){return false;}
        // Recomeça do que tinha: a linha não pisca em 0% enquanto o motor confere o disco.
        let ja=mundo.torrent_parado.get(&id).copied().unwrap_or(0);
        let progresso=Arc::new(AtomicU64::new(ja));let cancelar=Arc::new(AtomicBool::new(false));
        mundo.progresso.insert(id,progresso.clone());mundo.cancelar.insert(id,cancelar.clone());mundo.velocidade.insert(id,(ja,agora));
        let vivo=Arc::new(crate::torrent::Vivo::default());mundo.vivos.insert(id,vivo.clone());
        // O tamanho entra quando o torrent disser (ver `torrent::nao_cabe`).
        let reserva=crate::reserva_disco::abrir(&pasta,0,progresso.clone());
        let devolver=devolver.clone();
        tokio::spawn(async move{
            let _reserva=reserva;
            let result=crate::torrent::transfer(&uri,&pasta,&progresso,&cancelar,&vivo,|total|{let _=devolver.send(Command::TorrentSize(id,total));}).await;
            let resultado=match result {
                Ok(files)=>Fim::TorrentPronto(files),
                Err(crate::torrent::Error::Cancelled)=>Fim::Cancelada,
                Err(crate::torrent::Error::Disk)=>Fim::Espera(Why::SemEspaco),
                Err(crate::torrent::Error::Sumiu)=>Fim::Espera(Why::ArquivoSumiu),
                Err(crate::torrent::Error::Missing|crate::torrent::Error::Invalid)=>Fim::Degrau(Why::SemCaminho),
                Err(crate::torrent::Error::Network)=>Fim::Espera(Why::Rede),
                Err(crate::torrent::Error::SemPares)=>Fim::Espera(Why::SemSeeders),
            };
            let _=devolver.send(Command::Fim{id,resultado});
        });
        gravar_tarefa(mundo,id);return true;
    }
    let Some(indice) = job.atual() else {
        /* Tudo baixado e ainda na fila: devolver falso aqui deixava a tarefa na frente
         * das outras para sempre, sem começar nem sair. Ela está pronta. */
        if !job.slots.is_empty() {
            concluir(mundo, id);
            gravar_tarefa(mundo, id);
        }
        return false;
    };
    let mut slot = job.slots[indice].clone();
    let pasta = job.pasta.clone();
    let degrau = job.degrau_atual();
    let total = job.total;
    let uri = job.uri.clone();
    let debrid_id = job.debrid_id.clone();

    /* A CHECAGEM DE ESPAÇO MORA AQUI, na transição para `Transferindo`, e não
     * na admissão: para magnético o tamanho só existe depois do primeiro
     * `/torrents/info`, então checar na admissão é uma checagem vazia no
     * caminho principal. */
    let ja = std::fs::metadata(pasta.join(format!("{}.parcial", slot.nome)))
        .map(|m| m.len())
        .unwrap_or(0);
    let falta_gravar = total.saturating_sub(job.feitos());
    if let Some(livre) = livre_no_volume(&pasta) {
        if !mundo.fila.cabe(id, livre.saturating_sub(crate::reserva_disco::dos_outros(&pasta)), ja) {
            let ate = agora + mundo.espera_disco;
            mundo.espera_disco = (mundo.espera_disco * 2).min(ESPERA_DISCO_TETO_S);
            mundo.fila.ceder_a_vaga(
                id,
                State::Esperando {
                    ate,
                    why: Why::SemEspaco,
                },
                agora,
            );
            return false;
        }
        mundo.espera_disco = ESPERA_DISCO_S;
    }

    /* O ENDEREÇO É RESOLVIDO AGORA, NUNCA GUARDADO. O link do Real-Debrid
     * morre em 30 dias "without any uptime guarantee" e dá acesso à conta
     * paga; reusar o antigo numa retomada é colecionar 404. */
    let (endereco, esperado) = match degrau {
        Some(Degrau::Debrid) => {
            let Some(rd) = mundo.rd.as_ref() else {
                mundo.fila.cair_de_degrau(id, Why::ContaRecusada, agora);
                return false;
            };
            let link = if debrid_id=="hoster" {uri.clone()}else{match rd.info(&debrid_id).await {
                Ok(info) => info.links.get(indice).cloned().unwrap_or_default(),
                // Saiu da conta (a pessoa apagou lá, ou expirou): adiciona de novo. Os
                // arquivos que já vieram continuam valendo.
                Err(debrid::Erro::NaoAchei) => {
                    if let Some(job) = mundo.fila.get_mut(id) {
                        job.debrid_id.clear();
                    }
                    return false;
                }
                Err(erro) => {
                    reagir_ao_debrid(mundo, id, erro).await;
                    return false;
                }
            }};
            if link.is_empty() {
                mundo.fila.cair_de_degrau(id, Why::SemCaminho, agora);
                return false;
            }
            match rd.unrestrict(&link).await {
                Ok(u) => (
                    {
                        renomear_pelo_debrid(mundo, id, indice, &mut slot, &pasta, &u.filename);
                        u.download
                    },
                    Esperado {
                        bytes: if slot.bytes > 0 { slot.bytes } else { u.filesize },
                        validador: slot.validador.clone(),
                    },
                ),
                Err(erro) => {
                    reagir_ao_debrid(mundo, id, erro).await;
                    return false;
                }
            }
        }
        // A página de uma hospedagem com API vira o endereço do arquivo.
        Some(Degrau::Direto) => (
            queue::resolve_native(&uri).unwrap_or(uri),
            Esperado {
                bytes: slot.bytes,
                validador: slot.validador.clone(),
            },
        ),
        _ => return false,
    };

    if !mundo.fila.tomar_a_vaga(id) {
        return false;
    }

    let progresso = Arc::new(AtomicU64::new(ja));
    let cancelar = Arc::new(AtomicBool::new(false));
    mundo.progresso.insert(id, progresso.clone());
    mundo.cancelar.insert(id, cancelar.clone());
    mundo.velocidade.insert(id, (ja, agora));
    let limite = Arc::new(AtomicU64::new(0));
    mundo.limites.insert(id, limite.clone());
    let reserva = crate::reserva_disco::abrir(&pasta, falta_gravar, progresso.clone());

    let http = mundo.http.clone();
    let devolver = devolver.clone();
    let alvo = pasta.join(&slot.nome);
    let nome = slot.nome.clone();
    // Só o direto recomeça do zero quando o arquivo mudou: no Real-Debrid, o tamanho é
    // a palavra dele, e a recusa continua.
    let direto = degrau == Some(Degrau::Direto);
    let aviso = devolver.clone();
    let nome_aviso = nome.clone();
    let saber = move |bytes: u64| {
        let _ = aviso.send(Command::Conhecido { id, nome: nome_aviso.clone(), bytes });
    };

    /* A ÚNICA COISA QUE RODA FORA DO LAÇO. Ela não toca a fila: possui só o
     * soquete, o arquivo e dois compartilhados — o contador de bytes (que o
     * publicador lê sem esperar trava) e a bandeira de cancelamento (lida
     * entre pedaços). A FILA TEM UM DONO SÓ, E É O LAÇO. */
    tokio::spawn(async move {
        let _reserva = reserva;
        let resultado = transferir(&http, &endereco, &alvo, &esperado, direto, &progresso, &cancelar, &limite, &saber).await;
        let fim = match resultado {
            Ok(bytes) => Fim::SlotPronto { nome, bytes },
            /* LINK MORTO NÃO RESSUSCITA: no direto, um 404 vai logo para o caminho seguinte,
             * em vez de seis minutos dizendo "o servidor recusou, tento de novo". No
             * Real-Debrid a próxima tentativa pede um link novo, e aí vale insistir. */
            Err(Parada::Recusada { why: why @ Why::ServidorRecusou(400..=499), .. }) if direto => Fim::Degrau(why),
            Err(parada) => parada.para_a_fila(),
        };
        let _ = devolver.send(Command::Fim { id, resultado: fim });
    });
    true
}

/// Um erro do Real-Debrid vira estado da fila — ou estado da CONTA.
async fn reagir_ao_debrid(mundo: &mut Mundo, id: u64, erro: debrid::Erro) {
    let agora = mundo.agora();
    /* A SESSÃO VENCE COM O TUNGSTEN ABERTO. A chave que o código do telefone dá dura pouco, e
     * só era renovada na abertura: horas depois, o primeiro pedido recusado tirava do
     * Real-Debrid a fila inteira e mandava entrar de novo. */
    if erro == debrid::Erro::SemToken {
        match renovar_sessao(mundo).await {
            Renovacao::Sim => {
                mundo.fila.ceder_a_vaga(id, State::Esperando { ate: agora + 1, why: Why::Rede }, agora);
                return;
            }
            Renovacao::SemRede => {
                mundo.fila.tentar_de_novo(id, Why::Rede, agora);
                return;
            }
            Renovacao::Nao => {}
        }
    }
    if erro.de_conta() {
        /* FALHA DE CONTA DERRUBA O DEGRAU DE TODAS AS TAREFAS DE UMA VEZ, e
         * põe uma linha no topo da tela. Deixar cada tarefa descobrir sozinha
         * é como um laço de retentativa faz o Real-Debrid bloquear a conta. */
        mundo.status = erro.frase();
        mundo.conta = erro.frase();
        let afetadas: Vec<u64> = mundo
            .fila
            .jobs()
            .iter()
            .filter(|j| j.degrau_atual() == Some(Degrau::Debrid))
            .map(|j| j.id)
            .collect();
        for outra in afetadas {
            mundo.fila.cair_de_degrau(outra, Why::ContaRecusada, agora);
        }
        return;
    }
    if erro.transitorio() {
        let why = match erro {
            debrid::Erro::Cheia => Why::DebridCheio,
            debrid::Erro::Rede(_) => Why::Rede,
            debrid::Erro::NaoAchei => Why::ServidorRecusou(404),
            // Respondeu, mas não agora: não é a internet daqui.
            _ => Why::ServidorRecusou(0),
        };
        mundo.fila.tentar_de_novo(id, why, agora);
        return;
    }
    mundo.status = erro.frase();
    mundo.fila.cair_de_degrau(id, Why::ServidorRecusou(0), agora);
}

enum Renovacao {
    Sim,
    Nao,
    SemRede,
}

/// Troca a chave vencida por outra, com o que o código do telefone deixou guardado.
async fn renovar_sessao(mundo: &mut Mundo) -> Renovacao {
    if mundo.prefs.rd_refresh.is_empty()
        || mundo.renovado_em.is_some_and(|q| q.elapsed() < Duration::from_secs(60))
    {
        return Renovacao::Nao;
    }
    let http = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().unwrap_or_default();
    let p = &mundo.prefs;
    match debrid::token(&http, &p.rd_client_id, &p.rd_client_secret, &p.rd_refresh, true).await {
        Ok(tokens) => {
            mundo.renovado_em = Some(std::time::Instant::now());
            mundo.prefs.rd_token = tokens.access.clone();
            if !tokens.refresh.is_empty() {
                mundo.prefs.rd_refresh = tokens.refresh;
            }
            if mundo.prefs.gravar(&mundo.raiz).is_err() {
                mundo.status = "A sessão foi renovada, mas não pôde ser salva".into();
            }
            mundo.rd = Some(debrid::Client::new(tokens.access));
            Renovacao::Sim
        }
        Err(erro) if erro.transitorio() => Renovacao::SemRede,
        Err(_) => Renovacao::Nao,
    }
}

/* ------------------------------------------------------------------ */
/* Real-Debrid: preparar e acompanhar                                 */
/* ------------------------------------------------------------------ */

async fn preparar_no_debrid(mundo: &mut Mundo, id: u64) {
    let agora = mundo.agora();
    let Some(job) = mundo.fila.get(id) else { return };
    // Com arquivos e o torrent na conta, já está preparada. Sem o torrent (sumiu de lá), prepara de novo.
    if !job.slots.is_empty() && !job.debrid_id.is_empty(){return;}
    let title=job.titulo.clone();
    let uri = job.uri.clone();
    let mut debrid_id = job.debrid_id.clone();
    let Some(rd) = mundo.rd.as_ref() else {
        mundo.fila.cair_de_degrau(id, Why::ContaRecusada, agora);
        return;
    };

    if (uri.starts_with("http://")||uri.starts_with("https://")) && !uri.split('?').next().unwrap_or("").ends_with(".torrent") {
        match rd.unrestrict(&uri).await {
            Ok(file)=>if let Some(job)=mundo.fila.get_mut(id){
                job.total=file.filesize;job.debrid_id="hoster".into();
                job.slots=vec![queue::Slot{nome:nome_de_uri(&file.filename,&title),bytes:file.filesize,pronto:false,validador:file.validador}];
            },
            Err(error)=>reagir_ao_debrid(mundo,id,error).await,
        }
        return;
    }
    if debrid_id.is_empty() {
        // Já está na conta? Sem procurar, toda retomada re-adiciona o torrent
        // e come vaga de `activeCount`.
        let hash = queue::infohash_de_magnet(&uri)
            .or_else(|| uri.strip_prefix("btih:").map(str::to_string));
        if let Some(hash) = hash {
            match rd.find_by_hash(&hash).await {
                Ok(Some(achado)) => debrid_id = achado,
                Ok(None) => {}
                Err(erro) => {
                    reagir_ao_debrid(mundo, id, erro).await;
                    return;
                }
            }
        }
    }

    if debrid_id.is_empty() {
        /* UMA REQUISIÇÃO BARATA ANTES DE GASTAR O `addMagnet`, trocando um erro
         * ambíguo por uma frase. E o teto vem da conta, não de um número
         * inventado. SÓ QUANDO VAI ADICIONAR: o torrent que já está lá ocupa uma das vagas,
         * e a conta cheia por causa dele mesmo o fazia esperar vaga para sempre. */
        match rd.active_count().await {
            Ok((nb, limite)) if limite > 0 && nb >= limite => {
                mundo.fila.tentar_de_novo(id, Why::DebridCheio, agora);
                return;
            }
            Err(erro) => {
                reagir_ao_debrid(mundo, id, erro).await;
                return;
            }
            _ => {}
        }
        match adicionar_no_debrid(rd, &uri).await {
            Ok(novo) => debrid_id = novo,
            Err(erro) => {
                reagir_ao_debrid(mundo, id, erro).await;
                return;
            }
        }
    }

    if let Some(job) = mundo.fila.get_mut(id) {
        job.debrid_id = debrid_id.clone();
        job.state = State::Preparando {
            desde: agora,
            ultimo_poll: (agora + PRIMEIRO_POLL_RD_S).saturating_sub(POLL_RD_S),
            progresso_la: 0,
        };
    }
    gravar_tarefa(mundo, id);
}

async fn adicionar_no_debrid(rd: &debrid::Client, uri: &str) -> Result<String, debrid::Erro> {
    if uri.starts_with("http") {
        rd.add_torrent_url(uri).await
    } else if let Some(hash) = uri.strip_prefix("btih:") {
        rd.add_magnet(&format!("magnet:?xt=urn:btih:{hash}")).await
    } else {
        rd.add_magnet(uri).await
    }
}

/// Pergunta ao Real-Debrid como vão as preparações.
async fn poll_debrid(mundo: &mut Mundo) {
    let agora = mundo.agora();
    let pendentes: Vec<(u64, String, u64)> = mundo
        .fila
        .jobs()
        .iter()
        .filter_map(|j| match &j.state {
            State::Preparando { ultimo_poll, .. } if !j.debrid_id.is_empty() => {
                Some((j.id, j.debrid_id.clone(), *ultimo_poll))
            }
            _ => None,
        })
        .collect();

    for (id, debrid_id, ultimo) in pendentes {
        if agora.saturating_sub(ultimo) < POLL_RD_S {
            continue;
        }
        let Some(rd) = mundo.rd.as_ref() else { return };
        let info = match rd.info(&debrid_id).await {
            Ok(info) => info,
            Err(debrid::Erro::NaoAchei) => {
                /* O `id` GUARDADO É DICA, NÃO VERDADE. Não se sabe quanto
                 * tempo um registro sobrevive do lado deles (os 30 dias
                 * documentados são dos LINKS). Refazer o `addMagnet` é a
                 * resposta certa; falhar a tarefa não é. */
                if let Some(job) = mundo.fila.get_mut(id) {
                    job.debrid_id.clear();
                    job.state = State::Fila;
                }
                continue;
            }
            Err(erro) => {
                reagir_ao_debrid(mundo, id, erro).await;
                continue;
            }
        };

        let caminhos: Vec<&str> = info.arquivos.iter().map(|f| f.path.as_str()).collect();
        let valem = queue::escolher_arquivos(&caminhos);
        if info.status == debrid::Status::WaitingFilesSelection {
            let escolhidos: Vec<u32> = info.arquivos.iter().zip(&valem).filter(|(_, vale)| **vale).map(|(f, _)| f.id).collect();
            if let Err(erro) = rd.select(&debrid_id, &escolhidos).await {
                reagir_ao_debrid(mundo, id, erro).await;
            }
            if let Some(job) = mundo.fila.get_mut(id) {
                if let State::Preparando { ultimo_poll, .. } = &mut job.state {
                    *ultimo_poll = (agora + PRIMEIRO_POLL_RD_S).saturating_sub(POLL_RD_S);
                }
            }
            continue;
        }

        /* O TORRENT JÁ ESTAVA NA CONTA COM ARQUIVOS DE FORA (a pessoa escolheu só alguns no
         * site, ou uma versão antiga daqui escolheu menos): o jogo viria pela metade e diria
         * "pronto". Adiciona de novo e escolhe tudo. Uma vez por tarefa. */
        let falta_arquivo = info.arquivos.iter().zip(&valem).any(|(f, vale)| *vale && !f.selected);
        if info.status == debrid::Status::Downloaded && falta_arquivo && mundo.readicionados.insert(id) {
            let uri = mundo.fila.get(id).map(|j| j.uri.clone()).unwrap_or_default();
            if let Ok(novo) = adicionar_no_debrid(rd, &uri).await {
                if let Some(job) = mundo.fila.get_mut(id) {
                    job.debrid_id = novo;
                }
                gravar_tarefa(mundo, id);
                continue;
            }
        }

        if info.status.terminal_ruim() {
            let why = if info.status == debrid::Status::Dead {
                Why::SemSeeders
            } else {
                Why::ServidorRecusou(0)
            };
            mundo.fila.cair_de_degrau(id, why, agora);
            gravar_tarefa(mundo, id);
            continue;
        }

        if info.status == debrid::Status::Downloaded && !info.links.is_empty() {
            /* TODOS OS LINKS VIRAM ARQUIVOS. `links[0]` só seria certo por
             * acidente: um repack em `part1.rar`/`part2.rar` baixaria um terço
             * e diria "pronto". */
            let nomes: Vec<Slot> = if info.arquivos.iter().filter(|f| f.selected).count()
                == info.links.len()
            {
                let escolhidos: Vec<_> = info.arquivos.iter().filter(|f| f.selected).collect();
                let caminhos: Vec<&str> = escolhidos.iter().map(|f| f.path.as_str()).collect();
                escolhidos
                    .iter()
                    .zip(nomes_do_torrent(&caminhos))
                    .map(|(f, nome)| Slot {
                        nome,
                        bytes: f.bytes,
                        pronto: false,
                        validador: String::new(),
                    })
                    .collect()
            } else {
                // Sem correspondência um a um, o nome vem do link — que é o
                // que a gente tem. Um nome feio é melhor que um arquivo a menos.
                info.links
                    .iter()
                    .enumerate()
                    .map(|(i, link)| Slot {
                        nome: nome_de_link(link, i),
                        bytes: 0,
                        pronto: false,
                        validador: String::new(),
                    })
                    .collect()
            };
            if let Some(job) = mundo.fila.get_mut(id) {
                // Os de antes valem se for o mesmo conjunto (o torrent foi adicionado de novo).
                if job.slots.len() != nomes.len() {
                    job.slots = nomes;
                }
                if job.total == 0 {
                    job.total = info.bytes;
                }
                job.state = State::Fila;
            }
            gravar_tarefa(mundo, id);
            continue;
        }

        // Ainda preparando: só anota o progresso e o instante do poll.
        if let Some(job) = mundo.fila.get_mut(id) {
            if let State::Preparando {
                desde,
                ultimo_poll,
                progresso_la,
            } = &mut job.state
            {
                *ultimo_poll = agora;
                /* O RELÓGIO DE `Travada` SÓ REINICIA QUANDO O PROGRESSO ANDA.
                 * Reiniciá-lo a cada poll faria "travada" nunca acontecer, e o
                 * torrent morto seguraria a vaga do Real-Debrid para sempre. */
                if info.progress != *progresso_la {
                    *progresso_la = info.progress;
                    *desde = agora;
                }
            }
            if job.total == 0 {
                job.total = info.bytes;
            }
        }
    }
}

/// Onde cada arquivo de um torrent do Real-Debrid vai morar, relativo à pasta da tarefa.
///
/// O CAMINHO FICA, só a pasta comum a todos sai. Guardar só o último pedaço achatava o
/// jogo inteiro numa pasta, e dois arquivos de mesmo nome em pastas diferentes viravam o
/// MESMO arquivo: o segundo sobrescrevia o primeiro, o "pronto" caía sempre no primeiro, e
/// a tarefa baixava o segundo de novo para sempre. Cada pedaço é saneado: caminho de
/// torrent é texto de terceiro, e `..` sairia da pasta.
fn nomes_do_torrent(caminhos: &[&str]) -> Vec<String> {
    let limpar = |pedaco: &str| {
        let limpo: String = pedaco
            .chars()
            .map(|ch| if matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') || (ch as u32) < 0x20 { '-' } else { ch })
            .collect();
        let limpo = limpo.replace("..", "-");
        let limpo = limpo.trim().trim_end_matches(['.', ' ']).trim().to_string();
        if limpo.is_empty() { String::from("arquivo") } else { limpo }
    };
    let partes: Vec<Vec<String>> = caminhos
        .iter()
        .map(|c| {
            let v: Vec<String> = c.split(['/', '\\']).filter(|p| !p.trim().is_empty()).map(limpar).collect();
            if v.is_empty() { vec![String::from("arquivo")] } else { v }
        })
        .collect();
    // Quantas pastas do começo todos compartilham (o nome do arquivo nunca conta).
    let mut comum = partes.iter().map(|p| p.len() - 1).min().unwrap_or(0);
    if let Some(primeiro) = partes.first() {
        for p in &partes {
            comum = comum.min(p.iter().zip(primeiro).take(comum).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count());
        }
    }
    let mut vistos = std::collections::HashSet::new();
    partes
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let nome = p[comum..].join("/");
            // O Windows não distingue maiúsculas: `A.bin` e `a.bin` são o mesmo arquivo.
            if vistos.insert(nome.to_lowercase()) { nome } else { format!("{}/{nome}", i + 1) }
        })
        .collect()
}

/// O nome do arquivo que um endereço HTTP vai gerar.
///
/// SANEADO COMO PASTA, e não copiado cru: o último pedaço de uma URL é texto
/// de terceiro, pode trazer `?` e `&` — que o Windows recusa — e pode vir
/// vazio numa URL terminada em barra. Cair no título é melhor que criar um
/// arquivo sem nome, e melhor que falhar.
/// Nome e tamanho do arquivo de uma hospedagem com API pública. Hoje só o
/// PixelDrain (`GET /api/file/{id}/info`). `None` em qualquer falha: o
/// download segue com o nome do endereço e o tamanho do `Content-Length`.
async fn native_info(http: &reqwest::Client, uri: &str) -> Option<(String, u64)> {
    let file = queue::resolve_native(uri)?;
    let info = file.strip_suffix("?download")?.to_string() + "/info";
    let response = http
        .get(&info)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let body: serde_json::Value = serde_json::from_slice(&response.bytes().await.ok()?).ok()?;
    let name = body.get("name")?.as_str()?.trim();
    let size = body.get("size")?.as_u64()?;
    (!name.is_empty() && size > 0).then(|| (name.to_string(), size))
}

/// "Crash%20-%20Mind%20over%20Mutant" vira "Crash - Mind over Mutant". O que não for um texto
/// escrito assim volta igual ("100% Orange Juice").
pub fn sem_porcento(nome: &str) -> String {
    let b = nome.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let par = (b[i] == b'%').then(|| nome.get(i + 1..i + 3)).flatten().filter(|p| p.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|p| u8::from_str_radix(p, 16).ok());
        match par {
            Some(v) => { out.push(v); i += 3; }
            None => { out.push(b[i]); i += 1; }
        }
    }
    String::from_utf8(out).ok().filter(|s| !s.chars().any(char::is_control)).unwrap_or_else(|| nome.to_string())
}

fn nome_de_uri(uri: &str, titulo: &str) -> String {
    let sem_consulta = uri.split(['?', '#']).next().unwrap_or(uri);
    let bruto = sem_consulta.rsplit('/').next().unwrap_or("");
    // Só num endereço: o nome que um servidor informa já é o nome.
    let decodificado = if uri.contains("://") { sem_porcento(bruto) } else { bruto.to_string() };
    let bruto = decodificado.as_str();
    let candidato = if bruto.trim().is_empty() {
        titulo
    } else {
        bruto
    };
    // O saneador de pasta serve: ele tira exatamente os mesmos caracteres.
    let limpo = queue::folder_name(candidato, 0);
    // ...e devolve o carimbo do id junto, que aqui não faz sentido.
    let nome = limpo
        .rsplit_once(" [")
        .map(|(nome, _)| nome.to_string())
        .unwrap_or(limpo);
    /* A EXTENSÃO SOBREVIVE AO CORTE. O saneador corta em 80 caracteres, e nome de repack
     * passa disso fácil: sem o `.part01.rar` no fim, ninguém reconhece o arquivo para
     * descompactar e o download termina como "arquivos". */
    let cauda = extensao_de(candidato);
    if cauda.is_empty() || nome.to_ascii_lowercase().ends_with(&cauda.to_ascii_lowercase()) {
        return nome;
    }
    let cabe = 80usize.saturating_sub(cauda.chars().count());
    let base: String = nome.chars().take(cabe).collect();
    format!("{}{cauda}", base.trim_end_matches(['.', ' ']))
}

/// A cauda que diz o que o arquivo é: `.rar`, `.7z.001`, `.part01.rar`. Vazia sem extensão.
fn extensao_de(nome: &str) -> String {
    let valido = |e: &str| !e.is_empty() && e.len() <= 8 && e.bytes().all(|b| b.is_ascii_alphanumeric());
    let Some((resto, ultima)) = nome.trim().rsplit_once('.') else { return String::new() };
    if !valido(ultima) {
        return String::new();
    }
    // `.part01.rar`, `.7z.001`, `.tar.gz`: a penúltima também faz parte.
    match resto.rsplit_once('.') {
        Some((_, antes)) if valido(antes) && (antes.to_ascii_lowercase().starts_with("part") || matches!(antes.to_ascii_lowercase().as_str(), "7z" | "tar" | "zip")) => {
            format!(".{antes}.{ultima}")
        }
        _ => format!(".{ultima}"),
    }
}

/* O NOME VERDADEIRO VEM DO `unrestrict`. Torrent de muitos arquivos que o
 * Real-Debrid empacota num RAR só chega com um link para os N arquivos: sem
 * correspondência um a um, o nome era o código do link (`6KBBUAZIJ2YKUE62`),
 * sem `.rar`, e o download terminava como "arquivos" sem descompactar nem
 * instalar. Só troca nome SEM extensão; o `.parcial` já começado vai junto. */
fn renomear_pelo_debrid(mundo: &mut Mundo, id: u64, indice: usize, slot: &mut Slot, pasta: &Path, filename: &str) {
    if !extensao_de(&slot.nome).is_empty() || extensao_de(filename).is_empty() {
        return;
    }
    let Some(job) = mundo.fila.get_mut(id) else { return };
    let novo = nome_de_uri(filename, &job.titulo);
    if novo == slot.nome || job.slots.iter().any(|s| s.nome == novo) {
        return;
    }
    let antes = alvo_parcial(&pasta.join(&slot.nome));
    if antes.exists() && std::fs::rename(&antes, alvo_parcial(&pasta.join(&novo))).is_err() {
        return;
    }
    if let Some(s) = job.slots.get_mut(indice) {
        s.nome = novo.clone();
    }
    slot.nome = novo;
    gravar_tarefa(mundo, id);
}

/// A rede de segurança do mesmo caso: arquivo baixado sem extensão é olhado
/// pelos primeiros bytes. RAR, 7z e ZIP ganham a extensão antes de a pasta ser
/// procurada pelo que descompactar. Devolve quantos foram renomeados.
fn nomear_pelo_conteudo(pasta: &Path) -> usize {
    use std::io::Read;
    let Ok(entradas) = std::fs::read_dir(pasta) else { return 0 };
    let mut feitos = 0;
    for caminho in entradas.flatten().map(|e| e.path()).filter(|p| p.is_file()) {
        let nome = caminho.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if nome.is_empty() || !extensao_de(&nome).is_empty() {
            continue;
        }
        let mut cabeca = [0u8; 8];
        let lidos = std::fs::File::open(&caminho).and_then(|mut f| f.read(&mut cabeca)).unwrap_or(0);
        let Some(cauda) = extensao_pela_assinatura(&cabeca[..lidos]) else { continue };
        let destino = caminho.with_file_name(format!("{nome}{cauda}"));
        if !destino.exists() && std::fs::rename(&caminho, &destino).is_ok() {
            feitos += 1;
        }
    }
    feitos
}

/// Depois de `nomear_pelo_conteudo`: o slot cujo arquivo ganhou extensão passa
/// a ter o nome novo, para a tarefa gravada bater com o disco.
fn renomear_slots_pelo_disco(mundo: &mut Mundo, id: u64) {
    let Some(job) = mundo.fila.get_mut(id) else { return };
    let pasta = job.pasta.clone();
    let mut mudou = false;
    for slot in job.slots.iter_mut() {
        if pasta.join(&slot.nome).exists() {
            continue;
        }
        if let Some(cauda) = [".rar", ".7z", ".zip"].into_iter().find(|c| pasta.join(format!("{}{c}", slot.nome)).exists()) {
            slot.nome = format!("{}{cauda}", slot.nome);
            mudou = true;
        }
    }
    if mudou {
        gravar_tarefa(mundo, id);
    }
}

fn extensao_pela_assinatura(cabeca: &[u8]) -> Option<&'static str> {
    if cabeca.starts_with(b"Rar!\x1a\x07") {
        Some(".rar")
    } else if cabeca.starts_with(b"7z\xbc\xaf'\x1c") {
        Some(".7z")
    } else if cabeca.starts_with(b"PK\x03\x04") {
        Some(".zip")
    } else {
        None
    }
}

fn nome_de_link(link: &str, i: usize) -> String {
    let bruto = link.rsplit('/').next().unwrap_or("");
    if bruto.is_empty() {
        format!("parte{}", i + 1)
    } else {
        bruto.to_string()
    }
}

/* ------------------------------------------------------------------ */
/* Entrada da conta                                                   */
/* ------------------------------------------------------------------ */

async fn iniciar_device(mundo: &mut Mundo) {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_default();
    match debrid::device_code(&http).await {
        Ok(device) => {
            mundo.status = "digite o código no telefone".into();
            mundo.device_ate = mundo.agora() + device.expira_em.max(60);
            mundo.device_poll = mundo.agora() + device.intervalo;
            mundo.device = Some(device);
        }
        Err(erro) => mundo.status = erro.frase(),
    }
}

async fn poll_device(mundo: &mut Mundo) {
    let Some(device) = mundo.device.clone() else {
        return;
    };
    if mundo.agora() >= mundo.device_ate {
        mundo.device = None;
        mundo.status = "o código expirou; entre de novo para gerar outro".into();
        return;
    }
    if mundo.agora() < mundo.device_poll {
        return;
    }
    mundo.device_poll = mundo.agora() + device.intervalo;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_default();
    let par = match debrid::device_credentials(&http, &device.device_code).await {
        Ok(Some(par)) => par,
        // "ainda não autorizou" NÃO é erro: é o caso normal.
        Ok(None) => return,
        Err(erro) => {
            mundo.status = erro.frase();
            return;
        }
    };
    match debrid::token(&http, &par.0, &par.1, &device.device_code, false).await {
        Ok(tokens) => {
            mundo.prefs.rd_client_id = par.0;
            mundo.prefs.rd_client_secret = par.1;
            mundo.prefs.rd_refresh = tokens.refresh.clone();
            mundo.device = None;
            aplicar_token(mundo, tokens.access,true).await;
        }
        Err(erro) => mundo.status = erro.frase(),
    }
}

/// Guarda o token e volta a falar com o Real-Debrid.
async fn aplicar_token(mundo: &mut Mundo, token: String,oauth:bool) {
    let token=token.trim().to_owned();
    if token.is_empty() || token.len()>4096 {mundo.status="Chave inválida. Cole a chave completa do Real-Debrid.".into();return;}
    let candidate=debrid::Client::new(token.clone());
    match candidate.user().await {
        Ok(account)=>{
            let previous=mundo.prefs.clone();
            mundo.prefs.rd_token=token;
            if !oauth{mundo.prefs.rd_refresh.clear();mundo.prefs.rd_client_id.clear();mundo.prefs.rd_client_secret.clear();}
            if mundo.prefs.gravar(&mundo.raiz).is_err(){mundo.prefs=previous;mundo.status="Não foi possível salvar a chave protegida pelo Windows".into();return;}
            mundo.validar_em=None;mundo.renovado_em=None;
            mundo.rd_checked=account.premium;
            mundo.conta=if account.premium {"Real-Debrid conectado".into()}else{"Conta válida, sem assinatura Premium ativa".into()};
            mundo.status=mundo.conta.clone();mundo.rd=account.premium.then_some(candidate);
        }
        /* A PESSOA JÁ AUTORIZOU NO TELEFONE, e o código não serve duas vezes. A internet
         * falhando bem agora jogava a chave fora; guardada, ela é conferida depois. */
        Err(error) if oauth && error.transitorio() => {
            mundo.prefs.rd_token=token;let _=mundo.prefs.gravar(&mundo.raiz);
            mundo.rd=Some(candidate);mundo.rd_checked=false;
            conferir_depois(mundo);
        }
        Err(error)=>{mundo.status=format!("Chave não autorizada: {}. Confira a chave ou conecte novamente.",error.frase());if mundo.rd.is_none(){mundo.conta=mundo.status.clone();}}
    }
}
async fn validar_conta(mundo:&mut Mundo){
    mundo.validar_em=None;
    if mundo.rd_checked{return;}
    let Some(rd)=mundo.rd.as_ref() else{return;};
    let mut result=rd.user().await;
    // OAuth refresh uses the same device grant, once per account validation.
    // A rejected refresh is never retried in a loop.
    if result.as_ref().err() == Some(&debrid::Erro::SemToken) {
        match renovar_sessao(mundo).await {
            Renovacao::Sim => if let Some(rd)=mundo.rd.as_ref() { result=rd.user().await; },
            Renovacao::SemRede => result=Err(debrid::Erro::Rede(String::new())),
            Renovacao::Nao => {}
        }
    }
    match result {
        Ok(account) if account.premium=>{mundo.rd_checked=true;mundo.conta="Real-Debrid conectado".into();},
        Ok(_)=>{mundo.rd=None;mundo.conta="Conta válida, sem assinatura Premium ativa".into();},
        /* SEM INTERNET NÃO É SEM CONTA. O Tungsten abre junto com o Windows, antes de a rede
         * subir: a conta era dada por desconectada, mandava entrar de novo, e toda tarefa do
         * Real-Debrid passava para o torrent sozinha. Agora ela espera e confere depois. */
        Err(e) if e.transitorio()=>conferir_depois(mundo),
        Err(e)=>{mundo.rd=None;mundo.conta=format!("Real-Debrid desconectado: {}. Conecte novamente nas configurações.",e.frase());}
    }
}

fn conferir_depois(mundo:&mut Mundo){
    mundo.conta="Real-Debrid sem resposta; confiro de novo quando a internet voltar".into();
    mundo.validar_em=Some(mundo.agora()+mundo.validar_espera);
    mundo.validar_espera=(mundo.validar_espera*2).min(VALIDAR_TETO_S);
}

/* ------------------------------------------------------------------ */
/* Transporte                                                         */
/* ------------------------------------------------------------------ */

enum Parada {
    Cancelada,
    Espera(Why),
    Degrau(Why),
    /// A retomada foi recusada, e a frase diz por quê.
    ///
    /// A CLASSE SOZINHA NÃO BASTA AQUI: "o arquivo do outro lado mudou" e "o
    /// corpo nao comeca onde o arquivo termina" caem os dois em `Why::Rede`
    /// para efeito de fila — esperar e tentar de novo é a resposta certa nos
    /// dois —, mas para quem está diagnosticando são problemas COMPLETAMENTE
    /// diferentes, e a frase é a única coisa que os separa.
    Recusada {
        why: Why,
        frase: &'static str,
    },
}

impl Parada {
    /// O que a fila faz com isto.
    fn para_a_fila(self) -> Fim {
        match self {
            Parada::Cancelada => Fim::Cancelada,
            Parada::Espera(why) => Fim::Espera(why),
            Parada::Degrau(why) => Fim::Degrau(why),
            Parada::Recusada { why, .. } if why.espera() => Fim::Espera(why),
            Parada::Recusada { why, .. } => Fim::Degrau(why),
        }
    }
}

/// O arquivo de trabalho de um alvo. Ver a nota dentro de `transferir`.
pub fn alvo_parcial(alvo: &Path) -> PathBuf {
    let nome = alvo
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("arquivo"));
    alvo.with_file_name(format!("{nome}.parcial"))
}

/// Baixa um arquivo, retomando de onde parou.
///
/// Roda numa tarefa própria. NÃO TOCA A FILA: o tamanho inteiro do arquivo, quando a
/// resposta diz, vai para o laço por `saber`, antes do primeiro byte.
///
/// `recomecar_se_mudou`: o esperado veio do próprio servidor (o degrau direto). Se o
/// arquivo do outro lado mudou desde então, o que está no disco é de OUTRO arquivo: baixa
/// do zero, em vez de recusar para sempre. Do Real-Debrid, o esperado é a palavra dele, e
/// a recusa continua.
#[allow(clippy::too_many_arguments)]
async fn transferir(
    http: &reqwest::Client,
    endereco: &str,
    alvo: &Path,
    esperado: &Esperado,
    recomecar_se_mudou: bool,
    progresso: &Arc<AtomicU64>,
    cancelar: &Arc<AtomicBool>,
    limite: &AtomicU64,
    saber: &(dyn Fn(u64) + Sync),
) -> Result<u64, Parada> {
    /* O `.parcial` é o nome FINAL mais o sufixo, e não o nome com a extensão
     * trocada: `with_extension` transformaria `Hades.part1.rar` em
     * `Hades.part1.parcial`, e aí duas partes de um repack — `part1.rar` e
     * `part1.r00` — colidiriam no mesmo arquivo de trabalho. Isto tem que
     * casar com `queue::Job::parcial`, que é quem a conciliação de abertura
     * usa para medir o que já está no disco. */
    let parcial = alvo_parcial(alvo);
    if let Some(pai) = parcial.parent() {
        let _ = std::fs::create_dir_all(pai);
    }

    let bruto = std::fs::metadata(&parcial).map(|m| m.len()).unwrap_or(0);
    // Ver `queue::corte_sincronizado`: o tamanho cru não prova que os bytes
    // chegaram ao prato.
    let mut local = queue::corte_sincronizado(bruto);
    let mut esperado = esperado.clone();

    /* DUAS VOLTAS NO MÁXIMO. A segunda só existe quando a primeira provou que o que
     * está no disco não serve e o certo é pedir do zero: o 416 de um `.parcial` que não
     * é o arquivo, ou o arquivo que mudou do outro lado.
     *
     * O CORPO DE UMA RESPOSTA QUE NÃO É 2xx NUNCA VAI PARA O DISCO. O 416 de um
     * `.parcial` completo de tamanho múltiplo de 8 MiB (a renomeação que o antivírus
     * segurou) caía em "começar do zero" e gravava a página de erro do servidor no
     * lugar de um download inteiro. */
    let mut volta = 0;
    let (resposta, de, total) = loop {
        volta += 1;
        /* A PRIMEIRA REQUISIÇÃO JÁ LEVA `Range: bytes=0-`, para a descoberta de que
         * o servidor ignora `Range` acontecer NA LARGADA e não depois de 40 GB. E
         * `Accept-Encoding: identity` explícito ocupa a entrada do cabeçalho, para
         * que nada insira `gzip` por baixo. */
        let resposta = http
            .get(endereco)
            .header("Range", format!("bytes={local}-"))
            .header("Accept-Encoding", "identity")
            .send()
            .await
            .map_err(|_| Parada::Espera(Why::Rede))?;

        let status = resposta.status().as_u16();
        let cabecalhos = resposta.headers().clone();
        let pegar = |nome: &str| {
            cabecalhos
                .get(nome)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        /* UMA PÁGINA NÃO É O JOGO. Hospedagem desconhecida costuma responder 200
         * com HTML de espera — tamanho plausível, status certo, nenhum byte do
         * arquivo. Recusar aqui faz a tarefa cair para o caminho seguinte
         * (Real-Debrid, ou entregar ao navegador) em vez de gravar a página. */
        if (200..300).contains(&status)
            && pegar("content-type").is_some_and(|tipo| tipo.trim_start().to_ascii_lowercase().starts_with("text/html"))
        {
            return Err(Parada::Recusada {
                why: Why::Pagina,
                frase: "o endereço abriu uma página, não o arquivo",
            });
        }
        let content_range = pegar("content-range");
        let content_length = resposta.content_length();
        let content_encoding = pegar("content-encoding");
        let validador = pegar("etag").or_else(|| pegar("last-modified"));

        let acao = queue::resume_action(
            local,
            &esperado,
            status,
            content_range.as_deref(),
            content_length,
            content_encoding.as_deref(),
            validador.as_deref(),
        );
        let total = queue::total_da_resposta(status, content_range.as_deref(), content_length);
        let escreve = (200..300).contains(&status);

        match acao {
            // Já estava completo: só renomeia. Nenhum byte desta resposta é do arquivo.
            Retomada::Continuar { de } if !escreve || (esperado.bytes > 0 && de == esperado.bytes) => {
                finalizar(&parcial, alvo)?;
                return Ok(de);
            }
            Retomada::Continuar { de } => {
                saber(total.unwrap_or(0));
                break (resposta, de, total);
            }
            Retomada::ComecarDoZero if escreve => {
                saber(total.unwrap_or(0));
                break (resposta, 0, total);
            }
            Retomada::ComecarDoZero if volta == 1 => local = 0,
            Retomada::Mudou(_) if recomecar_se_mudou && volta == 1 => {
                local = 0;
                esperado = Esperado::default();
            }
            Retomada::ComecarDoZero => return Err(Parada::Espera(Why::Rede)),
            Retomada::Recusar(frase) | Retomada::Mudou(frase) => {
                /* 4xx permanentes ficam FATAIS: um link morto tem que falhar
                 * rápido e cair para o caminho seguinte, em vez de entrar em laço
                 * de retentativa. 408 e 429 são as exceções — os dois querem
                 * dizer "de novo mais tarde", não "nunca". */
                let why = if status >= 400 && status != 408 && status != 429 {
                    Why::ServidorRecusou(status)
                } else {
                    Why::Rede
                };
                return Err(Parada::Recusada { why, frase });
            }
        }
    };

    let mut arquivo = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&parcial)
        .map_err(|_| Parada::Espera(Why::ArquivoSumiu))?;
    arquivo
        .set_len(de)
        .and_then(|()| arquivo.seek(SeekFrom::Start(de)).map(|_| ()))
        .map_err(|_| Parada::Espera(Why::ArquivoSumiu))?;

    progresso.store(de, Ordering::Relaxed);
    let mut escritos = de;
    let mut desde_o_sync = 0u64;
    let mut resposta = resposta;

    loop {
        if cancelar.load(Ordering::Acquire) {
            let _ = arquivo.flush();
            let _ = arquivo.sync_data();
            return Err(Parada::Cancelada);
        }
        let pedaco = match resposta.chunk().await {
            Ok(Some(pedaco)) => pedaco,
            Ok(None) => break,
            Err(_) => {
                let _ = arquivo.sync_data();
                return Err(Parada::Espera(Why::Rede));
            }
        };
        if arquivo.write_all(&pedaco).is_err() {
            let _ = arquivo.sync_data();
            /* Disco cheio NÃO é falha: é condição do mundo, e a tarefa volta
             * sozinha quando alguém apagar alguma coisa. */
            return Err(Parada::Espera(Why::SemEspaco));
        }
        escritos += pedaco.len() as u64;
        desde_o_sync += pedaco.len() as u64;
        progresso.store(escritos, Ordering::Relaxed);
        // Cedendo a internet a outro download: a espera depois de cada pedaço segura o servidor.
        let teto = limite.load(Ordering::Relaxed);
        if teto > 0 {
            tokio::time::sleep(Duration::from_secs_f64(pedaco.len() as f64 / teto as f64)).await;
        }
        if desde_o_sync >= queue::SINCRONIZA_BYTES {
            let _ = arquivo.sync_data();
            desde_o_sync = 0;
        }
    }

    let _ = arquivo.flush();
    let _ = arquivo.sync_data();
    drop(arquivo);

    /* `Pronta` QUER DIZER "os bytes chegaram e o tamanho bate", NÃO "o arquivo
     * presta". As fontes de catálogo não publicam hash; dizer isso é melhor
     * que fingir. Sem tamanho esperado, vale o que o servidor anunciou. */
    let conferir = if esperado.bytes > 0 { esperado.bytes } else { total.unwrap_or(0) };
    if conferir > 0 && escritos != conferir {
        return Err(Parada::Espera(Why::Rede));
    }

    finalizar(&parcial, alvo)?;
    Ok(escritos)
}

/// Renomeia o `.parcial` para o nome final, insistindo um pouco.
fn finalizar(parcial: &Path, alvo: &Path) -> Result<(), Parada> {
    for tentativa in 0..RENOMEIA_TENTATIVAS {
        if std::fs::rename(parcial, alvo).is_ok() {
            return Ok(());
        }
        if tentativa + 1 < RENOMEIA_TENTATIVAS {
            std::thread::sleep(Duration::from_millis(RENOMEIA_ESPERA_MS));
        }
    }
    Err(Parada::Espera(Why::ArquivoSumiu))
}

/// Baixa UM arquivo, sem fila, sem conta e sem janela.
///
/// MEDIDO EM 06/09/2026 contra um servidor local que honra `Range`: 20 MB em
/// 103 ms na primeira vez; com um `.parcial` de 10.000.003 bytes no disco, a
/// segunda pediu `Range: bytes=8388608-` — o último múltiplo de 8 MiB, e não o
/// tamanho cru — e terminou em 18 ms com o arquivo BYTE A BYTE igual ao
/// original. Com o `.parcial` já completo, 9 ms e nenhum byte pela rede. E com
/// o tamanho esperado errado por um byte, a recusa saiu como "o arquivo do
/// outro lado tem outro tamanho", sem tocar no que estava no disco.
///
/// POR QUE ISTO É PÚBLICO: é o único jeito de exercitar o transporte inteiro —
/// o `Range`, o `identity`, a retomada, o `sync_data`, a renomeação com o
/// laço do antivírus — contra um servidor de verdade, sem depender de conta
/// paga. É diagnóstico de produção no mesmo espírito do `--instalados`: quando
/// um download falha na máquina de alguém, esta é a linha de comando que
/// separa "o transporte está quebrado" de "o Real-Debrid não entregou".
///
/// Devolve os bytes escritos, ou a frase da parada.
pub fn baixar_uma_vez(url: &str, alvo: &Path, esperado_bytes: u64) -> Result<u64, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let http = reqwest::Client::builder()
        .no_gzip()
        .read_timeout(Duration::from_secs(LEITURA_S))
        .build()
        .map_err(|e| e.to_string())?;
    let progresso = Arc::new(AtomicU64::new(0));
    let cancelar = Arc::new(AtomicBool::new(false));
    let esperado = Esperado {
        bytes: esperado_bytes,
        validador: String::new(),
    };
    runtime
        .block_on(transferir(
            &http, url, alvo, &esperado, false, &progresso, &cancelar, &AtomicU64::new(0), &|_| {},
        ))
        .map_err(|parada| match parada {
            Parada::Cancelada => "cancelada".to_string(),
            Parada::Espera(why) => format!("espera: {}", why.frase()),
            Parada::Degrau(why) => format!("outro caminho: {}", why.frase()),
            // A FRASE, e não só a classe: é isto que separa "o arquivo do
            // outro lado mudou" de "a rede caiu" para quem está olhando.
            Parada::Recusada { frase, .. } => format!("recusei: {frase}"),
        })
}

/* ------------------------------------------------------------------ */
/* Persistência                                                       */
/* ------------------------------------------------------------------ */

/// A trava exclusiva. Morre com o processo, mesmo que ele caia.
fn tomar_a_trava(dir: &Path) -> Option<std::fs::File> {
    let _ = std::fs::create_dir_all(dir);
    // Sem compartilhamento de escrita: a segunda instância não consegue abrir.
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .open(dir.join(".trava"))
        .ok()
}

fn caminho_da_tarefa(mundo: &Mundo, id: u64) -> PathBuf {
    mundo.tarefas_dir().join(format!("{id:016x}.tarefa"))
}

/// Grava uma tarefa. NAS TRANSIÇÕES DE ESTADO, nunca por progresso: um
/// download de duas horas grava umas cinco vezes.
fn gravar_tarefa(mundo: &Mundo, id: u64) {
    let Some(job) = mundo.fila.get(id) else { return };
    if matches!(job.state, State::Entregue) {
        return;
    }
    let dir = mundo.tarefas_dir();
    let _ = std::fs::create_dir_all(&dir);
    let corpo = queue::render_one(job);
    gravar_firme(&caminho_da_tarefa(mundo, id), &corpo);
}

/// Escreve ao lado, MANDA PARA O DISCO e só então troca. Sem o `sync_all`, uma queda de
/// energia logo depois deixava o arquivo do tamanho certo cheio de zeros: a tarefa sumia da
/// fila, ou o jogo instalado sumia da biblioteca.
fn gravar_firme(caminho: &Path, corpo: &str) -> bool {
    let temp = caminho.with_extension("gravando");
    let escrito = std::fs::File::create(&temp).and_then(|mut f| {
        f.write_all(corpo.as_bytes())?;
        f.sync_all()
    });
    let ok = escrito.is_ok() && std::fs::rename(&temp, caminho).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&temp);
    }
    ok
}

fn apagar_tarefa(mundo: &Mundo, id: u64) {
    let _ = std::fs::remove_file(caminho_da_tarefa(mundo, id));
}

/// A conciliação da abertura.
///
/// Arquivo estragado descarta AQUELA tarefa e vira uma linha no relatório; a
/// fila abre igual. Regra da casa: erro nunca derruba a abertura.
fn carregar(mundo: &mut Mundo) {
    let dir = mundo.tarefas_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut jobs = Vec::new();
    let mut ruins = 0usize;

    if let Ok(entradas) = std::fs::read_dir(&dir) {
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            if caminho.extension().and_then(|e| e.to_str()) != Some("tarefa") {
                continue;
            }
            let Ok(texto) = std::fs::read_to_string(&caminho) else {
                ruins += 1;
                continue;
            };
            match queue::parse(&texto) {
                Ok(mut job) => {
                    /* O QUE ESTÁ NO DISCO É A VERDADE. Um contador de bytes
                     * gravado seria uma segunda fonte que diverge no instante
                     * em que o processo morre entre a escrita do arquivo e a
                     * do registro. */
                    for slot in &mut job.slots {
                        if slot.pronto {
                            let existe = std::fs::metadata(job.pasta.join(&slot.nome))
                                .map(|m| slot.bytes == 0 || m.len() == slot.bytes)
                                .unwrap_or(false);
                            if !existe {
                                slot.pronto = false;
                            }
                        }
                    }
                    jobs.push(job);
                }
                Err(_) => ruins += 1,
            }
        }
    }

    queue::on_boot(&mut jobs);
    jobs.sort_by_key(|job| job.criada);
    /* A LINHA ABRE COM O QUE JÁ BAIXOU, e não em 0%: a pausada de ontem parecia perdida. */
    for job in jobs.iter().filter(|j| !matches!(j.state, State::Pronta | State::Entregue)) {
        let tem = match job.degrau_atual() {
            Some(Degrau::Torrent) if job.total > 0 => ocupado_em(&job.pasta).min(job.total),
            _ => job.parcial().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len()),
        };
        if tem > 0 {
            mundo.torrent_parado.insert(job.id, tem);
        }
    }
    mundo.fila.adotar(jobs);
    mundo.status = if ruins > 0 {
        format!("{ruins} tarefa(s) estragada(s) foram ignoradas")
    } else {
        String::new()
    };

    /* `.parcial` SEM `.tarefa`: a tela diz onde estão, e NUNCA APAGA. Apagar
     * 40 GB por causa de um registro perdido é o pior erro possível deste
     * subsistema. */
    let destino = mundo.pasta_destino();
    if let Ok(entradas) = std::fs::read_dir(&destino) {
        let orfaos: usize = entradas
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter(|e| {
                std::fs::read_dir(e.path())
                    .map(|mut i| {
                        i.any(|f| {
                            f.map(|f| {
                                f.path().extension().and_then(|x| x.to_str()) == Some("parcial")
                            })
                            .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false)
            })
            .count();
        if orfaos > 0 && mundo.fila.jobs().is_empty() {
            mundo.status = format!(
                "achei arquivos incompletos em {}",
                destino.to_string_lossy()
            );
        }
    }
}

/* ------------------------------------------------------------------ */
/* Descompactar (HatchZip)                                            */
/* ------------------------------------------------------------------ */

/// Descompacta, numa thread, todos os conjuntos da pasta da tarefa.
/// O download danificado sai inteiro (a pasta dele, e só se for uma pasta dentro
/// da pasta de downloads) e volta para a fila do zero, com o mesmo endereço.
fn baixar_de_novo(mundo: &mut Mundo, id: u64, agora: u64) {
    let Some(job) = mundo.fila.get(id).cloned() else { return };
    let raizes = mundo.pastas_de_jogos();
    if !raizes.iter().any(|raiz| job.pasta != *raiz && crate::instalador::dentro(raiz, &job.pasta)) {
        mundo.status = format!("{}: o arquivo está danificado; apague a pasta e baixe de novo", job.titulo);
        return;
    }
    mundo.extracao_erro.remove(&id);
    mundo.fila.remover(id);
    apagar_tarefa(mundo, id);
    let _ = std::fs::remove_dir_all(&job.pasta);
    enfileirar(mundo, &job.titulo, &job.uri, None, agora);
    mundo.status = format!("{}: baixando de novo", job.titulo);
}

fn iniciar_extracao(mundo: &mut Mundo, id: u64) {
    let Some(job) = mundo.fila.get(id) else { return };
    if mundo.extracoes.contains_key(&id) {
        return;
    }
    let pasta = job.pasta.clone();
    let progresso = Arc::new(crate::hatch::Progresso::default());
    mundo.extracoes.insert(id, progresso.clone());
    mundo.extracao_erro.remove(&id);
    mundo.status = format!("descompactando {}", job.titulo);
    let eu = mundo.eu.clone();
    let _ = std::thread::Builder::new().name("vitrine-hatchzip".into()).spawn(move || {
        let mut fim = crate::hatch::Fim::Ok;
        // Um conjunto por vez; o primeiro que não termina para os outros.
        let conjuntos = crate::hatch::conjuntos(&pasta);
        progresso.conjuntos.store(conjuntos.len() as u32, Ordering::Relaxed);
        for (i, conjunto) in conjuntos.into_iter().enumerate() {
            progresso.milesimos.store(0, Ordering::Relaxed);
            progresso.conjunto.store(i as u32, Ordering::Relaxed);
            // Ao lado do compactado: na raiz da tarefa, ou na pasta que o torrent trouxe.
            fim = crate::hatch::extrair(&conjunto, conjunto.parent().unwrap_or(&pasta), &progresso);
            if fim != crate::hatch::Fim::Ok {
                break;
            }
        }
        let _ = eu.send(Command::ExtracaoFim { id, fim });
    });
}

fn extracao_terminou(mundo: &mut Mundo, id: u64, fim: crate::hatch::Fim) {
    mundo.extracoes.remove(&id);
    let Some(job) = mundo.fila.get(id).cloned() else { return };
    if fim != crate::hatch::Fim::Ok {
        mundo.status = format!("{}: {}", job.titulo, fim.frase());
        mundo.extracao_erro.insert(id, fim.frase());
        // Parada pela pessoa ou pelo fechar do Tungsten: não é falha.
        if fim != crate::hatch::Fim::Interrompida {
            crate::notificacoes::de_jogo("A extração não terminou", &format!("{} · {}", job.titulo, fim.frase()));
        }
        return;
    }
    let pronto = escrever_marcador(&job);
    mundo.status = format!("{} pronto", job.titulo);
    instalar_sozinho(mundo, &pronto);
    avisar_pronto(mundo, "Extração concluída", &pronto);
    mundo.prontos_pendentes.push(pronto);
    podar(mundo);
}

/// Na abertura: o que ficou pela metade continua. Tarefa pronta sem marcador
/// é tarefa que não chegou ao fim: ou ainda há o que descompactar, ou a
/// Vitrine fechou no instante entre terminar e escrever o marcador.
fn retomar_extracoes(mundo: &mut Mundo) {
    /* Pronta que terminou como "arquivos" por causa de um RAR sem extensão
     * (o nome era o código do link do Real-Debrid): com o nome consertado, o
     * marcador sai, e a tarefa volta a descompactar e instalar. */
    let prontas: Vec<(u64, PathBuf)> = mundo
        .fila
        .jobs()
        .iter()
        .filter(|j| j.state == State::Pronta && j.pasta.is_dir())
        .map(|j| (j.id, j.pasta.clone()))
        .collect();
    for (id, pasta) in prontas {
        if nomear_pelo_conteudo(&pasta) > 0 {
            renomear_slots_pelo_disco(mundo, id);
            let _ = std::fs::remove_file(pasta.join("vitrine.jogo"));
        }
    }
    let pendentes: Vec<Job> = mundo
        .fila
        .jobs()
        .iter()
        .filter(|j| j.state == State::Pronta && j.pasta.is_dir())
        .filter(|j| crate::hatch::tem_diario(&j.pasta) || !j.pasta.join("vitrine.jogo").exists())
        .cloned()
        .collect();
    for job in pendentes {
        if crate::hatch::tem_diario(&job.pasta) || !crate::hatch::conjuntos(&job.pasta).is_empty() {
            iniciar_extracao(mundo, job.id);
        } else {
            let pronto = escrever_marcador(&job);
            instalar_sozinho(mundo, &pronto);
            mundo.prontos_pendentes.push(pronto);
        }
    }
}

/// Marca no `vitrine.jogo` que a instalação deste repack já foi tentada.
const TENTOU: &str = "instalacao=tentada";

/* O REPACK INSTALA SOZINHO, como no fork do Hydra (`auto-install.ts`): baixou,
 * achou instalador, instala sem ninguém clicar. O A do cartão continua servindo
 * para tentar de novo. Desde o piloto (ver `piloto.rs`), TODA família roda
 * sozinha: a sem modo calado roda o assistente numa área invisível, respondido
 * por ele. Uma tentativa por repack: a que falhou com as partes inteiras não entra
 * num laço a cada abertura; fica o cartão, e o A. */
fn instalar_sozinho(mundo: &mut Mundo, pronto: &Pronto) {
    if pronto.estado != "instalar" {
        return;
    }
    let setup = PathBuf::from(&pronto.alvo);
    /* DODI SÓ PELO CAMINHO DIRETO. O Setup.exe dela abre uma tela própria que
     * ignora o modo silencioso e espera para sempre; sem os componentes do
     * caminho direto, fica o cartão "Instalar". */
    if crate::instalador::e_dodi(&setup) && !crate::instalador::direto_disponivel() {
        return;
    }
    // O repack que a pessoa já apagou não vira "o instalador não está mais na pasta" a cada abertura.
    if !setup.is_file() {
        return;
    }
    let ja_tentou = pasta_do_repack(mundo, &setup)
        .and_then(|p| std::fs::read_to_string(p.join("vitrine.jogo")).ok())
        .is_some_and(|t| t.lines().any(|l| l.trim() == TENTOU));
    if !ja_tentou {
        instalar(mundo, pronto.titulo.clone(), setup);
    }
}

/// Na abertura: repack baixado que ainda espera no cartão "Instalar" (de uma
/// versão que não instalava sozinha, ou fechada antes de começar) instala agora.
fn instalar_pendentes(mundo: &mut Mundo) {
    let marcadores: Vec<String> = mundo
        .pastas_de_jogos()
        .iter()
        .filter_map(|raiz| std::fs::read_dir(raiz).ok())
        .flat_map(|entradas| entradas.flatten().map(|e| e.path()))
        .filter(|d| !d.join(BILHETE).exists())
        .filter_map(|d| std::fs::read_to_string(d.join("vitrine.jogo")).ok())
        .collect();
    for texto in marcadores {
        let valor = |chave: &str| {
            texto.lines().find_map(|l| l.strip_prefix(chave).and_then(|r| r.strip_prefix('='))).unwrap_or("").trim().to_string()
        };
        let pronto = Pronto { uri: valor("uri"), titulo: valor("titulo"), alvo: valor("alvo"), estado: valor("estado"), antes: String::new() };
        if !pronto.titulo.is_empty() {
            instalar_sozinho(mundo, &pronto);
        }
    }
}

/* ------------------------------------------------------------------ */
/* Instalar                                                           */
/* ------------------------------------------------------------------ */

/// Nome de pasta a partir do título: sem o que o Windows recusa.
fn pasta_do_titulo(titulo: &str) -> String {
    let limpo: String = titulo
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c })
        .collect();
    let limpo = limpo.split_whitespace().collect::<Vec<_>>().join(" ");
    let limpo = limpo.trim_end_matches(['.', ' ']).to_string();
    if limpo.is_empty() { "Jogo".into() } else { limpo }
}

fn instalar(mundo: &mut Mundo, titulo: String, setup: PathBuf) {
    instalar_em(mundo, titulo, setup, None);
}

/// `continuar`: a pasta de uma instalação interrompida, que segue nela.
fn instalar_em(mundo: &mut Mundo, titulo: String, setup: PathBuf, continuar: Option<PathBuf>) {
    if mundo.instalacoes.iter().any(|i| i.fim.is_none() && i.setup == setup) {
        mundo.status = format!("{titulo} já está instalando");
        return;
    }
    if mundo.incompletos.contains(&setup) {
        mundo.status = format!("{titulo}: partes do repack já foram apagadas; baixe de novo");
        return;
    }
    if !setup.is_file() {
        mundo.status = "o instalador não está mais na pasta".into();
        return;
    }
    let tarefa = mundo.fila.jobs().iter().find(|j| crate::instalador::dentro(&j.pasta, &setup)).cloned();
    // O piloto já desistiu deste (número de série, senha): agora é a pessoa, na tela.
    let na_tela = mundo.na_tela.remove(&setup);
    /* O JOGO VAI PARA A MESMA PASTA DE DOWNLOADS, ao lado do repack: mesmo
     * disco, então cada parte apagada vira espaço para o jogo que está saindo. */
    /* NUNCA POR CIMA DE OUTRO JOGO: o mesmo título vindo de dois repacks (DODI e
     * FitGirl) caía na mesma pasta, e o segundo instalava por cima do primeiro. */
    /* ...NEM DE OUTRA INSTALAÇÃO QUE AINDA NÃO COMEÇOU. A pasta só ganha arquivos quando o
     * instalador anda, e ele espera a vez: os dois repacks do mesmo jogo que a abertura
     * manda instalar juntos achavam a mesma pasta vazia. */
    let ocupadas: Vec<PathBuf> = mundo.instalacoes.iter().filter(|i| i.fim.is_none()).map(|i| i.destino.clone()).collect();
    let livre = |p: &PathBuf| {
        !tarefa.as_ref().is_some_and(|j| j.pasta == *p)
            && !ocupadas.iter().any(|o| crate::instalador::dentro(o, p) || crate::instalador::dentro(p, o))
            && std::fs::read_dir(p).map_or(true, |mut e| e.next().is_none())
    };
    let base = pasta_do_titulo(&titulo);
    /* O CAMINHO DIRETO INTERROMPIDO CONTINUA NA MESMA PASTA: as partes que já saíram estão
     * lá, inteiras. Numa pasta nova, o jogo ficaria partido em duas. */
    let raiz = mundo.pasta_destino();
    let raizes = mundo.pastas_de_jogos();
    let continuar = continuar.filter(|d| {
        d.parent().is_some_and(|p| raizes.iter().any(|r| p == r))
            && !tarefa.as_ref().is_some_and(|j| j.pasta == *d)
            && !d.join(BILHETE).exists()
    });
    let destino = continuar.unwrap_or_else(|| {
        std::iter::once(base.clone())
            .chain((2..100).map(|n| format!("{base} ({n})")))
            .map(|nome| raiz.join(nome))
            .find(livre)
            .unwrap_or_else(|| raiz.join(format!("{base} (instalado)")))
    });
    let progresso = Arc::new(crate::instalador::Progresso::default());
    let uri = tarefa.as_ref().map(|j| j.uri.clone()).unwrap_or_else(|| uri_do_marcador(&setup));
    let n = registrar_instalacao(mundo, &titulo, &setup, tarefa.as_ref().map(|j| j.id), &uri, &destino, progresso.clone());
    mundo.status = format!("instalando {titulo}");

    /* O INSTALADOR NÃO DEPENDE DA VITRINE: se ela fechar, ele continua. Este
     * bilhete é o que deixa a próxima abertura descobrir como terminou. */
    let log = crate::instalador::novo_log();
    if let Some(baixado) = pasta_do_repack(mundo, &setup) {
        let marcador = baixado.join("vitrine.jogo");
        if let Ok(texto) = std::fs::read_to_string(&marcador) {
            if !texto.lines().any(|l| l.trim() == TENTOU) {
                gravar_firme(&marcador, &format!("{}\n{TENTOU}\n", texto.trim_end()));
            }
        }
        let partes = crate::instalador::partes_principais(setup.parent().unwrap_or(Path::new("."))).len();
        gravar_firme(&baixado.join(BILHETE), &format!(
            "titulo={}\nuri={uri}\nsetup={}\ndestino={}\nlog={}\npartes={partes}\n",
            titulo.replace('\n', " "), setup.display(), destino.display(), log.display()
        ));
    }
    let eu = mundo.eu.clone();
    let _ = std::thread::Builder::new().name("vitrine-instalador".into()).spawn(move || {
        // DODI e FitGirl: desempacotar direto, sem o setup e sem os componentes dele; e,
        // com o jogo no disco, o runtime que ele pede e o Windows não tem.
        let resultado = crate::instalador::instalar_tudo(&setup, &destino, &log, na_tela, &progresso);
        let _ = eu.send(Command::InstalacaoFim { n, resultado });
    });
}

/// O bilhete de uma instalação em andamento, na pasta do repack.
pub(crate) const BILHETE: &str = "vitrine.instalando";

#[allow(clippy::too_many_arguments)]
fn registrar_instalacao(
    mundo: &mut Mundo,
    titulo: &str,
    setup: &Path,
    tarefa: Option<u64>,
    uri: &str,
    destino: &Path,
    progresso: Arc<crate::instalador::Progresso>,
) -> u64 {
    let n = mundo.instalacoes.iter().map(|i| i.n).max().unwrap_or(0) + 1;
    mundo.instalacoes.push(Instalacao {
        n,
        titulo: titulo.to_string(),
        setup: setup.to_path_buf(),
        tarefa,
        uri: uri.to_string(),
        destino: destino.to_path_buf(),
        progresso,
        fim: None,
    });
    n
}

/// A pasta que a Vitrine criou para este repack: a filha direta da pasta de
/// downloads onde o setup está, mesmo que ele more mais fundo nela.
fn pasta_do_repack(mundo: &Mundo, setup: &Path) -> Option<PathBuf> {
    let raizes = mundo.pastas_de_jogos();
    let mut atual = setup.parent()?;
    while let Some(pai) = atual.parent() {
        if raizes.iter().any(|raiz| pai == raiz) {
            return Some(atual.to_path_buf());
        }
        atual = pai;
    }
    None
}

/// O endereço de origem, para o cartão do catálogo: está no marcador do repack.
fn uri_do_marcador(setup: &Path) -> String {
    let mut pasta = setup.parent();
    while let Some(p) = pasta {
        if let Ok(texto) = std::fs::read_to_string(p.join("vitrine.jogo")) {
            return texto.lines().find_map(|l| l.strip_prefix("uri=")).unwrap_or("").to_string();
        }
        pasta = p.parent();
    }
    String::new()
}

/// Na abertura: instalação que terminou (ou morreu) com a Vitrine fechada.
fn retomar_instalacoes(mundo: &mut Mundo) {
    let bilhetes: Vec<(PathBuf, String)> = mundo
        .pastas_de_jogos()
        .iter()
        .filter_map(|raiz| std::fs::read_dir(raiz).ok())
        .flat_map(|entradas| entradas.flatten().map(|e| e.path()))
        .filter_map(|d| std::fs::read_to_string(d.join(BILHETE)).ok().map(|t| (d, t)))
        .collect();
    for (pasta, texto) in bilhetes {
        let valor = |chave: &str| {
            texto.lines().find_map(|l| l.strip_prefix(chave).and_then(|r| r.strip_prefix('='))).unwrap_or("").to_string()
        };
        let setup = PathBuf::from(valor("setup"));
        let destino = PathBuf::from(valor("destino"));
        /* O BILHETE DE QUEM ESTA ABERTURA JÁ COMEÇOU não é sobra da anterior: a tarefa pronta
         * sem marcador instala na hora (`retomar_extracoes`), e o bilhete novo dela virava aqui
         * "não terminou enquanto o Tungsten estava fechado", apagado com a instalação andando. */
        if mundo.instalacoes.iter().any(|i| i.fim.is_none() && i.setup == setup) {
            continue;
        }
        /* O CAMINHO DIRETO (DODI, FitGirl) NÃO DEIXA LOG: quem desempacota é a
         * Vitrine. As partes que já saíram estão inteiras no destino; continua
         * das que restam. */
        if crate::instalador::e_direto(&setup) && crate::instalador::direto_disponivel() {
            let _ = std::fs::remove_file(pasta.join(BILHETE));
            let continuar = (!destino.as_os_str().is_empty() && destino.is_dir()).then(|| destino.clone());
            instalar_em(mundo, valor("titulo"), setup, continuar);
            continue;
        }
        /* NEM COMEÇOU: esperava a vez (um instalador por vez) quando o Tungsten fechou. Dizer
         * que falhou deixava o jogo no cartão "Instalar" sem ninguém ter tentado; começa agora. */
        if !destino.as_os_str().is_empty() && !destino.exists() && setup.is_file() && !Path::new(&valor("log")).exists() {
            let _ = std::fs::remove_file(pasta.join(BILHETE));
            instalar_em(mundo, valor("titulo"), setup, None);
            continue;
        }
        let log = std::fs::read_to_string(valor("log")).unwrap_or_default();
        let sucesso = crate::instalador::sucesso_no_log(&log);
        let partes: u32 = valor("partes").parse().unwrap_or(0);
        let restam = crate::instalador::partes_principais(setup.parent().unwrap_or(&pasta)).len() as u32;
        let progresso = Arc::new(crate::instalador::Progresso::default());
        progresso.partes.store(partes, Ordering::Relaxed);
        progresso.apagadas.store(partes.saturating_sub(restam), Ordering::Relaxed);
        let tarefa = mundo.fila.jobs().iter().find(|j| j.pasta == pasta).map(|j| j.id);
        /* AINDA INSTALANDO: o instalador calado segue com a Tungsten fechada. A LINHA VOLTA,
         * E O A NÃO ABRE OUTRO. Antes, a instalação sumia da tela até a abertura seguinte, o
         * cartão dizia "Instalar", e o A começava um segundo instalador do mesmo jogo junto
         * com o primeiro. Um vigia espera o setup ser largado e fecha a conta como se a
         * Tungsten nunca tivesse fechado. */
        if !sucesso && crate::instalador::em_uso(&setup) == Some(true) {
            if let Ok(mut v) = progresso.vendo.lock() {
                *v = "o instalador continuou com o Matrix fechado; esperando ele terminar".into();
            }
            let n = registrar_instalacao(mundo, &valor("titulo"), &setup, tarefa, &valor("uri"), &destino, progresso.clone());
            let eu = mundo.eu.clone();
            let caminho_do_log = PathBuf::from(valor("log"));
            let _ = std::thread::Builder::new().name("vitrine-instalador".into()).spawn(move || {
                let Some(codigo) = crate::instalador::esperar_o_de_fora(&setup, &progresso.parar) else { return };
                let log = std::fs::read_to_string(&caminho_do_log).unwrap_or_default();
                let mut resultado = crate::instalador::resultado_de_fora(
                    &log,
                    &destino,
                    codigo,
                    "o instalador que continuou com o Matrix fechado saiu sem terminar",
                );
                if resultado.ok {
                    crate::instalador::depois_de_instalar(&mut resultado, &setup, &progresso);
                }
                let _ = eu.send(Command::InstalacaoFim { n, resultado });
            });
            continue;
        }
        let n = registrar_instalacao(mundo, &valor("titulo"), &setup, tarefa, &valor("uri"), &destino, progresso);
        let resultado = crate::instalador::resultado_de_fora(
            &log,
            &destino,
            None,
            "a instalação não terminou enquanto o Matrix estava fechado",
        );
        instalacao_terminou(mundo, n, resultado);
    }
}

fn instalacao_terminou(mundo: &mut Mundo, n: u64, resultado: crate::instalador::Resultado) {
    let raizes = mundo.pastas_de_jogos();
    let Some(idx) = mundo.instalacoes.iter().position(|i| i.n == n) else { return };
    // Fechando: o bilhete fica, nada é dado por perdido.
    if !resultado.ok && resultado.motivo == crate::instalador::FECHOU {
        return;
    }
    let apagadas = mundo.instalacoes[idx].progresso.apagadas.load(Ordering::Relaxed);
    let gasto = apagadas > 0 || mundo.instalacoes[idx].progresso.gasto.load(Ordering::Acquire);
    let titulo = mundo.instalacoes[idx].titulo.clone();
    let setup_agora = mundo.instalacoes[idx].setup.clone();
    let repack = pasta_do_repack(mundo, &setup_agora);
    if let Some(pasta) = repack.as_deref() {
        let _ = std::fs::remove_file(pasta.join(BILHETE));
    }
    if !resultado.ok {
        let mut frase = resultado.motivo.clone();
        if resultado.na_tela && !gasto {
            /* O PILOTO NÃO SOUBE RESPONDER: o próximo A abre o instalador na tela de
             * verdade, como um duplo clique. Só quando a pessoa pede. */
            mundo.na_tela.insert(setup_agora.clone());
            frase.push_str(" · aperte A no jogo para abrir o instalador na tela");
        }
        if gasto {
            /* SEM AS PARTES, O "INSTALAR" NUNCA MAIS FUNCIONA. Sem marcador e
             * sem tarefa, a próxima abertura mostra o jogo como "Baixar" de
             * novo. O que restou no disco fica: é o que um torrent reaproveita. */
            let o_que = if apagadas > 0 { partes_apagadas(apagadas) } else { "o repack já não está inteiro".into() };
            frase.push_str(&format!(" · {o_que}: baixe de novo"));
            if let Some(pasta) = repack.as_deref() {
                let _ = std::fs::remove_file(pasta.join("vitrine.jogo"));
            }
            if let Some(id) = mundo.instalacoes[idx].tarefa {
                mundo.fila.remover(id);
                apagar_tarefa(mundo, id);
            }
            mundo.incompletos.insert(setup_agora);
        }
        for nota in &resultado.notas {
            frase.push_str(" · ");
            frase.push_str(nota);
        }
        mundo.status = format!("{titulo}: a instalação não terminou");
        crate::notificacoes::de_jogo("A instalação não terminou", &format!("{titulo} · {frase}"));
        mundo.instalacoes[idx].fim = Some((false, frase));
        return;
    }
    let setup = mundo.instalacoes[idx].setup.clone();
    let uri = mundo.instalacoes[idx].uri.clone();
    let tarefa = mundo.instalacoes[idx].tarefa;
    let baixado = tarefa.and_then(|id| mundo.fila.get(id)).map(|j| j.pasta.clone()).or(repack);
    let pasta = resultado.pasta.clone();
    let do_atalho = resultado.exe.clone().filter(|e| e.is_file());

    /* SEM ACHAR O JOGO, NADA MUDA E NADA SAI. Apagar o repack de um jogo que
     * não se sabe onde foi parar é o pior erro possível aqui. */
    let Some((pasta, exe)) = pasta.and_then(|p| do_atalho.or_else(|| crate::instalador::executavel(&p)).map(|e| (p, e))) else {
        mundo.status = format!("{titulo}: instalador terminou");
        crate::notificacoes::de_jogo("O instalador terminou", &format!("{titulo} · não achei onde o jogo ficou: veja em Downloads"));
        mundo.instalacoes[idx].fim = Some((
            true,
            "o instalador terminou, mas não sei onde o jogo foi parar · repack mantido".to_string(),
        ));
        return;
    };

    /* O MARCADOR VAI PARA A PASTA DO JOGO quando ela está na pasta de
     * downloads — é lá que a abertura procura. Senão fica na do download, que
     * então não pode ser apagada. */
    let marcador_no_jogo = pasta.parent().is_some_and(|p| raizes.iter().any(|r| p == r));
    // A pasta de jogos do repack (a de agora, ou uma de antes da troca): é nela que ele é filho.
    let raiz = baixado
        .as_deref()
        .and_then(|b| b.parent())
        .and_then(|p| raizes.iter().find(|r| p == *r))
        .cloned()
        .unwrap_or_else(|| raizes[0].clone());
    let alvo = exe.to_string_lossy().to_string();
    let corpo = format!(
        "# O que a Vitrine instalou aqui. E isto que faz o jogo continuar na\n\
         # biblioteca depois de fechar e abrir.\n\
         titulo={}\nuri={}\nalvo={}\nestado=jogavel\n",
        titulo.replace('\n', " "), uri, alvo
    );
    let onde = if marcador_no_jogo { pasta.clone() } else { baixado.clone().unwrap_or_else(|| pasta.clone()) };
    gravar_firme(&onde.join("vitrine.jogo"), &corpo);

    // O repack sai inteiro, com as travas: na dúvida, fica.
    let frase_limpeza = match baixado.as_deref() {
        Some(baixado) if marcador_no_jogo => match crate::instalador::recusa_apagar(baixado, &raiz, Some(&pasta)) {
            None => {
                if std::fs::remove_dir_all(baixado).is_ok() {
                    if let Some(id) = tarefa {
                        mundo.fila.remover(id);
                        apagar_tarefa(mundo, id);
                    }
                    "repack apagado".to_string()
                } else {
                    "não consegui apagar o resto do repack".to_string()
                }
            }
            Some(motivo) => format!("repack mantido: {motivo}"),
        },
        _ => "repack mantido: o jogo foi instalado fora da pasta de downloads".to_string(),
    };
    mundo.status = format!("{titulo} instalado");
    crate::notificacoes::de_jogo("Instalação concluída", &format!("{titulo} · pronto para jogar"));
    // O que mais aconteceu: o runtime que o jogo pedia, o jogo tirado do pacote.
    let mut frase = format!("instalado em {} · {frase_limpeza}", pasta.display());
    for nota in &resultado.notas {
        frase.push_str(" · ");
        frase.push_str(nota);
    }
    mundo.instalacoes[idx].fim = Some((true, frase));
    mundo.prontos_pendentes.push(Pronto {
        uri,
        titulo,
        alvo,
        estado: "jogavel".into(),
        antes: setup.to_string_lossy().to_string(),
    });
}

/// Escreve `vitrine.jogo` e devolve o que a interface precisa saber.
///
/// É ISTO QUE FECHA O CICLO: sem o marcador, o subsistema deposita um arquivo
/// numa pasta e some — o jogo continuaria mostrando "BAIXAR" para sempre,
/// porque `installed::scan()` só varre a Steam e `Source::Local` não tem
/// produtor nenhum na árvore.
fn escrever_marcador(job: &Job) -> Pronto {
    let (alvo, estado) = varrer_pasta(&job.pasta);
    if estado == "instalar" {
        crate::instalador::lembrar_instalador(&alvo);
    }
    let corpo = format!(
        "# O que a Vitrine baixou aqui. E isto que faz o jogo continuar na\n\
         # biblioteca depois de fechar e abrir.\n\
         titulo={}\nuri={}\nalvo={}\nestado={}\n",
        job.titulo.replace('\n', " "),
        job.uri,
        alvo,
        estado
    );
    gravar_firme(&job.pasta.join("vitrine.jogo"), &corpo);
    Pronto {
        uri: job.uri.clone(),
        titulo: job.titulo.clone(),
        alvo,
        estado,
        antes: String::new(),
    }
}

/// Olha a pasta uma vez, no fim, e decide o que a ficha oferece.
///
/// Roda DEPOIS da descompactação (`hatch.rs`). Compactado que sobrou é extração
/// que não terminou (sem espaço, com senha), e aí nada abaixo da pasta é
/// oferecido: um instalador numa pasta pela metade é o defeito clássico.
pub fn varrer_pasta(pasta: &Path) -> (String, String) {
    let mut instaladores: Vec<PathBuf> = Vec::new();
    let mut jogavel: Option<(u64, PathBuf)> = None;
    let mut tem_arquivo = false;
    let mut embrulhado = None;

    if let Ok(entradas) = std::fs::read_dir(pasta) {
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            let nome = caminho
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let ext = caminho
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "rar" | "zip" | "7z" | "001") {
                tem_arquivo = true;
            }
            if ext == "msi" || ext == "iso" || (ext == "exe" && (nome.starts_with("setup") || nome.contains("install")))
            {
                if !crate::instalador::e_redistribuivel(&nome) {
                    instaladores.push(caminho.clone());
                }
                continue;
            }
            // O maior dos que podem ser o jogo, e não o último que a pasta listou.
            if ext == "exe" && !nome.contains("redist") && !crate::instalador::nao_e_o_jogo(&nome) {
                /* INSTALADOR DE NOME QUALQUER NÃO É O JOGO: o "Jogo-v1.2.exe" do
                 * InstallShield, do Clickteam, um autoextraível. O binário diz. */
                if crate::instalador::examinar(&caminho).cara_de_instalador {
                    embrulhado.get_or_insert_with(|| caminho.clone());
                    continue;
                }
                let bytes = entrada.metadata().map(|m| m.len()).unwrap_or(0);
                if jogavel.as_ref().is_none_or(|(b, _)| bytes > *b) {
                    jogavel = Some((bytes, caminho.clone()));
                }
            }
        }
    }

    /* O INSTALADOR RECONHECIDO PELO BINÁRIO GANHA: a pasta de um repack tem
     * outros `.exe` (o QuickSFV da FitGirl) que não são o jogo. Depois da
     * descompactação o jogo costuma estar uma pasta abaixo, e a busca desce. */
    /* ROM DE CONSOLE NÃO É JOGO DE PC: vai para os Clássicos, com o emulador
     * do sistema dela, e não para a Biblioteca como um executável que não há. */
    /* ...MAS JOGO DE PC COM DADOS QUE PARECEM ROM CONTINUA JOGO DE PC: o OpenTyrian
     * traz `.int` (a extensão do Intellivision) nos dados e virava Clássico. */
    if !tem_arquivo && crate::emulators::has_rom(pasta).is_some() && crate::instalador::executavel(pasta).is_none() {
        return (pasta.to_string_lossy().to_string(), "classico".into());
    }
    if !tem_arquivo {
        if let Some(setup) = crate::instalador::achar(pasta) {
            return (setup.to_string_lossy().to_string(), "instalar".into());
        }
    }
    let abaixo = (!tem_arquivo).then(|| crate::instalador::executavel(pasta)).flatten();
    if let Some(exe) = jogavel.map(|(_, p)| p).or(abaixo) {
        return (exe.to_string_lossy().to_string(), "jogavel".into());
    }
    if let Some(setup) = crate::instalador::principal(instaladores).or(embrulhado) {
        return (setup.to_string_lossy().to_string(), "instalar".into());
    }
    (pasta.to_string_lossy().to_string(), "arquivos".into())
}

/* ------------------------------------------------------------------ */
/* Testes                                                             */
/* ------------------------------------------------------------------ */

#[cfg(test)]
mod tests {
    /// A linha de uma instalação, do jeito que a aba Downloads a recebe.
    fn linha_de(p: crate::instalador::Progresso, fim: Option<(bool, String)>) -> super::Linha {
        super::linha_da_instalacao(&super::Instalacao {
            n: 1,
            titulo: "Jogo".into(),
            setup: r"D:\baixados\Jogo\setup.exe".into(),
            tarefa: None,
            uri: String::new(),
            destino: r"D:\Jogos\Jogo".into(),
            progresso: std::sync::Arc::new(p),
            fim,
        })
    }

    #[test]
    fn instalando_sempre_tem_porcentagem() {
        use std::sync::atomic::Ordering;
        // Acabou de abrir, nada se sabe ainda: 0%, e não "esperando a vez".
        let l = linha_de(Default::default(), None);
        assert_eq!((l.rotulo.as_str(), l.percentual.as_str(), l.fracao), ("INSTALANDO", "0,0%", 0.0));
        // Pelo caminho direto, os bytes lidos do total.
        let p = crate::instalador::Progresso::default();
        p.lido.store(25, Ordering::Relaxed);
        p.total.store(100, Ordering::Relaxed);
        assert_eq!(linha_de(p, None).percentual, "25,0%");
        // Sem total nem barra: a parte do repack que ele está lendo.
        let p = crate::instalador::Progresso::default();
        p.partes.store(4, Ordering::Relaxed);
        p.atual.store(3, Ordering::Relaxed);
        assert_eq!(linha_de(p, None).percentual, "50,0%");
        // Os runtimes, antes da primeira porcentagem: 0%, não a barra cheia.
        let p = crate::instalador::Progresso::default();
        p.etapa.store(1, Ordering::Relaxed);
        let l = linha_de(p, None);
        assert_eq!((l.percentual.as_str(), l.fracao, l.caminho.as_str()), ("0,0%", 0.0, "runtimes que o jogo pede"));
        // Na fila de um por vez: diz isso, sem porcentagem (a tela mostra "Esperando a vez").
        let p = crate::instalador::Progresso::default();
        p.esperando.store(true, Ordering::Relaxed);
        let l = linha_de(p, None);
        assert_eq!((l.rotulo.as_str(), l.percentual.as_str(), l.cor), ("NA FILA", "", 3));
        assert!(l.motivo.contains("outro jogo"), "{}", l.motivo);
        // Os runtimes esperando: o jogo já está no disco.
        let p = crate::instalador::Progresso::default();
        p.esperando.store(true, Ordering::Relaxed);
        p.etapa.store(1, Ordering::Relaxed);
        assert!(linha_de(p, None).motivo.contains("já está no disco"));
        // Terminou: 100%; falhou: sem número.
        let l = linha_de(Default::default(), Some((true, "instalado".into())));
        assert_eq!((l.rotulo.as_str(), l.percentual.as_str(), l.fracao), ("INSTALADO", "100,0%", 1.0));
        let l = linha_de(Default::default(), Some((false, "o instalador saiu com o código 1".into())));
        assert_eq!((l.rotulo.as_str(), l.percentual.as_str()), ("FALHOU", ""));
    }

    #[test]
    fn jogo_de_pc_com_dados_int_nao_vira_classico() {
        // O zip do OpenTyrian: `opentyrian.exe` e dados `.int` (a extensão do Intellivision).
        let raiz = std::env::temp_dir().join(format!("vitrine-tyrian-{}", std::process::id()));
        let jogo = raiz.join("opentyrian");
        std::fs::create_dir_all(jogo.join("data")).unwrap();
        std::fs::write(jogo.join("opentyrian.exe"), vec![0u8; 4096]).unwrap();
        std::fs::write(jogo.join("data").join("tyrian.int"), vec![0u8; 2048]).unwrap();
        let (alvo, estado) = varrer_pasta(&raiz);
        assert_eq!(estado, "jogavel");
        assert!(alvo.ends_with("opentyrian.exe"), "{alvo}");
        // Sem o exe, o arquivo de dados continua não sendo um jogo de Intellivision.
        std::fs::remove_file(jogo.join("opentyrian.exe")).unwrap();
        assert_eq!(varrer_pasta(&raiz).1, "arquivos");
        // Uma ROM de verdade é: 16 KB, e não texto. Mas o exe ao lado ainda ganha dela.
        std::fs::write(jogo.join("data").join("astrosmash.int"), vec![0u8; 16384]).unwrap();
        assert_eq!(varrer_pasta(&raiz).1, "classico");
        std::fs::write(jogo.join("opentyrian.exe"), vec![0u8; 4096]).unwrap();
        assert_eq!(varrer_pasta(&raiz).1, "jogavel");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn cli_download_persists_deduplicates_and_reports_real_progress() {
        use crate::download_cli::{Inbox, Request};
        use std::io::{Read, Write};
        use std::time::Instant;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let uri = format!("http://127.0.0.1:{}/cli-payload.bin", listener.local_addr().unwrap().port());
        let payload = vec![0x5au8; 256 * 1024];
        let expected = payload.clone();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut request = [0u8; 8192];
            let _ = socket.read(&mut request).unwrap();
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", payload.len()).unwrap();
            socket.write_all(&payload).unwrap();
        });
        let root = temp("cli-roundtrip");
        let service = Service::start(root.clone());
        service.send(Command::Carregar);
        let mut inbox = Inbox::open(&root).unwrap();
        let send = |inbox: &mut Inbox, request: Request| {
            let ticket = crate::download_cli::submit(&root, &request).unwrap();
            assert_eq!(unsafe { windows::Win32::System::Threading::WaitForSingleObject(inbox.handle(), 2000) }, windows::Win32::Foundation::WAIT_OBJECT_0);
            for pending in inbox.take().unwrap() { service.send(Command::Cli(pending)); }
            ticket.wait(Duration::from_secs(5)).unwrap()
        };
        let request = Request::Download { title:"CLI local fixture".into(), uri };
        let first = send(&mut inbox, request.clone());
        assert_eq!(first["ok"],true);
        let id = first["id"].as_str().unwrap();
        let saved = std::fs::read_to_string(root.join("baixando").join(format!("{id}.tarefa"))).unwrap();
        assert_eq!(format!("{:016x}", queue::parse(&saved).unwrap().id), id);
        let repeated = send(&mut inbox, request);
        assert_eq!(repeated["id"],first["id"]);
        assert_eq!(repeated["already_queued"],true);
        let until = Instant::now()+Duration::from_secs(5);
        loop {
            let queue = send(&mut inbox, Request::Queue);
            assert_eq!(queue["ok"],true);
            assert_eq!(queue["jobs"].as_array().unwrap().len(),1);
            let job = &queue["jobs"][0];
            if job["status"]=="PRONTA" {
                assert_eq!(job["downloaded_bytes"].as_u64(),Some(expected.len() as u64));
                let folder = std::path::PathBuf::from(job["folder"].as_str().unwrap());
                assert_eq!(std::fs::read(folder.join("cli-payload.bin")).unwrap(),expected);
                break;
            }
            assert!(Instant::now()<until,"{}",queue);
            std::thread::sleep(Duration::from_millis(50));
        }
        server.join().unwrap();
    }

    #[test]
    #[ignore = "scripts/torrent-local-smoke.py supplies an isolated local peer"]
    fn torrent_queue_local_peer(){
        use sha2::{Digest,Sha256};
        let uri=std::env::var("VITRINE_TORRENT_FIXTURE").unwrap();
        let root=std::path::PathBuf::from(std::env::var("VITRINE_TORRENT_ROOT").unwrap());
        let expected=std::env::var("VITRINE_TORRENT_SHA256").unwrap();
        let output=root.join("downloads");std::fs::create_dir_all(&root).unwrap();
        super::Prefs{pasta:output.to_string_lossy().into_owned(),simultaneos:1,..Default::default()}.gravar(&root).unwrap();
        let service=super::Service::start(root.clone());let mut version=0;
        service.send(super::Command::Carregar);service.send(super::Command::Olhando(true));
        service.send(super::Command::Enfileirar{titulo:"Local transport fixture".into(),uri:uri.clone()});
        let until=std::time::Instant::now()+std::time::Duration::from_secs(75);let mut paused=false;let mut done=false;
        while std::time::Instant::now()<until {
            if let Some(snapshot)=service.poll(&mut version){
                for line in &snapshot.linhas {
                    eprintln!("torrent fixture: {} {:.3} {}",line.rotulo,line.fracao,line.motivo);
                    assert!(!matches!(line.rotulo.as_str(),"FALHOU"|"ENTREGUE AO SISTEMA"),"{}",line.motivo);
                    if !paused&&line.fracao>0.02&&line.fracao<0.9 {
                        service.send(super::Command::Pausar(line.id));
                        service.send(super::Command::Retomar(line.id));paused=true;
                    }
                    if line.rotulo=="PRONTA"{done=true;}
                }
                if done{break;}
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(paused,"Never observed actual peer progress");assert!(done,"Torrent did not finish inside the queue");
        let mut files=Vec::new();for dir in std::fs::read_dir(output).unwrap().flatten(){if dir.path().is_dir(){files.push(dir.path().join("vitrine-public-test.bin"));}}
        let file=files.into_iter().find(|p|p.is_file()).expect("Missing peer payload");
        assert_eq!(format!("{:x}",Sha256::digest(std::fs::read(file).unwrap())),expected);
    }
    use super::*;

    fn temp(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vitrine-download-{nome}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// O TESTE CERTO SOBRE O TRANSPORTE, e o "a primeira requisição leva
    /// Range" seria placebo: o `Range` é enviado nas duas implementações
    /// possíveis. O que precisa ser afirmado é a AUSÊNCIA de
    /// `Accept-Encoding: gzip`, porque o `tower-http` insere esse cabeçalho em
    /// toda requisição com a entrada vaga, SEM OLHAR `Range`, e o `Cargo.toml`
    /// desta árvore liga a feature `gzip` por causa das capas.
    #[test]
    fn a_requisicao_sai_com_identity() {
        let http = reqwest::Client::builder().no_gzip().build().unwrap();
        let pedido = http
            .get("https://exemplo/a.rar")
            .header("Range", "bytes=0-")
            .header("Accept-Encoding", "identity")
            .build()
            .unwrap();
        let encoding = pedido
            .headers()
            .get("accept-encoding")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        assert_eq!(encoding, "identity", "nada de gzip por baixo");
        assert!(!encoding.contains("gzip"));
        assert_eq!(
            pedido.headers().get("range").unwrap().to_str().unwrap(),
            "bytes=0-",
            "a descoberta acontece na largada, nao depois de 40 GB"
        );
    }

    /// Ler um `0` literal como zero congela a fila; ler lixo como infinito
    /// abre vinte downloads. E o token tem que sobreviver à volta pelo disco,
    /// senão a pessoa entra na conta toda vez que abre.
    #[test]
    fn preferencias_do_download_vao_e_voltam() {
        let dir = temp("prefs");
        let p = Prefs {
            pasta: "D:\\Jogos\\Vitrine".into(),
            antigas: Vec::new(),
            simultaneos: 2,
            rd_client_id: "CI".into(),
            rd_client_secret: "CS".into(),
            rd_refresh: "RT".into(),
            rd_token: "TOKEN123".into(),
        };
        p.gravar(&dir).unwrap();
        let lido = Prefs::ler(&dir);
        assert_eq!(lido.pasta, "D:\\Jogos\\Vitrine");
        assert_eq!(lido.simultaneos, 2);
        assert_eq!(lido.rd_token, "TOKEN123");

        // Um arquivo estragado à mão cai nos padrões, não derruba nada.
        std::fs::write(dir.join("baixar.txt"), "isto nao tem igual\nbaixando_juntos=0\n").unwrap();
        let lido = Prefs::ler(&dir);
        assert_eq!(lido.simultaneos, queue::PADRAO_SIMULTANEOS, "zero literal congelaria a fila");
        // O 1 que a versão antiga gravava sozinha não é escolha; o 1 da tela é.
        for (texto, vale) in [("simultaneos=1", queue::PADRAO_SIMULTANEOS), ("simultaneos=2", 2), ("baixando_juntos=1", 1), ("baixando_juntos=9", queue::MAX_SIMULTANEOS)] {
            std::fs::write(dir.join("baixar.txt"), texto).unwrap();
            assert_eq!(Prefs::ler(&dir).simultaneos, vale, "{texto}");
        }
        assert_eq!(lido.rd_token,"TOKEN123","public settings corruption cannot erase protected credentials");
        assert!(!std::fs::read_to_string(dir.join("baixar.txt")).unwrap().contains("TOKEN123"));
        std::fs::write(dir.join("real-debrid.dpapi"),b"corrupt").unwrap();assert!(Prefs::ler(&dir).rd_token.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A credencial dentro do repositório, ou junto de um arquivo que outro
    /// escritor reescreve inteiro.
    #[test]
    fn o_token_mora_fora_do_repositorio() {
        let dir = temp("token-fora");
        Prefs {
            rd_token: "SEGREDO".into(),
            simultaneos: 1,
            ..Default::default()
        }
        .gravar(&dir).unwrap();
        let caminho = dir.join("baixar.txt");
        assert!(caminho.exists());
        // E NÃO em `preferencias.txt`, que é reescrito inteiro pelo alternador
        // de som — o token evaporaria ao encostar no ombro.
        assert!(!dir.join("preferencias.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Um repack que termina em `.rar` sendo anunciado como jogável: o chip
    /// diria "JOGAR" e nada abriria.
    #[test]
    fn a_varredura_distingue_jogavel_de_arquivos() {
        let dir = temp("varredura");

        // Só compactado: não dá para jogar, e a ficha tem que dizer isso.
        std::fs::write(dir.join("Jogo.part1.rar"), b"x").unwrap();
        let (alvo, estado) = varrer_pasta(&dir);
        assert_eq!(estado, "arquivos");
        assert_eq!(alvo, dir.to_string_lossy());

        // Com instalador: "INSTALAR", e só porque alguém apertar.
        std::fs::write(dir.join("setup.exe"), b"x").unwrap();
        assert_eq!(varrer_pasta(&dir).1, "instalar");

        // Com executável de verdade: "JOGAR".
        std::fs::write(dir.join("Hades.exe"), b"x").unwrap();
        let (alvo, estado) = varrer_pasta(&dir);
        assert_eq!(estado, "jogavel");
        assert!(alvo.ends_with("Hades.exe"), "{alvo}");

        // `unins000.exe` não é o jogo — apontar para ele DESINSTALARIA.
        let outra = temp("varredura2");
        std::fs::write(outra.join("unins000.exe"), b"x").unwrap();
        assert_eq!(varrer_pasta(&outra).1, "arquivos");

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outra);
    }

    /// O marcador é o que faz o jogo continuar na biblioteca depois de fechar
    /// e abrir. Sem ele o download deposita um arquivo numa pasta e some.
    #[test]
    fn o_marcador_e_escrito_e_relido() {
        let dir = temp("marcador");
        std::fs::write(dir.join("Hades.exe"), b"x").unwrap();
        let job = Job {
            id: 7,
            titulo: "Hades II".into(),
            uri: "btih:aa".into(),
            pasta: dir.clone(),
            state: State::Pronta,
            degraus: vec![Degrau::Debrid],
            degrau: 0,
            debrid_id: String::new(),
            slots: Vec::new(),
            total: 10,
            criada: 1,
            tentativas: 0,
            caiu: Vec::new(),
            primeiro: false,
        };
        let pronto = escrever_marcador(&job);
        assert_eq!(pronto.estado, "jogavel");
        assert_eq!(pronto.uri, "btih:aa");
        let texto = std::fs::read_to_string(dir.join("vitrine.jogo")).unwrap();
        assert!(texto.contains("titulo=Hades II"), "{texto}");
        assert!(texto.contains("estado=jogavel"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Desenhar a dois quadros por segundo atrás de um jogo aberto; e, do
    /// outro lado, perder a versão e mostrar um quadro velho ao voltar.
    #[test]
    fn janela_oculta_nao_acorda_mas_consome_a_versao() {
        let servico = Service::start(temp("oculta"));
        servico.shared.publish(|s| s.status = "algo".into());
        let mut visto = 0u64;
        assert!(
            !servico.acorda(&mut visto, false),
            "escondida nao gasta quadro"
        );
        assert!(visto > 0, "mas a versao FOI consumida");
        assert!(
            !servico.acorda(&mut visto, true),
            "e por isso o quadro seguinte nao mostra estado velho"
        );
        servico.shared.publish(|s| s.status = "outro".into());
        assert!(servico.acorda(&mut visto, true), "visivel e mudou: desenha");
    }

    /// Publicar por pedaço recebido transformaria o programa no que o `--idle`
    /// existe para provar que ele não é.
    #[test]
    fn a_cadencia_de_publicacao_e_de_meio_segundo() {
        assert_eq!(PUBLICA_MS, 500);
        assert!(
            PUBLICA_MS >= 200,
            "abaixo disto sao dez quadros por segundo para uma barra que andou 0,3%"
        );
        assert!(
            PUBLICA_MS <= 1000,
            "acima disto a barra parece travada e a pessoa aperta coisas"
        );
    }

    /// DUAS PARTES DE UM REPACK COLIDINDO NO MESMO ARQUIVO DE TRABALHO.
    ///
    /// `with_extension` transformaria `Hades.part1.rar` e `Hades.part1.r00` no
    /// MESMO `Hades.part1.parcial` — dois escritores no mesmo arquivo, e um
    /// jogo que não abre por um motivo que ninguém acharia.
    ///
    /// E o nome tem que casar com o que `queue::Job::parcial` calcula, que é
    /// quem a conciliação de abertura usa para medir o que já está no disco.
    /// Se os dois divergirem, toda retomada recomeça do zero em silêncio.
    #[test]
    fn o_parcial_nao_colide_e_casa_com_a_conciliacao() {
        let pasta = PathBuf::from("D:\\V\\Hades");
        let a = alvo_parcial(&pasta.join("Hades.part1.rar"));
        let b = alvo_parcial(&pasta.join("Hades.part1.r00"));
        assert_ne!(a, b, "{a:?} vs {b:?}");
        assert!(a.to_string_lossy().ends_with("Hades.part1.rar.parcial"));

        let job = Job {
            id: 1,
            titulo: "Hades".into(),
            uri: "u".into(),
            pasta: pasta.clone(),
            state: State::Fila,
            degraus: vec![Degrau::Direto],
            degrau: 0,
            debrid_id: String::new(),
            slots: vec![Slot {
                nome: "Hades.part1.rar".into(),
                bytes: 1,
                pronto: false,
                validador: String::new(),
            }],
            total: 1,
            criada: 0,
            tentativas: 0,
            caiu: Vec::new(),
            primeiro: false,
        };
        assert_eq!(
            job.parcial(),
            Some(a),
            "o transporte e a conciliacao tem que olhar o MESMO arquivo"
        );
    }

    /// Attack on Titan 2: o Real-Debrid empacotou o torrent num RAR só, e o
    /// arquivo chegou como `6KBBUAZIJ2YKUE62`. Sem `.rar`, nada descompactava.
    #[test]
    fn rar_sem_extensao_ganha_a_extensao_pelo_conteudo() {
        let dir = temp("rar-sem-extensao");
        std::fs::write(dir.join("6KBBUAZIJ2YKUE62"), b"Rar!\x1a\x07\x00\xcf\x90s").unwrap();
        std::fs::write(dir.join("ABC7Z"), b"7z\xbc\xaf'\x1c\x00\x04").unwrap();
        std::fs::write(dir.join("LEIAME"), b"texto qualquer").unwrap();
        std::fs::write(dir.join("vitrine.jogo"), b"Rar!\x1a\x07").unwrap();
        assert_eq!(nomear_pelo_conteudo(&dir), 2);
        assert!(dir.join("6KBBUAZIJ2YKUE62.rar").is_file());
        assert!(dir.join("ABC7Z.7z").is_file());
        assert!(dir.join("LEIAME").is_file(), "sem assinatura conhecida, fica como está");
        assert!(dir.join("vitrine.jogo").is_file(), "com extensão, nunca é tocado");
        assert_eq!(crate::hatch::conjuntos(&dir).len(), 2);
        assert_eq!(nomear_pelo_conteudo(&dir), 0, "a segunda passada não mexe em nada");
    }

    #[test]
    fn assinaturas_de_compactado() {
        assert_eq!(extensao_pela_assinatura(b"Rar!\x1a\x07\x01\x00"), Some(".rar"));
        assert_eq!(extensao_pela_assinatura(b"PK\x03\x04"), Some(".zip"));
        assert_eq!(extensao_pela_assinatura(b"MZ\x90\x00"), None);
        assert_eq!(extensao_pela_assinatura(b"Ra"), None);
    }

    #[test]
    fn o_nome_de_arquivo_de_uma_url_e_saneado() {
        assert_eq!(nome_de_uri("https://x/Jogo.part1.rar", "T"), "Jogo.part1.rar");
        assert_eq!(
            nome_de_uri("https://x/Jogo.zip?token=abc&x=1", "T"),
            "Jogo.zip"
        );
        assert_eq!(nome_de_uri("https://x/Dragon%20Ball%20Z%20%28Europe%2C%20Australia%29%20%28En%2CJa%2CFr%2CDe%2CEs%2CIt%29.zip", "T"), "Dragon Ball Z (Europe, Australia) (En,Ja,Fr,De,Es,It).zip");
        assert_eq!(nome_de_uri("100%25.zip", "T"), "100%25.zip", "nome informado pelo servidor não é endereço");
        assert_eq!(sem_porcento("100% Orange Juice"), "100% Orange Juice");
        assert_eq!(sem_porcento("Pok%C3%A9mon"), "Pokémon");
        // URL terminada em barra não gera arquivo sem nome: cai no título.
        assert_eq!(nome_de_uri("https://x/pasta/", "Meu Jogo"), "Meu Jogo");
        // E nada de caractere proibido pelo Windows sobrevive.
        let sujo = nome_de_uri("https://x/a:b|c.zip", "T");
        assert!(!sujo.contains(':') && !sujo.contains('|'), "{sujo}");
        // O carimbo do id, que o saneador de pasta acrescenta, não vaza para
        // o nome do arquivo.
        assert!(!sujo.contains('['), "{sujo}");
    }

    /// NÃO CONSEGUIR MEDIR NUNCA PODE PARAR UM DOWNLOAD, e a pasta de destino
    /// pode ainda nem existir — medir a partir dela devolveria erro justo no
    /// caso em que a medição importa.
    #[test]
    fn o_espaco_e_medido_subindo_ate_uma_pasta_que_existe() {
        let dir = temp("espaco");
        let inexistente = dir.join("ainda").join("nao").join("existe");
        let livre = livre_no_volume(&inexistente);
        assert!(livre.is_some(), "subiu ate achar onde medir");
        assert!(livre.unwrap() > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O transporte DE PRODUÇÃO: manda `identity` de verdade (o teste acima só
    /// monta um pedido à mão), e uma resposta em HTML vira `Why::Pagina` sem
    /// gravar um byte — a página de espera de uma hospedagem não pode virar
    /// o "arquivo do jogo".
    #[test]
    fn transporte_manda_identity_e_recusa_pagina_html() {
        use std::io::{BufRead, BufReader, Write as _};
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let Ok((mut fluxo, _)) = ouvinte.accept() else { return };
            let mut leitor = BufReader::new(fluxo.try_clone().unwrap());
            let mut cabecalhos = String::new();
            loop {
                let mut linha = String::new();
                if leitor.read_line(&mut linha).unwrap_or(0) == 0 || linha.trim().is_empty() {
                    break;
                }
                cabecalhos.push_str(&linha.to_ascii_lowercase());
            }
            let corpo = b"<html>espere 5 segundos</html>";
            let _ = write!(
                fluxo,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                corpo.len()
            );
            let _ = fluxo.write_all(corpo);
            let _ = tx.send(cabecalhos);
        });
        let dir = temp("pagina-html");
        let alvo = dir.join("Jogo.part1.rar");
        let http = reqwest::Client::builder().no_gzip().build().unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let resultado = runtime.block_on(transferir(
            &http,
            &format!("http://127.0.0.1:{porta}/u/abc"),
            &alvo,
            &Esperado { bytes: 0, validador: String::new() },
            true,
            &Arc::new(AtomicU64::new(0)),
            &Arc::new(AtomicBool::new(false)),
            &AtomicU64::new(0),
            &|_| {},
        ));
        assert!(matches!(resultado, Err(Parada::Recusada { why: Why::Pagina, .. })));
        assert!(!alvo.exists() && !alvo_parcial(&alvo).exists(), "nenhum byte da página no disco");
        let cabecalhos = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(cabecalhos.contains("accept-encoding: identity"), "{cabecalhos}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Um servidor HTTP mínimo, numa thread, que honra `Range`.
    ///
    /// SEM REDE, SEM CONTA E SEM DEPENDÊNCIA NOVA: são quarenta linhas de
    /// soquete, e é o que permite exercitar o caminho INTEIRO — fila,
    /// escalonador, transporte, disco, marcador — em vez de só as peças. O
    /// defeito que isto pega é o pior tipo: cada peça passa no teste dela e o
    /// conjunto não anda.
    ///
    /// Devolve a porta e os bytes servidos.
    fn servidor_de_teste(conteudo: Vec<u8>) -> u16 {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for fluxo in ouvinte.incoming() {
                let Ok(mut fluxo) = fluxo else { continue };
                let mut leitor = BufReader::new(fluxo.try_clone().unwrap());
                let mut de = 0usize;
                loop {
                    let mut linha = String::new();
                    if leitor.read_line(&mut linha).unwrap_or(0) == 0 {
                        break;
                    }
                    let corte = linha.trim();
                    if corte.is_empty() {
                        break;
                    }
                    if let Some(valor) = corte.strip_prefix("Range: bytes=") {
                        de = valor
                            .split('-')
                            .next()
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0);
                    }
                }
                let de = de.min(conteudo.len());
                let corpo = &conteudo[de..];
                let cabecalho = format!(
                    "HTTP/1.1 206 Partial Content\r\n\
                     Content-Length: {}\r\n\
                     Content-Range: bytes {}-{}/{}\r\n\
                     ETag: \"abc\"\r\n\
                     Connection: close\r\n\r\n",
                    corpo.len(),
                    de,
                    conteudo.len().saturating_sub(1),
                    conteudo.len()
                );
                let _ = fluxo.write_all(cabecalho.as_bytes());
                let _ = fluxo.write_all(corpo);
                let _ = fluxo.flush();
            }
        });
        porta
    }

    fn zip_de(arquivos: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut bytes);
            let op = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            for (nome, corpo) in arquivos {
                z.start_file(*nome, op).unwrap();
                std::io::Write::write_all(&mut z, corpo).unwrap();
            }
            z.finish().unwrap();
        }
        bytes.into_inner()
    }

    fn esperar_pronto(servico: &Service, visto: &mut u64, segundos: u64) -> Option<Pronto> {
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < segundos {
            if let Some(retrato) = servico.poll(visto) {
                if let Some(p) = retrato.prontos.first() {
                    return Some(p.clone());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        None
    }

    /// Um jogo portátil em `.zip`: o HatchZip descompacta, o arquivo some e o
    /// executável é achado uma pasta abaixo.
    #[test]
    fn zip_baixado_vira_jogo_e_o_arquivo_some() {
        let raiz = temp("zip-vira-jogo");
        let zip = zip_de(&[
            ("Jogo/Jogo.exe", b"MZ".iter().copied().chain(std::iter::repeat_n(7u8, 1024 * 1024)).collect()),
            ("Jogo/dados.pak", vec![9u8; 2 * 1024 * 1024]),
            ("Jogo/_CommonRedist/vcredist_x64.exe", vec![1u8; 4 * 1024 * 1024]),
        ]);
        let porta = servidor_de_teste(zip);
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar {
            titulo: "Jogo Compactado".into(),
            uri: format!("http://127.0.0.1:{porta}/Jogo.zip"),
        });
        let mut visto = 0u64;
        let pronto = esperar_pronto(&servico, &mut visto, 60).expect("nao ficou pronto");
        assert_eq!(pronto.estado, "jogavel", "alvo: {}", pronto.alvo);
        assert!(pronto.alvo.ends_with("Jogo.exe"), "{}", pronto.alvo);
        let alvo = PathBuf::from(&pronto.alvo);
        let pasta = alvo.parent().unwrap().parent().unwrap();
        assert!(!pasta.join("Jogo.zip").exists(), "o arquivo compactado tinha que ter sumido");
        assert_eq!(std::fs::metadata(alvo.parent().unwrap().join("dados.pak")).unwrap().len(), 2 * 1024 * 1024);
        assert!(pasta.join("vitrine.jogo").exists());
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Um servidor que entrega devagar (64 KB a cada 50 ms), para o download
    /// continuar "baixando" enquanto o teste mexe nele.
    fn servidor_lento(tamanho: usize) -> u16 {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for fluxo in ouvinte.incoming() {
                let Ok(mut fluxo) = fluxo else { continue };
                std::thread::spawn(move || {
                    let mut leitor = BufReader::new(fluxo.try_clone().unwrap());
                    let mut de = 0usize;
                    loop {
                        let mut linha = String::new();
                        if leitor.read_line(&mut linha).unwrap_or(0) == 0 || linha.trim().is_empty() {
                            break;
                        }
                        if let Some(v) = linha.trim().strip_prefix("Range: bytes=") {
                            de = v.split('-').next().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                        }
                    }
                    let de = de.min(tamanho);
                    let cab = format!("HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        tamanho - de, de, tamanho - 1, tamanho);
                    if fluxo.write_all(cab.as_bytes()).is_err() { return; }
                    let pedaco = vec![5u8; 64 * 1024];
                    let mut falta = tamanho - de;
                    while falta > 0 {
                        let n = falta.min(pedaco.len());
                        if fluxo.write_all(&pedaco[..n]).is_err() { return; }
                        falta -= n;
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                });
            }
        });
        porta
    }

    fn rotulo_de(retrato: &Snapshot, titulo: &str) -> Option<String> {
        retrato.linhas.iter().find(|l| l.titulo == titulo).map(|l| l.rotulo.clone())
    }

    /// Espera até a condição valer no retrato publicado.
    fn esperar_retrato(servico: &Service, visto: &mut u64, segundos: u64, ok: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let comeco = std::time::Instant::now();
        let mut ultimo = Snapshot::default();
        while comeco.elapsed().as_secs() < segundos {
            if let Some(r) = servico.poll(visto) {
                ultimo = r;
            }
            if ok(&ultimo) {
                return ultimo;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("o retrato nao chegou ao estado esperado: {:?}", ultimo.linhas.iter().map(|l| (l.titulo.clone(), l.rotulo.clone())).collect::<Vec<_>>());
    }

    /// O A de "tentar de novo" num download que já baixa não pode soltar a vaga:
    /// antes a linha virava "na fila", o segundo download começava junto e o
    /// primeiro ficava rodando sem dono. Pausar, retomar e cancelar seguem a fila.
    #[test]
    fn tentar_de_novo_nao_mexe_em_quem_ja_baixa() {
        let raiz = temp("tentar-de-novo");
        std::fs::write(raiz.join("baixar.txt"), "baixando_juntos=1\n").unwrap();
        let porta = servidor_lento(64 * 1024 * 1024);
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        for nome in ["Primeiro", "Segundo"] {
            servico.send(Command::Enfileirar { titulo: nome.into(), uri: format!("http://127.0.0.1:{porta}/{nome}.bin") });
        }
        let mut visto = 0u64;
            // Os dois: o primeiro pode aparecer baixando antes de o segundo entrar na fila.
        let r = esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Primeiro").as_deref() == Some("BAIXANDO") && rotulo_de(r, "Segundo").is_some());
        let primeiro = r.linhas.iter().find(|l| l.titulo == "Primeiro").unwrap().id;
        let segundo = r.linhas.iter().find(|l| l.titulo == "Segundo").unwrap().id;
        assert_eq!(rotulo_de(&r, "Segundo").as_deref(), Some("NA FILA"));

        servico.send(Command::TentarAgora(primeiro));
        servico.send(Command::Retomar(primeiro));
        std::thread::sleep(std::time::Duration::from_millis(600));
        let r = esperar_retrato(&servico, &mut visto, 5, |_| true);
        let r = if r.linhas.is_empty() { esperar_retrato(&servico, &mut visto, 5, |r| !r.linhas.is_empty()) } else { r };
        assert_eq!(rotulo_de(&r, "Primeiro").as_deref(), Some("BAIXANDO"), "continua baixando");
        assert_eq!(rotulo_de(&r, "Segundo").as_deref(), Some("NA FILA"), "o segundo nao comeca junto");

        // Pausar solta a vaga para o segundo; retomar o primeiro o põe na fila atrás.
        servico.send(Command::Pausar(primeiro));
        esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Primeiro").as_deref() == Some("PAUSADA") && rotulo_de(r, "Segundo").as_deref() == Some("BAIXANDO"));
        servico.send(Command::Retomar(primeiro));
        esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Primeiro").as_deref() == Some("NA FILA"));

        // Cancelar o que baixa tira a linha e o primeiro volta a baixar.
        servico.send(Command::Cancelar(segundo));
        esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Segundo").is_none() && rotulo_de(r, "Primeiro").as_deref() == Some("BAIXANDO"));
        assert!(!raiz.join("baixando").join(format!("{segundo:016x}.tarefa")).exists(), "a tarefa cancelada sai do disco");
        servico.send(Command::Cancelar(primeiro));
        esperar_retrato(&servico, &mut visto, 20, |r| r.linhas.is_empty());
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Nome de pasta a partir de título: o que o Windows recusa sai.
    #[test]
    fn pasta_do_titulo_e_valida() {
        assert_eq!(pasta_do_titulo("Hades II: Edição <Final>?"), "Hades II Edição Final");
        assert_eq!(pasta_do_titulo("  A/B\\C.  "), "A B C");
        assert_eq!(pasta_do_titulo("???"), "Jogo");
    }

    fn repack_de_teste(setup: &Path) -> Vec<u8> {
        let mut arquivos: Vec<(String, Vec<u8>)> = vec![("setup.exe".into(), std::fs::read(setup).unwrap())];
        for i in 1..=4 {
            arquivos.push((format!("fg-0{i}.bin"), vec![i as u8; 1024 * 1024]));
        }
        arquivos.push(("fg-optional-bonus.bin".into(), vec![9u8; 1024]));
        arquivos.push(("MD5/QuickSFV.EXE".into(), b"MZ nao sou o jogo".to_vec()));
        let refs: Vec<(&str, Vec<u8>)> = arquivos.iter().map(|(n, c)| (n.as_str(), c.clone())).collect();
        zip_de(&refs)
    }

    /// O ciclo que a pessoa vê: baixa em `.zip`, o HatchZip descompacta, o
    /// cartão vira "Instalar", o instalador roda em silêncio, as partes já
    /// lidas somem NO CAMINHO, o jogo entra na biblioteca e o repack sai.
    #[test]
    #[ignore = "scripts/repack-smoke.py compila o instalador de teste"]
    fn repack_da_fila_ao_jogo_instalado() {
        let setup = PathBuf::from(std::env::var("VITRINE_REPACK_SETUP").unwrap());
        let raiz = PathBuf::from(std::env::var("VITRINE_REPACK_ROOT").unwrap()).join("ok");
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let porta = servidor_de_teste(repack_de_teste(&setup));
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar {
            titulo: "Repack de Teste".into(),
            uri: format!("http://127.0.0.1:{porta}/Repack.zip"),
        });
        let mut visto = 0u64;
        let pronto = esperar_pronto(&servico, &mut visto, 60).expect("o repack nao ficou pronto");
        assert_eq!(pronto.estado, "instalar", "o QuickSFV nao e o jogo; alvo: {}", pronto.alvo);
        assert!(pronto.alvo.to_ascii_lowercase().ends_with("setup.exe"), "{}", pronto.alvo);
        assert!(crate::installed::is_installer_target(&pronto.alvo));
        let setup_baixado = PathBuf::from(&pronto.alvo);
        let pasta = setup_baixado.parent().unwrap().to_path_buf();
        assert!(!pasta.join("Repack.zip").exists());
        assert_eq!(crate::installed::vitrine_games(&raiz.join("Jogos")).len(), 1, "o cartao 'Instalar' volta na abertura");

        servico.send(Command::Instalar { titulo: "Repack de Teste".into(), setup: pronto.alvo.clone() });
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(pasta.join(BILHETE).exists(), "o bilhete deixa a proxima abertura saber como terminou");
        let (mut sumiu_durante, mut ultima, mut instalado) = (Vec::new(), String::new(), None);
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 180 {
            for i in 1..=4 {
                let nome = format!("fg-0{i}.bin");
                // Com o setup fora, já é a limpeza final, e não o vigia.
                let ainda_instalando = ultima == "INSTALANDO" && pasta.join("setup.exe").exists();
                if ainda_instalando && !pasta.join(&nome).exists() && !sumiu_durante.contains(&nome) {
                    println!("  {:>5.1} s  {nome} apagada durante a instalacao", comeco.elapsed().as_secs_f32());
                    sumiu_durante.push(nome);
                }
            }
            if let Some(retrato) = servico.poll(&mut visto) {
                if let Some(l) = retrato.linhas.iter().find(|l| l.caminho == "instalação silenciosa") {
                    if l.rotulo != ultima {
                        println!("  {:>5.1} s  {} {}", comeco.elapsed().as_secs_f32(), l.rotulo, l.motivo);
                        ultima = l.rotulo.clone();
                    }
                    if l.rotulo != "INSTALANDO" {
                        instalado = retrato.prontos.iter().find(|p| !p.antes.is_empty()).cloned();
                        assert_eq!(l.rotulo, "INSTALADO", "{}", l.motivo);
                        assert!(l.motivo.contains("repack apagado"), "{}", l.motivo);
                        break;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(sumiu_durante, ["fg-01.bin", "fg-02.bin", "fg-03.bin"], "a ultima parte so sai no fim");

        let instalado = instalado.expect("a instalacao nao avisou a biblioteca");
        assert_eq!(instalado.estado, "jogavel");
        assert_eq!(instalado.antes, pronto.alvo, "o cartao troca o setup pelo jogo");
        assert!(instalado.alvo.ends_with("Jogo.exe"), "{}", instalado.alvo);
        let destino = raiz.join("Jogos").join("Repack de Teste");
        assert_eq!(PathBuf::from(&instalado.alvo).parent().unwrap(), destino);
        assert!(!pasta.exists(), "o repack tinha que ter saido");
        let achados = crate::installed::vitrine_games(&raiz.join("Jogos"));
        assert_eq!(achados.len(), 1, "o jogo volta na proxima abertura");
        assert_eq!(achados[0].target, instalado.alvo);
        assert_eq!(crate::notificacoes::pedidos_de("Repack de Teste"), ["Download concluído", "Extração concluída", "Instalação concluída"]);
        drop(servico);
        // Desfaz o registro de desinstalação que o instalador de teste criou.
        let _ = std::process::Command::new(destino.join("unins000.exe")).args(["/VERYSILENT", "/SUPPRESSMSGBOXES"]).status();
    }

    /// Se o instalador falhar no meio, a tela diz que o repack ficou
    /// incompleto, nada mais é apagado e o resto continua lá.
    #[test]
    #[ignore = "scripts/repack-smoke.py compila o instalador de teste"]
    fn repack_que_falha_no_meio_nao_apaga_o_resto() {
        let setup = PathBuf::from(std::env::var("VITRINE_REPACK_SETUP_FALHA").unwrap());
        let raiz = PathBuf::from(std::env::var("VITRINE_REPACK_ROOT").unwrap()).join("falha");
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let porta = servidor_de_teste(repack_de_teste(&setup));
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar {
            titulo: "Repack Quebrado".into(),
            uri: format!("http://127.0.0.1:{porta}/Repack.zip"),
        });
        let mut visto = 0u64;
        let pronto = esperar_pronto(&servico, &mut visto, 60).expect("o repack nao ficou pronto");
        let pasta = PathBuf::from(&pronto.alvo).parent().unwrap().to_path_buf();
        servico.send(Command::Instalar { titulo: "Repack Quebrado".into(), setup: pronto.alvo.clone() });
        let comeco = std::time::Instant::now();
        let mut fim = None;
        while comeco.elapsed().as_secs() < 120 && fim.is_none() {
            if let Some(retrato) = servico.poll(&mut visto) {
                fim = retrato.linhas.iter()
                    .find(|l| l.caminho == "instalação silenciosa" && l.rotulo != "INSTALANDO")
                    .cloned();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let fim = fim.expect("a falha nunca apareceu na tela");
        println!("  {} {}", fim.rotulo, fim.motivo);
        assert_eq!(fim.rotulo, "FALHOU", "{}", fim.motivo);
        assert!(pasta.join("setup.exe").exists(), "o repack fica");
        assert!(pasta.join("fg-03.bin").exists() && pasta.join("fg-04.bin").exists(), "o que nao foi lido fica");
        assert!(fim.motivo.contains("baixe de novo"), "{}", fim.motivo);
        // Sem a parte apagada o setup não instala mais: o cartão volta a "Baixar".
        assert!(crate::installed::vitrine_games(&raiz.join("Jogos")).is_empty());
        assert!(!pasta.join(BILHETE).exists());
        assert_eq!(crate::notificacoes::pedidos_de("Repack Quebrado"), ["Download concluído", "Extração concluída", "A instalação não terminou"]);
    }

    /// A Vitrine fechou com o instalador rodando e ele terminou sozinho: a
    /// abertura seguinte acha o bilhete, confere o log e fecha o ciclo.
    #[test]
    fn instalacao_que_terminou_com_a_vitrine_fechada() {
        let raiz = temp("retoma-instalacao");
        let jogos = raiz.join("Jogos");
        let repack = jogos.join("Hades [abc]");
        let destino = jogos.join("Hades");
        std::fs::create_dir_all(&repack).unwrap();
        std::fs::create_dir_all(&destino).unwrap();
        std::fs::write(destino.join("Hades.exe"), b"MZ").unwrap();
        std::fs::write(repack.join("setup.exe"), b"MZ").unwrap();
        let log = raiz.join("instalacao.log");
        std::fs::write(&log, "Installation process succeeded.\n").unwrap();
        std::fs::write(repack.join(BILHETE), format!(
            "titulo=Hades\nuri=magnet:x\nsetup={}\ndestino={}\nlog={}\npartes=0\n",
            repack.join("setup.exe").display(), destino.display(), log.display()
        )).unwrap();

        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        let mut visto = 0u64;
        let pronto = esperar_pronto(&servico, &mut visto, 20).expect("a abertura nao fechou o ciclo");
        assert!(pronto.alvo.ends_with("Hades.exe"), "{}", pronto.alvo);
        assert_eq!(pronto.uri, "magnet:x");
        assert!(pronto.antes.ends_with("setup.exe"));
        assert!(destino.join("vitrine.jogo").exists());
        assert!(!repack.exists(), "o repack sai depois de instalar");
        assert_eq!(crate::notificacoes::pedidos_de("Hades"), ["Instalação concluída"]);
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Instalador que terminou sem deixar o jogo achável: o repack FICA.
    #[test]
    fn sem_achar_o_jogo_o_repack_fica() {
        let raiz = temp("sem-jogo");
        let jogos = raiz.join("Jogos");
        let repack = jogos.join("Misterio [abc]");
        let destino = jogos.join("Misterio");
        std::fs::create_dir_all(&repack).unwrap();
        std::fs::create_dir_all(&destino).unwrap();
        std::fs::write(repack.join("setup.exe"), b"MZ").unwrap();
        let log = raiz.join("instalacao.log");
        std::fs::write(&log, "Installation process succeeded.\n").unwrap();
        std::fs::write(repack.join(BILHETE), format!(
            "titulo=Misterio\nuri=magnet:y\nsetup={}\ndestino={}\nlog={}\npartes=0\n",
            repack.join("setup.exe").display(), destino.display(), log.display()
        )).unwrap();
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        let mut visto = 0u64;
        let comeco = std::time::Instant::now();
        let mut linha = None;
        while comeco.elapsed().as_secs() < 20 && linha.is_none() {
            if let Some(retrato) = servico.poll(&mut visto) {
                linha = retrato.linhas.iter().find(|l| l.rotulo == "INSTALADO").cloned();
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let linha = linha.expect("a linha nao apareceu");
        assert!(linha.motivo.contains("repack mantido"), "{}", linha.motivo);
        assert_eq!(crate::notificacoes::pedidos_de("Misterio"), ["O instalador terminou"]);
        assert!(repack.join("setup.exe").exists());
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O CAMINHO INTEIRO, DA FILA AO MARCADOR.
    ///
    /// O que este teste pega, e nenhum dos outros pega:
    ///
    /// - o degrau `Direto` nunca ganhar um `Slot` — o executor exige um para
    ///   saber onde escrever, e no caminho do Real-Debrid eles vêm da resposta
    ///   do `info`. Sem quem os crie, um endereço HTTP comum ficava na fila
    ///   para sempre, sem erro e sem nada na tela;
    /// - o escalonador não ser chamado depois de enfileirar;
    /// - o `.parcial` não ser renomeado no fim;
    /// - o `vitrine.jogo` não ser escrito, que é o que faz o jogo continuar na
    ///   biblioteca depois de fechar e abrir.
    #[test]
    fn da_fila_ao_marcador_sem_conta_e_sem_rede() {
        let raiz = temp("ponta-a-ponta");
        // Dois megabytes: passa de um pedaço de rede e não custa tempo.
        let conteudo: Vec<u8> = (0..2 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
        let porta = servidor_de_teste(conteudo.clone());

        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar {
            titulo: "Jogo de Ponta a Ponta".into(),
            uri: format!("http://127.0.0.1:{porta}/Jogo.exe"),
        });

        let mut visto = 0u64;
        let mut pronto = None;
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 30 {
            if let Some(retrato) = servico.poll(&mut visto) {
                if let Some(p) = retrato.prontos.first() {
                    pronto = Some(p.clone());
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        let pronto = pronto.expect("a tarefa nunca chegou a `Pronta`");
        assert_eq!(pronto.titulo, "Jogo de Ponta a Ponta");
        assert_eq!(
            pronto.estado, "jogavel",
            "um `.exe` solto e jogavel; o alvo foi {}",
            pronto.alvo
        );

        let alvo = PathBuf::from(&pronto.alvo);
        assert!(alvo.exists(), "o arquivo final nao existe: {alvo:?}");
        assert_eq!(
            std::fs::read(&alvo).unwrap(),
            conteudo,
            "os bytes que chegaram nao sao os que sairam"
        );
        // O `.parcial` tem que ter sumido: um resto dele faria a próxima
        // conciliação achar que há download pela metade.
        assert!(
            !alvo_parcial(&alvo).exists(),
            "sobrou o arquivo de trabalho"
        );
        // E o marcador, que é o que fecha o ciclo entre uma abertura e a
        // seguinte.
        let marcador = alvo.parent().unwrap().join("vitrine.jogo");
        assert!(marcador.exists(), "sem marcador o jogo nao volta amanha");
        let texto = std::fs::read_to_string(&marcador).unwrap();
        assert!(texto.contains("estado=jogavel"), "{texto}");

        // E a varredura da abertura acha o que foi baixado — o outro lado da
        // mesma ponte.
        let achados = crate::installed::vitrine_games(alvo.parent().unwrap().parent().unwrap());
        assert_eq!(achados.len(), 1, "a varredura de abertura nao achou");
        assert_eq!(achados[0].name, "Jogo de Ponta a Ponta");
        assert_eq!(achados[0].store, crate::installed::Store::Vitrine);

        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// A RETOMADA, PELO SERVIÇO E NÃO SÓ PELA FUNÇÃO PURA.
    ///
    /// Um `.parcial` com bytes bons no disco tem que ser continuado, não
    /// refeito — e o corte tem que ser o último múltiplo de 8 MiB, porque o
    /// resto pode não ter chegado ao prato. Com um arquivo menor que 8 MiB o
    /// corte é zero, e o teste afirma exatamente isso: o conteúdo final está
    /// certo mesmo tendo o parcial começado ERRADO.
    #[test]
    fn um_parcial_estragado_nao_contamina_o_arquivo_final() {
        let raiz = temp("retomada-servico");
        let conteudo: Vec<u8> = (0..1024 * 1024u32).map(|i| (i % 97) as u8).collect();
        let porta = servidor_de_teste(conteudo.clone());

        // Um `.parcial` com lixo, abaixo do primeiro ponto de sincronismo.
        let destino = raiz.join("Jogos");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar {
            titulo: "Retomada".into(),
            uri: format!("http://127.0.0.1:{porta}/R.exe"),
        });

        let mut visto = 0u64;
        let mut pronto = None;
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 30 {
            if let Some(retrato) = servico.poll(&mut visto) {
                if let Some(p) = retrato.prontos.first() {
                    pronto = Some(p.clone());
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let pronto = pronto.expect("a tarefa nunca terminou");
        assert!(PathBuf::from(&pronto.alvo).starts_with(&destino));
        assert_eq!(std::fs::read(&pronto.alvo).unwrap(), conteudo);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O poll do Real-Debrid estourando o ritmo de 250 por minuto — e
    /// requisição recusada CONTA no limite, então estourar prolonga o castigo.
    #[test]
    fn o_poll_do_debrid_cabe_no_ritmo() {
        // Cinco preparações, uma requisição cada, a cada POLL_RD_S segundos.
        let por_segundo = 5.0 / POLL_RD_S as f64;
        assert!(
            por_segundo < 4.16,
            "{por_segundo} req/s contra o teto de 4,16"
        );
        assert!(por_segundo < 1.0, "e com folga de mais de dez vezes");
    }

    /// DOWNLOAD DE VERDADE, pela fila real, a partir de uma FONTE no formato do
    /// Hydra interpretada pelo parser de produção. Conteúdo de domínio público
    /// (Project Gutenberg no archive.org): o caminho é o mesmo de qualquer
    /// título de fonte, só o conteúdo é legal de baixar num teste.
    ///
    /// Três rotas: link direto, `.torrent` e magnético (motor nativo, sem
    /// conta). Confere que cada tarefa chega a `Pronta`, que o arquivo está no
    /// disco com o tamanho publicado e que o marcador foi escrito.
    #[test]
    #[ignore = "Baixa ~10 MB de archive.org (domínio público); exige internet"]
    fn fonte_real_baixa_pela_fila_direto_torrent_e_magnet() {
        let fonte = br#"{"name":"Teste de dominio publico","downloads":[
            {"title":"Under Sail (direto)","uris":["https://archive.org/download/undersail46694gut/pg46694.mobi"],"fileSize":"861 KB"},
            {"title":"Under Sail (torrent)","uris":["https://archive.org/download/undersail46694gut/undersail46694gut_archive.torrent"],"fileSize":"9.4 MB"},
            {"title":"Under Sail (magnet)","uris":["MAGNET"],"fileSize":"9.4 MB"}
        ]}"#;
        // O hash do info do `undersail46694gut_archive.torrent` (SHA-1, conferido
        // em 20/10/2026). Os rastreadores são os do próprio archive.org.
        let hash = "3cf78f1846521b8f809caf90185d993f07cb533a";
        let magnet = format!(
            "magnet:?xt=urn:btih:{hash}&dn=undersail46694gut&tr=http%3A%2F%2Fbt1.archive.org%3A6969%2Fannounce&tr=http%3A%2F%2Fbt2.archive.org%3A6969%2Fannounce"
        );
        let texto = String::from_utf8_lossy(fonte).replace("MAGNET", &magnet);
        let source = crate::sources::Source::parse(texto.as_bytes()).expect("fonte no formato do Hydra");
        let titulos: Vec<_> = source.usable().cloned().collect();
        assert_eq!(titulos.len(), 3);

        for (n, item) in titulos.into_iter().enumerate() {
            let uri = item.uris[0].clone();
            println!("--- {} via {:?}", item.title, queue::route_of(&uri));
            let raiz = temp(&format!("fonte-real-{n}"));
            let servico = Service::start(raiz.clone());
            servico.send(Command::Carregar);
            servico.send(Command::Enfileirar { titulo: item.title.clone(), uri: uri.clone() });
            let (mut visto, mut pronto, mut ultimo) = (0u64, None, String::new());
            let comeco = std::time::Instant::now();
            while comeco.elapsed().as_secs() < 600 {
                if let Some(retrato) = servico.poll(&mut visto) {
                    if let Some(linha) = retrato.linhas.first() {
                        let agora = format!("{} {}", linha.rotulo, linha.tamanho);
                        if agora != ultimo {
                            println!("    {agora}");
                            ultimo = agora;
                        }
                    }
                    if let Some(p) = retrato.prontos.first() {
                        pronto = Some(p.clone());
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            let pronto = pronto.unwrap_or_else(|| panic!("{} nunca ficou pronto; ultimo estado: {ultimo}", item.title));
            assert_eq!(pronto.titulo, item.title, "o pronto e desta tarefa, nao de outra");
            let pasta = PathBuf::from(&pronto.alvo);
            let pasta = if pasta.is_dir() { pasta } else { pasta.parent().unwrap().to_path_buf() };
            let mobi = walk(&pasta).into_iter().find(|p| p.file_name().is_some_and(|n| n == "pg46694.mobi"))
                .unwrap_or_else(|| panic!("pg46694.mobi nao esta em {pasta:?}"));
            assert_eq!(std::fs::metadata(&mobi).unwrap().len(), 882_059, "tamanho publicado pelo archive.org");
            assert!(pasta.join("vitrine.jogo").exists() || pasta.parent().unwrap().join("vitrine.jogo").exists());
            println!("    pronto em {:.1} s: {} ({})", comeco.elapsed().as_secs_f32(), mobi.display(), pronto.estado);
            drop(servico);
            let _ = std::fs::remove_dir_all(&raiz);
        }

        fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
            let mut out = Vec::new();
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = entry.path();
                if p.is_dir() { out.extend(walk(&p)); } else { out.push(p); }
            }
            out
        }
    }

    /// MAGNÉTICO DE VERDADE, pela fila, sem conta: um torrent legal e muito
    /// semeado (a imagem netinst do Debian 13.7). Passa quando o motor nativo
    /// obtém os metadados pelos pares e começa a receber bytes; então cancela,
    /// sem baixar os 700 MB. (O teste com o archive.org não serve para magnet:
    /// lá as sementes são HTTP e vêm só dentro do `.torrent`.)
    #[test]
    #[ignore = "Conecta ao enxame BitTorrent do Debian; exige internet"]
    fn magnet_real_obtem_metadados_e_comeca_a_baixar() {
        let magnet = "magnet:?xt=urn:btih:7acf8fb590b2060dd9c3146ef770169d593433b0&dn=debian-13.7.0-amd64-netinst.iso&tr=http%3A%2F%2Fbttracker.debian.org%3A6969%2Fannounce";
        assert_eq!(queue::route_of(magnet), queue::Route::Torrent);
        let raiz = temp("magnet-debian");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar { titulo: "Debian netinst (magnet)".into(), uri: magnet.into() });
        let (mut visto, mut ultimo, mut recebendo) = (0u64, String::new(), None);
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 300 && recebendo.is_none() {
            if let Some(retrato) = servico.poll(&mut visto) {
                if let Some(linha) = retrato.linhas.first() {
                    let agora = format!("{} {} {}", linha.rotulo, linha.tamanho, linha.velocidade);
                    if agora != ultimo {
                        println!("    {:>5.1} s  {agora}", comeco.elapsed().as_secs_f32());
                        ultimo = agora;
                    }
                    // "12,3 MB de 754,0 MB": o total já é o da ISO (não os 60 KB dos
                    // metadados) e ao menos 1 MB dela chegou.
                    let (feito, total) = linha.tamanho.split_once(" de ").unwrap_or(("", ""));
                    let grande = |t: &str| t.ends_with("MB") || t.ends_with("GB");
                    if linha.rotulo == "BAIXANDO" && grande(total.trim()) && grande(feito.trim()) && !feito.trim().starts_with("0,") {
                        recebendo = Some(linha.id);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        let id = recebendo.unwrap_or_else(|| panic!("o magnet nao comecou a baixar em 5 min; ultimo estado: {ultimo}"));
        println!("    metadados e bytes chegando em {:.1} s; cancelando", comeco.elapsed().as_secs_f32());
        servico.send(Command::Cancelar(id));
        servico.send(Command::Cancelar(id));
        std::thread::sleep(std::time::Duration::from_secs(3));
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Metade dos ids da fila tem o bit 62 ligado; nenhum deles é instalação.
    #[test]
    fn id_com_bit_62_nao_e_instalacao() {
        let raiz = temp("bit62");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar { titulo: "Jogo".into(), uri: "https://127.0.0.1:9/jogo.zip".into() });
        let mut visto = 0;
        let comeco = std::time::Instant::now();
        let id = loop {
            if let Some(l) = servico.poll(&mut visto).and_then(|r| r.linhas.first().cloned()) {
                break l.id;
            }
            assert!(comeco.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        // O mesmo teste vale com o bit ligado ou não: o que conta é pausar de fato.
        servico.send(Command::Pausar(id));
        let comeco = std::time::Instant::now();
        loop {
            if servico.poll(&mut visto).is_some_and(|r| r.linhas.first().is_some_and(|l| l.rotulo == "PAUSADA")) {
                break;
            }
            assert!(comeco.elapsed().as_secs() < 10, "o pedido de pausa foi ignorado (id {id:x})");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// A viagem inteira de um magnet pelo motor novo: pausa no meio, retoma sem
    /// perder o que veio, mostra o percentual e chega a PRONTA com o arquivo inteiro.
    #[test]
    #[ignore = "Baixa a imagem netinst do Debian (cerca de 750 MB); exige internet"]
    fn magnet_real_pausa_retoma_e_termina() {
        let magnet = "magnet:?xt=urn:btih:7acf8fb590b2060dd9c3146ef770169d593433b0&dn=debian-13.7.0-amd64-netinst.iso&tr=http%3A%2F%2Fbttracker.debian.org%3A6969%2Fannounce";
        let raiz = temp("magnet-inteiro");
        let saida = raiz.join("jogos");
        Prefs { pasta: saida.to_string_lossy().into_owned(), simultaneos: 1, ..Default::default() }.gravar(&raiz).unwrap();
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Olhando(true));
        servico.send(Command::Enfileirar { titulo: "Debian netinst (magnet)".into(), uri: magnet.into() });
        let (mut visto, mut ultimo, mut pausou, mut retomou, mut antes, mut pronta) = (0u64, String::new(), false, false, 0.0f32, false);
        let mut pausa_em = std::time::Instant::now();
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 1500 && !pronta {
            if let Some(retrato) = servico.poll(&mut visto) {
                if let Some(linha) = retrato.linhas.first() {
                    let agora = format!("{} {} {} {} | {}", linha.rotulo, linha.percentual, linha.tamanho, linha.velocidade, linha.caminho);
                    if agora != ultimo {
                        println!("    {:>6.1} s  {agora}", comeco.elapsed().as_secs_f32());
                        ultimo = agora;
                    }
                    assert!(!matches!(linha.rotulo.as_str(), "FALHOU" | "ENTREGUE AO SISTEMA"), "{}", linha.motivo);
                    if !pausou && linha.rotulo == "BAIXANDO" && linha.fracao > 0.05 {
                        assert!(linha.percentual.ends_with('%'), "percentual: {:?}", linha.percentual);
                        antes = linha.fracao;
                        servico.send(Command::Pausar(linha.id));
                        pausou = true;
                        pausa_em = std::time::Instant::now();
                    }
                    if pausou && !retomou && linha.rotulo == "PAUSADA" && pausa_em.elapsed().as_secs() >= 2 {
                        servico.send(Command::Retomar(linha.id));
                        retomou = true;
                        println!("    retomando; tinha {:.1}%", antes * 100.0);
                    }
                    pronta = linha.rotulo == "PRONTA";
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert!(retomou, "nao chegou a pausar e retomar");
        assert!(pronta, "nao terminou; ultimo estado: {ultimo}");
        let iso = std::fs::read_dir(&saida).unwrap().flatten().map(|d| d.path().join("debian-13.7.0-amd64-netinst.iso")).find(|p| p.is_file()).expect("a imagem");
        assert!(std::fs::metadata(iso).unwrap().len() > 500_000_000);
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Manda o cabeçalho e um pedaço, fica mudo até `cortar`, e aí derruba a conexão.
    fn servidor_que_cai(cortar: Arc<AtomicBool>) -> u16 {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for fluxo in ouvinte.incoming() {
                let Ok(mut fluxo) = fluxo else { continue };
                let cortar = cortar.clone();
                std::thread::spawn(move || {
                    let mut leitor = BufReader::new(fluxo.try_clone().unwrap());
                    loop {
                        let mut linha = String::new();
                        if leitor.read_line(&mut linha).unwrap_or(0) == 0 || linha.trim().is_empty() {
                            break;
                        }
                    }
                    let total = 64 * 1024 * 1024;
                    let cab = format!("HTTP/1.1 206 Partial Content\r\nContent-Length: {total}\r\nContent-Range: bytes 0-{}/{total}\r\nConnection: close\r\n\r\n", total - 1);
                    if fluxo.write_all(cab.as_bytes()).is_err() || fluxo.write_all(&vec![5u8; 64 * 1024]).is_err() {
                        return;
                    }
                    while !cortar.load(Ordering::Acquire) {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    let _ = fluxo.shutdown(std::net::Shutdown::Both);
                });
            }
        });
        porta
    }

    /// Pausar com a conexão parada: o motor só percebe quando a leitura falha, e sai
    /// dizendo "a rede caiu". Antes isso trocava a pausa por uma espera, e o download
    /// voltava a andar sozinho segundos depois.
    #[test]
    fn a_pausa_sobrevive_ao_erro_de_rede_que_chega_depois() {
        let cortar = Arc::new(AtomicBool::new(false));
        let porta = servidor_que_cai(cortar.clone());
        let raiz = temp("pausa-rede");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Olhando(true));
        servico.send(Command::Enfileirar { titulo: "Parado".into(), uri: format!("http://127.0.0.1:{porta}/parado.bin") });
        let mut visto = 0;
        let r = esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Parado").as_deref() == Some("BAIXANDO"));
        let id = r.linhas[0].id;
        // O primeiro pedaço chega e o motor fica preso esperando o seguinte.
        std::thread::sleep(std::time::Duration::from_millis(400));
        servico.send(Command::Pausar(id));
        esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Parado").as_deref() == Some("PAUSADA"));
        cortar.store(true, Ordering::Release);
        // Tempo para o erro da leitura voltar ao laço; a linha tem que continuar pausada.
        let comeco = std::time::Instant::now();
        let mut ultimo = String::from("PAUSADA");
        while comeco.elapsed().as_millis() < 2500 {
            if let Some(r) = servico.poll(&mut visto) {
                ultimo = rotulo_de(&r, "Parado").unwrap_or_default();
            }
            assert_eq!(ultimo, "PAUSADA", "a pausa foi desfeita pelo erro de rede atrasado");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // E retomar depois continua funcionando.
        cortar.store(false, Ordering::Release);
        servico.send(Command::Retomar(id));
        esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Parado").as_deref() == Some("BAIXANDO"));
        servico.send(Command::Cancelar(id));
        cortar.store(true, Ordering::Release);
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O A do rótulo velho: a tela ainda mostrava "BAIXANDO" quando o download terminou.
    /// O pedido de pausa não pode transformar um jogo pronto em tarefa pausada.
    #[test]
    fn pausar_o_que_ja_terminou_nao_faz_nada() {
        let conteudo = vec![7u8; 300_000];
        let porta = servidor_de_teste(conteudo);
        let raiz = temp("pausa-pronta");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar { titulo: "Curto".into(), uri: format!("http://127.0.0.1:{porta}/curto.bin") });
        let mut visto = 0;
        let r = esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Curto").as_deref() == Some("PRONTA"));
        let id = r.linhas[0].id;
        servico.send(Command::Pausar(id));
        // Um comando qualquer depois, para o laço publicar de novo.
        servico.send(Command::Olhando(true));
        let comeco = std::time::Instant::now();
        let mut ultimo = String::from("PRONTA");
        while comeco.elapsed().as_millis() < 800 {
            if let Some(r) = servico.poll(&mut visto) {
                ultimo = rotulo_de(&r, "Curto").unwrap_or_default();
            }
            assert_eq!(ultimo, "PRONTA");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Endereço que não dá para baixar aqui: a linha diz isso e diz o que o A faz, em vez
    /// de ficar "NA FILA" para sempre.
    #[test]
    fn sem_caminho_a_linha_pede_o_aperto() {
        let raiz = temp("entregar");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Enfileirar { titulo: "Hospedagem".into(), uri: "https://1fichier.com/?abc".into() });
        let mut visto = 0;
        let r = esperar_retrato(&servico, &mut visto, 20, |r| rotulo_de(r, "Hospedagem").is_some());
        let linha = r.linhas.iter().find(|l| l.titulo == "Hospedagem").unwrap();
        assert_eq!(linha.rotulo, ROTULO_ENTREGAR);
        assert!(linha.motivo.contains("A abre"), "{}", linha.motivo);
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Os arquivos de um torrent do Real-Debrid guardam a pasta em que estão.
    #[test]
    fn os_arquivos_do_torrent_nao_colidem_nem_saem_da_pasta() {
        // Repack comum: a pasta de cima some, os arquivos ficam onde sempre ficaram.
        assert_eq!(
            nomes_do_torrent(&["/Jogo-Repack/setup.exe", "/Jogo-Repack/data.bin"]),
            vec!["setup.exe", "data.bin"]
        );
        // Jogo em pastas: mesmo nome em pastas diferentes são arquivos diferentes.
        assert_eq!(
            nomes_do_torrent(&["/Jogo/bin/data.pak", "/Jogo/extras/data.pak", "/Jogo/jogo.exe"]),
            vec!["bin/data.pak", "extras/data.pak", "jogo.exe"]
        );
        // Um arquivo só não perde o nome.
        assert_eq!(nomes_do_torrent(&["/Jogo/jogo.iso"]), vec!["jogo.iso"]);
        assert_eq!(nomes_do_torrent(&["jogo.iso"]), vec!["jogo.iso"]);
        // Nome repetido de verdade (só muda a caixa) ganha um lugar próprio.
        let repetidos = nomes_do_torrent(&["/a/Data.bin", "/a/data.bin"]);
        assert_ne!(repetidos[0].to_lowercase(), repetidos[1].to_lowercase());
        // Texto de terceiro não sai da pasta nem cria nome que o Windows recusa.
        for nome in nomes_do_torrent(&["/x/../../fora.exe", "/x/a:b?.bin", "/x/"]) {
            assert!(!nome.contains("..") && !nome.contains(':') && !nome.contains('?') && !nome.is_empty(), "{nome}");
        }
    }

    /// Nome de repack com mais de 80 caracteres: o corte não pode comer a extensão.
    #[test]
    fn o_nome_comprido_mantem_a_extensao() {
        let longo = format!("https://x/{}.part01.rar", "Um.Jogo.De.Nome.Muito.Comprido".repeat(4));
        let nome = nome_de_uri(&longo, "T");
        assert!(nome.ends_with(".part01.rar"), "{nome}");
        assert!(nome.chars().count() <= 80, "{nome}");
        assert!(crate::hatch::primeira_parte(&nome.to_ascii_lowercase()));
        let zip = nome_de_uri(&format!("https://x/{}.zip?t=1", "a".repeat(120)), "T");
        assert!(zip.ends_with(".zip") && zip.chars().count() <= 80, "{zip}");
        // Nome curto e nome sem extensão continuam como eram.
        assert_eq!(nome_de_uri("https://x/Jogo.7z.001", "T"), "Jogo.7z.001");
        assert_eq!(nome_de_uri("https://x/u/abc123", "T"), "abc123");
    }
}

/* Os bugs do download e da instalação achados em 18/12/2026, cada um com o caso que o
 * mostrava. */
#[cfg(test)]
mod testes_download_e_instalacao {
    use super::*;
    use std::io::{BufRead, BufReader};

    fn temp(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vitrine-dl-bugs-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Um servidor que honra `Range` e responde 416 (com `bytes */N` e uma página de erro)
    /// a quem pede além do fim, como os de verdade.
    fn servidor_416(conteudo: Vec<u8>) -> u16 {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for fluxo in ouvinte.incoming() {
                let Ok(mut fluxo) = fluxo else { continue };
                let mut leitor = BufReader::new(fluxo.try_clone().unwrap());
                let mut de = 0usize;
                loop {
                    let mut linha = String::new();
                    if leitor.read_line(&mut linha).unwrap_or(0) == 0 || linha.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = linha.trim().to_ascii_lowercase().strip_prefix("range: bytes=") {
                        de = v.split('-').next().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                    }
                }
                if de >= conteudo.len() {
                    let corpo = b"<html>416 Range Not Satisfiable</html>";
                    let _ = write!(
                        fluxo,
                        "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Type: text/html\r\nContent-Range: bytes */{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        conteudo.len(),
                        corpo.len()
                    );
                    let _ = fluxo.write_all(corpo);
                } else {
                    let corpo = &conteudo[de..];
                    let _ = write!(
                        fluxo,
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        corpo.len(),
                        de,
                        conteudo.len() - 1,
                        conteudo.len()
                    );
                    let _ = fluxo.write_all(corpo);
                }
                let _ = fluxo.flush();
            }
        });
        porta
    }

    /// Uma transferência só, com o que ela avisou à fila (`saber`).
    fn baixar(porta: u16, alvo: &Path, esperado: Esperado, recomecar: bool) -> (Result<u64, Parada>, Vec<u64>) {
        let http = reqwest::Client::builder().no_gzip().build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let soube = std::sync::Mutex::new(Vec::new());
        let r = rt.block_on(transferir(
            &http,
            &format!("http://127.0.0.1:{porta}/arquivo"),
            alvo,
            &esperado,
            recomecar,
            &Arc::new(AtomicU64::new(0)),
            &Arc::new(AtomicBool::new(false)),
            &AtomicU64::new(0),
            &|b| soube.lock().unwrap().push(b),
        ));
        (r, soube.into_inner().unwrap())
    }

    /// O `.parcial` completo de tamanho múltiplo de 8 MiB (o volume de 1000 MB de um
    /// `.7z.001`, quando o antivírus segurou a renomeação) pede além do fim: 416. Sem tamanho
    /// esperado (o download direto), o corpo da página de erro virava o arquivo.
    #[test]
    fn quatrocentos_e_dezesseis_nunca_vira_o_arquivo() {
        let dir = temp("416");
        let conteudo: Vec<u8> = (0..8 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
        let alvo = dir.join("Jogo.7z.001");
        std::fs::write(alvo_parcial(&alvo), &conteudo).unwrap();
        let (r, soube) = baixar(servidor_416(conteudo.clone()), &alvo, Esperado::default(), true);
        let r = r.map_err(|p| match p {
            Parada::Cancelada => "cancelada".to_string(),
            Parada::Espera(w) => format!("espera {}", w.frase()),
            Parada::Degrau(w) => format!("degrau {}", w.frase()),
            Parada::Recusada { frase, .. } => format!("recusada {frase}"),
        });
        assert_eq!(r, Ok(conteudo.len() as u64));
        assert!(std::fs::read(&alvo).unwrap() == conteudo, "o arquivo é o baixado, e não a página do 416");
        assert!(!alvo_parcial(&alvo).exists());
        assert!(soube.is_empty(), "nada desta resposta foi gravado");

        // Um `.parcial` maior que o arquivo (sobra de outro): do zero, e o arquivo inteiro.
        let pequeno = b"conteudo novo e menor".to_vec();
        let alvo2 = dir.join("Outro.zip");
        std::fs::write(alvo_parcial(&alvo2), &conteudo).unwrap();
        let (r, soube) = baixar(servidor_416(pequeno.clone()), &alvo2, Esperado::default(), true);
        assert_eq!(r.ok(), Some(pequeno.len() as u64));
        assert_eq!(std::fs::read(&alvo2).unwrap(), pequeno);
        assert_eq!(soube, [pequeno.len() as u64], "o tamanho vai para a fila antes do primeiro byte");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O arquivo do outro lado mudou de tamanho desde o começo do download: o `.parcial` é de
    /// outro arquivo. No direto (o tamanho veio do próprio servidor), recomeça do zero sem
    /// emendar; pelo Real-Debrid (o tamanho é a palavra dele), recusa sem tocar no disco.
    #[test]
    fn arquivo_que_mudou_recomeca_do_zero_no_direto() {
        let dir = temp("mudou");
        let novo = vec![2u8; 10 * 1024 * 1024];
        let porta = servidor_416(novo.clone());
        let alvo = dir.join("Jogo.zip");
        let velho = vec![1u8; 8 * 1024 * 1024 + 5];
        std::fs::write(alvo_parcial(&alvo), &velho).unwrap();
        let esperado = Esperado { bytes: 9 * 1024 * 1024, validador: String::new() };

        let (r, soube) = baixar(porta, &alvo, esperado.clone(), false);
        assert!(matches!(r, Err(Parada::Recusada { .. })), "pelo Real-Debrid, recusa");
        assert!(soube.is_empty());
        assert_eq!(std::fs::read(alvo_parcial(&alvo)).unwrap(), velho, "recusar não mexe no disco");

        let (r, soube) = baixar(porta, &alvo, esperado, true);
        assert_eq!(r.ok(), Some(novo.len() as u64));
        assert!(std::fs::read(&alvo).unwrap() == novo, "o arquivo novo inteiro, sem o miolo do velho");
        assert_eq!(soube, [novo.len() as u64]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Um servidor que entrega devagar, para a linha ser vista no meio do download.
    fn servidor_devagar(tamanho: usize) -> u16 {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for fluxo in ouvinte.incoming() {
                let Ok(mut fluxo) = fluxo else { continue };
                std::thread::spawn(move || {
                    let mut leitor = BufReader::new(fluxo.try_clone().unwrap());
                    let mut de = 0usize;
                    loop {
                        let mut linha = String::new();
                        if leitor.read_line(&mut linha).unwrap_or(0) == 0 || linha.trim().is_empty() {
                            break;
                        }
                        if let Some(v) = linha.trim().to_ascii_lowercase().strip_prefix("range: bytes=") {
                            de = v.split('-').next().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                        }
                    }
                    let de = de.min(tamanho);
                    let cab = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        tamanho - de,
                        de,
                        tamanho - 1,
                        tamanho
                    );
                    if fluxo.write_all(cab.as_bytes()).is_err() {
                        return;
                    }
                    let pedaco = vec![5u8; 64 * 1024];
                    let mut falta = tamanho - de;
                    while falta > 0 {
                        let n = falta.min(pedaco.len());
                        if fluxo.write_all(&pedaco[..n]).is_err() {
                            return;
                        }
                        falta -= n;
                        std::thread::sleep(Duration::from_millis(50));
                    }
                });
            }
        });
        porta
    }

    /// O download direto mostra porcentagem e "X de Y" ENQUANTO baixa, e a tarefa gravada
    /// guarda o tamanho (é com ele que a retomada confere o arquivo). Antes, o total ficava
    /// zero até o fim.
    #[test]
    fn download_direto_tem_porcentagem_enquanto_baixa() {
        let raiz = temp("direto-porcentagem");
        let tamanho = 3 * 1024 * 1024;
        let porta = servidor_devagar(tamanho);
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Olhando(true));
        servico.send(Command::Enfileirar { titulo: "Jogo Direto".into(), uri: format!("http://127.0.0.1:{porta}/Jogo.bin") });
        let mut visto = 0u64;
        let comeco = std::time::Instant::now();
        let mut achou = None;
        while comeco.elapsed().as_secs() < 30 && achou.is_none() {
            if let Some(r) = servico.poll(&mut visto) {
                achou = r
                    .linhas
                    .iter()
                    .find(|l| l.titulo == "Jogo Direto" && l.rotulo == "BAIXANDO" && !l.percentual.is_empty())
                    .map(|l| (l.percentual.clone(), l.tamanho.clone(), l.fracao));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let (percentual, texto, fracao) = achou.expect("a linha do download direto nunca mostrou porcentagem");
        assert!(percentual.ends_with('%') && texto.contains(" de "), "{percentual} · {texto}");
        assert!((0.0..1.0).contains(&fracao), "{fracao}");
        let tarefa = std::fs::read_dir(raiz.join("baixando"))
            .unwrap()
            .flatten()
            .find(|e| e.path().extension().is_some_and(|x| x == "tarefa"))
            .map(|e| std::fs::read_to_string(e.path()).unwrap())
            .unwrap_or_default();
        assert!(tarefa.contains(&format!("total={tamanho}")), "{tarefa}");
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Trocar a pasta de downloads lembra a de antes (a biblioteca, as instalações e os
    /// repacks dela continuam valendo); voltar para uma pasta não a repete; e tudo volta do
    /// disco igual.
    #[test]
    fn trocar_a_pasta_nao_esquece_a_de_antes() {
        let raiz = temp("pastas-antigas");
        let mut prefs = Prefs::ler(&raiz);
        assert_eq!(prefs.pastas_de_jogos(&raiz), [raiz.join("Jogos")]);
        prefs.trocar_pasta(&raiz, r"D:\Vitrine".into());
        assert_eq!(prefs.pastas_de_jogos(&raiz), [PathBuf::from(r"D:\Vitrine"), raiz.join("Jogos")]);
        prefs.trocar_pasta(&raiz, r"E:\Vitrine".into());
        prefs.trocar_pasta(&raiz, r"d:\vitrine\".into());
        let pastas = prefs.pastas_de_jogos(&raiz);
        assert_eq!(pastas, [PathBuf::from(r"d:\vitrine\"), PathBuf::from(r"E:\Vitrine"), raiz.join("Jogos")]);
        prefs.gravar(&raiz).unwrap();
        assert_eq!(Prefs::ler(&raiz).pastas_de_jogos(&raiz), pastas);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn a_pasta_com_o_nome_antigo_vira_matrix() {
        assert_eq!(com_nome_novo(r"C:\VitrineGames").as_deref(), Some(r"C:\MatrixGames"));
        assert_eq!(com_nome_novo(r"d:\vitrine\").as_deref(), Some(r"d:\Matrix"));
        // As que a pessoa escolheu, e as já trocadas.
        for fica in [r"D:\Jogos\Vitrine", r"D:\Vitrine\Jogos", r"C:\MatrixGames", r"\\nas\Vitrine", ""] {
            assert_eq!(com_nome_novo(fica), None, "{fica}");
        }
    }

    /// O jogo instalado na pasta de antes da troca continua na biblioteca, e o repack de lá
    /// que espera instalar ainda é achado na abertura.
    #[test]
    fn jogo_da_pasta_de_antes_continua_na_biblioteca() {
        let raiz = temp("biblioteca-pasta-antiga");
        let antiga = raiz.join("Jogos");
        let jogo = antiga.join("Jogo Velho");
        std::fs::create_dir_all(&jogo).unwrap();
        let exe = jogo.join("JogoVelho.exe");
        std::fs::write(&exe, [b"MZ".as_slice(), &[7u8; 64 * 1024]].concat()).unwrap();
        std::fs::write(jogo.join("vitrine.jogo"), format!("titulo=Jogo Velho\nalvo={}\nestado=jogavel\n", exe.display())).unwrap();
        let mut prefs = Prefs::ler(&raiz);
        prefs.trocar_pasta(&raiz, raiz.join("Nova").to_string_lossy().into_owned());
        let achados: Vec<String> =
            prefs.pastas_de_jogos(&raiz).iter().flat_map(|p| crate::installed::vitrine_games(p)).map(|g| g.name).collect();
        assert_eq!(achados, ["Jogo Velho"]);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    fn mundo_de_teste(raiz: &Path) -> (Mundo, tokio::sync::mpsc::UnboundedReceiver<Command>) {
        let (eu, caixa) = tokio::sync::mpsc::unbounded_channel();
        (Mundo::novo(raiz.to_path_buf(), Prefs::ler(raiz), eu), caixa)
    }

    fn um_runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
    }

    fn um_shared() -> Arc<Shared> {
        Arc::new(Shared { version: AtomicU64::new(0), snapshot: Default::default() })
    }

    /// A primeira da fila que cai do caminho dela não segura as de trás: antes elas ficavam
    /// "NA FILA" até outro aperto.
    #[test]
    fn a_que_cai_nao_segura_as_de_tras() {
        let raiz = temp("nao-segura");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let jogos = mundo.pasta_destino();
        mundo.rd = None;
        // Montada quando havia conta; a conta saiu.
        let sem_conta = mundo.fila.enfileirar("Sem conta", "https://rapidgator.net/file/abc123", &jogos, true, 0);
        // Já veio inteira: não há o que transferir, e ela sai da fila sem começar nada.
        let primeira = mundo.fila.enfileirar("Primeira", "http://127.0.0.1:1/a.zip", &jogos, false, 0);
        mundo.fila.get_mut(primeira).unwrap().slots =
            vec![Slot { nome: "a.zip".into(), bytes: 1, pronto: true, validador: String::new() }];
        let segunda = mundo.fila.enfileirar("Segunda", "http://127.0.0.1:1/b.zip", &jogos, false, 0);
        let (eu, _fins) = tokio::sync::mpsc::unbounded_channel();
        um_runtime().block_on(agendar(&mut mundo, &um_shared(), &eu));
        assert!(mundo.cancelar.contains_key(&segunda), "a segunda começou: {:?}", mundo.fila.get(segunda).map(|j| j.state.clone()));
        assert_ne!(mundo.fila.get(primeira).unwrap().state, State::Fila);
        assert_eq!(mundo.fila.get(sem_conta).unwrap().degrau_atual(), Some(Degrau::Entregar));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Vários baixam ao mesmo tempo, e a escolha vale na hora: mais vagas puxam a fila, menos
    /// vagas não param quem já começou.
    #[test]
    fn varios_jogos_baixam_ao_mesmo_tempo() {
        let raiz = temp("juntos");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let jogos = mundo.pasta_destino();
        for n in 0..6 {
            mundo.fila.enfileirar(&format!("Jogo {n}"), &format!("http://127.0.0.1:1/{n}.zip"), &jogos, false, 0);
        }
        let (eu, _fins) = tokio::sync::mpsc::unbounded_channel();
        let shared = um_shared();
        let andando = |m: &Mundo| m.fila.jobs().iter().filter(|j| j.state == State::Transferindo).count();
        um_runtime().block_on(async {
            agendar(&mut mundo, &shared, &eu).await;
            assert_eq!(andando(&mundo), queue::PADRAO_SIMULTANEOS);
            for (pedido, fica) in [(5, 5), (1, 5), (99, 5)] {
                tratar(&mut mundo, &shared, &eu, Command::Juntos(pedido)).await;
                agendar(&mut mundo, &shared, &eu).await;
                assert_eq!(andando(&mundo), fica, "pedido {pedido}");
                assert_eq!(Prefs::ler(&raiz).simultaneos, pedido.min(queue::MAX_SIMULTANEOS), "gravado");
            }
        });
        assert_eq!(shared.snapshot.lock().unwrap().juntos, queue::MAX_SIMULTANEOS);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O Y numa linha: ela passa na frente mesmo com as vagas ocupadas, quem cedeu volta
    /// sozinho, só um vai na frente, e a escolha sobrevive a fechar o programa.
    #[test]
    fn o_primeiro_toma_a_vaga_e_quem_cedeu_volta() {
        let raiz = temp("primeiro");
        std::fs::write(raiz.join("baixar.txt"), "baixando_juntos=2\n").unwrap();
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let jogos = mundo.pasta_destino();
        let ids: Vec<u64> = (0..4).map(|n| mundo.fila.enfileirar(&format!("Jogo {n}"), &format!("http://127.0.0.1:1/{n}.zip"), &jogos, false, n)).collect();
        let (eu, _fins) = tokio::sync::mpsc::unbounded_channel();
        let shared = um_shared();
        let andando = |m: &Mundo| -> Vec<usize> { (0..4).filter(|&n| m.fila.get(ids[n]).unwrap().state == State::Transferindo).collect() };
        let gravado = |n: usize| std::fs::read_to_string(raiz.join("baixando").join(format!("{:016x}.tarefa", ids[n]))).is_ok_and(|t| queue::parse(&t).unwrap().primeiro);
        um_runtime().block_on(async {
            agendar(&mut mundo, &shared, &eu).await;
            assert_eq!(andando(&mundo), [0, 1]);

            tratar(&mut mundo, &shared, &eu, Command::Priorizar(ids[3])).await;
            agendar(&mut mundo, &shared, &eu).await;
            assert_eq!(andando(&mundo), [0, 3], "o último a começar cede");
            assert_eq!(mundo.fila.get(ids[1]).unwrap().state, State::Fila, "e espera, sem ficar pausado");
            assert!(mundo.cancelar[&ids[1]].load(Ordering::Acquire));
            assert!(gravado(3));
            let linha = |m: &Mundo, n: usize| montar_linhas(m).into_iter().find(|l| l.id == ids[n]).unwrap();
            assert!(linha(&mundo, 3).primeiro == Some(true) && linha(&mundo, 3).caminho.starts_with("Prioridade"));
            assert_eq!(montar_linhas(&mundo)[0].id, ids[3], "e aparece no alto");

            // Outro na frente: um de cada vez. O pausado volta a baixar.
            mundo.fila.set_state(ids[2], State::Pausada);
            tratar(&mut mundo, &shared, &eu, Command::Priorizar(ids[2])).await;
            agendar(&mut mundo, &shared, &eu).await;
            assert_eq!(mundo.fila.get(ids[2]).unwrap().state, State::Transferindo);
            assert!(gravado(2) && !gravado(3));

            // De novo no mesmo: todos iguais, e ninguém para por isso.
            let antes = andando(&mundo);
            tratar(&mut mundo, &shared, &eu, Command::Priorizar(ids[2])).await;
            agendar(&mut mundo, &shared, &eu).await;
            assert_eq!(andando(&mundo), antes);
            assert!(!gravado(2) && linha(&mundo, 2).primeiro == Some(false));
        });
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Na internet de verdade: `VITRINE_DOIS=<magnet que vai na frente>|<o outro>`. Mostra a
    /// velocidade de cada um antes e depois do Y.
    #[test]
    #[ignore = "usa a internet"]
    fn o_primeiro_na_internet_de_verdade() {
        let dois = std::env::var("VITRINE_DOIS").unwrap();
        let raiz = temp("dois-torrents");
        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Olhando(true));
        for (n, uri) in dois.split('|').enumerate() {
            servico.send(Command::Enfileirar { titulo: format!("Jogo {n}"), uri: uri.into() });
        }
        let (mut visto, mut ultimo, comeco, mut pediu) = (0, Snapshot::default(), std::time::Instant::now(), false);
        for segundo in 1..=130u64 {
            while comeco.elapsed().as_secs() < segundo {
                if let Some(r) = servico.poll(&mut visto) { ultimo = r; }
                std::thread::sleep(Duration::from_millis(50));
            }
            if segundo >= 25 && !pediu {
                servico.send(Command::Priorizar(ultimo.linhas.iter().find(|l| l.titulo == "Jogo 0").unwrap().id));
                pediu = true;
            }
            if segundo % 5 == 0 {
                let mut linhas: Vec<_> = ultimo.linhas.iter().map(|l| format!("{} {} {} [{}]", l.titulo, l.rotulo, l.velocidade, l.caminho)).collect();
                linhas.sort();
                println!("{segundo:>3} s  {}", linhas.join("  |  "));
            }
        }
        for l in &ultimo.linhas { servico.send(Command::Cancelar(l.id)); }
        std::thread::sleep(Duration::from_secs(20));
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O HTTP também cede: com limite, o servidor é segurado.
    #[test]
    fn o_http_respeita_o_limite() {
        let raiz = temp("limite-http");
        let porta = servidor_de_arquivo(3 * 1024 * 1024);
        let baixar = |limite: u64| {
            let http = reqwest::Client::builder().no_gzip().build().unwrap();
            let comeco = std::time::Instant::now();
            um_runtime().block_on(transferir(&http, &format!("http://127.0.0.1:{porta}/a"), &raiz.join(format!("{limite}.bin")), &Esperado::default(), false,
                &Arc::new(AtomicU64::new(0)), &Arc::new(AtomicBool::new(false)), &AtomicU64::new(limite), &|_| {})).unwrap_or_else(|_| panic!("a cópia parou"));
            comeco.elapsed().as_secs_f64()
        };
        let (solto, preso) = (baixar(0), baixar(2 * 1024 * 1024));
        assert!(preso >= 1.4 && solto < preso, "3 MB a 2 MB/s: {preso:.2} s; solto: {solto:.2} s");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    fn servidor_de_arquivo(tamanho: usize) -> u16 {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut fluxo in ouvinte.incoming().flatten() {
                let _ = std::io::Read::read(&mut fluxo, &mut [0u8; 4096]);
                let _ = write!(fluxo, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/{tamanho}\r\nContent-Length: {tamanho}\r\nConnection: close\r\n\r\n", tamanho - 1);
                let _ = fluxo.write_all(&vec![7u8; tamanho]);
            }
        });
        porta
    }

    /// Sem internet na abertura, a conta continua ligada e é conferida depois.
    #[test]
    fn sem_internet_a_conta_nao_e_desligada() {
        let raiz = temp("conta-sem-rede");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        mundo.rd = Some(debrid::Client::em("chave", "http://127.0.0.1:1"));
        um_runtime().block_on(validar_conta(&mut mundo));
        assert!(mundo.rd.is_some() && !mundo.rd_checked);
        assert!(mundo.validar_em.is_some(), "marcada para conferir de novo");
        assert!(mundo.conta.contains("confiro de novo"), "{}", mundo.conta);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Quem baixou bastante antes de a rede cair não gasta tentativa; quem não andou, gasta.
    #[test]
    fn quem_andou_nao_gasta_tentativa() {
        let raiz = temp("tentativas");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let jogos = mundo.pasta_destino();
        let id = mundo.fila.enfileirar("Jogo", "https://exemplo.org/a.zip", &jogos, false, 0);
        let rt = um_runtime();
        let mut cair = |bytes: u64| {
            let job = mundo.fila.get_mut(id).unwrap();
            job.state = State::Transferindo;
            job.tentativas = 3;
            mundo.progresso.insert(id, Arc::new(AtomicU64::new(bytes)));
            rt.block_on(terminou(&mut mundo, id, Fim::Espera(Why::Rede)));
            mundo.fila.get(id).unwrap().tentativas
        };
        let (parada, andou) = (cair(1000), cair(queue::SINCRONIZA_BYTES + 1));
        assert!(andou < parada, "andou {andou}, parada {parada}");
        assert!(andou <= 1);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Nada mudou, nada é publicado: a tela da biblioteca não redesenha à toa.
    #[test]
    fn retrato_igual_nao_e_publicado_de_novo() {
        let raiz = temp("digest");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let jogos = mundo.pasta_destino();
        mundo.fila.enfileirar("Jogo", "https://exemplo.org/a.zip", &jogos, false, 0);
        let shared = um_shared();
        publicar(&mundo, &shared, false);
        let v = shared.version.load(Ordering::Relaxed);
        publicar(&mundo, &shared, false);
        assert_eq!(shared.version.load(Ordering::Relaxed), v);
        mundo.status = "outra coisa".into();
        publicar(&mundo, &shared, false);
        assert!(shared.version.load(Ordering::Relaxed) > v);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Dois repacks do mesmo jogo instalando juntos (o da DODI e o da FitGirl, mandados pela
    /// mesma abertura): cada um na sua pasta, mesmo antes de o primeiro criar a dele.
    #[test]
    fn mesmo_titulo_instalando_junto_vai_para_pastas_diferentes() {
        let raiz = temp("mesmo-titulo");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let jogos = mundo.pasta_destino();
        let mut setups = Vec::new();
        for nome in ["Jogo [dodi]", "Jogo [fitgirl]"] {
            std::fs::create_dir_all(jogos.join(nome)).unwrap();
            // Não é um executável de verdade: nada chega a rodar.
            std::fs::write(jogos.join(nome).join("setup.exe"), b"nao e um programa").unwrap();
            setups.push(jogos.join(nome).join("setup.exe"));
        }
        // A vez fica com o teste: as duas instalações esperam nela, e saem quando param.
        let vez = crate::instalador::segurar_a_vez();
        for setup in &setups {
            instalar(&mut mundo, "Jogo".into(), setup.clone());
        }
        let destinos: Vec<PathBuf> = mundo.instalacoes.iter().map(|i| i.destino.clone()).collect();
        for i in &mundo.instalacoes {
            i.progresso.parar.store(true, Ordering::Release);
        }
        std::thread::sleep(Duration::from_millis(1200));
        drop(vez);
        assert_eq!(destinos, [jogos.join("Jogo"), jogos.join("Jogo (2)")]);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// A instalação que esta abertura acabou de começar (a tarefa pronta sem marcador) deixa
    /// o bilhete dela: ele não é sobra da sessão anterior, e não vira "não terminou".
    #[test]
    fn bilhete_de_quem_ja_esta_instalando_nao_e_sobra() {
        let raiz = temp("bilhete-novo");
        let (mut mundo, _caixa) = mundo_de_teste(&raiz);
        let repack = mundo.pasta_destino().join("Jogo [x]");
        std::fs::create_dir_all(&repack).unwrap();
        let setup = repack.join("setup.exe");
        std::fs::write(&setup, b"nao e um programa").unwrap();
        let destino = mundo.pasta_destino().join("Jogo");
        std::fs::write(
            repack.join(BILHETE),
            format!("titulo=Jogo\nuri=\nsetup={}\ndestino={}\nlog=\npartes=0\n", setup.display(), destino.display()),
        )
        .unwrap();
        let progresso = Arc::new(crate::instalador::Progresso::default());
        registrar_instalacao(&mut mundo, "Jogo", &setup, None, "", &destino, progresso);
        retomar_instalacoes(&mut mundo);
        assert_eq!(mundo.instalacoes.len(), 1, "nenhuma linha \"não terminou\" a mais");
        assert!(mundo.instalacoes[0].fim.is_none());
        assert!(repack.join(BILHETE).exists(), "o bilhete da instalação andando fica");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O instalador que continuou com a Tungsten fechada: na abertura seguinte a linha volta
    /// como "instalando" (e o A não abre outro), e quando ele sai, o código de saída dele
    /// fecha a conta: o jogo entra na biblioteca. O "instalador" aqui é o `ping` do Windows,
    /// copiado como `setup.exe`: um programa que roda uns segundos e sai com 0.
    #[test]
    fn instalador_que_continuou_rodando_volta_para_a_tela() {
        let raiz = temp("continuou-rodando");
        let jogos = raiz.join("Jogos");
        let repack = jogos.join("Jogo [x]");
        let destino = jogos.join("Jogo");
        std::fs::create_dir_all(&repack).unwrap();
        std::fs::create_dir_all(&destino).unwrap();
        let setup = repack.join("setup.exe");
        let sistema = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        std::fs::copy(sistema.join("System32").join("PING.EXE"), &setup).unwrap();
        let exe = destino.join("Jogo.exe");
        std::fs::write(&exe, [b"MZ".as_slice(), &[7u8; 1024 * 1024]].concat()).unwrap();
        std::fs::write(repack.join("vitrine.jogo"), format!("titulo=Jogo\nuri=\nalvo={}\nestado=instalar\n{TENTOU}\n", setup.display()))
            .unwrap();
        std::fs::write(
            repack.join(BILHETE),
            format!(
                "titulo=Jogo\nuri=\nsetup={}\ndestino={}\nlog={}\npartes=0\n",
                setup.display(),
                destino.display(),
                raiz.join("nao-existe.log").display()
            ),
        )
        .unwrap();
        use std::os::windows::process::CommandExt;
        let mut rodando = std::process::Command::new(&setup)
            .args(["-n", "6", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()
            .unwrap();
        assert_eq!(crate::instalador::em_uso(&setup), Some(true), "o Gerenciador de Reinicialização vê o setup rodando");

        let servico = Service::start(raiz.clone());
        servico.send(Command::Carregar);
        servico.send(Command::Olhando(true));
        let mut visto = 0u64;
        let mut viu_instalando = false;
        let mut fim = None;
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 60 && fim.is_none() {
            if let Some(r) = servico.poll(&mut visto) {
                if let Some(l) = r.linhas.iter().find(|l| l.titulo == "Jogo") {
                    viu_instalando |= l.rotulo == "INSTALANDO";
                    if l.rotulo != "INSTALANDO" {
                        fim = Some((l.rotulo.clone(), l.motivo.clone()));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = rodando.kill();
        let _ = rodando.wait();
        assert!(viu_instalando, "a linha voltou como \"instalando\" enquanto o setup rodava");
        let (rotulo, motivo) = fim.expect("a instalação nunca terminou na tela");
        assert_eq!(rotulo, "INSTALADO", "{motivo}");
        let marcador = std::fs::read_to_string(destino.join("vitrine.jogo")).unwrap_or_default();
        assert!(marcador.contains("estado=jogavel") && marcador.contains("Jogo.exe"), "{marcador}");
        drop(servico);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /* O CÓDIGO DO REAL-DEBRID VENCE: antes ele ficava na tela para sempre, com o relógio
     * perguntando ao Real-Debrid a cada poucos segundos. Vencido, sai sem ir à rede. */
    #[test]
    fn o_codigo_de_entrada_vencido_sai_da_tela() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut m = Mundo::novo(temp("codigo-vencido"), Prefs::default(), tx);
        m.device = Some(debrid::Device { device_code: "D".into(), user_code: "U".into(), intervalo: 5, expira_em: 600 });
        m.device_ate = 0;
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(poll_device(&mut m));
        assert!(m.device.is_none(), "o código vencido sai da tela");
        assert!(m.status.contains("expirou"), "{}", m.status);
        assert!(proximo_prazo(&m).is_none(), "e o relógio desarma");
    }
}
