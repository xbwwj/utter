// Lua Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/lua.js";

const rev = "10fe0054734eec83049514ea2e718b2a56acd0c9";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/lua/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/lua/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/lua/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/lua/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/lua/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/lua/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter-grammars/tree-sitter-lua",
    rev,
  },
};

export const languageServer = {
  command: "lua-language-server",
};

export const language = {
  scope: "source.lua",
  injectionRegex: "lua",
  fileTypes: ["lua", "rockspec"],
  shebangs: ["lua", "luajit"],
  roots: [".luarc.json", ".luacheckrc", ".stylua.toml", "selene.toml", ".git"],
  commentTokens: ["--", "---"],
  blockCommentTokens: [{ start: "--[[", end: "--]]" }],
  languageServers: ["lua-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "lua",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("lua", grammar);
utter.languageServers.define("lua-language-server", languageServer);
utter.languages.define("lua", language);

export default language;
