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
    fn vitrine_remote_open(visible:bool,out:*mut *mut c_void)->i32;
    fn vitrine_remote_poll(view:*mut c_void,inputs:*mut NativeInput,capacity:u32,viewport:*mut i32)->i32;
    fn vitrine_remote_draw(view:*mut c_void,picture:*const Picture)->i32;
    fn vitrine_remote_focused(view:*mut c_void)->bool;
    fn vitrine_remote_relative(view:*mut c_void,on:bool);
    fn vitrine_remote_close(view:*mut c_void);
    #[cfg(test)]
    fn vitrine_remote_render_test()->i32;
}
pub(super) struct View(*mut c_void);
impl View {
    pub fn open()->Result<Self> { let mut ptr=std::ptr::null_mut();let code=unsafe{vitrine_remote_open(true,&mut ptr)};if code==0&&!ptr.is_null(){Ok(Self(ptr))}else{Err("Não foi possível abrir a janela de jogo remoto.".into())} }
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
    pub fn focused(&self)->bool {unsafe{vitrine_remote_focused(self.0)}}
    pub fn relative(&self,on:bool){unsafe{vitrine_remote_relative(self.0,on)}}
}
impl Drop for View {fn drop(&mut self){unsafe{vitrine_remote_close(self.0)}}}
#[cfg(test)]
mod tests {
    #[test]
    fn shared_planes_render_on_gpu_in_hidden_window() {
        let code=unsafe{super::vitrine_remote_render_test()};assert_eq!(code,0,"D3D11 shared-plane shader/readback failed: {code:#x}");
    }
}
