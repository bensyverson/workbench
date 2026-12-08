// The Control half of the control-to dogfood's check (check.sh calls it after the checker has passed the leg's file).
// It plays every Control of the leg's generated `controls` form with `wb run` (the headless page: the form's own inputs,
// through the page's own routing) and reads from the `edit` rows the page prints WHERE each write landed and in WHAT FORM
// (an f64 target gets an f64 literal, an int target an int one, an enum member, a bool, a text, a vec2's component).
// Then it calls each of the leg's views on two states and reads the `send`s: a click that plays a Control with a value
// computed from state must send the right number (not a constant), at the Control whose `to:` is the place the task names.
//
// Usage: node run-controls.mjs <wb binary> <leg folder> <task>      (a .mjs: not in the typecheck)
// Prints PLAY lines (one per control input and value: the place and the literal written), FINDING lines (each fails),
// NOTE lines and RESULT. Exit 0 when there are no findings, 1 otherwise.
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";

const [wb, leg, task] = process.argv.slice(2);
if (!wb || !leg || !task) {
  console.error("usage: node run-controls.mjs <wb binary> <leg folder> <task>");
  process.exit(2);
}

const F64 = /^-?\d+\.\d+(e-?\d+)?$/;
const INT = /^-?\d+$/;
const BOOL = /^(true|false)$/;
const ENUM = /^\.[A-Za-z]\w*$/;
const TEXT = /^"[^"]*"$/;

// What each task holds a leg to. `writes`: a place (a call of the Program's chain, which one of its repeats, its label
// or a vec2's component) and the form of the literal a Control writes there. `members`: a place that must be written
// with each of these members. `defaults`: the text a choice shows when it has no `label:`; a label function must replace them.
// `send`: a click's Control (by the target's path) and the value it must send from a state, with `field` the state field
// the value is computed from and `of` how.
const TASKS = {
  lens: {
    package: "lenssetup",
    program: "design",
    writes: [
      { place: "surface#0.radius", form: F64, what: "the first surface's radius (f64)" },
      { place: "surface#1.t", form: F64, what: "the second surface's thickness (f64)" },
      { place: "blades#0", form: INT, what: "the aperture's blade count (int)" },
      { place: "coated#0", form: BOOL, what: "the coating toggle (bool)" },
    ],
    members: { place: "glass#0", members: [".sf11", ".fusedSilica"], what: "the glass pick (enum): both other members" },
    defaults: ["Bk7", "Sf11", "Fused silica"],
    send: { target: "p.surface[1].t", field: "surfaces", of: (n) => n, shape: "number", what: "a click plays the thickness Control with the surface count" },
  },
  synth: {
    package: "tonepatch",
    program: "patch",
    writes: [
      { place: "title#0", form: TEXT, what: "the patch's name (text)" },
      { place: "operator#1.ratio", form: F64, what: "the second operator's ratio (f64)" },
      { place: "voices#0", form: INT, what: "the voice count (int)" },
      { place: "stage#0[0]", form: F64, what: "the stage's x (a vec2's first component)" },
      { place: "stage#0[1]", form: F64, what: "the stage's y (a vec2's second component)" },
    ],
    members: { place: "wave#0", members: [".saw", ".square"], what: "the wave pick (enum): both other members" },
    defaults: ["Sine", "Saw", "Square"],
    send: { target: "p.stage", field: "operators", of: (n) => 0.1 * n, shape: "vec2y", what: "a click plays the stage Control with a brightness of a tenth of the operator count" },
  },
};
const T = TASKS[task];
if (!T) {
  console.error(`unknown task ${task}`);
  process.exit(2);
}

const file = `${task}.bench`;
const source = readFileSync(join(leg, file), "utf8");
const findings = [];
const finding = (/** @type {string} */ s) => findings.push(s);
const guesses = [...source.matchAll(/\/\/\s*GUESS:/g)].length;
const strains = [...source.matchAll(/\/\/\s*STRAIN:/g)].length;

