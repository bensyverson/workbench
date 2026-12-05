// A worker thread that hosts one core, for measure.mjs: the spike's editor core or the product's.
import { parentPort, workerData } from "node:worker_threads";
import { readFileSync } from "node:fs";
import { makeCore } from "../../web/host.js";

const now = () => performance.timeOrigin + performance.now();
const { kind, wasmPath, spikeDriver } = workerData;
const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});

/** @type {(op: string, args: any[]) => { buf: any, t: { wrecv: number, wdone: number, wsend: number } }} */
let run;
if (kind === "product") {
  const core = makeCore(instance.exports);
  run = (op, args) => core.run(op, args);
} else {
  // The spike's driver, a classic script that defines makeCoreDriver.
  const d = new Function(spikeDriver + "; return makeCoreDriver;")()(instance);
  run = (op, args) => {
    const t = { wrecv: now(), wdone: 0, wsend: 0 };
    const buf = d[op](...args);
    t.wdone = t.wsend = now();
    return { buf, t };
  };
}

parentPort.on("message", (m) => {
  const wrecv = now();
  const r = run(m.op, m.args);
  r.t.wrecv = r.t.wrecv || wrecv;
  if (r.buf instanceof ArrayBuffer) parentPort.postMessage({ id: m.id, buf: r.buf, t: r.t }, [r.buf]);
  else parentPort.postMessage({ id: m.id, buf: r.buf, t: r.t });
});
parentPort.postMessage({ ready: true });
