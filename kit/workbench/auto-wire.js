// Auto-wired page Controls (project/2026-12-03-auto-wiring-draft.md): a Control input no written wire feeds, and no
// .hide names, is played from the page by its part's own Control. Here: what the calls say of each input and each page
// Control, the automatic list, and what is judged of the two together, .hide (S102), two Controls on one key (S121,
// S129) and a wire that only repeats the automatic one (S130).

import { isStray } from "../define/held.js";
import { keyCodesOf } from "../define/ui/controls.js";
import { coverage, inputName, portName } from "./members.js";
import { PAGE, isScoped, scopedName } from "./page.js";
import { handleForm, controlForm, formText, partSide } from "./parts.js";
import { atCall, atPart } from "./report.js";

/** @import { Part } from "./parts.js" */
/** @import { Report } from "./report.js" */
/** @import { Wire } from "./wire-check.js" */
/** @import { PageControl } from "./page.js" */

/** @typedef {PageControl & { parts: Array<{ part: string, input: string }> }} Listed */

/**
 * A wire into an input the part lacks is B003 already, so that Control gets no automatic wire, which would answer the
 * wire just tried with diagnostics of its own: from a page Control, of that Control's input; from a part's output, of
 * any, since which input was meant is not known.
 * @param {Part} part @param {string | null} control  the page Control the wire is from @param {Set<string>} attempted
 */
function mistaken(part, control, attempted) {
  for (const [n, c] of Object.entries(/** @type {Record<string, any>} */ (part.ui?.controls ?? {}))) {
    if (control === null || control === n || control === scopedName(part.name, n)) attempted.add(`${part.name}.${c.input}`);
  }
}

/**
 * The inputs the members a `.wireEach` covers feed, added to `attempted`.
 * @param {Record<string, any>} record @param {Map<string, Part>} parts @param {Set<string>} attempted
 */
function coveredInputs(record, parts, attempted) {
  const families = [...parts.values()].flatMap((p) => Object.entries(p.families.out).filter(([, f]) => f.family === "to").map(([port, f]) => ({ part: p.name, port, members: Object.entries(f.members).map(([member, m]) => ({ member, to: /** @type {import("./members.js").To} */ (m.to) })) })));
  const members = (/** @type {unknown[]} */ handles) => new Set(handles.flatMap((v) => { const h = handleForm(v); return h?.member === undefined ? [] : [`${h.part}.${portName(h.name, h.member)}`]; }));
  const wired = members(/** @type {unknown[][]} */ (record.wire ?? []).map((a) => a[0]));
  const left = members(/** @type {unknown[]} */ (record.leave ?? []));
  const each = /** @type {unknown[][]} */ (record.wireEach ?? []).flatMap((a) => { const h = handleForm(a[0]); return h?.family ? [{ part: h.part, port: h.name }] : []; });
  for (const x of coverage(families, wired, left, each).expand) attempted.add(`${x.to.part}.${inputName(x.to)}`);
}

/**
 * What the workbench's calls say before any is judged, so the order of the calls decides nothing.
 * `attempted`: each input some call wires, `<part>.<input>`, however the wire fares. `named`: the page names the wires
 * take as producers. `written`: by `<control name> <part>`, the inputs of the part that wires from the page feed.
 * @param {Record<string, any>} record @param {Map<string, Part>} parts
 */
export function readCalls(record, parts) {
  /** @type {Set<string>} */
  const attempted = new Set();
  /** @type {Set<string>} */
  const named = new Set();
  /** @type {Map<string, string[]>} */
  const written = new Map();
  for (const args of /** @type {unknown[][]} */ (record.wire ?? [])) {
    const control = controlForm(args[0]);
    if (control !== null) named.add(control);
    const target = handleForm(args[1]);
    const into = target?.side === "in" && !target.family ? parts.get(target.part) : undefined;
    if (!into || !target) continue;
    const input = target.member !== undefined ? portName(target.name, target.member) : target.name;
    attempted.add(`${into.name}.${input}`);
    if (!Object.hasOwn(into.ports.in, input)) mistaken(into, control, attempted);
    else if (control !== null && !isStray(args[1])) written.set(`${control} ${into.name}`, [...(written.get(`${control} ${into.name}`) ?? []), input]);
  }
  coveredInputs(record, parts, attempted);
  return { attempted, named, written };
}

/**
 * Judges each `.hide` (S102) and gives the inputs hidden, `<part>.<input>`.
 * @param {Record<string, any>} record @param {Map<string, Part>} parts @param {Report} report
 */
