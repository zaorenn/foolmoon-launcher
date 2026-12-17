//! The words of a PDF, page by page, as Kensaku reads them (see NOTICE), without its OCR: a page that is only a picture says nothing.

use lopdf::Document;
use std::path::Path;

pub fn text(path: &Path, max_bytes: usize) -> Option<String> {
    let path = path.to_path_buf();
    // a broken PDF can make the parser panic; it costs that one file, never the index
    std::panic::catch_unwind(move || {
        let doc = Document::load(&path).ok()?;
        if doc.is_encrypted() {
            return None;
        }
        let mut out = String::new();
        for page in doc.get_pages().keys() {
            if out.len() >= max_bytes {
                break;
            }
            if let Ok(t) = doc.extract_text(&[*page]) {
                let t = t.trim();
                if !t.is_empty() {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(t);
                }
            }
        }
        super::cut(&mut out, max_bytes);
        (!out.trim().is_empty()).then_some(out)
    })
    .ok()
    .flatten()
}
