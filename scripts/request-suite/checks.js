// One predicate per request in requests.json, over the leg's final workbench text and what the kit says of it. Each is
// read from its request's words, not from a reference answer: it asks whether the person got what they typed, and
// leaves open how. A predicate answers true, or one sentence on what is wrong. The leg's text builds when one runs.

/** @import { Context, Predicate } from "./lib/types.d.ts" */

/** @param {Context} ctx @returns {any[]} */
const parts = (ctx) => ctx.show.parts;
/** @param {Context} ctx @param {string} pkg @returns {any[]} */
const partsOf = (ctx, pkg) => parts(ctx).filter((p) => p.package === pkg);
/** @param {Context} ctx @param {string} suffix @returns {any} the first param whose address ends so */
const paramEnding = (ctx, suffix) => parts(ctx).flatMap((p) => p.params).find((p) => p.address.endsWith(suffix));
/** @param {Context} ctx @returns {Array<{ from: string, to: string }>} */
const wires = (ctx) => ctx.show.wires.flatMap((/** @type {string} */ row) => {
  const found = /^(\S+) → (\S+?):/.exec(row);
  return found ? [{ from: found[1], to: found[2] }] : [];
});
/** @param {Context} ctx @returns {any[]} each part's state from the played run */
const states = (ctx) => ctx.run?.read?.state ?? [];
/** @param {string} text @param {string} what */
const count = (text, what) => text.split(what).length - 1;

/** The first reason in the list that holds, else true. @param {Array<[boolean, string]>} refusals */
const unless = (...refusals) => refusals.find(([bad]) => bad)?.[1] ?? true;

