//! Uma janela transparente por cima do jogo, desenhada pela placa e entregue ao
//! Windows como imagem pronta (`UpdateLayeredWindow`).
//!
//! POR QUE NÃO UMA SWAP CHAIN DE COMPOSIÇÃO: neste Windows (build 26300), depois que
//! a janela principal apresenta um quadro, o primeiro `Present` de uma swap chain de
//! composição NO MESMO PROCESSO derruba o dispositivo com `DXGI_ERROR_ACCESS_DENIED` —
//! com a NVIDIA e com o WARP, em fila própria, com DirectComposition velho ou novo.
//! Reproduzido numa sonda de cem linhas, fora da Vitrine. A notificação de conquista
//! e o EasyFPS usavam essa receita e derrubavam a Vitrine no meio do jogo.
//!
//! A JANELA EM CAMADAS NÃO PASSA POR LÁ: a placa desenha numa textura comum, a cópia
//! volta para a memória (uma notificação tem ~280 KB) e o Windows recebe os pixels
//! com transparência por pixel. O pipeline já mistura em alfa pré-multiplicado, que é
//! o que a janela em camadas pede; só o vermelho e o azul trocam de lugar.
use crate::layout::Quad;
use windows::core::{Interface, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D12::*, Dxgi::Common::*, Gdi::*};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub struct Camada {
    pub hwnd: HWND,
    queue: ID3D12CommandQueue,
    pipeline: ID3D12PipelineState,
    root: ID3D12RootSignature,
    heap: ID3D12DescriptorHeap,
    alvo: ID3D12Resource,
    leitura: ID3D12Resource,
    pitch: u32,
    rtvs: ID3D12DescriptorHeap,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    buffer: ID3D12Resource,
    mapped: *mut Quad,
    capacidade: usize,
    fence: ID3D12Fence,
    event: HANDLE,
    serial: u64,
    dc: HDC,
    dib: HBITMAP,
    antigo: HGDIOBJ,
    bits: *mut u8,
    pub width: u32,
    pub height: u32,
    pub visivel: bool,
}

impl Drop for Camada {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            self.buffer.Unmap(0, None);
            let _ = CloseHandle(self.event);
            SelectObject(self.dc, self.antigo);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.dc);
        }
    }
}

static TELA_DO_JOGO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// A tela onde o jogo aberto está (ou nenhuma): é nela que as camadas aparecem.
pub fn tela_do_jogo(tela: Option<HMONITOR>) {
    TELA_DO_JOGO.store(tela.map_or(0, |t| t.0 as usize), std::sync::atomic::Ordering::Release);
}

