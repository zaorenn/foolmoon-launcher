//! MoonFind: search inside files. An index of what the user's own documents say (Desktop, Documents, Downloads, Pictures, OneDrive and any folder
//! added), kept up to date by walking them now and then and reading only what changed. A search names the files that say the words,
//! with the passage that says them.
//!
//! Pictures are read last, by the recogniser in Windows.
//! Lean by design: no models of its own, one writer thread with the smallest heap the engine allows, and the writer is let go once a walk
//! is over, so between walks only the index's mapped files and a reader remain.

pub mod extract;

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tantivy::collector::TopDocs;
use tantivy::query::{BooleanQuery, BoostQuery, Occur, Query, RegexQuery, TermQuery};
use tantivy::schema::{Field, IndexRecordOption, Schema, TextFieldIndexing, TextOptions, Value, FAST, STORED, STRING};
use tantivy::tokenizer::{AsciiFoldingFilter, LowerCaser, RemoveLongFilter, SimpleTokenizer, TextAnalyzer};
use tantivy::{doc, Index, IndexReader, ReloadPolicy, TantivyDocument, Term};

/// Folders never walked into: programs' own, build output, caches.
const SKIP: &[&str] = &[
    "node_modules", ".git", ".svn", ".hg", "target", "appdata", "$recycle.bin", ".cache", ".npm", ".cargo", ".rustup", "__pycache__", ".venv",
    "venv", ".gradle", ".idea", ".vs", "bin", "obj", "dist", "build", ".next", "site-packages", "dist-packages", "packages", "vendor",
];
/// The most of a file's text that is indexed, and the most kept for showing the passage a word is in.
const READ: usize = 1 << 20;
const KEEP: usize = 96 << 10;
/// Larger documents are found by name only.
const BIG: u64 = 40 << 20;
const BIG_TEXT: u64 = 8 << 20;

/// A file that says the words, with the passage that says them: `before`, the words, `after`.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Hit {
    pub path: String,
    pub name: String,
    pub mtime: u64,
    pub size: u64,
    pub before: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub after: String,
}

/// What a walk did.
#[derive(Serialize, Debug, Default, Clone, Copy, PartialEq)]
pub struct Walked {
    pub seen: usize,
    pub read: usize,
    pub gone: usize,
    pub failed: usize,
}

/// Lower case, I İ ı i as one letter, and the marks over and under letters left off: "Bütçe", "BUTCE" and "butçe" are one word. The
/// same as the launcher's `text::loose`.
pub fn loose(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'I' | 'İ' | 'ı' => out.push('i'),
            '\u{300}'..='\u{36f}' => {}
            c => {
                for c in c.to_lowercase() {
                    out.push(match c {
                        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
                        'ç' | 'ć' | 'č' => 'c',
                        'ď' | 'đ' => 'd',
                        'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
                        'ğ' => 'g',
                        'ì'..='ï' | 'ī' | 'į' => 'i',
                        'ł' | 'ľ' => 'l',
                        'ñ' | 'ń' | 'ň' => 'n',
                        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
                        'ř' => 'r',
                        'ś' | 'ş' | 'š' | 'ș' => 's',
                        'ť' | 'ţ' | 'ț' => 't',
                        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
                        'ý' | 'ÿ' => 'y',
                        'ź' | 'ż' | 'ž' => 'z',
                        '\u{307}' => continue,
                        c => c,
                    });
                }
            }
        }
    }
    out
}

struct Fields {
    path: Field,
    name: Field,
    body: Field,
    keep: Field,
    ext: Field,
    mtime: Field,
    size: Field,
}

pub struct Find {
    index: Index,
    reader: IndexReader,
    f: Fields,
}

