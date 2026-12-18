//! Инструменты поверх операций плагина: экспорт картинкой, токены в CSS, ассеты пачкой, сверка.
//! Ничего не знают про конкретные файлы и проекты.

use base64::Engine;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::client;
use crate::img::{self, Image};
use crate::util::{array_field, css_variable, value_to_text, number_field, pretty, slug, string_field};

/// Вызов операции плагина: (операция, аргументы) → результат.
pub type PluginCall<'a> = &'a dyn Fn(&str, Value) -> Result<Value, String>;

/// Блок ответа MCP: текст или картинка (base64, mime).
pub enum Block {
    Text(String),
    Image(String, &'static str),
}

const MAX_SIDE_PIXELS: f64 = 1600.0;
const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const BASE64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Округление до целого, половина — вверх.
fn round(number: f64) -> f64 {
    (number + 0.5).floor()
}

pub fn absolute_path(path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    }
}

fn first_exported_bytes(exported: &Value) -> Result<Vec<u8>, String> {
    client::export_bytes(exported.get(0).ok_or("export ничего не вернул")?)
}

// ── figma_export ──────────────────────────────────────────────
/// Картинка прямо в ответе: агент видит результат за один вызов.
pub fn export(arguments: &Value, call: PluginCall) -> Result<Vec<Block>, String> {
    let target = string_field(arguments, "target");
    let format = arguments.get("format").and_then(Value::as_str).unwrap_or("PNG").to_string();
    let is_raster = format == "PNG" || format == "JPG";
    let mut scale = arguments.get("scale").and_then(Value::as_f64);
    if scale.is_none() && is_raster {
        let size = call("get", json!({"target": target, "props": ["width", "height"]}))?;
        let longest_side = number_field(&size, "width").max(number_field(&size, "height"));
        let longest_side = if longest_side > 0.0 { longest_side } else { MAX_SIDE_PIXELS };
        scale = Some((MAX_SIDE_PIXELS / longest_side).min(2.0));
    }
    let scale = scale.unwrap_or(1.0);
    let exported = call("export", json!({"target": target, "scale": scale, "format": format}))?;
    let first = exported.get(0).ok_or("export ничего не вернул")?;
    let bytes = client::export_bytes(first)?;
    let mut info = json!({
        "id": first.get("id"), "name": first.get("name"),
        "format": format, "scale": scale, "bytes": bytes.len(),
    });
    if let Some(path) = arguments.get("path").and_then(Value::as_str) {
        let path = absolute_path(path);
        std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        info["saved"] = json!(path.display().to_string());
    }
    let mut blocks = Vec::new();
    if is_raster {
        if bytes.len() <= MAX_IMAGE_BYTES {
            let mime = if format == "PNG" { "image/png" } else { "image/jpeg" };
            blocks.push(Block::Image(BASE64.encode(&bytes), mime));
        } else {
            info["note"] = json!("картинка слишком большая для ответа — уменьшите scale или смотрите часть узла");
        }
    }
    blocks.push(Block::Text(pretty(&info)));
    Ok(blocks)
}

// ── figma_tokens ──────────────────────────────────────────────
// Имя переменной: --<набор>-<имя>, «Brand::color/primary» → --brand-color-primary.
// Набор с одним режимом — в :root. С несколькими: первый режим — :root,
// остальные — [data-<набор>="<режим>"].

fn token_value(value: &Value, variable: &Value) -> String {
    if let Some(alias) = value.get("alias") {
        return match alias.as_str() {
            Some(reference) if !reference.is_empty() => format!("var({})", css_variable(reference)),
            _ => "initial".into(),
        };
    }
    match string_field(variable, "type") {
        "FLOAT" => {
            let unitless = array_field(variable, "scopes")
                .iter()
                .any(|scope| matches!(scope.as_str(), Some("OPACITY" | "FONT_WEIGHT")));
            let number = value.as_f64().unwrap_or(0.0);
            if unitless {
                value_to_text(value)
            } else if number == 0.0 {
                "0".into()
            } else {
                format!("{}px", number)
            }
        }
        "STRING" => serde_json::to_string(value).unwrap_or_default(),
        "BOOLEAN" => if value.as_bool().unwrap_or(false) { "1" } else { "0" }.into(),
        _ => value_to_text(value),
    }
}

fn shadow(effect: &Value) -> String {
    let inset = if string_field(effect, "type") == "INNER_SHADOW" { "inset " } else { "" };
    format!(
        "{inset}{}px {}px {}px {}px {}",
        number_field(effect, "x"),
        number_field(effect, "y"),
        number_field(effect, "blur"),
        number_field(effect, "spread"),
        string_field(effect, "color")
    )
}

