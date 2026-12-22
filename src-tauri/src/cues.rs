//! Soft cue sounds: dictation starting and ending, a question waiting, a file on the shelf, an
//! answer done; and the family's (Ay Sesleri): a download MoonGet finished, a focus session over, the messages that waited for it.
//! Made here once in memory and played by Windows, so they also sound from a window
//! that was never clicked (a web page may only start sound after a click).

use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const RATE: f32 = 22_050.0;
const CUES: [&str; 10] = ["start", "stop", "ask", "drop", "done", "got", "focus", "held", "ring", "calling"];
static MADE: [OnceLock<Vec<u8>>; 10] = [const { OnceLock::new() }; 10];

/// (frequency Hz, start s, length s)
fn notes(i: usize) -> &'static [(f32, f32, f32)] {
    match i {
        0 => &[(523.0, 0.0, 0.08), (784.0, 0.06, 0.12)],
        1 => &[(740.0, 0.0, 0.08), (494.0, 0.06, 0.14)],
        2 => &[(659.0, 0.0, 0.09), (659.0, 0.15, 0.11)],
        3 => &[(330.0, 0.0, 0.13)],
        // a file landed: an octave that opens
        5 => &[(440.0, 0.0, 0.1), (880.0, 0.05, 0.24)],
        // focus is over: three notes that come down and rest
        6 => &[(784.0, 0.0, 0.12), (659.0, 0.1, 0.12), (523.0, 0.2, 0.24)],
        // they waited for you: two light steps up
        7 => &[(587.0, 0.0, 0.08), (880.0, 0.09, 0.16)],
        // a friend calls: a small phrase that asks twice
        8 => &[(659.0, 0.0, 0.2), (784.0, 0.13, 0.2), (988.0, 0.26, 0.42), (784.0, 0.62, 0.2), (988.0, 0.75, 0.5)],
        // ringing at their end: one soft low note
        9 => &[(440.0, 0.0, 0.7), (554.0, 0.0, 0.7)],
        _ => &[(523.0, 0.0, 0.09), (659.0, 0.07, 0.09), (784.0, 0.14, 0.2)],
    }
}

/// Sine notes that rise in 12 ms and die away over their length, kept quiet.
fn samples(notes: &[(f32, f32, f32)]) -> Vec<i16> {
    let end = notes.iter().map(|n| n.1 + n.2).fold(0.0, f32::max) + 0.03;
    let mut s = vec![0f32; (end * RATE) as usize];
    for &(f, at, d) in notes {
        let a = (at * RATE) as usize;
        for i in 0..(d * RATE) as usize {
            let t = i as f32 / RATE;
            let env = (t / 0.012).min(1.0) * 0.001f32.powf(t / d);
            if let Some(v) = s.get_mut(a + i) {
                *v += (std::f32::consts::TAU * f * t).sin() * env;
            }
        }
    }
    s.iter().map(|v| (v.clamp(-1.0, 1.0) * 0.15 * i16::MAX as f32) as i16).collect()
}

/// Plays a cue; unknown names are ignored. Whether sounds are on is the caller's to check.
pub fn play(cue: &str) {
    let Some(i) = CUES.iter().position(|c| *c == cue) else { return };
    let wav = MADE[i].get_or_init(|| crate::focus::wav(&samples(notes(i))));
    // SND_MEMORY reads the bytes while it plays; they live in MADE for good
    unsafe {
        let _ = PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_are_short_and_quiet() {
        for (i, name) in CUES.iter().enumerate() {
            let s = samples(notes(i));
            let long = if matches!(*name, "ring" | "calling") { 1.4 } else { 0.5 };
            assert!(s.len() < (RATE * long) as usize, "{name} is too long");
            let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
            assert!(peak > 1000 && peak <= (0.15 * i16::MAX as f32) as u16 + 1, "{name} peaks at {peak}");
            // it ends in silence, so it does not click
            assert!(s.last().is_some_and(|v| v.unsigned_abs() < 50));
        }
    }
}
