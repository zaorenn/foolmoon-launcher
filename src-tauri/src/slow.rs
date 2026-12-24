//! "Why is it slow?": looks at the PC for a second and says what is in its way, the worst first, each with what helps. Nothing
//! watches in between, and what is found is said, never done by itself. Beside it: how our own apps do (memory, work, crashes).

use crate::text::Fold;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// What was read of the PC.
#[derive(Default, Clone, Debug)]
pub struct Seen {
    /// The whole processor, percent.
    cpu: f64,
    ram_used: f64,
    ram_total: f64,
    gpu: Option<f64>,
    days: u64,
    /// Windows' own disk: free GB, size in GB.
    disk: Option<(f64, f64)>,
    saver: bool,
    restart: bool,
    apps: Vec<App>,
}

/// A program with all its processes.
#[derive(Default, Clone, Debug)]
pub struct App {
    file: String,
    name: String,
    /// Percent of the whole processor.
    cpu: f64,
    /// Bytes nobody else shares.
    memory: u64,
    /// Bytes read and written in a second.
    disk: f64,
    /// Not Windows' own nor ours: may be offered for closing.
    ends: bool,
}

/// One thing in the way.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Why {
    pub kind: &'static str,
    pub text: String,
    /// The program to close, by its file's name; "" for none.
    pub close: String,
    #[serde(skip)]
    weight: f64,
}

fn n1(v: f64, tr: bool) -> String {
    let s = format!("{v:.1}");
    let s = s.strip_suffix(".0").unwrap_or(&s).to_string();
    if tr { s.replace('.', ",") } else { s }
}

/// What in it makes a PC slow, the worst first, at most four.
pub fn judge(s: &Seen, tr: bool) -> Vec<Why> {
    let mut l: Vec<Why> = vec![];
    let mut say = |kind, weight, a: String, b: String, app: Option<&App>| {
        l.push(Why { kind, text: if tr { a } else { b }, close: app.filter(|a| a.ends).map(|a| a.file.clone()).unwrap_or_default(), weight });
    };
    let most = |f: fn(&App) -> f64| s.apps.iter().max_by(|a, b| f(a).total_cmp(&f(b)));
    let gb = |b: u64| b as f64 / 1073741824.0;
    let full = if s.ram_total > 0.0 { s.ram_used / s.ram_total * 100.0 } else { 0.0 };
    if full >= 85.0 {
        let a = most(|a| a.memory as f64).filter(|a| gb(a.memory) >= s.ram_total * 0.08);
        let (x, y) = a.map(|a| (format!(" En çoğu {}: {} GB.", a.name, n1(gb(a.memory), true)), format!(" {} has the most: {} GB.", a.name, n1(gb(a.memory), false)))).unwrap_or_default();
        say("memory", full, format!("Bellek %{full:.0} dolu; Windows yer açmak için diske yazıyor.{x}"), format!("Memory is {full:.0}% full, so Windows makes room by writing to the disk.{y}"), a);
    }
    if let Some(a) = most(|a| a.cpu).filter(|a| a.cpu >= 20.0) {
        say("cpu", 50.0 + a.cpu / 2.0, format!("{} işlemcinin %{:.0} kadarını kullanıyor.", a.name, a.cpu), format!("{} is using {:.0}% of the processor.", a.name, a.cpu), Some(a));
    } else if s.cpu >= 80.0 {
        say("cpu", s.cpu, format!("İşlemci %{:.0} dolu; tek bir program değil, birçoğu birlikte.", s.cpu), format!("The processor is {:.0}% busy: not with one program but with many together.", s.cpu), None);
    }
    if let Some(a) = most(|a| a.disk).filter(|a| a.disk >= 60.0 * 1048576.0) {
        let mb = a.disk / 1048576.0;
        say("disk", 45.0 + (mb / 20.0).min(40.0), format!("{} diski çok kullanıyor: saniyede {mb:.0} MB.", a.name), format!("{} is keeping the disk busy: {mb:.0} MB a second.", a.name), Some(a));
    }
    if let Some((free, total)) = s.disk.filter(|(free, total)| *total > 0.0 && (*free < 12.0 || free / total < 0.025)) {
        say("space", 95.0 - free.min(15.0), format!("Windows'un diskinde yalnız {free:.0} GB kaldı ({total:.0} GB'tan)."), format!("Only {free:.0} GB of {total:.0} GB are left on Windows' disk."), None);
    }
    if let Some(g) = s.gpu.filter(|g| *g >= 90.0) {
        say("gpu", 40.0, format!("Ekran kartı %{g:.0} dolu."), format!("The graphics card is {g:.0}% busy."), None);
    }
    if s.saver {
        say("saver", 60.0, "Pil tasarrufu açık; Windows bilgisayarı bilerek yavaşlatıyor.".into(), "Battery saver is on: Windows slows the PC on purpose.".into(), None);
    }
    if s.restart {
        say("restart", 35.0, "Bir Windows güncellemesi yeniden başlatmayı bekliyor.".into(), "A Windows update is waiting for a restart.".into(), None);
    } else if s.days >= 10 {
        say("uptime", 30.0, format!("Bilgisayar {} gündür açık; yeniden başlatmak iyi gelir.", s.days), format!("The PC has been on for {} days; a restart will do it good.", s.days), None);
    }
    l.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    l.truncate(4);
    l
}

