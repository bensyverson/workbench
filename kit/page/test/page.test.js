// kit/page (the draw-list draft's ruling of 2026-11-26, leaf hca0YM): a composed run mounted on a canvas. It
// creates the run and advances it on the host's frames, maps keys to the page controls, and exposes what a host UI
// shows next; and, of the older picture path, draws the shown part's Draw list each frame with kit/draw's drawCanvas
// and the decoded image sources, and reports the draw-time profile check as a page diagnostic. Driven here by hand: a
// fake 2D context, a frame source the test ticks, and synthetic key events. The tests on `bench()` (a walker and a
// sequencer, nothing drawn) are the page's; the ones on `drawnBench()`, titled "(the picture path's)" or naming the
// image, the profile, a layer or a Draw output, go with the cut that deletes the canvas.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createPage, PAGE_CODES, MAX_PAGE_DIAGNOSTICS, keyTargets } from "../index.js";
import { RESERVED_LETTERS } from "../../define/codes.js";
import { bench, drawnBench, fakeContext, frames, WALKER_CONTROLS } from "../fixtures/bench.js";

/** A page on the bench. @param {Record<string, any>} [o] */
async function mount(o = {}) {
  const { composed, runtimes, packages } = await bench();
  const f = frames();
  const p = createPage({ composed, runtimes, packages, context: fakeContext(), requestFrame: f.requestFrame, ...o });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls, 2026-11-27): the gesture
  await p.ready;
  return { page: p, f, composed };
}

/** A page on the older, drawn bench, with a decoder that records what it was handed. @param {Parameters<typeof drawnBench>[0]} [b] @param {Record<string, any>} [o] */
async function drawnMount(b, o = {}) {
  const { composed, runtimes, packages } = await drawnBench(b);
  const ctx = fakeContext(), f = frames();
  /** @type {any[]} */
  const decoded = [];
  const decode = async (/** @type {Uint8Array} */ bytes, /** @type {any} */ info) => { decoded.push({ bytes, ...info }); return { bitmap: info.name }; };
  const p = createPage({ composed, runtimes, packages, context: ctx, requestFrame: f.requestFrame, decode, ...o });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls, 2026-11-27): the gesture
  await p.ready;
  return { page: p, ctx, f, decoded, composed };
}
const named = (/** @type {any} */ ctx, /** @type {string} */ n) => /** @type {any[][]} */ (ctx.calls.filter((/** @type {unknown[]} */ c) => c[0] === n));
/** Display frames every 16 ms from `from` to `to` (both in ms, `to` included), as a 60 Hz screen gives them; the driver caps one long frame at the run's catch-up (1/15 s). @param {ReturnType<typeof frames>} f @param {number} from @param {number} to */
const play = (f, from, to) => { for (let ms = from + 16; ms < to; ms += 16) f.tick(ms); f.tick(to); };

// Rewritten for declared Controls (2026-11-27): the page has no key map of its own (DEFAULT_KEYS and PAGE_CONTROLS
// retired); its keys are the bench walker's declared ones. H009 retired, H011 to H014 added.
test("the page knows no key of its own: its keys are the declared Controls'", () => {
  assert.deepEqual(keyTargets({}), []);
  const controls = /** @type {any} */ (Object.fromEntries(Object.entries(WALKER_CONTROLS).map(([n, decl]) => [n, { kind: decl.kind, decl }])));
  assert.deepEqual(keyTargets(controls), ["pad.up", "pad.down", "pad.left", "pad.right", "fire.held", "jump.held"]);
  assert.deepEqual(Object.keys(PAGE_CODES), ["H001", "H002", "H003", "H004", "H005", "H006", "H007", "H008", "H010", "H011", "H012", "H013", "H014"]);
  assert.ok(RESERVED_LETTERS.includes("H"), "H is the kit's, so a Dialect's own codes cannot take it");
});

