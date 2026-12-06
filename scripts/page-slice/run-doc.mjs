// Writes a 10,000-line Bench file whose first function, `busy`, counts to <loop>, and whose last
// line is a comment (so a key typed there leaves a program that still checks and runs).
// usage: node scripts/page-slice/run-doc.mjs <loop> <out.bench>
import { writeFileSync } from "node:fs";

const [loop, out] = [Number(process.argv[2]), process.argv[3]];
if (!Number.isFinite(loop) || !out) {
  console.error("usage: node scripts/page-slice/run-doc.mjs <loop> <out.bench>");
  process.exit(2);
}
const lines = [];
for (let i = 0; i < 9980; i++) lines.push(`let v${i}: int = ${i}`);
writeFileSync(
  out,
  `bench 1\nfn busy() -> int {\n  var i = 0\n  while i < ${loop} { i += 1 }\n  return i\n}\n${lines.join("\n")}\n// typing here\n`,
);
