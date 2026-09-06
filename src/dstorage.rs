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
//! | frio             | 263 ms        |  96 ms        |
//! | quente           |  96 ms        |  63 ms        |
//!
//! Ganha nos dois estados. Frio é o caso que importa — a primeira abertura
//! depois de ligar a máquina — e lá o corte é de 167 ms, quase três vezes.
//! Quente ele ainda ganha 33 ms, e ganhar quente é o resultado que eu não
//! esperava: uma leitura quente já é uma cópia da RAM, e o `BypassIO` recusa de
//! propósito o cache que a estava dando de graça. Ele devolve pelo outro lado,
//! que é a cópia da CPU deixando de existir.
//!
//! O NÚMERO SUPEROU A EXPECTATIVA ACIMA, e não por causa do DirectStorage em
//! si: por causa da CAPACIDADE DA FILA, que eu tinha escolhido em 2048 sem
//! medir. Com 128 — o mínimo que a API aceita — as mesmas mil capas levam 63 ms
//! em vez de 92. A fila se submete sozinha ao chegar na metade, então uma fila
//! curta põe o disco para trabalhar depois de 64 pedidos em vez de 1024, e o
//! resto do enfileiramento acontece com o disco já ocupado. Doze amostras de
//! cada, em ordem rotativa, com dispersão de dois milissegundos.
//!
//! COMO REPRODUZIR: `for i in $(seq -w 1 1000); do cp <uma>.bc7 bench$i.bc7;
//! done` na pasta de capas, e alternar `--frames 5` com `--no-dstorage
//! --frames 5`. Alternar é o que garante o frio; rodar seguidas da mesma via
//! mede o quente. `--dstorage-capacity` e `--dstorage-staging` refazem os dois
//! varrimentos.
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
const DESTINATION_TEXTURE_REGION: u64 = 3;
/// Sem compressão: os blocos já estão em BC7, que a placa descomprime no
/// hardware de amostragem. Pedir descompressão aqui seria descomprimir o que
/// não está comprimido.
const COMPRESSION_NONE: u8 = 0;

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

#[repr(C)]
struct QueueVtbl {
    base: UnknownVtbl,
    enqueue_request: unsafe extern "system" fn(*mut c_void, *const Request),
    enqueue_status: unsafe extern "system" fn(*mut c_void, *mut c_void, u32),
    enqueue_signal: unsafe extern "system" fn(*mut c_void, *mut c_void, u64),
    submit: unsafe extern "system" fn(*mut c_void),
}

type GetFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;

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

pub struct DirectStorage {
    factory: Com,
    queue: Com,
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
    pub fn new(device: &ID3D12Device, capacity: u16, staging_mb: u32) -> Option<Self> {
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

            Some(Self {
                factory,
                queue: Com(queue_ptr),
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
    pub fn enqueue_texture(
        &self,
        file: &StorageFile,
        bytes: u32,
        destination: &ID3D12Resource,
        subresource: u32,
        width: u32,
        height: u32,
    ) {
        unsafe {
            let request = Request {
                options: RequestOptions::new(
                    SOURCE_FILE,
                    DESTINATION_TEXTURE_REGION,
                    COMPRESSION_NONE,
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
                // Zero porque o dado não está comprimido: os blocos já saem em
                // BC7 do disco, e o campo só vale para descompressão.
                uncompressed_size: 0,
                _pad: 0,
                cancellation_tag: 0,
                name: std::ptr::null(),
            };

            let vtbl = *(self.queue.0 as *mut *mut QueueVtbl);
            ((*vtbl).enqueue_request)(self.queue.0, &request);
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

    #[test]
    fn o_campo_de_bits_das_opcoes_monta_certo() {
        let options = RequestOptions::new(SOURCE_FILE, DESTINATION_TEXTURE_REGION, COMPRESSION_NONE);
        // Compressao nenhuma e zero no primeiro campo; origem em arquivo e
        // zero e destino "regiao de textura" e tres, deslocado de um bit, no
        // segundo. Os DOIS campos existem, e junta-los foi o erro anterior.
        assert_eq!(options.compression, 0);
        assert_eq!(options.routing, 3 << 1);
    }
}
