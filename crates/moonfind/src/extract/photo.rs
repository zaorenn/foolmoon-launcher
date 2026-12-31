//! The words seen in a picture, read by the recogniser that comes with Windows. Nothing leaves the PC.

use std::path::Path;
use windows::core::{Result, HSTRING};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::{FileAccessMode, Streams::FileRandomAccessStream};

/// Smaller than this it is an icon.
const SMALL: u32 = 160;

pub fn text(path: &Path) -> Option<String> {
    read(path).ok()
}

fn read(path: &Path) -> Result<String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let file = FileRandomAccessStream::OpenAsync(&HSTRING::from(path), FileAccessMode::Read)?.join()?;
    let picture = BitmapDecoder::CreateAsync(&file)?.join()?;
    let (w, h) = (picture.PixelWidth()?, picture.PixelHeight()?);
    if w.min(h) < SMALL {
        return Ok(String::new());
    }
    // the engine refuses a picture longer than its limit
    let k = (OcrEngine::MaxImageDimension()? as f64 / w.max(h) as f64).min(1.0);
    let fit = BitmapTransform::new()?;
    fit.SetScaledWidth(((w as f64 * k) as u32).max(1))?;
    fit.SetScaledHeight(((h as f64 * k) as u32).max(1))?;
    fit.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let bitmap = picture
        .GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &fit, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?
        .join()?;
    let mut out = String::new();
    for line in engine.RecognizeAsync(&bitmap)?.join()?.Lines()? {
        out.push_str(&line.Text()?.to_string_lossy());
        out.push('\n');
    }
    Ok(out)
}
