// WB007's promise in each real browser: no string the page draws is wider than the headless bound. The page's own
// web/measure.js measures the corpus on a real canvas in the face the panels use; `wb preview` gives Monospace.width for the
// same strings; a string wider than its bound fails, naming string, class, browser, the face it resolved and both widths. The
// slack per class is printed either way. Needs the sandbox off, a `wb` build (WB_BIN, or target/release/wb here or in the main
// checkout) and a browser; an absent one skips. WB_TEXT_BOUND_SHRINK=<factor> scales every bound (a planted too-narrow bound,
// to see the test go red; it changes the bound the test reads, never the product). Families in known.js are printed, not failed;
// WB_TEXT_STRICT=1 fails on them too.
import assert from "node:assert/strict";
import { test } from "node:test";
import { forEachEngine } from "../../testing.js";
import { describe, failures, rows, slackByClass, slackLines } from "../analyze.js";
import { KNOWN } from "../known.js";
import { findWb, headlessWidths } from "../bound.js";
import { family, usable } from "../corpus.js";
import { panelFace, textPage } from "../page.js";

const wb = findWb();
const strict = process.env.WB_TEXT_STRICT === "1";
const shrink = Number(process.env.WB_TEXT_BOUND_SHRINK ?? "1");
/** How many failures a message names in full. */
const NAMED = 12;

if (!wb) {
  test("text bound in the browsers", { skip: "no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN" }, () => {});
} else {
  const samples = usable();
  const { face } = panelFace();
  const texts = samples.map((s) => s.text);
  const bounds = (await headlessWidths(texts, { wb })).map((w) => w * shrink);

  await forEachEngine(`no browser width exceeds Monospace.width over ${samples.length} strings`, async (t, engine) => {
    const got = await engine.run({ html: textPage(texts, face) });
    assert.equal(got.failed, false, got.text);
    const answer = JSON.parse(got.text);
    const all = rows(samples, bounds, answer.widths);
    t.diagnostic(`${engine.label}: ${answer.ua}`);
    t.diagnostic(`face ${answer.face}; canvas font "${answer.canvasFont}"; resolved family ${answer.resolved}; advances ${JSON.stringify(answer.advances)}`);
    for (const line of slackLines(slackByClass(all))) t.diagnostic(line);
    const wider = failures(all);
    const known = strict ? [] : wider.filter((r) => KNOWN.has(family(r.cls)));
    for (const [name, why] of KNOWN) {
      const n = known.filter((r) => family(r.cls) === name).length;
      if (n > 0) t.diagnostic(`known: ${n} ${name} strings over the bound: ${why}`);
    }
    const bad = wider.filter((r) => !known.includes(r));
    assert.equal(
      bad.length,
      0,
      `${bad.length} of ${all.length} strings are wider in ${engine.name} than the bound:\n` +
        bad.slice(0, NAMED).map((r) => "  " + describe(r, engine.name, answer.resolved)).join("\n") +
        (bad.length > NAMED ? `\n  ... and ${bad.length - NAMED} more` : ""),
    );
  });
}
