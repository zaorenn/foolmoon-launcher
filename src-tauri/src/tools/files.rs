//! Files: listing a folder, copying and moving, converting pictures and downloading.

use super::*;

pub(super) fn list_dir(p: &Path) -> Result<String, String> {
    let rd = std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut items: Vec<(bool, String, u64)> = rd
        .flatten()
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            (!name.eq_ignore_ascii_case("desktop.ini")).then_some((md.is_dir(), name, md.len()))
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.fold().cmp(&b.1.fold())));
    let total = items.len();
    let mut out = format!("{} ({total})\n", p.display());
    for (dir, name, size) in items.iter().take(200) {
        if *dir {
            out.push_str(&format!("{name}\\\n"));
        } else {
            out.push_str(&format!("{name}  {}\n", size_text(*size)));
        }
    }
    if total > 200 {
        out.push_str(&format!("... +{}\n", total - 200));
    }
    Ok(out)
}

pub(super) fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

pub(super) fn move_copy(copy: bool, from: &Path, to: &Path) -> Result<(String, PathBuf), String> {
    if !from.exists() {
        return Err(t(&format!("Bulunamadı: {}", from.display()), &format!("Not found: {}", from.display())));
    }
    let target = if to.is_dir() { to.join(from.file_name().ok_or("bad source")?) } else { to.to_path_buf() };
    if target.exists() {
        return Err(t(&format!("Hedefte aynı adla bir öğe var: {}", target.display()), &format!("Something with that name already exists: {}", target.display())));
    }
    if target.starts_with(from) {
        return Err(t("Bir klasör kendi içine taşınamaz.", "A folder cannot go inside itself."));
    }
    if let Some(d) = target.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let dir = from.is_dir();
    if copy {
        if dir { copy_dir(from, &target) } else { std::fs::copy(from, &target).map(|_| ()) }.map_err(|e| e.to_string())?;
    } else if std::fs::rename(from, &target).is_err() {
        // a different drive: copy, then remove the original
        if dir { copy_dir(from, &target) } else { std::fs::copy(from, &target).map(|_| ()) }.map_err(|e| e.to_string())?;
        if dir { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }.map_err(|e| e.to_string())?;
    }
    let text = if copy { t(&format!("Kopyalandı: {}", target.display()), &format!("Copied to {}", target.display())) } else { t(&format!("Taşındı: {}", target.display()), &format!("Moved to {}", target.display())) };
    Ok((text, target))
}

pub(super) const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "ico", "tif", "tiff"];

