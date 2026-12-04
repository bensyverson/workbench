// The worker for the sibling-file test; index.html's WORKER_SRC holds the same code.
let inst = null;
onmessage = async (e) => {
  const m = e.data;
  try {
    if (m.op === "ping") postMessage({ op: "pong" });
    else if (m.op === "inline") {
      inst = (await WebAssembly.instantiate(new Uint8Array(m.bytes))).instance;
      postMessage({ op: "ok", v: inst.exports.add(2, 3) });
    } else if (m.op === "fetch") {
      const r = await fetch(m.url);
      inst = (await WebAssembly.instantiate(await r.arrayBuffer())).instance;
      postMessage({ op: "ok", v: inst.exports.add(2, 3), type: r.headers.get("content-type") });
    } else if (m.op === "echo") postMessage({ op: "echo", buf: m.buf }, m.transfer ? [m.buf] : []);
  } catch (err) {
    postMessage({ op: "err", msg: (err && err.name ? err.name + ": " : "") + (err && err.message ? err.message : String(err)) });
  }
};
