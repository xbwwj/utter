// JSON Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/json.js";

const rev = "001c28d7a29832b06b0e831ec77845553c89b56d";
import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/json/highlights.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-json",
    rev,
  },
};

export const languageServer = {
  command: "vscode-json-language-server",
  args: ["--stdio"],
  config: { provideFormatter: true, json: { validate: { enable: true } } },
};

export const language = {
  scope: "source.json",
  injectionRegex: "json",
  fileTypes: [
    "json",
    "jsonl",
    "arb",
    "ipynb",
    "geojson",
    "gltf",
    "webmanifest",
    "avsc",
    "ldtk",
    "ldtkl",
    "tfstate",
  ],
  roots: ["package.json", "tsconfig.json", "jsconfig.json"],
  languageServers: ["vscode-json-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "json",
  queries: { highlights },
};

utter.grammars.define("json", grammar);
utter.languageServers.define("vscode-json-language-server", languageServer);
utter.languages.define("json", language);

export default language;
