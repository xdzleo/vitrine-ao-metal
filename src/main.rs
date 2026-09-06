//! Vitrine — uma biblioteca de jogos que desenha direto na placa de vídeo.
//!
//! Não há navegador, motor de jogo nem camada de interface de propósito geral
//! entre o estado e o pixel. O caminho inteiro é: ler a entrada, montar uma
//! lista de retângulos, mandar uma chamada de desenho, apresentar.
//!
//! POR QUE ISSO IMPORTA: a interface de referência levava centenas de
//! milissegundos para montar uma grade de quinhentas capas, porque cada capa
//! era uma dúzia de elementos de documento com estilo, layout e composição
//! próprios. Aqui a mesma grade é um vetor de estruturas de 80 bytes e uma
//! chamada `DrawInstanced`. O custo de montar deixou de depender do tamanho da
//! biblioteca e passou a depender só do tamanho da janela — porque só o que
//! está na janela vira retângulo.
//!
//! A cadeia de troca é `FLIP_DISCARD` com objeto de espera e latência máxima
//! de um quadro. Sem isso, a CPU corre à frente da placa e enfileira quadros
//! que só aparecem depois — atraso que nenhuma otimização de desenho remove.

mod arena;
mod bc7;
mod covers;
mod input;
mod layout;
mod library;
mod reflex;
mod text;
mod theme;
mod xbox;

use std::cell::RefCell;
use std::mem::{size_of, transmute};
use std::time::Instant;

