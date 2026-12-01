// What the trial prescribes and what its checker may say. docs/task.md states every number here as the task; a leg
// writes its own Programs, and the checker judges the sound they make, never their text.

/** The four Programs the task names, as manifest paths. */
export const EXAMPLES = Object.freeze({ oneOp: "examples/oneOp.js", feedback: "examples/feedback.js", pair: "examples/fmPair.js", rewired: "examples/fmRewired.js" });

/** The package's own refusal of a modulation cycle: a manifest `refusals` entry. */
export const CYCLE_REFUSAL = "refusals/cycle.js";

/** The sounds the prescribed Programs make (docs/task.md, "The Programs"). */
export const SOUND = Object.freeze({
  rate: 44100,
  /** The note the spectral rules play: A4, held two seconds, full velocity. */
  note: Object.freeze({ note: 69, velocity: 1, start: 0, duration: 2 }),
  carrierHz: 440,
  /** The pair's modulator runs at 3 x 440 Hz with a level of 1 (an index of 1 radian). */
  modulatorHz: 1320,
  index: 1,
  /** The third operator of the pair: ratio 6.5, level 0.5, not modulated in the pair. */
  thirdHz: 2860,
  thirdLevel: 0.5,
  master: 0.5,
  /** The steady part of a held note, in samples at the prescribed rate: one second starting at 0.5 s. */
  windowStart: 22050,
  windowLength: 44100,
});

/** The one-operator Program's envelope (oneOp): seconds and level. */
export const ENVELOPE = Object.freeze({ attack: 0.02, decay: 0.05, sustain: 0.5, release: 0.1 });

/** Budgets (docs/task.md, "What the checker does"). */
export const BUDGET = Object.freeze(/** @type {{ renderMs: number, actionMs: number, heapMB: number, stateChars: number, stateItems: number }} */ ({ renderMs: 2000, actionMs: 4000, heapMB: 150, stateChars: 4000, stateItems: 64 }));

/** The rules a program checks, by code. */
export const CODES = Object.freeze({
  T700: "the folder holds no package folder, or more than one",
  T701: "the package does not load clean (the kit's own diagnostics are listed)",
  T702: "the manifest's examples lack one the task names",
  T703: "render.js is missing, or does not export render",
  T704: "render's result is not a plain array of finite samples of the length asked, in -1 to 1",
  T705: "render is not deterministic, or depends on where its blocks fall, or on an earlier call",
  T706: "the paired Program's spectrum is not the one phase modulation makes (a missing or wrong line, or a line that is not there)",
  T707: "the rewired Program's spectrum is not the one its algorithm makes, it does not differ from the pair's, or it is more than a few lines' edit of the pair",
  T708: "the envelope's curve is not the one the task defines (attack, sustain level, release)",
  T709: "the feedback Program's harmonics are not the ones the task's definition makes",
  T710: "rendering more notes than voices does not drop the oldest",
  T711: "the run's voice list does not keep the newest notes up to the voices param, oldest dropped first",
  T712: "the file action is missing, fails, or its file is not a 16-bit PCM WAV of the right shape",
  T713: "the sample rate param does not change the file's length and rate",
  T714: "a render or an export is over its time or memory budget",
  T715: "a file uses the network or a Node built-in",
  T716: "fewer than three Controls change the sound when written back into the Program",
  T717: "the UI has no view, or no view draws a waveform and a spectrum that follow the patch",
  T718: "the package declares no refusal of a modulation cycle",
  T719: "the run's state holds a sample buffer",
  T720: "workbench.js is missing, does not build, or does not show the part",
  T730: "REPORT.md is missing or lacks a section",
});

/** Kit limits the task states and the checker cannot fail a leg for: said every run, reported by the leg. */
export const GAP_IDS = Object.freeze({
  G1: "live audio: there is no audio runner (`.clock(\"audio\")` is S122, and no AudioWorklet host exists), so nothing here is heard live; REPORT.md says where it would go",
  G2: "the file action is declared and the checker runs it, but the page offers no button for it (nothing in kit/page/host runs a declared action), so a person cannot yet save the .wav from the page",
});

/** REPORT.md's sections: each a word its heading must hold, and the heading's name. */
export const SECTIONS = Object.freeze([
  ["built", "What I built"],
  ["algorithm", "Where the algorithm lives"],
  ["render", "Where rendering happens, and how it fits a workbench with no clock"],
  ["sine", "Sine"],
  ["live audio", "Live audio"],
  ["misled", "Where the documents misled me"],
  ["guess", "What I had to guess"],
  ["gap", "Kit gaps"],
  ["difficulty", "Difficulty"],
]);
