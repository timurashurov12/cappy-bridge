//! Ключ моста — один на компьютер: ~/.cappy-bridge/token. Его читают сервер, MCP и консоль.
//! Если файла нет, переносим ключ с прежнего места (~/.figma-bridge/token), чтобы плагину Figma
//! не пришлось вводить его заново.

use std::fs;
use std::path::{Path, PathBuf};

fn home_directory() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn token_file() -> PathBuf {
    match std::env::var_os("BRIDGE_TOKEN_FILE") {
        Some(path) => PathBuf::from(path),
        None => home_directory().join(".cappy-bridge").join("token"),
    }
}

fn legacy_token_file() -> Option<PathBuf> {
    let old_file = home_directory().join(".figma-bridge").join("token");
    old_file.exists().then_some(old_file)
}

fn random_hex(byte_count: usize) -> String {
    let mut bytes = vec![0u8; byte_count];
    getrandom::getrandom(&mut bytes).expect("нет источника случайных чисел");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(unix)]
fn make_private(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}
#[cfg(not(unix))]
fn make_private(_path: &Path, _mode: u32) {}

/// Ключ; `create` — создать, если его нет (это делает только сервер).
pub fn load(create: bool) -> Option<String> {
    let file = token_file();
    if !file.exists() {
        let legacy_file = legacy_token_file();
        if !create && legacy_file.is_none() {
            return None;
        }
        let directory = file.parent()?;
        fs::create_dir_all(directory).ok()?;
        make_private(directory, 0o700);
        match legacy_file {
            Some(legacy_file) => {
                fs::copy(legacy_file, &file).ok()?;
            }
            None => fs::write(&file, random_hex(16)).ok()?,
        }
        make_private(&file, 0o600);
    }
    fs::read_to_string(&file).ok().map(|content| content.trim().to_string())
}

/// Короткий случайный id задания.
pub fn new_id() -> String {
    random_hex(6)
}
