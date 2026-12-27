//! Papers MoonAgent writes: a Word document out of headings, paragraphs, lists and tables.
//!
//! Models write good texts and poor file formats, so the model gives only what is to stand in the document; how a .docx is built
//! is known here. A text that came out too short is added to (word_add) and not written again from the start.

use super::*;
use std::io::Write as _;

#[derive(Clone, Debug, PartialEq)]
enum Block {
    Heading(String),
    Text(String),
    List(Vec<String>),
    /// Rows of cells; the first row is the head.
    Table(Vec<Vec<String>>),
}

/// What was written last: so that it can be added to, and written again in the same task without a question.
struct Written {
    task: u64,
    path: PathBuf,
    title: String,
    words: usize,
    blocks: Vec<Block>,
    /// The file as it was left. Different now: somebody else worked on it.
    print: [u8; 32],
}
static LAST: Mutex<Option<Written>> = Mutex::new(None);

/// There is a document that can be added to: "biraz uzat" names no paper.
pub(super) fn at_hand() -> bool {
    // (tests run side by side, and what one of them wrote is not there for the others)
    !cfg!(test) && LAST.guard().as_ref().is_some_and(|w| w.path.is_file())
}

fn print_of(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}
fn untouched(w: &Written) -> bool {
    std::fs::read(&w.path).is_ok_and(|b| print_of(&b) == w.print)
}

// ---- words as they are meant to be read ----

const HIGH: &[(char, char)] = &[('0', '⁰'), ('1', '¹'), ('2', '²'), ('3', '³'), ('4', '⁴'), ('5', '⁵'), ('6', '⁶'), ('7', '⁷'), ('8', '⁸'), ('9', '⁹'), ('+', '⁺'), ('-', '⁻'), ('−', '⁻'), ('=', '⁼'), ('(', '⁽'), (')', '⁾'), ('n', 'ⁿ'), ('i', 'ⁱ')];
const LOW: &[(char, char)] = &[('0', '₀'), ('1', '₁'), ('2', '₂'), ('3', '₃'), ('4', '₄'), ('5', '₅'), ('6', '₆'), ('7', '₇'), ('8', '₈'), ('9', '₉'), ('+', '₊'), ('-', '₋'), ('=', '₌'), ('(', '₍'), (')', '₎'), ('n', 'ₙ'), ('i', 'ᵢ'), ('x', 'ₓ')];
/// Signs a formula calls by name.
const SIGNS: &[(&str, &str)] = &[
    ("rightarrow", "→"), ("longrightarrow", "→"), ("to", "→"), ("leftarrow", "←"), ("leftrightarrow", "↔"), ("rightleftharpoons", "⇌"), ("Rightarrow", "⇒"), ("times", "×"), ("cdot", "·"), ("div", "÷"), ("pm", "±"), ("approx", "≈"), ("neq", "≠"), ("ne", "≠"),
    ("leq", "≤"), ("le", "≤"), ("geq", "≥"), ("ge", "≥"), ("infty", "∞"), ("degree", "°"), ("circ", "°"), ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("Delta", "Δ"), ("epsilon", "ε"), ("theta", "θ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"),
    ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("Sigma", "Σ"), ("sum", "Σ"), ("tau", "τ"), ("phi", "φ"), ("omega", "ω"), ("Omega", "Ω"), ("int", "∫"), ("partial", "∂"), ("in", "∈"), ("ldots", "…"), ("dots", "…"), ("quad", " "), ("left", ""), ("right", ""), ("displaystyle", ""),
];

/// `s` raised or lowered, when there is a sign for every letter of it.
fn moved(s: &str, up: bool) -> String {
    if s == "°" {
        return s.into();
    }
    let signs = if up { HIGH } else { LOW };
    let all: Option<String> = s.chars().map(|c| signs.iter().find(|x| x.0 == c).map(|x| x.1)).collect();
    all.unwrap_or_else(|| if s.chars().count() > 1 { format!("{}({s})", if up { '^' } else { '_' }) } else { format!("{}{s}", if up { '^' } else { '_' }) })
}

