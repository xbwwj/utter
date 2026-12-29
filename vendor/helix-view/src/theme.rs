use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    str,
    sync::LazyLock,
};

use anyhow::{anyhow, Result};
use helix_core::{hashmap, syntax::Highlight};
use helix_loader::merge_toml_values;
use log::warn;
use parking_lot::RwLock;
use serde::{Deserialize, Deserializer};
use toml::{map::Map, Value};

use crate::graphics::UnderlineStyle;
pub use crate::graphics::{Color, Modifier, Style};

const BASE_TRANSPARENT_THEME_NAME: &str = "base_transparent";

pub static BASE_TRANSPARENT_THEME_DATA: LazyLock<Value> = LazyLock::new(|| {
    let bytes = include_bytes!("../base_transparent.toml");
    toml::from_str(str::from_utf8(bytes).unwrap()).expect("Failed to parse base transparent theme")
});

pub static BASE_TRANSPARENT_THEME: LazyLock<Theme> = LazyLock::new(|| Theme {
    name: BASE_TRANSPARENT_THEME_NAME.into(),
    ..Theme::from(BASE_TRANSPARENT_THEME_DATA.clone())
});

/// Themes defined at runtime from JavaScript via `utter.themes.define`.
static REGISTERED_THEMES: LazyLock<RwLock<HashMap<String, Value>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    Dark,
    Light,
}

#[cfg(feature = "term")]
impl From<termina::escape::csi::ThemeMode> for Mode {
    fn from(mode: termina::escape::csi::ThemeMode) -> Self {
        match mode {
            termina::escape::csi::ThemeMode::Dark => Self::Dark,
            termina::escape::csi::ThemeMode::Light => Self::Light,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged, deny_unknown_fields, rename_all = "kebab-case")]
pub enum Config {
    Constant(String),
    Adaptive {
        light: String,
        dark: String,
        /// A theme to choose when the terminal did not declare either light or dark mode.
        /// When not specified the dark theme is preferred.
        fallback: Option<String>,
    },
}

impl Config {
    pub fn choose(&self, preference: Option<Mode>) -> &str {
        match self {
            Config::Constant(theme) => theme,
            Config::Adaptive {
                light,
                dark,
                fallback,
            } => match preference {
                Some(Mode::Light) => light,
                Some(Mode::Dark) => dark,
                None => fallback.as_ref().unwrap_or(dark),
            },
        }
    }

    pub fn is_adaptive(&self) -> bool {
        matches!(self, Self::Adaptive { .. })
    }
}

/// Theme loader for the single built-in theme and JS-registered themes.
///
/// Filesystem theme directories are intentionally ignored. Utter embeds only
/// `base_transparent`; all other themes are registered from JavaScript.
#[derive(Clone, Debug, Default)]
pub struct Loader;

impl Loader {
    pub fn new(_dirs: &[PathBuf]) -> Self {
        Self
    }

    pub fn load(&self, name: &str) -> Result<Theme> {
        let (theme, warnings) = self.load_with_warnings(name)?;

        for warning in warnings {
            warn!("Theme '{}': {}", name, warning);
        }

        Ok(theme)
    }

    pub fn load_with_warnings(&self, name: &str) -> Result<(Theme, Vec<String>)> {
        if name == BASE_TRANSPARENT_THEME_NAME {
            return Ok((self.default(), Vec::new()));
        }

        let value = load_registered_theme_value(name, &mut HashSet::new())?;
        let (theme, warnings) = Theme::from_toml(value);
        let theme = Theme {
            name: name.into(),
            ..theme
        };
        Ok((theme, warnings))
    }

    pub fn default_theme(&self, _true_color: bool) -> Theme {
        self.default()
    }

    /// Returns the single built-in theme.
    pub fn default(&self) -> Theme {
        BASE_TRANSPARENT_THEME.clone()
    }