use windows::core::{Interface, PCSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL_12_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{WaitForSingleObjectEx, INFINITE};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use layout::{Focus, Fonts, Quad, UiState};
use text::{FontKey, Weight};
use theme::Theme;

/// Dois quadros em voo: o bastante para a placa não ficar ociosa, o mínimo
/// para a fila não crescer.
const FRAME_COUNT: u32 = 2;
/// Teto de retângulos por quadro. Só o que está na janela é desenhado, então
/// isto depende do tamanho da tela e não do tamanho da biblioteca.
const MAX_QUADS: usize = 16384;
/// Reserva da memória do quadro. O pico real é impresso na saída.
const ARENA_BYTES: usize = 8 * 1024 * 1024;
/// Biblioteca de exemplo enquanto a conta do Xbox não está conectada.
const PLACEHOLDER_GAMES: usize = 547;

/// O que a janela coletou desde o quadro anterior. O laço lê e zera.
#[derive(Default)]
struct Pending {
    left: u32,
    right: u32,
    up: u32,
    down: u32,
    accept: bool,
    back: bool,
    wheel: f32,
    quit: bool,
    typed: String,
    backspace: u32,
    toggle_search: bool,
    connect: bool,
}

thread_local! {
    static PENDING: RefCell<Pending> = RefCell::new(Pending::default());
}

const SHADER: &str = r#"
cbuffer Frame : register(b0) { float2 viewport; float2 unused; };

Texture2D<float> atlas : register(t0);
// As capas vivem num vetor de texturas em vez de num atlas: cada uma ocupa uma
// fatia inteira, então não há empacotamento a resolver nem sangramento entre
// vizinhas quando a placa filtra a borda.
Texture2DArray<float4> covers : register(t1);
SamplerState atlas_sampler : register(s0);

struct VSIn {
    uint vid : SV_VertexID;
    float4 rect : RECT;
    float4 fill : FILL;
    float4 border : BORDER;
    float4 params : PARAMS;
    float4 uv : UV;
};

struct VSOut {
    float4 pos : SV_POSITION;
    float4 fill : FILL;
    float4 border : BORDER;
    float4 params : PARAMS;
    float2 local : LOCAL;
    float2 half_size : HALFSIZE;
    float2 uv : TEXCOORD0;
    float2 t : T;
};

VSOut vs(VSIn input) {
    // Um quadrilátero replicado por instância. Nenhuma geometria é
    // reconstruída entre quadros: o que muda é o vetor de instâncias.
    float2 corners[6] = {
        float2(0,0), float2(1,0), float2(0,1),
        float2(0,1), float2(1,0), float2(1,1)
    };
    float2 c = corners[input.vid];
    float2 px = input.rect.xy + c * input.rect.zw;

    VSOut o;
    o.pos = float4(px.x / viewport.x * 2.0 - 1.0, 1.0 - px.y / viewport.y * 2.0, 0, 1);
    o.fill = input.fill;
    o.border = input.border;
    o.params = input.params;
    o.half_size = input.rect.zw * 0.5;
    o.local = (c - 0.5) * input.rect.zw;
    o.uv = lerp(input.uv.xy, input.uv.zw, c);
    o.t = c;
    return o;
}

// Distância assinada até a borda de um retângulo de cantos arredondados.
// Resolver o canto assim é exato em qualquer escala e não custa camada
// nenhuma — é a mesma conta para um cartão de 300px e para uma pílula de 25.
float sd_round_box(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float4 ps(VSOut i) : SV_TARGET {
    float mode = i.params.z;

    // Glifo: a cobertura vem do atlas, a cor vem do preenchimento.
    if (mode > 0.5 && mode < 1.5) {
        float coverage = atlas.Sample(atlas_sampler, i.uv);
        float a = coverage * i.fill.a;
        return float4(i.fill.rgb * a, a);
    }

    float radius = min(i.params.x, min(i.half_size.x, i.half_size.y));
    float d = sd_round_box(i.local, i.half_size, radius);

    // Capa: a arte real, recortada pelo mesmo canto arredondado dos cartões.
    // O recorte tem que ser feito aqui e não por uma máscara separada, senão a
    // borda da arte apareceria quadrada por baixo do cartão redondo.
    if (i.params.z > 3.5) {
        float coverage = saturate(0.5 - d);
        float3 art = covers.Sample(atlas_sampler, float3(i.t, i.params.w)).rgb;
        return float4(art * coverage, coverage);
    }
    // Meio pixel de cada lado da borda: suavização sem passo extra.
    float aa = saturate(0.5 - d);
    if (aa <= 0.0) {
        return float4(0, 0, 0, 0);
    }

    float4 col;
    if (mode > 1.5 && mode < 2.5) {
        col = float4(i.fill.rgb, i.fill.a * i.t.y);   // degradê vertical
    } else if (mode > 2.5) {
        col = float4(lerp(i.fill.rgb, i.border.rgb, i.t.x), i.fill.a);
    } else {
        col = i.fill;
    }

    float border_width = i.params.y;
    if (border_width > 0.0) {
        float edge = saturate(0.5 + d + border_width);
        col.rgb = lerp(col.rgb, i.border.rgb, edge * i.border.a);
        col.a = max(col.a, i.border.a * edge);
    }

    float a = col.a * aa;
    return float4(col.rgb * a, a);
}
"#;

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            PENDING.with(|pending| {
                let mut p = pending.borrow_mut();
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_LEFT => p.left += 1,
                    VK_RIGHT => p.right += 1,
                    VK_UP => p.up += 1,
                    VK_DOWN => p.down += 1,
                    VK_RETURN => p.accept = true,
                    VK_ESCAPE => p.back = true,
                    VK_BACK => p.backspace += 1,
                    VK_F2 => p.toggle_search = true,
                    VK_F5 => p.connect = true,
                    _ => {}
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            PENDING.with(|pending| {
                let mut p = pending.borrow_mut();
                if let Some(ch) = char::from_u32(w.0 as u32) {
                    // Controle não é texto: enter, esc e apagar já foram
                    // tratados como tecla, e deixá-los entrar aqui escreveria
                    // caracteres invisíveis no campo de busca.
                    if !ch.is_control() {
                        p.typed.push(ch);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            PENDING.with(|pending| {
                let delta = ((w.0 >> 16) as i16) as f32 / 120.0;
                pending.borrow_mut().wheel += delta;
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            PENDING.with(|pending| pending.borrow_mut().quit = true);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

fn compile(entry: &str, target: &str) -> Vec<u8> {
    unsafe {
        let mut blob = None;
        let mut errors = None;
        let hr = D3DCompile(
            SHADER.as_ptr() as *const _,
            SHADER.len(),
            None,
            None,
            None,
            PCSTR(format!("{entry}\0").as_ptr()),
            PCSTR(format!("{target}\0").as_ptr()),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut blob,
            Some(&mut errors),
        );

        if hr.is_err() {
            if let Some(e) = errors {
                let msg =
                    std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize());
                panic!("shader {entry}: {}", String::from_utf8_lossy(msg));
            }
            panic!("shader {entry} falhou: {hr:?}");
        }

        let blob = blob.unwrap();
        std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize())
            .to_vec()
    }
}

fn main() -> windows::core::Result<()> {
    unsafe { run() }
}

unsafe fn run() -> windows::core::Result<()> {
    /* `--frames N` fecha sozinho depois de N quadros e `--shot arquivo.bmp`
     * grava o último deles em disco. Existem para conferir aparência e custo
     * sem ninguém precisar estar na frente da tela — a janela é sem borda e do
     * tamanho do monitor, então abrir para "dar uma olhada" toma a máquina. */
    let mut frame_limit: Option<u64> = None;
    let mut shot: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--frames" => frame_limit = args.next().and_then(|v| v.parse().ok()),
            "--shot" => shot = args.next(),
            "--input-probe" => {
                let seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(10);
                probe_input(seconds);
                return Ok(());
            }
            "--bench-layout" => {
                let iterations = args.next().and_then(|v| v.parse().ok()).unwrap_or(20_000);
                bench_layout(iterations)?;
                return Ok(());
            }
            "--covers" => {
                let dir = args.next().unwrap_or_else(|| ".".to_string());
                bench_covers(&dir);
                return Ok(());
            }
            other => eprintln!("argumento ignorado: {other}"),
        }
    }
    if shot.is_some() && frame_limit.is_none() {
        frame_limit = Some(2);
    }

    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

    let width = GetSystemMetrics(SM_CXSCREEN);
    let height = GetSystemMetrics(SM_CYSCREEN);

    /* ---------------- janela ---------------- */
    let instance = GetModuleHandleW(None)?;
    let class_name = windows::core::w!("vitrine");

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: class_name,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    };
    RegisterClassExW(&wc);

    // Sem borda e do tamanho do monitor: é o requisito para o Windows promover
    // a janela a Independent Flip e entregar o quadro direto ao controlador de
    // vídeo, sem passar pelo compositor da área de trabalho.
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class_name,
        windows::core::w!("Vitrine"),
        WS_POPUP | WS_VISIBLE,
        0,
        0,
        width,
        height,
        None,
        None,
        instance,
        None,
    )?;

    /* ---------------- fontes ---------------- */
    let atlas_start = Instant::now();
    let (atlas, fonts) = build_atlas(width as f32)?;
    let atlas_ms = atlas_start.elapsed().as_secs_f64() * 1000.0;

    /* ---------------- dispositivo ---------------- */
    let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
    let adapter: IDXGIAdapter1 =
        factory.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)?;

    let mut device: Option<ID3D12Device> = None;
    D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device)?;
    let device = device.unwrap();

    /* Reflex, quando a placa é NVIDIA. `None` em qualquer outro caso, e isso
     * não é falha: é uma otimização de fabricante, e o programa tem que rodar
     * igual sem ela. */
    let mut reflex = reflex::Reflex::new(&device);
    println!(
        "reflex                      {}",
        if reflex.is_some() {
            "ligado"
        } else {
            "indisponivel (sem placa NVIDIA ou driver antigo)"
        }
    );

    let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
        Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
        Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0,
        Flags: D3D12_COMMAND_QUEUE_FLAG_NONE,
        NodeMask: 0,
    })?;

    let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
        BufferCount: FRAME_COUNT,
        Width: width as u32,
        Height: height as u32,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
        ..Default::default()
    };

    let swap_chain: IDXGISwapChain3 = factory
        .CreateSwapChainForHwnd(&queue, hwnd, &swap_desc, None, None)?
        .cast()?;
    swap_chain.SetMaximumFrameLatency(1)?;
    let waitable: HANDLE = swap_chain.GetFrameLatencyWaitableObject();

    let rtv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
        Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
        NumDescriptors: FRAME_COUNT,
        ..Default::default()
    })?;
    let rtv_size = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
    let rtv_start = rtv_heap.GetCPUDescriptorHandleForHeapStart();

    let mut targets: Vec<ID3D12Resource> = Vec::new();
    for i in 0..FRAME_COUNT {
        let buffer: ID3D12Resource = swap_chain.GetBuffer(i)?;
        device.CreateRenderTargetView(
            &buffer,
            None,
            D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: rtv_start.ptr + i as usize * rtv_size,
            },
        );
        targets.push(buffer);
    }

    // Buffer de leitura de volta, só quando há captura pedida.
    let shot_pitch = (width as usize * 4 + 255) & !255;
    let readback = create_readback_buffer(&device, (shot_pitch * height as usize) as u64)?;

    /* ---------------- atlas na memória de vídeo ---------------- */
    // Duas: o atlas de glifos e o vetor de capas.
    let srv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
        Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
        NumDescriptors: 2,
        Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
        ..Default::default()
    })?;

    let mut atlas_texture: Option<ID3D12Resource> = None;
    device.CreateCommittedResource(
        &D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        },
        D3D12_HEAP_FLAG_NONE,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: atlas.side as u64,
            Height: atlas.side,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            ..Default::default()
        },
        D3D12_RESOURCE_STATE_COPY_DEST,
        None,
        &mut atlas_texture,
    )?;
    let atlas_texture = atlas_texture.unwrap();

    device.CreateShaderResourceView(
        &atlas_texture,
        Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R8_UNORM,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        }),
        srv_heap.GetCPUDescriptorHandleForHeapStart(),
    );

    /* ---------------- capas ----------------
     *
     * Um vetor de texturas em BC7, uma fatia por capa. Vetor e não atlas porque
     * cada capa ocupa a fatia inteira: não há empacotamento a resolver, e a
     * placa nunca sangra a borda de uma na vizinha ao filtrar.
     *
     * Os blocos vêm prontos do disco. Decodificar, reduzir e comprimir custa
     * dezenas de milissegundos por capa; fazer isso na abertura seria segurar a
     * tela por meio minuto numa biblioteca grande. Fazer uma vez e ler blocos
     * prontos depois é instantâneo. */
    covers::init_com();
    let cover_cache = covers::Cache::open();
    let cover_files = cover_cache.files();
    let cover_slices = cover_files.len().min(2048) as u32;

    let mut cover_texture: Option<ID3D12Resource> = None;
    if cover_slices > 0 {
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            },
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: covers::COVER_WIDTH as u64,
                Height: covers::COVER_HEIGHT,
                DepthOrArraySize: cover_slices as u16,
                MipLevels: 1,
                Format: DXGI_FORMAT_BC7_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                ..Default::default()
            },
            D3D12_RESOURCE_STATE_COPY_DEST,
            None,
            &mut cover_texture,
        )?;

        device.CreateShaderResourceView(
            cover_texture.as_ref(),
            Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_BC7_UNORM,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                        MipLevels: 1,
                        ArraySize: cover_slices,
                        ..Default::default()
                    },
                },
            }),
            D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr
                    + device.GetDescriptorHandleIncrementSize(
                        D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    ) as usize,
            },
        );
    }

    // Um buffer intermediário com todas as capas de uma vez. Ele é grande
    // (quatrocentos KB por fatia) mas some assim que a cópia termina, e uma
    // única submissão é muito mais barata que uma por capa.
    let cover_upload = if cover_slices > 0 {
        let buffer = create_upload_buffer(
            &device,
            (cover_slices as usize * covers::COVER_BYTES) as u64,
        )?;
        let mut mapped = std::ptr::null_mut();
        buffer.Map(0, None, Some(&mut mapped))?;
        for (slice, path) in cover_files.iter().take(cover_slices as usize).enumerate() {
            if let Ok(blocks) = std::fs::read(path) {
                if blocks.len() == covers::COVER_BYTES {
                    std::ptr::copy_nonoverlapping(
                        blocks.as_ptr(),
                        (mapped as *mut u8).add(slice * covers::COVER_BYTES),
                        covers::COVER_BYTES,
                    );
                }
            }
        }
        buffer.Unmap(0, None);
        Some(buffer)
    } else {
        None
    };

    println!("capas                       {cover_slices} no cache");

    // A cópia para a memória de vídeo passa por um buffer intermediário com o
    // passo de linha alinhado em 256 bytes, que é o que o DirectX exige.
    let row_pitch = (atlas.side as usize + 255) & !255;
    let upload_bytes = row_pitch * atlas.side as usize;
    let atlas_upload = create_upload_buffer(&device, upload_bytes as u64)?;

    let mut mapped = std::ptr::null_mut();
    atlas_upload.Map(0, None, Some(&mut mapped))?;
    for row in 0..atlas.side as usize {
        std::ptr::copy_nonoverlapping(
            atlas.coverage.as_ptr().add(row * atlas.side as usize),
            (mapped as *mut u8).add(row * row_pitch),
            atlas.side as usize,
        );
    }
    atlas_upload.Unmap(0, None);

    /* ---------------- raiz e pipeline ---------------- */
    let srv_range = D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: 2,
        BaseShaderRegister: 0,
        RegisterSpace: 0,
        OffsetInDescriptorsFromTableStart: 0,
    };

    let root_params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 4,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_VERTEX,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &srv_range,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];

    let sampler = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        ShaderRegister: 0,
        RegisterSpace: 0,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        ..Default::default()
    };

    let root_desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: root_params.len() as u32,
        pParameters: root_params.as_ptr(),
        NumStaticSamplers: 1,
        pStaticSamplers: &sampler,
        Flags: D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT,
    };

    let mut root_blob = None;
    D3D12SerializeRootSignature(
        &root_desc,
        D3D_ROOT_SIGNATURE_VERSION_1,
        &mut root_blob,
        None,
    )?;
    let root_blob = root_blob.unwrap();
    let root_signature: ID3D12RootSignature = device.CreateRootSignature(
        0,
        std::slice::from_raw_parts(
            root_blob.GetBufferPointer() as *const u8,
            root_blob.GetBufferSize(),
        ),
    )?;

    let vs = compile("vs", "vs_5_1");
    let ps = compile("ps", "ps_5_1");

    let names: [&[u8]; 5] = [b"RECT\0", b"FILL\0", b"BORDER\0", b"PARAMS\0", b"UV\0"];
    let input_layout: Vec<D3D12_INPUT_ELEMENT_DESC> = names
        .iter()
        .enumerate()
        .map(|(i, name)| D3D12_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(name.as_ptr()),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: (i * 16) as u32,
            InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
        })
        .collect();

    let mut blend = D3D12_BLEND_DESC::default();
    // Mistura pré-multiplicada: o shader já devolve a cor multiplicada pelo
    // alfa, então a origem entra com peso um. É o que faz o degradê e o texto
    // sobre a capa não ganharem franja escura na borda.
    blend.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D12_BLEND_ONE,
        DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D12_BLEND_OP_ADD,
        SrcBlendAlpha: D3D12_BLEND_ONE,
        DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D12_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
        ..Default::default()
    };

    let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
        pRootSignature: borrow_root(&root_signature),
        VS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: vs.as_ptr() as *const _,
            BytecodeLength: vs.len(),
        },
        PS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: ps.as_ptr() as *const _,
            BytecodeLength: ps.len(),
        },
        BlendState: blend,
        SampleMask: u32::MAX,
        RasterizerState: D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: D3D12_CULL_MODE_NONE,
            ..Default::default()
        },
        InputLayout: D3D12_INPUT_LAYOUT_DESC {
            pInputElementDescs: input_layout.as_ptr(),
            NumElements: input_layout.len() as u32,
        },
        PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        NumRenderTargets: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        ..Default::default()
    };
    pso_desc.RTVFormats[0] = DXGI_FORMAT_R8G8B8A8_UNORM;
    let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&pso_desc)?;

    /* ---------------- buffers de instância ---------------- */
    let quad_bytes = size_of::<Quad>();
    let region_bytes = MAX_QUADS * quad_bytes;
    let instance_buffer = create_upload_buffer(&device, (region_bytes * FRAME_COUNT as usize) as u64)?;

    // Mapeado uma vez e nunca desmapeado: mapear por quadro é uma ida ao
    // driver que não devolve nada em troca.
    let mut instance_ptr = std::ptr::null_mut();
    instance_buffer.Map(0, None, Some(&mut instance_ptr))?;
    let instance_ptr = instance_ptr as *mut u8;
    let instance_base = instance_buffer.GetGPUVirtualAddress();

    /* ---------------- comandos ---------------- */
    let allocators: Vec<ID3D12CommandAllocator> = (0..FRAME_COUNT)
        .map(|_| device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT))
        .collect::<windows::core::Result<_>>()?;

    let cmd_list: ID3D12GraphicsCommandList =
        device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocators[0], None)?;

    // O atlas sobe uma vez, antes do primeiro quadro.
    let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        Offset: 0,
        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
            Format: DXGI_FORMAT_R8_UNORM,
            Width: atlas.side,
            Height: atlas.side,
            Depth: 1,
            RowPitch: row_pitch as u32,
        },
    };
    let source = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(atlas_upload.clone().into())),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: footprint,
        },
    };
    let destination = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(atlas_texture.clone().into())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    cmd_list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
    footprint.Offset = 0; // silencia o aviso de campo não lido depois da cópia
    cmd_list.ResourceBarrier(&[barrier(
        &atlas_texture,
        D3D12_RESOURCE_STATE_COPY_DEST,
        D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
    )]);

    /* As capas sobem na mesma lista de comandos, uma cópia por fatia.
     *
     * O passo de linha de uma textura comprimida é contado em BLOCOS, não em
     * pixels: 512 pixels de largura são 128 blocos de 16 bytes, ou 2048 bytes.
     * Usar o número de pixels aqui daria quatro vezes o valor certo e a capa
     * sairia embaralhada. As dimensões do footprint, ao contrário, continuam
     * em pixels. */
    if let (Some(texture), Some(upload)) = (cover_texture.as_ref(), cover_upload.as_ref()) {
        let cover_row_pitch = (covers::COVER_WIDTH / 4 * bc7::BLOCK_BYTES as u32) as usize;

        for slice in 0..cover_slices {
            let source = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(upload.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: (slice as usize * covers::COVER_BYTES) as u64,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_BC7_UNORM,
                            Width: covers::COVER_WIDTH,
                            Height: covers::COVER_HEIGHT,
                            Depth: 1,
                            RowPitch: cover_row_pitch as u32,
                        },
                    },
                },
            };
            let destination = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(texture.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                // Um nível de detalhe só, então o índice de subrecurso é a
                // própria fatia.
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: slice,
                },
            };
            cmd_list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
        }

        cmd_list.ResourceBarrier(&[barrier(
            texture,
            D3D12_RESOURCE_STATE_COPY_DEST,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        )]);
    }

    cmd_list.Close()?;
    queue.ExecuteCommandLists(&[Some(cmd_list.cast::<ID3D12CommandList>()?)]);

    let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
    let fence_event = windows::Win32::System::Threading::CreateEventW(None, false, false, None)?;
    let mut fence_value = 1u64;

    queue.Signal(&fence, fence_value)?;
    fence.SetEventOnCompletion(fence_value, fence_event)?;
    WaitForSingleObjectEx(fence_event, INFINITE, false);
    fence_value += 1;

    let viewport = D3D12_VIEWPORT {
        Width: width as f32,
        Height: height as f32,
        MaxDepth: 1.0,
        ..Default::default()
    };
    let scissor = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };

    /* ---------------- estado ---------------- */
    let theme = Theme::omakade_dark();
    let mut lib = library::placeholder(PLACEHOLDER_GAMES);

    /* Distribui as capas do cache pela biblioteca de exemplo.
     *
     * Enquanto a conta do Xbox não está conectada não existe vínculo entre um
     * título e uma arte, então a distribuição é circular. Isso não é o
     * comportamento final: é o que permite VER a grade com arte real e medir o
     * custo dela antes de o download por título existir. Com a conta conectada,
     * cada jogo recebe a fatia da própria capa. */
    if cover_slices > 0 {
        for game in 0..lib.len() {
            lib.cover[game] = (game % cover_slices as usize) as i32;
        }
    }

    /* De onde a arte de um jogo está no vetor de texturas.
     *
     * O vetor é montado percorrendo os arquivos do disco em ordem, e o nome de
     * cada arquivo vem do endereço da arte. Refazer o mesmo nome a partir do
     * endereço é o que liga um lado ao outro sem guardar índice nenhum em
     * disco — e sem índice não há índice para ficar desatualizado. */
    let cover_index: std::collections::HashMap<String, i32> = cover_files
        .iter()
        .take(cover_slices as usize)
        .enumerate()
        .filter_map(|(slice, path)| {
            let stem = path.file_stem()?.to_str()?.to_string();
            Some((stem, slice as i32))
        })
        .collect();
    let mut ui = UiState::default();
    let mut order = lib.sorted_by_title();
    let mut visible = lib.filtered(&order, &ui.query, ui.mode);

    let mut arena = arena::Arena::with_capacity(ARENA_BYTES);
    let events = input::EventQueue::new();
    let input_stats = input::Stats::new();
    let input_thread = input::spawn(events.clone(), input_stats.clone());

    let service = xbox::Service::start();
    let mut xbox_version = 0u64;

    let mut cpu_times: Vec<f64> = Vec::with_capacity(4096);
    let mut frame_intervals: Vec<f64> = Vec::with_capacity(4096);
    /* Quantos quadros o compositor recusou, e quantos ele engoliu.
     *
     * NÃO EXISTE API EM PROCESSO que diga "o Windows concedeu Independent Flip"
     * para uma cadeia de troca de janela comum. `IDXGISwapChainMedia` responde
     * isso, mas só existe em cadeia de composição — nesta aqui o `QueryInterface`
     * devolve "interface não suportada", e foi testado. A confirmação de modo
     * vem do PresentMon, que lê os eventos do núcleo gráfico de fora.
     *
     * O que dá para saber daqui é o efeito, que no fim é o que importa: se cada
     * apresentação apareceu numa atualização diferente do painel, ninguém está
     * segurando o quadro. `GetFrameStatistics` dá esses dois contadores. */
    /* Os dois contadores são monotônicos e o de atualizações é da MÁQUINA, não
     * da cadeia: ele já vale milhões quando o programa abre. Só a diferença
     * entre duas amostras diz alguma coisa, e é por isso que a primeira é
     * guardada à parte. */
    let mut first_stats: Option<(u32, u32)> = None;
    let mut last_stats: Option<(u32, u32)> = None;

    let mut input_latencies: Vec<f64> = Vec::with_capacity(1024);
    let mut peak_quads = 0usize;
    let mut last_present = Instant::now();
    let mut msg = MSG::default();
    let mut running = true;
    let mut frame = 0u64;

    println!("vitrine — {width}x{height}, atlas em {atlas_ms:.1} ms");
    println!("setas navegam · enter abre · F2 busca · F5 conecta o Xbox · esc sai");

    while running {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                running = false;
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !running {
            break;
        }

        // Espera a vez ANTES de gravar: é isto que impede a fila de crescer e
        // é de onde vem a latência baixa de apresentação.
        /* O Reflex dorme AQUI, antes de tudo. Esta chamada é o atraso
         * proposital: ela devolve no instante em que começar o quadro ainda dá
         * tempo de terminar. Tudo o que vem depois — inclusive a leitura da
         * entrada — acontece com o mundo o mais atual possível. */
        if let Some(reflex) = reflex.as_mut() {
            reflex.begin_frame();
        }

        WaitForSingleObjectEx(waitable, INFINITE, false);

        // Daqui para a frente é trabalho nosso, e é isso que a marca delimita.
        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::SimulationStart);
        }

        let cpu_start = Instant::now();

        // A memória do quadro anterior volta inteira ao custo de uma atribuição.
        arena.reset();

        // O que a pessoa acabou de fazer vale para ESTE quadro, não para o
        // próximo — daí a leitura acontecer antes de qualquer decisão.
        let mut pending = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));

        /* O controle entra no mesmo saco que o teclado. O instante que cada
         * evento carrega é guardado à parte: no fim do quadro ele vira a
         * latência real, do relatório do dispositivo até a apresentação. */
        // A marca da leitura de entrada é o zero da régua de latência do
        // driver: tudo o que ele reporta é contado a partir daqui.
        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::InputSample);
        }

        let mut oldest_event: Option<u64> = None;
        while let Some(event) = events.pop() {
            /* Só ação conta para a latência. A posição contínua do analógico é
             * publicada a cada relatório e não produz mudança nenhuma na tela;
             * incluí-la mediria o tempo desde a leitura inicial da abertura,
             * que é tempo de partida disfarçado de latência. */
            if !matches!(event.kind, input::Kind::Axis { .. }) {
                oldest_event = Some(oldest_event.map_or(event.at, |at: u64| at.min(event.at)));
            }
            match event.kind {
                input::Kind::Move(input::Direction::Up) => pending.up += 1,
                input::Kind::Move(input::Direction::Down) => pending.down += 1,
                input::Kind::Move(input::Direction::Left) => pending.left += 1,
                input::Kind::Move(input::Direction::Right) => pending.right += 1,
                input::Kind::Accept => pending.accept = true,
                input::Kind::Back => pending.back = true,
                input::Kind::Menu => pending.toggle_search = true,
                // O eixo bruto só interessa para rolagem contínua, que ainda
                // não existe; contá-lo como movimento faria a seleção correr.
                input::Kind::Axis { .. } => {}
            }
        }

        if pending.quit {
            running = false;
        }

        let grid = layout::grid_of(width as f32, height as f32, visible.len());
        apply_input(&pending, &mut ui, &mut lib, &visible, &grid, &mut running);

        if pending.connect {
            ui.connecting = true;
            service.send(xbox::Command::Connect);
        }

        // Rebuild só quando o filtro mudou de verdade.
        if pending.typed.len() > 0 || pending.backspace > 0 || pending.accept {
            visible = lib.filtered(&order, &ui.query, ui.mode);
            ui.selected = ui.selected.min(visible.len().saturating_sub(1));
        }

        if let Some(snapshot) = service.poll(&mut xbox_version) {
            ui.gamertag = snapshot.gamertag.clone();
            ui.connecting = snapshot.connecting;
            ui.status = snapshot.status.clone();
            if !snapshot.games.is_empty() {
                lib.clear();
                for game in &snapshot.games {
                    let index = lib.push(
                        &game.name,
                        library::Source::Xbox,
                        game.minutes,
                        game.title_id,
                    );
                    lib.unlocked[index] = game.unlocked;
                    lib.total[index] = game.total;
                    // A capa aparece assim que o arquivo dela existe no cache e
                    // o vetor de texturas foi montado — o que, para a arte
                    // recém-baixada, é a próxima abertura.
                    lib.cover[index] = game
                        .cover_url
                        .is_empty()
                        .then_some(-1)
                        .or_else(|| {
                            cover_index
                                .get(&covers::Cache::file_name(&game.cover_url))
                                .copied()
                        })
                        .unwrap_or(-1);
                }
                order = lib.sorted_by_title();
                visible = lib.filtered(&order, &ui.query, ui.mode);
                ui.selected = ui.selected.min(visible.len().saturating_sub(1));
            }
        }

        let quads = layout::build(
            &arena,
            MAX_QUADS,
            &theme,
            &atlas,
            &fonts,
            &lib,
            &visible,
            &ui,
            width as f32,
            height as f32,
        )
        .expect("a arena não coube o quadro");
        peak_quads = peak_quads.max(quads.len());

        let index = swap_chain.GetCurrentBackBufferIndex() as usize;
        let region = index * region_bytes;
        std::ptr::copy_nonoverlapping(
            quads.as_slice().as_ptr() as *const u8,
            instance_ptr.add(region),
            quads.len() * quad_bytes,
        );

        let allocator = &allocators[index];
        allocator.Reset()?;
        cmd_list.Reset(allocator, &pipeline)?;

        cmd_list.ResourceBarrier(&[barrier(
            &targets[index],
            D3D12_RESOURCE_STATE_PRESENT,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        )]);

        let handle = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: rtv_start.ptr + index * rtv_size,
        };
        cmd_list.OMSetRenderTargets(1, Some(&handle), false, None);
        cmd_list.ClearRenderTargetView(handle, &theme.background, None);

        cmd_list.SetGraphicsRootSignature(&root_signature);
        cmd_list.SetDescriptorHeaps(&[Some(srv_heap.clone())]);
        cmd_list.SetGraphicsRootDescriptorTable(1, srv_heap.GetGPUDescriptorHandleForHeapStart());

        let constants = [width as f32, height as f32, 0.0, 0.0];
        cmd_list.SetGraphicsRoot32BitConstants(0, 4, constants.as_ptr() as *const _, 0);
        cmd_list.RSSetViewports(&[viewport]);
        cmd_list.RSSetScissorRects(&[scissor]);
        cmd_list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        cmd_list.IASetVertexBuffers(
            0,
            Some(&[D3D12_VERTEX_BUFFER_VIEW {
                BufferLocation: instance_base + region as u64,
                SizeInBytes: (quads.len() * quad_bytes) as u32,
                StrideInBytes: quad_bytes as u32,
            }]),
        );

        // UMA chamada de desenho para a tela inteira: cartões, texto e tudo.
        cmd_list.DrawInstanced(6, quads.len() as u32, 0, 0);

        /* Captura: copiar o alvo TEM que acontecer nesta mesma lista, antes da
         * apresentação. Depois do `Present` com `FLIP_DISCARD` o conteúdo do
         * buffer é indefinido por contrato, e a imagem sairia lixo. */
        let capturing = shot.is_some() && frame + 1 == frame_limit.unwrap_or(u64::MAX);
        if capturing {
            cmd_list.ResourceBarrier(&[barrier(
                &targets[index],
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            let destination = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(readback.clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                            Width: width as u32,
                            Height: height as u32,
                            Depth: 1,
                            RowPitch: shot_pitch as u32,
                        },
                    },
                },
            };
            let source = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(targets[index].clone().into())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: 0,
                },
            };
            cmd_list.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
            cmd_list.ResourceBarrier(&[barrier(
                &targets[index],
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_PRESENT,
            )]);
        } else {
            cmd_list.ResourceBarrier(&[barrier(
                &targets[index],
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            )]);
        }
        cmd_list.Close()?;

        // As marcas delimitam as duas fases que o driver precisa separar: o
        // trabalho de decidir o quadro e o de mandá-lo para a placa.
        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::SimulationEnd);
            reflex.mark(reflex::Marker::RenderSubmitStart);
        }

        queue.ExecuteCommandLists(&[Some(cmd_list.cast::<ID3D12CommandList>()?)]);

        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::RenderSubmitEnd);
            reflex.mark(reflex::Marker::PresentStart);
        }

        cpu_times.push(cpu_start.elapsed().as_secs_f64() * 1000.0);
        swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;

        if let Some(reflex) = reflex.as_ref() {
            reflex.mark(reflex::Marker::PresentEnd);
        }

        /* A latência que interessa, medida e não estimada: do instante em que
         * o relatório do controle chegou até o instante em que o quadro que o
         * reflete foi entregue à cadeia de troca. O que falta para o pixel é a
         * varredura do painel, que não é nossa. */
        if let Some(at) = oldest_event {
            input_latencies.push(input::ticks_to_ms(input::qpc().saturating_sub(at)));
        }

        let now = Instant::now();
        frame_intervals.push((now - last_present).as_secs_f64() * 1000.0);
        last_present = now;

        let value = fence_value;
        queue.Signal(&fence, value)?;
        fence_value += 1;
        if fence.GetCompletedValue() < value {
            fence.SetEventOnCompletion(value, fence_event)?;
            WaitForSingleObjectEx(fence_event, INFINITE, false);
        }

        // A cada trinta quadros: os contadores são acumulados, então amostrar o
        // último basta, e perguntar todo quadro seria uma ida ao driver por nada.
        if frame % 30 == 0 {
            let mut stats = DXGI_FRAME_STATISTICS::default();
            if swap_chain.GetFrameStatistics(&mut stats).is_ok() {
                let sample = (stats.PresentCount, stats.PresentRefreshCount);
                // A primeira amostra é depois de trinta quadros de propósito: a
                // abertura tem apresentações que não representam o regime.
                first_stats.get_or_insert(sample);
                last_stats = Some(sample);
            }
        }

        frame += 1;
        if let Some(limit) = frame_limit {
            if frame >= limit {
                running = false;
            }
        }
    }

    if let Some(path) = shot.as_ref() {
        // A cópia já terminou: o laço espera a barreira de sincronia depois de
        // cada apresentação, inclusive a do quadro capturado.
        let mut mapped = std::ptr::null_mut();
        readback.Map(0, None, Some(&mut mapped))?;
        let pixels = std::slice::from_raw_parts(mapped as *const u8, shot_pitch * height as usize);
        match write_bmp(path, pixels, width as usize, height as usize, shot_pitch) {
            Ok(()) => println!("captura em {path}"),
            Err(error) => eprintln!("nao consegui gravar {path}: {error}"),
        }
        readback.Unmap(0, None);
    }

    let cpu = report(&mut cpu_times);
    let interval = report(&mut frame_intervals);

    println!("\n=== vitrine ===");
    println!("quadros                     {frame}");
    println!("retangulos por quadro       pico {peak_quads} de {MAX_QUADS}");
    println!("chamadas de desenho/quadro  1");
    println!(
        "CPU por quadro              mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms",
        cpu.0, cpu.1, cpu.2
    );
    println!(
        "intervalo entre quadros     mediana {:.3} ms | p95 {:.3} ms",
        interval.0, interval.1
    );
    println!(
        "memoria do quadro           pico {} B de {} B reservados",
        arena.peak(),
        arena.capacity()
    );

    report_presentation(first_stats, last_stats);
    report_reflex(reflex.as_ref());
    report_input(&input_stats, &events, &mut input_latencies);

    input_thread.signal();
    let _ = DestroyWindow(hwnd);
    Ok(())
}

