//! An animated wallpaper drawn behind the desktop's icons and widgets: a GIF
//! (its frames decoded with WIC on a worker, a few ahead of the one shown)
//! or a video (played by Media Foundation's media engine on the shell's own
//! GPU device, so decoding is done by the graphics card and frames never
//! touch the CPU).
//!
//! Wallpaper Engine always comes first: while it shows a wallpaper, nothing
//! is played here. Playing stops while windows cover every desktop, and a
//! video covered for a while closes its player, keeping only its last frame.
//! Taken off, nothing of it stays: no player, threads nor Media Foundation.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use norbanner_core::{anim::fits, geom::Rect};
use norbanner_shell::{
    icons::IconImage,
    wallpaper::{Media, media},
};
use windows::{
    Win32::{
        Foundation::{RECT, S_OK},
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_SIZE_U, D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE,
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
                },
                D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, ID2D1Bitmap1,
            },
            Direct3D11::{
                D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_TEXTURE2D_DESC,
                D3D11_USAGE_DEFAULT, ID3D11Multithread, ID3D11Texture2D,
            },
            Dxgi::{
                Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
                IDXGISurface,
            },
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder,
                IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
                WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
            },
        },
        Media::MediaFoundation::{
            CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine,
            IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl,
            MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER, MF_MEDIA_ENGINE_EVENT_ERROR,
            MF_MEDIA_ENGINE_FORCEMUTE, MF_MEDIA_ENGINE_READY_HAVE_METADATA,
            MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION, MFCreateAttributes,
            MFCreateDXGIDeviceManager, MFSTARTUP_FULL, MFShutdown, MFStartup,
        },
        System::Com::{
            CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
            CoInitializeEx,
        },
    },
    core::{BSTR, HSTRING, Interface, implement},
};

use crate::render::{Gpu, paint::Painter};

/// A video that gives no picture for this long will not give one: Windows
/// has no decoder for it, or it is only sound.
const NO_PICTURE: Duration = Duration::from_secs(12);

/// A video covered for this long closes its player: paused, it still holds
/// hundreds of MB of decoded frames.
const SLEEP_AFTER: Duration = Duration::from_secs(10);

pub enum Live {
    Gif(Gif),
    Video(Video),
}

impl Live {
    /// Starts playing `path`, at most `side` pixels on its longer side;
    /// `None` when it cannot be played.
    pub fn open(path: &str, side: u32, gpu: &Gpu) -> Option<Self> {
        let path = Path::new(path);
        if !path.is_file() {
            return None;
        }
        let opened = match media(path)? {
            Media::Gif => Gif::open(path).map(Self::Gif).map_err(|e| e.to_string()),
            Media::Video => Video::open(path, side, gpu)
                .map(Self::Video)
                .map_err(|e| e.to_string()),
            Media::Image => return None,
        };
        opened
            .map_err(|error| {
                norbanner_shell::log::line(&format!(
                    "live wallpaper: could not play {}: {error}",
                    path.display()
                ));
            })
            .ok()
    }

    /// The file it plays.
    pub fn path(&self) -> &Path {
        match self {
            Self::Gif(gif) => &gif.path,
            Self::Video(video) => &video.path,
        }
    }

    /// Pauses (covered desktops) or plays on.
    pub fn set_paused(&mut self, paused: bool) {
        match self {
            Self::Gif(gif) => gif.paused = paused,
            Self::Video(video) => video.set_paused(paused),
        }
    }

    /// Closes the player of a video that has been covered for a while; it
    /// opens again, where it was, once it shows. Whether it did just now.
    pub fn sleep(&mut self, now: Instant) -> bool {
        match self {
            Self::Gif(_) => false,
            Self::Video(video) => video.sleep(now),
        }
    }

    /// Whether the graphics memory kept for speed can go: nothing plays.
    pub fn idle(&self) -> bool {
        match self {
            Self::Gif(gif) => gif.paused || gif.ended,
            Self::Video(video) => video.player.is_none(),
        }
    }

    /// Whether it changes from frame to frame (it needs the animation timer).
    pub fn moving(&self) -> bool {
        match self {
            Self::Gif(gif) => !gif.paused && !gif.ended,
            Self::Video(video) => !video.paused,
        }
    }

    /// Whether it has a picture to show: until then the still one stays.
    pub fn shown(&self) -> bool {
        self.bitmap().is_some()
    }

