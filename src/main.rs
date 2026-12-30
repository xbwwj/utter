use std::rc::Rc;

use anyhow::{Context, Result};
use helix_term::application::Application;
use helix_term::args::Args;
use helix_term::config::Config;
use log::LevelFilter;

mod config;
mod js;
#[cfg(test)]
mod tests;

fn setup_logging(verbosity: u64) -> Result<()> {
    let level = match verbosity {
        0 => LevelFilter::Warn,
        1 => LevelFilter::Info,
        2 => LevelFilter::Debug,
        _ => LevelFilter::Trace,
    };
    helix_term::logging::init_file(level, &helix_loader::log_file())
        .context("failed to initialize logging")?;
    Ok(())
}

#[cfg(debug_assertions)]
fn ensure_dev_runtime() {
    if std::env::var_os("HELIX_RUNTIME").is_some() {
        return;
    }
    let Some(repo_root) = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent() else {
        return;
    };
    let runtime = repo_root.join("helix").join("runtime");
    if runtime.is_dir() {
        // SAFETY: called at startup before any threads are spawned.
        unsafe {
            std::env::set_var("HELIX_RUNTIME", runtime);
        }
    }
}

#[cfg(not(debug_assertions))]
fn ensure_dev_runtime() {}

fn print_help() {
    println!(
        "\
utter {}

USAGE:
    utter [OPTIONS] [files]...

OPTIONS:
    -c, --config <file>    Path to the JS config file (default: ~/.config/utter/init.js)
    -r, --refresh          Refetch cached remote JS modules
    -w, --working-dir <dir> Set the initial working directory
    -v                     Increase logging verbosity
    --vsplit               Open files in vertical splits
    --hsplit               Open files in horizontal splits
    -h, --help             Print help
    -V, --version          Print version
",
        env!("CARGO_PKG_VERSION")
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    ensure_dev_runtime();

    let args = Args::parse_args().context("could not parse arguments")?;

    if args.display_help {
        print_help();
        return Ok(());
    }
    if args.display_version {
        println!("utter {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    helix_loader::initialize_log_file(args.log_file.clone());
    setup_logging(args.verbosity)?;

    // Application::new depends on the working directory being set first.
    if let Some(path) = &args.working_directory {
        helix_stdx_env_set_current_dir(path)?;
    } else if let Some((path, _)) = args.files.first().filter(|p| p.0.is_dir()) {
        helix_stdx_env_set_current_dir(path)?;
    } else if let Err(err) = std::env::current_dir() {
        eprintln!("Couldn't determine the current working directory: {err}");
        eprintln!("Check that it still exists, or pass an initial directory with `--working-dir`");
        return Ok(());
    }

    let js_host = Rc::new(js::JsHost::with_reload(args.refresh).map_err(anyhow::Error::msg)?);
    // Install before evaluating/parsing the config: keymap parsing resolves
    // custom `:cmd` names through the scripting host.
    helix_term::scripting::install_host(js_host.clone());
    let config_path = config::config_file(args.config_file.as_deref());
    helix_loader::initialize_config_file(Some(config_path.clone()));

    if config_path.exists() {
        eprintln!("[utter] loading JS config: {}", config_path.display());
    } else {
        eprintln!(
            "[utter] no JS config found at {}, using defaults",
            config_path.display()
        );
    }

    let config = if config_path.exists() {
        match js_host.engine().eval_file(&config_path) {
            Ok(()) => {
                eprintln!("[utter] JS config loaded: {}", config_path.display());
                let patch = js_host.engine().config_patch();
                match js::config::build_config(&patch) {
                    Ok(config) => config,
                    Err(err) => {
                        log::error!("Invalid JS config in {}: {err}", config_path.display());
                        eprintln!("Invalid JS config in {}: {err}", config_path.display());
                        Config::default()
                    }
                }
            }
            Err(err) => {
                log::error!("Failed to evaluate {}: {err}", config_path.display());
                eprintln!("Failed to evaluate {}: {err}", config_path.display());
                Config::default()
            }
        }
    } else {
        log::info!(
            "No JS config found at {}, using defaults",
            config_path.display()
        );
        Config::default()
    };

    let workspace_trust =
        helix_loader::workspace_trust::WorkspaceTrust::new((&config.editor.workspace_trust).into());

    let lang_loader = match js_host.engine().build_language_loader() {
        Ok(loader) => loader,
        Err(err) => {
            log::error!("Invalid JS language config: {err}");
            eprintln!("Invalid JS language config: {err}");
            helix_core::config::default_lang_loader()
        }
    };

    if let Err(err) = js_host.engine().build_grammars() {
        log::error!("Failed to build configured grammars: {err}");
        eprintln!("[utter] failed to build configured grammars: {err}");
    }

    eprintln!("[utter] starting editor");
    let mut app = Application::new(args, config, lang_loader, workspace_trust)
        .context("unable to start Utter")?;
    let mut events = app.event_stream();
    let exit_code = app.run(&mut events).await?;

    // Keep the host alive until the event loop has shut down.
    drop(js_host);
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
    Ok(())
}

fn helix_stdx_env_set_current_dir(path: &std::path::Path) -> Result<()> {
    std::env::set_current_dir(path)
        .with_context(|| format!("failed to set working directory to {}", path.display()))
}
