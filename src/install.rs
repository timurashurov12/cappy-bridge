//! Подключение моста к MCP-приложениям: `cappy install cursor` вписывает `cappy mcp`
//! в настройки приложения. Сам `cappy` копируется в ~/.cappy-bridge/bin, чтобы путь
//! в настройках не зависел от того, откуда его запустили.

use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

const SERVER_NAME: &str = "cappy-bridge";

/// Как приложение хранит список MCP-серверов.
enum Format {
    /// JSON, серверы в ключе `key`; `typed` — у сервера есть "type": "stdio" (VS Code).
    Json { key: &'static str, typed: bool },
    /// TOML Codex: таблица [mcp_servers.<имя>].
    CodexToml,
    /// Claude Code — через его консоль `claude mcp`: так работает и на Windows без sh.
    ClaudeCodeCli,
}

struct Application {
    id: &'static str,
    title: &'static str,
    /// Папка приложения: есть — значит, оно установлено.
    directory: PathBuf,
    config: PathBuf,
    format: Format,
}

fn home_directory() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Папка настроек приложений: Application Support на Mac, %APPDATA% на Windows, ~/.config на Linux.
fn application_support() -> PathBuf {
    if cfg!(target_os = "macos") {
        home_directory().join("Library").join("Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home_directory().join("AppData").join("Roaming"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home_directory().join(".config"))
    }
}

fn applications() -> Vec<Application> {
    let home = home_directory();
    let support = application_support();
    let json = |key, typed| Format::Json { key, typed };
    vec![
        Application {
            id: "claude-code",
            title: "Claude Code",
            directory: home.join(".claude"),
            config: home.join(".claude.json"),
            format: Format::ClaudeCodeCli,
        },
        Application {
            id: "claude-desktop",
            title: "Claude Desktop",
            directory: support.join("Claude"),
            config: support.join("Claude").join("claude_desktop_config.json"),
            format: json("mcpServers", false),
        },
        Application {
            id: "cursor",
            title: "Cursor",
            directory: home.join(".cursor"),
            config: home.join(".cursor").join("mcp.json"),
            format: json("mcpServers", false),
        },
        Application {
            id: "windsurf",
            title: "Windsurf",
            directory: home.join(".codeium").join("windsurf"),
            config: home.join(".codeium").join("windsurf").join("mcp_config.json"),
            format: json("mcpServers", false),
        },
        Application {
            id: "vscode",
            title: "VS Code",
            directory: support.join("Code").join("User"),
            config: support.join("Code").join("User").join("mcp.json"),
            format: json("servers", true),
        },
        Application {
            id: "gemini",
            title: "Gemini CLI",
            directory: home.join(".gemini"),
            config: home.join(".gemini").join("settings.json"),
            format: json("mcpServers", false),
        },
        Application {
            id: "codex",
            title: "Codex CLI",
            directory: home.join(".codex"),
            config: home.join(".codex").join("config.toml"),
            format: Format::CodexToml,
        },
    ]
}

/// Постоянное место для cappy: ~/.cappy-bridge/bin. Обновление — тем же `cappy install`.
fn install_binary() -> Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| format!("не нашёл себя: {e}"))?;
    let directory = home_directory().join(".cappy-bridge").join("bin");
    let target = directory.join(if cfg!(windows) { "cappy.exe" } else { "cappy" });
    if current.canonicalize().ok() == target.canonicalize().ok() {
        return Ok(target);
    }
    fs::create_dir_all(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    // Сначала рядом, потом переименование: запущенный старый файл не мешает.
    let partial = directory.join("cappy.part");
    fs::copy(&current, &partial).map_err(|e| format!("{}: {e}", partial.display()))?;
    fs::rename(&partial, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    Ok(target)
}

fn backup(path: &Path) {
    if path.exists() {
        let mut backup = path.as_os_str().to_owned();
        backup.push(".bak");
        let _ = fs::copy(path, PathBuf::from(backup));
    }
}

fn read_json(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Ok(json!({}));
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    // Комментарии в настройках (JSONC) не трогаем: лучше не записывать, чем испортить файл.
    serde_json::from_str(&text).map_err(|e| {
        format!("{} не читается как JSON ({e}) — впишите мост вручную, пример: cappy install --print", path.display())
    })
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    }
    backup(path);
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn codex_block(binary: &Path) -> String {
    let command = serde_json::to_string(&binary.display().to_string()).unwrap_or_default();
    format!("[mcp_servers.{SERVER_NAME}]\ncommand = {command}\nargs = [\"mcp\"]\n")
}

/// Убрать из TOML таблицу [mcp_servers.cappy-bridge] до следующей таблицы.
fn without_codex_block(text: &str) -> (String, bool) {
    let header = format!("[mcp_servers.{SERVER_NAME}]");
    let mut result = Vec::new();
    let mut skipping = false;
    let mut found = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == header {
            skipping = true;
            found = true;
            continue;
        }
        if skipping && trimmed.starts_with('[') {
            skipping = false;
        }
        if !skipping {
            result.push(line);
        }
    }
    let mut text = result.join("\n");
    while text.ends_with("\n\n") {
        text.pop();
    }
    (text, found)
}

/// Запустить `claude mcp …`; на Windows claude — это claude.cmd или claude.exe.
fn claude_cli(arguments: &[&str]) -> Result<bool, String> {
    let program = if cfg!(windows) { "cmd" } else { "claude" };
    let mut command = std::process::Command::new(program);
    if cfg!(windows) {
        command.args(["/C", "claude"]);
    }
    command
        .args(arguments)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(|e| format!("не нашёл консоль claude: {e}"))
}

fn add_to(application: &Application, binary: &Path) -> Result<(), String> {
    match application.format {
        Format::ClaudeCodeCli => {
            let _ = claude_cli(&["mcp", "remove", "--scope", "user", SERVER_NAME]);
            let server = json!({"type": "stdio", "command": binary.display().to_string(), "args": ["mcp"]}).to_string();
            if claude_cli(&["mcp", "add-json", "--scope", "user", SERVER_NAME, &server])? {
                Ok(())
            } else {
                Err("claude mcp add-json не сработал".into())
            }
        }
        Format::Json { key, typed } => {
            let mut config = read_json(&application.config)?;
            let root = config.as_object_mut().ok_or("настройки — не объект JSON")?;
            let servers = root.entry(key).or_insert_with(|| json!({}));
            let servers = servers.as_object_mut().ok_or_else(|| format!("«{key}» в настройках — не объект"))?;
            let mut server = Map::new();
            if typed {
                server.insert("type".into(), json!("stdio"));
            }
            server.insert("command".into(), json!(binary.display().to_string()));
            server.insert("args".into(), json!(["mcp"]));
            servers.insert(SERVER_NAME.into(), Value::Object(server));
            write_text(&application.config, &(crate::util::pretty_two_spaces(&config) + "\n"))
        }
        Format::CodexToml => {
            let current = fs::read_to_string(&application.config).unwrap_or_default();
            let (rest, _) = without_codex_block(&current);
            let separator = if rest.trim().is_empty() { "" } else { "\n\n" };
            write_text(&application.config, &format!("{}{separator}{}", rest.trim_end(), codex_block(binary)))
        }
    }
}

fn remove_from(application: &Application) -> Result<bool, String> {
    if !matches!(application.format, Format::ClaudeCodeCli) && !application.config.exists() {
        return Ok(false);
    }
    match application.format {
        Format::Json { key, .. } => {
            let mut config = read_json(&application.config)?;
            let removed = config
                .get_mut(key)
                .and_then(Value::as_object_mut)
                .map(|servers| servers.remove(SERVER_NAME).is_some())
                .unwrap_or(false);
            if removed {
                write_text(&application.config, &(crate::util::pretty_two_spaces(&config) + "\n"))?;
            }
            Ok(removed)
        }
        Format::CodexToml => {
            let current = fs::read_to_string(&application.config).map_err(|e| e.to_string())?;
            let (rest, found) = without_codex_block(&current);
            if found {
                write_text(&application.config, &(rest.trim_end().to_string() + "\n"))?;
            }
            Ok(found)
        }
        Format::ClaudeCodeCli => claude_cli(&["mcp", "remove", "--scope", "user", SERVER_NAME]),
    }
}

fn is_connected(application: &Application) -> bool {
    match application.format {
        Format::ClaudeCodeCli => read_json(&application.config)
            .ok()
            .and_then(|config| config.pointer(&format!("/mcpServers/{SERVER_NAME}")).cloned())
            .is_some(),
        Format::Json { key, .. } => read_json(&application.config)
            .ok()
            .and_then(|config| config.get(key).and_then(|servers| servers.get(SERVER_NAME)).cloned())
            .is_some(),
        Format::CodexToml => fs::read_to_string(&application.config)
            .map(|text| text.contains(&format!("[mcp_servers.{SERVER_NAME}]")))
            .unwrap_or(false),
    }
}

fn status() -> Value {
    let list: Vec<Value> = applications()
        .iter()
        .map(|application| {
            json!({
                "app": application.id,
                "title": application.title,
                "installed": application.directory.exists(),
                "connected": is_connected(application),
                "config": application.config.display().to_string(),
            })
        })
        .collect();
    json!({
        "apps": list,
        "usage": "cappy install <app…> | cappy install all | cappy uninstall <app…> | cappy install --print | cappy install --self (только скопировать cappy в ~/.cappy-bridge/bin)",
        "claude-code": "в Claude Code удобнее плагином: /plugin marketplace add timurashurov12/cappy-bridge; claude-code здесь — сервер без плагина (например, на Windows без sh)",
    })
}

fn pick<'a>(all: &'a [Application], names: &[String], only_installed: bool) -> Result<Vec<&'a Application>, String> {
    if names.iter().any(|name| name == "all") {
        return Ok(all.iter().filter(|application| !only_installed || application.directory.exists()).collect());
    }
    names
        .iter()
        .map(|name| {
            all.iter().find(|application| application.id == name).ok_or_else(|| {
                let known: Vec<&str> = all.iter().map(|application| application.id).collect();
                format!("не знаю приложение «{name}». Есть: {}, all", known.join(", "))
            })
        })
        .collect()
}

