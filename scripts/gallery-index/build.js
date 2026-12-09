// Builds the gallery's index artifact: an index.html of cards, one per manifest entry, and each entry's picture.
// Usage: node scripts/gallery-index/build.js <gallery.json> <out folder> [--title <text>] [--shots <folder>]
// The shots folder (default: `shots/` beside the manifest) holds <name>.png for every entry. Refuses an entry with no
// artifact URL or no picture; writes nothing then.
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { checkEntries, renderIndex } from "./lib.js";

const args = process.argv.slice(2);
/** @param {string} flag */
const flagValue = (flag) => {
  const i = args.indexOf(flag);
  if (i < 0) return undefined;
  const [, value] = args.splice(i, 2);
  return value;
};
const title = flagValue("--title") ?? "Workbench Gallery";
const shotsFlag = flagValue("--shots");
const [manifestPath, outArg] = args;
if (!manifestPath || !outArg) {
  console.error("usage: build.js <gallery.json> <out folder> [--title <text>] [--shots <folder>]");
  process.exit(2);
}
try {
  const entries = JSON.parse(readFileSync(manifestPath, "utf8"));
  checkEntries(entries);
  const shots = shotsFlag ? resolve(shotsFlag) : join(dirname(resolve(manifestPath)), "shots");
  for (const e of entries) {
    if (!existsSync(join(shots, `${e.name}.png`))) throw new Error(`no picture ${join(shots, `${e.name}.png`)}`);
  }
  const out = resolve(outArg);
  mkdirSync(join(out, "shots"), { recursive: true });
  writeFileSync(join(out, "index.html"), renderIndex(title, entries));
  for (const e of entries) copyFileSync(join(shots, `${e.name}.png`), join(out, "shots", `${e.name}.png`));
  console.log(`wrote ${join(out, "index.html")} and ${entries.length} pictures`);
} catch (e) {
  console.error(`gallery-index: ${e instanceof Error ? e.message : e}`);
  process.exit(1);
}
