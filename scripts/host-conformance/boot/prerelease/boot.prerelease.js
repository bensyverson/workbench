// The bundled page boots in each real browser, and its run is `wb run`'s. For each fixture (fixtures.js) the page `wb bundle`
// writes is loaded from file:// in WebKit (sleepy) and Chrome (Brave here); the probe (probe.js) reads, once the page has settled,
// its status, the Workers it started and the DOM of each fixture pane, and the test holds:
//   - the console has no error or warning, both Workers (editor core, run worker) are blob Workers that answered, and the status
//     says the core answered ("ok");
//   - each pane's text (a panel's text boxes; a markup view's elements, attributes and text) equals `wb run`'s `print pane=`, exactly.
// Then the same page with its core damaged (corrupt.js) must show "The page could not start: ..." and not a blank page; the
// damage the page cannot say is in known.js with its leaf. Needs the sandbox off, a `wb` build (WB_BIN, or target/release/wb here
// or in the main checkout; its embedded core is the one bundled) and a browser; an absent one skips.
// WB_BOOT_PLANT=1 changes one digit of what `wb run` is taken to have said (a planted difference, to see the test go red; it
// changes only what the test reads); WB_BOOT_STRICT=1 ignores known.js.
import assert from "node:assert/strict";
import { test } from "node:test";
import { forEachEngine } from "../../testing.js";
import { findWb } from "../../text/bound.js";
import { DAMAGES, corrupt } from "../corrupt.js";
import { bundlePage, headlessPanes } from "../headless.js";
import { FIXTURES } from "../fixtures.js";
import { BLANK } from "../known.js";
import { COULD_NOT_START, instrument, parseSeen } from "../probe.js";
import { compare, show } from "../tokens.js";

const wb = findWb();
const strict = process.env.WB_BOOT_STRICT === "1";
const plant = process.env.WB_BOOT_PLANT === "1";
/** The window both browsers get: a narrower one makes Chrome fold the dock and the views' tabs away. */
const RUN = { size: "1280x800", timeoutMs: 60000 };

/** The first digit of the first text token, changed: what a planted fault looks like. @param {import("../tokens.js").Token[]} tokens */
function planted(tokens) {
  return tokens.map((t, i) => (i === tokens.findIndex((u) => u.kind === "text" && /\d/.test(u.text)) && t.kind === "text" ? { ...t, text: t.text.replace(/\d/, (d) => String((Number(d) + 1) % 10)) } : t));
}

if (!wb) {
  test("the bundled page boots in the browsers", { skip: "no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN" }, () => {});
} else {
  for (const fixture of FIXTURES) {
    const html = await bundlePage(wb, fixture);
    const want = await headlessPanes(wb, fixture);
    const page = instrument(html, { panes: fixture.panes, deadlineMs: 40000, quietMs: 600, expect: "boot" });

    await forEachEngine(`${fixture.name}: boots from file:// and its panes equal wb run's`, async (t, engine) => {
      const got = await engine.run({ html: page }, RUN);
      assert.equal(got.failed, false, got.text);
      const seen = parseSeen(got.text);
      t.diagnostic(`${engine.label}: ${seen.ua}; settled in ${seen.settledMs} ms; status "${seen.status}"; ${seen.workers.length} workers (${seen.workers.map((w) => w.scheme).join(", ")})`);
      assert.deepEqual(got.console, [], `${fixture.name} in ${engine.name}: the console has errors or warnings`);
      assert.equal(seen.booted, true, `${fixture.name} in ${engine.name} never settled with a status: root says ${JSON.stringify(seen.root)}`);
      assert.equal(seen.status, "ok", `${fixture.name} in ${engine.name}: the page's status is not "ok" (core did not answer cleanly)`);
      assert.deepEqual(
        seen.workers,
        [
          { scheme: "blob", answered: true, errors: [] },
          { scheme: "blob", answered: true, errors: [] },
        ],
        `${fixture.name} in ${engine.name}: expected the editor core and the run worker, both blob Workers that answered`,
      );
      for (const pane of seen.panes) {
        const headless = want.get(pane.name);
        assert.ok(headless && headless.tokens.length > 0, `wb run printed nothing for pane ${pane.name}`);
        assert.ok(pane.found, `${fixture.name} in ${engine.name}: the page shows no pane titled ${pane.name}`);
        const expected = plant ? planted(headless.tokens) : headless.tokens;
        const c = compare(expected, pane.tokens, { textsOnly: !headless.markup });
        t.diagnostic(`${pane.name}: ${expected.length} tokens from wb run, ${pane.tokens.length} in the page's DOM (${headless.markup ? "markup" : "texts"}): ${c.ok ? "equal" : "DIFFERENT"}`);
        assert.ok(
          c.ok,
          c.ok
            ? ""
            : `${fixture.name} pane ${pane.name} in ${engine.name} differs from wb run at token ${c.at} (wb run ${c.wantCount} tokens, page ${c.gotCount}):\n  wb run: ${show(c.want)}\n  page:   ${show(c.got)}`,
        );
      }
    }, { run: RUN });
  }

  const html = await bundlePage(wb, FIXTURES[0]);
  for (const damage of DAMAGES) {
    const page = instrument(corrupt(html, damage), { panes: [], deadlineMs: 6000, quietMs: 300, expect: "error" });
    await forEachEngine(`a core damaged as ${damage} gives the page's error, not a blank page`, async (t, engine) => {
      const got = await engine.run({ html: page }, RUN);
      assert.equal(got.failed, false, got.text);
      const seen = parseSeen(got.text);
      const said = seen.root.startsWith(COULD_NOT_START);
      t.diagnostic(`${engine.label}: root says ${JSON.stringify(seen.root.slice(0, 120))}; ${seen.workers.length} workers started`);
      const known = strict ? undefined : BLANK.get(damage);
      if (known === undefined) {
        assert.ok(said, `${damage} in ${engine.name}: the page does not say it could not start; its root says ${JSON.stringify(seen.root)}`);
        assert.ok(seen.root.length > COULD_NOT_START.length + 2, `${damage} in ${engine.name}: the page gives no reason after "${COULD_NOT_START}"`);
      } else {
        t.diagnostic(`known: ${known}`);
        assert.equal(said, false, `${damage} in ${engine.name}: the page now says it could not start, so the record in known.js is stale: remove it (${known})`);
        assert.equal(seen.root, "", `${damage} in ${engine.name}: the known blank page now shows ${JSON.stringify(seen.root)}: update known.js`);
      }
    }, { run: RUN });
  }
}
