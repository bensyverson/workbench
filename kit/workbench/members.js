// Port families in a composition, as functions of data (names, a handle's record form, a family's members), so that
// whatever checks a workbench Program can call them: the ports a family's members make, which member of a `to` family
// each of .wire, .wireEach and .leave covers, and the wires .wireEach stands for. Nothing here reads a builder.

/** The input a `to` member names. @typedef {{ part: string, side: "in", name: string, member?: string }} To */
/** A member as a port's name: `<port>.<member>`. @param {string} port @param {string} member */
export const portName = (port, member) => `${port}.${member}`;

/** The input a `to` member names, as a port's name in its part. @param {To} to */
export const inputName = (to) => (to.member === undefined ? to.name : portName(to.name, to.member));

/**
 * One port per member of one side's families, keyed `<port>.<member>`: the family's seam, note, default, required and
 * delivery; a `to` member takes the seam of the input it names, whole (null when `namedPort` does not know it). Each
 * carries `of`, its family port and member.
 * @param {Record<string, any>} families  the Dialect's, by port @param {Record<string, Record<string, { to?: To }>>} members  by port, as lowering hands them on
 * @param {(to: To) => any} namedPort  the input a `to` member names, as its Dialect declares it, or undefined
 * @returns {Record<string, any>}
 */
export function familyPorts(families, members, namedPort) {
  /** @type {Record<string, any>} */
  const out = {};
  for (const [port, family] of Object.entries(families)) {
    const { family: kind, of: _, seam, seamText, name: __, ...rest } = family;
    for (const [member, m] of Object.entries(members[port] ?? {})) {
      const name = portName(port, member);
      const named = kind === "to" && m.to ? namedPort(m.to) : undefined;
      out[name] = { ...rest, name, seam: kind === "to" ? named?.seam ?? null : seam, seamText: kind === "to" ? named?.seamText ?? null : seamText, of: { port, member }, ...(m.to ? { to: m.to } : {}) };
    }
  }
  return out;
}

/** @typedef {{ part: string, port: string, members: Array<{ member: string, to: To }> }} ToFamily  one `to` family of one part */
/**
 * What covers the members of the `to` families. `wired` holds each member a .wire starts from and `left` each a
 * .leave names, as `<part>.<port>.<member>`; `each` is the .wireEach calls, by family.
 * @param {ToFamily[]} families @param {Set<string>} wired @param {Set<string>} left @param {Array<{ part: string, port: string }>} each
 * @returns {{ expand: Array<{ call: number, from: { part: string, port: string, member: string }, to: To }>, uncovered: Array<{ part: string, port: string, member: string, to: To }>, both: string[], empty: number[] }}
 *   `expand`: for each .wireEach call (its index in `each`), one wire per member that no .wire starts from and no
 *   .leave names; `uncovered`: members no line covers; `both`: members both wired and left; `empty`: .wireEach calls
 *   whose family has no member
 */
export function coverage(families, wired, left, each) {
  /** @type {ReturnType<typeof coverage>} */
  const out = { expand: [], uncovered: [], both: [...left].filter((k) => wired.has(k)), empty: [] };
  each.forEach((e, call) => {
    const f = families.find((x) => x.part === e.part && x.port === e.port);
    if (f && !f.members.length) out.empty.push(call);
  });
  for (const f of families) {
    const call = each.findIndex((e) => e.part === f.part && e.port === f.port);
    for (const { member, to } of f.members) {
      const key = `${f.part}.${portName(f.port, member)}`;
      if (wired.has(key) || left.has(key)) continue;
      if (call < 0) out.uncovered.push({ part: f.part, port: f.port, member, to });
      else out.expand.push({ call, from: { part: f.part, port: f.port, member }, to });
    }
  }
  return out;
}