/// Rasteriza as variantes de fonte que a tela usa e devolve os índices delas.
///
/// Fica separado do laço porque a bancada de medição precisa exatamente do
/// mesmo atlas: comparar montagens com fontes diferentes não compararia nada.
fn build_atlas(width: f32) -> windows::core::Result<(text::Atlas, Fonts)> {
    // O título sobre a capa acompanha a largura do cartão, que depende do
    // monitor; os outros tamanhos são fixos, como no original.
    let cover_px = (card_width_for(width) * 0.078).max(12.0).round() as u32;

    let keys = [
        FontKey::new(15, Weight::Bold),       // marca
        FontKey::new(8, Weight::Normal),      // tema, legenda do controle
        FontKey::new(8, Weight::Bold),        // pílula de estado
        FontKey::new(9, Weight::Normal),      // contagens
        FontKey::new(9, Weight::DemiBold),    // "SYNCING"
        FontKey::new(10, Weight::Normal),     // subtítulo do cartão
        FontKey::new(11, Weight::Medium),     // botões e busca
        FontKey::new(11, Weight::DemiBold),   // botão selecionado
        FontKey::new(13, Weight::DemiBold),   // título do cartão
        FontKey::new(cover_px, Weight::Bold), // título sobre a capa
        FontKey::new(16, Weight::DemiBold),   // estado vazio
        FontKey::new(11, Weight::Normal),     // estado vazio
        FontKey::new(42, Weight::Light),      // marca do estado vazio
    ];

    let fonts = Fonts {
        brand: 0,
        micro: 1,
        micro_bold: 2,
        tiny: 3,
        tiny_bold: 4,
        sub: 5,
        chip: 6,
        chip_bold: 7,
        card: 8,
        cover: 9,
        empty_title: 10,
        empty_body: 11,
        empty_mark: 12,
    };

    // "monospace" no Omakade; no Windows o equivalente instalado é o Consolas.
    let atlas = text::build(&["Consolas", "Cascadia Mono", "Courier New"], &keys)?;
    Ok((atlas, fonts))
}

