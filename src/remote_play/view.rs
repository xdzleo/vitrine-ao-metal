//! Texturas do decoder compartilhadas diretamente com a janela D3D11.
use super::Result;
use lowlat_client::{frames::Held, input::{Input, Viewport}};
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy,Default)]
struct NativeInput { kind:u32,a:i32,b:i32,c:i32,d:i32 }
#[repr(C)]
struct Picture { textures:[u64;3],high:i32,low:u32,allocation:u32,width:u32,height:u32,flags:u32,rotation:u32 }
unsafe extern "C" {
    fn vitrine_remote_open(visible:bool,x:i32,y:i32,out:*mut *mut c_void)->i32;
    fn vitrine_remote_text(view:*mut c_void,text:*const u16);
    fn vitrine_remote_cursor(view:*mut c_void,rgba:*const u8,width:i32,height:i32,hot_x:i32,hot_y:i32,hidden:bool);
    fn vitrine_remote_warp(view:*mut c_void,x:i32,y:i32);
    fn vitrine_remote_poll(view:*mut c_void,inputs:*mut NativeInput,capacity:u32,viewport:*mut i32)->i32;
    fn vitrine_remote_draw(view:*mut c_void,picture:*const Picture)->i32;
    fn vitrine_remote_focused(view:*mut c_void)->bool;
    fn vitrine_remote_relative(view:*mut c_void,on:bool);
    fn vitrine_remote_close(view:*mut c_void);
    #[cfg(test)]
    fn vitrine_remote_render_test()->i32;
    #[cfg(test)]
    fn vitrine_remote_text_test(text:*const u16,width:i32,height:i32,out:*mut u8)->i32;
    #[cfg(test)]
    fn vitrine_remote_cursor_test()->i32;
    #[cfg(test)]
    fn vitrine_remote_usage(key:u32,param:i64)->u32;
}
pub(super) struct View(*mut c_void);
impl View {
    /// `tela`: um ponto da tela do Tungsten, onde a sessão abre em tela cheia.
    pub fn open(tela:(i32,i32))->Result<Self> { let mut ptr=std::ptr::null_mut();let code=unsafe{vitrine_remote_open(true,tela.0,tela.1,&mut ptr)};if code==0&&!ptr.is_null(){Ok(Self(ptr))}else{Err("Não foi possível abrir a janela de jogo remoto.".into())} }
    pub fn draw(&self,held:&Held)->Result<()> {
        let h=held.handle.ok_or("O decoder não entregou uma textura compartilhada.")?;
        let picture=Picture {textures:h.textures,high:h.adapter.high,low:h.adapter.low,allocation:h.allocation,width:held.frame.width,height:held.frame.height,
            flags:u32::from(held.frame.full_range)|(u32::from(held.frame.format.planar_chroma())<<1)|((u32::from(held.frame.format.sample()==2))<<2),rotation:(held.frame.rotation as u32).saturating_sub(1)};
        let code=unsafe{vitrine_remote_draw(self.0,&picture)};
        if code<0{Err(format!("A apresentação do vídeo remoto falhou (0x{:08x}).",code as u32))}else{Ok(())}
    }
    pub fn poll(&self,client:&mut lowlat_client::Client)->bool {
        let mut inputs=[NativeInput::default();128];let mut viewport=[0i32;4];
        let count=unsafe{vitrine_remote_poll(self.0,inputs.as_mut_ptr(),inputs.len() as u32,viewport.as_mut_ptr())};
        if count<0{return false;}
        client.set_viewport(Viewport{x:viewport[0],y:viewport[1],w:viewport[2],h:viewport[3]});
        for e in &inputs[..count as usize] {
            let input=match e.kind {
                1=>Input::Key{code:e.a as u32,mods:e.b as u32,pressed:e.c!=0},
                2=>Input::Button{button:e.a as u32,pressed:e.b!=0,x:e.c,y:e.d},
                3=>Input::Motion{x:e.a,y:e.b,relative:e.c!=0},
                4=>Input::Wheel{x:e.a,y:e.b},
                5=>Input::ReleaseAll,
                _=>continue,
            };
            let _=client.send_input(input);
        }
        true
    }
    /// O que a janela diz enquanto não há imagem.
    pub fn text(&self,text:&str){let w:Vec<u16>=text.encode_utf16().chain(Some(0)).collect();unsafe{vitrine_remote_text(self.0,w.as_ptr())}}
    /// O cursor do outro PC. Sem figura nova (`png` vazio ou ilegível), só se ele aparece.
    pub fn cursor(&self,png:&[u8],hot:(u16,u16),hidden:bool){
        let mut rgba=Vec::new();
        let size=(!png.is_empty()).then(||lowlat_client::cursor::decode_png(png,&mut rgba).ok()).flatten();
        let (ptr,w,h)=match size{Some(d)=>(rgba.as_ptr(),d.width as i32,d.height as i32),None=>(std::ptr::null(),0,0)};
        unsafe{vitrine_remote_cursor(self.0,ptr,w,h,hot.0 as i32,hot.1 as i32,hidden)}
    }
    pub fn warp(&self,x:i32,y:i32){unsafe{vitrine_remote_warp(self.0,x,y)}}
    pub fn focused(&self)->bool {unsafe{vitrine_remote_focused(self.0)}}
    pub fn relative(&self,on:bool){unsafe{vitrine_remote_relative(self.0,on)}}
}
impl Drop for View {fn drop(&mut self){unsafe{vitrine_remote_close(self.0)}}}
#[cfg(test)]
mod tests {
    /// O lParam de uma tecla: o scancode nos bits 16-23 e a marca de estendida no 24.
    fn tecla(vk:u32,scan:i64,ext:bool)->u32{unsafe{super::vitrine_remote_usage(vk,scan<<16|(ext as i64)<<24)}}
    #[test]
    fn a_tecla_vai_pela_posicao_e_o_abnt2_funciona(){
        assert_eq!(tecla(0x41,0x1e,false),4,"A");
        assert_eq!(tecla(0xc1,0x73,false),135,"a barra e a interrogação do ABNT2");
        assert_eq!(tecla(0xc2,0x7e,false),133,"o ponto do bloco numérico do ABNT2");
        assert_eq!(tecla(0xba,0x27,false),51,"o cê-cedilha");
        assert_eq!(tecla(0xe2,0x56,false),100,"a barra invertida do lado do shift");
        // No teclado francês, a tecla da posição do Q escreve A: vale a posição.
        assert_eq!(tecla(0x41,0x10,false),20);
        assert_eq!((tecla(0x0d,0x1c,false),tecla(0x0d,0x1c,true)),(40,88),"os dois Enter");
        assert_eq!((tecla(0x24,0x47,true),tecla(0x24,0x47,false)),(74,95),"Home e o 7 do bloco com o Num Lock desligado");
        assert_eq!((tecla(0x10,0x2a,false),tecla(0x10,0x36,false)),(225,229));
        assert_eq!((tecla(0x11,0x1d,false),tecla(0x11,0x1d,true)),(224,228));
        assert_eq!((tecla(0x12,0x38,false),tecla(0x12,0x38,true)),(226,230));
        assert_eq!((tecla(0x90,0x45,true),tecla(0x13,0x45,false)),(83,72),"Num Lock e Pause");
        assert_eq!((tecla(0x2c,0x37,true),tecla(0x2c,0x54,false)),(70,70),"Print Screen, com e sem Alt");
        assert_eq!((tecla(0x5b,0x5b,true),tecla(0x5c,0x5c,true)),(0,0),"a tecla Windows é deste PC");
        assert_ne!(tecla(0x41,0,false),0,"tecla de um teclado de tela, sem scancode");
    }
    #[test]
    fn a_espera_diz_o_que_esta_acontecendo_no_meio_da_tela(){
        let (w,h)=(1280usize,720usize);let mut px=vec![0u8;w*h*4];
        let texto:Vec<u16>="Pedido enviado. Esperando alguém permitir no outro PC…\n\nB cancela".encode_utf16().chain(Some(0)).collect();
        assert_eq!(unsafe{super::vitrine_remote_text_test(texto.as_ptr(),w as i32,h as i32,px.as_mut_ptr())},0);
        if let Some(onde)=std::env::var_os("VITRINE_FOTO_ESPERA"){
            let rgb:Vec<u8>=px.chunks(4).flat_map(|p|[p[2],p[1],p[0]]).collect();
            let mut f=format!("P6 {w} {h} 255\n").into_bytes();f.extend(rgb);std::fs::write(onde,f).unwrap();
        }
        let aceso=|x:usize,y:usize|px[(y*w+x)*4+1]>120;
        let linhas:Vec<usize>=(0..h).filter(|&y|(0..w).any(|x|aceso(x,y))).collect();
        let colunas:Vec<usize>=(0..w).filter(|&x|(0..h).any(|y|aceso(x,y))).collect();
        let meio=|v:&[usize]|(v[0]+v[v.len()-1])/2;
        assert!(meio(&linhas).abs_diff(h/2)<25&&meio(&colunas).abs_diff(w/2)<12,"{} {}",meio(&linhas),meio(&colunas));
    }
    #[test]
    fn o_cursor_do_outro_pc_e_feito_no_tamanho_da_imagem(){assert_eq!(unsafe{super::vitrine_remote_cursor_test()},0);}
    #[test]
    fn shared_planes_render_on_gpu_in_hidden_window() {
        let code=unsafe{super::vitrine_remote_render_test()};assert_eq!(code,0,"D3D11 shared-plane shader/readback failed: {code:#x}");
    }
}
