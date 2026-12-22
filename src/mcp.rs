//! MCP-сервер для Claude Code: JSON-RPC по stdio. Сразу при запуске и дальше раз в несколько секунд
//! проверяет мост на 8788 и, если его нет, поднимает в этом же процессе: мост есть, пока открыта
//! хотя бы одна сессия.

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

use crate::client;
use crate::server;
use crate::tools::{self, Block};
use crate::util::pretty;

const MAX_TEXT_CHARACTERS: usize = 100_000; // длинные ответы (tree, find) обрезаем, чтобы не забить контекст
const BRIDGE_CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

fn log(message: &str) {
    eprintln!("[cappy-bridge] {message}");
}

fn bridge_up() -> bool {
    client::ping().map(|response| response.get("ok") == Some(&Value::Bool(true))).unwrap_or(false)
}

fn ensure_bridge() -> Result<(), String> {
    if bridge_up() {
        return Ok(());
    }
    match server::start("127.0.0.1", 8788) {
        Ok(()) => log("мост не отвечал — запущен в этом процессе"),
        Err(e) => log(&format!("порт 8788 занят ({e}), жду ответа моста")),
    }
    for _ in 0..25 {
        if bridge_up() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err("не удалось запустить мост: порт 8788 занят чем-то другим?".into())
}

/// Следить за мостом в фоне: плагин Figma подключается, не дожидаясь первого вызова инструмента,
/// а если сессия с мостом закрылась, его подхватывает другая открытая сессия.
fn keep_bridge_alive() {
    std::thread::spawn(|| {
        let mut failure_logged = false;
        loop {
            if !bridge_up() {
                match server::start("127.0.0.1", 8788) {
                    Ok(()) => log("мост запущен в этом процессе"),
                    Err(e) if !failure_logged => {
                        log(&format!("мост пока не запустить: {e}"));
                        failure_logged = true;
                    }
                    Err(_) => {}
                }
            }
            std::thread::sleep(BRIDGE_CHECK_INTERVAL);
        }
    });
}

fn tool_list() -> Value {
    let session = json!({"type": "string", "description": "Какой открытый файл: часть названия или id сессии. Не нужен, если подключён один файл."});
    json!([
      {"name": "figma_status", "description": "Жив ли мост, подключён ли плагин в Figma и какие файлы открыты. Вызывать первым.",
       "inputSchema": {"type": "object", "properties": {}}},
      {"name": "figma_call",
       "description": "Готовая операция плагина в открытом файле Figma: hello (файл и страницы), selection (что выделено — когда пользователь говорит «вот это»), find (поиск узлов), tree (дерево узла), spec (всё для вёрстки узла 1 к 1), checkpoint (точка отката), select (выделить и показать). Читать и менять свойства, вызывать методы — figma_execute. Формат args — в скилле cappy-bridge.",
       "inputSchema": {"type": "object", "properties": {
          "op": {"type": "string", "enum": ["hello", "selection", "find", "tree", "spec", "checkpoint", "select"]},
          "args": {"type": "object", "description": "Аргументы операции."},
          "session": session,
          "timeout": {"type": "number", "description": "Сколько ждать ответа, секунд (по умолчанию 180)."}},
        "required": ["op"]}},
      {"name": "figma_execute",
       "description": "Выполнить JavaScript в плагине Figma: тело async-функции с доступом к figma (Plugin API) и помощникам $ — $.node(id), $.find(имя|/шаблон/, узел?), $.paint({color|gradient|image, var?}), $.rgb(\"#hex\"), $.variable(\"Набор::имя\"), $.collection(имя), $.font(семейство, начертание), $.spec(узел), $.selection(), $.store. Что вернёт return — то и ответ (узлы — {id, type, name}). При ошибке всё созданное через figma.create* удаляется; правки существующих узлов не откатываются — перед большими правками figma_call checkpoint. Для циклов, условий и многих правок разом. Код дольше 60 секунд останавливается с ошибкой.",
       "inputSchema": {"type": "object", "properties": {
          "code": {"type": "string", "description": "Тело async-функции.",
                   "examples": [
                     "const cards = $.find(/^Card/); for (const card of cards) card.cornerRadius = 16; return cards.length;",
                     "const frame = await $.node(\"1:2\"); return frame.findAll(n => n.type === \"TEXT\").map(n => ({ id: n.id, text: n.characters }));",
                     "const fill = await $.paint({ color: \"#FFFFFF\", var: \"Colors::surface\" }); let changed = 0; for (const n of (await $.node(\"1:2\")).findAll(n => \"fills\" in n && n.name.startsWith(\"Bg\"))) { n.fills = [fill]; changed++; } return changed;"]},
          "depth": {"type": "number", "description": "Глубина разворота результата (по умолчанию 6)."},
          "session": session},
        "required": ["code"]}},
      {"name": "figma_export",
       "description": "Показать узел картинкой (PNG/JPG приходит прямо в ответе) и/или сохранить его в файл (PNG, JPG, SVG, PDF). Без scale масштаб подбирается так, чтобы длинная сторона была до 1600 px.",
       "inputSchema": {"type": "object", "properties": {
          "target": {"type": "string", "description": "Адрес узла: id:12:34, page, page:Имя, $ссылка."},
          "path": {"type": "string", "description": "Куда сохранить (абсолютный путь). Без path — только показать."},
          "scale": {"type": "number", "description": "Масштаб. Без него — до 1600 px по длинной стороне, не больше 2."},
          "format": {"type": "string", "enum": ["PNG", "JPG", "SVG", "PDF"]},
          "session": session},
        "required": ["target"]}},
      {"name": "figma_build",
       "description": "Нарисовать экран или блок в Figma одним вызовом: дерево узлов в короткой записи, похожей на CSS. Узел: name, width/height (число|\"fill\"|\"hug\"), layout (row|column), gap, padding, align, fill, radius, text, size, weight, color, children; компоненты файла — component, variant, text; цвета и числа — переменные \"Набор::имя\". Всё создаётся одним заданием (при ошибке ничего не остаётся), в ответе — картинка и карта узлов с id. Полный синтаксис — в скилле cappy-bridge (ресурс cappy://skill), раздел figma_build.",
       "inputSchema": {"type": "object", "properties": {
          "tree": {"type": "object", "description": "Корневой узел с children.",
                   "examples": [
                     {"name": "Sign in", "width": 390, "height": 844, "layout": "column", "padding": [64, 24], "gap": 24, "fill": "#F6F4EF", "children": [
                       {"text": "Welcome back", "size": 28, "weight": 700, "color": "#1C1B19"},
                       {"component": "Button", "variant": {"Kind": "Primary"}, "text": "Sign in", "width": "fill"}]},
                     {"name": "Card", "layout": "row", "gap": 12, "padding": 16, "radius": "Radius::md", "fill": "Colors::surface", "crossAlign": "center", "children": [
                       {"type": "ellipse", "width": 40, "height": 40, "fill": "#E8804A"},
                       {"layout": "column", "gap": 4, "width": "fill", "children": [
                         {"text": "Title", "style": "Text/Body Bold"},
                         {"text": "Subtitle", "size": 13, "color": "#7D6A55"}]}]}]},
          "parent": {"type": "string", "description": "Куда вставить: id:12:34 существующего узла. Без него — на текущую страницу справа от остального."},
          "show": {"type": "boolean", "description": "Вернуть картинку результата (по умолчанию да)."},
          "session": session},
        "required": ["tree"]}},
      {"name": "figma_code",
       "description": "Главный путь вёрстки по макету. Эталонный код узла 1 к 1: HTML и CSS по правилам (auto-layout → flexbox, переменные → var(--токен, значение), у каждого элемента data-figma-id), шрифты, компоненты и токены узла. С dir — иконки и картинки в dir/assets и dir/index.html для figma_compare. Это основа: перенеси её в стек пользователя, не меняя значений.",
       "inputSchema": {"type": "object", "properties": {
          "target": {"type": "string", "description": "Узел макета: id:12:34."},
          "dir": {"type": "string", "description": "Папка для ассетов и index.html (абсолютный путь)."},
          "limit": {"type": "number", "description": "Сколько узлов разобрать (по умолчанию 1500)."},
          "session": session},
        "required": ["target"]}},
      {"name": "figma_components",
       "description": "Дизайн-система открытого файла: компоненты (с вариантами и свойствами), текстовые стили, стили заливок и теней — по именам. Смотреть перед figma_build, чтобы собирать экраны из готовых компонентов и стилей файла, а не рисовать с нуля.",
       "inputSchema": {"type": "object", "properties": {
          "query": {"type": "string", "description": "Часть имени — только подходящие."},
          "session": session}}},
      {"name": "figma_tokens",
       "description": "Все токены файла: переменные по наборам и режимам, текстовые стили, тени, стили заливок. format \"css\" — готовые CSS-переменные и классы .text-*; переменная «Набор::имя» из spec → --набор-имя. format \"json\" — как есть. path — сохранить в файл.",
       "inputSchema": {"type": "object", "properties": {
          "format": {"type": "string", "enum": ["css", "json"]},
          "path": {"type": "string", "description": "Куда сохранить (абсолютный путь)."},
          "session": session}}},
      {"name": "figma_assets",
       "description": "Все иконки и картинки узла — одним вызовом в папку: векторные иконки в SVG, картинки в PNG. Одинаковые сохраняются одним файлом, имена — по компоненту или узлу. Возвращает, какой узел в каком файле.",
       "inputSchema": {"type": "object", "properties": {
          "target": {"type": "string", "description": "Узел: id:12:34."},
          "dir": {"type": "string", "description": "Папка для файлов (абсолютный путь)."},
          "format": {"type": "string", "enum": ["auto", "png"], "description": "auto — иконки SVG, картинки PNG (по умолчанию); png — всё в PNG."},
          "scale": {"type": "number", "description": "Масштаб PNG (по умолчанию 2)."},
          "session": session},
        "required": ["target", "dir"]}},
      {"name": "figma_compare",
       "description": "Сверить узел макета со свёрстанным результатом: картинка «макет | результат | отличия» и список областей с отличиями — с узлом макета, которому принадлежит каждая. Разом — несколько ширин (widths), все варианты компонента (variants) или любой набор (cases): сводка по каждому. Результат — image (путь к PNG-скриншоту) или url (снимок делает Chrome без окна, размер — как у узла).",
       "inputSchema": {"type": "object", "properties": {
          "target": {"type": "string", "description": "Узел макета: id:12:34."},
          "image": {"type": "string", "description": "PNG-скриншот результата (абсолютный путь)."},
          "url": {"type": "string", "description": "Страница, где свёрстан только этот блок."},
          "width": {"type": "number", "description": "Ширина окна для url, px (по умолчанию — ширина узла)."},
          "height": {"type": "number", "description": "Высота окна для url, px (по умолчанию — высота узла)."},
          "scale": {"type": "number", "description": "Плотность пикселей снимка для url (по умолчанию 2)."},
          "threshold": {"type": "number", "description": "Порог отличия цвета 0–255 (по умолчанию 40)."},
          "wait": {"type": "number", "description": "Для url: сколько мс страница грузит шрифты и картинки перед снимком (по умолчанию 5000)."},
          "background": {"type": "string", "description": "Фон под прозрачными местами макета, #rrggbb (по умолчанию — цвет угла скриншота)."},
          "widths": {"type": "array", "description": "Адаптив: несколько ширин разом, числа или {width, target} (свой макет на каждую ширину). Страница url снимается в окне каждой ширины.", "items": {}},
          "variants": {"type": "boolean", "description": "Все варианты набора компонентов target разом. В url или image — шаблон: {Свойство} (значение варианта) или {variant} (все значения через дефис)."},
          "cases": {"type": "array", "description": "Несколько сверок разом: объекты с теми же полями (target, url, image, width…) и label; недостающие поля берутся сверху.", "items": {"type": "object"}},
          "session": session}}}
    ])
}

/// Выжимка скилла — для любого MCP-клиента: агент получает её при подключении.
/// Полный текст — ресурс cappy://skill. На английском: так меньше токенов.
const INSTRUCTIONS: &str = "Cappy Bridge runs Figma Plugin API operations in the file open in Figma Desktop.
Start with figma_status; if pluginAlive is false, ask the user to run the Cappy Bridge plugin in Figma (Plugins → Development).
If several files are open, pass session (part of the file name). Before large edits, figma_call checkpoint.
Draw screens with figma_build: one call, a CSS-like tree (layout row|column, gap, padding, width/height number|fill|hug, fill, radius, text, size, weight, children).
First call figma_components and figma_tokens (format json) and build from the file's components (component, variant, text), text styles (style) and variables (\"Collection::name\" for colors and numbers) instead of raw values.
To build a design 1:1 in code: figma_call selection or an id → figma_export to look → figma_tokens to CSS once per project → figma_code with dir (reference HTML/CSS with tokens, assets saved) → port it to the project stack without changing values → figma_compare and fix each listed region (figma_call spec of that node for exact values) until only noise is left.
Addresses: id:12:34, page, page:Name. Loops, conditions or many edits: one figma_execute with JavaScript (figma + $ helpers). Full guide: resource cappy://skill.";

const SKILL: &str = include_str!("../skills/cappy-bridge/SKILL.md");

/// Команды плагина Claude Code (commands/*.md) — как MCP prompts для любого клиента.
const PROMPTS: &[(&str, &str)] = &[
    ("build", include_str!("../commands/build.md")),
    ("compare", include_str!("../commands/compare.md")),
    ("tokens", include_str!("../commands/tokens.md")),
    ("spec", include_str!("../commands/spec.md")),
];

/// Шапка команды (description, argument-hint) и её текст.
fn parse_command(source: &str) -> (String, String, String) {
    let mut description = String::new();
    let mut argument_hint = String::new();
    let mut body = source;
    if let Some(rest) = source.strip_prefix("---\n") {
        if let Some((header, after)) = rest.split_once("\n---\n") {
            body = after;
            for line in header.lines() {
                let (key, value) = line.split_once(": ").unwrap_or((line, ""));
                let value = value.trim().trim_matches('"').to_string();
                match key {
                    "description" => description = value,
                    "argument-hint" => argument_hint = value,
                    _ => {}
                }
            }
        }
    }
    (description, argument_hint, body.trim().to_string())
}

fn prompt_list() -> Value {
    let prompts: Vec<Value> = PROMPTS
        .iter()
        .map(|(name, source)| {
            let (description, argument_hint, _) = parse_command(source);
            json!({
                "name": name,
                "description": description,
                "arguments": [{"name": "arguments", "description": argument_hint, "required": false}],
            })
        })
        .collect();
    json!({"prompts": prompts})
}

fn prompt_get(params: &Value) -> Result<Value, String> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let (_, source) = PROMPTS.iter().find(|(prompt, _)| *prompt == name).ok_or_else(|| format!("нет команды {name}"))?;
    let (description, _, body) = parse_command(source);
    let arguments = params.pointer("/arguments/arguments").and_then(Value::as_str).unwrap_or("");
    let text = body.replace("$ARGUMENTS", arguments);
    Ok(json!({
        "description": description,
        "messages": [{"role": "user", "content": {"type": "text", "text": text}}],
    }))
}