pub fn tokens_to_css(tokens: &Value) -> String {
    let mut lines = vec![
        "/* Токены из Figma (cappy-bridge). Не править руками — пересобрать figma_tokens. */".to_string(),
        String::new(),
    ];
    let mut root_lines: Vec<String> = Vec::new();
    let mut mode_lines: Vec<String> = Vec::new();

    for collection in array_field(tokens, "collections") {
        let variables = array_field(collection, "variables");
        if variables.is_empty() {
            continue;
        }
        let modes: Vec<&str> = array_field(collection, "modes").iter().filter_map(Value::as_str).collect();
        let Some(first_mode) = modes.first() else { continue };
        let collection_name = string_field(collection, "name");
        if modes.len() > 1 {
            root_lines.push(format!("  /* {collection_name} — режим «{first_mode}» */"));
        } else {
            root_lines.push(format!("  /* {collection_name} */"));
        }
        let declaration = |variable: &Value, mode: &str| {
            let value = variable.get("values").and_then(|values| values.get(mode)).cloned().unwrap_or(Value::Null);
            let name = css_variable(&format!("{collection_name}::{}", string_field(variable, "name")));
            format!("  {name}: {};", token_value(&value, variable))
        };
        for variable in variables {
            root_lines.push(declaration(variable, first_mode));
        }
        for mode in &modes[1..] {
            mode_lines.push(format!("[data-{}=\"{}\"] {{", slug(collection_name), slug(mode)));
            for variable in variables {
                mode_lines.push(declaration(variable, mode));
            }
            mode_lines.push("}".into());
            mode_lines.push(String::new());
        }
    }
    for style in array_field(tokens, "effectStyles") {
        let effects = array_field(style, "effects");
        let style_name = slug(string_field(style, "name"));
        let shadows: Vec<String> = effects
            .iter()
            .filter(|effect| string_field(effect, "type").ends_with("SHADOW"))
            .map(shadow)
            .collect();
        if !shadows.is_empty() {
            root_lines.push(format!("  --shadow-{style_name}: {};", shadows.join(", ")));
        }
        let blur = effects
            .iter()
            .find(|effect| matches!(string_field(effect, "type"), "LAYER_BLUR" | "BACKGROUND_BLUR"));
        if let Some(blur) = blur {
            root_lines.push(format!("  --blur-{style_name}: blur({}px);", number_field(blur, "radius")));
        }
    }
    for style in array_field(tokens, "paintStyles") {
        if let Some(paint) = array_field(style, "paints").first() {
            if paint.get("color").is_some() {
                let value = match paint.get("var").and_then(Value::as_str) {
                    Some(reference) => format!("var({})", css_variable(reference)),
                    None => string_field(paint, "color").to_string(),
                };
                root_lines.push(format!("  --paint-{}: {value};", slug(string_field(style, "name"))));
            }
        }
    }
    if !root_lines.is_empty() {
        lines.push(":root {".into());
        lines.extend(root_lines);
        lines.push("}".into());
        lines.push(String::new());
    }
    lines.extend(mode_lines);

    for style in array_field(tokens, "textStyles") {
        let no_variables = Map::new();
        let bound_variables = style.get("vars").and_then(Value::as_object).unwrap_or(&no_variables);
        // Если свойство привязано к переменной — var(--…), иначе само значение.
        let value_or_variable = |property: &str, raw_value: String| match bound_variables.get(property).and_then(Value::as_str) {
            Some(reference) => format!("var({})", css_variable(reference)),
            None => raw_value,
        };
        let font_family = serde_json::to_string(&style["font"]).unwrap_or_default();
        let mut rules = vec![
            format!("font-family: {};", value_or_variable("fontFamily", font_family)),
            format!("font-weight: {};", value_or_variable("fontWeight", value_to_text(&style["weight"]))),
            format!("font-size: {};", value_or_variable("fontSize", format!("{}px", value_to_text(&style["size"])))),
        ];
        if string_field(style, "style").to_lowercase().contains("italic") {
            rules.push("font-style: italic;".into());
        }
        if let Some(line_height) = style.get("lineHeight").filter(|value| !value.is_null()) {
            let raw_value =
                if line_height.is_number() { format!("{}px", value_to_text(line_height)) } else { value_to_text(line_height) };
            rules.push(format!("line-height: {};", value_or_variable("lineHeight", raw_value)));
        }
        if let Some(letter_spacing) = style.get("letterSpacing").filter(|value| !value.is_null()) {
            let raw_value = if letter_spacing.is_number() {
                format!("{}px", value_to_text(letter_spacing))
            } else {
                let percent: f64 = value_to_text(letter_spacing).trim_end_matches('%').trim().parse().unwrap_or(0.0);
                format!("{}em", percent / 100.0)
            };
            rules.push(format!("letter-spacing: {};", value_or_variable("letterSpacing", raw_value)));
        }
        if let Some(text_case) = style.get("case").and_then(Value::as_str) {
            let transform = match text_case {
                "UPPER" => "uppercase",
                "LOWER" => "lowercase",
                "TITLE" => "capitalize",
                _ => "none",
            };
            rules.push(format!("text-transform: {transform};"));
        }
        if let Some(decoration) = style.get("decoration").and_then(Value::as_str) {
            let line = if decoration == "STRIKETHROUGH" { "line-through" } else { "underline" };
            rules.push(format!("text-decoration: {line};"));
        }
        lines.push(format!(".text-{} {{", slug(string_field(style, "name"))));
        lines.extend(rules.into_iter().map(|rule| format!("  {rule}")));
        lines.push("}".into());
        lines.push(String::new());
    }
    lines.join("\n")
}

