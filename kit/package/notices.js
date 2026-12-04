// The notices report of the packages a workbench is made of: what each declares, where it came from, whether it was
// modified since, and the license texts. It lists; it computes no license for the workbench. No Node built-ins.

import { diag } from "./codes.js";
import { textOf } from "./content.js";
import { LICENSE_PATH } from "./license.js";
import { checkManifest, MANIFEST_PATH } from "./manifest.js";
import { fileHashes, hashChanges, originChanges } from "./origin.js";

/** The identifiers that carry each term, by family: the kit has no SPDX list, so one named by none of these goes unflagged. @type {[import("./package.js").LicenseTerm, RegExp][]} */
const TERMS = [
  ["noncommercial", /^(CC-BY-NC(-|$)|PolyForm-Noncommercial-)/i],
  ["no-derivatives", /^CC-BY(-NC)?-ND(-|$)/i],
  ["share-alike", /^(CC-BY(-NC)?-SA(-|$)|(A|L)?GPL-|(GFDL|MPL|EPL|EUPL|OSL|CDDL|SSPL|ODbL|CERN-OHL-[SW])-)/i],
];

/**
 * The identifiers in license expressions whose terms bear on a use, each once, in the order met.
 * @param {(string | null)[]} expressions
 * @returns {import("./package.js").FlaggedLicense[]}
 */
export function licenseTerms(expressions) {
  const ids = new Set(expressions.flatMap((x) => x?.match(/[^ ()]+/g) ?? []));
  return [...ids].map((id) => ({ id, terms: TERMS.filter(([, re]) => re.test(id)).map(([term]) => term) })).filter((f) => f.terms.length > 0);
}

/** @param {string} label @param {import("./package.js").PackageFiles} files @param {import("./package.js").Manifest} manifest @returns {Promise<import("./package.js").PackageNotice>} */
async function notice(label, files, manifest) {
  const hashes = await fileHashes(files);
  const origin = manifest.origin ?? [];
  const license = manifest.license ?? null;
  const licenseText = Object.hasOwn(files, LICENSE_PATH) ? textOf(files[LICENSE_PATH]) : null;
  /** @type {import("./package.js").NoticeWarning[]} */
  const warnings = [];
  if (license === null && origin.length) warnings.push({ kind: "all-rights-reserved", message: "no license is declared on a package from elsewhere: it is someone else's, all rights reserved; get their permission before passing it on" });
  if (license !== null && licenseText === null) warnings.push({ kind: "no-license-text", message: `the license is declared but there is no ${LICENSE_PATH} text to carry with it` });
  const stale = Object.values(hashChanges(manifest.files, hashes)).flat().sort();
  if (stale.length) warnings.push({ kind: "stale-hashes", message: `the manifest's hashes do not match the files (${stale.join(", ")}), so the package will not load; if you made the change, rehash it with the kit's scripts/pkg/hash.js` });
  return { label, name: manifest.name, version: manifest.version, license, origin, changes: originChanges(manifest, hashes), terms: licenseTerms([license, ...origin.map((e) => e.license)]), licenseText, warnings };
}

/**
 * The report's data. A package whose manifest cannot be read has no notice: it is a diagnostic under its label, and a
 * report with any is not a whole one.
 * @param {{ label: string, files: import("./package.js").PackageFiles }[]} packages  in the order to report them
 * @returns {Promise<import("./package.js").Notices>}
 */
export async function noticesOf(packages) {
  /** @type {import("./package.js").Notices} */
  const out = { packages: [], diagnostics: [] };
  for (const { label, files } of packages) {
    const text = Object.hasOwn(files, MANIFEST_PATH) ? textOf(files[MANIFEST_PATH]) : null;
    const r = text === null
      ? { manifest: null, diagnostics: [diag("K001", `the package has no ${MANIFEST_PATH} in UTF-8 text`, `write ${MANIFEST_PATH}, or give a package's folder`)] }
      : checkManifest(text);
    if (r.manifest) out.packages.push(await notice(label, files, r.manifest));
    else out.diagnostics.push(...r.diagnostics.map((d) => ({ label, ...d })));
  }
  return out;
}

const declared = (/** @type {string | null} */ license) => license ?? "none declared";

/** One origin entry in a line, what could end or reorder it spelled out: its source is not the kit's. @param {import("./package.js").OriginEntry} e */
export const originLine = (e) => visible(`${e.name} ${e.version}, license ${declared(e.license)}, from ${JSON.stringify(e.source)}`);

/** @param {import("./package.js").OriginChanges} c */
function modified(c) {
  if (!c.modified) return "no";
  const parts = [c.fields.join(", "), ...(/** @type {const} */ (["changed", "added", "removed"])).map((k) => (c[k].length ? `${k} ${c[k].join(", ")}` : ""))];
  return `yes (${parts.filter(Boolean).join("; ")})`;
}

const BREAK = /\r\n|[\r\n\v\f\u0085\u2028\u2029]/;
/** Controls but the tab, line separators, bidi overrides and marks: what could end, overwrite or reorder a line. */
const UNSEEN = /[\u0000-\u0008\u000a-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069]/g;

/** A line with every such character spelled out: file names, folder names, sources and license texts are not the kit's. @param {string} line */
export const visible = (line) => line.replace(UNSEEN, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`);

/** A license's text set in from the margin, so no line of it reads as one of the report's. @param {string} text */
function indented(text) {
  const lines = text.split(BREAK);
  while (lines.at(-1) === "") lines.pop();
  return lines.map((l) => (l ? `    ${l}` : ""));
}

/** The report as text, ending in a newline: the same packages make the same bytes. @param {import("./package.js").Notices} notices */
export function formatNotices({ packages }) {
  const lines = [
    `Notices: ${packages.length === 0 ? "no packages" : packages.length === 1 ? "1 package" : `${packages.length} packages`}`,
    "The kit records what it saw and proves no authorship. It computes no license for the workbench.",
    "It names terms only for the license identifiers it recognizes: read the texts.",
  ];
  for (const p of packages) {
    lines.push("", `${p.name} ${p.version} (folder ${p.label})`, `  license: ${declared(p.license)}`);
    if (p.changes) lines.push("  origin, oldest first:", ...p.origin.map((e, i) => `    ${i + 1}. ${originLine(e)}`), `  modified since it last arrived: ${modified(p.changes)}`);
    else lines.push("  origin: none recorded");
    if (p.terms.length) lines.push(`  terms that bear on the use: ${p.terms.map((t) => `${t.id} (${t.terms.join(", ")})`).join("; ")}`);
    lines.push(...p.warnings.map((w) => `  WARNING: ${w.message}`));
  }
  const texts = packages.filter((p) => p.licenseText !== null);
  if (texts.length) lines.push("", "License texts");
  for (const p of texts) lines.push("", `${p.name} ${p.version} (folder ${p.label}):`, ...indented(/** @type {string} */ (p.licenseText)));
  return `${lines.map(visible).join("\n")}\n`;
}

/** The report as JSON, ending in a newline: such a character in a string is escaped, so it reads back as it was. @param {import("./package.js").Notices} notices */
export const noticesJson = (notices) => `${JSON.stringify(notices, null, 2).split("\n").map(visible).join("\n")}\n`;
