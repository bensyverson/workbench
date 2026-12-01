// What the checker does to a leg's running workbench, as a person would through the page: look at each view's markup,
// type into the text Control, drag a Grip, ask for the export. Each call goes through the host's own session (kit/page/host)
// and the Core, so the kit decides what is allowed; nothing here knows a leg's names.

import { runAction } from "../../../kit/page/index.js";
import { renderViews } from "../../../kit/page/host/view-check.js";
import { actionsOf, openLeg, rendersOf, settle } from "./env.js";

/** @typedef {Awaited<ReturnType<typeof openLeg>>} Opened */
/** @typedef {{ opened: Opened, renders: Record<string, (snapshot: any) => unknown>, views: Array<{ part: string, view: string, key: string }> }} Leg */

/**
 * Opens a leg's workbench file and plays a few frames.
 * @param {string} file @param {string} [text]
 * @returns {Promise<Leg>}
 */
export async function open(file, text) {
  const opened = await openLeg(file, text);
  opened.clock.frames(4);
  const loaded = opened.core.loaded;
  const renders = loaded ? await rendersOf(loaded) : {};
  const views = loaded ? renderViews(loaded).map((v) => ({ part: v.part, view: v.view, key: v.key })) : [];
  return { opened, renders, views };
}

/** The host's session of a workbench that runs; a caller checks `core.status` first. @param {Leg} leg */
export function sessionOf(leg) {
  const run = leg.opened.core.run;
  if (!run) throw new Error("the workbench has no run");
  return run;
}

/** Plays `n` frames and lets the Core's writes finish. @param {Leg} leg @param {number} [n] */
export async function advance(leg, n = 3) {
  leg.opened.clock.frames(n);
  await settle();
  leg.opened.clock.frames(1);
}

/**
 * Each render view's markup now, keyed `<part>.view.<view>`. A throwing view is "".
 * @param {Leg} leg @returns {Record<string, string>}
 */
export function markupOf(leg) {
  const session = sessionOf(leg);
  /** @type {Record<string, string>} */
  const out = {};
  for (const v of leg.views) {
    const snap = session?.viewSnapshot(v.part, v.view);
    const render = leg.renders[v.key];
    try { out[v.key] = snap && render ? String(render(snap)) : ""; } catch { out[v.key] = ""; }
  }
  return out;
}

/** The `d` of every path element with a non-empty `d`. @param {string} markup @returns {string[]} */
export const pathsOf = (markup) => [...markup.matchAll(/<path\b[^>]*?\sd="([^"]+)"/g)].map((m) => m[1]);

/** Every view's path data, as one comparable string. @param {Record<string, string>} marks */
export const outlineKey = (marks) => JSON.stringify(Object.entries(marks).map(([k, m]) => [k, pathsOf(m)]));

/** How many paths each view draws. @param {Record<string, string>} marks @returns {Record<string, number>} */
export const pathCounts = (marks) => Object.fromEntries(Object.entries(marks).map(([k, m]) => [k, pathsOf(m).length]));

/**
 * The text Controls the page offers (kind text), with whether each writes back (`to`).
 * @param {Leg} leg @returns {Array<{ name: string, to: string | null, max: number }>}
 */
export function textControls(leg) {
  const forms = sessionOf(leg).forms();
  return forms.filter((/** @type {any} */ f) => f.kind === "text").map((/** @type {any} */ f) => ({ name: f.name, to: f.to ?? null, max: f.max ?? 256 }));
}

/**
 * Types a word into a text Control as the page's form does: one record, committed. Resolves the kit's refusals ([] when taken).
 * @param {Leg} leg @param {string} control @param {string} word
 */
export async function type(leg, control, word) {
  const session = sessionOf(leg);
  /** @type {any[]} */
  let refused = [];
  try { refused = session.control(control, { value: word }) ?? []; } catch (e) { refused = [{ code: "THROW", message: e instanceof Error ? e.message : String(e) }]; }
  await advance(leg, 4);
  return refused;
}

/**
 * Each Grip handed to a view, as the page lists them with their targets; a disabled one carries the page's reason.
 * @param {Leg} leg
 * @returns {Array<{ part: string, view: string, grip: string, index: number, at: number[], to: string, disabled: string | null, frame: { min: number[], max: number[] } | null }>}
 */
export function gripsOf(leg) {
  const session = sessionOf(leg);
  const found = [];
  for (const v of leg.views) {
    const snap = session?.viewSnapshot(v.part, v.view);
    if (!snap) continue;
    for (const g of snap.grips) {
      const decl = session.page.grips().find((/** @type {any} */ p) => p.part === v.part && p.grip === g.id && p.index === g.index);
      found.push({ part: v.part, view: v.view, grip: g.id, index: g.index, at: g.at, to: String(decl?.to ?? ""), disabled: g.disabled ? String(decl?.disabled ?? "disabled") : null, frame: snap.frame?.extent ?? null });
    }
  }
  return found;
}

/**
 * Drags one Grip as a view's wb-grip events would: a preview at its own point (where the drag starts), a preview at the
 * offset, a commit there. Resolves the kit's refusals of the events.
 * @param {Leg} leg @param {ReturnType<typeof gripsOf>[number]} g @param {number[]} delta
 */
export async function drag(leg, g, delta) {
  const session = sessionOf(leg);
  const at = (/** @type {number[]} */ d) => [g.at[0] + d[0], g.at[1] + d[1]];
  const event = (/** @type {string} */ phase, /** @type {number[] | null} */ d) => session.viewEvent(g.part, "wb-grip", { grip: g.grip, index: g.index, ...(d ? { at: at(d) } : {}), phase }, g.view);
  const refused = [...event("preview", [0, 0]) ?? []];
  leg.opened.clock.frames(1);
  refused.push(...event("preview", delta) ?? []);
  leg.opened.clock.frames(1);
  refused.push(...event("commit", delta) ?? []);
  await advance(leg, 3);
  return refused;
}

/** The workbench file's text in force. @param {Leg} leg */
export const textOf = (leg) => leg.opened.core.text ?? "";

/**
 * Runs the first declared action that gives a file, as the host would (kit/page's runAction), on the run as it stands.
 * @param {Leg} leg
 * @returns {Promise<{ declared: boolean, error?: string, file?: { name: string, type: string, bytes: Uint8Array } }>}
 */
export async function exportFile(leg) {
  const session = sessionOf(leg);
  const loaded = /** @type {any} */ (leg.opened.core.loaded);
  const actions = (await actionsOf(loaded)).filter((a) => a.decl.gives === "file");
  if (!actions.length) return { declared: false };
  const a = actions[0];
  if (!a.fn) return { declared: true, error: a.error ?? "the action's module gives no function" };
  const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === loaded.composed.parts.find((/** @type {any} */ q) => q.name === a.part)?.dialect);
  const r = await runAction(a.fn, {
    record: session.recordOf(a.part), state: session.page.run.state(a.part), params: session.page.run.params(a.part),
    files: pkg?.loaded?.data ?? {}, gives: "file",
  });
  if (!r.ok) return { declared: true, error: "message" in r ? `${r.code} ${r.message}` : "cancelled" };
  return { declared: true, file: r.file };
}
