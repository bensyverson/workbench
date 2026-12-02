/** One request of the suite, as requests.json holds it. */
export interface RequestSpec {
  id: string;
  /** What the request exercises: a param change, a layout change, and so on. */
  kind: string;
  /** Which workbench: a gallery.json name, or a folder that holds a workbench.js. */
  workbench: { gallery: string } | { path: string };
  /** The words the person types, as the page's box takes them. */
  request: string;
  /** The name of the predicate in checks.js; the id when absent. */
  check?: string;
  /** The request is known to fail today: the leg is expected to leave a workbench the predicate refuses. */
  expectFail?: { code: string; reason: string };
}

/** A request with its workbench file found. `file` is relative to the repo root. */
export interface Request extends RequestSpec {
  file: string;
  check: string;
}

/** What a predicate is handed: the leg's final text and what the kit says of it. Each of `check`, `show` and `run` is wb's own result as plain data. */
export interface Context {
  before: string;
  after: string;
  /** What the leg said last, from answer.md; "" when it left none. */
  answer: string;
  /** steps.jsonl's lines. */
  steps: unknown[];
  check: any;
  show: any;
  /** wb.run's result for 4 s with state and every Event output tapped, or null when it could not be played. */
  run: any;
  runError: string | null;
}

/** A predicate answers true, or a sentence on what is wrong. */
export type Predicate = (ctx: Context) => true | string;

export interface Probe {
  builds: boolean;
  /** Why not, when it does not build. */
  why: string | null;
  check: any;
  show: any;
  run: any;
  runError: string | null;
}

export interface Row {
  id: string;
  /** "missing": the leg's session folder is not there. */
  state: "scored" | "missing";
  builds: boolean | null;
  pass: boolean | null;
  why: string | null;
  evals: number;
  expectFail: boolean;
  /** The outcome is the one the suite expects: a pass, or for an expectFail a failure. */
  asExpected: boolean;
}