/// A largura de um cartão para o monitor atual, usada só para escolher o
/// tamanho da fonte do título sobre a capa antes de o atlas existir.
fn card_width_for(width: f32) -> f32 {
    let side = theme::metrics::page_side(width);
    let grid = width - side * 2.0 - theme::metrics::GRID_RIGHT;
    let columns = ((grid / theme::metrics::GRID_COLUMN_TARGET).floor() as u32).clamp(
        theme::metrics::GRID_MIN_COLUMNS,
        theme::metrics::GRID_MAX_COLUMNS,
    );
    grid / columns as f32 - theme::metrics::CARD_INSET_X * 2.0
}

/// Traduz o que chegou da janela em movimento de foco e rolagem.
fn apply_input(
    pending: &Pending,
    ui: &mut UiState,
    lib: &mut library::Library,
    visible: &[u32],
    grid: &layout::Grid,
    running: &mut bool,
) {
    if pending.toggle_search {
        ui.focus = if ui.focus == Focus::Search {
            Focus::Grid
        } else {
            Focus::Search
        };
    }

    if ui.focus == Focus::Search {
        if !pending.typed.is_empty() {
            ui.query.push_str(&pending.typed);
        }
        for _ in 0..pending.backspace {
            ui.query.pop();
        }
        if pending.accept || pending.down > 0 {
            ui.focus = Focus::Grid;
        }
        if pending.back {
            if ui.query.is_empty() {
                ui.focus = Focus::Grid;
            } else {
                ui.query.clear();
            }
        }
        return;
    }

    if pending.back {
        *running = false;
        return;
    }

    let columns = grid.columns as usize;
    let count = visible.len();
    if count == 0 {
        return;
    }

    for _ in 0..pending.right {
        ui.selected = (ui.selected + 1).min(count - 1);
    }
    for _ in 0..pending.left {
        ui.selected = ui.selected.saturating_sub(1);
    }
    for _ in 0..pending.down {
        if ui.selected + columns < count {
            ui.selected += columns;
        }
    }
    for _ in 0..pending.up {
        if ui.selected >= columns {
            ui.selected -= columns;
        } else {
            ui.focus = Focus::Modes(0);
        }
    }

    if pending.accept {
        // Sem tela de detalhe ainda: confirmar marca o favorito, que é a ação
        // que o cartão já sabe mostrar.
        if let Some(&game) = visible.get(ui.selected) {
            let game = game as usize;
            lib.favorite[game] = !lib.favorite[game];
        }
    }

    if pending.wheel != 0.0 {
        ui.scroll -= pending.wheel * grid.cell_h * 0.5;
    }

    // A seleção sempre fica visível, como o `positionViewAtIndex(Contain)` do
    // original: rolar só o necessário, nunca centralizar à força.
    let row = (ui.selected / columns) as f32;
    let top = row * grid.cell_h;
    let bottom = top + grid.cell_h;
    if top < ui.scroll {
        ui.scroll = top;
    } else if bottom > ui.scroll + grid.height {
        ui.scroll = bottom - grid.height;
    }
    ui.scroll = ui.scroll.clamp(0.0, grid.max_scroll());
}

