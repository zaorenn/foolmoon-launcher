// "Bu şarkıyı indir", "download this video as mp3": what of the things in front of the user is meant, and where it is to be had.
//
// A song is the one that plays, whoever plays it; a video is the one on the page of the browser window that was used last
// (clicked last, or in front now). What only one of the two can be is looked for in the other when it is not there.

use crate::Lock;

/// What is to be downloaded.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// The song (or whatever else) that plays.
    Song,
    /// The video on the page that is open.
    Page,
    /// "Bunu indir": whichever of the two the user is at.
    This,
    /// By its name: "Tarkan Dudu şarkısını indir".
    Named(String),
    /// By its address: "https://youtu.be/… mp3 indir".
    Link(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grab {
    pub what: What,
    /// Only the sound, as MP3; otherwise the video, as MP4.
    pub audio: bool,
    /// Opened once it is there.
    pub open: bool,
}

const VERBS: &[&str] = &["indir", "indirir", "indirsene", "indirebilir", "indirin", "indiriver", "indirip", "indirelim", "indirsin"];
/// What may stand after the verb.
const TAIL: &[&str] = &["misin", "misiniz", "ver", "lutfen", "bana", "ve", "sonra", "hemen", "simdi", "moon", "ac", "acar", "acsana", "acabilir", "cal", "oynat", "baslat", "bitince", "inince"];
const OPENS: &[&str] = &["ac", "acar", "acsana", "acabilir", "cal", "oynat", "baslat", "open", "play"];
/// Words that tell nothing about what is meant, or only how it is wanted.
const FILL: &[&str] = &[
    "bana", "lutfen", "hemen", "simdi", "su", "an", "anda", "anki", "olan", "ki", "bir", "sadece", "yalniz", "yalnizca", "olarak", "halinde", "formatinda", "formatta", "yuksek", "kalite", "kalitede", "kaliteyle",
    "kalitesinde", "kaliteli", "iyi", "en", "son", "tam", "hd", "4k", "bilgisayara", "bilgisayarima", "bilgisayarda", "ya", "da", "hadi", "please", "can", "could", "you", "me", "for", "the", "as", "an", "a", "in", "best", "highest", "quality", "format", "only", "just",
    "now", "to", "my", "pc", "computer", "of", "file",
];
/// Words that point at what is there.
const POINT: &[&str] = &[
    "bu", "bunu", "bunun", "sunu", "sunun", "o", "onu", "onun", "calan", "calmakta", "acik", "ondeki", "odaktaki", "odaklandigim", "ekrandaki", "ekranda", "sayfadaki", "sayfada", "sekmedeki", "sekmede", "sitedeki", "tarayicidaki", "tarayicida", "youtube'daki",
    "youtubedaki", "izledigim", "dinledigim", "baktigim", "actigim", "tikladigim", "imlecteki", "this", "that", "it", "current", "currently", "playing", "open", "opened", "focused", "front", "i'm", "im", "i", "am", "is", "watching", "listening", "on", "screen", "here",
];
const SONG: &[&str] = &["sarki", "sarkiyi", "sarkinin", "sarkisini", "parca", "parcayi", "parcanin", "parcasini", "song", "song's", "track"];
const MUSIC: &[&str] = &["muzik", "muzigi", "muzigin", "muzigini", "music"];
const VIDEO: &[&str] = &["video", "videoyu", "videonun", "videosunu", "klip", "klibi", "klibin", "klibini", "clip", "video's"];
const PAGE: &[&str] = &["web", "websitesindeki", "internetteki", "sayfasindaki", "sayfasindan", "sitesindeki", "sitesinden", "sekmesindeki", "sekmesinden", "sayfadan", "sekmeden", "siteden", "sekme", "sekmeyi", "sekmenin", "sekmedekini", "sayfa", "sayfayi", "sayfanin", "sayfadakini", "tab", "page", "tab's", "page's", "browser", "browser's"];
const SOUND: &[&str] = &["sesini", "sesi", "ses", "sound", "audio"];
const MP3: &[&str] = &["mp3u", "mp3", "mp3'unu", "mp3unu", "mp3'u", "mp3e", "mp3'e", "em-pe-uc"];
const MP4: &[&str] = &["mp4u", "mp4", "mp4'unu", "mp4unu", "mp4'u"];
/// With one of these the words before it are a name: "Dudu şarkısını indir", "Dudu mp3 indir".
const NAMES: &[&str] = &["sarkisini", "parcasini", "muzigini", "videosunu", "klibini"];
/// Something else is to be downloaded, or turned down ("müziği yüzde yirmiye indir"), or sent somewhere.
const NOT_OURS: &[&str] = &["yuzde", "percent", "yariya", "seviye", "sesli", "dosya", "pdf", "uygulama", "oyun", "program", "surum", "guncelle", "link", "kitap", "resim", "resmi", "foto", "gorsel", "telefon", "phone", "altyazi", "subtitle", "playlist", "liste", "album", "app", "game", "photo", "picture", "image", "torrent", "model"];

/// What a sentence asks to be downloaded, when it is something that plays or is open, or a song or a video by its name. `t`: its
/// words, folded; `as_said`: the same words as they were said. Pure.
pub fn asked(t: &[String], as_said: &[String]) -> Option<Grab> {
    let is = |l: &[&str], w: &str| l.contains(&w);
    if t.len() > 16 || t.iter().any(|w| w.contains("://") || w.starts_with("www.") || NOT_OURS.iter().any(|n| w.starts_with(n))) {
        return None;
    }
    let (body, tail, english) = if let Some(i) = t.iter().position(|w| is(VERBS, w)) {
        (0..i, i + 1..t.len(), false)
    } else {
        let i = t.iter().position(|w| w == "download")?;
        if !t[..i].iter().all(|w| is(FILL, w) || w == "hey" || w == "moon") {
            return None;
        }
        // "… and open it", "… then play it"
        let cut = t.iter().rposition(|w| w == "and" || w == "then").filter(|c| *c > i && t[c + 1..].iter().all(|w| is(OPENS, w) || matches!(w.as_str(), "then" | "it" | "that"))).unwrap_or(t.len());
        (i + 1..cut, cut..t.len(), true)
    };
    let after = &t[tail];
    if !english && !after.iter().all(|w| is(TAIL, w)) {
        return None;
    }
    let open = after.iter().any(|w| is(OPENS, w));
    let has = |l: &[&str]| t[body.clone()].iter().any(|w| is(l, w));
    let (song, music, video, page, sound, mp3, mp4) = (has(SONG), has(MUSIC), has(VIDEO), has(PAGE), has(SOUND), has(MP3), has(MP4));
    let points = has(POINT);
    if !(song || music || video || page || mp3 || mp4 || points) {
        return None;
    }
    // "müziğin sesini indir" turns it down; "videonun sesini indir" does not
    if sound && !(video || page || mp3) && !english {
        return None;
    }
    let of_song = song && !(video && has(&["videosunu", "klibini"]));
    let audio = !mp4 && (mp3 || sound || of_song || (music && !song) || (song && !video));
    let known = |w: &str| [FILL, POINT, SONG, MUSIC, VIDEO, PAGE, SOUND, MP3, MP4].iter().any(|l| is(l, w));
    let rest: Vec<usize> = body.clone().filter(|i| !known(&t[*i])).collect();
    if rest.iter().all(|i| matches!(t[*i].as_str(), "from" | "in" | "off")) {
        let what = if song || (music && !video && !page) { What::Song } else if video || page { What::Page } else { What::This };
        return (what != What::This || points).then_some(Grab { what, audio, open });
    }
    // a name: all that stands before (or, in English, after) what it is
    let named = if english { song || video || mp3 || mp4 || music } else { has(NAMES) || mp3 || mp4 };
    if !named || points && has(&["bu", "calan", "acik", "bunun", "this"]) || rest.len() > 12 {
        return None;
    }
    let (from, to) = (*rest.first()?, *rest.last()?);
    let words: Vec<&str> = (from..=to).filter(|i| rest.contains(i) || ![MP3, MP4, NAMES, SOUND].iter().any(|l| is(l, &t[*i]))).filter_map(|i| as_said.get(i)).map(String::as_str).collect();
    // "Tarkan'ın Dudu", "Dudu'yu mp3": the endings are not part of the name
    let name = words.iter().map(|w| w.split_once('\'').filter(|(a, b)| !english && a.chars().count() > 2 && b.chars().count() < 4).map_or(*w, |(a, _)| a)).collect::<Vec<_>>().join(" ");
    let name = name.strip_prefix("by ").unwrap_or(&name).trim().to_string();
    (name.chars().count() > 1).then_some(Grab { what: What::Named(name), audio, open })
}

/// Sites that are for watching and listening: what is downloaded from an address there needs not be said.
const SITES: &[&str] = &["youtube.com", "youtu.be", "vimeo.com", "dailymotion.com", "soundcloud.com", "tiktok.com", "instagram.com", "twitter.com", "x.com", "twitch.tv", "facebook.com", "fb.watch", "reddit.com", "bandcamp.com"];

/// The same with the address in the sentence: it is that very one, and not a search for its letters. An address of something else (a
/// program, a picture) is left alone. Pure.
pub fn linked(text: &str) -> Option<Grab> {
    let is_link = |w: &&str| w.contains("://");
    let link = text.split_whitespace().find(is_link)?;
    if text.split_whitespace().filter(is_link).count() > 1 {
        return None;
    }
    let link = link.trim_start_matches(['"', '“', '(', '<']).split(['\'', '’', '"', '”', '>']).next()?.trim_end_matches([',', '.', '!', '?', ')', ';']);
    let host = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://"))?.split(['/', '?', '#']).next()?.to_lowercase();
    let t: Vec<String> = text.split_whitespace().filter(|w| !is_link(w)).map(|w| crate::intent::norm(w).trim_matches([',', '.', '?', '!', ':']).to_string()).filter(|w| !w.is_empty()).collect();
    let is = |l: &[&str], w: &String| l.contains(&w.as_str());
    let has = |l: &[&str]| t.iter().any(|w| is(l, w));
    if !(has(VERBS) || t.iter().any(|w| w == "download")) {
        return None;
    }
    const AROUND: &[&str] = &["download", "from", "and", "then", "hey", "moon", "link", "linki", "linkteki", "linkindeki", "linkinden", "linkten", "adresindeki", "adresinden", "adresteki", "adresten", "url"];
    let known = |w: &String| [VERBS, TAIL, OPENS, FILL, POINT, SONG, MUSIC, VIDEO, PAGE, SOUND, MP3, MP4, NAMES, AROUND].iter().any(|l| is(l, w));
    if !t.iter().all(known) {
        return None;
    }
    let of = |s: &str| host == s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.'));
    let (song, video) = (has(SONG) || has(MUSIC), has(VIDEO));
    if !(song || video || has(MP3) || has(MP4) || SITES.iter().any(|s| of(s))) {
        return None;
    }
    let to_hear = of("music.youtube.com") || of("soundcloud.com") || of("bandcamp.com");
    let audio = !has(MP4) && (has(MP3) || has(SOUND) || !video && (song || to_hear));
    let at = t.iter().position(|w| is(VERBS, w) || w == "download").unwrap_or(0);
    Some(Grab { what: What::Link(link.to_string()), audio, open: t[at..].iter().any(|w| is(OPENS, w)) })
}

/// Where it is to be had, and what to call it.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// An address, or words to search for.
    pub url: String,
    pub name: String,
}

