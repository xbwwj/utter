// Haskell Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/haskell.js";

const rev = "97288e585b0bd44199720280d067fa35bacd81ff";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/haskell/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/haskell/injections.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/haskell/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/haskell/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/haskell/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-haskell",
    rev,
  },
};

export const languageServer = {
  command: "haskell-language-server-wrapper",
  args: ["--lsp"],
};

export const language = {
  scope: "source.haskell",
  injectionRegex: "hs|haskell",
  fileTypes: ["hs", "hs-boot", "hsc"],
  roots: ["Setup.hs", "stack.yaml", "cabal.project", "hie.yaml"],
  shebangs: ["runhaskell", "stack"],
  commentTokens: ["--"],
  blockCommentTokens: [{ start: "{-", end: "-}" }],
  languageServers: ["haskell-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "haskell",
  queries: { highlights, injections, locals, textobjects, tags },
};

utter.grammars.define("haskell", grammar);
utter.languageServers.define("haskell-language-server", languageServer);
utter.languages.define("haskell", language);

export default language;
