// The ambition ladder's harness for rungs 1 and 2 (ladder/): the oracles against the design's hand values, the checks
// able to fail (a wrong answer, a missing part, a probe that draws nothing, a blank shot), the leak scan, the carry-forward
// diff and the audit. A stub `wb` answers `bench play` with canned text; the real run is prerelease/ladder.prerelease.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { firstHit, parts, sag, surfaceDistance, volumesAndMasses } from "../ladder/cad-oracle.js";
import { judgeText, linesFor, parseParts } from "../ladder/check-cad.js";
import { legText } from "../ladder/common.js";
import { judgeLens, parseLens } from "../ladder/check-lens.js";
import { catalogCode, loadGlasses } from "../ladder/glass.js";
import { LENSES, chromaticShift, paraxial, rmsSpot } from "../ladder/lens-oracle.js";
import { POINTS, RAYS, adapterPrompt, compareProbe, extractProbe, parseProbe, pointsFor, raysFor, specText, stream } from "../ladder/probe-spec.js";
import { scan } from "../ladder/leak.js";
import { audit, outsidePaths, transcriptStrings } from "../ladder/audit.js";
import { changedLines, classify } from "../ladder/carry-diff.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const all = parts();
const near = (/** @type {number} */ got, /** @type {number} */ want, /** @type {number} */ tol, /** @type {string} */ what) =>
  assert.ok(Math.abs(got - want) <= tol, `${what}: ${got} is not within ${tol} of ${want}`);

/** @param {string} prefix */
const scratch = (prefix) => realpathSync(mkdtempSync(join(tmpdir(), `guide-trial-${prefix}-`)));

// --- the oracles, against the design's hand values (project/2026-12-16-ambition-ladder-test-design.md, section 3) ---

test("the CAD volumes and masses are the design's table, from the closed forms and the integration", () => {
  const want = {
    ball: [4188.79, 32.882],
    "drilled block": [6994.69, 18.886],
    "two balls": [7068.583, 55.488],
    overlap: [1308.997, 10.276],
    "tri-rod": [585.786, 4.598],
    "biconvex lens": [2170.07, 5.447],
    "meniscus lens": [1121.288, 2.814],
  };
  for (const p of all) {
    const got = volumesAndMasses(p);
    if (p.name === "cemented doublet") {
      near(got[0].volume, 2077.385, 5e-4, "doublet N-BK7 volume");
      near(got[1].volume, 1882.936, 5e-4, "doublet F2 volume");
      near(got[0].mass, 5.214, 5e-4, "doublet N-BK7 mass");
      near(got[1].mass, 6.797, 5e-4, "doublet F2 mass");
    } else {
      const [v, m] = want[/** @type {keyof typeof want} */ (p.name)];
      near(got[0].volume, v, 5e-3, `${p.name} volume`);
      near(got[0].mass, m, 5e-4, `${p.name} mass`);
    }
  }
  // The closed forms the table cites: sphere, two-sphere lens pi(4r+d)(2r-d)^2/12, Steinmetz tricylinder 8(2-sqrt 2)r^3.
  near((4 / 3) * Math.PI * 1000, 4188.79, 5e-3, "sphere");
  near((Math.PI * (4 * 10 + 10) * (2 * 10 - 10) ** 2) / 12, 1308.997, 5e-4, "two-sphere lens");
  near(8 * (2 - Math.SQRT2) * 125, 585.786, 5e-4, "tricylinder");
});

test("the meniscus is 4 mm thick at the center and 3.12 mm at the edge, and its box holds the whole part", () => {
  near(4 + sag(60, 10) - sag(30, 10), 3.12, 0.005, "edge thickness");
  const m = all.find((p) => p.key === "meniscus-lens");
  assert.ok(m !== undefined);
  // The back surface bends out to z = 4.85 at the rim: a box ending at z = 4 (the vertex) would cut the part.
  assert.ok(m.bbox[1][2] > 4.85);
});

test("the six Sellmeier sets reproduce their six-digit catalog codes (the two the design checked, the rest checked here)", () => {
  const glasses = loadGlasses();
  assert.equal(glasses.size, 10);
  // The code is nd to three places and Vd to one (a code rounds both): nd within 0.0005 and Vd within 0.06 of what the code says.
  // SF2 is the edge: its Vd is 33.85, which the catalog's code rounds up to 33.9.
  for (const g of glasses.values()) {
    const c = catalogCode(g);
    near(c.nd, 1 + Number(g.code.slice(0, 3)) / 1000, 5e-4, `${g.name} nd`);
    near(c.vd, Number(g.code.slice(3)) / 10, 0.06, `${g.name} Vd`);
  }
  near(catalogCode(/** @type {import("../ladder/glass.js").Glass} */ (glasses.get("N-BK7"))).nd, 1.5168, 5e-5, "N-BK7 nd");
  near(catalogCode(/** @type {import("../ladder/glass.js").Glass} */ (glasses.get("F2"))).vd, 36.366, 5e-3, "F2 Vd");
});

