//! Общие мелочи: значение JSON как текст, JSON с отступом в один пробел, slug для имён.

use serde_json::Value;

/// Значение JSON как текст: строка — без кавычек, число — как есть.
pub fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().unwrap_or(0.0).to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

/// JSON с отступом в один пробел — короче, чем в два, и так же читается.
pub fn pretty(value: &Value) -> String {
    use serde::Serialize;
    let mut output = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut output, formatter);
    value.serialize(&mut serializer).ok();
    String::from_utf8(output).unwrap_or_default()
}

/// camelCase → kebab, всё кроме латиницы, цифр и кириллицы → «-».
pub fn slug(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut with_dashes = String::new();
    for (index, &character) in characters.iter().enumerate() {
        if index > 0 && character.is_ascii_uppercase() {
            let previous = characters[index - 1];
            if previous.is_ascii_lowercase() || previous.is_ascii_digit() {
                with_dashes.push('-');
            }
        }
        with_dashes.push(character);
    }
    let mut result = String::new();
    let mut last_was_dash = false;
    for character in with_dashes.to_lowercase().chars() {
        let allowed = character.is_ascii_alphanumeric() || ('а'..='я').contains(&character) || character == 'ё';
        if allowed {
            result.push(character);
            last_was_dash = false;
        } else if !last_was_dash {
            result.push('-');
            last_was_dash = true;
        }
    }
    result.trim_matches('-').to_string()
}

/// «Набор::имя» → --набор-имя
pub fn css_variable(reference: &str) -> String {
    match reference.split_once("::") {
        Some((collection, name)) => format!("--{}-{}", slug(collection), slug(name)),
        None => format!("--{}", slug(reference)),
    }
}

pub fn number_field(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn string_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn array_field<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// JSON с отступом в два пробела — для чужих файлов настроек, как их пишут сами приложения.
pub fn pretty_two_spaces(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slug_splits_camel_case_and_keeps_cyrillic() {
        assert_eq!(slug("textPrimary"), "text-primary");
        assert_eq!(slug("Club App Light"), "club-app-light");
        assert_eq!(slug("Тема / Тёмная"), "тема-тёмная");
        assert_eq!(slug("  --radius/md--  "), "radius-md");
    }

    #[test]
    fn css_variable_joins_collection_and_name() {
        assert_eq!(css_variable("Brand::brand/gold"), "--brand-brand-gold");
        assert_eq!(css_variable("accent"), "--accent");
    }

    #[test]
    fn value_to_text_has_no_quotes() {
        assert_eq!(value_to_text(&json!("Inter")), "Inter");
        assert_eq!(value_to_text(&json!(12.0)), "12");
        assert_eq!(value_to_text(&json!(0.5)), "0.5");
        assert_eq!(value_to_text(&json!(true)), "true");
    }
}
