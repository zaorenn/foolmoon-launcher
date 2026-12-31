//! Filming a part of the screen. The picture never leaves the graphics card: Windows hands over the
//! screen as a texture, the part that is wanted is copied out of it and goes straight to the card's
//! own encoder. A screen on which nothing moves costs next to nothing, as only what changed is
//! written. The result is an ordinary MP4 (H.264 and AAC) that opens everywhere.

use super::replay::{self, Bit, Ring, Shape};
use super::sound::{samples, time, to_pcm, Clock, Ear};
use super::t;
use std::mem::ManuallyDrop;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{factory, Interface, Result, HSTRING};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

/// What the strip on the screen and the thread that films tell each other.
#[derive(Default)]
pub struct Talk {
    pub stop: AtomicBool,
    /// It is not wanted after all.
    pub drop: AtomicBool,
    pub pause: AtomicBool,
    pub mic: AtomicBool,
    pub sound: AtomicBool,
    /// The film is written, or it failed.
    pub done: AtomicBool,
    long: AtomicI64,
    loud: AtomicU32,
}
impl Talk {
    pub fn long(&self) -> Duration {
        Duration::from_nanos(self.long.load(Relaxed).max(0) as u64 * 100)
    }
    /// How loud it is now, 0 to 1.
    pub fn loud(&self) -> f32 {
        self.loud.load(Relaxed) as f32 / 1000.
    }
    fn over(&self) -> bool {
        self.stop.load(Relaxed) || self.drop.load(Relaxed)
    }
}

/// The PC's clock in steps of 100 ns, as frames and sound are stamped with it.
pub(crate) fn now() -> i64 {
    let (mut c, mut f) = (0, 0);
    unsafe {
        let _ = QueryPerformanceCounter(&mut c);
        let _ = QueryPerformanceFrequency(&mut f);
    }
    (c as i128 * 10_000_000 / f.max(1) as i128) as i64
}

/// The part that is filmed: on one screen, even in both directions, and large enough for every
/// graphics card's encoder.
pub fn part(at: RECT, screen: RECT) -> RECT {
    const LEAST: (i32, i32) = (192, 128);
    let line = |a: i32, b: i32, lo: i32, hi: i32, least: i32| {
        let (a, b) = (a.max(lo), b.min(hi));
        let n = (b - a).max(least).min(hi - lo) & !1;
        let a = (a - (n - (b - a)).max(0) / 2).clamp(lo, hi - n);
        (a, a + n)
    };
    let (l, r) = line(at.left, at.right, screen.left, screen.right, LEAST.0);
    let (t, b) = line(at.top, at.bottom, screen.top, screen.bottom, LEAST.1);
    RECT { left: l, top: t, right: r, bottom: b }
}
/// Smooth where that is cheap, thrifty on very large pictures.
fn rate(w: u32, h: u32) -> u32 {
    if w * h <= 2_300_000 { 60 } else { 30 }
}
fn bits(w: u32, h: u32, fps: u32) -> u32 {
    // twice the frames are not twice the news
    let per = if fps > 30 { 0.065 } else { 0.1 };
    ((w * h) as f64 * fps as f64 * per).clamp(1_500_000., 45_000_000.) as u32
}

