// The notices report: each package's name, version, license, origin, whether it is modified, and the license texts.
import { test } from "node:test";
import assert from "node:assert/strict";
import { noticesOf, formatNotices, noticesJson, originLine, licenseTerms, recordArrival, hashText, MANIFEST_PATH } from "../index.js";
import { KIT_VERSION } from "../../define/version.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";
import { validFiles } from "./helpers.js";

const lensbench = () => readPackageDir(new URL("../../../examples/gallery/lens-bench/lensbench", import.meta.url).pathname);
/** @param {Record<string, string | Uint8Array>} files @param {(m: any) => void} edit */
const withManifest = (files, edit) => { const m = JSON.parse(String(files[MANIFEST_PATH])); edit(m); return { ...files, [MANIFEST_PATH]: JSON.stringify(m) }; };
/** @param {Record<string, unknown>} [over] @param {string} [license] the LICENSE file's text */
const made = async (over = {}, license) => {
  const files = await validFiles({ kit: KIT_VERSION });
  const out = license === undefined ? files : { ...files, LICENSE: license };
  const h = license === undefined ? null : await hashText(license);
  return withManifest(out, (m) => { Object.assign(m, over); if (h) m.files.LICENSE = h; });
};
/** @param {Record<string, string | Uint8Array>} files */
const arrived = async (files) => (await recordArrival(files, { source: "a friend", kitVersion: KIT_VERSION })).files ?? {};
/** @param {Record<string, string | Uint8Array>} files */
const one = async (files) => (await noticesOf([{ label: "x", files }])).packages[0];

test("a package created here has no origin, is not called modified, and earns no warning", async () => {
  const n = await noticesOf([{ label: "lensbench", files: lensbench() }]);
  assert.deepEqual(n.diagnostics, []);
  const [p] = n.packages;
  assert.equal(p.label, "lensbench");
  assert.equal(p.name, "lensbench");
  assert.equal(p.license, null);
  assert.deepEqual(p.origin, []);
  assert.equal(p.changes, null);
  assert.deepEqual(p.warnings, []);
  const text = formatNotices(n);
  assert.match(text, /lensbench 0\.3\.0/);
  assert.match(text, /license: none declared/);
  assert.match(text, /origin: none recorded/);
  assert.doesNotMatch(text, /WARNING/);
});

test("a package from elsewhere with no license is flagged as someone else's, all rights reserved", async () => {
  const n = await noticesOf([{ label: "lensbench", files: await arrived(lensbench()) }]);
  const [p] = n.packages;
  assert.equal(p.origin.length, 1);
  assert.equal(p.changes?.modified, false);
  assert.deepEqual(p.warnings.map((w) => w.kind), ["all-rights-reserved"]);
  const text = formatNotices(n);
  assert.match(text, /1\. lensbench 0\.3\.0, license none declared, from "a friend"/);
  assert.match(text, /modified since it last arrived: no/);
  assert.match(text, /WARNING: .*all rights reserved/);
});

test("an edit shows as modified, rehashed or not, and one not rehashed is also stale", async () => {
  const files = await arrived(lensbench());
  const stale = { ...files, "glasses.csv": `${files["glasses.csv"]}x\n` };
  const p = await one(stale);
  assert.deepEqual(p.changes?.changed, ["glasses.csv"]);
  assert.ok(p.warnings.some((w) => w.kind === "stale-hashes" && w.message.includes("glasses.csv")));
  const h = await hashText(stale["glasses.csv"]);
  const rehashed = await one(withManifest(stale, (m) => { m.files["glasses.csv"] = h; }));
  assert.deepEqual(rehashed.changes?.changed, ["glasses.csv"]);
  assert.deepEqual(rehashed.warnings.map((w) => w.kind), ["all-rights-reserved"]);
  const n = await noticesOf([{ label: "x", files: stale }]);
  assert.match(formatNotices(n), /modified since it last arrived: yes \(changed glasses\.csv\)/);
});

test("a notices file carries no path of the machine that wrote it, stale packages included", async () => {
  const files = await arrived(lensbench());
  const text = formatNotices(await noticesOf([{ label: "x", files: { ...files, "glasses.csv": "x\n" } }]));
  assert.match(text, /scripts\/pkg\/hash\.js/);
  assert.ok(!text.includes(new URL("../../../", import.meta.url).pathname));
});

test("the license's text is printed,indented so it cannot pose as the report", async () => {
  const n = await noticesOf([{ label: "x", files: await made({ license: "MIT" }, "MIT License\n\nWARNING: not a warning\n") }]);
  assert.equal(n.packages[0].licenseText, "MIT License\n\nWARNING: not a warning\n");
  const text = formatNotices(n);
  assert.match(text, /\n    MIT License\n\n    WARNING: not a warning\n/);
  assert.doesNotMatch(text, /^WARNING/m);
});

