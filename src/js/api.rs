use std::cell::{Cell, RefCell};
use std::rc::Rc;

use helix_view::Editor;
use rquickjs::{Ctx, Exception, Function, Result as JsResult};
use serde_json::Value as JsonValue;

use super::{ConfigState, merge_json};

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

fn current_path<'js>(ctx: Ctx<'js>) -> JsResult<Option<String>> {
    with_editor(&ctx, |editor| {
        let (_, doc) = helix_view::current_ref!(editor);
        doc.path().map(|path| path.display().to_string())
    })
}

fn document_text<'js>(ctx: Ctx<'js>) -> JsResult<String> {
    with_editor(&ctx, |editor| {
        let (_, doc) = helix_view::current_ref!(editor);
        doc.text().to_string()
    })
}

fn selection_text<'js>(ctx: Ctx<'js>) -> JsResult<String> {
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

    let configure_state = state.clone();
    globals.set(
        "__utter_configure",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, json: String| -> JsResult<()> {
                let value: JsonValue = serde_json::from_str(&json)
                    .map_err(|err| Exception::throw_message(&ctx, &err.to_string()))?;
                if !value.is_object() {
                    return Err(Exception::throw_message(
                        &ctx,
                        "utter.configure expects an object",
                    ));
                }
                merge_json(&mut configure_state.borrow_mut().patch, value);
                Ok(())
            },
        )?,
    )?;

    globals.set(
        "__utter_set_status",
        Function::new(ctx.clone(), set_status)?,
    )?;
    globals.set("__utter_set_error", Function::new(ctx.clone(), set_error)?)?;
    globals.set(
        "__utter_current_path",
        Function::new(ctx.clone(), current_path)?,
    )?;
    globals.set("__utter_text", Function::new(ctx.clone(), document_text)?)?;
    globals.set(
        "__utter_selection",
        Function::new(ctx.clone(), selection_text)?,
    )?;
    globals.set("__utter_console", Function::new(ctx.clone(), console)?)?;

    Ok(())
}

pub(crate) const BOOTSTRAP: &str = include_str!("bootstrap.js");
