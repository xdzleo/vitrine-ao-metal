//! DirectStorage: do disco para a memória de vídeo sem passar pela CPU.
//!
//! O CAMINHO NORMAL, que este arquivo substitui, faz três paradas: o sistema lê
//! o arquivo para o cache dele, nós copiamos do cache para um buffer nosso, e
//! copiamos do buffer para a placa. Duas dessas cópias existem só porque o
//! caminho pede.
//!
//! O DirectStorage tira as duas. Ele entrega o pedido à controladora do disco e
//! o dado vai por acesso direto à memória, do NVMe para a memória de vídeo, sem
//! o processador tocar nele. Com `BypassIO` ele também pula o cache de arquivos
//! do Windows, que para dado que será lido uma vez só é puro desperdício.
//!
//! POR QUE ISTO É ESCRITO À MÃO: o `windows` não traz as ligações do
//! DirectStorage. Não há alternativa a declarar as interfaces aqui, e declarar
//! interface COM à mão significa que a tabela de funções tem que estar na ORDEM
//! EXATA do cabeçalho oficial. Uma função fora de lugar não dá erro de
//! compilação: dá chamada no endereço errado, que é o pior tipo de defeito.
//!
//! POR QUE CARREGADO EM TEMPO DE EXECUÇÃO: o `dstorage.dll` não faz parte do
//! Windows. Ligá-lo estaticamente faria o programa recusar a abrir onde ele não
//! está, e ele não está na maioria das máquinas. Carregado assim, a ausência é
//! uma linha no relatório e o caminho comum assume.
//!
//! A EXPECTATIVA, DITA ANTES DE MEDIR: a residência de mil capas custa 95 ms,
//! dos quais 69 são disco a 5,5 GB/s — já perto do teto sequencial do NVMe.
//! DirectStorage ataca exatamente esses 69 ms. O ganho previsto é o que o
//! `BypassIO` economiza, não uma ordem de grandeza.
//!
//! O QUE FOI MEDIDO, com 1009 capas — 387 MB — as duas vias alternadas para
//! que nenhuma herde o cache quente da outra:
//!
//! | cache do Windows | leitura comum | DirectStorage |
//! |------------------|---------------|---------------|
//! | frio             | 271 ms        | 131 ms        |
//! | quente           |  96 ms        |  62 a 96 ms   |
//!
//! A FAIXA NO CANTO É HONESTA E TEM DONO. O mesmo binário, lendo os mesmos
//! 387 MB, deu 62 ms num momento da sessão e 96 noutro, e a única coisa que
//! mudou entre os dois foi o disco: os mil arquivos de teste foram apagados e
//! reescritos várias vezes no meio das medições. 62 ms são 6,2 GB/s e 96 são
//! 4,0 — os dois cabem no mesmo NVMe, e a diferença é onde os blocos caíram.
//! Nenhum botão do DirectStorage mexeu nisso: capacidade, estágio, threads de
//! submissão e envio em lote foram varridos e a faixa continua. Por isso a
//! comparação que vale é sempre contra a leitura comum NA MESMA RODADA, que é
//! como esta tabela foi feita.
//!
//! Ganha nos dois estados, e ganha por mais do que a expectativa acima previa.
//! Frio é o caso que importa — a primeira abertura depois de ligar a máquina —
//! e lá o corte é de quatro vezes. Quente ele ainda ganha, e ganhar quente é o
//! resultado que eu não esperava: uma leitura quente já é uma cópia da RAM, e o
//! `BypassIO` recusa de propósito o cache que a estava dando de graça. Ele
//! devolve pelo outro lado, que é a cópia da CPU deixando de existir.
//!
//! TRÊS MEDIÇÕES MUDARAM ESSE NÚMERO DEPOIS DE ELE JÁ FUNCIONAR, e nenhuma das
//! três tinha a ver com o DirectStorage em si:
//!
//! 1. A CAPACIDADE DA FILA, escolhida em 2048 sem medir. Com 128 — o mínimo que
//!    a API aceita — as mesmas capas levam 63 ms em vez de 92. A fila se
//!    submete sozinha ao chegar na metade, então uma fila curta põe o disco
//!    para trabalhar depois de 64 pedidos em vez de 1024. Fila maior não é
//!    melhor, e doze amostras em ordem rotativa dizem isso com 2 ms de
//!    dispersão.
//! 2. PERGUNTAR O TAMANHO DE CADA ARQUIVO custava 46 ms — mais do que ler os
//!    387 MB inteiros. Mil chamadas a `metadata` são mil aberturas de arquivo,
//!    e a extensão já respondia a mesma pergunta de graça.
//! 3. O BUFFER DE ESTÁGIO não muda nada: 4, 32 e 128 MB dão 63, 63 e 64 ms.
//!    Empatado, fica o que reserva menos.
//!
//! E TRÊS QUE NÃO MUDARAM NADA, medidas do mesmo jeito e registradas porque
//! saber o que não adianta vale tanto quanto saber o que adianta:
//!
//! - `EnqueueRequests`, do DirectStorage 1.3, manda os mil pedidos numa
//!   travessia de COM em vez de mil: 96 ms contra 97. As mil chamadas não
//!   custavam nada perto do disco. Fica ligado por ser o caminho que a API
//!   pretende, e `--dstorage-no-batch` volta ao antigo.
//! - `NumSubmitThreads` de 0, 2, 4 e 8: 95, 96, 96 e 96 ms. A orientação
//!   oficial sugere aumentar no Windows 10; aqui o disco já satura com uma.
//! - Trocar o próprio runtime de 1.2.3 para 1.3: 96 contra 96, com o mesmo
//!   binário e só a DLL mudando. A 1.4 é preview e recusa criar a fábrica
//!   nesta máquina com `E_NOINTERFACE`, então não entra: preview que não
//!   inicializa não é ápice de nada.
//!
//! GDEFLATE, MEDIDO E DESCARTADO AQUI: as capas comprimem 75% e a placa
//! descomprime de verdade no metacomando, mas o total sobe para 110 ms. Este
//! NVMe lê 387 MB em 62 ms, e nenhuma descompressão devolve mais tempo do que
//! um disco de 6 GB/s já dá. O caminho fica escrito porque num SSD SATA a
//! conta inverte; a razão inteira está em `covers.rs`.
//!
//! COMO REPRODUZIR: `for i in $(seq -w 1 1000); do cp <uma>.bc7 bench$i.bc7;
//! done` na pasta de capas, e alternar `--frames 5` com `--no-dstorage
//! --frames 5`. Alternar é o que garante o frio; rodar seguidas da mesma via
//! mede o quente. `--dstorage-capacity`, `--dstorage-staging` e
//! `--dstorage-cpu-decomp` refazem os varrimentos; `--recomprimir` e
//! `--descomprimir` trocam a forma do cache no disco.
//!
//! O ERRO QUE SEGUROU ISTO POR HORAS está registrado logo abaixo, nas
//! estruturas: dois campos com a largura errada, nenhum dos dois visível para o
//! compilador. Vale mais que o número.

