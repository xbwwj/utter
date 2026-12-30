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
  scripting seam to its private command dispatch/completion code and a render
  hook for plugin decorations.
- `helix-view` is vendored under `vendor/helix-view` because Utter changes its
  private theme loader/embedded theme handling and adds the plugin decoration
  store/rendering annotations.
- `helix-core` is vendored under `vendor/helix-core` because Utter extends text
  annotations with conceal ranges, owned styled inline text and syntax layer
  enumeration for plugin queries.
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

Pass `-r` / `--refresh` to bypass cached remote JS modules and refetch them:

```sh
cargo run -- --refresh -c ~/.config/utter/init.js some-file.txt
```

Without `-c`, Utter reads `$XDG_CONFIG_HOME/utter/init.js` (falling back to
`~/.config/utter/init.js`). If the file is missing, defaults are used.

Reusable modules (languages, themes, plugins) live in `exts/` at the repo
root. `examples/init.js` is directly copyable and imports them with `gh:` GitHub
shorthand URLs such as `gh:xbwwj/utter@main/exts/languages/rust.js`.
For local development, import the same files with relative paths instead.

## JS API (V0)

`init.js` is evaluated as an ES module, so `import`/`export` work. Imports may
reference local files, `gh:` GitHub shorthand URLs, or full `http(s)` URLs.

```text
gh:<owner>/<repo>[@<ref>]/<path>
```

`gh:` imports are backed by shallow git checkouts, one per
`owner/repo@ref`, so multiple modules/queries from the same repository reuse a
single fetch:

- `gh:owner/repo@ref/path` → checkout of `https://github.com/owner/repo.git` at `ref`
- `gh:owner/repo/path` → checkout of the repository's default branch (`HEAD`)

The checkout is cached under `~/.cache/utter/git/<owner>/<repo>/<ref>/repo` and
all imported files are read from that local checkout. If git checkout fails
(for example git is unavailable or a ref cannot be fetched), Utter logs a
warning and falls back to the raw GitHub URL
(`https://raw.githubusercontent.com/owner/repo/ref/path`) with the HTTP disk
cache below.

`<ref>` can be a branch, tag, or commit hash. Branches containing `/` need to be
percent-encoded (for example `feature%2Ffoo`).

ES module imports are cached under `~/.cache/utter/` (Deno-style):

```text
~/.cache/utter/
  git/<owner>/<repo>/<ref>/repo/        # shallow git checkout for gh: imports
  git/<owner>/<repo>/<ref>/meta.json
  deps/https/<host>/<url-path>          # cached http(s)/raw fallback source
  deps/https/<host>/<url-path>.meta.json
  gen/                                  # reserved for compiled bytecode
  grammars/
    sources/<name>/                     # git checkout of grammar source
    lib/<name>.<so|dylib|dll>           # compiled parser
    meta/<name>.json
```

- `UTTER_CACHE_DIR` overrides the cache root
- `-r` / `--refresh` (or `UTTER_RELOAD=1`) bypasses cached `gh:` checkouts and
  HTTP modules and refetches them

Tree-sitter queries are imported as text using import attributes and registered
on the language:

