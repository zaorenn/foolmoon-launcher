//! MoonFind on real files: what it reads, what it finds, how it keeps up, and how it answers through its pipe.

use moonfind::{passage, Find};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

fn place(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("moonfind-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn docx(path: &Path, text: &str) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("[Content_Types].xml", o).unwrap();
    z.write_all(br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#).unwrap();
    z.start_file("word/document.xml", o).unwrap();
    write!(z, r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    z.finish().unwrap();
}

/// A one-page PDF that says `text` (ASCII), written by hand.
fn pdf(path: &Path, text: &str) {
    let stream = format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for a in at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    std::fs::write(path, out).unwrap();
}

fn names(h: &[moonfind::Hit]) -> Vec<String> {
    h.iter().map(|h| h.name.clone()).collect()
}

#[test]
fn reads_documents_and_finds_them_by_what_they_say() {
    let home = place("home-a");
    let docs = place("docs-a");
    docx(&docs.join("notlar-final-2.docx"), "Şubat ayı bütçe raporu: kira, elektrik ve İnternet giderleri.");
    pdf(&docs.join("scan.pdf"), "Database indexing with B-trees and LSM trees");
    std::fs::write(docs.join("todo.md"), "# Yapılacaklar\n- Kapı kolunu değiştir\n- Faturaları öde").unwrap();
    std::fs::create_dir_all(docs.join("node_modules")).unwrap();
    std::fs::write(docs.join("node_modules").join("x.md"), "bütçe").unwrap();
    std::fs::write(docs.join("foto.jpg"), [0xFF, 0xD8, 0xFF]).unwrap();
    let f = Find::open(&home).unwrap();
    let w = f.walk(std::slice::from_ref(&docs), &AtomicBool::new(false)).unwrap();
    // (the broken picture is seen and says nothing)
    assert_eq!((w.seen, w.read, w.failed, w.gone), (4, 3, 1, 0));

    // typed without the Turkish letters, in capitals, or as written
    for q in ["butce", "BÜTÇE", "bütçe raporu", "INTERNET"] {
        assert_eq!(names(&f.search(q, 10)), ["notlar-final-2.docx"], "{q}");
    }
    let h = &f.search("subat butce", 10)[0];
    assert_eq!(h.matched, "Şubat");
    assert!(h.after.starts_with(" ayı bütçe"), "{h:?}");
    assert_eq!(names(&f.search("indexing", 10)), ["scan.pdf"]);
    assert_eq!(names(&f.search("kapi kol", 10)), ["todo.md"], "the last word may be the start of one");
    assert!(f.search("kapi kol ", 10).is_empty(), "…unless it is followed by a space");
    assert!(f.search("bütçe indexing", 10).is_empty(), "every word, in one file");
    assert_eq!(names(&f.search("trees ext:pdf", 10)), ["scan.pdf"]);
    assert!(f.search("trees ext:docx", 10).is_empty());
    assert!(f.search("   ", 10).is_empty());
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&docs);
}

#[test]
fn a_picture_is_found_by_the_words_seen_in_it() {
    let home = place("home-p");
    let docs = place("docs-p");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/receipt.png"), docs.join("IMG_2041.png")).unwrap();
    let f = Find::open(&home).unwrap();
    let w = f.walk(std::slice::from_ref(&docs), &AtomicBool::new(false)).unwrap();
    assert_eq!((w.seen, w.read), (1, 1));
    let h = f.search("harbour coffee", 5);
    assert_eq!(names(&h), ["IMG_2041.png"]);
    assert!(h[0].after.to_lowercase().contains("coffee"), "{h:?}");
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&docs);
}

#[test]
fn keeps_up_with_changes_reading_only_what_changed() {
    let home = place("home-b");
    let docs = place("docs-b");
    std::fs::write(docs.join("a.txt"), "elma armut").unwrap();
    std::fs::write(docs.join("b.txt"), "kiraz").unwrap();
    let f = Find::open(&home).unwrap();
    let no = AtomicBool::new(false);
    assert_eq!(f.walk(std::slice::from_ref(&docs), &no).unwrap().read, 2);
    assert_eq!(f.walk(std::slice::from_ref(&docs), &no).unwrap().read, 0, "nothing changed, nothing read");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    std::fs::write(docs.join("a.txt"), "elma ayva").unwrap();
    std::fs::remove_file(docs.join("b.txt")).unwrap();
    let w = f.walk(std::slice::from_ref(&docs), &no).unwrap();
    assert_eq!((w.read, w.gone), (1, 1));
    assert_eq!(names(&f.search("ayva", 5)), ["a.txt"]);
    assert!(f.search("armut", 5).is_empty());
    assert!(f.search("kiraz", 5).is_empty());
    assert_eq!(f.count(), 1);
    // the index outlives the program
    drop(f);
    let f = Find::open(&home).unwrap();
    assert_eq!(names(&f.search("ayva", 5)), ["a.txt"]);
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&docs);
}

