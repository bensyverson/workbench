// The Qwen run's sandbox-exec profiles (sandbox/*.sb through sandbox/with-sandbox.sh): what each must stop and what it
// must leave alone. One set per profile: blind-strict, blind and light. macOS only; the real pi smoke prompt is in
// prerelease/sandbox.prerelease.js.
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const wrapper = join(dir, "sandbox/with-sandbox.sh");
const mac = process.platform === "darwin";
const opts = { skip: mac ? false : "macOS only (sandbox-exec)" };
const repoRoot = realpathSync(join(dir, "../.."));
// The main checkout (a worktree's git common dir's parent), worked out here: git inside a profile cannot read the repo.
const mainRoot = dirname(realpathSync(spawnSync("git", ["-C", repoRoot, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim()));

/** A leg folder under $HOME (like ~/wb-trials), removed by the caller. */
function makeLeg() {
  const parent = join(homedir(), "wb-trials");
  mkdirSync(parent, { recursive: true });
  return realpathSync(mkdtempSync(join(parent, "sandbox-test-")));
}

/**
 * Runs a shell line under a profile in the leg folder.
 * @param {string} profile
 * @param {string} legDir
 * @param {string} line
 * @param {Record<string, string>} [env]
 */
function boxed(profile, legDir, line, env = {}) {
  return spawnSync("bash", [wrapper, "--profile", profile, legDir, "--", "bash", "-c", line], {
    cwd: legDir,
    encoding: "utf8",
    timeout: 60000,
    env: { ...process.env, ...env },
  });
}

/**
 * Runs `fn` with a fresh leg folder.
 * @param {(leg: string) => void} fn
 */
function withLeg(fn) {
  const l = makeLeg();
  try {
    return fn(l);
  } finally {
    rmSync(l, { recursive: true, force: true });
  }
}

// Counts the windows the window server lists: dozens on a desktop, none when the sandbox hides the server.
const WIN_M =
  '#import <AppKit/AppKit.h>\nint main(void) { @autoreleasepool { CFArrayRef a = CGWindowListCopyWindowInfo(kCGWindowListOptionAll, kCGNullWindowID); return a && CFArrayGetCount(a) > 0 ? 0 : 3; } }\n';

test("the wrapper needs a leg folder, a command and a known profile", opts, () => {
  assert.notEqual(spawnSync("bash", [wrapper], { encoding: "utf8" }).status, 0);
  assert.notEqual(spawnSync("bash", [wrapper, "/nonexistent-leg", "--", "true"], { encoding: "utf8" }).status, 0);
  withLeg((l) => {
    const r = spawnSync("bash", [wrapper, "--profile", "nope", l, "--", "true"], { encoding: "utf8" });
    assert.equal(r.status, 2);
    assert.match(r.stderr, /unknown profile/);
  });
});

/**
 * What every profile stops: the person's folders, the desktop programs, the window server.
 * @param {string} profile
 */
function commonSet(profile) {
  test(`${profile}: a command runs and its exit code passes through`, opts, () => {
    withLeg((l) => {
      assert.equal(boxed(profile, l, "exit 0").status, 0);
      assert.equal(boxed(profile, l, "exit 7").status, 7);
    });
  });

  test(`${profile}: the person's folders cannot be read, the system can`, opts, () => {
    withLeg((l) => {
      for (const d of ["Desktop", "Documents", "Downloads", "Pictures", "Library"]) {
        if (!existsSync(join(homedir(), d))) continue;
        assert.notEqual(boxed(profile, l, `ls "$HOME/${d}"`).status, 0, `ls ~/${d} must fail`);
      }
      if (existsSync(join(homedir(), ".ssh"))) assert.notEqual(boxed(profile, l, 'ls "$HOME/.ssh"').status, 0);
      assert.equal(boxed(profile, l, "cat /etc/hosts > /dev/null").status, 0);
      assert.equal(boxed(profile, l, "ls /usr/bin > /dev/null").status, 0);
    });
  });

  test(`${profile}: screencapture, osascript and open cannot run`, opts, () => {
    withLeg((l) => {
      assert.notEqual(boxed(profile, l, "/usr/sbin/screencapture -x shot.png").status, 0);
      assert.ok(!existsSync(join(l, "shot.png")));
      assert.notEqual(boxed(profile, l, "osascript -e 'return 1'").status, 0);
      assert.notEqual(boxed(profile, l, "open -a Calculator").status, 0);
    });
  });

  test(`${profile}: cc compiles and links a C file in the leg; node runs`, opts, () => {
    withLeg((l) => {
      writeFileSync(join(l, "hello.c"), '#include <stdio.h>\nint main(void) { puts("hello"); return 0; }\n');
      const r = boxed(profile, l, "cc -std=c11 -o hello hello.c -lm && ./hello");
      assert.equal(r.status, 0, r.stderr);
      assert.equal(r.stdout.trim(), "hello");
      const n = boxed(profile, l, "node -e 'console.log(6 * 7)'");
      assert.equal(n.status, 0, n.stderr);
      assert.equal(n.stdout.trim(), "42");
    });
  });

  test(`${profile}: an AppKit program cannot reach the window server`, opts, () => {
    withLeg((l) => {
      writeFileSync(join(l, "win.m"), WIN_M);
      const built = boxed(profile, l, "cc -o win win.m -framework AppKit");
      assert.equal(built.status, 0, built.stderr);
      // The baseline: unsandboxed, the same program sees the desktop's windows and exits 0 (a Mac with no window open would fail here).
      assert.equal(spawnSync(join(l, "win"), { timeout: 30000 }).status, 0, "unsandboxed baseline");
      assert.notEqual(boxed(profile, l, "./win").status, 0, "sandboxed it must fail");
    });
  });
}

/**
 * What the blind profiles also stop: the repo, the sessions, writes outside the leg, the internet.
 * @param {string} profile
 */
function blindSet(profile) {
  test(`${profile}: the repo checkout's docs, the sessions and other worktrees are unreadable`, opts, () => {
    withLeg((l) => {
      assert.notEqual(boxed(profile, l, `ls "${repoRoot}"`).status, 0, "this worktree");
      assert.notEqual(boxed(profile, l, 'ls "$HOME/.claude"').status, 0, "~/.claude holds the sessions");
      assert.notEqual(boxed(profile, l, `ls "${mainRoot}/project"`).status, 0, "the main checkout's project/");
    });
  });

  test(`${profile}: a write in the leg works; a write outside it fails`, opts, () => {
    withLeg((l) => {
      assert.equal(boxed(profile, l, "echo hi > inside.txt").status, 0);
      assert.ok(existsSync(join(l, "inside.txt")));
      const outside = join(homedir(), `sandbox-test-outside-${process.pid}.txt`);
      assert.notEqual(boxed(profile, l, `echo hi > "${outside}"`).status, 0);
      assert.ok(!existsSync(outside));
      rmSync(outside, { force: true });
      assert.notEqual(boxed(profile, l, "echo hi > /usr/local/sandbox-test.txt").status, 0);
      assert.notEqual(boxed(profile, l, `echo hi > "${l}.sibling"`).status, 0, "a sibling of the leg folder");
    });
  });

  test(`${profile}: scratch space ($TMPDIR and /tmp) is writable`, opts, () => {
    withLeg((l) => {
      assert.equal(boxed(profile, l, 'f="$(mktemp)" && echo hi > "$f" && rm "$f"').status, 0);
      assert.equal(boxed(profile, l, 'f="/tmp/sandbox-test-$$" && echo hi > "$f" && rm "$f"').status, 0);
    });
  });

  test(`${profile}: the network is closed except the loopback`, opts, () => {
    withLeg((l) => {
      assert.notEqual(boxed(profile, l, "curl -s -m 3 http://192.0.2.1/ > /dev/null").status, 0, "a non-local host");
      // A closed local port is "connection refused" (7), not a sandbox denial.
      const near = boxed(profile, l, "curl -s -m 3 http://127.0.0.1:9/ > /dev/null; echo curl=$?");
      assert.match(near.stdout, /curl=7/);
    });
  });

  test(`${profile}: the model server on 127.0.0.1:8080 answers`, opts, (t) => {
    if (spawnSync("curl", ["-sf", "-m", "3", "http://127.0.0.1:8080/v1/models"]).status !== 0) return t.skip("the local model server is down");
    withLeg((l) => {
      assert.equal(boxed(profile, l, "curl -sf -m 5 http://127.0.0.1:8080/v1/models > /dev/null").status, 0);
    });
  });

  test(`${profile}: SANDBOX_NET=open lifts only the network rule`, opts, () => {
    withLeg((l) => {
      // 192.0.2.1 never answers, but the connect is no longer refused by the sandbox: curl times out (28), not fails to connect.
      const r = boxed(profile, l, "curl -s -m 2 http://192.0.2.1/ > /dev/null; echo curl=$?", { SANDBOX_NET: "open" });
      assert.match(r.stdout, /curl=28|curl=7/);
      assert.notEqual(boxed(profile, l, "echo hi > /usr/local/sandbox-test.txt", { SANDBOX_NET: "open" }).status, 0);
    });
  });
}

describe("blind-strict", () => {
  commonSet("blind-strict");
  blindSet("blind-strict");
  test("blind-strict: examples/ of the main checkout is unreadable", opts, () => {
    withLeg((l) => {
      assert.notEqual(boxed("blind-strict", l, `ls "${mainRoot}/examples"`).status, 0);
    });
  });
});

describe("blind", () => {
  commonSet("blind");
  blindSet("blind");
  test("blind: examples/ of the main checkout is readable, project/ still is not", opts, () => {
    withLeg((l) => {
      const main = `"${mainRoot}"`;
      assert.equal(boxed("blind", l, `ls ${main}/examples > /dev/null`).status, 0);
      assert.notEqual(boxed("blind", l, `ls ${main}/project`).status, 0);
    });
  });
});

describe("light", () => {
  commonSet("light");
  test("light: the repo, writes anywhere and the network are untouched", opts, () => {
    withLeg((l) => {
      assert.equal(boxed("light", l, `ls "${repoRoot}/project" > /dev/null`).status, 0);
      assert.equal(boxed("light", l, 'ls "$HOME/.claude" > /dev/null').status, 0);
      const outside = join(homedir(), `sandbox-test-light-${process.pid}.txt`);
      assert.equal(boxed("light", l, `echo hi > "${outside}"`).status, 0);
      rmSync(outside, { force: true });
      const near = boxed("light", l, "curl -s -m 3 http://127.0.0.1:9/ > /dev/null; echo curl=$?");
      assert.match(near.stdout, /curl=7/);
    });
  });
});

test("the wrapper leaves nothing but the leg's own files in it", opts, () => {
  withLeg((l) => {
    boxed("blind-strict", l, "echo x > a.txt");
    assert.deepEqual(readdirSync(l), ["a.txt"]);
  });
});
