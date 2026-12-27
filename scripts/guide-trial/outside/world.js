// The harness's own services on this machine: an HTTP server that logs what reaches it, a `chat` model and an MCP tool
// server on top of it, and the marks a script leaves to say which part of the run a request came in. Nothing real is called.
import { createServer } from "node:http";

/** @typedef {{ method: string, path: string, query: Record<string, string>, headers: Record<string, string>, body: string }} Seen */
/** @typedef {{ status?: number, headers?: Record<string, string>, body?: string } | null} Reply `null` never answers */

/**
 * A server on a free loopback port. @param {(seen: Seen, nth: number) => Reply} answer `nth` counts the requests before this one
 * @returns {Promise<{ origin: string, log: Seen[], close: () => void }>}
 */
export async function serve(answer) {
  /** @type {Seen[]} */
  const log = [];
  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      const url = new URL(req.url ?? "/", "http://localhost");
      const seen = {
        method: req.method ?? "",
        path: url.pathname,
        query: Object.fromEntries(url.searchParams),
        headers: /** @type {Record<string, string>} */ (req.headers),
        body,
      };
      log.push(seen);
      const reply = answer(seen, log.length - 1);
      if (reply === null) return;
      res.writeHead(reply.status ?? 200, { "content-type": "application/json", ...reply.headers });
      res.end(reply.body ?? "");
    });
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", () => done(undefined)));
  const address = /** @type {import("node:net").AddressInfo} */ (server.address());
  return {
    origin: `http://127.0.0.1:${address.port}`,
    log,
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

/** A Chat Completions reply holding `text`. @param {string} text @returns {Reply} */
export const chatReply = (text) => ({ body: JSON.stringify({ choices: [{ message: { role: "assistant", content: text }, finish_reason: "stop" }] }) });

/** The turns of a Chat Completions request. @param {Seen} seen @returns {{ role: string, content: string }[]} */
export function chatTurns(seen) {
  try {
    return JSON.parse(seen.body).messages ?? [];
  } catch {
    return [];
  }
}

/**
 * The answer of an MCP server (with `initialize`, the older form) to one message. `call` answers `tools/call`; a `null`
 * text never answers.
 * @param {string} message @param {object[]} tools @param {(name: string, args: Record<string, unknown>) => string | null} call
 * @returns {Reply}
 */
export function mcpReply(message, tools, call) {
  const m = JSON.parse(message);
  if (m.id === undefined) return { status: 202 };
  const result = (/** @type {object} */ r) => ({ body: JSON.stringify({ jsonrpc: "2.0", id: m.id, result: r }) });
  if (m.method === "initialize") return result({ protocolVersion: "2025-11-25", capabilities: { tools: {} }, serverInfo: { name: "mail", version: "1" } });
  if (m.method === "tools/list") return result({ tools });
  if (m.method === "tools/call") {
    const text = call(m.params.name, m.params.arguments ?? {});
    return text === null ? null : result({ content: [{ type: "text", text }], isError: false });
  }
  return { body: JSON.stringify({ jsonrpc: "2.0", id: m.id, error: { code: -32601, message: "no such method" } }) };
}
