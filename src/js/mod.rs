pub(crate) mod api;
pub mod config;
pub(crate) mod decorations;
pub(crate) mod grammars;
pub(crate) mod host;
pub(crate) mod languages;
pub(crate) mod module;
#[cfg(test)]
mod tests;

pub use host::JsHost;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rquickjs::context::EvalOptions;
use rquickjs::{CaughtError, Context, Ctx, Function, Object, Runtime, Value};
use serde_json::Value as JsonValue;

const EVAL_TIMEOUT_MS: u64 = 5_000;
const MODULE_EVAL_TIMEOUT_MS: u64 = 30_000;

pub(crate) struct ConfigState {
    pub(crate) patch: JsonValue,
    pub(crate) default_editor: JsonValue,
    pub(crate) keymap_descriptions: HashMap<String, String>,
    pub(crate) languages: HashMap<String, JsonValue>,
    pub(crate) language_order: Vec<String>,
    pub(crate) language_servers: HashMap<String, JsonValue>,
    pub(crate) language_queries: HashMap<String, HashMap<String, String>>,
    pub(crate) grammars: HashMap<String, JsonValue>,
    pub(crate) queries: Vec<decorations::TsQuery>,
}

impl ConfigState {
    pub(crate) fn new() -> Result<Self, String> {
        let default_editor = serde_json::to_value(&helix_term::config::Config::default().editor)
            .map_err(|err| format!("failed to serialize default editor config: {err}"))?;
        Ok(Self {
            patch: JsonValue::Object(Default::default()),
            default_editor,
            keymap_descriptions: HashMap::new(),
            languages: HashMap::new(),
            language_order: Vec::new(),
            language_servers: HashMap::new(),
            language_queries: HashMap::new(),
            grammars: HashMap::new(),
            queries: Vec::new(),
        })
    }
}