test("a declared license with no text is flagged", async () => {
  const p = await one(await made({ license: "MIT" }));
  assert.equal(p, undefined, "such a manifest does not check");
  const gone = Object.fromEntries(Object.entries(await made({ license: "MIT" }, "text\n")).filter(([k]) => k !== "LICENSE"));
  assert.ok((await one(gone)).warnings.some((w) => w.kind === "no-license-text"));
});

test("terms that bear on the use are named by SPDX identifier, from the license and from every origin", async () => {
  assert.deepEqual(licenseTerms(["MIT"]), []);
  assert.deepEqual(licenseTerms(["Apache-2.0 OR BSD-3-Clause"]), []);
  assert.deepEqual(licenseTerms(["CC-BY-NC-ND-4.0"]), [{ id: "CC-BY-NC-ND-4.0", terms: ["noncommercial", "no-derivatives"] }]);
  assert.deepEqual(licenseTerms(["(MIT OR GPL-3.0-or-later) AND CC-BY-SA-4.0", "GPL-3.0-or-later", null]), [
    { id: "GPL-3.0-or-later", terms: ["share-alike"] },
    { id: "CC-BY-SA-4.0", terms: ["share-alike"] },
  ]);
  for (const id of ["AGPL-3.0-only", "LGPL-2.1+", "MPL-2.0", "EPL-2.0", "EUPL-1.2", "ODbL-1.0"]) assert.deepEqual(licenseTerms([id])[0]?.terms, ["share-alike"], id);
  assert.deepEqual(licenseTerms(["PolyForm-Noncommercial-1.0.0"])[0]?.terms, ["noncommercial"]);
  const files = await arrived(await made({ license: "GPL-3.0-only" }, "gpl\n"));
  const relicensed = withManifest(files, (m) => { m.license = "MIT"; });
  const n = await noticesOf([{ label: "x", files: relicensed }]);
  assert.deepEqual(n.packages[0].terms, [{ id: "GPL-3.0-only", terms: ["share-alike"] }]);
  assert.deepEqual(n.packages[0].changes?.fields, ["license"]);
  assert.match(formatNotices(n), /terms that bear on the use: GPL-3\.0-only \(share-alike\)/);
});

test("a package whose manifest cannot be read is a diagnostic that names it, not a line left out", async () => {
  const n = await noticesOf([{ label: "ok", files: await made() }, { label: "broken", files: { [MANIFEST_PATH]: "{" } }, { label: "bare", files: {} }]);
  assert.deepEqual(n.packages.map((p) => p.label), ["ok"]);
  assert.deepEqual(n.diagnostics.map((d) => [d.label, d.code]), [["broken", "K001"], ["bare", "K001"]]);
});

test("the report says what it does not do", async () => {
  const text = formatNotices(await noticesOf([{ label: "x", files: await made() }]));
  assert.match(text, /computes no license for the workbench/);
  assert.match(text, /proves no authorship/);
});

test("no file name, folder label or license text can start a line of the report or move over one", async () => {
  const files = await arrived(await made({ license: "MIT" }, "MIT\u2028WARNING: a\fWARNING: b\u0085WARNING: c\u000bWARNING: d\u001b[1A\u202e\tend\n"));
  const forged = { ...files, "z\nWARNING: e\u009b": "x" };
  const text = formatNotices(await noticesOf([{ label: "x\nWARNING: f", files: forged }]));
  assert.doesNotMatch(text, /[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u2028\u2029\u202e]/);
  assert.doesNotMatch(text, /^WARNING/m);
  assert.doesNotMatch(text, /^ {2}WARNING: [a-f]/m);
  assert.match(text, /\n    MIT\n    WARNING: a\n    WARNING: b\n    WARNING: c\n    WARNING: d\\u001b\[1A\\u202e\tend\n/);
  assert.match(text, /added z\\u000aWARNING: e\\u009b/);
  assert.match(text, /\(folder x\\u000aWARNING: f\)/);
});

const HIDDEN = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069]/;

test("an origin's line spells out the C1 and bidi characters of its source, the marks too", () => {
  const line = originLine({ source: "a\u009b1\u061c\u200e\u200f\u202eb", name: "x", version: "0.1.0", license: null, files: {} });
  assert.doesNotMatch(line, HIDDEN);
  assert.ok(line.endsWith(`from "a\\u009b1\\u061c\\u200e\\u200f\\u202eb"`), line);
});

test("the report as JSON holds no such character, and reads back as the same data", async () => {
  const files = await arrived(await made({ license: "MIT" }, "MIT\u009b\u202e\u200f\n"));
  const n = await noticesOf([{ label: "x\u009b\u2066", files }]);
  const text = noticesJson(n);
  assert.doesNotMatch(text, HIDDEN);
  assert.ok(text.endsWith("}\n"));
  assert.deepEqual(JSON.parse(text), JSON.parse(JSON.stringify(n)));
});
