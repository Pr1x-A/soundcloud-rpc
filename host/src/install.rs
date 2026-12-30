use std::env;
use std::fs;
use std::process::Command;

use serde_json::json;

use crate::util::{install_dir, log, EXTENSION_ID, HOST_NAME};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn run_reg(args: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new("reg.exe");
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!(
            "reg.exe: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(e) => Err(format!("не удалось запустить reg.exe: {}", e)),
    }
}

fn browser_keys() -> [&'static str; 5] {
    [
        r"Software\Google\Chrome\NativeMessagingHosts",
        r"Software\Microsoft\Edge\NativeMessagingHosts",
        r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
        r"Software\Chromium\NativeMessagingHosts",
        r"Software\Yandex\YandexBrowser\NativeMessagingHosts",
    ]
}

pub fn cmd_install() -> Result<String, String> {
    let dir = install_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать {}: {}", dir.display(), e))?;

    let target = dir.join("soundcloud-rpc.exe");
    let cur = env::current_exe().map_err(|e| format!("current_exe: {}", e))?;
    let same = match (fs::canonicalize(&cur), fs::canonicalize(&target)) {
        (Ok(a), Ok(b)) => {
            a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
        }
        _ => false,
    };
    if !same {
        fs::copy(&cur, &target).map_err(|e| {
            format!(
                "Не удалось скопировать программу в {}: {}. Если companion уже запущен браузером — закройте браузер и повторите.",
                target.display(),
                e
            )
        })?;
    }

    let cfg = dir.join("config.json");
    if !cfg.exists() {
        let text = "{\n  \"_comment\": \"client_id можно оставить пустым — тогда используется встроенное приложение SoundCloud. Свой Discord Application ID укажите, только если хотите другое имя в статусе.\",\n  \"client_id\": \"\",\n  \"show_paused\": true,\n  \"show_progress\": true,\n  \"show_button\": true\n}\n";
        fs::write(&cfg, text)
            .map_err(|e| format!("Не удалось записать {}: {}", cfg.display(), e))?;
    }

    let manifest_path = dir.join(format!("{}.json", HOST_NAME));
    let manifest = json!({
        "name": HOST_NAME,
        "description": "SoundCloud Discord RPC bridge",
        "path": target.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{}/", EXTENSION_ID)]
    });
    let manifest_text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(&manifest_path, manifest_text)
        .map_err(|e| format!("Не удалось записать {}: {}", manifest_path.display(), e))?;

    let mp = manifest_path.to_string_lossy().to_string();
    let mut installed = 0;
    for base in browser_keys() {
        let key = format!("HKCU\\{}\\{}", base, HOST_NAME);
        if run_reg(&["add", &key, "/ve", "/t", "REG_SZ", "/d", &mp, "/f"]).is_ok() {
            installed += 1;
        }
    }
    if installed == 0 {
        return Err(format!(
            "Не удалось записать настройки в реестр. Manifest: {}",
            manifest_path.display()
        ));
    }

    log(&format!("install completed, browsers: {}", installed));
    Ok(format!(
        "Companion установлен.\n\nПрограмма: {}\nКонфигурация (необязательно): {}\nManifest: {}\n\nДальше:\n1. Загрузите расширение из папки extension (chrome://extensions → Режим разработчика → Загрузить распакованное).\n2. Перезагрузите браузер и включите трек на SoundCloud (Discord должен быть запущен).\n\nDiscord Application ID уже встроен — создавать своё приложение не нужно. Свой ID и настройки можно указать в config.json.",
        target.display(),
        cfg.display(),
        manifest_path.display()
    ))
}

pub fn cmd_uninstall() -> Result<String, String> {
    let dir = install_dir();
    let mut removed = 0;
    for base in browser_keys() {
        let key = format!("HKCU\\{}\\{}", base, HOST_NAME);
        if run_reg(&["delete", &key, "/f"]).is_ok() {
            removed += 1;
        }
    }
    let manifest_path = dir.join(format!("{}.json", HOST_NAME));
    let _ = fs::remove_file(&manifest_path);
    log("uninstall completed");
    Ok(format!(
        "Регистрация companion удалена (ключей реестра: {}).\nФайлы остались в {} — при желании удалите папку вручную (config.json и host.log можно сохранить).",
        removed,
        dir.display()
    ))
}
