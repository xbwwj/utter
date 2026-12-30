// R Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/r.js";

const rev = "0e6ef7741712c09dc3ee6e81c42e919820cc65ef";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/r/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/r/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/r/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/r/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/r/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/r/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/r-lib/tree-sitter-r",
    rev,
  },
};

export const languageServer = {
  command: "R",
  args: ["--vanilla", "--no-echo", "-e", "languageserver::run()"],
};

export const language = {
  scope: "source.r",
  injectionRegex: "(r|R)",
  fileTypes: [
    "r",
    "R",
    { glob: ".Rprofile" },
    { glob: "Rprofile.site" },
    { glob: ".RHistory" },
    { glob: "radian/profile" },
    { glob: ".radian_profile" },
  ],
  shebangs: ["r", "R"],
  commentTokens: ["#", "#'"],
  languageServers: ["r"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "r",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("r", grammar);
utter.languageServers.define("r", languageServer);
utter.languages.define("r", language);

export default language;