/// Os carimbos do relatório do driver vêm em microssegundos, não em ciclos do
/// contador de alta resolução.
///
/// Isto foi CALIBRADO, não suposto: a primeira versão converteu como se fossem
/// ciclos e reportou tudo dez vezes menor. O relatório traz um campo que já vem
/// em microssegundos por definição, e comparar a diferença dos carimbos contra
/// ele resolveu a dúvida com o próprio dado.
fn micros_to_ms(micros: u64) -> f64 {
    micros as f64 / 1000.0
}

/// A latência ponta a ponta medida pelo driver, quebrada por etapa.
///
/// Este é o número que faltava. Todo o resto que este programa mede é do lado
/// da CPU; aqui a régua vem do próprio silício, e vai da leitura da entrada até
/// a placa terminar de desenhar. Quem quiser contestar o projeto tem que
/// contestar esta tabela.
fn report_reflex(reflex: Option<&reflex::Reflex>) {
    println!("\n=== latencia do driver (reflex) ===");

    let Some(reflex) = reflex else {
        println!("estado                      indisponivel nesta maquina");
        return;
    };

    let Some(reports) = reflex.latency() else {
        println!("estado                      o driver nao devolveu relatorio");
        return;
    };

    if reports.is_empty() {
        println!("estado                      ligado, sem quadros completos ainda");
        return;
    }

    // Quatro trechos que somam o caminho inteiro, cada um sob responsabilidade
    // de uma camada diferente: nossa, do driver, do sistema, e da placa.
    let mut total = Vec::with_capacity(reports.len());
    let mut simulation = Vec::with_capacity(reports.len());
    let mut driver = Vec::with_capacity(reports.len());
    let mut queue = Vec::with_capacity(reports.len());
    let mut gpu = Vec::with_capacity(reports.len());

    // O driver nem sempre preenche a marca de entrada. Quando não vem, o início
    // do quadro serve de origem — a diferença entre os dois é o punhado de
    // microssegundos que separa dormir de ler o controle.
    let mut from_input = 0usize;

    for report in &reports {
        let origin = if report.input_sample_time > 0 {
            from_input += 1;
            report.input_sample_time
        } else {
            report.sim_start_time
        };
        total.push(micros_to_ms(report.gpu_render_end_time.saturating_sub(origin)));
        simulation.push(micros_to_ms(
            report.sim_end_time.saturating_sub(report.sim_start_time),
        ));
        driver.push(micros_to_ms(
            report.driver_end_time.saturating_sub(report.driver_start_time),
        ));
        queue.push(micros_to_ms(
            report
                .os_render_queue_end_time
                .saturating_sub(report.os_render_queue_start_time),
        ));
        gpu.push(micros_to_ms(
            report.gpu_render_end_time.saturating_sub(report.gpu_render_start_time),
        ));
    }

    if total.is_empty() {
        println!("estado                      ligado, sem quadro medivel no relatorio");
        return;
    }

    /* CALIBRAÇÃO DA UNIDADE, PORQUE SUPOR SAIU ERRADO UMA VEZ.
     *
     * Os carimbos de tempo do relatório são inteiros de 64 bits, e a
     * documentação não é explícita sobre a régua. Podem ser ciclos do contador
     * de alta resolução ou microssegundos, e a diferença entre as duas leituras
     * é um fator de dez nesta máquina.
     *
     * O relatório traz um campo que JÁ vem em microssegundos por definição: o
     * tempo entre o fim de dois quadros consecutivos. Comparar a diferença dos
     * carimbos com esse campo resolve a dúvida com o próprio dado. */
    let mut ratios: Vec<f64> = Vec::new();
    for pair in reports.windows(2) {
        let delta = pair[1]
            .gpu_render_end_time
            .saturating_sub(pair[0].gpu_render_end_time);
        let declared = pair[1].gpu_frame_time_us;
        if delta > 0 && declared > 0 {
            ratios.push(delta as f64 / declared as f64);
        }
    }
    if !ratios.is_empty() {
        ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "unidade dos carimbos        {:.2} unidades por microssegundo",
            ratios[ratios.len() / 2]
        );
    }

    println!("marcacoes recusadas        {}", reflex.rejected_markers());
    println!("quadros no relatorio        {}", total.len());
    println!(
        "origem da medicao           {}",
        if from_input == total.len() {
            "marca de entrada".to_string()
        } else if from_input == 0 {
            "inicio do quadro (driver nao marcou a entrada)".to_string()
        } else {
            format!("{from_input} pela entrada, o resto pelo inicio do quadro")
        }
    );
    for (name, mut values) in [
        ("ate a placa terminar", total),
        ("  quadro inteiro*", simulation),
        ("  driver", driver),
        ("  fila do sistema", queue),
        ("  placa desenhando", gpu),
    ] {
        let stats = report(&mut values);
        println!(
            "{name:<28}mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms",
            stats.0, stats.1, stats.2
        );
    }

    /* O primeiro trecho NÃO é custo, e chamá-lo de "nosso trabalho" seria
     * mentira. Ele vai do início do quadro até a submissão, e quase tudo ali é
     * espera pelo painel: a linha "CPU por quadro" acima, medida do nosso lado,
     * dá pouco mais de um décimo de milissegundo para o mesmo trecho. A
     * diferença é orçamento não usado, de propósito.
     *
     * E é isso que a tabela prova sobre o Reflex: com a placa desenhando em um
     * microssegundo e a fila do sistema em trinta, não havia nada para ele
     * segurar. Ele está ligado, o driver aceita todas as marcações, e o ganho é
     * zero — porque o caminho já estava no piso antes dele. */
    println!("* quase tudo espera do painel, nao custo — ver 'CPU por quadro' acima");
}

