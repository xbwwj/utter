use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rquickjs::loader::{ImportAttributes, Loader as JsLoader, Resolver};
use rquickjs::{CaughtError, Ctx, Error, Module, Result as JsResult};
use serde_json::json;
use sha2::{Digest, Sha256};

const TYPE_SEPARATOR: &str = "\u{1f}utter-type=";

/// ES module resolver supporting local files, http(s) URLs and `gh:` GitHub
/// shorthand imports.
#[derive(Debug, Default)]
pub(crate) struct UtterResolver;

/// Resolve `gh:<owner>/<repo>[@<ref>]/<path>` to a raw GitHub URL.
///
/// Omitting `@<ref>` uses the repository's default branch via `HEAD`.
fn resolve_gh_import(spec: &str) -> Result<String, String> {
    let segments: Vec<&str> = spec.split('/').collect();
    if segments.len() < 3 || segments.iter().any(|segment| segment.is_empty()) {
        return Err(
            "invalid gh: import (expected gh:<owner>/<repo>[@<ref>]/<path>)".to_string(),
        );
    }

    let owner = segments[0];
    let (repo, reference) = match segments[1].split_once('@') {
        Some((repo, reference)) => {
            if repo.is_empty() || reference.is_empty() || reference.contains('@') {
                return Err(
                    "invalid gh: import ref (expected gh:<owner>/<repo>[@<ref>]/<path>)"
                        .to_string(),
                );
            }
            (repo, reference)
        }
        None => (segments[1], "HEAD"),
    };
    if owner.contains('@') {
        return Err(
            "invalid gh: import owner (expected gh:<owner>/<repo>[@<ref>]/<path>)".to_string(),
        );
    }

    let path = segments[2..].join("/");
    Ok(format!(
        "https://raw.githubusercontent.com/{owner}/{repo}/{reference}/{path}"
    ))
}

impl Resolver for UtterResolver {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        attributes: Option<ImportAttributes<'js>>,
    ) -> JsResult<String> {
        let module_type = attributes
            .as_ref()
            .and_then(|attributes| attributes.get_type().ok().flatten());

        let resolved = if let Some(spec) = name.strip_prefix("gh:") {
            resolve_gh_import(spec)
                .map_err(|message| Error::new_resolving_message(base, name, message))?
        } else if name.starts_with("https://") || name.starts_with("http://") {
            name.to_string()
        } else if name.starts_with("file://") {
            let url = url::Url::parse(name).map_err(|err| {
                Error::new_resolving_message(base, name, format!("invalid file URL: {err}"))
            })?;
            let path = url
                .to_file_path()
                .map_err(|_| Error::new_resolving_message(base, name, "invalid file URL path"))?;
            normalize_path(&path).to_string_lossy().into_owned()
        } else if base.starts_with("https://") || base.starts_with("http://") {
            let base_url = url::Url::parse(base).map_err(|err| {
                Error::new_resolving_message(base, name, format!("invalid base URL: {err}"))
            })?;
            let joined = base_url.join(name).map_err(|err| {
                Error::new_resolving_message(base, name, format!("failed to resolve URL: {err}"))
            })?;
            joined.to_string()
        } else {
            let base_path = Path::new(base);
            let joined = if name.starts_with('/') {
                PathBuf::from(name)
            } else {
                base_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(name)
            };
            normalize_path(&joined).to_string_lossy().into_owned()
        };

        match module_type.as_deref() {
            None => Ok(resolved),
            Some("text") => Ok(format!("{resolved}{TYPE_SEPARATOR}text")),
            Some(other) => Err(Error::new_resolving_message(
                base,
                name,
                format!("unsupported import attribute type '{other}' (expected 'text')"),
            )),
        }
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            component => out.push(component.as_os_str()),
        }
    }
    out
}

fn split_module_name(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once(TYPE_SEPARATOR) {
        Some((base, module_type)) => (base, Some(module_type)),
        None => (name, None),
    }
}

/// Module loader for local files and blocking HTTP(S) fetches with a disk cache.
pub(crate) struct UtterModuleLoader {
    agent: ureq::Agent,
    cache: HashMap<String, String>,
    force_reload: bool,
}