test("(the picture path's) each image with a file is decoded once, through the host's decoder, into a source by its carried name", async () => {
  const { decoded, page: p } = await drawnMount();
  assert.equal(decoded.length, 1);
  assert.deepEqual({ ...decoded[0], bytes: decoded[0].bytes.length }, { bytes: 33, name: "level.sheet", path: "art/sheet.png", width: 16, height: 8 });
  assert.deepEqual(p.sources, { "level.sheet": { bitmap: "level.sheet" } });
  assert.deepEqual(p.diagnostics, []);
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

test("(the picture path's) the page draws the shown list each frame", async () => {
  const { page: p, ctx, f } = await drawnMount();
  assert.deepEqual(p.size, { width: 40, height: 32 }, "the shown frame's extent");
  assert.equal(f.waiting, 0, "nothing runs until start");
  p.start();
  assert.equal(f.waiting, 1);
  f.tick(1000);                         // the first frame sets the clock and draws the init picture: the HUD, no board yet
  assert.equal(p.status().seconds, 0);
  assert.deepEqual(named(ctx, "clearRect"), [["clearRect", 0, 0, 40, 32]]);
  assert.ok(named(ctx, "fillText").some((c) => c[1] === "SCORE 0"));
  assert.equal(named(ctx, "drawImage").length, 0, "a Draw input is empty at init");
  play(f, 1000, 1125);                  // the first tick: the board arrives, its tiles drawn from the decoded sheet, cell by cell
  assert.equal(p.status().T, "1/8");
  const blits = named(ctx, "drawImage");
  assert.ok(blits.length > 0);
  assert.deepEqual(blits[0][1], { bitmap: "level.sheet" });
  ctx.calls.length = 0;
  play(f, 1125, 1250);                  // the second: the coin is picked
  assert.equal(p.status().seconds, 0.25);
  assert.ok(named(ctx, "fillText").some((c) => c[1] === "SCORE 1"), "the HUD shows the new score");
  assert.equal(f.waiting, 1, "each frame asks for the next");
  ctx.calls.length = 0;
  f.tick(2250);                         // a frame a second late advances by the catch-up cap only: kit/run's driver slows, it never skips
  assert.equal(p.status().T, "19/60");
  p.stop();
  f.tick(2266);
  assert.equal(f.waiting, 0, "a stopped page asks for no more frames");
  assert.equal(p.status().T, "19/60", "and the run does not move");
});

test("(the picture path's) a shown layer draws on the page: the bottom producer's box sizes the canvas, its ops first, then the top's", async () => {
  const { page: p, ctx, f, composed } = await drawnMount({ layered: true });
  assert.equal(composed.show, "layers");
  assert.deepEqual(p.size, { width: 40, height: 32 }, "the screen's extent, the bottom producer's");
  assert.deepEqual(p.diagnostics, []);
  p.start();
  f.tick(1000);
  const order = ctx.calls.filter((/** @type {unknown[]} */ c) => c[0] === "fillText" || c[0] === "drawImage").map((/** @type {unknown[]} */ c) => c[0]);
  assert.equal(order[0], "fillText", "the HUD's text, at the bottom, first");
  assert.ok(order.slice(1).includes("drawImage"), "then the maze's tiles over it");
  assert.deepEqual(p.status().view, { part: "layers", port: "view", ops: 3, check: null });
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
  assert.throws(() => createPage({ ...p.options, keys: { KeyL: "pad.forward" } }), /pad\.forward is not a target of the page's Controls: the targets are pad\.up, pad\.down, pad\.left, pad\.right, fire\.held, jump\.held/);
});

test("(the picture path's) the draw-time profile check runs where the page draws, and a refusal is a page diagnostic, never silent", async () => {
  // the disc goes through a local, so composition cannot see its kind and leaves it to draw time
  const { page: p, f, ctx } = await drawnMount({ profile: "gameboy", still: true, maze: (d) => { d.ports.out.view.layers[1].from = (/** @type {any} */ c) => { const o = { op: "ellipse", at: [c.x, c.y], r: [0.25, 0.25], fill: "coin" }; return o; }; } });
  p.start();
  f.tick(0);
  assert.equal(p.diagnostics.length, 0, "the init picture is the HUD alone, which the Game Boy draws");
  play(f, 0, 125);                      // the board arrives at the first instant, with its disc
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H001"]);
  const d = p.diagnostics[0];
  assert.equal(d.severity, "error");
  assert.equal(d.part, "scr");
  assert.equal(d.T, "0", "the instant the shown list was committed at");
  assert.match(d.message, /^the Game Boy \(DMG\) refuses scr\.out\.view at T = 0: .*ellipse/);
  assert.ok(d.check?.some((c) => c.code === "J042"), "the check's own diagnostics ride along");
  assert.ok(named(ctx, "ellipse").length > 0, "the list is drawn as it stands, not trimmed");
  play(f, 125, 400);
  assert.equal(p.diagnostics.length, 1, "the same refusal is reported once while it lasts, not every frame");
  assert.equal(p.status().view?.check?.ok, false);
});

test("(the picture path's) a refusal that changes is reported again", async () => {
  // the coin is picked at the first instant, so only the init picture of the maze has a disc: show the maze itself
  const { composed, runtimes, packages } = await drawnBench({ profile: "gameboy", maze: (d) => { d.ports.out.view.layers[1].from = (/** @type {any} */ c) => { const o = { op: "ellipse", at: [c.x, c.y], r: [0.25, 0.25], fill: "coin" }; return o; }; } });
  const f = frames();
  const p = createPage({ composed: { ...composed, show: "level", view: "view" }, runtimes, packages, context: fakeContext(), requestFrame: f.requestFrame });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls): the gesture
  await p.ready;
  p.start();
  f.tick(0);
  assert.deepEqual(p.diagnostics.map((x) => x.code), ["H001"], "the init picture: tiles one unit a cell, and the disc");
  play(f, 0, 100);
  assert.equal(p.diagnostics.length, 2, "the disc is gone, and the tiles are still refused: a different refusal");
  assert.doesNotMatch(p.diagnostics[1].message, /ellipse/);
});

/** A bench whose second layer's text sits at a moving x, so the Game Boy refuses it (J044) with a message that changes every instant. */
const bob = (/** @type {any} */ d) => {
  d.ports.out.view.layers[1] = ({ from: () => ({ op: "text", at: [2, 1], str: "A", font: "mono", fill: "coin" }) });
  d.ports.out.view.layers.push({ from: (/** @type {any} */ s) => ({ op: "text", at: [2.1 + (s.t % 0.5), 1], str: "B", font: "mono", fill: "coin" }) });
};

test("(the picture path's) a refusal whose text carries moving values is still one diagnostic while it lasts", async () => {
  const { composed, runtimes, packages } = await drawnBench({ profile: "gameboy", maze: bob, still: true });
  const f = frames();
  const p = createPage({ composed: { ...composed, show: "level", view: "view" }, runtimes, packages, context: fakeContext(), requestFrame: f.requestFrame });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls): the gesture
  await p.ready;
  p.start();
  let ms = 0;
  f.tick(ms);
  while (ms < 8000) { ms += 16; f.tick(ms); }
  assert.ok(p.run.state("level") !== undefined);
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H001"], "J044's message names the sprite's x, which moves; the refusal is the same");
});

test("(the picture path's) a refusal that comes and goes is bounded: the list keeps the last MAX_PAGE_DIAGNOSTICS entries", async () => {
  const flip = (/** @type {any} */ d) => {
    d.ports.out.view.layers[1] = ({ from: () => ({ op: "text", at: [2, 1], str: "A", font: "mono", fill: "coin" }) });
    // listed later at a larger x (J044) half the time, at a smaller one (drawn clean) the other half
    d.ports.out.view.layers.push({ from: (/** @type {any} */ s) => ({ op: "text", at: [s.t % 0.25 < 0.125 ? 2.5 : 1.5, 1], str: "B", font: "mono", fill: "coin" }) });
  };
  const { composed, runtimes, packages } = await drawnBench({ profile: "gameboy", maze: flip, still: true });
  const f = frames();
  const p = createPage({ composed: { ...composed, show: "level", view: "view" }, runtimes, packages, context: fakeContext(), requestFrame: f.requestFrame });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls): the gesture
  await p.ready;
  const list = p.diagnostics;
  p.start();
  let ms = 0;
  f.tick(ms);
  while (ms < 60000) { ms += 16; f.tick(ms); }
  assert.ok(MAX_PAGE_DIAGNOSTICS >= 1);
  assert.equal(p.diagnostics.length, MAX_PAGE_DIAGNOSTICS, "the refusal came and went more often than the bound");
  assert.equal(p.diagnostics, list, "the same array, trimmed in place");
});

