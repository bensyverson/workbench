// node scripts/lens-bench-shots/snap.mjs <session> <out.png> [x y w h]
// One sleepy screenshot of the live session, cropped and shrunk by shrink.mjs.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [session, out, ...box] = process.argv.slice(2);
if (!session || !out) {
  console.error("usage: node scripts/lens-bench-shots/snap.mjs <session> <out.png> [x y w h]");
  process.exit(2);
}
const dir = mkdtempSync(join(tmpdir(), "lbs-"));
const full = join(dir, "full.png");
execFileSync("sleepy", ["shot", "--session", session, "--out", full], { stdio: "ignore" });
execFileSync("node", [join(dirname(fileURLToPath(import.meta.url)), "shrink.mjs"), full, out, ...box], { stdio: "inherit" });
rmSync(dir, { recursive: true });
