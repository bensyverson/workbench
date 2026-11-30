// B020: the Programs a file's code opens that nothing hands to the Program it returns (params.js's run).

/** @import * as T from "./define.js" */
/** @import { Opened } from "./params.js" */

/**
 * Every Program reached from these, through what each was given where program() goes. A Program refused there counts:
 * the code did hand it over, and the refusal is on the Program that was given it. A Program given itself does not.
 * @param {any[]} from  Programs (grammar.js)
 * @returns {Set<any>}
 */
function reach(from) {
  const seen = new Set(from);
  for (const p of seen) for (const q of p.offered) seen.add(q);
  return seen;
}

/**
 * What the returned Program reaches, and the diagnostics of the openings it does not (none when it reaches all): a
 * B020 for each stray no other stray was given, and for each of a ring of strays that were given each other. What the
 * builder refused at the calls comes first, since a refusal may be why a Program went nowhere.
 * @param {Opened[]} opened @param {any} returned  the Program the code returns
 * @returns {{ reached: Set<any>, strays: T.BuildDiagnostic[] }}
 */
export function handedOver(opened, returned) {
  const reached = reach([returned]);
  const left = opened.filter((o) => !reached.has(o.program));
  const takers = [...new Set(opened.flatMap((o) => o.program.takes()))].join(", ");
  /** @type {T.BuildDiagnostic[]} */
  const strays = [];
  for (const o of left) {
    const others = (/** @type {any} */ p) => [...p.offered].filter((q) => q !== p);
    const given = left.some((x) => x !== o && x.program.offered.has(o.program));
    const ring = given && reach(others(o.program)).has(o.program);
    if (given && !ring) continue;
    const how = ring ? "never hands it to the Program it returns: it is given only to Programs it was given itself, so they hold each other in a ring" : "never hands it over";
    // it holds what was returned: the mistake is the return, and handing it over would close a ring
    const back = reach(others(o.program)).has(returned) && !ring ? opened.find((x) => x.program === returned) : undefined;
    const message = back
      ? `the Program's code returns ${back.label}, which ${o.label} holds, itself or through one it holds: a file's Program is the one its code returns, and nothing holds ${o.label}`
      : `the Program's code opens ${o.label} and ${how}: a file's Program is the one its code returns, and every other Program it opens is handed to a Program of the file`;
    const tip = back ? `return the chain of ${o.label}, which holds the other, or delete it` : `hand it to a slot that takes a Program (${takers}), or delete it`;
    strays.push({ code: "B020", severity: "error", message, tip, loc: o.site.loc, range: [0, 0], file: o.site.file });
  }
  if (!strays.length) return { reached, strays };
  return { reached, strays: [...opened.flatMap((o) => o.program.diagnostics.filter((/** @type {T.BuildDiagnostic} */ d) => d.severity === "error")), ...strays] };
}
