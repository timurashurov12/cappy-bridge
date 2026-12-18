//! figma_code: узел макета → эталонные HTML и CSS по правилам, без угадывания.
//! Auto-layout → flexbox, абсолютные слои → position: absolute, переменные → var(--токен, значение),
//! у каждого элемента data-figma-id — по нему сверка и перенос в стек проекта.
//! Это эталон, а не код проекта: агент переносит его в стек пользователя (React, Vue…),
//! подставляя компоненты проекта вместо экземпляров компонентов макета.

use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::tools::{self, Block, PluginCall};
use crate::util::{css_variable, number_field, pretty, slug, string_field, value_to_text};

fn pixels(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        "0".into()
    } else {
        format!("{}px", value_to_text(&json!(rounded)))
    }
}

fn number_text(value: f64) -> String {
    value_to_text(&json!((value * 1000.0).round() / 1000.0))
}

/// var(--токен, запасное значение): работает и без CSS токенов, и с ними.
fn with_variable(value: String, variable: Option<&str>) -> String {
    match variable {
        Some(name) if !name.is_empty() => format!("var({}, {value})", css_variable(name)),
        _ => value,
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Цвет из spec: "#rrggbb", {value, var} или {color, var}.
fn color_of(value: &Value) -> Option<String> {
    match value {
        Value::String(hex) => Some(hex.clone()),
        Value::Object(object) => {
            let hex = object.get("value").or_else(|| object.get("color")).and_then(Value::as_str)?;
            Some(with_variable(hex.to_string(), object.get("var").and_then(Value::as_str)))
        }
        _ => None,
    }
}

/// Угол линейного градиента CSS из gradientTransform Figma.
fn gradient_angle(transform: &Value) -> f64 {
    let row = |index: usize| -> [f64; 3] {
        let numbers = transform.get(index).and_then(Value::as_array);
        let at = |column: usize| numbers.and_then(|row| row.get(column)).and_then(Value::as_f64).unwrap_or(0.0);
        [at(0), at(1), at(2)]
    };
    let ([a, b, c], [d, e, f]) = (row(0), row(1));
    let determinant = a * e - b * d;
    if determinant.abs() < 1e-9 {
        return 180.0;
    }
    // Обратное преобразование: точки ручек градиента (0, .5) и (1, .5) в координатах узла.
    let inverse = |x: f64, y: f64| -> (f64, f64) {
        let (x, y) = (x - c, y - f);
        ((e * x - b * y) / determinant, (-d * x + a * y) / determinant)
    };
    let (start, end) = (inverse(0.0, 0.5), inverse(1.0, 0.5));
    let degrees = (end.0 - start.0).atan2(-(end.1 - start.1)).to_degrees();
    (degrees + 360.0) % 360.0
}

struct Generator<'a> {
    css: Vec<String>,
    class_counts: HashMap<String, usize>,
    assets: &'a HashMap<String, String>,
    asset_prefix: String,
    fonts: BTreeMap<String, BTreeSet<i64>>,
    components: BTreeMap<String, Vec<String>>,
    notes: BTreeSet<String>,
    variables: BTreeSet<String>,
}

impl Generator<'_> {
    fn class_for(&mut self, node: &Value) -> String {
        // Латиница и не больше трёх слов: имя слоя из текста бывает целым предложением.
        let words: Vec<String> = slug(&tools::transliterate(&string_field(node, "name").to_lowercase()))
            .split('-')
            .filter(|word| !word.is_empty())
            .take(3)
            .map(String::from)
            .collect();
        let mut base = words.join("-");
        if base.is_empty() || base.chars().next().is_some_and(|character| character.is_ascii_digit()) {
            base = format!("n-{base}").trim_end_matches('-').to_string();
        }
        let count = self.class_counts.entry(base.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            base
        } else {
            format!("{base}-{count}")
        }
    }

    fn variable<'v>(&mut self, node: &'v Value, key: &str) -> Option<&'v str> {
        let name = node.pointer(&format!("/vars/{key}")).and_then(Value::as_str);
        if let Some(name) = name {
            self.variables.insert(name.to_string());
        }
        name
    }

    fn paints_to_background(&mut self, paints: &[Value]) -> Vec<(String, String)> {
        // Первая заливка в Figma — нижняя, в CSS первый слой — верхний.
        let mut layers = Vec::new();
        let mut single_color = None;
        for paint in paints.iter().rev() {
            if let Some(hex) = paint.get("color").and_then(Value::as_str) {
                let variable = paint.get("var").and_then(Value::as_str);
                if let Some(name) = variable {
                    self.variables.insert(name.to_string());
                }
                let color = with_variable(hex.to_string(), variable);
                if paints.len() == 1 {
                    single_color = Some(color);
                } else {
                    layers.push(format!("linear-gradient({color}, {color})"));
                }
            } else if let Some(stops) = paint.get("stops").and_then(Value::as_array) {
                let stop_text: Vec<String> = stops
                    .iter()
                    .map(|stop| format!("{} {}%", string_field(stop, "color"), number_text(number_field(stop, "pos") * 100.0)))
                    .collect();
                let kind = string_field(paint, "type");
                let gradient = if kind == "GRADIENT_RADIAL" {
                    format!("radial-gradient({})", stop_text.join(", "))
                } else {
                    if kind != "GRADIENT_LINEAR" {
                        self.notes.insert(format!("{kind}: в CSS приближённо — сверьте с макетом"));
                    }
                    let angle = gradient_angle(paint.get("transform").unwrap_or(&Value::Null));
                    format!("linear-gradient({}deg, {})", number_text(angle), stop_text.join(", "))
                };
                layers.push(gradient);
            } else if paint.get("image").is_some() {
                let size = match string_field(paint, "scaleMode") {
                    "FIT" => "contain",
                    "TILE" => "auto",
                    _ => "cover",
                };
                layers.push(format!("var(--image) center / {size} no-repeat"));
            }
        }
        let mut declarations = Vec::new();
        if let Some(color) = single_color {
            declarations.push(("background-color".into(), color));
        } else if !layers.is_empty() {
            declarations.push(("background".into(), layers.join(", ")));
        }
        declarations
    }

    fn text_declarations(&mut self, text: &Value, declarations: &mut Vec<(String, String)>) {
        let family = string_field(text, "font");
        if !family.is_empty() {
            declarations.push(("font-family".into(), format!("\"{family}\"")));
            let weight = text.get("weight").and_then(Value::as_f64).unwrap_or(400.0) as i64;
            self.fonts.entry(family.to_string()).or_default().insert(weight);
            if string_field(text, "style").to_lowercase().contains("italic") {
                declarations.push(("font-style".into(), "italic".into()));
            }
        }
        let variables = text.get("vars").cloned().unwrap_or(Value::Null);
        let variable = |key: &str| variables.get(key).and_then(Value::as_str).map(String::from);
        for key in ["fontSize", "fontWeight", "lineHeight", "letterSpacing"] {
            if let Some(name) = variable(key) {
                self.variables.insert(name);
            }
        }
        if let Some(weight) = text.get("weight") {
            declarations.push(("font-weight".into(), with_variable(value_to_text(weight), variable("fontWeight").as_deref())));
        }
        if let Some(size) = text.get("size").and_then(Value::as_f64) {
            declarations.push(("font-size".into(), with_variable(pixels(size), variable("fontSize").as_deref())));
        }
        match text.get("lineHeight") {
            Some(Value::Number(height)) => declarations
                .push(("line-height".into(), with_variable(pixels(height.as_f64().unwrap_or(0.0)), variable("lineHeight").as_deref()))),
            Some(Value::String(percent)) => declarations.push(("line-height".into(), percent.clone())),
            _ => {}
        }
        match text.get("letterSpacing") {
            Some(Value::Number(spacing)) => declarations.push(("letter-spacing".into(), pixels(spacing.as_f64().unwrap_or(0.0)))),
            Some(Value::String(percent)) => {
                let value: f64 = percent.trim_end_matches('%').parse().unwrap_or(0.0);
                declarations.push(("letter-spacing".into(), format!("{}em", number_text(value / 100.0))));
            }
            _ => {}
        }
        if let Some(color) = text.get("color").and_then(color_of) {
            if let Some(name) = text.pointer("/color/var").and_then(Value::as_str) {
                self.variables.insert(name.to_string());
            }
            declarations.push(("color".into(), color));
        }
        match string_field(text, "case") {
            "UPPER" => declarations.push(("text-transform".into(), "uppercase".into())),
            "LOWER" => declarations.push(("text-transform".into(), "lowercase".into())),
            "TITLE" => declarations.push(("text-transform".into(), "capitalize".into())),
            _ => {}
        }
        match string_field(text, "decoration") {
            "UNDERLINE" => declarations.push(("text-decoration".into(), "underline".into())),
            "STRIKETHROUGH" => declarations.push(("text-decoration".into(), "line-through".into())),
            _ => {}
        }
    }

    fn node(&mut self, node: &Value, parent_layout: Option<&str>, depth: usize) -> String {
        let indent = "  ".repeat(depth);
        if node.get("truncated").is_some() {
            self.notes.insert("дерево обрезано по limit: сверстайте части отдельными вызовами".into());
            return String::new();
        }
        let class = self.class_for(node);
        let id = string_field(node, "id").to_string();
        let mut declarations: Vec<(String, String)> = Vec::new();
        let width = number_field(node, "w");
        let height = number_field(node, "h");
        let absolute = node.get("absolute") == Some(&Value::Bool(true)) || (parent_layout.is_none() && depth > 0);
        let layout = node.get("layout");
        let is_text = string_field(node, "type") == "TEXT";

        // Положение и размер.
        if absolute {
            declarations.push(("position".into(), "absolute".into()));
            declarations.push(("left".into(), pixels(number_field(node, "x"))));
            declarations.push(("top".into(), pixels(number_field(node, "y"))));
        } else if layout.is_some() || node.get("children").is_some() {
            declarations.push(("position".into(), "relative".into()));
        }
        let horizontal = string_field(node, "sizeH");
        let vertical = string_field(node, "sizeV");
        let auto_resize = node.pointer("/text/autoResize").and_then(Value::as_str).unwrap_or("NONE");
        let width_variable = self.variable(node, "width").map(String::from);
        let height_variable = self.variable(node, "height").map(String::from);
        let fixed_width = with_variable(pixels(width), width_variable.as_deref());
        let fixed_height = with_variable(pixels(height), height_variable.as_deref());
        let in_flex = parent_layout.is_some() && !absolute;
        match (in_flex, horizontal) {
            (true, "FILL") if parent_layout == Some("row") => {
                declarations.push(("flex".into(), "1 1 0".into()));
                declarations.push(("min-width".into(), "0".into()));
            }
            (true, "FILL") => declarations.push(("align-self".into(), "stretch".into())),
            (_, "HUG") => {}
            _ if is_text && auto_resize == "WIDTH_AND_HEIGHT" => {}
            _ => declarations.push(("width".into(), fixed_width)),
        }
        match (in_flex, vertical) {
            (true, "FILL") if parent_layout == Some("column") => {
                declarations.push(("flex".into(), "1 1 0".into()));
                declarations.push(("min-height".into(), "0".into()));
            }
            (true, "FILL") => declarations.push(("align-self".into(), "stretch".into())),
            (_, "HUG") => {}
            _ if is_text && auto_resize != "NONE" => {}
            _ => declarations.push(("height".into(), fixed_height)),
        }
        if in_flex && horizontal != "FILL" && vertical != "FILL" {
            declarations.push(("flex-shrink".into(), "0".into()));
        }
        for (key, property) in [("minWidth", "min-width"), ("maxWidth", "max-width"), ("minHeight", "min-height"), ("maxHeight", "max-height")] {
            if let Some(value) = node.get(key).and_then(Value::as_f64) {
                declarations.push((property.into(), pixels(value)));
            }
        }

        // Auto-layout → flexbox.
        let own_layout = layout.map(|layout| string_field(layout, "dir").to_string());
        if let Some(layout) = layout {
            declarations.push(("display".into(), "flex".into()));
            if own_layout.as_deref() == Some("column") {
                declarations.push(("flex-direction".into(), "column".into()));
            }
            if layout.get("wrap") == Some(&Value::Bool(true)) {
                declarations.push(("flex-wrap".into(), "wrap".into()));
                if let Some(row_gap) = layout.get("rowGap").and_then(Value::as_f64) {
                    declarations.push(("row-gap".into(), pixels(row_gap)));
                }
            }
            match layout.get("gap") {
                Some(Value::String(text)) if text == "auto" => {
                    declarations.push(("justify-content".into(), "space-between".into()));
                }
                Some(Value::Number(gap)) => {
                    let variable = self.variable(node, "itemSpacing").map(String::from);
                    let property = if layout.get("wrap") == Some(&Value::Bool(true)) { "column-gap" } else { "gap" };
                    declarations.push((property.into(), with_variable(pixels(gap.as_f64().unwrap_or(0.0)), variable.as_deref())));
                }
                _ => {}
            }
            if let Some(padding) = layout.get("padding").and_then(Value::as_array) {
                let sides = ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"];
                let values: Vec<String> = padding
                    .iter()
                    .zip(sides)
                    .map(|(value, side)| {
                        let variable = self.variable(node, side).map(String::from);
                        with_variable(pixels(value.as_f64().unwrap_or(0.0)), variable.as_deref())
                    })
                    .collect();
                let text = if values.iter().all(|value| value == &values[0]) {
                    values[0].clone()
                } else if values[0] == values[2] && values[1] == values[3] {
                    format!("{} {}", values[0], values[1])
                } else {
                    values.join(" ")
                };
                declarations.push(("padding".into(), text));
            }
            let flex_value = |value: &str| match value {
                "CENTER" => "center",
                "MAX" => "flex-end",
                "BASELINE" => "baseline",
                _ => "flex-start",
            };
            if let Some(justify) = layout.get("justify").and_then(Value::as_str) {
                declarations.push(("justify-content".into(), flex_value(justify).into()));
            }
            if let Some(align) = layout.get("align").and_then(Value::as_str) {
                declarations.push(("align-items".into(), flex_value(align).into()));
            } else {
                declarations.push(("align-items".into(), "flex-start".into()));
            }
        } else if is_text && auto_resize == "WIDTH_AND_HEIGHT" {
            declarations.push(("white-space".into(), "nowrap".into()));
        }

        // Оформление.
        if !is_text {
            if let Some(fills) = node.get("fills").and_then(Value::as_array) {
                declarations.extend(self.paints_to_background(fills));
            }
        }
        match node.get("radius") {
            Some(Value::Number(radius)) => {
                let variable = self.variable(node, "topLeftRadius").map(String::from);
                declarations.push(("border-radius".into(), with_variable(pixels(radius.as_f64().unwrap_or(0.0)), variable.as_deref())));
            }
            Some(Value::Array(corners)) => {
                let text: Vec<String> = corners.iter().map(|corner| pixels(corner.as_f64().unwrap_or(0.0))).collect();
                declarations.push(("border-radius".into(), text.join(" ")));
            }
            _ => {}
        }
        let mut shadows: Vec<String> = Vec::new();
        let mut text_shadows: Vec<String> = Vec::new();
        if let Some(strokes) = node.get("strokes").and_then(Value::as_array) {
            if let Some(color) = strokes.first().and_then(|stroke| stroke.get("color")).and_then(Value::as_str) {
                if let Some(name) = strokes[0].get("var").and_then(Value::as_str) {
                    self.variables.insert(name.to_string());
                }
                let color = with_variable(color.to_string(), strokes[0].get("var").and_then(Value::as_str));
                let align = string_field(node, "strokeAlign");
                let dashed = node.get("dash").is_some();
                match node.get("strokeWeight") {
                    Some(Value::Array(sides)) => {
                        // Разная толщина сторон: тени-полоски внутри.
                        let weight = |index: usize| sides.get(index).and_then(Value::as_f64).unwrap_or(0.0);
                        for (x, y, side) in [(0.0, 1.0, 0), (-1.0, 0.0, 1), (0.0, -1.0, 2), (1.0, 0.0, 3)] {
                            let size = weight(side);
                            if size > 0.0 {
                                shadows.push(format!("inset {} {} 0 0 {color}", pixels(x * size), pixels(y * size)));
                            }
                        }
                    }
                    Some(Value::Number(weight)) if node.get("strokesInLayout") == Some(&Value::Bool(true)) => {
                        // Обводка входит в размер: border занимает место так же, как в Figma.
                        let style = if dashed { "dashed" } else { "solid" };
                        declarations.push(("border".into(), format!("{} {style} {color}", pixels(weight.as_f64().unwrap_or(1.0)))));
                    }
                    Some(Value::Number(weight)) if !dashed => {
                        let weight = weight.as_f64().unwrap_or(1.0);
                        let spread = if align == "CENTER" { weight / 2.0 } else { weight };
                        let inset = if align == "OUTSIDE" { "" } else { "inset " };
                        shadows.push(format!("{inset}0 0 0 {} {color}", pixels(spread)));
                        if align == "CENTER" {
                            shadows.push(format!("0 0 0 {} {color}", pixels(weight / 2.0)));
                        }
                    }
                    Some(Value::Number(weight)) => {
                        let weight = weight.as_f64().unwrap_or(1.0);
                        let offset = match align {
                            "OUTSIDE" => 0.0,
                            "CENTER" => -weight / 2.0,
                            _ => -weight,
                        };
                        declarations.push(("outline".into(), format!("{} dashed {color}", pixels(weight))));
                        declarations.push(("outline-offset".into(), pixels(offset)));
                    }
                    _ => {}
                }
            }
            if strokes.len() > 1 || strokes.first().is_some_and(|stroke| stroke.get("color").is_none()) {
                self.notes.insert("обводка с градиентом или в несколько слоёв: в CSS — только первый цвет".into());
            }
        }
        if let Some(effects) = node.get("effects").and_then(Value::as_array) {
            for effect in effects {
                let kind = string_field(effect, "type");
                let x = pixels(number_field(effect, "x"));
                let y = pixels(number_field(effect, "y"));
                let blur = pixels(number_field(effect, "blur"));
                let spread = pixels(number_field(effect, "spread"));
                let color = string_field(effect, "color");
                match kind {
                    "DROP_SHADOW" if is_text => text_shadows.push(format!("{x} {y} {blur} {color}")),
                    "DROP_SHADOW" => shadows.push(format!("{x} {y} {blur} {spread} {color}")),
                    "INNER_SHADOW" => shadows.push(format!("inset {x} {y} {blur} {spread} {color}")),
                    "LAYER_BLUR" => declarations.push(("filter".into(), format!("blur({})", pixels(number_field(effect, "radius") / 2.0)))),
                    "BACKGROUND_BLUR" => {
                        declarations.push(("backdrop-filter".into(), format!("blur({})", pixels(number_field(effect, "radius") / 2.0))))
                    }
                    _ => {}
                }
            }
        }
        if !shadows.is_empty() {
            // Тени эффектов рисуются над обводкой: в CSS первая тень — верхняя.
            shadows.reverse();
            declarations.push(("box-shadow".into(), shadows.join(", ")));
        }
        if !text_shadows.is_empty() {
            declarations.push(("text-shadow".into(), text_shadows.join(", ")));
        }
        if let Some(opacity) = node.get("opacity").and_then(Value::as_f64) {
            declarations.push(("opacity".into(), number_text(opacity)));
        }
        if node.get("clip") == Some(&Value::Bool(true)) {
            declarations.push(("overflow".into(), "hidden".into()));
        }
        if let Some(rotation) = node.get("rotation").and_then(Value::as_f64) {
            declarations.push(("transform".into(), format!("rotate({}deg)", number_text(-rotation))));
            declarations.push(("transform-origin".into(), "top left".into()));
            self.notes.insert("повёрнутые слои: положение в CSS может отличаться — сверьте".into());
        }
        if node.get("blend").is_some() {
            self.notes.insert("режим наложения слоя: перенесите mix-blend-mode вручную".into());
        }

        // Текст.
        let mut inner = String::new();
        if let Some(text) = node.get("text") {
            if let Some(runs) = text.get("runs").and_then(Value::as_array) {
                let characters: Vec<char> = string_field(text, "chars").chars().collect();
                if let Some(first) = runs.first() {
                    self.text_declarations(first, &mut declarations);
                }
                for run in runs {
                    let start = number_field(run, "start") as usize;
                    let end = (number_field(run, "end") as usize).min(characters.len());
                    let piece: String = characters.get(start..end).map(|slice| slice.iter().collect()).unwrap_or_default();
                    let mut run_declarations = Vec::new();
                    self.text_declarations(run, &mut run_declarations);
                    let style: Vec<String> = run_declarations.iter().map(|(property, value)| format!("{property}: {value}")).collect();
                    inner.push_str(&format!("<span style=\"{}\">{}</span>", escape_html(&style.join("; ")), escape_html(&piece).replace('\n', "<br>")));
                }
            } else {
                self.text_declarations(text, &mut declarations);
                inner = escape_html(string_field(text, "chars")).replace('\n', "<br>");
            }
            match string_field(text, "align") {
                "CENTER" => declarations.push(("text-align".into(), "center".into())),
                "RIGHT" => declarations.push(("text-align".into(), "right".into())),
                "JUSTIFIED" => declarations.push(("text-align".into(), "justify".into())),
                _ => {}
            }
            match string_field(text, "alignV") {
                "CENTER" | "BOTTOM" => {
                    declarations.push(("display".into(), "flex".into()));
                    declarations.push(("flex-direction".into(), "column".into()));
                    let value = if string_field(text, "alignV") == "CENTER" { "center" } else { "flex-end" };
                    declarations.push(("justify-content".into(), value.into()));
                    inner = format!("<span>{inner}</span>");
                }
                _ => {}
            }
            match text.get("truncate") {
                Some(Value::Number(lines)) if lines.as_u64().unwrap_or(1) > 1 => {
                    declarations.push(("display".into(), "-webkit-box".into()));
                    declarations.push(("-webkit-line-clamp".into(), value_to_text(&Value::Number(lines.clone()))));
                    declarations.push(("-webkit-box-orient".into(), "vertical".into()));
                    declarations.push(("overflow".into(), "hidden".into()));
                }
                Some(_) => {
                    declarations.push(("white-space".into(), "nowrap".into()));
                    declarations.push(("overflow".into(), "hidden".into()));
                    declarations.push(("text-overflow".into(), "ellipsis".into()));
                }
                None => {}
            }
        }

        // Атрибуты элемента.
        let mut attributes = format!("class=\"{class}\" data-figma-id=\"{id}\"");
        if let Some(component) = node.get("component").and_then(Value::as_str) {
            attributes.push_str(&format!(" data-component=\"{}\"", escape_html(component)));
            let properties = node.get("props").and_then(Value::as_object).map(|properties| {
                properties.iter().map(|(key, value)| format!("{key}={}", value_to_text(value))).collect::<Vec<_>>().join(", ")
            });
            if let Some(properties) = &properties {
                if !properties.is_empty() {
                    attributes.push_str(&format!(" data-props=\"{}\"", escape_html(properties)));
                }
            }
            self.components.entry(component.to_string()).or_default().push(id.clone());
        }
        if let Some(style) = node.pointer("/text/textStyle").and_then(Value::as_str) {
            attributes.push_str(&format!(" data-text-style=\"{}\"", escape_html(style)));
        }

        let asset = string_field(node, "asset");
        let asset_file = self.assets.get(&id).cloned();
        if asset == "image" {
            match &asset_file {
                Some(file) => declarations = declarations
                    .into_iter()
                    .map(|(property, value)| {
                        let value = value.replace("var(--image)", &format!("url(\"{}{file}\")", self.asset_prefix));
                        (property, value)
                    })
                    .collect(),
                None => {
                    self.notes.insert("картинки: передайте dir, чтобы выгрузить их и сослаться на файлы".into());
                }
            }
        }

        let css_body: Vec<String> = declarations.iter().map(|(property, value)| format!("  {property}: {value};")).collect();
        self.css.push(format!(".{class} {{\n{}\n}}", css_body.join("\n")));

        let name_comment = escape_html(string_field(node, "name")).replace("--", "—");
        if asset == "svg" {
            let source = match &asset_file {
                Some(file) => format!("{}{file}", self.asset_prefix),
                None => {
                    self.notes.insert("иконки: передайте dir, чтобы выгрузить их и сослаться на файлы".into());
                    String::new()
                }
            };
            return format!("{indent}<img {attributes} src=\"{source}\" alt=\"\"><!-- {name_comment} -->\n");
        }
        let tag = if is_text { "p" } else { "div" };
        let children = node.get("children").and_then(Value::as_array);
        match children {
            Some(children) if !children.is_empty() => {
                let child_layout = own_layout.as_deref();
                let mut html = format!("{indent}<{tag} {attributes}><!-- {name_comment} -->\n");
                for child in children {
                    html.push_str(&self.node(child, child_layout, depth + 1));
                }
                html.push_str(&format!("{indent}</{tag}>\n"));
                html
            }
            _ => format!("{indent}<{tag} {attributes}>{inner}</{tag}>\n"),
        }
    }
}

