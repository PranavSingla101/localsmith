//! Finding models, reading GGUF headers, "will it fit?", and the one loaded model (Backend 3
//! sections 2, 4, 5 and 10). Only the header is read; a model is loaded only through `Slot`.

use crate::engine::{self, CONTEXT, Engine, IDLE_SECS, Measured};
use crate::mac::{Fit, fit};
use crate::proto::{Checked, EngineKind, Event, ModelState};
use serde::{Deserialize, Serialize};
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const GB: u64 = 1 << 30;
const MAX_HEADER: u64 = 64 << 20;

/// What a GGUF header says, kept with the file's size and time so it's read once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub arch: String,
    pub name: String,
    /// "model", "draft", "vision", "part" (a later piece of a split model) or "table" (a later
    /// piece holding only Qwen 4's n-gram table, which is read from the disk, not memory).
    pub kind: String,
    pub layers: u32,
    pub trained: u64,
    pub kv_heads: Vec<u32>,
    pub kv_len: u32,
    pub kv_len_short: u32,
    pub window: u32,
    pub short: Vec<bool>,
    pub efforts: bool,
    /// The efforts the chat template names ("low", "medium", "high"); Qwen 4's has no medium.
    /// None: saved before this was read, so the header is read again.
    #[serde(default)]
    pub levels: Option<Vec<String>>,
    pub tokenizer: String,
    pub modified: u64,
    /// Only every nth layer keeps full context; the others keep a small fixed state (Qwen 3.6,
    /// 3.8 and 4: 4). Some(0): every layer. None: saved before this was read, so read again.
    #[serde(default)]
    pub full_every: Option<u32>,
    /// The model a helper's header says it was made for, such as "Qwen4 35B A3B"; "" if it doesn't
    /// say. None: saved before this was read, so read again.
    #[serde(default)]
    pub made_for: Option<String>,
}

impl Facts {
    /// One of the architecture's own facts, such as "block_count", from a header or from Ollama.
    pub fn set(&mut self, field: &str, nums: &[u64]) {
        let one = nums.first().copied().unwrap_or(0);
        match field {
            "block_count" => self.layers = one as u32,
            "context_length" => self.trained = one,
            "attention.head_count_kv" => self.kv_heads = nums.iter().map(|&n| n as u32).collect(),
            "attention.key_length" | "attention.value_length" => self.kv_len += one as u32,
            "attention.key_length_swa" | "attention.value_length_swa" => self.kv_len_short += one as u32,
            "attention.sliding_window" => self.window = one as u32,
            // A GGUF file names each layer; Ollama gives one number, the length of the repeat,
            // whose last layer is full (as llama.cpp reads it): 4 is short, short, short, full.
            "attention.sliding_window_pattern" if nums.len() == 1 && one > 1 => {
                self.short = (1..=one).map(|i| i < one).collect()
            }
            "attention.sliding_window_pattern" => self.short = nums.iter().map(|&n| n != 0).collect(),
            "full_attention_interval" => self.full_every = Some(one as u32),
            _ => {}
        }
    }
}

pub struct Header<R> {
    pub r: R,
    pub read: u64,
}

impl<R: Read + Seek> Header<R> {
    pub fn bytes<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut b = [0; N];
        self.r.read_exact(&mut b).map_err(|e| format!("the header is cut short: {e}"))?;
        self.read += N as u64;
        if self.read > MAX_HEADER { Err("the header is impossibly big".into()) } else { Ok(b) }
    }
    pub fn len(&mut self, most: u64) -> Result<u64, String> {
        let n = u64::from_le_bytes(self.bytes()?);
        if n > most || self.read + n > MAX_HEADER { Err(format!("a length of {n} is impossible")) } else { Ok(n) }
    }
    pub fn string(&mut self, keep: bool) -> Result<String, String> {
        let n = self.len(16 << 20)?;
        self.read += n;
        if !keep {
            return self.r.seek_relative(n as i64).map_err(|e| e.to_string()).map(|_| String::new());
        }
        let mut s = vec![0; n as usize];
        self.r.read_exact(&mut s).map_err(|e| format!("the header is cut short: {e}"))?;
        String::from_utf8(s).map_err(|_| "a header string isn't UTF-8".into())
    }
    /// One value as a list of numbers, or a string. Long lists of other things are skipped.
    pub fn value(&mut self, kind: u32, keep: bool) -> Result<(Vec<u64>, String), String> {
        let n = match kind {
            0 | 1 | 7 => self.bytes::<1>()?[0] as u64,
            2..=3 => u16::from_le_bytes(self.bytes()?) as u64,
            4..=6 => u32::from_le_bytes(self.bytes()?) as u64,
            10..=12 => u64::from_le_bytes(self.bytes()?),
            8 => return Ok((vec![], self.string(keep)?)),
            9 => {
                let (inner, count) = (u32::from_le_bytes(self.bytes()?), self.len(MAX_HEADER)?);
                let mut all = Vec::new();
                for _ in 0..count {
                    let v = self.value(inner, false)?.0;
                    all.extend(v.into_iter().filter(|_| inner != 8 && count <= 4096));
                }
                return Ok((all, String::new()));
            }
            _ => return Err(format!("unknown value type {kind}")),
        };
        Ok((vec![n], String::new()))
    }
}