    pub fn base_transparent(&self) -> Theme {
        BASE_TRANSPARENT_THEME.clone()
    }
}

fn load_registered_theme_value(name: &str, visited: &mut HashSet<String>) -> Result<Value> {
    if name == BASE_TRANSPARENT_THEME_NAME {
        return Ok(BASE_TRANSPARENT_THEME_DATA.clone());
    }

    if !visited.insert(name.to_string()) {
        return Err(anyhow!("Cycle found in inheriting: {name}"));
    }

    let result = (|| {
        let theme_toml = REGISTERED_THEMES
            .read()
            .get(name)
            .cloned()
            .ok_or_else(|| anyhow!("Unknown theme: {name}"))?;

        let Some(parent_theme_name) = theme_toml.get("inherits").cloned() else {
            return Ok(theme_toml);
        };
        let parent_theme_name = parent_theme_name.as_str().ok_or_else(|| {
            anyhow!("Expected 'inherits' to be a string: {parent_theme_name}")
        })?;
        let parent_theme_toml = load_registered_theme_value(parent_theme_name, visited)?;
        Ok(merge_themes(parent_theme_toml, theme_toml))
    })();

    visited.remove(name);
    result
}

/// Register or replace a JS-defined theme after validating it.
pub fn register_theme(name: String, value: Value) -> Result<()> {
    if name.trim().is_empty() {
        return Err(anyhow!("theme name must not be empty"));
    }
    if name == BASE_TRANSPARENT_THEME_NAME {
        return Err(anyhow!(
            "theme '{BASE_TRANSPARENT_THEME_NAME}' is built-in and cannot be redefined"
        ));
    }
    if !value.is_table() {
        return Err(anyhow!("theme definition must be an object"));
    }

    let previous = REGISTERED_THEMES.write().insert(name.clone(), value);

    let validation = (|| -> Result<()> {
        let merged = load_registered_theme_value(&name, &mut HashSet::new())?;
        let (_theme, warnings) = Theme::from_toml(merged);
        if !warnings.is_empty() {
            return Err(anyhow!("{}", warnings.join("; ")));
        }
        Ok(())
    })();

    if let Err(err) = validation {
        let mut themes = REGISTERED_THEMES.write();
        match previous {
            Some(value) => {
                themes.insert(name, value);
            }
            None => {
                themes.remove(&name);
            }
        }
        return Err(err);
    }

    Ok(())
}

/// Names of all available themes (the single built-in + JS-registered ones).
pub fn theme_names() -> Vec<String> {
    let mut names = vec![BASE_TRANSPARENT_THEME_NAME.to_string()];
    names.extend(REGISTERED_THEMES.read().keys().cloned());
    names.sort();
    names.dedup();
    names
}

// merge one theme into the parent theme
fn merge_themes(parent_theme_toml: Value, theme_toml: Value) -> Value {
    let parent_palette = parent_theme_toml.get("palette");
    let palette = theme_toml.get("palette");

    // handle the table separately since it needs a `merge_depth` of 2
    // this would conflict with the rest of the theme merge strategy
    let palette_values = match (parent_palette, palette) {
        (Some(parent_palette), Some(palette)) => {
            merge_toml_values(parent_palette.clone(), palette.clone(), 2)
        }
        (Some(parent_palette), None) => parent_palette.clone(),
        (None, Some(palette)) => palette.clone(),
        (None, None) => Map::new().into(),
    };

    // add the palette correctly as nested table
    let mut palette = Map::new();
    palette.insert(String::from("palette"), palette_values);

    // merge the theme into the parent theme
    let theme = merge_toml_values(parent_theme_toml, theme_toml, 1);
    // merge the before specially handled palette into the theme
    merge_toml_values(theme, palette.into(), 1)
}

#[derive(Clone, Debug, Default)]
pub struct Theme {
    name: String,