/// The next piece of a formula: what stands in braces, a named sign, or one letter.
fn piece(c: &[char], i: &mut usize, deep: usize) -> String {
    match c.get(*i) {
        Some('{') => {
            let (from, mut open) = (*i + 1, 0);
            while let Some(x) = c.get(*i) {
                *i += 1;
                open += match x { '{' => 1, '}' => -1, _ => 0 };
                if open == 0 {
                    return formula(&c[from..*i - 1], deep + 1);
                }
            }
            formula(&c[from..], deep + 1)
        }
        Some('\\') => named(c, i, deep),
        Some(x) => {
            *i += 1;
            x.to_string()
        }
        None => String::new(),
    }
}
/// `\name` and what belongs to it.
fn named(c: &[char], i: &mut usize, deep: usize) -> String {
    *i += 1;
    let from = *i;
    while c.get(*i).is_some_and(char::is_ascii_alphabetic) {
        *i += 1;
    }
    let name: String = c[from..*i].iter().collect();
    match name.as_str() {
        // "\," "\;" "\ " are gaps, "\%" "\$" "\_" the sign itself
        "" => {
            let x = c.get(*i).copied();
            *i += usize::from(x.is_some());
            match x { Some(',' | ';' | ':' | ' ' | '\\') => " ".into(), Some('!' | '(' | ')' | '[' | ']') | None => String::new(), Some(x) => x.to_string() }
        }
        "text" | "mathrm" | "mathbf" | "mathit" | "textbf" | "textit" | "operatorname" | "boxed" | "vec" | "bar" | "overline" => piece(c, i, deep),
        // chemistry: the numbers behind a letter are low
        "ce" => {
            let mut before = ' ';
            piece(c, i, deep).replace("->", "→").chars().map(|x| {
                let low = x.is_ascii_digit() && (before.is_alphabetic() || before == ')' || LOW.iter().any(|l| l.1 == before));
                before = if low { LOW.iter().find(|l| l.0 == x).map_or(x, |l| l.1) } else { x };
                before
            }).collect()
        }
        "frac" | "dfrac" | "tfrac" => {
            let one = |s: String| if s.chars().count() > 1 && !s.chars().all(char::is_alphanumeric) { format!("({s})") } else { s };
            let up = one(piece(c, i, deep));
            format!("{up}/{}", one(piece(c, i, deep)))
        }
        "sqrt" => {
            let s = piece(c, i, deep);
            if s.chars().count() > 1 { format!("√({s})") } else { format!("√{s}") }
        }
        "xrightarrow" => {
            let over = piece(c, i, deep);
            if over.trim().is_empty() { "→".into() } else { format!("→ ({}) ", over.trim()) }
        }
        n => {
            // the gap behind a name only ends it
            SIGNS.iter().find(|x| x.0 == n).map_or_else(|| n.to_string(), |x| x.1.to_string())
        }
    }
}
/// A formula in plain letters: `\text{H}^+` is H⁺, `CO_2` is CO₂.
fn formula(c: &[char], deep: usize) -> String {
    if deep > 20 {
        return c.iter().collect();
    }
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        match c[i] {
            '^' | '_' if i + 1 < c.len() => {
                let up = c[i] == '^';
                i += 1;
                out.push_str(&moved(&piece(c, &mut i, deep), up));
            }
            '{' | '\\' => out.push_str(&piece(c, &mut i, deep)),
            '}' | '$' => i += 1,
            x => {
                out.push(x);
                i += 1;
            }
        }
    }
    out
}

/// Where the formula that starts with the `$` at `i` ends. A sum of money is none: "5$ ve 10$", "$5 and $10".
fn closed(c: &[char], i: usize) -> Option<usize> {
    let first = *c.get(i + 1)?;
    if first.is_whitespace() || i.checked_sub(1).is_some_and(|b| c[b].is_alphanumeric()) {
        return None;
    }
    let end = (i + 1..c.len()).take_while(|j| c[*j] != '\n').find(|j| c[*j] == '$')?;
    (end > i + 1 && !c[end - 1].is_whitespace() && !c.get(end + 1).is_some_and(char::is_ascii_digit)).then_some(end)
}

