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
            utter.themes.define('options-test-theme', {
              inherits: 'base_transparent',
              keyword: 'red',
            });
            utter.options.theme = 'options-test-theme';
            utter.options.lineNumber = 'relative';
            utter.options.softWrap.enable = true;
            "#,
        )
        .unwrap();

    let config = build_config(&host.engine().config_patch()).unwrap();
    assert_eq!(config.editor.line_number, LineNumber::Relative);
    assert_eq!(config.editor.soft_wrap.enable, Some(true));
    assert_eq!(
        config.theme.as_ref().map(|theme| theme.choose(None)),
        Some("options-test-theme")
    );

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
fn themes_are_defined_from_js() {
    let engine = JsEngine::new().unwrap();
    engine
        .eval_inline(
            r#"
            utter.themes.define('test-js-theme', {
              inherits: 'base_transparent',
              palette: { accent: '#7aa2f7' },
              keyword: { fg: 'accent', modifiers: ['italic'] },
              string: '#9ece6a',
            });
            utter.options.theme = 'test-js-theme';
            "#,
        )
        .unwrap();

    let loader = helix_view::theme::Loader::new(&[]);
    let theme = loader.load("test-js-theme").unwrap();
    assert_eq!(theme.name(), "test-js-theme");
    assert!(theme.try_get_exact("keyword").is_some());
    assert!(theme.try_get_exact("string").is_some());

    let names = helix_view::theme::theme_names();
    assert!(names.iter().any(|name| name == "base_transparent"));
    assert!(names.iter().any(|name| name == "test-js-theme"));

    assert_eq!(loader.default().name(), "base_transparent");
    assert_eq!(loader.default_theme(true).name(), "base_transparent");
    assert_eq!(loader.default_theme(false).name(), "base_transparent");
    assert!(loader.load("default").is_err());
    assert!(loader.load("base16_default").is_err());
    assert!(loader.load("catppuccin_mocha").is_err());
}

#[test]
fn invalid_themes_throw_and_do_not_register() {
    let engine = JsEngine::new().unwrap();

    let err = engine
        .eval_inline("utter.themes.define('bad-theme', { keyword: { fg: 'not-a-color' } })")
        .unwrap_err();
    assert!(!err.is_empty());
    assert!(
        !helix_view::theme::theme_names()
            .iter()
            .any(|name| name == "bad-theme"),
        "invalid theme should not be registered"
    );

    let err = engine
        .eval_inline("utter.themes.define('base_transparent', { keyword: 'red' })")
        .unwrap_err();
    assert!(err.contains("built-in"), "unexpected error: {err}");

    let err = engine
        .eval_inline("utter.themes.define('', { keyword: 'red' })")
        .unwrap_err();
    assert!(!err.is_empty());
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

#[test]
fn eval_file_supports_local_esm_imports() {
    let dir = tempfile::tempdir().unwrap();
    let definitions = dir.path().join("defs");
    std::fs::create_dir_all(&definitions).unwrap();
    std::fs::write(
        definitions.join("foo.js"),
        r##"
        export default {
          scope: "source.foo",
          fileTypes: ["foo"],
          commentTokens: ["#"],
        };
        "##,
    )
    .unwrap();
    let init = dir.path().join("init.js");
    std::fs::write(
        &init,
        r#"
        import foo from "./defs/foo.js";
        utter.languages.define("foo", foo);
        "#,
    )
    .unwrap();

    let engine = JsEngine::new().unwrap();
    engine.eval_file(&init).unwrap();
    let loader = engine.build_language_loader().unwrap();
    let lang = loader
        .language_for_filename(std::path::Path::new("sample.foo"))
        .expect("foo language should be loaded");
    let config = loader.language(lang).config();
    assert_eq!(config.language_id, "foo");
    assert_eq!(config.comment_tokens, Some(vec!["#".to_string()]));
}

#[test]
fn eval_file_supports_http_imports() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 2048];
        let _ = stream.read(&mut buf);
        let body = r#"export default { scope: "source.remote", fileTypes: ["remote"], commentTokens: ["//"] };"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/javascript\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });

    let dir = tempfile::tempdir().unwrap();
    let init = dir.path().join("init.js");
    std::fs::write(
        &init,
        format!(
            r#"
            import remote from "http://{addr}/remote.js";
            utter.languages.define("remote", remote);
            "#
        ),
    )
    .unwrap();

    let engine = JsEngine::new().unwrap();
    engine.eval_file(&init).unwrap();
    server.join().unwrap();

    let loader = engine.build_language_loader().unwrap();
    let lang = loader
        .language_for_filename(std::path::Path::new("x.remote"))
        .expect("remote language should be loaded");
    assert_eq!(loader.language(lang).config().language_id, "remote");
}

