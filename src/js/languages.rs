use helix_core::syntax::Loader;
use helix_core::syntax::config::{
    Configuration, LanguageConfiguration, LanguageServerConfiguration,
};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use toml::Value as TomlValue;

use super::ConfigState;
use super::config::{camel_to_kebab, json_to_toml};
use super::merge_json;

const LANGUAGE_SERVERS_KEY: &str = "language-server";

pub(crate) fn define_language(
    state: &mut ConfigState,
    id: &str,
    definition: &JsonValue,
) -> Result<(), String> {
    if id.trim().is_empty() {
        return Err("language id must not be empty".to_string());
    }
    if !definition.is_object() {
        return Err(format!("language '{id}' definition must be an object"));
    }

    let mut definition = definition.clone();
    let queries = match definition.as_object_mut() {
        Some(object) => match object.remove("queries") {
            Some(queries) => Some(parse_queries(id, &queries)?),
            None => None,
        },
        None => None,
    };

    normalize_keys(&mut definition, &mut Vec::new(), is_opaque_language_path);
    definition
        .as_object_mut()
        .expect("definition is an object")
        .insert("name".to_string(), JsonValue::String(id.to_string()));

    let merged = match state.languages.get(id) {
        Some(existing) => {
            let mut merged = existing.clone();
            merge_json(&mut merged, definition);
            merged
        }
        None => definition,
    };

    validate_language(id, &merged)?;

    if !state.languages.contains_key(id) {
        state.language_order.push(id.to_string());
    }
    state.languages.insert(id.to_string(), merged);
    if let Some(queries) = queries {
        let entry = state.language_queries.entry(id.to_string()).or_default();
        for (filename, text) in queries {
            entry.insert(filename, text);
        }
    }
    Ok(())
}

fn parse_queries(
    language_id: &str,
    queries: &JsonValue,
) -> Result<HashMap<String, String>, String> {
    let queries = queries
        .as_object()
        .ok_or_else(|| format!("language '{language_id}' queries must be an object"))?;
    let mut parsed = HashMap::new();
    for (key, value) in queries {
        let filename = match key.as_str() {
            "highlights" => "highlights.scm",
            "injections" => "injections.scm",
            "locals" => "locals.scm",
            "indents" => "indents.scm",
            "textobjects" => "textobjects.scm",
            "tags" => "tags.scm",
            "rainbows" => "rainbows.scm",
            other => {
                return Err(format!(
                    "language '{language_id}' has unknown query '{other}' (expected highlights, injections, locals, indents, textobjects, tags, or rainbows)"
                ));
            }
        };
        let text = value
            .as_str()
            .ok_or_else(|| format!("language '{language_id}' query '{key}' must be a string"))?;
        parsed.insert(filename.to_string(), text.to_string());
    }
    Ok(parsed)
}

pub(crate) fn define_language_server(
    state: &mut ConfigState,
    name: &str,
    definition: &JsonValue,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("language server name must not be empty".to_string());
    }
    if !definition.is_object() {
        return Err(format!(
            "language server '{name}' definition must be an object"
        ));
    }

    let mut normalized = definition.clone();
    normalize_keys(&mut normalized, &mut Vec::new(), is_opaque_server_path);

    let merged = match state.language_servers.get(name) {
        Some(existing) => {
            let mut merged = existing.clone();
            merge_json(&mut merged, normalized);
            merged
        }
        None => normalized,
    };

    validate_language_server(name, &merged)?;
    state.language_servers.insert(name.to_string(), merged);
    Ok(())
}

fn validate_language(id: &str, definition: &JsonValue) -> Result<(), String> {
    let value = json_to_toml(definition)?;
    value
        .try_into::<LanguageConfiguration>()
        .map(|_| ())
        .map_err(|err| format!("invalid language '{id}': {err}"))
}

fn validate_language_server(name: &str, definition: &JsonValue) -> Result<(), String> {
    let value = json_to_toml(definition)?;
    value
        .try_into::<LanguageServerConfiguration>()
        .map(|_| ())
        .map_err(|err| format!("invalid language server '{name}': {err}"))
}

pub(crate) fn build_loader(state: &ConfigState) -> Result<Loader, String> {
    let mut languages = Vec::with_capacity(state.language_order.len());
    for id in &state.language_order {
        let definition = state
            .languages
            .get(id)
            .ok_or_else(|| format!("language '{id}' disappeared"))?;
        languages.push(json_to_toml(definition)?);
    }

    let mut servers = toml::map::Map::new();
    for (name, definition) in &state.language_servers {
        servers.insert(name.clone(), json_to_toml(definition)?);
    }

    let mut root = toml::map::Map::new();
    root.insert("language".to_string(), TomlValue::Array(languages));
    root.insert(LANGUAGE_SERVERS_KEY.to_string(), TomlValue::Table(servers));

    let config: Configuration = TomlValue::Table(root)
        .try_into()
        .map_err(|err| format!("invalid language configuration: {err}"))?;

    let loader =
        Loader::new(config).map_err(|err| format!("failed to build language loader: {err}"))?;
    for (language, queries) in &state.language_queries {
        helix_loader::grammar::register_language_queries(language.clone(), queries.clone());
    }
    Ok(loader)
}

