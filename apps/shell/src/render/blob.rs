//! The surface shader: compiles `blob.hlsl` once and draws a full-screen
//! triangle with the scene in a constant buffer.

use std::{cell::RefCell, sync::Arc};

use anyhow::{Context, Result, bail};
use norbanner_core::sdf::Scene;
use norbanner_shell::icons::IconImage;
use norbanner_theme::Color;
use windows::{
    Win32::Foundation::RECT,
    Win32::Graphics::{
        Direct3D::{D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, Fxc::D3DCompile, ID3DBlob},
        Direct3D11::{
            D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
            D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
            D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_NEVER,
            D3D11_CPU_ACCESS_WRITE, D3D11_CULL_NONE, D3D11_FILL_SOLID,
            D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE,
            D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC,
            D3D11_RESOURCE_MISC_GENERATE_MIPS, D3D11_SAMPLER_DESC, D3D11_SUBRESOURCE_DATA,
            D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
            D3D11_USAGE_DYNAMIC, D3D11_USAGE_IMMUTABLE, D3D11_VIEWPORT, ID3D11BlendState,
            ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
            ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState,
            ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
        },
        Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
    },
    core::{PCSTR, s},
};

const SOURCE: &str = include_str!("blob.hlsl");
pub const MAX_BLOBS: usize = 24;

/// What the shader draws, in physical pixels.
#[derive(Clone, Debug, Default)]
pub struct BlobScene {
    pub scene: Scene,
    pub color: Color,
    pub shadow: Color,
    pub shadow_size: f32,
    pub shadow_alpha: f32,
    /// The blurred wallpaper to show through the surface (frosted glass),
    /// with its generation, and how much of `color` lies over it.
    pub glass: Option<(u32, Arc<IconImage>)>,
    pub tint: f32,
    /// A line along the surface's edge (alpha 0: none), and its width.
    pub outline: Color,
    pub outline_width: f32,
    /// The neon frame along the edge (alpha 0: none), its tube's width and
    /// how far its glow reaches, in physical pixels.
    pub neon: Color,
    pub neon_width: f32,
    pub neon_reach: f32,
    /// A maximized window fills the hole, square corners included.
    pub filled: bool,
    /// The screen's colour beside each corner of the hole (alpha 0: not
    /// known), for the square corners of that window over a wallpaper there
    /// is no picture of.
    pub corners: [[f32; 4]; 4],
    /// Liquid glass instead of a solid or frosted surface.
    pub liquid: Option<Liquid>,
}

/// A picture on the graphics card with its smaller copies (mipmaps), and
/// where it falls on the target: uv = pixel * xy + zw.
#[derive(Clone, Debug)]
pub struct Picture {
    pub view: ID3D11ShaderResourceView,
    pub cover: [f32; 4],
}

/// How liquid glass looks, in physical pixels.
#[derive(Clone, Debug, Default)]
pub struct Liquid {
    /// The sharp wallpaper, bent along the edges.
    pub wallpaper: Option<Picture>,
    /// What is behind the window, apps included.
    pub behind: Option<Picture>,
    /// The bevel's width, and how thick the glass is under it.
    pub bezel: f32,
    pub depth: f32,
    pub blur: f32,
    /// How much of the theme's surface colours it (0: clear).
    pub tint: f32,
    pub dark: bool,
    /// How much the frame around the windows may be tinted for its words
    /// (1), or is bare glass (0).
    pub frame: f32,
    /// The frame is not there at all: nothing of it blurs or shades what is
    /// behind.
    pub clear: bool,
    /// How much the theme's colour fills the frame: 0 lets everything
    /// through, 1 is solid.
    pub solid: f32,
    /// The frame blurs all that is behind it, as the menus do, instead of
    /// showing it live.
    pub frosted: bool,
    /// The theme's colour over what shows live through a panel, when there
    /// is no picture of it (a moving wallpaper); 0: no panel is like that.
    pub veil: f32,
    /// How much the frame and the bar are of the open panel's glass (0: none
    /// is open, 1: all of it), so their colours match.
    pub shared: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    inner: [f32; 4],
    params: [f32; 4],
    surface: [f32; 4],
    shadow: [f32; 4],
    counts: [f32; 4],
    glass: [f32; 4],
    cover: [f32; 4],
    outline: [f32; 4],
    neon: [f32; 4],
    neon_params: [f32; 4],
    liquid: [f32; 4],
    liquid_tint: [f32; 4],
    behind_cover: [f32; 4],
    liquid_has: [f32; 4],
    liquid_frame: [f32; 4],
    corners: [[f32; 4]; 4],
    blobs: [[f32; 4]; MAX_BLOBS],
    radii: [[f32; 4]; MAX_BLOBS],
}

