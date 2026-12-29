// Markdown Tree-sitter language example (self-registering on import).

const rev = "f969cd3ae3f9fbd4e43205431d0ae286014c05b5";

import highlights from "https://raw.githubusercontent.com/tree-sitter-grammars/tree-sitter-markdown/f969cd3ae3f9fbd4e43205431d0ae286014c05b5/tree-sitter-markdown/queries/highlights.scm" with { type: "text" };
import injections from "https://raw.githubusercontent.com/tree-sitter-grammars/tree-sitter-markdown/f969cd3ae3f9fbd4e43205431d0ae286014c05b5/tree-sitter-markdown/queries/injections.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter-grammars/tree-sitter-markdown",
    rev,
    subpath: "tree-sitter-markdown",
  },
};

export const languageServer = {
  command: "marksman",
  args: ["server"],
};

export const language = {
  scope: "source.md",
  injectionRegex: "md|markdown",
  fileTypes: [
    "md",
    "livemd",
    "markdown",
    "mdx",
    "mkd",
    "mkdn",
    "mdwn",
    "mdown",
    "markdn",
    "mdtxt",
    "mdtext",
    "workbook",
  ],
  roots: [".marksman.toml"],
  blockCommentTokens: [{ start: "<!--", end: "-->" }],
  languageServers: ["marksman"],
  indent: { tabWidth: 2, unit: "  " },
  wordCompletion: { triggerLength: 4 },
  autoPairs: {
    "(": ")",
    "{": "}",
    "[": "]",
    '"': '"',
    "'": "'",
    "`": "`",
  },
  grammar: "markdown",
  queries: { highlights, injections },
};

utter.grammars.define("markdown", grammar);
utter.languageServers.define("marksman", languageServer);
utter.languages.define("markdown", language);

export default language;
