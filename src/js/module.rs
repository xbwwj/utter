use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rquickjs::loader::{ImportAttributes, Loader as JsLoader, Resolver};
use rquickjs::{CaughtError, Ctx, Error, Module, Result as JsResult};
use serde_json::json;
use sha2::{Digest, Sha256};

const TYPE_SEPARATOR: &str = "\u{1f}utter-type=";

/// ES module resolver supporting local files, http(s) URLs and `gh:` GitHub
/// shorthand imports.
pub(crate) struct UtterResolver {
    force_reload: bool,
    /// `owner/repo@ref` -> cached checkout root, or `None` when the git
    /// checkout failed and imports for this repo should fall back to raw URLs.
    gh_checkouts: HashMap<String, Option<PathBuf>>,
}

struct GhSpec {
    owner: String,
    repo: String,
    reference: String,
    path: String,
}

impl GhSpec {
    fn raw_url(&self) -> String {
        format!(
            "https://raw.githubusercontent.com/{}/{}/{}/{}",
            self.owner, self.repo, self.reference, self.path
        )
    }

    fn cache_key(&self) -> String {
        format!("{}/{}@{}", self.owner, self.repo, self.reference)
    }
}

/// Parse `gh:<owner>/<repo>[@<ref>]/<path>`.
///
/// Omitting `@<ref>` uses the repository's default branch via `HEAD`.
fn parse_gh_import(spec: &str) -> Result<GhSpec, String> {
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
    if matches!(owner, "." | "..") || matches!(repo, "." | "..") {
        return Err(
            "invalid gh: import owner or repo (expected gh:<owner>/<repo>[@<ref>]/<path>)"
                .to_string(),
        );
    }
    if matches!(reference, "." | "..") || reference.starts_with('-') {
        return Err(
            "invalid gh: import ref (expected gh:<owner>/<repo>[@<ref>]/<path>)".to_string(),
        );
    }
    if segments[2..]
        .iter()
        .any(|segment| matches!(*segment, "." | "..") || segment.contains('\\'))
    {
        return Err(
            "invalid gh: import path (expected gh:<owner>/<repo>[@<ref>]/<path>)".to_string(),
        );
    }

    Ok(GhSpec {
        owner: owner.to_string(),
        repo: repo.to_string(),
        reference: reference.to_string(),
        path: segments[2..].join("/"),
    })
}

/// Resolve `gh:<owner>/<repo>[@<ref>]/<path>` to a raw GitHub URL.
///
/// This is used for the fallback path when git checkout is unavailable.
#[cfg(test)]
fn resolve_gh_import(spec: &str) -> Result<String, String> {
    Ok(parse_gh_import(spec)?.raw_url())
}

fn git_command(cwd: Option<&Path>) -> Command {
    let mut cmd = Command::new("git");
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    cmd
}