/// Reads a GGUF file's header only. A damaged or impossible header is refused.
pub fn read_header(path: &Path) -> Result<Facts, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Header { r: BufReader::with_capacity(1 << 20, f), read: 0 };
    if &h.bytes::<4>()? != b"GGUF" || !(2..=3).contains(&u32::from_le_bytes(h.bytes()?)) {
        return Err("not a GGUF file".into());
    }
    let (tensors, count) = (h.len(1 << 20)?, h.len(100_000)?);
    let mut facts = Facts { kind: "model".into(), full_every: Some(0), ..Facts::default() };
    facts.made_for = Some(String::new());
    let (mut ty, mut split, mut template) = (String::new(), 0, String::new());
    for _ in 0..count {
        let key = h.string(true)?;
        let kind = u32::from_le_bytes(h.bytes()?);
        let keep = !key.starts_with("tokenizer.ggml.") || key == "tokenizer.ggml.pre";
        let (nums, text) = h.value(kind, keep)?;
        let field = key.strip_prefix(&format!("{}.", facts.arch)).unwrap_or("-");
        match (key.as_str(), field) {
            ("general.architecture", _) => facts.arch = text,
            ("general.basename", _) => facts.name = text,
            ("general.name", _) if facts.name.is_empty() => facts.name = text,
            ("general.type", _) => ty = text,
            ("general.base_model.0.name", _) => facts.made_for = Some(text),
            ("split.no", _) => split = nums.first().copied().unwrap_or(0),
            ("tokenizer.ggml.pre", _) => facts.tokenizer = text,
            ("tokenizer.chat_template", _) => template = text,
            (_, field) => facts.set(field, &nums),
        }
    }
    facts.efforts = template.contains("reasoning_effort");
    let named = |w: &&&str| template.contains(&format!("\"{w}\"")) || template.contains(&format!("'{w}'"));
    facts.levels = Some(["low", "medium", "high"].iter().filter(named).map(|w| w.to_string()).collect());
    if ["", "bf16", "f16", "fp16", "f32", "fp32"].contains(&facts.name.to_lowercase().as_str()) {
        facts.name = file_label(path); // a header named only by its number format, such as "Bf16"
    }
    let table = split > 0 && tensors > 0 && tensors <= 4 && only_table(&mut h, tensors)?;
    facts.kind = match () {
        _ if ty == "mmproj" || facts.arch == "clip" => "vision",
        _ if table => "table",
        _ if split > 0 => "part",
        _ if facts.arch == "dflash" || path.to_string_lossy().to_lowercase().contains("draft") => "draft",
        _ => "model",
    }
    .into();
    if facts.kind == "model" && (facts.layers == 0 || facts.layers > 1024 || facts.kv_len == 0) {
        return Err("the header's sizes are impossible".into());
    }
    Ok(facts)
}

/// A file's name without `.gguf` and any `-00001-of-00002` part number.
fn file_label(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
    let split = stem.rsplit_once("-of-").and_then(|(head, _)| head.rsplit_once('-')).map(|(name, _)| name);
    split.unwrap_or(stem).to_string()
}

/// True if every tensor is the n-gram table, `per_layer_token_embd`. llama.cpp reads it from
/// the disk a row at a time, so it takes no memory to speak of.
fn only_table<R: Read + Seek>(h: &mut Header<R>, tensors: u64) -> Result<bool, String> {
    let mut all = true;
    for _ in 0..tensors {
        all &= h.string(true)?.starts_with("per_layer_token_embd");
        let dims = u32::from_le_bytes(h.bytes()?);
        if dims > 8 {
            return Err("a tensor has impossible dimensions".into());
        }
        (0..dims).try_for_each(|_| h.bytes::<8>().map(|_| ()))?;
        h.bytes::<4>()?; // the type
        h.bytes::<8>()?; // the offset
    }
    Ok(all)
}

/// A clean name and a build from a file's name or an Ollama tag: "Qwen4-35B-A3B-UD-Q2_K_XL"
/// is "Qwen 4 35B" and "UD-Q2_K_XL"; "gemma4:12b" is "Gemma 4 12B". Shrinking words go to the
/// build; active-size words ("A3B"), "It" and "Instruct" are left out. `maker`, if any, leads
/// the build.
pub fn shown(raw: &str, maker: &str) -> (String, String) {
    let (mut words, mut build) = (vec![], vec![]);
    let parts = raw.split(['-', ':', ' ']).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("latest"));
    for (i, t) in parts.enumerate() {
        let lower = t.to_ascii_lowercase();
        if is_size(t) {
            words.push(t.to_ascii_uppercase());
        } else if (t.len() > 2 && lower.starts_with('a') && is_size(&t[1..]))
            || ["it", "instruct", "gguf"].contains(&&*lower)
        {
            continue;
        } else if i > 0 && is_shrink(t) {
            build.push(t.to_ascii_uppercase());
        } else {
            words.push(word(t));
        }
    }
    let build = format!("{maker} {}", build.join("-")).trim().to_string();
    (words.join(" "), build)
}

/// "35B", "1.5b".
fn is_size(t: &str) -> bool {
    let n = t.trim_end_matches(['b', 'B']);
    n.len() + 1 == t.len() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// A shrinking word: "Q4_K_M", "iq2_xxs", "UD", or any word in capitals that isn't a number
/// ("GSQ", "RCO").
fn is_shrink(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    let q = l
        .strip_prefix('i')
        .unwrap_or(&l)
        .strip_prefix('q')
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    let capitals = t.chars().any(|c| c.is_ascii_uppercase()) && !t.chars().any(|c| c.is_ascii_lowercase());
    q || ["ud", "f16", "bf16", "fp16"].contains(&&*l) || capitals
}

/// "qwen3.6" is "Qwen 3.6"; "Mini" stays.
fn word(t: &str) -> String {
    let letters = t.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(t.len());
    let mut w = t[..1].to_ascii_uppercase() + &t[1..];
    if letters >= 3 && t[letters..].starts_with(|c: char| c.is_ascii_digit()) {
        w.insert(letters, ' ');
    }
    w
}

/// A model file found on this Mac, with its draft if there's one beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub key: String,
    /// The name shown: the header's, with the Hugging Face account in front when two
    /// accounts' files share it, such as "ISTA-DASLab-Qwen4-35B-A3B".
    pub name: String,
    pub file: PathBuf,
    pub size: u64,
    pub draft: Option<(PathBuf, u64)>,
    pub facts: Facts,
}

