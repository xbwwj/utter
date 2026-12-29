use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use rquickjs::loader::{ImportAttributes, Loader as JsLoader, Resolver};
use rquickjs::{CaughtError, Ctx, Error, Module, Result as JsResult};

/// ES module resolver supporting local files and http(s) URLs.
#[derive(Debug, Default)]
pub(crate) struct UtterResolver;

impl Resolver for UtterResolver {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> JsResult<String> {
        if name.starts_with("https://") || name.starts_with("http://") {
            return Ok(name.to_string());
        }

        if name.starts_with("file://") {
            let url = url::Url::parse(name).map_err(|err| {
                Error::new_resolving_message(base, name, format!("invalid file URL: {err}"))
            })?;
            let path = url
                .to_file_path()
                .map_err(|_| Error::new_resolving_message(base, name, "invalid file URL path"))?;
            return Ok(normalize_path(&path).to_string_lossy().into_owned());
        }

        if base.starts_with("https://") || base.starts_with("http://") {
            let base_url = url::Url::parse(base).map_err(|err| {
                Error::new_resolving_message(base, name, format!("invalid base URL: {err}"))
            })?;
            let joined = base_url.join(name).map_err(|err| {
                Error::new_resolving_message(base, name, format!("failed to resolve URL: {err}"))
            })?;
            return Ok(joined.to_string());
        }

        let base_path = Path::new(base);
        let joined = if name.starts_with('/') {
            PathBuf::from(name)
        } else {
            base_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(name)
        };
        Ok(normalize_path(&joined).to_string_lossy().into_owned())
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

/// Module loader for local files and blocking HTTP(S) fetches.
pub(crate) struct UtterModuleLoader {
    agent: ureq::Agent,
    cache: HashMap<String, String>,
}

impl UtterModuleLoader {
    pub(crate) fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .build();
        let agent: ureq::Agent = config.into();
        Self {
            agent,
            cache: HashMap::new(),
        }
    }

    fn load_source(&mut self, name: &str) -> Result<String, String> {
        if let Some(source) = self.cache.get(name) {
            return Ok(source.clone());
        }

        let source = if name.starts_with("https://") || name.starts_with("http://") {
            let mut response = self
                .agent
                .get(name)
                .call()
                .map_err(|err| format!("failed to fetch {name}: {err}"))?;
            response
                .body_mut()
                .read_to_string()
                .map_err(|err| format!("failed to read {name}: {err}"))?
        } else {
            std::fs::read_to_string(name)
                .map_err(|err| format!("failed to read local module {name}: {err}"))?
        };

        self.cache.insert(name.to_string(), source.clone());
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
        let source = self
            .load_source(name)
            .map_err(|message| Error::new_loading_message(name, message))?;
        Module::declare(ctx.clone(), name, source)
    }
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