    /// Whether it turned out that it cannot be played.
    pub fn failed(&self) -> bool {
        match self {
            Self::Gif(gif) => gif.ended && gif.bitmap.is_none(),
            Self::Video(video) => video.failed(),
        }
    }

    /// Takes the newest frame, if its time has come. Whether the picture
    /// changed, and the desktops have to be drawn again.
    pub fn advance(&mut self, gpu: &Gpu, now: Instant) -> bool {
        match self {
            Self::Gif(gif) => gif.advance(gpu, now),
            Self::Video(video) => video.advance(gpu),
        }
    }

    fn bitmap(&self) -> Option<&ID2D1Bitmap1> {
        match self {
            Self::Gif(gif) => gif.bitmap.as_ref().map(|(bitmap, _, _)| bitmap),
            Self::Video(video) => video.bitmap.as_ref(),
        }
    }

    /// Draws the current frame covering `rect`.
    pub fn paint(&self, p: &mut Painter, rect: Rect) {
        if let Some(bitmap) = self.bitmap() {
            p.bitmap_cover(bitmap, rect);
        }
    }
}

/// A GIF frame composed in full, with how long it shows.
type Frame = (IconImage, Duration);

/// Frames decoded ahead of the one shown. A GIF's frames are big once
/// decoded (8 MB each at 1080p): only these few are ever in memory.
const FRAMES_AHEAD: usize = 2;

pub struct Gif {
    path: PathBuf,
    frames: mpsc::Receiver<Frame>,
    /// The picture shown, reused for every frame.
    bitmap: Option<(ID2D1Bitmap1, u32, u32)>,
    /// When the next frame's time comes.
    due: Option<Instant>,
    paused: bool,
    /// No more frames will come: a single picture, or not a GIF.
    ended: bool,
}

impl Gif {
    fn open(path: &Path) -> std::io::Result<Self> {
        let (tx, frames) = mpsc::sync_channel(FRAMES_AHEAD);
        let file = path.to_path_buf();
        thread::Builder::new()
            .name("live-gif".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                // Full, the channel holds the worker back (a paused
                // wallpaper costs nothing); closed, it ends it.
                if play_gif(&file, 40_000_000, |_, frame| tx.send(frame).is_ok()).is_none() {
                    norbanner_shell::log::line(&format!(
                        "live wallpaper: could not read {}",
                        file.display()
                    ));
                }
            })?;
        Ok(Self {
            path: path.to_path_buf(),
            frames,
            bitmap: None,
            due: None,
            paused: false,
            ended: false,
        })
    }

    fn advance(&mut self, gpu: &Gpu, now: Instant) -> bool {
        if self.paused || self.ended || self.due.is_some_and(|due| now < due) {
            return false;
        }
        match self.frames.try_recv() {
            Ok((image, delay)) => {
                // On time, frames follow each other exactly; after a pause
                // the loop goes on from where it was.
                self.due = Some(
                    self.due
                        .map(|due| due + delay)
                        .filter(|next| *next > now)
                        .unwrap_or(now + delay),
                );
                self.show(gpu, &image)
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.ended = true;
                false
            }
            Err(mpsc::TryRecvError::Empty) => false,
        }
    }

    fn show(&mut self, gpu: &Gpu, image: &IconImage) -> bool {
        let pitch = image.width * 4;
        // SAFETY: `bgra` holds width*height*4 bytes, for a bitmap of that
        // size on the shell's own device context.
        unsafe {
            if let Some((bitmap, w, h)) = &self.bitmap
                && (*w, *h) == (image.width, image.height)
            {
                return bitmap
                    .CopyFromMemory(None, image.bgra.as_ptr().cast(), pitch)
                    .is_ok();
            }
            self.bitmap = gpu
                .dc
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: image.width,
                        height: image.height,
                    },
                    Some(image.bgra.as_ptr().cast()),
                    pitch,
                    &bitmap_properties(D2D1_ALPHA_MODE_PREMULTIPLIED),
                )
                .ok()
                .map(|bitmap| (bitmap, image.width, image.height));
        }
        self.bitmap.is_some()
    }
}

fn bitmap_properties(alpha: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: alpha,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: std::mem::ManuallyDrop::new(None),
    }
}

/// How long a GIF frame shows: browsers treat 0 and 1 hundredths as 10.
fn gif_delay(hundredths: u32) -> Duration {
    Duration::from_millis(u64::from(if hundredths <= 1 { 10 } else { hundredths }) * 10)
}