/// Every GGUF file under `folders`, sorted: models, with drafts attached by name and word
/// list. `known` gives remembered facts for a file of this size and time, to skip rereading.
/// A helper under another name is attached by what its header says (see `was_made_for`).
pub fn find(folders: &[PathBuf], known: &dyn Fn(&Path, u64, u64) -> Option<Facts>) -> Vec<Found> {
    let mut files = Vec::new();
    folders.iter().for_each(|f| walk(f, 0, &mut files));
    let mut all: Vec<Found> = files
        .into_iter()
        .filter_map(|file| {
            let meta = std::fs::metadata(&file).ok()?; // follows the cache's links to its blobs
            let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            let facts = known(&file, meta.len(), modified).or_else(|| read_header(&file).ok())?;
            let key = facts.name.to_lowercase().replace(' ', "-");
            let size = if facts.kind == "model" { whole_size(&file, meta.len())? } else { meta.len() };
            let name = facts.name.clone();
            Some(Found { key, name, file, size, draft: None, facts: Facts { modified, ..facts } })
        })
        .collect();
    let drafts: Vec<Found> = all.iter().filter(|f| f.facts.kind == "draft").cloned().collect();
    all.retain(|f| f.facts.kind == "model");
    for m in &mut all {
        let same = |d: &&Found| d.facts.name == m.facts.name && d.facts.tokenizer == m.facts.tokenizer;
        let made = |d: &&Found| was_made_for(d, m);
        m.draft = drafts.iter().find(same).or_else(|| drafts.iter().find(made)).map(|d| (d.file.clone(), d.size));
    }
    let keys: Vec<String> = all.iter().map(|m| m.key.clone()).collect();
    for m in all.iter_mut().filter(|m| keys.iter().filter(|k| **k == m.key).count() > 1) {
        m.name = format!("{}-{}", owner(&m.file), m.facts.name);
        m.key = m.name.to_lowercase().replace(' ', "-");
    }
    all.sort_by(|a, b| a.key.cmp(&b.key));
    all.dedup_by(|a, b| a.key == b.key); // the same account's file twice, such as in two snapshots
    all
}

/// Whether a helper came in the model's own download and its header says it was made for that
/// model. Its own name can be anything: Qwen 4's is called "Df2_Hf".
fn was_made_for(helper: &Found, m: &Found) -> bool {
    let download = |f: &Found| {
        let mut up = f.file.ancestors();
        up.find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("models--"))).map(Path::to_path_buf)
    };
    let plain = |name: &str| name.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "");
    let made_for = plain(helper.facts.made_for.as_deref().unwrap_or_default());
    helper.facts.arch == "dflash"
        && !made_for.is_empty()
        && made_for == plain(&m.facts.name)
        && download(helper).is_some_and(|d| Some(d) == download(m))
}

/// Who a file came from: the account in a Hugging Face cache folder (`models--<account>--<repo>`),
/// or else the folder it's in.
fn owner(file: &Path) -> String {
    let account = |p: &Path| Some(p.file_name()?.to_str()?.strip_prefix("models--")?.split("--").next()?.to_string());
    let folder = || file.parent()?.file_name()?.to_str().map(str::to_string);
    file.ancestors().find_map(account).or_else(folder).unwrap_or_default()
}

/// A model's files, in order: a split model's first file is named `-00001-of-0000n`, and the
/// engine finds the rest beside it by name. A file that isn't split is its only part.
pub fn parts(first: &Path) -> Vec<PathBuf> {
    let name = first.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".gguf"));
    let split = name.and_then(|n| n.rsplit_once("-00001-of-"));
    let Some((stem, count, n)) = split.and_then(|(s, c)| Some((s, c, c.parse::<u32>().ok()?))) else {
        return vec![first.into()];
    };
    (1..=n).map(|k| first.with_file_name(format!("{stem}-{k:05}-of-{count}.gguf"))).collect()
}

/// A model's size with every part, for the memory check. An n-gram table part is left out, as
/// it stays on the disk. None if a part is missing, as the engine couldn't load it.
fn whole_size(first: &Path, size: u64) -> Option<u64> {
    parts(first).iter().skip(1).try_fold(size, |total, part| {
        let len = std::fs::metadata(part).ok()?.len();
        Some(total + if read_header(part).is_ok_and(|f| f.kind == "table") { 0 } else { len })
    })
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "gguf") {
            out.push(p);
        } else if depth < 4 && e.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&p, depth + 1, out);
        }
    }
}

/// Context memory in bytes, as (full layers, short layers). Short layers keep their window
/// plus one batch of 512 tokens. With `full_every`, only every nth layer keeps context, as
/// llama.cpp counts them: the others hold a fixed state, within the 1 GB spare.
pub fn context_bytes(f: &Facts, tokens: u64, bytes_per: f64) -> (u64, u64) {
    let (mut full, mut short) = (0.0, 0.0);
    let every = f.full_every.unwrap_or(0).max(1) as usize;
    for layer in (0..f.layers as usize).filter(|l| (l + 1) % every == 0) {
        let heads = f.kv_heads.get(layer).or(f.kv_heads.first()).copied().unwrap_or(1) as f64;
        let len = if f.kv_len_short > 0 { f.kv_len_short } else { f.kv_len } as f64;
        let repeat = if f.short.len() > 1 { layer % f.short.len() } else { layer }; // a repeat, or each layer
        if f.short.get(repeat).copied().unwrap_or(false) && f.window > 0 {
            short += tokens.min(f.window as u64 + 512) as f64 * heads * len * bytes_per;
        } else {
            full += tokens as f64 * heads * f.kv_len as f64 * bytes_per;
        }
    }
    (full as u64, short as u64)
}

/// need = file + context memory + checkpoints + helper + 1 GB, with context memory in 8 bits
/// (q8_0: 34 bytes per 32). A checkpoint saves the short layers, and 2 are kept.
pub fn need(file: u64, f: &Facts, helper: u64, bytes_per: f64) -> u64 {
    let (full, short) = context_bytes(f, CONTEXT as u64, bytes_per);
    file + full + short * 3 + helper + GB
}