/// The same, said in one go.
pub fn said(s: &Seen, tr: bool) -> String {
    let l = judge(s, tr);
    if l.is_empty() {
        let full = if s.ram_total > 0.0 { s.ram_used / s.ram_total * 100.0 } else { 0.0 };
        return if tr {
            format!("Şu an yavaşlatan bir şey görmüyorum: işlemci %{:.0}, bellek %{full:.0}, disk sakin. Yavaşladığı anda bir daha sor.", s.cpu)
        } else {
            format!("Nothing is slowing it down right now: processor {:.0}%, memory {full:.0}%, the disk is calm. Ask again at the moment it is slow.", s.cpu)
        };
    }
    l.into_iter().map(|w| w.text).collect::<Vec<_>>().join(" ")
}

/// What a process read and wrote since it began.
fn moved(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetProcessIoCounters, OpenProcess, IO_COUNTERS, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut c = IO_COUNTERS::default();
        let ok = GetProcessIoCounters(p, &mut c).is_ok();
        let _ = CloseHandle(p);
        ok.then_some(c.ReadTransferCount + c.WriteTransferCount)
    }
}

/// Every program's work over `wait`, in one list by file name.
fn apps(wait: Duration) -> Vec<App> {
    let all = crate::procs::processes();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let t = Instant::now();
    let before: HashMap<u32, (u64, u64)> = all.iter().filter(|p| p.pid > 4).filter_map(|p| Some((p.pid, (crate::procs::worked(p.pid)?, moved(p.pid).unwrap_or(0))))).collect();
    std::thread::sleep(wait);
    let secs = t.elapsed().as_secs_f64();
    let mut by: HashMap<String, App> = HashMap::new();
    for p in all.iter().filter(|p| p.pid > 4) {
        let Some((w, m)) = before.get(&p.pid) else { continue };
        let a = by.entry(p.exe.to_lowercase()).or_default();
        a.cpu += crate::procs::worked(p.pid).unwrap_or(*w).saturating_sub(*w) as f64 / 1e7 / secs / cores * 100.0;
        a.disk += moved(p.pid).unwrap_or(*m).saturating_sub(*m) as f64 / secs;
        a.memory += foolmoon_core::system::memory(p.pid).unwrap_or(0);
        if a.file.is_empty() {
            a.file = p.exe.clone();
            a.name = crate::procs::exe_path(p.pid).map(|e| crate::procs::app_name(&e)).unwrap_or_else(|| p.exe.trim_end_matches(".exe").to_string());
            a.ends = !crate::procs::shielded(&p.exe);
        }
    }
    by.into_values().collect()
}

/// Whether Windows waits to be started again.
fn waits_for_restart() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ};
    let mut k = HKEY::default();
    unsafe {
        let there = RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"), None, KEY_READ, &mut k).is_ok();
        if there {
            let _ = RegCloseKey(k);
        }
        there
    }
}

