// A Program's tool calls in a Claude artifact: it calls `claude.use("mcp")` with the server, or the call, the core made
// and hands back what was said, as JSON. The core decides everything else (whether a tool is called, what a listing
// proves, what a reply means); this knows only where the bytes go. What comes back is outside data.

import { createClaudeUse, write } from "./claude-use.js";

/** A rejection as the core reads it. @param {unknown} e */
function rejection(e) {
  const err = /** @type {{ code?: unknown, message?: unknown }} */ (e ?? {});
  return { error: { code: err.code, message: err.message } };
}

/**
 * @param {Parameters<typeof createClaudeUse>[0]} deps
 */
export function createTools(deps) {
  const host = createClaudeUse(deps);
  const mcp = () => host.capability("mcp", (c) => typeof c?.listTools === "function" && typeof c?.callTool === "function");

  /**
   * What `mcp` lists of `server`: `{ result }`, `{ error }` (empty for one that does not come in time) or `{ missing }`
   * for no `mcp`. Never rejects.
   * @param {string} server
   * @returns {Promise<string>}
   */
  async function list(server) {
    try {
      const tools = await mcp();
      if (!tools) return write({ missing: "mcp" });
      const said = await host.within(async () => {
        try {
          return { result: await tools.listTools(server) };
        } catch (e) {
          return rejection(e);
        }
      });
      return write(said ?? { error: {} });
    } catch {
      return "";
    }
  }

  /**
   * Makes the core's `call` (`{ server, tool, input }`, as JSON, the input the JSON text of an object) and answers what
   * came of it: `{ result }`, `{ error }`, or `{ missing }` where nothing was called. It has no time limit, is never
   * retried and takes no stored answer. Never rejects.
   * @param {string} call
   * @returns {Promise<string>}
   */
  async function perform(call) {
    try {
      const { server, tool, input } = JSON.parse(call);
      const args = JSON.parse(input);
      const tools = await mcp();
      if (!tools) return write({ missing: "mcp" });
      try {
        return write({ result: await tools.callTool(server, tool, args, { cache: false }) });
      } catch (e) {
        return write(rejection(e));
      }
    } catch {
      return "";
    }
  }

  return { list, perform };
}