pub struct Pipeline {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    constants: ID3D11Buffer,
    /// Premultiplied "over", and a rasterizer that obeys a scissor, for
    /// lone lenses drawn among Direct2D's.
    pub(super) over: ID3D11BlendState,
    pub(super) scissor: ID3D11RasterizerState,
    pub(super) sampler: ID3D11SamplerState,
    /// The wallpaper texture and the generation it was made from.
    wallpaper: RefCell<Option<(u32, ID3D11ShaderResourceView)>>,
}

/// A shader view of `image` on `device`.
fn texture(device: &ID3D11Device, image: &IconImage) -> Result<ID3D11ShaderResourceView> {
    let mut tex: Option<ID3D11Texture2D> = None;
    let mut view = None;
    // SAFETY: `bgra` holds width*height*4 bytes for the initial data.
    unsafe {
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: image.width,
                Height: image.height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            },
            Some(&D3D11_SUBRESOURCE_DATA {
                pSysMem: image.bgra.as_ptr().cast(),
                SysMemPitch: image.width * 4,
                SysMemSlicePitch: 0,
            }),
            Some(&mut tex),
        )?;
        device.CreateShaderResourceView(&tex.context("no texture")?, None, Some(&mut view))?;
    }
    view.context("no texture view")
}

/// `image` on the graphics card with its smaller copies, so the glass can
/// soften it cheaply.
pub fn mipped(
    device: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    image: &IconImage,
) -> Result<ID3D11ShaderResourceView> {
    if image.width == 0
        || image.height == 0
        || image.bgra.len() < (image.width * image.height * 4) as usize
    {
        bail!("an empty picture");
    }
    let mut tex: Option<ID3D11Texture2D> = None;
    let mut view = None;
    // SAFETY: `bgra` holds width*height*4 bytes, checked above.
    unsafe {
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: image.width,
                Height: image.height,
                MipLevels: 0,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut tex),
        )?;
        let tex = tex.context("no texture")?;
        ctx.UpdateSubresource(
            &tex,
            0,
            None,
            image.bgra.as_ptr().cast(),
            image.width * 4,
            0,
        );
        device.CreateShaderResourceView(&tex, None, Some(&mut view))?;
        let view = view.context("no texture view")?;
        ctx.GenerateMips(&view);
        Ok(view)
    }
}

/// Where a picture `iw`×`ih` covering a `w`×`h` target falls, as Windows'
/// "fill" does: uv = pixel * xy + zw.
pub fn cover(iw: u32, ih: u32, w: u32, h: u32) -> [f32; 4] {
    let (iw, ih, w, h) = (iw as f32, ih as f32, w as f32, h as f32);
    let scale = (w / iw).max(h / ih);
    let (dw, dh) = (iw * scale, ih * scale);
    [
        1.0 / dw,
        1.0 / dh,
        -(w - dw) / 2.0 / dw,
        -(h - dh) / 2.0 / dh,
    ]
}

pub fn compile(source: &str, entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    // SAFETY: The source outlives the call; blobs are owned locals.
    let result = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            s!("shader.hlsl"),
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(error) = result {
        let message = errors.map_or_else(String::new, |blob| {
            // SAFETY: The error blob holds an ANSI string of its size.
            unsafe {
                let bytes = std::slice::from_raw_parts(
                    blob.GetBufferPointer() as *const u8,
                    blob.GetBufferSize(),
                );
                String::from_utf8_lossy(bytes).into_owned()
            }
        });
        bail!("shader did not compile: {error} {message}");
    }
    let code = code.context("shader compiler returned nothing")?;
    // SAFETY: The blob holds bytecode of its size.
    Ok(unsafe {
        std::slice::from_raw_parts(code.GetBufferPointer() as *const u8, code.GetBufferSize())
            .to_vec()
    })
}

