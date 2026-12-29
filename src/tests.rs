use std::rc::Rc;

use helix_core::diagnostic::Severity;
use helix_loader::workspace_trust::WorkspaceTrust;
use helix_term::application::Application;
use helix_term::args::Args;
use tokio_stream::wrappers::UnboundedReceiverStream;

use crate::js::JsHost;

fn build_app(script: &str) -> anyhow::Result<(Application, Rc<JsHost>)> {
    let host = Rc::new(JsHost::new().map_err(anyhow::Error::msg)?);
    helix_term::scripting::install_host(host.clone());

    if !script.is_empty() {
        host.engine()
            .eval_inline(script)
            .map_err(anyhow::Error::msg)?;
    }

    let patch = host.engine().config_patch();
    let config = crate::js::config::build_config(&patch).map_err(anyhow::Error::msg)?;
    let lang_loader = host
        .engine()
        .build_language_loader()
        .map_err(anyhow::Error::msg)?;
    let app = Application::new(
        Args::default(),
        config,
        lang_loader,
        WorkspaceTrust::fully_trusted(),
    )?;
    Ok((app, host))
}

async fn send_keys(app: &mut Application, keys: &str) -> anyhow::Result<()> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let mut stream = UnboundedReceiverStream::new(rx);
    for key in helix_view::input::parse_macro(keys)? {
        let key = termina::event::KeyEvent::from(key);
        tx.send(Ok(termina::event::Event::Key(key)))?;
    }
    let _ = app.event_loop_until_idle(&mut stream).await;
    Ok(())
}

async fn quit(app: &mut Application) {
    let _ = send_keys(app, ":q!<ret>").await;
    let errs = app.close().await;
    assert!(errs.is_empty(), "errors while closing app: {errs:?}");
}

fn status_text(app: &Application) -> Option<String> {
    app.editor
        .status_msg
        .as_ref()
        .map(|(msg, _)| msg.to_string())
}

fn status_severity(app: &Application) -> Option<Severity> {
    app.editor
        .status_msg
        .as_ref()
        .map(|(_, severity)| *severity)
}

