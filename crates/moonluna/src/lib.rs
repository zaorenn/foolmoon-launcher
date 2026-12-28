//! What a sentence asks for: up to three jobs in the order they were said, and for each the words it is about. The model is a reader
//! of Turkish and English (mmBERT, MIT, taught further on what people ask of a PC). It chooses out of a fixed list of jobs and points
//! at words of the sentence, so it cannot make anything up. It runs here on a few threads of the processor and needs no other program.
//!
//! A pack is a folder: `words.bin` (the jobs, their parts, how words are cut) and `weights-1.bin`, `weights-2.bin`, … (the numbers).
//! `Model::open` reads it; whoever fetched the pack has checked its signature and sums before. Nothing here writes or asks the net.

mod math;
pub mod sum;
mod read;
mod words;

use math::{Matrix, Pool, Weights};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

/// The kind of pack this engine can read. A pack made for a later one is not opened.
pub const ENGINE: u32 = 1;

/// One thing to do. `id` is the job, with its choice when it has one: "app.close", "win.bluetooth/on".
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: String,
    pub parts: Vec<(String, Part)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// Words of the sentence, with whatever ending they have there: "Ece'ye".
    Said(String),
    /// Not said, but pointed at ("close it"): what one of the last jobs was about.
    Ref(String),
}
impl Part {
    pub fn text(&self) -> &str {
        match self {
            Part::Said(s) | Part::Ref(s) => s,
        }
    }
}

/// No jobs: the sentence asks for nothing this list knows. Below `SURE` nothing is to be done with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub jobs: Vec<Job>,
    pub sure: f32,
}

/// From here on an answer is sure enough to be done. It means the same in every pack.
pub const SURE: f32 = 0.7;

struct Norm {
    w: Vec<f32>,
    b: Option<Vec<f32>>,
}
struct Layer {
    near: Option<Norm>,
    qkv: Matrix,
    out: Matrix,
    norm: Norm,
    up: Matrix,
    down: Matrix,
}

/// What a part of a job is: its place in the list of part names, the kind of thing it is, and whether the job needs it.
pub(crate) struct Own {
    pub part: usize,
    pub kind: String,
    pub must: bool,
}

pub(crate) struct Labels {
    pub classes: Vec<String>,
    pub parts: Vec<String>,
    /// For each class what it can be told.
    pub own: Vec<Vec<Own>>,
    pub danger: Vec<bool>,
}
impl Labels {
    fn class(&self, id: &str) -> Option<usize> {
        let stem = |c: &str| c.split('/').next().unwrap_or("").to_string();
        self.classes.iter().position(|c| c == id).or_else(|| self.classes.iter().position(|c| stem(c) == stem(id)))
    }
}

pub struct Model {
    /// How many of the processor's threads work on one question; four at most, half of what there is, unless set.
    pub hands: usize,
    pool: Pool,
    dim: usize,
    heads: usize,
    look_heads: usize,
    slots: usize,
    limit: usize,
    every: usize,
    window: usize,
    turn: [Vec<f32>; 2],
    line: f32,
    danger_line: f32,
    bias: f32,
    labels: Labels,
    words: words::Words,
    embed: Matrix,
    first: Norm,
    layers: Vec<Layer>,
    last: Norm,
    ask: Vec<f32>,
    look: Matrix,
    look_out: Matrix,
    norm: Norm,
    chain: Matrix,
    job: Matrix,
    name: Matrix,
    part_up: Matrix,
    part_down: Matrix,
}

/// Read-only memory-mapped file on Windows, owned bytes elsewhere or if mapping fails.
struct Chunk {
    data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    pos: usize,
}

#[cfg(windows)]
mod mmap {
    use std::ffi::c_void;
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;

    type Handle = *mut c_void;
    const PAGE_READONLY: u32 = 0x02;
    const FILE_MAP_READ: u32 = 0x04;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileMappingW(file: Handle, attrs: *const c_void, protect: u32, max_hi: u32, max_lo: u32, name: *const u16) -> Handle;
        fn MapViewOfFile(mapping: Handle, access: u32, off_hi: u32, off_lo: u32, bytes: usize) -> *const c_void;
        fn UnmapViewOfFile(base: *const c_void) -> i32;
        fn CloseHandle(h: Handle) -> i32;
    }

    pub struct Map {
        ptr: *const u8,
        len: usize,
    }
    unsafe impl Send for Map {}
    unsafe impl Sync for Map {}
    impl AsRef<[u8]> for Map {
        fn as_ref(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
        }
    }
    impl Drop for Map {
        fn drop(&mut self) {
            unsafe { UnmapViewOfFile(self.ptr.cast()) };
        }
    }

    pub fn open(file: &File) -> Option<Map> {
        let len = file.metadata().ok()?.len();
        if len == 0 || len > usize::MAX as u64 {
            return None;
        }
        unsafe {
            let h = CreateFileMappingW(file.as_raw_handle().cast(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
            if h.is_null() {
                return None;
            }
            let ptr = MapViewOfFile(h, FILE_MAP_READ, 0, 0, len as usize);
            CloseHandle(h);
            if ptr.is_null() {
                return None;
            }
            Some(Map { ptr: ptr.cast(), len: len as usize })
        }
    }
}

fn load_chunk(path: &Path) -> Result<Chunk, String> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if let Some(m) = mmap::open(&f) {
        return Ok(Chunk { data: Arc::new(m), pos: 0 });
    }
    drop(f);
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Chunk { data: Arc::new(b), pos: 0 })
}