fn normalize_keys(
    value: &mut JsonValue,
    path: &mut Vec<String>,
    is_opaque_path: fn(&[String]) -> bool,
) {
    match value {
        JsonValue::Object(map) => {
            let old = std::mem::take(map);
            for (key, mut value) in old {
                let new_key = camel_to_kebab(&key);
                path.push(key);
                if !is_opaque_path(path) {
                    normalize_keys(&mut value, path, is_opaque_path);
                }
                path.pop();
                map.insert(new_key, value);
            }
        }
        JsonValue::Array(items) => {
            for item in items {
                normalize_keys(item, path, is_opaque_path);
            }
        }
        _ => {}
    }
}

fn is_opaque_language_path(path: &[String]) -> bool {
    if path.len() == 1 && matches!(path[0].as_str(), "autoPairs" | "auto-pairs") {
        return true;
    }
    path.len() >= 3
        && path[path.len() - 3] == "debugger"
        && path[path.len() - 2] == "templates"
        && path[path.len() - 1] == "args"
}

fn is_opaque_server_path(path: &[String]) -> bool {
    path.len() == 1 && matches!(path[0].as_str(), "config" | "environment")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_state() -> ConfigState {
        ConfigState::new().unwrap()
    }

    #[test]
    fn schema_normalization_preserves_arbitrary_payloads() {
        let mut state = empty_state();
        let definition = serde_json::json!({
            "scope": "source.rust",
            "fileTypes": ["rs"],
            "languageServers": ["rust-analyzer"],
            "autoPairs": { "A": "B" },
            "debugger": {
                "name": "lldb-dap",
                "transport": "stdio",
                "templates": [{
                    "name": "binary",
                    "request": "launch",
                    "args": { "program": "{0}", "customKey": "x" }
                }]
            }
        });
        define_language(&mut state, "rust", &definition).unwrap();
        let stored = state.languages.get("rust").unwrap();
        assert_eq!(stored["file-types"], serde_json::json!(["rs"]));
        assert_eq!(stored["auto-pairs"], serde_json::json!({ "A": "B" }));
        assert_eq!(
            stored["debugger"]["templates"][0]["args"]["customKey"],
            serde_json::json!("x")
        );

        let server = serde_json::json!({
            "command": "rust-analyzer",
            "requiredRootPatterns": ["Cargo.toml"],
            "config": { "checkOnSave": true, "nestedKey": { "innerKey": 1 } },
            "environment": { "MY_ENV": "1" }
        });
        define_language_server(&mut state, "rust-analyzer", &server).unwrap();
        let stored = state.language_servers.get("rust-analyzer").unwrap();
        assert_eq!(
            stored["required-root-patterns"],
            serde_json::json!(["Cargo.toml"])
        );
        assert_eq!(stored["config"]["checkOnSave"], serde_json::json!(true));
        assert_eq!(
            stored["config"]["nestedKey"]["innerKey"],
            serde_json::json!(1)
        );
        assert_eq!(stored["environment"]["MY_ENV"], serde_json::json!("1"));
    }

    #[test]
    fn invalid_language_does_not_mutate_state() {
        let mut state = empty_state();
        let err = define_language(
            &mut state,
            "bad",
            &serde_json::json!({ "unknownField": true }),
        )
        .unwrap_err();
        assert!(!err.is_empty());
        assert!(!state.languages.contains_key("bad"));
        assert!(state.language_order.is_empty());
    }

    #[test]
    fn repeated_define_merges_fields() {
        let mut state = empty_state();
        define_language(
            &mut state,
            "foo",
            &serde_json::json!({
                "scope": "source.foo",
                "fileTypes": ["foo"],
                "commentTokens": ["#"],
            }),
        )
        .unwrap();
        define_language(
            &mut state,
            "foo",
            &serde_json::json!({
                "indent": { "tabWidth": 2, "unit": "  " },
            }),
        )
        .unwrap();
        let stored = state.languages.get("foo").unwrap();
        assert_eq!(stored["file-types"], serde_json::json!(["foo"]));
        assert_eq!(stored["comment-tokens"], serde_json::json!(["#"]));
        assert_eq!(stored["indent"]["tab-width"], serde_json::json!(2));
        let loader = build_loader(&state).unwrap();
        let lang = loader
            .language_for_filename(std::path::Path::new("x.foo"))
            .expect("foo language should be detected");
        assert_eq!(loader.language(lang).config().language_id, "foo");
    }
}
