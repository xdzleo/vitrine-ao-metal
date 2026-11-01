//! A small DX12 surface above the game, with no activation or input interception.
//! Hydra's default notification: #121212, 64px art, 320px expanded card, 4 seconds.
use std::{collections::VecDeque, time::{Duration, Instant}};
use windows::{core::{Interface, Result}, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D12::*, DirectComposition::*, Dxgi::{*, Common::*}}, System::Threading::*, UI::WindowsAndMessaging::*}};
use crate::{achievement_watch::Earned, layout::{Quad, QuadList, Fonts}, text::Atlas, theme::{rgb, alpha}};

struct Active { shown: bool, earned: Earned, started: Instant, changed: bool, icon: i32, next_icon: Instant }
pub struct Overlay {
    _art: crate::cover_array::CoverArray,
    hwnd: HWND, swap: IDXGISwapChain3, _composition: IDCompositionDevice,
    _target: IDCompositionTarget, _visual: IDCompositionVisual,
    device: ID3D12Device, queue: ID3D12CommandQueue, pipeline: ID3D12PipelineState,
    root: ID3D12RootSignature, heap: ID3D12DescriptorHeap,
    targets: Vec<ID3D12Resource>, rtvs: ID3D12DescriptorHeap,
    allocator: ID3D12CommandAllocator, list: ID3D12GraphicsCommandList,
    buffer: ID3D12Resource, mapped: *mut Quad,
    fence: ID3D12Fence, event: HANDLE, serial: u64,
    width: u32, height: u32, scale: f32,
    current: Option<Active>, pending: VecDeque<Earned>, seen: std::collections::HashSet<String>,
    last_frame: Instant,
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg { WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize), WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, w, l) }
}
impl Overlay {
    pub unsafe fn new(device: &ID3D12Device, queue: &ID3D12CommandQueue, pipeline: &ID3D12PipelineState,
        root: &ID3D12RootSignature, heap: &ID3D12DescriptorHeap, scale: f32) -> Result<Self> {
        let class = windows::core::w!("Vitrine.AchievementOverlay");
        let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc:Some(proc), hInstance:instance.into(), lpszClassName:class, ..Default::default() });
        let width = (360.0*scale).round() as u32; let height = (140.0*scale).round() as u32;
        let hwnd = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
            class, windows::core::w!("Conquista desbloqueada"), WS_POPUP, 0,0,width as i32,height as i32,None,None,instance,None)?;
        let art_cache = crate::covers::Cache::sized(crate::covers::Cache::icons().root().join("notification-theme-v1"),512*256);
        if art_cache.get("notification-theme-v1").is_none() {
            art_cache.put("notification-theme-v1",include_bytes!("../assets/notifications/notification-art.bc7"))
                .map_err(|_|windows::core::Error::from_win32())?;
        }
        let descriptor = D3D12_CPU_DESCRIPTOR_HANDLE { ptr:heap.GetCPUDescriptorHandleForHeapStart().ptr
            + 7*device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize };
        let mut art = crate::cover_array::CoverArray::fixed(device,descriptor,1,512,256)?;
        art.preload_all(device,queue,&art_cache)?;
        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let swap: IDXGISwapChain3 = factory.CreateSwapChainForComposition(queue, &DXGI_SWAP_CHAIN_DESC1 {
            Width:width, Height:height, Format:DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count:1, Quality:0 }, BufferUsage:DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount:2, SwapEffect:DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, Scaling:DXGI_SCALING_STRETCH,
            AlphaMode:DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
        }, None)?.cast()?;
        let composition: IDCompositionDevice = DCompositionCreateDevice(None::<&IDXGIDevice>)?;
        let target = composition.CreateTargetForHwnd(hwnd, true)?;
        let visual = composition.CreateVisual()?; visual.SetContent(&swap)?; target.SetRoot(&visual)?; composition.Commit()?;
        let rtvs: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type:D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors:2, ..Default::default()
        })?;
        let start = rtvs.GetCPUDescriptorHandleForHeapStart();
        let stride = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
        let mut targets = Vec::new();
        for i in 0..2 { let buffer: ID3D12Resource = swap.GetBuffer(i)?;
            device.CreateRenderTargetView(&buffer,None,D3D12_CPU_DESCRIPTOR_HANDLE { ptr:start.ptr+i as usize*stride }); targets.push(buffer); }
        let allocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,&allocator,pipeline)?; list.Close()?;
        let buffer = crate::create_upload_buffer(device, 2048*std::mem::size_of::<Quad>() as u64)?;
        let mut mapped = std::ptr::null_mut(); buffer.Map(0,None,Some(&mut mapped))?;
        Ok(Self { _art:art, hwnd, swap, _composition:composition, _target:target, _visual:visual, device:device.clone(), queue:queue.clone(),
            pipeline:pipeline.clone(), root:root.clone(), heap:heap.clone(), targets, rtvs, allocator, list, buffer, mapped:mapped.cast(),
            fence:device.CreateFence(0,D3D12_FENCE_FLAG_NONE)?, event:CreateEventW(None,false,false,None)?, serial:0,
            width,height,scale,current:None,pending:VecDeque::new(),seen:Default::default(),last_frame:Instant::now() })
    }
    pub fn push(&mut self, earned: Earned) {
        if let Some(active) = self.current.as_mut().filter(|a|a.earned.key == earned.key) {
            if earned.xbox_confirmed && !active.earned.xbox_confirmed { active.earned = earned; active.changed = true; }
            return;
        }
        if let Some(pending) = self.pending.iter_mut().find(|a|a.key == earned.key) { *pending = earned; return; }
        if self.seen.contains(&earned.key) && !earned.xbox_confirmed { return; }
        self.seen.insert(earned.key.clone());
        self.pending.push_back(earned);
    }
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        next_frame(self.current.as_ref(), !self.pending.is_empty(), self.last_frame, now)
    }

    pub unsafe fn tick(&mut self, atlas: &Atlas, fonts: &Fonts, icons: &mut crate::cover_array::CoverArray,
        cache: &crate::covers::Cache) -> Result<bool> {
        let mut started = false;
        if self.current.as_ref().is_some_and(|a|a.shown && a.started.elapsed() >= Duration::from_millis(4450)) {
            self.current = None; let _ = ShowWindow(self.hwnd,SW_HIDE);
        }
        if self.current.is_none() {
            if let Some(earned) = self.pending.pop_front() {
                self.current = Some(Active { shown: false, earned, started:Instant::now(),changed:true,icon:-1,next_icon:Instant::now() });

            } else { return Ok(false); }
        }
        let active = self.current.as_mut().unwrap();
        if !active.shown && active.started.elapsed() >= Duration::from_secs(15) {
            // A missing provider image is not replaced by unrelated artwork.
            eprintln!("conquista sem imagem disponivel: {}",active.earned.key); self.current = None; return Ok(false);
        }
        let mut t = active.started.elapsed().as_secs_f32();
        let animated = t<1.4 || t>=4.0;
        let mut upload = false;
        if active.icon < 0 && !active.earned.icon_url.is_empty() && Instant::now() >= active.next_icon {
            icons.grow_to(&self.device, icons.resident_count() as u32 + 1)?;
            upload = icons.prioritize(cache, &active.earned.icon_url);
            active.icon = icons.slice_of(&active.earned.icon_url);
            active.next_icon = Instant::now()+Duration::from_millis(500);
            active.changed |= active.icon >= 0 || upload;
        }
        if !active.shown && active.icon < 0 && !upload { return Ok(false); }
        if !active.changed && !(animated && self.last_frame.elapsed() >= Duration::from_millis(16)) { return Ok(started); }
        active.changed = false;
        self.allocator.Reset()?; self.list.Reset(&self.allocator,&self.pipeline)?;
        if upload { icons.flush(&self.list); active.icon = icons.slice_of(&active.earned.icon_url); }
        if !active.shown { active.shown = true; active.started = Instant::now(); started = true; t = 0.0; }
        let mut quads = [Quad::default(); 2048];
        let mut list = QuadList::new(&mut quads);
        draw(&mut list,atlas,fonts,&active.earned,active.icon,t,self.scale);
        std::ptr::copy_nonoverlapping(list.as_slice().as_ptr(),self.mapped,list.len());
        let index = self.swap.GetCurrentBackBufferIndex() as usize;
        let buffer = &self.targets[index];
        self.list.ResourceBarrier(&[crate::barrier(buffer,D3D12_RESOURCE_STATE_PRESENT,D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        let rtv = D3D12_CPU_DESCRIPTOR_HANDLE { ptr:self.rtvs.GetCPUDescriptorHandleForHeapStart().ptr + index*self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize };
        self.list.OMSetRenderTargets(1,Some(&rtv),false,None); self.list.ClearRenderTargetView(rtv,&[0.0;4],None);
        self.list.SetGraphicsRootSignature(&self.root); self.list.SetDescriptorHeaps(&[Some(self.heap.clone())]);
        self.list.SetGraphicsRootDescriptorTable(1,self.heap.GetGPUDescriptorHandleForHeapStart());
        let constants = [self.width as f32,self.height as f32,0.0,self.height as f32,0.0,0.0,0.0,0.0];
        self.list.SetGraphicsRoot32BitConstants(0,8,constants.as_ptr().cast(),0);
        self.list.RSSetViewports(&[D3D12_VIEWPORT { Width:self.width as f32,Height:self.height as f32,MaxDepth:1.0,..Default::default() }]);
        self.list.RSSetScissorRects(&[RECT { left:0,top:0,right:self.width as i32,bottom:self.height as i32 }]);
        self.list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.list.IASetVertexBuffers(0,Some(&[D3D12_VERTEX_BUFFER_VIEW { BufferLocation:self.buffer.GetGPUVirtualAddress(), SizeInBytes:(list.len()*std::mem::size_of::<Quad>()) as u32,StrideInBytes:std::mem::size_of::<Quad>() as u32 }]));
        self.list.DrawInstanced(6,list.len() as u32,0,0);
        self.list.ResourceBarrier(&[crate::barrier(buffer,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_PRESENT)]);
        self.list.Close()?; self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
        self.swap.Present(0,DXGI_PRESENT(0)).ok()?;
        self.serial += 1; self.queue.Signal(&self.fence,self.serial)?;
        if self.fence.GetCompletedValue() < self.serial {
            self.fence.SetEventOnCompletion(self.serial,self.event)?;
            if WaitForSingleObject(self.event,5000) != WAIT_OBJECT_0 {
                return Err(windows::core::Error::new(windows::core::HRESULT(0x800705B4_u32 as i32), "Achievement GPU fence timed out"));
            }
        }
        if started {
            use windows::Win32::Graphics::Gdi::*;
            let monitor = MonitorFromWindow(GetForegroundWindow(),MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default() };
            let _ = GetMonitorInfoW(monitor,&mut info);
            SetWindowPos(self.hwnd,HWND_TOPMOST,info.rcMonitor.right-self.width as i32,
                info.rcMonitor.bottom-self.height as i32,width_i(self.width),width_i(self.height),SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        }
        self.last_frame = Instant::now();
        Ok(started)
    }
}
fn width_i(value: u32) -> i32 { value as i32 }
impl Drop for Overlay { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); self.buffer.Unmap(0,None); let _ = CloseHandle(self.event); } } }

