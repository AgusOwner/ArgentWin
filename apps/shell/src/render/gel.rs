//! Liquid that melts and drips (`gel.hlsl`): a card of thick dark glass with
//! a cover inside, its drips and the drops they let go, drawn among
//! Direct2D's. Compiled the first time something drips.

use std::{
    cell::RefCell,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Context, Result};
use norbanner_core::geom::Rect;
use norbanner_theme::Color;
use windows::{
    Win32::Foundation::RECT,
    Win32::Graphics::{
        Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
        Direct3D11::{
            D3D11_BIND_CONSTANT_BUFFER, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_WRITE,
            D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
            ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
            ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11VertexShader,
        },
    },
    core::s,
};

use super::blob;

const SOURCE: &str = include_str!("gel.hlsl");
/// The most drips, and the most drops, drawn at once.
pub const MOST: usize = 8;

/// One drip hanging from the card.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drip {
    pub x: f32,
    /// The middle of the bulb at its end.
    pub y: f32,
    pub bulb: f32,
    pub neck: f32,
}

/// One drop on its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// How much its speed stretches it (0: round).
    pub stretch: f32,
}

/// What to draw, in logical pixels.
#[derive(Clone, Debug, Default)]
pub struct Gel {
    /// The card; `None` for drops alone.
    pub card: Option<Rect>,
    pub radius: f32,
    pub bevel: f32,
    pub color: Color,
    /// Seconds of dripping: its folds drift with them.
    pub clock: f32,
    pub shadow: f32,
    pub drips: Vec<Drip>,
    pub drops: Vec<Drop>,
}

/// The shaders, compiled on a thread of their own the first time they are
/// wanted: it takes a couple of seconds, too long to hold the desktop.
static CODE: OnceLock<Option<(Vec<u8>, Vec<u8>)>> = OnceLock::new();
/// Something was drawn without the liquid and waits for it.
static AWAITED: AtomicBool = AtomicBool::new(false);

fn compiled() -> Option<(Vec<u8>, Vec<u8>)> {
    let code = blob::compile(SOURCE, s!("vs"), s!("vs_4_0"))
        .and_then(|vs| Ok((vs, blob::compile(SOURCE, s!("ps"), s!("ps_4_0"))?)));
    code.inspect_err(|error| {
        norbanner_shell::log::line(&format!("the liquid's shader failed: {error:#}"));
    })
    .ok()
}

/// Whether the shaders are ready (or failed for good); starts them if not.
pub fn ready() -> bool {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        let work = || {
            CODE.get_or_init(compiled);
        };
        // The previews draw a single frame: they wait.
        if cfg!(test) || std::thread::Builder::new().spawn(work).is_err() {
            CODE.get_or_init(compiled);
        }
    });
    let ready = CODE.get().is_some();
    AWAITED.store(!ready, Ordering::Relaxed);
    ready
}

/// Whether what was drawn has to be drawn again once the liquid is ready.
pub fn awaited() -> bool {
    AWAITED.load(Ordering::Relaxed)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    card: [f32; 4],
    look: [f32; 4],
    tone: [f32; 4],
    art: [f32; 4],
    counts: [f32; 4],
    drips: [[f32; 4]; MOST],
    drops: [[f32; 4]; MOST],
}

pub struct Pipeline {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    constants: ID3D11Buffer,
    /// The cover last shown, with its key and size.
    cover: RefCell<Option<(u64, ID3D11ShaderResourceView)>>,
}

/// Where logical pixels fall on the target: `pixel = p * scale + offset`.
#[derive(Clone, Copy)]
pub struct Place {
    pub scale: f32,
    pub offset: (f32, f32),
}

