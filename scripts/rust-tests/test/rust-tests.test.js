// The Rust test runner: it reads cargo's build messages into test binaries, runs every binary at once in its package's
// folder, counts each one's results and fails when any binary fails.
import { test } from "node:test";
import assert from "node:assert/strict";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { binariesOf, countsOf, droppedTests, longestFirst, runAll, runPhased, summary } from "../rust-tests.js";

/** One cargo `compiler-artifact` message. @param {Record<string, unknown>} over */
function artifact(over) {
  return JSON.stringify({
    reason: "compiler-artifact",
    manifest_path: "/repo/crates/wb-core/Cargo.toml",
    target: { name: "it", kind: ["test"] },
    profile: { test: true },
    executable: "/repo/target/debug/deps/it-abc",
    ...over,
  });
}

test("binariesOf keeps each test executable with its package folder and a readable name", () => {
  const lines = [
    artifact({}),
    artifact({
      manifest_path: "/repo/crates/wb-run/Cargo.toml",
      target: { name: "wb_run", kind: ["lib"] },
      executable: "/repo/target/debug/deps/wb_run-def",
    }),
    "",
  ].join("\n");
  assert.deepEqual(binariesOf(lines), [
    { exe: "/repo/target/debug/deps/it-abc", dir: "/repo/crates/wb-core", name: "wb-core it" },
    { exe: "/repo/target/debug/deps/wb_run-def", dir: "/repo/crates/wb-run", name: "wb-run wb_run" },
  ]);
});

test("binariesOf drops artifacts that are not test executables and lines that are not artifacts", () => {
  const lines = [
    artifact({ profile: { test: false } }),
    artifact({ executable: null }),
    JSON.stringify({ reason: "build-finished", success: true }),
    JSON.stringify({ reason: "compiler-message", message: {} }),
  ].join("\n");
  assert.deepEqual(binariesOf(lines), []);
});

test("countsOf sums every result line a binary prints", () => {
  const out = [
    "running 3 tests",
    "test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s",
    "test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.20s",
  ].join("\n");
  assert.deepEqual(countsOf(out), { passed: 5, failed: 1, ignored: 1 });
  assert.deepEqual(countsOf("no tests here"), { passed: 0, failed: 0, ignored: 0 });
});

/** A folder of fake test binaries: each prints its cwd and a result line, and exits with `code`. */
function fakes() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "rust-tests-")));
  /** @param {string} name @param {number} code @param {number} sleep */
  const make = (name, code, sleep) => {
    const dir = join(root, name);
    mkdirSync(dir);
    const exe = join(dir, "bin.sh");
    const result =
      code === 0
        ? "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
        : "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out";
    writeFileSync(exe, `#!/bin/sh\nsleep ${sleep}\necho "cwd $(pwd)"\necho "args $*"\necho "${result}"\nexit ${code}\n`);
    chmodSync(exe, 0o755);
    return { exe, dir, name };
  };
  return { root, make };
}

test("runAll runs each binary in its own folder with the passed arguments, all at once", async () => {
  const { make } = fakes();
  const bins = [make("a", 0, 0.4), make("b", 0, 0.4), make("c", 0, 0.4)];
  const results = await runAll(bins, { jobs: 3, args: ["-q"] });
  // Overlap, not elapsed time: a loaded machine stretches every run, but runs that started together and
  // ended together overlapped whatever the load.
  const last = Math.max(...results.map((r) => r.start));
  const first = Math.min(...results.map((r) => r.end));
  assert.ok(last < first, `three 0.4 s binaries did not overlap (stamps: ${results.map((r) => [r.start, r.end])})`);
  for (const [i, r] of results.entries()) {
    assert.equal(r.bin, bins[i]);
    assert.equal(r.code, 0);
    assert.match(r.output, new RegExp(`cwd ${bins[i].dir}\n`));
    assert.match(r.output, /args -q\n/);
    assert.deepEqual(r.counts, { passed: 2, failed: 0, ignored: 0 });
    assert.ok(r.seconds >= 0.3, `seconds ${r.seconds}`);
  }
});

test("runAll keeps to its job count", async () => {
  const { make } = fakes();
  const bins = [make("a", 0, 0.3), make("b", 0, 0.3), make("c", 0, 0.3)];
  const started = Date.now();
  await runAll(bins, { jobs: 1, args: [] });
  assert.ok(Date.now() - started >= 850, "three binaries ran at once under --jobs 1");
});

test("a binary that fails, or cannot start, is a failed result with its output", async () => {
  const { make } = fakes();
  const bins = [make("ok", 0, 0), make("bad", 101, 0), { exe: "/nonexistent/bin", dir: "/", name: "gone" }];
  const results = await runAll(bins, { jobs: 3, args: [] });
  assert.deepEqual(
    results.map((r) => r.code === 0),
    [true, false, false],
  );
  assert.match(results[1].output, /test result: FAILED/);
  assert.match(results[2].output, /\/nonexistent\/bin/);
});