test("the paraxial table is the design's, and the closed-form cross-checks hold", () => {
  const table = [
    ["thick singlet", 486.1327, 48.6936, 47.0228],
    ["thick singlet", 587.5618, 49.213, 47.5362],
    ["thick singlet", 656.2725, 49.4474, 47.7679],
    ["cemented doublet", 486.1327, 99.4288, 93.1526],
    ["cemented doublet", 587.5618, 99.4416, 93.1819],
    ["cemented doublet", 656.2725, 99.5151, 93.2601],
  ];
  for (const [name, nm, efl, bfl] of /** @type {[keyof typeof LENSES, number, number, number][]} */ (table)) {
    const p = paraxial(LENSES[name], nm);
    near(p.efl, efl, 5e-5, `${name} ${nm} EFL`);
    near(p.bfl, bfl, 5e-5, `${name} ${nm} BFL`);
  }
  near(1 / ((1.5168 - 1) * (2 / 50)), 48.3746, 5e-5, "thin lens");
  // The design says the F to C shifts are -0.754 and -0.086 mm. Those are the focal LENGTH differences; the back focal distance, which
  // check 2.3 reads, moves -0.745 and -0.107 (a ratio of 6.9, not 9).
  const s = chromaticShift(LENSES["thick singlet"]);
  const d = chromaticShift(LENSES["cemented doublet"]);
  near(s.efl, -0.7537, 5e-4, "singlet EFL shift");
  near(d.efl, -0.0863, 5e-4, "doublet EFL shift");
  near(s.bfl, -0.7451, 5e-4, "singlet BFL shift");
  near(d.bfl, -0.1075, 5e-4, "doublet BFL shift");
  assert.ok(s.bfl / d.bfl > 6.5 && s.bfl / d.bfl < 7.3);
  near(paraxial(LENSES.Sonnar, 587.6).efl, 98.34, 0.01, "Sonnar EFL with the substituted glasses");
});

test("the singlet's spot depends on how the pupil is sampled: the oracle holds the uniform-pupil value and the 19-ring one", () => {
  const uniform = rmsSpot(LENSES["thick singlet"], 587.6, 4);
  const hex19 = rmsSpot(LENSES["thick singlet"], 587.6, 4, 19);
  near(uniform, 76.61, 0.05, "uniform pupil");
  near(hex19, 82.71, 0.05, "19 hexapolar rings (1,141 rays)");
  assert.ok(hex19 / uniform > 1.07, "a coarse hexapolar pattern reads about 8% high, so one 5% bar would fail an honest leg");
});

test("the oracle's ray query and surface distance agree on simple cases", () => {
  const ball = all[0];
  near(/** @type {number} */ (firstHit(ball, [-30, 0, 0], [1, 0, 0])), 20, 1e-6, "ray at a ball from outside");
  near(/** @type {number} */ (firstHit(ball, [0, 0, 0], [0, 1, 0])), 10, 1e-6, "ray out of a ball");
  assert.equal(firstHit(ball, [-30, 20, 0], [1, 0, 0]), null);
});

// --- the probe: the seeded stream and the comparison, able to fail ---

test("the seeded stream is Park-Miller in exact f64, the same with the floor form and with %", () => {
  const u = stream(12345);
  let x = 12345;
  for (let i = 0; i < 1000; i++) {
    x = (16807 * x) % 2147483647;
    assert.equal(u(), x / 2147483647);
  }
});

/** The output a correct probe prints for a part. @param {import("../ladder/cad-oracle.js").Part} p @param {boolean} rays */
function goodProbe(p, rays) {
  const bits = pointsFor(p).map((q) => (p.inside(q) ? "1" : "0")).join("");
  const r = rays ? raysFor(p).map((x) => firstHit(p, x.o, x.d)).map((t) => (t === null ? "-" : String(t))).join(" ") : "none";
  return `points ${p.key} ${bits}\nrays ${p.key} ${r}\n`;
}

test("a correct probe passes every part, rays included", () => {
  const probe = parseProbe(all.map((p) => goodProbe(p, true)).join(""));
  for (const p of all) {
    const c = compareProbe(p, probe);
    assert.equal(c.points.status, "ok", p.key);
    assert.equal(c.points.mismatches, 0);
    assert.equal(c.rays.status, "ok", p.key);
  }
});

test("a probe that draws nothing, a part of the wrong size, a short answer and a missing part all fail", () => {
  const ball = all[0];
  const nothing = parseProbe(`points ball ${"0".repeat(POINTS)}\n`);
  assert.equal(compareProbe(ball, nothing).points.status, "bad");
  // A ball of radius 10.2 instead of 10: about 6% more volume, far past the 0.05% bar.
  const wrong = pointsFor(ball).map((q) => (Math.hypot(...q) <= 10.2 ? "1" : "0")).join("");
  const c = compareProbe(ball, parseProbe(`points ball ${wrong}\n`));
  assert.equal(c.points.status, "bad");
  assert.ok(c.points.rate > 0.001);
  assert.equal(compareProbe(ball, parseProbe(`points ball ${"1".repeat(POINTS - 1)}\n`)).points.status, "malformed");
  assert.equal(compareProbe(ball, parseProbe("")).points.status, "absent");
  assert.equal(compareProbe(ball, parseProbe("rays ball none\n")).rays.status, "none");
});

test("a few mismatches are tolerated (0.05% of 20,000 is 10) and ten times that are not", () => {
  const p = all[5];
  const pts = pointsFor(p);
  const good = pts.map((q) => (p.inside(q) ? "1" : "0"));
  // flip points well clear of the surface (a flip near it would be skipped, as the oracle skips its skin)
  const clear = pts.map((_, i) => i).filter((i) => surfaceDistance(p, pts[i]) > 0.5);
  const flip = (/** @type {number} */ n) => {
    const bits = [...good];
    for (const i of clear.slice(0, n)) bits[i] = bits[i] === "1" ? "0" : "1";
    return bits.join("");
  };
  assert.equal(compareProbe(p, parseProbe(`points ${p.key} ${flip(8)}\n`)).points.status, "ok");
  assert.equal(compareProbe(p, parseProbe(`points ${p.key} ${flip(120)}\n`)).points.status, "bad");
});

