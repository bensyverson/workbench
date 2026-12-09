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
function stage(version = "1.2.3", extraEnv = {}) {
  const guide = tmp();
  writeFileSync(join(guide, "SETUP.md"), "router\n");
  writeFileSync(join(guide, "start.md"), "start\n");
  const out = join(tmp(), "stage");
  const r = spawnSync("bash", [join(dir, "assemble.sh"), out], {
    encoding: "utf8",
    env: { ...process.env, GUIDE_DIR: guide, WB_VERSION: version, ...extraEnv },
  });
  assert.equal(r.status, 0, r.stderr);
  return out;
}

/** A one-commit git checkout in a temp folder: the checkout a release is built from in the tests. */
function fixtureRepo() {
  const repo = tmp();
  const git = (/** @type {string[]} */ ...a) =>
    spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", ...a], { encoding: "utf8" });
  git("init", "-q");
  writeFileSync(join(repo, "a.txt"), "a\n");
  git("add", "-A");
  const c = git("commit", "-q", "-m", "one");
  assert.equal(c.status, 0, c.stderr);
  return { repo, head: git("rev-parse", "HEAD").stdout.trim() };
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
/** @param {string} st @param {{ uname?: string[], base?: string, args?: string[], extraEnv?: Record<string, string>, onPath?: string, sandboxedTemp?: boolean, sysctlArm64?: string }} [o] */
function install(st, { uname = ["Darwin", "arm64"], base, args = [], extraEnv = {}, onPath = "", sandboxedTemp = false, sysctlArm64 } = {}) {
  const home = tmp();
  const bin = tmp();
  script(join(bin, "uname"), `case "$1" in -s) echo ${uname[0]} ;; -m) echo ${uname[1]} ;; esac`);
  if (sysctlArm64 !== undefined) script(join(bin, "sysctl"), `[ "$2" = hw.optional.arm64 ] && echo ${sysctlArm64}; exit 0`);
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

const HEAD_SHA = "a".repeat(40);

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
  // The fake git answers the two questions publish.sh asks: what HEAD is, and which remote branches hold it.
  script(join(bin, "git"), `echo "git $*" >> "${log}"\ncase "$*" in *"rev-parse HEAD"*) echo ${HEAD_SHA} ;; *"branch -r --contains"*) [ -f "$0.unpushed" ] || echo "  origin/main" ;; esac\nexit 0`);
  writeFileSync(join(st, "COMMIT"), HEAD_SHA + "\n");
  writeFileSync(join(assets, "COMMIT"), HEAD_SHA + "\n");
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
  // a dry run may read (HEAD, the remote branches, the tree's status) and may never change anything
  assert.doesNotMatch(readFileSync(w.log, "utf8"), /^gh |git -C \S+ (push|tag|commit|fetch|add)/m, "a dry run called gh or a git that writes");
});