pub fn install(names: &[String]) -> Result<Value, String> {
    if names.is_empty() {
        return Ok(status());
    }
    if names.iter().any(|name| name == "--self") {
        let binary = install_binary()?;
        return Ok(json!({"cappy": binary.display().to_string()}));
    }
    if names.iter().any(|name| name == "--print") {
        let binary = home_directory().join(".cappy-bridge").join("bin").join("cappy");
        return Ok(json!({
            "json": {"mcpServers": {SERVER_NAME: {"command": binary.display().to_string(), "args": ["mcp"]}}},
            "vscode": {"servers": {SERVER_NAME: {"type": "stdio", "command": binary.display().to_string(), "args": ["mcp"]}}},
            "codex": codex_block(&binary),
        }));
    }
    let all = applications();
    let chosen = pick(&all, names, true)?;
    if chosen.is_empty() {
        return Err("не нашёл ни одного поддерживаемого приложения — укажите его явно: cappy install cursor".into());
    }
    let binary = install_binary()?;
    let mut done = Vec::new();
    for application in chosen {
        let outcome = add_to(application, &binary);
        done.push(json!({
            "app": application.id,
            "config": application.config.display().to_string(),
            "ok": outcome.is_ok(),
            "error": outcome.err(),
        }));
    }
    Ok(json!({
        "cappy": binary.display().to_string(),
        "apps": done,
        "next": "перезапустите приложение. Ключ для плагина Figma — cappy key --copy",
    }))
}