/// O que dá para provar sobre a apresentação de dentro do próprio processo.
///
/// Não é o nome do modo: para cadeia de troca de janela comum não existe API
/// que o devolva, e isso está testado, não suposto. É o efeito. Se cada
/// apresentação apareceu numa atualização diferente do painel, ninguém segurou
/// quadro nenhum no caminho — que é a única coisa que o modo mudaria.
fn report_presentation(first: Option<(u32, u32)>, last: Option<(u32, u32)>) {
    println!("\n=== apresentacao ===");

    let (Some(first), Some(last)) = (first, last) else {
        println!("estatisticas                o driver nao devolveu contadores");
        return;
    };

    let presented = last.0.wrapping_sub(first.0);
    let refreshes = last.1.wrapping_sub(first.1);

    if presented == 0 {
        println!("estatisticas                janela curta demais para amostrar");
        return;
    }

    println!("apresentacoes na janela     {presented}");
    println!("atualizacoes do painel      {refreshes}");

    /* Uma atualização por apresentação é o teto físico com sincronia ligada.
     * Acima disso, o painel avançou sem quadro novo, o que significa que algo
     * segurou o quadro no caminho. É o efeito que o modo de apresentação
     * mudaria, e é o que dá para provar de dentro do processo. */
    let ratio = refreshes as f64 / presented as f64;
    println!("razao                       {ratio:.3} atualizacoes por apresentacao");
    println!(
        "veredito                    {}",
        if ratio <= 1.05 {
            "cada quadro pegou a propria atualizacao"
        } else {
            "quadros estao perdendo atualizacao"
        }
    );
    println!("nome do modo                so o PresentMon responde; nao ha API em processo");
}

