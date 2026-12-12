//! What the PC is doing, for the notch's system panel: processor, memory, the graphics card (its
//! load and memory, read from Windows' own performance counters, the ones Task Manager shows) and
//! the model FoolMoon's engine holds in it.

use crate::Lock;
use serde::Serialize;
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_FMT_LARGE, PDH_MORE_DATA,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Serialize, Default, Clone)]
pub struct Stats {
    /// Percent, over the time since the last reading.
    pub cpu: f64,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    /// The graphics card's busiest engine, percent; None when Windows does not say.
    pub gpu: Option<f64>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: u64,
    pub gpu_name: String,
    /// The model FoolMoon's engine has loaded, if it runs.
    pub model: Option<String>,
}

/// The processor's idle and total time at the last reading.
static LAST_CPU: Mutex<Option<(u64, u64)>> = Mutex::new(None);

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn cpu() -> f64 {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.is_err() {
        return 0.0;
    }
    let now = (ft(i), ft(k) + ft(u));
    let before = LAST_CPU.guard().replace(now);
    let Some((i0, t0)) = before else { return 0.0 };
    let total = now.1.saturating_sub(t0) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    (100.0 * (1.0 - now.0.saturating_sub(i0) as f64 / total)).clamp(0.0, 100.0)
}

fn ram() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return (0, 0);
    }
    let mb = 1u64 << 20;
    ((m.ullTotalPhys - m.ullAvailPhys) / mb, m.ullTotalPhys / mb)
}

/// The performance query, opened once and kept (handles as numbers: they are only used under the lock).
struct Pdh {
    query: isize,
    engines: isize,
    memory: isize,
}
static PDH: Mutex<Option<Option<Pdh>>> = Mutex::new(None);

fn open_pdh() -> Option<Pdh> {
    use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY};
    unsafe {
        let mut q = PDH_HQUERY::default();
        if PdhOpenQueryW(None, 0, &mut q) != 0 {
            return None;
        }
        let (mut e, mut m) = (PDH_HCOUNTER::default(), PDH_HCOUNTER::default());
        if PdhAddEnglishCounterW(q, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut e) != 0 {
            return None;
        }
        if PdhAddEnglishCounterW(q, w!(r"\GPU Adapter Memory(*)\Dedicated Usage"), 0, &mut m) != 0 {
            return None;
        }
        // a rate needs two readings: the first is taken now
        let _ = PdhCollectQueryData(q);
        Some(Pdh { query: q.0 as isize, engines: e.0 as isize, memory: m.0 as isize })
    }
}

/// Every instance of a counter as (name, value).
unsafe fn items(counter: isize, fmt: u32) -> Vec<(String, PDH_FMT_COUNTERVALUE_ITEM_W)> {
    use windows::Win32::System::Performance::{PDH_FMT, PDH_HCOUNTER};
    let h = PDH_HCOUNTER(counter as *mut _);
    let (mut size, mut n) = (0u32, 0u32);
    let r = PdhGetFormattedCounterArrayW(h, PDH_FMT(fmt), &mut size, &mut n, None);
    if r != PDH_MORE_DATA || size == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8) + 1];
    let first = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    if PdhGetFormattedCounterArrayW(h, PDH_FMT(fmt), &mut size, &mut n, Some(first)) != 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(first, n as usize).iter().map(|it| (it.szName.to_string().unwrap_or_default(), *it)).collect()
}

/// The graphics card's load (its busiest engine, as Task Manager shows it) and its memory in use.
fn gpu() -> (Option<f64>, Option<u64>) {
    use windows::Win32::System::Performance::PDH_HQUERY;
    let mut g = PDH.guard();
    let Some(p) = g.get_or_insert_with(open_pdh) else { return (None, None) };
    unsafe {
        if PdhCollectQueryData(PDH_HQUERY(p.query as *mut _)) != 0 {
            return (None, None);
        }
        // engines are listed per process and per engine: summed per engine type, the busiest wins
        let mut per: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
        for (name, it) in items(p.engines, PDH_FMT_DOUBLE.0) {
            if it.FmtValue.CStatus != 0 {
                continue;
            }
            let kind = name.rsplit("engtype_").next().unwrap_or("").to_string();
            *per.entry(kind).or_default() += it.FmtValue.Anonymous.doubleValue;
        }
        let load = per.values().copied().fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v)))).map(|v| v.clamp(0.0, 100.0));
        let mem = items(p.memory, PDH_FMT_LARGE.0).iter().filter(|(_, it)| it.FmtValue.CStatus == 0).map(|(_, it)| it.FmtValue.Anonymous.largeValue.max(0) as u64).max().map(|b| b >> 20);
        (load, mem)
    }
}

/// Memory free on the graphics card now, in MB: its size less what every program holds there
/// (Task Manager's dedicated GPU memory). None when Windows does not say.
pub fn vram_free_mb() -> Option<u64> {
    let total = crate::models::pc().vram_mb;
    let used = gpu().1?;
    (total > 0).then(|| total.saturating_sub(used))
}

pub fn read() -> Stats {
    let (ram_used_mb, ram_total_mb) = ram();
    let (gpu, vram_used_mb) = gpu();
    let pc = crate::models::pc();
    Stats { cpu: cpu(), ram_used_mb, ram_total_mb, gpu, vram_used_mb, vram_total_mb: pc.vram_mb, gpu_name: pc.gpu, model: crate::engine::loaded() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_memory_and_processor() {
        let (used, total) = ram();
        assert!(total > 512 && used > 0 && used <= total, "{used}/{total}");
        let _ = cpu();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let c = cpu();
        assert!((0.0..=100.0).contains(&c));
    }

    #[test]
    fn reads_the_graphics_counters_without_failing() {
        // a PC without the counters gives None; with them, values in range
        let (load, mem) = gpu();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let (load2, _) = gpu();
        if let Some(l) = load2.or(load) {
            assert!((0.0..=100.0).contains(&l));
        }
        let _ = mem;
    }

    /// `cargo test stats -- --ignored --nocapture` shows what the panel would show here.
    #[test]
    #[ignore]
    fn prints_a_reading() {
        let _ = read();
        std::thread::sleep(std::time::Duration::from_millis(800));
        let s = read();
        println!("cpu {:.0}% ram {}/{} MB gpu {:?}% vram {:?}/{} MB {} model {:?}", s.cpu, s.ram_used_mb, s.ram_total_mb, s.gpu, s.vram_used_mb, s.vram_total_mb, s.gpu_name, s.model);
    }
}
