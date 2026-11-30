// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Write-back into a tree written as a nested literal under a named shape (leaf jA3o7s; the recursive shape draft,
// question 3): the address is an Argument address with a longer path, and the page writes a number into the literal
// four levels down, held to the bounds the leaf declares.
import { test } from "node:test";
import assert from "node:assert/strict";
import { writeBack } from "../index.js";
import { run, siteOf } from "../../define/index.js";
import { HERE } from "../fixtures/nested-shape-program.js";
import { textFile } from "./text-file.js";

const TEXT = `import { g } from "${HERE}";
export default ($) => g("north")
  .label("fragile", { text: "Fragile" })
  .stock({ weight: 400, holds: [
    { weight: 10, label: "fragile" },
    { weight: 200, holds: [
      { weight: 30 },
      { weight: 90, holds: [
        { weight: 5, label: "fragile" },
        { weight: 7 },
      ] },
    ] },
  ] });
`;
const DEEP = "arg.north.stock:0.holds[1].holds[1].holds[0].weight";

test("a number four levels down a nested literal under a named shape is written back in place, with its bounds at the site", async () => {
  const fn = (await import(`data:text/javascript;base64,${Buffer.from(TEXT).toString("base64")}`)).default;
  const built = run(fn);
  assert.deepEqual(built.diagnostics, []);
  const site = siteOf(built.record, DEEP);
  assert.deepEqual([site.value, site.min, site.max, site.loc.start.line], [5, 0, 500, 4]);
  const w = writeBack(TEXT, built.record, DEEP, 9, textFile(TEXT));
  assert.equal(w.ok, true, w.message);
  assert.equal(w.text, TEXT.replace(`{ weight: 5, label: "fragile" }`, `{ weight: 9, label: "fragile" }`), "nothing else changed");
  const again = run((await import(`data:text/javascript;base64,${Buffer.from(w.text).toString("base64")}`)).default);
  assert.equal(again.record.stock.holds[1].holds[1].holds[0].weight, 9);
});
