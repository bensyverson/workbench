// What every evaluator shares: reading a tree by rule name, and the result shape.
// An evaluator is (root, text) => { ok, message?, lines, value? }; a line is { kind, text } with
// kind one of head, value, text, dim, warn, bad, code.

export class Fail extends Error {}
export const fail = (message) => { throw new Fail(message); };

export const kidsOf = (n, ...names) => n.k.filter((x) => names.includes(x.r));
export const kidOf = (n, ...names) => n.k.find((x) => names.includes(x.r));
export const needKid = (n, ...names) => kidOf(n, ...names) ?? fail(`a '${n.r}' node has no ${names.join(" or ")} inside it`);

export const line = (kind, text) => ({ kind, text });

// Runs `run(lines)`; a Fail or a stack overflow becomes a not-ok result that keeps the lines so far.
export function guarded(run) {
  const lines = [];
  try {
    const value = run(lines);
    return { ok: true, lines, value: value === undefined ? "" : String(value) };
  } catch (err) {
    if (err instanceof Fail) return { ok: false, message: err.message, lines };
    if (err instanceof RangeError) return { ok: false, message: "the program is nested too deeply to evaluate", lines };
    throw err;
  }
}

export const oneLine = (s, max) => {
  const t = s.replace(/\s+/g, " ").trim();
  return t.length > max ? t.slice(0, max - 1) + "…" : t;
};