/// Files read one after the other as if they were one, keeping full matrices zero-copy when mapped.
struct Stream {
    files: Vec<Chunk>,
}
impl Stream {
    fn fill(&mut self, mut to: &mut [u8]) -> Result<(), String> {
        while !to.is_empty() {
            let f = self.files.first_mut().ok_or("the pack is cut short")?;
            let bytes = f.data.as_ref().as_ref();
            let avail = bytes.len() - f.pos;
            if avail == 0 {
                self.files.remove(0);
                continue;
            }
            let n = avail.min(to.len());
            to[..n].copy_from_slice(&bytes[f.pos..f.pos + n]);
            f.pos += n;
            to = &mut to[n..];
        }
        Ok(())
    }
    fn bytes(&mut self, n: usize) -> Result<Vec<u8>, String> {
        if n > 1 << 30 {
            return Err("a size in the pack cannot be right".into());
        }
        let mut b = vec![0; n];
        self.fill(&mut b)?;
        Ok(b)
    }
    fn weights(&mut self, n: usize) -> Result<Weights, String> {
        if n > 1 << 30 {
            return Err("a size in the pack cannot be right".into());
        }
        while let Some(f) = self.files.first_mut() {
            let len = f.data.as_ref().as_ref().len();
            if f.pos == len {
                self.files.remove(0);
                continue;
            }
            if len - f.pos >= n {
                let offset = f.pos;
                f.pos += n;
                return Ok(Weights::Shared { buf: Arc::clone(&f.data), offset, len: n });
            }
            break;
        }
        Ok(Weights::Owned(self.bytes(n)?.into_iter().map(|b| b as i8).collect()))
    }
    fn floats(&mut self, n: usize) -> Result<Vec<f32>, String> {
        Ok(self.bytes(n * 4)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
    }
    fn matrix(&mut self, rows: usize, cols: usize, bias: bool) -> Result<Matrix, String> {
        let scale = self.floats(rows)?;
        let bias = if bias { Some(self.floats(rows)?) } else { None };
        let w = self.weights(rows * cols)?;
        Ok(Matrix { rows, cols, scale, bias, w })
    }
    fn norm(&mut self, n: usize, bias: bool) -> Result<Norm, String> {
        Ok(Norm { w: self.floats(n)?, b: if bias { Some(self.floats(n)?) } else { None } })
    }
    fn done(&mut self) -> Result<bool, String> {
        Ok(self.files.iter().all(|f| f.pos >= f.data.as_ref().as_ref().len()))
    }
}

impl Model {
    /// Reads the pack in `dir`. Says what is wrong with one that is cut short, is not a pack, or is for a later engine.
    pub fn open(dir: &Path) -> Result<Model, String> {
        let bytes = std::fs::read(dir.join("words.bin")).map_err(|e| format!("words.bin: {e}"))?;
        let mut r = words::Bytes(&bytes);
        let h = words::Head::read(&mut r)?;
        let (labels, words) = (words::labels(&mut r, &h)?, words::Words::read(&mut r, h.pieces)?);
        if !r.0.is_empty() {
            return Err("words.bin has more in it than it should".into());
        }
        let mut files = Vec::new();
        loop {
            let p = dir.join(format!("weights-{}.bin", files.len() + 1));
            if !p.is_file() {
                break;
            }
            files.push(load_chunk(&p)?);
        }
        let mut s = Stream { files };
        let (d, mid) = (h.dim, h.mid);
        let embed = s.matrix(h.pieces, d, false)?;
        let first = s.norm(d, false)?;
        let mut layers = Vec::with_capacity(h.layers);
        for i in 0..h.layers {
            layers.push(Layer {
                near: if i == 0 { None } else { Some(s.norm(d, false)?) },
                qkv: s.matrix(3 * d, d, false)?,
                out: s.matrix(d, d, false)?,
                norm: s.norm(d, false)?,
                up: s.matrix(2 * mid, d, false)?,
                down: s.matrix(d, mid, false)?,
            });
        }
        let (n, p) = (labels.classes.len(), labels.parts.len() + 1);
        let turn = |theta: f32| (0..d / h.heads / 2).map(|i| 1.0 / (theta as f64).powf(2.0 * i as f64 / (d / h.heads) as f64) as f32).collect();
        let hands = Pool::usual();
        let m = Model {
            hands,
            pool: Pool::new(16, hands),
            dim: d,
            heads: h.heads,
            look_heads: h.look_heads,
            slots: h.slots,
            limit: h.limit,
            every: h.every,
            window: h.window,
            turn: [turn(h.theta[0]), turn(h.theta[1])],
            line: h.line,
            danger_line: h.danger_line,
            bias: h.bias,
            labels,
            words,
            embed,
            first,
            layers,
            last: s.norm(d, false)?,
            ask: s.floats(h.slots * d)?,
            look: s.matrix(3 * d, d, true)?,
            look_out: s.matrix(d, d, true)?,
            norm: s.norm(d, true)?,
            chain: s.matrix(d, d, true)?,
            job: s.matrix(n, d, true)?,
            name: s.matrix(n, d, false)?,
            part_up: s.matrix(d, 3 * d, true)?,
            part_down: s.matrix(p, d, true)?,
        };
        if !s.done()? {
            return Err("the weights have more in them than they should".into());
        }
        Ok(m)
    }

