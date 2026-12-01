// The prompt of what a Core holds: which of its packages' files go in, and which diagnostics. The words are prompt.js's.

import { checkManifest, textOf, MANIFEST_PATH } from "../package/index.js";
import { packageReference } from "../package/reference.js";
import { buildPrompt, byteLength, guideFrom, MAX_PROMPT_BYTES } from "./prompt.js";
import { marked } from "./notice.js";

/** @import { Loaded } from "../core/load.js" */
/** @import { Core } from "./scope.js" */
/** @import { PromptPackage } from "./prompt.js" */

/** The manifest entries a composer reads; the runtime is there for what a param or an input does. */
const ENTRIES = /** @type {const} */ (["dialect", "grammar", "runtime", "ui", "tool"]);

/** @param {Pick<Loaded, "packages">} loaded @returns {PromptPackage[]} */
export function promptPackages(loaded) {
  return loaded.packages.map((p) => {
    const entry = checkManifest(textOf(p.files[MANIFEST_PATH]) ?? "").manifest?.entry;
    const sources = ENTRIES.flatMap((kind) => {
      const path = entry?.[kind]?.replace(/^\.\//, "");
      return path === undefined ? [] : [{ path: `${p.name}/${path}`, text: textOf(p.files[path]) ?? "" }];
    });
    return { name: p.name, reference: packageReference(p.loaded), sources };
  });
}

/**
 * What to send for one request, from the workbench as it is now. Throws over `sample`'s cap, naming the size.
 * @param {Core} core
 * @param {{ readme: string, request: string }} given  `readme`: kit/workbench/README.md's text; `request`: the person's words
 */
export function requestPrompt(core, { readme, request }) {
  const loaded = core.loaded;
  if (!loaded || core.text === null) throw new Error("there is no workbench file open to ask about");
  const prompt = buildPrompt({
    guide: guideFrom(readme),
    packages: promptPackages(loaded),
    text: core.text,
    diagnostics: marked(core.diagnostics()).map((d) => d.text),
    request,
  });
  const bytes = byteLength(prompt);
  if (bytes > MAX_PROMPT_BYTES) throw new Error(`the prompt is ${bytes} bytes, over the ${MAX_PROMPT_BYTES} one call takes`);
  return prompt;
}
