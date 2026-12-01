// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
import { render, phraseOf } from "./render.js";

const text = (/** @type {DataView} */ view, /** @type {number} */ at, /** @type {string} */ s) => { for (let i = 0; i < s.length; i++) view.setUint8(at + i, s.charCodeAt(i)); };

/** 16-bit PCM mono WAV bytes for samples in -1..1. @param {number[]} samples @param {number} rate */
export function wav(samples, rate) {
  const bytes = new Uint8Array(44 + samples.length * 2);
  const view = new DataView(bytes.buffer);
  text(view, 0, "RIFF"); view.setUint32(4, 36 + samples.length * 2, true); text(view, 8, "WAVE");
  text(view, 12, "fmt "); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, rate, true); view.setUint32(28, rate * 2, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
  text(view, 36, "data"); view.setUint32(40, samples.length * 2, true);
  samples.forEach((x, i) => view.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, x)) * 32767), true));
  return bytes;
}

/** The action: the Program's phrase as a .wav the person can hear outside the page. @param {{ record: any }} ctx */
export function exportWav({ record }) {
  const { notes, frames } = phraseOf(record);
  return { name: `${record.name}.wav`, type: "audio/wav", bytes: wav(render(record, notes, { frames }), record.params.sampleRate.value) };
}
