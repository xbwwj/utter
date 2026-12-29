# Utter

Utter is a text editor built on Helix components with a JavaScript config and
plugin system powered by rquickjs.

## Build

```sh
cargo build
cargo test
```

Dependencies:

- Unmodified Helix crates come from
  `https://github.com/helix-editor/helix` pinned to rev
  `ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4`.
- `helix-term` is vendored under `vendor/helix-term` because Utter adds a small
  scripting seam to its private command dispatch/completion code.
- `helix-view` is vendored under `vendor/helix-view` because Utter changes its
  private theme loader/embedded theme handling.
- `helix-loader` is vendored under `vendor/helix-loader` to remove the embedded
  `languages.toml` data and all TOML config file loading. Unmodified Helix crates
  are redirected to the vendored crates via Cargo `[patch]`.

The V0 build skips tree-sitter grammar compilation by default (see
`.cargo/config.toml`). Runtime assets are loaded from the repository's
`helix/runtime` in debug builds, or from `HELIX_RUNTIME` if set.

## Run

```sh
cargo run -- -c examples/init.js some-file.txt
```

Without `-c`, Utter reads `$XDG_CONFIG_HOME/utter/init.js` (falling back to
`~/.config/utter/init.js`). If the file is missing, defaults are used.

## JS API (V0)

`init.js` is evaluated as an ES module, so `import`/`export` work. Imports may
reference local files or remote raw GitHub URLs. ES module imports are cached
under `~/.cache/utter/deps/...` (Deno-style):

```text
~/.cache/utter/
  deps/https/<host>/<url-path>          # cached remote source
  deps/https/<host>/<url-path>.meta.json
  gen/                                  # reserved for compiled bytecode
  grammars/
    sources/<name>/                     # git checkout of grammar source
    lib/<name>.<so|dylib|dll>           # compiled parser
    meta/<name>.json
```

- `UTTER_CACHE_DIR` overrides the cache root
- `UTTER_RELOAD=1` (or non-empty) bypasses cached remote modules and refetches

Tree-sitter queries are imported as text using import attributes and registered
on the language:

```js
import highlights from "https://raw.githubusercontent.com/.../highlights.scm" with { type: "text" };

utter.languages.define("foo", {
  scope: "source.foo",
  fileTypes: ["foo"],
  grammar: "foo",
  queries: { highlights },
});
```

Grammars are configured from JS and compiled on demand on startup; there are no
built-in grammars or queries:

```js
utter.grammars.define("foo", {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-foo",
    rev: "v0.0.1",
    // subpath: "optional-dir",
  },
});
```

```js
// languages/foo.js
export default { scope: "source.foo", fileTypes: ["foo"], commentTokens: ["#"] };

// init.js
import foo from "./languages/foo.js";
import rust from "https://raw.githubusercontent.com/<owner>/<repo>/<ref>/languages/rust.js";

utter.languages.define("foo", foo);
utter.languages.define("rust", rust);

utter.languageServers.define("rust-analyzer", {
  command: "rust-analyzer",
  config: { checkOnSave: true },
});
```

There are no built-in language definitions and no TOML config files
(`config.toml`, `languages.toml`, etc. are not read). The API follows
browser-style lowerCamelCase naming and Neovim-like settings:

```js
utter.themes.define("my-theme", {
  inherits: "base_transparent",
  palette: { accent: "#7aa2f7" },
  keyword: { fg: "accent", modifiers: ["italic"] },
});

utter.options.theme = "my-theme";
utter.options.lineNumber = "relative";
utter.options.softWrap.enable = true;

utter.commands.register(
  "hello",
  ({ args }) => `hello ${args}`,
  { description: "Say hello" },
);

utter.keymaps.set("normal", "x", ":hello world", { description: "Say hello" });
```

Themes:

- The only built-in theme is `base_transparent` (transparent background, ANSI
  palette); it is also the default theme.
- No other themes are embedded or loaded from the Helix runtime/config theme
  directories. Define all other themes with `utter.themes.define(name, def)`.
- Theme definitions use Helix theme syntax: `palette`, `inherits`, scope keys
  such as `"ui.background"`, `keyword`, `string`, etc.
- Definitions are validated immediately; invalid definitions throw and are not
  registered. `:theme <name>` and tab completion see registered themes.

Runtime editor API:

- `utter.editor.setStatus(msg)`
- `utter.editor.setError(msg)`
- `utter.editor.getCurrentPath()`
- `utter.editor.getText()`
- `utter.editor.getSelection()`

Options are validated when assigned and are only writable during startup
configuration. Keymaps use Helix key notation (`C-s`, `space h`); `<C-s>` is
also accepted. V0 keymap values are command strings only.

Command line:

- `:js <code>` evaluates JavaScript in the same runtime as `init.js`.
- `:name args` calls a command registered with `utter.commands.register`.
- `:` completion includes JS commands and their `{ description }`.

Languages:

- `utter.languages.define(id, definition)` registers/merges a language.
  Fields use camelCase and follow Helix language config fields
  (`fileTypes`, `commentTokens`, `indent`, `languageServers`, `formatter`, ...).
- `utter.languageServers.define(name, definition)` registers/merges an LSP server
  definition; its `config` payload is preserved verbatim (no key conversion).
- Both APIs are startup-only and validate definitions immediately.
- No built-in languages are provided.
- `utter.grammars.define(name, { source })` configures Tree-sitter grammar
  sources (`git`/`rev`/`subpath` or local `path`); missing grammars are fetched
  and compiled into `~/.cache/utter/grammars` at startup.
- `queries` on a language is an object of imported text strings
  (`highlights`, `injections`, `locals`, `indents`, `textobjects`, `tags`,
  `rainbows`); no built-in query files are loaded.

### Example theme module

`examples/themes/everforest-dark.js` provides the Everforest Dark Medium theme
as a self-registering JS module:

```js
import "./themes/everforest-dark.js";
utter.options.theme = "everforest-dark";
```

### Example language modules

Ready-to-import examples live in `examples/languages/`:

- `markdown.js`
- `javascript.js`
- `typescript.js`
- `rust.js`
- `c.js`
- `python.js`

Each module is self-registering on import (`utter.grammars.define`,
`utter.languageServers.define`, `utter.languages.define`) and imports its
Tree-sitter queries as text from pinned raw GitHub URLs:

```js
import "./languages/rust.js";
// or from a remote raw URL:
import "https://raw.githubusercontent.com/<owner>/<repo>/<ref>/examples/languages/rust.js";
```

`examples/languages/foo.js` remains the minimal export-default example used by
`examples/init.js`.

See `examples/init.js`, `examples/languages/`, and `../V0.md` for details.
