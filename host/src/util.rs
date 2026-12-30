use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

pub const HOST_NAME: &str = "com.soundcloud.discord_rpc";
pub const EXTENSION_ID: &str = "gbbbfhhkckcooibnhkliankhikholbib";

/// Встроенный Discord Application ID (приложение «SoundCloud»).
/// Пользователям не нужно создавать своё приложение: если в config.json
/// поле client_id пустое или файла нет, используется этот ID.
/// Свой Application ID можно указать в config.json, через --client-id
/// или переменную окружения SOUNDCLOUD_RPC_CLIENT_ID.
pub const DEFAULT_CLIENT_ID: &str = "1587974001291038772";

pub static CLIENT_ID_OVERRIDE: OnceLock<String> = OnceLock::new();

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn install_dir() -> PathBuf {
    match env::var_os("LOCALAPPDATA") {
        Some(v) => PathBuf::from(v).join("SoundCloudDiscordRPC"),
        None => env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from(".")),
    }
}

pub fn config_path() -> PathBuf {
    if let Some(p) = env::var_os("SOUNDCLOUD_RPC_CONFIG") {
        PathBuf::from(p)
    } else {
        install_dir().join("config.json")
    }
}

pub fn log_path() -> PathBuf {
    install_dir().join("host.log")
}

pub fn log(msg: &str) {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", now_ms() / 1000, msg);
    }
}

pub fn trim_log() {
    let path = log_path();
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > 512 * 1024 {
            let _ = fs::write(&path, b"");
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub client_id: String,
    pub show_paused: bool,
    pub show_progress: bool,
    pub show_button: bool,
}

#[derive(Debug)]
pub enum ConfigError {
    NoClientId(String),
    Bad(String),
}

pub fn load_config() -> Result<Config, ConfigError> {
    let path = config_path();
    let display = path.display().to_string();
    // Конфиг необязателен: без него работают встроенный client_id и настройки по умолчанию.
    let v: Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| ConfigError::Bad(format!("Некорректный JSON в {}: {}", display, e)))?,
        Err(_) => Value::Null,
    };
    let from_override = CLIENT_ID_OVERRIDE.get().cloned().unwrap_or_default();
    let from_config = v
        .get("client_id")
        .and_then(|x| match x {
            Value::String(s) => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_default();
    let client_id = if !from_override.trim().is_empty() {
        from_override.trim().to_string()
    } else if !from_config.is_empty() {
        from_config
    } else {
        DEFAULT_CLIENT_ID.to_string()
    };
    if client_id.is_empty() {
        return Err(ConfigError::NoClientId(display));
    }
    if !client_id.chars().all(|c| c.is_ascii_digit()) || client_id.len() < 15 || client_id.len() > 22 {
        return Err(ConfigError::Bad(format!(
            "Некорректный client_id в {} (должен состоять только из цифр)",
            display
        )));
    }
    Ok(Config {
        client_id,
        show_paused: v.get("show_paused").and_then(|x| x.as_bool()).unwrap_or(true),
        show_progress: v.get("show_progress").and_then(|x| x.as_bool()).unwrap_or(true),
        show_button: v.get("show_button").and_then(|x| x.as_bool()).unwrap_or(true),
    })
}

pub fn emit_status(last: &mut String, discord: &str, message: &str) {
    let key = format!("{}|{}", discord, message);
    if *last == key {
        return;
    }
    *last = key;
    log(&format!("status: {} {}", discord, message));
    native_send(&json!({ "type": "status", "discord": discord, "message": message }));
}

pub fn report_config_error(last: &mut String, err: &ConfigError) {
    match err {
        ConfigError::NoClientId(p) => {
            let msg = format!("Укажите Discord Client ID (Application ID) в {}", p);
            emit_status(last, "no_client_id", &msg);
        }
        ConfigError::Bad(msg) => emit_status(last, "error", msg),
    }
}

// Исходящее сообщение native messaging host -> расширение (stdout, 4-байтная длина LE + JSON).
pub fn native_send(v: &Value) {
    let Ok(data) = serde_json::to_vec(v) else { return };
    let out = io::stdout();
    let mut lock = out.lock();
    let _ = lock.write_all(&(data.len() as u32).to_le_bytes());
    let _ = lock.write_all(&data);
    let _ = lock.flush();
}

// Входящее сообщение native messaging (stdin, 4-байтная длина LE + JSON).
pub fn read_native_frame<R: Read>(r: &mut R) -> io::Result<Option<Value>> {
    let mut hdr = [0u8; 4];
    let mut read = 0;
    while read < 4 {
        match r.read(&mut hdr[read..]) {
            Ok(0) => {
                if read == 0 {
                    return Ok(None);
                }
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "eof"));
            }
            Ok(n) => read += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_le_bytes(hdr) as usize;
    if len == 0 || len > 4 * 1024 * 1024 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad native message length"));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    let v: Value = serde_json::from_slice(&buf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(v))
}

pub fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].trim_end().to_string()
}

pub fn clean_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, utype: u32) -> i32;
}

pub fn message_box(title: &str, text: &str, error: bool) {
    #[cfg(windows)]
    unsafe {
        let t: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let c: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let flags = if error { 0x10u32 } else { 0x40u32 };
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), flags);
    }
    #[cfg(not(windows))]
    {
        let _ = (title, text, error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_is_optional_and_uses_default_client_id() {
        let old_cfg = env::var_os("SOUNDCLOUD_RPC_CONFIG");
        env::set_var(
            "SOUNDCLOUD_RPC_CONFIG",
            std::env::temp_dir().join("__nonexistent_sc_rpc_config__.json"),
        );
        let cfg = load_config().expect("без config.json должны работать значения по умолчанию");
        assert_eq!(cfg.client_id, DEFAULT_CLIENT_ID);
        assert!(cfg.show_paused && cfg.show_progress && cfg.show_button);
        match old_cfg {
            Some(v) => env::set_var("SOUNDCLOUD_RPC_CONFIG", v),
            None => env::remove_var("SOUNDCLOUD_RPC_CONFIG"),
        }
    }
}