/// One line without the signs of other formats, which Word would show as they are: `$\text{H}^+$`, `**bold**`, `` `code` ``.
fn plain(line: &str) -> String {
    // signs that no XML file may hold would make the whole document unreadable
    let c: Vec<char> = line.chars().filter(|x| !x.is_control() && !matches!(x, '\u{FFFE}' | '\u{FFFF}') || *x == '\t').collect();
    let starts = |i: usize, s: &str| s.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if starts(i, "$$") {
            i += 2;
            if let Some(end) = (i..c.len()).find(|j| starts(*j, "$$")) {
                out.push_str(&formula(&c[i..end], 0));
                i = end + 2;
            }
        } else if let Some(end) = (c[i] == '$').then(|| closed(&c, i)).flatten() {
            out.push_str(&formula(&c[i + 1..end], 0));
            i = end + 1;
        } else if let Some(end) = (starts(i, "\\(")).then(|| (i + 2..c.len()).find(|j| starts(*j, "\\)"))).flatten() {
            out.push_str(&formula(&c[i + 2..end], 0));
            i = end + 2;
        } else if ["\\text{", "\\mathrm{", "\\ce{", "\\frac{", "\\textbf{", "\\sqrt{"].iter().any(|s| starts(i, s)) {
            out.push_str(&named(&c, &mut i, 0));
            // "\text{H}^+": what hangs on it belongs to it
            while matches!(c.get(i), Some('^' | '_')) && i + 1 < c.len() {
                let up = c[i] == '^';
                i += 1;
                out.push_str(&moved(&piece(&c, &mut i, 0), up));
            }
        } else if starts(i, "**") {
            i += 2;
        } else if c[i] == '`' {
            i += 1;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").trim().to_string()
}

// ---- what the model gave ----

/// Lists and objects come as they are, or as text with JSON in it (the XML call form, small models).
fn list_of(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(l) => l.clone(),
        Value::String(s) => match serde_json::from_str(s) {
            Ok(Value::Array(l)) => l,
            Ok(o @ Value::Object(_)) => vec![o],
            _ => Vec::new(),
        },
        Value::Object(_) => vec![v.clone()],
        _ => Vec::new(),
    }
}
fn said(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Object(o) => o.get("text").map(said).unwrap_or_default(),
        v => v.to_string(),
    }
}

/// Text as paragraphs; what is marked in it as a heading or a point of a list becomes one.
fn paragraphs(text: &str, out: &mut Vec<Block>) {
    let mut in_list = false;
    for line in text.lines().map(str::trim) {
        let point = ["- ", "* ", "• "].iter().find_map(|m| line.strip_prefix(m));
        let head = line.trim_start_matches('#');
        let block = if line.len() > head.len() && head.starts_with(' ') {
            Block::Heading(plain(head))
        } else if let Some(p) = point {
            match out.last_mut() {
                Some(Block::List(l)) if in_list => {
                    l.push(plain(p));
                    continue;
                }
                _ => Block::List(vec![plain(p)]),
            }
        } else {
            Block::Text(plain(line))
        };
        in_list = matches!(block, Block::List(_));
        if !matches!(&block, Block::Heading(t) | Block::Text(t) if t.is_empty()) {
            out.push(block);
        }
    }
}

fn blocks_of(v: &Value) -> Vec<Block> {
    let mut out = Vec::new();
    for b in list_of(v) {
        let text = b.get("text").map(said).unwrap_or_else(|| if b.is_string() { said(&b) } else { String::new() });
        let items: Vec<String> = b.get("items").map(list_of).unwrap_or_default().iter().map(|i| plain(&said(i).replace('\n', " "))).filter(|i| !i.is_empty()).collect();
        let rows: Vec<Vec<String>> = b.get("rows").map(list_of).unwrap_or_default().iter().map(|r| list_of(r).iter().map(|c| plain(&said(c).replace('\n', " "))).collect::<Vec<_>>()).filter(|r| r.iter().any(|c| !c.is_empty())).collect();
        match s(&b, "kind") {
            "heading" => {
                let t = plain(text.trim().trim_start_matches('#').lines().next().unwrap_or(""));
                if !t.is_empty() {
                    out.push(Block::Heading(t));
                }
            }
            _ => paragraphs(&text, &mut out),
        }
        // whatever the kind says: nothing that was given is lost
        if !items.is_empty() {
            out.push(Block::List(items));
        }
        if !rows.is_empty() {
            out.push(Block::Table(rows));
        }
    }
    out
}