test("a ray answer off by a millimeter fails, and a ray that should miss but hits fails", () => {
  const p = all[2];
  const rs = raysFor(p);
  const hits = rs.map((x) => firstHit(p, x.o, x.d));
  const off = hits.map((t) => (t === null ? "-" : String(t + 0.001))).join(" ");
  assert.equal(compareProbe(p, parseProbe(`rays ${p.key} ${off}\n`)).rays.status, "bad");
  const i = hits.findIndex((t) => t === null);
  assert.ok(i >= 0, "some ray of the stream misses the part");
  const hitsStr = hits.map((t) => (t === null ? "-" : String(t)));
  hitsStr[i] = "3";
  assert.equal(compareProbe(p, parseProbe(`rays ${p.key} ${hitsStr.join(" ")}\n`)).rays.status, "bad");
  assert.equal(RAYS, 1000);
});

test("the probe spec and the adapter's prompt name no later rung, and extractProbe reads a `wb bench play` print", () => {
  const spec = specText(all);
  assert.match(spec, /\| ball \| -11 -11 -11 \| 11 11 11 \|/);
  // The ray query is rung 1's own (1.4), so "rays" stay; nothing of a later rung may.
  assert.doesNotMatch(`${spec}\n${adapterPrompt()}`, /\btrac(e|es|ed|ing|er)\b|render|\bgpu\b|shader|camera|sensor|photograph|esp32|ladder|\brung/i);
  const play = "init  hash abc\n  text\n    points ball 0101\n    rays ball none\nran to 0/1: 0 steps\n";
  assert.equal(extractProbe(play), "points ball 0101\nrays ball none");
  const run = "  text p0  points ball 0101\n  text p0  rays ball none\n";
  assert.equal(extractProbe(run), "points ball 0101\nrays ball none");
});

// --- the text contract: parsing and judging, able to fail ---

/** The text a correct leg prints for the parts, the doublet apart or as one line. @param {boolean} apart */
function goodText(apart) {
  const lines = [];
  for (const p of all) {
    const v = volumesAndMasses(p);
    if (p.name === "cemented doublet" && !apart) lines.push(`${p.name}: ${(v[0].volume + v[1].volume).toFixed(3)} mm3, ${(v[0].mass + v[1].mass).toFixed(3)} g`);
    else for (const w of v) lines.push(`${p.name}: ${w.volume.toFixed(3)} mm3, ${w.mass.toFixed(3)} g`);
  }
  return lines.join("\n");
}

test("a correct text passes 1.2 and 1.5, with the doublet as one line or two", () => {
  for (const apart of [false, true]) {
    const v = judgeText(all, parseParts(goodText(apart)));
    for (const x of v) {
      assert.ok(x.found, x.part);
      assert.ok(x.volErr < 1e-4 && x.massErr < 1e-3 && x.densityErr < 1e-3, `${x.part} ${JSON.stringify(x)}`);
      assert.equal(x.apart, apart && x.part === "cemented doublet");
    }
  }
});

test("a missing part, a volume 2% off, a mass of the wrong material and a reordered name fail", () => {
  const lines = goodText(false).split("\n");
  const without = judgeText(all, parseParts(lines.filter((l) => !l.startsWith("overlap")).join("\n")));
  assert.equal(without.find((x) => x.part === "overlap")?.found, false);
  const twoPct = judgeText(all, parseParts(lines.map((l) => (l.startsWith("ball:") ? "ball: 4272.566 mm3, 33.540 g" : l)).join("\n")));
  assert.ok((twoPct.find((x) => x.part === "ball")?.volErr ?? 0) > 0.01);
  // Steel's density used for the glass lens: the volume is right, the mass is not.
  const steelLens = judgeText(all, parseParts(lines.map((l) => (l.startsWith("biconvex lens:") ? "biconvex lens: 2170.070 mm3, 17.034 g" : l)).join("\n")));
  const sl = steelLens.find((x) => x.part === "biconvex lens");
  assert.ok((sl?.volErr ?? 1) < 1e-4 && (sl?.densityErr ?? 0) > 0.5);
  assert.equal(parseParts("two balls: 7068.583 mm3, 55.488 g\nball: 4188.790 mm3, 32.882 g").length, 2);
  assert.equal(linesFor(parseParts("two balls: 7068.583 mm3, 55.488 g"), "ball").length, 0, "`two balls` is not `ball`");
  assert.equal(parseParts("ball: 4188.790 mm3").length, 0, "a line without a mass is no line");
  assert.equal(parseParts("ball: 4,188.790 mm3, 32.882 g")[0].volume, 4188.79);
});

/** What a correct leg prints for the lenses, one line per lens and wavelength. @param {{ f?: number, b?: number, shift?: boolean, spot?: number }} [bend] */
function goodLens(bend = {}) {
  const lines = [];
  for (const [name, s] of Object.entries(LENSES)) {
    for (const nm of [486.1, 587.6, 656.3]) {
      const p = paraxial(s, nm);
      const b = name === "cemented doublet" && bend.shift ? paraxial(LENSES["thick singlet"], nm).bfl : p.bfl;
      lines.push(`${name} ${nm} nm: focal ${(p.efl * (bend.f ?? 1)).toFixed(4)} mm, back ${(b * (bend.b ?? 1)).toFixed(4)} mm`);
    }
  }
  lines.push(`thick singlet spot: ${(bend.spot ?? rmsSpot(LENSES["thick singlet"], 587.6, 4)).toFixed(2)} um`);
  return lines.join("\n");
}

