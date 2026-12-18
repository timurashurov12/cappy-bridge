//! figma_build — экран одним деревом в короткой записи, похожей на CSS.
//!
//! Агент описывает экран вложенным JSON, мост переводит его в дерево операции `create`
//! плагина (Plugin API) и выполняет одним заданием: при ошибке всё созданное удаляется.
//! Новый экран встаёт на странице справа от остального, в ответе — его картинка.
//!
//! Узел:
//!   type        frame | text | rect | ellipse | line | svg | instance
//!               (по умолчанию: text, если есть "text"; иначе frame)
//!   name, x, y, visible, opacity, absolute (вне auto layout родителя)
//!   width, height   число | "fill" | "hug"
//!   layout      row | column        gap, padding (n | [в, г] | [в, п, н, л]), wrap
//!   align       start | center | end | between       — по главной оси
//!   crossAlign  start | center | end | baseline      — по поперечной
//!   fill, stroke     "#rrggbb[aa]" | "Набор::переменная" | ["#…", …]
//!   strokeWidth, radius (n | [лв, пв, пн, лн]), clip, shadow {x, y, blur, spread, color}
//!   text, font, weight (число или стиль: "Bold"), size, lineHeight (n | "150%" | "auto"),
//!   letterSpacing (n | "2%"), color, textAlign (left | center | right | justify)
//!   svg (разметка)
//!   component   имя компонента или id; variant {Свойство: значение}, properties {Текст: "…", Флаг: true},
//!               text — первый текст внутри, texts {Имя слоя: "…"} — тексты по именам слоёв
//!   style       текстовый стиль по имени (у текста); fillStyle, effectStyle — у рамок
//!   props       любые свойства Plugin API как есть — для всего, чего нет выше
//!   children    дети
//! Числа gap, padding, radius, size, opacity можно привязать к переменной: "Набор::имя".

use serde_json::{json, Map, Value};

use crate::design_system::{self, DesignSystem};
use crate::tools::{Block, PluginCall};
use crate::util::{array_field, number_field, pretty, string_field};

const SCREEN_GAP: f64 = 100.0;

/// Переменная — строка вида «Набор::имя» или просто имя без «#».
fn is_variable(text: &str) -> bool {
    !text.starts_with('#')
}

fn paint(value: &Value) -> Result<Value, String> {
    let text = value.as_str().ok_or_else(|| format!("цвет — строка «#rrggbb» или «Набор::имя», а не {value}"))?;
    if is_variable(text) {
        Ok(json!({"$paint": {"color": "#000000", "var": text}}))
    } else {
        Ok(json!({"$paint": {"color": text}}))
    }
}

fn paints(value: &Value) -> Result<Value, String> {
    match value {
        Value::Array(list) => list.iter().map(paint).collect::<Result<Vec<_>, _>>().map(Value::Array),
        Value::Null => Ok(json!([])),
        single => Ok(json!([paint(single)?])),
    }
}

/// [top, right, bottom, left] из числа, пары или четвёрки.
fn four_sides(value: &Value) -> Result<[Value; 4], String> {
    match value {
        Value::Array(list) if list.len() == 2 => Ok([list[0].clone(), list[1].clone(), list[0].clone(), list[1].clone()]),
        Value::Array(list) if list.len() == 4 => Ok([list[0].clone(), list[1].clone(), list[2].clone(), list[3].clone()]),
        Value::Array(_) => Err("padding и radius — число, [2] или [4] значения".into()),
        single => Ok([single.clone(), single.clone(), single.clone(), single.clone()]),
    }
}

fn font_style(weight: &Value) -> String {
    match weight {
        Value::Number(number) => match number.as_f64().unwrap_or(400.0) as i64 {
            100 => "Thin",
            200 => "Extra Light",
            300 => "Light",
            500 => "Medium",
            600 => "Semi Bold",
            700 => "Bold",
            800 => "Extra Bold",
            900 => "Black",
            _ => "Regular",
        }
        .to_string(),
        Value::String(style) => style.clone(),
        _ => "Regular".into(),
    }
}

