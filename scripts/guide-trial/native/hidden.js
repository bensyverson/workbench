// A native leg's folder must not hold the Program's source. Fails (exit 1, naming the finding) when the folder holds
// a .bench file (a run record is not one), or any line of the Program's own code (the .bench files of <source dir>, comment lines left out,
// lines over 35 characters) appears in a file of the folder. The `///` doc comments are the header's by design.
// Usage: node hidden.js <leg folder> <source dir>
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const [leg, srcDir] = process.argv.slice(2);
/** @returns {string[]} */
const walk = (/** @type {string} */ d) => readdirSync(d).flatMap((f) => (statSync(join(d, f)).isDirectory() ? walk(join(d, f)) : [join(d, f)]));

const found = walk(/** @type {string} */ (leg));
// A run record is the leg's own output, and the README's replay line names it `<file>.bench`.
const isRecord = (/** @type {string} */ f) => {
  const text = readFileSync(f, "utf8");
  return text.startsWith("{") && text.includes('"format":"wb-run-record"');
};
const benches = found.filter((f) => f.endsWith(".bench") && !isRecord(f));
if (benches.length) {
  console.log(`the folder holds Bench files: ${benches.join(", ")}`);
  process.exit(1);
}
const folder = found.map((f) => readFileSync(f, "utf8")).join("\n");
const own = walk(/** @type {string} */ (srcDir)).filter((f) => f.endsWith(".bench"));
const lines = new Set(own.flatMap((f) => readFileSync(f, "utf8").split("\n").map((l) => l.trim()).filter((l) => l.length > 35 && !l.startsWith("//"))));
const leaked = [...lines].filter((l) => folder.includes(l));
if (leaked.length) {
  console.log(`${leaked.length} of ${lines.size} source lines appear in the folder, such as: ${leaked[0]}`);
  process.exit(1);
}
console.log(`no .bench file, and none of ${lines.size} source lines (${own.length} source files) in the folder`);
