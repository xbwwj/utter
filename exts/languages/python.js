// Python Tree-sitter language module (self-registering on import).
// Import remotely:
//   import "https://raw.githubusercontent.com/xbwwj/utter/main/modules/languages/python.js";

const rev = "293fdc02038ee2bf0e2e206711b69c90ac0d413f";

import highlights from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-python/293fdc02038ee2bf0e2e206711b69c90ac0d413f/queries/highlights.scm" with { type: "text" };
import tags from "https://raw.githubusercontent.com/tree-sitter/tree-sitter-python/293fdc02038ee2bf0e2e206711b69c90ac0d413f/queries/tags.scm" with { type: "text" };

export const grammar = {
  source: {
    git: "https://github.com/tree-sitter/tree-sitter-python",
    rev,
  },
};

export const languageServer = {
  command: "pyright-langserver",
  args: ["--stdio"],
};

export const language = {
  scope: "source.python",
  injectionRegex: "py(thon)?",
  fileTypes: ["py", "pyi", "py3", "pyw", "ptl", "rpy", "cpy", "ipy", "pyt"],
  shebangs: ["python", "uv"],
  roots: ["pyproject.toml", "setup.py", "poetry.lock", "pyrightconfig.json"],
  commentTokens: ["#"],
  languageServers: ["pyright"],
  indent: { tabWidth: 4, unit: "    " },
  grammar: "python",
  queries: { highlights, tags },
};

utter.grammars.define("python", grammar);
utter.languageServers.define("pyright", languageServer);
utter.languages.define("python", language);

export default language;
