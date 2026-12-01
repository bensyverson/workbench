// @ts-nocheck: fake elements and pages, which TypeScript cannot follow here.
// A render view's drag (project/2026-11-30-view-drag-draft.md, "Revised draft" and the amendments), with no DOM: the
// attributes as read, the record they make, the target under the pointer, and the sends of a drag. The cases are a
// note on a piano roll, a card on a board (not a game) and a unit on a map; the kit knows none of their words.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseMarkup } from "../markup.js";
import { gesturesOf } from "../gestures.js";
import { dragRecord, needsTarget, fits, framedPoint, targetUnder, oversFor, createDragger, DRAG_SLOP } from "../drag.js";
import { land } from "../land.js";

test("a label of the dragged thing is skipped with it, though the frame rule lifts it out: it is no target of its own drag", () => {
  const parsed = parseMarkup(`<svg><g wb-drag="m" wb-value='{"card":1}'><text wb-at="1 1" wb-over='{"before":1}'>one</text></g><g wb-drag="m" wb-value='{"card":2}'><text wb-at="2 2" wb-over='{"before":2}'>two</text></g></svg>`);
  const { nodes } = land(parsed.nodes, { min: [0, 0], max: [10, 10] });
  assert.deepEqual(oversFor(nodes, { control: "m", value: { card: 1 } }), [{ before: 2 }]);
});

const read = (markup) => gesturesOf(parseMarkup(markup).nodes);
const dragOf = (markup) => read(markup).drags[0];
const problems = (markup) => read(markup).problems.map((p) => p.message).join("\n");

test("wb-drag with wb-value, wb-point, wb-phase and wb-at is read as one drag; wb-over as a target", () => {
  const found = read(`<svg><g wb-drag="move" wb-value='{"unit":3}' wb-point="to" wb-phase="stage" wb-at="4 5"/><rect wb-over='{"zone":"north"}'/></svg>`);
  assert.deepEqual(found.problems, []);
  const [d] = found.drags;
  assert.deepEqual([d.control, d.value, d.point, d.phase, d.at], ["move", { unit: 3 }, "to", "stage", [4, 5]]);
  assert.deepEqual(found.overs.map((o) => o.value), [{ zone: "north" }]);
  assert.deepEqual(found.gestures, [], "a drag is no click, bind or grip");
  assert.deepEqual(dragOf(`<div wb-drag="move"/>`).value, {});
});

test("one element may have a click (wb-control) and a drag: both read its wb-value", () => {
  const found = read(`<div wb-control="move" wb-drag="move" wb-value='{"card":1}'/>`);
  assert.deepEqual(found.problems, []);
  assert.equal(found.gestures[0].kind, "send");
  assert.deepEqual([found.gestures[0].value, found.drags[0].value], [{ card: 1 }, { card: 1 }]);
});

test("drag attributes that cannot be read are said", () => {
  assert.match(problems(`<input wb-drag="move"/>`), /native input/);
  assert.match(problems(`<div wb-phase="stage"/>`), /wb-phase without wb-drag/);
  assert.match(problems(`<div wb-point="to"/>`), /wb-point without wb-drag/);
  assert.match(problems(`<div wb-drag="move" wb-grip="g"/>`), /wb-grip/);
  assert.match(problems(`<div wb-drag="move" wb-param="p" wb-value="1"/>`), /wb-param/);
  assert.match(problems(`<div wb-over="5"/>`), /wb-over.*not an object/);
  assert.match(problems(`<div wb-over="{x"/>`), /wb-over.*not JSON/);
  assert.match(problems(`<div wb-drag="move" wb-value="[1]"/>`), /not an object|not one/);
  assert.match(problems(`<div wb-drag="" />`), /wb-drag/);
  assert.match(problems(`<div wb-drag="move" wb-point=""/>`), /wb-point/);
  assert.match(problems(`<div wb-drag="move" wb-value='{"to":1}' wb-point="to"/>`), /'to'.*twice/);
  assert.match(problems(`<div wb-drag="move" wb-point="to" wb-phase="to"/>`), /'to'.*twice/);
});

