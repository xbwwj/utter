// Markdown Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "gh:xbwwj/utter@main/exts/languages/markdown.js";

const rev = "f969cd3ae3f9fbd4e43205431d0ae286014c05b5";

import highlights from "gh:tree-sitter-grammars/tree-sitter-markdown@f969cd3ae3f9fbd4e43205431d0ae286014c05b5/tree-sitter-markdown/queries/highlights.scm" with { type: "text" };
import injections from "gh:tree-sitter-grammars/tree-sitter-markdown@f969cd3ae3f9fbd4e43205431d0ae286014c05b5/tree-sitter-markdown/queries/injections.scm" with { type: "text" };
import inlineHighlights from "gh:tree-sitter-grammars/tree-sitter-markdown@f969cd3ae3f9fbd4e43205431d0ae286014c05b5/tree-sitter-markdown-inline/queries/highlights.scm" with { type: "text" };

// The upstream queries use legacy TextMate-style capture names (`text.*`)
// while Helix themes use `markup.*` captures. Map them so syntax
// highlighting actually works with the editor's themes.
function normalizeHighlights(query) {
  return query
    .replaceAll("@text.title", "@markup.heading")
    .replaceAll("@text.literal", "@markup.raw")
    .replaceAll("@text.uri", "@markup.link.url")
    .replaceAll("@text.reference", "@markup.link.text")
    .replaceAll("@text.emphasis", "@markup.italic")
    .replaceAll("@text.strong", "@markup.bold");
}

// Also inject markdown_inline into pipe table cells so inline markup works
// inside tables (the upstream query only injects `(inline)` nodes).
const injectionsWithTableCells = `${injections}
((inline) @injection.content
  (#set! injection.language "markdown_inline")
  (#set! injection.include-unnamed-children))
((pipe_table_cell) @injection.content
  (#set! injection.language "markdown_inline")
  (#set! injection.include-unnamed-children))
(fenced_code_block
  (info_string
    (language) @injection.language)
  (code_fence_content) @injection.content
  (#set! injection.include-unnamed-children))
`;

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter-grammars/tree-sitter-markdown",
    rev,
    subpath: "tree-sitter-markdown",
  },
};

export const inlineGrammar = {
  source: {
    git: "https://github.com/tree-sitter-grammars/tree-sitter-markdown",
    rev,
    subpath: "tree-sitter-markdown-inline",
  },
};

// The upstream markdown highlights query does not capture block quotes or
// task list markers.
const blockQuoteHighlight = `
(block_quote) @markup.quote
(task_list_marker_checked) @markup.list.checked
(task_list_marker_unchecked) @markup.list.unchecked
`;

export const inlineLanguage = {
  scope: "source.markdown_inline",
  injectionRegex: "markdown_inline",
  fileTypes: [],
  grammar: "markdown_inline",
  queries: { highlights: normalizeHighlights(inlineHighlights) },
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
  queries: {
    highlights: normalizeHighlights(highlights) + blockQuoteHighlight,
    injections: injectionsWithTableCells,
  },
};

utter.grammars.define("markdown", grammar);
utter.grammars.define("markdown_inline", inlineGrammar);
utter.languageServers.define("marksman", languageServer);
utter.languages.define("markdown", language);
utter.languages.define("markdown_inline", inlineLanguage);

export default language;