    // UI styles are stored in a HashMap
    styles: HashMap<String, Style>,
    // tree-sitter highlight styles are stored in a Vec to optimize lookups
    scopes: Vec<String>,
    highlights: Vec<Style>,
    /// Reverse map from scope string to its `Highlight` index. `find_highlight_exact`
    /// is called many times per frame, so we optimize lookups.
    scope_index: HashMap<String, Highlight>,
    rainbow_length: usize,
}

/// Highlight indices above this value refer to concrete styles interned at
/// runtime (for example from JS plugin decoration styles) instead of the
/// scopes of a particular theme. Keeping them in a global registry makes the
/// indices independent of theme changes.
const RUNTIME_HIGHLIGHT_START: u32 = 0x8000_0000;

static RUNTIME_STYLES: LazyLock<RwLock<Vec<Style>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

/// Intern a concrete style and return a `Highlight` index that renders it.
/// Identical styles share the same index. The mapping is independent of any
/// theme instance.
pub fn runtime_highlight(style: Style) -> Highlight {
    let mut styles = RUNTIME_STYLES.write();
    if let Some(index) = styles.iter().position(|existing| *existing == style) {
        return Highlight::new(RUNTIME_HIGHLIGHT_START + index as u32);
    }
    let index = styles.len();
    styles.push(style);
    Highlight::new(RUNTIME_HIGHLIGHT_START + index as u32)
}

fn runtime_style(highlight: Highlight) -> Option<Style> {
    let offset = highlight.get().checked_sub(RUNTIME_HIGHLIGHT_START)? as usize;
    RUNTIME_STYLES.read().get(offset).copied()
}

impl From<Value> for Theme {
    fn from(value: Value) -> Self {
        let (theme, warnings) = Theme::from_toml(value);
        for warning in warnings {
            warn!("{}", warning);
        }
        theme
    }
}

impl<'de> Deserialize<'de> for Theme {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let values = Map::<String, Value>::deserialize(deserializer)?;
        let (theme, warnings) = Theme::from_keys(values);
        for warning in warnings {
            warn!("{}", warning);
        }
        Ok(theme)
    }
}

#[allow(clippy::type_complexity)]
fn build_theme_values(
    mut values: Map<String, Value>,
) -> (
    HashMap<String, Style>,
    Vec<String>,
    Vec<Style>,
    usize,
    Vec<String>,
) {
    let mut styles = HashMap::new();
    let mut scopes = Vec::new();
    let mut highlights = Vec::new();
    let mut rainbow_length = 0;

    let mut warnings = Vec::new();

    // TODO: alert user of parsing failures in editor
    let palette = values
        .remove("palette")
        .map(|value| {
            ThemePalette::try_from(value).unwrap_or_else(|err| {
                warnings.push(err);
                ThemePalette::default()
            })
        })
        .unwrap_or_default();
    // remove inherits from value to prevent errors
    let _ = values.remove("inherits");
    styles.reserve(values.len());
    scopes.reserve(values.len());
    highlights.reserve(values.len());

    for (i, style) in values
        .remove("rainbow")
        .and_then(|value| match palette.parse_style_array(value) {
            Ok(styles) => Some(styles),
            Err(err) => {
                warnings.push(err);
                None
            }
        })
        .unwrap_or_else(default_rainbow)
        .into_iter()
        .enumerate()
    {
        let name = format!("rainbow.{i}");
        styles.insert(name.clone(), style);
        scopes.push(name);
        highlights.push(style);
        rainbow_length += 1;
    }

    for (name, style_value) in values {
        let mut style = Style::default();
        if let Err(err) = palette.parse_style(&mut style, style_value) {
            warnings.push(format!("Failed to parse style for key {name:?}. {err}"));
        }

        // these are used both as UI and as highlights
        styles.insert(name.clone(), style);
        scopes.push(name);
        highlights.push(style);
    }

    (styles, scopes, highlights, rainbow_length, warnings)
}

fn default_rainbow() -> Vec<Style> {
    vec![
        Style::default().fg(Color::Red),
        Style::default().fg(Color::Yellow),
        Style::default().fg(Color::Green),
        Style::default().fg(Color::Blue),
        Style::default().fg(Color::Cyan),
        Style::default().fg(Color::Magenta),
    ]
}
impl Theme {
    /// To allow `Highlight` to represent arbitrary RGB colors without turning it into an enum,
    /// we interpret the last 256^3 numbers as RGB.
    const RGB_START: u32 = (u32::MAX << (8 + 8 + 8)) - 1 - (u32::MAX - Highlight::MAX);

