// install.sh's OS/arch mapping and checksum refusal, assemble.sh's pinning, and publish.sh's dry run and
// gating. Fake `uname`, `gh` and `git` stand in; nothing here touches the network or a real repo.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = join(here, "..");
const BASIC_PATH = "/usr/bin:/bin";

function tmp() {
  return realpathSync(mkdtempSync(join(tmpdir(), "release-wb-")));
}

/** @param {string} path @param {string} body */
function script(path, body) {
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
}

/** A stage with install.sh pinned to 1.2.3, made by the real assemble.sh over a stub guide. */
function stage(version = "1.2.3") {
  const guide = tmp();
  writeFileSync(join(guide, "SETUP.md"), "router\n");
  writeFileSync(join(guide, "start.md"), "start\n");
  const out = join(tmp(), "stage");
  const r = spawnSync("bash", [join(dir, "assemble.sh"), out], {
    encoding: "utf8",
    env: { ...process.env, GUIDE_DIR: guide, WB_VERSION: version },
  });
  assert.equal(r.status, 0, r.stderr);
  return out;
}

const sha = (/** @type {string} */ buf) => createHash("sha256").update(buf).digest("hex");

/** A release folder: the asset named `asset` holds a script that prints its version; SHA256SUMS lists it. */
/** @param {string} asset @param {{ sumsFor?: string, body?: string }} [o] */
function release(asset, { sumsFor = asset, body = "echo wb 1.2.3" } = {}) {
  const base = tmp();
  const text = `#!/bin/sh\n${body}\n`;
  writeFileSync(join(base, asset), text);
  writeFileSync(join(base, "SHA256SUMS"), `${sha(text)}  ${sumsFor}\n`);
  return base;
}

/** Runs the staged install.sh as a fresh shell would: no inherited environment, a temp HOME, a fake uname. */
/** @param {string} st @param {{ uname?: string[], base?: string, args?: string[], extraEnv?: Record<string, string>, onPath?: string, sandboxedTemp?: boolean }} [o] */
function install(st, { uname = ["Darwin", "arm64"], base, args = [], extraEnv = {}, onPath = "", sandboxedTemp = false } = {}) {
  const home = tmp();
  const bin = tmp();
  script(join(bin, "uname"), `case "$1" in -s) echo ${uname[0]} ;; -m) echo ${uname[1]} ;; esac`);
  // A sandbox (Claude Code's) refuses the system temp folder: macOS `mktemp -d` with no template ignores TMPDIR.
  if (sandboxedTemp) script(join(bin, "mktemp"), `for a in "$@"; do case "$a" in *XXX*) exec /usr/bin/mktemp "$@" ;; esac; done\necho "mktemp: mkdtemp failed: Operation not permitted" >&2; exit 1`);
  const r = spawnSync("sh", [join(st, "install.sh"), ...args], {
    encoding: "utf8",
    env: { PATH: `${onPath ? onPath + ":" : ""}${bin}:${BASIC_PATH}`, HOME: home, WB_RELEASE_BASE: base ? `file://${base}` : "file:///nonexistent", ...extraEnv },
  });
  return { ...r, home, installed: join(home, ".local/bin/wb") };
}

test("assemble pins install.sh to the version and ships no plugin", () => {
  const st = stage("1.2.3");
  const sh = readFileSync(join(st, "install.sh"), "utf8");
  assert.match(sh, /^VERSION="1\.2\.3"$/m);
  assert.ok(!sh.includes("@VERSION@"));
  assert.ok(!existsSync(join(st, ".claude-plugin")));
  assert.ok(existsSync(join(st, "SETUP.md")));
  assert.ok(!existsSync(join(st, "SKILL.md")));
  const readme = readFileSync(join(st, "README.md"), "utf8");
  assert.match(readme, /releases\/download\/v1\.2\.3\/install\.sh/);
  // the agent paragraph: curl the pinned playbook whole (not WebFetch), say what will happen, wait for the OK
  assert.match(readme, /curl -fsSL https:\/\/raw\.githubusercontent\.com\/bensyverson\/wb\/v1\.2\.3\/SETUP\.md/);
  assert.match(readme, /not WebFetch/);
  assert.match(readme, /wait for their OK/);
});

