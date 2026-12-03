use anyhow::{Context, Result};
use ron::Value;

/// Parse a RON document without committing to a schema. This preserves fields
/// Dream OS does not understand, which is the main defence against a COSMIC
/// update adding new keys.
pub fn parse(text: &str) -> Result<Value> {
    ron::from_str(text).context("parsing RON")
}

pub fn parse_typed<T: serde::de::DeserializeOwned>(text: &str) -> Result<T> {
    ron::from_str(text).context("parsing typed RON")
}

pub fn to_string_pretty<T: serde::Serialize>(value: &T) -> Result<String> {
    let mut output = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())?;
    output.push('\n');
    Ok(output)
}

/// Set one top-level key in a RON map/struct, leaving every other key intact.
pub fn set_top_level(text: &str, key: &str, value: Value) -> Result<String> {
    let mut document = parse(text)?;
    let Value::Map(map) = &mut document else {
        anyhow::bail!("expected a RON map/struct at the top level");
    };
    map.insert(Value::String(key.to_string()), value);
    to_string_pretty(&document)
}

/// Merge a set of top-level keys, preserving unknown keys and their order as
/// much as RON's map representation allows.
pub fn merge_top_level(text: &str, updates: &[(&str, Value)]) -> Result<String> {
    let mut document = parse(text)?;
    let Value::Map(map) = &mut document else {
        anyhow::bail!("expected a RON map/struct at the top level");
    };
    for (key, value) in updates {
        map.insert(Value::String((*key).to_string()), value.clone());
    }
    to_string_pretty(&document)
}

/// Replace a key in a RON file, or write a whole new document when the file is
/// absent or unparseable. Callers should normally prefer [`merge_top_level`].
pub fn merge_or_new(
    existing: Option<&str>,
    new_document: &str,
    updates: &[(&str, Value)],
) -> Result<String> {
    match existing {
        Some(text) if !text.trim().is_empty() => match merge_top_level(text, updates) {
            Ok(merged) => Ok(merged),
            Err(_) => Ok(new_document.to_string()),
        },
        _ => Ok(new_document.to_string()),
    }
}

pub fn string(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

pub fn bool(value: bool) -> Value {
    Value::Bool(value)
}

pub fn number(value: f64) -> Value {
    Value::Number(ron::Number::new(value))
}

pub fn option(value: Option<Value>) -> Value {
    Value::Option(value.map(Box::new))
}

pub fn seq(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Seq(values.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_unknown_keys() {
        let input = r#"(
    known: 1,
    future_cosmic_key: "keep me",
)"#;
        let output = merge_top_level(input, &[("known", number(2.0))]).unwrap();
        let parsed: Value = parse(&output).unwrap();
        let Value::Map(map) = parsed else {
            panic!("expected map");
        };
        assert!(
            map.iter()
                .any(|(key, _)| *key == Value::String("future_cosmic_key".to_string()))
        );
        assert!(
            map.iter()
                .any(|(key, _)| *key == Value::String("known".to_string()))
        );
    }

    #[test]
    fn refuses_to_merge_non_map() {
        assert!(merge_top_level("Some(1)", &[("x", number(1.0))]).is_err());
    }

    #[test]
    fn typed_round_trip() {
        let value: Option<(Vec<String>, Vec<String>)> =
            Some((vec!["a".into()], vec!["b".into(), "c".into()]));
        let text = to_string_pretty(&value).unwrap();
        let back: Option<(Vec<String>, Vec<String>)> = parse_typed(&text).unwrap();
        assert_eq!(back, value);
    }
}
