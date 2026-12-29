//! Minimal seam between helix-term and an external scripting host.
//!
//! Utter uses this to add `:js`, JS-defined commands, command completion and
//! command docs without coupling helix-term to a specific scripting language.
//! The host is stored in a thread-local because rquickjs runtimes are
//! thread-affine and the editor event loop runs on the main thread.

use std::cell::RefCell;
use std::rc::Rc;

use helix_view::Editor;

use crate::ui::PromptEvent;

pub trait ScriptHost {
    /// Whether the host defines a typable command with this exact name.
    fn has_command(&self, name: &str) -> bool;

    /// Execute a host-defined command. `args` is the raw text after the
    /// command name (before helix' own argument parsing).
    ///
    /// Returns `false` if the host does not know the command, in which case
    /// the caller falls back to the builtin "no such command" error.
    fn call_command(&self, editor: &mut Editor, name: &str, args: &str, event: PromptEvent)
        -> bool;

    /// All host-defined commands as `(name, documentation)`.
    fn commands(&self) -> Vec<(String, String)>;

    /// Documentation for a single host-defined command.
    fn command_doc(&self, name: &str) -> Option<String> {
        self.commands()
            .into_iter()
            .find(|(command, _)| command == name)
            .map(|(_, doc)| doc)
    }

    /// Optional per-keymap description overriding the command documentation.
    fn keymap_description(&self, _binding: &str) -> Option<String> {
        None
    }

    /// Called by the terminal renderer right before a frame is composed.
    /// Hosts can use this to recompute plugin decorations for the current
    /// document/view state.
    fn pre_render(&self, _editor: &mut Editor) {}
}

thread_local! {
    static HOST: RefCell<Option<Rc<dyn ScriptHost>>> = const { RefCell::new(None) };
}

pub fn install_host(host: Rc<dyn ScriptHost>) {
    HOST.with(|slot| *slot.borrow_mut() = Some(host));
}

pub fn clear_host() {
    HOST.with(|slot| *slot.borrow_mut() = None);
}

fn host() -> Option<Rc<dyn ScriptHost>> {
    HOST.with(|slot| slot.borrow().clone())
}

pub fn has_command(name: &str) -> bool {
    host().is_some_and(|host| host.has_command(name))
}

pub fn call_command(editor: &mut Editor, name: &str, args: &str, event: PromptEvent) -> bool {
    host().is_some_and(|host| host.call_command(editor, name, args, event))
}

pub fn commands() -> Vec<(String, String)> {
    host().map(|host| host.commands()).unwrap_or_default()
}

pub fn command_doc(name: &str) -> Option<String> {
    host().and_then(|host| host.command_doc(name))
}

pub fn keymap_description(binding: &str) -> Option<String> {
    host().and_then(|host| host.keymap_description(binding))
}

pub fn pre_render(editor: &mut Editor) {
    if let Some(host) = host() {
        host.pre_render(editor);
    }
}
