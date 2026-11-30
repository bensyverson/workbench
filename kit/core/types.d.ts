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

/** What of a run's status (kit/page's `page.status()`) is listed; each row is the run's or the page's diagnostic. */
export interface ListedStatus {
  diagnostics?: readonly any[];
  page?: readonly any[];
  halted?: any;
}