export function hiding(record, parts, report) {
  /** @type {Set<string>} */
  const hidden = new Set();
  const fromPage = /** @type {unknown[][]} */ (record.wire ?? []).flatMap((args) => {
    const h = controlForm(args[0]) !== null ? handleForm(args[1]) : null;
    return h?.side === "in" ? [formText(h)] : [];
  });
  /** @type {unknown[]} */ (record.hide ?? []).forEach((v, index) => {
    const h = handleForm(v);
    const p = h && parts.get(h.part);
    if (!h || !p || h.family || isStray(v)) return;
    const input = h.member !== undefined ? portName(h.name, h.member) : h.name;
    if (!Object.hasOwn(p.ports.in, input)) return;
    const at = atCall("hide", index), text = formText(h), sides = { to: { ...partSide(p), port: `in.${input}` } };
    const playable = Object.values(/** @type {Record<string, any>} */ (p.ui?.controls ?? {})).filter((c) => !c.local);
    if (!playable.some((c) => c.input === input)) {
      const has = playable.map((c) => `${p.name}.in.${c.input}`);
      report.error(at, "S102", `.hide(${text}): ${text} has no Control to hide: no Control in the UI of ${p.name}'s package plays that input`, has.length ? `remove the line, or hide an input that has a Control: ${has.join(", ")}` : "remove the line", sides);
      return;
    }
    const key = `${p.name}.${input}`;
    if (hidden.has(key)) return report.error(at, "S102", `.hide(${text}) is called twice for one input`, "remove one of the two", sides);
    hidden.add(key);
    if (fromPage.includes(text)) report.error(at, "S102", `.hide(${text}): ${text} is hidden, which gives it no Control, and a wire from the page feeds it`, "remove the .hide to keep the wire, or remove the wire to hide the input", sides);
  });
  return hidden;
}

/**
 * The Controls the page plays on its own: each one with an Event input that no call wires or hides, as its part's own.
 * @param {Map<string, Part>} parts @param {Set<string>} attempted @param {Set<string>} hidden
 * @returns {Array<{ part: string, control: string, name: string }>}  in the order of the parts and their declarations; `name` is the page's
 */
export function automatic(parts, attempted, hidden) {
  return [...parts.values()].flatMap((p) => Object.entries(/** @type {Record<string, any>} */ (p.ui?.controls ?? {})).flatMap(([n, c]) => {
    const key = `${p.name}.${c.input}`;
    if (c.local || !Object.hasOwn(p.ports.in, c.input) || attempted.has(key) || hidden.has(key)) return [];
    return [{ part: p.name, control: n, name: scopedName(p.name, n) }];
  }));
}

/**
 * S119's way to give a part its own Control, for the inputs of it that the page's shared `name` is wired into: its
 * own input needs no wire, and any other takes the own one by its page name.
 * @param {string} name @param {string} part @param {string[]} inputs
 */
export function ownInstead(name, part, inputs) {
  const own = scopedName(part, name);
  const steps = inputs.map((i) => (i === name ? `delete the wire from ${PAGE}.out.${name} into ${part}.in.${i}` : `in place of the wire from ${PAGE}.out.${name} into ${part}.in.${i}, write .wire(${PAGE}.out[${JSON.stringify(own)}], ${part}.in.${i}) with the options that wire had`));
  return `${steps.join("; ")} (the Control is then ${own})`;
}

/**
 * Whether a clash of these two Controls is between parts. Two Controls of one part alone on one key are what its
 * package declared, in its order, and nothing a workbench file can be asked about.
 * @param {Listed} a @param {Listed} b
 */
const betweenParts = (a, b) => new Set([...a.parts, ...b.parts].map((p) => p.part)).size > 1;

/**
 * Whether the clash is the file's to answer: between parts, or between a part's own Control and its share of the same
 * name, which the file's wire made two. Two differently named Controls of one part alone are its package's choice.
 * @param {string} an @param {Listed} a @param {string} bn @param {Listed} b
 */
const asksTheFile = (an, a, bn, b) => betweenParts(a, b) || declaredName(an, a) === declaredName(bn, b);

/** @param {string} name @param {Listed} c */
const declaredName = (name, c) => c.control ?? name;

/** A value with its object keys sorted, for a comparison. @param {unknown} v @returns {string} */
const canonical = (v) => JSON.stringify(v, (_k, x) => (x !== null && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x));

/**
 * S129's fixes for two Controls: share them (when one name and equal declarations make that possible), hide an
 * automatic one, or write each automatic one's own wire.
 * @param {Array<[string, Listed]>} pair @param {Set<string>} auto @param {Record<string, Listed>} controls  the page's
 */
function keyFixes(pair, auto, controls) {
  const [[an, a], [bn, b]] = pair;
  const loose = pair.filter(([n]) => auto.has(n));
  const into = (/** @type {Listed} */ c) => `${c.parts[0].part}.in.${c.parts[0].input}`;
  const both = pair.flatMap(([, c]) => c.parts);
  const sharing = [...new Map(both.map((p) => [`${p.part}.${p.input}`, p])).values()];
  /** @type {string[]} */
  const fixes = [];
  const name = declaredName(an, a);
  if (name === declaredName(bn, b) && canonical(a.decl) === canonical(b.decl) && !isScoped(a.decl)) {
    fixes.push(`share them, with these in place of any .hide or wire already on those inputs: ${sharing.map((p) => `.wire(page.out.${name}, ${p.part}.in.${p.input})`).join("")}`);
  }
  fixes.push(`hide one: ${loose.map(([, c]) => `.hide(${into(c)})`).join(" or ")}`);
  // naming a part's own by its page name would turn that part's share of the name into it, so no such fix is offered then
  const captures = loose.some(([, c]) => c.control !== undefined && controls[c.control]?.parts.some((p) => p.part === c.parts[0].part));
  if (!captures) {
    fixes.push(`or write ${loose.length === 1 ? "its" : "each one's"} own wire, ${loose.map(([n, c]) => `.wire(page.out[${JSON.stringify(n)}], ${into(c)})`).join("")}, which accepts that the part handed to .part first takes the key (S121)`);
  }
  return fixes.join("; ");
}

