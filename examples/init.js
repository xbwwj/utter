// Example Utter V0 configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).

// Language definitions are normal ES modules with export default / named exports.
// Local imports work relative to init.js; remote modules can be imported by URL:
//   import rust from "https://raw.githubusercontent.com/<owner>/<repo>/<ref>/languages/rust.js";
//   utter.languages.define("rust", rust);
import foo from "./languages/foo.js";
utter.languages.define("foo", foo);

// Tree-sitter grammars are user-configured and compiled on startup into
// ~/.cache/utter/grammars. Example:
//
// utter.grammars.define("foo", {
//   source: {
//     git: "https://github.com/tree-sitter/tree-sitter-foo",
//     rev: "v0.0.1",
//     // subpath: "subdir",
//   },
// });
//
// Local grammar source is also supported:
// utter.grammars.define("foo", { source: { path: "./grammars/tree-sitter-foo" } });

// Common self-registering language examples are in examples/languages/:
//   markdown.js, javascript.js, typescript.js, rust.js, c.js, python.js
// Markdown is enabled here so `foo.md` has highlighting. Other languages are
// commented out to avoid fetching/building all grammars on first startup;
// uncomment the ones you want:
//
import "./languages/markdown.js";
import "./plugins/render-markdown.js";
import "./languages/javascript.js";
import "./languages/typescript.js";
import "./languages/rust.js";
import "./languages/c.js";
import "./languages/python.js";
//
// From a remote repository, import the raw JS module directly:
// import "https://raw.githubusercontent.com/<owner>/<repo>/<ref>/examples/languages/rust.js";

// Only `base_transparent` is built in. Other themes are defined from JS;
// this module imports the Everforest Dark example theme.
import "./themes/everforest-dark.js";

utter.options.theme = "everforest-dark";
utter.options.lineNumber = "relative";
utter.options.softWrap.enable = true;

utter.commands.register("hello", ({ args }) => `hello ${args}`, {
  description: "Say hello to args",
});

utter.commands.register(
  "path",
  () => utter.editor.getCurrentPath() ?? "[no file]",
  { description: "Print current file path" },
);

utter.keymaps.set("normal", "C-s", ":write", { description: "Save file" });
utter.keymaps.set("normal", "x", ":hello 123", { description: "Say hello" });