pub fn tokens(arguments: &Value, call: PluginCall) -> Result<Vec<Block>, String> {
    let tokens = call("tokens", json!({}))?;
    let text = if string_field(arguments, "format") == "json" { pretty(&tokens) } else { tokens_to_css(&tokens) };
    let mut saved_note = String::new();
    if let Some(path) = arguments.get("path").and_then(Value::as_str) {
        let path = absolute_path(path);
        std::fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
        saved_note = format!(" → {}", path.display());
    }
    let collections = array_field(&tokens, "collections");
    let variable_count: usize = collections.iter().map(|collection| array_field(collection, "variables").len()).sum();
    let header = format!(
        "{variable_count} переменных в {} наборах, {} текстовых стилей, {} стилей теней, {} стилей заливок{saved_note}",
        collections.len(),
        array_field(&tokens, "textStyles").len(),
        array_field(&tokens, "effectStyles").len(),
        array_field(&tokens, "paintStyles").len()
    );
    Ok(vec![Block::Text(format!("{header}\n\n{text}"))])
}

// ── figma_assets ──────────────────────────────────────────────
// Что считать ассетом, решает spec (asset: svg — иконка, image — картинка-заливка).
// Одинаковые ассеты сохраняются одним файлом.

fn collect_assets<'a>(node: &'a Value, found: &mut Vec<&'a Value>) {
    if node.get("asset").is_some() {
        found.push(node); // внутрь ассета не идём: он выгружается целиком
    } else {
        for child in array_field(node, "children") {
            collect_assets(child, found);
        }
    }
}

pub fn transliterate(text: &str) -> String {
    text.chars()
        .map(|character| {
            let latin = match character {
                'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'е' | 'ё' => "e", 'ж' => "zh",
                'з' => "z", 'и' => "i", 'й' => "y", 'к' => "k", 'л' => "l", 'м' => "m", 'н' => "n",
                'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'у' => "u", 'ф' => "f",
                'х' => "h", 'ц' => "ts", 'ч' => "ch", 'ш' => "sh", 'щ' => "sch", 'ъ' | 'ь' => "",
                'ы' => "y", 'э' => "e", 'ю' => "yu", 'я' => "ya",
                _ => return character.to_string(),
            };
            latin.to_string()
        })
        .collect()
}

/// Имя файла: у экземпляра — имя компонента (осмысленнее, чем «Vector»), иначе имя узла.
fn asset_base_name(node: &Value) -> String {
    let source = match node.get("component").and_then(Value::as_str) {
        Some(component) => component
            .split('/')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-"),
        None => string_field(node, "name").to_string(),
    };
    let base_name = transliterate(&slug(&source.replace('=', "-")));
    if base_name.is_empty() { "asset".into() } else { base_name }
}

/// Для сравнения SVG: Figma вписывает в каждый экспорт свои id (clipPath, filter) — их убираем.
fn svg_comparison_key(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    let mut result = String::with_capacity(text.len());
    let mut rest: &str = &text;
    while !rest.is_empty() {
        let next_cut = [" id=\"", "url(#", "href=\"#"]
            .iter()
            .filter_map(|pattern| rest.find(pattern).map(|index| (index, *pattern)))
            .min_by_key(|(index, _)| *index);
        match next_cut {
            None => {
                result.push_str(rest);
                break;
            }
            Some((index, pattern)) => {
                result.push_str(&rest[..index]);
                let after = &rest[index + pattern.len()..];
                let closing = if pattern == "url(#" { ')' } else { '"' };
                rest = after.find(closing).map(|end| &after[end + 1..]).unwrap_or("");
            }
        }
    }
    result.into_bytes()
}

pub fn assets(arguments: &Value, call: PluginCall) -> Result<Value, String> {
    let spec = call("spec", json!({"target": string_field(arguments, "target")}))?;
    let mut found = Vec::new();
    collect_assets(&spec, &mut found);
    let directory = absolute_path(arguments.get("dir").and_then(Value::as_str).ok_or("нужен dir")?);
    std::fs::create_dir_all(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    let scale = arguments.get("scale").and_then(Value::as_f64).unwrap_or(2.0);
    let mut file_by_hash: HashMap<String, String> = HashMap::new();
    let mut used_names: HashSet<String> = HashSet::new();
    let mut files = Vec::new();
    let mut skipped = Vec::new();

    for node in &found {
        let node_id = string_field(node, "id");
        let as_svg = string_field(node, "asset") == "svg" && string_field(arguments, "format") != "png";
        let export_arguments = if as_svg {
            json!({"target": format!("id:{node_id}"), "format": "SVG"})
        } else {
            json!({"target": format!("id:{node_id}"), "format": "PNG", "scale": scale})
        };
        let exported = match call("export", export_arguments) {
            Ok(exported) => exported,
            Err(e) => {
                let reason = if e.contains("visible layers") { "скрыт в макете".to_string() } else { e.chars().take(120).collect() };
                skipped.push(json!({"id": node_id, "name": node["name"], "error": reason}));
                continue;
            }
        };
        let bytes = first_exported_bytes(&exported)?;
        let hash_source = if as_svg { svg_comparison_key(&bytes) } else { bytes.clone() };
        let hash = sha1_smol::Sha1::from(hash_source).digest().to_string();
        if let Some(existing_file) = file_by_hash.get(&hash) {
            files.push(json!({"id": node_id, "name": node["name"], "file": existing_file, "same": true}));
            continue;
        }
        let extension = if as_svg { "svg" } else { "png" };
        let base_name = asset_base_name(node);
        let mut file_name = format!("{base_name}.{extension}");
        let mut suffix = 2;
        while used_names.contains(&file_name) {
            file_name = format!("{base_name}-{suffix}.{extension}");
            suffix += 1;
        }
        std::fs::write(directory.join(&file_name), &bytes).map_err(|e| format!("{file_name}: {e}"))?;
        used_names.insert(file_name.clone());
        file_by_hash.insert(hash, file_name.clone());
        files.push(json!({"id": node_id, "name": node["name"], "file": file_name}));
    }
    let mut result = json!({
        "dir": directory.display().to_string(),
        "saved": file_by_hash.len(),
        "found": found.len(),
        "files": files,
    });
    if !skipped.is_empty() {
        result["skipped"] = Value::Array(skipped);
    }
    Ok(result)
}

// ── figma_compare ─────────────────────────────────────────────
// Сверка узла макета со свёрстанным результатом: картинка «макет | результат | отличия»
// и области отличий, у каждой — узел макета, которому она принадлежит.

const CHROME_PATHS: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
];

