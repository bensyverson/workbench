import { defineGrammar, name, data, opt, program, handle } from "kit/define";
import { screenDialect } from "./lang.dialect.js";

const options = () => opt(data({ "delay?": "boolean" }));

export const screen = defineGrammar(screenDialect, {
  root: "screen",
  constructs: {
    screen: {
      opens: [name()],
      slots: {
        part:     { kind: "decl", args: [program("part")] },
        wireEach: { kind: "decl", args: [handle("out", { of: "part", family: true }), options()] },
        wire:     { kind: "decl", args: [handle("out", { of: "part" }), handle("in", { of: "part" }), options()] },
        leave:    { kind: "decl", args: [handle("out", { of: "part" })] },
      },
      check: checkDeliveries,
    },
  },
});

// A handle's record form, spelled as the author wrote it.
function spell(h) {
  const member = h.member === undefined ? "" : `.${h.member}`;
  return `${h.part}.${h.side}.${h.name}${member}`;
}

// Why output port `a` cannot feed input port `b`, or null.
function misfit(a, b) {
  if (a.kind !== b.kind) return `one is ${a.kind} and the other is ${b.kind}`;
  if (!Object.hasOwn(a, "fields") || !Object.hasOwn(b, "fields"))
    return a.seam === b.seam ? null : `${a.seam} is not ${b.seam}`;
  for (const [field, want] of Object.entries(b.fields)) {
    if (!Object.hasOwn(a.fields, field)) {
      if (!Object.hasOwn(want, "default")) return `the input needs '${field}', which is not sent`;
    } else if (a.fields[field].type !== want.type) {
      return `'${field}' is sent as ${a.fields[field].type} and taken as ${want.type}`;
    }
  }
  for (const field of Object.keys(a.fields))
    if (!Object.hasOwn(b.fields, field)) return `'${field}' is sent, and the input does not take it`;
  return null;
}

function checkDeliveries(record, ctx) {
  const parts = record.part ?? {};
  const wires = record.wire ?? [];
  const eaches = record.wireEach ?? [];
  const leaves = record.leave ?? [];

  const portOf = (h) => {
    const port = ctx.programs[h.part][h.side][h.name];
    return h.member === undefined ? port : port.members[h.member];
  };
  const isToFamily = (port) => Object.hasOwn(port, "family") && port.family === "to";

  const wired = new Set(wires.map(([from]) => spell(from)));

  const left = new Set();
  leaves.forEach((h, index) => {
    const at = { slot: "leave", index };
    const from = spell(h);
    if (h.member === undefined || !isToFamily(ctx.programs[h.part].out[h.name]))
      ctx.error("R006", `.leave takes one thing a part says it sends to a named input, and '${from}' is not one.`,
        { at, tip: "delete this line: an output nobody wires is already undelivered" });
    else if (left.has(from))
      ctx.error("R007", `'${from}' is left twice.`, { at, tip: "delete this line" });
    else if (wired.has(from))
      ctx.error("R007", `'${from}' is both wired and left.`, { at, tip: "delete the .leave or the .wire" });
    left.add(from);
  });

  // Every delivery this screen makes: the written wires, then what each .wireEach stands for.
  const deliveries = wires.map(([from, to], index) =>
    ({ from, to, at: { slot: "wire", index }, line: `.wire(${spell(from)}, ${spell(to)})` }));

  const eached = new Set();
  eaches.forEach(([family], index) => {
    const at = { slot: "wireEach", index };
    const port = ctx.programs[family.part].out[family.name];
    const text = spell(family);
    if (!isToFamily(port)) {
      ctx.error("R001", `'${text}' does not say where its members go, so .wireEach cannot deliver them.`,
        { at, tip: "write one .wire(<member>, <input>) for each member" });
      return;
    }
    eached.add(text);
    const members = Object.entries(port.members);
    if (members.length === 0)
      ctx.error("R002", `'${text}' sends nothing, so this line delivers nothing.`,
        { at, tip: `delete this line, or give '${family.part}' a mark` });
    for (const [member, memberPort] of members) {
      const from = { ...family, member };
      const source = spell(from);
      if (wired.has(source) || left.has(source)) continue;
      const target = memberPort.to;
      if (!Object.hasOwn(parts, target.part)) {
        ctx.error("R003", `'${source}' goes to '${target.part}.in.${target.name}', and this screen does not hold '${target.part}'.`,
          { at, tip: `add .part(${target.part}), or .leave(${source}), or .wire(${source}, <another input>)` });
        continue;
      }
      deliveries.push({ from, to: target, at, line: `.wireEach(${text})` });
    }
  });

  const fed = new Map();
  for (const d of deliveries) {
    const input = spell(d.to);
    const why = misfit(portOf(d.from), portOf(d.to));
    if (why !== null)
      ctx.error("R004", `'${spell(d.from)}' cannot feed '${input}': ${why}.`,
        { at: d.at, tip: `wire '${spell(d.from)}' to an input that takes what it sends, or .leave it if it is a member of a family that names inputs` });
    if (fed.has(input))
      ctx.error("R005", `'${input}' is fed twice: by '${spell(fed.get(input).from)}' (${fed.get(input).line}) and by '${spell(d.from)}' (${d.line}).`,
        { at: d.at, tip: `keep one: delete a .wire, or .wire one source to another input, or .leave(<the source to drop>)` });
    else fed.set(input, d);
  }

  // Nothing a part says it sends may go unmentioned.
  for (const part of Object.keys(parts)) {
    for (const [name, port] of Object.entries(ctx.programs[part].out)) {
      if (!isToFamily(port) || eached.has(`${part}.out.${name}`)) continue;
      for (const [member, memberPort] of Object.entries(port.members)) {
        const source = `${part}.out.${name}.${member}`;
        if (wired.has(source) || left.has(source)) continue;
        const input = `${memberPort.to.part}.in.${memberPort.to.name}`;
        ctx.error("R008", `'${source}' is sent, and no line delivers or leaves it.`,
          { at: { slot: "part", name: part },
            tip: `add .wireEach(${part}.out.${name}), or .wire(${source}, ${input}), or .leave(${source})` });
      }
    }
  }
}
