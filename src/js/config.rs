use std::collections::HashMap;
use std::str::FromStr;

use helix_term::config::Config;
use helix_term::keymap::{KeyTrie, merge_keys};
use helix_view::document::Mode;
use helix_view::input::KeyEvent;
use serde_json::Value as JsonValue;

use super::ConfigState;

/// Convert a JS options/keymap patch into a helix `Config`, starting from defaults.
pub fn build_config(patch: &JsonValue) -> Result<Config, String> {
    let mut config = Config::default();

    let Some(root) = patch.as_object() else {
        return Ok(config);
    };

    if let Some(theme) = root.get("theme") {
        config.theme = Some(
            serde_json::from_value(theme.clone())
                .map_err(|err| format!("invalid `theme` config: {err}"))?,
        );
    }

    if let Some(editor) = root.get("editor") {
        if !editor.is_object() {
            return Err("`editor` must be an object".to_string());
        }
        let mut normalized = editor.clone();
        normalize_kebab_case(&mut normalized);
        let base = serde_json::to_value(&config.editor)
            .map_err(|err| format!("failed to serialize default editor config: {err}"))?;
        let mut merged = base;
        super::merge_json(&mut merged, normalized);
        config.editor = serde_json::from_value(merged)
            .map_err(|err| format!("invalid `editor` config: {err}"))?;
    }

    if let Some(keys) = root.get("keys") {
        if !keys.is_object() {
            return Err("`keys` must be an object".to_string());
        }
        let keymaps: HashMap<Mode, KeyTrie> = serde_json::from_value(keys.clone())
            .map_err(|err| format!("invalid `keys` config: {err}"))?;
        merge_keys(&mut config.keys, keymaps);
    }

    Ok(config)
}

pub(crate) fn get_option(state: &ConfigState, path: &[String]) -> Result<Option<String>, String> {
    if path.is_empty() {
        return Err("option path must not be empty".to_string());
    }

    if path.len() == 1 && path[0] == "theme" {
        return Ok(state
            .patch
            .get("theme")
            .map(|value| kebab_to_camel_json(value).to_string()));
    }

    if path[0] == "theme" {
        return Err("`theme` has no nested options".to_string());
    }

    let segments: Vec<String> = path.iter().map(|segment| camel_to_kebab(segment)).collect();
    let mut effective = state.default_editor.clone();
    if let Some(editor_patch) = state.patch.get("editor") {
        let mut normalized = editor_patch.clone();
        normalize_kebab_case(&mut normalized);
        super::merge_json(&mut effective, normalized);
    }

    Ok(get_nested_value(&effective, &segments).map(|value| kebab_to_camel_json(value).to_string()))
}

pub(crate) fn set_option(
    state: &mut ConfigState,
    path: &[String],
    value: JsonValue,
) -> Result<(), String> {
    if path.is_empty() {
        return Err("option path must not be empty".to_string());
    }

    if path.len() == 1 && path[0] == "theme" {
        serde_json::from_value::<helix_view::theme::Config>(value.clone())
            .map_err(|err| format!("invalid option 'theme': {err}"))?;
        if !state.patch.is_object() {
            state.patch = JsonValue::Object(Default::default());
        }
        state
            .patch
            .as_object_mut()
            .expect("patch is an object")
            .insert("theme".to_string(), value);
        return Ok(());
    }

    if path[0] == "theme" {
        return Err("`theme` has no nested options".to_string());
    }

    let segments: Vec<String> = path.iter().map(|segment| camel_to_kebab(segment)).collect();
    let option_name = path.join(".");

    let mut patch = state.patch.clone();
    if !patch.is_object() {
        patch = JsonValue::Object(Default::default());
    }
    let editor = patch
        .as_object_mut()
        .expect("patch is an object")
        .entry("editor")
        .or_insert_with(|| JsonValue::Object(Default::default()));
    if !editor.is_object() {
        *editor = JsonValue::Object(Default::default());
    }
    set_nested_value(editor, &segments, value);

    let mut normalized = editor.clone();
    normalize_kebab_case(&mut normalized);
    let mut merged = state.default_editor.clone();
    super::merge_json(&mut merged, normalized);
    serde_json::from_value::<helix_view::editor::Config>(merged)
        .map_err(|err| format!("invalid option '{option_name}': {err}"))?;

    state.patch = patch;
    Ok(())
}

