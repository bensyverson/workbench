import type { Browser } from "../drag-capture/cdp.mjs";

export type { Browser };

/** Types `text` into the element matching `field`, replacing what it holds (page.js's `type`). */
export type Type = (b: Browser, field: string, text: string) => Promise<void>;

/** How compare.js drives one leg's program and reads what it shows (legs/<leg>/config.js). */
export interface LegConfig {
  /** The Program file, from the leg's folder. */
  program: string;
  /** The bundled page, from the leg's folder. */
  page: string;
  /** True when `wb run` prints the Program's text rather than the view's markup. */
  fromText?: boolean;
  /** The `wb run` script lines of one case. */
  script(file: string, query: string): string[];
  /** Types one case's query into the page. */
  type(b: Browser, type: Type, query: string): Promise<unknown>;
  /** The expression that reads the view's markup from the page. */
  read: string;
  /** The canonical dump of a view's markup. */
  canonical(html: string): string;
}
