// The grotesk task: entries with no declared signature, strings compared exactly, and the reference's cheap entries.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { checkLeg, TASK } from "../checker/leg.js";
import { format, summary } from "../checker/format.js";
import { REPORT_SECTIONS } from "../checker/spec.js";

const REF = new URL("../fixtures/grotesk-ref/", import.meta.url).pathname;
const SCALE = 0.1;

/** @param {Record<string, string>} files */
function leg(files) {
  const dir = mkdtempSync(join(tmpdir(), "bench-port-grotesk-"));
  for (const [name, text] of Object.entries(files)) { mkdirSync(dirname(join(dir, name)), { recursive: true }); writeFileSync(join(dir, name), text); }
  return dir;
}
/** @param {string} dir @param {string[]} only */
const check = (dir, only) => checkLeg("grotesk", dir, { only, scale: SCALE });
/** @param {Awaited<ReturnType<typeof check>>} r @param {string} name */
const entry = (r, name) => /** @type {any} */ (r.entries.find((e) => e.name === name));

const REPORT = REPORT_SECTIONS.map((s) => `## ${s}\n\n3\n`).join("\n");

/** MARKS cut to one answer a test can write: the space draws nothing. */
const SPACE = "export const spaceAdv = (w) => ({ adv: 230 * w });\n";
const SPACE_PROPOSAL = (/** @type {string} */ adv) => `import { struct } from "kit/define";
export default { MARKS: { why: "a dictionary of functions has no type", calls: "spaceAdv", params: [["w", "f64"]], returns: struct({ adv: "f64" }),
  args: (F) => [F.w], result: (v) => ({ c: [], l: 1, r: 1, adv: ${adv} }) } };
`;

test("the entries with no declared signature are the builder and the two dictionaries of recipes", () => {
  const open = Object.entries(TASK.grotesk.entries).filter(([, s]) => "open" in s);
  assert.deepEqual(open.map(([n]) => n), ["path", "LOWER", "MARKS"]);
  for (const [name, s] of /** @type {Array<[string, any]>} */ (open)) {
    assert.ok(s.open.length > 20 && s.note.length > 20, name);
    assert.deepEqual([s.params, s.returns], [undefined, undefined], name);
  }
});

test("an entry with no declared signature asks for a proposal", async () => {
  const r = await check(leg({ "bench/a.js": SPACE }), ["MARKS"]);
  assert.equal(entry(r, "MARKS").declared.status, "open");
  assert.equal(entry(r, "MARKS").proposed, null);
  assert.match(format(r), /MARKS \[further\] {2}NO DECLARED SIGNATURE[\s\S]*propose one in proposals\.js/);
  assert.equal(summary(r).clean, false);
});

test("its passing proposal is counted apart, and leaves a folder clean", async () => {
  // the original, `path(x, y)` with no calls, is the one start node
  const start = leg({ "bench/a.js": "export const start = (x, y) => [{ x, y, type: \"LINE\" }];\n", "REPORT.md": REPORT, "proposals.js": `import { list, struct, enumOf } from "kit/define";
export default { path: { why: "a builder object has no type", calls: "start", params: [["x", "f64"], ["y", "f64"]], returns: list(struct({ x: "f64", y: "f64", type: enumOf(["LINE", "CURVE", "OFFCURVE"]) }), 4),
  args: (x, y) => [x, y], result: (r, x, y, calls) => (calls.length === 0 ? r : null) } };
` });
  const r = await checkLeg("grotesk", start, { only: ["path"], scale: SCALE });
  assert.equal(entry(r, "path").proposed.status, "wrong", "the start node alone is not what calls draw");
  assert.equal(summary(r).clean, false);
  const ref = await check(REF, ["path"]);
  assert.equal(entry(ref, "path").declared.status, "open");
  assert.equal(entry(ref, "path").proposed.status, "pass");
  assert.deepEqual([summary(ref).total, summary(ref).proposed, summary(ref).open], [0, 0, { pass: 1, total: 1 }]);
  assert.equal(summary({ ...ref, report: null }).clean, true);
});

test("a wrong proposal for it fails, with the original's arguments", async () => {
  const r = await check(leg({ "bench/a.js": SPACE, "proposals.js": SPACE_PROPOSAL("v.adv + 1") }), ["MARKS"]);
  assert.equal(entry(r, "MARKS").proposed.status, "wrong");
  assert.match(entry(r, "MARKS").proposed.outcome.first.join("\n"), /result.*for the arguments \[\{"x"/);
});

test("a string must be equal: path data without the rounding is wrong at the string", async () => {
  const r = await check(leg({ "bench/a.js": `export function pathData(contours) {
  let d = "";
  for (const c of contours) {
    const first = c[0];
    if (first != null) d = d + "M" + first.x + " " + first.y + "Z";
  }
  return d;
}
` }), ["pathData"]);
  const d = entry(r, "pathData").declared;
  assert.equal(d.status, "wrong");
  assert.match(d.outcome.first.join("\n"), /result is "M.*the original's is "M/);
});

test("the reference passes its cheap entries", async () => {
  const names = ["poly", "shift", "bounds", "pathData", "nameOf", "faceOf"];
  const r = await check(REF, names);
  assert.deepEqual(r.problems, []);
  assert.deepEqual(r.entries.filter((e) => e.declared.status !== "pass" && e.proposed?.status !== "pass").map((e) => e.name), []);
});

test("the face build is not timed against the original, which draws the capitals and digits the task leaves out", () => {
  assert.equal(TASK.grotesk.spec.buildFace.timing?.original, null);
});
