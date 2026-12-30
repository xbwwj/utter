use std::rc::Rc;

use helix_term::scripting::ScriptHost;
use helix_term::ui::PromptEvent;
use helix_view::Editor;

use super::JsEngine;
use super::api::EditorGuard;

pub struct JsHost {
    engine: Rc<JsEngine>,
}

impl JsHost {
    #[cfg(test)]
    pub fn new() -> Result<Self, String> {
        Self::with_reload(false)
    }

    pub fn with_reload(force_reload: bool) -> Result<Self, String> {
        Ok(Self {
            engine: Rc::new(JsEngine::with_reload(force_reload)?),
        })
    }

    pub fn engine(&self) -> &JsEngine {
        &self.engine
    }
}

fn first_line(message: &str) -> &str {
    message.lines().next().unwrap_or(message)
}

impl ScriptHost for JsHost {
    fn has_command(&self, name: &str) -> bool {
        self.engine.has_command(name)
    }

    fn call_command(
        &self,
        editor: &mut Editor,
        name: &str,
        args: &str,
        event: PromptEvent,
    ) -> bool {
        if !self.engine.has_command(name) {
            return false;
        }
        if event != PromptEvent::Validate {
            return true;
        }

        let outcome = {
            let _guard = EditorGuard::enter(editor);
            if name == "js" {
                self.engine.eval_inline(args)
            } else {
                self.engine.call_command(name, args)
            }
        };

        match outcome {
            Ok(Some(output)) => {
                editor.set_status(output);
                helix_event::request_redraw();
            }
            Ok(None) => {}
            Err(err) => {
                log::error!(":{name} failed: {err}");
                editor.set_error(first_line(&err).to_string());
                helix_event::request_redraw();
            }
        }
        true
    }

    fn commands(&self) -> Vec<(String, String)> {
        self.engine.commands()
    }

    fn command_doc(&self, name: &str) -> Option<String> {
        self.engine.command_doc(name)
    }

    fn keymap_description(&self, binding: &str) -> Option<String> {
        self.engine.keymap_description(binding)
    }

    fn pre_render(&self, editor: &mut Editor) {
        let _guard = EditorGuard::enter(editor);
        if let Err(err) = self.engine.run_render_hooks(editor) {
            log::error!("JS render hook failed: {err}");
        }
    }
}