fn resource_list() -> Value {
    json!({"resources": [{
        "uri": "cappy://skill", "name": "Cappy Bridge guide", "mimeType": "text/markdown",
        "description": "Full guide: operations, addresses, $-wrappers, figma_build notation, building layouts 1:1.",
    }]})
}

fn resource_read(params: &Value) -> Result<Value, String> {
    let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
    if uri != "cappy://skill" {
        return Err(format!("нет ресурса {uri}"));
    }
    Ok(json!({"contents": [{"uri": uri, "mimeType": "text/markdown", "text": SKILL}]}))
}

fn as_text(value: &Value, compact: bool) -> String {
    // spec — большое дерево: без отступов он вдвое короче, а читается так же.
    let text = if compact { value.to_string() } else { pretty(value) };
    let character_count = text.chars().count();
    if character_count > MAX_TEXT_CHARACTERS {
        let cut: String = text.chars().take(MAX_TEXT_CHARACTERS).collect();
        return format!("{cut}\n… обрезано ({character_count} символов). Сузьте запрос: depth, limit, fields.");
    }
    text
}

fn run_tool(name: &str, arguments: &Value) -> Result<Vec<Block>, String> {
    ensure_bridge()?;
    if name == "figma_status" {
        return Ok(vec![Block::Text(as_text(&client::ping()?, false))]);
    }
    let session = arguments.get("session").and_then(Value::as_str).map(String::from);
    let timeout = arguments.get("timeout").and_then(Value::as_u64).unwrap_or(180);
    let call = |operation: &str, operation_arguments: Value| client::call(session.as_deref(), operation, operation_arguments, timeout);
    let text = |value: Value, compact: bool| Ok(vec![Block::Text(as_text(&value, compact))]);
    match name {
        "figma_call" => {
            let operation = arguments.get("op").and_then(Value::as_str).ok_or("нужен op")?;
            if !["hello", "selection", "find", "tree", "spec", "checkpoint", "select"].contains(&operation) {
                return Err(format!("figma_call не делает «{operation}»: читать и менять узлы — figma_execute, картинка — figma_export, токены — figma_tokens"));
            }
            let operation_arguments = arguments.get("args").cloned().filter(|value| !value.is_null()).unwrap_or(json!({}));
            text(call(operation, operation_arguments)?, operation == "spec")
        }
        "figma_execute" => text(call("execute", json!({"code": arguments["code"], "depth": arguments.get("depth")}))?, false),
        "figma_export" => tools::export(arguments, &call),
        "figma_components" => text(crate::design_system::list(arguments, &call)?, false),
        "figma_build" => crate::build::build(arguments, &call),
        "figma_code" => crate::code::code(arguments, &call),
                "figma_tokens" => tools::tokens(arguments, &|operation, operation_arguments| client::call(session.as_deref(), operation, operation_arguments, 120)),
        "figma_assets" => text(tools::assets(arguments, &call)?, false),
        "figma_compare" => tools::compare(arguments, &call),
        _ => Err(format!("нет инструмента {name}")),
    }
}

