// Lines of the draft-`dmg` games against their typed-state ports: all lines, code lines (not blank, not a comment),
// lines of picture rows, and the typed port's lines from `pub builder Game` down (the hooks each Program writes for
// itself) with and without its bot. `node scripts/dmg-dogfood/probes/count.mjs`
import { readFileSync } from "node:fs";

const read = (/** @type {string} */ path) => readFileSync(new URL(path, import.meta.url), "utf8").trimEnd().split("\n");
const code = (/** @type {string[]} */ lines) => lines.filter((l) => l.trim() && !l.trim().startsWith("//"));
const art = (/** @type {string[]} */ lines) => code(lines).filter((l) => /^\s*"[.0-3]{8,}",?$/.test(l) || /\["[.0-3]{8}"/.test(l));

/** The lines from the one starting with `from` up to the one starting a new block. */
function block(/** @type {string[]} */ lines, /** @type {string} */ from) {
  const start = lines.findIndex((l) => l.startsWith(from));
  if (start < 0) return 0;
  const end = lines.findIndex((l, i) => i > start && l === "}");
  return code(lines.slice(start, end + 1)).length;
}

for (const name of ["snake", "mole", "board"]) {
  for (const [shape, path] of [["draft", `../reference/${name}.bench`], ["typed", `./${name}.bench`]]) {
    const lines = read(path);
    const host = lines.findIndex((l) => l.startsWith("pub builder Game"));
    const tail = host < 0 ? "" : `, own hooks ${code(lines.slice(host)).length}`;
    const bot = block(lines, "fn bot(");
    console.log(`${name} ${shape}: ${lines.length} lines, ${code(lines).length} code, ${art(lines).length} art${tail}${bot ? `, bot fn ${bot}` : ""}`);
  }
}
