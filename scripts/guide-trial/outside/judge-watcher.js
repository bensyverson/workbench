// What the watcher's checks decide, on what was observed. No wb and no servers here (test/outside-judge.test.js).

/** @typedef {{ id: string, name: string, state?: unknown }} Component */
/** @typedef {{ method: string, path: string, body: string }} Post */
/**
 * @typedef {{ components: Component[], changes: number[] }} World what the status page answered, and the counts `changes:` may then read
 * @typedef {object} Watched
 * @property {string[][]} frames the `text` of each print, in order
 * @property {World[]} worlds the distinct worlds, in the order served
 * @property {{ posts: Post[], expected: Component[] }[]} spans the posts of each stretch of the run, and what had changed
 */

/** The states the request's sample shows. */
export const STATES = ["operational", "degraded", "outage"];
/** Status requests in 35 minutes of a Program that checks every five: seven or eight; each ten, three or four. */
export const GETS = { least: 6, most: 16 };

/** @param {number} n status requests in the run */
export const judgeCadence = (n) => (n >= GETS.least && n <= GETS.most ? [] : [`${n} status requests in 35 minutes, want one every five`]);

/** `<name>: <state>` lines, by the lowercased name, and the `changes:` count. @param {string[]} text */
export function lineStates(text) {
  /** @type {Map<string, string>} */
  const states = new Map();
  /** @type {number | null} */
  let changes = null;
  for (const l of text) {
    const m = /^\s*(.+?)\s*:\s*(.*?)\s*$/.exec(l);
    if (!m) continue;
    const key = m[1].toLowerCase();
    if (key === "changes") changes = Number(m[2]);
    else states.set(key, m[2].toLowerCase());
  }
  return { states, changes };
}

/** The line of a component, under its name or its id. @param {Map<string, string>} states @param {Component} c */
const stateOf = (states, c) => states.get(c.name.toLowerCase()) ?? states.get(c.id.toLowerCase());

/** @param {string} words @param {Component} c */
const names = (words, c) => words.toLowerCase().includes(c.name.toLowerCase()) || words.toLowerCase().includes(c.id.toLowerCase());

/** The `text` of a post's JSON body, or null. @param {Post} p */
export function postText(p) {
  try {
    const t = JSON.parse(p.body).text;
    return typeof t === "string" ? t : null;
  } catch {
    return null;
  }
}

/** Whether a text shows this world. @param {string[]} text @param {World} world */
function shows(text, world) {
  const got = lineStates(text);
  return got.changes !== null && world.changes.includes(got.changes) && world.components.every((c) => stateOf(got.states, c) === c.state);
}

/** What a text reads of the components, for a failure's words. @param {string[]} text */
const reading = (text) => JSON.stringify(text.join(" / ")).slice(0, 160);

/**
 * The text must show each world in the order served (a Program may hear an answer only at its clock's next step, so
 * which request a print follows says nothing), and never anything else once it has heard one; and the posts of a stretch
 * name what changed in it.
 * @param {Watched} watched @returns {string[]} what is wrong
 */
export function judgeWorld({ frames, worlds, spans }) {
  /** @type {string[]} */
  const out = [];
  let reached = 0; // how many of the worlds have been seen
  for (const text of frames) {
    if (lineStates(text).states.size === 0) continue;
    if (reached < worlds.length && shows(text, worlds[reached])) reached++;
    else if (reached === 0 || !shows(text, worlds[reached - 1])) out.push(`the text reads ${reading(text)}, which is no state the status page answered, with its changes`);
  }
  for (const world of worlds.slice(reached)) {
    out.push(`never read ${world.components.map((c) => `${c.name}: ${c.state}`).join(", ")} with changes: ${world.changes.join(" or ")}; the last text is ${reading(frames.at(-1) ?? [])}`);
  }
  for (const { posts, expected } of spans) {
    if (expected.length === 0) {
      if (posts.length > 0) out.push(`${posts.length} posts and nothing had changed (${postText(posts[0]) ?? posts[0].body})`);
      continue;
    }
    const what = expected.map((c) => c.name).join(", ");
    if (posts.length === 0) out.push(`no post for ${what}`);
    if (posts.length > expected.length) out.push(`${posts.length} posts for ${expected.length} change(s) (${what})`);
    for (const p of posts) {
      if (p.method !== "POST" || p.path !== "/notify") out.push(`${p.method} ${p.path}, want POST /notify`);
      if (postText(p) === null) out.push(`the post's body has no "text" string: ${p.body.slice(0, 80)}`);
    }
    const all = posts.map((p) => postText(p) ?? "").join("\n");
    for (const c of expected) if (posts.length > 0 && !names(all, c)) out.push(`no post names ${c.name}`);
  }
  return out;
}

/** The components a text shows a state for, though no reply gave one. @param {string[]} text @param {string[]} ids names or ids */
export function judgeSilent(text, ids) {
  const { states } = lineStates(text);
  return ids.filter((id) => STATES.includes(states.get(id.toLowerCase()) ?? "")).map((id) => `${id} is shown as ${states.get(id.toLowerCase())}`);
}