/// Test-task scores that come with the app, so a new Mac starts with them (evals/README.md):
/// engine, build, size, passed, of. Each is for one exact build on one engine. A GGUF file is
/// named by its Hugging Face account and file; an Ollama tag doesn't say how the model was
/// shrunk, so its size must match too.
const SCORES: [(EngineKind, &str, u64, u32, u32); 5] = [
    (EngineKind::Llama, "unsloth/Qwen4-35B-A3B-UD-Q2_K_XL", 0, 26, 30),
    (EngineKind::Llama, "unsloth/Inkling-2-Mini-UD-IQ3_XXS", 0, 25, 30),
    (EngineKind::Llama, "unsloth/Muse-Glimmer-1.5-30B-UD-Q4_K_XL", 0, 3, 3),
    (EngineKind::Ollama, "qwen3-coder:30b", 18_556_700_761, 5, 30),
    (EngineKind::Ollama, "gemma4:12b", 7_714_091_504, 0, 3),
];

/// The score that comes with the app for this build, if there's one.
pub fn shipped(engine: EngineKind, build: &str, size: u64) -> Option<Checked> {
    let s = SCORES.iter().find(|s| s.0 == engine && s.1 == build && (s.2 == 0 || s.2 == size))?;
    Some(Checked { passed: s.3, of: s.4 })
}

/// The first busy file that exists, such as another project's eval lock. `~` is your home.
pub fn busy(list: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let path = |l: &str| l.strip_prefix("~/").map_or_else(|| PathBuf::from(l), |rest| home.join(rest));
    list.lines().map(str::trim).filter(|l| !l.is_empty()).map(path).find(|p| p.exists())
}
/// Where model events go, such as the pipe.
pub type Say<'a> = &'a mut dyn FnMut(Event);

/// The one loaded model. Only one runs at a time; only Localsmith's own is unloaded.
#[derive(Default)]
pub struct Slot {
    engine: Option<Box<dyn Engine>>,
    pub key: String,
    used: Option<Instant>,
}

impl Slot {
    /// The loaded model, and the memory it holds in bytes (0 with none).
    pub fn loaded(&self) -> Option<&str> {
        self.engine.as_ref().map(|_| self.key.as_str())
    }
    pub fn memory(&self) -> u64 {
        self.engine.as_ref().map_or(0, |e| e.memory())
    }

    /// The loaded engine, for a reply; counts as use, for idle unloading.
    pub fn engine(&mut self) -> Option<&mut Box<dyn Engine>> {
        self.used = Some(Instant::now());
        self.engine.as_mut()
    }

    /// Checks (busy file, memory), unloads the old model, loads, tests. `anyway` is your answer
    /// when it doesn't fit; red memory pressure still refuses. The engine itself
    /// checks its file, fingerprint and cloud mark again inside `load`.
    pub fn load(
        &mut self,
        key: &str,
        mut e: Box<dyn Engine>,
        need: u64,
        busy: &str,
        anyway: bool,
        say: Say,
    ) -> Result<Measured, String> {
        if let Some(f) = self::busy(busy) {
            return Err(format!("{} exists, so no model is loaded", f.display()));
        }
        let ours = self.engine.as_ref().map_or(0, |e| e.memory());
        let low_memory = match crate::mac::memory().map(|m| fit(need, &m, ours)) {
            Some(Fit::Red) => return Err("memory pressure is red, so nothing new is loaded".into()),
            Some(Fit::OverGpu(why)) => return Err(format!("it can't load on this Mac: {why}")),
            Some(Fit::TooBig(why)) if !anyway => return Err(format!("it doesn't fit: {why}")),
            Some(Fit::TooBig(_)) => true, // you chose to load it anyway
            fits => fits == Some(Fit::LowMemory),
        };
        self.unload(say)?;
        let state = |s| Event::Model { model: key.into(), state: s, percent: None };
        say(state(ModelState::Loading));
        let started = Instant::now();
        let tested = e.load().and_then(|l| Ok((l, engine::test(&mut *e)?)));
        let (loaded, speed) = match tested {
            Ok(t) => t,
            Err(why) => {
                let _ = e.unload();
                say(state(ModelState::Failed));
                return Err(why);
            }
        };
        (self.engine, self.key, self.used) = (Some(e), key.into(), Some(Instant::now()));
        say(state(ModelState::Ready));
        let load_ms = started.elapsed().as_millis() as u64;
        Ok(Measured { load_ms, memory: loaded.memory, speed, low_memory, note: loaded.note })
    }

    pub fn unload(&mut self, say: Say) -> Result<(), String> {
        let Some(mut e) = self.engine.take() else { return Ok(()) };
        let state = |s| Event::Model { model: self.key.clone(), state: s, percent: None };
        say(state(ModelState::Unloading));
        let r = e.unload();
        say(state(if r.is_ok() { ModelState::Unloaded } else { ModelState::Failed }));
        r
    }