fn line_height(value: &Value) -> Value {
    match value {
        Value::String(text) if text == "auto" => json!({"unit": "AUTO"}),
        Value::String(text) if text.ends_with('%') => {
            json!({"unit": "PERCENT", "value": text.trim_end_matches('%').trim().parse::<f64>().unwrap_or(100.0)})
        }
        other => json!({"unit": "PIXELS", "value": other.as_f64().unwrap_or(0.0)}),
    }
}

fn letter_spacing(value: &Value) -> Value {
    match value {
        Value::String(text) if text.ends_with('%') => {
            json!({"unit": "PERCENT", "value": text.trim_end_matches('%').trim().parse::<f64>().unwrap_or(0.0)})
        }
        other => json!({"unit": "PIXELS", "value": other.as_f64().unwrap_or(0.0)}),
    }
}

/// Перевод дерева. Привязки чисел к переменным копятся в `bindings` и выполняются
/// отдельными шагами после создания: (имя ссылки на узел, поле, переменная).
struct Translator<'a> {
    bindings: Vec<(String, String, String)>,
    /// Шаги после создания: свойства экземпляров компонентов.
    extra_steps: Vec<Value>,
    /// Тексты внутри экземпляров: (ссылка на экземпляр, имя слоя или None — первый текст, текст).
    instance_texts: Vec<(String, Option<String>, String)>,
    node_count: usize,
    design_system: Option<&'a DesignSystem>,
}

