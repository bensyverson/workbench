// Shared types of the host-conformance driver (README.md). Every capability's folder imports these, never a twin.

/** The two browsers: `sleepy` is WebKit, `chromium` is any Chromium-family binary (Brave here). */
export type EngineName = "sleepy" | "chromium";

/** A page to load: its HTML text (written to a temp file and loaded as `file://`) or a URL that already exists. */
export type PageSource = { html: string } | { url: string };

/** One console line of the page, errors and warnings only. */
export interface ConsoleLine {
  level: "error" | "warning";
  text: string;
}

/** What a page run gives back. */
export interface PageRun {
  engine: EngineName;
  /** The text of the selector once the page marked it done. */
  text: string;
  /** True when the page's script threw before finishing: `text` is then the error, not an answer. */
  failed: boolean;
  /** The page's console errors and warnings, in order. */
  console: ConsoleLine[];
}

/** Options of one run. The engine-specific ones are ignored by the other engine. */
export interface RunOptions {
  /** The element the page writes into; a single compound selector. Default `#result`. */
  selector?: string;
  /** The page's own budget: from its navigation to marking the selector done. The launch is bounded by the same ceiling, separately, so the launch cannot eat the page's window. Default 30000. */
  timeoutMs?: number;
  /** The browser binary: sleepy's path, or a Chromium-family binary (default: `WB_CHROME`, else Brave, else Chrome). */
  binary?: string;
  /** Chromium only: replaces the launch flags besides the debugging port and profile folder. Default `["--headless", "--disable-gpu"]`. */
  flags?: string[];
  /** Window size `<w>x<h>`. Default 1280x800. */
  size?: string;
}

/** Whether an engine can run here: when not, `why` says what is missing, as a skip message. */
export type Probe = { ok: true; label: string } | { ok: false; why: string };

/** An engine as a test sees it: its name, its probe, and `run` with the options of the test file baked in. */
export interface Engine {
  name: EngineName;
  label: string;
  run(page: PageSource, options?: RunOptions): Promise<PageRun>;
}
