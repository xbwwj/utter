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



#[tokio::test(flavor = "multi_thread")]
async fn js_decorations_render() -> anyhow::Result<()> {
    let script = r#"
let done = false;
utter.events.on("render", function (ctx) {
    if (done) return;
    done = true;
    utter.decorations.set("test", [
        {
            type: "replace",
            range: {
                start: { row: 0, col: 0 },
                end: { row: 0, col: 2 },
            },
            content: "Z",
        },
        {
            type: "replace",
            range: {
                start: { row: 1, col: 0 },
                end: { row: 1, col: 2 },
            },
            content: [{ text: "X", style: { fg: "green" } }],
        },
        {
            type: "text",
            at: { row: 0, col: 0 },
            content: ">> ",
            keepOnCursorLine: true,
        },
        {
            type: "virtualLines",
            row: 0,
            placement: "below",
            lines: [["between"]],
            keepOnCursorLine: true,
        },
        {
            type: "lineBackground",
            startRow: 1,
            endRow: 1,
            style: { bg: "green" },
            keepOnCursorLine: true,
        },
    ]);
});
"#;
    let (mut app, _host) = build_app(script)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.txt");
    std::fs::write(&path, "abcdef\nsecond\n")?;
    app.editor
        .open(&path, helix_view::editor::Action::Replace)?;
    send_keys(&mut app, ":js 1+1<ret>").await?;
    let screen = app.screen_text();
    assert!(screen.contains(">> abcdef"), "screen:\n{screen}");
    assert!(!screen.contains("Zcdef"), "screen:\n{screen}");
    assert!(screen.contains("between"), "screen:\n{screen}");
    assert!(screen.contains("Xcond"), "screen:\n{screen}");
    let (bg_row, bg_col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("Xcond").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .expect("second line should be rendered");
    assert_eq!(app.screen_cell_bg(bg_row, bg_col), helix_view::graphics::Color::Green);
    assert_eq!(app.screen_cell_bg(bg_row, 0), helix_view::graphics::Color::Reset);

    // Decorations must survive a theme reload (styles are resolved lazily at
    // render time and runtime styles are theme independent).
    send_keys(&mut app, ":theme base_transparent<ret>").await?;
    send_keys(&mut app, ":js 1+1<ret>").await?;
    let screen = app.screen_text();
    assert!(screen.contains("Xcond"), "screen after theme switch:\n{screen}");
    assert!(screen.contains("between"), "screen after theme switch:\n{screen}");

    quit(&mut app).await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires network access to fetch the markdown grammar and queries"]
async fn markdown_plugin_renders() -> anyhow::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let examples = root.join("examples");
    let modules = root.join("exts");
    let host = Rc::new(JsHost::new().map_err(anyhow::Error::msg)?);
    helix_term::scripting::install_host(host.clone());
    for module in [
        "languages/markdown.js",
        "languages/rust.js",
        "themes/everforest-dark.js",
        "plugins/render-markdown.js",
    ] {
        host.engine()
            .eval_file(&modules.join(module))
            .map_err(anyhow::Error::msg)?;
    }
    host.engine()
        .eval_inline(
            "utter.options.theme = 'everforest-dark'; utter.options.softWrap.enable = true",
        )
        .map_err(anyhow::Error::msg)?;
    let config = crate::js::config::build_config(&host.engine().config_patch())
        .map_err(anyhow::Error::msg)?;
    host.engine().build_grammars().map_err(anyhow::Error::msg)?;
    let lang_loader = host
        .engine()
        .build_language_loader()
        .map_err(anyhow::Error::msg)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("demo.md");
    std::fs::write(&path, std::fs::read_to_string(examples.join("render-markdown.md"))?)?;
    let mut app = Application::new(
        Args::default(),
        config,
        lang_loader,
        WorkspaceTrust::fully_trusted(),
    )?;
    app.editor
        .open(&path, helix_view::editor::Action::Replace)?;
    send_keys(&mut app, ":js 1+1<ret>").await?;
    let screen = app.screen_text();
    assert!(screen.contains("┌───────┬─────────────┬───────┐"), "screen:\n{screen}");
    assert!(screen.contains("│ Name  │ Description │ Value │"), "screen:\n{screen}");
    assert!(screen.contains("│ alpha │ first item  │     1 │"), "screen:\n{screen}");
    assert!(screen.contains("󰄱 unchecked todo"), "screen:\n{screen}");
    assert!(screen.contains("󰱒 checked todo"), "screen:\n{screen}");
    assert!(screen.contains("─ rust ─"), "screen:\n{screen}");
    let (code_row, code_col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("fn main()").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .expect("rendered markdown should contain the Rust code block");
    assert_eq!(
        app.screen_cell_bg(code_row, code_col),
        helix_view::graphics::Color::Rgb(45, 53, 59),
        "code block should keep the normal editor background:\n{screen}"
    );
    assert!(screen.contains("󰌹 [link](https://example.com)"), "screen:\n{screen}");
    assert!(screen.contains("󰌹 https://example.org."), "screen:\n{screen}");
    assert!(screen.contains("▋ quoted line"), "screen:\n{screen}");
    assert!(screen.contains("▋ continued line"), "screen:\n{screen}");
    assert!(screen.contains("▋ ▋ nested quote"), "screen:\n{screen}");
    assert!(!screen.contains('↪'), "code border should not softwrap:\n{screen}");

    // On the cursor line the raw `[x]`/`[ ]` is revealed, but keeps its
    // checked/unchecked color.
    send_keys(&mut app, "/\\[x\\] checked<ret>").await?;
    let screen = app.screen_text();
    let (row, col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("[x] checked todo").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .unwrap_or_else(|| panic!("cursor line should show raw [x]:\n{screen}"));
    assert_eq!(
        app.screen_cell_fg(row, col),
        helix_view::graphics::Color::Rgb(167, 192, 128),
        "checked todo should stay green on the cursor line:\n{screen}"
    );
    send_keys(&mut app, "/\\[ \\] unchecked<ret>").await?;
    let screen = app.screen_text();
    let (row, col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("[ ] unchecked todo").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .unwrap_or_else(|| panic!("cursor line should show raw [ ]:\n{screen}"));
    assert_eq!(
        app.screen_cell_fg(row, col),
        helix_view::graphics::Color::Rgb(219, 188, 127),
        "unchecked todo should stay yellow on the cursor line:\n{screen}"
    );

    // Block quote icons stay rendered on the cursor line too.
    send_keys(&mut app, "/continued<ret>").await?;
    let screen = app.screen_text();
    assert!(
        screen.contains("▋ continued line"),
        "cursor line should keep rendered quote icon:\n{screen}"
    );
    assert!(
        !screen.contains("> continued line"),
        "cursor line should hide raw quote marker:\n{screen}"
    );

    // Select and insert modes show the raw markdown source (like
    // render-markdown.nvim's default render_modes), but keep tree-sitter
    // highlight decorations, then restore rendering.
    send_keys(&mut app, "v").await?;
    let screen = app.screen_text();
    assert!(
        screen.contains("| Name | Description | Value |"),
        "select mode should show raw table:\n{screen}"
    );
    assert!(
        !screen.contains("┌───────┬"),
        "select mode should not render table borders:\n{screen}"
    );
    let (row, col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("Quote").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .expect("select mode should show the heading source");
    assert_eq!(
        app.screen_cell_fg(row, col),
        helix_view::graphics::Color::Rgb(230, 152, 117),
        "select mode should keep heading highlight:\n{screen}"
    );
    send_keys(&mut app, "<esc>").await?;
    let screen = app.screen_text();
    assert!(
        screen.contains("┌───────┬─────────────┬───────┐"),
        "normal mode should restore rendered table:\n{screen}"
    );

    send_keys(&mut app, "i").await?;
    let screen = app.screen_text();
    assert!(
        screen.contains("| Name | Description | Value |"),
        "insert mode should show raw table:\n{screen}"
    );
    assert!(
        !screen.contains("┌───────┬"),
        "insert mode should not render table borders:\n{screen}"
    );
    let (row, col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("Quote").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .expect("insert mode should show the heading source");
    assert_eq!(
        app.screen_cell_fg(row, col),
        helix_view::graphics::Color::Rgb(230, 152, 117),
        "insert mode should keep heading highlight:\n{screen}"
    );
    send_keys(&mut app, "<esc>").await?;
    let screen = app.screen_text();
    assert!(
        screen.contains("┌───────┬─────────────┬───────┐"),
        "normal mode should restore rendered table after insert:\n{screen}"
    );

    // Rust code blocks inside markdown keep their injected syntax highlighting.
    let foo_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("foo.md");
    let foo_dir = tempfile::tempdir()?;
    let foo_copy = foo_dir.path().join("foo.md");
    std::fs::write(&foo_copy, std::fs::read_to_string(&foo_path)?)?;
    app.editor
        .open(&foo_copy, helix_view::editor::Action::Replace)?;
    send_keys(&mut app, ":js 1+1<ret>").await?;
    let screen = app.screen_text();
    assert!(!screen.contains('↪'), "foo.md should not have an extra wrapped line:\n{screen}");
    let (row, col) = screen
        .lines()
        .enumerate()
        .find_map(|(row, line)| {
            line.find("fn foo()").map(|idx| {
                let col = line[..idx].chars().count();
                (row as u16, col as u16)
            })
        })
        .expect("rendered foo.md should contain fn foo()");
    assert_eq!(
        app.screen_cell_fg(row, col),
        helix_view::graphics::Color::Rgb(230, 126, 128),
        "rust keyword 'fn' should be highlighted in code blocks:\n{screen}"
    );
    quit(&mut app).await;
    Ok(())
}