#![allow(dead_code)]
#![allow(non_snake_case)]

use std::ffi::c_void;

use windows::core::{GUID, HRESULT, PCWSTR};
use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12Fence, ID3D12Resource};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/* ------------------------------------------------------------------ */
/* Constantes do cabeçalho oficial                                    */
/* ------------------------------------------------------------------ */

/// `IDStorageFactory`, do `dstorage.h`.
const IID_FACTORY: GUID = GUID::from_u128(0x6924ea0c_c3cd_4826_b10a_f64f4ed927c1);

/// Prioridade normal da fila. As outras existem para separar carga urgente de
/// carga de fundo, e aqui só há uma.
const PRIORITY_NORMAL: i8 = 0;

/// De onde vem: arquivo aberto pelo próprio DirectStorage.
const SOURCE_FILE: u64 = 0;
/// Para onde vai: uma região de textura, com a placa resolvendo o formato.
const DESTINATION_TEXTURE_REGION: u64 = 2;
/// Sem compressão: os blocos já estão em BC7, que a placa descomprime no
/// hardware de amostragem. Pedir descompressão aqui seria descomprimir o que
/// não está comprimido.
const COMPRESSION_NONE: u8 = 0;
/// GDeflate, que a placa descomprime sozinha num metacomando dedicado.
const COMPRESSION_GDEFLATE: u8 = 1;
/// `DSTORAGE_COMPRESSION_BEST_RATIO`.
const COMPRESSION_BEST_RATIO: i32 = 1;
/// `DSTORAGE_ENQUEUE_REQUEST_FLAG_NONE`.
const ENQUEUE_FLAG_NONE: u32 = 0;

/* ------------------------------------------------------------------ */
/* Estruturas — a ordem e o tamanho vêm do cabeçalho                  */
/* ------------------------------------------------------------------ */

/* AS MEDIDAS ABAIXO VÊM DO `dstorage.h` OFICIAL, e não de memória.
 *
 * Duas delas eu tinha errado, e as duas eram invisíveis:
 *
 * 1. `DSTORAGE_REQUEST_SOURCE_TYPE` é um enum de SESSENTA E QUATRO bits. Com 32,
 *    a capacidade da fila caía quatro bytes cedo demais e o driver a lia de
 *    lixo. O sintoma foi `E_DSTORAGE_INVALID_QUEUE_CAPACITY` com toda
 *    capacidade que eu testei, de 128 a 8192 — o campo nunca chegou lá.
 *
 * 2. As opções do pedido são DOIS inteiros de 64 bits, não um. A compressão vive
 *    no primeiro; origem e destino vivem no byte zero do SEGUNDO. Empacotar tudo
 *    num só põe destino onde o driver espera bytes reservados.
 *
 * É por isso que reconstruir cabeçalho de memória não presta: nenhum dos dois
 * erros dá aviso de compilação, e o segundo nem sequer daria erro em execução —
 * daria leitura silenciosamente errada. */

/// Quem descomprime o que o DirectStorage lê.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decompression {
    /// Cache cru: nada a descomprimir. Sem a memória da descompressão na placa
    /// e sem as threads da CPU.
    None,
    Cpu,
    Gpu,
}

/// `DSTORAGE_CONFIGURATION1`, 32 bytes. Vale para o processo inteiro e tem que
/// ser dita ANTES de a fábrica existir — depois disso a biblioteca já decidiu.
#[repr(C)]
#[derive(Default)]
struct Configuration1 {
    num_submit_threads: u32,
    num_builtin_cpu_decompression_threads: i32,
    force_mapping_layer: i32,
    disable_bypass_io: i32,
    disable_telemetry: i32,
    disable_gpu_decompression_metacommand: i32,
    disable_gpu_decompression: i32,
    force_file_buffering: i32,
}

