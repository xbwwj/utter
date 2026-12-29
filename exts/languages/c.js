// C Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "https://raw.githubusercontent.com/xbwwj/utter/main/modules/languages/c.js";

const rev = "b780e47fc780ddc8da13afa35a3f4ed5c157823d";

import highlights from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-c/b780e47fc780ddc8da13afa35a3f4ed5c157823d/queries/highlights.scm" with { type: "text" };
import tags from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-c/b780e47fc780ddc8da13afa35a3f4ed5c157823d/queries/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-c",
    rev,
  },
};

export const languageServer = {
  command: "clangd",
};

export const language = {
  scope: "source.c",
  injectionRegex: "c",
  fileTypes: ["c"],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["clangd"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "c",
  queries: { highlights, tags },
};

utter.grammars.define("c", grammar);
utter.languageServers.define("clangd", languageServer);
utter.languages.define("c", language);

export default language;
