//! A live native launcher is placed over a DX12 dashboard panel. The original
//! window keeps its process, input, accessibility and DPI context: no SetParent,
//! injection, window-style rewrite, capture loop or per-frame texture copy.
use crate::bridge_model::Target;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
#[derive(Clone)]
pub struct View { pub rect:[f32;4], pub title:String, pub mouse:bool }
/// `original`: onde a janela estava, para devolvê-la ao sair. `None` quando ela
/// chegou minimizada ou maximizada — aí o retângulo não é o lugar dela (uma
/// minimizada informa -32000,-32000, e devolvê-la para lá a tirava da tela).
pub struct Stage {
    target:Target, original:Option<RECT>, was_zoomed:bool, resized:bool,
    /// O tamanho visível da última vez que a janela foi posta no lugar.
    size:(i32,i32),
    /// Onde o último pedido (assíncrono) vai deixá-la, e até quando esperar por ele.
    expected:Option<([i32;4],std::time::Instant)>,
    pub view:View,
}

/// O que se vê da janela, em coordenadas de tela, e o retângulo inteiro dela.
///
/// `GetWindowRect` INCLUI A BORDA INVISÍVEL de redimensionar (9 px à esquerda,
/// à direita e embaixo, nada em cima, a 150%): a moldura desenhada por ele
/// ficava torta e com uma faixa escura em três lados. A borda visível é a do DWM.
unsafe fn rects(hwnd:HWND)->Option<(RECT,RECT)>{
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute,DWMWA_EXTENDED_FRAME_BOUNDS};
    let mut window=RECT::default();GetWindowRect(hwnd,&mut window).ok()?;
    if window.right<=window.left||window.bottom<=window.top{return None;}
    let mut seen=RECT::default();
    let ok=DwmGetWindowAttribute(hwnd,DWMWA_EXTENDED_FRAME_BOUNDS,&mut seen as *mut _ as *mut _,std::mem::size_of::<RECT>() as u32).is_ok()
        && seen.right>seen.left&&seen.bottom>seen.top
        && seen.left>=window.left&&seen.top>=window.top&&seen.right<=window.right&&seen.bottom<=window.bottom;
    Some((if ok{seen}else{window},window))
}

/// O espaço do painel onde a janela cabe sem cobrir o título (em cima) nem os
/// comandos (embaixo): [esquerda, cima, direita, baixo], em pixels do painel.
fn area(cw:i32,ch:i32)->[i32;4]{
    let scale=(cw as f32/1920.).min(ch as f32/1080.);let s=|v:f32|(v*scale).round() as i32;
    [s(60.),s(170.),cw-s(60.),ch-s(140.)]
}

/// Tamanho e lugar da parte visível da janela: (largura, altura, x, y).
///
/// Centralizada no espaço livre. Maior que ele, uma janela REDIMENSIONÁVEL
/// encolhe até caber; uma de tamanho fixo (diálogo) não é espremida — fica
/// centralizada no painel e, se nem assim cabe, com o canto de cima à esquerda
/// à vista, que é onde estão o título e o começo do conteúdo.
fn fit(size:(i32,i32),area:[i32;4],client:(i32,i32),resizable:bool)->(i32,i32,i32,i32){
    let (aw,ah)=(area[2]-area[0],area[3]-area[1]);
    let (mut w,mut h)=size;
    if resizable&&aw>0&&ah>0{w=w.min(aw);h=h.min(ah);}
    let x=if w<=aw{area[0]+(aw-w)/2}else{((client.0-w)/2).max(0)};
    let y=if h<=ah{area[1]+(ah-h)/2}else{((client.1-h)/2).max(0)};
    (w,h,x,y)
}

unsafe fn origin_and_client(dashboard:HWND)->Option<(POINT,RECT)>{
    let mut client=RECT::default();GetClientRect(dashboard,&mut client).ok()?;
    let mut origin=POINT::default();
    windows::Win32::Graphics::Gdi::ClientToScreen(dashboard,&mut origin).as_bool().then_some((origin,client))
}

