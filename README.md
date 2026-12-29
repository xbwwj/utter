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

```js
utter.configure({
  theme: "catppuccin_mocha",
  editor: { "line-number": "relative" },
  keys: { normal: { x: ":hello world" } },
});

utter.command("hello", (args) => `hello ${args}`, { doc: "Say hello" });
```

Runtime editor API:

- `utter.editor.setStatus(msg)`
- `utter.editor.setError(msg)`
- `utter.editor.currentPath()`
- `utter.editor.text()`
- `utter.editor.selection()`

Command line:

- `:js <code>` evaluates JavaScript in the same runtime as `init.js`.
- `:name args` calls a command registered with `utter.command`.
- `:` completion includes JS commands and their `{ doc }`.

See `examples/init.js` and `../V0.md` for details.