pub struct JsEngine {
    // Keep the runtime alive alongside the context.
    _runtime: Runtime,
    context: Context,
    state: Rc<RefCell<ConfigState>>,
    deadline_ms: Arc<AtomicU64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl JsEngine {
    #[cfg(test)]
    pub fn new() -> Result<Self, String> {
        Self::with_reload(false)
    }

    pub fn with_reload(force_reload: bool) -> Result<Self, String> {
        let runtime =
            Runtime::new().map_err(|err| format!("failed to create JS runtime: {err}"))?;
        let deadline_ms = Arc::new(AtomicU64::new(0));

        let handler_deadline = deadline_ms.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let deadline = handler_deadline.load(Ordering::Relaxed);
            deadline != 0 && now_ms() >= deadline
        })));

        runtime.set_loader(
            module::UtterResolver::new(force_reload),
            module::UtterModuleLoader::new(force_reload),
        );
        let context =
            Context::full(&runtime).map_err(|err| format!("failed to create JS context: {err}"))?;
        let state = Rc::new(RefCell::new(ConfigState::new()?));

        context.with(|ctx| -> Result<(), String> {
            api::register(&ctx, state.clone())
                .map_err(|err| format!("failed to register JS API: {err}"))?;
            let mut options = EvalOptions::default();
            options.global = true;
            options.strict = false;
            match ctx.eval_with_options::<Value, _>(api::BOOTSTRAP, options) {
                Ok(_) => Ok(()),
                Err(err) => Err(format_caught(&ctx, CaughtError::from_error(&ctx, err))),
            }
        })?;

        Ok(Self {
            _runtime: runtime,
            context,
            state,
            deadline_ms,
        })
    }

    fn set_deadline(&self) {
        self.set_deadline_for(EVAL_TIMEOUT_MS);
    }

    fn set_deadline_for(&self, timeout_ms: u64) {
        self.deadline_ms
            .store(now_ms().saturating_add(timeout_ms), Ordering::Relaxed);
    }

    fn clear_deadline(&self) {
        self.deadline_ms.store(0, Ordering::Relaxed);
    }

    /// Evaluate the init config as an ES module, allowing `import`/`export`.
    pub fn eval_file(&self, path: &Path) -> Result<(), String> {
        let canonical = std::fs::canonicalize(path)
            .map_err(|err| format!("failed to resolve {}: {err}", path.display()))?;
        let source = std::fs::read_to_string(&canonical)
            .map_err(|err| format!("failed to read {}: {err}", canonical.display()))?;
        let module_name = canonical.to_string_lossy().into_owned();

        self.set_deadline_for(MODULE_EVAL_TIMEOUT_MS);
        let result = self.context.with(|ctx| {
            module::evaluate_module(&ctx, &module_name, source)
                .map_err(|err| format_caught(&ctx, err))
        });
        self.clear_deadline();
        result
    }

    /// Evaluate inline JS and format its return value for the status line.
    pub fn eval_inline(&self, source: &str) -> Result<Option<String>, String> {
        self.set_deadline();
        let result = self.context.with(|ctx| {
            let mut options = EvalOptions::default();
            options.global = true;
            options.strict = false;
            options.filename = Some("<command-line>".to_string());
            match ctx.eval_with_options::<Value, _>(source, options) {
                Ok(value) => format_value(&ctx, value),
                Err(err) => Err(format_caught(&ctx, CaughtError::from_error(&ctx, err))),
            }
        });
        self.clear_deadline();
        result
    }

    pub fn config_patch(&self) -> JsonValue {
        self.state.borrow().patch.clone()
    }

    fn utter_object<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>, String> {
        ctx.globals()
            .get::<_, Object>("utter")
            .map_err(|err| format_caught(ctx, CaughtError::from_error(ctx, err)))
    }

    pub fn has_command(&self, name: &str) -> bool {
        if name == "js" {
            return true;
        }
        let name = name.to_string();
        self.context.with(|ctx| {
            let result: Result<bool, String> = (|| {
                let utter = Self::utter_object(&ctx)?;
                let func: Function = utter
                    .get("__utterHasCommand")
                    .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
                func.call::<_, bool>((name,))
                    .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))
            })();
            result.unwrap_or(false)
        })
    }

    pub fn commands(&self) -> Vec<(String, String)> {
        let mut commands = vec![("js".to_string(), "Evaluate JavaScript".to_string())];
        let user_commands = self.context.with(|ctx| {
            let result: Result<Vec<(String, String)>, String> = (|| {
                let utter = Self::utter_object(&ctx)?;
                let func: Function = utter
                    .get("__utterCommandListJson")
                    .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
                let json: String = func
                    .call(())
                    .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
                serde_json::from_str(&json)
                    .map_err(|err| format!("invalid command list from JS: {err}"))
            })();
            result.unwrap_or_default()
        });
        commands.extend(user_commands);
        commands
    }

    pub fn command_doc(&self, name: &str) -> Option<String> {
        if name == "js" {
            return Some("Evaluate JavaScript".to_string());
        }
        let name = name.to_string();
        self.context.with(|ctx| {
            let result: Result<Option<String>, String> = (|| {
                let utter = Self::utter_object(&ctx)?;
                let func: Function = utter
                    .get("__utterCommandDescription")
                    .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
                func.call::<_, Option<String>>((name,))
                    .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))
            })();
            result.ok().flatten()
        })
    }

    /// Invoke JS render listeners for the current editor state. Called from
    /// the terminal render loop right before a frame is composed. JS is
    /// expected to call `utter.decorations.set(...)` synchronously.
    pub fn run_render_hooks(&self, editor: &mut helix_view::Editor) -> Result<(), String> {
        let ctx_json = render_context(editor)?;
        self.set_deadline();
        let result = self.context.with(|ctx| -> Result<(), String> {
            let func: Function = ctx
                .globals()
                .get("__utterDispatchRender")
                .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
            func.call::<_, ()>((ctx_json,))
                .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))
        });
        self.clear_deadline();
        result
    }

    pub fn build_language_loader(&self) -> Result<helix_core::syntax::Loader, String> {
        languages::build_loader(&self.state.borrow())
    }

    pub fn build_grammars(&self) -> Result<(), String> {
        grammars::build_grammars(&self.state.borrow())
    }

    pub fn keymap_description(&self, binding: &str) -> Option<String> {
        self.state
            .borrow()
            .keymap_descriptions
            .get(binding)
            .cloned()
    }

    /// Call a user-defined JS command `handler({ args })` and format its return value.
    pub fn call_command(&self, name: &str, args: &str) -> Result<Option<String>, String> {
        let name = name.to_string();
        let args = args.to_string();
        self.set_deadline();
        let result = self.context.with(|ctx| {
            let utter = Self::utter_object(&ctx)?;
            let func: Function = utter
                .get("__utterCallCommand")
                .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
            let value: Value = func
                .call((name, args))
                .map_err(|err| format_caught(&ctx, CaughtError::from_error(&ctx, err)))?;
            format_value(&ctx, value)
        });
        self.clear_deadline();
        result
    }
}