fn screenshot(url: &str, width: f64, height: f64, pixel_ratio: f64, wait_milliseconds: f64) -> Result<Image, String> {
    let chrome = std::env::var("CHROME_PATH")
        .ok()
        .or_else(|| CHROME_PATHS.iter().find(|path| Path::new(path).exists()).map(|path| path.to_string()))
        .ok_or("не нашёл Chrome для снимка страницы: передайте image (путь к скриншоту) или CHROME_PATH")?;
    let directory = std::env::temp_dir().join(format!("cappy-shot-{}", crate::token::new_id()));
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let output_file = directory.join("shot.png");
    // virtual-time-budget: Chrome ждёт загрузки шрифтов и картинок, иначе снимок делается
    // до того, как веб-шрифт подгрузился, и текст на нём пустой.
    let process = std::process::Command::new(chrome)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-first-run",
            &format!("--virtual-time-budget={}", wait_milliseconds as i64),
            "--run-all-compositor-stages-before-draw",
            &format!("--window-size={},{}", round(width), round(height)),
            &format!("--force-device-scale-factor={}", pixel_ratio),
            &format!("--screenshot={}", output_file.display()),
            url,
        ])
        .output()
        .map_err(|e| format!("Chrome не запустился: {e}"))?;
    let bytes = std::fs::read(&output_file).map_err(|_| {
        let stderr: String = String::from_utf8_lossy(&process.stderr).chars().take(300).collect();
        format!("Chrome не сделал снимок: {stderr}")
    })?;
    let _ = std::fs::remove_dir_all(&directory);
    img::decode(&bytes)
}

