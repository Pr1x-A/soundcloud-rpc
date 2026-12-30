#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod install;
mod pipe;
mod rpc;
mod state;
mod title_parse;
mod util;
mod worker;

use std::env;
use std::io;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::state::{Shared, TrackState};
use crate::util::{log, message_box, read_native_frame, trim_log, CLIENT_ID_OVERRIDE};

fn run_host() {
    trim_log();
    log("host starting");
    let shared = Arc::new(Shared::new());
    let worker_shared = shared.clone();
    thread::spawn(move || worker::discord_worker(worker_shared));

    let stdin = io::stdin();
    let mut handle = stdin.lock();
    loop {
        match read_native_frame(&mut handle) {
            Ok(None) => {
                log("stdin closed");
                break;
            }
            Ok(Some(v)) => {
                if v.get("type").and_then(|x| x.as_str()) == Some("state") {
                    let st = match v.get("state") {
                        None | Some(serde_json::Value::Null) => None,
                        Some(s) => TrackState::from_json(s),
                    };
                    shared.set_state(st);
                }
            }
            Err(e) => {
                log(&format!("stdin error: {}", e));
                break;
            }
        }
    }
    shared.shutdown();
    thread::sleep(Duration::from_millis(500));
    log("host stopped");
}

fn finish(result: Result<String, String>, quiet: bool, title: &str) {
    match result {
        Ok(msg) => {
            log(&format!("{}: OK", title));
            #[cfg(debug_assertions)]
            println!("{}", msg);
            if !quiet {
                message_box(title, &msg, false);
            }
        }
        Err(err) => {
            log(&format!("{}: ERROR: {}", title, err));
            #[cfg(debug_assertions)]
            eprintln!("{}", err);
            if !quiet {
                message_box(title, &format!("Ошибка:\n{}", err), true);
            }
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let quiet = args.iter().any(|a| a == "--quiet" || a == "--silent");

    if let Some(pos) = args.iter().position(|a| a == "--client-id") {
        if let Some(id) = args.get(pos + 1) {
            let _ = CLIENT_ID_OVERRIDE.set(id.trim().to_string());
        }
    }
    if let Ok(id) = env::var("SOUNDCLOUD_RPC_CLIENT_ID") {
        if !id.trim().is_empty() {
            let _ = CLIENT_ID_OVERRIDE.set(id.trim().to_string());
        }
    }

    if args.iter().any(|a| a == "--install") {
        finish(
            install::cmd_install(),
            quiet,
            "Установка SoundCloud Discord RPC",
        );
        return;
    }
    if args.iter().any(|a| a == "--uninstall") {
        finish(
            install::cmd_uninstall(),
            quiet,
            "Удаление SoundCloud Discord RPC",
        );
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        let text = "SoundCloud Discord RPC — companion для расширения.\n\nИспользование:\n  soundcloud-rpc.exe             запуск как native messaging host (вызывается браузером)\n  soundcloud-rpc.exe --install   установить host (реестр + manifest) и скопировать программу\n  soundcloud-rpc.exe --uninstall удалить регистрацию host\n\nНастройка (необязательно): %LOCALAPPDATA%\\SoundCloudDiscordRPC\\config.json → client_id, show_paused, show_progress, show_button.\nПо умолчанию используется встроенный Discord Application ID.\nЛог: %LOCALAPPDATA%\\SoundCloudDiscordRPC\\host.log";
        finish(Ok(text.to_string()), quiet, "SoundCloud Discord RPC");
        return;
    }

    run_host();
}
