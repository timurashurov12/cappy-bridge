//! Cappy Bridge — мост Claude Code к открытому файлу Figma. Один исполняемый файл:
//!
//!   cappy mcp                 MCP-сервер для Claude Code (поднимает мост сам)
//!   cappy serve               только мост на 127.0.0.1:8788
//!   cappy ping | sessions | hello            (--file <часть названия> — выбрать файл)
//!   cappy call find '{"scope":"file","types":["PAGE"]}'
//!   cappy tree id:12:34 --depth 3
//!   cappy export id:12:34 out.png --scale 2 [--format PNG]
//!   cappy checkpoint "перед сборкой"
//!   cappy key [--copy]        путь к файлу ключа; --copy — ключ в буфер обмена
//!   cappy install [app…|all]  подключить мост к Cursor, Claude Desktop, VS Code и др.
//!   cappy uninstall <app…>    отключить
//!   cappy version

mod build;
mod code;
mod client;
mod design_system;
mod img;
mod install;
mod mcp;
mod server;
mod token;
mod tools;
mod util;

use serde_json::{json, Value};

const USAGE: &str = "команды: mcp | serve | ping | sessions | hello | call <op> [json] | tree [цель] [--depth N] | export <цель> <файл> [--scale N] [--format PNG] | checkpoint <название> | key [--copy] | install [приложение…|all] | uninstall <приложение…> | version";

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut session = std::env::var("FIGMA_SESSION").ok();
    if let Some(index) = arguments.iter().position(|argument| argument == "--file") {
        if index + 1 < arguments.len() {
            session = Some(arguments.remove(index + 1));
        }
        arguments.remove(index);
    }
    let command = arguments.first().cloned().unwrap_or_default();
    let rest = &arguments[arguments.len().min(1)..];
    let option = |name: &str, default: &str| -> String {
        rest.iter()
            .position(|argument| argument == name)
            .and_then(|index| rest.get(index + 1))
            .cloned()
            .unwrap_or_else(|| default.to_string())
    };
    let call = |operation: &str, operation_arguments: Value| client::call(session.as_deref(), operation, operation_arguments, 180);

    let outcome: Result<Value, String> = match command.as_str() {
        "mcp" => {
            mcp::run();
            return;
        }
        "serve" => {
            let host = std::env::var("BRIDGE_HOST").unwrap_or_else(|_| "127.0.0.1".into());
            let port: u16 = std::env::var("BRIDGE_PORT").ok().and_then(|value| value.parse().ok()).unwrap_or(8788);
            match server::start(&host, port) {
                Ok(()) => {
                    eprintln!("Мост слушает http://{host}:{port}");
                    eprintln!("Ключ для плагина: {}", token::token_file().display());
                    loop {
                        std::thread::park();
                    }
                }
                Err(e) => Err(format!("не запустился на {host}:{port}: {e}")),
            }
        }
        "ping" => client::ping(),
        "sessions" => client::sessions(),
        "hello" => call("hello", json!({})),
        "call" => {
            let operation = rest.first().cloned().unwrap_or_default();
            match serde_json::from_str::<Value>(rest.get(1).map(String::as_str).unwrap_or("{}")) {
                Ok(operation_arguments) => call(&operation, operation_arguments),
                Err(e) => Err(format!("аргументы не JSON: {e}")),
            }
        }
        "tree" => {
            let target = rest.first().filter(|target| !target.starts_with("--")).cloned().unwrap_or_else(|| "page".into());
            let depth: f64 = option("--depth", "2").parse().unwrap_or(2.0);
            call("tree", json!({"target": target, "depth": depth}))
        }
        "export" => (|| {
            let target = rest.first().ok_or("нужна цель")?;
            let path = rest.get(1).ok_or("нужен файл")?;
            let scale: f64 = option("--scale", "1").parse().unwrap_or(1.0);
            let exported = call("export", json!({"target": target, "scale": scale, "format": option("--format", "PNG")}))?;
            let bytes = client::export_bytes(exported.get(0).ok_or("export ничего не вернул")?)?;
            std::fs::write(path, bytes).map_err(|e| format!("{path}: {e}"))?;
            Ok(json!({"saved": path}))
        })(),
        "checkpoint" => call("checkpoint", json!({"title": rest.first()})),
        "key" if rest.iter().any(|argument| argument == "--copy") => install::copy_key(),
        "key" => Ok(json!({"file": token::token_file().display().to_string(), "copy": "cappy key --copy"})),
        "install" => install::install(rest),
        "uninstall" => install::uninstall(rest),
        "version" | "--version" | "-V" => Ok(json!(env!("CARGO_PKG_VERSION"))),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    match outcome {
        Ok(value) => println!("{}", util::pretty(&value)),
        Err(e) => {
            eprintln!("Ошибка: {e}");
            std::process::exit(1);
        }
    }
}