test("the record is wb-value, the target's wb-over, the point and the phase", () => {
  const d = dragOf(`<g wb-drag="move" wb-value='{"note":7}' wb-phase="stage"/>`);
  assert.deepEqual(dragRecord(d, { pitch: 60, beat: 2 }, null, "preview"), { note: 7, pitch: 60, beat: 2, stage: "preview" });
  assert.deepEqual(dragRecord(dragOf(`<g wb-drag="move" wb-point="to"/>`), null, [1, 2], "commit"), { to: [1, 2] }, "no wb-phase: no phase field");
});

test("a point is where the pointer is, or with wb-at that point moved as far as the pointer has traveled, held in the frame", () => {
  const extent = { min: [0, 0], max: [100, 50] };
  assert.deepEqual(framedPoint(null, [10, 10], [30, 20], extent), [30, 20]);
  assert.deepEqual(framedPoint([40, 25], [10, 10], [30, 5], extent), [60, 20]);
  assert.deepEqual(framedPoint([95, 5], [10, 10], [30, 0], extent), [100, 0]);
  assert.deepEqual(framedPoint(null, [0, 0], [-3, 70], extent), [0, 50]);
});

const SCHEMA = { fields: ["card", "column", "before", "stage"], required: ["card"] };

test("a target fits a drag when every field it names is one of the drag's record", () => {
  assert.equal(fits({ column: 1 }, SCHEMA), true);
  assert.equal(fits({ column: 1, row: 2 }, SCHEMA), false);
  assert.equal(fits({ row: 2 }, null), true, "with no schema every target fits");
});

test("a drag needs a target when its record has a field it does not fill that has no default, or, without a point, that a target gives", () => {
  const card = dragOf(`<div wb-drag="m" wb-value='{"card":1}' wb-phase="stage"/>`);
  assert.equal(needsTarget(card, SCHEMA, [{ column: 2 }]), true, "column has a default, and the columns give it");
  assert.equal(needsTarget(card, SCHEMA, []), false);
  assert.equal(needsTarget(card, { fields: ["card", "column", "stage"], required: ["card", "column"] }, []), true, "no default: it cannot send without one");
  const unit = dragOf(`<g wb-drag="m" wb-value='{"unit":1}' wb-point="to"/>`);
  const map = { fields: ["unit", "to", "zone"], required: ["unit", "to"] };
  assert.equal(needsTarget(unit, map, [{ zone: "a" }]), false, "wb-point fills the record: it commits wherever it is let go");
  assert.equal(needsTarget(unit, { ...map, required: ["unit", "to", "zone"] }, [{ zone: "a" }]), true);
  assert.equal(needsTarget(card, SCHEMA, [{ row: 2 }]), false, "a target that does not fit is another drag's");
});

/** A fake element: attributes and a parent. */
const el = (attrs, parent = null) => ({ parentNode: parent, getAttribute: (k) => (Object.hasOwn(attrs, k) ? attrs[k] : null) });

test("the target is the first wb-over at or around the hits, top first, skipping the dragged thing and what it holds", () => {
  const host = el({});
  const column = el({ "wb-over": '{"column":1}' }, host);
  const dragged = el({ "wb-drag": "m", "wb-value": '{"card":1,"x":2}' }, column);
  const label = el({}, dragged);
  const other = el({ "wb-drag": "m", "wb-value": '{"card":2}', "wb-over": '{"before":2}' }, column);
  const drag = { control: "m", value: { x: 2, card: 1 } };
  const found = (hits, schema = SCHEMA) => targetUnder(hits, host, drag, schema)?.value ?? null;
  assert.deepEqual(found([label, dragged, column, host]), { column: 1 }, "looked down through the dragged thing");
  assert.deepEqual(found([other, column]), { before: 2 }, "the nearest, alone: the column's is not merged");
  const copy = el({ "wb-drag": "m", "wb-value": '{"x":2,"card":1}', "wb-over": '{"before":1}' }, column);
  assert.deepEqual(found([el({}, copy), copy, column]), { column: 1 }, "the same wb-drag and wb-value is the dragged thing");
  assert.deepEqual(found([other], { fields: ["card", "column"], required: [] }), { column: 1 }, "a target that does not fit is passed over, for one around it");
  assert.equal(found([el({ "wb-over": '{"column":3}' }, null)]), null, "outside the view");
  assert.equal(found([host]), null);
});