test("summary prints one line when every binary passes, and each failing binary's output when one fails", async () => {
  const { make } = fakes();
  const pass = await runAll([make("a", 0, 0), make("b", 0, 0.1)], { jobs: 2, args: [] });
  const { make: again } = fakes();
  const good = summary(pass, 1.5, 1);
  assert.equal(good.ok, true);
  assert.match(good.text, /^rust: 2 binaries, 4 passed, 0 failed, 0 ignored in 1\.5s; slowest: b \d\.\ds\n$/);

  const mixed = await runAll([again("a", 0, 0), again("bad", 101, 0)], { jobs: 2, args: [] });
  const bad = summary(mixed, 2, 1);
  assert.equal(bad.ok, false);
  assert.match(bad.text, /---- bad \(exit 101\) ----\n/);
  assert.match(bad.text, /test result: FAILED/);
  assert.doesNotMatch(bad.text, /---- a /);
  assert.match(bad.text, /3 passed, 1 failed/);
  assert.match(bad.text, /failed: bad\n/);
});

test("runPhased runs every binary at once without its timed_ tests, then each binary's timed_ tests alone", async () => {
  const { make } = fakes();
  const bins = [make("a", 0, 0.3), make("b", 0, 0.3)];
  const started = Date.now();
  const results = await runPhased(bins, 2);
  assert.ok(Date.now() - started >= 850, "the timed_ phase ran its binaries at once");
  assert.deepEqual(
    results.map((r) => [r.bin.name, r.output.match(/args (.*)\n/)?.[1]]),
    [
      ["a", "-q --skip timed_"],
      ["b", "-q --skip timed_"],
      ["a", "-q timed_"],
      ["b", "-q timed_"],
    ],
  );
  assert.match(summary(results, 1, 1).text, /^rust: 2 binaries, 8 passed/);
});

test("runPhased passes extra arguments (the prerelease run's --ignored and skips) to both phases", async () => {
  const { make } = fakes();
  const results = await runPhased([make("a", 0, 0)], 1, ["--ignored", "--skip", "red_depth"]);
  assert.deepEqual(
    results.map((r) => r.output.match(/args (.*)\n/)?.[1]),
    ["-q --ignored --skip red_depth --skip timed_", "-q --ignored --skip red_depth timed_"],
  );
});

test("a prerelease run that passed fewer tests than the sources ignore as prerelease dropped some", () => {
  const bin = { exe: "x", dir: "/", name: "a b" };
  const ran = (/** @type {number} */ passed) => [
    { bin, code: 0, output: "", counts: { passed, failed: 0, ignored: 0 }, seconds: 1, start: 0, end: 1 },
  ];
  assert.equal(droppedTests(ran(60), 60), "");
  assert.equal(droppedTests(ran(61), 60), "");
  assert.match(droppedTests(ran(59), 60), /59 tests passed but 60 are ignored as prerelease/);
});

test("a binary that runs past its time limit is killed with its children and reported as timed out", async () => {
  const { root, make } = fakes();
  const hung = make("hung", 0, 0);
  const pidFile = join(root, "child.pid");
  writeFileSync(hung.exe, `#!/bin/sh\nsleep 300 &\necho $! > ${pidFile}\nsleep 300\n`);
  const fine = make("fine", 0, 0);
  const started = Date.now();
  const results = await runAll([hung, fine], { jobs: 2, args: [], timeoutSeconds: 1 });
  assert.ok(Date.now() - started < 20_000, "the hung binary was not cut off");
  assert.equal(results[0].code, 124);
  assert.match(results[0].output, /timed out: hung after 1 s/);
  assert.equal(results[1].code, 0, "a binary that ends in time is untouched");
  const pid = Number(readFileSync(pidFile, "utf8"));
  await new Promise((r) => setTimeout(r, 300));
  assert.throws(() => process.kill(pid, 0), /ESRCH/, "the child kept running");
  const done = summary(results, 1, 3);
  assert.equal(done.ok, false);
  assert.match(done.text, /timed out: hung/);
});

test("a prerelease run whose binary failed does not also claim a test was dropped", () => {
  const bin = { exe: "x", dir: "/", name: "a b" };
  const failed = [
    { bin, code: 124, output: "", counts: { passed: 0, failed: 0, ignored: 0 }, seconds: 1, start: 0, end: 1 },
  ];
  assert.equal(droppedTests(failed, 60), "");
});

test("a run of no binaries is a failure: a gate that ran nothing must not pass", () => {
  const none = summary([], 0, 3);
  assert.equal(none.ok, false);
  assert.match(none.text, /no test binaries/);
});

test("longestFirst starts the binaries known to be long first and keeps every other in cargo's order", () => {
  const bin = (/** @type {string} */ name) => ({ exe: name, dir: "/", name });
  const names = longestFirst(["a it", "bench-export it", "b it", "wb-cli it", "wb-cli wb"].map(bin)).map((b) => b.name);
  assert.deepEqual(names, ["wb-cli it", "bench-export it", "a it", "b it", "wb-cli wb"]);
});
