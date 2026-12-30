// C++ Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/cpp.js";

const rev = "8b5b49eb196bec7040441bee33b2c9a4838d6967";

import cHighlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c/highlights.scm" with { type: "text" };
import cInjections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c/injections.scm" with { type: "text" };
import cIndents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c/indents.scm" with { type: "text" };
import cLocals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c/locals.scm" with { type: "text" };
import cTextobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c/textobjects.scm" with { type: "text" };
import cTags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/c/tags.scm" with { type: "text" };

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/cpp/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/cpp/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/cpp/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/cpp/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/cpp/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/cpp/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-cpp",
    rev,
  },
};

export const languageServer = {
  command: "clangd",
};

export const language = {
  scope: "source.cpp",
  injectionRegex: "cpp",
  fileTypes: [
    "cc",
    "hh",
    "c++",
    "cpp",
    "hpp",
    "h",
    "ipp",
    "tpp",
    "cxx",
    "hxx",
    "ixx",
    "txx",
    "ino",
    "C",
    "H",
    "cu",
    "cuh",
    "cppm",
    "h++",
    "ii",
    "inl",
    { glob: ".hpp.in" },
    { glob: ".h.in" },
  ],
  commentTokens: ["//"],
  blockCommentTokens: [{ start: "/*", end: "*/" }],
  languageServers: ["clangd"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "cpp",
  queries: {
    highlights: `${cHighlights}\n${highlights}`,
    injections: `${cInjections}\n${injections}`,
    indents: `${cIndents}\n${indents}`,
    locals: `${cLocals}\n${locals}`,
    textobjects: `${cTextobjects}\n${textobjects}`,
    tags: `${cTags}\n${tags}`,
  },
};

utter.grammars.define("cpp", grammar);
utter.languageServers.define("clangd", languageServer);
utter.languages.define("cpp", language);

export default language;
