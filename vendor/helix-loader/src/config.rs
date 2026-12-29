use crate::workspace_trust::WorkspaceTrust;

/// Utter does not embed a built-in languages.toml and does not read TOML
/// configuration files. Helix crates still expect this function to exist;
/// return an empty language configuration.
pub fn default_lang_config() -> toml::Value {
    let mut table = toml::map::Map::new();
    table.insert("language".to_string(), toml::Value::Array(Vec::new()));
    table.insert(
        "language-server".to_string(),
        toml::Value::Table(Default::default()),
    );
    table.insert("grammar".to_string(), toml::Value::Array(Vec::new()));
    toml::Value::Table(table)
}

/// Utter has no TOML `languages.toml` configuration files.
pub fn user_lang_config(_trust: &WorkspaceTrust) -> Result<toml::Value, toml::de::Error> {
    Ok(default_lang_config())
}
