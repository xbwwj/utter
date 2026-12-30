// Example Utter configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).
//
// Reusable language, theme and plugin exts live in `exts/` in the Utter
// repository and are imported with `gh:` GitHub shorthand URLs, so this config
// can be copied as-is.

// Markdown language (with markdown_inline for table cells and inline markup).
import "gh:xbwwj/utter@main/exts/languages/markdown.js";
// Rust language, also used for ```rust fenced code blocks inside Markdown.
import "gh:xbwwj/utter@main/exts/languages/rust.js";
// Markdown rendering: tables, todo checkboxes, code block backgrounds, links.
import "gh:xbwwj/utter@main/exts/plugins/render-markdown.js";
// Reusable theme module.
import "gh:xbwwj/utter@main/exts/themes/everforest-dark.js";

// More reusable languages:
import "gh:xbwwj/utter@main/exts/languages/javascript.js";
import "gh:xbwwj/utter@main/exts/languages/typescript.js";
import "gh:xbwwj/utter@main/exts/languages/c.js";
import "gh:xbwwj/utter@main/exts/languages/python.js";
import "gh:xbwwj/utter@main/exts/languages/json.js";
import "gh:xbwwj/utter@main/exts/languages/yaml.js";
import "gh:xbwwj/utter@main/exts/languages/toml.js";
import "gh:xbwwj/utter@main/exts/languages/bash.js";
import "gh:xbwwj/utter@main/exts/languages/cpp.js";
import "gh:xbwwj/utter@main/exts/languages/go.js";
import "gh:xbwwj/utter@main/exts/languages/swift.js";
import "gh:xbwwj/utter@main/exts/languages/java.js";
import "gh:xbwwj/utter@main/exts/languages/kotlin.js";
import "gh:xbwwj/utter@main/exts/languages/c-sharp.js";
import "gh:xbwwj/utter@main/exts/languages/lua.js";
import "gh:xbwwj/utter@main/exts/languages/haskell.js";
import "gh:xbwwj/utter@main/exts/languages/r.js";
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
// Equivalent to Helix's [editor.cursor-shape]
utter.options.cursorShape = {
  normal: "block",
  insert: "bar",
  select: "underline",
};

utter.commands.register("hello", ({ args }) => `hello ${args}`, {
  description: "Say hello to args",
});

utter.commands.register(
  "path",
  () => utter.editor.getCurrentPath() ?? "[no file]",
  { description: "Print current file path" },
);

utter.keymaps.set("normal", "C-s", ":write", { description: "Save file" });
