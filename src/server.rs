//! Сервер моста. Не знает ни про Figma, ни про проекты: передаёт JSON между агентом и плагином.
//!
//! Плагин внутри Figma не принимает входящих соединений, поэтому сам приходит за заданиями
//! (долгий опрос). Снаружи это скрыто: POST /call блокируется до ответа.
//!
//!   GET  /ping              жив ли мост, виден ли плагин, какой файл открыт (без ключа)
//!   POST /call              {op, args, session?, timeout?} → результат плагина
//!   POST /enqueue           {op, args} → {id}, для долгих заданий
//!   GET  /result/{id}       результат или {pending: true}
//!   GET  /sessions          открытые файлы
//!   GET  /next?wait=25&sid= [плагин] следующее задание
//!   POST /result            [плагин] ответ на задание
//!   POST /hello             [плагин] сведения об открытом файле

use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::token;

const ALIVE_MILLISECONDS: u128 = 40_000;
const MAX_BODY_BYTES: u64 = 256 * 1024 * 1024;

struct Job {
    id: String,
    operation: String,
    arguments: Value,
}

/// Один запущенный плагин = один открытый файл, со своей очередью заданий.
struct Session {
    id: String,
    hello: Option<Value>,
    last_seen: u128,
    jobs: VecDeque<Job>,
}

#[derive(Default)]
struct State {
    sessions: HashMap<String, Session>,
    results: HashMap<String, Value>,
    /// Синхронные /call ждут ответа здесь.
    waiters: HashMap<String, Sender<Value>>,
    /// Чей ответ и на какую операцию: id задания → (id сессии, операция).
    job_owners: HashMap<String, (String, String)>,
}

type Shared = Arc<(Mutex<State>, Condvar)>;

fn now_milliseconds() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis()).unwrap_or(0)
}

fn file_name(session: &Session) -> Option<&str> {
    session.hello.as_ref()?.get("file")?.get("name")?.as_str()
}

fn describe(session: &Session) -> Value {
    let hello = session.hello.as_ref();
    json!({
        "session": session.id,
        "file": file_name(session),
        "page": hello.and_then(|hello| hello.pointer("/file/currentPage")).cloned().unwrap_or(Value::Null),
        "user": hello.and_then(|hello| hello.pointer("/user/name")).cloned().unwrap_or(Value::Null),
        "alive": now_milliseconds() - session.last_seen < ALIVE_MILLISECONDS,
    })
}

fn alive_sessions(state: &State) -> Vec<&Session> {
    let now = now_milliseconds();
    state.sessions.values().filter(|session| now - session.last_seen < ALIVE_MILLISECONDS).collect()
}

/// Несколько сессий одного файла — это перезапуск плагина: старая копия ещё «жива» до
/// ALIVE_MILLISECONDS. Тогда берём самую свежую, а не отказываем.
fn freshest_of_one_file<'a>(candidates: &[&'a Session]) -> Option<&'a Session> {
    let first = candidates.first()?;
    let first_name = file_name(first).unwrap_or(&first.id);
    let same_file = candidates.iter().all(|session| file_name(session).unwrap_or(&session.id) == first_name);
    if same_file {
        candidates.iter().max_by_key(|session| session.last_seen).copied()
    } else {
        None
    }
}

/// Куда отправить задание: явно названный файл (id или часть названия) или единственный подключённый.
fn pick_session(state: &State, wanted: Option<&str>) -> Result<String, (String, Value)> {
    let alive = alive_sessions(state);
    let describe_all = || Value::Array(alive.iter().map(|session| describe(session)).collect());
    if let Some(wanted) = wanted.filter(|wanted| !wanted.is_empty()) {
        let wanted_lowercase = wanted.to_lowercase();
        let matching: Vec<&Session> = alive
            .iter()
            .copied()
            .filter(|session| {
                session.id == wanted || file_name(session).unwrap_or("").to_lowercase().contains(&wanted_lowercase)
            })
            .collect();
        if let Some(session) = freshest_of_one_file(&matching) {
            return Ok(session.id.clone());
        }
        let message = if matching.is_empty() {
            format!("нет подключённого файла «{wanted}»")
        } else {
            format!("под «{wanted}» подходит несколько файлов")
        };
        return Err((message, describe_all()));
    }
    if let Some(session) = freshest_of_one_file(&alive) {
        return Ok(session.id.clone());
    }
    if alive.is_empty() {
        return Err((
            "плагин не подключён: откройте нужный файл в Figma и запустите «Cappy Bridge»".into(),
            Value::Null,
        ));
    }
    Err(("на связи несколько файлов — укажите session (id или часть названия)".into(), describe_all()))
}