impl Stage {
    pub unsafe fn attach(dashboard:HWND,target:Target,mouse:bool)->Result<Self,String>{
        crate::bridge_win::check(&target)?;
        let source=crate::bridge_win::hwnd(&target);
        let (_,window)=rects(source).ok_or("O launcher ainda não tem uma janela visível")?;
        origin_and_client(dashboard).ok_or("Dashboard indisponível")?;
        /* MINIMIZADA OU MAXIMIZADA NÃO TEM O TAMANHO DELA. A minimizada informa
         * um retângulo de ícone e ignora o movimento; a maximizada passa da tela
         * e saía cortada. As duas voltam ao tamanho normal primeiro, e `track`
         * as põe no lugar quando o Windows terminar de restaurá-las. */
        let (iconic,was_zoomed)=(IsIconic(source).as_bool(),IsZoomed(source).as_bool());
        let _=ShowWindow(dashboard,SW_SHOWNOACTIVATE);
        // Dashboard below, original launcher above. Normal z-order means an
        // unrelated foreground app can still cover both; neither is topmost.
        // ASYNCWINDOWPOS keeps a hung external window out of the DX12 thread.
        SetWindowPos(dashboard,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE).map_err(|_|"Não foi possível abrir o painel")?;
        let mut stage=Self{target:target.clone(),original:(!iconic&&!was_zoomed).then_some(window),was_zoomed,resized:false,size:(0,0),expected:None,
            view:View{rect:[0.;4],title:target.title.clone(),mouse}};
        if iconic||was_zoomed{let _=ShowWindowAsync(source,SW_RESTORE);}
        else if !stage.place(dashboard,true){return Err("Não foi possível posicionar o launcher".into());}
        crate::game_session::foreground(source);
        Ok(stage)
    }
    /// Põe a janela no lugar dela dentro do painel. Devolve se o Windows aceitou o pedido.
    unsafe fn place(&mut self,dashboard:HWND,front:bool)->bool{
        let source=crate::bridge_win::hwnd(&self.target);
        let (Some((seen,window)),Some((origin,client)))=(rects(source),origin_and_client(dashboard)) else{return false;};
        let size=(seen.right-seen.left,seen.bottom-seen.top);
        let resizable=GetWindowLongPtrW(source,GWL_STYLE) as u32&WS_THICKFRAME.0!=0;
        let (w,h,x,y)=fit(size,area(client.right,client.bottom),(client.right,client.bottom),resizable);
        // A borda invisível fica para fora do lugar pedido.
        let (il,it,ir,ib)=(seen.left-window.left,seen.top-window.top,window.right-seen.right,window.bottom-seen.bottom);
        let resize=(w,h)!=size;
        let mut flags=SWP_ASYNCWINDOWPOS|SWP_NOACTIVATE|SWP_NOOWNERZORDER;
        if !resize{flags|=SWP_NOSIZE;}
        if !front{flags|=SWP_NOZORDER;}
        if SetWindowPos(source,HWND_TOP,origin.x+x-il,origin.y+y-it,w+il+ir,h+it+ib,flags).is_err(){return false;}
        self.resized|=resize;self.size=size;
        self.expected=Some(([x,y,w,h],std::time::Instant::now()+std::time::Duration::from_millis(400)));
        self.view.rect=[x as f32,y as f32,w as f32,h as f32];
        true
    }
    /// A MOLDURA SEGUE A JANELA. O retângulo era lido uma vez, ao apresentar: a
    /// janela que crescia depois de carregar, era arrastada pelo título (modo
    /// mouse) ou mudava de tamanho ao vir de uma tela com outra escala deixava
    /// a moldura no lugar antigo. Mudou de TAMANHO: volta para o meio. Só de
    /// lugar (alguém a arrastou): a moldura vai atrás. Devolve se a moldura mudou.
    pub unsafe fn track(&mut self,dashboard:HWND)->bool{
        if !self.valid(){return false;}
        let source=crate::bridge_win::hwnd(&self.target);
        if IsIconic(source).as_bool(){return false;}
        // Ainda maximizada: o pedido de restaurar não chegou (ou a pessoa a maximizou).
        if IsZoomed(source).as_bool(){return false;}
        let (Some((seen,_)),Some((origin,_)))=(rects(source),origin_and_client(dashboard)) else{return false;};
        let now=[seen.left-origin.x,seen.top-origin.y,seen.right-seen.left,seen.bottom-seen.top];
        // O pedido assíncrono ainda não foi atendido: a moldura já está onde a janela vai chegar.
        if let Some((expected,until))=self.expected{
            if now!=expected&&std::time::Instant::now()<until{return false;}
            self.expected=None;
        }
        let before=self.view.rect;
        if (now[2],now[3])!=self.size{
            if !self.place(dashboard,false){self.size=(now[2],now[3]);self.view.rect=now.map(|v|v as f32);}
        }else{self.view.rect=now.map(|v|v as f32);}
        before!=self.view.rect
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
        // De volta ao lugar (e ao tamanho, se foi encolhida para caber) de antes.
        if let Some(o)=self.original{
            let mut flags=SWP_ASYNCWINDOWPOS|SWP_NOZORDER|SWP_NOACTIVATE;
            if !self.resized{flags|=SWP_NOSIZE;}
            let _=SetWindowPos(source,HWND::default(),o.left,o.top,o.right-o.left,o.bottom-o.top,flags);
        }
        if self.was_zoomed&&!IsIconic(source).as_bool(){let _=ShowWindowAsync(source,SW_MAXIMIZE);}
    }
}}}

#[cfg(test)]
mod tests {
    use super::{area,fit};
    #[test]
    fn a_janela_fica_no_meio_do_espaco_livre() {
        let a=area(1920,1080);
        assert_eq!(a,[60,170,1860,940]);
        // Pequena: centralizada, sem mudar de tamanho.
        assert_eq!(fit((800,500),a,(1920,1080),true),(800,500,560,305));
        assert_eq!(fit((800,500),a,(1920,1080),false),(800,500,560,305));
    }
    #[test]
    fn grande_demais_encolhe_se_pode_e_nunca_sai_pela_esquerda() {
        let a=area(3840,2160);
        // Do tamanho de uma maximizada em 4K: encolhe para o espaço livre.
        assert_eq!(fit((3840,2088),a,(3840,2160),true),(3600,1540,120,340));
        // Diálogo de tamanho fixo mais alto que o espaço: não é espremido, e cabe na tela.
        let (w,h,x,y)=fit((900,1900),a,(3840,2160),false);
        assert_eq!((w,h),(900,1900));
        assert!(y>=0&&y+h<=2160&&x>=a[0]&&x+w<=a[2]);
        // Fixo e maior que a tela: o canto de cima à esquerda fica à vista.
        assert_eq!(fit((4000,2400),a,(3840,2160),false),(4000,2400,0,0));
    }
}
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
    // Ainda voltando de minimizada ou maximizada: a moldura vem com o tamanho de verdade.
    if width>0.&&height>0.{
    list.bordered(left-p,top-p,width+p*2.,height+p*2.,alpha(t.lighter_background,0.94),alpha(t.foreground,0.20),1.,s(16.));
    list.rect(left,top,width,height,t.dark_background,0.);
    }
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
