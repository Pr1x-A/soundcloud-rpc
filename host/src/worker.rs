use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::rpc::{
    activity_key, build_activity, set_activity_payload, try_connect, write_rpc_frame, SentActivity,
};
use crate::state::Shared;
use crate::util::{emit_status, load_config, log, now_ms, report_config_error};

pub fn discord_worker(shared: Arc<Shared>) {
    let mut status_key = String::new();
    let mut allow_artwork = true;
    emit_status(&mut status_key, "waiting", "Ожидание трека из SoundCloud");

    'outer: loop {
        let gen = shared.generation();
        if shared.is_shutting_down() {
            return;
        }
        let (_seq, state) = shared.get();
        if state.is_none() {
            emit_status(&mut status_key, "waiting", "Ожидание трека из SoundCloud");
            shared.wait_change(gen, Duration::from_secs(3600));
            continue;
        }

        let cfg = match load_config() {
            Ok(c) => c,
            Err(err) => {
                report_config_error(&mut status_key, &err);
                shared.wait_change(gen, Duration::from_secs(3));
                continue;
            }
        };

        let conn = match try_connect(&cfg.client_id, &shared) {
            Some(c) => c,
            None => {
                emit_status(
                    &mut status_key,
                    "discord_not_running",
                    "Discord не запущен — запустите Discord",
                );
                shared.wait_change(gen, Duration::from_secs(2));
                continue;
            }
        };

        // Ждём READY (или ошибку/обрыв) до 6 секунд.
        let mut ready = false;
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            let wait_gen = shared.generation();
            if shared.is_shutting_down() {
                return;
            }
            if conn.ready.load(Ordering::SeqCst) {
                ready = true;
                break;
            }
            if !conn.alive.load(Ordering::SeqCst) {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            shared.wait_change(wait_gen, deadline - now);
        }

        if !ready {
            let err = conn.rpc_error.lock().unwrap().clone();
            if let Some(m) = &err {
                log(&format!("discord handshake failed: {}", m));
            }
            let msg = match err {
                Some(m) => format!("Discord отклонил подключение: {}", m),
                None => "Discord не ответил на подключение".to_string(),
            };
            emit_status(&mut status_key, "error", &msg);
            drop(conn);
            let gen2 = shared.generation();
            shared.wait_change(gen2, Duration::from_secs(3));
            continue 'outer;
        }

        emit_status(&mut status_key, "connected", "Discord подключён");
        let mut last_sent: Option<SentActivity> = None;
        let mut last_seq = u64::MAX;
        let mut last_rpc_err: Option<String> = None;

        loop {
            let gen_before = shared.generation();

            if shared.is_shutting_down() {
                if last_sent.is_some() {
                    if let Ok(mut w) = conn.writer.lock() {
                        let _ = write_rpc_frame(&mut w, 1, &set_activity_payload(&Value::Null));
                    }
                }
                return;
            }

            if !conn.alive.load(Ordering::SeqCst) {
                let err = conn.rpc_error.lock().unwrap().clone();
                log("discord connection lost");
                if let Some(m) = &err {
                    log(&format!("discord: {}", m));
                }
                emit_status(
                    &mut status_key,
                    "discord_not_running",
                    "Соединение с Discord потеряно — ждём…",
                );
                drop(conn);
                shared.wait_change(gen_before, Duration::from_millis(1500));
                continue 'outer;
            }

            let rpc_err = conn.rpc_error.lock().unwrap().take();
            if let Some(msg) = rpc_err {
                let used_art = last_sent.as_ref().map(|s| s.had_artwork).unwrap_or(false);
                if allow_artwork && used_art {
                    log(&format!(
                        "discord rejected activity ({}); retrying without artwork",
                        msg
                    ));
                    allow_artwork = false;
                    last_sent = None;
                    last_seq = u64::MAX;
                    last_rpc_err = None;
                } else if last_rpc_err.as_deref() != Some(msg.as_str()) {
                    last_rpc_err = Some(msg.clone());
                    emit_status(&mut status_key, "error", &format!("Discord: {}", msg));
                }
            }

            let (seq, cur_state) = shared.get();
            if seq != last_seq {
                last_seq = seq;
                let mut write_failed = false;
                match cur_state {
                    None => {
                        if last_sent.is_some() {
                            if let Ok(mut w) = conn.writer.lock() {
                                if write_rpc_frame(&mut w, 1, &set_activity_payload(&Value::Null)).is_err() {
                                    write_failed = true;
                                }
                            }
                            last_sent = None;
                        }
                        if !write_failed {
                            emit_status(&mut status_key, "waiting", "Ожидание трека из SoundCloud");
                        }
                    }
                    Some(st) => match build_activity(&st, &cfg, now_ms(), allow_artwork) {
                        None => {
                            if last_sent.is_some() {
                                if let Ok(mut w) = conn.writer.lock() {
                                    if write_rpc_frame(&mut w, 1, &set_activity_payload(&Value::Null)).is_err() {
                                        write_failed = true;
                                    }
                                }
                                last_sent = None;
                            }
                        }
                        Some(a) => {
                            let key = activity_key(&a);
                            let start = a.pointer("/timestamps/start").and_then(|x| x.as_i64());
                            let had_artwork = a.get("assets").is_some();
                            let need = match &last_sent {
                                None => true,
                                Some(ls) => {
                                    ls.key != key
                                        || match (ls.start, start) {
                                            (Some(x), Some(y)) => (x - y).abs() > 1500,
                                            _ => false,
                                        }
                                }
                            };
                            if need {
                                let res = match conn.writer.lock() {
                                    Ok(mut w) => write_rpc_frame(&mut w, 1, &set_activity_payload(&a)),
                                    Err(_) => Err(std::io::Error::new(
                                        std::io::ErrorKind::Other,
                                        "lock poisoned",
                                    )),
                                };
                                match res {
                                    Ok(()) => {
                                        log(&format!("activity sent: {}", key));
                                        last_sent = Some(SentActivity {
                                            key,
                                            start,
                                            had_artwork,
                                        });
                                        if last_rpc_err.is_some() {
                                            last_rpc_err = None;
                                        }
                                    }
                                    Err(e) => {
                                        log(&format!("discord write failed: {}", e));
                                        write_failed = true;
                                    }
                                }
                            }
                        }
                    },
                }
                if write_failed {
                    conn.alive.store(false, Ordering::SeqCst);
                    shared.notify();
                    continue;
                }
            }

            shared.wait_change(gen_before, Duration::from_secs(30));
        }
    }
}