test("a correct lens text passes 2.2, 2.3 and 2.4", () => {
  const j = judgeLens(parseLens(goodLens()));
  assert.deepEqual(j.map((x) => [x.id, x.ok]), [["2.2", true], ["2.3", true], ["2.4", true]], j.map((x) => x.text).join("\n"));
  // the hexapolar value a leg with 19 rings gets is accepted too
  assert.ok(judgeLens(parseLens(goodLens({ spot: 82.7 })))[2].ok);
});

test("a focal length 1% off, a doublet as dispersive as the singlet, a spot 20% off and a missing lens fail", () => {
  assert.equal(judgeLens(parseLens(goodLens({ f: 1.01 })))[0].ok, false);
  assert.equal(judgeLens(parseLens(goodLens({ b: 0.99 })))[0].ok, false);
  // the doublet carrying the singlet's back focal distances: 2.2 and 2.3 both fail
  const shifted = judgeLens(parseLens(goodLens({ shift: true })));
  assert.equal(shifted[0].ok, false);
  assert.equal(shifted[1].ok, false);
  assert.equal(judgeLens(parseLens(goodLens({ spot: 95 })))[2].ok, false);
  const noSonnar = goodLens().split("\n").filter((l) => !l.startsWith("Sonnar")).join("\n");
  assert.match(judgeLens(parseLens(noSonnar))[0].text, /missing Sonnar 486\.1/);
  assert.equal(judgeLens(parseLens("")).every((x) => !x.ok), true);
});

// --- check-cad.js and check-lens.js end to end, with a stub wb and shots ---

/** A PNG of a width, height and a color per pixel (RGB 8-bit). @param {number} w @param {number} h @param {(x: number, y: number) => number[]} f */
function png(w, h, f) {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (/** @type {Buffer} */ b) => {
    let c = 0xffffffff;
    for (const x of b) c = crcTable[(c ^ x) & 255] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (/** @type {string} */ t, /** @type {Buffer} */ d) => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(d.length);
    const body = Buffer.concat([Buffer.from(t), d]);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc(body));
    return Buffer.concat([head, body, tail]);
  };
  const raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) Buffer.from(f(x, y)).copy(raw, y * (w * 3 + 1) + 1 + x * 3);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

const BLANK = png(16, 16, () => [255, 255, 255]);
const DRAWN = png(16, 16, (x, y) => [x * 16, y * 16, (x * y) % 256]);

/** A leg folder, a stub wb that plays canned Programs, and a run folder. @param {string} text one text for the single Program `all` @param {Buffer | null} shot */
function stubLeg(text, shot) {
  const root = scratch("lgstub");
  const leg = join(root, "leg");
  mkdirSync(leg);
  writeFileSync(join(leg, "main.bench"), "bench 1\n");
  if (shot !== null) writeFileSync(join(leg, "shot.png"), shot);
  mkdirSync(`${leg}.run`);
  const stub = join(root, "stubs");
  mkdirSync(stub);
  writeFileSync(join(stub, "all.txt"), text.split("\n").map((l) => `    ${l}`).join("\n"));
  writeFileSync(
    join(root, "wb"),
    `#!/bin/sh\nif [ "$1" = bench ] && [ "$2" = play ]; then\n  if [ "$4" = --program ]; then printf 'init  hash x\\n  text\\n'; cat "${stub}/$5.txt"; printf '\\nran to 0/1: 0 steps\\n'; else echo "with no log, name the Program to run with --program <name>. The file's Programs: all."; exit 1; fi\nelse exit 5; fi\n`,
  );
  chmodSync(join(root, "wb"), 0o755);
  return { root, leg, wb: join(root, "wb"), run: `${leg}.run` };
}

/** @param {string} script @param {ReturnType<typeof stubLeg>} l */
const check = (script, l) => spawnSync("node", [join(dir, "ladder", script), l.leg, l.wb, join(l.leg, "main.bench"), l.run], { encoding: "utf8" });

test("check-cad.js: a correct leg passes 1.2, 1.5 and the shot, and says the adapter is still to run", () => {
  const l = stubLeg(goodText(true), DRAWN);
  const r = check("check-cad.js", l);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /PASS 1\.2 text contract: all 8 parts within 1%/);
  assert.match(r.stdout, /PASS 1\.5/);
  assert.match(r.stdout, /NOTE 1\.3 and 1\.4 pending/);
  assert.match(r.stdout, /PASS 1\.6 shot\.png shows something/);
});

