// The file action: the phrase as a 16-bit PCM mono RIFF/WAVE, written by hand.
import { render } from "./render.js";

const TAIL = 9.21034037197618;   // ln(10000): a release from 1 is below 0.0001 after this many time constants

export function exportWav({ record }) {
  const rate = record.params.sampleRate.value;
  const notes = record.phrase;
  const end = Math.max(...notes.map((n) => n.start + n.duration));
  const release = Math.max(...Object.values(record.envs).map((e) => e.release));
  const frames = Math.max(1, Math.ceil((end + TAIL * release) * rate));
  const samples = render(record, notes, { frames });
  const bytes = new Uint8Array(44 + frames * 2);
  const view = new DataView(bytes.buffer);
  const text = (at, s) => { for (let i = 0; i < s.length; i++) bytes[at + i] = s.charCodeAt(i); };
  text(0, "RIFF"); view.setUint32(4, 36 + frames * 2, true); text(8, "WAVE");
  text(12, "fmt "); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, rate, true); view.setUint32(28, rate * 2, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
  text(36, "data"); view.setUint32(40, frames * 2, true);
  for (let i = 0; i < frames; i++) view.setInt16(44 + i * 2, Math.round(samples[i] * 32767), true);
  return { name: `${record.name}.wav`, type: "audio/wav", bytes };
}
