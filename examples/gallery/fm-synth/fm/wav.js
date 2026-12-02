// A mono RIFF/WAVE written by hand: the file action, and the player's data URL.
import { patchOfRecord } from "./patch.js";
import { renderAll } from "./render.js";

// The container is the smallest of 8, 16 and 24 bits that holds the patch's bit depth.
export const containerBits = (bits) => (bits <= 8 ? 8 : bits <= 16 ? 16 : 24);

export function encodeWav(samples, rate, bits) {
  const width = containerBits(bits) / 8;
  const frames = samples.length;
  const bytes = new Uint8Array(44 + frames * width);
  const view = new DataView(bytes.buffer);
  const text = (at, s) => { for (let i = 0; i < s.length; i++) bytes[at + i] = s.charCodeAt(i); };
  text(0, "RIFF"); view.setUint32(4, 36 + frames * width, true); text(8, "WAVE");
  text(12, "fmt "); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, rate, true); view.setUint32(28, rate * width, true); view.setUint16(32, width, true); view.setUint16(34, width * 8, true);
  text(36, "data"); view.setUint32(40, frames * width, true);
  const top = Math.pow(2, width * 8 - 1) - 1;
  for (let i = 0; i < frames; i++) {
    const v = Math.round(samples[i] * top);
    if (width === 1) bytes[44 + i] = v + 128;                     // 8-bit WAV is unsigned
    else if (width === 2) view.setInt16(44 + i * 2, v, true);
    else { const at = 44 + i * 3; bytes[at] = v & 255; bytes[at + 1] = (v >> 8) & 255; bytes[at + 2] = (v >> 16) & 255; }
  }
  return bytes;
}

const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// Base64 by hand: a view is a pure function and runs where no Buffer or btoa is promised.
export function base64(bytes) {
  const parts = [];
  for (let i = 0; i < bytes.length; i += 3) {
    const n = (bytes[i] << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
    parts.push(B64[(n >> 18) & 63] + B64[(n >> 12) & 63] + (i + 1 < bytes.length ? B64[(n >> 6) & 63] : "=") + (i + 2 < bytes.length ? B64[n & 63] : "="));
  }
  return parts.join("");
}

export function exportWav({ record }) {
  const patch = patchOfRecord(record);
  const { samples, rate } = renderAll(patch, patch.phrase);
  return { name: `${record.name}.wav`, type: "audio/wav", bytes: encodeWav(samples, rate, patch.settings.bits) };
}
