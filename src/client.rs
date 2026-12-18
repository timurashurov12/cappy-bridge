//! Клиент моста: HTTP-запросы к серверу на 127.0.0.1:8788.

use serde_json::{json, Value};
use std::time::Duration;

use crate::token;

pub fn bridge_url() -> String {
    std::env::var("FIGMA_BRIDGE").unwrap_or_else(|_| "http://127.0.0.1:8788".into())
}

fn request(path: &str, payload: Option<&Value>, timeout: Duration) -> Result<Value, String> {
    let bridge_token = token::load(false).ok_or_else(|| {
        format!("нет ключа {}: мост его создаст при первом запуске", token::token_file().display())
    })?;
    let agent = ureq::AgentBuilder::new().timeout(timeout).build();
    let url = format!("{}{}", bridge_url(), path);
    let outcome = match payload {
        Some(payload) => agent.post(&url).set("x-token", &bridge_token).send_json(payload.clone()),
        None => agent.get(&url).set("x-token", &bridge_token).call(),
    };
    let response = match outcome {
        Ok(response) => response,
        // 409, 504 и т. п. — это тоже ответ моста, с JSON внутри.
        Err(ureq::Error::Status(_, response)) => response,
        Err(e) => return Err(format!("мост недоступен ({}): {e}", bridge_url())),
    };
    response.into_json::<Value>().map_err(|e| format!("мост ответил не JSON: {e}"))
}

pub fn ping() -> Result<Value, String> {
    request("/ping", None, Duration::from_secs(3))
}

pub fn sessions() -> Result<Value, String> {
    request("/sessions", None, Duration::from_secs(5))
}

/// Выполнить операцию плагина; ошибка плагина — Err с текстом.
pub fn call(session: Option<&str>, operation: &str, arguments: Value, timeout_seconds: u64) -> Result<Value, String> {
    let body = json!({"op": operation, "args": arguments, "timeout": timeout_seconds, "session": session});
    let response = request("/call", Some(&body), Duration::from_secs(timeout_seconds + 15))?;
    if response.get("ok") != Some(&Value::Bool(true)) {
        let mut message = response.get("error").and_then(Value::as_str).unwrap_or("неизвестная ошибка").to_string();
        if let Some(Value::Array(sessions)) = response.get("sessions") {
            let names: Vec<String> = sessions
                .iter()
                .map(|session| {
                    let session_id = session.get("session").and_then(Value::as_str).unwrap_or("");
                    let file = session.get("file").and_then(Value::as_str).unwrap_or(session_id);
                    format!("{file} ({session_id})")
                })
                .collect();
            message += &format!("\nНа связи: {}", names.join("; "));
        }
        return Err(message);
    }
    Ok(response.get("result").cloned().unwrap_or(Value::Null))
}

/// Байты из ответа export: строка base64 или {$bytes: base64}.
pub fn export_bytes(exported: &Value) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let bytes = exported.get("bytes").ok_or("в ответе export нет bytes")?;
    let encoded = bytes
        .as_str()
        .or_else(|| bytes.get("$bytes").and_then(Value::as_str))
        .ok_or("bytes не base64")?;
    base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|e| e.to_string())
}
