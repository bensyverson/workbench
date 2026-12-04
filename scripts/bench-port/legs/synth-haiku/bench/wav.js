// A mono RIFF/WAVE written by hand (original/wav.js).
import { patchOfRecord } from "./patch.js";
import { renderAll } from "./render.js";

// The container is the smallest of 8, 16 and 24 bits that holds the patch's bit depth.
export function containerBits(bits) {
  return bits <= 8 ? 8 : bits <= 16 ? 16 : 24;
}

// `n` bytes of `v` in little-endian order, as numbers from 0 to 255 (v taken modulo 2^(8n)).
function le(out, v, n) {
  let x = v;
  for (let i = 0; i < n; i++) {
    const byte = ((x % 256) + 256) % 256;
    out.push(byte);
    x = Math.floor(x / 256);
  }
}

// The bytes of a text (ASCII) in order.
function text(out, s) {
  const codes = s.utf16Codes();
  for (let i = 0; i < codes.length; i++) out.push(codes[i] ?? 0);
}

export function encodeWav(samples, rate, bits) {
  const width = containerBits(bits) / 8;
  const frames = samples.length;
  const out = [];
  text(out, "RIFF"); le(out, 36 + frames * width, 4); text(out, "WAVE");
  text(out, "fmt "); le(out, 16, 4); le(out, 1, 2); le(out, 1, 2);
  le(out, rate, 4); le(out, rate * width, 4); le(out, width, 2); le(out, width * 8, 2);
  text(out, "data"); le(out, frames * width, 4);
  const top = Math.pow(2, width * 8 - 1) - 1;
  for (let i = 0; i < frames; i++) {
    const v = Math.round((samples[i] ?? 0) * top);
    if (width === 1) {
      out.push(v + 128);                 // 8-bit WAV is unsigned
    } else {
      le(out, v, width);                 // two's complement, little-endian
    }
  }
  return out;
}

const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// Base64 by hand: a pure function, with no Buffer or btoa.
export function base64(bytes) {
  const alphabet = B64.utf16Codes();
  const codes = [];
  const groups = Math.ceil(bytes.length / 3);
  for (let g = 0; g < groups; g++) {
    const i = 3 * g;
    const n = ((bytes[i] ?? 0) << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
    codes.push(alphabet[(n >> 18) & 63] ?? 0);
    codes.push(alphabet[(n >> 12) & 63] ?? 0);
    codes.push(i + 1 < bytes.length ? (alphabet[(n >> 6) & 63] ?? 0) : 61);
    codes.push(i + 2 < bytes.length ? (alphabet[n & 63] ?? 0) : 61);
  }
  return fromUtf16Codes(codes, 0);
}

// The file: { name, type, bytes } for a record (the args adapter gives the record's patch form, see proposals.js).
export function exportWav(record) {
  const patch = patchOfRecord(record);
  const r = renderAll(patch, patch.phrase);
  return { name: record.name + ".wav", type: "audio/wav", bytes: encodeWav(r.samples, r.rate, patch.settings.bits) };
}
