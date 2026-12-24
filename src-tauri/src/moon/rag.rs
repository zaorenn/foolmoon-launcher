//! Lightweight local notes & memory retrieval for compact (4B–9B) local models.
//! Finds up to 3 relevant short excerpts using Turkish-folded token overlap so the model
//! answers accurately without loading every note into context.

use crate::text::loose;

const MAX_SNIPPETS: usize = 3;
const MAX_TOTAL_CHARS: usize = 550;

fn tokens(s: &str) -> Vec<String> {
    loose(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3)
        .filter(|w| {
            !matches!(
                *w,
                "bir" | "veya" | "icin" | "ile" | "gibi" | "ama" | "fakat" | "daha" | "cok" | "olan"
                    | "bunu" | "sunu" | "onu" | "nasil" | "nedir" | "nerede" | "hangi" | "ne" | "mi"
                    | "the" | "and" | "for" | "with" | "that" | "this" | "from" | "about" | "what"
                    | "where" | "which" | "have" | "been" | "into" | "your"
            )
        })
        .map(str::to_string)
        .collect()
}

/// Scores candidate text entries against query tokens and returns the best formatted excerpts.
pub(super) fn pick_relevant(prompt: &str, entries: &[(String, String)]) -> Option<String> {
    let q = tokens(prompt);
    if q.is_empty() || entries.is_empty() {
        return None;
    }
    let mut scored: Vec<(usize, &str, &str)> = entries
        .iter()
        .filter_map(|(src, text)| {
            let clean = text.trim();
            if clean.is_empty() {
                return None;
            }
            let hay = loose(clean);
            let score: usize = q.iter().filter(|tok| hay.contains(tok.as_str())).count();
            (score > 0).then_some((score, src.as_str(), clean))
        })
        .collect();
    if scored.is_empty() {
        return None;
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.len().cmp(&b.2.len())));
    let mut out = String::new();
    for (_, src, text) in scored.into_iter().take(MAX_SNIPPETS) {
        let one: String = text.replace(['\r', '\n'], " ").chars().take(180).collect();
        let line = format!("- [{src}] {one}");
        if !out.is_empty() && out.chars().count() + 1 + line.chars().count() > MAX_TOTAL_CHARS {
            break;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&line);
    }
    (!out.is_empty()).then_some(out)
}

/// Retrieves relevant excerpts from local notes and saved memory for the active prompt.
pub(super) fn relevant_snippets(prompt: &str) -> Option<String> {
    if cfg!(test) || prompt.trim().chars().count() < 3 {
        return None;
    }
    let mut entries: Vec<(String, String)> = Vec::new();
    for n in crate::notes::notes().into_iter().take(60) {
        entries.push(("Note".into(), n.text));
    }
    for f in crate::memory::list().into_iter().filter(|f| f.kind != crate::memory::MEANT).take(60) {
        entries.push(("Memory".into(), f.text));
    }
    pick_relevant(prompt, &entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_turkish_folded_notes_and_respects_budget() {
        let entries = vec![
            ("Note".into(), "Pazartesi API anahtarı yenilenecek ve veritabanı tablosu kontrol edilecek.".into()),
            ("Memory".into(), "Toplantı notları genelde kısa maddeler halinde tutulur.".into()),
            ("Note".into(), "Alışveriş listesi: süt, kahve, ekmek.".into()),
        ];
        let hit = pick_relevant("API toplantı notları neydi?", &entries).unwrap();
        assert!(hit.contains("API anahtarı"));
        assert!(hit.contains("Toplantı notları"));
        assert!(!hit.contains("Alışveriş"));
        assert!(hit.chars().count() <= MAX_TOTAL_CHARS);
    }

    #[test]
    fn returns_none_when_no_overlap() {
        let entries = vec![("Note".into(), "Süt al".into())];
        assert!(pick_relevant("hava durumu ankara", &entries).is_none());
    }
}
