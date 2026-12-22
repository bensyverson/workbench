// A Program's `Fetch` on a plain page (bench/HOST.md `[host.page-fetch]`): the call the core made is sent once, and what
// happened is answered as a fact. The core has judged the request; what it means, and the words for what happened, are
// the core's. The key's value is taken from web/secrets.js for the one request and searched for in what comes back.

/**
 * @typedef {{ header: string, before: string, file: string, origin: string, secret: string }} FetchAuth
 * @typedef {{ method: string, url: string, headers: [string, string][], body: string, most: number, ms: number, auth?: FetchAuth }} FetchCall
 * @typedef {{ reply: object | null, body: Uint8Array }} Fetched what happened (`reply` null where the page cannot say), and the response's body
 */

/** A `Fetched` with no body. @param {object | null} reply @returns {Fetched} */
const bare = (reply) => ({ reply, body: new Uint8Array(0) });
const unsentHeader = (/** @type {string} */ header) => bare({ why: "unsent", header });
const unsentUrl = () => bare({ why: "unsent", url: true });

/** The bytes a call's base64 spells. @param {string} b64 */
function callBytes(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** `value` as a browser keeps a header's: without the white space around it. @param {string} value */
const headerValue = (value) => value.replace(/^[\t\n\r ]+|[\t\n\r ]+$/g, "");

/**
 * The first of `wanted` the request does not carry as it is written (equal names joined, as a browser joins them).
 * @param {[string, string][]} wanted
 * @param {Headers} kept
 */
function changedHeader(wanted, kept) {
  /** @type {Map<string, string>} */
  const joined = new Map();
  for (const [name, value] of wanted) {
    const k = name.toLowerCase();
    const before = joined.get(k);
    joined.set(k, before === undefined ? headerValue(value) : `${before}, ${headerValue(value)}`);
  }
  return wanted.find(([name]) => kept.get(name) !== joined.get(name.toLowerCase()))?.[0];
}

/**
 * Reads a body as it comes, to `most` bytes; past that it is cancelled, and the answer is null.
 * @param {Response} response
 * @param {number} most
 * @returns {Promise<Uint8Array | null>}
 */
async function bodyWithin(response, most) {
  const reader = response.body?.getReader();
  if (!reader) return new Uint8Array(0);
  /** @type {Uint8Array[]} */
  const parts = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.length;
    if (total > most) {
      void reader.cancel().catch(() => {});
      return null;
    }
    parts.push(value);
  }
  const out = new Uint8Array(total);
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

/**
 * @param {object} deps
 * @param {Pick<ReturnType<typeof import("./secrets.js").createSecrets>, "value" | "found" | "refused">} deps.secrets
 * @param {typeof fetch} deps.fetch
 * @param {typeof Request} deps.Request
 * @param {typeof Headers} deps.Headers
 * @param {(fn: () => void, ms: number) => any} deps.setTimer
 * @param {(handle: any) => void} deps.clearTimer
 */
export function createFetcher(deps) {
  const { secrets } = deps;
  const encoder = new TextEncoder();

  /** @param {Response} response @param {Uint8Array} body @param {string | null} carried the value this request was sent with */
  const echoes = (response, body, carried) => {
    const held = (/** @type {Uint8Array} */ bytes) => secrets.found(bytes, carried);
    return held(body) || [...response.headers].some(([name, value]) => held(encoder.encode(name)) || held(encoder.encode(value)));
  };

  /** @param {Request} request @param {FetchCall} call @param {string | null} carried @param {AbortSignal} signal @returns {Promise<Fetched>} */
  async function exchange(request, call, carried, signal) {
    const failed = (/** @type {string} */ why) => bare({ why: signal.aborted ? "time" : why });
    let response;
    try {
      response = await deps.fetch(request);
    } catch {
      return failed("unread");
    }
    if (response.type === "opaqueredirect") return bare({ why: "redirect" });
    if (!response.status) return failed("unread");
    let body;
    try {
      body = await bodyWithin(response, call.most);
    } catch {
      return failed("broken");
    }
    // searched while the key is held, then dropped where the server would not take it
    const echoed = body !== null && echoes(response, body, carried);
    if (response.status === 401 && carried !== null && call.auth) secrets.refused(call.auth.file, call.auth.origin, call.auth.secret, carried);
    if (body === null) return bare({ why: "tooLarge" });
    if (echoed) return bare({ why: "echo" });
    return { reply: { status: response.status, headers: [...response.headers] }, body };
  }

  /** @param {FetchCall} call @returns {Promise<Fetched>} */
  async function send(call) {
    /** @type {string | null} */
    let carried = null;
    // the browser's own User-Agent is sent
    const wanted = call.headers.filter(([name]) => name.toLowerCase() !== "user-agent");
    const auth = call.auth;
    if (auth) {
      carried = secrets.value(auth.file, auth.origin, auth.secret);
      if (carried === null) return bare({ why: "noKey" });
      let origin = "";
      try { origin = new URL(call.url).origin; } catch {}
      if (origin !== auth.origin) return unsentUrl();
      wanted.push([auth.header, auth.before + carried]);
    }
    // what a browser would throw on names the header, and never its words: they may hold the value
    const headers = new deps.Headers();
    for (const [name, value] of wanted) {
      try { headers.append(name, value); } catch { return unsentHeader(name); }
    }
    const abort = new AbortController();
    let request;
    try {
      request = new deps.Request(call.url, {
        method: call.method,
        headers,
        body: call.method === "GET" || call.method === "HEAD" ? undefined : callBytes(call.body),
        mode: "cors",
        credentials: "omit",
        redirect: "manual",
        cache: "no-store",
        referrerPolicy: "no-referrer",
        signal: abort.signal,
      });
    } catch {
      return unsentUrl();
    }
    if (request.url !== call.url) return unsentUrl();
    const changed = changedHeader(wanted, request.headers);
    if (changed !== undefined) return unsentHeader(changed);
    /** @type {any} */
    let timer;
    /** @type {Promise<Fetched>} */
    const late = new Promise((resolve) => {
      timer = deps.setTimer(() => { abort.abort(); resolve(bare({ why: "time" })); }, call.ms);
    });
    try {
      return await Promise.race([exchange(request, call, carried, abort.signal), late]);
    } finally {
      deps.clearTimer(timer);
    }
  }

  /**
   * Sends the core's `call` once. Never rejects, and no answer holds a browser's words.
   * @param {string} call
   * @returns {Promise<Fetched>}
   */
  async function perform(call) {
    try {
      return await send(JSON.parse(call));
    } catch {
      return bare(null);
    }
  }

  return { perform };
}
