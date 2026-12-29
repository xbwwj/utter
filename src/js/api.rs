use std::cell::{Cell, RefCell};
use std::rc::Rc;

use helix_view::Editor;
use rquickjs::{Ctx, Exception, Function, Result as JsResult};
use serde_json::Value as JsonValue;

use super::ConfigState;
use super::config::{get_option, json_to_toml, set_keymap, set_option};
use super::grammars::define_grammar;
use super::languages::{define_language, define_language_server};

thread_local! {
    static ACTIVE_EDITOR: Cell<*mut Editor> = const { Cell::new(std::ptr::null_mut()) };
}

/// Set the editor available to native JS functions for the duration of a call.
pub(crate) struct EditorGuard {
    previous: *mut Editor,
}

impl EditorGuard {
    pub(crate) fn enter(editor: &mut Editor) -> Self {
        let previous = ACTIVE_EDITOR.with(|slot| slot.replace(editor as *mut Editor));
        Self { previous }
    }
}

impl Drop for EditorGuard {
    fn drop(&mut self) {
        ACTIVE_EDITOR.with(|slot| slot.set(self.previous));
    }
}

fn editor_is_active() -> bool {
    ACTIVE_EDITOR.with(|slot| !slot.get().is_null())
}

/// SAFETY: the pointer is only installed during a synchronous host call and
/// JS never retains editor references. Native functions use it immediately and
/// return before the outer `&mut Editor` is used again.
fn active_editor(ctx: &Ctx<'_>) -> JsResult<*mut Editor> {
    let ptr = ACTIVE_EDITOR.with(|slot| slot.get());
    if ptr.is_null() {
        Err(Exception::throw_message(
            ctx,
            "editor API is only available while running a command",
        ))
    } else {
        Ok(ptr)
    }
}

fn ensure_config_phase(ctx: &Ctx<'_>) -> JsResult<()> {
    if editor_is_active() {
        Err(Exception::throw_message(
            ctx,
            "utter.options and utter.keymaps can only be modified during startup configuration",
        ))
    } else {
        Ok(())
    }
}

fn with_editor<R>(ctx: &Ctx<'_>, f: impl FnOnce(&mut Editor) -> R) -> JsResult<R> {
    let ptr = active_editor(ctx)?;
    // SAFETY: see `active_editor`.
    let editor = unsafe { &mut *ptr };
    Ok(f(editor))
}

fn set_status<'js>(ctx: Ctx<'js>, msg: String) -> JsResult<()> {
    with_editor(&ctx, |editor| {
        editor.set_status(msg);
        helix_event::request_redraw();
    })
}

fn set_error<'js>(ctx: Ctx<'js>, msg: String) -> JsResult<()> {
    with_editor(&ctx, |editor| {
        editor.set_error(msg);
        helix_event::request_redraw();
    })
}

fn get_current_path<'js>(ctx: Ctx<'js>) -> JsResult<Option<String>> {
    with_editor(&ctx, |editor| {
        let (_, doc) = helix_view::current_ref!(editor);
        doc.path().map(|path| path.display().to_string())
    })
}

fn get_text<'js>(ctx: Ctx<'js>) -> JsResult<String> {
    with_editor(&ctx, |editor| {
        let (_, doc) = helix_view::current_ref!(editor);
        doc.text().to_string()
    })
}

fn get_selection<'js>(ctx: Ctx<'js>) -> JsResult<String> {
    with_editor(&ctx, |editor| {
        let (_, doc) = helix_view::current_ref!(editor);
        let range = doc.selection(editor.tree.focus).primary();
        doc.text().slice(range.from()..range.to()).to_string()
    })
}

fn console<'js>(ctx: Ctx<'js>, level: String, msg: String) -> JsResult<()> {
    match level.as_str() {
        "warn" | "error" => log::warn!("[js] {msg}"),
        _ => log::info!("[js] {msg}"),
    }
    let ptr = ACTIVE_EDITOR.with(|slot| slot.get());
    if !ptr.is_null() {
        // SAFETY: see `active_editor`.
        let editor = unsafe { &mut *ptr };
        if matches!(level.as_str(), "warn" | "error") {
            editor.set_error(msg);
        } else {
            editor.set_status(msg);
        }
        helix_event::request_redraw();
    }
    let _ = &ctx;
    Ok(())
}

