// node scripts/lens-bench-shots/cmd.mjs <dir> <session> '<async function body using H>'
// Writes <dir>/cmd.json with the next id, then polls the session's #lbs-status until that command's result shows.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const [dir, session, code] = process.argv.slice(2);
if (!dir || !session || !code) {
  console.error("usage: node scripts/lens-bench-shots/cmd.mjs <dir> <session> '<code>'");
  process.exit(2);
}
const file = join(dir, "cmd.json");
const id = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).id + 1 : 1;
writeFileSync(file, JSON.stringify({ id, code }));
const deadline = Date.now() + 60000;
while (Date.now() < deadline) {
  await new Promise((r) => setTimeout(r, 300));
  let out = "";
  try {
    out = execFileSync("sleepy", ["query", "--session", session, "--selector", "#lbs-status"], { encoding: "utf8" });
  } catch {
    continue;
  }
  const t = JSON.parse(out)[0]?.text ?? "";
  if (t.startsWith(`${id} `)) {
    console.log(t.slice(String(id).length + 1));
    process.exit(0);
  }
}
console.error("timed out waiting for the command");
process.exit(1);