pub(super) fn convert(call_id: &str, input: &Path, format: &str, output: &str) -> Result<String, String> {
    if !input.is_file() {
        return Err(office::gone(input));
    }
    let fmt = format.trim().trim_start_matches('.').fold();
    if fmt.is_empty() || !fmt.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(t("Hedef biçim geçersiz.", "Invalid target format."));
    }
    let out = if output.is_empty() { unique(input.with_extension(&fmt)) } else { path(output)? };
    if out.exists() {
        return Err(t(&format!("Çıktı zaten var: {}", out.display()), &format!("Output already exists: {}", out.display())));
    }
    let src = input.extension().map(|e| e.to_string_lossy().fold()).unwrap_or_default();
    if IMAGES.contains(&src.as_str()) && IMAGES.contains(&fmt.as_str()) {
        let img = image::open(input).map_err(|e| e.to_string())?;
        let img = match fmt.as_str() {
            "jpg" | "jpeg" | "bmp" => image::DynamicImage::ImageRgb8(img.to_rgb8()),
            "ico" if img.width() > 256 || img.height() > 256 => img.resize(256, 256, image::imageops::FilterType::Lanczos3),
            _ => img,
        };
        img.save(&out).map_err(|e| e.to_string())?;
        crate::undo::record(&format!("{} → {}", input.display(), out.display()), crate::undo::Op::Created { path: out.clone() });
        crate::cards::file(&out);
        return Ok(t(&format!("Dönüştürüldü: {}", out.display()), &format!("Converted: {}", out.display())));
    }
    if fmt == "pdf" && office::PAPERS.contains(&src.as_str()) {
        office::to_pdf(input, &out)?;
        crate::undo::record(&format!("{} → {}", input.display(), out.display()), crate::undo::Op::Created { path: out.clone() });
        crate::cards::file(&out);
        return Ok(t(&format!("Dönüştürüldü: {}", out.display()), &format!("Converted: {}", out.display())));
    }
    // sound and films: with what Windows has; ffmpeg only for the rest
    if output.is_empty() && crate::remake::ways(&[input.to_path_buf()]).contains(&fmt.as_str()) {
        let mut last = Instant::now();
        let made = crate::remake::make(&[input.to_path_buf()], &fmt, &mut |v| {
            if last.elapsed() > Duration::from_millis(700) {
                last = Instant::now();
                crate::moon::tool_progress(call_id, &format!("%{:.0}", v * 100.));
            }
        })?;
        for p in &made {
            crate::undo::record(&format!("{} → {}", input.display(), p.display()), crate::undo::Op::Created { path: p.clone() });
        }
        let out = &made[0];
        crate::cards::file(out);
        return Ok(t(&format!("Dönüştürüldü: {}", out.display()), &format!("Converted: {}", out.display())));
    }
    let ff = find_bin("ffmpeg").ok_or_else(|| t("Ses/video dönüştürmek için ffmpeg gerekli; bulunamadı. ffmpeg.exe'yi PATH'e ya da %APPDATA%\\app.foolmoon\\bin içine koy.", "Converting audio/video needs ffmpeg, which was not found. Put ffmpeg.exe on PATH or in %APPDATA%\\app.foolmoon\\bin."))?;
    let mut c = Command::new(ff);
    c.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-progress", "pipe:1", "-nostats", "-i"]).arg(input);
    if fmt == "mp3" {
        c.args(["-vn", "-q:a", "2"]);
    }
    c.arg(&out);
    let mut last = Instant::now();
    let (ok, err) = run_streaming(c, None, |l| {
        if let Some(v) = l.strip_prefix("out_time=") {
            if last.elapsed() > Duration::from_millis(700) {
                last = Instant::now();
                crate::moon::tool_progress(call_id, v.split('.').next().unwrap_or(v));
            }
        }
    })?;
    if !ok {
        let _ = std::fs::remove_file(&out);
        return Err(if crate::moon::cancelled() { t("İptal edildi.", "Cancelled.") } else { format!("ffmpeg: {}", err.lines().last().unwrap_or("failed")) });
    }
    crate::undo::record(&format!("{} → {}", input.display(), out.display()), crate::undo::Op::Created { path: out.clone() });
    crate::cards::file(&out);
    Ok(t(&format!("Dönüştürüldü: {}", out.display()), &format!("Converted: {}", out.display())))
}

/// What Windows' own codecs cannot open, when ffmpeg is there.
pub fn by_ffmpeg(ff: &Path, from: &Path, to: &Path, way: &str) -> Result<(), String> {
    let mut c = Command::new(ff);
    c.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-i"]).arg(from);
    match way {
        "mp3" => c.args(["-vn", "-q:a", "2"]),
        "small" => c.args(["-vf", "scale='min(1280,iw)':-2", "-crf", "26", "-preset", "veryfast"]),
        "m4a" | "wav" | "flac" => c.arg("-vn"),
        _ => &mut c,
    };
    c.arg(to);
    let (ok, err) = run_streaming(c, None, |_| ())?;
    if ok {
        return Ok(());
    }
    let _ = std::fs::remove_file(to);
    Err(format!("ffmpeg: {}", err.lines().last().unwrap_or("failed")))
}

