// @ts-nocheck
// How fast a bundled page's run goes in headless WebKit, in wall time: a counter the page shows (a regex with one group
// over the page's text) and the status line's T, read twice.
// `node scripts/page-cadence/rate.mjs <page.html> '/Iteration ([0-9]+)/' [seconds]`; README.md.
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

const [page, pattern, seconds = "8"] = process.argv.slice(2);
if (!pattern) {
  console.error("usage: node scripts/page-cadence/rate.mjs <page.html> '/<text> ([0-9]+)/' [seconds]");
  process.exit(2);
}
const name = `page-rate-${process.pid}`;
const sleepy = (args, input) => {
  const run = spawnSync("sleepy", args, { input, encoding: "utf8", maxBuffer: 1 << 26 });
  if (run.status !== 0) throw new Error(run.stderr || run.stdout);
  return run.stdout;
};
sleepy(["open", `file://${resolve(page)}`, "--name", name, "--idle-timeout", "200"]);
try {
  const script = `
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const read = () => ({ wall: performance.now(), n: Number((document.body.innerText.match(${pattern}) || [])[1]), t: Number((document.body.innerText.match(/T ([0-9.]+) s/) || [])[1]) });
for (let i = 0; i < 300 && !(read().n >= 0); i++) await sleep(100);
await sleep(2000);
const a = read();
await sleep(${Number(seconds) * 1000});
const b = read();
const dt = (b.wall - a.wall) / 1000;
return JSON.stringify({ wallSeconds: Math.round(dt * 100) / 100, counterPerSecond: Math.round((b.n - a.n) / dt * 10) / 10, runSecondsPerSecond: Math.round((b.t - a.t) / dt * 100) / 100 });
`;
  console.log(JSON.parse(sleepy(["eval", "--session", name, "--budget", "90000", "--file", "-"], script)));
} finally {
  spawnSync("sleepy", ["close", name]);
}