#[tokio::test(flavor = "multi_thread")]
async fn inline_js_command_updates_status() -> anyhow::Result<()> {
    let (mut app, _host) = build_app("")?;
    send_keys(&mut app, ":js 1+2<ret>").await?;
    assert_eq!(status_text(&app).as_deref(), Some("3"));
    assert_eq!(status_severity(&app), Some(Severity::Info));
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn inline_js_error_is_reported() -> anyhow::Result<()> {
    let (mut app, _host) = build_app("")?;
    send_keys(&mut app, r#":js throw new Error("BOOM")<ret>"#).await?;
    assert_eq!(status_text(&app).as_deref(), Some("BOOM"));
    assert_eq!(status_severity(&app), Some(Severity::Error));
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn js_command_runs_from_keymap() -> anyhow::Result<()> {
    let script = r#"
        utter.keymaps.set('normal', 'x', ':hello 123', { description: 'Say hello' });
        utter.commands.register(
          'hello',
          ({ args }) => 'MARKER_' + args,
          { description: 'Say hello' },
        );
    "#;
    let (mut app, _host) = build_app(script)?;
    send_keys(&mut app, "x").await?;
    assert_eq!(status_text(&app).as_deref(), Some("MARKER_123"));
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn js_command_runs_from_command_line() -> anyhow::Result<()> {
    let script = r#"
        utter.commands.register(
          'hello',
          ({ args }) => 'TYPED_' + args,
          { description: 'Say hello' },
        );
    "#;
    let (mut app, _host) = build_app(script)?;
    send_keys(&mut app, ":hello 456<ret>").await?;
    assert_eq!(status_text(&app).as_deref(), Some("TYPED_456"));
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn editor_api_reads_current_document() -> anyhow::Result<()> {
    let mut file = tempfile::NamedTempFile::new()?;
    std::io::Write::write_all(&mut file, b"file content\n")?;
    let path = file.path().to_path_buf();

    let (mut app, _host) = build_app("")?;
    app.editor
        .open(&path, helix_view::editor::Action::Replace)?;

    send_keys(&mut app, ":js utter.editor.getText()<ret>").await?;
    let text = status_text(&app).unwrap_or_default();
    assert!(text.contains("file content"), "unexpected text: {text:?}");

    send_keys(&mut app, ":js utter.editor.getCurrentPath()<ret>").await?;
    let current = status_text(&app).unwrap_or_default();
    assert!(
        current.ends_with(path.file_name().unwrap().to_str().unwrap()),
        "unexpected path: {current:?}"
    );

    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn options_are_applied_at_startup() -> anyhow::Result<()> {
    let script = r#"
        utter.options.scrolloff = 42;
        utter.options.lineNumber = 'relative';
        utter.options.softWrap.enable = true;
    "#;
    let (mut app, _host) = build_app(script)?;
    assert_eq!(app.editor.config().scrolloff, 42);
    assert_eq!(
        app.editor.config().line_number,
        helix_view::editor::LineNumber::Relative
    );
    assert_eq!(app.editor.config().soft_wrap.enable, Some(true));
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn options_cannot_be_modified_at_runtime() -> anyhow::Result<()> {
    let (mut app, _host) = build_app("")?;
    send_keys(&mut app, ":js utter.options.lineNumber = 'relative'<ret>").await?;
    assert_eq!(status_severity(&app), Some(Severity::Error));
    let message = status_text(&app).unwrap_or_default();
    assert!(
        message.contains("startup configuration"),
        "unexpected error: {message:?}"
    );
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn default_theme_is_base_transparent() -> anyhow::Result<()> {
    let (mut app, _host) = build_app("")?;
    assert_eq!(app.editor.theme.name(), "base_transparent");
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn js_defined_theme_is_applied_at_startup() -> anyhow::Result<()> {
    let script = r#"
        utter.themes.define('integration-theme', {
          inherits: 'base_transparent',
          palette: { accent: '#7aa2f7' },
          keyword: { fg: 'accent', modifiers: ['italic'] },
        });
        utter.options.theme = 'integration-theme';
    "#;
    let (mut app, _host) = build_app(script)?;
    assert_eq!(app.editor.theme.name(), "integration-theme");
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn js_defined_language_detects_file() -> anyhow::Result<()> {
    let script = r#"
        utter.languages.define('foo', {
          scope: 'source.foo',
          fileTypes: ['foo'],
          commentTokens: ['#'],
        });
    "#;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.foo");
    std::fs::write(&path, "hello\n")?;

    let (mut app, _host) = build_app(script)?;
    app.editor
        .open(&path, helix_view::editor::Action::Replace)?;
    let (_, doc) = helix_view::current_ref!(app.editor);
    let language = doc
        .language
        .as_ref()
        .expect("foo language should be detected");
    assert_eq!(language.language_id, "foo");
    assert_eq!(language.comment_tokens, Some(vec!["#".to_string()]));
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn no_builtin_languages_by_default() -> anyhow::Result<()> {
    let (mut app, host) = build_app("")?;
    assert_eq!(
        host.engine()
            .build_language_loader()
            .unwrap()
            .language_configs()
            .len(),
        0
    );
    assert!(
        helix_core::config::default_lang_loader()
            .language_configs()
            .len()
            == 0
    );

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.rs");
    std::fs::write(&path, "fn main() {}\n")?;
    app.editor
        .open(&path, helix_view::editor::Action::Replace)?;
    let (_, doc) = helix_view::current_ref!(app.editor);
    assert!(doc.language.is_none());
    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn config_errors_still_build_default_config() -> anyhow::Result<()> {
    let host = Rc::new(JsHost::new().map_err(anyhow::Error::msg)?);
    helix_term::scripting::install_host(host.clone());

    let path = tempfile::NamedTempFile::new()?;
    std::fs::write(path.path(), "utter.options.lineNumber = ;\n")?;
    let err = host
        .engine()
        .eval_file(path.path())
        .expect_err("invalid JS should fail");
    assert!(!err.is_empty());

    // A failed eval still leaves a usable default config.
    let config = crate::js::config::build_config(&host.engine().config_patch())
        .map_err(anyhow::Error::msg)?;
    assert_eq!(
        config.editor.scrolloff,
        helix_view::editor::Config::default().scrolloff
    );
    Ok(())
}
