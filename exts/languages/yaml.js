// YAML Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/yaml.js";

const rev = "0e36bed171768908f331ff7dff9d956bae016efb";
import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/yaml/highlights.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/ikatyang/tree-sitter-yaml",
    rev,
  },
};

export const languageServer = {
  command: "yaml-language-server",
  args: ["--stdio"],
};

export const language = {
  scope: "source.yaml",
  injectionRegex: "yml|yaml",
  fileTypes: ["yml", "yaml", "sublime-syntax", "bu"],
  commentTokens: ["#"],
  languageServers: ["yaml-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "yaml",
  queries: { highlights },
};

utter.grammars.define("yaml", grammar);
utter.languageServers.define("yaml-language-server", languageServer);
utter.languages.define("yaml", language);

export default language;