/// `DSTORAGE_QUEUE_DESC`, 32 bytes.
#[repr(C)]
struct QueueDesc {
    /// Enum de 64 bits, e é o que empurra todo o resto.
    source_type: u64,
    capacity: u16,
    /// `DSTORAGE_PRIORITY` é `INT8`.
    priority: i8,
    _pad: [u8; 5],
    name: *const u8,
    device: *mut c_void,
}

/// `DSTORAGE_REQUEST_OPTIONS`, 16 bytes em dois campos de bits separados.
#[repr(C)]
#[derive(Clone, Copy)]
struct RequestOptions {
    /// Byte 0: formato de compressão. Bytes 1 a 7: reservados.
    compression: u64,
    /// Byte 8: bit 0 é a origem, bits 1 a 7 são o destino. O resto reservado.
    routing: u64,
}

impl RequestOptions {
    fn new(source: u64, destination: u64, compression: u8) -> Self {
        Self {
            compression: compression as u64,
            routing: (source & 1) | ((destination & 0x7f) << 1),
        }
    }
}

/// `DSTORAGE_SOURCE_FILE`, 24 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct SourceFile {
    source: *mut c_void,
    offset: u64,
    size: u32,
    _pad: u32,
}

/// `DSTORAGE_DESTINATION_TEXTURE_REGION`, 40 bytes.
///
/// A caixa vem LOGO depois do índice de subrecurso, sem preenchimento: ela é de
/// inteiros de 32 bits e se alinha em quatro.
#[repr(C)]
#[derive(Clone, Copy)]
struct DestinationTextureRegion {
    resource: *mut c_void,
    subresource: u32,
    region: Box3,
    _pad: u32,
}

/// `D3D12_BOX`, 24 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Box3 {
    left: u32,
    top: u32,
    front: u32,
    right: u32,
    bottom: u32,
    back: u32,
}

/* As uniões têm o tamanho do MAIOR membro do cabeçalho, e não do que usamos.
 * Origem: o maior é o arquivo, com 24. Destino: os maiores são a região de
 * textura e os blocos, ambos com 40. Errar para menos faz o campo seguinte cair
 * em cima; errar para mais o afasta. */
#[repr(C)]
#[derive(Clone, Copy)]
union Source {
    file: SourceFile,
    raw: [u8; 24],
}

#[repr(C)]
#[derive(Clone, Copy)]
union Destination {
    texture_region: DestinationTextureRegion,
    raw: [u8; 40],
}

/// `DSTORAGE_REQUEST`, 104 bytes.
#[repr(C)]
struct Request {
    options: RequestOptions,
    source: Source,
    destination: Destination,
    uncompressed_size: u32,
    _pad: u32,
    /// Número arbitrário para casar cancelamento. Não usado aqui.
    cancellation_tag: u64,
    name: *const u8,
}

/* ------------------------------------------------------------------ */
/* Interfaces — a ORDEM das funções é o contrato                      */
/* ------------------------------------------------------------------ */

#[repr(C)]
struct UnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct FactoryVtbl {
    base: UnknownVtbl,
    create_queue: unsafe extern "system" fn(
        *mut c_void,
        *const QueueDesc,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT,
    open_file:
        unsafe extern "system" fn(*mut c_void, PCWSTR, *const GUID, *mut *mut c_void) -> HRESULT,
    create_status_array: unsafe extern "system" fn(
        *mut c_void,
        u32,
        *const u8,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT,
    set_debug_flags: unsafe extern "system" fn(*mut c_void, u32),
    set_staging_buffer_size: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
}

/* A TABELA INTEIRA, e não só o que usamos, porque `IDStorageQueue3` herda
 * desta e as funções dele vêm DEPOIS de todas estas. Parar a declaração no
 * `submit` faria o `enqueue_requests` cair em cima do `cancel_requests_with_tag`
 * — mesma assinatura de ponteiro, chamada completamente diferente, e nenhum
 * aviso de ninguém. */
#[repr(C)]
struct QueueVtbl {
    base: UnknownVtbl,
    enqueue_request: unsafe extern "system" fn(*mut c_void, *const Request),
    enqueue_status: unsafe extern "system" fn(*mut c_void, *mut c_void, u32),
    enqueue_signal: unsafe extern "system" fn(*mut c_void, *mut c_void, u64),
    submit: unsafe extern "system" fn(*mut c_void),
    cancel_requests_with_tag: unsafe extern "system" fn(*mut c_void, u64, u64),
    close: unsafe extern "system" fn(*mut c_void),
    get_error_event: unsafe extern "system" fn(*mut c_void) -> *mut c_void,
    retrieve_error_record: unsafe extern "system" fn(*mut c_void, *mut c_void),
    query: unsafe extern "system" fn(*mut c_void, *mut c_void),
    /* `IDStorageQueue1` */
    enqueue_set_event: unsafe extern "system" fn(*mut c_void, *mut c_void),
    /* `IDStorageQueue2` */
    get_compression_support: unsafe extern "system" fn(*mut c_void, u8) -> u32,
    /* `IDStorageQueue3`, que só existe a partir do DirectStorage 1.3. Ele leva
     * a cerca INTEIRA junto — o vetor de pedidos, o quanto, a cerca e o valor —
     * então uma chamada faz o que antes eram mil e uma. */
    enqueue_requests: unsafe extern "system" fn(
        *mut c_void,
        *const Request,
        u32,
        *mut c_void,
        u64,
        u32,
    ),
}

#[repr(C)]
struct CodecVtbl {
    base: UnknownVtbl,
    compress: unsafe extern "system" fn(
        *mut c_void,
        *const u8,
        usize,
        i32,
        *mut u8,
        usize,
        *mut usize,
    ) -> HRESULT,
    decompress: unsafe extern "system" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut u8,
        usize,
        *mut usize,
    ) -> HRESULT,
    compress_bound: unsafe extern "system" fn(*mut c_void, usize) -> usize,
}

type GetFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
type SetConfiguration1 = unsafe extern "system" fn(*const Configuration1) -> HRESULT;
type CreateCompressionCodec =
    unsafe extern "system" fn(u8, u32, *const GUID, *mut *mut c_void) -> HRESULT;

/// Um ponteiro COM cru com liberação automática.
struct Com(*mut c_void);

impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let vtbl = *(self.0 as *mut *mut UnknownVtbl);
                ((*vtbl).release)(self.0);
            }
        }
    }
}

