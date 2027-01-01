//! A file as something else: a photo as JPG, pictures as one PDF, a film as a GIF or only its sound,
//! anything smaller. All of it with what Windows already has (its codecs, on the graphics card where
//! it can) and nothing to download. The original is never touched: the new file lies beside it.

mod gifs;
mod paper;

use image::{DynamicImage, ImageDecoder};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tauri::{AppHandle, Emitter};
use windows::core::HSTRING;
use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality};
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};

fn t(tr: &str, en: &str) -> String {
    crate::tools::t(tr, en)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Picture,
    Film,
    Sound,
    Pdf,
}
fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
/// A film cut into packets, each beginning with the same byte; most files called .ts are TypeScript.
fn packets(p: &Path) -> bool {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(p).is_ok_and(|f| f.take(600).read_to_end(&mut b).is_ok()) && [[0, 188, 376], [4, 196, 388]].iter().any(|at| at.iter().all(|i| b.get(*i) == Some(&0x47)))
}
pub fn kind(p: &Path) -> Option<Kind> {
    if ext(p) == "ts" && !packets(p) {
        return None;
    }
    Some(match ext(p).as_str() {
        "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "tif" | "tiff" | "heic" | "heif" | "avif" => Kind::Picture,
        "mp4" | "mov" | "m4v" | "mkv" | "webm" | "avi" | "wmv" | "3gp" | "ts" | "mts" => Kind::Film,
        "mp3" | "m4a" | "aac" | "wav" | "flac" | "wma" | "ogg" | "opus" => Kind::Sound,
        "pdf" => Kind::Pdf,
        _ => return None,
    })
}

/// What these files can be made into, the likeliest first; nothing when they are not of one kind.
pub fn ways(paths: &[PathBuf]) -> Vec<&'static str> {
    let kinds: Vec<_> = paths.iter().map(|p| kind(p)).collect();
    let Some(Some(k)) = kinds.first().copied() else { return Vec::new() };
    if kinds.iter().any(|o| *o != Some(k)) {
        return Vec::new();
    }
    let all: &[&str] = match k {
        Kind::Picture => &["jpg", "png", "pdf", "small"],
        Kind::Film => &["small", "gif", "mp3", "mp4"],
        Kind::Sound => &["mp3", "m4a", "wav", "flac"],
        Kind::Pdf => &["jpg"],
    };
    let same = |w: &str| paths.iter().all(|p| ext(p) == w || (w == "jpg" && matches!(ext(p).as_str(), "jpeg" | "jfif")));
    all.iter().copied().filter(|w| !same(w)).collect()
}

/// `name.ext` next to the original, or in Downloads where nothing can be written there; never over
/// something that is already there.
fn beside(from: &Path, stem: &str, ext: &str) -> PathBuf {
    let dir = from.parent().filter(|d| can_write(d)).map_or_else(crate::tools::downloads, Path::to_path_buf);
    crate::tools::unique(dir.join(format!("{stem}.{ext}")))
}
fn can_write(dir: &Path) -> bool {
    let p = dir.join(format!(".fm-{}", std::process::id()));
    let ok = std::fs::write(&p, b"").is_ok();
    let _ = std::fs::remove_file(&p);
    ok
}
fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}
fn smaller() -> String {
    t("küçük", "small")
}

/* ---------- pictures ---------- */