test("a throw inside a frame is H004, stops the loop, and status says so", async () => {
  const { page: p, f } = await mount();
  const real = p.driver.frame;
  p.driver.frame = () => { throw new TypeError("The provided value is not of type CanvasImageSource"); };
  p.start();
  f.tick(0);
  assert.equal(p.status().halted, null, "the first frame only sets the clock");
  for (let ms = 16; ms <= 500 && f.waiting; ms += 16) f.tick(ms);
  assert.equal(f.waiting, 0, "no further frame is asked for: a loop that throws every frame would be worse");
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H004"]);
  const d = p.diagnostics[0];
  assert.equal(d.severity, "error");
  assert.match(d.message, /TypeError: The provided value is not of type CanvasImageSource/);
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
  const { page: p, f } = await mount();   // the bench wires pad and fire, not jump
  p.start();
  f.tick(0);
  const n = p.run.log.inputs.length;
  assert.equal(p.key({ type: "keydown", code: "KeyZ" }), false, "jump is declared, not wired");
  assert.equal(p.key({ type: "keydown", code: "Enter" }), false, "no Control binds Enter");
  assert.equal(p.key({ type: "keydown", code: "ShiftLeft" }), false, "nor Shift");
  assert.equal(p.run.log.inputs.length, n, "and sends no input");
  assert.equal(p.key({ type: "keydown", code: "KeyX" }), true);
  assert.equal(p.key({ type: "keydown", code: "ArrowUp" }), true);
  assert.equal(p.key({ type: "keyup", code: "KeyX" }), true);
});