impl Camada {
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn new(
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        pipeline: &ID3D12PipelineState,
        root: &ID3D12RootSignature,
        heap: &ID3D12DescriptorHeap,
        classe: PCWSTR,
        titulo: PCWSTR,
        width: u32,
        height: u32,
        capacidade: usize,
    ) -> Result<Self> {
        let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: classe, ..Default::default() });
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
            classe, titulo, WS_POPUP, 0, 0, width as i32, height as i32, None, None, instance, None,
        )?;
        // A textura onde a placa desenha.
        let mut alvo: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: width as u64,
                Height: height,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                ..Default::default()
            },
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            None,
            &mut alvo,
        )?;
        let alvo = alvo.unwrap();
        let pitch = (width * 4).div_ceil(256) * 256;
        let leitura = crate::create_readback_buffer(device, pitch as u64 * height as u64)?;
        let rtvs: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default()
        })?;
        device.CreateRenderTargetView(&alvo, None, rtvs.GetCPUDescriptorHandleForHeapStart());
        let allocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, pipeline)?;
        list.Close()?;
        let buffer = crate::create_upload_buffer(device, (capacidade * std::mem::size_of::<Quad>()) as u64)?;
        let mut mapped = std::ptr::null_mut();
        buffer.Map(0, None, Some(&mut mapped))?;
        // A imagem que o Windows recebe: 32 bits, de cima para baixo.
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let antigo = SelectObject(dc, dib);
        Ok(Self {
            hwnd, queue: queue.clone(), pipeline: pipeline.clone(), root: root.clone(), heap: heap.clone(),
            alvo, leitura, pitch, rtvs, allocator, list, buffer, mapped: mapped.cast(), capacidade,
            fence: device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?, event: CreateEventW(None, false, false, None)?, serial: 0,
            dc, dib, antigo, bits: bits.cast(), width, height, visivel: false,
        })
    }

    /// Grava e executa `f` na fila, esperando terminar (o envio de um ícone, por exemplo).
    pub unsafe fn preparar(&mut self, f: impl FnOnce(&ID3D12GraphicsCommandList)) -> Result<()> {
        self.allocator.Reset()?;
        self.list.Reset(&self.allocator, &self.pipeline)?;
        f(&self.list);
        self.list.Close()?;
        self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
        self.esperar()
    }

    unsafe fn esperar(&mut self) -> Result<()> {
        self.serial += 1;
        self.queue.Signal(&self.fence, self.serial)?;
        if self.fence.GetCompletedValue() < self.serial {
            self.fence.SetEventOnCompletion(self.serial, self.event)?;
            if WaitForSingleObject(self.event, 2000) != WAIT_OBJECT_0 {
                return Err(windows::core::Error::new(windows::core::HRESULT(0x800705B4_u32 as i32), "a placa não terminou a camada"));
            }
        }
        Ok(())
    }

    /// Desenha `quads` e põe a janela em (`x`, `y`) da tela.
    pub unsafe fn mostrar(&mut self, quads: &[Quad], x: i32, y: i32) -> Result<()> {
        let n = quads.len().min(self.capacidade);
        std::ptr::copy_nonoverlapping(quads.as_ptr(), self.mapped, n);
        self.allocator.Reset()?;
        self.list.Reset(&self.allocator, &self.pipeline)?;
        let rtv = self.rtvs.GetCPUDescriptorHandleForHeapStart();
        self.list.OMSetRenderTargets(1, Some(&rtv), false, None);
        self.list.ClearRenderTargetView(rtv, &[0.0; 4], None);
        self.list.SetGraphicsRootSignature(&self.root);
        self.list.SetDescriptorHeaps(&[Some(self.heap.clone())]);
        self.list.SetGraphicsRootDescriptorTable(1, self.heap.GetGPUDescriptorHandleForHeapStart());
        let constants = [self.width as f32, self.height as f32, 0.0, self.height as f32, 0.0, 0.0, 0.0, 0.0];
        self.list.SetGraphicsRoot32BitConstants(0, 8, constants.as_ptr().cast(), 0);
        self.list.RSSetViewports(&[D3D12_VIEWPORT { Width: self.width as f32, Height: self.height as f32, MaxDepth: 1.0, ..Default::default() }]);
        self.list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: self.width as i32, bottom: self.height as i32 }]);
        self.list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.list.IASetVertexBuffers(0, Some(&[D3D12_VERTEX_BUFFER_VIEW {
            BufferLocation: self.buffer.GetGPUVirtualAddress(),
            SizeInBytes: (n * std::mem::size_of::<Quad>()) as u32,
            StrideInBytes: std::mem::size_of::<Quad>() as u32,
        }]));
        if n > 0 {
            self.list.DrawInstanced(6, n as u32, 0, 0);
        }
        // De volta para a memória.
        self.list.ResourceBarrier(&[crate::barrier(&self.alvo, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        let destino = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(self.leitura.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM, Width: self.width, Height: self.height, Depth: 1, RowPitch: self.pitch,
                    },
                },
            },
        };
        let origem = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(self.alvo.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        self.list.CopyTextureRegion(&destino, 0, 0, 0, &origem, None);
        self.list.ResourceBarrier(&[crate::barrier(&self.alvo, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        self.list.Close()?;
        self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
        self.esperar()?;
        // RGBA pré-multiplicado → BGRA pré-multiplicado.
        let mut dados = std::ptr::null_mut();
        self.leitura.Map(0, Some(&D3D12_RANGE { Begin: 0, End: self.pitch as usize * self.height as usize }), Some(&mut dados))?;
        let origem = dados as *const u8;
        let linha = self.width as usize * 4;
        for y in 0..self.height as usize {
            let de = std::slice::from_raw_parts(origem.add(y * self.pitch as usize), linha);
            let para = std::slice::from_raw_parts_mut(self.bits.add(y * linha), linha);
            for (d, o) in para.chunks_exact_mut(4).zip(de.chunks_exact(4)) {
                d[0] = o[2];
                d[1] = o[1];
                d[2] = o[0];
                d[3] = o[3];
            }
        }
        self.leitura.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
        let tamanho = SIZE { cx: self.width as i32, cy: self.height as i32 };
        let ponto = POINT { x, y };
        let zero = POINT { x: 0, y: 0 };
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        UpdateLayeredWindow(self.hwnd, None, Some(&ponto), Some(&tamanho), self.dc, Some(&zero), COLORREF(0), Some(&mistura), ULW_ALPHA)?;
        if !self.visivel {
            SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, self.width as i32, self.height as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
            self.visivel = true;
        }
        Ok(())
    }

    /// Volta para a frente das outras janelas "sempre por cima", sem foco.
    pub fn reafirmar(&self) {
        if self.visivel {
            unsafe {
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
        }
    }

    pub fn esconder(&mut self) {
        if self.visivel {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visivel = false;
        }
    }

    /// O canto de baixo à direita (ou de cima à esquerda) do monitor do jogo, para a janela.
    pub fn canto(&self, baixo_direita: bool, margem: i32) -> (i32, i32) {
        unsafe {
            /* NA TELA DO JOGO, e não na da janela com o foco. Com o jogo na TV sem o foco (o
             * foco é de quem está no monitor), o EasyFPS e os avisos de conquista iam
             * parar no monitor, em cima do trabalho da outra pessoa. */
            let do_jogo = HMONITOR(TELA_DO_JOGO.load(std::sync::atomic::Ordering::Acquire) as *mut _);
            let monitor = if do_jogo.0.is_null() { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) } else { do_jogo };
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            // A tela do jogo acabou de desligar: na principal, e não fora de todas.
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut info);
            }
            if baixo_direita {
                (info.rcMonitor.right - self.width as i32 - margem, info.rcMonitor.bottom - self.height as i32 - margem)
            } else {
                (info.rcMonitor.left + margem, info.rcMonitor.top + margem)
            }
        }
    }

    /// Na borda direita, na altura do meio, da mesma tela que `canto` escolhe: o lugar de
    /// um aviso que pede resposta (o do Firewall), ao lado do diálogo do Windows, que fica
    /// no centro.
    pub fn meio_direita(&self, margem: i32) -> (i32, i32) {
        let (direita, baixo) = self.canto(true, 0);
        let (_, topo) = self.canto(false, 0);
        let altura_tela = baixo + self.height as i32 - topo;
        (direita - margem, topo + (altura_tela - self.height as i32) / 2)
    }
}