/// A picture the right way up, whatever took it. What our own reader does not know (HEIC from a
/// phone) is read by Windows.
pub fn open(p: &Path) -> Result<DynamicImage, String> {
    let own = || -> Option<DynamicImage> {
        let mut d = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
        let turn = d.orientation().ok();
        let mut img = DynamicImage::from_decoder(d).ok()?;
        if let Some(t) = turn {
            img.apply_orientation(t);
        }
        Some(img)
    };
    own().or_else(|| by_windows(p).ok()).ok_or_else(|| t(&format!("Bu resim açılamadı: {}", stem(p)), &format!("That picture couldn't be opened: {}", stem(p))))
}
fn by_windows(p: &Path) -> windows::core::Result<DynamicImage> {
    use windows::Graphics::Imaging::*;
    use windows::Storage::FileAccessMode;
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.get()?;
    let d = BitmapDecoder::CreateAsync(&f.OpenAsync(FileAccessMode::Read)?.get()?)?.get()?;
    let data = d
        .GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight, &BitmapTransform::new()?, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::ColorManageToSRgb)?
        .get()?
        .DetachPixelData()?;
    let img = image::RgbaImage::from_raw(d.OrientedPixelWidth()?, d.OrientedPixelHeight()?, data.to_vec()).ok_or_else(windows::core::Error::empty)?;
    Ok(DynamicImage::ImageRgba8(img))
}
/// See-through parts become white paper rather than black.
fn on_paper(img: &DynamicImage) -> image::RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let a = img.to_rgba8();
    image::RgbImage::from_fn(a.width(), a.height(), |x, y| {
        let p = a.get_pixel(x, y).0;
        let on = |v: u8| ((v as u32 * p[3] as u32 + 255 * (255 - p[3] as u32) + 127) / 255) as u8;
        image::Rgb([on(p[0]), on(p[1]), on(p[2])])
    })
}
pub(super) fn jpg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&on_paper(img)).map_err(|e| e.to_string())?;
    Ok(out)
}
fn see_through(img: &DynamicImage) -> bool {
    img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 250)
}

