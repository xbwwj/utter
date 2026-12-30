// Example Utter configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).
//
// Reusable language, theme and plugin exts live in `exts/` in the Utter
// repository. In this checkout they are imported by relative path so local
// edits take effect immediately. When copying this config outside the repo,
// replace `../exts/` with `gh:xbwwj/utter@main/exts/`.

// Markdown language (with markdown_inline for table cells and inline markup).
import "../exts/languages/markdown.js";
// Rust language, also used for ```rust fenced code blocks inside Markdown.
import "../exts/languages/rust.js";
// Markdown rendering: tables, todo checkboxes, code block backgrounds, links.
import "../exts/plugins/render-markdown.js";
// Reusable theme module.
import "../exts/themes/everforest-dark.js";

// More reusable languages:
import "../exts/languages/javascript.js";
import "../exts/languages/typescript.js";
import "../exts/languages/c.js";
import "../exts/languages/python.js";
import "../exts/languages/json.js";
import "../exts/languages/yaml.js";
import "../exts/languages/toml.js";
//
// Custom language example (define a language in your own module):
// import foo from "gh:xbwwj/utter@main/examples/languages/foo.js";
// utter.languages.define("foo", foo);

// Use Bun's built-in formatter for Markdown and JavaScript/TypeScript files.
const bunFormatter = {
  command: "bun",
  args: ["fmt", "--stdin-filepath=%{file_path_absolute}"],
};
utter.languages.define("markdown", { formatter: bunFormatter });
utter.languages.define("javascript", { formatter: bunFormatter });
utter.languages.define("typescript", { formatter: bunFormatter });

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