test("publish --publish runs the steps in order: clone, push the tree, tags, then the release", () => {
  const w = publishWorld();
  const r = publish(w, ["--publish"]);
  assert.equal(r.status, 0, r.stderr);
  const calls = readFileSync(w.log, "utf8").trim().split("\n");
  const at = (/** @type {RegExp} */ re) => calls.findIndex((c) => re.test(c));
  assert.ok(at(/status --porcelain/) === 0 && at(/branch -r --contains/) > 0 && at(/^gh repo clone example\/wb-test/) > at(/branch -r --contains/), calls.join("\n"));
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
  assert.doesNotMatch(readFileSync(w.log, "utf8"), /^gh |git -C \S+ (push|tag|commit|fetch|add)/m);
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

// homebrew.sh: the formula's urls and sums, the refusals, and the dry run / write / publish split.
const TAP_README = `# tap

\`\`\`bash
brew install example/tap/one
brew install example/tap/two
\`\`\`

| Formula | What it is |
|---|---|
| \`one\` | First. |
| \`two\` | Second. |

## Releasing
`;

/** A release folder with the sums, a tap folder (Formula/, README) and fake git/gh that log. */
/** @param {{ dropAsset?: string, existing?: boolean }} [o] */
function brewWorld({ dropAsset = "", existing = false } = {}) {
  const assets = tmp();
  /** @type {Record<string, string>} */
  const sums = {};
  const lines = [];
  for (const n of ["wb-darwin-arm64", "wb-darwin-x86_64", "wb-linux-x86_64", "wb-linux-arm64", "workbench.html"]) {
    sums[n] = sha(`content of ${n}\n`);
    if (n !== dropAsset) lines.push(`${sums[n]}  ${n}`);
  }
  writeFileSync(join(assets, "SHA256SUMS"), lines.join("\n") + "\n");
  const tap = tmp();
  mkdirSync(join(tap, "Formula"));
  writeFileSync(join(tap, "README.md"), TAP_README);
  if (existing) writeFileSync(join(tap, "Formula/wb.rb"), "class Wb < Formula\nend\n");
  const bin = tmp();
  const log = join(tmp(), "calls.log");
  writeFileSync(log, "");
  const state = tmp();
  script(join(bin, "gh"), `echo "gh $*" >> "${log}"`);
  script(
    join(bin, "git"),
    `echo "git $*" >> "${log}"\ncase "$*" in\n  *"status --porcelain"*) cat "${state}/dirty" 2>/dev/null ;;\n  *"branch --show-current"*) cat "${state}/branch" 2>/dev/null || echo main ;;\nesac\nexit 0`,
  );
  return { assets, sums, tap, bin, log, state };
}

/** @param {ReturnType<typeof brewWorld>} w @param {string[]} args */
function homebrew(w, args) {
  return spawnSync("bash", [join(dir, "homebrew.sh"), ...args, "--tap", w.tap, "--assets", w.assets], {
    encoding: "utf8",
    env: { PATH: `${w.bin}:${BASIC_PATH}`, TMPDIR: tmp() },
  });
}

test("homebrew writes a formula whose four urls and sums are the sums file's", () => {
  const w = brewWorld();
  const r = homebrew(w, ["1.2.3", "--write"]);
  assert.equal(r.status, 0, r.stderr);
  const f = readFileSync(join(w.tap, "Formula/wb.rb"), "utf8");
  assert.match(f, /^class Wb < Formula$/m);
  // brew audit --strict: the version comes from the url, and the description is under 80 characters
  assert.doesNotMatch(f, /^\s*version "/m);
  assert.ok((f.match(/^\s*desc "(.*)"$/m)?.[1] ?? "").length < 80, f);
  assert.match(f, /license "MIT"/);
  assert.match(f, /homepage "https:\/\/github\.com\/bensyverson\/wb"/);
  for (const [asset, nest] of [["wb-darwin-arm64", "on_macos"], ["wb-darwin-x86_64", "on_macos"], ["wb-linux-arm64", "on_linux"], ["wb-linux-x86_64", "on_linux"]]) {
    const re = new RegExp(`url "https://github\\.com/bensyverson/wb/releases/download/v1\\.2\\.3/${asset}"\\n\\s+sha256 "${w.sums[asset]}"`);
    assert.match(f, re, asset);
    assert.ok(f.indexOf(nest) < f.indexOf(`/${asset}"`), `${asset} is under ${nest}`);
  }
  assert.equal((f.match(/on_arm do/g) ?? []).length, 2);
  assert.equal((f.match(/on_intel do/g) ?? []).length, 2);
  assert.match(f, /bin\.install .* => "wb"/);
  assert.match(f, /assert_match "wb #\{version\}", shell_output\("#\{bin\}\/wb --version"\)/);
  assert.match(f, /"bench", "check"/);
  assert.equal(readFileSync(w.log, "utf8"), "", "--write ran git or gh");
});

test("homebrew refuses a SHA256SUMS that lacks an asset, and writes nothing", () => {
  const w = brewWorld({ dropAsset: "wb-linux-arm64" });
  const r = homebrew(w, ["1.2.3", "--write"]);
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stderr, /SHA256SUMS does not list wb-linux-arm64/);
  assert.ok(!existsSync(join(w.tap, "Formula/wb.rb")));
  assert.equal(readFileSync(join(w.tap, "README.md"), "utf8"), TAP_README);
});

test("homebrew dry run prints the diff and the git commands, changes nothing and runs no git", () => {
  const w = brewWorld();
  const r = homebrew(w, ["1.2.3"]);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /DRY RUN/);
  assert.ok(r.stdout.includes(`sha256 "${w.sums["wb-darwin-arm64"]}"`), r.stdout);
  assert.ok(r.stdout.includes("+brew install bensyverson/tap/wb"), r.stdout);
  assert.ok(r.stdout.includes('commit -m "Adds wb 1.2.3"'), r.stdout);
  assert.ok(r.stdout.includes("push origin main"), r.stdout);
  assert.ok(!existsSync(join(w.tap, "Formula/wb.rb")));
  assert.equal(readFileSync(join(w.tap, "README.md"), "utf8"), TAP_README);
  assert.equal(readFileSync(w.log, "utf8"), "");
});

test("homebrew adds the README install line and table row once, not twice", () => {
  const w = brewWorld();
  assert.equal(homebrew(w, ["1.2.3", "--write"]).status, 0);
  const once = readFileSync(join(w.tap, "README.md"), "utf8");
  const lines = once.split("\n");
  const install = lines.indexOf("brew install bensyverson/tap/wb");
  assert.equal(lines[install - 1], "brew install example/tap/two", "after the last install line");
  const row = lines.findIndex((l) => l.startsWith("| `wb` |"));
  assert.equal(lines[row - 1], "| `two` | Second. |", "after the last table row");
  assert.match(lines[row], /Prebuilt binaries for macOS and Linux, arm64 and x86-64\. \[Source\]\(https:\/\/github\.com\/bensyverson\/workbench\)/);
  // a second run is a bump: the formula is rewritten, the README is not
  const again = homebrew(w, ["1.2.4", "--write"]);
  assert.equal(again.status, 0, again.stderr);
  assert.equal(readFileSync(join(w.tap, "README.md"), "utf8"), once);
  assert.match(readFileSync(join(w.tap, "Formula/wb.rb"), "utf8"), /download\/v1\.2\.4\/wb-darwin-arm64"/);
});

test("homebrew names a bump differently from a first formula", () => {
  const w = brewWorld({ existing: true });
  const r = homebrew(w, ["1.2.3"]);
  assert.ok(r.stdout.includes('commit -m "Bumps wb to 1.2.3"'), r.stdout);
  assert.ok(!r.stdout.includes("+brew install"), "a bump leaves the README alone");
});

test("homebrew --publish refuses a dirty tap or one not on main, before writing", () => {
  const dirty = brewWorld();
  writeFileSync(join(dirty.state, "dirty"), " M README.md\n");
  const a = homebrew(dirty, ["1.2.3", "--publish"]);
  assert.equal(a.status, 1, a.stdout);
  assert.match(a.stderr, /uncommitted changes/);
  assert.ok(!existsSync(join(dirty.tap, "Formula/wb.rb")));
  assert.ok(!readFileSync(dirty.log, "utf8").includes("commit"));

  const off = brewWorld();
  writeFileSync(join(off.state, "branch"), "topic\n");
  const b = homebrew(off, ["1.2.3", "--publish"]);
  assert.equal(b.status, 1, b.stdout);
  assert.match(b.stderr, /not on main/);
  assert.ok(!existsSync(join(off.tap, "Formula/wb.rb")));
});

test("homebrew --publish writes, then adds, commits and pushes the tap in that order", () => {
  const w = brewWorld();
  const r = homebrew(w, ["1.2.3", "--publish"]);
  assert.equal(r.status, 0, r.stderr);
  assert.ok(existsSync(join(w.tap, "Formula/wb.rb")));
  const calls = readFileSync(w.log, "utf8").trim().split("\n");
  const at = (/** @type {RegExp} */ re) => calls.findIndex((c) => re.test(c));
  assert.ok(at(/ add Formula\/wb\.rb README\.md/) > at(/status --porcelain/));
  assert.ok(at(/commit -m Adds wb 1\.2\.3/) > at(/ add /));
  assert.ok(at(/push origin main/) > at(/commit/));
});

test("homebrew refuses a version written with a v", () => {
  const r = homebrew(brewWorld(), ["v1.2.3"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /without the v/);
});

test("install.sh under Rosetta (uname says x86_64 on Apple silicon) picks the arm64 build", () => {
  const st = stage();
  const r = install(st, { uname: ["Darwin", "x86_64"], args: ["--print-asset"], sysctlArm64: "1" });
  assert.equal(r.stdout.trim(), "wb-darwin-arm64", r.stderr);
  const intel = install(st, { uname: ["Darwin", "x86_64"], args: ["--print-asset"], sysctlArm64: "0" });
  assert.equal(intel.stdout.trim(), "wb-darwin-x86_64");
  const noKey = install(st, { uname: ["Darwin", "x86_64"], args: ["--print-asset"] });
  assert.equal(noKey.stdout.trim(), "wb-darwin-x86_64", "no sysctl (an Intel Mac) is Intel");
  const linux = install(st, { uname: ["Linux", "x86_64"], args: ["--print-asset"], sysctlArm64: "1" });
  assert.equal(linux.stdout.trim(), "wb-linux-x86_64", "only macOS asks sysctl");
});

test("install.sh --print-asset needs no HOME", () => {
  const st = stage();
  const bin = tmp();
  script(join(bin, "uname"), `case "$1" in -s) echo Linux ;; -m) echo x86_64 ;; esac`);
  const r = spawnSync("sh", [join(st, "install.sh"), "--print-asset"], { encoding: "utf8", env: { PATH: `${bin}:${BASIC_PATH}` } });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout.trim(), "wb-linux-x86_64");
  const real = spawnSync("sh", [join(st, "install.sh")], { encoding: "utf8", env: { PATH: `${bin}:${BASIC_PATH}`, WB_RELEASE_BASE: "file:///nonexistent" } });
  assert.notEqual(real.status, 0);
  assert.match(real.stderr, /HOME is not set/);
});

test("install.sh does nothing when a curl|sh pipe truncates it before its last line", () => {
  const st = stage();
  const lines = readFileSync(join(st, "install.sh"), "utf8").trimEnd().split("\n");
  assert.equal(lines.at(-1), 'main "$@"');
  const cut = join(tmp(), "install.sh");
  writeFileSync(cut, lines.slice(0, -1).join("\n") + "\n");
  const home = tmp();
  const t = spawnSync("sh", [cut], { encoding: "utf8", env: { PATH: BASIC_PATH, HOME: home, WB_RELEASE_BASE: `file://${release("wb-linux-x86_64")}` } });
  assert.equal(t.status, 0, t.stderr);
  assert.equal(t.stdout, "");
  assert.equal(existsSync(join(home, ".local")), false, "a truncated script ran something");
});

test("assemble records the commit it was run at, and publish refuses a stage or assets built from another commit", () => {
  // a fixture checkout, not this repo: the suite runs in a dirty dev tree, where the real COMMIT is `<sha>+dirty`
  const { repo, head } = fixtureRepo();
  const out = stage("1.2.3", { WB_SRC_REPO: repo });
  assert.equal(readFileSync(join(out, "COMMIT"), "utf8").trim(), head);

  const a = publishWorld();
  writeFileSync(join(a.st, "COMMIT"), "b".repeat(40) + "\n");
  const ra = publish(a, ["--publish"]);
  assert.equal(ra.status, 1);
  assert.match(ra.stderr, /stage was assembled from/);
  const b = publishWorld();
  writeFileSync(join(b.assets, "COMMIT"), "b".repeat(40) + "\n");
  const rb = publish(b, ["--publish"]);
  assert.equal(rb.status, 1);
  assert.match(rb.stderr, /assets were built from/);
  const c = publishWorld();
  spawnSync("rm", [join(c.assets, "COMMIT")]);
  assert.equal(publish(c, ["--publish"]).status, 1);
  for (const w of [a, b, c]) assert.doesNotMatch(readFileSync(w.log, "utf8"), /^gh |git -C \S+ (push|tag|commit)/m, "pushed before refusing");
});

test("publish refuses a HEAD that is not pushed, before cloning or pushing anything", () => {
  const w = publishWorld();
  writeFileSync(join(w.bin, "git.unpushed"), "");
  const r = publish(w, ["--publish"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /not pushed/);
  assert.doesNotMatch(readFileSync(w.log, "utf8"), /^gh |git -C \S+ (push|tag|commit)/m);
});

test("COMMIT is `<sha>+dirty` when the checkout has changes, for assemble.sh and the build's commit.sh alike", () => {
  const { repo, head } = fixtureRepo();
  const stamp = () => spawnSync("bash", [join(dir, "commit.sh"), repo], { encoding: "utf8" }).stdout.trim();
  assert.equal(stamp(), head);
  writeFileSync(join(repo, "a.txt"), "changed\n");
  assert.equal(stamp(), `${head}+dirty`);
  assert.equal(readFileSync(join(stage("1.2.3", { WB_SRC_REPO: repo }), "COMMIT"), "utf8").trim(), `${head}+dirty`);
  // reverting the change makes it clean again, which is why the stamp is taken at build time
  writeFileSync(join(repo, "a.txt"), "a\n");
  assert.equal(stamp(), head);
  writeFileSync(join(repo, "new.txt"), "untracked\n");
  assert.equal(stamp(), `${head}+dirty`, "an untracked file counts");
});

test("publish refuses a stage or assets built from a dirty tree, naming it", () => {
  for (const which of /** @type {const} */ (["st", "assets"])) {
    const w = publishWorld();
    writeFileSync(join(w[which], "COMMIT"), `${HEAD_SHA}+dirty\n`);
    const r = publish(w, ["--publish"]);
    assert.equal(r.status, 1);
    assert.match(r.stderr, /dirty tree/, which);
    assert.doesNotMatch(readFileSync(w.log, "utf8"), /^gh |git -C \S+ (push|tag|commit)/m);
  }
});

test("a dry run runs the commit and pushed checks too, as warnings a real run would refuse", () => {
  const w = publishWorld();
  writeFileSync(join(w.assets, "COMMIT"), "b".repeat(40) + "\n");
  writeFileSync(join(w.bin, "git.unpushed"), "");
  const r = publish(w, []);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /DRY RUN/);
  assert.match(r.stderr, /warning.*assets were built from/);
  assert.match(r.stderr, /warning.*not pushed/);
  assert.match(r.stderr, /local remote-tracking refs/, "the pushed check says it reads local refs, no fetch");
  const clean = publish(publishWorld(), []);
  assert.doesNotMatch(clean.stderr, /warning/);
});

test("the formula leaves version to Homebrew: its own GitHub-release url pattern reads it from the download path", () => {
  const w = brewWorld();
  homebrew(w, ["1.2.3", "--write"]);
  const f = readFileSync(join(w.tap, "Formula/wb.rb"), "utf8");
  // the pattern in Homebrew's Library/Homebrew/version.rb ("GitHub releases"); an explicit `version` would be redundant with it
  const pattern = /github\.com\/.+\/releases\/download\/(?:[rvV]_?)?(\d+(?:\.\d+)*)\//;
  for (const [, u] of f.matchAll(/url "([^"]+)"/g)) assert.equal(u.match(pattern)?.[1], "1.2.3", u);
});