fn analyzer() -> TextAnalyzer {
    TextAnalyzer::builder(SimpleTokenizer::default()).filter(RemoveLongFilter::limit(48)).filter(LowerCaser).filter(AsciiFoldingFilter).build()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn mtime_of(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

impl Find {
    /// The index kept in `dir`, made there if it is not.
    pub fn open(dir: &Path) -> tantivy::Result<Find> {
        std::fs::create_dir_all(dir)?;
        let mut sb = Schema::builder();
        let words = TextOptions::default().set_indexing_options(TextFieldIndexing::default().set_tokenizer("moon").set_index_option(IndexRecordOption::WithFreqs));
        let f = Fields {
            path: sb.add_text_field("path", STRING | STORED),
            name: sb.add_text_field("name", words.clone() | STORED),
            body: sb.add_text_field("body", words),
            keep: sb.add_text_field("keep", STORED),
            ext: sb.add_text_field("ext", STRING | STORED),
            mtime: sb.add_u64_field("mtime", FAST | STORED),
            size: sb.add_u64_field("size", STORED),
        };
        let schema = sb.build();
        let dir_ = tantivy::directory::MmapDirectory::open(dir)?;
        let index = match Index::open_or_create(dir_, schema.clone()) {
            Ok(i) => i,
            // an index of an older shape is made again
            Err(_) => {
                for e in std::fs::read_dir(dir)?.flatten() {
                    let _ = std::fs::remove_file(e.path());
                }
                Index::create_in_dir(dir, schema)?
            }
        };
        index.tokenizers().register("moon", analyzer());
        let reader = index.reader_builder().reload_policy(ReloadPolicy::Manual).try_into()?;
        Ok(Find { index, reader, f })
    }

    pub fn count(&self) -> u64 {
        self.reader.searcher().num_docs()
    }

    /// What is in the index now: each file's time of change.
    fn known(&self) -> HashMap<String, u64> {
        let s = self.reader.searcher();
        let mut out = HashMap::new();
        for seg in s.segment_readers() {
            let Ok(store) = seg.get_store_reader(0) else { continue };
            for id in seg.doc_ids_alive() {
                if let Ok(d) = store.get::<TantivyDocument>(id) {
                    if let (Some(p), Some(t)) = (d.get_first(self.f.path).and_then(|v| v.as_str()), d.get_first(self.f.mtime).and_then(|v| v.as_u64())) {
                        out.insert(p.to_string(), t);
                    }
                }
            }
        }
        out
    }

    /// Walks `roots`, reads what is new or changed, forgets what is gone. `stop` ends it early; what was read by then is kept.
    pub fn walk(&self, roots: &[PathBuf], stop: &AtomicBool) -> tantivy::Result<Walked> {
        let mut known = self.known();
        let mut w = Walked::default();
        let mut writer: Option<tantivy::IndexWriter> = None;
        let mut pending = 0usize;
        let mut stack: Vec<PathBuf> = roots.iter().filter(|r| r.is_dir()).cloned().collect();
        let mut done = std::collections::HashSet::new();
        // a picture takes a hundred times as long as a page: they wait until every document is in
        let mut pictures = Vec::new();
        while let Some(dir) = stack.pop() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            // two roots can hold the same folder (OneDrive inside Documents)
            if !done.insert(loose(&dir.to_string_lossy())) {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    let low = name.to_lowercase();
                    if !name.starts_with('.') && !SKIP.contains(&low.as_str()) {
                        stack.push(e.path());
                    }
                    continue;
                }
                let ext = Path::new(&name).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                if !extract::wanted(&ext) || name.starts_with("~$") {
                    continue;
                }
                if extract::picture(&ext) {
                    pictures.push((e.path(), name, ext));
                } else {
                    self.take(&e.path(), &name, &ext, &mut known, &mut w, &mut writer, &mut pending)?;
                }
            }
        }
        for (path, name, ext) in &pictures {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            self.take(path, name, ext, &mut known, &mut w, &mut writer, &mut pending)?;
        }
        // what was not seen again is gone, unless the walk was cut short
        if !stop.load(Ordering::Relaxed) && !known.is_empty() {
            let wr = match &mut writer {
                Some(x) => x,
                None => writer.insert(self.index.writer_with_num_threads(1, 15_000_000)?),
            };
            for p in known.keys() {
                wr.delete_term(Term::from_field_text(self.f.path, p));
            }
            w.gone = known.len();
        }
        if let Some(mut x) = writer {
            x.commit()?;
            x.wait_merging_threads()?;
        }
        self.reader.reload()?;
        Ok(w)
    }

    /// Reads one file into the index, unless it is there as it is now.
    #[allow(clippy::too_many_arguments)]
    fn take(&self, at: &Path, name: &str, ext: &str, known: &mut HashMap<String, u64>, w: &mut Walked, writer: &mut Option<tantivy::IndexWriter>, pending: &mut usize) -> tantivy::Result<()> {
        let Ok(m) = std::fs::metadata(at) else { return Ok(()) };
        let big = if extract::picture(ext) || matches!(ext, "pdf" | "docx" | "pptx" | "xlsx" | "odt" | "ods" | "odp" | "epub") { BIG } else { BIG_TEXT };
        if m.len() > big {
            return Ok(());
        }
        w.seen += 1;
        let path = at.to_string_lossy().into_owned();
        let t = mtime_of(&m);
        if known.remove(&path) == Some(t) {
            return Ok(());
        }
        let wr = match writer {
            Some(x) => x,
            None => writer.insert(self.index.writer_with_num_threads(1, 15_000_000)?),
        };
        wr.delete_term(Term::from_field_text(self.f.path, &path));
        match extract::text(at, ext, READ) {
            Some(text) => {
                let mut keep = text.clone();
                extract::cut(&mut keep, KEEP);
                wr.add_document(doc!(
                    self.f.path => path.as_str(), self.f.name => name, self.f.body => loose(&text), self.f.keep => keep,
                    self.f.ext => ext, self.f.mtime => t, self.f.size => m.len(),
                ))?;
                w.read += 1;
            }
            None => {
                // nothing to read in it: kept by its time alone, so it is not read again until it changes
                wr.add_document(doc!(self.f.path => path.as_str(), self.f.name => name, self.f.ext => ext, self.f.mtime => t, self.f.size => m.len()))?;
                w.failed += 1;
            }
        }
        *pending += 1;
        if *pending >= 256 {
            wr.commit()?;
            self.reader.reload()?;
            *pending = 0;
        }
        Ok(())
    }

    /// The files whose text says every word of `q` (the last one may be the start of a word), best first. `ext:pdf` keeps to one kind.
    pub fn search(&self, q: &str, limit: usize) -> Vec<Hit> {
        let mut words = Vec::new();
        let mut kinds = Vec::new();
        for w in q.split_whitespace() {
            match w.strip_prefix("ext:") {
                Some(k) => kinds.extend(k.split(',').map(|k| k.trim_start_matches('.').to_lowercase())),
                None => words.push(w),
            }
        }
        let mut a = analyzer();
        let mut terms: Vec<String> = Vec::new();
        for w in &words {
            let l = loose(w);
            let mut s = a.token_stream(&l);
            while s.advance() {
                terms.push(s.token().text.clone());
            }
        }
        if terms.is_empty() {
            return Vec::new();
        }
        let last = terms.len() - 1;
        let mut must: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        for (i, t) in terms.iter().enumerate() {
            let mut any: Vec<(Occur, Box<dyn Query>)> = Vec::new();
            for (field, boost) in [(self.f.body, 1.0), (self.f.name, 2.5)] {
                let term: Box<dyn Query> = Box::new(TermQuery::new(Term::from_field_text(field, t), IndexRecordOption::WithFreqs));
                any.push((Occur::Should, Box::new(BoostQuery::new(term, boost))));
                if i == last && t.chars().count() >= 3 && !q.ends_with(' ') {
                    let pat = format!("{}.*", t.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { format!("\\{c}") }).collect::<String>());
                    if let Ok(r) = RegexQuery::from_pattern(&pat, field) {
                        any.push((Occur::Should, Box::new(BoostQuery::new(Box::new(r), boost * 0.6))));
                    }
                }
            }
            must.push((Occur::Must, Box::new(BooleanQuery::new(any))));
        }
        if !kinds.is_empty() {
            let any = kinds.iter().map(|k| (Occur::Should, Box::new(TermQuery::new(Term::from_field_text(self.f.ext, k), IndexRecordOption::Basic)) as Box<dyn Query>)).collect();
            must.push((Occur::Must, Box::new(BooleanQuery::new(any))));
        }
        let query = BooleanQuery::new(must);
        let searcher = self.reader.searcher();
        let Ok(top) = searcher.search(&query, &TopDocs::with_limit(limit.clamp(1, 200) * 3).order_by_score()) else { return Vec::new() };
        let now = now();
        let mut scored: Vec<(f32, Hit)> = top
            .into_iter()
            .filter_map(|(score, at)| {
                let d: TantivyDocument = searcher.doc(at).ok()?;
                let s = |f: Field| d.get_first(f).and_then(|v| v.as_str()).unwrap_or("").to_string();
                let n = |f: Field| d.get_first(f).and_then(|v| v.as_u64()).unwrap_or(0);
                let path = s(self.f.path);
                // a file that is gone since the last walk is not offered
                if !Path::new(&path).exists() {
                    return None;
                }
                let (before, matched, after) = passage(&s(self.f.keep), &terms);
                let mtime = n(self.f.mtime);
                let fresh = 1.0 / (1.0 + now.saturating_sub(mtime) as f32 / 86400.0 / 60.0);
                Some((score * (1.0 + 0.25 * fresh), Hit { name: s(self.f.name), path, mtime, size: n(self.f.size), before, matched, after }))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.into_iter().take(limit).map(|x| x.1).collect()
    }
}

/// The passage of `text` where the first of `terms` (already loose) is said: some words before it, the words themselves as written, some
/// after. Empty when the passage is past what was kept.
pub fn passage(text: &str, terms: &[String]) -> (String, String, String) {
    // the loose text, letter by letter, with where each of its letters came from
    let mut flat = String::with_capacity(text.len());
    let mut from: Vec<usize> = Vec::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        for l in loose(c.encode_utf8(&mut [0; 4])).chars() {
            let l = if c.is_alphanumeric() { l } else { ' ' };
            flat.push(l);
            from.extend(std::iter::repeat_n(at, l.len_utf8()));
        }
    }
    from.push(text.len());
    let word_start = |i: usize| i == 0 || !flat[..i].chars().next_back().is_some_and(char::is_alphanumeric);
    let found = terms.iter().filter_map(|t| flat.match_indices(t.as_str()).find(|(i, _)| word_start(*i)).map(|(i, m)| (i, i + m.len()))).min();
    let Some((s, e)) = found else { return Default::default() };
    // the whole word the term is the start of
    let mut e = e;
    while let Some(c) = flat[e..].chars().next().filter(|c| c.is_alphanumeric()) {
        e += c.len_utf8();
    }
    let (s, e) = (from[s], from[e]);
    let tidy = |x: &str| x.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut b: Vec<char> = text[..s].chars().rev().take(70).collect();
    b.reverse();
    let mut before: String = b.into_iter().collect();
    if s > before.len() {
        before = before.split_once(char::is_whitespace).map_or(before.clone(), |x| x.1.to_string());
        before.insert(0, '…');
    }
    let mut after: String = text[e..].chars().take(120).collect();
    if text.len() - e > after.len() {
        if let Some(i) = after.rfind(char::is_whitespace) {
            after.truncate(i);
        }
        after.push('…');
    }
    let lead = if before.ends_with(char::is_whitespace) { " " } else { "" };
    let trail = if after.starts_with(char::is_whitespace) { " " } else { "" };
    (tidy(&before) + lead, text[s..e].to_string(), trail.to_string() + &tidy(&after))
}

/// The user's own folders: Desktop, Documents, Downloads and Pictures where Windows keeps them (they can be moved), and OneDrive.
pub fn own_folders() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, SHGetKnownFolderPath};
        for id in [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures] {
            let mut p = std::ptr::null_mut();
            if SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) == 0 && !p.is_null() {
                let n = (0..).take_while(|&i| *p.add(i) != 0).count();
                v.push(PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))));
            }
            CoTaskMemFree(p as _);
        }
    }
    for k in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Some(p) = std::env::var_os(k).map(PathBuf::from) {
            if !v.contains(&p) {
                v.push(p);
            }
        }
    }
    v
}