fn run_git(mut cmd: Command, label: &str) -> Result<String, String> {
    let output = cmd
        .output()
        .map_err(|err| format!("failed to run git {label}: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = stderr.trim();
        return Err(if stderr.is_empty() {
            format!("git {label} failed")
        } else {
            format!("git {label} failed: {stderr}")
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn gh_cache_dir(spec: &GhSpec) -> Result<PathBuf, String> {
    let owner = sanitize_component(&spec.owner);
    let repo = sanitize_component(&spec.repo);
    let reference = sanitize_component(&spec.reference);
    for (label, value) in [("owner", &owner), ("repo", &repo), ("ref", &reference)] {
        if value.is_empty() || matches!(value.as_str(), "." | "..") {
            return Err(format!("invalid gh: import {label}"));
        }
    }
    Ok(cache_root()
        .join("git")
        .join(owner)
        .join(repo)
        .join(reference))
}

fn git_ref_name(reference: &str) -> String {
    reference.replace("%2F", "/").replace("%2f", "/")
}

fn clone_gh_repo(spec: &GhSpec, repo_dir: &Path) -> Result<(), String> {
    let url = format!("https://github.com/{}/{}.git", spec.owner, spec.repo);
    if spec.reference == "HEAD" {
        let mut cmd = git_command(None);
        cmd.args([
            "clone",
            "--depth",
            "1",
            "--single-branch",
            "--no-tags",
            "--quiet",
        ])
        .arg(&url)
        .arg(repo_dir);
        run_git(cmd, "clone")?;
        return Ok(());
    }

    std::fs::create_dir_all(repo_dir)
        .map_err(|err| format!("failed to create {}: {err}", repo_dir.display()))?;
    let mut cmd = git_command(Some(repo_dir));
    cmd.args(["init", "--quiet"]);
    run_git(cmd, "init")?;
    let mut cmd = git_command(Some(repo_dir));
    cmd.args(["remote", "add", "origin"]).arg(&url);
    run_git(cmd, "remote add origin")?;
    let mut cmd = git_command(Some(repo_dir));
    cmd.args(["fetch", "--depth", "1", "--no-tags", "--quiet", "origin"])
        .arg(git_ref_name(&spec.reference));
    run_git(cmd, "fetch")?;
    let mut cmd = git_command(Some(repo_dir));
    cmd.args(["checkout", "--quiet", "--detach", "FETCH_HEAD"]);
    run_git(cmd, "checkout")?;
    Ok(())
}

fn gh_checkout_is_valid(root: &Path, spec: &GhSpec) -> bool {
    let repo_dir = root.join("repo");
    if !repo_dir.join(".git").exists() {
        return false;
    }
    let Ok(meta_text) = std::fs::read_to_string(root.join("meta.json")) else {
        return false;
    };
    let Ok(meta) = serde_json::from_str::<serde_json::Value>(&meta_text) else {
        return false;
    };
    meta.get("owner").and_then(serde_json::Value::as_str) == Some(spec.owner.as_str())
        && meta.get("repo").and_then(serde_json::Value::as_str) == Some(spec.repo.as_str())
        && meta.get("ref").and_then(serde_json::Value::as_str) == Some(spec.reference.as_str())
        && meta
            .get("commit")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|commit| !commit.is_empty())
}

fn ensure_gh_checkout(spec: &GhSpec, force_reload: bool) -> Result<PathBuf, String> {
    let root = gh_cache_dir(spec)?;
    let repo_dir = root.join("repo");
    if !force_reload && gh_checkout_is_valid(&root, spec) {
        return Ok(repo_dir);
    }

    if let Some(parent) = root.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            format!("failed to create gh cache dir {}: {err}", parent.display())
        })?;
    }
    let tmp = root.with_file_name(format!(
        "{}.tmp-{}-{}",
        root.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("gh"),
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&tmp);

    eprintln!(
        "[utter] fetching gh:{}/{}@{} (git)",
        spec.owner, spec.repo, spec.reference
    );
    let result = (|| -> Result<String, String> {
        std::fs::create_dir_all(&tmp)
            .map_err(|err| format!("failed to create {}: {err}", tmp.display()))?;
        let tmp_repo = tmp.join("repo");
        clone_gh_repo(spec, &tmp_repo)?;
        let mut cmd = git_command(Some(&tmp_repo));
        cmd.args(["rev-parse", "HEAD"]);
        let commit = run_git(cmd, "rev-parse HEAD")?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let meta = json!({
            "owner": spec.owner,
            "repo": spec.repo,
            "ref": spec.reference,
            "commit": commit,
            "fetchedAt": now,
        });
        let meta_text = serde_json::to_string_pretty(&meta)
            .map_err(|err| format!("failed to serialize gh cache metadata: {err}"))?;
        std::fs::write(tmp.join("meta.json"), meta_text)
            .map_err(|err| format!("failed to write gh cache metadata: {err}"))?;
        Ok(commit)
    })();

    match result {
        Ok(_) => {
            if root.exists() {
                std::fs::remove_dir_all(&root).map_err(|err| {
                    let _ = std::fs::remove_dir_all(&tmp);
                    format!("failed to replace gh checkout {}: {err}", root.display())
                })?;
            }
            if let Err(err) = std::fs::rename(&tmp, &root) {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(format!(
                    "failed to install gh checkout {}: {err}",
                    root.display()
                ));
            }
            Ok(repo_dir)
        }
        Err(err) => {
            let _ = std::fs::remove_dir_all(&tmp);
            Err(err)
        }
    }
}

impl UtterResolver {
    pub(crate) fn new(force_reload: bool) -> Self {
        Self {
            force_reload,
            gh_checkouts: HashMap::new(),
        }
    }

    fn resolve_gh(&mut self, spec: &str) -> Result<String, String> {
        let parsed = parse_gh_import(spec)?;
        let key = parsed.cache_key();
        if !self.gh_checkouts.contains_key(&key) {
            let checkout = match ensure_gh_checkout(&parsed, self.force_reload) {
                Ok(root) => Some(root),
                Err(err) => {
                    log::warn!(
                        "gh: git checkout failed for {key}, falling back to raw GitHub URL: {err}"
                    );
                    None
                }
            };
            self.gh_checkouts.insert(key.clone(), checkout);
        }

        match self
            .gh_checkouts
            .get(&key)
            .and_then(|checkout| checkout.as_ref())
        {
            Some(root) => {
                let path = root.join(&parsed.path);
                if !path.is_file() {
                    return Err(format!(
                        "path '{}' not found in gh:{}/{}@{}",
                        parsed.path, parsed.owner, parsed.repo, parsed.reference
                    ));
                }
                Ok(path.to_string_lossy().into_owned())
            }
            None => Ok(parsed.raw_url()),
        }
    }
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
            self.resolve_gh(spec)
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
        assert!(resolve_gh_import("xbwwj/utter@main/../secret").is_err());
        assert!(resolve_gh_import("xbwwj/utter@main/foo/./bar").is_err());
        assert!(resolve_gh_import("xbwwj/utter@-bad/foo.js").is_err());
    }

    #[test]
    fn gh_cache_paths_are_sanitized() {
        let spec = parse_gh_import("owner/repo@main/dir/query.scm").unwrap();
        let dir = gh_cache_dir(&spec).unwrap();
        assert!(dir.ends_with("git/owner/repo/main"));
        assert_eq!(git_ref_name("feature%2Ffoo"), "feature/foo");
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