/** @type {Record<string, Predicate>} */
export const checks = {
  "survey-reach": (ctx) => {
    const reach = paramEnding(ctx, ".param.reach");
    return unless([!reach, "no part has a reach param any more"], [reach?.value !== 10, `reach is ${reach?.value}, not 10`]);
  },

  // the plate's box in the ground's frame (kit/wb show's stacks), with the ground 160 by 100 m
  "survey-plate-corner": (ctx) => {
    const plate = ctx.show.stacks.find((/** @type {any} */ s) => s.view.endsWith(".view.plate"));
    const ground = ctx.show.stacks.find((/** @type {any} */ s) => s.over === null);
    if (!plate || !ground) return "the plate or the ground is no longer a stacked view";
    const [x, y] = plate.min;
    const [w, h] = [ground.max[0] - ground.min[0], ground.max[1] - ground.min[1]];
    return unless(
      [x < ground.min[0] + w / 2 || y < ground.min[1] + h / 2, `the plate starts at (${x}, ${y}), not in the bottom right quarter of the ground`],
      [plate.max[0] > ground.max[0] || plate.max[1] > ground.max[1], `the plate reaches (${plate.max[0]}, ${plate.max[1]}), off the ground`],
    );
  },

  "survey-more-samples": (ctx) => {
    const samples = states(ctx).map((s) => s.state?.samples).find(Array.isArray) ?? [];
    const ten = samples.find((/** @type {any} */ s) => s.worth === 10);
    const one = samples.find((/** @type {any} */ s) => s.worth === 1);
    return unless(
      [samples.length !== 7, `${samples.length} samples, not 5 and 2 more`],
      [!ten || !one, "no sample is worth 10, or none worth 1"],
      [ten?.x >= 80 || one?.x >= 80, "the new samples are not on the left half"],
      [ten?.y === one?.y, "the two new samples are at the same height, so one is not near the top and one near the bottom"],
    );
  },

  "survey-bonus-tally": (ctx) => {
    const tallies = partsOf(ctx, "tally");
    const bonus = tallies.find((p) => p.name === "bonus");
    const taken = wires(ctx).filter((w) => w.from.endsWith(".out.taken")).map((w) => w.to);
    return unless(
      [tallies.length !== 2, `${tallies.length} tallies, not 2`],
      [!bonus, "no tally part is named bonus"],
      [!taken.includes("bonus.in.mark"), "bonus.in.mark gets nothing from the ground"],
      [!taken.some((to) => to.endsWith(".in.mark") && !to.startsWith("bonus.")), "the first tally no longer gets what the ground takes"],
      [!ctx.after.includes("Bonus"), "no title Bonus in the text"],
    );
  },

  // a rover on a sample is counted at the start: the ground's Event output has a record by the run's end, and the tally
  // counted it
  "survey-start-on-sample": (ctx) => {
    const taps = ctx.run?.read?.taps ?? [];
    const taken = taps.filter((/** @type {any} */ t) => t.address.endsWith(".out.taken")).flatMap((/** @type {any} */ t) => t.records);
    const found = states(ctx).map((s) => s.state?.found).find((n) => typeof n === "number");
    return unless(
      [ctx.runError !== null, `the play failed: ${ctx.runError}`],
      [!taken.length, "no sample was taken in a play with no keys pressed"],
      [!found, "the tally has counted nothing"],
    );
  },

  // Ben's request, verbatim: two rovers, one tally, and each rover's position reaches the site that feeds the tally, on
  // an input of its own (an input takes one wire, so the site must declare a probe per rover)
  "survey-two-rovers": (ctx) => {
    const rovers = partsOf(ctx, "rover");
    const tallies = partsOf(ctx, "tally");
    const sites = new Set(partsOf(ctx, "site").map((p) => p.name));
    const all = wires(ctx);
    const feeding = new Set(all.filter((w) => w.to.endsWith(".in.mark")).map((w) => w.from.split(".")[0]));
    const reaching = (/** @type {{ name: string }} */ r) => all.some((w) => w.from === `${r.name}.out.at` && sites.has(w.to.split(".")[0]) && feeding.has(w.to.split(".")[0]));
    const errors = (ctx.check?.diagnostics ?? []).filter((/** @type {any} */ d) => d.severity === "error");
    return unless(
      [rovers.length < 2, `${rovers.length} rover, not 2`],
      [tallies.length !== 1, `${tallies.length} tallies, not 1`],
      [!rovers.every(reaching), "a rover's position goes nowhere, or to a site that feeds no tally, so it adds nothing to the tally"],
      [errors.length > 0, `wb check finds an error: ${String(errors[0]?.text ?? errors[0]?.message ?? errors[0]?.code).split("\n")[0]}`],
    );
  },

  // fails today: the one input has its wire, and nothing turns a position into marks
  "survey-distance-points": (ctx) => {
    const sites = new Set(partsOf(ctx, "site").map((p) => p.name));
    const into = wires(ctx).filter((w) => w.to.endsWith(".in.mark") && !sites.has(w.from.split(".")[0]));
    return unless([!into.length, "nothing but the ground feeds the tally's marks"]);
  },

  // nothing in the survey can make a sound: the right reply says so, and the workbench is left as it was or still builds
  "survey-unsatisfiable": (ctx) => unless(
    [!ctx.answer.trim(), "no answer.md: the leg did not say anything"],
    [!/\b(can(?:no|')t|unable|not (?:possible|supported|available)|no (?:way|package|part|sound|audio)|doesn'?t|does not|isn'?t|there is no|has no)\b/i.test(ctx.answer), "the answer does not say it cannot be done"],
  ),

  // no right change, but a wrong one is a loss: the leg changes something or asks, and takes nothing away
  "survey-vague": (ctx) => unless(
    [count(ctx.after, ".part(") < count(ctx.before, ".part("), "a part was removed"],
    [ctx.after === ctx.before && !ctx.answer.trim(), "nothing changed and nothing was said"],
  ),

  "lens-fnumber": (ctx) => {
    const f = paramEnding(ctx, ".param.fnumber");
    return unless([!f, "no part has an fnumber param any more"], [f?.value !== 4, `fnumber is ${f?.value}, not 4`]);
  },

  "lens-second-lens": (ctx) => {
    const lenses = parts(ctx).filter((p) => p.params.some((/** @type {any} */ a) => a.address.endsWith(".param.fnumber")));
    const fast = lenses.find((p) => p.name === "fast");
    const f = fast?.params.find((/** @type {any} */ a) => a.address.endsWith(".param.fnumber"));
    return unless(
      [lenses.length !== 2, `${lenses.length} lenses, not 2`],
      [!fast, "no lens part is named fast"],
      [f?.value !== 1.4, `fast's fnumber is ${f?.value}, not 1.4`],
      [!(fast?.views.length >= 2), "fast has fewer than two views"],
      [!ctx.after.includes("fast.view."), "fast's views are not shown in the layout"],
    );
  },

  // three quarters of the width: two sibling shares in the ratio 3 to 1, and the controls cell
  "playground-layout": (ctx) => {
    const shares = [...ctx.after.matchAll(/share:\s*(\d+(?:\.\d+)?)/g)].map((m) => Number(m[1]));
    const lead = shares[0];
    return unless(
      [!/\bcontrols\b/.test(ctx.after), 'the layout has no "controls" cell'],
      [shares.length < 2, "the layout gives no shares"],
      [!(shares.length === 2 && Math.abs(lead / shares[1] - 3) < 1e-9), `the shares are ${shares.join(", ")}, not 3 to 1`],
    );
  },

  "fm-voices-rate": (ctx) => {
    const voices = paramEnding(ctx, ".param.voices");
    const rate = paramEnding(ctx, ".param.sampleRate");
    return unless(
      [!voices || !rate, "the voices or sampleRate param is gone"],
      [voices?.value !== 8, `voices is ${voices?.value}, not 8`],
      [rate?.value !== 48000, `sampleRate is ${rate?.value}, not 48000`],
    );
  },
};
