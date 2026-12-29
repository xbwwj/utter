// Example Utter V0 configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).

utter.options.theme = "catppuccin_mocha";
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