for (const [os, machine, asset] of [
  ["Darwin", "arm64", "wb-darwin-arm64"],
  ["Darwin", "x86_64", "wb-darwin-x86_64"],
  ["Linux", "x86_64", "wb-linux-x86_64"],
  ["Linux", "aarch64", "wb-linux-arm64"],
  ["Linux", "arm64", "wb-linux-arm64"],
]) {
  test(`install.sh maps ${os} ${machine} to ${asset}`, () => {
    const r = install(stage(), { uname: [os, machine], args: ["--print-asset"] });
    assert.equal(r.status, 0, r.stderr);
    assert.equal(r.stdout.trim(), asset);
  });
}

test("install.sh refuses a system and a machine it has no build for", () => {
  const st = stage();
  const a = install(st, { uname: ["FreeBSD", "x86_64"], args: ["--print-asset"] });
  assert.equal(a.status, 1);
  assert.match(a.stderr, /unsupported system FreeBSD/);
  const b = install(st, { uname: ["Linux", "riscv64"], args: ["--print-asset"] });
  assert.equal(b.status, 1);
  assert.match(b.stderr, /unsupported machine riscv64/);
});

test("install.sh downloads, verifies and installs the matching asset, and says how to reach it", () => {
  const r = install(stage(), { uname: ["Linux", "x86_64"], base: release("wb-linux-x86_64") });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /installed wb 1\.2\.3 \(wb-linux-x86_64\)/);
  assert.match(r.stdout, /is not on your PATH.*export PATH=/);
  const run = spawnSync(r.installed, { encoding: "utf8" });
  assert.equal(run.stdout.trim(), "wb 1.2.3");
});

test("install.sh refuses a download whose checksum does not match, and installs nothing", () => {
  const base = release("wb-darwin-arm64");
  // The release's file is swapped after its sums were written.
  writeFileSync(join(base, "wb-darwin-arm64"), "#!/bin/sh\necho tampered\n");
  const r = install(stage(), { base });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /checksum mismatch for wb-darwin-arm64/);
  assert.ok(!existsSync(r.installed));
  assert.ok(!existsSync(join(r.home, ".local/bin")) || readdirSync(join(r.home, ".local/bin")).length === 0);
});

test("install.sh refuses when SHA256SUMS does not list this machine's asset", () => {
  const r = install(stage(), { base: release("wb-darwin-arm64", { sumsFor: "wb-linux-x86_64" }) });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /lists no wb-darwin-arm64/);
  assert.ok(!existsSync(r.installed));
});

test("install.sh honors WB_INSTALL_DIR and stays quiet about PATH when the dir is on it", () => {
  const dest = join(tmp(), "bin");
  const r = install(stage(), { base: release("wb-darwin-arm64"), onPath: dest, extraEnv: { WB_INSTALL_DIR: dest } });
  assert.equal(r.status, 0, r.stderr);
  assert.ok(existsSync(join(dest, "wb")));
  assert.ok(!r.stdout.includes("not on your PATH"));
});

/** A publish world: a stage, an assets folder with a valid SHA256SUMS, and fake git/gh logging their calls. */
function publishWorld(version = "1.2.3") {
  const st = stage(version);
  const assets = tmp();
  const names = ["wb-darwin-arm64", "wb-darwin-x86_64", "wb-linux-x86_64", "wb-linux-arm64", "workbench.html"];
  const lines = [];
  for (const n of names) {
    const text = `content of ${n}\n`;
    writeFileSync(join(assets, n), text);
    lines.push(`${sha(text)}  ${n}`);
  }
  writeFileSync(join(assets, "SHA256SUMS"), lines.join("\n") + "\n");
  const bin = tmp();
  const log = join(tmp(), "calls.log");
  writeFileSync(log, "");
  script(join(bin, "gh"), `echo "gh $*" >> "${log}"\nif [ "$1 $2" = "repo clone" ]; then mkdir -p "$4/.git"; fi`);
  script(join(bin, "git"), `echo "git $*" >> "${log}"\nexit 0`);
  return { st, assets, bin, log };
}

/** @param {ReturnType<typeof publishWorld>} w @param {string[]} args @param {Record<string, string>} [env] */
function publish(w, args, env = {}) {
  return spawnSync("bash", [join(dir, "publish.sh"), "--stage", w.st, "--assets", w.assets, ...args], {
    encoding: "utf8",
    env: { PATH: `${w.bin}:${BASIC_PATH}`, TMPDIR: tmp(), WB_REPO: "example/wb-test", WB_SRC_REPO: tmp(), ...env },
  });
}