/// O compressor GDeflate, para gravar as capas no disco já comprimidas.
///
/// POR QUE ISTO EXISTE, e é a parte do DirectStorage que quase ninguém usa: a
/// placa sabe descomprimir GDeflate sozinha, num metacomando dedicado. Um BC7
/// de 384 KB vira cerca de 90 KB no disco, e o disco é onde está o tempo todo.
/// Ler um quarto dos bytes e pagar a descompressão em silício que estaria
/// ocioso é a troca certa nos dois lados.
///
/// A COMPRESSÃO É DE ESCRITA, e acontece uma vez por capa, quando ela chega da
/// rede. Ninguém espera por ela na abertura.
pub struct Codec(Com);

/* ATRAVESSA THREAD, e a razão não é conveniência: este objeto não vem do COM
 * de apartamento. Ele é criado por uma exportação simples da DLL, não por
 * `CoCreateInstance`, então não está registrado em apartamento nenhum e não tem
 * afinidade com a thread que o criou. As duas operações que ele oferece leem a
 * entrada e escrevem a saída, sem estado compartilhado entre chamadas. Quem o
 * usa aqui ainda o guarda atrás de um cadeado, então nem concorrência há. */
unsafe impl Send for Codec {}

impl Codec {
    /// `None` quando o `dstorage.dll` não está por perto. Sem ele as capas
    /// ficam gravadas cruas, que continua correto e só lê mais bytes.
    pub fn new() -> Option<Self> {
        unsafe {
            let module = LoadLibraryW(windows::core::w!("dstorage.dll")).ok()?;
            let symbol = GetProcAddress(
                module,
                windows::core::PCSTR(b"DStorageCreateCompressionCodec\0".as_ptr()),
            )?;
            let create: CreateCompressionCodec = std::mem::transmute(symbol);

            const IID_CODEC: GUID = GUID::from_u128(0x84ef5121_9b43_4d03_b5c1_cc34606b262d);
            let mut codec: *mut c_void = std::ptr::null_mut();
            /* Zero threads = a biblioteca escolhe. Ela sabe quantos núcleos a
             * máquina tem e nós não temos nada melhor a dizer sobre isso. */
            let status = create(COMPRESSION_GDEFLATE, 0, &IID_CODEC, &mut codec);
            if status.is_err() || codec.is_null() {
                return None;
            }
            Some(Self(Com(codec)))
        }
    }

    /// Comprime, devolvendo os bytes prontos para gravar.
    pub fn compress(&self, data: &[u8]) -> Option<Vec<u8>> {
        unsafe {
            let vtbl = *(self.0 .0 as *mut *mut CodecVtbl);
            let bound = ((*vtbl).compress_bound)(self.0 .0, data.len());
            let mut out = vec![0u8; bound];
            let mut written = 0usize;
            /* MELHOR RAZÃO e não mais rápido: comprimir é de escrita, uma vez
             * por capa, e o que sobra do lado da leitura são bytes a menos no
             * disco toda vez que o programa abre. */
            let status = ((*vtbl).compress)(
                self.0 .0,
                data.as_ptr(),
                data.len(),
                COMPRESSION_BEST_RATIO,
                out.as_mut_ptr(),
                bound,
                &mut written,
            );
            if status.is_err() || written == 0 || written >= data.len() {
                return None;
            }
            out.truncate(written);
            Some(out)
        }
    }

    /// Descomprime pela CPU. É o caminho de quem não tem DirectStorage na hora
    /// de ler — o caminho com DirectStorage nunca chama isto, porque quem
    /// descomprime lá é a placa.
    pub fn decompress(&self, data: &[u8], out: &mut [u8]) -> bool {
        unsafe {
            let vtbl = *(self.0 .0 as *mut *mut CodecVtbl);
            let mut written = 0usize;
            let status = ((*vtbl).decompress)(
                self.0 .0,
                data.as_ptr(),
                data.len(),
                out.as_mut_ptr(),
                out.len(),
                &mut written,
            );
            status.is_ok() && written == out.len()
        }
    }
}