/// O que o controle entregou, e quanto disso virou latência até a tela.
///
/// A taxa aqui é MEDIDA, não a da embalagem: é o intervalo real entre dois
/// relatórios consecutivos do dispositivo. É a única forma de saber se aquele
/// "1000 Hz" existe de fato.
fn report_input(stats: &input::Stats, queue: &input::EventQueue, latencies: &mut Vec<f64>) {
    let snapshot = stats.snapshot();

    println!("\n=== entrada ===");
    println!("origem                      {}", snapshot.source.label());

    if snapshot.reports == 0 {
        println!("relatorios                  nenhum — controle desconectado?");
        return;
    }

    println!("relatorios lidos            {}", snapshot.reports);
    println!(
        "taxa medida do dispositivo  {:.0} Hz | intervalo {:.3} ms (min {:.3} | max {:.3})",
        snapshot.mean_hz, snapshot.mean_ms, snapshot.min_ms, snapshot.max_ms
    );
    println!("eventos descartados         {}", queue.dropped());

    if latencies.is_empty() {
        println!("latencia ate a apresentacao nenhum evento chegou durante a medicao");
        return;
    }

    let latency = report(latencies);
    println!(
        "latencia ate a apresentacao mediana {:.3} ms | p95 {:.3} ms | pior {:.3} ms",
        latency.0, latency.1, latency.2
    );
}

/// Roda só a entrada, sem abrir janela, e conta o que o controle entrega.
///
/// Existe porque a pergunta "meu controle é mesmo de mil leituras por segundo?"
/// não se responde com a embalagem nem com o driver. Mova o analógico e os
/// botões durante a sondagem: o XInput só publica quando o estado muda, então
/// controle parado não gera relatório nenhum.
/// Mede SÓ a montagem da tela, repetida muitas vezes.
///
/// POR QUE ISOLAR: o tempo de CPU por quadro do laço real inclui as chamadas
/// ao DirectX, que atravessam o driver e trazem ruído de dezenas de por cento.
/// Comparar duas gerações de código através desse ruído é impossível: a
/// diferença entre duas execuções idênticas é maior que a diferença que se quer
/// detectar. Aqui só roda o que o compilador de fato gera, e a variação cai
/// para a casa dos nanossegundos.
///
/// Reporta o MÍNIMO além da mediana. Numa medição de código puro, o mínimo é a
/// estimativa mais honesta do custo verdadeiro: ele é o caso em que nada
/// externo interferiu. A mediana ainda carrega o que o sistema operacional
/// resolveu fazer no meio.
fn bench_layout(iterations: usize) -> windows::core::Result<()> {
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32;
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) } as f32;

    let (atlas, fonts) = build_atlas(width)?;
    let theme = Theme::omakade_dark();
    let lib = library::placeholder(PLACEHOLDER_GAMES);
    let order = lib.sorted_by_title();
    let ui = UiState::default();
    let visible = lib.filtered(&order, &ui.query, ui.mode);
    let mut arena = arena::Arena::with_capacity(ARENA_BYTES);

    // Aquece: a primeira passagem paga falta de página e cache frio, e incluí-la
    // na amostra deslocaria a mediana por um custo que só acontece uma vez.
    for _ in 0..64 {
        arena.reset();
        let _ = layout::build(
            &arena, MAX_QUADS, &theme, &atlas, &fonts, &lib, &visible, &ui, width, height,
        );
    }

    let mut samples: Vec<f64> = Vec::with_capacity(iterations);
    let mut quads = 0usize;

    for _ in 0..iterations {
        arena.reset();
        let start = input::qpc();
        let list = layout::build(
            &arena, MAX_QUADS, &theme, &atlas, &fonts, &lib, &visible, &ui, width, height,
        );
        let elapsed = input::qpc() - start;
        quads = list.map(|l| l.len()).unwrap_or(0);
        samples.push(input::ticks_to_ms(elapsed) * 1000.0);
    }

    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = samples[samples.len() / 2];
    let p95 = samples[(samples.len() as f64 * 0.95) as usize];

    println!("=== montagem da tela ({width}x{height}, {quads} retangulos) ===");
    println!("memoria do quadro           {}", arena.backing().label());
    println!("iteracoes                   {iterations}");
    println!(
        "por montagem                min {:.2} us | mediana {:.2} us | p95 {:.2} us",
        samples[0], median, p95
    );
    println!(
        "por retangulo               {:.2} ns",
        samples[0] * 1000.0 / quads.max(1) as f64
    );
    Ok(())
}

