//! NVIDIA Reflex, falado direto com o driver.
//!
//! POR QUE ISTO EXISTE: mesmo com a fila de apresentação limitada a um quadro,
//! a CPU ainda pode terminar o trabalho dela muito antes de a placa começar o
//! dele. Quando isso acontece, o que a pessoa vê foi decidido com informação
//! velha: a entrada foi lida no início de um quadro que só vira luz dois ciclos
//! depois. O Reflex resolve por cima, atrasando de propósito o INÍCIO do quadro
//! para que ele comece o mais tarde possível e ainda chegue a tempo. A entrada
//! passa a ser lida com o mundo mais atual que existe.
//!
//! POR QUE NÃO O SDK: o `nvapi64.dll` já está no sistema, instalado junto com o
//! driver. O SDK da NVIDIA é um cabeçalho e uma biblioteca de importação em
//! cima da mesma DLL. Carregá-la em tempo de execução evita uma dependência
//! baixada, evita quebrar em máquina AMD, e é o mesmo caminho que a biblioteca
//! oficial percorre por dentro.
//!
//! COMO A DLL É CHAMADA: a NvAPI não exporta as funções pelo nome. Ela exporta
//! um único símbolo, `nvapi_QueryInterface`, que recebe um número e devolve o
//! ponteiro da função correspondente. Os números são fixos há mais de uma
//! década e são os mesmos que o SDK usa.
//!
//! O BRINDE, QUE AQUI VALE MAIS QUE O GANHO: com as marcações posicionadas, o
//! driver devolve a linha do tempo completa de cada quadro — do instante em que
//! a entrada foi lida ao instante em que a placa terminou de desenhar. É a
//! latência ponta a ponta medida pelo próprio silício, e não estimada de fora.

#![allow(dead_code)]

use std::ffi::c_void;

use windows::core::{Interface, PCSTR};
use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// Identificadores das funções na tabela da NvAPI. Fixos, e os mesmos do SDK.
const ID_INITIALIZE: u32 = 0x0150E828;
const ID_SET_SLEEP_MODE: u32 = 0xAC1CA9E0;
const ID_SLEEP: u32 = 0x852CD1D2;
const ID_SET_LATENCY_MARKER: u32 = 0xD9984C05;
const ID_GET_LATENCY: u32 = 0x1A587F9C;

/// Onde estamos no quadro. O driver usa estas marcas para saber quanto pode
/// atrasar o início do próximo sem perder a vez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Marker {
    SimulationStart = 0,
    SimulationEnd = 1,
    RenderSubmitStart = 2,
    RenderSubmitEnd = 3,
    PresentStart = 4,
    PresentEnd = 5,
    InputSample = 6,
}

/* As estruturas abaixo têm que casar byte a byte com as do driver. O campo de
 * versão é o tamanho da estrutura somado ao número da versão deslocado — é
 * assim que a NvAPI distingue gerações sem quebrar quem foi compilado antes.
 * Calcular a partir de `size_of` em vez de escrever o número à mão é o que
 * garante que uma mudança de campo não passe despercebida. */

fn version_of<T>(version: u32) -> u32 {
    std::mem::size_of::<T>() as u32 | (version << 16)
}

/* ATENÇÃO AO TIPO DOS BOOLEANOS: na NvAPI, `NvBool` é `NvU8` — um byte, não
 * quatro. Declará-los como inteiros de 32 bits dá uma estrutura de 56 bytes
 * onde o driver espera 44, e a chamada volta com -9, "versão de estrutura
 * incompatível". Foi exatamente o que aconteceu aqui, e o sintoma é cruel: o
 * Reflex simplesmente não liga, sem nada quebrar. */
#[repr(C)]
struct SetSleepModeParams {
    version: u32,
    low_latency_mode: u8,
    low_latency_boost: u8,
    minimum_interval_us: u32,
    use_markers_to_optimize: u8,
    /// Considerar toda sobreposição de submissão, dentro e entre quadros.
    use_min_queue_time: u8,
    reserved: [u8; 30],
}

#[repr(C)]
struct LatencyMarkerParams {
    version: u32,
    frame_id: u64,
    marker_type: u32,
    reserved0: u64,
    reserved: [u8; 56],
}

/// A linha do tempo de um quadro, em ciclos do contador de alta resolução.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameReport {
    pub frame_id: u64,
    pub input_sample_time: u64,
    pub sim_start_time: u64,
    pub sim_end_time: u64,
    pub render_submit_start_time: u64,
    pub render_submit_end_time: u64,
    pub present_start_time: u64,
    pub present_end_time: u64,
    pub driver_start_time: u64,
    pub driver_end_time: u64,
    pub os_render_queue_start_time: u64,
    pub os_render_queue_end_time: u64,
    pub gpu_render_start_time: u64,
    pub gpu_render_end_time: u64,
    pub gpu_active_render_time_us: u32,
    pub gpu_frame_time_us: u32,
    /* Os três abaixo não são usados aqui, mas existem no cabeçalho oficial e
     * ficam declarados de propósito: omiti-los deixaria o resto como bytes
     * reservados, e a próxima pessoa a mexer não teria como saber que o driver
     * escreve algo ali. O tamanho total é o mesmo dos dois jeitos. */
    pub camera_constructed_time: u64,
    pub cross_adapter_copy_time_us: u32,
    pub ai_frame_time_us: u32,
    reserved: [u8; 104],
}