#[test]
fn language_api_builds_loader_with_servers() {
    let engine = JsEngine::new().unwrap();
    engine
        .eval_inline(
            r#"
            utter.languageServers.define("rust-analyzer", {
              command: "rust-analyzer",
              requiredRootPatterns: ["Cargo.toml"],
              config: { checkOnSave: true },
            });
            utter.languages.define("rust", {
              scope: "source.rust",
              fileTypes: ["rs"],
              commentTokens: ["//"],
              languageServers: ["rust-analyzer"],
              indent: { tabWidth: 4, unit: "    " },
            });
            "#,
        )
        .unwrap();

    let loader = engine.build_language_loader().unwrap();
    let lang = loader
        .language_for_filename(std::path::Path::new("main.rs"))
        .expect("rust language should be loaded");
    let config = loader.language(lang).config();
    assert_eq!(config.language_id, "rust");
    assert_eq!(config.comment_tokens, Some(vec!["//".to_string()]));
    assert_eq!(config.language_servers[0].name, "rust-analyzer");

    let server = loader
        .language_server_configs()
        .get("rust-analyzer")
        .expect("server config missing");
    assert_eq!(server.command, "rust-analyzer");
    assert_eq!(
        server.config.as_ref().unwrap()["checkOnSave"],
        serde_json::json!(true)
    );

    let err = engine
        .eval_inline("utter.languages.define('bad', { unknownField: true })")
        .unwrap_err();
    assert!(!err.is_empty());
    assert!(
        engine
            .build_language_loader()
            .unwrap()
            .language_for_filename(std::path::Path::new("x.bad"))
            .is_none()
    );
}

#[test]
fn no_builtin_languages_exist() {
    let engine = JsEngine::new().unwrap();
    let loader = engine.build_language_loader().unwrap();
    assert_eq!(loader.language_configs().len(), 0);
    assert!(
        loader
            .language_for_filename(std::path::Path::new("main.rs"))
            .is_none()
    );
    assert_eq!(
        helix_core::config::default_lang_loader()
            .language_configs()
            .len(),
        0
    );
}

#[test]
fn eval_file_supports_text_import_attributes() {
    let dir = tempfile::tempdir().unwrap();
    let queries = dir.path().join("queries");
    std::fs::create_dir_all(&queries).unwrap();
    let query_text = "; highlight\n((identifier) @variable)\n; \"quoted\" `tick`\n";
    std::fs::write(queries.join("highlights.scm"), query_text).unwrap();
    let init = dir.path().join("init.js");
    std::fs::write(
        &init,
        r#"
        import highlights from "./queries/highlights.scm" with { type: "text" };
        utter.languages.define("text-query-lang", {
          scope: "source.tql",
          fileTypes: ["tql"],
          queries: { highlights },
        });
        utter.commands.register("getHighlights", () => highlights, {
          description: "get imported query",
        });
        "#,
    )
    .unwrap();

    let engine = JsEngine::new().unwrap();
    engine.eval_file(&init).unwrap();
    assert_eq!(
        engine.call_command("getHighlights", "").unwrap().as_deref(),
        Some(query_text)
    );

    engine.build_language_loader().unwrap();
    assert_eq!(
        helix_loader::grammar::load_runtime_file("text-query-lang", "highlights.scm").unwrap(),
        query_text
    );
}

#[test]
fn no_builtin_queries_exist() {
    assert!(
        helix_loader::grammar::load_runtime_file(
            "definitely-not-registered-lang",
            "highlights.scm"
        )
        .is_err()
    );
}

