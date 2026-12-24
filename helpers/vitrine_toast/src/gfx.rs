//! O compositor: cada `effect(...)` da notificação vira uma camada do rune-fx, no lugar e
//! na forma do elemento. Mesmo modelo do `examples/showreel` do Rune.
use rune::compose::{Compositor, Frame};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune_fx::*;

use crate::Toast;

/// Metal líquido. data: [borda (0 = cheio), fluxo, _, _]
pub const METAL: u32 = 1;
/// Brilho. data: [estilo (0 suave, 1 neon, 2 aura), cor, intensidade, raio]
pub const BRILHO: u32 = 2;
/// Eletricidade no contorno. data: [intensidade, amplitude, carregado, cor]
pub const ELETRICO: u32 = 3;
/// Faíscas. data: [estouro em s (<0 contínuo), quantidade, tamanho, cor]
pub const FAISCAS: u32 = 4;
/// Pulso. data: [estilo (0 radar, 1 respira), cor, período, alcance]
pub const PULSO: u32 = 5;
/// Reflexo que atravessa. data: [intensidade, período, faixa, _]
pub const REFLEXO: u32 = 6;
/// Aurora. data: [intensidade, velocidade, _, _]
pub const AURORA: u32 = 7;
/// Degradê em malha. data: [paleta, velocidade, semente, _]
pub const MALHA: u32 = 8;

/// Lava. data: [preset (0 lava, 1 menta), _, semente, _]
pub const LAVA: u32 = 9;
/// Ouro líquido inteiro. data: [fluxo, _, _, _]
pub const OURO: u32 = 10;
/// Vitral. data: [preset (0 vitral, 1 células), _, _, _]
pub const VITRAL: u32 = 11;
/// Ondas do mar.
pub const ONDA: u32 = 12;
/// Fogo. data: [estilo (0 topo, 1 borda, 2 calor, 3 brasas), intensidade, altura, _]
pub const FOGO: u32 = 13;

pub const CORES: [u32; 9] = [0xffffff, 0x2ee6a8, 0x22d3ee, 0x8b5cf6, 0xff5ca8, 0xffc857, 0x107c10, 0x4f8dff, 0xff7a1a];

fn cor(i: f32) -> Rgb {
    rgb(CORES[(i.max(0.0) as usize).min(CORES.len() - 1)])
}

fn camada(tipo: u32, d: [f32; 4], forma: Shape, t: f32) -> Option<FxLayer> {
    let fx = match tipo {
        METAL => {
            let mut p = LiquidMetalParams::chrome();
            if d[1] > 0.0 {
                p.flow *= d[1];
            }
            if d[0] > 0.0 { Fx::fill(p.border(d[0])) } else { Fx::fill(p) }
        }
        BRILHO => {
            let style = match d[0] as u32 {
                1 => GlowStyle::Neon,
                2 => GlowStyle::Aura,
                _ => GlowStyle::Soft,
            };
            Fx::glow(GlowParams { style, color: cor(d[1]), intensity: d[2], radius: if d[3] > 0.0 { d[3] } else { 14.0 }, aura_speed: 0.35, ..Default::default() })
        }
        ELETRICO => {
            let base = if d[2] > 0.5 { ElectricParams::charged() } else { ElectricParams::default() };
            Fx::electric(ElectricParams { intensity: d[0], amplitude: if d[1] > 0.0 { d[1] } else { base.amplitude }, color: cor(d[3]), ..base })
        }
        FAISCAS => Fx::sparkles(SparkleParams { burst: (d[0] >= 0.0).then_some(d[0]), count: d[1] as u32, size: d[2], color: cor(d[3]), margin: 26.0, ..Default::default() }),
        PULSO => {
            let style = if d[0] as u32 == 1 { PulseStyle::Breathe } else { PulseStyle::Radar };
            Fx::pulse(PulseParams { style, color: cor(d[1]), reach: d[3], period: if d[2] > 0.0 { d[2] } else { 2.4 }, ..Default::default() })
        }
        REFLEXO => Fx::shimmer(ShimmerParams { intensity: d[0], period: d[1], band: d[2], ..Default::default() }),
        AURORA => Fx::aurora(AuroraParams { intensity: d[0], speed: d[1], ..Default::default() }),
        MALHA => {
            let p = match d[0] as u32 {
                1 => MeshGradientParams::orchid(),
                2 => MeshGradientParams { colors: Stops::hex(&[0x062a24, 0x2ee6a8, 0xd9f99d, 0x0f766e]), ..MeshGradientParams::dusk() },
                _ => MeshGradientParams::lagoon(),
            };
            let p = MeshGradientParams { speed: if d[1] > 0.0 { d[1] } else { p.speed }, ..p };
            return Some(Fx::fill(p).on(forma).at(t).seed(d[2] as u32 + 1));
        }
        LAVA => {
            let p = if d[0] as u32 == 1 { MetaballParams::mint() } else { MetaballParams::lava() };
            return Some(Fx::fill(p).on(forma).at(t).seed(d[2] as u32 + 1));
        }
        OURO => {
            // Ouro calmo: ondas largas e pouco contraste, para não brigar com o texto.
            let mut p = LiquidMetalParams { scale: 420.0, contrast: 0.75, speed: 0.5, dome: 0.6, ..LiquidMetalParams::gold() };
            if d[0] > 0.0 {
                p.flow *= d[0];
            }
            Fx::fill(p)
        }
        VITRAL => Fx::fill(if d[0] as u32 == 1 { VoronoiParams::cells() } else { VoronoiParams::stained() }),
        ONDA => Fx::fill(WaveParams::sea()),
        FOGO => {
            let style = match d[0] as u32 {
                1 => FireStyle::Border,
                2 => FireStyle::Heat,
                3 => FireStyle::Embers,
                _ => FireStyle::Top,
            };
            Fx::fire(FireParams { style, intensity: d[1], height: if d[2] > 0.0 { d[2] } else { 0.5 }, embers: 24, scale: 26.0, ..FireParams::default() })
        }
        _ => return None,
    };
    Some(fx.on(forma).at(t))
}