pub(super) fn download(call_id: &str, url: &str, audio: bool, folder: &str) -> Result<String, String> {
    if url.is_empty() {
        return Err(t("Bağlantı ya da arama metni gerekli.", "A URL or search words are needed."));
    }
    crate::veil::shut()?;
    // a model that was asked for "this" says which it means
    let url = &match url {
        "open" => crate::grab::find(&crate::grab::What::Page)?.url,
        "playing" => crate::grab::find(&crate::grab::What::Song)?.url,
        u => u.to_string(),
    };
    let ytdlp = downloader(call_id)?;
    let dir = if folder.is_empty() { downloads() } else { path(folder)? };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // it works in a folder of its own: a film of the same name that was there already was taken for the download, and thrown away once its
    // sound had been made of it
    let own = Own::new(&dir)?;
    let target = if url.starts_with("http://") || url.starts_with("https://") { url.to_string() } else { format!("ytsearch1:{url}") };
    let ffmpeg = find_bin("ffmpeg").and_then(|p| p.parent().map(Path::to_path_buf));
    let once = |scripts: bool| -> Result<(bool, String, String), String> {
        let mut c = Command::new(&ytdlp);
        c.env("PYTHONIOENCODING", "utf-8").args(load_args(audio, ffmpeg.is_some()));
        c.arg("-P").arg(&own.0);
        if let Some(ff) = &ffmpeg {
            c.arg("--ffmpeg-location").arg(ff);
        }
        if scripts {
            if find_bin("node").is_some() {
                c.args(["--js-runtimes", "node"]);
            }
            if let Some(q) = Some(bin_dir().join("qjs.exe")).filter(|q| q.is_file()) {
                c.arg("--js-runtimes").arg(format!("quickjs:{}", q.display()));
            }
        }
        c.arg("--").arg(&target);
        let mut file = String::new();
        let mut last = Instant::now().checked_sub(Duration::from_secs(5)).unwrap_or_else(Instant::now);
        let (ok, err) = run_streaming(c, None, |l| {
            if let Some(p) = l.strip_prefix("FMP ") {
                if last.elapsed() > Duration::from_millis(600) {
                    last = Instant::now();
                    let mut it = p.split_whitespace();
                    let pct = it.next().unwrap_or("");
                    let eta = it.next().filter(|e| *e != "NA" && *e != "Unknown").map(|e| format!(" · {e}")).unwrap_or_default();
                    crate::moon::tool_progress(call_id, &format!("{pct}{eta}"));
                }
            } else if let Some(p) = l.strip_prefix("FMF ") {
                file = p.trim().to_string();
            }
        })?;
        Ok((ok, err, file))
    };
    let mut r = once(true)?;
    if !r.0 && r.1.contains("no such option") {
        r = once(false)?; // an old one
    }
    // sites change and yt-dlp follows them every few weeks: a copy of ours that fails is brought up to date and tried once more
    if !r.0 && !crate::moon::cancelled() && !settled(&r.1) && old_copy(&ytdlp) {
        crate::moon::tool_progress(call_id, &t("yt-dlp yenileniyor…", "Updating yt-dlp…"));
        let mut c = Command::new(&ytdlp);
        c.arg("-U");
        if run_streaming(c, Some(Duration::from_secs(120)), |_| {}).is_ok_and(|(ok, _)| ok) {
            r = once(true)?;
        }
    }
    let (ok, err, file) = r;
    if crate::moon::cancelled() {
        return Err(t("İndirme iptal edildi.", "Download cancelled."));
    }
    if !ok {
        return Err(why_not(&err));
    }
    // it ended well, and yet only a file that is there was downloaded
    let there = Path::new(&file);
    if file.is_empty() || !std::fs::metadata(there).is_ok_and(|m| m.is_file() && m.len() > 0) {
        crate::logs::write("foolmoon", &format!("yt-dlp ended without a file: {}", err.lines().last().unwrap_or("")));
        return Err(t("İnmedi: indirme bitti ama ortada dosya yok.", "It was not downloaded: it ended, but no file came."));
    }
    let file = keep(there, &dir).map_err(|e| t(&format!("İnmedi: dosya yerine konamadı ({e})."), &format!("It was not downloaded: the file could not be put in its place ({e}).")))?;
    crate::cards::file(&file);
    let file = file.display().to_string();
    crate::grab::got(&file);
    Ok(t(&format!("İndirildi: {file}"), &format!("Downloaded: {file}")))
}

/// The folder one download works in, gone with what is left in it when the download is over.
struct Own(PathBuf);

