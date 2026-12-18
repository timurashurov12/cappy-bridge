//! Дизайн-система открытого файла: компоненты с вариантами и свойствами, стили текста,
//! заливок и теней — по именам. Нужна, чтобы агент рисовал экраны из того, что уже есть
//! в файле, а не хардкодом. Читается существующими операциями плагина (find, batch, call).

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

use crate::tools::PluginCall;
use crate::util::{array_field, string_field, value_to_text};

/// Свойство компонента: текст, переключатель, замена вложенного экземпляра или вариант.
pub struct ComponentProperty {
    /// Полный ключ для setProperties: «Label#12:3» (у вариантов — просто имя).
    pub key: String,
    pub kind: String,
    pub default: Value,
    pub options: Vec<String>,
}

pub struct Variant {
    pub id: String,
    pub values: BTreeMap<String, String>,
}

pub struct Component {
    pub name: String,
    /// id набора вариантов или самого компонента
    pub id: String,
    pub description: String,
    pub variants: Vec<Variant>,
    pub properties: BTreeMap<String, ComponentProperty>,
}

pub struct Style {
    pub id: String,
    pub name: String,
    pub description: String,
    /// для текстовых стилей — шрифт, чтобы загрузить его до применения
    pub font: Option<(String, String)>,
}

#[derive(Default)]
pub struct DesignSystem {
    pub components: Vec<Component>,
    pub text_styles: Vec<Style>,
    pub paint_styles: Vec<Style>,
    pub effect_styles: Vec<Style>,
}

/// «Label#12:3» → «Label»: Figma дописывает к имени свойства его id.
fn display_name(key: &str) -> String {
    key.split('#').next().unwrap_or(key).to_string()
}

fn properties_from(definitions: &Value) -> BTreeMap<String, ComponentProperty> {
    let mut properties = BTreeMap::new();
    if let Some(definitions) = definitions.as_object() {
        for (key, definition) in definitions {
            let options = array_field(definition, "variantOptions").iter().map(value_to_text).collect();
            properties.insert(
                display_name(key),
                ComponentProperty {
                    key: key.clone(),
                    kind: string_field(definition, "type").to_string(),
                    default: definition.get("defaultValue").cloned().unwrap_or(Value::Null),
                    options,
                },
            );
        }
    }
    properties
}