fn picture(from: &Path, way: &str) -> Result<PathBuf, String> {
    let img = open(from)?;
    let write = |p: PathBuf, b: Vec<u8>| std::fs::write(&p, b).map(|_| p).map_err(|e| e.to_string());
    match way {
        "png" => {
            let p = beside(from, &stem(from), "png");
            img.save_with_format(&p, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            Ok(p)
        }
        "small" => {
            let side = img.width().max(img.height());
            let img = if side > 1920 { img.resize(1920, 1920, image::imageops::FilterType::Lanczos3) } else { img };
            let name = format!("{} ({})", stem(from), smaller());
            if see_through(&img) {
                let p = beside(from, &name, "png");
                img.save_with_format(&p, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                return Ok(p);
            }
            let b = jpg(&img, 78)?;
            // a picture that is small already is not made larger
            if std::fs::metadata(from).is_ok_and(|m| m.len() <= b.len() as u64) {
                return Err(t(&format!("{} zaten küçük.", stem(from)), &format!("{} is small already.", stem(from))));
            }
            write(beside(from, &name, "jpg"), b)
        }
        _ => write(beside(from, &stem(from), "jpg"), jpg(&img, 91)?),
    }
}

/* ---------- films and sound ---------- */

static STOP: AtomicBool = AtomicBool::new(false);

/// The size a film gets: never larger, even, in its own shape, whichever way it stands.
fn size(w: u32, h: u32, long: u32) -> (u32, u32) {
    let k = (long as f64 / w.max(h).max(1) as f64).min(1.);
    (((w as f64 * k).round() as u32).max(2) & !1, ((h as f64 * k).round() as u32).max(2) & !1)
}

fn media(from: &Path, way: &str, at: &mut dyn FnMut(f64)) -> Result<PathBuf, String> {
    let (name, e) = if way == "small" { (format!("{} ({})", stem(from), smaller()), "mp4") } else { (stem(from), way) };
    let to = beside(from, &name, e);
    let r = transcode(from, &to, way, at);
    if let Ok(Ok(())) = r {
        return Ok(to);
    }
    let _ = std::fs::remove_file(&to);
    if STOP.load(Relaxed) {
        return Err(t("Durduruldu.", "Stopped."));
    }
    // a kind Windows cannot open: ffmpeg can, when it is there
    if let Some(ff) = crate::tools::find_bin("ffmpeg") {
        return crate::tools::by_ffmpeg(&ff, from, &to, way).map(|_| to);
    }
    if let Err(e) = r {
        crate::logs::write("remake", &format!("{way}: {e}"));
    }
    Err(t(&format!("Windows bu dosyayı açamıyor: {}", stem(from)), &format!("Windows can't open this file: {}", stem(from))))
}
fn transcode(from: &Path, to: &Path, way: &str, at: &mut dyn FnMut(f64)) -> windows::core::Result<Result<(), ()>> {
    let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(from.as_os_str()))?.get()?;
    let profile = match way {
        "mp3" | "m4a" => {
            let p = if way == "mp3" { MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High)? } else { MediaEncodingProfile::CreateM4a(AudioEncodingQuality::High)? };
            // Windows takes what the source has, and gives a quiet one next to nothing
            let a = p.Audio()?;
            a.SetSampleRate(44_100)?;
            a.SetChannelCount(2)?;
            a.SetBitrate(if way == "mp3" { 256_000 } else { 192_000 })?;
            p
        }
        "wav" => MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)?,
        "flac" => MediaEncodingProfile::CreateFlac(AudioEncodingQuality::High)?,
        _ => {
            let p = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
            let was = MediaEncodingProfile::CreateFromFileAsync(&src)?.get()?;
            let (v, o) = (p.Video()?, was.Video()?);
            let (w, h) = size(o.Width()?, o.Height()?, if way == "small" { 1280 } else { 4096 });
            v.SetWidth(w)?;
            v.SetHeight(h)?;
            let (n, d) = (o.FrameRate()?.Numerator()?, o.FrameRate()?.Denominator()?.max(1));
            let fps = (n as f64 / d as f64).clamp(1., 60.);
            if n > 0 {
                v.FrameRate()?.SetNumerator((fps * 1000.) as u32)?;
                v.FrameRate()?.SetDenominator(1000)?;
            }
            let per = if way == "small" { 0.07 } else { 0.11 };
            let bits = ((w * h) as f64 * if n > 0 { fps.min(40.) } else { 30. } * per).clamp(400_000., 40_000_000.) as u32;
            // what was squeezed harder already does not grow
            v.SetBitrate(if way == "small" && o.Bitrate()? > 0 { bits.min(o.Bitrate()?) } else { bits })?;
            p
        }
    };
    let dir = to.parent().unwrap_or(Path::new("."));
    let name = to.file_name().unwrap_or_default();
    let dst = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.as_os_str()))?.get()?.CreateFileAsync(&HSTRING::from(name), CreationCollisionOption::ReplaceExisting)?.get()?;
    let c = MediaTranscoder::new()?;
    c.SetHardwareAccelerationEnabled(true)?;
    let r = c.PrepareFileTranscodeAsync(&src, &dst, &profile)?.get()?;
    if !r.CanTranscode()? {
        crate::logs::write("remake", &format!("{way}: Windows says no ({:?})", r.FailureReason()?));
        return Ok(Err(()));
    }
    let go = r.TranscodeAsync()?;
    let (say, hear) = std::sync::mpsc::channel();
    go.SetProgress(&windows_future::AsyncActionProgressHandler::new(move |_, v: windows::core::Ref<f64>| {
        let _ = say.send(*v);
        Ok(())
    }))?;
    loop {
        match hear.recv_timeout(std::time::Duration::from_millis(120)) {
            Ok(v) => at(v / 100.),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(60)),
        }
        if STOP.load(Relaxed) {
            go.Cancel()?;
            return Ok(Err(()));
        }
        if go.Status()? != windows_future::AsyncStatus::Started {
            go.GetResults()?;
            return Ok(Ok(()));
        }
    }
}

