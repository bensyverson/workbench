// Times the kit page's display frames in headless WebKit (`sleepy`) and says where the main thread's time went.
//
// Usage: node scripts/stall-probe/measure.js <scenario…> [--seconds <n>] [--bucket <n>] [--workbench <name>]
//          [--frame none|visible|offscreen] [--bare] [--out <file>.json]

import { execFile } from "node:child_process";
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { serve } from "../serve/serve.js";
import { PATCHES, patched } from "./instrument.js";
import { summary } from "./summary.js";

const here = fileURLToPath(new URL("./", import.meta.url));
const repo = join(here, "../..");
const run = promisify(execFile);
const USAGE = `usage: node scripts/stall-probe/measure.js <scenario…> [--seconds <n>] [--bucket <n>] [--workbench <name>] [--frame none|visible|offscreen] [--bare] [--out <file>.json]
  scenarios: idle keys edit panes inject-span inject-task inject-render no-traces no-why neither noclick
  workbenches: survey (the published page) lens render`;

/** @type {Record<string, Record<string, unknown>>} */
const SCENARIOS = {
  idle: {},
  keys: { keys: true },
  edit: { keys: true, edit: 5 },
  panes: { keys: true, panes: true },
  "inject-span": { inject: { kind: "span", ms: 200, every: 120 } },
  "inject-task": { inject: { kind: "task", ms: 200, every: 120 } },
  "inject-render": { inject: { kind: "render", ms: 300, every: 120 } },
  "no-traces": { off: ["traces"] },
  "no-why": { off: ["why"] },
  neither: { off: ["traces", "why"] },
  noclick: { realClick: false },
};

/** The page query each workbench is opened with. `survey` is the published page's own. @type {Record<string, string | null>} */
const WORKBENCHES = {
  survey: null,
  lens: "?packages=examples/lens/&preset=lens/examples/bench.js",
  render: "?workbench=examples/render/workbench.js",
};

const sleep = (/** @type {number} */ ms) => new Promise((ok) => setTimeout(ok, ms));
const sleepy = async (/** @type {string[]} */ ...args) => (await run("sleepy", args, { maxBuffer: 1 << 28 })).stdout;
const matches = (/** @type {string} */ session, /** @type {string} */ selector) => sleepy("query", "--session", session, "--selector", selector, "--exists").then(() => true, (e) => { if (e.code === 1) return false; throw e; });

/** @param {string[]} argv */
function parse(argv) {
  const o = { scenarios: /** @type {string[]} */ ([]), seconds: 30, bucket: 30, workbench: "survey", frame: "none", bare: false, out: /** @type {string | null} */ (null) };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--bare") o.bare = true;
    else if (a === "--seconds" || a === "--bucket") o[a === "--seconds" ? "seconds" : "bucket"] = Number(argv[++i]);
    else if (a === "--workbench") o.workbench = argv[++i];
    else if (a === "--frame") o.frame = argv[++i];
    else if (a === "--out") o.out = argv[++i];
    else if (Object.hasOwn(SCENARIOS, a)) o.scenarios.push(a);
    else return null;
  }
  const ok = o.scenarios.length && o.seconds > 0 && o.bucket > 0 && Object.hasOwn(WORKBENCHES, o.workbench) && ["none", "visible", "offscreen"].includes(o.frame);
  return ok ? o : null;
}