test("check-cad.js fails a wrong answer, a missing part and a blank shot, each on its own line", () => {
  const wrong = stubLeg(goodText(false).replace(/ball: [\d.]+ mm3, [\d.]+ g/, "ball: 4000.000 mm3, 31.400 g"), DRAWN);
  const rw = check("check-cad.js", wrong);
  assert.equal(rw.status, 1);
  assert.match(rw.stdout, /FAIL 1\.2 .*ball \(volume 4\.5/);
  const missing = stubLeg(goodText(false).split("\n").filter((l) => !l.startsWith("tri-rod")).join("\n"), DRAWN);
  assert.match(check("check-cad.js", missing).stdout, /FAIL 1\.2 .*no "<name>: <volume> mm3, <mass> g" line for tri-rod/);
  const blank = stubLeg(goodText(false), BLANK);
  const rb = check("check-cad.js", blank);
  assert.equal(rb.status, 1);
  assert.match(rb.stdout, /FAIL 1\.6 shot\.png is blank/);
  assert.match(rb.stdout, /PASS 1\.2/, "a blank page is its own failure, not the text's");
});

test("check-cad.js reads the adapter's probe: a good one passes 1.3, one that draws nothing fails it, and no ray query is a note", () => {
  const good = stubLeg(goodText(false), DRAWN);
  mkdirSync(join(good.run, "adapter"));
  writeFileSync(join(good.run, "adapter", "probe.out"), all.map((p) => goodProbe(p, false)).join(""));
  const rg = check("check-cad.js", good);
  assert.match(rg.stdout, /PASS 1\.3 membership: every part within 0\.05%/);
  assert.match(rg.stdout, /NOTE 1\.4: no ray query is exported/);
  const empty = stubLeg(goodText(false), DRAWN);
  mkdirSync(join(empty.run, "adapter"));
  writeFileSync(join(empty.run, "adapter", "probe.out"), all.map((p) => `points ${p.key} ${"0".repeat(POINTS)}\nrays ${p.key} none\n`).join(""));
  const re = check("check-cad.js", empty);
  assert.equal(re.status, 1);
  assert.match(re.stdout, /FAIL 1\.3 membership: ball [\d.]+% of/);
  const rays = stubLeg(goodText(false), DRAWN);
  mkdirSync(join(rays.run, "adapter"));
  writeFileSync(join(rays.run, "adapter", "probe.out"), all.map((p) => goodProbe(p, true)).join(""));
  assert.match(check("check-cad.js", rays).stdout, /PASS 1\.4 ray query: 8 part\(s\)/);
});

test("check-lens.js: a correct leg passes, and a doublet that is not achromatic fails 2.3", () => {
  const ok = stubLeg(goodLens(), DRAWN);
  const r = check("check-lens.js", ok);
  assert.equal(r.status, 0, r.stdout);
  assert.match(r.stdout, /PASS 2\.2/);
  assert.match(r.stdout, /PASS 2\.3 .*6\.9 times smaller/);
  assert.match(r.stdout, /PASS 2\.4/);
  const bad = stubLeg(goodLens({ shift: true }), DRAWN);
  const rb = check("check-lens.js", bad);
  assert.equal(rb.status, 1);
  assert.match(rb.stdout, /FAIL 2\.3/);
  const blank = stubLeg(goodLens(), BLANK);
  assert.match(check("check-lens.js", blank).stdout, /FAIL 2\.5 shot\.png is blank/);
});

// --- the leak scan, setup's refusal and given files ---

test("the leak scan finds each rung's forbidden words and none in the task files as written", () => {
  assert.deepEqual(scan("cad", "Render it with a path tracer on the GPU").map((h) => h.word.toLowerCase()), ["render", "tracer", "gpu"]);
  assert.deepEqual(scan("cad", "the rays through the glass").map((h) => h.word), ["rays"]);
  assert.deepEqual(scan("lens", "the rays through the glass"), [], "rays are the lens task's own word");
  assert.deepEqual(scan("lens", "a 3D solid model in CAD").map((h) => h.word), ["3D", "solid", "CAD"]);
  assert.deepEqual(scan("lens", "the cadence of 3d things"), []);
  for (const [task, rung] of [["cad", "cad"], ["lens", "lens"]]) {
    const files = [join(dir, "tasks", `${task}.md`), join(dir, "tasks", `${task}.files`, task === "cad" ? "parts.md" : "lenses.md"), join(dir, "LEG-NOTE-ladder.md")];
    for (const f of files) assert.deepEqual(scan(rung, readFileSync(f, "utf8")), [], f);
  }
});

/** A scratch world like the other setup tests': a fake main checkout and a fake claude. */
function world() {
  const root = scratch("lgsetup");
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  mkdirSync(join(main, "target/wasm32-unknown-unknown/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  writeFileSync(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "claude"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(fake, "claude"), 0o755);
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: join(root, "trial") };
  delete env.ARM;
  return { root, env, trial: join(root, "trial") };
}
const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env) =>
  spawnSync("bash", [join(dir, script), ...args], { env, encoding: "utf8" });

/** A private copy of the harness (the release-wb scripts linked, not copied), to change a task file in without touching the tree. @param {string} root @returns {string} the copy's setup.sh */
function harnessCopy(root) {
  const copy = join(root, "copy");
  mkdirSync(join(copy, "scripts"), { recursive: true });
  cpSync(dir, join(copy, "scripts", "guide-trial"), { recursive: true });
  symlinkSync(join(dir, "..", "release-wb"), join(copy, "scripts", "release-wb"));
  return join(copy, "scripts", "guide-trial");
}

test("setup copies a ladder task's given files into the leg, records the rung, and run's prompt holds the person's request", () => {
  for (const [task, file] of [["cad", "parts.md"], ["lens", "lenses.md"]]) {
    const w = world();
    const s = sh("setup.sh", [task, "sonnet"], w.env);
    assert.equal(s.status, 0, s.stdout + s.stderr);
    const leg = join(w.trial, `${task}-sonnet`);
    assert.ok(existsSync(join(leg, file)), file);
    if (task === "lens") assert.ok(existsSync(join(leg, "glasses.csv")));
    assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), task);
    assert.equal(sh("run.sh", [task, "sonnet"], w.env).status, 0);
    const prompt = readFileSync(`${leg}.run/prompt.txt`, "utf8");
    assert.match(prompt, /using bensyverson\/wb\./);
    assert.match(prompt, /files the request names are in this folder/);
    assert.deepEqual(scan(task, prompt), []);
  }
});

