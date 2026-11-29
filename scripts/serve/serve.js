// The dev server the workbench pages are opened from: a static file server that sends `Cache-Control: no-store` on
// every response, so a page reload always runs the files on disk. `python3 -m http.server` sends no cache header, and
// a browser then keeps a kit module by heuristic freshness; after a kit change the page can run the old module and
// report an old error at an old line. The kit's modules are ordinary static imports, so the page cannot bust them
// itself: the server is where a reload is made to refresh.
//
// Usage: node scripts/serve/serve.js [port] [root]     (defaults: 8765, the repository root)

import { createServer } from "node:http";
import { createReadStream, realpathSync } from "node:fs";
import { realpath, stat } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** @type {Record<string, string>} */
const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".md": "text/markdown; charset=utf-8",
  ".csv": "text/csv; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".ico": "image/x-icon",
  ".wasm": "application/wasm",
  ".woff2": "font/woff2",
};

/**
 * A request listener over `root` that never lets a client cache a response.
 * @param {string} root  an absolute path
 * @returns {import("node:http").RequestListener}
 */
function handler(root) {
  const base = root.endsWith(sep) ? root : root + sep;
  // the root's own real path, which a link inside it is checked against (a link out of it is 404)
  const realRoot = (() => { try { return realpathSync(root); } catch { return root; } })();
  const realBase = realRoot.endsWith(sep) ? realRoot : realRoot + sep;
  return (req, res) => {
    /**
     * @param {number} status @param {string} body @param {string} [type]
     */
    const send = (status, body, type = "text/plain; charset=utf-8") => {
      res.writeHead(status, { "content-type": type, "cache-control": "no-store", "content-length": String(Buffer.byteLength(body)) });
      res.end(req.method === "HEAD" ? undefined : body);
    };
    if (req.method !== "GET" && req.method !== "HEAD") return send(405, "method not allowed\n");
    /** @type {string} */
    let pathname;
    try { pathname = decodeURIComponent(new URL(req.url ?? "/", "http://localhost").pathname); }
    catch { return send(400, "bad path\n"); }
    const target = resolve(root, `.${pathname}`);
    // a percent-encoded ".." decodes after the URL parser has run, so check the resolved path, not the text
    if (target !== root && !target.startsWith(base)) return send(404, "not found\n");
    /**
     * @param {string} path @param {number} size
     */
    const file = (path, size) => {
      res.writeHead(200, { "content-type": MIME[extname(path).toLowerCase()] ?? "application/octet-stream", "cache-control": "no-store", "content-length": String(size) });
      if (req.method === "HEAD") res.end();
      else createReadStream(path).on("error", () => res.destroy()).pipe(res);
    };
    /** The real path of a path under the root: null when it is missing or a link takes it out of the root. @param {string} path */
    const inside = async (path) => {
      const real = await realpath(path).catch(() => null);
      return real !== null && (real === realRoot || real.startsWith(realBase)) ? real : null;
    };
    void (async () => {
      const real = await inside(target);
      /** @type {import("node:fs").Stats | null} */
      const info = real === null ? null : await stat(real).catch(() => null);
      if (real === null || info === null) {
        send(404, "not found\n");
        return;
      }
      if (info.isDirectory()) {
        // relative imports in the page resolve against its URL, so a folder without its slash is the slashed URL
        if (!pathname.endsWith("/")) {
          const { pathname: raw, search } = new URL(req.url ?? "/", "http://localhost");
          res.writeHead(301, { location: `${raw}/${search}`, "cache-control": "no-store", "content-length": "0" });
          res.end();
          return;
        }
        const index = await inside(resolve(real, "index.html"));
        const found = index === null ? null : await stat(index).catch(() => null);
        if (index === null || found === null || !found.isFile()) send(404, "not found\n");
        else file(index, found.size);
        return;
      }
      if (info.isFile()) file(real, info.size);
      else send(404, "not found\n");
    })();
  };
}

/**
 * Starts the server. Port 0 picks a free one.
 * @param {{ root?: string, port?: number, host?: string }} [options]
 * @returns {Promise<{ url: string, port: number, close: () => Promise<void> }>}
 */
export async function serve({ root = process.cwd(), port = 8765, host = "127.0.0.1" } = {}) {
  const theRoot = resolve(root);
  const server = createServer(handler(theRoot));
  await new Promise((ok, fail) => { server.once("error", fail); server.listen({ port, host }, () => ok(undefined)); });
  const address = server.address();
  const actual = typeof address === "object" && address !== null ? address.port : port;
  return {
    url: `http://${host}:${actual}`,
    port: actual,
    close: () => new Promise((ok, fail) => {
      server.closeAllConnections(); // a keep-alive fetch would otherwise hold the close open
      server.close((e) => (e ? fail(e) : ok()));
    }),
  };
}

const invoked = process.argv[1] === undefined ? null : pathToFileURL(resolve(process.argv[1])).href;
if (invoked === import.meta.url) {
  const [portText, rootText] = process.argv.slice(2);
  const port = portText === undefined ? 8765 : Number(portText);
  if (!Number.isInteger(port) || port < 0 || port > 65535) {
    console.error("serve: the port must be a whole number from 0 to 65535");
    process.exit(2);
  }
  const root = rootText === undefined ? fileURLToPath(new URL("../../", import.meta.url)) : rootText;
  const server = await serve({ root, port });
  console.log(`serving ${resolve(root)} at ${server.url}: every response is no-store, so a reload runs what is on disk`);
}
