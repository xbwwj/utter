// Rust Tree-sitter language example (self-registering on import).
// Import locally: import "./languages/rust.js";
// Or remotely: import "https://raw.githubusercontent.com/<owner>/<repo>/<ref>/examples/languages/rust.js";

const rev = "77a3747266f4d621d0757825e6b11edcbf991ca5";

import highlights from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-rust/77a3747266f4d621d0757825e6b11edcbf991ca5/queries/highlights.scm" with { type: "text" };
import injections from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-rust/77a3747266f4d621d0757825e6b11edcbf991ca5/queries/injections.scm" with { type: "text" };
import tags from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-rust/77a3747266f4d621d0757825e6b11edcbf991ca5/queries/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-rust",
    rev,
  },
};

export const languageServer = {
  command: "rust-analyzer",
};

export const language = {
  scope: "source.rust",
  injectionRegex: "rs|rust",
  fileTypes: ["rs"],
  roots: ["Cargo.toml", "Cargo.lock"],
  shebangs: ["rust-script", "cargo"],
  autoFormat: true,
  commentTokens: ["//", "///", "//!"],
  blockCommentTokens: [
    { start: "/*", end: "*/" },
    { start: "/**", end: "*/" },
    { start: "/*!", end: "*/" },
  ],
  languageServers: ["rust-analyzer"],
  indent: { tabWidth: 4, unit: "    " },
  persistentDiagnosticSources: ["rustc", "clippy"],
  autoPairs: { "(": ")", "{": "}", "[": "]", '"': '"', "`": "`" },
  grammar: "rust",
  queries: { highlights, injections, tags },
};

utter.grammars.define("rust", grammar);
utter.languageServers.define("rust-analyzer", languageServer);
utter.languages.define("rust", language);

export default language;
