// scripts/pkg/vendor.js, driven as a binary: it copies a package, records where it came from, and never overwrites.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, rmSync, realpathSync, cpSync, symlinkSync, linkSync, lstatSync, existsSync, chmodSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir, homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkPackage, MANIFEST_PATH } from "../../../kit/package/index.js";
import { KIT_VERSION } from "../../../kit/define/version.js";
import { readPackageDir } from "../dir.js";

const VENDOR = fileURLToPath(new URL("../vendor.js", import.meta.url));
const GROTESK = fileURLToPath(new URL("../../../examples/gallery/grotesk/grotesk", import.meta.url));
const LINKED = fileURLToPath(new URL("../../../examples/gallery/designed-camera/lensbench", import.meta.url));
const scratch = realpathSync(mkdtempSync(join(tmpdir(), "iaw7uQ-vendor-")));
after(() => rmSync(scratch, { recursive: true, force: true }));

const run = (/** @type {string[]} */ args, cwd = scratch) => spawnSync("node", [VENDOR, ...args], { encoding: "utf8", cwd });
const manifestAt = (/** @type {string} */ dir) => JSON.parse(readFileSync(join(dir, MANIFEST_PATH), "utf8"));
/** A copy of grotesk to tamper with. @param {string} name */
const copy = (name) => { const dir = join(scratch, name); cpSync(GROTESK, dir, { recursive: true }); return dir; };
/** Every path under `dir`, dotfiles included. @param {string} dir */
const listing = (dir) => /** @type {string[]} */ (readdirSync(dir, { recursive: true })).map(String).sort();

test("vendor copies a package unchanged and appends one origin entry named for the folder", async () => {
  const to = join(scratch, "deep", "er", "grotesk");
  const r = run([GROTESK, to]);
  assert.equal(r.status, 0, r.stderr);
  const from = readPackageDir(GROTESK);
  const got = readPackageDir(to);
  assert.deepEqual(Object.keys(got), Object.keys(from));
  for (const p of Object.keys(from)) if (p !== MANIFEST_PATH) assert.deepEqual(got[p], from[p], p);
  const { origin, ...rest } = manifestAt(to);
  assert.deepEqual(rest, manifestAt(GROTESK));
  assert.equal(origin.length, 1);
  assert.equal(origin[0].source, "grotesk");
  assert.deepEqual((await checkPackage(got, { kitVersion: KIT_VERSION })).diagnostics, []);
  assert.match(r.stdout, /origin.*grotesk 0\.3\.0.*from "grotesk"/);
  assert.ok(!readFileSync(join(to, MANIFEST_PATH), "utf8").includes(homedir()));
});

test("vendor again appends nothing and copies the manifest byte for byte", () => {
  const first = join(scratch, "once");
  run([GROTESK, first]);
  const r = run([first, join(scratch, "twice"), "--source", "elsewhere"]);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(readFileSync(join(scratch, "twice", MANIFEST_PATH), "utf8"), readFileSync(join(first, MANIFEST_PATH), "utf8"));
  assert.match(r.stdout, /already matches its last origin entry/);
  assert.match(r.stdout, /--source was not recorded/);
});

test("--source is recorded as given", () => {
  const to = join(scratch, "sourced");
  assert.equal(run([GROTESK, to, "--source", "https://example.org/grotesk.wb.json"]).status, 0);
  assert.equal(manifestAt(to).origin[0].source, "https://example.org/grotesk.wb.json");
});

test("a package that is a symbolic link is copied as real files", () => {
  const to = join(scratch, "linked");
  const r = run([LINKED, to]);
  assert.equal(r.status, 0, r.stderr);
  assert.ok(lstatSync(to).isDirectory());
  for (const p of listing(to)) assert.ok(!lstatSync(join(to, p)).isSymbolicLink(), p);
  assert.ok(existsSync(join(to, "glasses.csv")));
  assert.equal(manifestAt(to).origin[0].source, "lensbench");
  assert.ok(!manifestAt(LINKED).origin, "the source is untouched");
});

