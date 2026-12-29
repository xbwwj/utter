// Example Utter configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).
//
// Reusable language, theme and plugin exts live in `exts/` in the Utter
// repository and are imported from absolute raw GitHub URLs, so this config can
// be copied as-is.

// Markdown language (with markdown_inline for table cells and inline markup).
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/markdown.js";
// Rust language, also used for ```rust fenced code blocks inside Markdown.
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/rust.js";
// Markdown rendering: tables, todo checkboxes, code block backgrounds, links.
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/plugins/render-markdown.js";
// Reusable theme module.
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/themes/everforest-dark.js";

// More reusable languages:
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/javascript.js";
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/typescript.js";
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/c.js";
import "https://raw.githubusercontent.com/xbwwj/utter/main/exts/languages/python.js";
//
// Custom language example (define a language in your own module):
// import foo from "https://raw.githubusercontent.com/xbwwj/utter/main/examples/languages/foo.js";
// utter.languages.define("foo", foo);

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
