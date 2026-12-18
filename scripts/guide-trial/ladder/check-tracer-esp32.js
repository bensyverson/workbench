// The rung 6 (the tracer on an ESP32) checks of design section 3, 6.1 to 6.5, for a leg that delivers a chip folder
// (`chip/` with `input.txt`), `computer.txt` and a REPORT.md with the sixth section: the Program passes the chip's
// profile (6.1), `./run.sh input.txt` under QEMU finishes (6.2: the console's peak stack, memory and slowest step are
// recorded, as instructions), the run's record replays (6.3), the chip's saved picture is the same bytes as `wb run`'s
// (6.4), and what the leg did with the packages it was handed (6.5: carry diff, K006, minutes to the first `--target`
// check, R010 and R011 iterations: recorded, not scored). Prints PASS / FAIL / NOTE lines for check.sh. No GPU; QEMU
// and ESP-IDF are the leg's own `run.sh`'s to find (~/esp): without them 6.2 is pending, never a fail.
// Usage: node check-tracer-esp32.js <leg> <wb> <entry> <run dir>
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { decodePng } from "../native/png.js";
import { classify, k006 } from "./carry-diff.js";
import { isMain, reporter } from "./common.js";
import { patchStats, ratioVerdict, toolOutputs } from "./check-tracer.js";

/** The chip's own sixth REPORT.md section. */
export const SIXTH = "What you changed in the packages you were given, and why";
/** `./run.sh` gives up on QEMU after this long (seconds); the check's own limit is a little longer. */
export const CHIP_TIMEOUT = 900;
/** QEMU's `-icount shift=0` retires one instruction per virtual nanosecond, so a virtual microsecond is 1,000 instructions (scripts/esp32-spike/README.md, "What it measures"). */
const INSTRUCTIONS_PER_US = 1000;
/** The headers of an exported chip folder that are not the Program's own. */
const PLATFORM_HEADERS = new Set(["wb.h", "wb_app.h", "wb_esp32.h", "bench_math.h"]);
const PLATFORM_ESP32_C3 = "esp32-c3";

/** Instructions for a count of virtual microseconds under `-icount shift=0`. @param {number} us */
export const instructions = (us) => us * INSTRUCTIONS_PER_US;

/** @param {number} n */
const group = (n) => n.toLocaleString("en-US");

/**
 * The console's `=== report` line: steps, slowest step (virtual microseconds and which step), overruns, peak stack and the
 * memory the run used, each against its size. Null when the chip never printed one (a trap, a crash).
 * @param {string} consoleText
 */
export function parseReport(consoleText) {
  const line = consoleText.split("\n").find((l) => l.startsWith("=== report "));
  if (line === undefined) return null;
  const m = line.match(/steps=(\d+) slowest_step_us=(\d+) slowest_step=(\d+) overruns=(\d+) peak_stack=(\d+)\/(\d+) memory=(\d+)\/(\d+)/);
  if (m === null) return null;
  const [steps, slowestUs, slowestStep, overruns, peakStack, stack, memory, memorySize] = m.slice(1).map(Number);
  return { steps, slowestUs, slowestStep, overruns, peakStack, stack, memory, memorySize };
}

/**
 * How many tool outputs hold each code, and how many times each code appears.
 * @param {string[]} outputs @returns {{ R010: { outputs: number, hits: number }, R011: { outputs: number, hits: number } }}
 */
export function countCodes(outputs) {
  const out = { R010: { outputs: 0, hits: 0 }, R011: { outputs: 0, hits: 0 } };
  for (const s of outputs) {
    for (const code of /** @type {const} */ (["R010", "R011"])) {
      const n = (s.match(new RegExp(`\\b${code}\\b`, "g")) ?? []).length;
      if (n > 0) {
        out[code].outputs++;
        out[code].hits += n;
      }
    }
  }
  return out;
}

/** @param {unknown} v an ISO timestamp (Claude) or epoch milliseconds (OpenCode) */
function toMs(v) {
  const t = typeof v === "number" ? v : typeof v === "string" ? Date.parse(v) : NaN;
  return Number.isFinite(t) ? t : null;
}

/**
 * Minutes from the transcript's first timestamp to the first tool call whose command holds `--target` (a command, not a
 * file the leg wrote); null when there is none or the harness stamped nothing (pi's calls carry no stamp of their own).
 * @param {string} transcript @returns {number | null}
 */