#[derive(Default)]
pub struct Gfx {
    fx: Option<FxRenderer>,
}

impl Compositor<Toast> for Gfx {
    fn animating(&self) -> bool {
        true
    }

    fn render(&mut self, f: &mut Frame<'_, Toast>) {
        let (device, queue, size) = (f.device, f.queue, f.size);
        let t = f.rt.t as f32;
        let mut onde: Vec<u32> = Vec::new();
        let mut camadas: Vec<FxLayer> = Vec::new();
        let mut fogo = false;
        let mut lugares: Vec<FxSlot> = Vec::new();
        for (n, i) in f.rt.instances.iter().enumerate() {
            if i.params[1] != KIND_EFFECT {
                continue;
            }
            /* A marca do efeito vem do próprio elemento (como o `effect_mark` do Rune faz):
             * `rt.marks` fica vazio nos overlays, e lá todo efeito virava "nenhum". */
            let tipo = ((i.border[0] as u32 & 0xFFFF) | (i.border[1] as u32 & 0xFFFF) << 16) & 0xff;
            let k = i.params[3];
            let [x, y, w, h] = i.rect.map(|v| v / k);
            let r = i.radii.iter().fold(0.0f32, |a, v| a.max(v.abs())) / k;
            let Some(l) = camada(tipo, i.uv, Shape::rounded(x, y, w, h, r), t) else { continue };
            fogo |= tipo == FOGO;
            onde.push(n as u32);
            camadas.push(l);
            lugares.push(FxSlot::default().scale(k).clip(i.clip, i.fade));
        }
        let fx = self.fx.get_or_insert_with(|| {
            let mut fx = FxRenderer::new(device, f.format, FxOptions { dither: true });
            // O fogo é uma simulação de partículas na placa: liga uma vez, avança a cada quadro.
            fx.set_fire_sim(device, true);
            fx
        });
        fx.set_srgb_blend(f.srgb_blend());
        fx.add_format(device, wgpu::TextureFormat::Rgba16Float);
        fx.add_format(device, f.format);
        fx.prepare_with_slots(device, queue, &FxFrame { viewport: [size.0, size.1], scale: 1.0, layers: &camadas, backdrop: None, sources: &[] }, &lugares);
        if fogo {
            fx.simulate(queue, f.encoder, None);
        }
        let clear = f.rt.clear_color();
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
        f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |fase, s: &EffectSite<'_>| {
            let Some(k) = onde.iter().position(|n| *n == s.index) else { return };
            match fase {
                EffectPhase::Backdrop(enc) => {
                    if let Some(bd) = s.backdrop {
                        fx.blur_backdrop(device, queue, enc, bd, k);
                    }
                }
                EffectPhase::Draw(pass) => {
                    fx.add_format(device, s.format);
                    fx.draw_layer_in(pass, s.format, s.origin, k);
                }
            }
        });
    }
}