/// Плагин перезапустили: у файла новая сессия, а задания остались в очереди старой
/// (она ещё «жива» до ALIVE_MILLISECONDS и никогда их не заберёт). Переносим их в новую.
fn adopt_jobs_of_same_file(state: &mut State, session_id: &str) {
    let Some(name) = state.sessions.get(session_id).and_then(file_name).map(String::from) else {
        return;
    };
    let previous_ids: Vec<String> = state
        .sessions
        .values()
        .filter(|session| session.id != session_id && file_name(session) == Some(name.as_str()) && !session.jobs.is_empty())
        .map(|session| session.id.clone())
        .collect();
    for previous_id in previous_ids {
        let jobs: Vec<Job> = state.sessions.get_mut(&previous_id).map(|session| session.jobs.drain(..).collect()).unwrap_or_default();
        for job in jobs {
            // hello старой сессии спрашивал про неё саму — новой он не нужен.
            if job.operation == "hello" {
                state.job_owners.remove(&job.id);
                continue;
            }
            if let Some(owner) = state.job_owners.get_mut(&job.id) {
                owner.0 = session_id.to_string();
            }
            eprintln!("↪ {}: перенесено в новую сессию «{name}»", job.id);
            session_mut(state, session_id).jobs.push_back(job);
        }
    }
}

fn session_mut<'a>(state: &'a mut State, session_id: &str) -> &'a mut Session {
    state.sessions.entry(session_id.to_string()).or_insert_with(|| Session {
        id: session_id.to_string(),
        hello: None,
        last_seen: 0,
        jobs: VecDeque::new(),
    })
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
}

fn send(request: Request, status: u16, body: &Value) -> std::io::Result<()> {
    let data = serde_json::to_vec(body).unwrap_or_default();
    let response = Response::from_data(data)
        .with_status_code(status)
        .with_header(header("content-type", "application/json; charset=utf-8"))
        .with_header(header("access-control-allow-origin", "*"))
        .with_header(header("access-control-allow-headers", "content-type, x-token"))
        .with_header(header("access-control-allow-methods", "GET, POST, OPTIONS"));
    request.respond(response)
}

fn request_header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|header| header.field.equiv(name))
        .map(|header| header.value.as_str())
}

fn query_parameter(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        (name == key).then(|| value.to_string())
    })
}

/// Запустить сервер в фоне. Ошибка — порт занят (обычно уже работает другой мост).
pub fn start(host: &str, port: u16) -> Result<(), String> {
    let server = Server::http((host, port)).map_err(|e| e.to_string())?;
    let bridge_token = token::load(true).ok_or("не удалось создать ключ")?;
    let shared: Shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
    let server = Arc::new(server);
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let shared = shared.clone();
            let bridge_token = bridge_token.clone();
            std::thread::spawn(move || {
                let _ = handle(request, &shared, &bridge_token);
            });
        }
    });
    Ok(())
}

