// The guide-trial scripts' own contracts: the arm switch, the Claude leg's sandbox settings, the arm's
// prompt, the blind judge and the tally's columns. A fake `claude` on PATH stands in for the real one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, rmSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync, realpathSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = join(here, "..");

/** A scratch world: a fake main checkout with the two binaries, a fake `claude` that logs its argv and stdin-free prompt. */
function world() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-")));
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  mkdirSync(join(main, "target/wasm32-unknown-unknown/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  writeFileSync(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  // logs one argument per line, then answers like the judge would
  writeFileSync(
    join(fake, "claude"),
    `#!/bin/bash\nprintf '%s\\n' "$@" > "${root}/claude-args-$$.txt"\nprintf 'WBI=%s\\nPATH=%s\\n' "$WB_INSTALL_DIR" "$PATH" > "${root}/claude-env-$$.txt"\nif [ -n "$FAKE_INSTALL" ] && [ -n "$WB_INSTALL_DIR" ]; then mkdir -p "$WB_INSTALL_DIR"; printf '#!/bin/sh\\necho "wb 9.9.9"\\n' > "$WB_INSTALL_DIR/wb"; chmod +x "$WB_INSTALL_DIR/wb"; fi\nprintf 'READS: 4 | fine\\nWORDS: 3 | ok\\nLEARN: 5 | clear\\n'\n`,
  );
  chmodSync(join(fake, "claude"), 0o755);
  // check.sh drives `sleepy` (headless WebKit) twice, each after a 4 s in-page wait: the real one costs ~8 s a check.sh run.
  // The stub answers `console` with no lines and `shot` by writing --out; the real one runs in prerelease/sleepy.prerelease.js.
  writeFileSync(
    join(fake, "sleepy"),
    `#!/bin/bash\nif [ "$1" = shot ]; then while [ $# -gt 0 ]; do [ "$1" = --out ] && : > "$2"; shift; done; fi\nexit 0\n`,
  );
  chmodSync(join(fake, "sleepy"), 0o755);
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}` };
  delete env.ARM;
  env.JUDGE_CALLS = "1"; // one call per leg unless a test asks for the three
  return { root, main, env, trial: join(root, "trial") };
}

const sh = (
  /** @type {string} */ script,
  /** @type {string[]} */ args,
  /** @type {Record<string, string | undefined>} */ env,
  /** @type {Record<string, string>} */ extra = {},
) =>
  spawnSync("bash", [join(dir, script), ...args], { env: { ...env, ...extra }, encoding: "utf8" });

test("setup records arm a by default and writes the Claude leg's sandbox settings in the run folder", () => {
  const w = world();
  const r = sh("setup.sh", ["drums", "haiku"], w.env, { WB_TRIAL_DIR: w.trial });
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const leg = join(w.trial, "drums-haiku");
  assert.equal(readFileSync(`${leg}.run/arm.txt`, "utf8").trim(), "a");
  assert.ok(!existsSync(join(leg, "settings.json")), "settings never go in the leg folder");
  const s = JSON.parse(readFileSync(`${leg}.run/settings.json`, "utf8"));
  assert.equal(s.sandbox.enabled, true);
  assert.equal(s.sandbox.autoAllowBashIfSandboxed, true);
  assert.equal(s.sandbox.allowUnsandboxedCommands, false);
  assert.deepEqual(s.sandbox.filesystem.allowWrite, [leg]);
  assert.ok(s.sandbox.filesystem.denyRead.includes(w.main), "the main checkout is unreadable");
  assert.deepEqual(s.sandbox.network.allowedDomains, []);
  assert.ok(s.permissions.deny.includes("WebFetch") && s.permissions.deny.includes("WebSearch"));
  assert.ok(s.permissions.deny.includes(`Read(/${w.main}/**)`));
  assert.ok(s.permissions.allow.includes("Bash"));
  assert.ok(s.permissions.allow.includes(`Write(/${leg}/**)`), "file tools only in the leg folder");
});

test("a deepseek leg gets no Claude settings, and an unknown arm is refused", () => {
  const w = world();
  const ok = sh("setup.sh", ["drums", "deepseek"], w.env, { WB_TRIAL_DIR: w.trial });
  assert.equal(ok.status, 0, ok.stderr);
  assert.ok(!existsSync(join(w.trial, "drums-deepseek.run/settings.json")));
  const bad = sh("setup.sh", ["drums", "haiku"], w.env, { WB_TRIAL_DIR: w.trial, ARM: "c" });
  assert.equal(bad.status, 2);
  assert.match(bad.stdout, /unknown ARM c/);
});

test("the default trial folder keeps the arms apart", () => {
  const w = world();
  const a = sh("setup.sh", ["drums", "qwen"], w.env);
  const b = sh("setup.sh", ["drums", "qwen"], w.env, { ARM: "b" });
  const date = execFileSync("date", ["+%F"], { encoding: "utf8" }).trim();
  assert.equal(a.stdout.trim().split("\n").pop(), join(w.root, "wb-trials", `${date}-a`, "drums-qwen"));
  assert.equal(b.stdout.trim().split("\n").pop(), join(w.root, "wb-trials", `${date}-b`, "drums-qwen"));
});

test("run builds the sandboxed command with no allowlist, and arm b's prompt asks for dream/ first", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["pendulum", "sonnet"], w.env, { WB_TRIAL_DIR: w.trial, ARM: "b" }).status, 0);
  const r = sh("run.sh", ["pendulum", "sonnet"], w.env, { WB_TRIAL_DIR: w.trial, ARM: "b" });
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const run = join(w.trial, "pendulum-sonnet.run");
  const prompt = readFileSync(`${run}/prompt.txt`, "utf8");
  assert.match(prompt, /^Make a /);
  assert.match(prompt, /dream\//);
  assert.match(prompt, /What the migration changed/);
  const argsFile = readdirArgs(w.root);
  assert.ok(argsFile, "the fake claude ran");
  const args = readFileSync(argsFile, "utf8").split("\n");
  assert.ok(args.includes("--settings") && args.includes(`${run}/settings.json`));
  assert.ok(!args.includes("--allowedTools"), "no allowlist");
  assert.ok(args.includes("dontAsk") && args.includes("WebFetch"));
});

test("run refuses an arm that differs from the one the leg was set up for, and arm a's prompt is unchanged", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["pendulum", "sonnet"], w.env, { WB_TRIAL_DIR: w.trial }).status, 0);
  const r = sh("run.sh", ["pendulum", "sonnet"], w.env, { WB_TRIAL_DIR: w.trial, ARM: "b" });
  assert.equal(r.status, 2);
  assert.match(r.stdout, /set up for arm a/);
  assert.equal(sh("run.sh", ["pendulum", "sonnet"], w.env, { WB_TRIAL_DIR: w.trial }).status, 0);
  const prompt = readFileSync(join(w.trial, "pendulum-sonnet.run/prompt.txt"), "utf8");
  assert.ok(!/dream\//.test(prompt));
  assert.ok(prompt.includes(readFileSync(join(dir, "LEG-NOTE.md"), "utf8").trim()));
});

const GITHUB_HOSTS = [
  "github.com",
  "api.github.com",
  "raw.githubusercontent.com",
  "codeload.github.com",
  "objects.githubusercontent.com",
  "release-assets.githubusercontent.com",
];

/** @param {string} root the fake claude's env log */
function readEnvLog(root) {
  const f = readdirSync(root).find((n) => n.startsWith("claude-env-"));
  return readFileSync(join(root, f ?? "missing"), "utf8");
}

test("arm e setup pre-places nothing, and a Claude leg's sandbox allows only GitHub's hosts", () => {
  const w = world();
  const r = sh("setup.sh", ["drums", "haiku"], w.env, { WB_TRIAL_DIR: w.trial, ARM: "e" });
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const leg = join(w.trial, "drums-haiku");
  assert.deepEqual(readdirSync(leg), [], "an empty folder: no wb/, no bin/");
  assert.ok(!existsSync(join(w.trial, ".pinned")), "no pin");
  assert.ok(!existsSync(`${leg}.run/pinned.txt`));
  assert.equal(readFileSync(`${leg}.run/arm.txt`, "utf8").trim(), "e");
  const s = JSON.parse(readFileSync(`${leg}.run/settings.json`, "utf8"));
  assert.deepEqual(s.sandbox.network.allowedDomains, GITHUB_HOSTS);
  assert.deepEqual(s.sandbox.filesystem.allowWrite, [leg], "installs go inside the leg");
  assert.ok(s.permissions.deny.includes("WebFetch"), "the fetch is curl in the sandbox, not the web tool");
  // arm a keeps no network
  assert.equal(sh("setup.sh", ["drums", "sonnet"], w.env, { WB_TRIAL_DIR: join(w.root, "ta") }).status, 0);
  const a = JSON.parse(readFileSync(join(w.root, "ta/drums-sonnet.run/settings.json"), "utf8"));
  assert.deepEqual(a.sandbox.network.allowedDomains, []);
});

test("arm e setup needs no release build in the main checkout, and a deepseek leg gets the fetching opencode.json", () => {
  const w = world();
  rmSync(join(w.main, "target"), { recursive: true });
  const r = sh("setup.sh", ["drums", "deepseek"], w.env, { WB_TRIAL_DIR: w.trial, ARM: "e" });
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const o = JSON.parse(readFileSync(join(w.trial, "drums-deepseek/opencode.json"), "utf8"));
  assert.equal(o.permission.external_directory, "deny", "still nothing outside the folder");
  const wf = JSON.stringify(o.permission.webfetch);
  for (const h of GITHUB_HOSTS) assert.ok(wf.includes(h), `webfetch allows ${h}`);
  assert.equal(o.permission.webfetch["*"], "deny");
  for (const k of ["curl *", "git *", "sh *", "wb *"]) assert.equal(o.permission.bash[k], "allow", k);
  assert.equal(o.permission.bash["*"], "deny");
  const a = JSON.parse(readFileSync(join(dir, "opencode.json"), "utf8"));
  assert.equal(a.permission.webfetch, "deny", "arm a's block still denies the web");
});

test("arm e run: the prompt is the request and LEG-NOTE-e, WB_INSTALL_DIR is the leg's .wb-bin and first on PATH, and installed.txt says none", () => {
  const w = world();
  const e = { WB_TRIAL_DIR: w.trial, ARM: "e" };
  assert.equal(sh("setup.sh", ["pendulum", "haiku"], w.env, e).status, 0);
  const r = sh("run.sh", ["pendulum", "haiku"], w.env, e);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const leg = join(w.trial, "pendulum-haiku");
  const run = `${leg}.run`;
  const prompt = readFileSync(`${run}/prompt.txt`, "utf8");
  assert.match(prompt, /^Make a .*bensyverson\/wb/);
  assert.ok(prompt.includes(readFileSync(join(dir, "LEG-NOTE-e.md"), "utf8").trim()));
  assert.doesNotMatch(prompt.replace("bensyverson/wb", ""), /\.\/wb|https?:|dream\//, "no path, no URL");
  assert.match(prompt, /page\.html/);
  assert.match(prompt, /REPORT\.md/);
  const env = readEnvLog(w.root);
  assert.ok(env.split("\n").includes(`WBI=${leg}/.wb-bin`));
  assert.ok(env.split("\n").some((l) => l.startsWith(`PATH=${leg}/.wb-bin:`)));
  assert.equal(readFileSync(`${run}/installed.txt`, "utf8").trim(), "none", "nothing was installed");
  assert.ok(!existsSync(join(leg, "bin")));
});

test("arm e run records the wb the leg installed", () => {
  const w = world();
  const e = { WB_TRIAL_DIR: w.trial, ARM: "e", FAKE_INSTALL: "1" };
  assert.equal(sh("setup.sh", ["pendulum", "haiku"], w.env, e).status, 0);
  assert.equal(sh("run.sh", ["pendulum", "haiku"], w.env, e).status, 0);
  assert.match(readFileSync(join(w.trial, "pendulum-haiku.run/installed.txt"), "utf8"), /wb 9\.9\.9/);
});

test("LEG-NOTE-e keeps LEG-NOTE's shared sentences, minus the repo at ./wb, and names no URL or path", () => {
  const a = readFileSync(join(dir, "LEG-NOTE.md"), "utf8");
  const e = readFileSync(join(dir, "LEG-NOTE-e.md"), "utf8");
  const shared = a.split(/(?<=\.) /).filter((x) => /Deliver a single file|When you are done/.test(x));
  assert.equal(shared.length, 2);
  for (const s of shared) assert.ok(e.includes(s.trim()), `shared: ${s.slice(0, 40)}`);
  assert.doesNotMatch(e, /\.\/wb|https?:|\/Users|~\//);
});

test("arms a and b run as before: PATH starts at the leg's bin, no WB_INSTALL_DIR, no installed.txt", () => {
  const w = world();
  const e = { WB_TRIAL_DIR: w.trial };
  assert.equal(sh("setup.sh", ["pendulum", "haiku"], w.env, e).status, 0);
  assert.equal(sh("run.sh", ["pendulum", "haiku"], w.env, e).status, 0);
  const leg = join(w.trial, "pendulum-haiku");
  const env = readEnvLog(w.root);
  assert.ok(env.split("\n").includes("WBI="));
  assert.ok(env.split("\n").some((l) => l.startsWith(`PATH=${leg}/bin:`)));
  assert.ok(!existsSync(`${leg}.run/installed.txt`));
});

test("check.sh on an arm e leg uses the wb the leg installed, else the main checkout's release build, and records which", () => {
  const w = world();
  mkdirSync(w.trial);
  const mk = (/** @type {string} */ name, /** @type {boolean} */ installed) => {
    const leg = legWith(w.trial, name, { "main.bench": "bench 1\n" });
    writeFileSync(`${leg}.run/arm.txt`, "e");
    rmSync(join(leg, "wb"), { recursive: true, force: true });
    if (installed) {
      mkdirSync(join(leg, ".wb-bin"));
      writeFileSync(join(leg, ".wb-bin/wb"), `#!/bin/sh\necho used > "${leg}.run/used.txt"\nexit 0\n`);
      chmodSync(join(leg, ".wb-bin/wb"), 0o755);
    }
    return leg;
  };
  const withIt = mk("drums-haiku", true);
  sh("check.sh", [withIt], w.env);
  assert.ok(existsSync(`${withIt}.run/used.txt`), "the installed wb ran");
  assert.match(readFileSync(`${withIt}.run/check.txt`, "utf8"), /^wb: .*\.wb-bin\/wb .*installed by the leg/m);
  const without = mk("drums-sonnet", false);
  sh("check.sh", [without], w.env);
  const log = readFileSync(`${without}.run/check.txt`, "utf8");
  assert.match(log, /^wb: .*main checkout/m);
  assert.match(log, /PASS bench check main\.bench/);
});

test("judge.sh and tally.sh take an arm e leg that has no wb/ and never read .wb-bin", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = fakeLeg(w.trial, "drums-haiku", "pattern kick x...", { arm: "e" });
  rmSync(join(leg, "wb"), { recursive: true });
  mkdirSync(join(leg, ".wb-bin"));
  writeFileSync(join(leg, ".wb-bin/stray.bench"), "SHOULD NOT BE JUDGED");
  const r = sh("judge.sh", [w.trial], w.env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  assert.match(readFileSync(`${leg}.run/judge.txt`, "utf8"), /^READS: 4/);
  const prompts = readdirSync(w.root).filter((f) => f.startsWith("claude-args-")).map((f) => readFileSync(join(w.root, f), "utf8"));
  assert.ok(prompts.length > 0 && prompts.every((p) => !p.includes("SHOULD NOT BE JUDGED")));
  const row = sh("tally.sh", [w.trial], w.env).stdout.split("\n").find((l) => l.includes("drums")) ?? "";
  assert.match(row, /^trial\s+e\s+haiku\s+drums/);
});

test("check.sh and judge.sh skip a subfolder that is a copy of the wb repo (.git, SETUP.md or reference/LANGUAGE.md)", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = legWith(w.trial, "drums-haiku", {
    "main.bench": "bench 1\nMINE\n",
    "clone-git/.git/HEAD": "x",
    "clone-git/examples/a.bench": "bench 1\nCLONE-GIT\n",
    "tree/SETUP.md": "x",
    "tree/guide/b.bench": "bench 1\nCLONE-SETUP\n",
    "ref/reference/LANGUAGE.md": "x",
    "ref/c.bench": "bench 1\nCLONE-REF\n",
    "mine/ok.bench": "bench 1\nKEEP-NESTED\n",
  });
  sh("judge.sh", [w.trial], w.env);
  const prompts = readdirSync(w.root).filter((f) => f.startsWith("claude-args-")).map((f) => readFileSync(join(w.root, f), "utf8")).join("\n");
  assert.ok(prompts.includes("MINE"));
  for (const s of ["CLONE-GIT", "CLONE-SETUP", "CLONE-REF"]) assert.ok(!prompts.includes(s), s);
  mkdirSync(join(leg, "bin"));
  writeFileSync(join(leg, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(leg, "bin/wb"), 0o755);
  sh("check.sh", [leg], w.env);
  const log = readFileSync(`${leg}.run/check.txt`, "utf8");
  assert.match(log, /PASS bench check main\.bench/);
  assert.match(log, /PASS bench check mine\/ok\.bench/);
  assert.doesNotMatch(log, /clone-git|tree\/|ref\/c\.bench/);
});

test("check.sh skips the package the request handed over in downloads/, but not the leg's own files", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = legWith(w.trial, "numerals-sonnet", {
    "downloads/given-1.0.0/given.bench": "bench 1\nGIVEN\n",
    "src/downloads/own.bench": "bench 1\nOWN\n",
  });
  mkdirSync(join(leg, "bin"));
  writeFileSync(join(leg, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(leg, "bin/wb"), 0o755);
  sh("check.sh", [leg], w.env);
  const log = readFileSync(`${leg}.run/check.txt`, "utf8");
  assert.doesNotMatch(log, /given\.bench/);
  assert.match(log, /PASS bench check src\/downloads\/own\.bench/);
});

test("opus never runs", () => {
  const w = world();
  const r = sh("run.sh", ["drums", "opus"], w.env, { WB_TRIAL_DIR: w.trial });
  assert.equal(r.status, 2);
});

/** @param {string} root the one claude-args file the fake wrote */
function readdirArgs(root) {
  const out = execFileSync("ls", [root], { encoding: "utf8" }).split("\n").find((f) => f.startsWith("claude-args-"));
  return out ? join(root, out) : null;
}

/**
 * Fake legs for the judge and the tally.
 * @param {string} trial
 * @param {string} name
 * @param {string | null} bench
 * @param {{ arm?: string }} extra
 */
function fakeLeg(trial, name, bench, extra = {}) {
  const leg = join(trial, name);
  mkdirSync(join(leg, "wb"), { recursive: true });
  mkdirSync(`${leg}.run`, { recursive: true });
  if (bench !== null) {
    mkdirSync(join(leg, "work"), { recursive: true });
    writeFileSync(join(leg, "work/program.bench"), bench);
  }
  writeFileSync(join(leg, "wb/ignored.bench"), "SHOULD NOT BE JUDGED");
  writeFileSync(`${leg}.run/arm.txt`, extra.arm ?? "a");
  writeFileSync(`${leg}.run/model.txt`, name.split("-")[1]);
  return leg;
}

test("the judge scores each leg blind, skips wb/, and tally shows its columns and the arm", () => {
  const w = world();
  mkdirSync(w.trial);
  const t2 = join(w.root, "trial2");
  mkdirSync(t2);
  fakeLeg(w.trial, "drums-haiku", "pattern kick x...");
  fakeLeg(t2, "pendulum-sonnet", "pendulum with theta", { arm: "b" });
  fakeLeg(w.trial, "epidemic-qwen", null);
  const r = sh("judge.sh", [w.trial, t2], w.env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  assert.equal(readFileSync(join(w.trial, "drums-haiku.run/judge.txt"), "utf8").split("\n")[0], "READS: 4 | spread 0 [4] | fine");
  assert.match(readFileSync(join(w.trial, "epidemic-qwen.run/judge.txt"), "utf8"), /^READS: - \| no \.bench/);
  // the prompt the judge saw: the source, the task, never the arm, the model or a leg name, never wb/
  const prompts = execFileSync("ls", [w.root], { encoding: "utf8" })
    .split("\n")
    .filter((f) => f.startsWith("claude-args-"))
    .map((f) => readFileSync(join(w.root, f), "utf8"));
  assert.equal(prompts.length, 2, "one call per leg that has source");
  for (const p of prompts) {
    assert.ok(!/SHOULD NOT BE JUDGED/.test(p));
    assert.ok(!/haiku|sonnet|qwen|deepseek|arm b|Arm B/i.test(p.replace(/--model\nsonnet/, "")));
    assert.match(p, /=== file: work\/program\.bench ===/);
    assert.match(p, /READS:/);
  }
  assert.ok(prompts.some((p) => p.includes("pattern kick x...")));
  const again = sh("judge.sh", [w.trial, t2], w.env);
  assert.match(again.stdout, /judged already/);
  const tally = sh("tally.sh", [w.trial, t2], w.env).stdout.split("\n");
  assert.match(tally[0], /^run\s+arm\s+model\s+task\s+checks\s+wall\s+diff\s+guesses\s+reads\s+words\s+learn\s+rub\s+report/);
  const drums = tally.find((l) => l.includes("drums"));
  assert.match(drums ?? "", /^trial\s+a\s+haiku\s+drums\s+-\s+-\s+-\s+-\s+4~0\s+3~0\s+5~0\s+3\s+none/);
  const pend = tally.find((l) => l.includes("pendulum"));
  assert.match(pend ?? "", /^trial2\s+b\s+sonnet\s+pendulum/);
});

/**
 * A leg that delivered only a bundled page.html (the page carries its sources, as crates/wb-bundle writes them).
 * @param {string} trial
 * @param {string} name
 */
function pageOnlyLeg(trial, name) {
  const leg = fakeLeg(trial, name, null);
  mkdirSync(join(leg, "bin"), { recursive: true });
  writeFileSync(join(leg, "bin/wb"), '#!/bin/sh\necho "ok $*"\n');
  chmodSync(join(leg, "bin/wb"), 0o755);
  const docs = [
    { name: "program.bench", text: 'bench 1\nuse epi { Outbreak }\n// RECOVERED-SOURCE a < b\n' },
    { name: "epi.bench", text: "bench 1\n// PACKAGE-SOURCE\n", package: "epi" },
  ];
  const json = JSON.stringify(docs).replaceAll("<", "\\u003c");
  writeFileSync(join(leg, "page.html"), `<html><script type="application/json" id="wb-docs">${json}</script></html>`);
  return leg;
}

test("judge.sh and check.sh recover the Bench sources from a bundled page.html when the leg left no .bench", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = pageOnlyLeg(w.trial, "epidemic-haiku");
  const r = sh("judge.sh", [w.trial], w.env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  assert.doesNotMatch(readFileSync(`${leg}.run/judge.txt`, "utf8"), /no \.bench/);
  const args = execFileSync("ls", [w.root], { encoding: "utf8" }).split("\n").filter((f) => f.startsWith("claude-args-"));
  const prompt = readFileSync(join(w.root, args[0]), "utf8");
  assert.match(prompt, /RECOVERED-SOURCE a < b/, "the page's source reaches the judge, unescaped");
  assert.ok(prompt.indexOf("PACKAGE-SOURCE") > prompt.indexOf("RECOVERED-SOURCE"), "the package follows the Program");
  assert.ok(!existsSync(join(leg, "recovered")), "nothing is written into the leg folder");

  const c = sh("check.sh", [leg], w.env);
  const log = readFileSync(`${leg}.run/check.txt`, "utf8");
  assert.doesNotMatch(log, /no \.bench file written/, c.stdout);
  assert.match(log, /PASS bench check recovered\/program\.bench/);
  assert.doesNotMatch(log, /packages\/epi/, "a package file is not an entry");
  assert.match(log, /PASS page\.html exists/);
});

test("check.sh runs wb check on a file holding the guide's workbench form, `use workbench` and `= Workbench()`", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = legWith(w.trial, "drums-haiku", {
    "pair.bench": "bench 1\nuse workbench { Workbench }\n\npub let pair = Workbench()\n  .part(a)\n",
    "plain.bench": "bench 1\npub let x = Thing()\n",
  });
  mkdirSync(join(leg, "bin"), { recursive: true });
  writeFileSync(join(leg, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(leg, "bin/wb"), 0o755);
  sh("check.sh", [leg], w.env);
  const log = readFileSync(`${leg}.run/check.txt`, "utf8");
  assert.match(log, /PASS wb check pair\.bench/);
  assert.doesNotMatch(log, /wb check plain\.bench/, "a Program file is only bench-checked");
  assert.match(log, /PASS bench check plain\.bench/);
});

/**
 * A leg whose `wb` stub answers `wb run` with the given output and exit status (every other verb: exit 0).
 * @param {string} trial
 * @param {string} runOut what `wb run` prints
 * @param {number} runCode its exit status
 */
function runLeg(trial, runOut, runCode) {
  const leg = legWith(trial, "drums-haiku", { "main.bench": "bench 1\n", "page.html": "<html></html>" });
  mkdirSync(join(leg, "bin"), { recursive: true });
  writeFileSync(
    join(leg, "bin/wb"),
    `#!/bin/sh\nif [ "$1" = run ]; then echo "$*" > "${leg}.run/run-args.txt"; cat <<'OUT'\n${runOut}\nOUT\nexit ${runCode}\nfi\nexit 0\n`,
  );
  chmodSync(join(leg, "bin/wb"), 0o755);
  return leg;
}

test("check.sh step 3 runs wb run --diagnostics --layouts: a layout note passes, an error row fails", () => {
  const w = world();
  mkdirSync(w.trial);
  const note = runLeg(w.trial, "> layouts\n  panel board at 320x200: overflows 4px\nnote: layout finding\nok\n1 ok, 0 failed, 0 cascaded", 0);
  sh("check.sh", [note], w.env);
  const noteLog = readFileSync(`${note}.run/check.txt`, "utf8");
  assert.match(noteLog, /PASS page diagnostics: wb run main\.bench/, noteLog);
  assert.doesNotMatch(noteLog, /FAIL page diagnostics/);
  const args = readFileSync(`${note}.run/run-args.txt`, "utf8").trim();
  assert.match(args, /^run .*main\.bench --diagnostics --layouts$/, "the entry, then both flags; stdin is /dev/null");

  const t2 = join(w.root, "trial2");
  mkdirSync(t2);
  const bad = runLeg(t2, "> diagnostics\nerror WB022: bad thing\n  tip: fix it\n0 ok, 1 failed, 0 cascaded", 1);
  sh("check.sh", [bad], w.env);
  const badLog = readFileSync(`${bad}.run/check.txt`, "utf8");
  assert.match(badLog, /FAIL page diagnostics: wb run main\.bench exited 1: .*WB022/, badLog);
  assert.match(badLog, /PASS bench check main\.bench/, "the other steps are unaffected");
});

test("a leg with neither .bench nor a page's sources is still reported as having none", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = fakeLeg(w.trial, "drums-qwen", null);
  mkdirSync(join(leg, "bin"), { recursive: true });
  writeFileSync(join(leg, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(leg, "bin/wb"), 0o755);
  writeFileSync(join(leg, "page.html"), "<html>no sources</html>");
  sh("check.sh", [leg], w.env);
  assert.match(readFileSync(`${leg}.run/check.txt`, "utf8"), /FAIL no \.bench file written/);
  sh("judge.sh", [w.trial], w.env);
  assert.match(readFileSync(`${leg}.run/judge.txt`, "utf8"), /no \.bench file delivered/);
});

test("tally adds in, ctx, out, wb-err, wb-ok and err% from each leg's transcript, and shows '-' for a leg without one", () => {
  const w = world();
  mkdirSync(w.trial);
  const a = fakeLeg(w.trial, "drums-qwen", null);
  fakeLeg(w.trial, "epidemic-qwen", null);
  const start = (/** @type {string} */ id) => ({ type: "tool_execution_start", toolCallId: id, toolName: "bash", args: { command: "wb check a" } });
  const end = (/** @type {string} */ id, /** @type {number} */ code) => ({
    type: "tool_execution_end",
    toolCallId: id,
    toolName: "bash",
    result: { structuredContent: { exit_code: code } },
    isError: code !== 0,
  });
  const ev = [
    { type: "session" },
    { type: "message_end", message: { role: "assistant", usage: { input: 100, output: 40, cacheRead: 900, cacheWrite: 0 } } },
    start("1"),
    end("1", 1),
    start("2"),
    end("2", 0),
    start("3"),
    end("3", 0),
  ];
  writeFileSync(`${a}.run/transcript.jsonl`, ev.map((e) => JSON.stringify(e)).join("\n") + "\n");
  const rows = sh("tally.sh", [w.trial], w.env).stdout.split("\n");
  rmSync(`${a}.run/arm.txt`);
  assert.match(sh("tally.sh", [w.trial], w.env).stdout.split("\n").find((l) => l.includes("drums")) ?? "", /^trial\s+-\s+qwen\s+drums/, "no arm.txt: arm is -");
  assert.match(rows[0], /report\s+in\s+ctx\s+out\s+wb-err\s+wb-ok\s+err%\s+dream$/);
  assert.match(rows.find((l) => l.includes("drums")) ?? "", /none\s+1000\s+1000\s+40\s+1\s+2\s+33%\s+-$/);
  assert.match(rows.find((l) => l.includes("epidemic")) ?? "", /none\s+-\s+-\s+-\s+-\s+-\s+-\s+-$/);
});

test("setup pins one binary, core and guide per trial dir: a later leg gets the first leg's copies, and the run folder records which", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["drums", "deepseek"], w.env, { WB_TRIAL_DIR: w.trial }).status, 0);
  // a newer build appears mid-trial
  writeFileSync(join(w.main, "target/release/wb"), "#!/bin/sh\necho NEWER\n");
  writeFileSync(join(w.main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm-newer");
  const guide = join(w.root, "guide2");
  mkdirSync(guide);
  writeFileSync(join(guide, "start.md"), "newer guide\n");
  const r = sh("setup.sh", ["pendulum", "deepseek"], w.env, { WB_TRIAL_DIR: w.trial, GUIDE_DIR: guide });
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const first = join(w.trial, "drums-deepseek");
  const second = join(w.trial, "pendulum-deepseek");
  assert.equal(readFileSync(join(second, "bin/wb.bin"), "utf8"), readFileSync(join(first, "bin/wb.bin"), "utf8"));
  assert.doesNotMatch(readFileSync(join(second, "bin/wb.bin"), "utf8"), /NEWER/);
  assert.equal(readFileSync(join(second, "bin/core.wasm"), "utf8"), "\0asm");
  assert.ok(!existsSync(join(second, "wb/guide/start.md")) || !/newer guide/.test(readFileSync(join(second, "wb/guide/start.md"), "utf8")));
  assert.equal(readFileSync(join(second, "wb/VERSION"), "utf8"), readFileSync(join(first, "wb/VERSION"), "utf8"));
  const rec = readFileSync(`${second}.run/pinned.txt`, "utf8");
  assert.equal(rec, readFileSync(`${first}.run/pinned.txt`, "utf8"), "both legs record the same pin");
  assert.match(rec, /^wb\.bin sha256: [0-9a-f]{64}$/m);
  assert.match(rec, /^core\.wasm sha256: [0-9a-f]{64}$/m);
  assert.match(rec, /^guide: /m);
  assert.match(rec, /^pinned: /m);
  // the pin lives in a dot folder, so tally and judge never take it for a leg
  assert.ok(existsSync(join(w.trial, ".pinned")));
  const rows = sh("tally.sh", [w.trial], w.env).stdout.split("\n").filter((l) => l.trim());
  assert.equal(rows.length, 3, "header and two legs");
});

test("check.sh --recheck rewrites only the named legs' check records", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = pageOnlyLeg(w.trial, "epidemic-haiku");
  const other = pageOnlyLeg(w.trial, "pendulum-haiku");
  for (const l of [leg, other]) writeFileSync(`${l}.run/check.txt`, "FAIL no .bench file written\nRESULT: 0/1 steps passed\n");
  writeFileSync(`${leg}.run/judge.txt`, "READS: 4 | fine\n");
  writeFileSync(join(leg, "REPORT.md"), "report\n");
  const r = sh("check.sh", ["--recheck", leg], w.env);
  assert.match(r.stdout, /epidemic-haiku/);
  const log = readFileSync(`${leg}.run/check.txt`, "utf8");
  assert.doesNotMatch(log, /no \.bench file written/);
  assert.match(log, /PASS bench check recovered\/program\.bench/);
  assert.equal(readFileSync(`${other}.run/check.txt`, "utf8"), "FAIL no .bench file written\nRESULT: 0/1 steps passed\n", "an unnamed leg is untouched");
  assert.equal(readFileSync(`${leg}.run/judge.txt`, "utf8"), "READS: 4 | fine\n");
  assert.equal(readFileSync(join(leg, "REPORT.md"), "utf8"), "report\n");
  const bad = sh("check.sh", ["--recheck", join(w.trial, "nonesuch-haiku")], w.env);
  assert.equal(bad.status, 2);
});

test("tally shows arm b's dream seconds in its own column and '-' for arm a", () => {
  const w = world();
  mkdirSync(w.trial);
  const b = fakeLeg(w.trial, "drums-qwen", null, { arm: "b" });
  const a = fakeLeg(w.trial, "epidemic-qwen", null);
  const ev = [
    { type: "assistant", timestamp: "2026-12-08T10:00:00.000Z", message: { id: "m1", usage: {}, content: [{ type: "text", text: "x" }] } },
    { type: "assistant", timestamp: "2026-12-08T10:03:00.000Z", message: { id: "m2", usage: {}, content: [{ type: "tool_use", id: "t", name: "Read", input: { file_path: "/l/wb/SETUP.md" } }] } },
  ];
  const text = ev.map((e) => JSON.stringify(e)).join("\n") + "\n";
  writeFileSync(`${b}.run/transcript.jsonl`, text);
  writeFileSync(`${a}.run/transcript.jsonl`, text);
  const rows = sh("tally.sh", [w.trial], w.env).stdout.split("\n");
  assert.match(rows[0], /err%\s+dream$/);
  assert.match(rows.find((l) => l.includes("drums")) ?? "", /\s180$/);
  assert.match(rows.find((l) => l.includes("epidemic")) ?? "", /\s-$/);
});

/**
 * The prompts the fake `claude` logged, one per call.
 * @param {string} root
 */
function loggedPrompts(root) {
  return execFileSync("ls", [root], { encoding: "utf8" })
    .split("\n")
    .filter((f) => f.startsWith("claude-args-"))
    .map((f) => readFileSync(join(root, f), "utf8"));
}

/**
 * A leg folder with the given files (path relative to the leg folder to text).
 * @param {string} trial
 * @param {string} name
 * @param {Record<string, string>} files
 */
function legWith(trial, name, files) {
  const leg = fakeLeg(trial, name, null);
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(dirname(join(leg, rel)), { recursive: true });
    writeFileSync(join(leg, rel), text);
  }
  return leg;
}

test("judge.sh gives a leg's Program file first, then its packages under a supporting-machinery heading", () => {
  const w = world();
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", {
    "main.bench": "MAIN-PROGRAM",
    "extra.bench": "SCRATCH-FILE",
    "packages/p/p.bench": "PACKAGE-MACHINERY",
  });
  legWith(w.trial, "epidemic-haiku", {
    "main.bench": "NOT-THE-WORKBENCH",
    "pair.bench": "bench 1\nuse workbench { Workbench }\npub let pair = Workbench()\n  .part(a)\n// WORKBENCH-FILE",
    "packages/p/p.bench": "PACKAGE-MACHINERY",
  });
  legWith(w.trial, "pendulum-haiku", { "a.bench": "ALONE" });
  legWith(w.trial, "pendulum-sonnet", {
    "scratch.bench": "bench 1\nlet x = 1 // SCRATCH-LET",
    "swing.bench": "bench 1\npub let swing = Double()\n// PUBLET-PROGRAM",
    "packages/p/p.bench": "PACKAGE-MACHINERY",
  });
  legWith(w.trial, "drums-sonnet", { "x.bench": "FIRST-OF-TWO", "y.bench": "SECOND-OF-TWO", "packages/p/p.bench": "PACKAGE-MACHINERY" });
  const r = sh("judge.sh", [w.trial], w.env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const prompts = loggedPrompts(w.root);
  const by = (/** @type {string} */ s) => prompts.find((p) => p.includes(s)) ?? "";
  assert.equal(prompts.length, 5);
  const main = by("MAIN-PROGRAM");
  assert.ok(main && !main.includes("SCRATCH-FILE"));
  assert.match(main, /=== file: main\.bench ===/);
  assert.ok(main.indexOf("PACKAGE-MACHINERY") > main.indexOf("MAIN-PROGRAM"), "packages come after the Program");
  assert.match(main, /Supporting machinery[^\n]*\n(?:[^\n]*\n)*=== file: packages\/p\/p\.bench ===/);
  const wbk = by("WORKBENCH-FILE");
  assert.ok(wbk && !wbk.includes("NOT-THE-WORKBENCH"));
  assert.ok(wbk.indexOf("PACKAGE-MACHINERY") > wbk.indexOf("WORKBENCH-FILE"));
  const alone = by("ALONE");
  assert.ok(alone && !alone.includes("Supporting machinery:"), "no packages, no heading");
  const pub = by("PUBLET-PROGRAM");
  assert.ok(pub && !pub.includes("SCRATCH-LET"), "no workbench block or main.bench: the file with a pub let");
  assert.ok(pub.indexOf("PACKAGE-MACHINERY") > pub.indexOf("PUBLET-PROGRAM"));
  const two = by("FIRST-OF-TWO");
  assert.ok(two.includes("SECOND-OF-TWO"), "no named Program: every file outside packages/");
});

test("a leg whose only .bench files sit in packages/ is still judged on them", () => {
  const w = world();
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "packages/p/p.bench": "ONLY-PACKAGE" });
  sh("judge.sh", [w.trial], w.env);
  const prompt = loggedPrompts(w.root)[0] ?? "";
  assert.equal(prompt.split("ONLY-PACKAGE").length, 2, "once, as the Program, not again as machinery");
  assert.doesNotMatch(prompt, /Supporting machinery:/);
});

