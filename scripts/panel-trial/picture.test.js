import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { FONT } from "./font.js";
import { subset } from "./make-font.js";
import { COLORS_RGB, MARK, pictures } from "./picture.js";
import { solve } from "./solve.js";
import { COLORS, ui } from "./ui.js";

const cell = { width: 100, height: 60 };
const dir = mkdtempSync(join(tmpdir(), "panel-trial-"));
after(() => rmSync(dir, { recursive: true, force: true }));

const draw = (/** @type {import("./ui.js").UiNode} */ node) => {
  const { root, problems } = solve(node, cell);
  return pictures(root, problems, cell);
};
const has = (/** @type {import("../preview-spike/png.js").Image} */ image, /** @type {string} */ name) =>
  image.pixels.includes(Object.keys(COLORS_RGB).indexOf(name));

test("the font holds the ranges the picture needs, 10 by 20", () => {
  assert.equal(FONT.width, 10);
  assert.equal(FONT.height, 20);
  for (const ch of "A~éΩЯ…→≤─█") assert.ok(FONT.glyphs.has(/** @type {number} */ (ch.codePointAt(0))), ch);
  assert.ok(!FONT.glyphs.has(0x6f22));
});

test("the generator keeps only glyphs in its ranges", () => {
  const glyph = (/** @type {number} */ cp) => `STARTCHAR c\nENCODING ${cp}\nBBX 10 20 0 -4\nBITMAP\n${"FFC0\n".repeat(20)}ENDCHAR\n`;
  const module = subset(`FONTBOUNDINGBOX 10 20 0 -4\nCOPYRIGHT "Public domain font."\n${glyph(65)}${glyph(0x6f22)}`);
  assert.match(module, /Public domain/);
  assert.match(module, /\[65, 1\]/);
  assert.doesNotMatch(module, /28450|0x6f22/);
});

test("every color name has a value in the picture", () => {
  for (const name of COLORS) assert.ok(name in COLORS_RGB, name);
});

test("a picture is at 2x, and marks only problems", () => {
  const [clean] = draw(ui.col({}, ui.text("hello")));
  assert.ok(clean.image.width >= 200 && clean.image.height >= 120);
  assert.ok(has(clean.image, "ink"));
  assert.ok(!has(clean.image, MARK));
  const [broken] = draw(ui.col({}, ui.text("x".repeat(40))));
  assert.ok(has(broken.image, MARK));
});

test("a tab that is not shown gets its own picture", () => {
  const out = draw(ui.tabs({ labels: ["a", "b", "c"] }, ui.text("1"), ui.text("2"), ui.text("3")));
  assert.deepEqual(out.map((p) => p.suffix), ["", "tab2", "tab3"]);
});

const check = fileURLToPath(new URL("./preview.js", import.meta.url));
const panel = join(dir, "panel.js");
writeFileSync(panel, `
export const layout = (snapshot, ui) => ui.text(snapshot);
export const previews = { one: { size: [100, 40], snapshot: "a" }, "two words": { size: [100, 40], snapshot: "b" } };
`);

test("--png writes one file for one state", () => {
  const file = join(dir, "single.png");
  const out = execFileSync(process.execPath, [check, panel, "--state", "one", "--png", file], { encoding: "utf8" });
  assert.equal(readFileSync(file).subarray(1, 4).toString(), "PNG");
  assert.ok(out.includes(`picture: ${file}`));
});

test("--png with several states puts each state's name in its file's name", () => {
  execFileSync(process.execPath, [check, panel, "--png", join(dir, "many.png")]);
  assert.ok(existsSync(join(dir, "many.one.png")));
  assert.ok(existsSync(join(dir, "many.two_words.png")));
  assert.ok(!existsSync(join(dir, "many.png")));
});

test("--png into a folder that is not there is a wrong command, said in a line", () => {
  const r = spawnSync(process.execPath, [check, panel, "--png", join(dir, "none", "x.png")], { encoding: "utf8" });
  assert.equal(r.status, 2);
  assert.doesNotMatch(r.stderr, /\n\s+at /);
});

test("--png that is not a .png name is a wrong command", () => {
  assert.equal(spawnSync(process.execPath, [check, panel, "--png", join(dir, "x.txt")]).status, 2);
});