    /// Interpret a Highlight with the RGB foreground
    fn decode_rgb_highlight(highlight: Highlight) -> Option<(u8, u8, u8)> {
        (highlight.get() > Self::RGB_START).then(|| {
            let [b, g, r, ..] = (highlight.get() + 1).to_le_bytes();
            (r, g, b)
        })
    }

    /// Create a Highlight that represents an RGB color
    pub fn rgb_highlight(r: u8, g: u8, b: u8) -> Highlight {
        // -1 because highlight is "non-max": u32::MAX is reserved for the null pointer
        // optimization.
        Highlight::new(u32::from_le_bytes([b, g, r, u8::MAX]) - 1)
    }

    #[inline]
    pub fn highlight(&self, highlight: Highlight) -> Style {
        if let Some((red, green, blue)) = Self::decode_rgb_highlight(highlight) {
            Style::new().fg(Color::Rgb(red, green, blue))
        } else if highlight.get() >= RUNTIME_HIGHLIGHT_START {
            runtime_style(highlight).unwrap_or_default()
        } else {
            // A stale index (for example from a theme that has since been
            // replaced) must never panic the renderer.
            self.highlights
                .get(highlight.idx())
                .copied()
                .unwrap_or_default()
        }
    }

    #[inline]
    pub fn scope(&self, highlight: Highlight) -> &str {
        self.scopes
            .get(highlight.idx())
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn get(&self, scope: &str) -> Style {
        self.try_get(scope).unwrap_or_default()
    }

    /// Get the style of a scope, falling back to dot separated broader
    /// scopes. For example if `ui.text.focus` is not defined in the theme,
    /// `ui.text` is tried and then `ui` is tried.
    pub fn try_get(&self, scope: &str) -> Option<Style> {
        std::iter::successors(Some(scope), |s| Some(s.rsplit_once('.')?.0))
            .find_map(|s| self.styles.get(s).copied())
    }

    /// Get the style of a scope, without falling back to dot separated broader
    /// scopes. For example if `ui.text.focus` is not defined in the theme, it
    /// will return `None`, even if `ui.text` is.
    pub fn try_get_exact(&self, scope: &str) -> Option<Style> {
        self.styles.get(scope).copied()
    }

    #[inline]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    pub fn find_highlight_exact(&self, scope: &str) -> Option<Highlight> {
        self.scope_index.get(scope).copied()
    }

    pub fn find_highlight(&self, mut scope: &str) -> Option<Highlight> {
        loop {
            if let Some(highlight) = self.find_highlight_exact(scope) {
                return Some(highlight);
            }
            if let Some(new_end) = scope.rfind('.') {
                scope = &scope[..new_end];
            } else {
                return None;
            }
        }
    }

    pub fn is_16_color(&self) -> bool {
        self.styles.iter().all(|(_, style)| {
            [style.fg, style.bg]
                .into_iter()
                .all(|color| !matches!(color, Some(Color::Rgb(..))))
        })
    }

    pub fn rainbow_length(&self) -> usize {
        self.rainbow_length
    }

    fn from_toml(value: Value) -> (Self, Vec<String>) {
        if let Value::Table(table) = value {
            Theme::from_keys(table)
        } else {
            warn!("Expected theme TOML value to be a table, found {:?}", value);
            Default::default()
        }
    }

    fn from_keys(toml_keys: Map<String, Value>) -> (Self, Vec<String>) {
        let (styles, scopes, highlights, rainbow_length, load_errors) =
            build_theme_values(toml_keys);

        let scope_index = scopes
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), Highlight::new(i as u32)))
            .collect();

        let theme = Self {
            styles,
            scopes,
            highlights,
            scope_index,
            rainbow_length,
            ..Default::default()
        };
        (theme, load_errors)
    }
}

