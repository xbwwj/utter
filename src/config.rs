use std::path::PathBuf;

/// Default user configuration file: `$XDG_CONFIG_HOME/utter/init.js`
/// with fallback to `~/.config/utter/init.js`.
pub fn default_config_file() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("utter").join("init.js");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".config")
                .join("utter")
                .join("init.js");
        }
    }
    PathBuf::from("init.js")
}

pub fn config_file(explicit: Option<&std::path::Path>) -> PathBuf {
    explicit
        .map(PathBuf::from)
        .unwrap_or_else(default_config_file)
}