/// The same Noto Sans WOFF2 faces bundled by Hydra, converted losslessly to
/// sfnt at build time. Private registration changes no system font setting.
pub fn register_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        use windows::Win32::Graphics::Gdi::AddFontMemResourceEx;
        for bytes in [include_bytes!("../assets/notifications/NotoSans-400.ttf").as_slice(),
                      include_bytes!("../assets/notifications/NotoSans-700.ttf").as_slice()] {
            let mut count = 0;
            let _ = AddFontMemResourceEx(bytes.as_ptr().cast(),bytes.len() as u32,None,&mut count);
        }
    });
}
// CSS ease-in-out: cubic-bezier(.42,0,.58,1), inverted in x.
fn ease(x: f32) -> f32 {
    let x=x.clamp(0.0,1.0); let (mut lo,mut hi)=(0.0,1.0);
    for _ in 0..16 { let t=(lo+hi)*0.5; let u=1.0-t;
        if 3.0*u*u*t*0.42+3.0*u*t*t*0.58+t*t*t < x { lo=t; } else { hi=t; } }
    let t=(lo+hi)*0.5; 3.0*(1.0-t)*t*t+t*t*t
}
fn art(list:&mut QuadList, slot:u32, rect:[f32;4], opacity:f32) {
    list.push(Quad { rect, fill:[1.0,1.0,1.0,opacity],params:[0.0,0.0,10.0,0.0],
        uv:[slot as f32/4.0+0.5/512.0,0.5/256.0,(slot+1) as f32/4.0-0.5/512.0,0.5-0.5/256.0],..Default::default() });
}
fn clipped_text(list:&mut QuadList,font:&crate::text::Font,x:f32,y:f32,text:&str,color:[f32;4],clip:[f32;4], scale:f32) {
    let mut pen=x;
    for ch in text.chars() {
        let g=font.glyph(ch); let rect=[pen+g.left*scale,y+g.top*scale,g.w*scale,g.h*scale]; pen+=g.advance*scale;
        let l=rect[0].max(clip[0]); let r=(rect[0]+rect[2]).min(clip[2]);
        let t=rect[1].max(clip[1]); let b=(rect[1]+rect[3]).min(clip[3]);
        if ch==' ' || r<=l || b<=t { continue; }
        let u=|x:f32|g.u0+(g.u1-g.u0)*(x-rect[0])/rect[2];
        let v=|y:f32|g.v0+(g.v1-g.v0)*(y-rect[1])/rect[3];
        list.push(Quad { rect:[l,t,r-l,b-t],fill:color,params:[0.0,0.0,1.0,0.0],uv:[u(l),v(t),u(r),v(b)],..Default::default() });
    }
}
pub fn draw(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    // The outer container is right aligned, with 40px right / 28px bottom
    // margins, square corners and a 1px border. These are the Hydra CSS values.
    let enter=ease(t/0.45); let expand=ease((t-0.9)/0.45); let exit=ease((t-4.0)/0.45);
    let opacity=enter*(1.0-exit); let width=(80.0+240.0*expand)*scale;
    let x=320.0*scale-width; let y=(30.0-20.0*exit)*scale;
    // A few translucent contours approximate the CSS 16px box shadow.
    for i in (1..=8).rev() { let spread=i as f32*scale;
        list.rect(x-spread,y+2.0*scale-spread,width+spread*2.0,82.0*scale+spread*2.0,alpha(rgb(0),opacity*0.012),spread); }
    list.bordered(x,y,width,82.0*scale,alpha(rgb(0x121212),opacity),alpha(rgb(0xffffff),0.1*opacity),scale,0.0);
    if icon>=0 { list.push(Quad { rect:[x+9.0*scale,y+9.0*scale,64.0*scale,64.0*scale], fill:[1.0,1.0,1.0,opacity],
        params:[2.0*scale,0.0,crate::layout::mode::ICON,icon as f32],..Default::default() }); }
    let title_font=atlas.font(fonts.notification_bold); let body_font=atlas.font(fonts.notification);
    let text_scale=14.0*scale/title_font.px as f32; let body_scale=14.0*scale/body_font.px as f32;
    let title=title_font.elide(&earned.title,224.0*scale/text_scale);
    let desc=body_font.wrap(&earned.description,224.0*scale/body_scale,2);
    let line=19.0*scale; let block=(1+desc.len()) as f32*line+4.0*scale;
    let top=y+9.0*scale+(64.0*scale-block)*0.5;
    let clip=[x+scale,y+scale,x+width-scale,y+81.0*scale];
    let text_opacity=expand*opacity;
    clipped_text(list,title_font,x+81.0*scale,top+10.0*scale*(1.0-expand),&title,alpha(rgb(0xf0f1f7),text_opacity),clip,text_scale);
    for (i,line_text) in desc.iter().enumerate() {
        clipped_text(list,body_font,x+81.0*scale,top+line+4.0*scale+20.0*scale*(1.0-expand)+i as f32*line,
            line_text,alpha(rgb(0xd0d1d7),text_opacity),clip,body_scale);
    }
    let trophy=1.0-ease((t-0.45)/0.45);
    if trophy>0.001 {
        list.rect(x+9.0*scale,y+9.0*scale,64.0*scale,64.0*scale,alpha(rgb(0),0.7*trophy*opacity),0.0);
        art(list,0,[x+23.0*scale,y+23.0*scale,36.0*scale,36.0*scale],trophy*opacity);
        let ring=64.0*(1.0+0.5*ease(t/0.9))*scale;
        art(list,1,[x+41.0*scale-ring/2.0,y+41.0*scale-ring/2.0,ring,ring],(1.0-ease(t/0.9))*opacity);
    }
    if earned.xbox_confirmed {
        let label=format!("{}G",earned.gamerscore); let label_w=title_font.measure(&label)*text_scale;
        let w=36.0*scale+label_w; let chip_x=312.0*scale-w; let chip_y=(18.0+20.0*(1.0-expand)-20.0*exit)*scale;
        list.rect(chip_x,chip_y,w,24.0*scale,alpha(rgb(0x107c10),text_opacity),12.0*scale);
        art(list,2,[chip_x+8.0*scale,chip_y+4.0*scale,16.0*scale,16.0*scale],text_opacity);
        list.text_scaled(title_font,chip_x+28.0*scale,chip_y+2.0*scale,&label,alpha(rgb(0xffffff),text_opacity),text_scale);
    }
}