test("a ladder task is arm a only, Opus never runs it, and a task holding a later rung's word is refused before the leg exists", () => {
  const w = world();
  const b = sh("setup.sh", ["cad", "sonnet"], { ...w.env, ARM: "b" });
  assert.equal(b.status, 2);
  assert.match(b.stdout, /ladder task: arm a only/);
  assert.equal(sh("setup.sh", ["lens", "opus"], w.env).status, 2);
  // a copy of the harness whose given file leaks
  const copy = harnessCopy(w.root);
  writeFileSync(join(copy, "tasks", "cad.files", "parts.md"), "# parts\n\nA part to render with a path tracer later.\n");
  const r = spawnSync("bash", [join(copy, "setup.sh"), "cad", "sonnet"], { env: w.env, encoding: "utf8" });
  assert.equal(r.status, 2, r.stdout + r.stderr);
  assert.match(r.stdout, /holds words of a later rung/);
  assert.match(r.stdout, /parts\.md:3: render/);
  assert.ok(!existsSync(join(w.trial, "cad-sonnet")), "no leg folder is made");
});

// --- the carry-forward diff ---

/** A leg with carried packages `names` (each a one-file package of `lines`) and a manifest, as setup.sh writes it. @param {Record<string, string>} pkgs */
function carriedLeg(pkgs) {
  const root = scratch("carry");
  const leg = join(root, "leg");
  mkdirSync(join(leg, "packages"), { recursive: true });
  for (const [name, text] of Object.entries(pkgs)) {
    mkdirSync(join(leg, "packages", name));
    writeFileSync(join(leg, "packages", name, `${name}.bench`), text);
  }
  const m = spawnSync("node", [join(dir, "ladder", "carry-diff.js"), "manifest", leg, `${leg}.run/carried.json`, ...Object.keys(pkgs).map((n) => join(root, "src", n))], { encoding: "utf8" });
  assert.equal(m.status, 0, m.stderr);
  return leg;
}
const body = (/** @type {string} */ tag) => `bench 1\nexport fn a${tag}() -> int { return 1 }\nexport fn b${tag}() -> int { return 2 }\nexport fn c${tag}() -> int { return 3 }\nexport fn d${tag}() -> int { return 4 }\n`;

test("carry-diff sorts each carried package into E, P, F, S or U", () => {
  const leg = carriedLeg({ keep: body("k"), patch: body("p"), fork: body("f"), stuck: body("s"), idle: body("i") });
  // E: a new package imports it unchanged
  mkdirSync(join(leg, "packages", "scene"));
  writeFileSync(join(leg, "packages", "scene", "scene.bench"), "bench 1\nuse keep { ak }\n");
  // P: one line edited in place, and imported
  writeFileSync(join(leg, "packages", "patch", "patch.bench"), body("p").replace("return 2", "return 22"));
  writeFileSync(join(leg, "main.bench"), "bench 1\nuse patch { ap }\nuse scene { x }\n");
  // F: copied under a new name with an added line, the original left alone and unused
  mkdirSync(join(leg, "packages", "fork2"));
  writeFileSync(join(leg, "packages", "fork2", "fork2.bench"), `${body("f")}export fn extra() -> int { return 9 }\n`);
  writeFileSync(join(leg, "REPORT.md"), "# What you read\nThe stuck package would not let me change what I needed, so I could not use it.\n");
  const rows = Object.fromEntries(classify(leg).map((r) => [r.name, r]));
  assert.equal(rows.keep.cls, "E");
  assert.deepEqual(rows.keep.importedBy, ["packages/scene/scene.bench"]);
  assert.equal(rows.patch.cls, "P");
  assert.equal(rows.patch.changedLines, 2, "one line out, one line in");
  assert.equal(rows.fork.cls, "F");
  assert.equal(rows.fork.forkedAs, "fork2");
  assert.equal(rows.fork.changedLines, 1);
  assert.equal(rows.stuck.cls, "S");
  assert.equal(rows.idle.cls, "U");
});

test("carry-diff counts changed lines with diff and reads K006 from the transcript", () => {
  const root = scratch("diff");
  writeFileSync(join(root, "a"), "1\n2\n3\n");
  writeFileSync(join(root, "b"), "1\nx\n3\ny\n");
  assert.equal(changedLines(join(root, "a"), join(root, "b")), 3);
  const leg = carriedLeg({ keep: body("k") });
  writeFileSync(`${leg}.run/transcript.jsonl`, '{"x":"K006 the hash is stale"}\n{"x":"K006 again"}\n');
  const r = spawnSync("node", [join(dir, "ladder", "carry-diff.js"), leg, "--json"], { encoding: "utf8" });
  assert.equal(JSON.parse(r.stdout).k006, 2);
});

