// Runs probe.html in a headless Chromium-family browser (Chrome, Brave) over the DevTools protocol and prints its JSON.
// `node scripts/canvas-limit/chrome.mjs [browser-binary]`; README.md. (`--dump-dom` hangs in headless Brave here.)
import { spawn } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const bin = process.argv[2] ?? "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser";
const port = 9300 + Math.floor(Math.random() * 500);
const page = new URL("./probe.html", import.meta.url).href;
const child = spawn(
  bin,
  ["--headless", "--disable-gpu", `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), "canvas-limit-"))}`, "about:blank"],
  { stdio: "ignore" },
);
try {
  let target;
  for (let i = 0; i < 100 && !target; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = list.find((t) => t.type === "page");
    } catch {}
    if (!target) await new Promise((r) => setTimeout(r, 200));
  }
  if (!target) throw new Error("the browser's DevTools port never answered");
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let id = 0;
  const pending = new Map();
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    pending.get(d.id)?.(d);
  };
  const send = (method, params = {}) => new Promise((r) => {
    pending.set(++id, r);
    ws.send(JSON.stringify({ id, method, params }));
  });
  await send("Page.enable");
  await send("Page.navigate", { url: page });
  for (let i = 0; i < 300; i++) {
    const r = await send("Runtime.evaluate", { expression: "document.getElementById('out')?.textContent" });
    const v = r.result?.result?.value;
    if (v && v !== "running") {
      console.log(v);
      break;
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  ws.close();
} finally {
  child.kill();
}
