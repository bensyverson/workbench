// A mono RIFF/WAVE written by hand.
import { patchOfRecord } from "./patch.js";
import { renderAll } from "./render.js";

export const containerBits = (bits) => (bits <= 8 ? 8 : bits <= 16 ? 16 : 24);

function pushText(bytes, s) {
  for (const c of s.utf16Codes()) bytes.push(c & 255);
}

// Little-endian, `count` bytes of `value` as a DataView writes an integer.
function pushInt(bytes, value, count) {
  const v = value >>> 0;
  for (let i = 0; i < count; i++) bytes.push((v >>> (8 * i)) & 255);
}

export function encodeWav(samples, rate, bits) {
  const width = containerBits(bits) / 8;
  const frames = samples.length;
  const bytes = [];
  pushText(bytes, "RIFF");
  pushInt(bytes, 36 + frames * width, 4);
  pushText(bytes, "WAVE");
  pushText(bytes, "fmt ");
  pushInt(bytes, 16, 4);
  pushInt(bytes, 1, 2);
  pushInt(bytes, 1, 2);
  pushInt(bytes, rate, 4);
  pushInt(bytes, rate * width, 4);
  pushInt(bytes, width, 2);
  pushInt(bytes, width * 8, 2);
  pushText(bytes, "data");
  pushInt(bytes, frames * width, 4);
  const top = Math.pow(2, width * 8 - 1) - 1;
  for (const s of samples) {
    const v = Math.round(s * top);
    if (width === 1) {
      bytes.push((v + 128) & 255); // 8-bit WAV is unsigned
    } else {
      bytes.push(v & 255);
      bytes.push((v >> 8) & 255);
      if (width === 3) bytes.push((v >> 16) & 255);
    }
  }
  return bytes;
}

const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PAD = 61; // "="

export function base64(bytes) {
  const digits = B64.utf16Codes();
  const codes = [];
  const count = bytes.length;
  for (let i = 0; i < count; i += 3) {
    const n = ((bytes[i] ?? 0) << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
    codes.push(digits[(n >> 18) & 63] ?? PAD);
    codes.push(digits[(n >> 12) & 63] ?? PAD);
    codes.push(i + 1 < count ? digits[(n >> 6) & 63] ?? PAD : PAD);
    codes.push(i + 2 < count ? digits[n & 63] ?? PAD : PAD);
  }
  return fromUtf16Codes(codes, 0);
}

export function exportWav(name, settings, recordOps, envs, mods, heard, phrase) {
  const patch = patchOfRecord(name, settings, recordOps, envs, mods, heard, phrase);
  const made = renderAll(patch, patch.phrase);
  return { name: name + ".wav", type: "audio/wav", bytes: encodeWav(made.samples, made.rate, patch.settings.bits) };
}
