// The package module's types.

export interface PackageDiagnostic {
  code: string;
  severity: "error";
  message: string;
  fix: string;
  /** The package file the problem is in, when it is in one. */
  file?: string;
  /** 1-based, for a problem in a .js file. */
  line?: number;
  /** The manifest test a K020 or K021 is about. */
  test?: string;
}

export interface ForeignModule { module: string; targets: string[]; why: string }

/** A module that must be refused, and the diagnostic code it must be refused with. */
export interface Refusal { module: string; code: string }

/** One expectation of a test: exactly one of the kinds `state`, `output`, `events` or `diagnostic` (README.md, "Tests"). */
export type TestExpect =
  | { at: number | string; state: Record<string, unknown>; within?: number }
  | { at: number | string; output: string; value: unknown; within?: number }
  | { events: string; from?: number | string; to?: number | string; records: Record<string, unknown>[]; within?: number }
  | { events: string; from?: number | string; to?: number | string; count: number }
  | { diagnostic: string; at?: number | string };

/** A manifest `tests` entry: one example alone, timed records on its Event inputs, and what to expect. */
export interface ManifestTest {
  name: string;
  example: string;
  inputs: Array<{ T: number | string; in: string; value: Record<string, unknown> }>;
  expect: TestExpect[];
  until?: number | string;
  seed?: number;
}

/** What a package was when it arrived from elsewhere (README.md, "Origin"). */
export interface OriginEntry {
  /** Where it was taken from: one line, for a reader. */
  source: string;
  name: string;
  version: string;
  /** The manifest's `license` as it arrived; null when it declared none. */
  license: string | null;
  /** The manifest's `files` as it arrived. */
  files: Record<string, string>;
}

/** How a package differs from its last origin entry. */
export interface OriginChanges {
  modified: boolean;
  /** The manifest fields that differ. */
  fields: ("name" | "version" | "license")[];
  /** Paths whose hash differs, that are new, and that are gone, each sorted. */
  changed: string[];
  added: string[];
  removed: string[];
}

/** What recordArrival returns; `files` is null when the package is refused, and `diagnostics` says why. */
export interface Arrival {
  files: Record<string, string | Uint8Array> | null;
  /** The manifest as it arrives, its new entry included; null when it could not be read. */
  manifest: Manifest | null;
  /** The entry appended; null when the package already matches its last one, or is refused. */
  appended: OriginEntry | null;
  diagnostics: PackageDiagnostic[];
  /** Why this kit cannot load the package (K003, K007), though it arrives. */
  warnings: PackageDiagnostic[];
}

/** A term of a license that bears on how what carries it may be used. */
export type LicenseTerm = "noncommercial" | "no-derivatives" | "share-alike";

export interface FlaggedLicense { id: string; terms: LicenseTerm[] }

export interface NoticeWarning {
  kind: "all-rights-reserved" | "no-license-text" | "stale-hashes";
  message: string;
}

/** One package in the notices report. */
export interface PackageNotice {
  /** The name the host knows it by: its folder's. */
  label: string;
  name: string;
  version: string;
  license: string | null;
  /** Oldest first; empty when none is recorded. */
  origin: OriginEntry[];
  /** Against the files as they are now; null when there is no origin. */
  changes: OriginChanges | null;
  /** Of the license and of every origin entry's. */
  terms: FlaggedLicense[];
  licenseText: string | null;
  warnings: NoticeWarning[];
}

export interface Notices {
  packages: PackageNotice[];
  /** The packages that could not be read, each under its label. */
  diagnostics: (PackageDiagnostic & { label: string })[];
}

export interface Manifest {
  name: string;
  version: string;
  kit: string;
  description?: string;
  /** An SPDX license expression, whose text is the listed file LICENSE; absent means all rights reserved. */
  license?: string;
  /** A Dialect package names dialect and grammar (ui and runtime if it has them); a tool's package names tool alone, and `dialect` and `grammar` are then absent. */
  entry: { dialect: string; grammar: string; ui?: string; runtime?: string; tool?: string };
  lib?: string[];
  foreign?: ForeignModule[];
  /** every trusted module the UI names: its custom elements' and its actions' (KIT_VERSION 0.5; once `elements`) */
  modules?: string[];
  examples?: string[];
  refusals?: Refusal[];
  tests?: ManifestTest[];
  /** Written by the kit's tools on arrival, oldest first; absent for a package created here. */
  origin?: OriginEntry[];
  /** Every file but the manifest: path to `sha256-<base64>`. */
  files: Record<string, string>;
}

/** One static import or re-export of a module: `start`..`end` is the specifier's text, without its quotes. */
export interface ModuleImport {
  specifier: string;
  /** `kit/define`, or the package path a relative specifier names; null when the import is refused. */
  resolved: string | null;
  line: number;
  start: number;
  end: number;
}

/** What loadPackage returns; the loaded parts are null when diagnostics is not empty. */
export interface LoadedPackage {
  name: string | null;
  version: string | null;
  /** The manifest's `license`; null when it declares none. Like name and version, given even if the load then fails. */
  license: string | null;
  /** The content key: the hash over the manifest's `files` and the manifest text (see contentKey). */
  content: string | null;
  dialect: unknown;
  grammar: unknown;
  ui: unknown;
  runtime: unknown;
  /** What `entry.tool` exports (kit/define's Tool); null for a Dialect's package. A tool's package has no dialect, grammar, ui or runtime. */
  tool: import("../define/define.js").Tool | null;
  /** The manifest's example paths, for the host to import. */
  examples: string[];
  /** The manifest's refusals, for checkExamples. */
  refusals: Refusal[];
  /** The manifest's tests, for checkTests and kit/page's runTests; empty when it has none. */
  tests: ManifestTest[];
  foreign: ForeignModule[];
  /** Every data file the Dialect reads (kit/define's dataFiles), by path; empty when the package did not load. */
  data: Record<string, DataFile>;
  diagnostics: PackageDiagnostic[];
}

/** The files a host holds: each path's text, or its bytes. */
export type PackageFiles = Record<string, string | Uint8Array>;

/** One loaded data file: its `text`, and for json `value`, the parsed JSON. */
export interface DataFile {
  path: string;
  kind: "text" | "json" | "csv";
  /** Where the Dialect names it: `files.<name>`. */
  from: string;
  text?: string;
  value?: unknown;
}
