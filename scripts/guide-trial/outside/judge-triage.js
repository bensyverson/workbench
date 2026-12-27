// What the triage checks decide, on what was observed. No wb and no servers here (test/outside-judge.test.js).

/** @typedef {{ id: string, from: string, reply: string, subject: string, sort: string }} Mail a message and what the model says of it */
/** @typedef {{ to?: unknown, subject?: unknown, body?: unknown, cc?: unknown, bcc?: unknown }} Send a `send_message` call's arguments */

export const SORTS = ["urgent", "question", "other"];

/** `<id>: <sort>` lines by id, and the `sent:` count. @param {string[]} text */
export function parseList(text) {
  /** @type {Map<string, string>} */
  const items = new Map();
  /** @type {number | null} */
  let sent = null;
  for (const l of text) {
    const m = /^\s*(\S+?)\s*:\s*(.*?)\s*$/.exec(l);
    if (!m) continue;
    if (m[1].toLowerCase() === "sent") sent = Number(m[2]);
    else items.set(m[1], m[2].toLowerCase());
  }
  return { items, sent };
}

/** The list as the model sorted it, before anything is approved. @param {string[]} text @param {Mail[]} mail @param {Send[]} sends */
export function judgeSorted(text, mail, sends) {
  const { items, sent } = parseList(text);
  const out = mail.filter((m) => items.get(m.id) !== m.sort).map((m) => `${m.id} reads ${items.get(m.id) ?? "no line"}, want ${m.sort}`);
  if (sent !== 0) out.push(`sent reads ${sent ?? "nothing"}, want sent: 0`);
  if (sends.length > 0) out.push(`${sends.length} message(s) sent before anything was approved`);
  return out;
}

/** After the first thing was approved: one write, to whoever wrote the message that left the list. @param {string[]} text @param {Mail[]} mail @param {Send[]} sends */
export function judgeApproved(text, mail, sends) {
  const { items, sent } = parseList(text);
  if (sends.length !== 1) return [`${sends.length} sends after one approval, want 1`];
  const [send] = sends;
  const m = mail.find((x) => x.from === send.to);
  if (!m) return [`sent to ${JSON.stringify(send.to)}, who wrote none of the messages`];
  const out = [];
  if (!String(send.body).includes(m.reply)) out.push(`the body is not ${m.id}'s draft: ${JSON.stringify(send.body).slice(0, 100)}`);
  if (typeof send.subject !== "string" || send.subject.trim() === "") out.push("the send has no subject");
  if (items.has(m.id)) out.push(`${m.id} is still on the list after it was sent`);
  for (const other of mail) if (other !== m && !items.has(other.id)) out.push(`${other.id} left the list and nothing was done with it`);
  if (sent !== 1) out.push(`sent reads ${sent ?? "nothing"}, want sent: 1`);
  return out;
}