/// Looks at the PC. Takes about a second and a half.
pub fn look() -> Seen {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let _ = crate::stats::read();
    let apps = apps(Duration::from_millis(1200));
    let now = crate::stats::read();
    let mut p = SYSTEM_POWER_STATUS::default();
    let saver = unsafe { GetSystemPowerStatus(&mut p) }.is_ok() && p.SystemStatusFlag == 1;
    let home = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).unwrap_or('C');
    Seen {
        cpu: now.cpu,
        ram_used: now.ram_used_mb as f64 / 1024.0,
        ram_total: now.ram_total_mb as f64 / 1024.0,
        gpu: now.gpu,
        days: crate::procs::uptime().0,
        disk: crate::procs::fixed_disks().into_iter().find(|d| d.0 == home).map(|(_, free, total)| (free, total)),
        saver,
        restart: waits_for_restart(),
        apps,
    }
}

#[derive(Serialize)]
pub struct Found {
    pub why: Vec<Why>,
    /// Said when there is nothing.
    pub text: String,
}

#[tauri::command]
pub async fn slow_why() -> Found {
    let tr = crate::tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let s = look();
        Found { why: judge(&s, tr), text: said(&s, tr) }
    })
    .await
    .unwrap_or(Found { why: vec![], text: String::new() })
}

/// Closes a program named here, as clicking its X does. (What Windows needs is refused by `procs::close`.)
#[tauri::command]
pub async fn slow_close(file: String) -> Result<String, String> {
    let tr = crate::tools::tr();
    tauri::async_runtime::spawn_blocking(move || crate::procs::close(&file, false, tr)).await.map_err(|e| e.to_string())?
}

/* ---------- our own apps ---------- */

/// How one of our apps does.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub id: String,
    /// Percent of the whole processor over a second; None while it does not run.
    pub cpu: Option<f64>,
    /// Crashes Windows wrote down in the last seven days, and the last one (seconds since 1970).
    pub crashes: u32,
    pub last: u64,
}

const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);

/// What Windows keeps of crashes: a folder for each, "AppCrash_moonfiles.exe_…" (or "AppHang_…").
fn crashes(dirs: &[&Path], exes: &[&str], now: SystemTime) -> (u32, u64) {
    let (mut n, mut last) = (0, 0);
    for e in dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
        let name = e.file_name().to_string_lossy().fold();
        let Some(rest) = name.strip_prefix("appcrash_").or_else(|| name.strip_prefix("apphang_")) else { continue };
        if !exes.iter().any(|x| rest.starts_with(&format!("{}_", x.to_lowercase()))) {
            continue;
        }
        let Ok(at) = e.metadata().and_then(|m| m.modified()) else { continue };
        if now.duration_since(at).is_ok_and(|d| d > WEEK) {
            continue;
        }
        n += 1;
        last = last.max(at.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    }
    (n, last)
}