pub fn uninstall(names: &[String]) -> Result<Value, String> {
    if names.is_empty() {
        return Err("какое приложение? cappy uninstall cursor | all".into());
    }
    let all = applications();
    let mut done = Vec::new();
    for application in pick(&all, names, false)? {
        let outcome = remove_from(application);
        done.push(json!({"app": application.id, "removed": outcome.as_ref().ok(), "error": outcome.err()}));
    }
    Ok(json!({"apps": done}))
}

/// Ключ — в буфер обмена, не показывая его.
pub fn copy_key() -> Result<Value, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let key = crate::token::load(true).ok_or("не удалось прочитать или создать ключ")?;
    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else if cfg!(windows) {
        &[("clip", &[])]
    } else {
        &[("wl-copy", &[]), ("xclip", &["-selection", "clipboard"]), ("xsel", &["--clipboard", "--input"])]
    };
    for (program, arguments) in candidates {
        let Ok(mut child) = Command::new(program).args(*arguments).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        else {
            continue;
        };
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(key.as_bytes());
        }
        if child.wait().map(|status| status.success()).unwrap_or(false) {
            return Ok(json!("Ключ в буфере обмена. Вставьте его в окно плагина Cappy Bridge в Figma и нажмите «Подключить»."));
        }
    }
    Err(format!(
        "не нашёл, чем скопировать в буфер обмена. Ключ лежит в {} — откройте файл и скопируйте сами",
        crate::token::token_file().display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("cappy-test-{name}-{}", crate::token::new_id()));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn application(directory: &Path, file: &str, format: Format) -> Application {
        Application { id: "test", title: "Test", directory: directory.to_path_buf(), config: directory.join(file), format }
    }

    #[test]
    fn json_config_keeps_other_servers_and_settings() {
        let directory = temporary_directory("json");
        let app = application(&directory, "config.json", Format::Json { key: "mcpServers", typed: false });
        fs::write(&app.config, r#"{"mcpServers":{"other":{"command":"x"}},"theme":"dark"}"#).unwrap();
        add_to(&app, Path::new("/opt/cappy")).unwrap();
        add_to(&app, Path::new("/opt/cappy")).unwrap();
        let config = read_json(&app.config).unwrap();
        assert_eq!(config["theme"], "dark");
        assert_eq!(config["mcpServers"]["other"]["command"], "x");
        assert_eq!(config["mcpServers"]["cappy-bridge"], json!({"command": "/opt/cappy", "args": ["mcp"]}));
        assert!(is_connected(&app));
        assert!(remove_from(&app).unwrap());
        assert!(!is_connected(&app));
        assert_eq!(read_json(&app.config).unwrap()["mcpServers"]["other"]["command"], "x");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn vscode_config_has_type() {
        let directory = temporary_directory("vscode");
        let app = application(&directory, "mcp.json", Format::Json { key: "servers", typed: true });
        add_to(&app, Path::new("/opt/cappy")).unwrap();
        assert_eq!(read_json(&app.config).unwrap()["servers"]["cappy-bridge"]["type"], "stdio");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn config_with_comments_is_not_touched() {
        let directory = temporary_directory("jsonc");
        let app = application(&directory, "settings.json", Format::Json { key: "mcpServers", typed: false });
        let original = "{\n  // comment\n  \"theme\": \"dark\"\n}\n";
        fs::write(&app.config, original).unwrap();
        assert!(add_to(&app, Path::new("/opt/cappy")).is_err());
        assert_eq!(fs::read_to_string(&app.config).unwrap(), original);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn codex_toml_block_is_added_once_and_removed_cleanly() {
        let directory = temporary_directory("codex");
        let app = application(&directory, "config.toml", Format::CodexToml);
        fs::write(&app.config, "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"y\"\n").unwrap();
        add_to(&app, Path::new("/opt/cappy")).unwrap();
        add_to(&app, Path::new("/opt/cappy")).unwrap();
        let text = fs::read_to_string(&app.config).unwrap();
        assert_eq!(text.matches("[mcp_servers.cappy-bridge]").count(), 1);
        assert!(text.contains("command = \"/opt/cappy\""));
        assert!(remove_from(&app).unwrap());
        assert_eq!(fs::read_to_string(&app.config).unwrap(), "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"y\"\n");
        let _ = fs::remove_dir_all(directory);
    }
}