// ---- the Controls, from the text
/** @param {string} text @param {number} from  The `to:` path starting at `from`, to its depth-0 comma or close. */
function pathFrom(text, from) {
  let depth = 0;
  let i = from;
  for (; i < text.length; i++) {
    const c = text[i];
    if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") { if (depth === 0) break; depth--; }
    else if (c === "," && depth === 0) break;
  }
  return text.slice(from, i).replace(/\s+/g, "");
}
const toOf = new Map(); // control name -> normalized target path
for (const m of source.matchAll(/^[ \t]*control\s+(\w+)\s*=.*?to:\s*\(\s*(\w+)\s*\)\s*=>\s*/gm)) {
  const path = pathFrom(source, m.index + m[0].length);
  toOf.set(m[1], path.replace(new RegExp(`^${m[2]}\\.`), "p."));
}
if (toOf.size === 0) finding("no Control with `to:` found (`control <name> = .<kind>(to: (p) => p.<field>, …)`): the task asks for Controls that write the Program");

// ---- play the form
/** `wb run` on the leg's file with a script on stdin: the packages beside it (`packages/<name>/`) are opened as a bundle carries them. */
function wbRun(/** @type {string} */ script) {
  return spawnSync(wb, ["run", file], { cwd: leg, input: script, encoding: "utf8", maxBuffer: 1 << 28 });
}
/** The text a form's markup shows: what a person reads between its tags. */
const shownText = (/** @type {string} */ markup) => [...markup.matchAll(/>([^<>]+)</g)].map((m) => m[1].trim()).filter(Boolean);

// `wb run` prints `names` when it opens a file, so the script asks only for the form's text
const first = wbRun("print pane=controls\n");
if (first.status !== 0) finding(`wb run could not open ${file} (exit ${first.status}): ${(first.stderr || first.stdout).trim().split("\n").slice(0, 4).join(" | ")}`);
/** @type {{name: string, kind: string, about: string}[]} */ const controls = [];
let texts = [];
for (const l of first.stdout.split("\n")) {
  const c = /^  control control name=(\S+)  # (\S+)(.*)$/.exec(l);
  if (c) controls.push({ name: c[1], kind: c[2], about: c[3] });
  const v = /^  view controls  (.*)$/.exec(l);
  if (v) texts.push(...shownText(v[1]));
}
const nControls = controls.length;
if (nControls === 0) finding("the form draws no Control: no generated `controls` view (the file declares no Control that has a form)");

/** The values `control` is played with, as the probes of the old driver chose them: a number three quarters up its range (to
 * its step), a toggle both ways, each member of a choice, a text a probe, a vector one component at a time. */
function valuesOf(/** @type {{kind: string, about: string}} */ c) {
  const range = /range (\S+)\.\.\.(\S+)/.exec(c.about);
  const step = /step (\S+)/.exec(c.about);
  switch (c.kind) {
    case "toggle": return ["true", "false"];
    case "color": return ["#ff0000"];
    case "text": return ["probe"];
    case "choice": return [...(/members (.*?)(?: whole| step \S+)?$/.exec(c.about)?.[1].split(", ") ?? [])].map((m) => `.${m}`);
    case "vector": return Array.from({ length: Number(/components (\d+)/.exec(c.about)?.[1] ?? 0) }, (_, i) => Array.from({ length: Number(/components (\d+)/.exec(c.about)?.[1]) }, (_, k) => (k === i ? "0.75" : "")).join(","));
    case "number": {
      const lo = range ? Number(range[1]) : 0;
      const hi = range ? Number(range[2]) : lo + 10;
      let v = lo + 0.75 * (hi - lo);
      if (step && Number(step[1]) > 0) v = lo + Math.round((v - lo) / Number(step[1])) * Number(step[1]);
      return [String(v)];
    }
    default: return [];
  }
}
/** The file's text after the `edit` rows of a `wb run`: each row replaces its line. */
function applyEdits(/** @type {string} */ out) {
  const lines = source.split("\n");
  for (const m of out.matchAll(/^  edit (\S+):(\d+)  (.*)  ->  (.*)$/gm)) {
    if (m[1] === file) lines[Number(m[2]) - 1] = m[4];
  }
  return lines.join("\n");
}
/** @type {any[]} */ const probes = [];
for (const c of controls) {
  for (const sent of valuesOf(c)) {
    const r = wbRun(`control name=${c.name} value=${sent}\n`);
    const after = applyEdits(r.stdout);
    const err = /^error (\S+): (.*)$/m.exec(r.stdout);
    if (err) finding(`\`control name=${c.name} value=${sent}\` failed: ${err[1]} ${err[2]}`);
    probes.push({ control: { title: c.name }, sent, before: source, after });
  }
}