struct Rectangle {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rectangle {
    fn area(&self) -> f64 {
        self.width * self.height
    }
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

struct DesignNode {
    id: String,
    name: String,
    bounds: Rectangle,
}

/// Дерево узлов → плоский список с координатами от левого верхнего угла сверяемого узла.
fn flatten_tree(node: &Value, origin_x: f64, origin_y: f64, nodes: &mut Vec<DesignNode>) {
    if let Some(bounds) = node.get("absoluteBoundingBox").filter(|bounds| bounds.is_object()) {
        let width = bounds.get("width").or_else(|| bounds.get("w")).and_then(Value::as_f64).unwrap_or(0.0);
        let height = bounds.get("height").or_else(|| bounds.get("h")).and_then(Value::as_f64).unwrap_or(0.0);
        nodes.push(DesignNode {
            id: value_to_text(&node["id"]),
            name: value_to_text(&node["name"]),
            bounds: Rectangle {
                x: number_field(bounds, "x") - origin_x,
                y: number_field(bounds, "y") - origin_y,
                width,
                height,
            },
        });
    }
    for child in array_field(node, "children") {
        flatten_tree(child, origin_x, origin_y, nodes);
    }
}

/// Макет кладём на фон страницы: прозрачные места в макете — это фон, а не «отличие».
fn place_on_background(image: &mut Image, background: [u8; 3]) {
    for pixel in image.pixels.chunks_mut(4) {
        let alpha = pixel[3] as f64 / 255.0;
        for channel in 0..3 {
            pixel[channel] = round(pixel[channel] as f64 * alpha + background[channel] as f64 * (1.0 - alpha)) as u8;
        }
        pixel[3] = 255;
    }
}

fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let hex = hex.trim_start_matches('#');
    let channel = |start: usize| hex.get(start..start + 2).and_then(|part| u8::from_str_radix(part, 16).ok()).unwrap_or(0);
    [channel(0), channel(2), channel(4)]
}

/// Одна сверка: картинка «макет | результат | отличия» и сводка.
fn compare_one(arguments: &Value, call: PluginCall) -> Result<(Image, Value), String> {
    let target = string_field(arguments, "target");
    let node = call(
        "get",
        json!({"target": target, "props": ["width", "height", "absoluteBoundingBox", "name", "id"]}),
    )?;
    let (node_width, node_height) = (number_field(&node, "width"), number_field(&node, "height"));
    if node_width <= 0.0 {
        return Err("у узла нет ширины".into());
    }
    let pixel_ratio = arguments.get("scale").and_then(Value::as_f64).unwrap_or(2.0);
    let result_image = if let Some(path) = arguments.get("image").and_then(Value::as_str) {
        img::decode(&std::fs::read(absolute_path(path)).map_err(|e| format!("{path}: {e}"))?)?
    } else if let Some(url) = arguments.get("url").and_then(Value::as_str) {
        let width = arguments.get("width").and_then(Value::as_f64).unwrap_or(node_width);
        let height = arguments.get("height").and_then(Value::as_f64).unwrap_or(node_height);
        let wait = arguments.get("wait").and_then(Value::as_f64).unwrap_or(5000.0);
        screenshot(url, width, height, pixel_ratio, wait)?
    } else {
        return Err("нужен image (путь к PNG-скриншоту) или url страницы".into());
    };

    // Макет в масштабе скриншота по ширине.
    let scale = result_image.width as f64 / node_width;
    let exported = call("export", json!({"target": target, "scale": scale, "format": "PNG"}))?;
    let mut design_image = img::decode(&first_exported_bytes(&exported)?)?;
    if design_image.width != result_image.width {
        let height = round(design_image.height as f64 * result_image.width as f64 / design_image.width as f64) as usize;
        design_image = img::resize(&design_image, result_image.width, height.max(1));
    }
    let background = match arguments.get("background").and_then(Value::as_str) {
        Some(hex) => hex_to_rgb(hex),
        None => [result_image.pixels[0], result_image.pixels[1], result_image.pixels[2]],
    };
    place_on_background(&mut design_image, background);

    let width = result_image.width;
    let height = result_image.height.min(design_image.height);
    let threshold = arguments.get("threshold").and_then(Value::as_f64).unwrap_or(40.0);
    let mut diff_pixels = vec![0u8; width * height * 4];
    let cell_size = (round(8.0 * scale) as usize).max(4);
    let (columns, rows) = (width.div_ceil(cell_size), height.div_ceil(cell_size));
    let mut differing_per_cell = vec![0u32; columns * rows];
    let mut differing_total = 0usize;
    for y in 0..height {
        for x in 0..width {
            let design_index = (y * width + x) * 4;
            let result_index = (y * result_image.width + x) * 4;
            let difference = (0..3)
                .map(|channel| {
                    (design_image.pixels[design_index + channel] as i32 - result_image.pixels[result_index + channel] as i32).abs()
                })
                .max()
                .unwrap_or(0);
            if difference as f64 > threshold {
                differing_total += 1;
                differing_per_cell[(y / cell_size) * columns + x / cell_size] += 1;
                diff_pixels[design_index..design_index + 4].copy_from_slice(&[255, 40, 40, 255]);
            } else {
                // Совпавшее — бледным серым, чтобы красное было видно.
                let gray = (design_image.pixels[design_index] as f64 * 0.3
                    + design_image.pixels[design_index + 1] as f64 * 0.59
                    + design_image.pixels[design_index + 2] as f64 * 0.11)
                    * 0.35
                    + 160.0;
                let gray = gray.min(255.0) as u8;
                diff_pixels[design_index..design_index + 4].copy_from_slice(&[gray, gray, gray, 255]);
            }
        }
    }

    // Области: клетки, где отличается больше 3% пикселей, склеиваем в прямоугольники.
    let is_hot = |cell: usize| differing_per_cell[cell] as f64 > (cell_size * cell_size) as f64 * 0.03;
    let mut visited = vec![false; differing_per_cell.len()];
    let mut regions: Vec<Rectangle> = Vec::new();
    for start_cell in 0..differing_per_cell.len() {
        if visited[start_cell] || !is_hot(start_cell) {
            continue;
        }
        let (mut left, mut top) = (start_cell % columns, start_cell / columns);
        let (mut right, mut bottom) = (left, top);
        let mut stack = vec![start_cell];
        visited[start_cell] = true;
        while let Some(cell) = stack.pop() {
            let (cell_x, cell_y) = (cell % columns, cell / columns);
            left = left.min(cell_x);
            right = right.max(cell_x);
            top = top.min(cell_y);
            bottom = bottom.max(cell_y);
            for (step_x, step_y) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (neighbour_x, neighbour_y) = (cell_x as i64 + step_x, cell_y as i64 + step_y);
                if neighbour_x >= 0 && neighbour_y >= 0 && (neighbour_x as usize) < columns && (neighbour_y as usize) < rows {
                    let neighbour = neighbour_y as usize * columns + neighbour_x as usize;
                    if !visited[neighbour] && is_hot(neighbour) {
                        visited[neighbour] = true;
                        stack.push(neighbour);
                    }
                }
            }
        }
        let cell_in_design = cell_size as f64 / scale;
        regions.push(Rectangle {
            x: left as f64 * cell_in_design,
            y: top as f64 * cell_in_design,
            width: (right - left + 1) as f64 * cell_in_design,
            height: (bottom - top + 1) as f64 * cell_in_design,
        });
    }
    regions.sort_by(|first, second| second.area().partial_cmp(&first.area()).unwrap());

