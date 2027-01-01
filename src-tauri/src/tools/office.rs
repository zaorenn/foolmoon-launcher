//! Papers other programs made: what stands in them, and a PDF out of them. And files that are not where a model says: it names
//! them from memory, without their ending or a mark on a letter.

use super::*;

const MOST: usize = 24 << 20;
/// What `read_text` gives at most.
const ENOUGH: usize = 80_000;
/// Pages of a PDF that are read; each takes about half a second.
const PAGES: u32 = 15;

/// The text of a document that is not plain text; None for any other file.
pub(super) fn read(p: &Path) -> Option<Result<String, String>> {
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    let empty = || t("Bu belgede okunacak yazı yok.", "There is no text to read in this document.");
    Some(match ext.as_str() {
        "docx" | "docm" | "odt" | "odp" | "ods" | "pptx" => crate::preview::words_of(p, &ext, ENOUGH).ok_or_else(empty),
        "xlsx" | "xlsm" => sheets(p).filter(|s| !s.trim().is_empty()).ok_or_else(empty),
        "pdf" => pdf_text(p, PAGES, crate::moon::cancelled).and_then(|s| if s.trim().is_empty() { Err(empty()) } else { Ok(s) }),
        "doc" | "xls" | "ppt" => Err(t("Bu eski bir Office dosyası; önce yeni biçime çevrilmeli.", "This is an old Office file; it has to be saved in the new format first.")),
        _ => return None,
    })
}

/// A workbook's sheets, a row to a line, its cells apart by a bar.
fn sheets(p: &Path) -> Option<String> {
    let mut z = foolmoon_core::zip::Zip::open(p).ok()?;
    let has = |z: &foolmoon_core::zip::Zip, n: &str| z.entries.iter().any(|e| e.name == n);
    let part = |z: &mut foolmoon_core::zip::Zip, n: &str| z.read(n, MOST).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    let shared: Vec<String> = if has(&z, "xl/sharedStrings.xml") { items(&part(&mut z, "xl/sharedStrings.xml")?, "si").iter().map(|(_, s)| inner_text(s)).collect() } else { Vec::new() };
    let names: Vec<String> = part(&mut z, "xl/workbook.xml").map(|w| items(&w, "sheet").iter().map(|(a, _)| attr(a, "name").unwrap_or_default()).collect()).unwrap_or_default();
    let mut out = String::new();
    for i in 1..=names.len().max(1) {
        let file = format!("xl/worksheets/sheet{i}.xml");
        if !has(&z, &file) || out.len() > ENOUGH {
            continue;
        }
        let xml = part(&mut z, &file)?;
        out.push_str(&format!("[{}]\n", names.get(i - 1).map_or("", String::as_str)));
        for (_, row) in items(&xml, "row") {
            let cells: Vec<String> = items(row, "c")
                .iter()
                .map(|(a, c)| {
                    let v = items(c, "v").first().map(|v| unescape(v.1)).unwrap_or_default();
                    match attr(a, "t").as_deref() {
                        Some("s") => v.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                        Some("inlineStr") => inner_text(c),
                        _ => v,
                    }
                })
                .collect();
            if cells.iter().any(|c| !c.trim().is_empty()) {
                out.push_str(&format!("{}\n", cells.join(" | ").trim_end_matches([' ', '|'])));
            }
            if out.len() > ENOUGH {
                break;
            }
        }
    }
    Some(out)
}

/// Every `<tag …>…</tag>` of a piece of XML: its attributes and what stands inside.
fn items<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = xml[at..].find(&open).map(|i| at + i) {
        let rest = &xml[i + open.len()..];
        at = i + open.len();
        if !rest.starts_with([' ', '>', '/', '\n', '\r', '\t']) {
            continue;
        }
        let Some(e) = rest.find('>') else { break };
        let head = &rest[..e];
        if head.ends_with('/') {
            out.push((head, ""));
            at += e + 1;
            continue;
        }
        let Some(c) = rest[e + 1..].find(&close) else { break };
        out.push((head, &rest[e + 1..e + 1 + c]));
        at += e + 1 + c + close.len();
    }
    out
}
fn attr(head: &str, name: &str) -> Option<String> {
    let k = head.find(&format!(" {name}=\""))? + name.len() + 3;
    Some(unescape(&head[k..k + head[k..].find('"')?]))
}
fn inner_text(xml: &str) -> String {
    items(xml, "t").iter().map(|x| unescape(x.1)).collect()
}
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The words on a PDF's pages: drawn by Windows' own reader, read by Windows' own recognition. So a scanned page is read as well.
/// The first pages of a PDF, read for FoolMoon itself and not for a task of MoonAgent's.
pub(crate) fn pdf_pages(p: &Path, pages: u32) -> Result<String, String> {
    pdf_text(p, pages, || false)
}

