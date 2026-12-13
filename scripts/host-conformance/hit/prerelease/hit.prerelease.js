// A press goes where a person's pointer would. `wb run` presses the control its own hit test finds at a point (`press at=`); a
// person's pointer goes to whatever the browser's layout puts under it. For each fixture (fixtures.js: panels, overlap, translate,
// scale, quarter-turn, covers, a chart, round shapes, a stack with `hits: .all`) the page `wb bundle` writes is loaded from
// file:// in WebKit (sleepy) and Chrome (Brave here); `document.elementFromPoint` is asked at each sample point and the nearest
// control above the element it finds is compared with the control `wb run` presses there. A point counts only where the core's
// answer holds 1 px around it. The core's 12 px aim, a refused element and the records of known.js are accounted for; anything
// else fails, naming the fixture, the point and both controls; a record that no point shows fails too (it is stale). Needs the
// sandbox off, a `wb` build (WB_BIN, or target/release/wb here or in the main checkout; its embedded core is the one bundled) and
// a browser; an absent one skips.
// WB_HIT_PLANT=1 lays a layer of the page's own over part of every fixture (a planted fault, to see the test go red; it changes
// only the page the browser is asked in); WB_HIT_STRICT=1 ignores known.js.
import assert from "node:assert/strict";
import { test } from "node:test";
import { forEachEngine } from "../../testing.js";
import { findWb } from "../../text/bound.js";
import { compare, verdict } from "../compare.js";
import { FIXTURES } from "../fixtures.js";
import { KNOWN } from "../known.js";
import { instrument, parseSeen } from "../page.js";
import { prepare } from "../session.js";

const wb = findWb();
const strict = process.env.WB_HIT_STRICT === "1";
const plant = process.env.WB_HIT_PLANT === "1";
/** A window wide enough that the page's dock leaves the fixture's pane whole (a narrower one clips it). */
const RUN = { size: "2400x1000", timeoutMs: 60000 };

if (!wb) {
  test("the browser reaches the control the core presses", { skip: "no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN" }, () => {});
} else {
  for (const fixture of FIXTURES) {
    const prepared = await prepare(wb, fixture);
    const known = strict ? new Map() : (KNOWN.get(fixture.name) ?? new Map());
    /** The answers each browser gave, by engine, so the last test can hold them equal. @type {Map<string, Record<string, string>>} */
    const answered = new Map();
    const page = instrument(prepared.html, {
      pane: prepared.tab,
      unit: prepared.where.unit,
      points: prepared.samples,
      deadlineMs: 40000,
      quietMs: 600,
      plant,
      rootSelector: prepared.root,
    });

    await forEachEngine(`${fixture.name}: elementFromPoint reaches the control wb run presses`, async (t, engine) => {
      const got = await engine.run({ html: page }, RUN);
      assert.equal(got.failed, false, got.text);
      const seen = parseSeen(got.text);
      assert.ok(seen.found, `${fixture.name} in ${engine.name}: the page never showed pane "${prepared.tab}" (or its svg)`);
      const { left, top, width, height } = seen.box;
      assert.ok(
        left >= 0 && top >= 0 && left + width <= seen.viewport.width && top + height <= seen.viewport.height,
        `${fixture.name} in ${engine.name}: the pane's svg (${Math.round(left)},${Math.round(top)} ${Math.round(width)}x${Math.round(height)}) is not inside the window (${seen.viewport.width}x${seen.viewport.height}): the points beyond the edge would read null`,
      );
      answered.set(engine.name, seen.answers);
      const result = compare({ samples: prepared.samples, core: prepared.core, browser: seen.answers, landed: prepared.landed, refused: prepared.refused, known: new Set(known.keys()), what: prepared.what });
      t.diagnostic(`${engine.label}: ${seen.ua}; devicePixelRatio ${seen.dpr}; window ${seen.viewport.width}x${seen.viewport.height}; svg at ${left.toFixed(1)},${top.toFixed(1)} ${width.toFixed(1)}x${height.toFixed(1)}; settled in ${seen.settledMs} ms`);
      t.diagnostic(
        `${prepared.samples.length} sample points, ${result.unstable} dropped (the core's answer changes within 1 px), ${result.compared} compared: ${result.agree} agree, ${result.aim.length} differ only by the core's 12 px aim, ` +
          `${[...result.known.values()].reduce((n, rows) => n + rows.length, 0)} known, ${result.refused.length} on refused elements, ${result.real.length} real`,
      );
      for (const [key, rows] of result.known) t.diagnostic(`known: ${rows.length} points, ${key}: ${known.get(key)}`);
      if (result.refused.length > 0) t.diagnostic(`refused (listed, not compared): ${[...prepared.refused].map(prepared.what).join(", ")}: ${result.refused.length} points the browser reaches them at`);
      // the page says itself where the core cannot aim (W015: a turn that is no quarter-turn); that is the refusal this fixture lists
      const said = got.console.filter((l) => fixture.refuses !== undefined && l.level === "warning" && l.text.includes("W015"));
      for (const l of said) t.diagnostic(`the page warns, as expected: ${l.text.slice(0, 160)}`);
      assert.deepEqual(got.console.filter((l) => !said.includes(l)), [], `${fixture.name} in ${engine.name}: the console has errors or warnings`);
      const problems = verdict(result, known, prepared.what, { strict });
      assert.deepEqual(problems, [], `${fixture.name} in ${engine.name}:\n${problems.join("\n")}`);
    }, { run: RUN });

    test(`${fixture.name}: WebKit and Chrome reach the same control at every point`, (t) => {
      if (answered.size < 2) return t.skip("fewer than two browsers ran");
      const [first, second] = [...answered.values()];
      const differ = Object.keys(first).filter((k) => first[k] !== second[k]);
      assert.deepEqual(differ.slice(0, 8).map((k) => `${k}: ${first[k]} / ${second[k]}`), []);
    });
  }
}
