import { order } from "./graph.js";
// The Patch panel: a tab per operator, then envelopes, cables, phrase and master. Every slider
// and button writes back into the Program's text (an `edit` send), so the text stays the patch.
// Ranges repeat the Grammar's bounds: a panel is handed none for arguments, only for params.
const NOTES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const noteName = (n) => `${NOTES[((n % 12) + 12) % 12]}${Math.floor(n / 12) - 1}`;
const num = (v) => String(+Number(v).toFixed(3));
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

const OP = {
  ratio: [0, 24, 0.01], level: [0, 8, 0.01], feedback: [0, 4, 0.005],
  detune: [-100, 100, 0.25], fixed: [0, 12000, 1], vel: [0, 1, 0.001],
};
const OP_HELP = {
  ratio: "frequency as a multiple of the note", level: "output level; for a modulator, the modulation index",
  feedback: "how much of its own output it modulates itself with", detune: "cents off the ratio's pitch",
  fixed: "Hz, ignoring the note (0 = use the ratio)", vel: "how much the key's velocity scales the level",
};
const ENV = { attack: [0, 4, 0.001], decay: [0, 4, 0.001], sustain: [0, 1, 0.001], release: [0, 6, 0.001] };
const SETTINGS = {
  sampleRate: [8000, 96000, 1], voices: [1, 16, 1], bits: [4, 24, 1], gain: [0, 1, 0.001],
  transpose: [-24, 24, 0.05], stretch: [0.25, 4, 0.005], probe: [0, 8, 0.01], window: [1, 200, 0.25],
};

const slider = (ui, label, value, [lo, hi, step], address) => ui.row({ gap: 8, alignItems: "center" },
  ui.text(label, { width: 78, color: "dim", maxLines: 1 }),
  ui.slider({ min: lo, max: hi, step, value: clamp(value, lo, hi), send: { edit: address } }),
  ui.text(num(value), { width: 62, align: "end", maxLines: 1 }));

// A button for each value, the current one lit.
const choices = (ui, label, address, values, current) => ui.row({ gap: 4, alignItems: "center" },
  ui.text(label, { width: 78, color: "dim", maxLines: 1 }),
  ...values.map(([text, v]) => ui.button(text, v === current ? { send: { edit: address, value: v }, tone: "accent" } : { send: { edit: address, value: v } })));
const quick = (ui, label, address, values, current) => choices(ui, label, address, values.map((v) => [String(v), v]), current);