/// The screen as the graphics card has it.
struct Eye {
    ctx: ID3D11DeviceContext,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    cut: D3D11_BOX,
    /// The part as it looked last.
    last: ID3D11Texture2D,
}
impl Eye {
    fn open(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, mon: HMONITOR, p: RECT) -> Result<Eye> {
        unsafe {
            let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(mon)?;
            let rt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
            let size = item.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            let _ = session.SetIsCursorCaptureEnabled(true);
            // Windows 11 leaves its yellow frame out when it is asked to; 10 keeps it
            let _ = session.SetIsBorderRequired(false);
            let (w, h) = ((p.right - p.left) as u32, (p.bottom - p.top) as u32);
            let mut last = None;
            let d = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            dev.CreateTexture2D(&d, None, Some(&mut last))?;
            session.StartCapture()?;
            let cut = D3D11_BOX { left: p.left as u32, top: p.top as u32, front: 0, right: p.right as u32, bottom: p.bottom as u32, back: 1 };
            Ok(Eye { ctx: ctx.clone(), pool, session, size, cut, last: last.ok_or(windows::core::Error::empty())? })
        }
    }
    /// The newest picture since the last call and when it was on the screen. `Err`: the screen has
    /// another size now.
    fn look(&self) -> Result<Option<i64>> {
        let mut new = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            new = Some(f);
        }
        let Some(f) = new else { return Ok(None) };
        if f.ContentSize()? != self.size {
            return Err(windows::core::Error::empty());
        }
        unsafe {
            let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            self.ctx.CopySubresourceRegion(&self.last, 0, 0, 0, 0, &tex, 0, Some(&self.cut));
        }
        Ok(Some(f.SystemRelativeTime()?.Duration))
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// Turns the picture into the colours video is written in, on the graphics card, and makes a very
/// wide one smaller. Windows' own converter would take the ones of old television sets.
struct Dye {
    dev: ID3D11VideoDevice,
    ctx: ID3D11VideoContext1,
    kinds: ID3D11VideoProcessorEnumerator,
    with: ID3D11VideoProcessor,
    from: ID3D11VideoProcessorInputView,
}
impl Dye {
    fn new(dev: &ID3D11Device, eye: &Eye, from: (u32, u32), to: (u32, u32), fps: u32) -> Result<Dye> {
        unsafe {
            let dev: ID3D11VideoDevice = dev.cast()?;
            let ctx: ID3D11VideoContext1 = eye.ctx.cast()?;
            let r = DXGI_RATIONAL { Numerator: fps, Denominator: 1 };
            let kinds = dev.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: r,
                InputWidth: from.0,
                InputHeight: from.1,
                OutputFrameRate: r,
                OutputWidth: to.0,
                OutputHeight: to.1,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
            })?;
            let with = dev.CreateVideoProcessor(&kinds, 0)?;
            ctx.VideoProcessorSetStreamColorSpace1(&with, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
            ctx.VideoProcessorSetOutputColorSpace1(&with, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
            // the driver must not make it "nicer"
            ctx.VideoProcessorSetStreamAutoProcessingMode(&with, 0, false);
            let mut v = None;
            let d = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            dev.CreateVideoProcessorInputView(&eye.last, &kinds, &d, Some(&mut v))?;
            Ok(Dye { dev, ctx, kinds, with, from: v.ok_or(windows::core::Error::empty())? })
        }
    }
    fn onto(&self, tex: &ID3D11Texture2D) -> Result<()> {
        unsafe {
            let mut v = None;
            let d = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
            self.dev.CreateVideoProcessorOutputView(tex, &self.kinds, &d, Some(&mut v))?;
            let mut s = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(Some(self.from.clone())), ..Default::default() }];
            let r = self.ctx.VideoProcessorBlt(&self.with, &v.ok_or(windows::core::Error::empty())?, 0, &s);
            ManuallyDrop::drop(&mut s[0].pInputSurface);
            r
        }
    }
}

/// H.264 goes up to 4096 across; what is wider is made smaller.
fn fitting(w: u32, h: u32) -> (u32, u32) {
    let k = (4096. / w as f64).min(2304. / h as f64).min(1.);
    ((w as f64 * k) as u32 & !1, (h as f64 * k) as u32 & !1)
}

fn pair(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}

