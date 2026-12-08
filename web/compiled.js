// The imports of the core's wasm: the three it calls to run compiled code, `instantiate`, `release` and `call`, and
// `beat`, the core's word every `BEAT_STEPS` steps of any run that it is still working (leaf UMQGmf's design doc).
// Generic on purpose: it knows no language, no program and no function name. The core hands
// over the bytes of a module it made; this compiles and instantiates them against the core's own
// exports and puts the module's exports in the core's function table, where the core calls them
// without JavaScript on the path but for the entry call, which `call` wraps so a throw (the
// engine's stack running out) is a status the core reads. Every failure is a negative code, so
// nothing unwinds through the core. Self-contained (no imports, no outer names) so a Worker's source can embed it.

/**
 * @param {() => any} getExports the core instance's exports, read at call time (the core is
 *   instantiated after its imports are made)
 * @param {() => void} [onBeat] what a heartbeat does (the run worker tells the page; elsewhere nothing)
 * @returns {{ env: { instantiate(ptr: number, len: number, block: number): number, release(first: number, n: number): void, call(slot: number, args: number, result: number): number, beat(): void } }}
 */
export function coreImports(getExports, onBeat = () => {}) {
  /** Cleared ranges of the table, by length, ready to be set again. @type {Map<number, number[]>} */
  const free = new Map();
  return {
    env: {
      instantiate(ptr, len, block) {
        try {
          const x = getExports();
          const mod = new WebAssembly.Module(new Uint8Array(x.memory.buffer, ptr, len).slice());
          /** @type {Record<string, Record<string, any>>} */
          const imports = { env: { memory: x.memory, block: new WebAssembly.Global({ value: "i32", mutable: false }, block) } };
          for (const i of WebAssembly.Module.imports(mod)) {
            if (i.kind !== "function") continue;
            // The core exports `<name>` for the `env` module and `<module>_<name>` for any other.
            const f = x[i.module === "env" ? i.name : `${i.module}_${i.name}`];
            if (typeof f !== "function") return -2;
            (imports[i.module] ??= {})[i.name] = f;
          }
          const inst = new WebAssembly.Instance(mod, imports);
          const names = WebAssembly.Module.exports(mod).filter((e) => e.kind === "function").map((e) => e.name);
          const table = x.__indirect_function_table;
          const reuse = free.get(names.length)?.pop();
          const first = reuse ?? table.grow(names.length);
          names.forEach((n, i) => table.set(first + i, inst.exports[n]));
          return first;
        } catch {
          return -1;
        }
      },
      call(slot, args, result) {
        try {
          return getExports().__indirect_function_table.get(slot)(args, result);
        } catch {
          return -1;
        }
      },
      release(first, n) {
        try {
          const table = getExports().__indirect_function_table;
          for (let i = 0; i < n; i++) table.set(first + i, null);
          if (!free.has(n)) free.set(n, []);
          /** @type {number[]} */ (free.get(n)).push(first);
        } catch {
          // A table that cannot clear a slot keeps the module alive; nothing else depends on it.
        }
      },
      beat() {
        try {
          onBeat();
        } catch {
          // a heartbeat that cannot be told is a missed word, never a fault in the run
        }
      },
    },
  };
}