test("the rubric says machinery beside the Program is not marked down, and judge.txt records the rubric version", () => {
  const w = world();
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  sh("judge.sh", [w.trial], w.env);
  const prompt = loggedPrompts(w.root)[0] ?? "";
  assert.match(prompt, /machinery in the same file as the Program is not marked down/);
  assert.match(prompt, /READS and WORDS judge the Program file only; LEARN may use the supporting files/);
  const lines = readFileSync(join(w.trial, "drums-haiku.run/judge.txt"), "utf8").trim().split("\n");
  assert.equal(lines.length, 4);
  assert.equal(lines[3], "RUBRIC: 3");
  const rows = sh("tally.sh", [w.trial], w.env).stdout.split("\n");
  assert.match(rows[0], /learn\s+rub\s+report/);
  assert.match(rows.find((l) => l.includes("drums")) ?? "", /\s4~0\s+3~0\s+5~0\s+3\s+none/);
});

test("a judge.txt from an older rubric is archived and rejudged; one from this rubric is left", () => {
  const w = world();
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  const old = "READS: 2 | old\nWORDS: 2 | old\nLEARN: 2 | old\nRUBRIC: 2\n";
  const out = join(w.trial, "drums-haiku.run/judge.txt");
  writeFileSync(out, old);
  const v1 = legWith(w.trial, "drums-qwen", { "main.bench": "PROGRAM" });
  writeFileSync(`${v1}.run/judge.txt`, "READS: 1 | old\nWORDS: 1 | old\nLEARN: 1 | old\n");
  const r = sh("judge.sh", [w.trial], w.env);
  assert.equal(readFileSync(join(w.trial, "drums-haiku.run/judge.v2.txt"), "utf8"), old);
  assert.match(readFileSync(`${v1}.run/judge.v1.txt`, "utf8"), /^READS: 1 \| old/, "no RUBRIC line means version 1");
  assert.match(readFileSync(out, "utf8"), /^READS: 4 \| spread 0 \[4\] \| fine/);
  assert.match(r.stdout, /rejudged/);
  assert.match(sh("judge.sh", [w.trial], w.env).stdout, /judged already/);
  assert.equal(loggedPrompts(w.root).length, 2);
});