/// Where a film goes: into a file, or round and round in the ring of the last minutes.
#[derive(Clone, Copy)]
pub enum To<'a> {
    File(&'a Path),
    Ring(&'a Arc<Ring>),
}
impl To<'_> {
    fn dir(&self) -> &Path {
        match self {
            To::File(p) => p,
            To::Ring(r) => r.dir(),
        }
    }
}
/// The shape of an H.264 picture as Windows wants it described.
fn picture_type(kind: &windows::core::GUID, w: u32, h: u32, fps: u32) -> Result<IMFMediaType> {
    unsafe {
        let m = MFCreateMediaType()?;
        m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        m.SetGUID(&MF_MT_SUBTYPE, kind)?;
        m.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        m.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
        m.SetUINT64(&MF_MT_FRAME_RATE, pair(fps, 1))?;
        m.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
        // said in the file, so every player shows the same colours
        m.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        m.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        m.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        m.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        Ok(m)
    }
}
fn h264(w: u32, h: u32, fps: u32) -> Result<IMFMediaType> {
    let m = picture_type(&MFVideoFormat_H264, w, h, fps)?;
    unsafe {
        m.SetUINT32(&MF_MT_AVG_BITRATE, bits(w, h, fps))?;
        m.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
    }
    Ok(m)
}
fn sound_type(kind: &windows::core::GUID, per_second: u32, block: u32) -> Result<IMFMediaType> {
    unsafe {
        let m = MFCreateMediaType()?;
        m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        m.SetGUID(&MF_MT_SUBTYPE, kind)?;
        m.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, super::sound::RATE as u32)?;
        m.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        m.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        m.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, per_second)?;
        m.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, block)?;
        Ok(m)
    }
}
/// The sound of a film as it is written (AAC) and as it is given (16-bit stereo).
fn add_sound(to: &IMFSinkWriter) -> Result<u32> {
    unsafe {
        let n = to.AddStream(&sound_type(&MFAudioFormat_AAC, 24_000, 1)?)?;
        to.SetInputMediaType(n, &sound_type(&MFAudioFormat_PCM, super::sound::RATE as u32 * 4, 4)?, None)?;
        Ok(n)
    }
}
fn sample(data: &[u8], at: i64, long: i64) -> Result<IMFSample> {
    unsafe {
        let b = MFCreateMemoryBuffer(data.len() as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        b.Unlock()?;
        b.SetCurrentLength(data.len() as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(at)?;
        s.SetSampleDuration(long)?;
        Ok(s)
    }
}

/// Puts pictures that are encoded already, and the sound with them, into an MP4. `from` hands them over one after another and says
/// their shape at the end. How long the film became, in 100 ns.
pub fn join(path: &Path, shape: Shape, from: impl FnOnce(&mut dyn FnMut(Bit) -> std::result::Result<(), String>) -> std::result::Result<(), String>) -> std::result::Result<i64, String> {
    let no = |e: windows::core::Error| {
        crate::logs::write("film", &format!("joining: {e} ({:08x})", e.code().0));
        t("Son dakikalar dosyaya yazılamadı.", "The last minutes could not be written to a file.")
    };
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(no)?;
    struct Down;
    impl Drop for Down {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
            }
        }
    }
    let _down = Down;
    let mut out: Option<(IMFSinkWriter, u32, u32)> = None;
    let mut long = 0;
    from(&mut |b| {
        if out.is_none() {
            // the first picture brings what a player has to know
            let Bit::Picture { data, key: true, .. } = &b else { return Ok(()) };
            let open = || -> Result<(IMFSinkWriter, u32, u32)> {
                unsafe {
                    let mut a = None;
                    MFCreateAttributes(&mut a, 1)?;
                    let a: IMFAttributes = a.ok_or(windows::core::Error::empty())?;
                    a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
                    let to = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &a)?;
                    let kind = h264(shape.w, shape.h, shape.fps)?;
                    kind.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &replay::opening(data))?;
                    let picture = to.AddStream(&kind)?;
                    // (the same on both sides: nothing is encoded again)
                    to.SetInputMediaType(picture, &kind, None)?;
                    let sound = add_sound(&to)?;
                    to.BeginWriting()?;
                    Ok((to, picture, sound))
                }
            };
            out = Some(open().map_err(no)?);
        }
        let Some((to, picture, sound)) = &out else { return Ok(()) };
        match b {
            Bit::Picture { at, long: l, key, data } => {
                let s = sample(&data, at, l).map_err(no)?;
                if key {
                    unsafe { s.SetUINT32(&MFSampleExtension_CleanPoint, 1) }.map_err(no)?;
                }
                long = long.max(at + l);
                unsafe { to.WriteSample(*picture, &s) }.map_err(no)
            }
            Bit::Sound { at, pcm } => {
                let s = sample(&pcm, time(at), time(pcm.len() as i64 / 4)).map_err(no)?;
                unsafe { to.WriteSample(*sound, &s) }.map_err(no)
            }
        }
    })?;
    let (to, ..) = out.ok_or_else(|| t("Henüz tutulan bir görüntü yok.", "Nothing is held yet."))?;
    unsafe { to.Finalize() }.map_err(no)?;
    Ok(long)
}