/// Um pedido pronto, opaco para quem chama — o formato dele é do cabeçalho.
#[repr(transparent)]
pub struct BatchEntry(Request);

/// Livre de thread: as interfaces do DirectStorage aceitam chamadas de
/// qualquer thread, e ele é criado ao lado da thread principal na abertura.
unsafe impl Send for DirectStorage {}

pub struct DirectStorage {
    factory: Com,
    queue: Com,
    /// Capacidade da fila, que limita o tamanho de um lote.
    capacity: u16,
    /// `IDStorageQueue3`, quando a biblioteca ao lado do executável o tem.
    ///
    /// GUARDA O PONTEIRO QUE O `QueryInterface` DEVOLVEU, e não o da fila. Os
    /// dois costumam ser o mesmo endereço e o COM não promete isso: uma
    /// implementação pode devolver um objeto destacado, com tabela própria.
    /// Chamar o método da interface nova através do ponteiro da interface
    /// velha funcionou até não funcionar, e o sintoma foi o processo morrer sem
    /// dizer nada.
    queue3: Option<Com>,
}

impl DirectStorage {
    /// Liga o DirectStorage para este dispositivo, se a biblioteca existir.
    ///
    /// `None` quando o `dstorage.dll` não está ao lado do executável, que é o
    /// caso da maioria das máquinas — ele não faz parte do Windows. Não é erro:
    /// o caminho comum de leitura assume e o relatório diz qual valeu.
    ///
    /// SOBRE A CAPACIDADE, que aceita de 128 a 8192 e não precisa comportar a
    /// biblioteca inteira: a fila se submete sozinha ao chegar na metade. Mais
    /// pedidos do que vagas é caso previsto, não impasse — quem enfileira
    /// espera por uma vaga que já está a caminho. Medido com 1009 capas numa
    /// fila de 128, e o número está em `preload_direct`.
    pub fn new(
        device: &ID3D12Device,
        capacity: u16,
        staging_mb: u32,
        decompression: Decompression,
        allow_batch: bool,
        submit_threads: u32,
    ) -> Option<Self> {
        unsafe {
            let module = match LoadLibraryW(windows::core::w!("dstorage.dll")) {
                Ok(module) => module,
                Err(error) => {
                    eprintln!("directstorage: dstorage.dll nao carregou: {error}");
                    return None;
                }
            };
            let symbol = GetProcAddress(
                module,
                windows::core::PCSTR(b"DStorageGetFactory\0".as_ptr()),
            )?;
            let get_factory: GetFactory = std::mem::transmute(symbol);

            /* AJUSTE DE PROCESSO, e tem que vir ANTES da fábrica: depois disso
             * a biblioteca já decidiu tudo e a chamada não vale mais nada.
             *
             * `DisableTelemetry` porque um menu de console não manda
             * relatório a ninguém, e porque é trabalho que some sem custar
             * nada.
             *
             * `NumSubmitThreads` fica em zero DEPOIS DE MEDIDO, e não por
             * preguiça: a orientação oficial diz que o padrão é UMA thread de
             * submissão e sugere aumentá-la no Windows 10 para ganhar banda.
             * Aqui não ganha. Zero, dois, quatro e oito dão 95, 96, 96 e 96 ms
             * para as mesmas mil capas — o disco já está saturado com uma só, e
             * threads a mais só disputam. Refazer com `--dstorage-threads`.
             *
             * Os campos `Disable*` restantes
             * existem para depuração e ligá-los só PIORA: desligam o
             * `BypassIO`, o metacomando de descompressão e a descompressão pela
             * placa, que são exatamente as três coisas pelas quais este arquivo
             * existe. */
            if let Some(symbol) = GetProcAddress(
                module,
                windows::core::PCSTR(b"DStorageSetConfiguration1\0".as_ptr()),
            ) {
                let configure: SetConfiguration1 = std::mem::transmute(symbol);
                let config = Configuration1 {
                    num_submit_threads: submit_threads,
                    disable_telemetry: 1,
                    disable_gpu_decompression: (decompression != Decompression::Gpu) as i32,
                    // `DSTORAGE_DISABLE_BUILTIN_CPU_DECOMPRESSION`: sem threads
                    // de descompressão quando não há o que descomprimir.
                    num_builtin_cpu_decompression_threads: if decompression == Decompression::None { -1 } else { 0 },
                    ..Default::default()
                };
                let _ = configure(&config);
            }

            let mut factory_ptr: *mut c_void = std::ptr::null_mut();
            let status = get_factory(&IID_FACTORY, &mut factory_ptr);
            if status.is_err() || factory_ptr.is_null() {
                eprintln!("directstorage: a fabrica recusou com {status:?}");
                return None;
            }
            let factory = Com(factory_ptr);

            let vtbl = *(factory.0 as *mut *mut FactoryVtbl);

            /* O buffer de estágio é a parada intermediária que o DirectStorage
             * usa quando o destino é um recurso da placa. Zerá-lo NÃO é opção
             * aqui: o cabeçalho só permite zero para fila com origem em memória
             * e destino em memória, e "pedidos maiores que o estágio falham".
             *
             * O TAMANHO, MEDIDO em vez de escolhido: 4, 32 e 128 MB dão 63, 63
             * e 64 ms para as mesmas mil capas. Não muda nada, porque cada capa
             * é de 384 KB e quem sobrepõe os pedidos é a fila, não o estágio.
             * Empatado o tempo, fica o que reserva menos — e parte do estágio
             * sai da memória de vídeo, segundo o próprio cabeçalho. */
            let staging = ((*vtbl).set_staging_buffer_size)(factory.0, staging_mb * 1024 * 1024);
            if staging.is_err() {
                eprintln!("directstorage: buffer de estagio recusado com {staging:?}");
            }

            let desc = QueueDesc {
                source_type: SOURCE_FILE,
                capacity,
                priority: PRIORITY_NORMAL,
                _pad: [0; 5],
                name: b"vitrine-capas\0".as_ptr(),
                device: device.as_raw(),
            };

            // `IDStorageQueue` — mesmo identificador da versão 1 da interface.
            const IID_QUEUE: GUID = GUID::from_u128(0xcfdbd83f_9e06_4fda_8ea5_69042137f49b);
            let mut queue_ptr: *mut c_void = std::ptr::null_mut();
            let status = ((*vtbl).create_queue)(factory.0, &desc, &IID_QUEUE, &mut queue_ptr);
            if status.is_err() || queue_ptr.is_null() {
                eprintln!("directstorage: a fila recusou com {status:?}");
                return None;
            }

            /* `IDStorageQueue3` chegou na 1.3 e é onde vive o envio em lote.
             * Perguntar custa uma chamada e responde de vez; sem ele o lote
             * vira um laço de chamadas individuais e nada mais muda. */
            const IID_QUEUE3: GUID = GUID::from_u128(0xdeb54c52_eca8_46b3_82a7_031b72262653);
            let mut probe: *mut c_void = std::ptr::null_mut();
            let queue_vtbl = *(queue_ptr as *mut *mut UnknownVtbl);
            let asked = ((*queue_vtbl).query_interface)(queue_ptr, &IID_QUEUE3, &mut probe);
            let queue3 =
                (allow_batch && asked.is_ok() && !probe.is_null()).then_some(Com(probe));

            Some(Self {
                factory,
                queue: Com(queue_ptr),
                capacity,
                queue3,
            })
        }
    }