fn pdf_text(p: &Path, pages: u32, stop: fn() -> bool) -> Result<String, String> {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::{StorageFile, Streams::{DataReader, InMemoryRandomAccessStream}};
    let no = |_| t("Bu PDF açılamadı; bozuk ya da parolalı olabilir.", "That PDF could not be opened; it may be damaged or locked with a password.");
    let doc = (|| PdfDocument::LoadFromFileAsync(&StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.get()?)?.get())().map_err(no)?;
    let n = doc.PageCount().map_err(no)?;
    let draw = |i: u32| -> windows::core::Result<Vec<u8>> {
        let page = doc.GetPage(i)?;
        let s = page.Size()?;
        // about 200 dots an inch, and no larger than recognition takes
        let k = (200. / 96f32).min(2500. / s.Width.max(s.Height));
        let o = PdfPageRenderOptions::new()?;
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
    let mut out = String::new();
    for i in 0..n.min(pages) {
        if stop() {
            break;
        }
        let img = image::load_from_memory(&draw(i).map_err(no)?).map_err(|e| e.to_string())?.to_rgba8();
        let (w, h) = img.dimensions();
        let mut bgra = img.into_raw();
        bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|c| c.swap(0, 2));
        let lines = crate::computer::ocr(&crate::computer::Shot { w, h, bgra })?;
        out.push_str(&t(&format!("[Sayfa {}]\n", i + 1), &format!("[Page {}]\n", i + 1)));
        for l in lines {
            out.push_str(&l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "));
            out.push('\n');
        }
    }
    if n > pages {
        out.push_str(&t(&format!("[İlk {pages} sayfa okundu; belge {n} sayfa.]"), &format!("[The first {pages} pages of {n} were read.]")));
    }
    Ok(out)
}

/// What an office program writes and can save as a PDF.
pub(super) const PAPERS: &[&str] = &["docx", "docm", "doc", "odt", "rtf", "pptx", "ppt", "odp", "xlsx", "xls", "ods"];

/// A PDF of a document, by the office program there is: Microsoft's, else LibreOffice. Neither shows a window.
pub(super) fn to_pdf(from: &Path, out: &Path) -> Result<(), String> {
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (app, script) = match ext.as_str() {
        "xlsx" | "xls" | "ods" => ("Excel.Application", "$a=New-Object -ComObject Excel.Application;$a.DisplayAlerts=$false;try{$d=$a.Workbooks.Open($env:FM_FROM,0,$true);$d.ExportAsFixedFormat(0,$env:FM_TO);$d.Close($false)}finally{$a.Quit()}"),
        "pptx" | "ppt" | "odp" => ("PowerPoint.Application", "$a=New-Object -ComObject PowerPoint.Application;try{$d=$a.Presentations.Open($env:FM_FROM,-1,0,0);$d.SaveAs($env:FM_TO,32);$d.Close()}finally{if($a.Presentations.Count -eq 0){$a.Quit()}}"),
        _ => ("Word.Application", "$a=New-Object -ComObject Word.Application;$a.DisplayAlerts=0;$a.AutomationSecurity=3;try{$d=$a.Documents.Open($env:FM_FROM,$false,$true,$false);$d.ExportAsFixedFormat($env:FM_TO,17);$d.Close(0)}finally{$a.Quit()}"),
    };
    let limit = Some(Duration::from_secs(120));
    let mut why = String::new();
    if registered(app) {
        let mut c = Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("$ErrorActionPreference='Stop';{script}")]).env("FM_FROM", from).env("FM_TO", out);
        why = run_streaming(c, limit, |_| ())?.1;
        if out.is_file() {
            return Ok(());
        }
    }
    if let Some(office) = libre() {
        // a folder of its own: it takes its name from the document, and one that is open in front of the user is left alone
        let own = std::env::temp_dir().join(format!("foolmoon-pdf-{}-{}", std::process::id(), crate::notes::now()));
        std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
        let mut c = Command::new(office);
        c.arg(format!("-env:UserInstallation=file:///{}", own.join("profile").to_string_lossy().replace('\\', "/").replace(' ', "%20")));
        c.args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"]).arg(&own).arg(from);
        let ran = run_streaming(c, limit, |_| ());
        let made = own.join(from.file_stem().unwrap_or_default()).with_extension("pdf");
        let moved = made.is_file() && (std::fs::rename(&made, out).is_ok() || std::fs::copy(&made, out).is_ok());
        let _ = std::fs::remove_dir_all(&own);
        why = ran?.1;
        if moved {
            return Ok(());
        }
    }
    let last = why.lines().rfind(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string();
    Err(if last.is_empty() {
        t("Bunu PDF yapmak için Microsoft Office ya da LibreOffice gerekli; ikisi de bulunamadı.", "Making a PDF of this needs Microsoft Office or LibreOffice; neither was found.")
    } else {
        t(&format!("PDF yapılamadı: {last}"), &format!("The PDF could not be made: {last}"))
    })
}

