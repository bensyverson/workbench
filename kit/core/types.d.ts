/** One diagnostic of any source, as a workbench lists it. `text` is the kit's printed form where it has one. */
export interface ListedDiagnostic {
  source: string;
  code: string;
  severity: "error" | "warning";
  message: string;
  fix?: string;
  file?: string;
  line?: number;
  text: string;
}

/** The named parts of the one list: `host` is appended to, each other is replaced whole. */
export type DiagnosticSlot = "host" | "tests" | "load" | "halted" | "page" | "run";

export type ReplacedSlot = Exclude<DiagnosticSlot, "host">;

/**
 * What a Core is doing. `unbuilt`: no run, and nothing built (its text has errors, or there is only packages).
 * `unrunnable`: built, and a part has no runtime. A text that does not build keeps the run it had, so it is `running`.
 */
export type CoreStatus = "empty" | "loading" | "unbuilt" | "unrunnable" | "running";

/** What a Core's subscriber is told differs. */
export type CoreChange = "status" | "diagnostics" | "text" | "frame" | "selection";

/** A file a package lists (package-files.js's FILE_ROLE): `bytes` is 0 for one the load was not given. */
export interface PackageFile {
  path: string;
  role: "dialect" | "grammar" | "runtime" | "ui" | "tool" | "module" | "library" | "other" | "example" | "refusal" | "manifest";
  bytes: number;
}

/** A package of what is loaded, by the label it was given under, with the files its manifest lists. */
export interface PackageFiles { label: string; name: string; files: PackageFile[] }

/** What reading one of those files found: its text, with why it cannot be edited when it cannot, or why there is none to show. */
export type FileRead =
  | { state: "text"; bytes: number; text: string; locked?: string }
  | { state: "binary" | "large" | "missing"; bytes: number; text?: undefined; locked?: undefined };

/** The line a tool asked to have shown: `line` counted from 1 in `file`. */
export interface Selection { readonly file: string; readonly line: number }

/** What a tool is handed, by the facts it reads (kit/define's TOOL_FACTS). */
export interface Facts { readonly diagnostics?: readonly ListedDiagnostic[] }

/** Which tool's view asked for an action, and the actions the tool declares. */
export interface ActingTool { name: string; view: string; acts: readonly string[] }

/**
 * What putting a new text's load in a run answers. `reload`: the run cannot take it as an edit, nothing of it having
 * moved, and a new run is to be started on it.
 */
export type Installed =
  | { ok: true }
  | { ok: false; reload: true; why: string };

/** What the Core asks of a run; the host's session is one. */
export interface CoreRun {
  start(): void;
  stop(): void;
  seek(seconds: number): void;
  /** `committed` is called as the run takes the text, before anything is told of it; it does not fail. */
  install(next: any, committed?: () => void): Installed;
  /** Puts the text in force again where a record is not its own (a preview never written): every part's, or `part`'s alone. */
  restore(part?: string): void;
  /** The parts stopped because their init failed. */
  unstarted(): Array<{ part: string; key: string; code: string; message: string }>;
  recordOf(part: string): Record<string, any>;
  textInForce(): boolean;
  page: { status(): ListedStatus };
}

/** What the Core hands whoever makes a run. */
export interface RunOptions {
  requestFrame: (callback: (ms: number) => void) => unknown;
  onFrame: (snapshot: { status: ListedStatus }) => void;
  /** A release to write. Answers the write's end (a promise of `{ ok }`), or nothing when it will not be written. */
  onCommit: (commit: { part: string; to: string; value: unknown }) => unknown;
  /** The run's timeline is about to be moved (a scrub or a seek): no write asked for before it may land after. */
  onScrub: () => void;
  onStage: (refusals: Array<{ code: string; severity: "error" | "warning"; message: string; fix?: string }>) => void;
  onProblem: (message: string) => void;
  /** The run's timeline moved to another text without an `install`: the load that was installed for it, or the run's first. */
  onText: (load: any) => void;
  run?: { inputs: any[]; seed: number };
}

/** What of a run's status (kit/page's `page.status()`) is listed; each row is the run's or the page's diagnostic. */
export interface ListedStatus {
  diagnostics?: readonly any[];
  page?: readonly any[];
  halted?: any;
}