    /// The jobs it knows, with their choices.
    pub fn knows(&self) -> &[String] {
        &self.labels.classes[1..]
    }

    /// What `say` asks for. `before`: the last two jobs that were done, the older first; "close it" is about them.
    /// A sentence too long to be read whole is left to others: half a message would be worse than none.
    pub fn ask(&self, say: &str, before: &[Job]) -> Answer {
        let nothing = Answer { jobs: Vec::new(), sure: 0.0 };
        let say: Vec<char> = say.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
        let before = &before[before.len().saturating_sub(2)..];
        let said = self.words.cut(&say);
        let mut past = self.words.cut(&read::past(before).chars().collect::<Vec<_>>());
        past.truncate(32);
        if said.is_empty() || said.len() + past.len() + 3 > self.limit {
            return nothing;
        }
        let mut ids = vec![self.words.start];
        ids.extend(said.iter().map(|p| p.id));
        ids.push(self.words.end);
        ids.extend(past.iter().map(|p| p.id));
        ids.push(self.words.end);
        let x = self.body(&ids, &self.pool);
        read::answer(self, &say, &said, before, &x, ids.len(), &self.pool)
    }

    /// Every piece of the sentence as `dim` numbers that hold what it means there.
    fn body(&self, ids: &[u32], pool: &Pool) -> Vec<f32> {
        let (n, d) = (ids.len(), self.dim);
        let mut x = vec![0f32; n * d];
        for (row, id) in x.chunks_exact_mut(d).zip(ids) {
            self.embed.row(*id as usize, row);
        }
        self.first.on(&mut x);
        let turns: Vec<_> = self.turn.iter().map(|f| math::turns(f, n)).collect();
        for (i, l) in self.layers.iter().enumerate() {
            let all = i % self.every == 0;
            let mut y = x.clone();
            if let Some(near) = &l.near {
                near.on(&mut y);
            }
            let qkv = l.qkv.on(&y, n, pool);
            let seen = math::attend(&qkv, n, d, self.heads, &turns[usize::from(!all)], if all { n } else { self.window });
            math::add(&mut x, &l.out.on(&seen, n, pool));
            y.copy_from_slice(&x);
            l.norm.on(&mut y);
            let up = l.up.on(&y, n, pool);
            let mid = l.up.rows / 2;
            let mut gated = vec![0f32; n * mid];
            for (g, u) in gated.chunks_exact_mut(mid).zip(up.chunks_exact(2 * mid)) {
                let (a, b) = u.split_at(mid);
                g.iter_mut().zip(a).zip(b).for_each(|((g, a), b)| *g = math::gelu(*a) * b);
            }
            math::add(&mut x, &l.down.on(&gated, n, pool));
        }
        self.last.on(&mut x);
        x
    }
}

impl Norm {
    fn on(&self, x: &mut [f32]) {
        let d = self.w.len();
        for row in x.chunks_exact_mut(d) {
            let mean = row.iter().sum::<f32>() / d as f32;
            let var = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / d as f32;
            let s = 1.0 / (var + 1e-5).sqrt();
            row.iter_mut().zip(&self.w).for_each(|(v, w)| *v = (*v - mean) * s * w);
            if let Some(b) = &self.b {
                math::add(row, b);
            }
        }
    }
}