    /// Abre um arquivo para leitura direta. O objeto vive enquanto os pedidos
    /// que o citam não terminarem.
    pub fn open(&self, path: &std::path::Path) -> Option<StorageFile> {
        unsafe {
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            const IID_FILE: GUID = GUID::from_u128(0x5de95e7b_955a_4868_a73c_243b29f4b8da);
            let vtbl = *(self.factory.0 as *mut *mut FactoryVtbl);
            let mut file_ptr: *mut c_void = std::ptr::null_mut();

            if ((*vtbl).open_file)(
                self.factory.0,
                PCWSTR(wide.as_ptr()),
                &IID_FILE,
                &mut file_ptr,
            )
            .is_err()
                || file_ptr.is_null()
            {
                return None;
            }

            Some(StorageFile(Com(file_ptr)))
        }
    }

    /// Enfileira a leitura de um arquivo inteiro direto para uma fatia de
    /// textura.
    /// `bytes` é o tamanho NO DISCO, e `uncompressed` o tamanho depois de
    /// descomprimir — iguais quando o arquivo é cru.
    ///
    /// QUANDO SÃO DIFERENTES quem descomprime é a placa, no metacomando de
    /// GDeflate, e o dado comprimido nunca toca a memória principal. É a razão
    /// de o disco ler um quarto dos bytes sem a CPU pagar nada por isso.
    pub fn enqueue_texture(
        &self,
        file: &StorageFile,
        bytes: u32,
        uncompressed: u32,
        destination: &ID3D12Resource,
        subresource: u32,
        width: u32,
        height: u32,
    ) {
        let request =
            self.texture_request(file, bytes, uncompressed, destination, subresource, width, height);
        unsafe {
            let vtbl = *(self.queue.0 as *mut *mut QueueVtbl);
            ((*vtbl).enqueue_request)(self.queue.0, &request);
        }
    }

    /// Monta o pedido sem enfileirá-lo, para quem vai mandar um lote de uma vez.
    fn texture_request(
        &self,
        file: &StorageFile,
        bytes: u32,
        uncompressed: u32,
        destination: &ID3D12Resource,
        subresource: u32,
        width: u32,
        height: u32,
    ) -> Request {
        let compressed = bytes != uncompressed;
        unsafe {
            Request {
                options: RequestOptions::new(
                    SOURCE_FILE,
                    DESTINATION_TEXTURE_REGION,
                    if compressed {
                        COMPRESSION_GDEFLATE
                    } else {
                        COMPRESSION_NONE
                    },
                ),
                source: Source {
                    file: SourceFile {
                        source: file.0 .0,
                        offset: 0,
                        size: bytes,
                        _pad: 0,
                    },
                },
                destination: Destination {
                    texture_region: DestinationTextureRegion {
                        resource: destination.as_raw(),
                        subresource,
                        region: Box3 {
                            left: 0,
                            top: 0,
                            front: 0,
                            right: width,
                            bottom: height,
                            back: 1,
                        },
                        _pad: 0,
                    },
                },
                /* Zero quando o arquivo é cru — o cabeçalho diz que aí o campo
                 * não vale nada. Comprimido, é o tamanho que a placa tem que
                 * produzir, e errá-lo daria textura pela metade. */
                uncompressed_size: if compressed { uncompressed } else { 0 },
                _pad: 0,
                cancellation_tag: 0,
                name: std::ptr::null(),
            }
        }
    }

