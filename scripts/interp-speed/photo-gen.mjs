// Writes the photo filter's step-cost workload: the gallery entry's own functions (`examples/photo-filter/packages/darkroom`,
// inlined verbatim but for `export` -> `pub`) under a one-job Program `run`, so `program-step.mjs` can time what one
// `step` of the page does. Jobs: `preview` (the on-screen copy refiltered after a slider moves), `tone` and `smear`
// (one slice of the full-size save). The example is never written to.
//   node scripts/interp-speed/photo-gen.mjs preview|tone|smear <out.bench> [<w>x<h> preview, default 480x300] [<w>x<h> save, default 1600x1000]
//   node --no-liftoff scripts/interp-speed/program-step.mjs run:30:<out.bench>
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const at = (rel) => fileURLToPath(new URL(`../../${rel}`, import.meta.url));
const size = (s, fallback) => (s ?? fallback).split("x").map(Number);
const [job, out, previewSize, saveSize] = process.argv.slice(2);
if (!["preview", "tone", "smear"].includes(job) || !out) {
  console.error("usage: photo-gen.mjs preview|tone|smear <out.bench> [<w>x<h> preview] [<w>x<h> save]");
  process.exit(2);
}
const [pw, ph] = size(previewSize, "480x300");
const [sw, sh] = size(saveSize, "1600x1000");

const text = readFileSync(at("examples/photo-filter/packages/darkroom/darkroom.bench"), "utf8");
const lib = text
  .slice(0, text.indexOf("pub language Darkroom"))
  .replace(/^bench 1\n/, "")
  .replace(/^use view .*$/m, "")
  .replace(/^export builder Darkroom \{\}\n/m, "")
  .replace(/^export /gm, "pub ");

const steps = {
  preview: { count: pw * ph * 4, init: `Held(src: pattern(${pw * ph * 4}))`, step: `st.shown = filtered(st.src, ${pw}, ${ph}, LOOK)` },
  tone: {
    init: `Held(a: Bytes(count: ${sw * sh * 4}))`,
    step: `let next = min(${sw * sh}, st.at + SLICE)
    tone(&st.a, st.at, next, LOOK)
    st.at = if next == ${sw * sh} { 0 } else { next }`,
  },
  smear: {
    init: `Held(a: Bytes(count: ${sw * sh * 4}), b: Bytes(count: ${sw * sh * 4}))`,
    step: `let next = min(${sh}, st.at + max(1, SLICE / ${sw}))
    smear(st.a, &st.b, st.at, next, ${sw}, 4, ${sw * 4}, reach(LOOK.blur, ${sw}, ${sh}))
    st.at = if next == ${sh} { 0 } else { next }`,
  },
}[job];

writeFileSync(
  out,
  `bench 1
${lib}
let LOOK: Look = Look(bright: 20, contrast: 15, blur: 8, gray: true)

fn pattern(count: int) -> Bytes {
  var b = Bytes(count: count)
  for i in 0 ..< count {
    b[i] = u8((i * 7 + i / 5) % 256)
  }
  return b
}

pub builder Job {}

record Held { src: Bytes = Bytes(count: 0), shown: Bytes = Bytes(count: 0), a: Bytes = Bytes(count: 0), b: Bytes = Bytes(count: 0), at: int = 0 }

pub language Job {
  fn clock(p: Job) -> Clock { return .tick(seconds: 1 / 30) }
  fn init(p: Job) -> Held { return ${steps.init} }
  fn step(st: inout Held, p: Job) {
    ${steps.step}
  }
}

pub let run = Job()
`,
);
console.log(`wrote ${out}`);
