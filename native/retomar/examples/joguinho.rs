//! Um jogo de mentira para provar o quick resume sem jogo nenhum: enche a RAM e a placa com contas
//! que só ele sabe refazer, desenha sem parar, e confere tudo a cada volta.
//!
//! ```text
//! joguinho <MB na placa> <MB de RAM> [segundos] [nvidia]
//! ```
//! Usa o vídeo integrado, a não ser que se peça a NVIDIA. Cada linha que sai:
//! `quadro=1234 ram=ok placa=ok ms=16`. Sai com 1 se alguma coisa voltou diferente. Aberto por quem não
//! recolhe a saída (o teste da sessão, no Matrix), escreve em `%JOGUINHO_DIARIO%\<nome dele>.txt`.
#![windows_subsystem = "windows"]
use std::{io::Write, time::Instant};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::D3D_FEATURE_LEVEL_11_0, Direct3D12::*, Dxgi::{Common::*, *}}, System::{Diagnostics::Debug::*, LibraryLoader::*, Threading::*}, UI::WindowsAndMessaging::*}};

const PEDACO: u64 = 32 << 20;
/// O que tem que haver na posição `i` do pedaço `k`: metade repete muito, metade não comprime.
fn conta(k: u64, i: u64) -> u64 {
    if i & 0x1FFFF < 0x10000 { return k << 32 | i >> 9; }
    let mut x = (k << 40 ^ i).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x.wrapping_mul(0xBF58_476D_1CE4_E5B9)
}
fn enche(v: &mut [u64], k: u64) { for (i, p) in v.iter_mut().enumerate() { *p = conta(k, i as u64); } }
fn certo(v: &[u64], k: u64) -> bool { v.iter().enumerate().all(|(i, p)| *p == conta(k, i as u64)) }

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_DESTROY { PostQuitMessage(0); return LRESULT(0); }
    DefWindowProcW(h, m, w, l)
}
/// Se ele cair, de onde: o módulo e a posição, e o que a pilha tinha.
unsafe extern "system" fn queda(e: *const EXCEPTION_POINTERS) -> i32 {
    let (r, c) = (&*(*e).ExceptionRecord, &*(*e).ContextRecord);
    let onde = |a: u64| {
        let (mut m, mut n) = (HMODULE::default(), [0u16; 260]);
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(a as *const u16), &mut m).ok()?;
        let k = GetModuleFileNameW(m, &mut n) as usize;
        Some(format!("{}+{:#x}", String::from_utf16_lossy(&n[..k]).rsplit('\\').next().unwrap_or("?"), a - m.0 as u64))
    };
    println!("QUEDA {:#x} em {} ({:#x}, {:#x}) tarefa {}", r.ExceptionCode.0, onde(c.Rip).unwrap_or_else(|| format!("{:#x}", c.Rip)), r.ExceptionInformation[0], r.ExceptionInformation[1], GetCurrentThreadId());
    let pilha = std::slice::from_raw_parts(c.Rsp as *const u64, 150);
    println!("PILHA {}", pilha.iter().filter_map(|a| onde(*a)).take(16).collect::<Vec<_>>().join(" "));
    let _ = std::io::stdout().flush();
    1
}
struct Espera { fila: ID3D12CommandQueue, cerca: ID3D12Fence, n: u64, aviso: HANDLE }
impl Espera {
    unsafe fn tudo(&mut self) -> Result<()> {
        self.n += 1;
        self.fila.Signal(&self.cerca, self.n)?;
        self.cerca.SetEventOnCompletion(self.n, self.aviso)?;
        WaitForSingleObject(self.aviso, INFINITE);
        Ok(())
    }
}
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: u64| a.get(i).and_then(|t| t.parse().ok()).unwrap_or(d);
    let (mb_placa, mb_ram, prazo) = (n(1, 256), n(2, 512), n(3, 600));
    let quer = if a.iter().any(|t| t == "nvidia") { 0x10DE } else { 0x1002 };
    unsafe { SetUnhandledExceptionFilter(Some(queda)); }
    if let Some(d) = std::env::var_os("JOGUINHO_DIARIO") {
        use std::os::windows::io::IntoRawHandle;
        let nome = std::env::current_exe().unwrap().with_extension("txt");
        let f = std::fs::File::create(std::path::Path::new(&d).join(nome.file_name().unwrap())).unwrap();
        unsafe { windows::Win32::System::Console::SetStdHandle(windows::Win32::System::Console::STD_OUTPUT_HANDLE, HANDLE(f.into_raw_handle()))?; }
    }
    // A abertura que todo jogo tem: a peça precisa chegar antes da placa.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    unsafe {
        let fabrica: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let placa = (0..).map_while(|i| fabrica.EnumAdapters1(i).ok()).find(|p| p.GetDesc1().is_ok_and(|d| d.VendorId == quer)).expect("sem a placa pedida");
        let mut dev: Option<ID3D12Device> = None;
        D3D12CreateDevice(&placa, D3D_FEATURE_LEVEL_11_0, &mut dev)?;
        let dev = dev.unwrap();
        let fila: ID3D12CommandQueue = dev.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default())?;
        let modulo = GetModuleHandleW(None)?;
        let classe = w!("MatrixJoguinho");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(janela), hInstance: modulo.into(), lpszClassName: classe, ..Default::default() });
        // Sem tomar o foco de quem está usando o PC.
        let h = CreateWindowExW(WS_EX_NOACTIVATE, classe, w!("Joguinho do quick resume"), WS_OVERLAPPEDWINDOW, 40, 40, 480, 300, None, None, modulo, None)?;
        // E atrás das janelas dela.
        SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        let d = DXGI_SWAP_CHAIN_DESC1 {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, ..Default::default()
        };
        let tela: IDXGISwapChain3 = fabrica.CreateSwapChainForHwnd(&fila, h, &d, None, None)?.cast()?;
        let rtv: ID3D12DescriptorHeap = dev.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 2, ..Default::default() })?;
        let passo = dev.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
        let alvo = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv.GetCPUDescriptorHandleForHeapStart().ptr + i * passo };
        let fundos: Vec<ID3D12Resource> = (0..2).map(|i| { let r: ID3D12Resource = tela.GetBuffer(i).unwrap(); dev.CreateRenderTargetView(&r, None, alvo(i as usize)); r }).collect();
        let mandante: ID3D12CommandAllocator = dev.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let lista: ID3D12GraphicsCommandList = dev.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &mandante, None)?;
        lista.Close()?;
        let mut espera = Espera { cerca: dev.CreateFence(0, D3D12_FENCE_FLAG_NONE)?, fila: fila.clone(), n: 0, aviso: CreateEventW(None, false, false, None)? };

        let novo = |tipo, estado| -> Result<ID3D12Resource> {
            let mut r = None;
            let d = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: PEDACO, Height: 1, DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ..Default::default() };
            dev.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: tipo, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &d, estado, None, &mut r)?;
            Ok(r.unwrap())
        };
        let ver = |r: &ID3D12Resource| -> Result<&'static mut [u64]> {
            let mut p = std::ptr::null_mut();
            r.Map(0, None, Some(&mut p))?;
            Ok(std::slice::from_raw_parts_mut(p.cast(), PEDACO as usize / 8))
        };
        let copia = |para: &ID3D12Resource, de: &ID3D12Resource, espera: &mut Espera| -> Result<()> {
            mandante.Reset()?;
            lista.Reset(&mandante, None)?;
            lista.CopyResource(para, de);
            lista.Close()?;
            fila.ExecuteCommandLists(&[Some(lista.cast()?)]);
            espera.tudo()
        };
        // Um buffer de envio que o jogo nunca solta (memória que a placa também lê), e a volta.
        let (envio, volta) = (novo(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ)?, novo(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST)?);
        let (ve_envio, ve_volta) = (ver(&envio)?, ver(&volta)?);
        let mut na_placa = Vec::new();
        for k in 0..mb_placa / (PEDACO >> 20) {
            let r = novo(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON)?;
            enche(ve_envio, k + 1000);
            copia(&r, &envio, &mut espera)?;
            na_placa.push(r);
        }
        let mut ram: Vec<Vec<u64>> = (0..mb_ram / (PEDACO >> 20)).map(|k| { let mut v = vec![0u64; PEDACO as usize / 8]; enche(&mut v, k); v }).collect();
        let (ini, mut quadro, mut ruim, mut quando) = (Instant::now(), 0u64, false, Instant::now());
        let mut m = MSG::default();
        while ini.elapsed().as_secs() < prazo {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT { return Ok(()); }
                DispatchMessageW(&m);
            }
            let i = tela.GetCurrentBackBufferIndex() as usize;
            let muda = |antes, depois| D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION, Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: D3D12_RESOURCE_BARRIER_0 { Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: std::mem::transmute_copy(&fundos[i]), Subresource: u32::MAX, StateBefore: antes, StateAfter: depois }) },
            };
            mandante.Reset()?;
            lista.Reset(&mandante, None)?;
            lista.ResourceBarrier(&[muda(D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
            let c = (quadro % 240) as f32 / 240.0;
            lista.ClearRenderTargetView(alvo(i), &[c, 0.2, 1.0 - c, 1.0], None);
            lista.ResourceBarrier(&[muda(D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT)]);
            lista.Close()?;
            fila.ExecuteCommandLists(&[Some(lista.cast()?)]);
            tela.Present(1, DXGI_PRESENT(0)).ok()?;
            espera.tudo()?;
            quadro += 1;
            // A cada quadro muda um pedaço da RAM, como um jogo faz.
            if let Some(v) = ram.first_mut() { v[0] = quadro; }
            if quando.elapsed().as_millis() < 1500 { continue; }
            let t = Instant::now();
            let boa_ram = ram.iter().enumerate().all(|(k, v)| {
                let pula = usize::from(k == 0);
                v[pula..].iter().enumerate().all(|(i, p)| *p == conta(k as u64, (i + pula) as u64)) && (k != 0 || v[0] == quadro)
            });
            let mut boa_placa = true;
            for (k, r) in na_placa.iter().enumerate() {
                copia(&volta, r, &mut espera)?;
                boa_placa &= certo(ve_volta, k as u64 + 1000);
            }
            let s = |b| if b { "ok" } else { "RUIM" };
            println!("quadro={quadro} ram={} placa={} ms={}", s(boa_ram), s(boa_placa), t.elapsed().as_millis());
            let _ = std::io::stdout().flush();
            ruim |= !boa_ram || !boa_placa;
            quando = Instant::now();
        }
        std::process::exit(i32::from(ruim));
    }
}
