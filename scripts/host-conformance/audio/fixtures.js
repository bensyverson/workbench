// The Programs whose sound the browser and `wb run` both make: one script for each, run headless for the `audio` row, and the
// events the page gives its core to the same effect. The FM synth is the founding one (a MIDI key held); the tone is not
// a game or the synth: a steady two-channel sine at 32 kHz that needs no input.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { encodeEvent, encodeOpen, EVENT } from "../../../web/abi.js";
import { ROOT } from "../page.js";

/**
 * @typedef {object} Fixture
 * @property {string} name
 * @property {string} file the Program, from the repository root
 * @property {string} [package] a package folder it uses, from the repository root
 * @property {{ rate: number, channels: number, block: number }} format what the run says it plays (`AUDIO_FORMAT`)
 * @property {string} script what `wb run` is given on stdin: it ends with the `audio` read whose row is the answer
 * @property {{ node: number, target: number, kind: number, value: string }[]} events what the page's core is told, in order, after the gesture
 * @property {string} why what it shows
 */

/** A MIDI event as the page's relay sends one: a note-on of `note` at `velocity` (0 to 127), at time 0 of the run. @param {number} note @param {number} velocity */
const noteOn = (note, velocity) => ({ node: 0, target: 0, kind: EVENT.MIDI, value: JSON.stringify({ t: 0, bytes: [0x90, note, velocity] }) });

/** @type {Fixture[]} */
export const FIXTURES = [
  {
    name: "fm-synth",
    file: "examples/fm-synth/fm-synth.bench",
    package: "examples/fm-synth/packages/fm",
    format: { rate: 44100, channels: 1, block: 256 },
    // trigger 21 of the `keys` Control is MIDI note 69 (first 48); held one second of the run's clock
    script: "control name=keys index=21 hold=1\naudio\n",
    events: [noteOn(69, 127)],
    why: "the founding example: a voice bank that sounds when a key is down (A4 for one second)",
  },
  {
    name: "tone",
    file: "scripts/host-conformance/audio/fixtures/tone.bench",
    format: { rate: 32000, channels: 2, block: 512 },
    script: "wait for=0.5\naudio\n",
    events: [],
    why: "not the synth: a steady two-channel 330 Hz at 32 kHz in blocks of 512, which no input starts",
  },
];

/** The text of a file under the repository root. @param {string} path */
const text = (path) => readFileSync(join(ROOT, path), "utf8");

/**
 * The bytes the core's `loadTexts` takes for a fixture, as the bundled page opens it.
 * @param {Fixture} f
 * @returns {Uint8Array}
 */
export function openBytes(f) {
  const enc = new TextEncoder();
  const packages = f.package
    ? [
        {
          label: f.package.split("/").pop() ?? "",
          files: readdirSync(join(ROOT, f.package))
            .filter((n) => n.endsWith(".bench") || n.endsWith(".json"))
            .map((n) => ({ path: n, bytes: enc.encode(text(`${f.package}/${n}`)) })),
        },
      ]
    : [];
  return encodeOpen({ program: { name: f.file.split("/").pop() ?? "", text: text(f.file) }, packages });
}

/** A fixture's events as bytes for the page, base64 each. @param {Fixture} f */
export function eventBytes(f) {
  return f.events.map((e) => Buffer.from(encodeEvent(e)).toString("base64"));
}