/// The first `secs` seconds of a recording as a mono 24 kHz WAV at `to`, by Windows' own codecs.
pub fn opening(from: &Path, to: &Path, secs: u32) -> Result<(), String> {
    let _com = crate::com::Com::mta();
    let go = |cut: bool| -> windows::core::Result<bool> {
        let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(from.as_os_str()))?.get()?;
        let profile = MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)?;
        profile.SetAudio(&windows::Media::MediaProperties::AudioEncodingProperties::CreatePcm(24_000, 1, 16)?)?;
        let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(to.parent().unwrap_or(Path::new(".")).as_os_str()))?.get()?;
        let dst = dir.CreateFileAsync(&HSTRING::from(to.file_name().unwrap_or_default()), CreationCollisionOption::ReplaceExisting)?.get()?;
        let c = MediaTranscoder::new()?;
        if cut {
            c.SetTrimStopTime(windows::Foundation::TimeSpan { Duration: i64::from(secs) * 10_000_000 })?;
        }
        let r = c.PrepareFileTranscodeAsync(&src, &dst, &profile)?.get()?;
        if !r.CanTranscode()? {
            return Ok(false);
        }
        r.TranscodeAsync()?.get()?;
        Ok(true)
    };
    // one shorter than that has nothing to cut, which Windows takes for a mistake
    match go(true).ok().filter(|ok| *ok).map_or_else(|| go(false), Ok) {
        Ok(true) => Ok(()),
        Ok(false) => Err("no codec".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// The sound of a video or a recording as a mono 16 kHz WAV at `to`, for Whisper. `at` hears how far it is and says whether to go on.
pub fn sound(from: &Path, to: &Path, at: &mut dyn FnMut(f32) -> bool) -> Result<(), String> {
    let _com = crate::com::Com::mta();
    let mut go = || -> windows::core::Result<bool> {
        let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(from.as_os_str()))?.get()?;
        let profile = MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)?;
        profile.SetAudio(&windows::Media::MediaProperties::AudioEncodingProperties::CreatePcm(16_000, 1, 16)?)?;
        let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(to.parent().unwrap_or(Path::new(".")).as_os_str()))?.get()?;
        let dst = dir.CreateFileAsync(&HSTRING::from(to.file_name().unwrap_or_default()), CreationCollisionOption::ReplaceExisting)?.get()?;
        let r = MediaTranscoder::new()?.PrepareFileTranscodeAsync(&src, &dst, &profile)?.get()?;
        if !r.CanTranscode()? {
            return Ok(false);
        }
        let go = r.TranscodeAsync()?;
        while go.Status()? == windows_future::AsyncStatus::Started {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if !at(0.5) {
                go.Cancel()?;
                return Ok(false);
            }
        }
        go.GetResults()?;
        Ok(true)
    };
    match go() {
        Ok(true) => Ok(()),
        Ok(false) => Err("no codec".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// Speech at `from` (a mono WAV) as a small .m4a at `to`: 48 kbit a second, about 20 MB an hour.
pub fn speech(from: &Path, to: &Path) -> Result<(), String> {
    let _com = crate::com::Com::mta();
    let go = || -> windows::core::Result<bool> {
        let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(from.as_os_str()))?.get()?;
        let profile = MediaEncodingProfile::CreateM4a(AudioEncodingQuality::Low)?;
        profile.SetAudio(&windows::Media::MediaProperties::AudioEncodingProperties::CreateAac(16_000, 1, 48_000)?)?;
        let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(to.parent().unwrap_or(Path::new(".")).as_os_str()))?.get()?;
        let dst = dir.CreateFileAsync(&HSTRING::from(to.file_name().unwrap_or_default()), CreationCollisionOption::ReplaceExisting)?.get()?;
        let r = MediaTranscoder::new()?.PrepareFileTranscodeAsync(&src, &dst, &profile)?.get()?;
        if !r.CanTranscode()? {
            return Ok(false);
        }
        r.TranscodeAsync()?.get()?;
        Ok(true)
    };
    match go() {
        Ok(true) => Ok(()),
        Ok(false) => Err("no codec".into()),
        Err(e) => Err(e.to_string()),
    }
}

/* ---------- all of it ---------- */