    // Каждой области — самый мелкий узел макета, внутри которого её центр.
    let mut design_nodes = Vec::new();
    let tree_arguments =
        json!({"target": target, "depth": 30, "fields": ["absoluteBoundingBox"], "noText": true, "limit": 4000});
    if let Ok(tree) = call("tree", tree_arguments) {
        let origin = &node["absoluteBoundingBox"];
        flatten_tree(&tree, number_field(origin, "x"), number_field(origin, "y"), &mut design_nodes);
        if !design_nodes.is_empty() {
            design_nodes.remove(0); // сам сверяемый узел
        }
    }
    let max_regions = arguments.get("maxRegions").and_then(Value::as_u64).unwrap_or(12) as usize;
    let region_list: Vec<Value> = regions
        .iter()
        .take(max_regions)
        .map(|region| {
            let (center_x, center_y) = (region.x + region.width / 2.0, region.y + region.height / 2.0);
            let owner = design_nodes
                .iter()
                .filter(|design_node| design_node.bounds.contains(center_x, center_y))
                .min_by(|first, second| first.bounds.area().partial_cmp(&second.bounds.area()).unwrap());
            json!({
                "x": round(region.x), "y": round(region.y), "w": round(region.width), "h": round(region.height),
                "node": owner.map(|owner| json!({"id": owner.id, "name": owner.name})),
            })
        })
        .collect();

    // Картинка «макет | результат | отличия», не шире 2400 px.
    let gap = 8;
    let side_width = width * 3 + gap * 2;
    let mut side_by_side = Image { width: side_width, height, pixels: vec![255u8; side_width * height * 4] };
    for y in 0..height {
        let row_start = |offset: usize| (y * side_width + offset) * 4;
        let row_bytes = width * 4;
        side_by_side.pixels[row_start(0)..row_start(0) + row_bytes]
            .copy_from_slice(&design_image.pixels[y * row_bytes..(y + 1) * row_bytes]);
        let result_row = y * result_image.width * 4;
        side_by_side.pixels[row_start(width + gap)..row_start(width + gap) + row_bytes]
            .copy_from_slice(&result_image.pixels[result_row..result_row + row_bytes]);
        side_by_side.pixels[row_start(2 * (width + gap))..row_start(2 * (width + gap)) + row_bytes]
            .copy_from_slice(&diff_pixels[y * row_bytes..(y + 1) * row_bytes]);
    }
    let picture = if side_width > 2400 {
        let scaled_height = (round(height as f64 * 2400.0 / side_width as f64) as usize).max(1);
        img::resize(&side_by_side, 2400, scaled_height)
    } else {
        side_by_side
    };

    let result_height = round(result_image.height as f64 / scale);
    let mut info = json!({
        "node": {"id": node["id"], "name": node["name"], "w": node_width, "h": node_height},
        "result": {"w": round(result_image.width as f64 / scale), "h": result_height},
    });
    if (result_image.height as f64 - design_image.height as f64).abs() > scale * 2.0 {
        info["heightMismatch"] = json!(format!("высота: макет {}, результат {}", round(node_height), result_height));
    }
    info["diffPercent"] = json!(round(differing_total as f64 / (width * height).max(1) as f64 * 1000.0) / 10.0);
    info["regions"] = Value::Array(region_list);
    info["legend"] = json!("картинка: макет | результат | отличия (красное). Координаты — в px макета от его левого верхнего угла.");
    Ok((picture, info))
}

/// Подставить в шаблон {Свойство} и {variant}: url страницы или путь к скриншоту варианта.
fn fill_template(template: &str, values: &Map<String, Value>, variant_slug: &str) -> String {
    let mut text = template.replace("{variant}", variant_slug);
    for (key, value) in values {
        text = text.replace(&format!("{{{key}}}"), &value_to_text(value));
    }
    text
}

/// Варианты набора компонентов — каждый своей сверкой. Результат каждого варианта:
/// url или image с {Свойство}/{variant} в шаблоне.
fn variant_cases(arguments: &Value, call: PluginCall) -> Result<Vec<(String, Value)>, String> {
    let target = string_field(arguments, "target");
    let found = call(
        "find",
        json!({"scope": target, "types": ["COMPONENT"], "fields": ["variantProperties"], "limit": 500}),
    )?;
    let variants = array_field(&found, "nodes");
    if variants.is_empty() {
        return Err(format!("в {target} нет вариантов: нужен набор компонентов (COMPONENT_SET)"));
    }
    let has_template = ["url", "image"]
        .iter()
        .any(|key| arguments.get(*key).and_then(Value::as_str).is_some_and(|text| text.contains('{')));
    if !has_template {
        return Err("для variants в url или image нужен шаблон: {variant} или {Свойство}, например http://localhost:3000/button?kind={Kind}&state={State}".into());
    }
    let mut cases = Vec::new();
    for variant in variants {
        let values = variant.get("variantProperties").and_then(Value::as_object).cloned().unwrap_or_default();
        let variant_slug = slug(&values.values().map(value_to_text).collect::<Vec<_>>().join(" "));
        let mut case = arguments.clone();
        case["target"] = json!(format!("id:{}", string_field(variant, "id")));
        for key in ["url", "image"] {
            if let Some(template) = arguments.get(key).and_then(Value::as_str) {
                case[key] = json!(fill_template(template, &values, &variant_slug));
            }
        }
        cases.push((string_field(variant, "name").to_string(), case));
    }
    Ok(cases)
}