/** The published folder, built by scripts/slice-artifact, with the spans and the probe put into this copy. */
async function prepare(/** @type {string} */ dir, /** @type {NonNullable<ReturnType<typeof parse>>} */ o) {
  const site = join(dir, "site");
  await run(process.execPath, [join(repo, "scripts/slice-artifact/build.js"), site, "--json"]);
  let page = await readFile(join(site, "local.html"), "utf8");
  const query = WORKBENCHES[o.workbench];
  if (query !== null) {
    // a workbench the published page does not carry: the same page and kit, with every module and example beside it
    for (const folder of ["kit", "examples"]) await cp(join(repo, folder), join(site, folder), { recursive: true });
    page = page.replace(JSON.stringify("?workbench=examples/survey/workbench.js"), JSON.stringify(query));
    if (!page.includes(JSON.stringify(query))) throw new Error("the entry page's query was not found: see scripts/slice-artifact/layout.js");
  }
  if (!o.bare) {
    for (const file of new Set(PATCHES.map((p) => p.file))) await writeFile(join(site, file), patched(file, await readFile(join(site, file), "utf8")));
  }
  await mkdir(join(site, "stall-probe"), { recursive: true });
  for (const name of ["probe.js", "recorder.js"]) await cp(join(here, name), join(site, "stall-probe", name));
  const tag = `<script type="module" src="stall-probe/probe.js"></script>`;
  await writeFile(join(site, "stall.html"), page.replace("</head>", () => `${tag}</head>`));
  const host = join(dir, "host");
  await mkdir(host, { recursive: true });
  await cp(join(here, "framed.html"), join(host, "framed.html"));
  return { site, host };
}

/** One scenario in a fresh browser session. @returns {Promise<any>} */
async function measure(/** @type {{ child: string, parent: string }} */ urls, /** @type {string} */ name, /** @type {NonNullable<ReturnType<typeof parse>>} */ o) {
  const scenario = { seconds: o.seconds, bucket: o.bucket, realClick: o.frame !== "offscreen", ...SCENARIOS[name] };
  const { realClick } = scenario;
  const child = `${urls.child}/stall.html?stall=${encodeURIComponent(JSON.stringify(scenario))}`;
  const url = o.frame === "none" ? child : `${urls.parent}/framed.html?mode=${o.frame}&src=${encodeURIComponent(child)}`;
  const session = `stall-${process.pid}-${name}`;
  await sleepy("open", url, "--name", session, "--size", "1280x800", "--idle-timeout", "3600");
  try {
    const limit = Date.now() + (o.seconds + 90) * 1000;
    let clicked = !realClick;
    while (!clicked && Date.now() < limit) {
      if (o.frame === "none" ? await matches(session, "#stall-ready") : await matches(session, "#stall-lock")) {
        if (o.frame === "none") await sleepy("click", "--session", session, "--selector", "#lock");
        else {
          const at = /data-at="([\d.,]+)"/.exec(await sleepy("dom", "--session", session))?.[1];
          await sleepy("click", "--session", session, "--at", String(at));
        }
        clicked = true;
      } else if (await matches(session, "#stall-out")) break;
      else await sleep(300);
    }
    // a workbench with no lock is never clicked, and its report is already there
    if (!(await matches(session, "#stall-out"))) await sleep(o.seconds * 1000);
    while (!(await matches(session, "#stall-out"))) {
      if (Date.now() > limit) throw new Error(`${name}: the page left no report`);
      await sleep(1000);
    }
    const found = /<script[^>]*id="stall-out"[^>]*>([^<]*)<\/script>/.exec(await sleepy("dom", "--session", session));
    if (!found) throw new Error(`${name}: the report was not in the page`);
    const report = JSON.parse(decodeURIComponent(found[1]));
    if (report.failed) throw new Error(`${name}: ${report.failed}`);
    return { name, workbench: o.workbench, frame: o.frame, bare: o.bare, ...report };
  } finally {
    await sleepy("close", session);
  }
}

async function main() {
  const o = parse(process.argv.slice(2));
  if (!o) { console.error(USAGE); process.exit(2); }
  const dir = await mkdtemp(join(tmpdir(), "stall-probe-"));
  try {
    const { site, host } = await prepare(dir, o);
    const child = await serve({ root: site, port: 0 });
    const parent = await serve({ root: host, port: 0 });
    // two host names, so the frame is another origin than the page around it
    const urls = { child: child.url, parent: `http://localhost:${parent.port}` };
    const reports = [];
    try {
      for (const name of o.scenarios) {
        const report = await measure(urls, name, o);
        reports.push(report);
        console.log(summary(report));
        if (o.out) { await mkdir(dirname(o.out), { recursive: true }); await writeFile(o.out, JSON.stringify(reports)); }
      }
    } finally {
      await child.close();
      await parent.close();
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

await main();