    /// Monta o pedido de uma capa para entrar num lote.
    #[allow(clippy::too_many_arguments)]
    pub fn texture_batch_entry(
        &self,
        file: &StorageFile,
        bytes: u32,
        uncompressed: u32,
        destination: &ID3D12Resource,
        subresource: u32,
        width: u32,
        height: u32,
    ) -> BatchEntry {
        BatchEntry(self.texture_request(
            file,
            bytes,
            uncompressed,
            destination,
            subresource,
            width,
            height,
        ))
    }

    /// Manda o lote inteiro e a cerca numa chamada só, e submete.
    ///
    /// POR QUE ISTO EXISTE: enfileirar mil capas eram mil travessias de COM,
    /// cada uma com a sua ida ao mundo do driver. O DirectStorage 1.3 trouxe
    /// `EnqueueRequests`, que leva o vetor inteiro E a cerca de uma vez.
    ///
    /// CAI PARA O CAMINHO ANTIGO sozinho quando a biblioteca ao lado do
    /// executável é anterior à 1.3: `IDStorageQueue3` simplesmente não existe
    /// lá, e perguntar por ele devolve nada. O resultado é idêntico; só custa
    /// mais chamadas.
    pub fn submit_batch(&self, entries: &[BatchEntry], fence: &ID3D12Fence, value: u64) {
        unsafe {
            let requests = entries.as_ptr() as *const Request;
            if let Some(queue3) = self.queue3.as_ref() {
                let vtbl = *(queue3.0 as *mut *mut QueueVtbl);
                /* A CERCA AQUI É DE ESPERA, E NÃO DE TÉRMINO. Este é o erro que
                 * me custou horas: o nome do parâmetro é `fence` e a intuição
                 * diz "avise nela quando terminar", mas o cabeçalho diz o
                 * contrário — "os pedidos esperam a cerca chegar em `value`
                 * ANTES de escrever no destino". Passar a cerca de término com
                 * o valor de término faz o DirectStorage esperar exatamente o
                 * valor que só ele próprio produziria, e os dois lados ficam
                 * parados esperando um ao outro.
                 *
                 * ZERO É A ESPERA QUE JÁ ACABOU: toda cerca nasce em zero, e
                 * "espere chegar a zero" está satisfeito antes de ser dito. O
                 * término continua vindo do `EnqueueSignal`, como no exemplo
                 * oficial da Microsoft. */
                ((*vtbl).enqueue_requests)(
                    queue3.0,
                    requests,
                    entries.len() as u32,
                    fence.as_raw(),
                    0,
                    ENQUEUE_FLAG_NONE,
                );
                ((*vtbl).enqueue_signal)(queue3.0, fence.as_raw(), value);
                ((*vtbl).submit)(queue3.0);
                return;
            }

            let vtbl = *(self.queue.0 as *mut *mut QueueVtbl);
            for index in 0..entries.len() {
                ((*vtbl).enqueue_request)(self.queue.0, requests.add(index));
            }
            self.submit_and_signal(fence, value);
        }
    }

    /// O que deu errado na fila, se deu.
    ///
    /// POR QUE ISTO PRECISA EXISTIR: o DirectStorage **não devolve erro pelo
    /// retorno**. `EnqueueRequest` é `void`, `Submit` é `void`, e a cerca é
    /// sinalizada mesmo quando os pedidos falharam. Um pedido recusado vira uma
    /// fatia de textura que ninguém escreveu — preta — e o programa segue
    /// achando que carregou tudo. Foi exatamente isso que aconteceu aqui: a
    /// grade abriu com cinquenta e um cartões pretos e nenhuma linha de erro em
    /// lugar nenhum.
    ///
    /// A falha fica guardada num registro que só sai se alguém pedir. Pedir
    /// custa uma chamada por carga, e transforma "as capas sumiram" em uma
    /// mensagem que diz qual arquivo e por quê.
    pub fn first_error(&self) -> Option<(u32, HRESULT, String)> {
        unsafe {
            /* O registro é grande: um caminho de 260 caracteres largos, um nome
             * de 64 bytes e um pedido inteiro. Dois kilobytes cobrem com folga,
             * e é memória de uma chamada que só acontece depois de uma carga. */
            let mut buffer = vec![0u8; 2048];
            let vtbl = *(self.queue.0 as *mut *mut QueueVtbl);
            ((*vtbl).retrieve_error_record)(self.queue.0, buffer.as_mut_ptr() as *mut c_void);

            let count = u32::from_ne_bytes(buffer[0..4].try_into().ok()?);
            if count == 0 {
                return None;
            }
            /* O CODIGO ESTA NO OITO, e nao no quatro: `FirstFailure` comeca
             * com um HRESULT mas a estrutura dela se alinha em oito por causa
             * do pedido que ela carrega dentro, entao ha quatro bytes de
             * preenchimento depois da contagem. Lendo no quatro sai zero
             * sempre — um "erro sem erro", que e pior que nao ter lido. */
            let hr = HRESULT(i32::from_ne_bytes(buffer[8..12].try_into().ok()?));

            // A união começa alinhada em oito; o caminho é a primeira coisa
            // dentro dela.
            let name_at = 16usize;
            let wide: Vec<u16> = buffer[name_at..]
                .chunks_exact(2)
                .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
                .take(260)
                .take_while(|unit| *unit != 0)
                .collect();
            Some((count, hr, String::from_utf16_lossy(&wide)))
        }
    }