/// Parse a single theme style value (theme TOML syntax: `{ fg = <color>, bg = <color>,
/// modifiers = [...] }` or a bare color) using the default palette.
pub fn parse_style_value(value: Value) -> Result<Style, String> {
    let palette = ThemePalette::default();
    let mut style = Style::default();
    palette.parse_style(&mut style, value)?;
    Ok(style)
}

struct ThemePalette {
    palette: HashMap<String, Color>,
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self {
            palette: hashmap! {
                "default".to_string() => Color::Reset,
                "black".to_string() => Color::Black,
                "red".to_string() => Color::Red,
                "green".to_string() => Color::Green,
                "yellow".to_string() => Color::Yellow,
                "blue".to_string() => Color::Blue,
                "magenta".to_string() => Color::Magenta,
                "cyan".to_string() => Color::Cyan,
                "gray".to_string() => Color::Gray,
                "light-red".to_string() => Color::LightRed,
                "light-green".to_string() => Color::LightGreen,
                "light-yellow".to_string() => Color::LightYellow,
                "light-blue".to_string() => Color::LightBlue,
                "light-magenta".to_string() => Color::LightMagenta,
                "light-cyan".to_string() => Color::LightCyan,
                "light-gray".to_string() => Color::LightGray,
                "white".to_string() => Color::White,
            },
        }
    }
}

impl ThemePalette {
    pub fn new(palette: HashMap<String, Color>) -> Self {
        let ThemePalette {
            palette: mut default,
        } = ThemePalette::default();

        default.extend(palette);
        Self { palette: default }
    }

    pub fn string_to_rgb(s: &str) -> Result<Color, String> {
        if s.starts_with('#') {
            Color::from_hex(s).map_err(|e| format!("{e}: {s}"))
        } else {
            Self::ansi_string_to_rgb(s)
        }
    }

    fn ansi_string_to_rgb(s: &str) -> Result<Color, String> {
        if let Ok(index) = s.parse::<u8>() {
            return Ok(Color::Indexed(index));
        }
        Err(format!("Malformed ANSI: {}", s))
    }

    fn parse_value_as_str(value: &Value) -> Result<&str, String> {
        value
            .as_str()
            .ok_or(format!("Unrecognized value: {}", value))
    }

    pub fn parse_color(&self, value: Value) -> Result<Color, String> {
        let value = Self::parse_value_as_str(&value)?;

        self.palette
            .get(value)
            .copied()
            .ok_or("")
            .or_else(|_| Self::string_to_rgb(value))
    }

    pub fn parse_modifier(value: &Value) -> Result<Modifier, String> {
        value
            .as_str()
            .and_then(|s| s.parse().ok())
            .ok_or(format!("Invalid modifier: {}", value))
    }

    pub fn parse_underline_style(value: &Value) -> Result<UnderlineStyle, String> {
        value
            .as_str()
            .and_then(|s| s.parse().ok())
            .ok_or(format!("Invalid underline style: {}", value))
    }

    pub fn parse_style(&self, style: &mut Style, value: Value) -> Result<(), String> {
        if let Value::Table(entries) = value {
            for (name, mut value) in entries {
                match name.as_str() {
                    "fg" => *style = style.fg(self.parse_color(value)?),
                    "bg" => *style = style.bg(self.parse_color(value)?),
                    "underline" => {
                        let table = value.as_table_mut().ok_or("Underline must be table")?;
                        if let Some(value) = table.remove("color") {
                            *style = style.underline_color(self.parse_color(value)?);
                        }
                        if let Some(value) = table.remove("style") {
                            *style = style.underline_style(Self::parse_underline_style(&value)?);
                        }

                        if let Some(attr) = table.keys().next() {
                            return Err(format!("Invalid underline attribute: {attr}"));
                        }
                    }
                    "modifiers" => {
                        let modifiers = value.as_array().ok_or("Modifiers should be an array")?;

                        for modifier in modifiers {
                            if modifier.as_str() == Some("underlined") {
                                *style = style.underline_style(UnderlineStyle::Line);
                            } else {
                                *style = style.add_modifier(Self::parse_modifier(modifier)?);
                            }
                        }
                    }
                    _ => return Err(format!("Invalid style attribute: {}", name)),
                }
            }
        } else {
            *style = style.fg(self.parse_color(value)?);
        }
        Ok(())
    }