test("publish dry run prints every step and runs none", () => {
  const w = publishWorld();
  const r = publish(w, []);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /DRY RUN/);
  for (const step of [
    "+ gh repo clone example/wb-test",
    "+ git -C ",
    "tag v1.2.3",
    "push origin v1.2.3",
    "tag wb-v1.2.3",
    "+ gh release create v1.2.3 --repo example/wb-test",
    "wb-linux-arm64",
    "SHA256SUMS",
    "install.sh",
  ]) {
    assert.ok(r.stdout.includes(step), `missing: ${step}\n${r.stdout}`);
  }
  assert.equal(readFileSync(w.log, "utf8"), "", "a dry run called git or gh");
});

test("publish --publish runs the steps in order: clone, push the tree, tags, then the release", () => {
  const w = publishWorld();
  const r = publish(w, ["--publish"]);
  assert.equal(r.status, 0, r.stderr);
  const calls = readFileSync(w.log, "utf8").trim().split("\n");
  const at = (/** @type {RegExp} */ re) => calls.findIndex((c) => re.test(c));
  assert.ok(at(/status --porcelain/) === 0 && at(/^gh repo clone example\/wb-test/) === 1, calls.join("\n"));
  assert.ok(at(/commit -m Release v1\.2\.3/) > 0);
  assert.ok(at(/push origin HEAD:main/) > at(/commit -m/));
  assert.ok(at(/tag wb-v1\.2\.3/) > at(/push origin HEAD:main/));
  assert.ok(at(/^gh release create v1\.2\.3 --repo example\/wb-test/) > at(/push origin wb-v1\.2\.3/));
  assert.match(String(calls.at(-1)), /SHA256SUMS.*install\.sh/);
});

test("publish refuses a dev VERSION, a missing target, and an asset that does not match its sum", () => {
  const dev = publishWorld("1.2.3+abc1234");
  const a = publish(dev, ["--publish"]);
  assert.equal(a.status, 1);
  assert.match(a.stderr, /clean version/);

  const missing = publishWorld();
  spawnSync("rm", [join(missing.assets, "wb-linux-arm64")]);
  const b = publish(missing, ["--publish"]);
  assert.equal(b.status, 1);
  assert.match(b.stderr, /missing wb-linux-arm64/);

  const bad = publishWorld();
  writeFileSync(join(bad.assets, "wb-darwin-arm64"), "swapped\n");
  const c = publish(bad, ["--publish"]);
  assert.equal(c.status, 1);
  assert.match(c.stderr, /wb-darwin-arm64 does not match SHA256SUMS/);
  for (const w of [dev, missing, bad]) assert.equal(readFileSync(w.log, "utf8"), "", "a refused publish ran a command");
});

test("publish with no --publish flag never publishes even with real-looking inputs", () => {
  const w = publishWorld();
  const r = publish(w, ["--stage", w.st]);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(readFileSync(w.log, "utf8"), "");
});

const HOST_ASSET = `wb-${process.platform === "darwin" ? "darwin" : "linux"}-${process.arch === "arm64" ? "arm64" : "x86_64"}`;

/** Makes the host's asset an executable that prints `out`, and re-signs SHA256SUMS for it. */
/** @param {ReturnType<typeof publishWorld>} w @param {string} out */
function hostBinary(w, out) {
  const text = `#!/bin/sh\n${out}\n`;
  writeFileSync(join(w.assets, HOST_ASSET), text);
  chmodSync(join(w.assets, HOST_ASSET), 0o755);
  const sums = readFileSync(join(w.assets, "SHA256SUMS"), "utf8")
    .split("\n")
    .map((l) => (l.endsWith(HOST_ASSET) ? `${sha(text)}  ${HOST_ASSET}` : l))
    .join("\n");
  writeFileSync(join(w.assets, "SHA256SUMS"), sums);
}

test("publish refuses a SHA256SUMS that does not list every asset it uploads", () => {
  const w = publishWorld();
  const sums = join(w.assets, "SHA256SUMS");
  const kept = readFileSync(sums, "utf8").split("\n").filter((l) => l && !l.endsWith("wb-linux-arm64"));
  writeFileSync(sums, kept.join("\n") + "\n");
  const r = publish(w, ["--publish"]);
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stderr, /SHA256SUMS does not list wb-linux-arm64/);
  assert.equal(readFileSync(w.log, "utf8"), "");
});