fn styles(call: PluginCall, method: &str) -> Vec<Style> {
    let list = call("call", json!({"target": "figma", "method": method, "depth": 3})).unwrap_or(Value::Null);
    list.as_array()
        .map(|list| {
            list.iter()
                .map(|style| Style {
                    // id стиля приходит с запятой в конце («S:…,») — Figma так его и принимает.
                    id: string_field(style, "id").to_string(),
                    name: string_field(style, "name").to_string(),
                    description: string_field(style, "description").to_string(),
                    font: style.get("fontName").map(|font| {
                        (string_field(font, "family").to_string(), string_field(font, "style").to_string())
                    }),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Компоненты всего файла — одним обходом.
pub fn load(call: PluginCall) -> Result<DesignSystem, String> {
    let found = call(
        "find",
        json!({
            "scope": "file", "types": ["COMPONENT_SET", "COMPONENT"], "limit": 20000,
            "fields": ["componentPropertyDefinitions", "parent", "variantProperties", "description"],
        }),
    )
    .map_err(|e| {
        if e.contains("componentPropertyDefinitions") {
            "плагин Figma устарел: перезапустите Cappy Bridge в Figma (Plugins → Development)".to_string()
        } else {
            e
        }
    })?;
    let nodes = array_field(&found, "nodes");

    let mut system = DesignSystem::default();
    let mut set_index: BTreeMap<String, usize> = BTreeMap::new();
    for node in nodes.iter().filter(|node| string_field(node, "type") == "COMPONENT_SET") {
        set_index.insert(string_field(node, "id").to_string(), system.components.len());
        system.components.push(Component {
            name: string_field(node, "name").to_string(),
            id: string_field(node, "id").to_string(),
            description: string_field(node, "description").to_string(),
            variants: Vec::new(),
            properties: properties_from(node.get("componentPropertyDefinitions").unwrap_or(&Value::Null)),
        });
    }
    for node in nodes.iter().filter(|node| string_field(node, "type") == "COMPONENT") {
        let parent = node.get("parent").unwrap_or(&Value::Null);
        let id = string_field(node, "id").to_string();
        match set_index.get(string_field(parent, "id")) {
            Some(&index) if string_field(parent, "type") == "COMPONENT_SET" => {
                let values = node
                    .get("variantProperties")
                    .and_then(Value::as_object)
                    .map(|values| values.iter().map(|(key, value)| (key.clone(), value_to_text(value))).collect())
                    .unwrap_or_default();
                system.components[index].variants.push(Variant { id, values });
            }
            _ => system.components.push(Component {
                name: string_field(node, "name").to_string(),
                id,
                description: string_field(node, "description").to_string(),
                variants: Vec::new(),
                properties: properties_from(node.get("componentPropertyDefinitions").unwrap_or(&Value::Null)),
            }),
        }
    }

    // Сломанный набор свойств не отдаёт: варианты и их значения — из самих компонентов,
    // по умолчанию — первый вариант.
    for component in system.components.iter_mut().filter(|component| !component.variants.is_empty()) {
        if component.properties.values().any(|property| property.kind == "VARIANT") {
            continue;
        }
        let first = component.variants[0].values.clone();
        for (name, default) in first {
            let mut options: Vec<String> = Vec::new();
            for variant in &component.variants {
                if let Some(value) = variant.values.get(&name) {
                    if !options.contains(value) {
                        options.push(value.clone());
                    }
                }
            }
            component.properties.insert(
                name.clone(),
                ComponentProperty { key: name, kind: "VARIANT".into(), default: json!(default), options },
            );
        }
    }

    system.text_styles = styles(call, "getLocalTextStylesAsync");
    system.paint_styles = styles(call, "getLocalPaintStylesAsync");
    system.effect_styles = styles(call, "getLocalEffectStylesAsync");
    Ok(system)
}

fn find_style<'a>(list: &'a [Style], name: &str, kind: &str) -> Result<&'a Style, String> {
    list.iter().find(|style| style.name == name).ok_or_else(|| {
        let names: Vec<&str> = list.iter().map(|style| style.name.as_str()).collect();
        format!("нет {kind} стиля «{name}». Есть: {}", if names.is_empty() { "ни одного".into() } else { names.join(", ") })
    })
}

impl DesignSystem {
    pub fn text_style(&self, name: &str) -> Result<&Style, String> {
        find_style(&self.text_styles, name, "текстового")
    }
    pub fn paint_style(&self, name: &str) -> Result<&Style, String> {
        find_style(&self.paint_styles, name, "цветового")
    }
    pub fn effect_style(&self, name: &str) -> Result<&Style, String> {
        find_style(&self.effect_styles, name, "эффектного")
    }

    pub fn component(&self, name: &str) -> Result<&Component, String> {
        let wanted = name.trim_start_matches("id:");
        if let Some(component) = self.components.iter().find(|component| component.name == name || component.id == wanted) {
            return Ok(component);
        }
        let lowercase = name.to_lowercase();
        let similar: Vec<&str> = self
            .components
            .iter()
            .filter(|component| component.name.to_lowercase().contains(&lowercase))
            .map(|component| component.name.as_str())
            .take(10)
            .collect();
        let hint = if similar.is_empty() { "посмотрите figma_components".to_string() } else { format!("похожие: {}", similar.join(", ")) };
        Err(format!("нет компонента «{name}» — {hint}"))
    }
}

impl Component {
    /// id компонента нужного варианта: недостающие значения — как у варианта по умолчанию.
    pub fn variant_id(&self, wanted: &Map<String, Value>) -> Result<String, String> {
        if self.variants.is_empty() {
            if !wanted.is_empty() {
                return Err(format!("у «{}» нет вариантов", self.name));
            }
            return Ok(self.id.clone());
        }
        let mut target: BTreeMap<String, String> = BTreeMap::new();
        for (name, property) in &self.properties {
            if property.kind == "VARIANT" {
                target.insert(name.clone(), value_to_text(&property.default));
            }
        }
        for (name, value) in wanted {
            let Some(property) = self.properties.get(name).filter(|property| property.kind == "VARIANT") else {
                let variant_names: Vec<&str> = self
                    .properties
                    .iter()
                    .filter(|(_, property)| property.kind == "VARIANT")
                    .map(|(name, _)| name.as_str())
                    .collect();
                return Err(format!("у «{}» нет варианта «{name}». Есть: {}", self.name, variant_names.join(", ")));
            };
            let value = value_to_text(value);
            if !property.options.contains(&value) {
                return Err(format!("{}: {name} = «{value}» нет. Можно: {}", self.name, property.options.join(", ")));
            }
            target.insert(name.clone(), value);
        }
        self.variants
            .iter()
            .find(|variant| variant.values == target)
            .map(|variant| variant.id.clone())
            .ok_or_else(|| {
                let description: Vec<String> = target.iter().map(|(key, value)| format!("{key}={value}")).collect();
                format!("у «{}» нет сочетания {}", self.name, description.join(", "))
            })
    }

    /// Значения свойств (текст, переключатели) → аргумент setProperties с полными ключами.
    pub fn property_values(&self, wanted: &Map<String, Value>) -> Result<Map<String, Value>, String> {
        let mut values = Map::new();
        for (name, value) in wanted {
            let property = self
                .properties
                .get(name)
                .filter(|property| property.kind != "VARIANT")
                .ok_or_else(|| {
                    let names: Vec<&str> = self
                        .properties
                        .iter()
                        .filter(|(_, property)| property.kind != "VARIANT")
                        .map(|(name, _)| name.as_str())
                        .collect();
                    format!("у «{}» нет свойства «{name}». Есть: {}", self.name, if names.is_empty() { "нет".into() } else { names.join(", ") })
                })?;
            let value = if property.kind == "INSTANCE_SWAP" {
                // замена вложенного: имя компонента или id → id
                json!(value_to_text(value).trim_start_matches("id:"))
            } else {
                value.clone()
            };
            values.insert(property.key.clone(), value);
        }
        Ok(values)
    }

    /// Описание для агента: имя, варианты с вариантами значений, свойства с типом и значением по умолчанию.
    pub fn describe(&self) -> Value {
        let mut out = json!({"name": self.name, "id": self.id});
        if !self.description.is_empty() {
            out["description"] = json!(self.description);
        }
        let variants: Map<String, Value> = self
            .properties
            .iter()
            .filter(|(_, property)| property.kind == "VARIANT")
            .map(|(name, property)| (name.clone(), json!(property.options)))
            .collect();
        if !variants.is_empty() {
            out["variant"] = Value::Object(variants);
        }
        let properties: Map<String, Value> = self
            .properties
            .iter()
            .filter(|(_, property)| property.kind != "VARIANT")
            .map(|(name, property)| {
                let kind = match property.kind.as_str() {
                    "TEXT" => "текст",
                    "BOOLEAN" => "да/нет",
                    "INSTANCE_SWAP" => "компонент (id)",
                    other => other,
                };
                (name.clone(), json!(format!("{kind}, по умолчанию {}", value_to_text(&property.default))))
            })
            .collect();
        if !properties.is_empty() {
            out["properties"] = Value::Object(properties);
        }
        out
    }
}

/// figma_components: всё, из чего можно собирать экраны, коротко.
pub fn list(arguments: &Value, call: PluginCall) -> Result<Value, String> {
    let system = load(call)?;
    let query = arguments.get("query").and_then(Value::as_str).map(str::to_lowercase);
    let matches = |name: &str| query.as_ref().is_none_or(|query| name.to_lowercase().contains(query));
    let components: Vec<Value> =
        system.components.iter().filter(|component| matches(&component.name)).map(Component::describe).collect();
    let style_list = |list: &[Style]| -> Vec<Value> {
        list.iter()
            .filter(|style| matches(&style.name))
            .map(|style| {
                let mut out = json!({"name": style.name});
                if let Some((family, weight)) = &style.font {
                    out["font"] = json!(format!("{family} {weight}"));
                }
                if !style.description.is_empty() {
                    out["description"] = json!(style.description);
                }
                out
            })
            .collect()
    };
    Ok(json!({
        "components": components,
        "textStyles": style_list(&system.text_styles),
        "paintStyles": style_list(&system.paint_styles),
        "effectStyles": style_list(&system.effect_styles),
        "hint": "в figma_build: {\"component\": \"Имя\", \"variant\": {…}, \"properties\": {…}}, у текста \"style\": \"Имя стиля\", у рамки \"fillStyle\" / \"effectStyle\"",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button() -> Component {
        let definitions = json!({
            "Kind": {"type": "VARIANT", "defaultValue": "Primary", "variantOptions": ["Primary", "Text"]},
            "State": {"type": "VARIANT", "defaultValue": "Default", "variantOptions": ["Default", "Disabled"]},
            "Label#12:3": {"type": "TEXT", "defaultValue": "Continue"},
            "Icon#4:5": {"type": "BOOLEAN", "defaultValue": false}
        });
        let variant = |id: &str, kind: &str, state: &str| Variant {
            id: id.into(),
            values: [("Kind".to_string(), kind.to_string()), ("State".to_string(), state.to_string())].into_iter().collect(),
        };
        Component {
            name: "Button".into(),
            id: "1:1".into(),
            description: String::new(),
            variants: vec![variant("1:2", "Primary", "Default"), variant("1:3", "Primary", "Disabled"), variant("1:4", "Text", "Default")],
            properties: properties_from(&definitions),
        }
    }

    fn values(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn variant_uses_defaults_for_missing_values() {
        let component = button();
        assert_eq!(component.variant_id(&values(json!({}))).unwrap(), "1:2");
        assert_eq!(component.variant_id(&values(json!({"State": "Disabled"}))).unwrap(), "1:3");
        assert_eq!(component.variant_id(&values(json!({"Kind": "Text"}))).unwrap(), "1:4");
    }

    #[test]
    fn variant_errors_list_the_options() {
        let component = button();
        assert!(component.variant_id(&values(json!({"Kind": "Ghost"}))).err().unwrap().contains("Primary, Text"));
        assert!(component.variant_id(&values(json!({"Size": "L"}))).err().unwrap().contains("Kind"));
        assert!(component.variant_id(&values(json!({"Kind": "Text", "State": "Disabled"}))).err().unwrap().contains("сочетания"));
    }

    #[test]
    fn properties_use_full_figma_keys() {
        let component = button();
        let result = component.property_values(&values(json!({"Label": "Sign in", "Icon": true}))).unwrap();
        assert_eq!(result.get("Label#12:3"), Some(&json!("Sign in")));
        assert_eq!(result.get("Icon#4:5"), Some(&json!(true)));
        assert!(component.property_values(&values(json!({"Kind": "Text"}))).is_err());
    }

    #[test]
    fn component_lookup_by_name_or_id_with_hints() {
        let system = DesignSystem { components: vec![button()], ..Default::default() };
        assert_eq!(system.component("Button").unwrap().id, "1:1");
        assert_eq!(system.component("id:1:1").unwrap().name, "Button");
        assert!(system.component("butt").err().unwrap().contains("Button"));
    }
}