/** A dragger over a fake page: `under` is the target by pointer x, frame points are client pixels. */
function rig({ markup, overs = [], under = () => null, schema = SCHEMA }) {
  const sent = [], waiting = [];
  const dragger = createDragger({
    send: (d) => sent.push(d),
    schema: () => schema,
    overs: () => overs,
    target: (x, y) => under(x, y),
    point: (x, y) => [x, y],
    extent: () => ({ min: [0, 0], max: [200, 100] }),
    later: (fn) => waiting.push(fn),
  });
  const frame = () => { for (const fn of waiting.splice(0)) fn(); };
  const start = (x = 0, y = 0) => dragger.press(dragOf(markup), { x, y, time: 1 });
  return { sent, dragger, frame, start, move: (x, y = 0, time = 2) => dragger.move({ x, y, time }), up: (x, y = 0, time = 9) => dragger.release({ x, y, time }), records: () => sent.map((d) => d.value) };
}
const PHASED = `<div wb-drag="m" wb-value='{"card":1}' wb-phase="stage"/>`;
const columns = { overs: [{ column: 0 }, { column: 1 }], under: (x) => (x < 100 ? { column: 0 } : x < 200 ? { column: 1 } : null) };

test("a press and release in place sends nothing: it is a click, and the click is not swallowed", () => {
  const r = rig({ markup: PHASED, ...columns });
  r.start(10, 10);
  assert.equal(r.move(10 + DRAG_SLOP - 1, 10), false);
  r.up(11, 10);
  r.frame();
  assert.deepEqual(r.sent, []);
  assert.equal(r.dragger.swallows(1), false);
});

test("a drag begins after 3 px, previews at each change at most once a frame, and commits at the release", () => {
  const r = rig({ markup: PHASED, ...columns });
  r.start(10);
  assert.equal(r.move(10 + DRAG_SLOP), true, "the move that begins it");
  assert.equal(r.move(20), false);
  assert.deepEqual(r.sent, [], "a preview waits for the frame");
  r.frame();
  r.move(30); r.frame();
  r.move(120); r.move(130); r.frame();
  r.up(130);
  r.frame();
  assert.deepEqual(r.records(), [
    { card: 1, column: 0, stage: "preview" },
    { card: 1, column: 1, stage: "preview" },
    { card: 1, column: 1, stage: "commit" },
  ]);
  assert.deepEqual(r.sent.map((d) => [d.control, d.phase]), [["m", "preview"], ["m", "preview"], ["m", "commit"]]);
  assert.equal(r.dragger.swallows(1), true, "no click follows a drag that began");
  assert.equal(r.dragger.swallows(0), false, "a key's click is a click");
});

test("leaving every target sends one outside with the last record, returning sends preview again, and releasing out there cancels", () => {
  const r = rig({ markup: PHASED, ...columns });
  r.start(); r.move(50); r.frame();
  r.move(300); r.frame(); r.move(310); r.frame();
  r.move(50); r.frame();
  r.move(300); r.frame();
  r.up(300);
  assert.deepEqual(r.records().map((v) => [v.column, v.stage]), [[0, "preview"], [0, "outside"], [0, "preview"], [0, "outside"], [0, "cancel"]]);
  assert.deepEqual(r.sent.map((d) => d.phase), ["preview", "preview", "preview", "preview", "commit"]);
});

test("a drag that needs a target and has seen none sends nothing, however it ends", () => {
  const r = rig({ markup: PHASED, ...columns });
  r.start(300); r.move(320); r.frame(); r.up(330);
  r.start(300); r.move(320); r.frame(); r.dragger.cancel();
  assert.deepEqual(r.sent, []);
});