fn number(reader: &windows::Win32::Graphics::Imaging::IWICMetadataQueryReader, name: &str) -> u32 {
    use windows::Win32::System::{
        Com::StructuredStorage::{PROPVARIANT, PropVariantClear},
        Variant::{VT_I2, VT_I4, VT_UI1, VT_UI2, VT_UI4},
    };
    let mut value = PROPVARIANT::default();
    // SAFETY: Reads one value into a local PROPVARIANT, reads the member its
    // type names, then frees it.
    unsafe {
        if reader
            .GetMetadataByName(&HSTRING::from(name), &raw mut value)
            .is_err()
        {
            return 0;
        }
        let inner = &value.Anonymous.Anonymous;
        let number = match inner.vt {
            VT_UI1 => u32::from(inner.Anonymous.bVal),
            VT_UI2 => u32::from(inner.Anonymous.uiVal),
            VT_UI4 => inner.Anonymous.ulVal,
            VT_I2 => inner.Anonymous.iVal.max(0) as u32,
            VT_I4 => inner.Anonymous.lVal.max(0) as u32,
            _ => 0,
        };
        let _ = PropVariantClear(&raw mut value);
        number
    }
}

/// Gives `show` every frame of a GIF, composed onto its canvas as browsers
/// show it, over and over until it returns `false`. A GIF with a single
/// frame is given once. `None` when the file cannot be read.
fn play_gif(path: &Path, max_pixels: u64, mut show: impl FnMut(u32, Frame) -> bool) -> Option<()> {
    // SAFETY: WIC objects live for this function; pixel buffers are sized
    // for exactly the rects copied.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder: IWICBitmapDecoder = factory
            .CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let count = decoder.GetFrameCount().ok()?;
        let global = decoder.GetMetadataQueryReader().ok();
        let first = decoder.GetFrame(0).ok()?;
        let (mut fw, mut fh) = (0, 0);
        first.GetSize(&mut fw, &mut fh).ok()?;
        let (mut width, mut height) = global.as_ref().map_or((0, 0), |g| {
            (
                number(g, "/logscrdesc/Width"),
                number(g, "/logscrdesc/Height"),
            )
        });
        if width == 0 || height == 0 {
            (width, height) = (fw, fh);
        }
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > max_pixels {
            return None;
        }
        let stride = width as usize * 4;
        let frame_bytes = stride * height as usize;
        let mut canvas = vec![0u8; frame_bytes];
        // Frames that can be read: a damaged end is left out of the loop.
        let mut readable = count;
        for index in (0..count).cycle() {
            if index >= readable {
                continue;
            }
            if index == 0 {
                canvas.fill(0);
            }
            let Ok(frame) = decoder.GetFrame(index) else {
                if index == 0 {
                    return None;
                }
                readable = index;
                continue;
            };
            let reader = frame.GetMetadataQueryReader().ok();
            let read = |name: &str| reader.as_ref().map_or(0, |r| number(r, name));
            let (left, top) = (read("/imgdesc/Left"), read("/imgdesc/Top"));
            let delay = gif_delay(read("/grctlext/Delay"));
            let disposal = read("/grctlext/Disposal");
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h).ok()?;
            if u64::from(w) * u64::from(h) > max_pixels {
                return None;
            }
            let converter = factory.CreateFormatConverter().ok()?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;
            let mut pixels = vec![0u8; w as usize * h as usize * 4];
            converter
                .CopyPixels(std::ptr::null(), w * 4, &mut pixels)
                .ok()?;
            let previous = (disposal == 3).then(|| canvas.clone());
            // The frame over the canvas: its transparent pixels let what is
            // under them show.
            for y in 0..h {
                let cy = top + y;
                if cy >= height {
                    break;
                }
                for x in 0..w {
                    let cx = left + x;
                    if cx >= width {
                        break;
                    }
                    let src = (y as usize * w as usize + x as usize) * 4;
                    if pixels[src + 3] == 0 {
                        continue;
                    }
                    let dst = cy as usize * stride + cx as usize * 4;
                    canvas[dst..dst + 4].copy_from_slice(&pixels[src..src + 4]);
                }
            }
            let composed = IconImage {
                width,
                height,
                bgra: canvas.clone(),
            };
            if !show(index, (composed, delay)) || readable == 1 {
                break;
            }
            match disposal {
                // Back to the background: the frame's rect cleared.
                2 => {
                    for y in top..(top + h).min(height) {
                        let from = y as usize * stride + left.min(width) as usize * 4;
                        let to = y as usize * stride + (left + w).min(width) as usize * 4;
                        canvas[from..to].fill(0);
                    }
                }
                // Back to what was there before the frame.
                3 => {
                    if let Some(previous) = previous {
                        canvas = previous;
                    }
                }
                _ => {}
            }
        }
        Some(())
    }
}