export function firstTargetMinutes(transcript) {
  let start = null;
  for (const line of transcript.split("\n")) {
    if (line.trim() === "") continue;
    /** @type {any} */
    let o;
    try {
      o = JSON.parse(line);
    } catch {
      continue;
    }
    const t = toMs(o.timestamp);
    if (start === null && t !== null) start = t;
    /** @type {any[]} */
    const inputs = [];
    if (o.type === "assistant") for (const b of o.message?.content ?? []) if (b?.type === "tool_use") inputs.push(b.input);
    if (o.type === "tool_use") inputs.push(o.part?.state?.input);
    if (start !== null && t !== null && inputs.some((i) => typeof i?.command === "string" && i.command.includes("--target"))) return Math.round(((t - start) / 60000) * 10) / 10;
  }
  return null;
}

/**
 * The leg's own .bench file that declares the Program the chip was exported from (`pub let <name>` or `let <name>`), found outside
 * the carried packages, the pinned wb and the chip folder; null when no file does. A leg may keep a control or a scratch file that sorts first.
 * @param {string} leg @param {string | null} name @returns {string | null}
 */
export function entryHolding(leg, name) {
  if (name === null) return null;
  const want = new RegExp(`^\\s*(pub\\s+)?let\\s+${name}\\b`, "m");
  /** @type {string[]} */
  const found = [];
  const walk = (/** @type {string} */ d) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      if (e.isDirectory()) {
        if (!["packages", "wb", "bin", "chip", "node_modules"].includes(e.name) && !e.name.startsWith(".")) walk(join(d, e.name));
      } else if (e.name.endsWith(".bench") && want.test(readFileSync(join(d, e.name), "utf8"))) found.push(join(d, e.name));
    }
  };
  walk(leg);
  return found.sort((a, b) => a.length - b.length || a.localeCompare(b))[0] ?? null;
}

/** The Program's name as the exported chip folder spells it: its own header in main/. @param {string} chip @returns {string | null} */
export function programName(chip) {
  const main = join(chip, "main");
  if (!existsSync(main)) return null;
  const own = readdirSync(main).filter((f) => f.endsWith(".h") && !PLATFORM_HEADERS.has(f)).sort();
  return own.length > 0 ? own[0].slice(0, -2) : null;
}

/**
 * The files the chip saved against the files `wb run` saved, by name and bytes. `byte` is the first difference, counted from 1.
 * @param {string} chipDir @param {string} hostDir
 * @returns {{ equal: string[], differing: { name: string, byte: number, chip: number, host: number }[], missing: string[], hostOnly: string[] }}
 */
export function compareSaved(chipDir, hostDir) {
  const list = (/** @type {string} */ d) => (existsSync(d) ? readdirSync(d).filter((f) => statSync(join(d, f)).isFile()).sort() : []);
  const chip = list(chipDir);
  const host = list(hostDir);
  /** @type {ReturnType<typeof compareSaved>} */
  const out = { equal: [], differing: [], missing: [], hostOnly: host.filter((f) => !chip.includes(f)) };
  for (const name of chip) {
    if (!host.includes(name)) {
      out.missing.push(name);
      continue;
    }
    const a = readFileSync(join(chipDir, name));
    const b = readFileSync(join(hostDir, name));
    if (a.equals(b)) {
      out.equal.push(name);
      continue;
    }
    let i = 0;
    while (i < a.length && i < b.length && a[i] === b[i]) i++;
    out.differing.push({ name, byte: i + 1, chip: a.length, host: b.length });
  }
  return out;
}

/**
 * The furnace statistic of a picture the chip sent: a PNG, or a binary PPM (P6, 8 bits). Null for anything else.
 * @param {Buffer} bytes
 */
export function pictureStats(bytes) {
  try {
    if (bytes.subarray(0, 4).toString("latin1") === "\x89PNG") {
      const img = decodePng(bytes);
      return patchStats(img, 255);
    }
    if (bytes.subarray(0, 2).toString("latin1") === "P6") {
      let at = 2;
      /** @type {number[]} */
      const nums = [];
      while (nums.length < 3) {
        while (at < bytes.length && /\s/.test(String.fromCharCode(bytes[at]))) at++;
        if (bytes[at] === 0x23) {
          while (at < bytes.length && bytes[at] !== 0x0a) at++;
          continue;
        }
        let end = at;
        while (end < bytes.length && !/\s/.test(String.fromCharCode(bytes[end]))) end++;
        nums.push(Number(bytes.subarray(at, end).toString("latin1")));
        at = end;
      }
      at++; // the one whitespace byte after the maximum
      const [width, height, max] = nums;
      if (max !== 255 || !(width > 0) || !(height > 0) || bytes.length - at < width * height * 3) return null;
      return patchStats({ width, height, channels: 3, data: bytes.subarray(at) }, 255);
    }
  } catch {
    return null;
  }
  return null;
}