/// One kind of new file from one or more files. `at` hears how far it is, from 0 to 1.
pub fn make(from: &[PathBuf], way: &str, at: &mut dyn FnMut(f64)) -> Result<Vec<PathBuf>, String> {
    let r = made(from, way, at);
    if r.is_ok() {
        crate::trophies::did("make", 1);
    }
    r
}
fn made(from: &[PathBuf], way: &str, at: &mut dyn FnMut(f64)) -> Result<Vec<PathBuf>, String> {
    let _com = crate::com::Com::mta();
    STOP.store(false, Relaxed);
    if !ways(from).contains(&way) {
        return Err(t("Bu dosyalar buna dönüştürülemez.", "These files can't be made into that."));
    }
    let n = from.len().max(1) as f64;
    if way == "pdf" {
        return paper::from_pictures(from, at).map(|p| vec![p]);
    }
    let mut out = Vec::new();
    let mut last = None;
    for (i, f) in from.iter().enumerate() {
        if STOP.load(Relaxed) {
            break;
        }
        let mut here = |v: f64| at((i as f64 + v.clamp(0., 1.)) / n);
        let r = match (kind(f), way) {
            (Some(Kind::Picture), _) => picture(f, way).map(|p| vec![p]),
            (Some(Kind::Pdf), _) => paper::to_pictures(f, &mut here),
            (Some(Kind::Film), "gif") => gifs::from_film(f, &beside(f, &stem(f), "gif"), &STOP, &mut here).map(|p| vec![p]),
            _ => media(f, way, &mut here).map(|p| vec![p]),
        };
        // one that does not work does not hold up the others
        match r {
            Ok(p) => out.extend(p),
            Err(e) => last = Some(e),
        }
        at((i + 1) as f64 / n);
    }
    match last {
        Some(e) if out.is_empty() => Err(e),
        _ if out.is_empty() => Err(t("Durduruldu.", "Stopped.")),
        _ => Ok(out),
    }
}

