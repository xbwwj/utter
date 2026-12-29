// Example Utter V0 configuration.
// Copy to ~/.config/utter/init.js (or pass with `-c`).

utter.configure({
  theme: "catppuccin_mocha",
  editor: {
    // kebab-case matches helix config names; camelCase is also accepted.
    "line-number": "relative",
    "soft-wrap": { enable: true },
  },
  keys: {
    normal: {
      // Builtin command.
      "C-s": ":write",
      // JS-defined command, defined below.
      x: ":hello 123",
    },
  },
});

utter.command(
  "hello",
  (args) => {
    return `hello ${args}`;
  },
  { doc: "Say hello to args" },
);

utter.command(
  "path",
  () => {
    return utter.editor.currentPath() ?? "[no file]";
  },
  { doc: "Print current file path" },
);