/// A page whose address says there is no video on it: a start page, a search. Of a site we know nothing about it is tried. Pure.
fn bare(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.trim_start_matches("www.").trim_start_matches("m.").to_lowercase();
    match host.as_str() {
        "youtube.com" | "music.youtube.com" => !(path.starts_with("watch") || path.starts_with("shorts/") || path.starts_with("live/") || path.starts_with("clip/") || path.starts_with("embed/")),
        "youtu.be" => path.is_empty(),
        _ => path.split(['?', '#']).next().is_some_and(str::is_empty),
    }
}

/// The same title, whatever the browser hangs on it ("(3) … - YouTube"). Pure.
fn same_title(page: &str, playing: &str) -> bool {
    let plain = |s: &str| crate::text::fold(s).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (p, s) = (plain(page), plain(playing));
    s.chars().count() > 3 && p.contains(&s)
}

/// Picks between what plays and what is open. `at_page`: the user is at the browser, not at a player. Pure.
fn pick(what: &What, playing: Option<(&crate::media::Track, bool)>, page: Option<&crate::page::Page>, at_page: bool) -> Option<Found> {
    let page = page.filter(|p| !bare(&p.url)).map(|p| Found { url: p.url.clone(), name: p.title.clone() });
    let song = playing.filter(|(t, _)| !t.title.trim().is_empty()).map(|(t, browser)| {
        // it is the very video that is open: that one, not one like it
        if let Some(p) = page.as_ref().filter(|p| browser && (same_title(&p.name, &t.raw_title) || same_title(&p.name, &t.title))) {
            return p.clone();
        }
        let name = if t.artist.is_empty() { t.title.clone() } else { format!("{} - {}", t.artist, t.title) };
        let raw = format!("{} {}", t.raw_artist, t.raw_title);
        Found { url: if browser && !t.raw_title.is_empty() { raw.trim().into() } else { name.clone() }, name }
    });
    match what {
        What::Named(n) => Some(Found { url: n.clone(), name: n.clone() }),
        What::Link(u) => Some(Found { url: u.clone(), name: u.split_once("://").map_or(u.as_str(), |x| x.1).trim_start_matches("www.").into() }),
        What::Song => song.or(page),
        What::Page => page.or(song),
        What::This if at_page => page.or(song),
        What::This => song.or(page),
    }
}

