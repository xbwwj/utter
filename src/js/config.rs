use std::collections::HashMap;

use helix_term::config::Config;
use helix_term::keymap::{KeyTrie, merge_keys};
use helix_view::document::Mode;
use serde_json::Value as JsonValue;

/// Convert a JS config patch into a helix `Config`, starting from defaults.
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

fn camel_to_kebab(key: &str) -> String {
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