test("publish refuses a host binary whose --version is not the release's version, and accepts one that is", () => {
  const bad = publishWorld("1.2.3");
  hostBinary(bad, "echo wb 9.9.9");
  const r = publish(bad, ["--publish"]);
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stderr, /reports 'wb 9\.9\.9', not 'wb 1\.2\.3'/);
  assert.equal(readFileSync(bad.log, "utf8"), "");
  const ok = publishWorld("1.2.3");
  hostBinary(ok, "echo wb 1.2.3; echo core: release");
  assert.equal(publish(ok, ["--publish"]).status, 0);
});

test("publish --publish stops at the first failing step and says nothing was published", () => {
  const w = publishWorld();
  script(join(w.bin, "git"), `echo "git $*" >> "${w.log}"\ncase "$*" in *"push origin HEAD:main"*) exit 1 ;; esac\nexit 0`);
  const r = publish(w, ["--publish"]);
  assert.notEqual(r.status, 0);
  assert.doesNotMatch(r.stdout, /^published /m);
  const calls = readFileSync(w.log, "utf8");
  assert.ok(!/tag wb-v1\.2\.3|release create/.test(calls), calls);
});

test("assemble points the artifact page's SETUP.md at the tree's root, and counts every link out of the tree", () => {
  const guide = tmp();
  writeFileSync(join(guide, "SETUP.md"), "router\n");
  writeFileSync(join(guide, "start.md"), "start\n");
  mkdirSync(join(guide, "places"));
  writeFileSync(join(guide, "places/artifact.md"), "`guide/SETUP.md` will not send you here.\n");
  const out = join(tmp(), "stage");
  const r = spawnSync("bash", [join(dir, "assemble.sh"), out], { encoding: "utf8", env: { ...process.env, GUIDE_DIR: guide, WB_VERSION: "1.2.3" } });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(readFileSync(join(out, "guide/places/artifact.md"), "utf8"), "`SETUP.md` will not send you here.\n");
  // every relative link in the references that leaves the tree is counted: links, not lines, and packages/ too
  let broken = 0;
  for (const f of readdirSync(join(out, "reference"))) {
    const text = readFileSync(join(out, "reference", f), "utf8");
    for (const m of text.matchAll(/\]\(([A-Za-z0-9_.][A-Za-z0-9_./-]*)(?:#[^)]*)?\)/g)) {
      if (!existsSync(join(out, "reference", m[1]))) broken++;
    }
  }
  const said = /(\d+) link\(s\) still point outside/.exec(r.stderr);
  assert.equal(said ? Number(said[1]) : 0, broken, r.stderr);
});

test("assemble tells a reader of SETUP.md where every path is fetched from and lists the skeleton's files", () => {
  const guide = tmp();
  writeFileSync(join(guide, "SETUP.md"), "# wb: build a workbench\n\nA workbench is one page.\n\n    First: guide/places/shell.md\n");
  writeFileSync(join(guide, "start.md"), "start\n");
  mkdirSync(join(guide, "skeleton/packages/starter"), { recursive: true });
  writeFileSync(join(guide, "skeleton/program.bench"), "x\n");
  writeFileSync(join(guide, "skeleton/packages/starter/starter.bench"), "y\n");
  const out = join(tmp(), "stage");
  const r = spawnSync("bash", [join(dir, "assemble.sh"), out], {
    encoding: "utf8",
    env: { ...process.env, GUIDE_DIR: guide, WB_VERSION: "1.2.3" },
  });
  assert.equal(r.status, 0, r.stderr);
  const setup = readFileSync(join(out, "SETUP.md"), "utf8");
  const lines = setup.split("\n");
  // after the opening paragraph, before the router
  const at = lines.findIndex((l) => l.includes("https://raw.githubusercontent.com/bensyverson/wb/v1.2.3/<path>"));
  assert.ok(at > 2 && at < lines.findIndex((l) => l.includes("First:")), setup);
  assert.match(setup, /`guide\/skeleton\/` is these files: `program\.bench`, `packages\/starter\/starter\.bench`\./);
});

test("install.sh works where the system temp folder is refused, and leaves nothing beside wb", () => {
  const r = install(stage(), { base: release("wb-darwin-arm64"), sandboxedTemp: true });
  assert.equal(r.status, 0, r.stderr);
  assert.ok(existsSync(r.installed));
  assert.deepEqual(readdirSync(join(r.home, ".local/bin")), ["wb"]);
});