const LOGO_FRAMES: u32 = 256;
const LOGO_BYTES: usize = 16 * 1024 * 1024;
const LOGO_PIXELS: u64 = 1_000_000;
const LOGO_ALL_PIXELS: u64 = 64_000_000;

/// One loop of the GIF at `path` for the bar's logo: each frame composed as
/// browsers show it, made to fit `max_side`, with how long it shows. `None`
/// when it is not a GIF, does not move, or is too large or too long to
/// animate. Requires COM on the calling thread.
pub fn logo_frames(path: &Path, max_side: u32) -> Option<Vec<Frame>> {
    if max_side == 0 || media(path) != Some(Media::Gif) {
        return None;
    }
    // SAFETY: The factory and the decoder are ours and live while used; the
    // caller set up COM on this thread.
    let (factory, count) = unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let count = factory
            .CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?
            .GetFrameCount()
            .ok()?;
        (factory, count)
    };
    if !(2..=LOGO_FRAMES).contains(&count) {
        return None;
    }
    let mut frames: Vec<Frame> = Vec::new();
    let mut whole = true;
    let max_pixels = LOGO_PIXELS.min(LOGO_ALL_PIXELS / u64::from(count));
    play_gif(path, max_pixels, |index, (image, delay)| {
        if index == 0 && !frames.is_empty() {
            return false;
        }
        match shrink(&factory, &image, max_side) {
            Some(small)
                if fits(
                    frames.len() + 1,
                    small.bgra.len(),
                    LOGO_FRAMES as usize,
                    LOGO_BYTES,
                ) =>
            {
                frames.push((small, delay));
            }
            _ => whole = false,
        }
        whole && frames.len() < LOGO_FRAMES as usize
    })?;
    (whole && frames.len() > 1).then_some(frames)
}

fn shrink(factory: &IWICImagingFactory, image: &IconImage, side: u32) -> Option<IconImage> {
    let divisor = image.width.max(image.height).max(side).max(1);
    let fit = |v: u32| ((u64::from(v) * u64::from(side)) / u64::from(divisor)).max(1) as u32;
    let (width, height) = (fit(image.width), fit(image.height));
    // SAFETY: WIC copies `bgra`, which holds width*height*4 bytes, into its
    // own bitmap; the destination is sized for its exact stride.
    unsafe {
        let source = factory
            .CreateBitmapFromMemory(
                image.width,
                image.height,
                &GUID_WICPixelFormat32bppPBGRA,
                image.width * 4,
                &image.bgra,
            )
            .ok()?;
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&source, width, height, WICBitmapInterpolationModeFant)
            .ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let mut bgra = vec![0u8; width as usize * height as usize * 4];
        converter
            .CopyPixels(std::ptr::null(), width * 4, &mut bgra)
            .ok()?;
        Some(IconImage {
            width,
            height,
            bgra,
        })
    }
}

/// Frames are asked for each tick; of the engine's events only errors count
/// (a codec Windows does not have, a damaged file).
#[implement(IMFMediaEngineNotify)]
struct Notify(Arc<AtomicU32>);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.0.store((param1 as u32).max(1), Ordering::Relaxed);
            norbanner_shell::log::line(&format!(
                "live wallpaper: the video cannot be played (error {param1}, {param2:#010x})"
            ));
        }
        Ok(())
    }
}

/// Media Foundation, open while this lives. Windows counts the openings, and
/// ends its threads with the last one.
struct Foundation;

impl Foundation {
    fn open() -> windows::core::Result<Self> {
        // SAFETY: Paired with the one in `drop`.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }?;
        Ok(Self)
    }
}

impl Drop for Foundation {
    fn drop(&mut self) {
        // SAFETY: Pairs the successful `MFStartup`.
        let _ = unsafe { MFShutdown() };
    }
}

/// What plays a video. Its fields go in this order.
struct Player {
    engine: IMFMediaEngine,
    /// Kept alive with the engine.
    _manager: IMFDXGIDeviceManager,
    _foundation: Foundation,
}