/// The film that is being written.
struct Reel {
    to: IMFSinkWriter,
    picture: u32,
    sound: u32,
    room: IMFVideoSampleAllocatorEx,
    size: (u32, u32),
    fps: u32,
    /// Where the sound goes when the film is held in the ring, and the encoder that is asked there for a picture to begin with.
    ring: Option<(Arc<Ring>, Option<ICodecAPI>, IMFMediaSink)>,
}
impl Drop for Reel {
    fn drop(&mut self) {
        // what takes the pictures for the ring holds on to it until it is told to let go
        if let Some((_, _, sink)) = &self.ring {
            let _ = unsafe { sink.Shutdown() };
        }
    }
}
impl Reel {
    fn new(into: To, dev: &ID3D11Device, w: u32, h: u32, fps: u32, hard: bool) -> Result<Reel> {
        unsafe {
            let (mut token, mut cards) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut cards)?;
            let cards: IMFDXGIDeviceManager = cards.ok_or(windows::core::Error::empty())?;
            cards.ResetDevice(dev, token)?;
            let mut a = None;
            MFCreateAttributes(&mut a, 4)?;
            let a: IMFAttributes = a.ok_or(windows::core::Error::empty())?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, hard as u32)?;
            a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &cards)?;
            let (out, raw) = (h264(w, h, fps)?, picture_type(&MFVideoFormat_NV12, w, h, fps)?);
            let (to, picture, sound, ring) = match into {
                To::File(path) => {
                    let to = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &a)?;
                    let picture = to.AddStream(&out)?;
                    to.SetInputMediaType(picture, &raw, None)?;
                    let sound = add_sound(&to)?;
                    (to, picture, sound, None)
                }
                To::Ring(ring) => {
                    // every two seconds a picture that stands by itself
                    out.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, fps * 2)?;
                    let sink = MFCreateSampleGrabberSinkActivate(&out, &replay::catch(ring))?;
                    sink.SetUINT32(&MF_SAMPLEGRABBERSINK_IGNORE_CLOCK, 1)?;
                    let sink: IMFMediaSink = sink.ActivateObject()?;
                    let to = MFCreateSinkWriterFromMediaSink(&sink, &a)?;
                    to.SetInputMediaType(0, &raw, None)?;
                    let mut asked: *mut core::ffi::c_void = std::ptr::null_mut();
                    let asked = to.GetServiceForStream(0, &windows::core::GUID::zeroed(), &ICodecAPI::IID, &mut asked).ok().map(|_| ICodecAPI::from_raw(asked));
                    ring.begin(Shape { w, h, fps });
                    (to, 0, 0, Some((ring.clone(), asked, sink)))
                }
            };

            let mut room: *mut core::ffi::c_void = std::ptr::null_mut();
            MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut room)?;
            let room = IMFVideoSampleAllocatorEx::from_raw(room);
            room.SetDirectXManager(&cards)?;
            let mut b = None;
            MFCreateAttributes(&mut b, 2)?;
            let b: IMFAttributes = b.ok_or(windows::core::Error::empty())?;
            b.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
            b.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
            room.InitializeSampleAllocatorEx(2, 12, &b, &raw)?;
            to.BeginWriting()?;
            Ok(Reel { to, picture, sound, room, size: (w, h), fps, ring })
        }
    }
    /// The next picture is to stand by itself. On a still screen few are written, and one in so many would come once a minute.
    fn anew(&self) {
        if let Some((_, Some(c), _)) = &self.ring {
            unsafe {
                let _ = c.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &windows::Win32::System::Variant::VARIANT::from(1u32));
            }
        }
    }
    /// `false`: the encoder is still busy with the ones before.
    fn picture(&self, dye: &Dye, at: i64, long: i64) -> Result<bool> {
        unsafe {
            let s = match self.room.AllocateSample() {
                Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(false),
                s => s?,
            };
            let b = s.GetBufferByIndex(0)?;
            let mut tex: Option<ID3D11Texture2D> = None;
            b.cast::<IMFDXGIBuffer>()?.GetResource(&ID3D11Texture2D::IID, &mut tex as *mut _ as *mut _)?;
            dye.onto(&tex.ok_or(windows::core::Error::empty())?)?;
            b.SetCurrentLength(self.size.0 * self.size.1 * 3 / 2)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(long)?;
            self.to.WriteSample(self.picture, &s)?;
            Ok(true)
        }
    }
    /// 16-bit stereo from sample `at` on.
    fn sound(&self, at: i64, pcm: &[u8]) -> Result<()> {
        if let Some((ring, ..)) = &self.ring {
            ring.sound(at, pcm);
            return Ok(());
        }
        unsafe { self.to.WriteSample(self.sound, &sample(pcm, time(at), time(pcm.len() as i64 / 4))?) }
    }
}

