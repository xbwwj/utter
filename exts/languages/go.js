// Go Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/go.js";

const rev = "2346a3ab1bb3857b48b29d779a1ef9799a248cd7";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/go/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/go/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/go/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/go/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/go/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/go/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-go",
    rev,
  },
};

export const languageServer = {
  command: "gopls",
};

export const language = {
  scope: "source.go",
  injectionRegex: "go",
  fileTypes: ["go"],
  roots: ["go.work", "go.mod"],
  autoFormat: true,
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["gopls"],
  indent: { tabWidth: 4, unit: "\t" },
  grammar: "go",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("go", grammar);
utter.languageServers.define("gopls", languageServer);
utter.languages.define("go", language);

export default language;