pub struct Video {
    path: PathBuf,
    /// None while it sleeps.
    player: Option<Player>,
    /// Where to go on from, in seconds, once the player knows the video.
    resume: Option<f64>,
    /// Since when it is paused.
    paused_at: Option<Instant>,
    /// What frames are copied to, as a texture and as a picture to draw.
    texture: Option<(ID3D11Texture2D, ID2D1Bitmap1, u32, u32)>,
    /// The same picture, once it has a frame.
    bitmap: Option<ID2D1Bitmap1>,
    last: i64,
    paused: bool,
    /// The longer side its frames are kept at: the largest screen's.
    side: u32,
    /// The media engine's error, 0 for none.
    error: Arc<AtomicU32>,
    /// Since when it plays without having given a picture.
    waiting: Option<Instant>,
}

/// The size to keep a video's frames at: its own, or smaller when it is
/// larger than the screen (even numbers, as video processors want).
fn frame_size(w: u32, h: u32, side: u32) -> (u32, u32) {
    let longer = w.max(h);
    if side == 0 || longer <= side {
        return (w, h);
    }
    let fit =
        |v: u32| ((u64::from(v) * u64::from(side) / u64::from(longer)) as u32).next_multiple_of(2);
    (fit(w), fit(h))
}

impl Player {
    fn open(path: &Path, gpu: &Gpu, error: &Arc<AtomicU32>) -> windows::core::Result<Self> {
        let foundation = Foundation::open()?;
        // SAFETY: Media Foundation set up on this (the UI, COM) thread; the
        // device manager and engine are kept in the returned value.
        unsafe {
            // The media engine decodes on its own threads with our device.
            if let Ok(multithread) = gpu.ctx.cast::<ID3D11Multithread>() {
                let _ = multithread.SetMultithreadProtected(true);
            }
            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(windows::core::Error::empty)?;
            manager.ResetDevice(&gpu.d3d, token)?;
            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, 3)?;
            let attributes = attributes.ok_or_else(windows::core::Error::empty)?;
            let notify: IMFMediaEngineNotify = Notify(error.clone()).into();
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            let engine = factory.CreateInstance(MF_MEDIA_ENGINE_FORCEMUTE.0 as u32, &attributes)?;
            engine.SetMuted(true)?;
            engine.SetLoop(true)?;
            engine.SetAutoPlay(true)?;
            engine.SetSource(&BSTR::from(path.to_string_lossy().as_ref()))?;
            Ok(Self {
                engine,
                _manager: manager,
                _foundation: foundation,
            })
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: Stops our own engine before it is released.
        unsafe {
            let _ = self.engine.Shutdown();
        }
    }
}

impl Video {
    fn open(path: &Path, side: u32, gpu: &Gpu) -> windows::core::Result<Self> {
        let error = Arc::new(AtomicU32::new(0));
        let player = Player::open(path, gpu, &error)?;
        Ok(Self {
            path: path.to_path_buf(),
            player: Some(player),
            resume: None,
            paused_at: None,
            texture: None,
            bitmap: None,
            last: -1,
            paused: false,
            side,
            error,
            waiting: Some(Instant::now()),
        })
    }

    fn sleep(&mut self, now: Instant) -> bool {
        let long = self
            .paused_at
            .is_some_and(|since| now.saturating_duration_since(since) >= SLEEP_AFTER);
        if !self.paused || !long {
            return false;
        }
        let Some(player) = self.player.take() else {
            return false;
        };
        // Closed before it got where it was going: it still goes there.
        if self.resume.is_none() {
            // SAFETY: Plain call on our engine.
            let at = unsafe { player.engine.GetCurrentTime() };
            self.resume = Some(at).filter(|at| at.is_finite() && *at > 0.0);
        }
        self.last = -1;
        true
    }

    fn set_paused(&mut self, paused: bool) {
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        self.paused_at = paused.then(Instant::now);
        // Time covered does not count as time without a picture.
        self.waiting = (!paused && self.bitmap.is_none()).then(Instant::now);
        // Asleep, it opens again with the first frame asked for.
        let Some(player) = &self.player else {
            return;
        };
        // SAFETY: Plain calls on our engine.
        unsafe {
            let _ = if paused {
                player.engine.Pause()
            } else {
                player.engine.Play()
            };
        }
    }

    fn failed(&self) -> bool {
        self.error.load(Ordering::Relaxed) != 0
            || self
                .waiting
                .is_some_and(|since| since.elapsed() > NO_PICTURE)
    }