impl Pipeline {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        let (vs_code, ps_code) = CODE.get().and_then(Option::as_ref).context("no shaders")?;
        let (mut vs, mut ps, mut constants) = (None, None, None);
        // SAFETY: Bytecode and descriptor are valid for each call.
        unsafe {
            device.CreateVertexShader(vs_code, None, Some(&mut vs))?;
            device.CreatePixelShader(ps_code, None, Some(&mut ps))?;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of::<Constants>() as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut constants),
            )?;
        }
        Ok(Self {
            vs: vs.context("no vertex shader")?,
            ps: ps.context("no pixel shader")?,
            constants: constants.context("no constant buffer")?,
            cover: RefCell::new(None),
        })
    }

    /// The cover on the graphics card, uploaded again when it changes.
    fn cover(
        &self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        cover: Option<(u64, &norbanner_shell::icons::IconImage)>,
    ) -> Option<ID3D11ShaderResourceView> {
        let mut kept = self.cover.borrow_mut();
        let (key, image) = cover?;
        if let Some((made, view)) = kept.as_ref()
            && *made == key
        {
            return Some(view.clone());
        }
        let view = blob::mipped(device, ctx, image).ok()?;
        *kept = Some((key, view.clone()));
        Some(view)
    }

    /// Draws `gel` over what `rtv` (`size`) has, inside `clip`.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        shared: &blob::Pipeline,
        rtv: &ID3D11RenderTargetView,
        size: (u32, u32),
        gel: &Gel,
        cover: Option<(u64, &norbanner_shell::icons::IconImage)>,
        place: Place,
        clip: RECT,
        opacity: f32,
    ) -> Result<()> {
        let s = place.scale;
        let at = |x: f32, y: f32| (x * s + place.offset.0, y * s + place.offset.1);
        let mut constants = Constants {
            card: [0.0; 4],
            look: [gel.radius * s, gel.bevel * s, s, opacity],
            tone: [gel.color.r, gel.color.g, gel.color.b, gel.clock],
            art: [0.0; 4],
            counts: [
                gel.drips.len().min(MOST) as f32,
                gel.drops.len().min(MOST) as f32,
                0.0,
                gel.shadow * s,
            ],
            drips: [[0.0; 4]; MOST],
            drops: [[0.0; 4]; MOST],
        };
        for (to, d) in constants.drips.iter_mut().zip(&gel.drips) {
            let (x, y) = at(d.x, d.y);
            *to = [x, y, d.bulb * s, d.neck * s];
        }
        for (to, d) in constants.drops.iter_mut().zip(&gel.drops) {
            let (x, y) = at(d.x, d.y);
            *to = [x, y, d.radius * s, d.stretch];
        }
        let mut view = None;
        if let Some(card) = gel.card {
            let (x, y) = at(card.x, card.y);
            let (w, h) = (card.w * s, card.h * s);
            constants.card = [x, y, w, h];
            view = self.cover(device, ctx, cover);
            if let (Some(_), Some((_, image))) = (&view, cover) {
                let [sx, sy, ox, oy] = blob::cover(
                    image.width,
                    image.height,
                    w.max(1.0) as u32,
                    h.max(1.0) as u32,
                );
                constants.art = [sx, sy, ox - x * sx, oy - y * sy];
                constants.counts[2] = 1.0;
            }
        }
        // SAFETY: The mapped buffer is exactly `Constants` sized; every
        // object bound belongs to this device.
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(
                &self.constants,
                0,
                D3D11_MAP_WRITE_DISCARD,
                0,
                Some(&mut mapped),
            )?;
            mapped.pData.cast::<Constants>().write_unaligned(constants);
            ctx.Unmap(&self.constants, 0);
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: size.0 as f32,
                Height: size.1 as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            ctx.PSSetShaderResources(0, Some(&[view]));
            ctx.PSSetSamplers(0, Some(&[Some(shared.sampler.clone())]));
            ctx.OMSetBlendState(&shared.over, None, u32::MAX);
            ctx.RSSetState(&shared.scissor);
            ctx.RSSetScissorRects(Some(&[clip]));
            ctx.Draw(3, 0);
            ctx.OMSetBlendState(None, None, u32::MAX);
            ctx.RSSetState(None);
            ctx.PSSetShaderResources(0, Some(&[None]));
            ctx.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mistake in the shader must show here, not as a card that is gone.
    #[test]
    fn the_shader_compiles() -> Result<()> {
        blob::compile(SOURCE, s!("vs"), s!("vs_4_0"))?;
        blob::compile(SOURCE, s!("ps"), s!("ps_4_0"))?;
        Ok(())
    }

    /// The constants the shader reads, in its order and size.
    #[test]
    fn the_constants_match_the_shader() {
        assert_eq!(size_of::<Constants>(), (5 + MOST * 2) * 16);
        assert!(SOURCE.contains(&format!("float4 drips[{MOST}]")));
        assert!(SOURCE.contains(&format!("float4 drops[{MOST}]")));
    }
}