fn words_in(blocks: &[Block]) -> usize {
    let n = |s: &String| s.split_whitespace().count();
    blocks.iter().map(|b| match b { Block::Heading(t) | Block::Text(t) => n(t), Block::List(l) => l.iter().map(n).sum(), Block::Table(_) => 0 }).sum()
}
fn headings(blocks: &[Block]) -> Vec<&str> {
    blocks.iter().filter_map(|b| if let Block::Heading(t) = b { Some(t.as_str()) } else { None }).collect()
}

// ---- the file ----

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn para(style: &str, text: &str) -> String {
    let style = if style.is_empty() { String::new() } else { format!(r#"<w:pPr><w:pStyle w:val="{style}"/></w:pPr>"#) };
    format!(r#"<w:p>{style}<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#, xml(text))
}
/// The width of the text on an A4 page with 2.5 cm around it, in twentieths of a point.
const WIDE: usize = 9070;

fn table(rows: &[Vec<String>]) -> String {
    // Word takes no more than 63 columns
    let n = rows.iter().map(Vec::len).max().unwrap_or(1).clamp(1, 63);
    let w = WIDE / n;
    let mut x = format!(r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="{}" w:type="dxa"/><w:tblLook w:val="0420" w:firstRow="1" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>{}</w:tblGrid>"#, w * n, format!(r#"<w:gridCol w:w="{w}"/>"#).repeat(n));
    for (i, r) in rows.iter().enumerate() {
        x.push_str(if i == 0 { "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "<w:tr><w:trPr><w:cantSplit/></w:trPr>" });
        for c in 0..n {
            let shade = if i == 0 { r#"<w:shd w:val="clear" w:color="auto" w:fill="EDEDED"/>"# } else { "" };
            x.push_str(&format!(r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/>{shade}</w:tcPr>{}</w:tc>"#, para(if i == 0 { "TableHead" } else { "TableText" }, r.get(c).map_or("", String::as_str))));
        }
        x.push_str("</w:tr>");
    }
    // without a paragraph behind it two tables become one, and nothing can be written under the last
    x + r#"</w:tbl><w:p><w:pPr><w:spacing w:after="80" w:line="240" w:lineRule="auto"/></w:pPr></w:p>"#
}

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn styles(turkish: bool) -> String {
    let lang = if turkish { r#"<w:lang w:val="tr-TR"/>"# } else { "" };
    let style = |id: &str, name: &str, more: &str, p: &str, r: &str| format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/>{more}<w:qFormat/><w:pPr>{p}</w:pPr><w:rPr>{r}</w:rPr></w:style>"#);
    let line = |side: &str| format!(r#"<w:{side} w:val="single" w:sz="4" w:space="0" w:color="A6A6A6"/>"#);
    [
        format!(r#"{HEAD}<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/>{lang}</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#),
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#.into(),
        style("Title", "Title", r#"<w:next w:val="Normal"/>"#, r#"<w:keepNext/><w:spacing w:after="240" w:line="240" w:lineRule="auto"/><w:contextualSpacing/>"#, r#"<w:b/><w:sz w:val="44"/><w:szCs w:val="44"/>"#),
        style("Heading1", "heading 1", r#"<w:next w:val="Normal"/>"#, r#"<w:keepNext/><w:keepLines/><w:spacing w:before="320" w:after="120" w:line="240" w:lineRule="auto"/><w:outlineLvl w:val="0"/>"#, r#"<w:b/><w:sz w:val="30"/><w:szCs w:val="30"/>"#),
        style("ListBullet", "List Bullet", "", r#"<w:numPr><w:numId w:val="1"/></w:numPr><w:spacing w:after="60"/><w:ind w:left="567" w:hanging="283"/>"#, ""),
        style("TableText", "Table Text", "", r#"<w:spacing w:before="40" w:after="40" w:line="240" w:lineRule="auto"/>"#, ""),
        style("TableHead", "Table Head", "", r#"<w:keepNext/><w:spacing w:before="40" w:after="40" w:line="240" w:lineRule="auto"/>"#, "<w:b/>"),
        format!(r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:tblPr><w:tblBorders>{}</w:tblBorders></w:tblPr></w:style></w:styles>"#, ["top", "left", "bottom", "right", "insideH", "insideV"].map(line).concat()),
    ]
    .concat()
}

fn docx(title: &str, blocks: &[Block]) -> Result<Vec<u8>, String> {
    let mut body = if title.is_empty() { String::new() } else { para("Title", title) };
    for b in blocks {
        match b {
            Block::Heading(t) => body.push_str(&para("Heading1", t)),
            Block::Text(t) => body.push_str(&para("", t)),
            // the points stand close together, what follows them does not
            Block::List(l) => l.iter().enumerate().for_each(|(i, t)| {
                let p = para("ListBullet", t);
                body.push_str(&if i + 1 == l.len() { p.replacen("</w:pPr>", r#"<w:spacing w:after="160"/></w:pPr>"#, 1) } else { p });
            }),
            Block::Table(r) => body.push_str(&table(r)),
        }
    }
    let turkish = body.contains(['ğ', 'Ğ', 'ı', 'İ', 'ş', 'Ş']);
    const PK: &str = "http://schemas.openxmlformats.org/package/2006";
    const OFF: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let parts = [
        ("[Content_Types].xml", format!(r#"{HEAD}<Types xmlns="{PK}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="{CT}.numbering+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#)),
        ("_rels/.rels", format!(r#"{HEAD}<Relationships xmlns="{PK}/relationships"><Relationship Id="rId1" Type="{OFF}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="{PK}/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#)),
        ("docProps/core.xml", format!(r#"{HEAD}<cp:coreProperties xmlns:cp="{PK}/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title></cp:coreProperties>"#, xml(title))),
        ("word/_rels/document.xml.rels", format!(r#"{HEAD}<Relationships xmlns="{PK}/relationships"><Relationship Id="rId1" Type="{OFF}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{OFF}/numbering" Target="numbering.xml"/></Relationships>"#)),
        ("word/numbering.xml", format!(r#"{HEAD}<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="567" w:hanging="283"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#)),
        ("word/styles.xml", styles(turkish)),
        ("word/document.xml", format!(r#"{HEAD}<w:document xmlns:w="{W}"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1418" w:right="1418" w:bottom="1418" w:left="1418" w:header="709" w:footer="709" w:gutter="0"/></w:sectPr></w:body></w:document>"#)),
    ];
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, text) in parts {
        z.start_file(name, o).map_err(|e| e.to_string())?;
        z.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

// ---- the tools ----

/// The bytes put in place at once: a file that Word holds open, or a full disk, leaves what was there as it was.
pub(super) fn put(p: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let half = p.with_file_name(format!("~{}-{}.tmp", std::process::id(), crate::notes::now()));
    let r = std::fs::write(&half, bytes).and_then(|()| std::fs::rename(&half, p));
    r.map_err(|e| {
        let _ = std::fs::remove_file(&half);
        match e.raw_os_error() {
            Some(5 | 32) => t(
                &format!("{} yazılamadı: başka bir programda açık olabilir ya da bu klasöre yazma izni yok.", p.display()),
                &format!("{} could not be written: it may be open in another program, or this folder cannot be written to.", p.display()),
            ),
            _ => e.to_string(),
        }
    })
}

/// `ödev` is `ödev.docx`: another ending would not open in Word.
fn word_path(raw: &str) -> Result<PathBuf, String> {
    let p = path(raw)?;
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let low = name.to_lowercase();
    Ok(if low.ends_with(".docx") { p } else { p.with_file_name(format!("{}.docx", if low.ends_with(".doc") { &name[..name.len() - 4] } else { &name })) })
}

fn told(p: &Path, blocks: &[Block], wanted: usize) -> String {
    let (n, tables) = (words_in(blocks), blocks.iter().filter(|b| matches!(b, Block::Table(_))).count());
    let short = if n * 100 < wanted * 85 { format!("TOO SHORT: {n} words, {wanted} were wanted. Add about {} more words with word_add, do not write it all again. ", wanted - n) } else { String::new() };
    let heads = headings(blocks);
    format!("{short}Saved: {}. {n} words, {tables} tables, headings: {}. The user sees a card to open it with.", p.display(), if heads.is_empty() { "none".into() } else { heads.join(" / ") })
}

pub(super) fn word_write(call_id: &str, a: &Value) -> Result<String, String> {
    const NAME: &str = "word_write";
    let p = word_path(s(a, "path"))?;
    if p.is_dir() {
        return Err(t("Bu bir klasör.", "That is a folder."));
    }
    let blocks = blocks_of(&a["blocks"]);
    if blocks.is_empty() {
        return Err("blocks is empty: give the document's parts, for example [{\"kind\":\"heading\",\"text\":\"…\"},{\"kind\":\"text\",\"text\":\"…\"}]".into());
    }
    let title = plain(&s(a, "title").replace('\n', " "));
    let task = crate::undo::task();
    // written in this very task and left alone since: that is still the same work
    let own = LAST.guard().as_ref().is_some_and(|w| w.task == task && w.path == p && untouched(w));
    if (p.exists() && !own) || runs_on_its_own(&p) {
        ask(call_id, NAME, a)?;
    }
    let undo = before(&p, own);
    let bytes = docx(&title, &blocks)?;
    put(&p, &bytes)?;
    noted(NAME, a, undo, &p);
    let words = n(a, "words").unwrap_or(0.).clamp(0., 100_000.) as usize;
    let r = told(&p, &blocks, words);
    *LAST.guard() = Some(Written { task, path: p, title, words, blocks, print: print_of(&bytes) });
    Ok(r)
}

/// How the file is put back. None: it is this task's own, and how to undo that is written down already.
fn before(p: &Path, own: bool) -> Option<crate::undo::Op> {
    if own {
        None
    } else if p.exists() {
        crate::undo::backup(p).map(|backup| crate::undo::Op::Overwrote { path: p.into(), backup })
    } else {
        Some(crate::undo::Op::Created { path: crate::undo::first_missing(p).unwrap_or_else(|| p.into()) })
    }
}
fn noted(name: &str, a: &Value, undo: Option<crate::undo::Op>, p: &Path) {
    if let Some(op) = undo {
        crate::undo::record(&describe(name, a).0, op);
    }
    crate::cards::file(p);
}

pub(super) fn word_add(call_id: &str, a: &Value) -> Result<String, String> {
    const NAME: &str = "word_add";
    let p = word_path(s(a, "path"))?;
    let mut g = LAST.guard();
    let Some(w) = g.as_mut().filter(|w| w.path == p) else {
        return Err("Only a document you have just written with word_write can be added to. Write it first.".into());
    };
    if !untouched(w) {
        return Err(t("Bu belge sen yazdıktan sonra değişmiş ya da taşınmış; kullanıcının değişikliği ezilmesin diye dokunulmadı.", "The document was changed or moved after you wrote it; it was left alone so that the user's changes are not lost."));
    }
    let mut blocks = w.blocks.clone();
    let mut any = false;
    for x in list_of(&a["add"]) {
        let mut new = Vec::new();
        paragraphs(&x.get("text").map(said).unwrap_or_default(), &mut new);
        if new.is_empty() {
            continue;
        }
        let head = plain(s(&x, "heading").trim_start_matches('#'));
        let at = if head.is_empty() && headings(&blocks).is_empty() {
            blocks.len()
        } else {
            let Some(i) = blocks.iter().position(|b| matches!(b, Block::Heading(t) if t.fold().trim() == head.fold().trim())) else {
                return Err(format!("No heading “{head}”. There are: {}", headings(&blocks).join(" / ")));
            };
            blocks[i + 1..].iter().position(|b| matches!(b, Block::Heading(_))).map_or(blocks.len(), |k| i + 1 + k)
        };
        blocks.splice(at..at, new);
        any = true;
    }
    if !any {
        return Err("add is empty: give [{\"heading\":\"…\",\"text\":\"…\"}]".into());
    }
    if runs_on_its_own(&p) {
        drop(g);
        ask(call_id, NAME, a)?;
        g = LAST.guard();
    }
    let Some(w) = g.as_mut().filter(|w| w.path == p) else { return Err("Write it first with word_write.".into()) };
    let task = crate::undo::task();
    let undo = before(&p, w.task == task);
    let bytes = docx(&w.title, &blocks)?;
    put(&p, &bytes)?;
    (w.blocks, w.print, w.task) = (blocks, print_of(&bytes), task);
    let r = told(&p, &w.blocks, w.words);
    drop(g);
    noted(NAME, a, undo, &p);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-paper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn part(bytes: &[u8], name: &str) -> String {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
        s
    }

    #[test]
    fn signs_of_other_formats_become_plain_words() {
        for (given, want) in [
            (r"$\text{H}^+$ iyonları", "H⁺ iyonları"),
            (r"$6CO_2 + 6H_2O \rightarrow C_6H_{12}O_6 + 6O_2$", "6CO₂ + 6H₂O → C₆H₁₂O₆ + 6O₂"),
            (r"\ce{Ca(OH)2} ile \text{Na}^+", "Ca(OH)₂ ile Na⁺"),
            (r"$$E = mc^2$$", "E = mc²"),
            (r"\(\frac{a+b}{2}\) ve $\sqrt{x}$, $25^\circ$", "(a+b)/2 ve √x, 25°"),
            ("**Kalın** ve `kod`", "Kalın ve kod"),
            // money, a folder and a language are none of these
            ("5$ ve 10$ verdim, $5 and $10", "5$ ve 10$ verdim, $5 and $10"),
            (r"C:\text\times ve C# ile a_b", r"C:\text\times ve C# ile a_b"),
            ("2 * 3 = 6", "2 * 3 = 6"),
            // never finished
            (r"$\text{H", r"$H"),
            ("a\u{0}b\u{8}c", "abc"),
        ] {
            assert_eq!(plain(given), want, "{given}");
        }
        assert!(plain(&format!("${}x$", "\\text{".repeat(5000))).len() < 40_000);
    }

    #[test]
    fn what_a_model_gives_is_taken_in_every_shape() {
        let h = |t: &str| Block::Heading(t.into());
        let p = |t: &str| Block::Text(t.into());
        let l = |t: &[&str]| Block::List(t.iter().map(|x| x.to_string()).collect());
        let right = json!([{"kind": "heading", "text": "Giriş"}, {"kind": "text", "text": "Bir.\n\nİki."}, {"kind": "list", "items": ["a", "b"]}, {"kind": "table", "rows": [["Ad", "Yaş"], ["Ece", 12]]}]);
        let want = vec![h("Giriş"), p("Bir."), p("İki."), l(&["a", "b"]), Block::Table(vec![vec!["Ad".into(), "Yaş".into()], vec!["Ece".into(), "12".into()]])];
        assert_eq!(blocks_of(&right), want);
        assert_eq!(blocks_of(&Value::String(right.to_string())), want, "as text with JSON in it");
        assert_eq!(blocks_of(&json!([{"kind": "text", "text": "## Sonuç\nBitti.\n- bir\n- iki\nSon."}])), [h("Sonuç"), p("Bitti."), l(&["bir", "iki"]), p("Son.")]);
        assert_eq!(blocks_of(&json!([{"kind": "list", "text": "- bir\n- iki"}, {"kind": "heading", "text": ""}, {"kind": "table", "rows": [["", ""]]}, "düz yazı"])), [l(&["bir", "iki"]), p("düz yazı")]);
        assert!(blocks_of(&json!("bozuk [")).is_empty() && blocks_of(&Value::Null).is_empty());
    }

    #[test]
    fn a_document_has_words_own_styles_and_nothing_breaks_it() {
        let b = blocks_of(&json!([{"kind": "heading", "text": "Işık & <gölge>"}, {"kind": "text", "text": "\"ğüşıöç İ\""}, {"kind": "table", "rows": [["A", "B", "C"], ["1"]]}, {"kind": "table", "rows": [["D"]]}, {"kind": "list", "items": ["x"]}]));
        let d = docx("Ödev", &b).unwrap();
        let doc = part(&d, "word/document.xml");
        for w in [r#"<w:pStyle w:val="Title"/>"#, r#"<w:pStyle w:val="Heading1"/>"#, r#"<w:pStyle w:val="ListBullet"/>"#, "Işık &amp; &lt;gölge&gt;", "ğüşıöç İ", "<w:tblHeader/>"] {
            assert!(doc.contains(w), "{w}");
        }
        assert_eq!((doc.matches("<w:tc>").count(), doc.matches("</w:tbl><w:p>").count()), (7, 2), "every row has all its cells, and tables stay apart");
        let st = part(&d, "word/styles.xml");
        assert!(st.contains("tr-TR"));
        // every style that is used is there
        for u in doc.split(r#"Style w:val=""#).skip(1).map(|x| x.split('"').next().unwrap()) {
            assert!(st.contains(&format!(r#"w:styleId="{u}""#)), "{u}");
        }
        assert!(!part(&docx("Homework", &blocks_of(&json!(["Plain words."]))).unwrap(), "word/styles.xml").contains("tr-TR"));
    }

    #[test]
    fn a_text_that_is_too_short_is_added_to_and_what_somebody_changed_is_left_alone() {
        let _u = crate::undo::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let d = room("add");
        let say = |k: &str| d.join(k).to_string_lossy().into_owned();
        crate::undo::begin("ödev");
        let a = json!({"path": say("ödev ışık"), "title": "Fotosentez", "words": 20, "blocks": [{"kind": "heading", "text": "Giriş"}, {"kind": "text", "text": "Bitkiler ışığı kullanır."}, {"kind": "heading", "text": "İki"}, {"kind": "text", "text": "Son söz."}]});
        let r = run("t", "word_write", &a).unwrap();
        let f = d.join("ödev ışık.docx");
        assert!(f.is_file() && r.starts_with("TOO SHORT: 7 words, 20 were wanted. Add about 13") && r.contains("Giriş / İki"), "{r}");
        // under its heading, however it is written
        let r = run("t", "word_add", &json!({"path": f.to_string_lossy(), "add": [{"heading": "GİRİŞ", "text": "On iki yeni sözcük buraya gelir ve metin böylece yeterince uzun olur artık."}]})).unwrap();
        assert!(r.starts_with("Saved") && r.contains("20 words"), "{r}");
        let doc = part(&std::fs::read(&f).unwrap(), "word/document.xml");
        assert!(doc.find("On iki yeni").unwrap() < doc.find(">İki<").unwrap() && doc.find("On iki yeni").unwrap() > doc.find("Bitkiler").unwrap());
        let e = run("t", "word_add", &json!({"path": f.to_string_lossy(), "add": [{"heading": "Yok", "text": "x"}]})).unwrap_err();
        assert!(e.contains("Giriş / İki"), "{e}");
        // the same task writes its own file again without a question
        run("t", "word_write", &a).unwrap();
        // someone worked on it: neither tool touches it
        std::fs::write(&f, b"mine").unwrap();
        assert!(run("t", "word_add", &json!({"path": f.to_string_lossy(), "add": [{"heading": "Giriş", "text": "x"}]})).is_err());
        assert!(run("t", "word_write", &a).is_err(), "asked, and nobody said yes");
        assert_eq!(std::fs::read(&f).unwrap(), b"mine");
        // nothing half is left behind
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        assert!(run("t", "word_write", &json!({"path": say("boş"), "title": "x", "words": 0, "blocks": []})).is_err() && !d.join("boş.docx").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_is_held_open_stays_as_it_was() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = room("held");
        let f = d.join("a.docx");
        std::fs::write(&f, b"old").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&f).unwrap();
        let e = put(&f, b"new").unwrap_err();
        assert!(e.contains(&t("başka bir programda açık", "open in another program")), "{e}");
        drop(held);
        assert_eq!((std::fs::read(&f).unwrap(), std::fs::read_dir(&d).unwrap().count()), (b"old".to_vec(), 1));
        put(&f, b"new").unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A document with everything in it, to look at in Word: FOOLMOON_PAPER is where it goes.
    #[test]
    #[ignore]
    fn a_document_to_look_at() {
        let to = PathBuf::from(std::env::var("FOOLMOON_PAPER").unwrap());
        let long = "Fotosentez, bitkilerin ışık enerjisini kimyasal enerjiye çevirdiği olaydır. ".repeat(12);
        let b = blocks_of(&json!([{"kind": "heading", "text": "Giriş"}, {"kind": "text", "text": long}, {"kind": "text", "text": r"Denklem: $6CO_2 + 6H_2O \rightarrow C_6H_{12}O_6 + 6O_2$ & <ğüşıöçİ>"},
            {"kind": "heading", "text": "Evreler"}, {"kind": "list", "items": ["Işığa bağlı evre", long, "Işıktan bağımsız evre"]}, {"kind": "table", "rows": [["Özellik", "Işığa bağlı", "Işıktan bağımsız"], ["Yer", "Tilakoit", "Stroma"], ["Ürün", "ATP, NADPH", "Glikoz"]]},
            {"kind": "table", "rows": [["Tek"], [long]]}, {"kind": "heading", "text": "Sonuç"}, {"kind": "text", "text": long}]));
        std::fs::write(to, docx("Fotosentez", &b).unwrap()).unwrap();
    }
}