/// Шрифты Google Fonts для просмотра; в проекте подключайте шрифты так, как там принято.
fn font_link(fonts: &BTreeMap<String, BTreeSet<i64>>) -> String {
    if fonts.is_empty() {
        return String::new();
    }
    let families: Vec<String> = fonts
        .iter()
        .map(|(family, weights)| {
            let weights: Vec<String> = weights.iter().map(|weight| weight.to_string()).collect();
            format!("family={}:wght@{}", family.replace(' ', "+"), weights.join(";"))
        })
        .collect();
    format!("<link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?{}&display=block\">\n", families.join("&"))
}

pub struct Generated {
    pub html: String,
    pub css: String,
    pub fonts: BTreeMap<String, BTreeSet<i64>>,
    pub components: BTreeMap<String, Vec<String>>,
    pub notes: Vec<String>,
    pub variables: Vec<String>,
}

pub fn generate(spec: &Value, assets: &HashMap<String, String>, asset_prefix: &str) -> Generated {
    let mut generator = Generator {
        css: vec!["*, *::before, *::after { box-sizing: border-box; }\np { margin: 0; }".into()],
        class_counts: HashMap::new(),
        assets,
        asset_prefix: asset_prefix.to_string(),
        fonts: BTreeMap::new(),
        components: BTreeMap::new(),
        notes: BTreeSet::new(),
        variables: BTreeSet::new(),
    };
    let html = generator.node(spec, None, 0);
    if spec.get("layout").is_none() && spec.get("children").is_some() {
        generator.notes.insert("у корня нет auto-layout: дети расставлены абсолютно — такой код плохо тянется по ширине".into());
    }
    Generated {
        html,
        css: generator.css.join("\n\n") + "\n",
        fonts: generator.fonts,
        components: generator.components,
        notes: generator.notes.into_iter().collect(),
        variables: generator.variables.into_iter().map(|name| format!("{name} → {}", css_variable(&name))).collect(),
    }
}

