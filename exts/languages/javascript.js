// JavaScript Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "https://raw.githubusercontent.com/xbwwj/utter/main/modules/languages/javascript.js";

const rev = "58404d8cf191d69f2674a8fd507bd5776f46cb11";

import highlights from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-javascript/58404d8cf191d69f2674a8fd507bd5776f46cb11/queries/highlights.scm" with { type: "text" };
import injections from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-javascript/58404d8cf191d69f2674a8fd507bd5776f46cb11/queries/injections.scm" with { type: "text" };
import locals from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-javascript/58404d8cf191d69f2674a8fd507bd5776f46cb11/queries/locals.scm" with { type: "text" };
import tags from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-javascript/58404d8cf191d69f2674a8fd507bd5776f46cb11/queries/tags.scm" with { type: "text" };

// Utter's Tree-sitter query engine does not support the `#offset!` predicate
// used by the upstream Ember/Glimmer injection pattern. Drop that pattern so
// the rest of the JavaScript injection query can compile and highlighting
// works.
const unsupportedGlimmerInjection = `(call_expression
  function: ((identifier) @_name
             (#eq? @_name "hbs"))
  arguments: ((template_string) @glimmer
              (#offset! @glimmer 0 1 0 -1)))
`;
const sanitizedInjections = injections.replace(unsupportedGlimmerInjection, "");

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-javascript",
    rev,
  },
};

export const languageServer = {
  command: "typescript-language-server",
  args: ["--stdio"],
};

export const language = {
  scope: "source.js",
  languageId: "javascript",
  injectionRegex: "(js|javascript)",
  fileTypes: ["js", "mjs", "cjs", "es6"],
  shebangs: ["node"],
  roots: ["package.json", "jsconfig.json"],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["typescript-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "javascript",
  queries: { highlights, injections: sanitizedInjections, locals, tags },
};

utter.grammars.define("javascript", grammar);
utter.languageServers.define("typescript-language-server", languageServer);
utter.languages.define("javascript", language);

export default language;
