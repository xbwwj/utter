// Example custom language definition (export default; register it in init.js):
//   import foo from "https://raw.githubusercontent.com/xbwwj/utter/main/examples/languages/foo.js";
//   utter.languages.define("foo", foo);
//
// The query is loaded from this repository so the module also works when
// imported remotely. If you copy this example into your own config, replace the
// URL below with the path to your highlights.scm.
import highlights from "https://raw.githubusercontent.com/xbwwj/utter/main/examples/queries/foo/highlights.scm" with { type: "text" };

export default {
  scope: "source.foo",
  fileTypes: ["foo"],
  commentTokens: ["#"],
  indent: { tabWidth: 2, unit: "  " },
  queries: { highlights },
};
