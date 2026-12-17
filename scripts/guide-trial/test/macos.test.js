// The macOS native tasks (tasks/<task>.native whose third line is `macos <program>`): the leg folder is what
// `wb export c --platform macos --program <program>` writes, plus a sample input; no wb/, no bin/, no Bench. A fake
// `claude` and a stub `wb` that can export stand in; the real build and run are in prerelease/macos.prerelease.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { decodePng, palette } from "../native/png.js";
import { samplePhoto } from "../native/gen-photo.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");

// The stub's export reads `export c <src> --platform macos --program <p> --out <dir>`, writes a README with a cc line.
const STUB = `#!/bin/sh
[ "$1" = export ] || { echo wb; exit 0; }
src="$3"; shift 3
while [ $# -gt 0 ]; do
  case "$1" in --out) out="$2";; --program) prog="$2";; --platform) plat="$2";; esac
  shift
done
[ "$plat" = macos ] || { echo "no platform"; exit 2; }
mkdir -p "$out"
printf 'build:\\n\\n  cc -std=c11 -o %s main.c %s.c -lm\\n' "$prog" "$prog" > "$out/README"
printf '/* wb_macos.h */\\n' > "$out/wb_macos.h"
printf '%s\\n' "$prog" > "$out/program.txt"
[ -n "$STUB_LEAK" ] && cp "$src" "$out/leak.bench"
exit 0
`;

function world() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-macos-")));
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), STUB);
  chmodSync(join(main, "target/release/wb"), 0o755);
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "claude"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(fake, "claude"), 0o755);
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: join(root, "trial") };
  delete env.ARM;
  delete env.WB_BIN;
  return { env, trial: join(root, "trial"), root };
}

const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env, extra = {}) =>
  spawnSync("bash", [join(dir, script), ...args], { env: { ...env, ...extra }, encoding: "utf8" });

const TASKS = /** @type {[string, string, string | null][]} */ ([
  ["photo-mac", "photo", "sample.png"],
  ["chip8-mac", "machine", "sample.ch8"],
  ["reaction-mac", "dish", null],
  ["loan-mac", "first", null],
]);

for (const [task, program, sample] of TASKS) {
  test(`${task}: setup exports the macOS folder for ${program} with its sample and nothing else`, () => {
    const w = world();
    const s = sh("setup.sh", [task, "sonnet"], w.env);
    assert.equal(s.status, 0, s.stdout + s.stderr);
    const leg = join(w.trial, `${task}-sonnet`);
    assert.equal(readFileSync(join(leg, "program.txt"), "utf8").trim(), program);
    assert.ok(existsSync(join(leg, "README")));
    for (const absent of ["wb", "bin", "main.c"]) assert.ok(!existsSync(join(leg, absent)), `${absent} must not be in the leg`);
    for (const f of ["sample.png", "sample.ch8"]) assert.equal(existsSync(join(leg, f)), f === sample, f);
    const run = `${leg}.run`;
    assert.equal(readFileSync(`${run}/deliverable.txt`, "utf8").trim(), "native");
    assert.equal(readFileSync(`${run}/native.txt`, "utf8").trim(), task);
  });

  test(`${task}: the prompt asks for main.c and names no seam, helper or flag`, () => {
    const w = world();
    assert.equal(sh("setup.sh", [task, "sonnet"], w.env).status, 0);
    assert.equal(sh("run.sh", [task, "sonnet"], w.env).status, 0);
    const prompt = readFileSync(`${join(w.trial, `${task}-sonnet`)}.run/prompt.txt`, "utf8");
    assert.match(prompt, /Write `main\.c`/);
    assert.match(prompt, /README/);
    assert.doesNotMatch(prompt, /wb_macos|wb_canvas|wb_app|--[a-z]{3,}|page\.html|\.\/wb|\.bench|record|pointer|keyboard|\bseam/i);
  });
}

test("the request files say what the person wants, in plain words", () => {
  for (const [task] of TASKS) {
    const text = readFileSync(join(dir, `tasks/${task}.md`), "utf8");
    assert.match(text, /bensyverson\/wb/);
    assert.match(text, /Mac/);
    assert.doesNotMatch(text, /wb_|--[a-z]{3,}|canvas|Controls panel|seam/i);
  }
});

test("a Program's source in the macOS folder stops the setup and removes the leg", () => {
  const w = world();
  const s = sh("setup.sh", ["photo-mac", "haiku"], w.env, { STUB_LEAK: "1" });
  assert.equal(s.status, 2, s.stdout + s.stderr);
  assert.match(s.stdout, /holds the Program's source/);
  assert.ok(!existsSync(join(w.trial, "photo-mac-haiku")));
});

test("WB_BIN names the wb that exports, ahead of the main checkout's release build", () => {
  const w = world();
  const other = join(w.root, "other-wb");
  writeFileSync(other, STUB.replace("wb_macos.h */", "wb_macos.h (other) */"));
  chmodSync(other, 0o755);
  assert.equal(sh("setup.sh", ["chip8-mac", "sonnet"], w.env, { WB_BIN: other }).status, 0);
  assert.match(readFileSync(join(w.trial, "chip8-mac-sonnet/wb_macos.h"), "utf8"), /other/);
});

test("the leg note names no seam, helper or flag of the folder, only README, main.c and the sample inputs", () => {
  const note = readFileSync(join(dir, "LEG-NOTE-macos.md"), "utf8");
  assert.match(note, /README/);
  assert.match(note, /`main\.c`/);
  assert.doesNotMatch(note, /wb_|--[a-z]{3,}|headless|\bframes\b|canvas|pointer|seam|\bshot\b/i);
  for (const section of ["What you read", "What you guessed", "Where the docs misled or were missing", "What you would cut", "What you proved", "Difficulty"]) {
    assert.ok(note.includes(section), section);
  }
});

test("the sample photo is a real PNG whose pixels vary, and the same bytes every time", () => {
  const png = samplePhoto();
  assert.deepEqual(png, samplePhoto());
  const img = decodePng(png);
  assert.ok(img.width > img.height && img.width >= 320);
  assert.ok(palette(img).colors > 50);
});

test("decodePng reads every filter type and a gray image", () => {
  // 3x2 8-bit gray image, one row per filter: none, sub, up (rows 0 and 1 are raw 10 20 30 / sub 10 10 10).
  const raw = Buffer.from([0, 10, 20, 30, 1, 10, 10, 10]);
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (/** @type {Buffer} */ b) => {
    let c = 0xffffffff;
    for (const x of b) c = crcTable[(c ^ x) & 255] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (/** @type {string} */ t, /** @type {Buffer} */ d) => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(d.length);
    const body = Buffer.concat([Buffer.from(t), d]);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc(body));
    return Buffer.concat([head, body, tail]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(3, 0);
  ihdr.writeUInt32BE(2, 4);
  ihdr[8] = 8;
  ihdr[9] = 0;
  const png = Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
  const img = decodePng(png);
  assert.deepEqual([img.width, img.height, img.channels], [3, 2, 1]);
  assert.deepEqual([...img.data], [10, 20, 30, 10, 20, 30]);
  assert.throws(() => decodePng(Buffer.from("not a png")), /PNG/);
});