impl UtterModuleLoader {
    pub(crate) fn new(force_reload: bool) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .build();
        let agent: ureq::Agent = config.into();
        Self {
            agent,
            cache: HashMap::new(),
            force_reload,
        }
    }

    fn load_source(&mut self, name: &str) -> Result<String, String> {
        if let Some(source) = self.cache.get(name) {
            return Ok(source.clone());
        }

        let source = if name.starts_with("https://") || name.starts_with("http://") {
            self.load_remote(name)?
        } else {
            std::fs::read_to_string(name)
                .map_err(|err| format!("failed to read local module {name}: {err}"))?
        };

        self.cache.insert(name.to_string(), source.clone());
        Ok(source)
    }

    fn load_remote(&mut self, url: &str) -> Result<String, String> {
        let parsed =
            url::Url::parse(url).map_err(|err| format!("invalid module URL {url}: {err}"))?;
        let reload = self.force_reload
            || std::env::var("UTTER_RELOAD")
                .map(|value| !value.is_empty() && value != "0")
                .unwrap_or(false);

        if !reload
            && let Some(source) = read_disk_cache(&parsed)
        {
            return Ok(source);
        }

        eprintln!("[utter] fetching {url}");
        let mut response = self
            .agent
            .get(url)
            .call()
            .map_err(|err| format!("failed to fetch {url}: {err}"))?;
        let source = response
            .body_mut()
            .read_to_string()
            .map_err(|err| format!("failed to read {url}: {err}"))?;
        eprintln!("[utter] fetched {url} ({} bytes)", source.len());

        if let Err(err) = write_disk_cache(&parsed, &source) {
            log::warn!("failed to cache module {url}: {err}");
        }
        Ok(source)
    }
}