/// Сверки разом: cases (свои target/url/image/width у каждой), variants (все варианты набора
/// компонентов) или widths (макет каждой ширины против страницы в окне той же ширины).
fn compare_cases(arguments: &Value, call: PluginCall) -> Result<Option<Vec<(String, Value)>>, String> {
    let mut base = arguments.clone();
    if let Some(object) = base.as_object_mut() {
        for key in ["cases", "variants", "widths"] {
            object.remove(key);
        }
    }
    let merged = |extra: &Value| {
        let mut case = base.clone();
        if let (Some(case_object), Some(extra_object)) = (case.as_object_mut(), extra.as_object()) {
            for (key, value) in extra_object {
                case_object.insert(key.clone(), value.clone());
            }
        }
        case
    };
    if let Some(cases) = arguments.get("cases").and_then(Value::as_array) {
        return Ok(Some(
            cases
                .iter()
                .enumerate()
                .map(|(index, case)| {
                    let label = case.get("label").and_then(Value::as_str).map(String::from).unwrap_or_else(|| format!("{}", index + 1));
                    (label, merged(case))
                })
                .collect(),
        ));
    }
    if arguments.get("variants") == Some(&Value::Bool(true)) {
        return variant_cases(&base, call).map(Some);
    }
    if let Some(widths) = arguments.get("widths").and_then(Value::as_array) {
        let mut cases = Vec::new();
        for item in widths {
            let extra = match item {
                Value::Number(width) => json!({"width": width}),
                Value::Object(_) => item.clone(),
                _ => return Err("widths: числа или {width, target}".into()),
            };
            let width = extra.get("width").and_then(Value::as_f64).ok_or("widths: у каждого элемента нужна width")?;
            cases.push((format!("{width}px"), merged(&extra)));
        }
        return Ok(Some(cases));
    }
    Ok(None)
}

pub fn compare(arguments: &Value, call: PluginCall) -> Result<Vec<Block>, String> {
    let Some(cases) = compare_cases(arguments, call)? else {
        let (picture, info) = compare_one(arguments, call)?;
        return Ok(vec![Block::Image(BASE64.encode(img::encode(&picture)), "image/png"), Block::Text(pretty(&info))]);
    };
    if cases.is_empty() {
        return Err("нечего сверять: список пуст".into());
    }
    let mut pictures = Vec::new();
    let mut summary = Vec::new();
    for (label, case) in &cases {
        match compare_one(case, call) {
            Ok((picture, mut info)) => {
                if let Some(regions) = info.get_mut("regions").and_then(Value::as_array_mut) {
                    regions.truncate(5);
                }
                info["label"] = json!(label);
                pictures.push(picture);
                summary.push(info);
            }
            Err(e) => summary.push(json!({"label": label, "error": e})),
        }
    }
    let worst = summary
        .iter()
        .filter_map(|info| info.get("diffPercent").and_then(Value::as_f64))
        .fold(0.0, f64::max);
    let mut blocks = Vec::new();
    if !pictures.is_empty() {
        blocks.push(Block::Image(BASE64.encode(img::encode(&stack_vertically(&pictures))), "image/png"));
    }
    blocks.push(Block::Text(pretty(&json!({
        "cases": summary,
        "worstDiffPercent": worst,
        "legend": "картинки сверху вниз — в порядке cases: макет | результат | отличия. У каждого случая — 5 самых крупных областей; подробнее — отдельный figma_compare.",
    }))));
    Ok(blocks)
}

