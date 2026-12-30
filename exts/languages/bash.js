// Bash / POSIX shell Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/bash.js";

const rev = "a06c2e4415e9bc0346c6b86d401879ffb44058f7";

import highlights from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/bash/highlights.scm" with { type: "text" };
import injections from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/bash/injections.scm" with { type: "text" };
import indents from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/bash/indents.scm" with { type: "text" };
import locals from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/bash/locals.scm" with { type: "text" };
import textobjects from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/bash/textobjects.scm" with { type: "text" };
import tags from "gh:helix-editor/helix@ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/runtime/queries/bash/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-bash",
    rev,
  },
};

export const languageServer = {
  command: "bash-language-server",
  args: ["start"],
};

export const language = {
  scope: "source.bash",
  injectionRegex: "(shell|bash|zsh|sh)",
  fileTypes: [
    "sh",
    "bash",
    "ash",
    "dash",
    "ksh",
    "mksh",
    "zsh",
    "zshenv",
    "zlogin",
    "zlogout",
    "zprofile",
    "zshrc",
    "zsh-theme",
    "eclass",
    "ebuild",
    "bashrc_Apple_Terminal",
    "zshrc_Apple_Terminal",
  ],
  shebangs: ["sh", "bash", "dash", "zsh"],
  commentTokens: ["#"],
  languageServers: ["bash-language-server"],
  indent: { tabWidth: 2, unit: "  " },
  grammar: "bash",
  queries: { highlights, injections, indents, locals, textobjects, tags },
};

utter.grammars.define("bash", grammar);
utter.languageServers.define("bash-language-server", languageServer);
utter.languages.define("bash", language);

export default language;
