use std::rc::Rc;
use std::str::FromStr;

use helix_view::document::Mode;
use helix_view::editor::LineNumber;
use helix_view::input::{KeyCode, KeyEvent, KeyModifiers};

use super::JsEngine;
use super::config::build_config;
use super::host::JsHost;

#[test]
fn inline_eval_formats_values() {
    let engine = JsEngine::new().unwrap();
    assert_eq!(engine.eval_inline("1 + 2").unwrap().as_deref(), Some("3"));
    assert_eq!(
        engine.eval_inline("'hello'").unwrap().as_deref(),
        Some("hello")
    );
    assert_eq!(
        engine.eval_inline("({ a: 1 })").unwrap().as_deref(),
        Some("{\"a\":1}")
    );
    assert_eq!(engine.eval_inline("undefined").unwrap(), None);
}

#[test]
fn inline_eval_reports_errors_with_stack() {
    let engine = JsEngine::new().unwrap();
    let err = engine.eval_inline("throw new Error('boom')").unwrap_err();
    assert!(err.contains("boom"), "unexpected error: {err}");
    assert!(err.contains('\n'), "expected a stack trace: {err}");
}

#[test]
fn commands_are_registered_and_callable() {
    let engine = JsEngine::new().unwrap();
    engine
        .eval_inline(
            "utter.commands.register('hello', ({ args }) => 'hello ' + args, { description: 'Say hello' });",
        )
        .unwrap();

    assert!(engine.has_command("hello"));
    assert!(engine.has_command("js"));
    assert!(!engine.has_command("missing"));

    assert_eq!(
        engine.call_command("hello", "world").unwrap().as_deref(),
        Some("hello world")
    );
    assert!(
        engine
            .commands()
            .iter()
            .any(|(name, doc)| name == "hello" && doc == "Say hello")
    );
    assert_eq!(engine.command_doc("hello").as_deref(), Some("Say hello"));
}

#[test]
fn options_are_set_and_read() {
    let host = Rc::new(JsHost::new().unwrap());
    helix_term::scripting::install_host(host.clone());

    host.engine()
        .eval_inline(
            r#"
            utter.options.theme = 'catppuccin_mocha';
            utter.options.lineNumber = 'relative';
            utter.options.softWrap.enable = true;
            "#,
        )
        .unwrap();

    let config = build_config(&host.engine().config_patch()).unwrap();
    assert_eq!(config.editor.line_number, LineNumber::Relative);
    assert_eq!(config.editor.soft_wrap.enable, Some(true));
    assert!(config.theme.is_some());

    assert_eq!(
        host.engine()
            .eval_inline("utter.options.lineNumber")
            .unwrap()
            .as_deref(),
        Some("relative")
    );
    assert_eq!(
        host.engine()
            .eval_inline("utter.options.softWrap.enable")
            .unwrap()
            .as_deref(),
        Some("true")
    );
}

#[test]
fn invalid_options_throw_and_do_not_pollute_config() {
    let engine = JsEngine::new().unwrap();
    let before = engine.eval_inline("utter.options.lineNumber").unwrap();

    let err = engine
        .eval_inline("utter.options.lineNumber = 'bogus'")
        .unwrap_err();
    assert!(!err.is_empty());
    assert_eq!(
        engine.eval_inline("utter.options.lineNumber").unwrap(),
        before
    );

    let err = engine
        .eval_inline("utter.options.notAnOption = 1")
        .unwrap_err();
    assert!(err.contains("notAnOption"), "unexpected error: {err}");
    assert_eq!(
        engine.eval_inline("utter.options.notAnOption").unwrap(),
        None
    );
}

#[test]
fn keymaps_and_commands_build_config() {
    let host = Rc::new(JsHost::new().unwrap());
    helix_term::scripting::install_host(host.clone());

    host.engine()
        .eval_inline(
            r#"
            utter.keymaps.set('normal', 'x', ':hello world', { description: 'Greet' });
            utter.keymaps.set('normal', '<C-s>', ':write', { description: 'Save file' });
            utter.keymaps.set('normal', 'space h', ':hello 123');
            utter.commands.register(
              'hello',
              ({ args }) => 'hi ' + args,
              { description: 'Say hello' },
            );
            "#,
        )
        .unwrap();

    let config = build_config(&host.engine().config_patch()).unwrap();
    let normal = config.keys.get(&Mode::Normal).unwrap();
    let helix_term::keymap::KeyTrie::Node(node) = normal else {
        panic!("expected a keymap node");
    };

    let x = KeyEvent {
        code: KeyCode::Char('x'),
        modifiers: KeyModifiers::NONE,
    };
    let bound = node.get(&x).expect("x binding missing");
    let helix_term::keymap::KeyTrie::MappableCommand(command) = bound else {
        panic!("expected a mappable command");
    };
    assert_eq!(command.name(), "hello");
    assert_eq!(command.doc(), "Greet");

    let ctrl_s = KeyEvent::from_str("C-s").unwrap();
    let bound = node.get(&ctrl_s).expect("C-s binding missing");
    let helix_term::keymap::KeyTrie::MappableCommand(command) = bound else {
        panic!("expected a mappable command");
    };
    assert_eq!(command.name(), "write");
    assert_eq!(command.doc(), "Save file");

    let space = KeyEvent::from_str("space").unwrap();
    let bound = node.get(&space).expect("space binding missing");
    let helix_term::keymap::KeyTrie::Node(space_node) = bound else {
        panic!("expected nested keymap node");
    };
    let h = KeyEvent {
        code: KeyCode::Char('h'),
        modifiers: KeyModifiers::NONE,
    };
    let bound = space_node.get(&h).expect("space h binding missing");
    let helix_term::keymap::KeyTrie::MappableCommand(command) = bound else {
        panic!("expected a mappable command");
    };
    assert_eq!(command.name(), "hello");
    assert_eq!(command.doc(), "Say hello");
}

#[test]
fn old_api_names_are_removed() {
    let engine = JsEngine::new().unwrap();
    for expr in [
        "typeof utter.configure",
        "typeof utter.command",
        "typeof utter.editor.currentPath",
        "typeof utter.editor.text",
        "typeof utter.editor.selection",
    ] {
        assert_eq!(
            engine.eval_inline(expr).unwrap().as_deref(),
            Some("undefined"),
            "{expr} should not exist"
        );
    }
    for expr in [
        "typeof utter.commands.register",
        "typeof utter.keymaps.set",
        "typeof utter.editor.getCurrentPath",
        "typeof utter.editor.getText",
        "typeof utter.editor.getSelection",
    ] {
        assert_eq!(
            engine.eval_inline(expr).unwrap().as_deref(),
            Some("function"),
            "{expr} should exist"
        );
    }
}

#[test]
fn config_file_is_evaluated() {
    let engine = JsEngine::new().unwrap();
    let path = std::env::temp_dir().join(format!(
        "utter-test-{}-{}.js",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, "utter.options.scrolloff = 7;").unwrap();
    engine.eval_file(&path).unwrap();
    std::fs::remove_file(&path).ok();

    let config = build_config(&engine.config_patch()).unwrap();
    assert_eq!(config.editor.scrolloff, 7);
}