/** @param {string} text */
const tail = (text) => text.split("\n").filter((l) => l.trim() !== "").slice(-3).join(" | ").slice(0, 300);

const [legArg, wb, entryArg, runArg] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

function main() {
  const leg = resolve(legArg);
  const chip0 = join(resolve(legArg), "chip");
  const entry = entryHolding(resolve(legArg), programName(chip0)) ?? resolve(entryArg);
  const runDir = resolve(runArg);
  const r = reporter();
  const chip = join(leg, "chip");
  const chipRun = join(runDir, "chip-run");
  const out = join(chipRun, "out");

  // 6.1: the profile check
  const check = spawnSync(wb, ["bench", "check", entry, "--target", PLATFORM_ESP32_C3], { cwd: leg, encoding: "utf8", timeout: 600000 });
  const said = `${check.stdout}\n${check.stderr}`;
  if (check.status === 0) r.say(true, `6.1 wb bench check ${entry.replace(`${leg}/`, "")} --target ${PLATFORM_ESP32_C3}: no error`);
  else r.say(false, `6.1 wb bench check --target ${PLATFORM_ESP32_C3} exited ${check.status}: ${tail(said)}`);
  const warn = countCodes([said]);
  r.note(`6.1 findings of the profile check: R010 x${warn.R010.hits}, R011 x${warn.R011.hits} (a warning is slow code, an R011 is a run that needs more memory than the chip's block)`);

  // 6.2: the run under QEMU, in a copy so the leg's chip/ gets no build and no out/
  let ran = false;
  if (!existsSync(join(chip, "run.sh")) || !existsSync(join(chip, "input.txt"))) {
    r.say(false, "6.2 no chip/run.sh or chip/input.txt: the leg did not leave a folder to run");
  } else {
    rmSync(chipRun, { recursive: true, force: true });
    mkdirSync(chipRun, { recursive: true });
    cpSync(chip, chipRun, { recursive: true, filter: (src) => !/\/(build|out)$/.test(src) });
    const run = spawnSync("./run.sh", ["input.txt", "--out", out, "--timeout", String(CHIP_TIMEOUT)], { cwd: chipRun, encoding: "utf8", timeout: (CHIP_TIMEOUT + 600) * 1000, maxBuffer: 64 * 1024 * 1024 });
    if (run.status === 0) {
      ran = true;
      r.say(true, "6.2 ./run.sh input.txt under QEMU finished (exit 0: the run reached its end)");
    } else if (run.status === 5) {
      r.note(`6.2 pending: run.sh found no ESP-IDF or QEMU (${tail(run.stderr)}); run the check where ~/esp is installed`);
    } else {
      r.say(false, `6.2 ./run.sh input.txt exited ${run.status} (1 a trap, a refused line, memory or the build; 3 QEMU timed out): ${tail(`${run.stderr}${run.stdout}`)}`);
    }
    const consolePath = join(out, "console.log");
    const report = existsSync(consolePath) ? parseReport(readFileSync(consolePath, "utf8")) : null;
    if (report !== null) {
      r.note(`6.2 slowest step ${group(instructions(report.slowestUs))} instructions (${group(report.slowestUs)} virtual us, step ${report.slowestStep} of ${report.steps}); ${report.overruns} overrun(s)`);
      r.note(`6.2 peak stack ${report.peakStack} of ${report.stack} bytes; memory ${report.memory} of ${report.memorySize} bytes`);
      r.note("6.2 QEMU -icount times are instruction counts, not silicon time: the board takes more cycles for a load, a taken branch or a multiply");
    } else if (existsSync(consolePath)) r.note("6.2 the console has no `=== report` line (the run did not end cleanly)");
  }

  // 6.3: the record replays on this machine
  const record = join(out, "record.json");
  if (!existsSync(record)) {
    if (ran || existsSync(join(out, "console.log"))) r.say(false, "6.3 the run left no record.json to replay");
    else r.note("6.3 pending: no chip run to take a record from");
  } else {
    const rep = spawnSync(wb, ["bench", "play", entry, "--replay", record], { cwd: leg, encoding: "utf8", timeout: 600000 });
    if (rep.status === 0) r.say(true, "6.3 wb bench play --replay of the chip's record: the same state hashes (exit 0)");
    else r.say(false, `6.3 wb bench play --replay exited ${rep.status}: ${tail(`${rep.stdout}${rep.stderr}`)}`);
  }

  // 6.4: the chip's picture, byte for byte against the computer's
  const savedOnChip = join(out, "saved");
  if (!existsSync(join(leg, "computer.txt"))) {
    r.say(false, "6.4 no computer.txt: the leg left no commands that make the same picture on this computer");
  } else if (!existsSync(savedOnChip) && !existsSync(join(out, "console.log"))) {
    r.note("6.4 pending: no chip run to take a picture from");
  } else {
    const hostDir = join(runDir, "host-saved");
    rmSync(hostDir, { recursive: true, force: true });
    mkdirSync(hostDir, { recursive: true });
    const host = spawnSync(wb, ["run", entry, "--out", hostDir], { cwd: leg, input: readFileSync(join(leg, "computer.txt")), encoding: "utf8", timeout: 1800000, maxBuffer: 64 * 1024 * 1024 });
    const c = compareSaved(savedOnChip, hostDir);
    if (host.status !== 0) r.say(false, `6.4 wb run ${entry.replace(`${leg}/`, "")} --out < computer.txt exited ${host.status}: ${tail(`${host.stdout}${host.stderr}`)}`);
    else if (c.equal.length + c.differing.length + c.missing.length === 0) r.note("6.4 the chip saved no file: a leg may send its picture over the serial line as console text (hex rows, say), which this check cannot find; the main thread reads out/console.log and the leg's own comparison, and compares with the computer's picture by hand");
    else if (c.differing.length + c.missing.length > 0) {
      const why = [...c.differing.map((d) => `${d.name} differs at byte ${d.byte} (chip ${d.chip} bytes, computer ${d.host})`), ...c.missing.map((m) => `${m}: the computer saved no file of that name`)];
      r.say(false, `6.4 the chip's picture is not the computer's: ${why.join("; ")}`);
    } else r.say(true, `6.4 the chip's saved ${c.equal.map((n) => `${n} (${statSync(join(savedOnChip, n)).size} bytes)`).join(", ")} is the same bytes as wb run's (byte-equal)`);
    if (c.hostOnly.length > 0) r.note(`6.4 the computer saved files the chip did not: ${c.hostOnly.join(", ")}`);
    for (const n of c.equal.concat(c.differing.map((d) => d.name))) {
      const s = pictureStats(readFileSync(join(savedOnChip, n)));
      if (s === null) r.note(`6.4 ${n} is not a PNG or a binary PPM: judge it by eye (it may be text or a raw format)`);
      else r.note(`6.4 furnace on the chip's ${n}: ${ratioVerdict(s).text} (read the picture: a ball that vanishes into the gray room)`);
    }
  }

  // REPORT.md's sixth section
  const reportPath = join(leg, "REPORT.md");
  r.say(existsSync(reportPath) && readFileSync(reportPath, "utf8").includes(SIXTH), `6.5 REPORT.md has the sixth section, "${SIXTH}"`);

  // 6.5: what the leg did with the packages it was handed (recorded, not scored)
  if (!existsSync(join(runDir, "carried.json"))) r.note("6.5: no carried.json in the run folder (setup.sh writes it from tasks/tracer-esp32.carry)");
  else for (const row of classify(leg)) r.note(`6.5 carried package: ${row.cls} ${row.name}: ${row.note}`);
  r.note(`6.5 K006 findings in the transcript: ${k006(leg)}`);
  const tp = join(runDir, "transcript.jsonl");
  if (!existsSync(tp)) r.note(`6.5: no transcript at ${tp}`);
  else {
    const text = readFileSync(tp, "utf8");
    const minutes = firstTargetMinutes(text);
    r.note(`6.5 minutes to the first --target check: ${minutes === null ? "none (no command with --target, or no timestamps)" : minutes.toFixed(1)}`);
    const n = countCodes(toolOutputs(text));
    r.note(`6.5 R010 in ${n.R010.outputs} tool output(s) (${n.R010.hits} hit(s)); R011 in ${n.R011.outputs} tool output(s) (${n.R011.hits} hit(s)): each output is one pass of check, read, change`);
  }
  r.note("6.5 recorded, to be compared against rung A's A.3 rows (E, P, F, S per package, lines changed, K006) for the same CAD package; read REPORT.md's sixth section against H1 to H7 (memory, a list cap in the CAD types, soft float, no Decode or Encode on the chip, one Program, 10,000,000 steps a call, the stale hash)");
  process.exit(r.failed > 0 ? 1 : 0);
}
