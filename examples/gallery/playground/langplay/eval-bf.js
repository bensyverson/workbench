// Runs the tree of the Brainfuck grammar: a tape of 30,000 cells that wrap at 256. Nodes by rule
// name: Program, Block, Loop, Op. `,` reads no input, so it stores 0.
import { fail, guarded, kidsOf, line, needKid } from "./evalkit.js";

const TAPE = 30000;
const MAX_STEPS = 200000;

const shown = (c) => (c === 10 ? "\n" : c >= 32 && c < 127 ? String.fromCharCode(c) : `\\x${c.toString(16).padStart(2, "0")}`);

export function evaluateBf(root, text) {
  return guarded((lines) => {
    if (root.r !== "Program") fail(`the evaluator reads trees whose start rule is named Program; this grammar starts at '${root.r}'`);
    // Flatten to instructions; a loop's two brackets point at each other.
    const code = [];
    function block(b) {
      for (const k of b.k) {
        if (k.r === "Op") code.push({ c: text[k.s], j: 0 });
        else if (k.r === "Loop") {
          const open = code.length;
          code.push({ c: "[", j: 0 });
          block(needKid(k, "Block"));
          code.push({ c: "]", j: open });
          code[open].j = code.length - 1;
        } else fail(`the evaluator does not know a '${k.r}' node`);
      }
    }
    block(needKid(root, "Block"));
    const tape = new Uint8Array(TAPE);
    let ptr = 0, pc = 0, steps = 0, out = "", farthest = 0;
    const report = () => {
      const o = out.split("\n");
      lines.push(line("head", "output"));
      for (const l of o.slice(0, 40)) lines.push(line("code", l === "" ? " " : l));
      const used = [];
      for (let i = 0; i <= farthest && used.length < 16; i++) if (tape[i] !== 0) used.push(`[${i}]=${tape[i]}`);
      lines.push(line("text", `${steps} steps; pointer at ${ptr}; non-zero cells: ${used.length ? used.join(" ") : "none"}`));
    };
    try {
      while (pc < code.length) {
        if (++steps > MAX_STEPS) fail(`stopped after ${MAX_STEPS.toLocaleString("en-US")} steps: the program may loop forever`);
        const { c, j } = code[pc];
        if (c === "+") tape[ptr]++;
        else if (c === "-") tape[ptr]--;
        else if (c === ">") { if (++ptr >= TAPE) fail(`the pointer ran off the right end of the ${TAPE}-cell tape`); farthest = Math.max(farthest, ptr); }
        else if (c === "<") { if (--ptr < 0) fail("the pointer ran off the left end of the tape"); }
        else if (c === ".") out += shown(tape[ptr]);
        else if (c === ",") tape[ptr] = 0;
        else if (c === "[") { if (tape[ptr] === 0) pc = j; }
        else if (tape[ptr] !== 0) pc = j;
        pc++;
      }
    } catch (err) {
      report();
      throw err;
    }
    report();
    return out.replace(/\n/g, "⏎");
  });
}