test("an empty destination folder is used", () => {
  const to = join(scratch, "emptyto");
  mkdirSync(to);
  assert.equal(run([GROTESK, to]).status, 0);
  assert.ok(existsSync(join(to, MANIFEST_PATH)));
});

test("vendor writes nothing over a folder with anything in it, a file, or a link: exit 3 with a remedy", () => {
  const full = join(scratch, "full");
  mkdirSync(full);
  writeFileSync(join(full, ".keep"), "mine");
  const file = join(scratch, "afile");
  writeFileSync(file, "mine");
  mkdirSync(join(scratch, "target"));
  const link = join(scratch, "alink");
  symlinkSync(join(scratch, "target"), link);
  const dangling = join(scratch, "dangling");
  symlinkSync(join(scratch, "nowhere"), dangling);
  for (const to of [full, file, link, dangling, join(file, "below")]) {
    const r = run([GROTESK, to]);
    assert.equal(r.status, 3, `${to}: ${r.stderr}`);
    assert.match(r.stderr, /give a folder that does not exist/, to);
  }
  assert.deepEqual(listing(full), [".keep"]);
  assert.equal(readFileSync(file, "utf8"), "mine");
  assert.deepEqual(listing(join(scratch, "target")), []);
  assert.ok(!existsSync(join(scratch, "nowhere")));
});

test("vendor refuses a destination inside the source, also through a link: exit 2, nothing written", () => {
  const from = copy("self");
  const before = listing(from);
  symlinkSync(from, join(scratch, "selflink"));
  for (const to of [join(from, "inner"), join(scratch, "selflink", "inner")]) {
    const r = run([from, to]);
    assert.equal(r.status, 2, r.stderr);
    assert.match(r.stderr, /inside/);
  }
  assert.deepEqual(listing(from), before);
});

test("a source whose hashes are stale is refused, exit 4, with a fix, and nothing is written", () => {
  const from = copy("stale");
  writeFileSync(join(from, "consts.js"), "export const changed = 1;\n");
  const to = join(scratch, "staleto");
  const r = run([from, to]);
  assert.equal(r.status, 4);
  assert.match(r.stderr, /K006/);
  assert.match(r.stderr, /fix: .*hash\.js/);
  assert.ok(!existsSync(to));
});

test("a source that is no package is exit 4", () => {
  mkdirSync(join(scratch, "nothing"));
  for (const from of [join(scratch, "nothing"), join(scratch, "absent")]) {
    const r = run([from, join(scratch, "never")]);
    assert.equal(r.status, 4);
    assert.match(r.stderr, /wb-package\.json|does not exist/);
  }
  assert.ok(!existsSync(join(scratch, "never")));
});

test("--mine removes the last entry, rewrites only the manifest, and keeps its other content", () => {
  const to = join(scratch, "tomine");
  run([GROTESK, to]);
  writeFileSync(join(to, "consts.js"), "export const unhashed = 1;\n");
  writeFileSync(join(to, ".note"), "x");
  const others = listing(to).filter((p) => p !== MANIFEST_PATH && !p.includes("/")).map((p) => [p, lstatSync(join(to, p)).isFile() ? readFileSync(join(to, p), "utf8") : ""]);
  const r = run(["--mine", to]);
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(manifestAt(to), manifestAt(GROTESK));
  for (const [p, t] of others) if (t) assert.equal(readFileSync(join(to, p), "utf8"), t, p);
  assert.match(r.stdout, /removed.*grotesk 0\.3\.0.*from "grotesk"/);
});

test("--mine on a package with no origin changes nothing: exit 1", () => {
  const dir = copy("nomine");
  const before = readFileSync(join(dir, MANIFEST_PATH), "utf8");
  const r = run(["--mine", dir]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /no origin/);
  assert.equal(readFileSync(join(dir, MANIFEST_PATH), "utf8"), before);
});