#[repr(C)]
struct LatencyResultParams {
    version: u32,
    frame_report: [FrameReport; 64],
    reserved: [u8; 32],
}

/* Todas estas estruturas sao dados puros que o driver preenche; zerar e a
 * inicializacao correta e a unica que nao exige escrever 64 campos a mao.
 * `Default` derivado nao serve porque array acima de 32 elementos nao o
 * implementa. */
macro_rules! zeroed_default {
    ($($type:ty),+) => {
        $(impl Default for $type {
            fn default() -> Self {
                // SAFETY: todos os campos sao inteiros ou arrays de bytes, e
                // zero e valor valido para cada um deles.
                unsafe { std::mem::zeroed() }
            }
        })+
    };
}

zeroed_default!(
    SetSleepModeParams,
    LatencyMarkerParams,
    FrameReport,
    LatencyResultParams
);

type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type Initialize = unsafe extern "C" fn() -> i32;
type SetSleepMode = unsafe extern "C" fn(*mut c_void, *mut SetSleepModeParams) -> i32;
type Sleep = unsafe extern "C" fn(*mut c_void) -> i32;
type SetLatencyMarker = unsafe extern "C" fn(*mut c_void, *mut LatencyMarkerParams) -> i32;
type GetLatency = unsafe extern "C" fn(*mut c_void, *mut LatencyResultParams) -> i32;

pub struct Reflex {
    device: *mut c_void,
    set_sleep_mode: SetSleepMode,
    sleep: Sleep,
    set_latency_marker: SetLatencyMarker,
    get_latency: GetLatency,
    frame_id: u64,
    rejected: std::sync::atomic::AtomicU64,
}

impl Reflex {
    /// Liga o Reflex para este dispositivo. `None` quando a máquina não tem
    /// placa NVIDIA, quando o driver é antigo demais, ou quando qualquer passo
    /// da inicialização falha — e nenhum desses casos é erro do programa.
    pub fn new(device: &ID3D12Device) -> Option<Self> {
        match Self::try_new(device) {
            Ok(reflex) => Some(reflex),
            Err(step) => {
                // Dizer QUAL passo falhou importa: "indisponível" sozinho não
                // separa máquina sem NVIDIA de estrutura com tamanho errado, e
                // as duas causas pedem coisas opostas.
                eprintln!("reflex indisponivel: {step}");
                None
            }
        }
    }