fn content(blocks: Vec<Block>) -> Value {
    Value::Array(
        blocks
            .into_iter()
            .map(|block| match block {
                Block::Text(text) => json!({"type": "text", "text": text}),
                Block::Image(data, mime) => json!({"type": "image", "data": data, "mimeType": mime}),
            })
            .collect(),
    )
}

pub fn run() {
    keep_bridge_alive();
    let stdout = Arc::new(Mutex::new(std::io::stdout()));
    let write = {
        let stdout = stdout.clone();
        move |message: Value| {
            let mut output = stdout.lock().unwrap();
            let mut line = message.to_string();
            line.push('\n');
            let _ = output.write_all(line.as_bytes());
            let _ = output.flush();
        }
    };
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(message) => message,
            Err(_) => {
                write(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "не JSON"}}));
                continue;
            }
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // уведомления ответа не требуют
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match method.as_str() {
            "initialize" => write(json!({"jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2025-06-18")),
                "capabilities": {"tools": {}, "prompts": {}, "resources": {}},
                "instructions": INSTRUCTIONS,
                "serverInfo": {"name": "cappy-bridge", "version": env!("CARGO_PKG_VERSION")}}})),
            "ping" => write(json!({"jsonrpc": "2.0", "id": id, "result": {}})),
            "prompts/list" => write(json!({"jsonrpc": "2.0", "id": id, "result": prompt_list()})),
            "prompts/get" => write(match prompt_get(&params) {
                Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": e}}),
            }),
            "resources/list" => write(json!({"jsonrpc": "2.0", "id": id, "result": resource_list()})),
            "resources/templates/list" => write(json!({"jsonrpc": "2.0", "id": id, "result": {"resourceTemplates": []}})),
            "resources/read" => write(match resource_read(&params) {
                Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": e}}),
            }),
            "tools/list" => write(json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tool_list()}})),
            "tools/call" => {
                // каждый вызов — в своём потоке: долгий экспорт не держит остальные
                let write = write.clone();
                std::thread::spawn(move || {
                    let name = params.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                    let args = params.get("arguments").cloned().unwrap_or(json!({}));
                    let result = match run_tool(&name, &args) {
                        Ok(blocks) => json!({"content": content(blocks)}),
                        // ошибка операции — это ответ для агента, а не сбой протокола
                        Err(e) => json!({"isError": true, "content": [{"type": "text", "text": e}]}),
                    };
                    write(json!({"jsonrpc": "2.0", "id": id, "result": result}));
                });
            }
            _ => write(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("нет метода {method}")}})),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_becomes_a_prompt() {
        let list = prompt_list();
        let names: Vec<&str> = list["prompts"].as_array().unwrap().iter().map(|prompt| prompt["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["build", "compare", "tokens", "spec"]);
        for prompt in list["prompts"].as_array().unwrap() {
            assert!(!prompt["description"].as_str().unwrap().is_empty(), "{prompt}");
        }
    }

    #[test]
    fn prompt_substitutes_arguments() {
        let result = prompt_get(&json!({"name": "compare", "arguments": {"arguments": "id:1:2 http://localhost:3000"}})).unwrap();
        let text = result["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("id:1:2 http://localhost:3000"));
        assert!(!text.contains("$ARGUMENTS"));
        assert!(prompt_get(&json!({"name": "nope"})).is_err());
    }

    #[test]
    fn skill_is_a_resource() {
        let result = resource_read(&json!({"uri": "cappy://skill"})).unwrap();
        assert!(result["contents"][0]["text"].as_str().unwrap().contains("figma_build"));
        assert!(resource_read(&json!({"uri": "cappy://other"})).is_err());
    }

    #[test]
    fn every_tool_has_a_schema_and_a_handler() {
        let tools = tool_list();
        for tool in tools.as_array().unwrap() {
            let name = tool["name"].as_str().unwrap();
            assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
            // Без моста каждый известный инструмент упадёт на подключении, а не на «нет инструмента».
            let source = include_str!("mcp.rs");
            assert!(source.contains(&format!("\"{name}\" =>")) || name == "figma_status", "{name} без обработчика");
        }
    }

    #[test]
    fn long_text_is_cut() {
        let long = json!("x".repeat(MAX_TEXT_CHARACTERS + 10));
        assert!(as_text(&long, true).contains("обрезано"));
    }
}
