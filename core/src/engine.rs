//! The `Engine` interface that llama.cpp and Ollama both provide (Backend 3 section 13), the
//! pieces every reply becomes, and Stop. The rest of the core never knows which engine runs.

use crate::http::Stopper;
use crate::proto::Effort;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Localsmith always sets the context itself: Inkling's file says a million tokens.
pub const CONTEXT: u32 = 32_768;
pub const REPLY: u32 = 4_096;
pub const THINKING: u32 = 2_048;
/// Unload after this long unused (Backend 3 section 10).
pub const IDLE_SECS: u64 = 600;

/// One message as an engine is sent it. An assistant's `calls` are the tools it called; a
/// "tool" message answers the one call it holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Said {
    pub role: &'static str,
    pub text: String,
    pub thinking: Option<String>,
    pub calls: Vec<Called>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Called {
    pub id: String,
    pub name: String,
    pub args: String,
}

pub struct ChatAsk {
    pub messages: Vec<Said>,
    pub tools: Vec<Value>,
    pub effort: Option<Effort>,
    pub limit: u32,
}

/// What a reply is split into as it streams.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Thinking(String),
    Text(String),
    /// A tool call, in parts: the same `index` grows until the reply ends.
    Call {
        index: u32,
        name: String,
        args: String,
    },
}

/// How a reply ended: tokens read, reused from before, and written, and why it stopped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ended {
    pub read: u32,
    pub reused: u32,
    pub wrote: u32,
    pub why: String,
    /// Writing speed as the engine measured it, in tokens per second; 0 if it didn't say.
    pub speed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The context the engine reports, checked against the one asked for.
    pub context: u32,
    /// What it holds now, in bytes.
    pub memory: u64,
    /// Something you should know, such as "only part of it fits on the GPU, so it's slow".
    pub note: Option<String>,
}

/// What was measured on a successful load, kept in the model's record.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    pub load_ms: u64,
    pub memory: u64,
    pub speed: f64,
    pub low_memory: bool,
    pub note: Option<String>,
}

pub trait Engine: Send {
    /// Starts the model and checks it has the context asked for.
    fn load(&mut self) -> Result<Loaded, String>;
    /// Streams one reply to `out`. Ends with why = "stopped" once `stop` is used.
    fn chat(&mut self, ask: &ChatAsk, stop: &Stop, out: &mut dyn FnMut(Piece)) -> Result<Ended, String>;
    /// Tokens in `text`: exact for llama.cpp, an estimate with 10% spare for Ollama.
    fn count(&mut self, text: &str) -> Result<u32, String>;
    /// Tokens in a whole prompt, laid out as the engine will: `None` if it can't say.
    fn whole(&mut self, _said: &[Said], _tools: &[serde_json::Value]) -> Option<u32> {
        None
    }
    /// Memory the loaded model holds now, in bytes.
    fn memory(&self) -> u64;
    fn unload(&mut self) -> Result<(), String>;
}

/// Stop, shared between the thread that asks and the thread that's reading a reply. Stopping
/// closes the reply's connection, which ends generating; the reader notices at once.
#[derive(Clone, Default)]
pub struct Stop(Arc<(AtomicBool, Mutex<Option<Stopper>>)>);

impl Stop {
    pub fn stop(&self) {
        self.0.0.store(true, Ordering::SeqCst);
        if let Some(s) = self.0.1.lock().unwrap_or_else(|e| e.into_inner()).take() {
            s.stop();
        }
    }

    pub fn stopped(&self) -> bool {
        self.0.0.load(Ordering::SeqCst)
    }

    /// The flag itself, for a running command to watch.
    pub fn flag(&self) -> &AtomicBool {
        &self.0.0
    }

    /// Hands over the open reply's connection. If Stop came first, it's closed at once.
    pub fn watch(&self, s: Stopper) {
        let mut slot = self.0.1.lock().unwrap_or_else(|e| e.into_inner());
        if self.stopped() {
            s.stop();
        } else {
            *slot = Some(s);
        }
    }

    /// Ready for the next reply.
    pub fn reset(&self) {
        *self.0.1.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.0.0.store(false, Ordering::SeqCst);
    }
}

