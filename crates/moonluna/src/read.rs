//! Turns the model's numbers into an answer: the jobs in order, the words each is about, and how sure all of it is.
//! The same as `read` in model/common.py, which the model was taught and marked with.

use crate::math::{self, soft, Pool};
use crate::words::Piece;
use crate::{sum, Answer, Job, Labels, Model, Own, Part};

/// Free words: where they begin and end is not as plain as with a name.
fn free(kind: &str) -> bool {
    matches!(kind, "text" | "query" | "event" | "act" | "value")
}

/// Jobs that come to the same: "open Spotify" is right for one that runs and one that does not, and the app looks whether a name is
/// a program, a game or a site. A doubt between two of these is none.
const KIN: [(&str, &str); 4] = [("app.open", "app.focus"), ("app.open", "game.start"), ("app.open", "web.open"), ("web.search", "info.look_up")];

/// What "it" may stand for: the kinds of the last jobs' parts that fit a part, the best first.
fn fits(kind: &str) -> &'static [&'static str] {
    match kind {
        "app" => &["app"],
        "game" => &["game"],
        "person" => &["person"],
        "place" => &["place"],
        "folder" => &["folder", "text"],
        "file" => &["file", "query"],
        "query" => &["query", "song", "text"],
        "text" => &["text"],
        "tab" => &["tab", "site"],
        "timer" => &["timer", "text", "duration", "time"],
        "song" => &["song"],
        "site" => &["site", "tab"],
        "setting" => &["setting"],
        _ => &[],
    }
}

/// The last jobs as the model was taught to read them: "app close app Spotify ; volume step down".
pub fn past(before: &[Job]) -> String {
    if before.is_empty() {
        return "-".into();
    }
    let one = |j: &Job| {
        let mut s = j.id.replace(['.', '_', '/'], " ");
        for (n, p) in &j.parts {
            s.push_str(&format!(" {n} {}", p.text()));
        }
        s
    };
    before.iter().map(one).collect::<Vec<_>>().join(" ; ")
}