/// Roda o caminho completo de uma capa sobre arquivos de verdade: decodificar,
/// reduzir, comprimir, guardar, e medir o que saiu.
///
/// Existe porque o teste unitário usa imagem sintética, e imagem sintética não
/// tem o ruído de compressão com perda que uma capa baixada da internet tem.
/// Só um arquivo real diz se a qualidade se sustenta.
fn bench_covers(dir: &str) {
    covers::init_com();
    let cache = covers::Cache::open();

    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("nao consegui ler {dir}");
        return;
    };

    println!("=== capas ===");
    println!("cache                       {}", cache.root().display());

    let mut processed = 0usize;
    let mut decode_ms = 0f64;
    let mut encode_ms = 0f64;
    let mut quality: Vec<f64> = Vec::new();
    let mut source_bytes = 0usize;
    let mut sources: Vec<(String, Vec<u8>)> = Vec::new();

    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let is_image = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp"));
        if !is_image {
            continue;
        }

        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        source_bytes += bytes.len();

        let start = input::qpc();
        let Ok(rgba) = covers::decode_to_rgba(&bytes, covers::COVER_WIDTH, covers::COVER_HEIGHT)
        else {
            eprintln!("nao decodificou: {}", path.display());
            continue;
        };
        decode_ms += input::ticks_to_ms(input::qpc() - start);

        let start = input::qpc();
        let blocks = bc7::encode(
            &rgba,
            covers::COVER_WIDTH as usize,
            covers::COVER_HEIGHT as usize,
        );
        encode_ms += input::ticks_to_ms(input::qpc() - start);

        // A qualidade é medida contra a imagem JÁ reduzida, não contra o
        // arquivo original: o que se quer saber é quanto a COMPRESSÃO tirou, e
        // não quanto a redução tirou. Misturar as duas perdas num número só
        // esconderia qual delas é a cara.
        let back = bc7::decode(
            &blocks,
            covers::COVER_WIDTH as usize,
            covers::COVER_HEIGHT as usize,
        );
        quality.push(bc7::psnr(&rgba, &back));

        let key = path.to_string_lossy().to_string();
        if let Err(error) = cache.put(&key, &blocks) {
            eprintln!("nao gravou o cache: {error}");
        }
        sources.push((key, bytes));
        processed += 1;
    }

    if processed == 0 {
        println!("nenhuma imagem em {dir}");
        return;
    }

    quality.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let compressed = processed * covers::COVER_BYTES;

    println!("imagens                     {processed}");
    println!(
        "decodificar e reduzir       {:.1} ms por capa",
        decode_ms / processed as f64
    );
    println!(
        "comprimir                   {:.1} ms por capa",
        encode_ms / processed as f64
    );
    println!(
        "qualidade                   {:.1} dB pior | {:.1} dB mediana",
        quality[0],
        quality[quality.len() / 2]
    );
    println!(
        "tamanho                     {} KB na origem -> {} KB em BC7",
        source_bytes / 1024,
        compressed / 1024
    );
    println!(
        "contra RGBA sem comprimir   {} KB, ou {:.0}% do que seria",
        processed * (covers::COVER_WIDTH * covers::COVER_HEIGHT * 4) as usize / 1024,
        100.0 / 4.0
    );

    // O mesmo trabalho, agora dividido pelos núcleos. É este o caminho que a
    // primeira execução vai usar de verdade.
    let start = input::qpc();
    let done = covers::prepare_many(&sources, |_, _| {});
    let parallel_ms = input::ticks_to_ms(input::qpc() - start);

    println!(
        "em paralelo                 {done} capas em {parallel_ms:.0} ms, ou {:.1} ms por capa",
        parallel_ms / done.max(1) as f64
    );
    println!(
        "ganho                       {:.1}x sobre uma thread so",
        (decode_ms + encode_ms) / parallel_ms.max(0.001)
    );
}

fn probe_input(seconds: u64) {
    let queue = input::EventQueue::new();
    let stats = input::Stats::new();
    let thread = input::spawn(queue.clone(), stats.clone());

    println!("sondando a entrada por {seconds}s — MEXA no analogico e nos botoes");
    println!("(o XInput so publica quando o estado muda: controle parado nao gera relatorio)");

    let start = std::time::Instant::now();
    let deadline = start + std::time::Duration::from_secs(seconds);
    let mut events = 0u64;
    let mut tick = 0u64;

    while std::time::Instant::now() < deadline {
        while queue.pop().is_some() {
            events += 1;
        }
        // Um sinal por segundo, para quem está mexendo saber que está valendo.
        let elapsed = start.elapsed().as_secs();
        if elapsed > tick {
            tick = elapsed;
            println!("  {tick}s  {} relatorios", stats.reports());
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }

    thread.signal();
    report_input(&stats, &queue, &mut Vec::new());
    println!("eventos de navegacao        {events}");
}

fn report(values: &mut Vec<f64>) -> (f64, f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (
        values[values.len() / 2],
        values[((values.len() as f64 * 0.95) as usize).min(values.len() - 1)],
        *values.last().unwrap(),
    )
}

unsafe fn create_upload_buffer(
    device: &ID3D12Device,
    bytes: u64,
) -> windows::core::Result<ID3D12Resource> {
    let mut buffer: Option<ID3D12Resource> = None;
    device.CreateCommittedResource(
        &D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_UPLOAD,
            ..Default::default()
        },
        D3D12_HEAP_FLAG_NONE,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        },
        D3D12_RESOURCE_STATE_GENERIC_READ,
        None,
        &mut buffer,
    )?;
    Ok(buffer.unwrap())
}

unsafe fn create_readback_buffer(
    device: &ID3D12Device,
    bytes: u64,
) -> windows::core::Result<ID3D12Resource> {
    let mut buffer: Option<ID3D12Resource> = None;
    device.CreateCommittedResource(
        &D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_READBACK,
            ..Default::default()
        },
        D3D12_HEAP_FLAG_NONE,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        },
        D3D12_RESOURCE_STATE_COPY_DEST,
        None,
        &mut buffer,
    )?;
    Ok(buffer.unwrap())
}

/// Grava a captura como BMP de 32 bits, de baixo para cima.
///
/// BMP e não PNG porque não há compressão a escrever: são trinta linhas de
/// cabeçalho contra uma dependência inteira, para um arquivo que só existe
/// para conferência.
fn write_bmp(
    path: &str,
    pixels: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
) -> std::io::Result<()> {
    use std::io::Write;

    let data_bytes = width * height * 4;
    let mut out = Vec::with_capacity(122 + data_bytes);

    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((122 + data_bytes) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&122u32.to_le_bytes());

    // BITMAPV4HEADER: é o cabeçalho que carrega máscaras de canal, e sem ele o
    // canal alfa fica à mercê de quem abrir o arquivo.
    out.extend_from_slice(&108u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
    out.extend_from_slice(&(data_bytes as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x00ff_0000u32.to_le_bytes()); // vermelho
    out.extend_from_slice(&0x0000_ff00u32.to_le_bytes()); // verde
    out.extend_from_slice(&0x0000_00ffu32.to_le_bytes()); // azul
    out.extend_from_slice(&0xff00_0000u32.to_le_bytes()); // alfa
    out.extend_from_slice(&0x7352_4742u32.to_le_bytes()); // "sRGB"
    out.extend_from_slice(&[0u8; 48]);

    // O alvo é RGBA e o BMP quer BGRA; e o arquivo é de baixo para cima.
    for y in (0..height).rev() {
        let row = &pixels[y * pitch..y * pitch + width * 4];
        for pixel in row.chunks_exact(4) {
            out.push(pixel[2]);
            out.push(pixel[1]);
            out.push(pixel[0]);
            out.push(255);
        }
    }

    std::fs::File::create(path)?.write_all(&out)
}

unsafe fn barrier(
    resource: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: std::mem::ManuallyDrop::new(Some(resource.clone())),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

/// O descritor do pipeline guarda a assinatura sem tomar posse; o objeto vive
/// mais que a chamada, então emprestar o ponteiro aqui é seguro.
unsafe fn borrow_root(
    signature: &ID3D12RootSignature,
) -> std::mem::ManuallyDrop<Option<ID3D12RootSignature>> {
    transmute::<_, std::mem::ManuallyDrop<Option<ID3D12RootSignature>>>(signature.clone())
}
