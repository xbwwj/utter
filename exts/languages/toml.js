// TOML Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/toml.js";

const rev = "64b56832c2cffe41758f28e05c756a3a98d16f41";
import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/toml/highlights.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter-grammars/tree-sitter-toml",
    rev,
  },
};

export const languageServer = {
  command: "taplo",
  args: ["lsp", "stdio"],
};

export const language = {
  scope: "source.toml",
  injectionRegex: "toml",
  fileTypes: ["toml"],
  commentTokens: ["#"],
  languageServers: ["taplo"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "toml",
  queries: { highlights },
};

utter.grammars.define("toml", grammar);
utter.languageServers.define("taplo", languageServer);
utter.languages.define("toml", language);

export default language;