/// Finds it now. The error says what was missing.
pub fn find(what: &What) -> Result<Found, String> {
    let playing = crate::media::now().map(|t| {
        let b = crate::media::in_browser(&t.app);
        (t, b)
    });
    let page = if matches!(what, What::Named(_) | What::Link(_)) { None } else { crate::page::open_now() };
    pick(what, playing.as_ref().map(|(t, b)| (t, *b)), page.as_ref(), crate::page::at_browser()).ok_or_else(|| {
        if *what == What::Song {
            crate::tools::t("Şu an çalan bir şarkı göremiyorum. Şarkıyı başlatıp yeniden söyle ya da adını söyle.", "I see no song playing right now. Start it and say it again, or say its name.")
        } else {
            crate::tools::t("Açık bir video göremiyorum. Videonun olduğu sekmeye tıklayıp yeniden söyle.", "I see no video open. Click the tab with the video and say it again.")
        }
    })
}

static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The file that was downloaded last, taken once: to open it.
pub fn took() -> Option<String> {
    LAST.guard().take()
}
pub fn got(file: &str) {
    *LAST.guard() = Some(file.into());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::Track;
    use crate::page::Page;

    fn of(s: &str) -> Option<Grab> {
        let said: Vec<String> = s.split_whitespace().map(|w| w.trim_matches([',', '.', '?', '!']).to_string()).filter(|w| !w.is_empty()).collect();
        asked(&said.iter().map(|w| crate::intent::norm(w)).collect::<Vec<_>>(), &said)
    }
    fn g(what: What, audio: bool, open: bool) -> Option<Grab> {
        Some(Grab { what, audio, open })
    }

    #[test]
    fn an_address_in_the_sentence_is_the_very_one_that_is_downloaded() {
        let l = |u: &str| What::Link(u.into());
        for (said, want) in [
            ("https://youtu.be/dQw4w9WgXcQ mp3 indir", g(l("https://youtu.be/dQw4w9WgXcQ"), true, false)),
            ("https://www.youtube.com/watch?v=abc&t=10 videosunu mp4 indir ve aç", g(l("https://www.youtube.com/watch?v=abc&t=10"), false, true)),
            ("https://www.youtube.com/watch?v=abc'yi indir", g(l("https://www.youtube.com/watch?v=abc"), false, false)),
            ("şu linkteki şarkıyı indir: https://music.youtube.com/watch?v=x", g(l("https://music.youtube.com/watch?v=x"), true, false)),
            ("download https://soundcloud.com/a/b", g(l("https://soundcloud.com/a/b"), true, false)),
            ("download this video as mp3 https://example.com/clip/7.", g(l("https://example.com/clip/7"), true, false)),
            // these are not for watching, or not to be downloaded, or more than one
            ("https://a.b/c indir", None),
            ("https://notyoutube.com/setup.exe indir", None),
            ("https://youtu.be/abc aç", None),
            ("https://youtu.be/a ve https://youtu.be/b indir", None),
            ("https://youtu.be/a playlistini telefonuma indir", None),
        ] {
            assert_eq!(linked(said), want, "{said}");
        }
        assert_eq!(pick(&l("https://www.a.b/c"), None, None, false), Some(Found { url: "https://www.a.b/c".into(), name: "a.b/c".into() }));
    }

    #[test]
    fn what_plays_and_what_is_open_can_be_asked_for() {
        for s in ["bu şarkıyı indir", "çalan şarkıyı indir", "şu an çalan şarkıyı indir", "şarkıyı indirir misin", "bu müziği mp3 olarak indir", "dinlediğim parçayı indir", "download this song", "can you download the song playing now"] {
            assert_eq!(of(s), g(What::Song, true, false), "{s}");
        }
        for s in ["bu videoyu indir", "açık sekmedeki videoyu indir", "odaktaki sekmeyi mp4 indir", "en son tıkladığım videoyu en yüksek kalitede indir", "izlediğim videoyu indir", "download this video in the best quality", "bu sayfadaki klibi indir"] {
            assert_eq!(of(s), g(What::Page, false, false), "{s}");
        }
        for s in ["bu videoyu mp3 indir", "bu videonun sesini indir", "bu videonun sadece müziğini indir", "açık sekmeyi mp3 olarak indir", "download this video as mp3"] {
            assert_eq!(of(s), g(What::Page, true, false), "{s}");
        }
        for s in ["web sayfasındaki mp3'ü indir", "açık web sayfasındaki mp3ü indir", "bu sayfadan mp3 indir"] {
            assert_eq!(of(s), g(What::Page, true, false), "{s}");
        }
        assert_eq!(of("bu videoyu indir ve aç"), g(What::Page, false, true));
        assert_eq!(of("çalan şarkıyı indirip aç"), g(What::Song, true, true));
        assert_eq!(of("download this video and open it"), g(What::Page, false, true));
        assert_eq!(of("download the video open in my browser"), g(What::Page, false, false));
        assert_eq!(of("download the video from my browser as mp3"), g(What::Page, true, false));
        assert_eq!(of("bunu indir"), g(What::This, false, false));
        assert_eq!(of("bunu mp3 indir"), g(What::This, true, false));
        assert_eq!(of("bu şarkının klibini indir"), g(What::Song, false, false));
        assert_eq!(of("bu şarkıyı mp4 indir"), g(What::Song, false, false));
    }

    #[test]
    fn a_name_is_searched_for() {
        let n = |s: &str| What::Named(s.into());
        assert_eq!(of("Tarkan Dudu şarkısını indir"), g(n("Tarkan Dudu"), true, false));
        assert_eq!(of("Tarkan'ın Dudu şarkısını indir"), g(n("Tarkan Dudu"), true, false));
        assert_eq!(of("Sezen Aksu Gülümse mp3 indir"), g(n("Sezen Aksu Gülümse"), true, false));
        assert_eq!(of("Dudu klibini indir"), g(n("Dudu"), false, false));
        assert_eq!(of("download the song Bohemian Rhapsody and play it"), g(n("Bohemian Rhapsody"), true, true));
    }

    #[test]
    fn turning_down_and_other_files_are_left_alone() {
        for s in [
            "sesi indir", "müziğin sesini indir", "müziği yüzde yirmiye indir", "şarkının sesini indir", "discord uygulamasını indir", "bu dosyayı indir", "indir", "parlaklığı indir", "bu resmi indir", "https://a.b/c indir", "bu videoyu telefonuma indir",
            "son indirdiğim dosyayı aç", "bu videoyu indir müziği kapat", "download the app", "download python", "how do I download a video", "bu videonun altyazısını indir", "çalma listesini indir",
        ] {
            assert_eq!(of(s), None, "{s}");
        }
    }

    #[test]
    fn the_right_one_of_the_two_is_taken() {
        let track = |title: &str, artist: &str| Track { title: title.into(), artist: artist.into(), raw_title: title.into(), raw_artist: artist.into(), playing: true, ..Default::default() };
        let page = |url: &str, title: &str| Page { url: url.into(), title: title.into() };
        let (spot, tube) = (track("Dudu", "Tarkan"), track("Tarkan - Dudu (Official)", "Tarkan"));
        let film = page("https://www.youtube.com/watch?v=abc", "(3) Kedi videosu");
        let same = page("https://www.youtube.com/watch?v=xyz", "Tarkan - Dudu (Official)");
        let home = page("https://www.youtube.com/", "YouTube");
        let url = |w: What, t: Option<(&Track, bool)>, p: Option<&Page>, at: bool| pick(&w, t, p, at).map(|f| f.url);
        // a song from a player, with some video open behind it
        assert_eq!(url(What::Song, Some((&spot, false)), Some(&film), true).unwrap(), "Tarkan - Dudu");
        // the song is the video that is open
        assert_eq!(url(What::Song, Some((&tube, true)), Some(&same), true).unwrap(), same.url);
        // it plays in a tab behind the open one
        assert_eq!(url(What::Song, Some((&tube, true)), Some(&film), true).unwrap(), "Tarkan Tarkan - Dudu (Official)");
        assert_eq!(url(What::Page, Some((&spot, false)), Some(&film), false).unwrap(), film.url);
        // a start page has no video: what plays is meant
        assert_eq!(url(What::Page, Some((&tube, true)), Some(&home), true).unwrap(), "Tarkan Tarkan - Dudu (Official)");
        assert_eq!(url(What::This, Some((&spot, false)), Some(&film), true).unwrap(), film.url);
        assert_eq!(url(What::This, Some((&spot, false)), Some(&film), false).unwrap(), "Tarkan - Dudu");
        assert_eq!(pick(&What::Page, None, Some(&home), true), None);
        assert_eq!(pick(&What::Song, None, None, false), None);
        for u in ["https://www.youtube.com/results?search_query=a", "https://vimeo.com/", "https://youtube.com/@kanal"] {
            assert!(bare(u), "{u}");
        }
        for u in ["https://www.youtube.com/shorts/abc", "https://youtu.be/abc", "https://vimeo.com/123", "https://music.youtube.com/watch?v=a"] {
            assert!(!bare(u), "{u}");
        }
    }
}