#[test]
fn grammar_source_is_validated_and_built_locally() {
    let unique = format!(
        "test-grammar-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("parser.c"),
        r#"
        typedef struct TSLanguage TSLanguage;
        const TSLanguage *tree_sitter_test_grammar(void) {
            static char language = 0;
            return (const TSLanguage *)&language;
        }
        "#,
    )
    .unwrap();

    let engine = JsEngine::new().unwrap();
    let source_json = serde_json::to_string(dir.path().to_str().unwrap()).unwrap();
    engine
        .eval_inline(&format!(
            r#"
            utter.grammars.define("{unique}", {{
              source: {{ path: {source_json} }},
            }});
            "#
        ))
        .unwrap();

    let err = engine
        .eval_inline(
            r#"utter.grammars.define("bad-grammar", { source: { git: "https://example.com/x" } })"#,
        )
        .unwrap_err();
    assert!(err.contains("rev"), "unexpected error: {err}");

    engine.build_grammars().unwrap();

    let lib_path = helix_loader::cache_dir()
        .join("grammars")
        .join("lib")
        .join(format!("{unique}.{}", std::env::consts::DLL_EXTENSION));
    let meta_path = helix_loader::cache_dir()
        .join("grammars")
        .join("meta")
        .join(format!("{unique}.json"));
    assert!(
        lib_path.exists(),
        "library was not built at {}",
        lib_path.display()
    );
    assert!(meta_path.exists(), "metadata was not written");
    assert!(std::fs::metadata(&lib_path).unwrap().len() > 0);

    let _ = std::fs::remove_file(lib_path);
    let _ = std::fs::remove_file(meta_path);
}

#[test]
fn remote_module_disk_cache_survives_without_network() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let unique = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let language_id = format!("cache-{unique}");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let body =
        format!(r#"export default {{ scope: "source.cache", fileTypes: ["cache-{unique}"] }};"#);
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 2048];
        let _ = stream.read(&mut buf);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/javascript\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });

    let url = format!("http://{addr}/cache-test/{unique}/module.js");
    let dir = tempfile::tempdir().unwrap();
    let init = dir.path().join("init.js");
    std::fs::write(
        &init,
        format!(
            r#"
            import def from "{url}";
            utter.languages.define("{language_id}", def);
            "#
        ),
    )
    .unwrap();

    let engine1 = JsEngine::new().unwrap();
    engine1.eval_file(&init).unwrap();
    server.join().unwrap();

    // The server is gone; a second engine must reuse the disk cache.
    let engine2 = JsEngine::new().unwrap();
    engine2.eval_file(&init).unwrap();
    let loader = engine2.build_language_loader().unwrap();
    assert!(
        loader
            .language_for_filename(std::path::Path::new(&format!("x.cache-{unique}")))
            .is_some()
    );

    let parsed = url::Url::parse(&url).unwrap();
    let (source_path, meta_path) = super::module::disk_cache_paths(&parsed).unwrap();
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_file(meta_path);
}

#[test]
fn force_reload_refetches_remote_module() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let unique = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let language_id = format!("reload-{unique}");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let bodies = [
        format!(
            r##"export default {{ scope: "source.reload", fileTypes: ["{language_id}"], commentTokens: ["//"] }};"##
        ),
        format!(
            r##"export default {{ scope: "source.reload", fileTypes: ["{language_id}"], commentTokens: ["#"] }};"##
        ),
    ];
    let server = std::thread::spawn(move || {
        for body in bodies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/javascript\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).unwrap();
        }
    });

    let url = format!("http://{addr}/reload-test/{unique}/module.js");
    let dir = tempfile::tempdir().unwrap();
    let init = dir.path().join("init.js");
    std::fs::write(
        &init,
        format!(
            r#"
            import def from "{url}";
            utter.languages.define("{language_id}", def);
            "#
        ),
    )
    .unwrap();

    JsEngine::new().unwrap().eval_file(&init).unwrap();

    let engine = JsEngine::with_reload(true).unwrap();
    engine.eval_file(&init).unwrap();
    server.join().unwrap();
    let loader = engine.build_language_loader().unwrap();
    let lang = loader
        .language_for_filename(std::path::Path::new(&format!("x.{language_id}")))
        .expect("reloaded language should be loaded");
    assert_eq!(
        loader.language(lang).config().comment_tokens,
        Some(vec!["#".to_string()])
    );

    let parsed = url::Url::parse(&url).unwrap();
    let (source_path, meta_path) = super::module::disk_cache_paths(&parsed).unwrap();
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_file(meta_path);
}
