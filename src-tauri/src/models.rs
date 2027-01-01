//! Model advice: looks at this PC's graphics card and memory, suggests the local models that will
//! Model advice: looks at this PC's graphics card and memory, suggests the local models that will
//! run well for MoonAgent (chat with tools) and for computer use (seeing and clicking the screen),
//! and downloads them with FoolMoon's own engine (see `engine.rs`), so nothing else has to be installed.
//!
//! Sizes are the Q4 downloads with the vision projector, rounded; "need" is what has to fit in
//! video memory for the model to run fully on the GPU, with room for a working context.

use serde::Serialize;
use serde_json::{json, Value};
use std::sync::OnceLock;

#[derive(Serialize, Clone, Debug)]
pub struct Pc {
    pub gpu: String,
    pub vram_mb: u64,
    pub ram_mb: u64,
    pub cores: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Model {
    /// What `ollama pull` takes; FoolMoon's own engine serves the model under the same name.
    pub id: &'static str,
    /// Where FoolMoon's own engine downloads it: a Hugging Face repo, its Q4 file and the vision
    /// projector that lets it see images.
    #[serde(skip)]
    pub hf: &'static str,
    #[serde(skip)]
    pub file: &'static str,
    #[serde(skip)]
    pub mmproj: &'static str,
    pub name: &'static str,
    /// "agent" (chat + tools) or "vision" (computer use).
    pub role: &'static str,
    pub size_gb: f64,
    pub need_gb: f64,
    pub sees: bool,
    pub en: &'static str,
    pub tr: &'static str,
}

pub const CATALOG: &[Model] = &[
    Model { id: "qwen3.5:2b", hf: "unsloth/Qwen3.5-2B-GGUF", file: "Qwen3.5-2B-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3.5 2B", role: "agent", size_gb: 2.7, need_gb: 3.5, sees: true, en: "Smallest model that still calls tools; for PCs without a graphics card.", tr: "Araç kullanabilen en küçük model; ekran kartı olmayan bilgisayarlar için." },
    Model { id: "qwen3.5:4b", hf: "unsloth/Qwen3.5-4B-GGUF", file: "Qwen3.5-4B-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3.5 4B", role: "agent", size_gb: 3.4, need_gb: 5.0, sees: true, en: "Quick and capable, sees images; good on 6 GB cards or 16 GB of RAM.", tr: "Hızlı ve yetenekli, görsel görür; 6 GB ekran kartı ya da 16 GB RAM’de iyi." },
    Model { id: "qwen3.5:9b", hf: "unsloth/Qwen3.5-9B-GGUF", file: "Qwen3.5-9B-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3.5 9B", role: "agent", size_gb: 6.6, need_gb: 8.0, sees: true, en: "The best everyday choice: reliable tool use and vision on 8 GB cards.", tr: "Günlük kullanım için en iyisi: 8 GB kartlarda güvenilir araç kullanımı ve görme." },
    Model { id: "qwen3.5:27b", hf: "unsloth/Qwen3.5-27B-GGUF", file: "Qwen3.5-27B-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3.5 27B", role: "agent", size_gb: 17.0, need_gb: 20.0, sees: true, en: "Plans long tasks well; needs a 24 GB card.", tr: "Uzun görevleri iyi planlar; 24 GB kart ister." },
    Model { id: "qwen3.5:35b-a3b", hf: "unsloth/Qwen3.5-35B-A3B-GGUF", file: "Qwen3.5-35B-A3B-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3.5 35B-A3B", role: "agent", size_gb: 24.0, need_gb: 26.0, sees: true, en: "Large but fast (3B active); 24 GB+ cards, or 32 GB RAM with a 12 GB card.", tr: "Büyük ama hızlı (3B aktif); 24 GB+ kart ya da 12 GB kart ile 32 GB RAM." },
    Model { id: "qwen3-vl:4b", hf: "unsloth/Qwen3-VL-4B-Instruct-GGUF", file: "Qwen3-VL-4B-Instruct-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3-VL 4B", role: "vision", size_gb: 3.3, need_gb: 5.0, sees: true, en: "Finds buttons and text on screen precisely; light enough for most PCs.", tr: "Ekrandaki düğme ve yazıları isabetle bulur; çoğu bilgisayar için yeterince hafif." },
    Model { id: "qwen3-vl:8b", hf: "unsloth/Qwen3-VL-8B-Instruct-GGUF", file: "Qwen3-VL-8B-Instruct-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3-VL 8B", role: "vision", size_gb: 6.1, need_gb: 8.0, sees: true, en: "Sharper screen understanding and grounding on 8 GB cards.", tr: "8 GB kartlarda daha keskin ekran anlama ve konum bulma." },
    Model { id: "qwen3-vl:30b-a3b", hf: "unsloth/Qwen3-VL-30B-A3B-Instruct-GGUF", file: "Qwen3-VL-30B-A3B-Instruct-Q4_K_M.gguf", mmproj: "mmproj-F16.gguf", name: "Qwen3-VL 30B-A3B", role: "vision", size_gb: 19.0, need_gb: 22.0, sees: true, en: "Strong GUI agent model, fast for its size; 24 GB cards.", tr: "Güçlü arayüz ajanı modeli, boyutuna göre hızlı; 24 GB kartlar." },
    Model { id: "hf.co/Hcompany/Holo-3.1-35B-A3B-GGUF", hf: "Hcompany/Holo-3.1-35B-A3B-GGUF", file: "q4_k_m.gguf", mmproj: "mmproj.f16.gguf", name: "Holo 3.1 35B-A3B", role: "vision", size_gb: 21.0, need_gb: 24.0, sees: true, en: "Built for computer use, among the top open models on OSWorld; 24 GB cards.", tr: "Bilgisayar kullanımı için eğitilmiş, OSWorld’de en iyi açık modellerden; 24 GB kartlar." },
];

/// The graphics card with the most video memory, NVIDIA through nvidia-smi and the rest through
/// DXGI. Probed once: asking nvidia-smi takes a second or more.
pub fn pc() -> Pc {
    static PC: OnceLock<Pc> = OnceLock::new();
    PC.get_or_init(probe).clone()
}

fn probe() -> Pc {
    let hw = crate::voice::hardware();
    let (mut gpu, mut vram_mb) = (hw.gpu.clone(), hw.vram_mb);
    if vram_mb == 0 {
        if let Some((n, v)) = dxgi_best() {
            gpu = n;
            vram_mb = v;
        }
    }
    Pc { gpu, vram_mb, ram_mb: hw.ram_mb, cores: hw.cores }
}

fn dxgi_best() -> Option<(String, u64)> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best: Option<(String, u64)> = None;
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            i += 1;
            let Ok(d) = a.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let name = String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string();
            let mb = (d.DedicatedVideoMemory / (1 << 20)) as u64;
            if best.as_ref().is_none_or(|b| mb > b.1) {
                best = Some((name, mb));
            }
        }
        best
    }
}

