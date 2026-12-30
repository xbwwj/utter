// Swift Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/swift.js";

const rev = "7b7909f2f6b9414be0958275f4c8e5d69c3bca43";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/swift/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/swift/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/swift/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/swift/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/swift/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/swift/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/alex-pinkus/tree-sitter-swift",
    rev,
  },
};

export const languageServer = {
  command: "sourcekit-lsp",
};

export const language = {
  scope: "source.swift",
  injectionRegex: "swift",
  fileTypes: ["swift", "swiftinterface"],
  roots: ["Package.swift"],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["sourcekit-lsp"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "swift",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("swift", grammar);
utter.languageServers.define("sourcekit-lsp", languageServer);
utter.languages.define("swift", language);

export default language;
