// The diagnostics a workbench lists: one shape, made of named slots in a fixed order, read as one list, with a notice
// when that list differs. No DOM, so a page, a tool and a test read the same one.

/** @import { ListedDiagnostic, DiagnosticSlot, ReplacedSlot, ListedStatus } from "./types.js" */

/** The slots, in the order they are listed. @type {readonly DiagnosticSlot[]} */
export const SLOTS = Object.freeze(["host", "tests", "load", "halted", "page", "run"]);

/**
 * @param {string} source  what the list says it came from
 * @param {any} d  any diagnostic of the kit's: `code` and `message`, and what it has of `severity`, `fix`, `file`, `line` or `loc`, and `text`
 * @returns {ListedDiagnostic}
 */
export function listedDiagnostic(source, d) {
  const line = d.loc?.start?.line ?? d.line;
  const text = typeof d.text === "string" ? d.text : `${d.code} ${d.message}${d.fix ? `\n  fix: ${d.fix}` : ""}`;
  return { source, code: String(d.code), severity: d.severity === "warning" ? "warning" : "error", message: String(d.message), ...(d.fix ? { fix: String(d.fix) } : {}), ...(d.file ? { file: String(d.file) } : {}), ...(typeof line === "number" ? { line } : {}), text };
}

/**
 * What a run's status says, as the three slots a look at a run replaces; no status (nothing runs) empties them.
 * @param {ListedStatus | undefined} status
 * @returns {{ halted: ListedDiagnostic[], page: ListedDiagnostic[], run: ListedDiagnostic[] }}
 */
export function runDiagnostics(status) {
  const stopped = status?.halted;
  return {
    halted: stopped ? [listedDiagnostic("page", { ...stopped, text: `${stopped.code} ${stopped.message} (the frame loop stopped: press Resume)` })] : [],
    page: (status?.page ?? []).map((d) => listedDiagnostic("page", { ...d, text: `${d.code} ${d.message}` })),
    run: (status?.diagnostics ?? []).map((d) => listedDiagnostic("run", { ...d, text: `${d.code} ${d.part ? `${d.part} ` : ""}at T=${d.T}: ${d.message}` })),
  };
}

/**
 * The `tests` slot: what the package tests' last run said.
 * @param {ReadonlyArray<{ diagnostics: readonly any[] }>} packages
 * @returns {ListedDiagnostic[]}
 */
export const testDiagnostics = (packages) => packages.flatMap((p) => p.diagnostics).map((d) => listedDiagnostic("tests", d));

/**
 * One list of diagnostics. Writing a slot tells nobody: `notify`, called once a writer has written all it has, tells
 * each subscriber the list if its printed texts differ from the ones last told (the first time, always).
 */
export function createDiagnostics() {
  /** @type {Record<DiagnosticSlot, ListedDiagnostic[]>} */
  const slots = { host: [], tests: [], load: [], halted: [], page: [], run: [] };
  /** @type {Set<(list: ListedDiagnostic[]) => void>} */
  const listeners = new Set();
  /** @type {string | null} */
  let told = null;
  const list = () => SLOTS.flatMap((slot) => slots[slot]);
  return {
    list,
    /** Appends to the `host` slot: problems the host or a tool reported, refusals included. It is never emptied. @param {readonly ListedDiagnostic[]} reported */
    report(reported) { slots.host.push(...reported); },
    /** @param {ReplacedSlot} slot @param {readonly ListedDiagnostic[]} now */
    replace(slot, now) { slots[slot] = [...now]; },
    /** @param {(list: ListedDiagnostic[]) => void} listener @returns {() => void} unsubscribes */
    subscribe(listener) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    notify() {
      const now = list();
      const key = JSON.stringify(now.map((d) => d.text));
      if (key === told) return;
      told = key;
      for (const listener of listeners) listener(now);
    },
  };
}