pub(crate) fn register<'js>(ctx: &Ctx<'js>, state: Rc<RefCell<ConfigState>>) -> JsResult<()> {
    let globals = ctx.globals();

    let option_state = state.clone();
    globals.set(
        "__utterGetOption",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, path_json: String| -> JsResult<Option<String>> {
                let path: Vec<String> = serde_json::from_str(&path_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                get_option(&option_state.borrow(), &path)
                    .map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    let option_state = state.clone();
    globals.set(
        "__utterSetOption",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, path_json: String, value_json: String| -> JsResult<()> {
                ensure_config_phase(&ctx)?;
                let path: Vec<String> = serde_json::from_str(&path_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                let value: JsonValue = serde_json::from_str(&value_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                set_option(&mut option_state.borrow_mut(), &path, value)
                    .map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    let keymap_state = state.clone();
    globals.set(
        "__utterSetKeymap",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>,
                  mode: String,
                  lhs: String,
                  rhs: String,
                  description: Option<String>|
                  -> JsResult<()> {
                ensure_config_phase(&ctx)?;
                set_keymap(
                    &mut keymap_state.borrow_mut(),
                    &mode,
                    &lhs,
                    &rhs,
                    description,
                )
                .map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    globals.set(
        "__utterDefineTheme",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, name: String, definition_json: String| -> JsResult<()> {
                let definition: JsonValue = serde_json::from_str(&definition_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                let definition = json_to_toml(&definition)
                    .map_err(|err| Exception::throw_message(&ctx, &err))?;
                helix_view::theme::register_theme(name, definition)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))
            },
        )?,
    )?;

    let language_state = state.clone();
    globals.set(
        "__utterDefineLanguage",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, id: String, definition_json: String| -> JsResult<()> {
                ensure_config_phase(&ctx)?;
                let definition: JsonValue = serde_json::from_str(&definition_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                define_language(&mut language_state.borrow_mut(), &id, &definition)
                    .map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    let language_server_state = state.clone();
    globals.set(
        "__utterDefineLanguageServer",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, name: String, definition_json: String| -> JsResult<()> {
                ensure_config_phase(&ctx)?;
                let definition: JsonValue = serde_json::from_str(&definition_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                define_language_server(&mut language_server_state.borrow_mut(), &name, &definition)
                    .map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    let grammar_state = state.clone();
    globals.set(
        "__utterDefineGrammar",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, name: String, definition_json: String| -> JsResult<()> {
                ensure_config_phase(&ctx)?;
                let definition: JsonValue = serde_json::from_str(&definition_json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                define_grammar(&mut grammar_state.borrow_mut(), &name, &definition)
                    .map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    globals.set(
        "__utterSetDecorations",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, name: String, marks_json: String| -> JsResult<()> {
                let result = with_editor(&ctx, |editor| {
                    super::decorations::set_decorations(editor, &name, &marks_json)
                })?;
                result.map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;
    globals.set(
        "__utterTextWidth",
        Function::new(ctx.clone(), |text: String| -> usize {
            super::decorations::text_width(&text)
        })?,
    )?;
    let query_state = state.clone();
    globals.set(
        "__utterQueryNew",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, language: String, source: String| -> JsResult<usize> {
                let mut state = query_state.borrow_mut();
                let result = with_editor(&ctx, |editor| {
                    super::decorations::create_query(&mut state, editor, &language, &source)
                })?;
                result.map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;
    let capture_state = state.clone();
    globals.set(
        "__utterQueryCaptures",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, id: usize| -> JsResult<String> {
                let state = capture_state.borrow();
                let result = with_editor(&ctx, |editor| {
                    super::decorations::query_captures(&state, editor, id)
                })?;
                result.map_err(|err| Exception::throw_message(&ctx, &err))
            },
        )?,
    )?;

    globals.set("__utterSetStatus", Function::new(ctx.clone(), set_status)?)?;
    globals.set("__utterSetError", Function::new(ctx.clone(), set_error)?)?;
    globals.set(
        "__utterGetCurrentPath",
        Function::new(ctx.clone(), get_current_path)?,
    )?;
    globals.set("__utterGetText", Function::new(ctx.clone(), get_text)?)?;
    globals.set(
        "__utterGetSelection",
        Function::new(ctx.clone(), get_selection)?,
    )?;
    globals.set("__utterConsole", Function::new(ctx.clone(), console)?)?;
    globals.set(
        "__utterIsEditorActive",
        Function::new(ctx.clone(), move || editor_is_active())?,
    )?;

    Ok(())
}

pub(crate) const BOOTSTRAP: &str = include_str!("bootstrap.js");