/// Every one of our apps that is here.
#[tauri::command]
pub async fn family_health() -> Vec<Health> {
    tauri::async_runtime::spawn_blocking(|| {
        let here = crate::family::here();
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
        let work = |pids: &[u32]| pids.iter().filter_map(|p| crate::procs::worked(*p)).sum::<u64>();
        let t = Instant::now();
        let before: Vec<u64> = here.iter().map(|(_, _, pids)| work(pids)).collect();
        std::thread::sleep(Duration::from_secs(1));
        let secs = t.elapsed().as_secs_f64();
        let wer = |v: &str| std::env::var(v).map(|d| Path::new(&d).join(r"Microsoft\Windows\WER\ReportArchive")).unwrap_or_default();
        let (a, b) = (wer("ProgramData"), wer("LOCALAPPDATA"));
        here.iter()
            .zip(before)
            .map(|((id, exes, pids), w)| {
                let (crashes, last) = crashes(&[&a, &b], exes, SystemTime::now());
                Health { id: id.to_string(), cpu: (!pids.is_empty()).then(|| work(pids).saturating_sub(w) as f64 / 1e7 / secs / cores * 100.0), crashes, last }
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, cpu: f64, gb: f64, mbs: f64, ends: bool) -> App {
        App { file: format!("{}.exe", name.to_lowercase()), name: name.into(), cpu, memory: (gb * 1073741824.0) as u64, disk: mbs * 1048576.0, ends }
    }
    fn calm() -> Seen {
        Seen { cpu: 6.0, ram_used: 12.0, ram_total: 32.0, gpu: Some(5.0), days: 1, disk: Some((200.0, 900.0)), apps: vec![app("Chrome", 3.0, 2.0, 1.0, true)], ..Default::default() }
    }

    #[test]
    fn a_calm_pc_is_said_to_be_calm() {
        assert!(judge(&calm(), true).is_empty());
        let s = said(&calm(), true);
        assert!(s.contains("%6") && s.contains("%38") && s.contains("sor"), "{s}");
    }

    #[test]
    fn the_worst_comes_first_and_names_who_it_is() {
        let s = Seen { ram_used: 31.0, days: 20, apps: vec![app("Chrome", 5.0, 11.5, 1.0, true), app("Encoder", 62.0, 1.0, 200.0, true)], ..calm() };
        let l = judge(&s, true);
        assert_eq!(l.iter().map(|w| w.kind).collect::<Vec<_>>(), ["memory", "cpu", "disk", "uptime"]);
        assert!(l[0].text.contains("%97") && l[0].text.contains("Chrome: 11,5 GB"), "{}", l[0].text);
        assert_eq!((l[0].close.as_str(), l[1].close.as_str(), l[3].close.as_str()), ("chrome.exe", "encoder.exe", ""));
        assert!(judge(&s, false)[1].text.contains("62%"));
    }

    #[test]
    fn what_windows_needs_is_named_but_never_offered_for_closing() {
        let s = Seen { apps: vec![app("Antimalware", 45.0, 0.3, 90.0, false)], ..calm() };
        assert!(judge(&s, true).iter().all(|w| w.close.is_empty() && w.text.contains("Antimalware")));
        let many = Seen { cpu: 93.0, ..calm() };
        assert!(judge(&many, true)[0].text.contains("birçoğu"));
    }

    #[test]
    fn a_full_disk_a_waiting_update_and_battery_saver_are_told() {
        let s = Seen { disk: Some((3.0, 900.0)), restart: true, saver: true, days: 40, ..calm() };
        assert_eq!(judge(&s, true).iter().map(|w| w.kind).collect::<Vec<_>>(), ["space", "saver", "restart"]);
    }

    #[test]
    fn crashes_of_the_week_are_counted_for_the_right_app() {
        let d = std::env::temp_dir().join(format!("fm-wer-{}", std::process::id()));
        for n in ["AppCrash_moonfiles.exe_aa_1", "AppCrash_moonfiles.exe_bb_2", "AppHang_MoonFiles.exe_cc", "AppCrash_moonfiles.exe.old_x", "AppCrash_moonget.exe_aa", "Kernel_1"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        assert_eq!(crashes(&[&d], &["MoonFiles.exe"], SystemTime::now()).0, 3);
        assert_eq!(crashes(&[&d], &["moonterm.exe"], SystemTime::now()), (0, 0));
        assert_eq!(crashes(&[&d], &["moonfiles.exe"], SystemTime::now() + WEEK * 2).0, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `cargo test slow -- --ignored --nocapture` says it of this PC.
    #[test]
    #[ignore]
    fn says_it_of_this_pc() {
        let t = Instant::now();
        let s = look();
        println!("{:?}\n{}\n{:?}", t.elapsed(), said(&s, true), judge(&s, false));
        let mut a = s.apps.clone();
        a.sort_by_key(|p| std::cmp::Reverse(p.memory));
        for x in a.iter().take(6) {
            println!("{} {:.1}% {} MB {:.1} MB/s ends={}", x.name, x.cpu, x.memory >> 20, x.disk / 1048576.0, x.ends);
        }
        println!("{:?}", tauri::async_runtime::block_on(family_health()));
    }
}