fn handle(mut request: Request, shared: &Shared, bridge_token: &str) -> std::io::Result<()> {
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("/").to_string();
    let method = request.method().clone();

    // Запросы с веб-страниц не принимаем: у плагина Figma Origin «null», у MCP и консоли его нет.
    // Так сайт в браузере не может управлять Figma, даже узнав ключ.
    if let Some(origin) = request_header(&request, "origin") {
        if origin != "null" {
            return send(request, 403, &json!({"error": "запросы с веб-страниц не принимаются"}));
        }
    }
    if method == Method::Options {
        return send(request, 204, &json!({}));
    }
    let (state_lock, jobs_changed) = &**shared;

    if method == Method::Get && path == "/ping" {
        let state = state_lock.lock().unwrap();
        let alive = alive_sessions(&state);
        let file = if alive.len() == 1 {
            alive[0].hello.as_ref().and_then(|hello| hello.get("file")).cloned().unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let last_seen = state.sessions.values().map(|session| session.last_seen).max().unwrap_or(0);
        let body = json!({
            "ok": true,
            "pluginAlive": !alive.is_empty(),
            "pluginSeen": last_seen as f64 / 1000.0,
            "file": file,
            "sessions": state.sessions.values().map(describe).collect::<Vec<_>>(),
        });
        drop(state);
        return send(request, 200, &body);
    }
    if request_header(&request, "x-token") != Some(bridge_token) {
        return send(request, 403, &json!({"error": "bad token"}));
    }

    if method == Method::Get {
        if path == "/sessions" {
            let state = state_lock.lock().unwrap();
            let sessions: Vec<Value> = state.sessions.values().map(describe).collect();
            drop(state);
            return send(request, 200, &Value::Array(sessions));
        }
        if path == "/next" {
            return next_job(request, &url, shared);
        }
        if let Some(job_id) = path.strip_prefix("/result/") {
            let state = state_lock.lock().unwrap();
            let result = state.results.get(job_id).cloned().unwrap_or(json!({"pending": true}));
            drop(state);
            return send(request, 200, &result);
        }
        return send(request, 404, &json!({"error": "not found"}));
    }

    let mut raw_body = String::new();
    if request.as_reader().take(MAX_BODY_BYTES).read_to_string(&mut raw_body).is_err() {
        return send(request, 400, &json!({"error": "не прочитал запрос"}));
    }
    let body: Value = if raw_body.trim().is_empty() {
        json!({})
    } else {
        match serde_json::from_str(&raw_body) {
            Ok(body) => body,
            Err(e) => return send(request, 400, &json!({"error": e.to_string()})),
        }
    };

    if path == "/enqueue" || path == "/call" {
        let mut state = state_lock.lock().unwrap();
        let session_id = match pick_session(&state, body.get("session").and_then(Value::as_str)) {
            Ok(session_id) => session_id,
            Err((message, sessions)) => {
                drop(state);
                return send(request, 409, &json!({"ok": false, "error": message, "sessions": sessions}));
            }
        };
        let job_id = body.get("id").and_then(Value::as_str).map(String::from).unwrap_or_else(token::new_id);
        let operation = body.get("op").and_then(Value::as_str).unwrap_or("").to_string();
        let arguments = body.get("args").cloned().filter(|arguments| !arguments.is_null()).unwrap_or(json!({}));
        state.job_owners.insert(job_id.clone(), (session_id.clone(), operation.clone()));
        let target_name = file_name(&state.sessions[&session_id]).unwrap_or(&session_id).to_string();
        eprintln!("→ {job_id}: {operation} [{target_name}]");
        let job = Job { id: job_id.clone(), operation, arguments };
        if path == "/enqueue" {
            session_mut(&mut state, &session_id).jobs.push_back(job);
            jobs_changed.notify_all();
            drop(state);
            return send(request, 200, &json!({"id": job_id}));
        }
        let (answer_sender, answer_receiver) = channel();
        state.waiters.insert(job_id.clone(), answer_sender);
        session_mut(&mut state, &session_id).jobs.push_back(job);
        jobs_changed.notify_all();
        drop(state);
        let timeout_seconds = body.get("timeout").and_then(Value::as_f64).unwrap_or(180.0).max(1.0);
        return match answer_receiver.recv_timeout(Duration::from_secs_f64(timeout_seconds)) {
            Ok(answer) => send(request, 200, &answer),
            Err(_) => {
                state_lock.lock().unwrap().waiters.remove(&job_id);
                let error = "плагин не ответил: открыт ли он в Figma и подключён ли";
                send(request, 504, &json!({"id": job_id, "ok": false, "error": error}))
            }
        };
    }
    if path == "/result" {
        accept_result(&body, shared);
        return send(request, 200, &json!({"ok": true}));
    }
    if path == "/hello" {
        let session_id = body.get("sid").and_then(Value::as_str).unwrap_or("default").to_string();
        let mut state = state_lock.lock().unwrap();
        let session = session_mut(&mut state, &session_id);
        session.hello = Some(body.clone());
        session.last_seen = now_milliseconds();
        adopt_jobs_of_same_file(&mut state, &session_id);
        jobs_changed.notify_all();
        drop(state);
        return send(request, 200, &json!({"ok": true}));
    }
    send(request, 404, &json!({"error": "not found"}))
}

/// GET /next — долгий опрос плагина: отдаём задание, как только оно появится.
fn next_job(request: Request, url: &str, shared: &Shared) -> std::io::Result<()> {
    let (state_lock, jobs_changed) = &**shared;
    let wait_seconds: u64 = query_parameter(url, "wait").and_then(|wait| wait.parse().ok()).unwrap_or(25).min(55);
    let session_id = query_parameter(url, "sid").unwrap_or_else(|| "default".into());
    let deadline = Instant::now() + Duration::from_secs(wait_seconds);
    let mut state = state_lock.lock().unwrap();
    {
        // Сервер перезапустили, а плагин нет: файл сессии неизвестен — спросим сами,
        // иначе выбор файла по имени не работает до перезапуска плагина.
        let hello_asked = state
            .job_owners
            .values()
            .any(|(owner, operation)| owner == &session_id && operation == "hello");
        let session = session_mut(&mut state, &session_id);
        session.last_seen = now_milliseconds();
        if session.hello.is_none() && !hello_asked {
            let job_id = token::new_id();
            session.jobs.push_front(Job { id: job_id.clone(), operation: "hello".into(), arguments: json!({}) });
            state.job_owners.insert(job_id, (session_id.clone(), "hello".into()));
        }
        adopt_jobs_of_same_file(&mut state, &session_id);
    }
    let job = loop {
        if let Some(job) = session_mut(&mut state, &session_id).jobs.pop_front() {
            break Some(job);
        }
        let time_left = deadline.saturating_duration_since(Instant::now());
        if time_left.is_zero() {
            break None;
        }
        state = jobs_changed.wait_timeout(state, time_left).unwrap().0;
    };
    session_mut(&mut state, &session_id).last_seen = now_milliseconds();
    drop(state);
    let body = match &job {
        Some(job) => json!({"id": job.id, "op": job.operation, "args": job.arguments}),
        None => json!({}),
    };
    if send(request, 200, &body).is_err() {
        // Плагин ушёл, не дождавшись ответа: задание не доставлено — вернуть в очередь.
        if let Some(job) = job {
            let mut state = state_lock.lock().unwrap();
            session_mut(&mut state, &session_id).jobs.push_front(job);
            jobs_changed.notify_all();
        }
    }
    Ok(())
}

/// POST /result — ответ плагина: отдать ждущему /call или сохранить для /result/{id}.
fn accept_result(body: &Value, shared: &Shared) {
    let (state_lock, _) = &**shared;
    let job_id = body.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let succeeded = body.get("ok") == Some(&Value::Bool(true));
    let mut state = state_lock.lock().unwrap();
    if let Some((session_id, operation)) = state.job_owners.remove(&job_id) {
        // Ответ на hello — свежие сведения о файле этой сессии.
        if operation == "hello" && succeeded {
            if let Some(Value::Object(result)) = body.get("result") {
                let session = session_mut(&mut state, &session_id);
                let mut hello = match session.hello.take() {
                    Some(Value::Object(existing)) => existing,
                    _ => Default::default(),
                };
                hello.extend(result.clone());
                session.hello = Some(Value::Object(hello));
                adopt_jobs_of_same_file(&mut state, &session_id);
                shared.1.notify_all();
            }
        }
    }
    match state.waiters.remove(&job_id) {
        Some(answer_sender) => {
            let _ = answer_sender.send(body.clone());
        }
        None => {
            state.results.insert(job_id.clone(), body.clone());
        }
    }
    drop(state);
    let error: String = body.get("error").and_then(Value::as_str).unwrap_or("").chars().take(120).collect();
    let outcome = if succeeded { "ok".to_string() } else { format!("ОШИБКА {error}") };
    eprintln!("← {job_id}: {outcome}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(state: &mut State, id: &str, file: &str, last_seen: u128) {
        let session = session_mut(state, id);
        session.hello = Some(json!({"file": {"name": file}}));
        session.last_seen = last_seen;
    }

    fn enqueue(state: &mut State, session_id: &str, job_id: &str, operation: &str) {
        state.job_owners.insert(job_id.into(), (session_id.into(), operation.into()));
        session_mut(state, session_id).jobs.push_back(Job { id: job_id.into(), operation: operation.into(), arguments: json!({}) });
    }

    #[test]
    fn restarted_plugin_takes_over_the_queue() {
        let now = now_milliseconds();
        let mut state = State::default();
        session(&mut state, "old", "Design", now - 5_000);
        enqueue(&mut state, "old", "job-1", "get");
        enqueue(&mut state, "old", "job-hello", "hello");
        session(&mut state, "new", "Design", now);
        adopt_jobs_of_same_file(&mut state, "new");
        assert!(state.sessions["old"].jobs.is_empty());
        let moved: Vec<&str> = state.sessions["new"].jobs.iter().map(|job| job.id.as_str()).collect();
        assert_eq!(moved, ["job-1"]);
        assert_eq!(state.job_owners["job-1"].0, "new");
        assert!(!state.job_owners.contains_key("job-hello"));
    }

    #[test]
    fn other_files_keep_their_queues() {
        let now = now_milliseconds();
        let mut state = State::default();
        session(&mut state, "a", "Design", now);
        enqueue(&mut state, "a", "job-1", "get");
        session(&mut state, "b", "Website", now);
        adopt_jobs_of_same_file(&mut state, "b");
        assert_eq!(state.sessions["a"].jobs.len(), 1);
        assert!(state.sessions["b"].jobs.is_empty());
    }

    #[test]
    fn freshest_session_of_one_file_is_picked() {
        let now = now_milliseconds();
        let mut state = State::default();
        session(&mut state, "old", "Design", now - 5_000);
        session(&mut state, "new", "Design", now);
        assert_eq!(pick_session(&state, None).unwrap(), "new");
        assert_eq!(pick_session(&state, Some("desi")).unwrap(), "new");
        session(&mut state, "other", "Website", now);
        assert!(pick_session(&state, None).is_err());
    }
}
