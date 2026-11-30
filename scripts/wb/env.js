// Node's side of the loader (kit/core/load.js's LoadEnv): kit/define and kit/workbench by file URL, and a
// package's or a workbench file's modules from `data:` URLs.

import { renderDiagnostics } from "../../kit/page/host/view-check.js";

const kit = (/** @type {string} */ path) => new URL(`../../kit/${path}`, import.meta.url).href;

/** @type {import("../../kit/core/load.js").LoadEnv} */
export const ENV = Object.freeze({
  urls: Object.freeze({ define: kit("define/index.js"), workbench: kit("workbench/index.js") }),
  makeUrl: (/** @type {string} */ text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (/** @type {string} */ url) => import(url),
  renderCheck: renderDiagnostics,
});
