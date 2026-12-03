// kit/page: a composed run for a host page to build on. It creates the run and advances it on the host's frames,
// maps keys to the page controls, and exposes what a host UI shows next. It draws nothing (the view is the web,
// 2026-11-29: leaf E2Ro1W cut the canvas, and with it the tests of the drawn list, the image sources and the draw-time
// check). Driven here by hand: a frame source the test ticks and synthetic key events, on `bench()` (a walker and a
// sequencer, neither a founding example).

import { test } from "node:test";
import assert from "node:assert/strict";
import { createPage, PAGE_CODES, PAGE_VIEW_CODES, MAX_PAGE_DIAGNOSTICS, keyTargets } from "../index.js";
import { RESERVED_LETTERS } from "../../define/codes.js";
import { bench, frames, WALKER_CONTROLS } from "../fixtures/bench.js";

/** A page on the bench. @param {Record<string, any>} [o] */
async function mount(o = {}) {
  const { composed, runtimes, packages } = await bench();
  const f = frames();
  const p = createPage({ composed, runtimes, packages, requestFrame: f.requestFrame, ...o });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls, 2026-11-27): the gesture
  return { page: p, f, composed };
}

/** Display frames every 16 ms from `from` to `to` (both in ms, `to` included), as a 60 Hz screen gives them; the driver caps one long frame at the run's catch-up (1/15 s). @param {ReturnType<typeof frames>} f @param {number} from @param {number} to */
const play = (f, from, to) => { for (let ms = from + 16; ms < to; ms += 16) f.tick(ms); f.tick(to); };

// Rewritten for declared Controls (2026-11-27): the page has no key map of its own (DEFAULT_KEYS and PAGE_CONTROLS
// retired); its keys are the bench walker's declared ones. H009 retired, H011 to H014 added. Changed again when the
// page lost its canvas (2026-11-29, leaf E2Ro1W): four codes retired with it, so the pinned list is shorter, and the
// retired numbers are pinned as absent.
test("the page knows no key of its own: its keys are the declared Controls'", () => {
  assert.deepEqual(keyTargets({}), []);
  const controls = /** @type {any} */ (Object.fromEntries(Object.entries(WALKER_CONTROLS).map(([n, decl]) => [n, { kind: decl.kind, decl }])));
  assert.deepEqual(keyTargets(controls), ["pad.up", "pad.down", "pad.left", "pad.right", "fire.held", "jump.held"]);
  assert.deepEqual(Object.keys(PAGE_CODES), ["H004", "H005", "H006", "H007", "H008", "H011", "H012", "H013", "H014", "H017"]);
  // a retired code's number is never reused: 9 (declared Controls), and 1, 2, 3 and 10 (the page's canvas)
  const every = { ...PAGE_CODES, ...PAGE_VIEW_CODES };
  assert.deepEqual([1, 2, 3, 9, 10].filter((n) => Object.hasOwn(every, `H${String(n).padStart(3, "0")}`)), []);
  assert.ok(RESERVED_LETTERS.includes("H"), "H is the kit's, so a Dialect's own codes cannot take it");
});

test("the page asks for frames once started and advances the run by each frame's wall time, capped: it slows, never skips", async () => {
  const { page: p, f } = await mount();
  assert.equal(p.status().seconds, 0);
  assert.equal(f.waiting, 0, "nothing runs until start");
  p.start();
  assert.equal(f.waiting, 1);
  f.tick(1000);                         // the first frame sets the clock
  assert.equal(p.status().seconds, 0);
  assert.equal(p.status().T, "0");
  play(f, 1000, 1125);                  // the first tick of the parts
  assert.equal(p.status().T, "1/8");
  assert.equal(p.run.state("seq").beat, 2, "the sequencer stepped at 0 and at 1/8");
  play(f, 1125, 1250);                  // the second
  assert.equal(p.status().seconds, 0.25);
  assert.equal(p.run.state("seq").beat, 3);
  assert.equal(f.waiting, 1, "each frame asks for the next");
  f.tick(2250);                         // a frame a second late advances by the catch-up cap only: kit/run's driver slows, it never skips
  assert.equal(p.status().T, "19/60");
  p.stop();
  f.tick(2266);
  assert.equal(f.waiting, 0, "a stopped page asks for no more frames");
  assert.equal(p.status().T, "19/60", "and the run does not move");
});

test("keys are page inputs: a held direction is one pad record per change, a button one per press and release", async () => {
  const { page: p, f } = await mount();
  p.start();
  f.tick(0);
  const key = (/** @type {string} */ type, /** @type {string} */ code) => p.key({ type, code });
  assert.equal(key("keydown", "ArrowRight"), true);
  assert.equal(key("keydown", "ArrowRight"), true, "a key repeat is still the page's");
  assert.equal(key("keydown", "KeyX"), true);
  assert.equal(key("keydown", "KeyK"), true, "a second key for a held button is the page's, and sends nothing");
  assert.equal(key("keydown", "KeyQ"), false, "an unmapped key is not");
  play(f, 0, 160);                      // hero steps at 1/8 and takes the press
  key("keyup", "KeyX");
  key("keyup", "KeyK");
  play(f, 160, 300);
  const s = p.run.state("hero");
  assert.equal(s.x, 1, "the repeat sent no second record");
  assert.equal(s.a, 1, "one press (held: true), then one release (held: false) when the last key for it is up");
  const inputs = p.run.log.inputs.filter((/** @type {any} */ e) => e.part === "page");
  assert.deepEqual(inputs.map((/** @type {any} */ e) => [e.name, e.value]), [
    ["pad", { up: false, down: false, left: false, right: true }],
    ["fire", { held: true }],
    ["fire", { held: false }],
  ]);
  key("keyup", "ArrowRight");
  assert.deepEqual(p.run.log.inputs.at(-1)?.value, { up: false, down: false, left: false, right: false });
});