/**
 * Two Controls on one key: S129, an error, when the clash is the file's to answer and either is automatic, since the kit
 * picks for nobody who has said nothing; else S121, a warning, and the first declared takes it.
 * @param {Record<string, Listed>} controls @param {Array<{ code: string, controls: string[] }>} sharedKeys
 * @param {Set<string>} auto  the page names played automatically @param {Report} report
 */
export function keyClaims(controls, sharedKeys, auto, report) {
  /** @type {Map<string, { names: string[], codes: string[] }>} */
  const asked = new Map();
  for (const k of sharedKeys) {
    const [an, bn] = k.controls, a = controls[an], b = controls[bn];
    if (asksTheFile(an, a, bn, b) && k.controls.some((n) => auto.has(n))) {
      const pair = asked.get(`${an} ${bn}`) ?? { names: k.controls, codes: [] };
      pair.codes.push(k.code);
      asked.set(`${an} ${bn}`, pair);
      continue;
    }
    report.warn(undefined, "S121", `the key ${k.code} is bound by two Controls, '${an}' and '${bn}': one keyboard has one meaning per key, so '${an}', declared first, takes it`, betweenParts(a, b) ? "the Control of the part handed to .part first is declared first: reorder the .part calls to give the other the key, or override the key map in the host" : `give '${bn}' another code, or override the key map in the host`);
  }
  for (const { names, codes } of asked.values()) {
    const pair = /** @type {Array<[string, Listed]>} */ (names.map((n) => [n, controls[n]]));
    const how = names.every((n) => auto.has(n)) ? "both played from the page automatically" : `'${names.find((n) => auto.has(n))}' played from the page automatically`;
    report.error(atPart(pair[1][1].parts[0].part), "S129", `the key${codes.length > 1 ? "s" : ""} ${codes.join(", ")} ${codes.length > 1 ? "are" : "is"} claimed by two Controls, '${names[0]}' and '${names[1]}' (${how}): one keyboard has one meaning per key, and the file does not say which`, keyFixes(pair, auto, controls));
  }
}

/**
 * Whether `w` is the one wire that writes its part's own Control's page name, while another wire takes the bare name
 * into another input of the part and means that Control only because it is named: without `w`, it means the shared one.
 * @param {Wire} w @param {string} own @param {string} input @param {{ each?: unknown, to?: unknown, kind?: unknown }} control
 * @param {Wire[]} fromPage
 */
function namesForAnother(w, own, input, control, fromPage) {
  const written = fromPage.filter((x) => !x.auto);
  if (w.from.spelled !== own || isScoped(control) || written.some((x) => x !== w && x.from.spelled === own)) return false;
  return written.some((x) => x.from.spelled === input && x.from.name === own && x.to.part === w.to.part && x.to.name !== input);
}

/**
 * S130 for each written wire that says only what the automatic one would: a part's own Control, or a shared name that
 * reaches this input and nothing else, into that Control's input, with no option. One a key clash asked for is not,
 * since without it the Control would be automatic, and S129; nor one that changes what another wire means.
 * @param {Wire[]} wires @param {Record<string, Listed>} controls @param {Report} report
 */
export function redundantWires(wires, controls, report) {
  const fromPage = wires.filter((w) => w.from.part.name === PAGE);
  for (const w of fromPage) {
    const part = w.to.part, input = w.to.name;
    if (!w.ok || w.auto || w.into !== "in" || w.delay || w.overflow || Object.keys(w.rename).length || Object.keys(w.set).length) continue;
    const declared = /** @type {Record<string, any>} */ (part.ui?.controls ?? {});
    if (!Object.hasOwn(declared, input) || declared[input].local) continue;
    const own = scopedName(part.name, input);
    const resolved = w.from.name;
    const alone = resolved === input && fromPage.filter((x) => x.from.name === resolved).length === 1;
    if (resolved !== own && !alone) continue;
    const mine = new Set(keyCodesOf(controls[resolved].decl).map((k) => k.code));
    const clash = Object.entries(controls).some(([n, c]) => n !== resolved && asksTheFile(resolved, controls[resolved], n, c) && keyCodesOf(c.decl).some((k) => mine.has(k.code)));
    if (clash || namesForAnother(w, own, input, declared[input], fromPage)) continue;
    report.warn(w.at, "S130", `.wire(${w.from.text}, ${w.to.text}) says only what happens without it: an input that has a Control and that no wire feeds is played from the page by its part's own, ${PAGE}.out.${own}`, `delete it${resolved === own ? "" : `; the Control is then named ${PAGE}.out.${own}, not ${PAGE}.out.${resolved}, so change what sends to it by name`}`);
  }
}