fn small(c: &[char]) -> String {
    c.iter().flat_map(|c| c.to_lowercase()).collect()
}
fn wordy(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Does the sentence point at something: "onu", "o sekmeyi", "that one"?
fn points(say: &[char]) -> bool {
    const ALL: &[&str] = &[
        "o", "onu", "onun", "ona", "onda", "bu", "bunu", "bunun", "buna", "şu", "şunu", "şunun", "şuna", "orayı", "oraya", "oranın", "orada", "orda", "burayı", "aynı", "bunlar", "bunları", "bunlari", "onlar", "onları", "onlari", "geri", //
        "it", "its", "that", "this", "them", "there", "same", "one", "those", "these", "again", "last",
    ];
    let w: Vec<String> = say.split(|c| !wordy(*c)).filter(|w| !w.is_empty()).map(small).collect();
    w.iter().any(|w| ALL.contains(&w.as_str()) || w.starts_with("sonuncu") || w.starts_with("demin")) || w.windows(2).any(|p| p[0] == "az" && p[1].starts_with("önceki"))
}

/// What a part that was not said stands for, out of the last jobs.
fn pointed(l: &Labels, say: &[char], before: &[Job], own: &Own) -> Option<String> {
    let kinds = fits(&own.kind);
    if kinds.is_empty() || l.parts[own.part] == "about" || !(own.must || matches!(own.kind.as_str(), "tab" | "timer" | "query" | "place") || points(say)) {
        return None;
    }
    for b in before.iter().rev() {
        // a folder just made is meant itself, not the one it was made in
        let kinds = if b.id == "folder.new" && own.kind == "folder" { &["text", "folder"][..] } else { kinds };
        let Some(c) = l.class(&b.id) else { continue };
        for k in kinds {
            for o in l.own[c].iter().filter(|o| o.kind == *k) {
                if let Some((_, p)) = b.parts.iter().find(|(n, _)| *n == l.parts[o.part]) {
                    return Some(p.text().to_string());
                }
            }
        }
    }
    None
}

/// The run of pieces that speaks most for a part, a doubtful one in the middle bridged.
fn run(score: &[f32]) -> Option<(usize, usize)> {
    let (mut best, mut at, mut sum, mut start) = (0.0, None, 0.0, 0);
    for (j, v) in score.iter().enumerate() {
        if sum <= 0.0 {
            (sum, start) = (0.0, j);
        }
        sum += v;
        if sum > best {
            (best, at) = (sum, Some((start, j)));
        }
    }
    at
}

/// The words of a part, from the pieces it was seen on.
fn said(say: &[char], mut a: usize, mut b: usize, kind: &str) -> String {
    let n = say.len();
    while a < b && say[a].is_whitespace() {
        a += 1;
    }
    while a > 0 && say[a - 1].is_alphanumeric() {
        a -= 1;
    }
    while b < n && say[b].is_alphanumeric() {
        b += 1;
    }
    if free(kind) {
        // what stands between quotation marks is said whole
        let opens = |i: usize| matches!(say[i], '\'' | '"' | '“' | '‘') && (i == 0 || say[i - 1].is_whitespace() || matches!(say[i - 1], ':' | ',' | '('));
        let shuts = |i: usize| matches!(say[i], '\'' | '"' | '”' | '’') && (i + 1 == n || !wordy(say[i + 1]));
        if let Some(o) = (0..n).rev().find(|i| *i <= a && opens(*i)).map(|i| i + 1) {
            let c = (0..n).find(|i| *i + 1 >= b && *i > o && shuts(*i));
            if let Some(c) = c {
                (a, b) = (o, c);
            }
        }
    }
    if kind == "folder" {
        b += folder(&say[b..]);
    }
    let edge = |c: char| " .,!?;:\"“”".contains(c);
    say[a.min(b)..b].iter().collect::<String>().trim_matches(edge).to_string()
}

/// "okul klasörüne", "the school folder": the name of a folder keeps the word itself. How many letters it takes.
fn folder(rest: &[char]) -> usize {
    let mut i = usize::from(rest.first().is_some_and(|c| matches!(c, '\'' | '’')));
    let gap = rest[i..].iter().take_while(|c| c.is_whitespace()).count();
    i += gap;
    let long = rest[i..].iter().take_while(|c| wordy(**c)).count();
    let w = small(&rest[i..i + long]);
    if gap > 0 && (w.starts_with("klasör") || w.starts_with("dizin") || w == "folder") {
        i + long
    } else {
        0
    }
}

pub fn answer(m: &Model, say: &[char], pieces: &[Piece], before: &[Job], x: &[f32], n: usize, pool: &Pool) -> Answer {
    let (d, l) = (m.dim, &m.labels);
    // three questions look over the whole sentence: which job is first, which second, which third
    let slots = m.slots;
    let q = m.look.on(&m.ask, slots, pool);
    let kv = m.look.on(x, n, pool);
    let h = d / m.look_heads;
    let root = 1.0 / (h as f32).sqrt();
    let mut seen = vec![0f32; slots * d];
    let mut at = vec![0f32; n];
    for s in 0..slots {
        for head in 0..m.look_heads {
            let r = head * h..(head + 1) * h;
            for (j, at) in at.iter_mut().enumerate() {
                *at = math::dot(&q[s * 3 * d..][r.clone()], &kv[j * 3 * d + d..][r.clone()]) * root;
            }
            soft(&mut at);
            for (j, at) in at.iter().enumerate() {
                seen[s * d..][r.clone()].iter_mut().zip(&kv[j * 3 * d + 2 * d..][r.clone()]).for_each(|(o, v)| *o += at * v);
            }
        }
    }
    let mut s = m.look_out.on(&seen, slots, pool);
    s.chunks_exact_mut(d).for_each(|row| math::add(row, &x[..d]));
    m.norm.on(&mut s);
    if slots > 1 {
        let next = m.chain.on(&s[..(slots - 1) * d], slots - 1, pool);
        math::add(&mut s[d..], &next);
    }
    let mut jobs = m.job.on(&s, slots, pool);

    // the pieces of the sentence itself
    let mine: Vec<usize> = (0..pieces.len()).filter(|i| pieces[*i].to > pieces[*i].from).collect();
    let (mut out, mut sure, mut word) = (Vec::new(), 1f32, 1f32);
    let mut dangerous = false;
    for (k, p) in jobs.chunks_exact_mut(l.classes.len()).enumerate() {
        soft(p);
        let (c, top) = p.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).expect("there are jobs");
        let name = l.classes[c].as_str();
        let kin = KIN.iter().filter_map(|(a, b)| if *a == name { Some(b) } else if *b == name { Some(a) } else { None });
        sure = sure.min(top + kin.filter_map(|k| l.class(k)).map(|k| p[k]).sum::<f32>()).min(1.0);
        if c == 0 {
            break;
        }
        dangerous |= l.danger[c];
        let mut key = vec![0f32; d];
        m.name.row(c, &mut key);
        math::add(&mut key, &s[k * d..(k + 1) * d]);
        let mut both = Vec::with_capacity(mine.len() * 3 * d);
        for i in &mine {
            let t = &x[(i + 1) * d..(i + 2) * d]; // the sentence's mark stands before it
            both.extend_from_slice(t);
            both.extend_from_slice(&key);
            both.extend(t.iter().zip(&key).map(|(a, b)| a * b));
        }
        let mut up = m.part_up.on(&both, mine.len(), pool);
        up.iter_mut().for_each(|v| *v = math::gelu(*v));
        let mut marks = m.part_down.on(&up, mine.len(), pool);
        let kinds = l.parts.len() + 1;
        let mut doubt = 1f32;
        for row in marks.chunks_exact_mut(kinds) {
            // only what this job can be told
            row.iter_mut().enumerate().filter(|(i, _)| *i > 0 && !l.own[c].iter().any(|o| o.part + 1 == *i)).for_each(|(_, v)| *v = -1e4);
            soft(row);
            doubt = doubt.min(row.iter().copied().fold(0.0, f32::max));
        }
        let mut parts: Vec<(String, Part)> = Vec::new();
        for o in &l.own[c] {
            let score: Vec<f32> = marks.chunks_exact(kinds).map(|r| r[o.part + 1].clamp(1e-4, 1.0 - 1e-4)).map(|p| (p / (1.0 - p)).ln()).collect();
            let more = if free(&o.kind) { m.bias } else { 0.0 };
            let Some((a, b)) = run(&score.iter().map(|v| v + more).collect::<Vec<_>>()) else { continue };
            if score[a..=b].iter().all(|v| *v <= 0.0) {
                continue;
            }
            let (from, to) = (pieces[mine[a]].from, pieces[mine[b]].to);
            let mut v = said(say, from, to, &o.kind);
            // a sum that can be worked out is what was meant, whole, and there is no doubt about its words
            if let Some(s) = (l.classes[c] == "info.sum").then(|| sum::find(say)).flatten().filter(|s| s.from < to && s.to > from) {
                v = say[s.from..s.to].iter().collect();
                doubt = 1.0;
            }
            if !v.is_empty() {
                parts.push((l.parts[o.part].clone(), Part::Said(v)));
            }
        }
        word = word.min(doubt);
        for o in &l.own[c] {
            let name = &l.parts[o.part];
            if !parts.iter().any(|(n, _)| n == name) {
                if let Some(v) = pointed(l, say, before, o) {
                    parts.push((name.clone(), Part::Ref(v)));
                } else if o.must {
                    sure = sure.min(0.3); // it has to ask
                }
            }
        }
        out.push(Job { id: l.classes[c].clone(), parts });
    }
    // every pack has its own line from where on it is sure; what can do harm has a higher one. 0.7 means both.
    let (raw, line) = (sure * word, if dangerous { m.danger_line } else { m.line });
    let sure = if raw < line { crate::SURE * raw / line } else { crate::SURE + (1.0 - crate::SURE) * (raw - line) / (1.0 - line) };
    Answer { jobs: out, sure }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Vec<char> {
        s.chars().collect()
    }
    fn words_of(s: &str, part: &str, kind: &str) -> String {
        let at = s.find(part).map(|b| s[..b].chars().count()).unwrap();
        said(&c(s), at, at + part.chars().count(), kind)
    }

    #[test]
    fn the_words_of_a_part_are_whole() {
        assert_eq!(words_of("Ece'ye yaz: yarın gelirim.", " yarın gel", "text"), "yarın gelirim");
        assert_eq!(words_of("open Firefox!", " Fire", "app"), "Firefox");
        assert_eq!(words_of("Tom, send him: 'Happy birthday, mate! See you' on Discord", "birthday", "text"), "Happy birthday, mate! See you");
        assert_eq!(words_of("Add 'pick up grandkids' art project from school' to the list", "art project", "text"), "pick up grandkids' art project from school");
        assert_eq!(words_of("write 'one' and then two", "two", "text"), "two");
    }

    #[test]
    fn a_folder_keeps_its_word() {
        assert_eq!(words_of("faturayı 2025 klasörüne taşı", "2025", "folder"), "2025 klasörüne");
        assert_eq!(words_of("move it to the school folder, please", "school", "folder"), "school folder");
        assert_eq!(words_of("open school folders", "school", "folder"), "school");
        assert_eq!(words_of("faturayı 2025 klasörüne taşı", "2025", "text"), "2025");
    }

    #[test]
    fn a_doubtful_word_in_the_middle_is_bridged() {
        assert_eq!(run(&[-3.0, 2.0, -0.5, 2.0, -4.0, 1.0]), Some((1, 3)));
        assert_eq!(run(&[-1.0, -2.0]), None);
    }

    #[test]
    fn what_points_at_something() {
        for s in ["Onu kapat", "o sekmeyi sil", "az önceki dosyayı aç", "close that one", "deminkini geri getir"] {
            assert!(points(&c(s)), "{s}");
        }
        for s in ["Spotify'ı kapat", "close Chrome", "az ses ver", "otomatik aç"] {
            assert!(!points(&c(s)), "{s}");
        }
    }

    #[test]
    fn the_last_jobs_as_the_model_reads_them() {
        let j = |id: &str, p: &[(&str, &str)]| Job { id: id.into(), parts: p.iter().map(|(n, v)| (n.to_string(), Part::Said(v.to_string()))).collect() };
        assert_eq!(past(&[]), "-");
        assert_eq!(past(&[j("app.close", &[("app", "Spotify")]), j("volume.step/down", &[])]), "app close app Spotify ; volume step down");
    }
}