/// What the PC plays and the microphone, mixed, up to a point in the film.
#[derive(Default)]
struct Ears {
    pc: Option<Ear>,
    mic: Option<Ear>,
    done: i64,
    tried: Option<Instant>,
}
impl Ears {
    fn listen(&mut self, talk: &Talk, clock: &Clock) {
        // now and then: a source that went away, or that was changed, is taken up again
        let again = self.tried.is_none_or(|t| t.elapsed() > Duration::from_secs(1));
        if again {
            self.tried = Some(Instant::now());
            if self.pc.as_ref().is_none_or(|e| e.moved(true)) {
                self.pc = Ear::open(true).ok();
            }
            if self.mic.as_ref().is_some_and(|e| e.moved(false)) {
                self.mic = None;
            }
        }
        // the microphone is open only while it is on: Windows shows when it is
        match (talk.mic.load(Relaxed), &self.mic) {
            (false, Some(_)) => self.mic = None,
            (true, None) => match Ear::open(false) {
                Ok(e) => self.mic = Some(e),
                Err(e) => {
                    crate::logs::write("film", &format!("microphone: {e}"));
                    talk.mic.store(false, Relaxed);
                }
            },
            _ => {}
        }
        for e in [&mut self.pc, &mut self.mic] {
            if e.as_mut().is_some_and(|e| e.listen(clock).is_err()) {
                *e = None;
            }
        }
    }
    fn write(&mut self, reel: &Reel, talk: &Talk, to: i64) -> Result<()> {
        // a fifth of a second at a time, however much there is
        while self.done < to {
            let mut mix = vec![[0f32; 2]; (to - self.done).min(9600) as usize];
            if let Some(e) = &mut self.pc {
                if talk.sound.load(Relaxed) {
                    e.track.mix(self.done, &mut mix);
                } else {
                    e.track.mix(self.done, &mut vec![[0f32; 2]; mix.len()]);
                }
            }
            if let Some(e) = &mut self.mic {
                e.track.mix(self.done, &mut mix);
            }
            let (pcm, top) = to_pcm(&mix);
            talk.loud.store((top * 1000.) as u32, Relaxed);
            reel.sound(self.done, &pcm)?;
            self.done += mix.len() as i64;
        }
        Ok(())
    }
}

/// The main screen, whole.
pub fn film_main(to: To, talk: &Talk) -> std::result::Result<(), String> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    let mon = unsafe { MonitorFromPoint(Default::default(), MONITOR_DEFAULTTOPRIMARY) };
    let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(mon, &mut i) };
    let (w, h) = (i.rcMonitor.right - i.rcMonitor.left, i.rcMonitor.bottom - i.rcMonitor.top);
    film_to(mon, part(RECT { left: 0, top: 0, right: w, bottom: h }, RECT { left: 0, top: 0, right: w, bottom: h }), to, talk)
}

/// Films until it is told to stop. `at` is on the screen `mon` itself, from its corner.
pub fn film(mon: HMONITOR, at: RECT, path: &Path, talk: &Talk) -> std::result::Result<(), String> {
    let r = film_to(mon, at, To::File(path), talk);
    if talk.drop.load(Relaxed) || r.is_err() {
        let _ = std::fs::remove_file(path);
    }
    r
}
fn film_to(mon: HMONITOR, at: RECT, to: To, talk: &Talk) -> std::result::Result<(), String> {
    let _com = crate::com::Com::mta();
    // the film needs room beside what Windows itself needs
    if crate::engine::free_bytes(to.dir()) < 300 << 20 {
        return Err(t("Diskte kayıt için yer yok (en az 300 MB gerekir).", "There is no room on the disk for a recording (300 MB at least)."));
    }
    let no = |e: windows::core::Error| {
        crate::logs::write("film", &format!("{e} ({:08x})", e.code().0));
        t("Kayıt yapılamadı: ekran kartının video kodlayıcısı kullanılamıyor.", "It couldn't be recorded: the graphics card's video encoder isn't available.")
    };
    if !GraphicsCaptureSession::IsSupported().unwrap_or(false) {
        return Err(t("Bu Windows sürümü ekran kaydını desteklemiyor.", "This version of Windows can't record the screen."));
    }
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(no)?;
    let r = go(mon, at, to, talk).map_err(no);
    unsafe {
        let _ = MFShutdown();
    }
    r
}

