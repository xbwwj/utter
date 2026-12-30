// C# Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/c-sharp.js";

const rev = "cac6d5fb595f5811a076336682d5d595ac1c9e85";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c-sharp/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c-sharp/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c-sharp/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c-sharp/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c-sharp/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c-sharp/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-c-sharp",
    rev,
  },
};

export const languageServer = {
  command: "csharp-ls",
};

export const language = {
  scope: "source.csharp",
  injectionRegex: "c-?sharp",
  fileTypes: ["cs", "csx", "cake"],
  roots: ["*.slnx", "*.sln", "*.csproj"],
  commentTokens: ["//", "///"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["csharp-ls"],
  indent: { tabWidth: 4, unit: "\t" },
  grammar: "c-sharp",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("c-sharp", grammar);
utter.languageServers.define("csharp-ls", languageServer);
utter.languages.define("c-sharp", language);

export default language;