/// Картинки друг под другом, по ширине самой широкой; итог не шире 2400 и не выше 8000 px.
fn stack_vertically(pictures: &[Image]) -> Image {
    let gap = 24;
    let width = pictures.iter().map(|picture| picture.width).max().unwrap_or(1);
    let height = pictures.iter().map(|picture| picture.height).sum::<usize>() + gap * pictures.len().saturating_sub(1);
    let mut stacked = Image { width, height, pixels: vec![255u8; width * height * 4] };
    let mut top = 0;
    for picture in pictures {
        for y in 0..picture.height {
            let source = y * picture.width * 4;
            let destination = ((top + y) * width) * 4;
            stacked.pixels[destination..destination + picture.width * 4].copy_from_slice(&picture.pixels[source..source + picture.width * 4]);
        }
        top += picture.height + gap;
    }
    let factor = (2400.0 / width as f64).min(8000.0 / height as f64).min(1.0);
    if factor < 1.0 {
        let new_width = (round(width as f64 * factor) as usize).max(1);
        let new_height = (round(height as f64 * factor) as usize).max(1);
        img::resize(&stacked, new_width, new_height)
    } else {
        stacked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tokens() -> Value {
        json!({
            "collections": [
                {"name": "Theme", "modes": ["Light", "Dark"], "variables": [
                    {"name": "bg", "type": "COLOR", "values": {"Light": "#ffffff", "Dark": "#000000"}},
                    {"name": "accent", "type": "COLOR", "values": {"Light": {"alias": "Brand::gold"}, "Dark": {"alias": "Brand::gold"}}}
                ]},
                {"name": "Radius", "modes": ["Value"], "variables": [
                    {"name": "radius/md", "type": "FLOAT", "values": {"Value": 12}},
                    {"name": "zero", "type": "FLOAT", "values": {"Value": 0}},
                    {"name": "dim", "type": "FLOAT", "scopes": ["OPACITY"], "values": {"Value": 0.5}}
                ]}
            ],
            "textStyles": [
                {"name": "Text/H1", "font": "Inter", "style": "Bold", "weight": 700, "size": 28, "lineHeight": 34,
                 "letterSpacing": "-2%", "vars": {"fontSize": "Type::h1"}}
            ],
            "effectStyles": [
                {"name": "Elevation/Card", "effects": [{"type": "DROP_SHADOW", "x": 0, "y": 4, "blur": 12, "spread": 0, "color": "#00000014"}]}
            ],
            "paintStyles": []
        })
    }

    #[test]
    fn tokens_first_mode_goes_to_root_and_others_to_data_attribute() {
        let css = tokens_to_css(&sample_tokens());
        assert!(css.contains("  --theme-bg: #ffffff;"));
        assert!(css.contains("[data-theme=\"dark\"] {\n  --theme-bg: #000000;"));
        assert!(css.contains("  --theme-accent: var(--brand-gold);"));
    }

    #[test]
    fn tokens_numbers_get_units_except_unitless_scopes() {
        let css = tokens_to_css(&sample_tokens());
        assert!(css.contains("  --radius-radius-md: 12px;"));
        assert!(css.contains("  --radius-zero: 0;"));
        assert!(css.contains("  --radius-dim: 0.5;"));
    }

    #[test]
    fn tokens_text_styles_and_shadows() {
        let css = tokens_to_css(&sample_tokens());
        assert!(css.contains(".text-text-h1 {"));
        assert!(css.contains("  font-size: var(--type-h1);"));
        assert!(css.contains("  font-weight: 700;"));
        assert!(css.contains("  line-height: 34px;"));
        assert!(css.contains("  letter-spacing: -0.02em;"));
        assert!(css.contains("  --shadow-elevation-card: 0px 4px 12px 0px #00000014;"));
    }

    #[test]
    fn variant_template_is_filled() {
        let values = json!({"Kind": "Primary", "State": "Hover"}).as_object().unwrap().clone();
        assert_eq!(
            fill_template("http://x/button?kind={Kind}&state={State}#{variant}", &values, "primary-hover"),
            "http://x/button?kind=Primary&state=Hover#primary-hover"
        );
    }

    #[test]
    fn widths_and_cases_become_separate_comparisons() {
        let no_plugin: PluginCall = &|_, _| Err("нет плагина".to_string());
        let cases = compare_cases(&json!({"target": "id:1:1", "url": "http://x", "widths": [390, {"width": 1440, "target": "id:2:2"}]}), no_plugin)
            .unwrap()
            .unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].0, "390px");
        assert_eq!(cases[0].1["width"], 390);
        assert_eq!(cases[0].1["target"], "id:1:1");
        assert_eq!(cases[1].1["target"], "id:2:2");
        assert!(cases[1].1.get("widths").is_none());
        let cases = compare_cases(&json!({"url": "http://x", "cases": [{"target": "id:1:1", "label": "светлая"}]}), no_plugin).unwrap().unwrap();
        assert_eq!(cases[0].0, "светлая");
        assert_eq!(cases[0].1["url"], "http://x");
        assert!(compare_cases(&json!({"target": "id:1:1"}), no_plugin).unwrap().is_none());
    }

    #[test]
    fn stacked_pictures_keep_order() {
        let red = Image { width: 2, height: 1, pixels: vec![255, 0, 0, 255, 255, 0, 0, 255] };
        let blue = Image { width: 1, height: 1, pixels: vec![0, 0, 255, 255] };
        let stacked = stack_vertically(&[red, blue]);
        assert_eq!((stacked.width, stacked.height), (2, 26));
        assert_eq!(&stacked.pixels[0..4], &[255, 0, 0, 255]);
        assert_eq!(&stacked.pixels[25 * 2 * 4..25 * 2 * 4 + 4], &[0, 0, 255, 255]);
    }

    #[test]
    fn svg_key_ignores_figma_ids() {
        let first = br#"<svg><clipPath id="clip0_1_2"><rect/></clipPath><g clip-path="url(#clip0_1_2)"/></svg>"#;
        let second = br#"<svg><clipPath id="clip0_9_9"><rect/></clipPath><g clip-path="url(#clip0_9_9)"/></svg>"#;
        assert_eq!(svg_comparison_key(first), svg_comparison_key(second));
    }

    #[test]
    fn asset_names_are_latin_from_component() {
        assert_eq!(asset_base_name(&json!({"name": "Vector", "component": "Иконки / Сердце"})), "ikonki-serdtse");
        assert_eq!(asset_base_name(&json!({"name": "Знак App Store"})), "znak-app-store");
        assert_eq!(asset_base_name(&json!({"name": "///"})), "asset");
    }
}