fn registered(app: &str) -> bool {
    let mut k = HKEY::default();
    unsafe {
        let there = RegOpenKeyExW(HKEY_CLASSES_ROOT, &HSTRING::from(format!("{app}\\CLSID")), None, KEY_READ, &mut k).is_ok();
        if there {
            let _ = RegCloseKey(k);
        }
        there
    }
}
fn libre() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join("LibreOffice\\program\\soffice.com")).find(|p| p.is_file())
}

// ---- files that are not where they are said to be ----

/// The file or folder meant by `p`: itself, or the only one beside it whose name is the same but for capitals, marks and a missing
/// ending ("rapor" for "Rapor.docx").
pub(super) fn meant(p: PathBuf) -> PathBuf {
    if p.exists() {
        return p;
    }
    let bare = |s: &str| crate::text::loose(s.trim());
    let (Some(dir), Some(name)) = (p.parent(), p.file_name().map(|n| bare(&n.to_string_lossy()))) else { return p };
    let all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    let same: Vec<&PathBuf> = all.iter().filter(|x| x.file_name().is_some_and(|n| bare(&n.to_string_lossy()) == name)).collect();
    let stem: Vec<&PathBuf> = if p.extension().is_none() { all.iter().filter(|x| x.file_stem().is_some_and(|n| bare(&n.to_string_lossy()) == name)).collect() } else { Vec::new() };
    match (same.as_slice(), stem.as_slice()) {
        ([one], _) | ([], [one]) => one.to_path_buf(),
        _ => p,
    }
}

/// That `p` is not there, with what the model needs to do better: the names like it in that folder, and where else it is.
pub(super) fn gone(p: &Path) -> String {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut said = t(&format!("Bulunamadı: {}.", p.display()), &format!("Not found: {}.", p.display()));
    let dir = p.parent().filter(|d| d.is_dir());
    let here: Vec<String> = dir.into_iter().flat_map(std::fs::read_dir).flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.eq_ignore_ascii_case("desktop.ini")).collect();
    let near = crate::fixes::nearest(&name, here.iter().cloned(), 6);
    if !near.is_empty() {
        said.push_str(&t(&format!(" O klasörde buna benzeyenler: {}.", near.join(", ")), &format!(" Names like it in that folder: {}.", near.join(", "))));
    }
    if name.chars().count() >= 3 {
        let there: Vec<String> = crate::files::search(&name, 5).into_iter().map(|h| h.path).filter(|x| Path::new(x) != p).collect();
        if !there.is_empty() {
            said.push_str(&t(&format!(" Başka yerde olanlar: {}.", there.join(" ; ")), &format!(" Found elsewhere: {}.", there.join(" ; "))));
        }
    }
    if near.is_empty() && dir.is_none() {
        said.push_str(&t(" O klasör de yok.", " That folder is not there either."));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-office-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_file_named_from_memory_is_found_when_only_one_can_be_meant() {
        let d = own("meant");
        for f in ["Rapor.docx", "liste.txt", "liste.md", "Bütçe.xlsx"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        assert_eq!(meant(d.join("rapor")), d.join("Rapor.docx"));
        assert_eq!(meant(d.join("butce.xlsx")), d.join("Bütçe.xlsx"));
        assert_eq!(meant(d.join("liste")), d.join("liste"), "two could be meant");
        assert_eq!(meant(d.join("yok.txt")), d.join("yok.txt"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_workbook_is_read_row_by_row() {
        let xml = r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"><v>12.5</v></c><c r="C1"/></row><rows/>"#;
        let rows = items(xml, "row");
        assert_eq!(rows.len(), 1);
        let cells = items(rows[0].1, "c");
        assert_eq!(cells.len(), 3);
        assert_eq!(attr(cells[0].0, "t").as_deref(), Some("s"));
        assert_eq!(items(cells[1].1, "v")[0].1, "12.5");
        assert_eq!(inner_text("<r><t>a &amp; </t></r><r><t xml:space=\"preserve\">b</t></r>"), "a & b");
    }

    /// A document made by MoonAgent, into a PDF and read back: needs an office program, so it is run by hand.
    #[test]
    #[ignore]
    fn a_paper_becomes_a_pdf_that_can_be_read() {
        let from = PathBuf::from(std::env::var("FOOLMOON_PAPER").unwrap());
        let d = own("pdf");
        let out = d.join("out.pdf");
        let t0 = Instant::now();
        to_pdf(&from, &out).unwrap();
        println!("pdf {} bytes in {:?}", std::fs::metadata(&out).unwrap().len(), t0.elapsed());
        let t1 = Instant::now();
        println!("read in {:?}:\n{}", t1.elapsed(), read(&out).unwrap().unwrap());
        println!("took {:?}\n---- docx:\n{}", t1.elapsed(), read(&from).unwrap().unwrap());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