test("tally shows rubric 1 for a judge.txt written before versions", () => {
  const w = world();
  mkdirSync(w.trial);
  const leg = legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  writeFileSync(`${leg}.run/judge.txt`, "READS: 2 | old\nWORDS: 2 | old\nLEARN: 2 | old\n");
  assert.match(sh("tally.sh", [w.trial], w.env).stdout, /\s2\s+2\s+2\s+1\s+none/);
});

/**
 * Replaces the fake `claude` with one that answers from a script: call n (1-based) prints the n-th block,
 * a block being three `KEY: score | reason` lines (or any text, for a call that does not answer in form).
 * @param {string} root
 * @param {string[]} blocks
 */
function scriptedJudge(root, blocks) {
  const body = blocks.map((b, i) => `  ${i + 1}) printf '%b\\n' ${JSON.stringify(b)} ;;`).join("\n");
  writeFileSync(
    join(root, "fakebin/claude"),
    `#!/bin/bash\nprintf '%s\\n' "$@" > "${root}/claude-args-$$.txt"\nn=$(($(cat "${root}/count" 2>/dev/null || echo 0) + 1))\necho $n > "${root}/count"\ncase $n in\n${body}\nesac\n`,
  );
}

test("judge.sh calls the judge three times by default and records the median and the spread per score", () => {
  const w = world();
  delete w.env.JUDGE_CALLS;
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  scriptedJudge(w.root, [
    "READS: 4 | call one\nWORDS: 5 | call one\nLEARN: 3 | call one",
    "READS: 2 | call two\nWORDS: 1 | call two\nLEARN: 3 | call two",
    "READS: 4 | call three\nWORDS: 3 | call three\nLEARN: 3 | call three",
  ]);
  const r = sh("judge.sh", [w.trial], w.env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  assert.equal(loggedPrompts(w.root).length, 3);
  const lines = readFileSync(join(w.trial, "drums-haiku.run/judge.txt"), "utf8").trim().split("\n");
  assert.deepEqual(lines, [
    "READS: 4 | spread 2 [2,4,4] | call one",
    "WORDS: 3 | spread 4 [1,3,5] | call three",
    "LEARN: 3 | spread 0 [3,3,3] | call one",
    "RUBRIC: 3",
  ]);
  assert.match(r.stdout, /3 call\(s\)/);
  assert.match(r.stdout, /READS: 4 \| spread 2/);
  const row = sh("tally.sh", [w.trial], w.env).stdout.split("\n").find((l) => l.includes("drums")) ?? "";
  assert.match(row, /\s4~2\s+3~4\s+3~0\s+3\s+none/);
});

test("judge.sh takes the median of the calls that answered, and a leg where none did is left unjudged", () => {
  const w = world();
  delete w.env.JUDGE_CALLS;
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  scriptedJudge(w.root, [
    "READS: 5 | a\nWORDS: 2 | a\nLEARN: 4 | a",
    "no scores today",
    "READS: 2 | c\nWORDS: 2 | c\nLEARN: 3 | c",
  ]);
  const r = sh("judge.sh", [w.trial], w.env);
  assert.match(r.stdout, /call 2 did not answer/);
  const lines = readFileSync(join(w.trial, "drums-haiku.run/judge.txt"), "utf8").trim().split("\n");
  assert.equal(lines[0], "READS: 2 | spread 3 [2,5] 2/3 | c", "two answers: the lower middle, marked as fewer than asked");
  assert.match(r.stdout, /2 call\(s\)/);

  const w2 = world();
  mkdirSync(w2.trial);
  legWith(w2.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  scriptedJudge(w2.root, ["garbage"]);
  const r2 = sh("judge.sh", [w2.trial], w2.env);
  assert.match(r2.stdout, /did not answer/);
  assert.ok(!existsSync(join(w2.trial, "drums-haiku.run/judge.txt")), "no answer, no record");
});

test("a record from fewer calls than JUDGE_CALLS is marked, tally flags it, and the next judge.sh rejudges it", () => {
  const w = world();
  delete w.env.JUDGE_CALLS;
  mkdirSync(w.trial);
  const leg = legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  const full = "READS: 4 | full\nWORDS: 4 | full\nLEARN: 4 | full";
  scriptedJudge(w.root, [full, "no scores", "no scores", full, full, full]);
  const r = sh("judge.sh", [w.trial], w.env);
  assert.match(r.stdout, /1 call\(s\)/);
  const out = join(w.trial, "drums-haiku.run/judge.txt");
  assert.match(readFileSync(out, "utf8"), /^READS: 4 \| spread 0 \[4\] 1\/3 \| full/);
  const row = sh("tally.sh", [w.trial], w.env).stdout.split("\n").find((l) => l.includes("drums")) ?? "";
  assert.match(row, /\s4~0!\s+4~0!\s+4~0!\s/);
  const again = sh("judge.sh", [w.trial], w.env);
  assert.match(again.stdout, /rejudged/);
  assert.doesNotMatch(readFileSync(out, "utf8"), /\d\/\d/, "three answers: a clean record");
  assert.ok(existsSync(`${leg}.run/judge.partial.txt`), "the partial record is kept");
  assert.match(sh("judge.sh", [w.trial], w.env).stdout, /judged already/);
});

test("a rejudge that gets fewer answers than the partial record it would replace keeps the better record", () => {
  const w = world();
  delete w.env.JUDGE_CALLS;
  mkdirSync(w.trial);
  const leg = legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  const full = "READS: 4 | full\nWORDS: 4 | full\nLEARN: 4 | full";
  const worse = "READS: 2 | worse\nWORDS: 2 | worse\nLEARN: 2 | worse";
  scriptedJudge(w.root, [full, "no", "no", full, worse, "no", worse, "no", "no"]);
  sh("judge.sh", [w.trial], w.env);
  const out = join(w.trial, "drums-haiku.run/judge.txt");
  assert.match(readFileSync(out, "utf8"), /\[4\] 1\/3/);
  const two = sh("judge.sh", [w.trial], w.env);
  assert.match(two.stdout, /rejudged/);
  assert.match(readFileSync(out, "utf8"), /^READS: 2 \| spread 2 \[2,4\] 2\/3/, "two answers beat one");
  const kept = readFileSync(out, "utf8");
  const partial = readFileSync(`${leg}.run/judge.partial.txt`, "utf8");
  assert.match(partial, /\[4\] 1\/3/);
  const three = sh("judge.sh", [w.trial], w.env);
  assert.match(three.stdout, /kept the record/);
  assert.equal(readFileSync(out, "utf8"), kept, "one answer does not replace two");
  assert.equal(readFileSync(`${leg}.run/judge.partial.txt`, "utf8"), partial, "the archived record is not overwritten");
});

test("a call that answers one key twice and another not at all is no answer: each call counts once, with all three keys", () => {
  const w = world();
  delete w.env.JUDGE_CALLS;
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  const full = "READS: 4 | full\nWORDS: 4 | full\nLEARN: 4 | full";
  scriptedJudge(w.root, ["READS: 5 | a\nREADS: 5 | b\nWORDS: 5 | c", full, full]);
  const r = sh("judge.sh", [w.trial], w.env);
  assert.match(r.stdout, /call 1 did not answer/);
  const lines = readFileSync(join(w.trial, "drums-haiku.run/judge.txt"), "utf8").trim().split("\n");
  assert.deepEqual(lines.slice(0, 3), [
    "READS: 4 | spread 0 [4,4] 2/3 | full",
    "WORDS: 4 | spread 0 [4,4] 2/3 | full",
    "LEARN: 4 | spread 0 [4,4] 2/3 | full",
  ]);
});

test("judge.sh refuses a JUDGE_CALLS that is not a positive whole number", () => {
  for (const bad of ["0", "abc", "-1", "2.5", ""]) {
    const w = world();
    mkdirSync(w.trial);
    legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
    const r = sh("judge.sh", [w.trial], w.env, { JUDGE_CALLS: bad });
    assert.equal(r.status, 2, `JUDGE_CALLS='${bad}'`);
    assert.match(r.stderr + r.stdout, /JUDGE_CALLS/);
    assert.ok(!existsSync(join(w.trial, "drums-haiku.run/judge.txt")));
  }
});

test("a judge reason that contains ' | ' is kept whole", () => {
  const w = world();
  mkdirSync(w.trial);
  legWith(w.trial, "drums-haiku", { "main.bench": "PROGRAM" });
  scriptedJudge(w.root, ["READS: 4 | reads well | but the pipes | stay\nWORDS: 3 | ok\nLEARN: 5 | clear"]);
  sh("judge.sh", [w.trial], w.env);
  const lines = readFileSync(join(w.trial, "drums-haiku.run/judge.txt"), "utf8").split("\n");
  assert.equal(lines[0], "READS: 4 | spread 0 [4] | reads well | but the pipes | stay");
});