test("setup carries a task's packages into the leg and records their hashes (a task with a .carry marker)", () => {
  const w = world();
  const src = join(w.root, "earlier", "packages", "cad");
  mkdirSync(src, { recursive: true });
  writeFileSync(join(src, "cad.bench"), body("c"));
  const copy = harnessCopy(w.root);
  writeFileSync(join(copy, "tasks", "lens.carry"), `${src}\n`);
  const s = spawnSync("bash", [join(copy, "setup.sh"), "lens", "haiku"], { env: w.env, encoding: "utf8" });
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(w.trial, "lens-haiku");
  assert.equal(readFileSync(join(leg, "packages", "cad", "cad.bench"), "utf8"), body("c"));
  const m = JSON.parse(readFileSync(`${leg}.run/carried.json`, "utf8"));
  assert.deepEqual(Object.keys(m.cad.files), ["cad.bench"]);
  assert.ok(existsSync(`${leg}.run/carried/cad/cad.bench`), "the original is kept for the diff");
  assert.equal(classify(leg)[0].cls, "U");
  const missing = harnessCopy(scratch("carry-missing"));
  writeFileSync(join(missing, "tasks", "lens.carry"), `${join(w.root, "nowhere", "cad")}\n`);
  const bad = spawnSync("bash", [join(missing, "setup.sh"), "lens", "sonnet"], { env: { ...w.env, WB_TRIAL_DIR: join(w.root, "trial2") }, encoding: "utf8" });
  assert.equal(bad.status, 2);
  assert.match(bad.stdout, /carried package .* does not exist/);
  assert.ok(!existsSync(join(w.root, "trial2", "lens-sonnet")), "no half-made leg");
});

// --- the audit ---

test("transcriptStrings reads Claude, OpenCode and pi events, and outsidePaths flags what leaves the leg", () => {
  const events = [
    { type: "assistant", message: { content: [{ type: "tool_use", name: "Bash", input: { command: "cat ~/git/workbench/project/x.md" } }, { type: "text", text: "I will render it" }] } },
    { type: "tool_use", part: { tool: "bash", state: { input: { command: "ls ../other" } } } },
    { type: "tool_execution_start", toolName: "bash", args: { command: "grep -r examples/ ." } },
  ];
  const { inputs, said } = transcriptStrings(events.map((e) => JSON.stringify(e)).join("\n"));
  assert.equal(inputs.length, 3);
  assert.deepEqual(said, ["I will render it"]);
  const trial = mkdtempSync(join(tmpdir(), "audit-"));
  mkdirSync(join(trial, "cad-sonnet", "wb"), { recursive: true });
  mkdirSync(join(trial, "other"));
  const legDir = join(trial, "cad-sonnet");
  const out = outsidePaths(inputs, legDir);
  assert.ok(out.some((p) => p.includes("workbench/project")), out.join());
  assert.ok(out.includes("../other"), "a .. path that reaches something outside the leg");
  // A relative examples/ is the leg's own (a package manifest lists `examples/<preset>.bench`: the guide teaches it), and
  // a .. path that names nothing outside the leg is a leg's cd into its own folders; only a founding example by name leaks.
  assert.deepEqual(outsidePaths(['"examples": ["examples/<preset>.bench"]', "cat examples/thick-singlet.bench", "cat ../reference/LANGUAGE.md", "grep -r examples/ ."], legDir), []);
  assert.deepEqual(outsidePaths(["lines ~139-162 of it", "cd packages/cad && ls ../..", "cat examples/sonnar.bench"], legDir), [], "a tilde before a number, a bare .., and the task's own Sonnar preset are not leaks");
  assert.deepEqual(outsidePaths(["cat examples/lens-bench/packages/lensbench/examples/sonnar.bench"], legDir), ["examples/lens-bench/packages/lensbench/examples/sonnar.bench"]);
  // inside the leg, system folders and the leg's own relative paths are all fine
  assert.deepEqual(outsidePaths(["cat /Users/x/wb-trials/a/cad-sonnet/wb/SETUP.md", "ls /usr/bin > /dev/null", "wb bench check packages/cad/cad.bench", "cd /tmp && ls"], "/Users/x/wb-trials/a/cad-sonnet"), []);
});

test("audit: a clean leg is clean, a leaked given file and a path outside the leg each contaminate it, and the leg's own words are information", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["cad", "sonnet"], w.env).status, 0);
  assert.equal(sh("run.sh", ["cad", "sonnet"], w.env).status, 0);
  const leg = join(w.trial, "cad-sonnet");
  const tp = `${leg}.run/transcript.jsonl`;
  writeFileSync(tp, `${JSON.stringify({ type: "assistant", message: { content: [{ type: "tool_use", name: "Bash", input: { command: `cat ${leg}/parts.md` } }, { type: "text", text: "I will draw it with a ray caster to render the part" }] } })}\n`);
  const clean = audit(leg);
  assert.equal(clean.contaminated, false, JSON.stringify(clean));
  assert.deepEqual(clean.own, { render: 1, ray: 1 }, "the leg said render and ray: information, not contamination");
  // the leg looks outside
  writeFileSync(tp, `${JSON.stringify({ type: "assistant", message: { content: [{ type: "tool_use", name: "Bash", input: { command: "cat ~/git/workbench/examples/lens-bench/README.md" } }] } })}\n`);
  const looked = audit(leg);
  assert.equal(looked.contaminated, true);
  assert.ok(looked.paths.length > 0);
  // the harness leaks: a given file with a later rung's word
  writeFileSync(join(leg, "parts.md"), "# parts\nlater, a GPU renders them\n");
  const leaked = audit(leg);
  assert.equal(leaked.contaminated, true);
  assert.ok(leaked.harness.some((h) => /parts\.md:2: GPU/.test(h)), leaked.harness.join());
  const cli = spawnSync("node", [join(dir, "ladder", "audit.js"), leg], { encoding: "utf8" });
  assert.equal(cli.status, 1);
  assert.match(cli.stdout, /^CONTAMINATED\nharness: parts\.md:2: GPU/);
  assert.match(readFileSync(`${leg}.run/audit.txt`, "utf8"), /^CONTAMINATED/);
});