test("--mine on a folder with no readable manifest is exit 4", () => {
  mkdirSync(join(scratch, "badmine"));
  writeFileSync(join(scratch, "badmine", MANIFEST_PATH), "{");
  for (const dir of ["badmine", "absent2"]) assert.equal(run(["--mine", dir]).status, 4, dir);
  assert.equal(readFileSync(join(scratch, "badmine", MANIFEST_PATH), "utf8"), "{");
});

test("a destination spelled with .. after a link is judged where it is written: nothing goes into a taken folder", () => {
  const base = join(scratch, "dotdot");
  mkdirSync(join(base, "elsewhere", "dir"), { recursive: true });
  mkdirSync(join(base, "out"));
  writeFileSync(join(base, "out", "mine.txt"), "mine");
  symlinkSync(join(base, "elsewhere", "dir"), join(base, "link"));
  const r = run([GROTESK, "link/../out"], base);
  assert.equal(r.status, 3, r.stdout + r.stderr);
  assert.deepEqual(listing(join(base, "out")), ["mine.txt"]);
  assert.deepEqual(listing(join(base, "elsewhere")), ["dir"]);
  assert.equal(run([GROTESK, "link/../free"], base).status, 0);
  assert.ok(existsSync(join(base, "free", MANIFEST_PATH)));
  assert.ok(!existsSync(join(base, "elsewhere", "free")));
  const mine = run(["--mine", "link/../free"], base);
  assert.equal(mine.status, 0, mine.stderr);
  assert.ok(!manifestAt(join(base, "free")).origin);
});

test("a link to an empty folder is a link with a trailing slash too", () => {
  mkdirSync(join(scratch, "slashtarget"));
  symlinkSync(join(scratch, "slashtarget"), join(scratch, "slashlink"));
  const r = run([GROTESK, "slashlink/"]);
  assert.equal(r.status, 3, r.stdout + r.stderr);
  assert.deepEqual(listing(join(scratch, "slashtarget")), []);
  assert.equal(run([GROTESK, "slashfree/"]).status, 0);
});

test("an empty argument is exit 2, and never means the current folder", () => {
  const here = join(scratch, "emptyarg");
  assert.equal(run([GROTESK, here]).status, 0);
  const before = readFileSync(join(here, MANIFEST_PATH), "utf8");
  for (const args of [["--mine", ""], ["", "x"], [GROTESK, ""]]) {
    const r = run(args, here);
    assert.equal(r.status, 2, JSON.stringify(args) + r.stderr);
  }
  assert.equal(readFileSync(join(here, MANIFEST_PATH), "utf8"), before);
});

test("--mine does not write through a manifest that is a link: exit 4, with a fix", () => {
  const dir = join(scratch, "linkedmanifest");
  run([GROTESK, dir]);
  const outside = join(scratch, "outside.json");
  cpSync(join(dir, MANIFEST_PATH), outside);
  rmSync(join(dir, MANIFEST_PATH));
  symlinkSync(outside, join(dir, MANIFEST_PATH));
  const before = readFileSync(outside, "utf8");
  const r = run(["--mine", dir]);
  assert.equal(r.status, 4, r.stdout);
  assert.match(r.stderr, /is a link[\s\S]*fix: /);
  assert.equal(readFileSync(outside, "utf8"), before);
});

test("a source folder whose name is no line of text is recorded as a local folder", () => {
  const from = copy("two\nlines");
  const to = join(scratch, "twolines-to");
  const r = run([from, to]);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(manifestAt(to).origin[0].source, "a local folder");
});

test("a source with a file that cannot be read is exit 4, and nothing is written", () => {
  const from = copy("unreadable");
  chmodSync(join(from, "consts.js"), 0);
  const to = join(scratch, "unreadable-to");
  const r = run([from, to]);
  chmodSync(join(from, "consts.js"), 0o644);
  assert.equal(r.status, 4, r.stderr);
  assert.match(r.stderr, /consts\.js[\s\S]*fix: /);
  assert.ok(!existsSync(to));
});