// ---- where a write landed
const tokenChar = (/** @type {string} */ c) => /[A-Za-z0-9_.\-"]/.test(c);
/** The changed literal between two texts, widened to whole tokens: [start, oldToken, newToken]. */
function changed(/** @type {string} */ a, /** @type {string} */ b) {
  if (a === b) return null;
  let p = 0;
  while (p < a.length && p < b.length && a[p] === b[p]) p++;
  let q = 0;
  while (q < a.length - p && q < b.length - p && a[a.length - 1 - q] === b[b.length - 1 - q]) q++;
  while (p > 0 && tokenChar(a[p - 1])) p--;
  while (q > 0 && tokenChar(a[a.length - q])) q--;
  return { at: p, old: a.slice(p, a.length - q), now: b.slice(p, b.length - q) };
}
/** The place a literal sits at, from the text before it: the Program's call, which of its repeats, its label, a vec2's component. */
function placeOf(/** @type {string} */ text, /** @type {number} */ at) {
  const before = text.slice(0, at);
  const stack = [];
  let inStr = false;
  for (let i = 0; i < before.length; i++) {
    const c = before[i];
    if (c === '"') inStr = !inStr;
    if (inStr) continue;
    if (c === "(") {
      let k = i;
      while (k > 0 && /\w/.test(before[k - 1])) k--;
      stack.push({ name: before.slice(k, i), dotted: before[k - 1] === ".", open: i });
    } else if (c === ")") stack.pop();
  }
  const dotted = [...stack].reverse().find((s) => s.dotted);
  if (!dotted) return null;
  const idx = [...before.slice(0, dotted.open + 1).matchAll(new RegExp(`\\.${dotted.name}\\(`, "g"))].length - 1;
  const inner = stack[stack.length - 1];
  let place = `${dotted.name}#${idx}`;
  if (inner === dotted) {
    const lab = /(\w+):\s*$/.exec(before.slice(dotted.open + 1));
    if (lab) place += `.${lab[1]}`;
  } else if (inner.name === "vec2") {
    const inside = before.slice(inner.open + 1);
    let depth = 0, comma = 0;
    for (const c of inside) { if (c === "(") depth++; else if (c === ")") depth--; else if (c === "," && depth === 0) comma++; }
    place += `[${comma}]`;
  }
  return place;
}

/** @type {Map<string, Set<string>>} */ const landed = new Map(); // place -> the literals written there
for (const pr of probes) {
  const ch = changed(pr.before, pr.after);
  if (!ch) continue;
  const place = placeOf(pr.before, ch.at);
  if (!place) { finding(`a write landed outside any call of the Program's chain: \`${ch.old}\` became \`${ch.now}\``); continue; }
  if (!landed.has(place)) landed.set(place, new Set());
  landed.get(place).add(ch.now);
  console.log(`PLAY ${pr.control.title ?? pr.control.type ?? pr.control.tag} sent ${pr.sent}: ${place} ${ch.old} -> ${ch.now}`);
}
const expectedPlaces = new Set([...T.writes.map((w) => w.place), T.members.place]);
for (const w of T.writes) {
  const got = landed.get(w.place);
  if (!got) finding(`nothing was written at ${w.place}: ${w.what} has no working Control (a Control with \`to:\` that plays the form and commits a literal there)`);
  else if (![...got].every((x) => w.form.test(x))) finding(`${w.place}: ${w.what} was written as ${[...got].map((x) => `\`${x}\``).join(", ")}, not a literal of the target's own type`);
}
{
  const got = landed.get(T.members.place);
  if (!got) finding(`nothing was written at ${T.members.place}: ${T.members.what} has no working Control`);
  else for (const m of T.members.members) if (!got.has(m)) finding(`${T.members.place}: the pick never wrote \`${m}\` (it wrote ${[...got].join(", ")}): ${T.members.what}`);
}
for (const place of landed.keys()) if (!expectedPlaces.has(place)) console.log(`NOTE a write landed at ${place}, which the task does not name`);