/// The test after loading: "Reply with OK", at most 8 tokens. Something must come back.
/// Returns the writing speed the engine reports, or else tokens over the whole time.
pub fn test(engine: &mut dyn Engine) -> Result<f64, String> {
    let said = Said { role: "user", text: "Reply with OK".into(), ..Default::default() };
    let ask = ChatAsk { messages: vec![said], tools: vec![], effort: None, limit: 8 };
    let (started, mut pieces) = (Instant::now(), 0);
    let end = engine.chat(&ask, &Stop::default(), &mut |_| pieces += 1)?;
    if pieces == 0 || end.wrote == 0 {
        return Err("the model loaded but its test reply was empty".into());
    }
    let rough = end.wrote as f64 / started.elapsed().as_secs_f64().max(0.001);
    Ok(if end.speed > 0.0 { end.speed } else { rough })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::time::Duration;

    /// Each ask for a chat's name the fake got: its text and effort.
    pub type Named = Arc<Mutex<Vec<(String, Option<Effort>)>>>;

    /// A fake engine: plays back `script` one piece at a time, `gap` apart, and keeps count.
    #[derive(Default)]
    pub struct Fake {
        pub script: Vec<Piece>,
        pub gap: Duration,
        pub fail_load: Option<String>,
        pub loaded: bool,
        pub loads: u32,
        pub unloads: u32,
        pub memory: u64,
        /// Every prompt it was sent, and its effort.
        pub seen: Arc<Mutex<Vec<Vec<Said>>>>,
        pub efforts: Arc<Mutex<Vec<Option<Effort>>>>,
        /// How many tools each prompt offered the model, and their names.
        pub tools: Arc<Mutex<Vec<usize>>>,
        pub names: Arc<Mutex<Vec<Vec<String>>>>,
        /// One script per reply, used before `script`: a task's steps.
        pub replies: Arc<Mutex<std::collections::VecDeque<Vec<Piece>>>>,
        /// The reply to an ask for a chat's name, kept apart from a task's steps (none by default).
        pub name: Arc<Mutex<Vec<Piece>>>,
        /// Every ask for a chat's name, and its effort.
        pub named: Named,
    }

    thread_local! {
        /// The engine dies after this many pieces of a reply, as a crashed one would.
        pub static DIE_AFTER: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
        /// What the engine says a whole prompt takes, as llama.cpp can; none by default, as Ollama.
        pub static WHOLE: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    }

    impl Engine for Fake {
        fn load(&mut self) -> Result<Loaded, String> {
            self.loads += 1;
            if let Some(e) = &self.fail_load {
                return Err(e.clone());
            }
            self.loaded = true;
            Ok(Loaded { context: CONTEXT, memory: self.memory, note: None })
        }

        fn chat(&mut self, ask: &ChatAsk, stop: &Stop, out: &mut dyn FnMut(Piece)) -> Result<Ended, String> {
            if !self.loaded {
                return Err("not loaded".into());
            }
            if ask.tools.is_empty()
                && let [one] = ask.messages.as_slice()
                && one.text.starts_with(crate::prompt::NAME_ASK)
            {
                self.named.lock().unwrap().push((one.text.clone(), ask.effort));
                let name = self.name.lock().unwrap().clone();
                name.iter().for_each(|p| out(p.clone()));
                return Ok(Ended { read: 10, wrote: name.len() as u32, why: "stop".into(), ..Ended::default() });
            }
            self.seen.lock().unwrap().push(ask.messages.clone());
            self.efforts.lock().unwrap().push(ask.effort);
            self.tools.lock().unwrap().push(ask.tools.len());
            let names = ask.tools.iter().map(|t| t["function"]["name"].as_str().unwrap_or("").to_string()).collect();
            self.names.lock().unwrap().push(names);
            let script = self.replies.lock().unwrap().pop_front().unwrap_or_else(|| self.script.clone());
            let mut wrote = 0;
            for (i, p) in script.iter().take(ask.limit as usize).enumerate() {
                if DIE_AFTER.with(|d| d.get()) == Some(i) {
                    return Err("the connection to the engine was reset".into());
                }
                std::thread::sleep(self.gap);
                if stop.stopped() {
                    return Ok(Ended { wrote, why: "stopped".into(), ..Ended::default() });
                }
                out(p.clone());
                wrote += 1;
            }
            let why = if script.len() > ask.limit as usize { "length" } else { "stop" };
            Ok(Ended { read: 10, wrote, why: why.into(), ..Ended::default() })
        }

        fn count(&mut self, text: &str) -> Result<u32, String> {
            Ok(text.len().div_ceil(4) as u32)
        }

        fn whole(&mut self, _said: &[Said], _tools: &[serde_json::Value]) -> Option<u32> {
            WHOLE.get()
        }

        fn memory(&self) -> u64 {
            if self.loaded { self.memory } else { 0 }
        }

        fn unload(&mut self) -> Result<(), String> {
            self.unloads += 1;
            self.loaded = false;
            Ok(())
        }
    }

    pub fn says(words: &[&str]) -> Fake {
        Fake { script: words.iter().map(|w| Piece::Text(w.to_string())).collect(), ..Fake::default() }
    }

    #[test]
    fn the_load_test_needs_something_back() {
        let mut e = says(&["OK"]);
        e.load().unwrap();
        assert!(test(&mut e).unwrap() > 0.0);
        let mut silent = says(&[]);
        silent.load().unwrap();
        assert_eq!(test(&mut silent).unwrap_err(), "the model loaded but its test reply was empty");
    }

    #[test]
    fn stop_from_another_thread_ends_a_reply_quickly() {
        let mut e = Fake { gap: Duration::from_millis(20), ..says(&["a"; 200]) };
        e.load().unwrap();
        let stop = Stop::default();
        let s = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            s.stop();
        });
        let t = Instant::now();
        let ask = ChatAsk { messages: vec![], tools: vec![], effort: None, limit: REPLY };
        let end = e.chat(&ask, &stop, &mut |_| {}).unwrap();
        assert_eq!(end.why, "stopped");
        assert!(end.wrote > 0 && end.wrote < 20, "{end:?}");
        assert!(t.elapsed() < Duration::from_millis(500), "{:?}", t.elapsed());
        stop.reset();
        assert!(!stop.stopped());
    }
}