test("a host may override a target's keys", async () => {
  const { page: p, f } = await mount({ keys: { KeyL: "pad.right" } });
  p.start();
  f.tick(0);
  assert.equal(p.key({ type: "keydown", code: "ArrowRight" }), false, "the default map is replaced, not merged");
  assert.equal(p.key({ type: "keydown", code: "KeyL" }), true);
  play(f, 0, 250);
  assert.equal(p.run.state("hero").x, 1);
  assert.throws(() => createPage({ ...p.options, keys: { KeyL: "pad.forward" } }), /pad\.forward is not a target of the page's Controls: the targets are pad\.up, pad\.down, pad\.left, pad\.right, fire\.held, pattern\[0\]/);
});

test("a throw inside a frame is H004, stops the loop, and status says so", async () => {
  const { page: p, f } = await mount();
  const real = p.driver.frame;
  p.driver.frame = () => { throw new TypeError("a step read a field of undefined"); };
  p.start();
  f.tick(0);
  assert.equal(p.status().halted, null, "the first frame only sets the clock");
  for (let ms = 16; ms <= 500 && f.waiting; ms += 16) f.tick(ms);
  assert.equal(f.waiting, 0, "no further frame is asked for: a loop that throws every frame would be worse");
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H004"]);
  const d = p.diagnostics[0];
  assert.equal(d.severity, "error");
  assert.match(d.message, /TypeError: a step read a field of undefined/);
  assert.match(d.message, /stopped/);
  assert.equal(p.status().halted, d);
  // the host may start it again: the failure is cleared, and a frame that throws again is reported again
  p.start();
  assert.equal(p.status().halted, null);
  assert.equal(f.waiting, 1);
  f.tick(1000);
  f.tick(1016);
  assert.deepEqual(p.diagnostics.map((x) => x.code), ["H004", "H004"]);
  // and once the fault is gone, the loop runs
  p.driver.frame = real;
  p.start();
  f.tick(2000);
  f.tick(2016);
  assert.equal(p.status().halted, null);
  assert.ok(p.run.seconds > 0, "frames advance the run again");
});

test("a throw in the driver's frame is H004 too, and a stop leaves it unhalted", async () => {
  const { page: p, f } = await mount();
  p.driver.frame = () => { throw new RangeError("boom"); };
  p.start();
  f.tick(0);
  f.tick(16);
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H004"]);
  assert.match(p.diagnostics[0].message, /RangeError: boom/);
  assert.equal(f.waiting, 0);
  const clean = await mount();
  clean.page.start();
  clean.f.tick(0);
  clean.page.stop();
  assert.equal(clean.page.status().halted, null, "stop is the host's, not a failure");
});

test("a key is the page's only when the composition wires that control from the page", async () => {
  const { page: p, f } = await mount();   // the bench wires pad and fire, and hides jump
  p.start();
  f.tick(0);
  const n = p.run.log.inputs.length;
  assert.equal(p.key({ type: "keydown", code: "KeyZ" }), false, "jump is declared, and hidden");
  assert.equal(p.key({ type: "keydown", code: "Enter" }), false, "no Control binds Enter");
  assert.equal(p.key({ type: "keydown", code: "ShiftLeft" }), false, "nor Shift");
  assert.equal(p.run.log.inputs.length, n, "and sends no input");
  assert.equal(p.key({ type: "keydown", code: "KeyX" }), true);
  assert.equal(p.key({ type: "keydown", code: "ArrowUp" }), true);
  assert.equal(p.key({ type: "keyup", code: "KeyX" }), true);
});

test("status gives what a host UI needs next: the instant, the run's diagnostics, the page's; why() is the run's", async () => {
  const { page: p, f } = await mount();
  p.start();
  f.tick(0);
  play(f, 0, 125);
  const s = p.status();
  assert.equal(s.T, "1/8");
  assert.equal(s.seconds, 0.125);
  assert.equal(s.paused, false);
  assert.equal(s.halted, null);
  assert.deepEqual(s.diagnostics, p.run.diagnostics);
  assert.deepEqual(s.page, p.diagnostics);
  assert.equal(p.why(), p.run.why());
  p.driver.pause();
  f.tick(500);
  assert.equal(p.status().paused, true);
  assert.equal(p.status().seconds, 0.125, "paused, frames do not advance the run");
});

// The bound was tested through a draw-time refusal that came and went; with the canvas gone (2026-11-29, leaf E2Ro1W)
// it is tested through the one diagnostic a page can still repeat without end: a frame that throws on every start.
test("the page's diagnostics are bounded: the list keeps the last MAX_PAGE_DIAGNOSTICS entries, in place", async () => {
  const { page: p, f } = await mount();
  const list = p.diagnostics;
  let n = 0;
  p.driver.frame = () => { n += 1; throw new RangeError(`boom ${n}`); };
  for (let i = 0; i < MAX_PAGE_DIAGNOSTICS + 5; i++) { p.start(); f.tick(i * 1000); f.tick(i * 1000 + 16); }
  assert.equal(n, MAX_PAGE_DIAGNOSTICS + 5);
  assert.equal(p.diagnostics, list, "the same array: a host holds it");
  assert.equal(list.length, MAX_PAGE_DIAGNOSTICS);
  assert.match(list[0].message, /boom 6\b/, "the oldest went");
  assert.match(/** @type {any} */ (list.at(-1)).message, new RegExp(`boom ${MAX_PAGE_DIAGNOSTICS + 5}\\b`));
  assert.ok(list.every((d) => d.code === "H004"));
});
