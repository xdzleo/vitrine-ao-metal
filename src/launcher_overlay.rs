//! A live native launcher is placed over a DX12 dashboard panel. The original
//! window keeps its process, input, accessibility and DPI context: no SetParent,
//! injection, window-style rewrite, capture loop or per-frame texture copy.
use crate::bridge_model::Target;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
#[derive(Clone)]
pub struct View { pub rect:[f32;4], pub title:String, pub mouse:bool }
pub struct Stage { target:Target, original:RECT, pub view:View }
impl Stage {
    pub unsafe fn attach(dashboard:HWND,target:Target,mouse:bool)->Result<Self,String>{
        crate::bridge_win::check(&target)?;
        let source=crate::bridge_win::hwnd(&target);
        let mut original=RECT::default();GetWindowRect(source,&mut original).map_err(|_|"Janela do launcher indisponível")?;
        let mut client=RECT::default();GetClientRect(dashboard,&mut client).map_err(|_|"Dashboard indisponível")?;
        let mut origin=POINT::default();windows::Win32::Graphics::Gdi::ClientToScreen(dashboard,&mut origin).ok().map_err(|_|"Dashboard indisponível")?;
        let (w,h)=(original.right-original.left,original.bottom-original.top);
        if w<=0||h<=0{return Err("O launcher ainda não tem uma janela visível".into());}
        let x=(client.right-w)/2;let y=((client.bottom-h)/2+client.bottom/30).max(0);
        let _=ShowWindow(dashboard,SW_SHOWNOACTIVATE);
        // Dashboard below, original launcher above. Normal z-order means an
        // unrelated foreground app can still cover both; neither is topmost.
        // ASYNCWINDOWPOS keeps a hung external window out of the DX12 thread.
        SetWindowPos(dashboard,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE).map_err(|_|"Não foi possível abrir o painel")?;
        SetWindowPos(source,HWND_TOP,origin.x+x,origin.y+y,0,0,SWP_ASYNCWINDOWPOS|SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOOWNERZORDER).map_err(|_|"Não foi possível posicionar o launcher")?;
        crate::game_session::foreground(source);
        let view=View{rect:[x as f32,y as f32,w as f32,h as f32],title:target.title.clone(),mouse};
        Ok(Self{target,original,view})
    }
    /// The presented native window (for closing it with LB+RB).
    pub fn target(&self)->&Target{&self.target}
    /// Keep the presented window above a topmost dashboard (which is topmost
    /// so the taskbar does not cover the console screen). Undone on drop.
    pub unsafe fn raise(&self){
        if self.valid(){let _=SetWindowPos(crate::bridge_win::hwnd(&self.target),HWND_TOPMOST,0,0,0,0,SWP_ASYNCWINDOWPOS|SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);}
    }
    pub unsafe fn request_close(&self){
        // For a shared launcher this closes its current window, never kills the
        // shared client or its downloads. A newly created game window is not it.
        if self.valid(){let _=PostMessageW(crate::bridge_win::hwnd(&self.target),WM_CLOSE,WPARAM(0),LPARAM(0));}
    }
    pub unsafe fn settle_focus(&self,dashboard:HWND){
        // Once our own dashboard has foreground permission, hand it to the
        // native panel. Never steal focus from an unrelated application.
        if GetAncestor(GetForegroundWindow(),GA_ROOT)==dashboard&&self.valid(){crate::game_session::foreground(crate::bridge_win::hwnd(&self.target));}
    }
    pub unsafe fn presenting(&self,dashboard:HWND)->bool{
        let front=GetAncestor(GetForegroundWindow(),GA_ROOT);
        front==dashboard || (front==crate::bridge_win::hwnd(&self.target)&&IsWindow(crate::bridge_win::hwnd(&self.target)).as_bool())
    }
    unsafe fn valid(&self)->bool{
        crate::bridge_win::target(crate::bridge_win::hwnd(&self.target)).is_some_and(|t|t.same_window(&self.target)&&t.class==self.target.class)
    }
}
impl Drop for Stage {fn drop(&mut self){unsafe{
    if self.valid(){
        let source=crate::bridge_win::hwnd(&self.target);
        let _=SetWindowPos(source,HWND_NOTOPMOST,0,0,0,0,SWP_ASYNCWINDOWPOS|SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
        let _=SetWindowPos(source,HWND::default(),self.original.left,self.original.top,0,0,SWP_ASYNCWINDOWPOS|SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE);
    }
}}}
pub fn draw(list:&mut crate::layout::QuadList,t:&crate::theme::Theme,atlas:&crate::text::Atlas,fonts:&crate::layout::Fonts,ui:&crate::layout::UiState,w:f32,h:f32){
    use crate::theme::alpha;
    let Some(stage)=&ui.bridge.stage else{return;};
    let scale=(w/1920.).min(h/1080.);let s=|v:f32|v*scale;
    let x=s(90.);let title=atlas.font(fonts.detail_title);let body=atlas.font(fonts.sub);let small=atlas.font(fonts.micro);
    list.ramp(0.,0.,w,h,alpha(t.background,0.55),alpha(t.background,0.96),0.);
    let heading=if ui.bridge.launch_remaining.is_some(){"ABRINDO SEU JOGO"}else{"APLICATIVO PELO CONTROLE"};
    list.tracked_text(small,x,s(48.),heading,t.accent,1.3);
    let name=if ui.bridge.launch_remaining.is_none()||ui.bridge.launch_name.is_empty(){&stage.title}else{&ui.bridge.launch_name};
    crate::console_layout::text(list,title,x,s(94.),name,w-s(430.),t.bright_foreground);
    if let Some(remaining)=ui.bridge.launch_remaining {
        let label=format!("{remaining}s");let bx=w-s(240.);
        list.bordered(bx,s(65.),s(150.),s(70.),alpha(t.accent,0.12),alpha(t.accent,0.40),1.,s(18.));
        list.text_centered_y(body,bx+s(35.),s(65.),s(70.),&label,t.foreground);
    }
    close_hint(list,atlas,fonts,ui,w,if ui.bridge.launch_remaining.is_some(){s(150.)}else{s(65.)},scale);
    let [left,top,width,height]=stage.rect;let p=s(14.);
    list.bordered(left-p,top-p,width+p*2.,height+p*2.,alpha(t.lighter_background,0.94),alpha(t.foreground,0.20),1.,s(16.));
    list.rect(left,top,width,height,t.dark_background,0.);
    let controls=if stage.mouse{"Direcional: setas    Analógico: mouse    [A] Confirmar / clicar    [B] Voltar    [X] Esc"}else{"Direcional: selecionar    [A] Confirmar    [B] Esc    [X] Espaço"};
    list.prompt(small,ui,x,h-s(112.),controls,t.foreground);
    let note=if ui.bridge.launch_remaining.is_some(){"O controle volta ao jogo quando ele abrir. Se não abrir até o fim da contagem, a tentativa é cancelada."}else{"PS / Xbox: voltar à dashboard"};
    crate::console_layout::text(list,small,x,h-s(68.),note,w-2.*x,t.muted_text);
}

/// "LB + RB  Fechar janela", sempre à vista no canto de cima enquanto uma janela
/// de fora estiver na frente: nada nesta tela pode prender quem só tem o
/// controle. A largura é somada à mão (o texto e os dois botões) para a cápsula
/// ser desenhada antes do texto, por baixo dele.
pub fn close_hint(list:&mut crate::layout::QuadList,atlas:&crate::text::Atlas,fonts:&crate::layout::Fonts,ui:&crate::layout::UiState,w:f32,y:f32,scale:f32){
    use crate::theme::alpha;
    let s=|v:f32|v*scale;
    let body=atlas.font(fonts.sub);
    let hint="[LB] + [RB]  Fechar janela";
    let buttons=if ui.controller_art{body.line_height*1.2*2.}else{body.measure("LBRB")};
    let pw=buttons+body.measure(" +   Fechar janela")+s(56.);
    let ph=s(70.);
    let px=w-s(90.)-pw;
    list.bordered(px,y,pw,ph,alpha(crate::glass::WHITE,0.10),alpha(crate::glass::WHITE,0.55),s(1.5),ph*0.5);
    list.prompt(body,ui,px+s(28.),y+(ph-body.line_height)*0.5,hint,crate::glass::WHITE);
}