impl Own {
    fn new(dir: &Path) -> Result<Own, String> {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = dir.join(format!(".foolmoon-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Ok(Own(d))
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Moves a finished file into `dir`. One that has its name already stays: the new one is called "name (2)".
fn keep(file: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    let part = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, ext) = (part(file.file_stem()), part(file.extension()));
    let name = |n: u32| {
        let s = if n < 2 { stem.clone() } else { format!("{stem} ({n})") };
        dir.join(if ext.is_empty() { s } else { format!("{s}.{ext}") })
    };
    let to = (1..1000).map(name).find(|p| !p.exists()).ok_or(std::io::ErrorKind::AlreadyExists)?;
    std::fs::rename(file, &to)?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_download_takes_nothing_of_the_ones_before() {
        let dir = std::env::temp_dir().join(format!("fm-keep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Kedi.mp4"), b"film").unwrap();
        let (own, other) = (Own::new(&dir).unwrap(), Own::new(&dir).unwrap());
        assert_ne!(own.0, other.0);
        // the sound of the same video, and another video of the same name
        std::fs::write(own.0.join("Kedi.mp3"), b"ses").unwrap();
        std::fs::write(own.0.join("Kedi.mp4"), b"baska").unwrap();
        std::fs::write(own.0.join("Kedi.webm.part"), b"yarim").unwrap();
        assert_eq!(keep(&own.0.join("Kedi.mp3"), &dir).unwrap(), dir.join("Kedi.mp3"));
        assert_eq!(keep(&own.0.join("Kedi.mp4"), &dir).unwrap(), dir.join("Kedi (2).mp4"));
        let left = own.0.clone();
        drop((own, other));
        assert!(!left.exists() && std::fs::read_dir(&dir).unwrap().count() == 3);
        assert_eq!((std::fs::read(dir.join("Kedi.mp4")).unwrap(), std::fs::read(dir.join("Kedi (2).mp4")).unwrap()), (b"film".to_vec(), b"baska".to_vec()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// How yt-dlp is asked: the highest picture there is, and of equal ones the kind every player opens. Two files (picture and
/// sound) can only be put together by ffmpeg; without it, the best that comes in one. Pure.
fn load_args(audio: bool, ffmpeg: bool) -> Vec<&'static str> {
    let mut a = vec![
        "--encoding", "utf-8", "--no-playlist", "--playlist-items", "1", "--newline", "--progress", "--no-colors", "--windows-filenames",
        "--progress-template", "download:FMP %(progress._percent_str)s %(progress._eta_str)s", "--print", "after_move:FMF %(filepath)s", "-o", "%(title).150B.%(ext)s",
    ];
    match (audio, ffmpeg) {
        (true, true) => a.extend(["-f", "ba/b", "-x", "--audio-format", "mp3", "--audio-quality", "0"]),
        (true, false) => a.extend(["-f", "ba[ext=m4a]/ba"]),
        (false, true) => a.extend(["-f", "bv*+ba/b", "-S", "res,fps,vcodec:h264,acodec:aac", "--merge-output-format", "mp4", "--remux-video", "mp4"]),
        (false, false) => a.extend(["-f", "b[ext=mp4]/b"]),
    }
    a
}

/// The program that downloads; when it is not there, it is offered, and fetched when the user says yes.
fn downloader(call_id: &str) -> Result<PathBuf, String> {
    if let Some(p) = find_bin("yt-dlp") {
        return Ok(p);
    }
    let none = || t("İnmedi: indirmek için yt-dlp gerekiyor. Ayarlar ▸ Bileşenler'den tek tıkla kurulur.", "It was not downloaded: that takes yt-dlp. Settings ▸ Components installs it in one click.");
    let q = t("İndirmek için yt-dlp kurulsun mu? (yaklaşık 20 MB, bir kez)", "Install yt-dlp to download with? (about 20 MB, once)");
    if !crate::moon::ask_permission(call_id, &q, "fetch", &serde_json::json!({ "url": "https://github.com/yt-dlp/yt-dlp" })) {
        return Err(none());
    }
    let app = crate::moon::app().ok_or_else(none)?;
    crate::moon::tool_progress(call_id, &t("yt-dlp kuruluyor…", "Installing yt-dlp…"));
    crate::components::install(app, "ytdlp").map_err(|e| t(&format!("İnmedi: yt-dlp kurulamadı ({e})."), &format!("It was not downloaded: yt-dlp could not be installed ({e}).")))?;
    find_bin("yt-dlp").ok_or_else(none)
}

/// Failures a newer yt-dlp would not mend. Pure.
fn settled(err: &str) -> bool {
    let e = err.to_lowercase();
    ["unsupported url", "private video", "video unavailable", "sign in", "is not a valid url", "getaddrinfo", "no space left", "members-only", "drm"].iter().any(|w| e.contains(w))
}

/// The copy FoolMoon put there, and more than ten days old.
fn old_copy(p: &Path) -> bool {
    p.starts_with(bin_dir()) && std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e > Duration::from_secs(10 * 86_400)))
}

/// Why it was not downloaded, in words. Pure but for the language.
fn why_not(err: &str) -> String {
    let e = err.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| e.contains(w));
    if has(&["unsupported url", "no video could be found", "no media", "is not a valid url", "no video formats"]) {
        return t("İnmedi: açık sayfada indirilebilecek bir video bulamadım.", "It was not downloaded: I found no video on that page.");
    }
    if has(&["drm"]) {
        return t("İnmedi: bu site videolarını kopyaya karşı kilitliyor.", "It was not downloaded: this site locks its videos against copying.");
    }
    if has(&["private video", "sign in", "members-only", "login required", "log in"]) {
        return t("İnmedi: bu video oturum açmadan izlenemiyor.", "It was not downloaded: this video cannot be watched without signing in.");
    }
    if has(&["getaddrinfo", "timed out", "unable to connect", "connection"]) {
        return t("İnmedi: siteye ulaşılamadı. İnternetine bakıp yeniden dene.", "It was not downloaded: the site could not be reached. Check your connection and try again.");
    }
    let msg = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or_else(|| err.lines().last().unwrap_or("failed")).trim();
    t(&format!("İnmedi (yt-dlp: {msg})"), &format!("It was not downloaded (yt-dlp: {msg})"))
}