    fn parse_style_array(&self, value: Value) -> Result<Vec<Style>, String> {
        let mut styles = Vec::new();

        for v in value
            .as_array()
            .ok_or_else(|| format!("Could not parse value as an array: '{value}'"))?
        {
            let mut style = Style::default();
            self.parse_style(&mut style, v.clone())?;
            styles.push(style);
        }

        Ok(styles)
    }
}

impl TryFrom<Value> for ThemePalette {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        let map = match value {
            Value::Table(entries) => entries,
            _ => return Ok(Self::default()),
        };

        let mut palette = HashMap::with_capacity(map.len());
        for (name, value) in map {
            let value = Self::parse_value_as_str(&value)?;
            let color = Self::string_to_rgb(value)?;
            palette.insert(name, color);
        }

        Ok(Self::new(palette))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_style_string() {
        let fg = Value::String("#ffffff".to_string());

        let mut style = Style::default();
        let palette = ThemePalette::default();
        palette.parse_style(&mut style, fg).unwrap();

        assert_eq!(style, Style::default().fg(Color::Rgb(255, 255, 255)));
    }

    #[test]
    fn test_palette() {
        use helix_core::hashmap;
        let fg = Value::String("my_color".to_string());

        let mut style = Style::default();
        let palette =
            ThemePalette::new(hashmap! { "my_color".to_string() => Color::Rgb(255, 255, 255) });
        palette.parse_style(&mut style, fg).unwrap();

        assert_eq!(style, Style::default().fg(Color::Rgb(255, 255, 255)));
    }

    #[test]
    fn test_parse_style_table() {
        let table = toml::toml! {
            "keyword" = {
                fg = "#ffffff",
                bg = "#000000",
                modifiers = ["bold"],
            }
        };

        let mut style = Style::default();
        let palette = ThemePalette::default();
        for (_name, value) in table {
            palette.parse_style(&mut style, value).unwrap();
        }

        assert_eq!(
            style,
            Style::default()
                .fg(Color::Rgb(255, 255, 255))
                .bg(Color::Rgb(0, 0, 0))
                .add_modifier(Modifier::BOLD)
        );
    }

    // tests for parsing an RGB `Highlight`

    #[test]
    fn convert_to_and_from() {
        let (r, g, b) = (0xFF, 0xFE, 0xFA);
        let highlight = Theme::rgb_highlight(r, g, b);
        assert_eq!(Theme::decode_rgb_highlight(highlight), Some((r, g, b)));
    }

    /// make sure we can store all the colors at the end
    #[test]
    fn full_numeric_range() {
        assert_eq!(Highlight::MAX - Theme::RGB_START, 256_u32.pow(3));
    }

    #[test]
    fn retrieve_color() {
        // color in the middle
        let (r, g, b) = (0x14, 0xAA, 0xF7);
        assert_eq!(
            Theme::default().highlight(Theme::rgb_highlight(r, g, b)),
            Style::new().fg(Color::Rgb(r, g, b))
        );
        // pure black
        let (r, g, b) = (0x00, 0x00, 0x00);
        assert_eq!(
            Theme::default().highlight(Theme::rgb_highlight(r, g, b)),
            Style::new().fg(Color::Rgb(r, g, b))
        );
        // pure white
        let (r, g, b) = (0xff, 0xff, 0xff);
        assert_eq!(
            Theme::default().highlight(Theme::rgb_highlight(r, g, b)),
            Style::new().fg(Color::Rgb(r, g, b))
        );
    }

    #[test]
    #[should_panic(expected = "index out of bounds: the len is 0 but the index is 4278190078")]
    fn out_of_bounds() {
        let highlight = Highlight::new(Theme::rgb_highlight(0, 0, 0).get() - 1);
        Theme::default().highlight(highlight);
    }
}
