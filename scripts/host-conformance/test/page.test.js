import { test } from "node:test";
import assert from "node:assert/strict";
import { pageHtml, plain } from "../page.js";

test("plain drops single-line imports and strips export", () => {
  const text = 'import { a } from "./a.js";\nexport const x = 1;\nexport function f() {}\nconst y = x;';
  assert.equal(plain(text), "const x = 1;\nfunction f() {}\nconst y = x;");
});

test("plain refuses what it would leave broken: a multi-line import, a re-export, a default export", () => {
  assert.throws(() => plain('import {\n  a,\n} from "./a.js";'), /import/);
  assert.throws(() => plain('export { a } from "./a.js";'), /export/);
  assert.throws(() => plain("export default 1;"), /export/);
});

test("pageHtml holds #result, the done helper, then the script, in that order", () => {
  const html = pageHtml({ script: 'done("hi");' });
  const result = html.indexOf('<pre id="result">running</pre>');
  const helper = html.indexOf("function done(");
  const script = html.indexOf('done("hi");');
  assert.ok(result >= 0 && helper > result && script > helper, html);
});

test("pageHtml inlines the named web modules as plain script before the page's own script", () => {
  const html = pageHtml({ script: "// mine", modules: ["abi.js"] });
  assert.ok(!/^export /m.test(html), "no export left");
  assert.ok(html.indexOf("// mine") > html.indexOf("const "), "the module comes first");
});

test("pageHtml wraps the script so a throw becomes a console error and data-done=error, not a hang", () => {
  const html = pageHtml({ script: "throw new Error('x');" });
  assert.match(html, /\.catch\(function \(err\)/);
  assert.match(html, /console\.error/);
  assert.match(html, /"error"/);
});

test("pageHtml cannot be closed early by a script that holds </script>", () => {
  const html = pageHtml({ script: 'const s = "</script>";' });
  assert.equal(html.split("</script>").length, 2, "only the page's own closing tag");
});

test("pageHtml takes the result element's id from the selector option, default result", () => {
  assert.match(pageHtml({ script: "" , id: "out" }), /<pre id="out">running<\/pre>/);
});
