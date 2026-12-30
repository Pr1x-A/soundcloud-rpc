use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use serde_json::Value;

use crate::util::now_ms;

#[derive(Clone, Debug)]
pub struct TrackState {
    pub title: String,
    pub artist: String,
    pub artwork: String,
    pub url: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub at_ms: i64,
}

impl TrackState {
    pub fn from_json(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let s = |k: &str| {
            o.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let num = |k: &str| {
            o.get(k)
                .and_then(|x| x.as_f64())
                .filter(|n| n.is_finite())
                .unwrap_or(0.0)
        };
        let title = s("title");
        let artist = s("artist");
        if title.is_empty() && artist.is_empty() {
            return None;
        }
        let at_ms = o
            .get("at")
            .and_then(|x| x.as_i64())
            .or_else(|| o.get("at").and_then(|x| x.as_f64()).map(|f| f as i64))
            .unwrap_or_else(now_ms);
        Some(TrackState {
            title,
            artist,
            artwork: s("artwork"),
            url: s("url"),
            playing: o.get("playing").and_then(|x| x.as_bool()).unwrap_or(false),
            position: num("position").max(0.0),
            duration: num("duration").max(0.0),
            at_ms,
        })
    }
}

struct Inner {
    seq: u64,
    generation: u64,
    state: Option<TrackState>,
}

pub struct Shared {
    inner: Mutex<Inner>,
    cv: Condvar,
    shutting_down: AtomicBool,
}

impl Shared {
    pub fn new() -> Self {
        Shared {
            inner: Mutex::new(Inner {
                seq: 0,
                generation: 0,
                state: None,
            }),
            cv: Condvar::new(),
            shutting_down: AtomicBool::new(false),
        }
    }

    pub fn set_state(&self, state: Option<TrackState>) -> u64 {
        let mut g = self.inner.lock().unwrap();
        g.seq += 1;
        g.generation = g.generation.wrapping_add(1);
        g.state = state;
        let seq = g.seq;
        self.cv.notify_all();
        seq
    }

    pub fn get(&self) -> (u64, Option<TrackState>) {
        let g = self.inner.lock().unwrap();
        (g.seq, g.state.clone())
    }

    pub fn generation(&self) -> u64 {
        self.inner.lock().unwrap().generation
    }

    // Уведомить ожидающий worker о событии (READY/ERROR/обрыв соединения).
    pub fn notify(&self) {
        let mut g = self.inner.lock().unwrap();
        g.generation = g.generation.wrapping_add(1);
        self.cv.notify_all();
    }

    // Ждёт, пока generation изменится, истечёт timeout или начнётся завершение.
    pub fn wait_change(&self, seen_generation: u64, timeout: Duration) {
        let g = self.inner.lock().unwrap();
        let _ = self
            .cv
            .wait_timeout_while(g, timeout, |g| {
                g.generation == seen_generation && !self.shutting_down.load(Ordering::SeqCst)
            })
            .unwrap();
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    pub fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.notify();
    }
}