impl Pipeline {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        let vs_code = compile(SOURCE, s!("vs"), s!("vs_4_0"))?;
        let ps_code = compile(SOURCE, s!("ps"), s!("ps_4_0"))?;
        let mut vs = None;
        let mut ps = None;
        let mut constants = None;
        let mut sampler = None;
        let mut over = None;
        let mut scissor = None;
        // SAFETY: Bytecode and descriptors are valid for each call.
        unsafe {
            device.CreateVertexShader(&vs_code, None, Some(&mut vs))?;
            device.CreatePixelShader(&ps_code, None, Some(&mut ps))?;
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
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let mut blend = D3D11_BLEND_DESC::default();
            blend.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&blend, Some(&mut over))?;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    ScissorEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut scissor),
            )?;
        }
        Ok(Self {
            vs: vs.context("no vertex shader")?,
            ps: ps.context("no pixel shader")?,
            constants: constants.context("no constant buffer")?,
            sampler: sampler.context("no sampler")?,
            over: over.context("no blend state")?,
            scissor: scissor.context("no rasterizer")?,
            wallpaper: RefCell::new(None),
        })
    }

    pub fn draw(
        &self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        width: u32,
        height: u32,
        scene: &BlobScene,
        parts: Option<&[RECT]>,
    ) -> Result<()> {
        self.paint(ctx, rtv, width, height, scene, None, parts)
    }

    /// Draws the scene: over everything, or (`lens`) blended onto what is
    /// there, inside a scissor and at an opacity. With `parts`, only those
    /// are drawn again.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        width: u32,
        height: u32,
        scene: &BlobScene,
        lens: Option<(RECT, f32)>,
        parts: Option<&[RECT]>,
    ) -> Result<()> {
        let s = &scene.scene;
        let c = scene.color;
        let mut constants = Constants {
            inner: [s.inner.x, s.inner.y, s.inner.w, s.inner.h],
            params: [
                s.inner_radius,
                s.smoothing,
                scene.shadow_size,
                scene.shadow_alpha,
            ],
            // Premultiplied for the swap chain.
            surface: [c.r * c.a, c.g * c.a, c.b * c.a, c.a],
            shadow: [scene.shadow.r, scene.shadow.g, scene.shadow.b, 1.0],
            counts: [0.0, scene.outline_width, 0.0, 0.0],
            glass: [0.0; 4],
            cover: [0.0; 4],
            outline: [
                scene.outline.r,
                scene.outline.g,
                scene.outline.b,
                scene.outline.a,
            ],
            neon: [scene.neon.r, scene.neon.g, scene.neon.b, scene.neon.a],
            neon_params: [scene.neon_width, scene.neon_reach, 0.0, 0.0],
            liquid: [0.0; 4],
            liquid_tint: [0.0, 0.0, 1.0, 0.0],
            behind_cover: [0.0; 4],
            liquid_has: [0.0; 4],
            liquid_frame: [0.0; 4],
            corners: scene.corners,
            blobs: [[0.0; 4]; MAX_BLOBS],
            radii: [[0.0; 4]; MAX_BLOBS],
        };
        let mut count = 0;
        for blob in s
            .blobs
            .iter()
            .filter(|b| b.rect.w > 0.5 && b.rect.h > 0.5)
            .take(MAX_BLOBS)
        {
            constants.blobs[count] = [blob.rect.x, blob.rect.y, blob.rect.w, blob.rect.h];
            constants.radii[count] = [blob.radius, 0.0, 0.0, 0.0];
            count += 1;
        }
        constants.counts[0] = count as f32;
        constants.liquid_frame[2] = if scene.filled { 1.0 } else { 0.0 };
        let view = self.wallpaper_view(ctx, scene);
        let mut views = [view.clone(), None];
        if let Some(liquid) = &scene.liquid {
            constants.liquid = [1.0, liquid.bezel, liquid.depth, liquid.blur];
            let (opacity, lone) = lens.map_or((1.0, 0.0), |(_, opacity)| (opacity, 1.0));
            constants.liquid_tint = [
                liquid.tint,
                if liquid.dark { 1.0 } else { 0.0 },
                opacity,
                lone,
            ];
            constants.liquid_has[2] = liquid.frame;
            constants.liquid_frame[0] = liquid.solid;
            constants.liquid_frame[1] = if liquid.frosted { 1.0 } else { 0.0 };
            constants.liquid_frame[3] = liquid.veil;
            constants.counts[2] = liquid.shared;
            constants.liquid_has[3] = if liquid.clear { 1.0 } else { 0.0 };
            // The shader tints with the plain colour.
            constants.surface = [c.r, c.g, c.b, 1.0];
            if let Some(picture) = &liquid.wallpaper {
                constants.cover = picture.cover;
                constants.liquid_has[0] = 1.0;
                views[0] = Some(picture.view.clone());
            }
            if let Some(picture) = &liquid.behind {
                constants.behind_cover = picture.cover;
                constants.liquid_has[1] = 1.0;
                views[1] = Some(picture.view.clone());
            }
        }
        if scene.liquid.is_none()
            && let (Some(_), Some((_, image))) = (&view, &scene.glass)
        {
            // Cover the screen, as Windows' "fill" does.
            let (iw, ih) = (image.width as f32, image.height as f32);
            let (w, h) = (width as f32, height as f32);
            let scale = (w / iw).max(h / ih);
            let (dw, dh) = (iw * scale, ih * scale);
            constants.glass = [1.0, scene.tint, 0.0, 0.0];
            constants.cover = [
                1.0 / dw,
                1.0 / dh,
                -(w - dw) / 2.0 / dw,
                -(h - dh) / 2.0 / dh,
            ];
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

            if lens.is_none() && parts.is_none() {
                ctx.ClearRenderTargetView(rtv, &[0.0; 4]);
            }
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width as f32,
                Height: height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            ctx.PSSetShaderResources(0, Some(&views));
            ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            match lens {
                Some((clip, _)) => {
                    ctx.OMSetBlendState(&self.over, None, u32::MAX);
                    ctx.RSSetState(&self.scissor);
                    ctx.RSSetScissorRects(Some(&[clip]));
                }
                None => {
                    ctx.OMSetBlendState(None, None, u32::MAX);
                    ctx.RSSetState(None);
                }
            }
            match parts {
                Some(parts) => {
                    ctx.RSSetState(&self.scissor);
                    for part in parts {
                        ctx.RSSetScissorRects(Some(&[*part]));
                        ctx.Draw(3, 0);
                    }
                }
                None => ctx.Draw(3, 0),
            }
            if lens.is_some() || parts.is_some() {
                ctx.OMSetBlendState(None, None, u32::MAX);
                ctx.RSSetState(None);
            }
            ctx.PSSetShaderResources(0, Some(&[None, None]));
            ctx.OMSetRenderTargets(None, None);
        }
        Ok(())
    }

    /// The texture for the scene's wallpaper, made when it changes.
    fn wallpaper_view(
        &self,
        ctx: &ID3D11DeviceContext,
        scene: &BlobScene,
    ) -> Option<ID3D11ShaderResourceView> {
        let (generation, image) = scene.glass.as_ref()?;
        if image.width == 0 || image.height == 0 {
            return None;
        }
        let mut cached = self.wallpaper.borrow_mut();
        if let Some((made, view)) = cached.as_ref()
            && made == generation
        {
            return Some(view.clone());
        }
        // SAFETY: The context belongs to a live device.
        let device = unsafe { ctx.GetDevice() }.ok()?;
        let view = texture(&device, image).ok()?;
        *cached = Some((*generation, view.clone()));
        Some(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader is compiled when the shell starts: a mistake in it must
    /// show here, not as a shell that cannot draw.
    #[test]
    fn the_shader_compiles() -> Result<()> {
        compile(SOURCE, s!("vs"), s!("vs_4_0"))?;
        compile(SOURCE, s!("ps"), s!("ps_4_0"))?;
        Ok(())
    }

    /// The constants the shader reads, in its order and size.
    #[test]
    fn the_constants_match_the_shader() {
        // 19 float4 before the blobs, then the blobs and their radii.
        assert_eq!(size_of::<Constants>(), (19 + MAX_BLOBS * 2) * 16);
        assert!(SOURCE.contains("float4 blobs[24]"));
    }
}
