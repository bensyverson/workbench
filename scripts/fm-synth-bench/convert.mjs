// Prints the Bench Programs of the JS presets (the body of examples/fm-synth/fm-synth.bench after its header):
//   node scripts/fm-synth-bench/convert.mjs > presets.txt
import { loadPresets } from "./presets.mjs";

const num = (x) => (Number.isInteger(x) ? x.toFixed(1) : String(x));
const whole = (x) => String(Math.round(x));

function program(p) {
  const s = p.settings;
  const lines = [];
  for (const c of p.comments) lines.push(`// ${c}`);
  lines.push(`pub let ${p.name} = Fm()`);
  lines.push(`  .settings(sampleRate: ${whole(s.sampleRate)}, voices: ${whole(s.voices)}, bits: ${whole(s.bits)}, gain: ${num(s.gain)}, transpose: ${num(s.transpose)}, stretch: ${num(s.stretch)}, window: ${num(s.window)})`);
  for (const [n, e] of Object.entries(p.envs)) {
    lines.push(`  .env(${n}, attack: ${num(e.attack)}, decay: ${num(e.decay)}, sustain: ${num(e.sustain)}, release: ${num(e.release)})`);
  }
  for (const o of p.ops) {
    lines.push(`  .op(${o.name}, ratio: ${num(o.ratio)}, level: ${num(o.level)}, feedback: ${num(o.feedback)}, detune: ${num(o.detune)}, fixed: ${num(o.fixed)}, vel: ${num(o.vel)}, env: ${o.env})`);
  }
  for (const m of p.mods) lines.push(`  .mod(from: ${m.from}, to: ${m.to}, amount: ${num(m.amount)})`);
  for (const h of p.heard) lines.push(`  .heard(${h})`);
  for (const n of p.phrase) lines.push(`  .phrase(note: ${num(n.note)}, velocity: ${num(n.velocity)}, start: ${num(n.start)}, duration: ${num(n.duration)})`);
  return lines.join("\n");
}

const presets = loadPresets();
// The electric piano first: it is the one the page opens on.
const names = ["epiano", ...Object.keys(presets).filter((n) => n !== "epiano")];
console.log(names.map((n) => program(presets[n])).join("\n\n"));
