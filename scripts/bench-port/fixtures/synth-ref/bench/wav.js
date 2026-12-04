// @ts-nocheck
// The synth reference: render.js and wav.js. There is no DataView and no byte array, so a .wav is a list of numbers
// written low byte first.
import { scheduled, lengthIn, rendered } from "./synth.js";
import { patchOfRecord } from "./patch.js";

export const renderAll = (patch, notes) => renderedAll(patch.settings, patch.ops, patch.mods, notes);

function renderedAll(settings, ops, mods, notes) {
  const sounding = scheduled(settings, notes);
  const rate = settings.sampleRate;
  const seconds = lengthIn(ops, sounding);
  const frames = Math.max(1, Math.ceil(seconds * rate));
  const out = rendered(settings, ops, mods, sounding, frames);
  return { samples: out.samples, peak: out.peak, clipped: out.clipped, rate, seconds, notes: sounding };
}

export const containerBits = (bits) => (bits <= 8 ? 8 : bits <= 16 ? 16 : 24);

// `count` bytes of a whole number, low byte first, as setInt16, setUint32 and the 24-bit writes of the original do
function write(bytes, value, count) {
  let rest = value;
  for (let i = 0; i < count; i++) {
    const low = ((rest % 256) + 256) % 256;
    bytes.push(low);
    rest = (rest - low) / 256;
  }
}

function text(bytes, s) {
  const codes = s.utf16Codes();
  for (let i = 0; i < codes.length; i++) bytes.push(codes[i]);
}

export function encodeWav(samples, rate, bits) {
  const width = containerBits(bits) / 8;
  const frames = samples.length;
  const bytes = [];
  text(bytes, "RIFF");
  write(bytes, 36 + frames * width, 4);
  text(bytes, "WAVE");
  text(bytes, "fmt ");
  write(bytes, 16, 4);
  write(bytes, 1, 2);
  write(bytes, 1, 2);
  write(bytes, rate, 4);
  write(bytes, rate * width, 4);
  write(bytes, width, 2);
  write(bytes, width * 8, 2);
  text(bytes, "data");
  write(bytes, frames * width, 4);
  const top = Math.pow(2, width * 8 - 1) - 1;
  // `for…of`: in an index loop that hands `bytes` to a function, a read of samples a render built is possibly empty
  for (const sample of samples) {
    const v = Math.round(sample * top);
    if (width === 1) bytes.push(v + 128);
    else write(bytes, v, width);
  }
  return bytes;
}

const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

export function base64(bytes) {
  const alphabet = B64.utf16Codes();
  const out = [];
  for (let i = 0; i < bytes.length; i += 3) {
    const n = ((bytes[i] ?? 0) << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
    out.push(alphabet[(n >> 18) & 63] ?? 0);
    out.push(alphabet[(n >> 12) & 63] ?? 0);
    out.push(i + 1 < bytes.length ? alphabet[(n >> 6) & 63] ?? 0 : 61);
    out.push(i + 2 < bytes.length ? alphabet[n & 63] ?? 0 : 61);
  }
  return fromUtf16Codes(out, 0);
}

export function exportWav(name, settings, written, envs, mods, heard, phrase) {
  const patch = patchOfRecord(name, settings, written, envs, mods, heard, phrase);
  const out = renderedAll(patch.settings, patch.ops, patch.mods, patch.phrase);
  return { name: name + ".wav", type: "audio/wav", bytes: encodeWav(out.samples, out.rate, patch.settings.bits) };
}
