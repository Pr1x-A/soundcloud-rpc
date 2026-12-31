use std::fs::File;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{json, Value};

use crate::pipe;
use crate::state::{Shared, TrackState};
use crate::util::{clean_text, log, truncate_utf8, Config};

static NONCE: AtomicU64 = AtomicU64::new(1);

pub struct SentActivity {
    pub key: String,
    pub start: Option<i64>,
    pub had_artwork: bool,
}

pub struct Conn {
    pub writer: Arc<Mutex<File>>,
    pub alive: Arc<AtomicBool>,
    pub ready: Arc<AtomicBool>,
    pub rpc_error: Arc<Mutex<Option<String>>>,
}

pub fn write_rpc_frame(w: &mut File, op: u32, payload: &Value) -> io::Result<()> {
    let data = serde_json::to_vec(payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let mut buf = Vec::with_capacity(8 + data.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
    buf.extend_from_slice(&data);
    pipe::write_all(w, &buf)
}

pub fn set_activity_payload(activity: &Value) -> Value {
    let n = NONCE.fetch_add(1, Ordering::Relaxed);
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": format!("sc-{}", n)
    })
}

pub fn try_connect(client_id: &str, shared: &Arc<Shared>) -> Option<Conn> {
    let base: u32 = std::env::var("SOUNDCLOUD_RPC_PIPE_BASE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    for i in base..base + 10 {
        let path = format!(r"\\.\pipe\discord-ipc-{}", i);
        let file = match pipe::open_pipe(&path) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let read_file = match file.try_clone() {
            Ok(f) => f,
            Err(_) => continue,
        };
        let writer = Arc::new(Mutex::new(file));
        let alive = Arc::new(AtomicBool::new(true));
        let ready = Arc::new(AtomicBool::new(false));
        let rpc_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        {
            let mut w = writer.lock().unwrap();
            if write_rpc_frame(&mut w, 0, &json!({ "v": 1, "client_id": client_id })).is_err() {
                continue;
            }
        }

        {
            let writer = writer.clone();
            let alive = alive.clone();
            let ready = ready.clone();
            let rpc_error = rpc_error.clone();
            let shared = shared.clone();
            thread::spawn(move || reader_loop(read_file, writer, alive, ready, rpc_error, shared));
        }
        log(&format!("connected to {}", path));
        return Some(Conn {
            writer,
            alive,
            ready,
            rpc_error,
        });
    }
    None
}

fn reader_loop(
    file: File,
    writer: Arc<Mutex<File>>,
    alive: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    rpc_error: Arc<Mutex<Option<String>>>,
    shared: Arc<Shared>,
) {
    loop {
        let mut hdr = [0u8; 8];
        if pipe::read_exact(&file, &mut hdr).is_err() {
            break;
        }
        let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
        let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        if len == 0 || len > 4 * 1024 * 1024 {
            log("discord: bad frame length");
            break;
        }
        let mut buf = vec![0u8; len];
        if pipe::read_exact(&file, &mut buf).is_err() {
            break;
        }
        let v: Value = serde_json::from_slice(&buf).unwrap_or(Value::Null);
        match op {
            1 => {
                let evt = v.get("evt").and_then(|x| x.as_str()).unwrap_or("");
                if evt == "READY" {
                    ready.store(true, Ordering::SeqCst);
                    shared.notify();
                } else if evt == "ERROR" {
                    let msg = v
                        .get("data")
                        .and_then(|d| d.get("message"))
                        .and_then(|m| m.as_str())
                        .unwrap_or("unknown error")
                        .to_string();
                    log(&format!("discord rpc error: {}", msg));
                    if let Ok(mut e) = rpc_error.lock() {
                        *e = Some(msg);
                    }
                    shared.notify();
                }
            }
            2 => {
                let msg = v
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("connection closed")
                    .to_string();
                log(&format!("discord closed connection: {}", msg));
                if let Ok(mut e) = rpc_error.lock() {
                    *e = Some(msg);
                }
                break;
            }
            3 => {
                // PING -> PONG с тем же payload
                if let Ok(mut w) = writer.lock() {
                    let _ = write_rpc_frame(&mut w, 4, &v);
                }
            }
            _ => {}
        }
    }
    alive.store(false, Ordering::SeqCst);
    ready.store(false, Ordering::SeqCst);
    shared.notify();
}