impl<'a> Translator<'a> {
    /// Дизайн-система живёт дольше переводчика — ссылка на неё не держит сам переводчик.
    fn design_system(&self) -> Result<&'a DesignSystem, String> {
        self.design_system.ok_or_else(|| "дизайн-система не загружена".to_string())
    }

    /// Число или привязка к переменной. Для привязки узлу нужна ссылка — её имя в `reference`.
    fn number_or_binding(&mut self, value: &Value, field: &str, reference: &str, props: &mut Map<String, Value>) {
        match value.as_str() {
            Some(variable) => self.bindings.push((reference.to_string(), field.to_string(), variable.to_string())),
            None => {
                props.insert(field.to_string(), value.clone());
            }
        }
    }

    fn translate(&mut self, node: &Value, parent_has_layout: bool) -> Result<Value, String> {
        let object = node.as_object().ok_or("узел — объект JSON")?;
        self.node_count += 1;
        let reference = format!("node{}", self.node_count);
        let node_type = match object.get("type").and_then(Value::as_str) {
            Some(kind) => kind.to_lowercase(),
            None if object.contains_key("component") => "instance".into(),
            None if object.contains_key("text") => "text".into(),
            None => "frame".into(),
        };
        let plugin_type = match node_type.as_str() {
            "frame" => "FRAME",
            "text" => "TEXT",
            "rect" | "rectangle" => "RECTANGLE",
            "ellipse" => "ELLIPSE",
            "line" => "LINE",
            "svg" => "SVG",
            "instance" => "INSTANCE",
            other => return Err(format!("неизвестный type «{other}»: frame, text, rect, ellipse, line, svg, instance")),
        };
        let is_text = plugin_type == "TEXT";
        let mut spec = Map::new();
        let mut props = Map::new();
        let mut after_parent = Map::new(); // то, чему нужен родитель (fill / absolute)
        spec.insert("type".into(), json!(plugin_type));
        spec.insert("as".into(), json!(reference));
        match object.get("name") {
            Some(name) => {
                spec.insert("name".into(), name.clone());
            }
            // Безымянную рамку называем по первому тексту внутри: «Войти», а не «Frame».
            None => {
                if let Some(text) = first_text(node) {
                    let short: String = text.chars().take(40).collect();
                    spec.insert("name".into(), json!(short));
                }
            }
        }
        if plugin_type == "SVG" {
            spec.insert("svg".into(), object.get("svg").cloned().ok_or("у svg нужна разметка в «svg»")?);
        }
        if plugin_type == "INSTANCE" {
            let name = object.get("component").and_then(Value::as_str).ok_or("у instance нужен component — имя или id")?;
            let no_values = Map::new();
            let variant = object.get("variant").and_then(Value::as_object).unwrap_or(&no_values);
            let component = self.design_system()?.component(name)?;
            let component_id = component.variant_id(variant)?;
            spec.insert("component".into(), json!({"$node": component_id}));
            if let Some(text) = object.get("text") {
                self.instance_texts.push((reference.clone(), None, crate::util::value_to_text(text)));
            }
            if let Some(Value::Object(texts)) = object.get("texts") {
                for (layer, text) in texts {
                    self.instance_texts.push((reference.clone(), Some(layer.clone()), crate::util::value_to_text(text)));
                }
            }
            if let Some(Value::Object(wanted)) = object.get("properties") {
                let values = component.property_values(wanted)?;
                self.extra_steps.push(json!({
                    "do": "call", "target": format!("${reference}"), "method": "setProperties",
                    "args": [values], "quiet": true,
                }));
            }
        }

        // Текст: шрифт — первым, плагин загрузит его сам.
        if is_text {
            match object.get("style").and_then(Value::as_str) {
                // Текстовый стиль: шрифт стиля загружаем заранее, иначе Figma откажет.
                Some(style_name) => {
                    let style = self.design_system()?.text_style(style_name)?;
                    if let Some((family, weight)) = &style.font {
                        props.insert("fontName".into(), json!({"$font": [family, weight]}));
                    }
                    props.insert("textStyleId".into(), json!(style.id));
                }
                None => {
                    let family = object.get("font").and_then(Value::as_str).unwrap_or("Inter");
                    let style = font_style(object.get("weight").unwrap_or(&Value::Null));
                    props.insert("fontName".into(), json!({"$font": [family, style]}));
                }
            }
            if let Some(text) = object.get("text") {
                props.insert("characters".into(), json!(crate::util::value_to_text(text)));
            }
            if let Some(size) = object.get("size") {
                self.number_or_binding(size, "fontSize", &reference, &mut props);
            }
            if let Some(value) = object.get("lineHeight") {
                props.insert("lineHeight".into(), line_height(value));
            }
            if let Some(value) = object.get("letterSpacing") {
                props.insert("letterSpacing".into(), letter_spacing(value));
            }
            if let Some(align) = object.get("textAlign").and_then(Value::as_str) {
                let horizontal = match align {
                    "center" => "CENTER",
                    "right" => "RIGHT",
                    "justify" => "JUSTIFIED",
                    _ => "LEFT",
                };
                props.insert("textAlignHorizontal".into(), json!(horizontal));
            }
            if let Some(color) = object.get("color") {
                props.insert("fills".into(), paints(color)?);
            }
        }

        // Auto layout.
        let layout = object.get("layout").and_then(Value::as_str);
        let has_layout = matches!(layout, Some("row" | "column"));
        if let Some(layout) = layout {
            let mode = match layout {
                "row" => "HORIZONTAL",
                "column" => "VERTICAL",
                "none" => "NONE",
                other => return Err(format!("layout «{other}»: row, column или none")),
            };
            props.insert("layoutMode".into(), json!(mode));
        }
        if has_layout {
            if let Some(gap) = object.get("gap") {
                if gap.as_str() == Some("auto") {
                    props.insert("primaryAxisAlignItems".into(), json!("SPACE_BETWEEN"));
                } else {
                    self.number_or_binding(gap, "itemSpacing", &reference, &mut props);
                }
            }
            if let Some(padding) = object.get("padding") {
                let sides = four_sides(padding)?;
                for (field, value) in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"].iter().zip(sides.iter()) {
                    self.number_or_binding(value, field, &reference, &mut props);
                }
            }
            if let Some(align) = object.get("align").and_then(Value::as_str) {
                let main = match align {
                    "center" => "CENTER",
                    "end" => "MAX",
                    "between" => "SPACE_BETWEEN",
                    _ => "MIN",
                };
                props.insert("primaryAxisAlignItems".into(), json!(main));
            }
            if let Some(align) = object.get("crossAlign").and_then(Value::as_str) {
                let cross = match align {
                    "center" => "CENTER",
                    "end" => "MAX",
                    "baseline" => "BASELINE",
                    _ => "MIN",
                };
                props.insert("counterAxisAlignItems".into(), json!(cross));
            }
            if object.get("wrap").and_then(Value::as_bool) == Some(true) {
                props.insert("layoutWrap".into(), json!("WRAP"));
            }
        }

        // Размеры: число — фиксированный, hug — по содержимому, fill — растянуть в родителе.
        let width = object.get("width");
        let height = object.get("height");
        let fixed_width = width.and_then(Value::as_f64);
        let fixed_height = height.and_then(Value::as_f64);
        if fixed_width.is_some() || fixed_height.is_some() {
            let default_side = if plugin_type == "LINE" { 0.0 } else { 100.0 };
            spec.insert(
                "resize".into(),
                json!([fixed_width.unwrap_or(default_side), fixed_height.unwrap_or(default_side)]),
            );
        }
        if is_text {
            // Текст без ширины растёт сам; с шириной — переносится по строкам.
            let auto_resize = if fixed_width.is_some() && fixed_height.is_none() {
                "HEIGHT"
            } else if fixed_width.is_some() {
                "NONE"
            } else {
                "WIDTH_AND_HEIGHT"
            };
            props.insert("textAutoResize".into(), json!(auto_resize));
        }
        let can_hug = has_layout || is_text;
        for (value, field) in [(width, "layoutSizingHorizontal"), (height, "layoutSizingVertical")] {
            let sizing = match value {
                Some(Value::Number(_)) => Some("FIXED"),
                Some(Value::String(text)) if text == "fill" => {
                    if !parent_has_layout {
                        return Err(format!("«fill» работает только внутри родителя с layout (узел {})", node_name(object)));
                    }
                    Some("FILL")
                }
                Some(Value::String(text)) if text == "hug" => {
                    if !can_hug {
                        return Err(format!("«hug» — только у узлов с layout и у текста (узел {})", node_name(object)));
                    }
                    Some("HUG")
                }
                Some(other) => return Err(format!("{field}: число, «fill» или «hug», а не {other}")),
                None if has_layout => Some("HUG"),
                None => None,
            };
            if let Some(sizing) = sizing {
                // FIXED нужен только там, где есть auto layout — иначе размер и так фиксирован.
                let needs_sizing = match sizing {
                    "FIXED" => has_layout || parent_has_layout,
                    "HUG" => !is_text, // у текста размер уже задан textAutoResize
                    _ => true,
                };
                if needs_sizing {
                    after_parent.insert(field.into(), json!(sizing));
                }
            }
        }

        // Внешний вид.
        if !is_text {
            match object.get("fill") {
                Some(fill) => {
                    props.insert("fills".into(), paints(fill)?);
                }
                // Новый frame в Figma белый — для вёрстки прозрачный удобнее.
                None if plugin_type == "FRAME" => {
                    props.insert("fills".into(), json!([]));
                }
                None => {}
            }
        }
        if let Some(stroke) = object.get("stroke") {
            props.insert("strokes".into(), paints(stroke)?);
            props.insert("strokeAlign".into(), json!(if plugin_type == "LINE" { "CENTER" } else { "INSIDE" }));
            props.insert("strokeWeight".into(), object.get("strokeWidth").cloned().unwrap_or(json!(1)));
        }
        if let Some(radius) = object.get("radius") {
            if radius.is_array() {
                let corners = four_sides(radius)?;
                for (field, value) in ["topLeftRadius", "topRightRadius", "bottomRightRadius", "bottomLeftRadius"].iter().zip(corners.iter()) {
                    self.number_or_binding(value, field, &reference, &mut props);
                }
            } else if radius.is_string() {
                for field in ["topLeftRadius", "topRightRadius", "bottomRightRadius", "bottomLeftRadius"] {
                    self.number_or_binding(radius, field, &reference, &mut props);
                }
            } else {
                props.insert("cornerRadius".into(), radius.clone());
            }
        }
        if let Some(opacity) = object.get("opacity") {
            self.number_or_binding(opacity, "opacity", &reference, &mut props);
        }
        if let Some(style_name) = object.get("fillStyle").and_then(Value::as_str) {
            let style = self.design_system()?.paint_style(style_name)?;
            props.insert("fillStyleId".into(), json!(style.id));
        }
        if let Some(style_name) = object.get("effectStyle").and_then(Value::as_str) {
            let style = self.design_system()?.effect_style(style_name)?;
            props.insert("effectStyleId".into(), json!(style.id));
        }
        if let Some(clip) = object.get("clip") {
            props.insert("clipsContent".into(), clip.clone());
        }
        if let Some(visible) = object.get("visible") {
            props.insert("visible".into(), visible.clone());
        }
        if let Some(shadow) = object.get("shadow") {
            let list = shadow.as_array().cloned().unwrap_or_else(|| vec![shadow.clone()]);
            let effects: Vec<Value> = list
                .iter()
                .map(|shadow| {
                    let color = shadow.get("color").and_then(Value::as_str).unwrap_or("#00000040");
                    json!({
                        "type": if shadow.get("inset").and_then(Value::as_bool) == Some(true) { "INNER_SHADOW" } else { "DROP_SHADOW" },
                        "color": {"$rgba": color},
                        "offset": {"x": number_field(shadow, "x"), "y": number_field(shadow, "y")},
                        "radius": number_field(shadow, "blur"),
                        "spread": number_field(shadow, "spread"),
                        "visible": true,
                        "blendMode": "NORMAL",
                    })
                })
                .collect();
            props.insert("effects".into(), Value::Array(effects));
        }
        // В рамке без auto-layout дети и так стоят по x, y: ABSOLUTE там Figma не принимает.
        if object.get("absolute").and_then(Value::as_bool) == Some(true) && parent_has_layout {
            after_parent.insert("layoutPositioning".into(), json!("ABSOLUTE"));
        }
        for field in ["x", "y"] {
            if let Some(position) = object.get(field) {
                after_parent.insert(field.into(), position.clone());
            }
        }
        if let Some(Value::Object(raw)) = object.get("props") {
            for (key, value) in raw {
                props.insert(key.clone(), value.clone());
            }
        }

        let children: Vec<Value> = array_field(node, "children")
            .iter()
            .map(|child| self.translate(child, has_layout))
            .collect::<Result<_, _>>()?;
        if !children.is_empty() {
            if plugin_type != "FRAME" {
                return Err(format!("дети бывают только у frame (узел {})", node_name(object)));
            }
            spec.insert("children".into(), Value::Array(children));
        }
        spec.insert("props".into(), Value::Object(props));
        if !after_parent.is_empty() {
            spec.insert("after".into(), Value::Object(after_parent));
        }
        Ok(Value::Object(spec))
    }
}