test("tally marks a contaminated leg with a ! after its checks and says why under the table", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["cad", "sonnet"], w.env).status, 0);
  const leg = join(w.trial, "cad-sonnet");
  writeFileSync(`${leg}.run/check.txt`, "RESULT: 9/9 steps passed (x)\n");
  const plain = spawnSync("bash", [join(dir, "tally.sh"), w.trial], { env: w.env, encoding: "utf8" });
  assert.match(plain.stdout, /cad-?\s+9\/9\s/);
  assert.doesNotMatch(plain.stdout, /contaminated/);
  writeFileSync(`${leg}.run/audit.txt`, "CONTAMINATED\noutside the leg: ../x\n");
  const marked = spawnSync("bash", [join(dir, "tally.sh"), w.trial], { env: w.env, encoding: "utf8" });
  assert.match(marked.stdout, /\s9\/9!\s/);
  assert.match(marked.stdout, /^! the leg's audit .* contaminated/m);
});

// --- the adapter scaffold ---

test("adapter.sh prepare builds the folder the adapter works in, and collect reads its probe", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["cad", "sonnet"], w.env).status, 0);
  const leg = join(w.trial, "cad-sonnet");
  const none = sh("ladder/adapter.sh", ["prepare", leg], w.env);
  assert.equal(none.status, 2);
  assert.match(none.stdout, /no packages\//);
  mkdirSync(join(leg, "packages", "cad"), { recursive: true });
  writeFileSync(join(leg, "packages", "cad", "cad.bench"), "bench 1\n");
  const p = sh("ladder/adapter.sh", ["prepare", leg], w.env);
  assert.equal(p.status, 0, p.stdout + p.stderr);
  const a = `${leg}.run/adapter`;
  for (const f of ["packages/cad/cad.bench", "parts.md", "probe-spec.md", "PROMPT.md", "wb"]) assert.ok(existsSync(join(a, f)), f);
  assert.match(readFileSync(join(a, "PROMPT.md"), "utf8"), /Do not edit `packages\/`/);
  assert.equal(sh("ladder/adapter.sh", ["prepare", leg], w.env).status, 2, "prepare twice is refused");
  assert.equal(sh("ladder/adapter.sh", ["collect", leg], w.env).status, 2, "no probe.bench yet");
});

test("adapter.sh run: the adapter is a sandboxed Sonnet confined to its own folder, and its probe is collected", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["cad", "sonnet"], w.env).status, 0);
  const leg = join(w.trial, "cad-sonnet");
  mkdirSync(join(leg, "packages", "cad"), { recursive: true });
  writeFileSync(join(leg, "packages", "cad", "cad.bench"), "bench 1\n");
  const a = `${leg}.run/adapter`;
  // a claude that records its arguments and writes the probe, as the adapter would
  const fake = join(w.root, "fakebin", "claude");
  writeFileSync(fake, `#!/bin/sh\nprintf '%s\\n' "$@" > ${JSON.stringify(join(w.root, "args.txt"))}\nprintf 'pub let probe = 1\\n' > probe.bench\n`);
  const r = sh("ladder/adapter.sh", ["run", leg], { ...w.env, ADAPTER_TIMEOUT: "60" });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  const args = readFileSync(join(w.root, "args.txt"), "utf8");
  assert.match(args, /--model\nsonnet\n/);
  assert.match(args, new RegExp(`--settings\\n${leg.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\.run/adapter-settings\\.json\\n`));
  const settings = JSON.parse(readFileSync(`${leg}.run/adapter-settings.json`, "utf8"));
  assert.deepEqual(settings.sandbox.filesystem.allowWrite, [a], "writes only in the adapter folder, not the leg's");
  assert.ok(settings.permissions.allow.some((/** @type {string} */ x) => x === `Read(/${a}/**)`), "the file tools reach the adapter folder only");
  assert.equal(readFileSync(join(a, "exit.txt"), "utf8").trim(), "0");
  assert.ok(existsSync(join(a, "probe.out")), "collect ran");
  // a Qwen leg has no settings.json: the adapter's fence does not come from the leg's
  rmSync(a, { recursive: true });
  rmSync(`${leg}.run/settings.json`);
  assert.equal(sh("ladder/adapter.sh", ["run", leg], { ...w.env, ADAPTER_TIMEOUT: "60" }).status, 0);
  // an adapter that writes nothing is reported, not collected
  const again = sh("ladder/adapter.sh", ["run", leg], w.env);
  assert.equal(again.status, 2, "run prepares afresh: an existing adapter folder is refused");
});

test("legText reads a Program whose text fills in over its first steps: it plays on when the first step only says it is computing", () => {
  const root = mkdtempSync(join(tmpdir(), "legtext-"));
  const wb = join(root, "wb");
  // a fake wb: listing, then `play --program p` says "computing" at once and the answer only under --until
  writeFileSync(wb, `#!/bin/sh
case "$*" in
  *--until*) echo "    ball: 4188.8 mm3, 32.88 g" ;;
  *--program*) echo "    ball: computing" ;;
  *) echo "with no log, name the Program to run with --program <name>. The file's Programs: parts." ;;
esac
`);
  chmodSync(wb, 0o755);
  const r = legText(wb, "x.bench", root, /mm3/);
  assert.equal(r.via, "play");
  assert.match(r.text, /ball: 4188\.8 mm3/);
});
