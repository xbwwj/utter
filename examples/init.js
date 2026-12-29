// Example Utter V0 configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).

// Language definitions are normal ES modules with export default / named exports.
// Local imports work relative to init.js; remote modules can be imported by URL:
//   import rust from "https://raw.githubusercontent.com/<owner>/<repo>/<ref>/languages/rust.js";
//   utter.languages.define("rust", rust);
import foo from "./languages/foo.js";
utter.languages.define("foo", foo);

// Only `base_transparent` is built in. Define other themes from JS.
utter.themes.define("example-dark", {
  inherits: "base_transparent",
  palette: {
    accent: "#7aa2f7",
    string: "#9ece6a",
  },
  keyword: { fg: "accent", modifiers: ["italic"] },
  string: "string",
});

utter.options.theme = "example-dark";
utter.options.lineNumber = "relative";
utter.options.softWrap.enable = true;

utter.commands.register(
  "hello",
  ({ args }) => `hello ${args}`,
  { description: "Say hello to args" },
);

utter.commands.register(
  "path",
  () => utter.editor.getCurrentPath() ?? "[no file]",
  { description: "Print current file path" },
);

utter.keymaps.set("normal", "C-s", ":write", { description: "Save file" });
utter.keymaps.set("normal", "x", ":hello 123", { description: "Say hello" });