test("Escape, a lost pointer or the kit dropping the drag sends cancel after a preview, with the last record sent, once", () => {
  const r = rig({ markup: PHASED, ...columns });
  r.start(); r.move(50); r.frame();
  r.move(150);
  r.dragger.cancel(7);
  r.dragger.cancel(8);
  r.frame();
  r.up(150);
  assert.deepEqual(r.records(), [{ card: 1, column: 0, stage: "preview" }, { card: 1, column: 0, stage: "cancel" }]);
  assert.equal(r.sent[1].time, 7);
  assert.equal(r.dragger.swallows(1), true);
  const early = rig({ markup: PHASED, ...columns });
  early.start(); early.move(50); early.dragger.cancel(); early.frame();
  assert.deepEqual(early.sent, [], "before any preview nothing is sent");
});

test("without wb-phase one record is sent, at the release; cancelled, none; over no target, none", () => {
  const markup = `<div wb-drag="m" wb-value='{"card":1}'/>`;
  const r = rig({ markup, ...columns });
  r.start(); r.move(50); r.frame(); r.move(150); r.frame();
  assert.deepEqual(r.sent, []);
  r.up(150);
  r.start(); r.move(50); r.dragger.cancel();
  r.start(); r.move(50); r.up(300);
  assert.deepEqual(r.records(), [{ card: 1, column: 1 }]);
  assert.equal(r.sent[0].phase, "commit");
});

test("a point drag follows the pointer's travel from its wb-at and commits wherever it is let go", () => {
  const r = rig({ markup: `<g wb-drag="m" wb-value='{"unit":2}' wb-point="to" wb-at="50 40" wb-phase="stage"/>`, schema: { fields: ["unit", "to", "stage"], required: ["unit", "to"] } });
  r.start(53, 42);
  r.move(63, 62); r.frame();
  r.up(900, 62);
  assert.deepEqual(r.records(), [{ unit: 2, to: [60, 60], stage: "preview" }, { unit: 2, to: [200, 60], stage: "commit" }]);
});

test("two presses do not make two drags, and a new press forgets the last one's swallow", () => {
  const r = rig({ markup: PHASED, ...columns });
  assert.equal(r.start(), true);
  assert.equal(r.start(40), false);
  r.move(50); r.up(50);
  assert.equal(r.dragger.swallows(1), true);
  r.dragger.reset();
  assert.equal(r.dragger.swallows(1), false);
});

test("wb-from is a drag's start point, read with it, and draws nothing: wb-at stays as it is", () => {
  const found = read(`<svg><rect wb-drag="move" wb-value='{"desk":1}' wb-point="to" wb-from="1.5 2"/></svg>`);
  assert.deepEqual(found.problems, []);
  assert.deepEqual([found.drags[0].from, found.drags[0].at], [[1.5, 2], null]);
  assert.equal(dragOf(`<g wb-drag="move" wb-point="to"/>`).from, null);
});

test("wb-from that cannot be read, or without wb-point or wb-drag, is said", () => {
  assert.match(problems(`<g wb-drag="move" wb-point="to" wb-from="4"/>`), /wb-from.*not two numbers/);
  assert.match(problems(`<g wb-drag="move" wb-from="4 5"/>`), /wb-from without wb-point/);
  assert.match(problems(`<g wb-from="4 5"/>`), /wb-from without wb-point/);
  assert.equal(read(`<g wb-drag="move" wb-from="4 5"/>`).drags.length, 1, "the drag itself is still read");
});

test("with wb-from the point is it, moved as far as the pointer has traveled and held in the frame; it wins over wb-at", () => {
  const schema = { fields: ["desk", "to", "stage"], required: ["desk", "to"] };
  for (const at of ["", ' wb-at="150 90"']) {
    const r = rig({ markup: `<rect wb-drag="m" wb-value='{"desk":1}' wb-point="to" wb-from="20 30" wb-phase="stage"${at}/>`, schema });
    r.start(53, 42);
    r.move(63, 62); r.frame();
    r.up(900, 0);
    assert.deepEqual(r.records(), [{ desk: 1, to: [30, 50], stage: "preview" }, { desk: 1, to: [200, 0], stage: "commit" }], at);
  }
});