    fn advance(&mut self, gpu: &Gpu) -> bool {
        if self.paused {
            return false;
        }
        if self.player.is_none() {
            match Player::open(&self.path, gpu, &self.error) {
                Ok(player) => self.player = Some(player),
                Err(error) => {
                    norbanner_shell::log::line(&format!(
                        "live wallpaper: could not go on with {}: {error}",
                        self.path.display()
                    ));
                    self.error
                        .store((error.code().0 as u32).max(1), Ordering::Relaxed);
                    return false;
                }
            }
        }
        let Some(Player { engine, .. }) = &self.player else {
            return false;
        };
        // SAFETY: Plain calls on our engine.
        unsafe {
            if let Some(at) = self.resume {
                // Until it is where it was, the last frame stays.
                if i32::from(engine.GetReadyState()) >= MF_MEDIA_ENGINE_READY_HAVE_METADATA.0 {
                    let _ = engine.SetCurrentTime(at);
                    self.resume = None;
                }
                return false;
            }
            if engine.IsSeeking().as_bool() {
                return false;
            }
        }
        // SAFETY: The engine, device and textures are ours; the frame is
        // copied into a texture of exactly the size asked for.
        unsafe {
            // S_FALSE (no newer frame) is not an error, so the plain call
            // would read as a frame.
            let mut time = 0;
            let ticked = (Interface::vtable(engine).OnVideoStreamTick)(
                Interface::as_raw(engine),
                &raw mut time,
            );
            if ticked != S_OK || (time == self.last && self.bitmap.is_some()) {
                return false;
            }
            let (mut w, mut h) = (0, 0);
            if engine
                .GetNativeVideoSize(Some(&mut w), Some(&mut h))
                .is_err()
                || w == 0
                || h == 0
            {
                return false;
            }
            let (w, h) = frame_size(w, h, self.side);
            if self
                .texture
                .as_ref()
                .is_none_or(|(_, _, tw, th)| (*tw, *th) != (w, h))
            {
                self.bitmap = None;
                self.texture = None;
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let mut texture = None;
                if gpu
                    .d3d
                    .CreateTexture2D(&desc, None, Some(&mut texture))
                    .is_err()
                {
                    return false;
                }
                let Some(texture) = texture else {
                    return false;
                };
                let Ok(surface) = texture.cast::<IDXGISurface>() else {
                    return false;
                };
                // A video is opaque, whatever its frames leave in the alpha.
                let props = bitmap_properties(D2D1_ALPHA_MODE_IGNORE);
                let Ok(bitmap) = gpu.dc.CreateBitmapFromDxgiSurface(&surface, Some(&props)) else {
                    return false;
                };
                self.texture = Some((texture, bitmap, w, h));
            }
            if let Some((texture, bitmap, w, h)) = &self.texture {
                let target = RECT {
                    left: 0,
                    top: 0,
                    right: *w as i32,
                    bottom: *h as i32,
                };
                if engine
                    .TransferVideoFrame(texture, None, &target, None)
                    .is_ok()
                {
                    self.last = time;
                    self.waiting = None;
                    self.bitmap = Some(bitmap.clone());
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gif_frame_without_a_delay_shows_as_browsers_do() {
        assert_eq!(gif_delay(0), Duration::from_millis(100));
        assert_eq!(gif_delay(4), Duration::from_millis(40));
    }

    #[test]
    fn video_frames_are_never_larger_than_the_screen() {
        assert_eq!(frame_size(1920, 1080, 1920), (1920, 1080));
        assert_eq!(frame_size(3840, 2160, 1920), (1920, 1080));
        assert_eq!(frame_size(1080, 1920, 960), (540, 960));
        assert_eq!(frame_size(640, 360, 0), (640, 360));
    }

    /// Two frames of 2×2: red, then blue.
    #[test]
    fn a_gif_loops_until_told_to_stop() -> std::io::Result<()> {
        // SAFETY: COM for this test thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut gif = b"GIF89a\x02\0\x02\0\x80\0\0\xff\0\0\0\0\xff".to_vec();
        for pixels in [[0x84u8, 0x51], [0x8c, 0x53]] {
            gif.extend(b"!\xf9\x04\x04\x05\0\0\0,\0\0\0\0\x02\0\x02\0\0\x02\x02");
            gif.extend(pixels);
            gif.push(0);
        }
        gif.push(b';');
        let path = std::env::temp_dir().join(format!("norbanner-{}.gif", std::process::id()));
        std::fs::write(&path, &gif)?;
        let mut seen = Vec::new();
        let read = play_gif(&path, 40_000_000, |_, (image, delay)| {
            seen.push((image.bgra[0], image.bgra[2], delay.as_millis()));
            seen.len() < 5
        });
        std::fs::remove_file(&path)?;
        assert!(read.is_some());
        let (red, blue) = ((0, 255, 50), (255, 0, 50));
        assert_eq!(seen, [red, blue, red, blue, red]);
        Ok(())
    }

    #[test]
    fn a_gif_logo_keeps_one_loop_of_small_frames() -> std::io::Result<()> {
        // SAFETY: COM for this test thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut gif = b"GIF89a\x02\0\x02\0\x80\0\0\xff\0\0\0\0\xff".to_vec();
        for pixels in [[0x84u8, 0x51], [0x8c, 0x53]] {
            gif.extend(b"!\xf9\x04\x04\x05\0\0\0,\0\0\0\0\x02\0\x02\0\0\x02\x02");
            gif.extend(pixels);
            gif.push(0);
        }
        gif.push(b';');
        let path = std::env::temp_dir().join(format!("norbanner-logo-{}.gif", std::process::id()));
        std::fs::write(&path, &gif)?;
        let frames = logo_frames(&path, 1).unwrap_or_default();
        std::fs::remove_file(&path)?;
        let sizes: Vec<_> = frames
            .iter()
            .map(|(image, delay)| (image.width, image.height, delay.as_millis()))
            .collect();
        assert_eq!(sizes, [(1, 1, 50), (1, 1, 50)]);
        let (red, blue) = (&frames[0].0.bgra, &frames[1].0.bgra);
        assert!(red[2] >= 250 && red[0] <= 5, "{red:?}");
        assert!(blue[0] >= 250 && blue[2] <= 5, "{blue:?}");
        Ok(())
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    /// `NORBANNER_LIVE=<file.gif|file.mp4> cargo test -- --ignored live_plays`
    #[test]
    #[ignore = "needs a GIF or a video, and a GPU"]
    fn live_plays() {
        let Ok(path) = std::env::var("NORBANNER_LIVE") else {
            return;
        };
        // SAFETY: COM for this test thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let Ok(gpu) = Gpu::new() else {
            panic!("no GPU");
        };
        let Some(mut live) = Live::open(&path, 1920, &gpu) else {
            panic!("could not open it");
        };
        let start = Instant::now();
        let mut frames = 0;
        let mut first = None;
        while start.elapsed() < Duration::from_secs(3) {
            if live.advance(&gpu, Instant::now()) {
                frames += 1;
                first.get_or_insert_with(|| start.elapsed());
            }
            assert!(!live.failed(), "it cannot be played");
            thread::sleep(Duration::from_millis(8));
        }
        println!("first frame after {first:?}");
        println!("{frames} frames in 3 s");
        assert!(frames > 10);
        // Covered for long, its player closes; shown again, it goes on from
        // where it was, with its last frame meanwhile.
        if let Live::Video(video) = &live
            && let Some(player) = &video.player
        {
            // SAFETY: Plain call on our engine.
            let left_at = unsafe { player.engine.GetCurrentTime() };
            live.set_paused(true);
            assert!(!live.sleep(Instant::now()), "covered only a moment");
            assert!(live.sleep(Instant::now() + SLEEP_AFTER));
            assert!(live.idle() && live.shown() && !live.moving());
            live.set_paused(false);
            let start = Instant::now();
            while !live.advance(&gpu, Instant::now()) {
                assert!(live.shown() && !live.failed());
                assert!(start.elapsed() < Duration::from_secs(5), "it did not go on");
                thread::sleep(Duration::from_millis(8));
            }
            println!("goes on after {:?}", start.elapsed());
            if let Live::Video(Video {
                player: Some(player),
                ..
            }) = &live
            {
                // SAFETY: Plain call on our engine.
                let at = unsafe { player.engine.GetCurrentTime() };
                println!("left at {left_at:.2} s, goes on at {at:.2} s");
                assert!((at - left_at).abs() < 1.5);
            }
        }
        // Opened and closed at once, again and again: nothing is left over.
        for _ in 0..5 {
            drop(Live::open(&path, 1920, &gpu));
        }
    }
}