    /// Unloads after `IDLE_SECS` unused. True if it did.
    pub fn unload_if_idle(&mut self, now: Instant, say: Say) -> bool {
        let idle = self.used.is_some_and(|u| now.saturating_duration_since(u).as_secs() >= IDLE_SECS);
        idle && self.engine.is_some() && self.unload(say).is_ok()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::engine::tests::{Fake, says};
    use crate::proto::tests::Rng;
    use std::time::Duration;

    #[test]
    fn a_score_comes_only_with_the_very_build_that_was_tested() {
        let score = |e, build: &str, size| shipped(e, build, size).map(|c| (c.passed, c.of));
        let (llama, ollama) = (EngineKind::Llama, EngineKind::Ollama);
        assert_eq!(score(llama, "unsloth/Qwen4-35B-A3B-UD-Q2_K_XL", 1), Some((26, 30)));
        for other in ["unsloth/Qwen4-35B-A3B-UD-Q3_K_XL", "someone/Qwen4-35B-A3B-UD-Q2_K_XL", "Qwen4-35B-A3B"] {
            assert_eq!(score(llama, other, 1), None, "{other}");
        }
        assert_eq!(score(ollama, "unsloth/Qwen4-35B-A3B-UD-Q2_K_XL", 1), None, "another engine");
        assert_eq!(score(ollama, "qwen3-coder:30b", 18_556_700_761), Some((5, 30)), "weak ones are told too");
        assert_eq!(score(ollama, "qwen3-coder:30b", 18_556_700_762), None, "the tag now holds another file");
        assert!(SCORES.iter().all(|s| s.3 <= s.4 && s.4 > 0 && (s.0 == llama || s.2 > 0)));
    }

    /// Writes a small GGUF header: (key, type, value bytes).
    pub fn gguf(kvs: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
        gguf_with(kvs, &[])
    }
    /// The same, with tensor entries of these names (2 dimensions each).
    fn gguf_with(kvs: &[(&str, u32, Vec<u8>)], tensors: &[&str]) -> Vec<u8> {
        let mut b = b"GGUF".to_vec();
        b.extend(3u32.to_le_bytes());
        b.extend((tensors.len() as u64).to_le_bytes());
        b.extend((kvs.len() as u64).to_le_bytes());
        for (k, t, v) in kvs {
            b.extend((k.len() as u64).to_le_bytes());
            b.extend(k.as_bytes());
            b.extend(t.to_le_bytes());
            b.extend(v);
        }
        for name in tensors {
            b.extend((name.len() as u64).to_le_bytes());
            b.extend(name.as_bytes());
            b.extend(2u32.to_le_bytes());
            [2048u64, 128].iter().for_each(|d| b.extend(d.to_le_bytes()));
            b.extend(30u32.to_le_bytes()); // the type
            b.extend(0u64.to_le_bytes()); // the offset
        }
        b
    }
    pub fn s(v: &str) -> (u32, Vec<u8>) {
        let mut b = (v.len() as u64).to_le_bytes().to_vec();
        b.extend(v.as_bytes());
        (8, b)
    }
    fn n(v: u32) -> (u32, Vec<u8>) {
        (4, v.to_le_bytes().to_vec())
    }
    pub fn kv(k: &str, (t, v): (u32, Vec<u8>)) -> (&str, u32, Vec<u8>) {
        (k, t, v)
    }
    fn small(name: &str, arch: &str) -> Vec<u8> {
        gguf(&[
            kv("general.architecture", s(arch)),
            kv("general.basename", s(name)),
            kv("tokenizer.ggml.pre", s("words")),
            kv(&format!("{arch}.block_count"), n(4)),
            kv(&format!("{arch}.attention.head_count_kv"), n(2)),
            kv(&format!("{arch}.attention.key_length"), n(64)),
            kv(&format!("{arch}.attention.value_length"), n(64)),
            kv("tokenizer.chat_template", s("{{ reasoning_effort }}")),
        ])
    }

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("lsm-models-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn put(&self, name: &str, data: &[u8]) -> PathBuf {
            let p = self.0.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, data).unwrap();
            p
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_the_real_inkling_header_if_this_mac_has_it() {
        let Some(file) =
            find(&[crate::task::hf_cache()], &|_, _, _| None).into_iter().find(|f| f.key == "inkling-2-mini")
        else {
            return println!("Inkling isn't on this Mac; skipped");
        };
        let f = &file.facts;
        assert_eq!((f.layers, f.window, f.kv_len, f.trained), (48, 1024, 256, 1_048_576));
        assert_eq!(f.short.iter().filter(|s| **s).count(), 40);
        assert!(f.efforts && file.draft.is_some(), "{file:?}");
        let (full, short) = context_bytes(f, CONTEXT as u64, 1.0625);
        let all = need(file.size, f, file.draft.as_ref().unwrap().1 + GB / 10, 1.0625);
        println!("Inkling: full {full}, short {short}, need {:.2} GB", all as f64 / GB as f64);
        assert!((500 << 20..600 << 20).contains(&full) && (120 << 20..140 << 20).contains(&short));
        assert!((13 * GB..15 * GB).contains(&all), "{all}");
    }

    #[test]
    fn a_small_header_is_read_and_sorted() {
        let t = Tmp::new("one");
        let f = read_header(&t.put("m.gguf", &small("Tiny Model", "llama"))).unwrap();
        assert_eq!(
            (f.name.as_str(), f.kind.as_str(), f.layers, f.kv_len, f.efforts),
            ("Tiny Model", "model", 4, 128, true)
        );
        assert_eq!(context_bytes(&f, 1000, 1.0), (4 * 1000 * 2 * 128, 0));
        assert_eq!(read_header(&t.put("dflash.gguf", &small("Tiny Model", "dflash"))).unwrap().kind, "draft");
        let vision = gguf(&[kv("general.architecture", s("clip")), kv("general.type", s("mmproj"))]);
        assert_eq!(read_header(&t.put("v.gguf", &vision)).unwrap().kind, "vision");
    }

    #[test]
    fn a_hybrid_model_counts_context_only_on_every_nth_layer() {
        let t = Tmp::new("hybrid");
        let header = |every: Option<u32>| {
            let mut kvs = vec![
                kv("general.architecture", s("qwen35")),
                kv("qwen35.block_count", n(65)),
                kv("qwen35.attention.head_count_kv", n(4)),
                kv("qwen35.attention.key_length", n(256)),
                kv("qwen35.attention.value_length", n(256)),
            ];
            kvs.extend(every.map(|e| kv("qwen35.full_attention_interval", n(e))));
            read_header(&t.put("q.gguf", &gguf(&kvs))).unwrap()
        };
        let (hybrid, plain) = (header(Some(4)), header(None));
        assert_eq!((hybrid.full_every, plain.full_every), (Some(4), Some(0)));
        let per_layer = 32768 * 4 * 512 * 2;
        assert_eq!(context_bytes(&hybrid, 32768, 2.0).0, 16 * per_layer, "layers 4, 8, ... 64: 16 of 65");
        assert_eq!(context_bytes(&plain, 32768, 2.0).0, 65 * per_layer);
        // Qwen 3.8 27B on Ollama: 15.18 GB file, refused at 25.0 GB before; under the 22.9 GB limit now.
        let need = need(15_183_993_522, &hybrid, 0, 2.0) as f64 / 1e9;
        assert!((18.2..18.5).contains(&need), "{need}");
    }

    #[test]
    fn names_are_clean_and_the_shrinking_goes_to_the_build() {
        let cases = [
            ("Qwen4-35B-A3B-UD-Q2_K_XL", "unsloth", ("Qwen 4 35B", "unsloth UD-Q2_K_XL")),
            ("Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS", "ISTA-DASLab", ("Qwen 4 35B", "ISTA-DASLab GSQ-RCO-IQ3_XXS")),
            ("Qwen4-35B-A3B-Unbound-RCO-IQ3_XXS", "nokeepai", ("Qwen 4 35B Unbound", "nokeepai RCO-IQ3_XXS")),
            ("Inkling-2-Mini-UD-IQ3_XXS", "unsloth", ("Inkling 2 Mini", "unsloth UD-IQ3_XXS")),
            ("Muse-Glimmer-1.5-30B-UD-Q4_K_XL", "unsloth", ("Muse Glimmer 1.5 30B", "unsloth UD-Q4_K_XL")),
            ("Gemma-4-26B-A4B-It-Q4_K_M", "", ("Gemma 4 26B", "Q4_K_M")),
            ("gemma4:12b", "", ("Gemma 4 12B", "")),
            ("muse-glimmer:30b-ud-iq2_xxs", "", ("Muse Glimmer 30B", "UD-IQ2_XXS")),
            ("qwen3.6-35b-iq3:latest", "", ("Qwen 3.6 35B", "IQ3")),
            ("qwen3-coder:30b", "", ("Qwen 3 Coder 30B", "")),
        ];
        for (raw, maker, (name, build)) in cases {
            assert_eq!(shown(raw, maker), (name.to_string(), build.to_string()), "{raw}");
        }
    }

    #[test]
    fn ollamas_one_number_pattern_counts_like_the_files_list_of_layers() {
        // Muse Glimmer: Ollama says 4; its GGUF file lists short, short, short, full, ...
        let mut ollama = Facts { layers: 52, kv_heads: vec![2], kv_len: 256, window: 2048, ..Facts::default() };
        let mut file = ollama.clone();
        ollama.set("attention.sliding_window_pattern", &[4]);
        file.set("attention.sliding_window_pattern", &(0..52).map(|i| u64::from(i % 4 != 3)).collect::<Vec<_>>());
        assert_eq!(ollama.short, [true, true, true, false]);
        assert_eq!(context_bytes(&ollama, 32768, 2.0), context_bytes(&file, 32768, 2.0));
        assert_eq!(context_bytes(&ollama, 32768, 2.0).0, 13 * 32768 * 2 * 256 * 2, "13 full layers, not 51");
        let mut one = file.clone();
        one.set("attention.sliding_window_pattern", &[1]);
        assert_eq!(
            context_bytes(&one, 32768, 2.0).0,
            51 * 32768 * 2 * 256 * 2,
            "one flag: only layer 1 is short, as before"
        );
    }

    #[test]
    fn damaged_headers_are_refused_and_never_crash() {
        let t = Tmp::new("bad");
        let good = small("X", "llama");
        let bad = |b: &[u8]| read_header(&t.put("b.gguf", b)).unwrap_err();
        assert_eq!(bad(b"GGML0000"), "not a GGUF file");
        assert!(bad(&good[..good.len() - 3]).contains("cut short"));
        let mut huge = good.clone();
        huge[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(bad(&huge).contains("impossible"));
        assert!(bad(&gguf(&[kv("general.architecture", s("llama"))])).contains("impossible"));
        assert!(bad(&gguf(&[("x", 99, vec![])])).contains("unknown value type"));
        let mut rng = Rng(7);
        for _ in 0..500 {
            let mut b = good.clone();
            for _ in 0..1 + rng.next() % 4 {
                let at = (rng.next() as usize) % b.len();
                b[at] = rng.next() as u8;
            }
            let _ = read_header(&t.put("r.gguf", &b)); // any answer, no crash
        }
    }

    #[test]
    fn find_attaches_drafts_and_skips_parts_vision_and_junk() {
        let t = Tmp::new("find");
        t.put("hub/models--a/snapshots/1/Tiny-Q4.gguf", &small("Tiny", "llama"));
        t.put("hub/models--a/snapshots/1/Tiny-draft.gguf", &small("Tiny", "llama"));
        t.put("hub/models--a/snapshots/1/mmproj.gguf", &gguf(&[kv("general.type", s("mmproj"))]));
        t.put(
            "hub/b/Big-00002-of-00002.gguf",
            &gguf(&[kv("general.basename", s("Big")), kv("split.no", (2, vec![1, 0]))]),
        );
        t.put("hub/b/notes.txt", b"not a model");
        t.put("hub/b/broken.gguf", b"GGUF");
        let found = find(&[t.0.join("hub")], &|_, _, _| None);
        assert_eq!(found.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["tiny"]);
        assert!(
            found[0].file.ends_with("Tiny-Q4.gguf") && found[0].draft.as_ref().unwrap().0.ends_with("Tiny-draft.gguf")
        );
        let remembered = Facts { name: "Remembered".into(), kind: "model".into(), ..found[0].facts.clone() };
        let again = find(&[t.0.join("hub")], &|_, _, _| Some(remembered.clone()));
        assert!(again.iter().all(|f| f.facts.name == "Remembered"), "known facts are used, not reread");
    }

    #[test]
    fn a_helper_under_another_name_goes_only_to_the_model_it_was_made_for() {
        let helper = |made_for: &str, arch: &str| {
            let base = kv("general.base_model.0.name", s(made_for));
            gguf(&[kv("general.architecture", s(arch)), kv("general.name", s("Df2_Hf")), base])
        };
        let try_with = |file: &str, data: &[u8]| {
            let t = Tmp::new("made-for");
            t.put("hub/models--a--Tiny/snapshots/1/Q2/Tiny.gguf", &small("Tiny-4B", "llama"));
            t.put(file, data);
            find(&[t.0.join("hub")], &|_, _, _| None).remove(0).draft.map(|d| d.0.file_name().unwrap().to_owned())
        };
        let (here, good) = ("hub/models--a--Tiny/snapshots/1/MTP/dflash-Tiny.gguf", helper("Tiny 4B", "dflash"));
        assert_eq!(try_with(here, &good).unwrap(), "dflash-Tiny.gguf");
        assert_eq!(try_with(here, &helper("Tiny 9B", "dflash")), None, "made for another model");
        assert_eq!(try_with(here, &helper("", "dflash")), None, "it doesn't say");
        assert_eq!(try_with("hub/models--b--Tiny/snapshots/1/dflash.gguf", &good), None, "another download");
        assert_eq!(try_with("hub/models--a--Tiny/snapshots/1/draft.gguf", &helper("Tiny 4B", "llama")), None);
    }

    /// By hand: which of this Mac's model files get a helper. Only headers are read; no model is
    /// loaded.
    #[test]
    #[ignore = "reads this Mac's own model files"]
    fn real_which_files_get_a_helper() {
        for m in find(&[crate::task::hf_cache()], &|_, _, _| None) {
            let helper = m.draft.map(|d| d.0.file_name().unwrap().to_string_lossy().into_owned());
            println!("HELPER {} <- {}", m.key, helper.as_deref().unwrap_or("none"));
        }
    }

    #[test]
    fn a_split_model_counts_every_part_and_is_left_out_if_one_is_missing() {
        let t = Tmp::new("split");
        let first = t.put("hub/b/Big-00001-of-00003.gguf", &small("Big", "llama"));
        let part = |k: u8, bytes: usize| {
            let mut b = gguf(&[kv("general.basename", s("Big")), kv("split.no", (2, vec![k, 0]))]);
            b.resize(bytes, 0);
            t.put(&format!("hub/b/Big-{:05}-of-00003.gguf", k + 1), &b)
        };
        let (second, _third) = (part(1, 5_000), part(2, 7_000));
        let whole = std::fs::metadata(&first).unwrap().len() + 12_000;
        let found = find(&[t.0.join("hub")], &|_, _, _| None);
        assert_eq!(found.iter().map(|f| (f.key.as_str(), f.size)).collect::<Vec<_>>(), [("big", whole)]);
        std::fs::remove_file(second).unwrap();
        assert!(find(&[t.0.join("hub")], &|_, _, _| None).is_empty(), "a part is missing: it can't load");
        let one = t.put("hub/c/Solo-Q4.gguf", &small("Solo", "llama"));
        assert_eq!(whole_size(&one, 9), Some(9), "a file that isn't split is its own size");
    }

    #[test]
    fn a_qwen4_ngram_table_part_is_on_the_disk_not_in_memory() {
        let t = Tmp::new("table");
        let first = t.put("hub/q/Q4-00001-of-00002.gguf", &small("Q4", "qwen4exp"));
        let split = |k: u8| kv("split.no", (2, vec![k, 0]));
        let mut table = gguf_with(&[split(1)], &["per_layer_token_embd.weight"]);
        table.resize(50_000, 0);
        t.put("hub/q/Q4-00002-of-00002.gguf", &table);
        let found = find(&[t.0.join("hub")], &|_, _, _| None);
        assert_eq!(found[0].size, std::fs::metadata(&first).unwrap().len(), "the table isn't counted");
        assert_eq!(read_header(&t.0.join("hub/q/Q4-00002-of-00002.gguf")).unwrap().kind, "table");
        let mut weights = gguf_with(&[split(1)], &["per_layer_token_embd.weight", "blk.40.ffn_up.weight"]);
        weights.resize(50_000, 0);
        let part = t.put("hub/q/Q4-00002-of-00002.gguf", &weights);
        assert_eq!(read_header(&part).unwrap().kind, "part", "a part with real weights is counted");
        let found = find(&[t.0.join("hub")], &|_, _, _| None);
        assert_eq!(found[0].size, std::fs::metadata(&first).unwrap().len() + 50_000);
    }

    #[test]
    fn two_accounts_models_of_one_name_are_both_listed_with_the_account_in_front() {
        let t = Tmp::new("clash");
        t.put("hub/models--ISTA-DASLab--Q-GGUF/snapshots/1/Q-IQ3_XXS.gguf", &small("Qwen4", "llama"));
        t.put("hub/models--unsloth--Q-GGUF/snapshots/1/Q-UD-Q2.gguf", &small("Qwen4", "llama"));
        t.put("hub/models--unsloth--Q-GGUF/snapshots/2/Q-UD-Q2.gguf", &small("Qwen4", "llama"));
        t.put("hub/models--unsloth--T-GGUF/snapshots/1/T.gguf", &small("Tiny", "llama"));
        let found = find(&[t.0.join("hub")], &|_, _, _| None);
        let seen: Vec<_> = found.iter().map(|f| (f.key.as_str(), f.name.as_str())).collect();
        assert_eq!(
            seen,
            [("ista-daslab-qwen4", "ISTA-DASLab-Qwen4"), ("tiny", "Tiny"), ("unsloth-qwen4", "unsloth-Qwen4")],
            "one account's file twice is listed once; a name nobody shares keeps no account"
        );
        assert!(found.iter().all(|f| f.facts.name != "ISTA-DASLab-Qwen4"), "the saved header is left as it is");
    }

    #[test]
    fn the_efforts_a_chat_template_names_are_read() {
        let t = Tmp::new("levels");
        let with = |template: &str| {
            let b = gguf(&[
                kv("general.architecture", s("llama")),
                kv("general.name", s("M")),
                kv("tokenizer.chat_template", s(template)),
                kv("llama.block_count", n(4)),
                kv("llama.attention.head_count_kv", n(2)),
                kv("llama.attention.key_length", n(64)),
                kv("llama.attention.value_length", n(64)),
            ]);
            read_header(&t.put("M.gguf", &b)).unwrap().levels.unwrap()
        };
        let qwen4 = "{%- if reasoning_effort not in ('xhigh', 'high', 'low', 'off') -%}";
        assert_eq!(with(qwen4), ["low", "high"], "Qwen 4's names no medium");
        let inkling = r#"{%- set effort_map = {"low": 0.2, "medium": 0.7, "high": 0.9} -%} reasoning_effort"#;
        assert_eq!(with(inkling), ["low", "medium", "high"]);
        assert!(with("no efforts here").is_empty());
    }

    #[test]
    fn a_header_named_only_bf16_is_named_by_its_file() {
        let t = Tmp::new("bf16");
        let mut b = gguf(&[
            kv("general.architecture", s("llama")),
            kv("general.name", s("Bf16")),
            kv("llama.block_count", n(4)),
            kv("llama.attention.head_count_kv", n(2)),
            kv("llama.attention.key_length", n(64)),
            kv("llama.attention.value_length", n(64)),
        ]);
        let unbound = t.put("Qwen4-Unbound-RCO-IQ3_XXS-00001-of-00002.gguf", &b);
        assert_eq!(read_header(&unbound).unwrap().name, "Qwen4-Unbound-RCO-IQ3_XXS");
        b = small("Tiny", "llama");
        assert_eq!(read_header(&t.put("Tiny-Q4.gguf", &b)).unwrap().name, "Tiny", "a real name is kept");
        assert_eq!(file_label(Path::new("/m/Solo-Q4.gguf")), "Solo-Q4");
    }

    #[test]
    fn a_busy_file_is_found_with_home_expanded() {
        let t = Tmp::new("busy");
        assert_eq!(busy(""), None);
        let lock = t.put("eval.lock", b"");
        assert_eq!(busy(&format!("\n  /no/such/file\n{}\n", lock.display())), Some(lock));
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        assert_eq!(busy("~/"), Some(home));
    }

    #[test]
    fn the_slot_loads_one_at_a_time_and_reports_each_step() {
        let mut slot = Slot::default();
        let mut seen = vec![];
        let mut say = |e: Event| {
            if let Event::Model { model, state, .. } = e {
                seen.push(format!("{model} {state:?}"))
            }
        };
        let m = slot.load("a", Box::new(says(&["OK"])), 0, "", false, &mut say).unwrap();
        assert!(m.speed > 0.0 && slot.loaded() == Some("a"));
        slot.load("b", Box::new(says(&["OK"])), 0, "", false, &mut say).unwrap();
        let failing = Fake { fail_load: Some("the engine stopped".into()), ..Fake::default() };
        assert_eq!(slot.load("c", Box::new(failing), 0, "", false, &mut say).unwrap_err(), "the engine stopped");
        assert_eq!(slot.loaded(), None);
        assert_eq!(
            slot.load("d", Box::new(says(&[])), 0, "", false, &mut say).unwrap_err(),
            "the model loaded but its test reply was empty"
        );
        let want = ["a Loading", "a Ready", "a Unloading", "a Unloaded", "b Loading", "b Ready"]
            .into_iter()
            .chain(["b Unloading", "b Unloaded", "c Loading", "c Failed", "d Loading", "d Failed"]);
        let want: Vec<&str> = want.collect();
        assert_eq!(seen, want);
    }

    #[test]
    fn a_busy_file_or_red_memory_stops_a_load() {
        let t = Tmp::new("slotbusy");
        let lock = t.put("eval.lock", b"");
        let mut slot = Slot::default();
        let e =
            slot.load("a", Box::new(says(&["OK"])), 0, &lock.display().to_string(), false, &mut |_| {}).unwrap_err();
        assert!(e.ends_with("eval.lock exists, so no model is loaded"), "{e}");
        let gpu = crate::mac::memory().unwrap().gpu_limit;
        let e = slot.load("a", Box::new(says(&["OK"])), gpu + 1, "", true, &mut |_| {}).unwrap_err();
        assert!(e.starts_with("it can't load on this Mac: needs about"), "over the GPU limit, even anyway: {e}");
        assert_eq!(slot.loaded(), None);
        if crate::mac::memory().unwrap().can_free >= gpu {
            return println!("this Mac can free more than its GPU limit, so nothing is too big under it");
        }
        let e = slot.load("a", Box::new(says(&["OK"])), gpu, "", false, &mut |_| {}).unwrap_err();
        assert!(e.starts_with("it doesn't fit: needs about"), "{e}");
        assert_eq!(slot.loaded(), None);
        let m = slot.load("a", Box::new(says(&["OK"])), gpu, "", true, &mut |_| {}).unwrap();
        assert!(m.low_memory && slot.loaded() == Some("a"), "with your yes it loads, marked low memory");
    }

    #[test]
    fn an_idle_model_is_unloaded_after_ten_minutes() {
        let mut slot = Slot::default();
        slot.load("a", Box::new(says(&["OK"])), 0, "", false, &mut |_| {}).unwrap();
        let now = Instant::now();
        assert!(!slot.unload_if_idle(now + Duration::from_secs(IDLE_SECS - 5), &mut |_| {}));
        slot.used = Some(Instant::now()); // used again
        assert!(!slot.unload_if_idle(now + Duration::from_secs(IDLE_SECS - 1), &mut |_| {}));
        assert!(slot.unload_if_idle(Instant::now() + Duration::from_secs(IDLE_SECS), &mut |_| {}));
        assert_eq!(slot.loaded(), None);
        assert!(!slot.unload_if_idle(Instant::now() + Duration::from_secs(IDLE_SECS * 2), &mut |_| {}));
    }
}
