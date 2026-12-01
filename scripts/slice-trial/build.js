// Builds the prompt for examples/survey and one request from the real files, and says its size.
//
// Usage: node scripts/slice-trial/build.js "<request>" [--out <file>]

import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { importedPackages } from "../../kit/core/sources.js";
import { loadWorkbench } from "../../kit/core/load.js";
import { checkManifest, textOf, MANIFEST_PATH } from "../../kit/package/index.js";
import { packageReference } from "../../kit/package/reference.js";
import { ENV } from "../wb/env.js";
import { readListed, servedRoot } from "../wb/package-files.js";
import { buildPrompt, byteLength, guideFrom, MAX_PROMPT_BYTES } from "./prompt.js";

const repo = fileURLToPath(new URL("../../", import.meta.url));
const survey = join(repo, "examples/survey");
/** The manifest entries a composer reads; the runtime is there for what a param or an input does. */
const ENTRIES = /** @type {const} */ (["dialect", "grammar", "runtime", "ui", "tool"]);

/** @param {string} request */
async function surveyPrompt(request) {
  const text = await readFile(join(survey, "workbench.js"), "utf8");
  const root = servedRoot(survey);
  const names = importedPackages(text);
  const read = await Promise.all(names.map((name) => readListed(join(survey, name), root)));
  const packages = Object.fromEntries(names.map((name, i) => [name, read[i].files]));
  const loaded = await loadWorkbench({ packages, glue: { path: "workbench.js", text } }, ENV);
  const unloaded = [...read.flatMap((p) => p.diagnostics), ...(loaded.packages.length < names.length ? loaded.packageDiagnostics : [])];
  if (unloaded.length) throw new Error(unloaded.map((d) => d.text).join("\n"));
  return buildPrompt({
    guide: guideFrom(await readFile(join(repo, "kit/workbench/README.md"), "utf8")),
    packages: loaded.packages.map((p) => {
      const entry = checkManifest(textOf(p.files[MANIFEST_PATH]) ?? "").manifest?.entry;
      const sources = ENTRIES.flatMap((kind) => {
        const path = entry?.[kind];
        return path === undefined ? [] : [{ path: `${p.name}/${path}`, text: textOf(p.files[path]) ?? "" }];
      });
      return { name: p.name, reference: packageReference(p.loaded), sources };
    }),
    text,
    diagnostics: loaded.diagnostics.map((d) => d.text),
    request,
  });
}

const args = process.argv.slice(2);
const at = args.indexOf("--out");
const out = at < 0 ? null : args[at + 1];
const requests = at < 0 ? args : [...args.slice(0, at), ...args.slice(at + 2)];
if (requests.length !== 1 || !requests[0].trim() || requests[0].startsWith("--") || (at >= 0 && !out)) {
  console.error('usage: node scripts/slice-trial/build.js "<request>" [--out <file>]');
  process.exit(2);
}
const prompt = await surveyPrompt(requests[0]);
const bytes = byteLength(prompt);
const size = `prompt: ${bytes} bytes (limit ${MAX_PROMPT_BYTES})`;
if (out) {
  await writeFile(out, prompt);
  console.log(size);
} else {
  process.stdout.write(prompt);
  console.error(size);
}
if (bytes > MAX_PROMPT_BYTES) process.exitCode = 1;