test("(the picture path's) a shown part with no Draw output is H002, and the page draws nothing", async () => {
  const { composed, runtimes, packages } = await drawnBench();
  const ctx = fakeContext(), f = frames();
  const p = createPage({ composed: { ...composed, show: "hero" }, runtimes, packages, context: ctx, requestFrame: f.requestFrame });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls): the gesture
  await p.ready;
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H002"]);
  assert.match(p.diagnostics[0].message, /the page shows hero, which has no Draw output/);
  p.start();
  f.tick(0);
  assert.equal(named(ctx, "drawImage").length, 0);
  assert.equal(p.size, null);
});

test("(the picture path's) an image the page cannot decode is H003, and draws as its box", async () => {
  const failing = await drawnMount(undefined, { decode: async () => { throw new Error("bad bitmap"); } });
  assert.deepEqual(failing.page.diagnostics.map((d) => d.code), ["H003"]);
  assert.match(failing.page.diagnostics[0].message, /level\.sheet \(art\/sheet\.png\) did not decode: bad bitmap/);
  // with no decoder at all, every image draws as its box, and that is not a problem to report
  const none = await drawnMount(undefined, { decode: undefined });
  assert.deepEqual(none.page.sources, {});
  assert.deepEqual(none.page.diagnostics, []);
  // a package that does not carry the file (it was not loaded by kit/package) is H003 too
  const { composed, runtimes } = await drawnBench();
  const p = createPage({ composed, runtimes, packages: [], context: fakeContext(), requestFrame: frames().requestFrame, decode: async () => ({}) });
  p.unlock(); // the bench's Controls take keys, so the page starts locked (declared Controls): the gesture
  await p.ready;
  assert.deepEqual(p.diagnostics.map((d) => d.code), ["H003"]);
  assert.match(p.diagnostics[0].message, /level\.sheet's file art\/sheet\.png is not in a loaded package/);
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
  assert.equal(p.status().seconds, 0.125, "paused, frames draw but do not advance the run");
});

test("(the picture path's) status gives the shown view: its part, port, op count and the profile check", async () => {
  const { page: p, f } = await drawnMount();
  p.start();
  f.tick(0);
  play(f, 0, 125);
  const s = p.status();
  assert.ok(s.view);
  assert.equal(s.T, "1/8");
  assert.equal(s.seconds, 0.125);
  assert.equal(s.paused, false);
  assert.deepEqual(s.diagnostics, p.run.diagnostics);
  assert.deepEqual(s.page, p.diagnostics);
  assert.equal(s.view.part, "scr");
  assert.equal(s.view.port, "view");
  assert.ok(s.view.ops > 0);
  assert.equal(s.view.check, null, "built without a profile, nothing is checked");
  assert.equal(p.why(), p.run.why());
  p.driver.pause();
  f.tick(500);
  assert.equal(p.status().paused, true);
  assert.equal(p.status().seconds, 0.125, "paused, frames draw but do not advance the run");
});
