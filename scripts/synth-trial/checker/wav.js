// A RIFF/WAVE reader for the checker: 16-bit PCM only, and it says what is wrong with any other file.

/**
 * @typedef {{ ok: boolean, problem?: string, rate?: number, channels?: number, bits?: number, frames?: number, samples?: number[] }} Wav
 */

/** @param {Uint8Array} bytes @returns {Wav} */
export function parseWav(bytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 44) return { ok: false, problem: `the file is too short for a WAV header: ${bytes?.length ?? 0} bytes` };
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (/** @type {number} */ at) => String.fromCharCode(v.getUint8(at), v.getUint8(at + 1), v.getUint8(at + 2), v.getUint8(at + 3));
  if (tag(0) !== "RIFF") return { ok: false, problem: `the file starts with "${tag(0)}", not RIFF` };
  if (tag(8) !== "WAVE") return { ok: false, problem: `the RIFF form is "${tag(8)}", not WAVE` };
  if (v.getUint32(4, true) !== bytes.length - 8) return { ok: false, problem: `the RIFF size says ${v.getUint32(4, true)}, and the file is ${bytes.length - 8} bytes after its first 8` };
  let at = 12;
  /** @type {{ format: number, channels: number, rate: number, byteRate: number, align: number, bits: number } | null} */
  let fmt = null;
  while (at + 8 <= bytes.length) {
    const id = tag(at);
    const size = v.getUint32(at + 4, true);
    if (id === "fmt ") {
      if (size < 16 || at + 8 + size > bytes.length) return { ok: false, problem: `the fmt chunk is ${size} bytes` };
      fmt = { format: v.getUint16(at + 8, true), channels: v.getUint16(at + 10, true), rate: v.getUint32(at + 12, true), byteRate: v.getUint32(at + 16, true), align: v.getUint16(at + 20, true), bits: v.getUint16(at + 22, true) };
    } else if (id === "data") {
      if (!fmt) return { ok: false, problem: "the data chunk comes before the fmt chunk" };
      if (fmt.format !== 1) return { ok: false, problem: `the format is ${fmt.format}, not 1 (PCM)` };
      if (fmt.bits !== 16) return { ok: false, problem: `the file is ${fmt.bits}-bit, not 16` };
      if (fmt.channels < 1 || fmt.channels > 2) return { ok: false, problem: `${fmt.channels} channels: the checker reads one or two` };
      if (fmt.align !== fmt.channels * 2 || fmt.byteRate !== fmt.rate * fmt.align) return { ok: false, problem: `the fmt chunk's block align (${fmt.align}) or byte rate (${fmt.byteRate}) does not follow from ${fmt.channels} channel(s), 16 bits, ${fmt.rate} Hz` };
      if (at + 8 + size > bytes.length) return { ok: false, problem: `the data chunk says ${size} bytes, and only ${bytes.length - at - 8} follow` };
      if (size % fmt.align !== 0) return { ok: false, problem: `the data chunk's ${size} bytes are not a whole number of ${fmt.align}-byte frames` };
      const { align, rate, channels, bits } = fmt;
      const frames = size / align;
      const samples = Array.from({ length: frames }, (_, i) => v.getInt16(at + 8 + i * align, true) / 32768);
      return { ok: true, rate, channels, bits, frames, samples };
    }
    at += 8 + size + (size % 2);
  }
  return { ok: false, problem: fmt ? "the file has no data chunk" : "the file has no fmt chunk" };
}
