// The gpu-parity cases on the Chrome engine of the shared driver: the same CASES, the same page and the same figure
// (crates/bench-gpu's TOLERANCE, 1e-3 per color component, alpha exactly 1, and the warp stress case's one override with its
// reason), plus the faults control, which must pass. An agent debugging "the picture is wrong in Chrome" needs to know whether
// the shader or the browser is at fault, so the run prints the renderer line (vendor, renderer, float readback, and whether the
// renderer is a software rasterizer): a software result is a conformance result for the shader's math, not a statement about
// any GPU. The planted-fault run itself stays in gpu-parity's WebKit prerelease; this file runs its control.
//
// Skips with a reason where there is no Chromium-family browser, no WebGL2, or no float readback (EXT_color_buffer_float).
// Needs the sandbox off: headless Brave launches through macOS services and binds a port.
//
//   perl scripts/guide-trial/with-timeout.pl 400 node --test scripts/host-conformance/gpu/prerelease/gpu-chrome.prerelease.js
//
// WB_GPU_CHROME_STRICT=1 fails on known.js records too; WB_GPU_PLANT=1 moves one readback float (a planted fault, to see the
// check go red; the product is unchanged).
import { test } from "node:test";
import assert from "node:assert/strict";
import { CASES } from "../../../gpu-parity/cases.js";
import { compareReadback, drawChromium, findWb, jobOf, outsideFigure, readbackBytes, rendererLineWithSoftware, runCasesChromium, programOf, softwareRenderer } from "../../../gpu-parity/lib.js";
import { GPU_FLAGS } from "../../chromium.js";
import { probeEngine } from "../../engines.js";
import { skipFor } from "../../testing.js";
import { plantDifference } from "../lib.js";
import { KNOWN } from "../known.js";

const strict = process.env.WB_GPU_CHROME_STRICT === "1";
const plant = process.env.WB_GPU_PLANT === "1" ? plantDifference : undefined;

/**
 * Whether the Chrome half can run here: a Chromium-family browser starts with the GPU flags on, its page gets a WebGL2 context,
 * and pixels can be read back as floats.
 * @returns {Promise<import("../../types.js").Probe>}
 */
async function probeChrome() {
  const p = await probeEngine("chromium", { flags: GPU_FLAGS, timeoutMs: 20000 });
  if (!p.ok) return p;
  /** @type {{ renderer: import("../../../gpu-parity/lib.js").Renderer | null } | undefined} */
  let drawn;
  try {
    drawn = await drawChromium([], { timeoutMs: 30000 });
  } catch (e) {
    return { ok: false, why: `chromium could not run the GPU probe page: ${/** @type {Error} */ (e).message}` };
  }
  const r = drawn.renderer;
  if (!r) return { ok: false, why: "the page got no WebGL2 context" };
  if (!r.floatReadback) return { ok: false, why: `${r.renderer} has no EXT_color_buffer_float, so pixels cannot be read back as floats` };
  return { ok: true, label: `chromium (${r.renderer})` };
}

const p = await probeChrome();
const skip = skipFor("chromium", p);
if (skip) console.log(skip);
const wb = p.ok ? findWb() : "";

test("every recorded case within the kit's figure of the interpreter on Chrome, over every param set, alpha exactly 1 [chromium]", { skip }, async (t) => {
  const { renderer, results } = await runCasesChromium(wb, CASES, { plant });
  assert.ok(renderer, "the page got no WebGL2 context");
  t.diagnostic(rendererLineWithSoftware(renderer));
  if (softwareRenderer(renderer)) t.diagnostic("software rasterizer: this run is a conformance result for the shader's math, not a statement about any GPU");
  /** @type {string[]} */
  const failures = [];
  for (const r of results) {
    if (r.ok) {
      const worsts = r.text.split("\n").filter((l) => l.includes("worst")).map((l) => l.trim());
      t.diagnostic(`${r.case.name}: ${r.text.split("\n")[0]}${worsts.length ? `; ${worsts.join("; ")}` : ""}`);
      continue;
    }
    const rec = KNOWN.get(r.case.name);
    if (rec && !strict) t.diagnostic(`known (${rec.leaf}): ${rec.why}\n  ${r.case.name}: ${r.text}`);
    else failures.push(`${r.case.name}:\n${r.text}`);
  }
  for (const [name, rec] of KNOWN) {
    const r = results.find((x) => x.case.name === name);
    assert.ok(!r?.ok, `the known record ${name} is stale (leaf ${rec.leaf}: ${rec.why}): the case now passes on chromium; delete it from known.js`);
  }
  assert.equal(failures.length, 0, failures.join("\n\n"));
});

test("the faults control on Chrome: the unplanted swirl-74 shader is within the kit's figure [chromium]", { skip }, async (t) => {
  const c = CASES[CASES.length - 1];
  const shader = programOf(wb, c);
  const drawn = await drawChromium([jobOf(shader)], { timeoutMs: 60000 });
  const d = drawn.jobs[0];
  assert.equal(d.error, null, `the GPU did not draw the control: ${d.error}`);
  const cmp = compareReadback(wb, c, readbackBytes(d.sets));
  assert.ok(!outsideFigure(cmp), cmp.text);
  t.diagnostic(`control within the figure: ${cmp.text.split("\n")[0]}`);
});