function opTab(ui, s, o, i) {
  const at = (k) => `arg.${s.name}.op#${i}:1.${k}`;
  return ui.col({ gap: 4, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading(`operator ${o.name}${o.heard ? " (heard)" : " (modulator)"}`, { note: `envelope ${o.env}; cables are on the cables tab` }),
    slider(ui, "ratio", o.ratio, OP.ratio, at("ratio")),
    quick(ui, "harmonics", at("ratio"), [0.5, 1, 2, 3, 4, 5, 6, 7, 8], o.ratio),
    ui.text(OP_HELP.ratio, { color: "dim", wrap: true }),
    slider(ui, "level", o.level, OP.level, at("level")),
    ui.text(OP_HELP.level, { color: "dim", wrap: true }),
    slider(ui, "feedback", o.feedback, OP.feedback, at("feedback")),
    ui.text(OP_HELP.feedback, { color: "dim", wrap: true }),
    slider(ui, "detune", o.detune, OP.detune, at("detune")),
    ui.text(OP_HELP.detune, { color: "dim", wrap: true }),
    slider(ui, "fixed Hz", o.fixed, OP.fixed, at("fixed")),
    ui.text(OP_HELP.fixed, { color: "dim", wrap: true }),
    slider(ui, "velocity", o.vel, OP.vel, at("vel")),
    ui.text(OP_HELP.vel, { color: "dim", wrap: true }));
}

function envTab(ui, s) {
  return ui.col({ gap: 4, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading("envelopes", { note: "a stage's time is the time to cover 99.9% of its distance" }),
    ...s.envs.flatMap((e, i) => [
      ui.text(`${e.name}`, { bold: true }),
      ...Object.keys(ENV).map((k) => slider(ui, k, e[k], ENV[k], `arg.${s.name}.env#${i}:1.${k}`)),
    ]));
}

function cableTab(ui, s) {
  const names = s.ops.map((o) => o.name);
  // Offer only ends that keep the algorithm acyclic: the host would refuse the others.
  const fits = (i, from, to) => order(names, s.mods.map((m, j) => (j === i ? [from, to] : [m.from, m.to]))) !== null;
  const pick = (label, address, current, ok) => choices(ui, label, address, names.filter((n) => n === current || ok(n)).map((n) => [n, n]), current);
  return ui.col({ gap: 6, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading("cables", { note: "a cable feeds one operator's output into another's phase; amount 0 is off" }),
    ...s.mods.flatMap((m, i) => [
      ui.text(`cable ${i + 1}: ${m.from} modulates ${m.to}`, { bold: true }),
      slider(ui, "amount", m.amount, [0, 8, 0.01], `arg.${s.name}.mod#${i}:2`),
      pick("from", `arg.${s.name}.mod#${i}:0`, m.from, (n) => fits(i, n, m.to)),
      pick("to", `arg.${s.name}.mod#${i}:1`, m.to, (n) => fits(i, m.from, n)),
    ]));
}

function phraseTab(ui, s) {
  return ui.col({ gap: 6, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading("phrase", { note: "note numbers are MIDI (60 = C4); times are seconds, before stretch" }),
    ...s.phrase.map((n, i) => {
      const at = (k) => `arg.${s.name}.phrase:0[${i}].${k}`;
      return ui.col({ gap: 2 },
        ui.text(`${i + 1}. ${noteName(n.note)}`, { bold: true }),
        slider(ui, "note", n.note, [0, 127, 0.2], at("note")),
        slider(ui, "velocity", n.velocity, [0, 1, 0.001], at("velocity")),
        slider(ui, "start", n.start, [0, n.start > 16 ? 60 : n.start > 8 ? 16 : 8, 0.01], at("start")),
        slider(ui, "duration", n.duration, [0, n.duration > 16 ? 60 : n.duration > 4 ? 16 : 4, n.duration > 4 ? 0.01 : 0.005], at("duration")));
    }));
}

function masterTab(ui, s) {
  const st = s.settings;
  const at = (k) => `arg.${s.name}.settings:0.${k}`;
  return ui.col({ gap: 4, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading("master", { note: "sample rate, bit depth and voices change the sound and the exported file" }),
    slider(ui, "sample rate", st.sampleRate, SETTINGS.sampleRate, at("sampleRate")),
    quick(ui, "", at("sampleRate"), [8000, 11025, 22050, 44100, 48000], st.sampleRate),
    slider(ui, "bit depth", st.bits, SETTINGS.bits, at("bits")),
    quick(ui, "", at("bits"), [4, 8, 12, 16, 24], st.bits),
    slider(ui, "voices", st.voices, SETTINGS.voices, at("voices")),
    slider(ui, "gain", st.gain, SETTINGS.gain, at("gain")),
    slider(ui, "transpose", st.transpose, SETTINGS.transpose, at("transpose")),
    slider(ui, "stretch", st.stretch, SETTINGS.stretch, at("stretch")),
    ui.piece.heading("scope", { note: "where the zoom and the spectrum look" }),
    slider(ui, "probe (s)", st.probe, SETTINGS.probe, at("probe")),
    slider(ui, "window (ms)", st.window, SETTINGS.window, at("window")));
}

export function layout(snapshot, ui) {
  const s = snapshot.state;
  if (!s || s.ops.length === 0) return ui.text("no patch");
  const labels = [...s.ops.map((o) => `op ${o.name}`), "envs", "cables", "phrase", "master"];
  return ui.tabs({ labels }, ...s.ops.map((o, i) => opTab(ui, s, o, i)), envTab(ui, s), cableTab(ui, s), phraseTab(ui, s), masterTab(ui, s));
}