pub(crate) fn merge_json(dst: &mut JsonValue, src: JsonValue) {
    match (dst, src) {
        (JsonValue::Object(dst_map), JsonValue::Object(src_map)) => {
            for (key, value) in src_map {
                match dst_map.get_mut(&key) {
                    Some(slot) => merge_json(slot, value),
                    None => {
                        dst_map.insert(key, value);
                    }
                }
            }
        }
        (dst, src) => *dst = src,
    }
}

fn format_value<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> Result<Option<String>, String> {
    if value.is_undefined() {
        return Ok(None);
    }
    if value.is_null() {
        return Ok(Some("null".to_string()));
    }
    if let Some(string) = value.as_string() {
        return string
            .to_string()
            .map(Some)
            .map_err(|err| format!("failed to read JS string: {err}"));
    }
    if value.is_object() {
        match ctx.json_stringify(value.clone()) {
            Ok(Some(json)) => {
                return json
                    .to_string()
                    .map(Some)
                    .map_err(|err| format!("failed to stringify JS value: {err}"));
            }
            Ok(None) => {}
            Err(_) => {}
        }
    }
    let globals = ctx.globals();
    let to_string: Function = globals
        .get("String")
        .map_err(|err| format!("failed to get String constructor: {err}"))?;
    let string: String = to_string
        .call((value,))
        .map_err(|err| format_caught(ctx, CaughtError::from_error(ctx, err)))?;
    Ok(Some(string))
}

fn format_caught<'js>(ctx: &Ctx<'js>, error: CaughtError<'js>) -> String {
    match error {
        CaughtError::Exception(exception) => {
            let message = exception
                .message()
                .unwrap_or_else(|| "JavaScript exception".to_string());
            match exception.stack() {
                Some(stack) if !stack.trim().is_empty() => format!("{message}\n{stack}"),
                _ => message,
            }
        }
        CaughtError::Value(value) => format_value(ctx, value)
            .ok()
            .flatten()
            .unwrap_or_else(|| "JavaScript exception".to_string()),
        CaughtError::Error(err) => err.to_string(),
    }
}


fn render_context(editor: &helix_view::Editor) -> Result<String, String> {
    let (view, doc) = helix_view::current_ref!(editor);
    let text = doc.text().slice(..);
    let cursor = doc.selection(view.id).primary().cursor(text);
    let row = text.char_to_line(cursor);
    let col = cursor - text.line_to_char(row);
    let value = serde_json::json!({
        "bufferId": doc.id().to_string(),
        "language": doc.language_name(),
        "path": doc.path().map(|path| path.display().to_string()),
        "revision": doc.version(),
        "mode": format!("{:?}", editor.mode()).to_lowercase(),
        "cursor": { "row": row, "col": col },
        "width": view.inner_width(doc),
        "height": view.inner_height(),
        "lineCount": doc.text().len_lines(),
    });
    serde_json::to_string(&value).map_err(|err| err.to_string())
}