fn go(mon: HMONITOR, at: RECT, to: To, talk: &Talk) -> Result<()> {
    let seen = ((at.right - at.left) as u32, (at.bottom - at.top) as u32);
    let (w, h) = fitting(seen.0, seen.1);
    let fps = rate(w, h);
    let step = 10_000_000 / fps as i64;
    let (mut dev, mut ctx) = (None, None);
    unsafe {
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
    }
    let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.ok_or(windows::core::Error::empty())?, ctx.ok_or(windows::core::Error::empty())?);
    // the encoder works on it from threads of its own
    unsafe {
        let _ = dev.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    }
    let reel = Reel::new(to, &dev, w, h, fps, true).or_else(|e| {
        crate::logs::write("film", &format!("the card's encoder: {e}; trying Windows' own"));
        Reel::new(to, &dev, w, h, fps, false)
    })?;
    let eye = Eye::open(&dev, &ctx, mon, at)?;
    let dye = Dye::new(&dev, &eye, seen, (w, h), fps)?;
    let mut clock = Clock::new(now());
    let mut ears = Ears::default();
    // when the last picture was written, and one that still has to be
    let (mut wrote, mut fresh) = (None::<i64>, None::<i64>);
    let mut due = Instant::now();
    let mut lost = 0;
    // something went wrong on the way: what was filmed until then is closed properly and kept
    let mut broke = None;
    let mut looked = Instant::now();
    while !talk.over() {
        if looked.elapsed() > Duration::from_secs(2) {
            looked = Instant::now();
            reel.anew();
            if reel.ring.as_ref().is_some_and(|r| r.0.failed()) {
                break;
            }
            if crate::engine::free_bytes(to.dir()) < 150 << 20 {
                crate::logs::write("film", "the disk is nearly full: the film ends here");
                break;
            }
        }
        let here = now();
        clock.pause(talk.pause.load(Relaxed), here);
        talk.long.store(clock.long(here), Relaxed);
        match eye.look() {
            Ok(Some(seen)) => fresh = clock.at(seen).or(fresh),
            Ok(None) => {}
            // the screen changed its size or went away: what there is is kept
            Err(_) => break,
        }
        ears.listen(talk, &clock);
        if let Some(t) = clock.at(here) {
            // a still picture is written again now and then, so that players and seeking keep going
            let to = match (wrote, fresh) {
                (None, Some(_)) => Some(0),
                (Some(w), Some(f)) => Some(f.max(w + step / 2)),
                (Some(w), None) if t - w > 5_000_000 => Some(t),
                _ => None,
            };
            if let Some(to) = to {
                match reel.picture(&dye, to, step) {
                    Ok(true) => (wrote, fresh) = (Some(to), None),
                    Ok(false) => lost += 1,
                    Err(e) => {
                        broke = Some(e);
                        break;
                    }
                }
            }
            // what is heard arrives a little later than what is seen
            if wrote.is_some() {
                if let Err(e) = ears.write(&reel, talk, samples(t - 2_000_000)) {
                    broke = Some(e);
                    break;
                }
            }
        }
        due += Duration::from_nanos(step as u64 * 100);
        let left = due.saturating_duration_since(Instant::now());
        if left.is_zero() {
            due = Instant::now();
        } else {
            std::thread::sleep(left);
        }
    }
    if talk.drop.load(Relaxed) {
        return Ok(());
    }
    let end = clock.long(now());
    if wrote.is_none() {
        return Err(broke.unwrap_or_else(|| windows::core::Error::new(MF_E_NOT_INITIALIZED, "no picture came")));
    }
    if let Some(e) = &broke {
        crate::logs::write("film", &format!("it ends early: {e}"));
    }
    ears.listen(talk, &clock);
    // the last picture stays until the end
    if broke.is_none() && wrote.is_some_and(|w| end - step > w + step / 2) {
        for _ in 0..50 {
            if !matches!(reel.picture(&dye, end - step, step), Ok(false)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    if broke.is_none() {
        let _ = ears.write(&reel, talk, samples(end));
    }
    drop((dye, eye));
    unsafe { reel.to.Finalize()? };
    if reel.ring.is_some() {
        return Ok(());
    }
    crate::logs::write("film", &format!("{w}x{h} at {} a second, {:.1} s, {lost} left out", reel.fps, end as f64 / 1e7));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_even_on_its_screen_and_large_enough() {
        let s = RECT { left: 1920, top: -200, right: 1920 + 2560, bottom: 1240 };
        let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
        let r = part(RECT { left: 2000, top: 0, right: 2801, bottom: 601 }, s);
        assert_eq!((r.left, r.top, size(r)), (2000, 0, (800, 600)));
        // over the edge: cut there
        let r = part(RECT { left: 1500, top: -500, right: 2321, bottom: 301 }, s);
        assert_eq!((r.left, r.top, size(r)), (1920, -200, (400, 500)));
        // a button in the corner: more of what is around it
        let r = part(RECT { left: 4460, top: 1230, right: 4480, bottom: 1240 }, s);
        assert_eq!((size(r), r.right, r.bottom), ((192, 128), 4480, 1240));
        assert_eq!(size(part(s, s)), (2560, 1440));
        assert_eq!((rate(1920, 1080), rate(2560, 1440)), (60, 30));
        assert_eq!((fitting(2560, 1440), fitting(5120, 1440), fitting(3840, 2400)), ((2560, 1440), (4096, 1152), (3686, 2304)));
        assert!(bits(1920, 1080, 60) > bits(1920, 1080, 30) && bits(200, 130, 60) == 1_500_000);
    }

    /// Films a window of its own, on which nothing of anyone else's is, and leaves the film:
    /// FOOLMOON_OUT=<folder> cargo test --release film_a_window -- --ignored --nocapture
    #[test]
    #[ignore]
    fn film_a_window() {
        use windows::core::w;
        use windows::Win32::Foundation::{COLORREF, POINT};
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let Ok(out) = std::env::var("FOOLMOON_OUT") else { return };
        let path = std::path::PathBuf::from(out).join("film.mp4");
        let talk = std::sync::Arc::new(Talk::default());
        talk.sound.store(true, Relaxed);
        let (t2, p2) = (talk.clone(), path.clone());
        unsafe {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), w!(""), WS_POPUP | WS_VISIBLE, 60, 60, 640, 360, None, None, None, None).unwrap();
            let mon = MonitorFromPoint(POINT { x: 100, y: 100 }, MONITOR_DEFAULTTOPRIMARY);
            let raw = mon.0 as isize;
            let paint = |i: i32| {
                let dc = GetDC(Some(h));
                for (n, c) in [0x0000FF, 0x00FF00, 0xFF0000, 0xFFFFFF].into_iter().enumerate() {
                    let b = CreateSolidBrush(COLORREF(c));
                    FillRect(dc, &RECT { left: n as i32 * 160, top: 0, right: n as i32 * 160 + 160, bottom: 300 }, b);
                    let _ = DeleteObject(b.into());
                }
                let (b, k) = (CreateSolidBrush(COLORREF(0x303030)), CreateSolidBrush(COLORREF(0x00FFFF)));
                FillRect(dc, &RECT { left: 0, top: 300, right: 640, bottom: 360 }, b);
                FillRect(dc, &RECT { left: i % 600, top: 310, right: i % 600 + 40, bottom: 350 }, k);
                let _ = (DeleteObject(b.into()), DeleteObject(k.into()));
                ReleaseDC(Some(h), dc);
            };
            paint(0);
            std::thread::sleep(Duration::from_millis(150));
            // the strip stands right in the middle of it, and must not be on the film
            let t3 = talk.clone();
            let strip = std::thread::spawn(move || {
                let s = super::super::card::Strip::new(t3, foolmoon_core::Choice::default().resolve(), 1.);
                super::super::card::live(Box::new(s), super::super::card::Place::At((200, 180)), 1., true, |_, _| false);
            });
            let it = std::thread::spawn(move || film(HMONITOR(raw as _), RECT { left: 60, top: 60, right: 700, bottom: 420 }, &p2, &t2));
            let t0 = Instant::now();
            let (mut i, mut loud) = (0, 0f32);
            while t0.elapsed() < Duration::from_secs(5) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                let s = t0.elapsed().as_secs_f32();
                loud = loud.max(talk.loud());
                // it moves, stands still for a while, is paused for a second, and moves again
                talk.pause.store((3. ..4.).contains(&s), Relaxed);
                if !(1.5..3.).contains(&s) {
                    i += 6;
                    paint(i);
                }
                std::thread::sleep(Duration::from_millis(16));
            }
            talk.stop.store(true, Relaxed);
            let _ = DestroyWindow(h);
            it.join().unwrap().unwrap();
            talk.done.store(true, Relaxed);
            strip.join().unwrap();
            println!("the loudest: {loud}");
        }
        println!("{} bytes, {:?}", std::fs::metadata(&path).unwrap().len(), talk.long());
    }

    /// A window of the test's own is held in the ring while something moves in it, stands still and moves again; twice the last part
    /// is saved while it goes on.
    #[test]
    #[ignore]
    fn the_last_seconds_of_a_window() {
        use windows::core::w;
        use windows::Win32::Foundation::{COLORREF, POINT};
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let Ok(out) = std::env::var("FOOLMOON_OUT").map(std::path::PathBuf::from) else { return };
        let ring = Arc::new(Ring::new(out.join("ring"), 15 * 10_000_000).unwrap());
        let talk = Arc::new(Talk::default());
        talk.sound.store(true, Relaxed);
        let (t2, r2) = (talk.clone(), ring.clone());
        unsafe {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), w!(""), WS_POPUP | WS_VISIBLE, 60, 60, 640, 360, None, None, None, None).unwrap();
            let raw = MonitorFromPoint(POINT { x: 100, y: 100 }, MONITOR_DEFAULTTOPRIMARY).0 as isize;
            // the bar at the bottom is as long as the test has run: one pixel each 50 ms
            let paint = |s: f32| {
                let dc = GetDC(Some(h));
                let (b, k) = (CreateSolidBrush(COLORREF(0x303030)), CreateSolidBrush(COLORREF(0x00FFFF)));
                let x = (s * 20.) as i32;
                FillRect(dc, &RECT { left: 0, top: 0, right: 640, bottom: 300 }, b);
                FillRect(dc, &RECT { left: x, top: 300, right: 640, bottom: 360 }, b);
                FillRect(dc, &RECT { left: 0, top: 300, right: x, bottom: 360 }, k);
                let _ = (DeleteObject(b.into()), DeleteObject(k.into()));
                ReleaseDC(Some(h), dc);
            };
            paint(0.);
            std::thread::sleep(Duration::from_millis(150));
            let it = std::thread::spawn(move || film_to(HMONITOR(raw as _), RECT { left: 60, top: 60, right: 700, bottom: 420 }, To::Ring(&r2), &t2));
            let t0 = Instant::now();
            let mut saves = vec![];
            while t0.elapsed() < Duration::from_secs(28) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                let s = t0.elapsed().as_secs_f32();
                if !(12. ..19.).contains(&s) {
                    paint(s);
                }
                if (saves.is_empty() && s > 11.) || (saves.len() == 1 && s > 27.) {
                    let (r, out) = (ring.clone(), out.clone());
                    let last = if saves.is_empty() { 5 } else { 12 };
                    saves.push((s, last, std::thread::spawn(move || (Instant::now(), super::super::replay::write(&r, Duration::from_secs(last), &out)).1)));
                }
                std::thread::sleep(Duration::from_millis(16));
            }
            for (s, last, r) in saves {
                println!("at {s:.1} the last {last}: {:?}", r.join().unwrap());
            }
            println!("held: {:?} in {} files", ring.long(), std::fs::read_dir(ring.dir()).unwrap().count());
            talk.stop.store(true, Relaxed);
            let _ = DestroyWindow(h);
            it.join().unwrap().unwrap();
        }
        // nobody holds on to it any more, and nothing of it is left
        assert_eq!(Arc::strong_count(&ring), 1);
        drop(ring);
        assert!(!out.join("ring").exists());
    }

    /// What the whole screen costs: five seconds of it, measured and thrown away unseen.
    #[test]
    #[ignore]
    fn film_the_screen() {
        use windows::Win32::Foundation::{FILETIME, POINT};
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let Ok(out) = std::env::var("FOOLMOON_OUT") else { return };
        let path = std::path::PathBuf::from(out).join("screen.mp4");
        let mon = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(mon, &mut i) };
        let (w, h) = (i.rcMonitor.right - i.rcMonitor.left, i.rcMonitor.bottom - i.rcMonitor.top);
        let cpu = || unsafe {
            let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
            let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
            (n(k) + n(u)) as f64 / 1e7
        };
        let talk = std::sync::Arc::new(Talk::default());
        talk.sound.store(true, Relaxed);
        let t2 = talk.clone();
        let stop = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(5400));
            t2.stop.store(true, Relaxed);
        });
        // FOOLMOON_RING: held in the ring instead
        let ring = std::env::var_os("FOOLMOON_RING").map(|_| Arc::new(Ring::new(path.with_extension("ring"), replay::MOST).unwrap()));
        let (c0, t0) = (cpu(), Instant::now());
        let r = match &ring {
            Some(r) => film_to(mon, RECT { left: 0, top: 0, right: w, bottom: h }, To::Ring(r), &talk),
            None => film(mon, RECT { left: 0, top: 0, right: w, bottom: h }, &path, &talk),
        };
        if let Some(r) = &ring {
            let kb: u64 = std::fs::read_dir(r.dir()).unwrap().flatten().map(|f| f.metadata().map_or(0, |m| m.len()) >> 10).sum();
            println!("the ring: {kb} KB, {:?}", r.long());
        }
        let (c, t) = (cpu() - c0, t0.elapsed().as_secs_f64());
        let _ = stop.join();
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        let _ = std::fs::remove_file(&path);
        println!("{w}x{h}: {r:?}, {:.1} s, {c:.2} s of one core ({:.1} % of it), {} KB, long {:?}", t, c / t * 100., size >> 10, talk.long());
    }
}