pub fn preview_page(generated: &Generated) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n{}<style>\nbody {{ margin: 0; }}\n{}</style>\n</head>\n<body>\n{}</body>\n</html>\n",
        font_link(&generated.fonts),
        generated.css,
        generated.html
    )
}

/// figma_code {target, dir?}: эталонные HTML и CSS узла. С dir — ассеты в dir/assets и dir/index.html для сверки.
pub fn code(arguments: &Value, call: PluginCall) -> Result<Vec<Block>, String> {
    let target = string_field(arguments, "target");
    if target.is_empty() {
        return Err("нужен target — узел, который верстаем (id:12:34)".into());
    }
    let spec = call("spec", json!({"target": target, "limit": arguments.get("limit").cloned().unwrap_or(json!(1500))}))?;
    let mut asset_files: HashMap<String, String> = HashMap::new();
    let directory = arguments.get("dir").and_then(Value::as_str).map(tools::absolute_path);
    if let Some(directory) = &directory {
        let saved = tools::assets(&json!({"target": target, "dir": directory.join("assets").display().to_string()}), call)?;
        for file in saved.get("files").and_then(Value::as_array).into_iter().flatten() {
            asset_files.insert(string_field(file, "id").to_string(), string_field(file, "file").to_string());
        }
    }
    let generated = generate(&spec, &asset_files, "assets/");
    let mut info = Map::new();
    if let Some(directory) = &directory {
        let page = directory.join("index.html");
        std::fs::write(&page, preview_page(&generated)).map_err(|e| format!("{}: {e}", page.display()))?;
        info.insert("preview".into(), json!(page.display().to_string()));
        info.insert("compare".into(), json!(format!("figma_compare {{target: \"{target}\", url: \"file://{}\"}}", page.display())));
    }
    info.insert(
        "fonts".into(),
        json!(generated.fonts.iter().map(|(family, weights)| json!({"family": family, "weights": weights})).collect::<Vec<_>>()),
    );
    if !generated.components.is_empty() {
        info.insert(
            "components".into(),
            json!(generated.components.iter().map(|(name, ids)| json!({"component": name, "instances": ids.len()})).collect::<Vec<_>>()),
        );
    }
    if !generated.variables.is_empty() {
        info.insert("tokens".into(), json!(generated.variables));
    }
    if !generated.notes.is_empty() {
        info.insert("notes".into(), json!(generated.notes));
    }
    info.insert(
        "how".into(),
        json!("Эталон 1 к 1, не код проекта. Перенеси в стек пользователя: те же значения, var(--токен) — на токены проекта (figma_tokens), data-component — на компоненты проекта, data-figma-id оставь на элементах для сверки. Шрифты подключи в проекте."),
    );
    Ok(vec![
        Block::Text(pretty(&Value::Object(info))),
        Block::Text(format!("```html\n{}```", generated.html)),
        Block::Text(format!("```css\n{}```", generated.css)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generated(spec: Value) -> Generated {
        generate(&spec, &HashMap::new(), "assets/")
    }

    #[test]
    fn auto_layout_becomes_flexbox() {
        let result = generated(json!({
            "id": "1:1", "name": "Card", "type": "FRAME", "w": 390, "h": 200, "sizeH": "FIXED", "sizeV": "HUG",
            "layout": {"dir": "column", "gap": 12, "padding": [16, 24, 16, 24], "align": "CENTER"},
            "fills": [{"color": "#ffffff", "var": "Theme::bg"}], "radius": 12,
            "children": [
                {"id": "1:2", "name": "Title", "type": "TEXT", "w": 342, "h": 24, "sizeH": "FILL", "sizeV": "HUG",
                 "text": {"chars": "Привет <мир>", "font": "Inter", "style": "Semi Bold", "weight": 600, "size": 20, "lineHeight": 24,
                          "letterSpacing": "-2%", "color": {"value": "#111111", "var": "Theme::text"}, "align": "LEFT", "autoResize": "HEIGHT"}},
                {"id": "1:3", "name": "Row", "type": "FRAME", "w": 100, "h": 40, "sizeH": "HUG", "sizeV": "FIXED",
                 "layout": {"dir": "row", "gap": "auto"}}
            ]
        }));
        assert!(result.html.contains("<div class=\"card\" data-figma-id=\"1:1\">"));
        assert!(result.html.contains("Привет &lt;мир&gt;"));
        assert!(result.css.contains("  display: flex;\n  flex-direction: column;"));
        assert!(result.css.contains("  gap: 12px;"));
        assert!(result.css.contains("  padding: 16px 24px;"));
        assert!(result.css.contains("  align-items: center;"));
        assert!(result.css.contains("  width: 390px;"));
        assert!(!result.css.contains("height: 200px"));
        assert!(result.css.contains("  background-color: var(--theme-bg, #ffffff);"));
        assert!(result.css.contains("  border-radius: 12px;"));
        assert!(result.css.contains("  align-self: stretch;"));
        assert!(result.css.contains("  font-family: \"Inter\";"));
        assert!(result.css.contains("  font-weight: 600;"));
        assert!(result.css.contains("  line-height: 24px;"));
        assert!(result.css.contains("  letter-spacing: -0.02em;"));
        assert!(result.css.contains("  color: var(--theme-text, #111111);"));
        assert!(result.css.contains("  justify-content: space-between;"));
        assert_eq!(result.fonts["Inter"].iter().copied().collect::<Vec<_>>(), [600]);
        assert!(result.variables.iter().any(|variable| variable.starts_with("Theme::bg")));
    }

    #[test]
    fn frame_without_layout_places_children_absolutely() {
        let result = generated(json!({
            "id": "1:1", "name": "Free", "type": "FRAME", "w": 100, "h": 100,
            "children": [{"id": "1:2", "name": "Dot", "type": "ELLIPSE", "x": 10, "y": 20, "w": 8, "h": 8}]
        }));
        assert!(result.css.contains(".dot {\n  position: absolute;\n  left: 10px;\n  top: 20px;"));
        assert!(result.notes.iter().any(|note| note.contains("auto-layout")));
    }

    #[test]
    fn fill_in_row_grows_and_strokes_become_shadows() {
        let result = generated(json!({
            "id": "1:1", "name": "Bar", "type": "FRAME", "w": 300, "h": 40, "layout": {"dir": "row"},
            "strokes": [{"color": "#e0e0e0"}], "strokeWeight": 1, "strokeAlign": "INSIDE",
            "effects": [{"type": "DROP_SHADOW", "x": 0, "y": 4, "blur": 12, "color": "#00000014"}],
            "children": [{"id": "1:2", "name": "Input", "type": "FRAME", "w": 200, "h": 40, "sizeH": "FILL", "sizeV": "FIXED"}]
        }));
        assert!(result.css.contains("  flex: 1 1 0;\n  min-width: 0;"));
        assert!(result.css.contains("  box-shadow: 0 4px 12px 0 #00000014, inset 0 0 0 1px #e0e0e0;"));
    }

    #[test]
    fn instances_keep_component_and_icons_point_to_assets() {
        let assets: HashMap<String, String> = [("1:3".to_string(), "heart.svg".to_string())].into_iter().collect();
        let result = generate(
            &json!({
                "id": "1:1", "name": "Like", "type": "INSTANCE", "component": "Button / Kind=Primary", "props": {"Label": "Ok"},
                "w": 40, "h": 40, "layout": {"dir": "row"},
                "children": [{"id": "1:3", "name": "Icon", "type": "FRAME", "asset": "svg", "w": 24, "h": 24, "sizeH": "FIXED", "sizeV": "FIXED"}]
            }),
            &assets,
            "assets/",
        );
        assert!(result.html.contains("data-component=\"Button / Kind=Primary\" data-props=\"Label=Ok\""));
        assert!(result.html.contains("<img class=\"icon\" data-figma-id=\"1:3\" src=\"assets/heart.svg\""));
        assert_eq!(result.components["Button / Kind=Primary"], ["1:1"]);
    }

    #[test]
    fn stroke_in_layout_is_a_border_and_classes_are_short_latin() {
        let result = generated(json!({
            "id": "1:1", "name": "Смотреть демо прямо сейчас", "type": "FRAME", "w": 192, "h": 55, "layout": {"dir": "row"},
            "strokes": [{"color": "#d1d5db"}], "strokeWeight": 1, "strokeAlign": "INSIDE", "strokesInLayout": true
        }));
        assert!(result.css.contains(".smotret-demo-pryamo {"), "{}", result.css);
        assert!(result.css.contains("  border: 1px solid #d1d5db;"));
        assert!(!result.css.contains("box-shadow"));
    }

    #[test]
    fn vertical_gradient_is_180_degrees() {
        // Figma: сверху вниз — transform [[0,1,0],[-1,0,1]].
        let angle = gradient_angle(&json!([[0, 1, 0], [-1, 0, 1]]));
        assert!((angle - 180.0).abs() < 0.01, "{angle}");
        let angle = gradient_angle(&json!([[1, 0, 0], [0, 1, 0]]));
        assert!((angle - 90.0).abs() < 0.01, "{angle}");
    }
}