fn regex_escape(text: &str) -> String {
    text.chars()
        .map(|character| if "\\^$.|?*+()[]{}".contains(character) { format!("\\{character}") } else { character.to_string() })
        .collect()
}

fn uses_design_system(node: &Value) -> bool {
    ["component", "style", "fillStyle", "effectStyle"].iter().any(|key| node.get(key).is_some())
        || array_field(node, "children").iter().any(uses_design_system)
}

fn first_text(node: &Value) -> Option<String> {
    array_field(node, "children").iter().find_map(|child| match child.get("text") {
        Some(text) => Some(crate::util::value_to_text(text)),
        None => first_text(child),
    })
}

fn node_name(object: &Map<String, Value>) -> String {
    object
        .get("name")
        .or_else(|| object.get("text"))
        .map(crate::util::value_to_text)
        .unwrap_or_else(|| "без имени".into())
}

/// Свободное место справа от всего, что уже есть на странице.
fn free_spot(call: PluginCall) -> (f64, f64) {
    let Ok(page) = call("tree", json!({"target": "page", "depth": 1, "fields": ["x", "y", "width"], "noText": true}))
    else {
        return (0.0, 0.0);
    };
    let children = array_field(&page, "children");
    if children.is_empty() {
        return (0.0, 0.0);
    }
    let right = children.iter().map(|child| number_field(child, "x") + number_field(child, "width")).fold(f64::MIN, f64::max);
    let top = children.iter().map(|child| number_field(child, "y")).fold(f64::MAX, f64::min);
    (right + SCREEN_GAP, top)
}