test("bare and --help are the primer, exit 0; a malformed invocation is exit 2", () => {
  for (const args of [[], ["--help"], ["-h"]]) {
    const r = run(args);
    assert.equal(r.status, 0, args.join(" "));
    assert.match(r.stdout, /vendor\.js <from> <to>/);
    assert.match(r.stdout, /--mine <dir>/);
  }
  for (const args of [["a"], ["a", "b", "c"], ["--mine"], ["--mine", "a", "b"], ["a", "b", "--source"], ["a", "b", "--source", " "], ["--mine", "a", "--source", "s"], ["a", "b", "--wat"], ["a", "b", "--source", "1", "--source", "2"]]) {
    const r = run(args);
    assert.equal(r.status, 2, args.join(" "));
    assert.match(r.stderr, /usage|error/);
  }
});

/** A character that could end, overwrite or reorder a terminal's line, the newline aside. */
const HIDDEN = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069]/;
const SLY = "theirs\u009b2J\u202egpj\u200f";

test("a source's C1 and bidi characters are spelled out when vendor and --mine print it, and recorded as given", () => {
  const to = join(scratch, "sly");
  const first = run([GROTESK, to, "--source", SLY]);
  assert.equal(first.status, 0, first.stderr);
  assert.equal(manifestAt(to).origin[0].source, SLY);
  const again = run([to, join(scratch, "sly-again")]);
  const mine = run(["--mine", join(scratch, "sly-again")]);
  for (const r of [first, again, mine]) {
    assert.equal(r.status, 0, r.stderr);
    assert.doesNotMatch(r.stdout, HIDDEN);
    assert.match(r.stdout, /theirs\\u009b2J\\u202egpj\\u200f/);
  }
});

test("a refusal that names a package's file spells out what is in its name", () => {
  const from = copy("slyfile");
  writeFileSync(join(from, "z\u001b[2J\u009b\u202e.txt"), "x");
  const r = run([from, join(scratch, "slyfile-to")]);
  assert.equal(r.status, 4, r.stdout);
  assert.doesNotMatch(r.stderr, HIDDEN);
  assert.match(r.stderr, /z\\u001b\[2J\\u009b\\u202e\.txt/);
  assert.match(r.stderr, /\n {2}fix: /);
});

test("--mine replaces the manifest in one step: the old file is not written into, its mode is kept and nothing is left beside it", () => {
  const dir = join(scratch, "atomic");
  run([GROTESK, dir]);
  const path = join(dir, MANIFEST_PATH);
  chmodSync(path, 0o660);
  const before = readFileSync(path, "utf8");
  const held = join(scratch, "atomic-held.json");
  linkSync(path, held);
  const names = listing(dir);
  const r = run(["--mine", dir]);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(readFileSync(held, "utf8"), before);
  assert.ok(!manifestAt(dir).origin);
  assert.equal(lstatSync(path).mode & 0o777, 0o660);
  assert.deepEqual(listing(dir), names);
});

test("--mine that cannot put a new manifest beside the old one leaves it as it was: exit 5", () => {
  const dir = join(scratch, "shut");
  run([GROTESK, dir]);
  const before = readFileSync(join(dir, MANIFEST_PATH), "utf8");
  const names = listing(dir);
  chmodSync(dir, 0o555);
  const r = run(["--mine", dir]);
  chmodSync(dir, 0o755);
  assert.equal(r.status, 5, r.stdout + r.stderr);
  assert.match(r.stderr, /fix: /);
  assert.equal(readFileSync(join(dir, MANIFEST_PATH), "utf8"), before);
  assert.deepEqual(listing(dir), names);
});

test("--mine leaves a manifest that may not be written as it was: exit 5", () => {
  const dir = join(scratch, "readonly");
  run([GROTESK, dir]);
  const path = join(dir, MANIFEST_PATH);
  const before = readFileSync(path, "utf8");
  chmodSync(path, 0o444);
  const r = run(["--mine", dir]);
  chmodSync(path, 0o644);
  assert.equal(r.status, 5, r.stdout + r.stderr);
  assert.equal(readFileSync(path, "utf8"), before);
});