```js
import highlights from "gh:tree-sitter/tree-sitter-foo@<rev>/queries/highlights.scm" with { type: "text" };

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
// examples/languages/foo.js
export default { scope: "source.foo", fileTypes: ["foo"], commentTokens: ["#"] };

// init.js
import foo from "gh:xbwwj/utter@main/examples/languages/foo.js";
utter.languages.define("foo", foo);

// Reusable language modules self-register on import:
import "gh:xbwwj/utter@main/exts/languages/rust.js";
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

Rendering / plugin API:

- `utter.events.on("render", handler)` registers a callback invoked before each
  frame is composed. `ctx` contains `bufferId`, `language`, `path`, `revision`,
  `mode`, `cursor: { row, col }`, `width`, `height` and `lineCount`.
  The callback should call `utter.decorations.set(...)` synchronously.
- `utter.decorations.set(name, marks)` attaches a visual decoration layer to the
  current document; `utter.decorations.clear(name)` removes it. Positions are
  zero-based document rows and character (Unicode scalar) columns.

  Marks are plain objects with a `type`:

  - `{ type: "hide", range }` hides a source range.
  - `{ type: "replace", range, content }` hides a range and renders `content` in
    its place.
  - `{ type: "text", at: { row, col }, content }` inserts inline virtual text.
  - `{ type: "highlight", range, style }` patches a highlight over a range.
  - `{ type: "lineBackground", startRow, endRow, style }` fills full visual line
    backgrounds for a row range.
  - `{ type: "virtualLines", row, placement: "above" | "below", lines }` inserts
    virtual lines around a document row.

  `range` is `{ start: { row, col }, end: { row, col } }`. `content` is a string
  or an array of strings / `{ text, style }` spans. `style` is either a theme
  highlight scope (e.g. `"markup.link.url"`) or a theme TOML style object
  (`{ fg: "#ff0000", bg: "gray", modifiers: ["bold"] }`). Marks are hidden while
  the cursor is on their row (anti-conceal) unless `keepOnCursorLine: true`.
- `utter.text.width(text)` returns the terminal display width of a string.
- `utter.treesitter.query(language, source)` compiles/reuses a Tree-sitter query
  for a configured language; `.captures()` returns `{ capture, node }` entries
  for the current document (including injected layers). Node objects expose
  `type`, `start`/`end` positions, `text` and `children`.
- `exts/plugins/render-markdown.js` is a reusable plugin implementing
  tables, todo checkboxes, code block backgrounds, links, block quotes, and
  list/heading highlighting. It uses the `markdown_inline` grammar/language
  defined in `exts/languages/markdown.js`; try it with `examples/render-markdown.md`.
  Like render-markdown.nvim's `render_modes`, it only renders in the modes
  listed in its `renderModes` config (default `["normal"]`); select and insert
  modes show the raw markdown source while keeping the tree-sitter highlight
  decorations.

Reusable modules live in `exts/`:

- `exts/languages/{markdown,rust,javascript,typescript,c,cpp,go,swift,java,kotlin,c-sharp,lua,haskell,r,python,json,yaml,toml,bash}.js`
- `exts/plugins/render-markdown.js`
- `exts/themes/everforest-dark.js`

They are imported with `gh:` shorthand URLs, for example:

```js
import "gh:xbwwj/utter@main/exts/languages/rust.js";
import "gh:xbwwj/utter@main/exts/plugins/render-markdown.js";
```

`examples/` contains directly copyable configuration examples and custom module
templates (`examples/init.js`, `examples/languages/foo.js`,
`examples/queries/foo/highlights.scm`, `examples/render-markdown.md`).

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

### Theme modules

`exts/themes/everforest-dark.js` provides the Everforest Dark Medium theme
as a self-registering JS module:

```js
import "gh:xbwwj/utter@main/exts/themes/everforest-dark.js";
utter.options.theme = "everforest-dark";
```

### Language modules

Reusable language modules live in `exts/languages/`:

- `markdown.js`
- `javascript.js`
- `typescript.js`
- `rust.js`
- `c.js`
- `python.js`
- `json.js`
- `yaml.js`
- `toml.js`
- `bash.js` (sh/bash/zsh and other shell script file types)
- `cpp.js`
- `go.js`
- `swift.js`
- `java.js`
- `kotlin.js`
- `c-sharp.js`
- `lua.js`
- `haskell.js`
- `r.js`

Each module is self-registering on import (`utter.grammars.define`,
`utter.languageServers.define`, `utter.languages.define`) and imports its
Tree-sitter queries as text from pinned `gh:` URLs:

```js
import "gh:xbwwj/utter@main/exts/languages/rust.js";
```

`examples/languages/foo.js` is a minimal export-default custom language template
that can also be imported from its `gh:` URL and registered with
`utter.languages.define("foo", foo)`.

See `examples/init.js`, `exts/`, and `../V0.md` for details.