    fn try_new(device: &ID3D12Device) -> Result<Self, &'static str> {
        unsafe {
            let module = LoadLibraryW(windows::core::w!("nvapi64.dll"))
                .map_err(|_| "nvapi64.dll nao carregou")?;
            let symbol = GetProcAddress(module, PCSTR(b"nvapi_QueryInterface\0".as_ptr()))
                .ok_or("nvapi_QueryInterface ausente")?;
            let query: QueryInterface = std::mem::transmute(symbol);

            let initialize: Initialize = std::mem::transmute(
                nonnull(query(ID_INITIALIZE)).ok_or("NvAPI_Initialize nao existe na tabela")?,
            );
            let status = initialize();
            if status != 0 {
                eprintln!("  NvAPI_Initialize devolveu {status}");
                return Err("NvAPI_Initialize falhou");
            }

            let mut reflex = Self {
                // O driver recebe o dispositivo como ponteiro cru de interface;
                // ele não toma posse, só usa como chave.
                device: device.as_raw(),
                set_sleep_mode: std::mem::transmute(
                    nonnull(query(ID_SET_SLEEP_MODE)).ok_or("SetSleepMode nao existe")?,
                ),
                sleep: std::mem::transmute(nonnull(query(ID_SLEEP)).ok_or("Sleep nao existe")?),
                set_latency_marker: std::mem::transmute(
                    nonnull(query(ID_SET_LATENCY_MARKER)).ok_or("SetLatencyMarker nao existe")?,
                ),
                get_latency: std::mem::transmute(
                    nonnull(query(ID_GET_LATENCY)).ok_or("GetLatency nao existe")?,
                ),
                frame_id: 0,
                rejected: std::sync::atomic::AtomicU64::new(0),
            };

            reflex.configure()?;
            Ok(reflex)
        }
    }

    /// Modo de baixa latência ligado, sem limite de taxa.
    ///
    /// O reforço fica DESLIGADO de propósito: ele impede a placa de baixar a
    /// frequência em cenas leves, o que ajuda um jogo pesado e aqui só gastaria
    /// energia — esta tela não chega perto de ocupar a placa.
    ///
    /// O intervalo mínimo em zero também é escolha: limitar a taxa aqui seria
    /// jogar fora a razão de existir de um painel de 359 Hz.
    fn configure(&mut self) -> Result<(), &'static str> {
        let mut params = SetSleepModeParams {
            version: version_of::<SetSleepModeParams>(1),
            low_latency_mode: 1,
            low_latency_boost: 0,
            minimum_interval_us: 0,
            use_markers_to_optimize: 1,
            use_min_queue_time: 0,
            reserved: [0; 30],
        };

        let status = unsafe { (self.set_sleep_mode)(self.device, &mut params) };
        if status != 0 {
            // -170 é "versão de estrutura incompatível" e significa que o
            // tamanho calculado não é o que este driver espera.
            eprintln!("  NvAPI_D3D_SetSleepMode devolveu {status}");
            return Err("SetSleepMode recusou");
        }
        Ok(())
    }

    /// Começa o quadro. Esta chamada É o atraso proposital: ela devolve no
    /// instante em que começar o trabalho ainda dá tempo de terminar.
    ///
    /// Vem antes de ler a entrada, e essa ordem é o ponto inteiro: quanto mais
    /// tarde a leitura acontece, mais nova é a informação que vira pixel.
    ///
    /// A marca de início NÃO é feita aqui, de propósito. Entre este ponto e o
    /// trabalho de verdade ainda há a espera do objeto da cadeia de troca, e
    /// incluí-la no intervalo medido faria a espera parecer custo nosso. Foi o
    /// que aconteceu na primeira medição: 0,260 ms de "nosso trabalho" contra
    /// 0,112 ms medidos do lado da CPU, e a diferença inteira era espera.
    pub fn begin_frame(&mut self) {
        self.frame_id = self.frame_id.wrapping_add(1);
        unsafe {
            (self.sleep)(self.device);
        }
    }

    /// Quantas marcações o driver recusou.
    ///
    /// Existe porque uma marcação recusada não quebra nada: o relatório
    /// continua vindo, só que com os intervalos atribuídos aos pontos que o
    /// driver escolheu, e não aos nossos. Sem este contador, a tabela de
    /// latência pareceria certa estando errada.
    pub fn rejected_markers(&self) -> u64 {
        self.rejected.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn mark(&self, marker: Marker) {
        let mut params = LatencyMarkerParams {
            version: version_of::<LatencyMarkerParams>(1),
            frame_id: self.frame_id,
            marker_type: marker as u32,
            reserved0: 0,
            reserved: [0; 56],
        };
        let status = unsafe { (self.set_latency_marker)(self.device, &mut params) };
        if status != 0 {
            self.rejected.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// A linha do tempo dos últimos quadros, direto do driver.
    ///
    /// O relatório vem em ciclos do contador de alta resolução, os mesmos que a
    /// thread de entrada usa. Isso permite somar as duas medições sem converter
    /// nada: o instante em que o controle falou e o instante em que a placa
    /// terminou vivem na mesma régua.
    pub fn latency(&self) -> Option<Vec<FrameReport>> {
        let mut params = LatencyResultParams {
            version: version_of::<LatencyResultParams>(1),
            ..Default::default()
        };

        unsafe {
            if (self.get_latency)(self.device, &mut params) != 0 {
                return None;
            }
        }

        // Entradas zeradas são posições do anel que ainda não foram usadas.
        Some(
            params
                .frame_report
                .iter()
                .copied()
                .filter(|report| report.gpu_render_end_time > 0 && report.sim_start_time > 0)
                .collect(),
        )
    }
}

fn nonnull(pointer: *mut c_void) -> Option<*mut c_void> {
    (!pointer.is_null()).then_some(pointer)
}

// O ponteiro do dispositivo é só uma chave para o driver, e o dispositivo vive
// mais que esta estrutura. Nada aqui é compartilhado entre threads.
unsafe impl Send for Reflex {}

#[cfg(test)]
mod tests {
    use super::*;

    /// As estruturas TÊM que ter o tamanho que o driver espera. Errar um campo
    /// faz a NvAPI recusar com "versão incompatível", e o sintoma seria o
    /// Reflex silenciosamente não ligar — o pior tipo de falha, porque parece
    /// que funcionou.
    #[test]
    fn tamanhos_batem_com_o_contrato_do_driver() {
        // 44 e nao 56: `NvBool` e um byte. Ver o comentario na estrutura.
        assert_eq!(std::mem::size_of::<SetSleepModeParams>(), 44);
        assert_eq!(std::mem::size_of::<LatencyMarkerParams>(), 88);
        assert_eq!(std::mem::size_of::<FrameReport>(), 240);
        assert_eq!(std::mem::size_of::<LatencyResultParams>(), 15400);
    }

    #[test]
    fn versao_e_tamanho_mais_geracao() {
        assert_eq!(version_of::<SetSleepModeParams>(1), 44 | (1 << 16));
        assert_eq!(version_of::<LatencyMarkerParams>(1), 88 | (1 << 16));
    }
}