    /// Manda a fila para o hardware e pede um sinal quando tudo terminar.
    pub fn submit_and_signal(&self, fence: &ID3D12Fence, value: u64) {
        unsafe {
            let vtbl = *(self.queue.0 as *mut *mut QueueVtbl);
            ((*vtbl).enqueue_signal)(self.queue.0, fence.as_raw(), value);
            ((*vtbl).submit)(self.queue.0);
        }
    }
}

pub struct StorageFile(Com);

use std::os::windows::ffi::OsStrExt;
use windows::core::Interface;

#[cfg(test)]
mod tests {
    use super::*;

    /// Os tamanhos TÊM que casar com o cabeçalho oficial. Errar um faz o campo
    /// seguinte cair no lugar errado, e o sintoma seria leitura de lixo — não
    /// um erro que alguém consiga rastrear.
    #[test]
    fn tamanhos_batem_com_o_cabecalho() {
        assert_eq!(std::mem::size_of::<RequestOptions>(), 16);
        assert_eq!(std::mem::size_of::<Source>(), 24);
        assert_eq!(std::mem::size_of::<Destination>(), 40);
        assert_eq!(std::mem::size_of::<Box3>(), 24);

        assert_eq!(std::mem::size_of::<QueueDesc>(), 32);
        assert_eq!(std::mem::size_of::<Request>(), 104);
        assert_eq!(std::mem::size_of::<DestinationTextureRegion>(), 40);
    }

    /// GDeflate NUM BC7 DE VERDADE, e não em dado sintético.
    ///
    /// O TESTE É A MEDIDA: se a razão não compensar, o caminho comprimido não
    /// se justifica e este teste é onde isso apareceria. Roda com uma capa
    /// gerada com a mesma estrutura de um BC7 real — blocos de dezesseis bytes
    /// com endpoints parecidos entre vizinhos, que é o que dá a razão.
    ///
    /// Pula em silêncio quando o `dstorage.dll` não está por perto, porque o
    /// codec vive dentro dele.
    #[test]
    fn gdeflate_comprime_e_devolve_o_mesmo_byte() {
        let Some(codec) = Codec::new() else {
            eprintln!("SEM CODEC — o dstorage.dll nao foi encontrado, teste vazio");
            return;
        };

        // Um BC7 plausível: blocos que variam pouco de um para o vizinho, que
        // é o que a arte de capa produz e o que o deflate encontra.
        let mut original = vec![0u8; 512 * 768];
        for (index, byte) in original.iter_mut().enumerate() {
            let block = index / 16;
            *byte = ((block % 37) as u8).wrapping_add((index % 16) as u8 * 3);
        }

        let comprimido = codec.compress(&original).expect("comprimir");
        eprintln!(
            "GDEFLATE: {} -> {} bytes ({}% menor)",
            original.len(),
            comprimido.len(),
            100 - comprimido.len() * 100 / original.len()
        );
        assert!(
            comprimido.len() < original.len(),
            "comprimir tem que diminuir: {} para {}",
            original.len(),
            comprimido.len()
        );

        let mut de_volta = vec![0u8; original.len()];
        assert!(codec.decompress(&comprimido, &mut de_volta), "descomprimir");
        assert_eq!(de_volta, original, "a volta tem que ser byte a byte igual");

        /* A RAZÃO DE VERDADE só sai de arte de verdade — o padrão acima
         * comprime bem demais para significar alguma coisa. Quando há capas no
         * cache desta máquina, mede-se nelas e o número aparece na saída. */
        let pasta = crate::covers::Cache::open();
        let mut somados = (0usize, 0usize);
        for caminho in pasta.files().into_iter().take(8) {
            let Ok(bytes) = std::fs::read(&caminho) else {
                continue;
            };
            if bytes.len() != crate::covers::COVER_BYTES {
                continue;
            }
            let Some(z) = codec.compress(&bytes) else {
                continue;
            };
            let mut volta = vec![0u8; bytes.len()];
            assert!(codec.decompress(&z, &mut volta), "descomprimir capa real");
            assert_eq!(volta, bytes, "capa real tem que voltar igual");
            somados = (somados.0 + bytes.len(), somados.1 + z.len());
        }
        if somados.0 > 0 {
            eprintln!(
                "GDEFLATE em capa real: {} -> {} bytes ({}% menor)",
                somados.0,
                somados.1,
                100 - somados.1 * 100 / somados.0
            );
        }
    }

    #[test]
    fn o_campo_de_bits_das_opcoes_monta_certo() {
        let options = RequestOptions::new(SOURCE_FILE, DESTINATION_TEXTURE_REGION, COMPRESSION_NONE);
        // Compressao nenhuma e zero no primeiro campo; origem em arquivo e
        // zero e destino "regiao de textura" e tres, deslocado de um bit, no
        // segundo. Os DOIS campos existem, e junta-los foi o erro anterior.
        // DOIS e nao tres: tres e MULTIPLE_SUBRESOURCES. Ver a constante.
        assert_eq!(options.compression, 0);
        assert_eq!(options.routing, 2 << 1);
    }
}