impl JsLoader for UtterModuleLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> JsResult<Module<'js>> {
        let (base_name, module_type) = split_module_name(name);
        let source = self
            .load_source(base_name)
            .map_err(|message| Error::new_loading_message(name, message))?;

        match module_type {
            None => Module::declare(ctx.clone(), name, source),
            Some("text") => {
                let escaped = serde_json::to_string(&source)
                    .map_err(|err| Error::new_loading_message(name, err.to_string()))?;
                let module_source =
                    format!("const text = {escaped};\nexport default text;\nexport {{ text }};\n");
                Module::declare(ctx.clone(), name, module_source)
            }
            Some(other) => Err(Error::new_loading_message(
                name,
                format!("unsupported module type '{other}'"),
            )),
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn cache_root() -> PathBuf {
    helix_loader::cache_dir()
}

pub(crate) fn disk_cache_paths(url: &url::Url) -> Result<(PathBuf, PathBuf), String> {
    let scheme = url.scheme();
    let host = url
        .host_str()
        .ok_or_else(|| "URL has no host".to_string())?;
    let host_component = match url.port() {
        Some(port) => format!("{host}-{port}"),
        None => host.to_string(),
    };

    let mut relative = PathBuf::from("deps").join(scheme).join(host_component);
    let mut segments: Vec<String> = url
        .path_segments()
        .map(|segments| {
            segments
                .filter(|segment| !segment.is_empty())
                .map(|segment| segment.to_string())
                .collect()
        })
        .unwrap_or_default();

    if segments.is_empty() {
        segments.push("index.js".to_string());
    }
    for segment in &segments {
        let safe = sanitize_component(segment);
        if safe.is_empty() || safe == "." || safe == ".." {
            return Err(format!("invalid URL path segment '{segment}'"));
        }
        relative.push(safe);
    }

    if url.query().is_some() || url.fragment().is_some() {
        let hash = sha256_hex(url.as_str().as_bytes());
        let suffix = format!(".h{}", &hash[..8]);
        if let Some(last) = relative.file_name().and_then(|name| name.to_str()) {
            let new_name = format!("{last}{suffix}");
            relative.set_file_name(new_name);
        }
    }

    let source_path = cache_root().join(&relative);
    let meta_name = format!(
        "{}.meta.json",
        source_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("module")
    );
    let meta_path = source_path.with_file_name(meta_name);
    Ok((source_path, meta_path))
}

fn sanitize_component(component: &str) -> String {
    component
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '@' | '+' | '~') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn read_disk_cache(url: &url::Url) -> Option<String> {
    let (source_path, meta_path) = disk_cache_paths(url).ok()?;
    let source = std::fs::read_to_string(&source_path).ok()?;
    let meta_text = std::fs::read_to_string(&meta_path).ok()?;
    let meta: serde_json::Value = serde_json::from_str(&meta_text).ok()?;
    if meta.get("url")?.as_str()? != url.as_str() {
        return None;
    }
    if meta.get("sha256")?.as_str()? != sha256_hex(source.as_bytes()) {
        return None;
    }
    Some(source)
}

fn write_disk_cache(url: &url::Url, source: &str) -> Result<(), String> {
    let (source_path, meta_path) = disk_cache_paths(url)?;
    for path in [&source_path, &meta_path] {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create cache dir {}: {err}", parent.display()))?;
        }
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let meta = json!({
        "url": url.as_str(),
        "sha256": sha256_hex(source.as_bytes()),
        "fetchedAt": now,
    });
    let meta_text = serde_json::to_string_pretty(&meta)
        .map_err(|err| format!("failed to serialize cache metadata: {err}"))?;

    let pid = std::process::id();
    let source_tmp = source_path.with_file_name(format!(
        "{}.tmp-{pid}",
        source_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("module")
    ));
    let meta_tmp = meta_path.with_file_name(format!(
        "{}.tmp-{pid}",
        meta_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("module")
    ));

    std::fs::write(&source_tmp, source)
        .map_err(|err| format!("failed to write {}: {err}", source_tmp.display()))?;
    std::fs::rename(&source_tmp, &source_path)
        .map_err(|err| format!("failed to rename {}: {err}", source_path.display()))?;

    std::fs::write(&meta_tmp, meta_text)
        .map_err(|err| format!("failed to write {}: {err}", meta_tmp.display()))?;
    std::fs::rename(&meta_tmp, &meta_path)
        .map_err(|err| format!("failed to rename {}: {err}", meta_path.display()))?;
    Ok(())
}

pub(crate) fn evaluate_module<'js>(
    ctx: &Ctx<'js>,
    name: &str,
    source: String,
) -> Result<(), CaughtError<'js>> {
    let promise = Module::evaluate(ctx.clone(), name.to_string(), source)
        .map_err(|err| CaughtError::from_error(ctx, err))?;
    promise
        .finish::<()>()
        .map_err(|err| CaughtError::from_error(ctx, err))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gh_imports_resolve_to_raw_github_urls() {
        assert_eq!(
            resolve_gh_import("xbwwj/utter@main/exts/languages/javascript.js").unwrap(),
            "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/javascript.js"
        );
        assert_eq!(
            resolve_gh_import("tree-sitter/tree-sitter-javascript@58404d8cf191d69f2674a8fd507bd5776f46cb11/queries/highlights.scm").unwrap(),
            "https://raw.githubusercontent.com/tree-sitter/tree-sitter-javascript/58404d8cf191d69f2674a8fd507bd5776f46cb11/queries/highlights.scm"
        );
        assert_eq!(
            resolve_gh_import("xbwwj/utter/examples/languages/foo.js").unwrap(),
            "https://raw.githubusercontent.com/xbwwj/utter/HEAD/examples/languages/foo.js"
        );

        assert!(resolve_gh_import("xbwwj/utter").is_err());
        assert!(resolve_gh_import("xbwwj//main/foo.js").is_err());
        assert!(resolve_gh_import("xbwwj/utter@/foo.js").is_err());
        assert!(resolve_gh_import("xbwwj/utter@main@bad/foo.js").is_err());
    }

    #[test]
    fn disk_cache_paths_follow_deno_style_layout() {
        let root = cache_root();
        let url =
            url::Url::parse("https://raw.githubusercontent.com/owner/repo/main/languages/rust.js")
                .unwrap();
        let (source, meta) = disk_cache_paths(&url).unwrap();
        assert!(
            meta.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with(".meta.json")
        );
        assert!(
            source.starts_with(
                root.join("deps")
                    .join("https")
                    .join("raw.githubusercontent.com")
            )
        );
        assert!(source.ends_with("owner/repo/main/languages/rust.js"));
        assert!(meta.to_string_lossy().contains("rust.js.meta.json"));
    }

    #[test]
    fn disk_cache_rejects_corrupted_content() {
        let unique = format!("{}-{}", std::process::id(), sha256_hex(b"cache-test"));
        let url =
            url::Url::parse(&format!("http://127.0.0.1/cache-test/{unique}/module.js")).unwrap();
        write_disk_cache(&url, "export default 1;").unwrap();
        assert_eq!(read_disk_cache(&url).as_deref(), Some("export default 1;"));

        let (source_path, _) = disk_cache_paths(&url).unwrap();
        std::fs::write(&source_path, "corrupted").unwrap();
        assert!(read_disk_cache(&url).is_none());

        let (source_path, meta_path) = disk_cache_paths(&url).unwrap();
        let _ = std::fs::remove_file(source_path);
        let _ = std::fs::remove_file(meta_path);
    }
}
