// TypeScript Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/typescript.js";

const rev = "75b3874edb2dc714fb1fd77a32013d0f8699989f";

import highlights from "gh:tree-sitter/tree-sitter-typescript@75b3874edb2dc714fb1fd77a32013d0f8699989f/queries/highlights.scm" with { type: "text" };
import locals from "gh:tree-sitter/tree-sitter-typescript@75b3874edb2dc714fb1fd77a32013d0f8699989f/queries/locals.scm" with { type: "text" };
import tags from "gh:tree-sitter/tree-sitter-typescript@75b3874edb2dc714fb1fd77a32013d0f8699989f/queries/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-typescript",
    rev,
    subpath: "typescript",
  },
};

export const languageServer = {
  command: "typescript-language-server",
  args: ["--stdio"],
};

export const language = {
  scope: "source.ts",
  languageId: "typescript",
  injectionRegex: "(ts|typescript)",
  fileTypes: ["ts", "mts", "cts"],
  shebangs: ["deno", "bun", "ts-node"],
  roots: ["package.json", "tsconfig.json"],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["typescript-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "typescript",
  queries: { highlights, locals, tags },
};

utter.grammars.define("typescript", grammar);
utter.languageServers.define("typescript-language-server", languageServer);
utter.languages.define("typescript", language);

export default language;