/// No active notification means no timer. Waiting for provider art and a static
/// expanded card have deadlines of their own, not the animation frame cadence.
fn next_frame(active: Option<&Active>, pending: bool, last_frame: Instant, now: Instant) -> Option<Instant> {
    let Some(active)=active else { return pending.then_some(now); };
    if !active.shown {
        let expiry=active.started+Duration::from_secs(15);
        return Some(if active.earned.icon_url.is_empty(){expiry}else{active.next_icon.min(expiry)});
    }
    let end=active.started+Duration::from_millis(4450);
    let elapsed=now.saturating_duration_since(active.started);
    if elapsed<Duration::from_millis(1400)||elapsed>=Duration::from_secs(4) {
        Some((last_frame+Duration::from_millis(16)).min(end))
    } else { Some(active.started+Duration::from_secs(4)) }
}
#[cfg(test)]
mod scheduling_tests {
    use super::*;
    fn active(started: Instant) -> Active { Active { shown:true, earned:Earned {
        key:"test".into(),title:String::new(),description:String::new(),icon_url:"cached-art".into(),
        xbox_title:None,xbox_account:String::new(),xbox_confirmed:false,gamerscore:0,
    },started,changed:false,icon:0,next_icon:started } }
    #[test]
    fn absent_or_static_notifications_do_not_poll() {
        let start=Instant::now();let now=start+Duration::from_secs(2);
        assert_eq!(next_frame(None,false,start,now),None);
        assert_eq!(next_frame(None,true,start,now),Some(now));
        assert_eq!(next_frame(Some(&active(start)),false,now,now),Some(start+Duration::from_secs(4)));
    }
    #[test]
    fn animation_and_missing_art_keep_bounded_deadlines() {
        let start=Instant::now();let mut a=active(start);
        assert_eq!(next_frame(Some(&a),false,start,start),Some(start+Duration::from_millis(16)));
        let end=start+Duration::from_millis(4450);let now=end-Duration::from_millis(2);
        assert_eq!(next_frame(Some(&a),false,now,now),Some(end));
        a.shown=false;a.icon=-1;a.next_icon=start+Duration::from_millis(500);
        assert_eq!(next_frame(Some(&a),false,start,start),Some(a.next_icon));
        a.earned.icon_url.clear();
        assert_eq!(next_frame(Some(&a),false,start,start),Some(start+Duration::from_secs(15)));
    }
}