pub fn activity_key(a: &Value) -> String {
    let mut c = a.clone();
    if let Some(o) = c.as_object_mut() {
        o.remove("timestamps");
    }
    c.to_string()
}

fn ensure_min_len(mut s: String) -> String {
    if s.chars().count() < 2 {
        s = format!("♪ {}", s);
    }
    s
}

pub fn build_activity(
    st: &TrackState,
    cfg: &Config,
    now: i64,
    allow_artwork: bool,
) -> Option<Value> {
    if !st.playing && !cfg.show_paused {
        return None;
    }
    let raw_title = clean_text(&st.title);
    let raw_artist = clean_text(&st.artist);
    // SoundCloud-загрузчики часто пишут «Исполнитель - Название» в одной строке.
    // Пытаемся разделить её маленькой нейросетью; при неуверенности оставляем как есть.
    let (title, artist) = match crate::title_parse::split_artist_title(&raw_title, &raw_artist) {
        Some((parsed_artist, parsed_title)) => (parsed_title, parsed_artist),
        None => (raw_title, raw_artist),
    };

    let mut details = truncate_utf8(&title, 128);
    if details.is_empty() {
        details = truncate_utf8(&artist, 128);
    }
    if details.is_empty() {
        details = "SoundCloud".to_string();
    }
    details = ensure_min_len(details);

    let base_state = if artist.is_empty() {
        "SoundCloud".to_string()
    } else {
        truncate_utf8(&artist, 116)
    };
    let mut state_text = if st.playing {
        base_state
    } else {
        format!("⏸ {}", base_state)
    };
    state_text = truncate_utf8(&state_text, 128);
    state_text = ensure_min_len(state_text);

    let elapsed = ((now - st.at_ms).max(0) as f64) / 1000.0;
    let mut pos = st.position + if st.playing { elapsed } else { 0.0 };
    if st.playing && st.duration > 0.0 {
        pos = pos.min(st.duration);
    }
    pos = pos.max(0.0);

    let mut activity = json!({
        "type": 2,
        "details": details,
        "state": state_text,
    });

    if st.playing && cfg.show_progress && st.duration > 1.0 {
        let start = now - (pos * 1000.0).round() as i64;
        let end = start + (st.duration * 1000.0).round() as i64;
        activity["timestamps"] = json!({ "start": start, "end": end });
    }

    if allow_artwork && st.artwork.starts_with("https://") && st.artwork.len() <= 256 {
        // Только обложка: large_text Discord показывает третьей строкой
        // (дублирует «трек — исполнитель»), поэтому не передаём его.
        activity["assets"] = json!({
            "large_image": st.artwork,
        });
    }

    if cfg.show_button && st.url.starts_with("https://soundcloud.com/") && st.url.len() <= 512 {
        activity["buttons"] = json!([{ "label": "Открыть в SoundCloud", "url": st.url }]);
    }

    Some(activity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{now_ms, Config};

    fn cfg() -> Config {
        Config {
            client_id: "123456789012345678".into(),
            show_paused: true,
            show_progress: true,
            show_button: true,
        }
    }

    fn state(title: &str, artist: &str) -> TrackState {
        TrackState {
            title: title.into(),
            artist: artist.into(),
            artwork: "https://i1.sndcdn.com/a-t80x80.jpg".into(),
            url: "https://soundcloud.com/a/b".into(),
            playing: true,
            position: 5.0,
            duration: 200.0,
            at_ms: now_ms(),
        }
    }

    #[test]
    fn splits_combined_artist_and_title() {
        let a = build_activity(&state("Где Фантом? - Старик", "жаворонок кишок"), &cfg(), now_ms(), true).unwrap();
        assert_eq!(a["details"], "Старик");
        assert_eq!(a["state"], "Где Фантом?");
        assert!(a["assets"].get("large_text").is_none());
    }

    #[test]
    fn keeps_plain_title_with_uploader() {
        let a = build_activity(&state("Я не буду спать", "Автоспорт"), &cfg(), now_ms(), true).unwrap();
        assert_eq!(a["details"], "Я не буду спать");
        assert_eq!(a["state"], "Автоспорт");
    }

    #[test]
    fn splits_reversed_title_and_artist() {
        let a = build_activity(&state("orbitron - duster", "ivn"), &cfg(), now_ms(), true).unwrap();
        assert_eq!(a["details"], "orbitron");
        assert_eq!(a["state"], "duster");
    }
}