pub(crate) fn set_keymap(
    state: &mut ConfigState,
    mode: &str,
    lhs: &str,
    rhs: &str,
    description: Option<String>,
) -> Result<(), String> {
    let mode = Mode::from_str(mode).map_err(|_| {
        format!("invalid keymap mode '{mode}' (expected normal, insert, or select)")
    })?;
    let keys = parse_key_sequence(lhs)?;
    if rhs.is_empty() {
        return Err("keymap command must not be empty".to_string());
    }

    let mut patch = state.patch.clone();
    if !patch.is_object() {
        patch = JsonValue::Object(Default::default());
    }
    let keys_root = patch
        .as_object_mut()
        .expect("patch is an object")
        .entry("keys")
        .or_insert_with(|| JsonValue::Object(Default::default()));
    if !keys_root.is_object() {
        *keys_root = JsonValue::Object(Default::default());
    }

    let mut path = vec![mode.to_string()];
    path.extend(keys);
    set_nested_value(keys_root, &path, JsonValue::String(rhs.to_string()));

    state.patch = patch;
    if let Some(description) = description {
        if description.is_empty() {
            state.keymap_descriptions.remove(rhs);
        } else {
            state
                .keymap_descriptions
                .insert(rhs.to_string(), description);
        }
    }
    Ok(())
}

fn parse_key_sequence(lhs: &str) -> Result<Vec<String>, String> {
    let trimmed = lhs.trim();
    if trimmed.is_empty() {
        return Err("key sequence must not be empty".to_string());
    }

    let mut keys = Vec::new();
    for raw in trimmed.split_whitespace() {
        let token = raw
            .strip_prefix('<')
            .and_then(|rest| rest.strip_suffix('>'))
            .unwrap_or(raw);
        if token.is_empty() {
            return Err(format!("invalid key '{raw}'"));
        }
        let key = KeyEvent::from_str(token).map_err(|err| format!("invalid key '{raw}': {err}"))?;
        keys.push(key.to_string());
    }
    Ok(keys)
}

fn set_nested_value(root: &mut JsonValue, path: &[String], value: JsonValue) {
    if path.is_empty() {
        *root = value;
        return;
    }
    if !root.is_object() {
        *root = JsonValue::Object(Default::default());
    }
    let map = root.as_object_mut().expect("root is an object");
    let key = &path[0];
    if path.len() == 1 {
        map.insert(key.clone(), value);
        return;
    }
    let entry = map
        .entry(key.clone())
        .or_insert_with(|| JsonValue::Object(Default::default()));
    if !entry.is_object() {
        *entry = JsonValue::Object(Default::default());
    }
    set_nested_value(entry, &path[1..], value)
}

fn get_nested_value<'a>(root: &'a JsonValue, path: &[String]) -> Option<&'a JsonValue> {
    let mut current = root;
    for segment in path {
        current = current.as_object()?.get(segment)?;
    }
    Some(current)
}

/// Convert camelCase config keys to helix's kebab-case field names.
fn normalize_kebab_case(value: &mut JsonValue) {
    match value {
        JsonValue::Object(map) => {
            let old = std::mem::take(map);
            for (key, mut value) in old {
                normalize_kebab_case(&mut value);
                map.insert(camel_to_kebab(&key), value);
            }
        }
        JsonValue::Array(values) => {
            for value in values {
                normalize_kebab_case(value);
            }
        }
        _ => {}
    }
}

pub(crate) fn camel_to_kebab(key: &str) -> String {
    if !key.chars().any(|c| c.is_ascii_uppercase()) {
        return key.to_string();
    }
    let mut out = String::with_capacity(key.len() + 4);
    for (index, ch) in key.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if index > 0 && !out.ends_with('-') {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn kebab_to_camel_key(key: &str) -> String {
    if !key.contains('-') {
        return key.to_string();
    }
    let mut out = String::with_capacity(key.len());
    let mut uppercase_next = false;
    for ch in key.chars() {
        if ch == '-' {
            uppercase_next = true;
        } else if uppercase_next {
            out.extend(ch.to_uppercase());
            uppercase_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn kebab_to_camel_json(value: &JsonValue) -> JsonValue {
    match value {
        JsonValue::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, value) in map {
                out.insert(kebab_to_camel_key(key), kebab_to_camel_json(value));
            }
            JsonValue::Object(out)
        }
        JsonValue::Array(values) => {
            JsonValue::Array(values.iter().map(kebab_to_camel_json).collect())
        }
        other => other.clone(),
    }
}

pub(crate) fn json_to_toml(value: &JsonValue) -> Result<toml::Value, String> {
    Ok(match value {
        JsonValue::Null => return Err("theme values cannot be null".to_string()),
        JsonValue::Bool(value) => toml::Value::Boolean(*value),
        JsonValue::Number(number) => {
            if let Some(value) = number.as_i64() {
                toml::Value::Integer(value)
            } else if let Some(value) = number.as_f64() {
                toml::Value::Float(value)
            } else {
                return Err(format!("unsupported number in theme: {number}"));
            }
        }
        JsonValue::String(value) => toml::Value::String(value.clone()),
        JsonValue::Array(values) => toml::Value::Array(
            values
                .iter()
                .map(json_to_toml)
                .collect::<Result<Vec<_>, String>>()?,
        ),
        JsonValue::Object(values) => {
            let mut table = toml::map::Map::new();
            for (key, value) in values {
                table.insert(key.clone(), json_to_toml(value)?);
            }
            toml::Value::Table(table)
        }
    })
}