// ---- what the choice shows
for (const d of T.defaults) if (texts.includes(d)) finding(`the choice shows the member's readable form "${d}": its options must be named by a function (\`label: <fn>\`)`);
if (!/label:\s*\w+/.test(source)) finding("no `label: <fn>` on the choice Control");

// ---- the views' clicks
const driver = "zz-drive.bench";
const bodyLines = source.split("\n");
const at = bodyLines.findIndex((l) => l.startsWith("bench "));
const block = source.slice(Math.max(0, source.search(/^(pub )?ui \w+ \{/m)));
const views = [...block.matchAll(/^[ \t]*fn (\w+)\(([^)]*)\)\s*->\s*(Node|Box)\b/gm)].map((m) => m[1]);
if (views.length === 0) finding(`no view found in ${file}: a click that plays a Control needs a view (\`fn <name>(st: <State>, p: <B>, v: View) -> Node\` in the \`ui\` block)`);
const states = [2, 5];
const stateFns = states.map((n, i) => `pub fn zzSt${i}() -> ${T.package}.State {\n  var s = ${T.package}.initial(${T.program})\n  s.${T.send.field} = ${n}\n  return s\n}`);
const tail = ["", "// Generated by run-controls.mjs and deleted after the run.", ...stateFns, "pub fn zzView() -> View { return View(time: 0.0, paused: false, live: true, extent: none) }"];
writeFileSync(join(leg, driver), [...bodyLines.slice(0, at + 1), 'use view { View }', `use ${T.package}`, ...bodyLines.slice(at + 1), ...tail].join("\n") + "\n");
/** @type {{control: string, value: any}[][]} */ const sends = states.map(() => []);
for (const v of views) {
  for (const [i] of states.entries()) {
    const run = spawnSync(wb, ["bench", "run", driver, `ui:${v}`, `zzSt${i}`, T.program, "zzView", "--steps", "5000000"], { cwd: leg, encoding: "utf8", maxBuffer: 1 << 28 });
    if (run.status !== 0) {
      finding(`${v} did not run on a state with ${T.send.field} = ${states[i]} (exit ${run.status}): ${`${run.stdout}${run.stderr}`.trim().split("\n").slice(0, 3).join(" | ")}`);
      continue;
    }
    (function walk(/** @type {any} */ x) {
      if (Array.isArray(x)) return x.forEach(walk);
      if (!x || typeof x !== "object") return;
      if (x.send && typeof x.send === "object" && "control" in x.send) sends[i].push({ control: x.send.control, value: x.send.record?.value });
      Object.values(x).forEach(walk);
    })(JSON.parse(run.stdout));
  }
}
rmSync(join(leg, driver), { force: true });
const norm = (/** @type {number} */ v, /** @type {any} */ x) => (T.send.shape === "vec2y" ? Array.isArray(x) && x.length === 2 && Math.abs(x[1] - T.send.of(v)) < 1e-9 : typeof x === "number" && Math.abs(x - T.send.of(v)) < 1e-9);
for (const [i, n] of states.entries()) {
  const toTarget = sends[i].filter((s) => toOf.get(s.control) === T.send.target);
  if (toTarget.length === 0) finding(`no click sends to the Control whose \`to:\` is \`${T.send.target}\` (state with ${T.send.field} = ${n}): ${T.send.what}`);
  else if (!toTarget.some((s) => norm(n, s.value))) finding(`${T.send.target}: the click sent ${JSON.stringify(toTarget.map((s) => s.value))} on a state with ${T.send.field} = ${n}; expected ${T.send.shape === "vec2y" ? `a vec2 whose y is ${T.send.of(n)}` : T.send.of(n)}: ${T.send.what}`);
  else console.log(`PLAY click on ${T.send.target} with ${T.send.field} = ${n}: sent ${JSON.stringify(toTarget[0].value)}`);
}

console.log(`RESULT controls=${nControls} to=${toOf.size} writes=${landed.size} guess=${guesses} strain=${strains} findings=${findings.length}`);
if (guesses + strains === 0) console.log("NOTE no `// GUESS:` or `// STRAIN:` line in the file: rules.md asks for one on each line you guessed or found awkward");
for (const f of findings) console.log(`FINDING ${f}`);
process.exit(findings.length ? 1 : 0);
