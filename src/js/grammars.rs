use helix_loader::grammar::GrammarSource;
use serde_json::{Map, Value as JsonValue};

use super::ConfigState;

pub(crate) fn define_grammar(
    state: &mut ConfigState,
    name: &str,
    definition: &JsonValue,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("grammar id must not be empty".to_string());
    }
    if name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return Err(format!("invalid grammar id '{name}'"));
    }

    let definition = definition
        .as_object()
        .ok_or_else(|| format!("grammar '{name}' definition must be an object"))?;
    let source = definition
        .get("source")
        .ok_or_else(|| format!("grammar '{name}' must define a source"))?;
    let source = source
        .as_object()
        .ok_or_else(|| format!("grammar '{name}' source must be an object"))?;

    for key in source.keys() {
        if !matches!(key.as_str(), "git" | "rev" | "subpath" | "path") {
            return Err(format!("grammar '{name}' has unknown source field '{key}'"));
        }
    }

    let normalized_source = if source.contains_key("path") {
        if source.contains_key("git")
            || source.contains_key("rev")
            || source.contains_key("subpath")
        {
            return Err(format!(
                "grammar '{name}' source must use either 'path' or 'git'/'rev'"
            ));
        }
        let path = source
            .get("path")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("grammar '{name}' source.path must be a string"))?;
        if path.is_empty() {
            return Err(format!("grammar '{name}' source.path must not be empty"));
        }
        let mut out = Map::new();
        out.insert("path".to_string(), JsonValue::String(path.to_string()));
        JsonValue::Object(out)
    } else {
        let git = source
            .get("git")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("grammar '{name}' source.git must be a string"))?;
        if git.is_empty() {
            return Err(format!("grammar '{name}' source.git must not be empty"));
        }
        let rev = source
            .get("rev")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("grammar '{name}' source.rev must be a string"))?;
        if rev.is_empty() {
            return Err(format!("grammar '{name}' source.rev must not be empty"));
        }
        let mut out = Map::new();
        out.insert("git".to_string(), JsonValue::String(git.to_string()));
        out.insert("rev".to_string(), JsonValue::String(rev.to_string()));
        if let Some(subpath) = source.get("subpath") {
            let subpath = subpath
                .as_str()
                .ok_or_else(|| format!("grammar '{name}' source.subpath must be a string"))?;
            out.insert(
                "subpath".to_string(),
                JsonValue::String(subpath.to_string()),
            );
        }
        JsonValue::Object(out)
    };

    // Validate the exact shape accepted by helix-loader.
    serde_json::from_value::<GrammarSource>(normalized_source.clone())
        .map_err(|err| format!("invalid grammar '{name}' source: {err}"))?;

    let mut definition = Map::new();
    definition.insert("source".to_string(), normalized_source);
    state
        .grammars
        .insert(name.to_string(), JsonValue::Object(definition));
    Ok(())
}

pub(crate) fn build_grammars(state: &ConfigState) -> Result<(), String> {
    let mut names: Vec<String> = state.grammars.keys().cloned().collect();
    names.sort();

    let mut errors = Vec::new();
    let total = names.len();
    if total > 0 {
        eprintln!("[utter] building {total} configured grammar(s)");
    }
    for (index, name) in names.into_iter().enumerate() {
        eprintln!("[utter] grammar '{name}' ({}/{total})", index + 1);
        let definition = &state.grammars[&name];
        let source_value = definition
            .get("source")
            .cloned()
            .ok_or_else(|| format!("grammar '{name}' is missing source"))?;
        let source: GrammarSource = serde_json::from_value(source_value)
            .map_err(|err| format!("invalid grammar '{name}' source: {err}"))?;

        match helix_loader::grammar::ensure_grammar_built(&name, &source) {
            Ok(path) => log::info!("grammar '{name}' ready at {}", path.display()),
            Err(err) => errors.push(format!("grammar '{name}': {err:#}")),
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