pub fn build(arguments: &Value, call: PluginCall) -> Result<Vec<Block>, String> {
    let tree = arguments.get("tree").ok_or("нужен tree — дерево узлов")?;
    // Дизайн-систему читаем, только если дерево на неё ссылается: это несколько запросов.
    let design_system = if uses_design_system(tree) { Some(design_system::load(call)?) } else { None };
    let mut translator =
        Translator {
        bindings: Vec::new(),
        extra_steps: Vec::new(),
        instance_texts: Vec::new(),
        node_count: 0,
        design_system: design_system.as_ref(),
    };
    let mut root = translator.translate(tree, false)?;
    let parent = arguments.get("parent").and_then(Value::as_str);

    match parent {
        Some(parent) => {
            root["parent"] = json!(parent);
        }
        None => {
            // На страницу, справа от остального, если место не задано явно.
            let has_position = tree.get("x").is_some() || tree.get("y").is_some();
            if !has_position {
                let (x, y) = free_spot(call);
                let after = root.as_object_mut().unwrap().entry("after").or_insert(json!({}));
                after["x"] = json!(x);
                after["y"] = json!(y);
            }
            root["parent"] = json!("page");
        }
    }

    let mut steps = vec![{
        let mut step = root.clone();
        step["do"] = json!("create");
        step
    }];
    for (reference, field, variable) in &translator.bindings {
        steps.push(json!({
            "do": "call", "target": format!("${reference}"), "method": "setBoundVariable",
            "args": [field, {"$var": variable}], "quiet": true,
        }));
    }
    steps.extend(translator.extra_steps.iter().cloned());
    // id экземпляров, в которых надо поменять тексты, — последними шагами.
    let first_id_step = steps.len();
    let mut instances: Vec<String> = Vec::new();
    for (reference, _, _) in &translator.instance_texts {
        if !instances.contains(reference) {
            instances.push(reference.clone());
            steps.push(json!({"do": "get", "target": format!("${reference}"), "props": ["id"]}));
        }
    }
    let results = call("batch", json!({"steps": steps, "atomic": true}))?;
    let created = results.get(0).cloned().unwrap_or(Value::Null);
    let root_id = created.get("id").and_then(Value::as_str).ok_or("плагин не вернул id созданного узла")?.to_string();

    // Тексты внутри экземпляров: найти слой и заменить. Ошибка здесь не откатывает экран —
    // она приходит в ответе, а слой правится потом через set.
    let mut text_errors = Vec::new();
    for (reference, layer, text) in &translator.instance_texts {
        let index = instances.iter().position(|item| item == reference).unwrap_or(0);
        let instance_id = results.get(first_id_step + index).and_then(|result| result.get("id")).and_then(Value::as_str).unwrap_or("");
        let pattern = match layer {
            Some(layer) => format!("^{}$", regex_escape(layer)),
            None => String::new(),
        };
        let mut query = json!({"scope": format!("id:{instance_id}"), "types": ["TEXT"], "limit": 1, "fields": ["name"]});
        if !pattern.is_empty() {
            query["name"] = json!(pattern);
        }
        let outcome = call("find", query).and_then(|found| {
            let text_id = array_field(&found, "nodes")
                .first()
                .and_then(|node| node.get("id"))
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    let all = call("find", json!({"scope": format!("id:{instance_id}"), "types": ["TEXT"], "limit": 50, "fields": ["name"]}));
                    let mut names: Vec<String> = all
                        .map(|all| array_field(&all, "nodes").iter().map(|node| string_field(node, "name").to_string()).collect())
                        .unwrap_or_default();
                    names.dedup();
                    match layer {
                        Some(layer) => format!("в экземпляре {instance_id} нет текстового слоя «{layer}». Есть: {}", names.join(", ")),
                        None => format!("в экземпляре {instance_id} нет текста"),
                    }
                })?
                .to_string();
            call("set", json!({"target": format!("id:{text_id}"), "props": {"characters": text}}))
        });
        if let Err(e) = outcome {
            text_errors.push(e);
        }
    }

    // Карта созданного: id и имена — чтобы потом править узлы адресно.
    let map = call(
        "tree",
        json!({"target": format!("id:{root_id}"), "depth": 30, "fields": ["width", "height"], "noText": true, "limit": 400}),
    )
    .unwrap_or(Value::Null);
    let mut info = json!({
        "id": root_id,
        "name": created.get("name"),
        "nodes": translator.node_count,
        "tree": map,
    });
    if !text_errors.is_empty() {
        info["textErrors"] = json!(text_errors);
    }
    let mut blocks = Vec::new();
    if arguments.get("show").and_then(Value::as_bool) != Some(false) {
        match crate::tools::export(&json!({"target": format!("id:{root_id}")}), call) {
            Ok(picture) => blocks.extend(picture.into_iter().filter(|block| matches!(block, Block::Image(..)))),
            Err(e) => info["note"] = json!(format!("не удалось показать картинку: {e}")),
        }
    }
    blocks.push(Block::Text(pretty(&info)));
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translate(tree: Value) -> Result<(Value, Translator<'static>), String> {
        let mut translator =
            Translator { bindings: Vec::new(), extra_steps: Vec::new(), instance_texts: Vec::new(), node_count: 0, design_system: None };
        let spec = translator.translate(&tree, false)?;
        Ok((spec, translator))
    }

    #[test]
    fn layout_and_sizing() {
        let (spec, _) = translate(json!({
            "name": "Screen", "width": 390, "layout": "column", "gap": 12, "padding": [16, 24], "align": "between",
            "children": [{"text": "Hi", "width": "fill"}, {"layout": "row"}]
        }))
        .unwrap();
        assert_eq!(spec["type"], "FRAME");
        assert_eq!(spec["props"]["layoutMode"], "VERTICAL");
        assert_eq!(spec["props"]["itemSpacing"], 12);
        assert_eq!(spec["props"]["paddingTop"], 16);
        assert_eq!(spec["props"]["paddingRight"], 24);
        assert_eq!(spec["props"]["primaryAxisAlignItems"], "SPACE_BETWEEN");
        assert_eq!(spec["props"]["fills"], json!([]));
        assert_eq!(spec["resize"], json!([390.0, 100.0]));
        assert_eq!(spec["after"]["layoutSizingHorizontal"], "FIXED");
        assert_eq!(spec["after"]["layoutSizingVertical"], "HUG");
        let text = &spec["children"][0];
        assert_eq!(text["type"], "TEXT");
        assert_eq!(text["props"]["characters"], "Hi");
        assert_eq!(text["props"]["fontName"], json!({"$font": ["Inter", "Regular"]}));
        assert_eq!(text["after"]["layoutSizingHorizontal"], "FILL");
        assert_eq!(spec["children"][1]["after"]["layoutSizingHorizontal"], "HUG");
    }

    #[test]
    fn colors_and_numbers_bind_to_variables() {
        let (spec, translator) = translate(json!({
            "layout": "row", "fill": "Brand::gold", "radius": "Radius::md", "gap": "Space::s",
            "children": [{"text": "A", "color": "#FFFFFF", "weight": 600}]
        }))
        .unwrap();
        assert_eq!(spec["props"]["fills"], json!([{"$paint": {"color": "#000000", "var": "Brand::gold"}}]));
        assert_eq!(spec["children"][0]["props"]["fills"], json!([{"$paint": {"color": "#FFFFFF"}}]));
        assert_eq!(spec["children"][0]["props"]["fontName"], json!({"$font": ["Inter", "Semi Bold"]}));
        let fields: Vec<&str> = translator.bindings.iter().map(|(_, field, _)| field.as_str()).collect();
        assert!(fields.contains(&"itemSpacing"));
        assert_eq!(fields.iter().filter(|field| field.ends_with("Radius")).count(), 4);
    }

    #[test]
    fn unnamed_frame_is_named_after_its_text() {
        let (spec, _) = translate(json!({"layout": "row", "children": [{"text": "Войти"}]})).unwrap();
        assert_eq!(spec["name"], "Войти");
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(translate(json!({"children": [{"text": "x", "width": "fill"}]})).err().unwrap().contains("fill"));
        assert!(translate(json!({"type": "star"})).err().unwrap().contains("star"));
        assert!(translate(json!({"text": "x", "children": [{}]})).err().unwrap().contains("frame"));
        assert!(translate(json!({"component": "Button"})).err().unwrap().contains("дизайн-система"));
    }

    #[test]
    fn design_system_is_loaded_only_when_used() {
        assert!(!uses_design_system(&json!({"children": [{"text": "a"}]})));
        assert!(uses_design_system(&json!({"children": [{"children": [{"text": "a", "style": "Text/H1"}]}]})));
    }
}