/// How a model will run here: "gpu" (all on the card, fast), "mixed" (partly in RAM, usable),
/// "cpu" (small models only, slower but works) or "no" (does not fit).
pub fn fit(m: &Model, pc: &Pc) -> &'static str {
    let vram = pc.vram_mb as f64 / 1024.0;
    let ram = pc.ram_mb as f64 / 1024.0;
    let moe = m.id.contains("-a3b") || m.id.contains("A3B");
    if vram >= m.need_gb {
        "gpu"
    } else if vram >= 4.0 && vram + ram * 0.6 >= m.need_gb && (moe || vram >= m.need_gb * 0.6) {
        "mixed"
    } else if ram * 0.6 >= m.need_gb && m.size_gb <= 4.0 {
        "cpu"
    } else {
        "no"
    }
}

/// A model on this PC that knows more than `id` and still fits the graphics card: the smallest such one of `here`.
pub fn bigger<'a>(id: &str, here: &[&'a Model], pc: &Pc) -> Option<&'a Model> {
    let now = CATALOG.iter().find(|m| m.id == id)?;
    here.iter().filter(|m| m.role == now.role && m.size_gb > now.size_gb && fit(m, pc) == "gpu").min_by(|a, b| a.size_gb.total_cmp(&b.size_gb)).copied()
}

/// The best model of a role that runs well here: the largest that fits on the card, otherwise
/// the largest usable one partly in RAM, otherwise the smallest.
pub fn best(role: &str, pc: &Pc) -> &'static Model {
    let of_role = || CATALOG.iter().filter(|m| m.role == role);
    of_role()
        .filter(|m| fit(m, pc) == "gpu")
        .max_by(|a, b| a.need_gb.total_cmp(&b.need_gb))
        .or_else(|| of_role().filter(|m| fit(m, pc) == "mixed").max_by(|a, b| a.need_gb.total_cmp(&b.need_gb)))
        .or_else(|| of_role().filter(|m| fit(m, pc) == "cpu").max_by(|a, b| a.need_gb.total_cmp(&b.need_gb)))
        .unwrap_or_else(|| of_role().min_by(|a, b| a.need_gb.total_cmp(&b.need_gb)).expect("catalog"))
}

