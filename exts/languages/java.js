// Java Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/java.js";

const rev = "e10607b45ff745f5f876bfa3e94fbcc6b44bdc11";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/java/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/java/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/java/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/java/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/java/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/java/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-java",
    rev,
  },
};

export const languageServer = {
  command: "jdtls",
};

export const language = {
  scope: "source.java",
  injectionRegex: "java",
  fileTypes: ["java", "jav", "pde"],
  roots: ["pom.xml", "build.gradle", "build.gradle.kts"],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["jdtls"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "java",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("java", grammar);
utter.languageServers.define("jdtls", languageServer);
utter.languages.define("java", language);

export default language;