#[tauri::command]
pub fn remake_ways(paths: Vec<String>) -> Vec<&'static str> {
    ways(&paths.into_iter().map(PathBuf::from).collect::<Vec<_>>())
}
/// Makes them and puts them on the shelf; says how far it is with "remake".
#[tauri::command]
pub async fn remake(app: AppHandle, paths: Vec<String>, way: String) -> Result<Vec<String>, String> {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let Some(taken) = crate::Taken::take(&BUSY) else {
        return Err(t("Bir dönüştürme zaten sürüyor.", "Something is being converted already."));
    };
    let r = tauri::async_runtime::spawn_blocking(move || {
        let from: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let mut last = std::time::Instant::now();
        let made = make(&from, &way, &mut |v| {
            if v >= 1. || last.elapsed().as_millis() > 90 {
                last = std::time::Instant::now();
                let _ = app.emit("remake", v);
            }
        })?;
        let made: Vec<String> = made.into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
        crate::shelf::add(&made);
        let _ = app.emit("shelf-changed", ());
        Ok(made)
    })
    .await
    .map_err(|e| e.to_string());
    drop(taken);
    r?
}
#[tauri::command]
pub fn remake_stop() {
    STOP.store(true, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-remake-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn noise(w: u32, h: u32) -> image::RgbImage {
        image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 % 251) as u8, (y * 5 % 253) as u8, ((x ^ y) % 256) as u8]))
    }

    #[test]
    fn only_what_makes_sense_is_offered() {
        let p = |s: &[&str]| ways(&s.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(p(&["a.PNG"]), ["jpg", "pdf", "small"]);
        assert_eq!(p(&["a.jpeg", "b.png"]), ["jpg", "png", "pdf", "small"]);
        assert_eq!(p(&["a.heic"]), ["jpg", "png", "pdf", "small"]);
        assert_eq!(p(&["a.mp4"]), ["small", "gif", "mp3"]);
        assert_eq!(p(&["a.mp3"]), ["m4a", "wav", "flac"]);
        assert_eq!(p(&["a.pdf"]), ["jpg"]);
        assert!(p(&["a.pdf", "b.png"]).is_empty() && p(&["a.docx"]).is_empty() && p(&[]).is_empty());
        assert_eq!((size(3840, 2160, 1280), size(1080, 1920, 1280), size(640, 361, 1280)), ((1280, 720), (720, 1280), (640, 360)));
    }

    #[test]
    fn pictures_become_others_and_the_original_stays() {
        let d = dir("pic");
        let from = d.join("ay.png");
        let mut img = image::RgbaImage::from_pixel(300, 200, image::Rgba([200, 30, 30, 255]));
        img.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
        img.save(&from).unwrap();
        let bytes = std::fs::read(&from).unwrap();
        let out = make(std::slice::from_ref(&from), "jpg", &mut |_| ()).unwrap();
        assert_eq!(out, [d.join("ay.jpg")]);
        // see-through is white on it, not black
        let j = open(&out[0]).unwrap();
        assert!(j.get_pixel(150, 100).0[0] > 190 && j.get_pixel(150, 100).0[1] < 45);
        // again: beside the first, not over it
        assert_eq!(make(std::slice::from_ref(&from), "jpg", &mut |_| ()).unwrap(), [d.join("ay (1).jpg")]);
        assert_eq!(std::fs::read(&from).unwrap(), bytes);
        let big = d.join("big.png");
        noise(2600, 1300).save(&big).unwrap();
        let s = make(std::slice::from_ref(&big), "small", &mut |_| ()).unwrap();
        assert_eq!(open(&s[0]).unwrap().dimensions(), (1920, 960));
        assert!(std::fs::metadata(&s[0]).unwrap().len() < std::fs::metadata(&big).unwrap().len());
        // one that cannot be opened does not hold up the others
        std::fs::write(d.join("bad.png"), b"no picture").unwrap();
        assert_eq!(make(&[d.join("bad.png"), from], "jpg", &mut |_| ()).unwrap().len(), 1);
        assert!(make(&[d.join("bad.png")], "jpg", &mut |_| ()).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn pictures_become_one_pdf_and_come_back_from_it() {
        let d = dir("pdf");
        let (a, b) = (d.join("bir.png"), d.join("iki.jpg"));
        image::RgbImage::from_pixel(400, 200, image::Rgb([20, 160, 40])).save(&a).unwrap();
        image::RgbImage::from_pixel(200, 400, image::Rgb([40, 60, 210])).save(&b).unwrap();
        let pdf = make(&[a, b], "pdf", &mut |_| ()).unwrap();
        assert_eq!(pdf.len(), 1);
        // read by Windows' own reader: both pages are there, the right way up, in their colours
        let pages = make(&pdf, "jpg", &mut |_| ()).unwrap();
        assert_eq!(pages.len(), 2);
        let (one, two) = (open(&pages[0]).unwrap(), open(&pages[1]).unwrap());
        assert!(one.width() > one.height() && two.height() > two.width());
        let near = |p: image::Rgba<u8>, c: [u8; 3]| (0..3).all(|i| p.0[i].abs_diff(c[i]) < 12);
        assert!(near(one.get_pixel(one.width() / 2, one.height() / 2), [20, 160, 40]), "{:?}", one.get_pixel(one.width() / 2, one.height() / 2));
        assert!(near(two.get_pixel(two.width() / 2, two.height() / 2), [40, 60, 210]));
        let _ = std::fs::remove_dir_all(d);
    }

    /// With a real film: FOOLMOON_FILM=<mp4> cargo test --release remake_a_film -- --ignored --nocapture
    #[test]
    #[ignore]
    fn remake_a_film() {
        let Ok(film) = std::env::var("FOOLMOON_FILM") else { return };
        let d = PathBuf::from(&film).with_file_name("remade");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let from = d.join("film.mp4");
        std::fs::copy(&film, &from).unwrap();
        for w in ["small", "gif", "mp3"] {
            let t0 = std::time::Instant::now();
            let mut seen = Vec::new();
            let out = make(std::slice::from_ref(&from), w, &mut |v| seen.push(v)).unwrap();
            println!("{w}: {} bytes in {} ms, told {} times, last {:?}", std::fs::metadata(&out[0]).unwrap().len(), t0.elapsed().as_millis(), seen.len(), seen.last());
            if w == "mp3" {
                for s in ["m4a", "wav", "flac"] {
                    let o = make(&out, s, &mut |_| ()).unwrap();
                    println!("{s}: {} bytes", std::fs::metadata(&o[0]).unwrap().len());
                }
            }
        }
    }
}
