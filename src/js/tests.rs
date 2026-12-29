use std::rc::Rc;

use helix_view::document::Mode;
use helix_view::editor::LineNumber;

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
        .eval_inline("utter.command('hello', (args) => 'hello ' + args, { doc: 'Say hello' });")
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
            .any(|(name, doc)| { name == "hello" && doc == "Say hello" })
    );
    assert_eq!(engine.command_doc("hello").as_deref(), Some("Say hello"));
}

#[test]
fn config_merging_supports_camel_case_and_custom_keymaps() {
    let host = Rc::new(JsHost::new().unwrap());
    helix_term::scripting::install_host(host.clone());

    host.engine()
        .eval_inline(
            r#"
            utter.configure({
              theme: 'catppuccin_mocha',
              editor: { lineNumber: 'relative', softWrap: { enable: true } },
              keys: { normal: { x: ':hello world' } },
            });
            utter.command('hello', (args) => 'hi ' + args, { doc: 'Say hello' });
            "#,
        )
        .unwrap();

    let patch = host.engine().config_patch();
    let config = build_config(&patch).unwrap();

    assert_eq!(config.editor.line_number, LineNumber::Relative);
    assert_eq!(config.editor.soft_wrap.enable, Some(true));
    assert!(config.theme.is_some());
    let normal = config.keys.get(&Mode::Normal).unwrap();
    let key = helix_view::input::KeyEvent {
        code: helix_view::input::KeyCode::Char('x'),
        modifiers: helix_view::input::KeyModifiers::NONE,
    };
    let helix_term::keymap::KeyTrie::Node(node) = normal else {
        panic!("expected a keymap node");
    };
    let bound = node.get(&key).expect("x binding missing");
    let helix_term::keymap::KeyTrie::MappableCommand(command) = bound else {
        panic!("expected a mappable command");
    };
    assert_eq!(command.name(), "hello");
    assert_eq!(command.doc(), "Say hello");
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
    std::fs::write(&path, "utter.configure({ editor: { scrolloff: 7 } });").unwrap();
    engine.eval_file(&path).unwrap();
    std::fs::remove_file(&path).ok();

    let config = build_config(&engine.config_patch()).unwrap();
    assert_eq!(config.editor.scrolloff, 7);
}
