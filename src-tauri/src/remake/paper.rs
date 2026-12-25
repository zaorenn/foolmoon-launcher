//! Pictures as one PDF, and a PDF's pages as pictures. The PDF is written here: a page for each
//! picture, with the picture on it as JPEG, which every reader since 1994 understands.

use super::{beside, jpg, open, stem, t, STOP};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use windows::core::HSTRING;
use windows::Storage::StorageFile;

/// As long as the long side of A4, in points.
const LONG: f64 = 841.89;

pub fn from_pictures(from: &[PathBuf], at: &mut dyn FnMut(f64)) -> Result<PathBuf, String> {
    let first = from.first().ok_or("no files")?;
    let name = if from.len() > 1 { t(&format!("{} ve {} resim", stem(first), from.len() - 1), &format!("{} and {} more", stem(first), from.len() - 1)) } else { stem(first) };
    let mut pages = Vec::new();
    for (i, p) in from.iter().enumerate() {
        if STOP.load(Relaxed) {
            return Err(t("Durduruldu.", "Stopped."));
        }
        let img = open(p)?;
        // sharp when it is printed, and no larger than that
        let img = if img.width().max(img.height()) > 3508 { img.resize(3508, 3508, image::imageops::FilterType::Lanczos3) } else { img };
        pages.push((img.width(), img.height(), jpg(&img, 88)?));
        at((i + 1) as f64 / from.len() as f64);
    }
    let to = beside(first, &name, "pdf");
    std::fs::write(&to, write(&pages).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(to)
}

fn write(pages: &[(u32, u32, Vec<u8>)]) -> std::io::Result<Vec<u8>> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut at = Vec::new();
    // 1 the catalogue, 2 the pages, then three for each page: itself, what is on it, the picture
    at.push(out.len());
    write!(out, "1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n")?;
    at.push(out.len());
    let kids: String = (0..pages.len()).map(|i| format!("{} 0 R ", 3 + i * 3)).collect();
    write!(out, "2 0 obj\n<</Type/Pages/Count {}/Kids[{}]>>\nendobj\n", pages.len(), kids.trim_end())?;
    for (i, (w, h, jpg)) in pages.iter().enumerate() {
        let n = 3 + i * 3;
        let k = LONG / (*w).max(*h) as f64;
        let (pw, ph) = (*w as f64 * k, *h as f64 * k);
        at.push(out.len());
        write!(out, "{n} 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 {pw:.2} {ph:.2}]/Resources<</XObject<</P {} 0 R>>>>/Contents {} 0 R>>\nendobj\n", n + 2, n + 1)?;
        let s = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /P Do Q");
        at.push(out.len());
        write!(out, "{} 0 obj\n<</Length {}>>\nstream\n{s}\nendstream\nendobj\n", n + 1, s.len())?;
        at.push(out.len());
        write!(out, "{} 0 obj\n<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>\nstream\n", n + 2, jpg.len())?;
        out.extend_from_slice(jpg);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }
    let table = out.len();
    write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1)?;
    for a in &at {
        writeln!(out, "{a:010} 00000 n ")?;
    }
    write!(out, "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n", at.len() + 1)?;
    Ok(out)
}

/// Each page as a picture, drawn by Windows' own reader; more than one go into a folder.
pub fn to_pictures(from: &Path, at: &mut dyn FnMut(f64)) -> Result<Vec<PathBuf>, String> {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    let no = |_| t(&format!("Bu PDF açılamadı: {}", stem(from)), &format!("That PDF couldn't be opened: {}", stem(from)));
    let doc = (|| PdfDocument::LoadFromFileAsync(&StorageFile::GetFileFromPathAsync(&HSTRING::from(from.as_os_str()))?.get()?)?.get())().map_err(no)?;
    let n = doc.PageCount().map_err(no)?;
    let wide = n.to_string().len().max(2);
    let draw = |i: u32| -> windows::core::Result<Vec<u8>> {
        let page = doc.GetPage(i)?;
        let o = PdfPageRenderOptions::new()?;
        let s = page.Size()?;
        // 200 dots an inch, but never a picture nobody can open
        let k = (200. / 96f32).min(6000. / s.Width.max(s.Height));
        o.SetDestinationWidth((s.Width * k) as u32)?;
        o.SetDestinationHeight((s.Height * k) as u32)?;
        let s = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&s, &o)?.get()?;
        let n = s.Size()? as u32;
        let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
        r.LoadAsync(n)?.get()?;
        let mut b = vec![0; n as usize];
        r.ReadBytes(&mut b)?;
        Ok(b)
    };
    let one = beside(from, &stem(from), "jpg");
    let dir = one.parent().unwrap_or(Path::new(".")).to_path_buf();
    let dir = if n > 1 { crate::tools::unique(dir.join(stem(from))) } else { dir };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..n {
        if STOP.load(Relaxed) {
            break;
        }
        let img = image::load_from_memory(&draw(i).map_err(no)?).map_err(|e| e.to_string())?;
        let p = if n > 1 { dir.join(format!("{} {:0wide$}.jpg", stem(from), i + 1)) } else { one.clone() };
        std::fs::write(&p, jpg(&img, 90)?).map_err(|e| e.to_string())?;
        out.push(p);
        at((i + 1) as f64 / n as f64);
    }
    Ok(out)
}
