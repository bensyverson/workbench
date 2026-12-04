// Loads bench_parse.wasm and exposes parseBench(src) with the JS parser's result
// shape ({ ok, tree, diagnostics }). The wasm takes UTF-16 code units, so every
// range is a JS string offset already.

/**
 * @param {BufferSource} bytes
 * @returns {Promise<{ parseBench: (src: string) => any, parseOnly: (src: string, iters: number) => number, parseRaw: (src: string) => string, instance: WebAssembly.Instance }>}
 */
export async function load(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const x = /** @type {any} */ (instance.exports);
  const decoder = new TextDecoder();

  /** Copies `src` into wasm memory as UTF-16 units; returns the pointer. @param {string} src */
  function put(src) {
    const ptr = x.bp_alloc(src.length);
    const units = new Uint16Array(x.memory.buffer, ptr, src.length);
    for (let i = 0; i < src.length; i++) units[i] = src.charCodeAt(i);
    return ptr;
  }

  /** The result JSON text. @param {string} src */
  function parseRaw(src) {
    const ptr = put(src);
    const out = x.bp_parse(ptr, src.length);
    const json = decoder.decode(new Uint8Array(x.memory.buffer, out, x.bp_result_len()));
    x.bp_free(ptr, src.length);
    return json;
  }

  return {
    instance,
    parseRaw,
    parseBench: (src) => JSON.parse(parseRaw(src)),
    /** Parses `iters` times inside wasm, with no JSON; for timing. */
    parseOnly(src, iters) {
      const ptr = put(src);
      const n = x.bp_parse_only(ptr, src.length, iters);
      x.bp_free(ptr, src.length);
      return n;
    },
  };
}

/** Node convenience: the .wasm next to this file, built by `cargo build --release --target wasm32-unknown-unknown`. */
export async function loadFromDisk() {
  const { readFileSync } = await import("node:fs");
  const url = new URL("./target/wasm32-unknown-unknown/release/bench_parse.wasm", import.meta.url);
  return load(readFileSync(url));
}
