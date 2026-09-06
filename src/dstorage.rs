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
//! ONDE ISTO ESTÁ HOJE, sem enfeite: a biblioteca carrega, a fábrica é criada e
//! o buffer de estágio é aceito. `CreateQueue` recusa com `0x89240003`, e eu não
//! sei qual campo ela não gostou. Já foram descartados: capacidade (testadas de
//! 128 a 8192), nome da fila (nulo e não nulo) e a largura da prioridade (que
//! É de 16 bits, e corrigi-la mudou o tamanho da estrutura de 32 para 24 bytes
//! sem mudar a recusa).
//!
//! O QUE FALTA PARA FECHAR: o cabeçalho oficial. Esta cópia do `dstorage.dll`
//! veio de um jogo instalado, e sem o `dstorage.h` que a acompanha as constantes
//! e os deslocamentos são reconstruídos de memória — que é exatamente o tipo de
//! trabalho onde um erro não aparece como erro. Continuar chutando campo seria
//! pior que parar aqui.
//!
//! Enquanto isso o caminho comum assume, entrega o mesmo resultado, e a única
//! diferença é os 69 ms de leitura que o `BypassIO` encurtaria.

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
const PRIORITY_NORMAL: i16 = 0;

/// De onde vem: arquivo aberto pelo próprio DirectStorage.
const SOURCE_FILE: u32 = 0;
/// Para onde vai: uma região de textura, com a placa resolvendo o formato.
const DESTINATION_TEXTURE_REGION: u32 = 3;
/// Sem compressão: os blocos já estão em BC7, que a placa descomprime no
/// hardware de amostragem. Pedir descompressão aqui seria descomprimir o que
/// não está comprimido.
const COMPRESSION_NONE: u32 = 0;

/* ------------------------------------------------------------------ */
/* Estruturas — a ordem e o tamanho vêm do cabeçalho                  */
/* ------------------------------------------------------------------ */

/* ATENCAO AO TAMANHO DA PRIORIDADE: `DSTORAGE_PRIORITY` e um inteiro de 16
 * bits, nao de 32. Declara-la com 32 empurra o nome e o dispositivo oito bytes
 * para a frente, e a fila e criada lendo lixo nos dois — o sintoma foi uma
 * recusa com codigo generico que nao aponta o campo. A estrutura tem 24 bytes,
 * e o teste no fim do arquivo garante isso. */
#[repr(C)]
struct QueueDesc {
    source_type: u32,
    capacity: u16,
    priority: i16,
    name: *const u8,
    device: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RequestOptions {
    /// Campo de bits: compressão nos 8 primeiros, origem no bit 8, destino nos
    /// bits 9 a 11, o resto reservado.
    bitfield: u64,
    reserved: [u64; 1],
}

impl RequestOptions {
    fn new(source: u32, destination: u32, compression: u32) -> Self {
        Self {
            bitfield: (compression as u64 & 0x7f)
                | ((source as u64 & 0x1) << 7)
                | ((destination as u64 & 0x7f) << 8),
            reserved: [0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SourceFile {
    source: *mut c_void,
    offset: u64,
    size: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DestinationTextureRegion {
    resource: *mut c_void,
    subresource: u32,
    _pad: u32,
    region: Box3,
}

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

/* A união de origem e a de destino são maiores que os membros que usamos; o
 * tamanho tem que ser o do maior membro do cabeçalho, senão o campo seguinte
 * cai no lugar errado. Reservar bytes crus é o jeito de acertar sem declarar
 * membros que nunca serão usados. */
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
    raw: [u8; 48],
}

#[repr(C)]
struct Request {
    options: RequestOptions,
    source: Source,
    destination: Destination,
    uncompressed_size: u32,
    _pad: u32,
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
    pub fn new(device: &ID3D12Device, capacity: u16) -> Option<Self> {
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

            /* O buffer de estágio é o que o DirectStorage usa quando precisa de
             * uma parada intermediária. Para dado já comprimido em BC7 indo
             * para textura, ele não precisa — mas dimensioná-lo pequeno demais
             * faz a fila serializar. Trinta e dois megabytes é o padrão da
             * biblioteca e cobre lotes grandes sem reservar à toa. */
            let staging = ((*vtbl).set_staging_buffer_size)(factory.0, 32 * 1024 * 1024);
            if staging.is_err() {
                eprintln!("directstorage: buffer de estagio recusado com {staging:?}");
            }

            let desc = QueueDesc {
                source_type: SOURCE_FILE,
                capacity,
                priority: PRIORITY_NORMAL,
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
                        _pad: 0,
                        region: Box3 {
                            left: 0,
                            top: 0,
                            front: 0,
                            right: width,
                            bottom: height,
                            back: 1,
                        },
                    },
                },
                uncompressed_size: bytes,
                _pad: 0,
                name: b"vitrine-capas                name: std::ptr::null(),".as_ptr(),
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
        assert_eq!(std::mem::size_of::<Destination>(), 48);
        assert_eq!(std::mem::size_of::<Box3>(), 24);
        // 24 e nao 32: a prioridade e de 16 bits. Ver a nota na estrutura.
        assert_eq!(std::mem::size_of::<QueueDesc>(), 24);
    }

    #[test]
    fn o_campo_de_bits_das_opcoes_monta_certo() {
        let options = RequestOptions::new(SOURCE_FILE, DESTINATION_TEXTURE_REGION, COMPRESSION_NONE);
        // Origem em arquivo é zero, compressão nenhuma é zero, e o destino
        // "região de textura" é três, deslocado de oito bits.
        assert_eq!(options.bitfield, 3 << 8);
    }
}
