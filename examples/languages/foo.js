// Example language definition module.
// Can be imported locally or from a remote raw GitHub URL.
import highlights from "../queries/foo/highlights.scm" with { type: "text" };

export default {
  scope: "source.foo",
  fileTypes: ["foo"],
  commentTokens: ["#"],
  indent: { tabWidth: 2, unit: "  " },
  queries: { highlights },
};