#[test]
fn a_name_that_says_the_word_comes_first() {
    let home = place("home-c");
    let docs = place("docs-c");
    std::fs::write(docs.join("toplantı.txt"), "gündem").unwrap();
    std::fs::write(docs.join("notlar.txt"), "yarınki toplantı için notlar, toplantı odası ikinci kat").unwrap();
    let f = Find::open(&home).unwrap();
    f.walk(std::slice::from_ref(&docs), &AtomicBool::new(false)).unwrap();
    assert_eq!(names(&f.search("toplanti", 5)), ["toplantı.txt", "notlar.txt"]);
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&docs);
}

#[test]
fn the_passage_shows_the_words_as_written_in_their_place() {
    let t = "Bu yıl İSTANBUL ofisinin kirası arttı.";
    let (b, m, a) = passage(t, &["istanbul".into()]);
    assert_eq!((b.as_str(), m.as_str(), a.as_str()), ("Bu yıl ", "İSTANBUL", " ofisinin kirası arttı."));
    let long = format!("{} hedef {}", "kelime ".repeat(40), "son ".repeat(60));
    let (b, m, a) = passage(&long, &["hedef".into()]);
    assert!(b.starts_with('…') && b.len() < 90, "{b:?}");
    assert_eq!(m, "hedef");
    assert!(a.ends_with('…') && a.chars().count() <= 122, "{a:?}");
    assert_eq!(passage("kapıcı", &["kapi".into()]).1, "kapıcı", "the whole word a start is in");
    assert_eq!(passage("abc", &["zz".into()]), Default::default());
}

#[test]
fn answers_through_its_pipe() {
    let home = place("home-d");
    let docs = place("docs-d");
    std::fs::write(docs.join("şiir.txt"), "Ay ışığında yürüyen kedi").unwrap();
    let pipe = format!(r"\\.\pipe\FoolMoon.Find.test-{}", std::process::id());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_moonfind"))
        .env("MOONFIND_HOME", &home)
        .env("MOONFIND_ROOTS", &docs)
        .env("MOONFIND_PIPE", &pipe)
        .args(["--with", &std::process::id().to_string()])
        .spawn()
        .unwrap();
    let ask = |q: &str| foolmoon_core::pipe::ask(&pipe, q, std::time::Duration::from_secs(2));
    let mut status = String::new();
    // it walks at the back of the queue on purpose: a busy PC lets it wait, and that is no fault
    for _ in 0..1200 {
        if let Ok(s) = ask("?") {
            status = s;
            if status.contains("\"walking\":false") && status.contains("\"docs\":1") {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(status.contains("\"docs\":1"), "{status}");
    let hits: serde_json::Value = serde_json::from_str(&ask("5\tisiginda kedi").unwrap()).unwrap();
    assert_eq!(hits[0]["name"], "şiir.txt");
    assert_eq!(hits[0]["match"], "ışığında");
    // a second copy sees the name taken and goes at once
    let second = std::process::Command::new(env!("CARGO_BIN_EXE_moonfind")).env("MOONFIND_HOME", &home).env("MOONFIND_ROOTS", &docs).env("MOONFIND_PIPE", &pipe).status().unwrap();
    assert!(second.success());
    // a walk on asking: a new file is found without waiting for the next round
    std::fs::write(docs.join("yeni.txt"), "zürafa").unwrap();
    assert_eq!(ask("!").unwrap().trim(), "true");
    let mut found = false;
    for _ in 0..1200 {
        if ask("5\tzurafa").unwrap().contains("yeni.txt") {
            found = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(found);
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&docs);
}
