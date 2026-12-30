// Kotlin Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/kotlin.js";

const rev = "f66d2908542e93c0204c6c241f794afe4e9cd5d1";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/kotlin/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/kotlin/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/kotlin/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/kotlin/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/kotlin/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/kotlin/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/fwcd/tree-sitter-kotlin",
    rev,
  },
};

export const languageServer = {
  command: "kotlin-language-server",
};

export const language = {
  scope: "source.kotlin",
  fileTypes: ["kt", "kts"],
  roots: ["settings.gradle", "settings.gradle.kts"],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["kotlin-language-server"],
  indent: { tabWidth: 4, unit: "    " },
  grammar: "kotlin",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("kotlin", grammar);
utter.languageServers.define("kotlin-language-server", languageServer);
utter.languages.define("kotlin", language);

export default language;