/// Everything the Settings page shows: the PC, the two suggestions and every model with how it fits.
pub fn advice() -> Value {
    let pc = pc();
    let providers = crate::moon::detect();
    let ollama: Vec<String> = providers.iter().filter(|p| p.kind == "ollama").flat_map(|p| p.models.clone()).collect();
    let in_ollama = |id: &str| ollama.iter().any(|m| m == id || m.trim_end_matches(":latest") == id || m.starts_with(&format!("{id}:")));
    let list: Vec<Value> = CATALOG
        .iter()
        .map(|m| {
            let local = crate::engine::has(m);
            // a download stopped part way is shown, to go on with or to delete: it was left on disk
            // unseen, several GB of it, once Settings had been closed
            let partial = if local { 0 } else { crate::engine::partial(m) };
            json!({"model": m, "fit": fit(m, &pc), "installed": local || in_ollama(m.id), "source": if local { crate::engine::KIND } else if in_ollama(m.id) { "ollama" } else { "" }, "partial": partial, "fast": crate::engine::fast_state(m.id), "fast_gb": crate::engine::fast_kind(m).map(|f| f.1)})
        })
        .collect();
    let dir = crate::engine::models_dir();
    json!({
        "pc": pc,
        "agent": best("agent", &pc).id,
        "vision": best("vision", &pc).id,
        "models": list,
        "dir": dir.display().to_string(),
        "free": crate::engine::free_bytes(&dir),
        "pulling": crate::engine::pulling(),
        "loaded": crate::engine::loaded(),
        "engine": crate::engine::engine_exe().is_some(),
        "lm": crate::lmfiles::list(),
    })
}

/// Which provider has a model: FoolMoon's own engine when it was downloaded here, else Ollama.
pub fn source(id: &str) -> &'static str {
    match CATALOG.iter().find(|m| m.id == id) {
        Some(m) if crate::engine::has(m) => crate::engine::KIND,
        None if crate::lmfiles::find(id).is_some() => crate::engine::KIND,
        _ => "ollama",
    }
}

/// Downloads a model with FoolMoon's own engine, reporting progress as `model-pull`.
pub fn pull(id: &str) -> Result<(), String> {
    crate::engine::pull(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(vram: u64, ram: u64) -> Pc {
        Pc { gpu: String::new(), vram_mb: vram * 1024, ram_mb: ram * 1024, cores: 8 }
    }

    #[test]
    fn a_bigger_one_takes_over_when_it_fits() {
        let of = |ids: &[&str]| CATALOG.iter().filter(|m| ids.contains(&m.id)).collect::<Vec<_>>();
        let all = of(&["qwen3.5:2b", "qwen3.5:4b", "qwen3.5:9b", "qwen3.5:27b", "qwen3-vl:8b"]);
        assert_eq!(bigger("qwen3.5:2b", &all, &pc(16, 32)).map(|m| m.id), Some("qwen3.5:4b"));
        assert_eq!(bigger("qwen3.5:4b", &all, &pc(16, 32)).map(|m| m.id), Some("qwen3.5:9b"));
        assert!(bigger("qwen3.5:9b", &all, &pc(16, 32)).is_none(), "27B does not fit 16 GB");
        assert!(bigger("qwen3.5:4b", &of(&["qwen3.5:4b"]), &pc(24, 32)).is_none(), "nothing bigger here");
        assert!(bigger("a model of LM Studio", &all, &pc(24, 64)).is_none());
    }

    #[test]
    fn suggests_models_for_the_hardware() {
        assert_eq!(best("agent", &pc(0, 8)).id, "qwen3.5:2b", "no card, 8 GB");
        assert_eq!(best("agent", &pc(0, 16)).id, "qwen3.5:4b", "no card, 16 GB");
        assert_eq!(best("agent", &pc(8, 16)).id, "qwen3.5:9b", "8 GB card");
        assert_eq!(best("agent", &pc(12, 32)).id, "qwen3.5:9b", "a model that fits the card beats a bigger one split with RAM");
        assert_eq!(fit(&CATALOG[4], &pc(12, 32)), "mixed");
        assert_eq!(best("agent", &pc(24, 32)).id, "qwen3.5:27b", "24 GB card");
        assert_eq!(best("vision", &pc(6, 16)).id, "qwen3-vl:4b");
        assert_eq!(best("vision", &pc(8, 16)).id, "qwen3-vl:8b");
        assert_eq!(best("vision", &pc(24, 64)).id, "hf.co/Hcompany/Holo-3.1-35B-A3B-GGUF");
        assert_eq!(fit(&CATALOG[3], &pc(0, 16)), "no");
        assert_eq!(fit(&CATALOG[2], &pc(8, 16)), "gpu");
    }
}
