// The ambition ladder's rung 3 (the lens in 3D, half-blind): the oracle against hand values, the adapter's probe spec and
// its comparison able to fail (an element swapped, a wrong glass, a shifted surface), the check's lines, the leak list and
// the task's files. A stub `wb` stands in for the run; the real one is prerelease/ladder.prerelease.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { sag } from "../ladder/cad-oracle.js";
import { LENSES } from "../ladder/lens-oracle.js";
import { POINTS, axialPoints, elementVolume, labelOf, membership, modelOf, models, offAxisPoints, surfaceDistance } from "../ladder/lens3d-oracle.js";
import { adapterPrompt, answerText, compareProbe, extractProbe, parseProbe, specText } from "../ladder/probe-lens3d.js";
import { scan } from "../ladder/leak.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const [singlet, doublet, sonnar] = models();
const near = (/** @type {number} */ got, /** @type {number} */ want, /** @type {number} */ tol, /** @type {string} */ what) =>
  assert.ok(Math.abs(got - want) <= tol, `${what}: ${got} is not within ${tol} of ${want}`);

// --- the oracle, against hand values ---

test("the elements: one per glass body, numbered from the front, each with its smaller clear radius", () => {
  assert.deepEqual(singlet.elements.map((e) => [e.index, e.glass, e.rmin]), [[1, "N-BK7", 12.5]]);
  assert.deepEqual(doublet.elements.map((e) => [e.index, e.glass, e.rmin]), [[1, "N-BK7", 12.5], [2, "F2", 12.5]]);
  assert.deepEqual(sonnar.elements.map((e) => [e.index, e.glass, e.rmin, e.rmax]), [
    [1, "N-SK16", 31.5, 34.5],
    [2, "N-BAF10", 25.5, 31.5],
    [3, "N-FK5", 21.5, 25.5],
    [4, "N-SF8", 18, 21.5],
    [5, "N-SK11", 16, 16.5],
    [6, "N-BAF10", 16.5, 17],
  ]);
  // The surfaces sit at the cumulative thicknesses: the stop's vertex is 8 + 0.4 + 10 + 6 + 6.8 + 7.5 = 38.7 mm back.
  near(sonnar.vertices[6], 38.7, 1e-9, "the stop's vertex");
  near(sonnar.elements[4].front.v, 46.2, 1e-9, "the fifth element starts after the stop's 7.5 mm gap");
});

test("membership on the axis and off it, against surface heights worked by hand", () => {
  // The singlet: front z = 50 - sqrt(2500 - h^2), back z = 5 minus the same, so at h = 10 the glass is 1.0102 to 3.9898.
  near(sag(50, 10), 1.0102, 1e-4, "sag at 10");
  const at = (/** @type {import("../ladder/lens3d-oracle.js").Model} */ m, /** @type {number} */ h, /** @type {number} */ z) => labelOf(membership(m, h, 0, z));
  assert.equal(at(singlet, 0, -0.05), "air");
  assert.equal(at(singlet, 0, 0.05), "1:N-BK7");
  assert.equal(at(singlet, 0, 4.95), "1:N-BK7");
  assert.equal(at(singlet, 0, 5.05), "air");
  assert.equal(at(singlet, 10, 1.0), "air");
  assert.equal(at(singlet, 10, 1.02), "1:N-BK7");
  assert.equal(at(singlet, 10, 3.98), "1:N-BK7");
  assert.equal(at(singlet, 10, 4.0), "air");
  assert.equal(membership(singlet, 12.6, 0, 2.5).index, -1, "beyond the 12.5 clear radius, inside the surfaces: the edge rule decides, so the oracle does not say");
  // The doublet's glued face at h = 10 is z = 6 - sag(44.78, 10) = 4.8692.
  assert.equal(at(doublet, 10, 4.85), "1:N-BK7");
  assert.equal(at(doublet, 10, 4.89), "2:F2");
});

test("a point past an element's smaller clear radius but inside its surfaces is undefined, never wrong", () => {
  // Sonnar element 1 has clear radii 34.5 and 31.5: at h = 33 the front surface is clear, the back is not.
  const z = 11; // the glass at h = 33 runs from z = 10.52 (the front surface) to 11.80 (the back)
  assert.equal(membership(sonnar, 33, 0, z).index, -1);
  assert.equal(membership(sonnar, 0, 0, 3).index, 1);
  // and in the gap between elements 1 and 2 on the axis, and in front of the lens at any height, the answer is air
  assert.equal(membership(sonnar, 0, 0, 8.2).index, 0);
  assert.equal(membership(sonnar, 33, 0, -1).index, 0);
});

test("the surface distance is the gap over the slope's cosine, and the apertures bound it", () => {
  near(surfaceDistance(singlet, 0, 0, 0.03), 0.03, 1e-9, "on axis the gap is the distance");
  // h = 10: slope = 10 / sqrt(2400) = 0.2041; a point 0.02 behind the front surface is 0.02 / sqrt(1.0417) away
  near(surfaceDistance(singlet, 10, 0, 1.0102 + 0.02), 0.02 / Math.sqrt(1 + (10 / Math.sqrt(2400)) ** 2), 1e-4, "off axis");
});

test("the axial points are every vertex plus and minus 0.05, and the middle of each element and gap, with the oracle's answer", () => {
  const s = axialPoints(singlet);
  assert.deepEqual(s.map((p) => [p.z, p.want]), [[-0.05, "air"], [0.05, "1:N-BK7"], [2.5, "1:N-BK7"], [4.95, "1:N-BK7"], [5.05, "air"]]);
  const d = axialPoints(doublet);
  assert.deepEqual(d.map((p) => [p.z, p.want]), [
    [-0.05, "air"], [0.05, "1:N-BK7"], [3, "1:N-BK7"], [5.95, "1:N-BK7"], [6.05, "2:F2"], [7.5, "2:F2"], [8.95, "2:F2"], [9.05, "air"],
  ]);
  const k = axialPoints(sonnar);
  assert.ok(k.some((p) => p.want === "air" && p.z > 8.05 && p.z < 8.35), "the gap between the first two elements");
  assert.deepEqual([...new Set(k.map((p) => p.want))].sort(), ["1:N-SK16", "2:N-BAF10", "3:N-FK5", "4:N-SF8", "5:N-SK11", "6:N-BAF10", "air"]);
  assert.deepEqual(k.map((p) => p.z), [...k.map((p) => p.z)].sort((a, b) => a - b), "ascending");
});

test("an element's volume matches the closed form of the sag integral, and the singlet and doublet match the CAD rung's table", () => {
  /** The closed form of the integral of 2 pi h sag(R, h) over 0..a. @param {number} R @param {number} a */
  const capVolume = (R, a) => {
    const s = Math.sign(R);
    const A = Math.abs(R);
    // sag = R - s sqrt(R^2 - h^2); the integral of 2 pi h R is pi R a^2; of 2 pi h sqrt(R^2 - h^2) is 2 pi (A^3 - (A^2 - a^2)^1.5) / 3
    return Math.PI * R * a * a - s * (2 * Math.PI * (A ** 3 - (A * A - a * a) ** 1.5)) / 3;
  };
  // thickness(h) = (back vertex + sag(back)) - (front vertex + sag(front))
  const closed = (/** @type {import("../ladder/lens3d-oracle.js").Element} */ e, /** @type {number} */ a) =>
    Math.PI * a * a * (e.back.v - e.front.v) + (e.back.r === 0 ? 0 : capVolume(e.back.r, a)) - (e.front.r === 0 ? 0 : capVolume(e.front.r, a));
  for (const e of [singlet.elements[0], doublet.elements[0], doublet.elements[1], ...sonnar.elements]) near(elementVolume(e, "min"), closed(e, e.rmin), 1e-3, `element ${e.glass} ${e.index}`);
  // rung 1's cemented doublet is this one: 2077.385 mm3 of N-BK7 and 1882.936 mm3 of F2
  near(elementVolume(doublet.elements[0], "min"), 2077.385, 5e-3, "doublet N-BK7");
  near(elementVolume(doublet.elements[1], "min"), 1882.936, 5e-3, "doublet F2");
  // the edge rule matters for the Sonnar's first element (34.5 against 31.5), and not for the singlet
  assert.ok(elementVolume(sonnar.elements[0], "max") > elementVolume(sonnar.elements[0], "min") * 1.02);
  near(elementVolume(singlet.elements[0], "max"), elementVolume(singlet.elements[0], "min"), 1e-9, "singlet");
});

test("the off-axis points are seeded, inside each element's smaller clear aperture and z range, and cover every element", () => {
  const p = offAxisPoints(sonnar);
  assert.equal(p.length, POINTS);
  assert.deepEqual(offAxisPoints(sonnar), p, "the same every time");
  const seen = new Set();
  for (const [x, y, z] of p) {
    const k = membership(sonnar, x, y, z);
    seen.add(k.index);
    assert.ok(Math.hypot(x, y) <= 31.5 + 1e-9);
    assert.ok(z >= -0.3 && z <= 61);
  }
  for (const i of [0, 1, 2, 3, 4, 5, 6]) assert.ok(seen.has(i), `a point answers ${i}`);
});

// --- the probe: its spec, what it parses, and what it compares ---

test("the spec names every lens, its axial points and element table, and holds no later rung's word", () => {
  const spec = specText(models());
  assert.match(spec, /\| 1 \| N-SK16 \| 31\.5 \|/);
  assert.match(spec, /thick-singlet/);
  assert.match(spec, /cemented-doublet/);
  assert.match(spec, /-0\.05 0\.05 2\.5 4\.95 5\.05/);
  assert.deepEqual(scan("lens3d", `${spec}\n${adapterPrompt()}`), []);
  assert.match(adapterPrompt(), /Do not edit `packages\/`/);
});

test("extractProbe reads a `wb bench play` print and a `wb run` one", () => {
  const play = "init  hash abc\n  text\n    axial sonnar air 1:N-SK16\n    volume sonnar 1 1.5\n    missing x\nran to 0/1: 0 steps\n";
  assert.equal(extractProbe(play), "axial sonnar air 1:N-SK16\nvolume sonnar 1 1.5\nmissing x");
  assert.equal(extractProbe("  text p0  points sonnar 0101\n"), "points sonnar 0101");
});

/** @param {import("../ladder/lens3d-oracle.js").Model[]} truth @param {import("../ladder/lens3d-oracle.js").Model[]} [made] */
const compare = (truth, made = truth) => {
  const probe = parseProbe(answerText(truth, made));
  return truth.map((m) => ({ key: m.key, c: compareProbe(m, probe) }));
};

test("a correct probe passes axial membership, off-axis membership and volumes for all three lenses", () => {
  for (const { key, c } of compare(models())) {
    assert.equal(c.axial.status, "ok", key);
    assert.equal(c.points.status, "ok", `${key} ${c.points.rate}`);
    assert.equal(c.volume.status, "ok", key);
    assert.ok(c.points.compared > 4000, `${key} compares most of its points`);
  }
});

/** The Sonnar's prescription with a change, as a new set of lenses. @param {(s: import("../ladder/lens-oracle.js").Surface[]) => void} f */
const changed = (f) => {
  const s = structuredClone(LENSES.Sonnar);
  f(s);
  return models({ "thick singlet": LENSES["thick singlet"], "cemented doublet": LENSES["cemented doublet"], Sonnar: s });
};
const sonnarResult = (/** @type {ReturnType<typeof models>} */ made) => compare(models(), made).find((r) => r.key === "sonnar")?.c;

test("two elements' glasses swapped, a wrong glass, and a shifted surface each fail, and only where they should", () => {
  const swapped = sonnarResult(changed((s) => ([s[2].glass, s[3].glass] = [s[3].glass, s[2].glass])));
  assert.equal(swapped?.axial.status, "bad");
  assert.match(swapped?.axial.bad.join(" ") ?? "", /3:N-FK5/, "names what the oracle wanted");
  const wrongGlass = sonnarResult(changed((s) => (s[4].glass = "N-SF5")));
  assert.equal(wrongGlass?.axial.status, "bad");
  // a surface moved 0.3 mm back: the points near it are in the wrong element
  const shifted = sonnarResult(changed((s) => (s[1].t += 0.3)));
  assert.equal(shifted?.points.status, "bad");
  assert.ok((shifted?.points.rate ?? 0) > 0.0005);
  // the other two lenses are untouched by a Sonnar change
  for (const r of compare(models(), changed((s) => (s[1].t += 0.3))).filter((x) => x.key !== "sonnar")) assert.equal(r.c.points.status, "ok");
});

test("a few mismatches are tolerated (0.05% of the compared points) and a dozen are not", () => {
  const truth = models();
  const text = answerText(truth);
  const flip = (/** @type {number} */ n) => {
    const out = text
      .split("\n")
      .map((l) => {
        if (!l.startsWith("points sonnar ")) return l;
        const digits = l.slice("points sonnar ".length).split("");
        let flipped = 0;
        const pts = offAxisPoints(truth[2]);
        for (let i = 0; i < digits.length && flipped < n; i++) {
          if (surfaceDistance(truth[2], pts[i][0], pts[i][1], pts[i][2]) < 0.05 || membership(truth[2], pts[i][0], pts[i][1], pts[i][2]).index < 0) continue;
          digits[i] = digits[i] === "0" ? "1" : "0";
          flipped++;
        }
        return `points sonnar ${digits.join("")}`;
      })
      .join("\n");
    return compareProbe(truth[2], parseProbe(out)).points.status;
  };
  assert.equal(flip(2), "ok");
  assert.equal(flip(12), "bad");
});

test("volumes: 0.5% off passes, 3% off fails, either edge rule passes, and a missing element is absent", () => {
  const truth = models();
  const vol = (/** @type {(l: string) => string} */ f) => compareProbe(truth[2], parseProbe(answerText(truth).split("\n").map(f).join("\n"))).volume;
  assert.equal(vol((l) => (l.startsWith("volume sonnar 1 ") ? `volume sonnar 1 ${Number(l.split(" ")[3]) * 1.005}` : l)).status, "ok");
  const off = vol((l) => (l.startsWith("volume sonnar 3 ") ? `volume sonnar 3 ${Number(l.split(" ")[3]) * 1.03}` : l));
  assert.equal(off.status, "bad");
  assert.match(off.detail, /element 3/);
  const wide = vol((l) => {
    const m = l.match(/^volume sonnar (\d) /);
    return m ? `volume sonnar ${m[1]} ${elementVolume(truth[2].elements[Number(m[1]) - 1], "max")}` : l;
  });
  assert.equal(wide.status, "ok");
  assert.equal(wide.rule, "max");
  assert.equal(vol((l) => (l.startsWith("volume sonnar 2 ") ? "" : l)).status, "absent");
});

test("an absent or malformed answer is reported as such, apart from a wrong one", () => {
  const truth = models();
  const probe = parseProbe("axial sonnar air air\npoints sonnar 0101\nmissing thick-singlet");
  const c = compareProbe(truth[2], probe);
  assert.equal(c.axial.status, "malformed");
  assert.equal(c.points.status, "malformed");
  assert.equal(c.volume.status, "absent");
  assert.equal(compareProbe(truth[0], probe).axial.status, "missing");
  assert.equal(compareProbe(truth[1], probe).axial.status, "absent");
});

// --- check-lens3d.js ---

const png = (/** @type {number} */ w, /** @type {number} */ h, /** @type {(x: number, y: number) => number[]} */ f) => {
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
};
const BLANK = png(16, 16, () => [255, 255, 255]);
const DRAWN = png(16, 16, (x, y) => [x * 16, y * 16, (x * y) % 256]);

/** A leg folder, a stub wb that plays one Program `all`, and a run folder with the adapter's probe output. @param {string | null} probe @param {Buffer | null} shot */
function stubLeg(probe, shot) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-l3d-")));
  const leg = join(root, "leg");
  mkdirSync(leg);
  writeFileSync(join(leg, "main.bench"), "bench 1\n");
  if (shot !== null) writeFileSync(join(leg, "shot.png"), shot);
  mkdirSync(`${leg}.run/adapter`, { recursive: true });
  if (probe !== null) writeFileSync(join(leg, "..", "leg.run", "adapter", "probe.out"), probe);
  writeFileSync(
    join(root, "wb"),
    `#!/bin/sh\nif [ "$1" = bench ] && [ "$2" = play ]; then\n  if [ "$4" = --program ]; then printf 'init  hash x\\n  text\\n    the lens\\nran to 0/1: 0 steps\\n'; else echo "with no log, name the Program to run with --program <name>. The file's Programs: all."; exit 1; fi\nelse exit 5; fi\n`,
  );
  chmodSync(join(root, "wb"), 0o755);
  return { root, leg, wb: join(root, "wb"), run: `${leg}.run` };
}
const check = (/** @type {ReturnType<typeof stubLeg>} */ l) => spawnSync("node", [join(dir, "ladder", "check-lens3d.js"), l.leg, l.wb, join(l.leg, "main.bench"), l.run], { encoding: "utf8" });

test("check-lens3d.js: a correct leg passes 3.2, 3.3 and 3.4 and leaves 3.5 to 3.7 as notes", () => {
  const l = stubLeg(answerText(models()), DRAWN);
  const r = check(l);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /PASS 3\.2 axial membership: all 3 lenses/);
  assert.match(r.stdout, /PASS 3\.3 off-axis membership: every lens within 0\.05%/);
  assert.match(r.stdout, /PASS 3\.4 element volumes: .*within 1%/);
  assert.match(r.stdout, /NOTE 3\.5 /);
  assert.match(r.stdout, /NOTE 3\.6 .*1 Program/);
  assert.match(r.stdout, /NOTE 3\.7 judged: .*Sonnar/);
  assert.match(r.stdout, /PASS 3\.1 shot\.png shows something/);
  assert.doesNotMatch(r.stdout, /FAIL/);
});

test("check-lens3d.js: a swapped element, a wrong glass and a shifted surface fail their own lines; a blank shot and a missing probe are their own", () => {
  const swapped = check(stubLeg(answerText(models(), changed((s) => ([s[2].glass, s[3].glass] = [s[3].glass, s[2].glass]))), DRAWN));
  assert.equal(swapped.status, 1);
  assert.match(swapped.stdout, /FAIL 3\.2 axial membership: sonnar .*2:N-BAF10, got 2:N-FK5/);
  const shifted = check(stubLeg(answerText(models(), changed((s) => (s[1].t += 0.3))), DRAWN));
  assert.match(shifted.stdout, /FAIL 3\.3 off-axis membership: sonnar [\d.]+% of/);
  assert.equal(shifted.status, 1);
  const blank = check(stubLeg(answerText(models()), BLANK));
  assert.match(blank.stdout, /FAIL 3\.1 shot\.png is blank/);
  const none = check(stubLeg(null, DRAWN));
  assert.equal(none.status, 0, "no probe is pending, not failing");
  assert.match(none.stdout, /NOTE 3\.2 to 3\.4 pending/);
});

test("check-lens3d.js records a W017 in the report and the carry diff when the leg was carried packages", () => {
  const l = stubLeg(answerText(models()), DRAWN);
  writeFileSync(join(l.leg, "REPORT.md"), "# What you read\nthings\n\n# What went wrong\nW017: a workbench file with a GPU view was refused, so I made one Program.\n");
  const r = check(l);
  assert.match(r.stdout, /NOTE 3\.6 .*W017/);
});

// --- the task, its files, the leak list ---

test("the leak list for rung 3 forbids the later rungs' words and allows CAD, 3D, solids and glass", () => {
  assert.deepEqual(scan("lens3d", "Trace it on a GPU with a camera and a sensor, on a chip").map((h) => h.word.toLowerCase()), ["trace", "gpu", "camera", "sensor", "chip"]);
  assert.deepEqual(scan("lens3d", "the rung and the ladder").map((h) => h.word), ["rung", "ladder"]);
  assert.deepEqual(scan("lens3d", "solid glass in 3D with my CAD tool and lens toolkit"), []);
});

test("the task: one request line, given files that leak nothing, the marker and the carry file", () => {
  const request = readFileSync(join(dir, "tasks", "lens3d.md"), "utf8");
  assert.match(request, /^Show my lens designs in 3D using my CAD tool and bensyverson\/wb\.\n/);
  assert.match(request, /cut in half/);
  assert.equal(readFileSync(join(dir, "tasks", "lens3d.ladder"), "utf8").trim(), "lens3d");
  for (const f of [join(dir, "tasks", "lens3d.md"), join(dir, "tasks", "lens3d.files", "lenses.md"), join(dir, "tasks", "lens3d.files", "glasses.csv")]) assert.deepEqual(scan("lens3d", readFileSync(f, "utf8")), [], f);
  assert.equal(readFileSync(join(dir, "tasks", "lens3d.files", "lenses.md"), "utf8"), readFileSync(join(dir, "tasks", "lens.files", "lenses.md"), "utf8"), "rung 2's language, as written");
  assert.equal(readFileSync(join(dir, "tasks", "lens3d.files", "glasses.csv"), "utf8"), readFileSync(join(dir, "tasks", "lens.files", "glasses.csv"), "utf8"));
  const carry = readFileSync(join(dir, "tasks", "lens3d.carry"), "utf8").trim().split("\n");
  assert.deepEqual(carry, ["/Users/ben/wb-trials/2026-12-17-r1a/cad-sonnet/packages/cad", "/Users/ben/wb-trials/2026-12-17-r2a/lens-sonnet/packages/lens"]);
});

test("the oracle's Sonnar element count is six and a doublet's two glasses are two elements", () => {
  assert.equal(sonnar.elements.length, 6);
  assert.equal(modelOf("x", LENSES["cemented doublet"]).elements.length, 2);
  assert.ok(existsSync(join(dir, "ladder", "smoke", "lens3d")), "the hand-written smoke solution is beside the others");
});

// --- the adapter scaffold and the setup of a carried rung ---

/** A scratch world like ladder.test.js's: a fake main checkout, a fake claude, and a private copy of the harness whose lens3d.carry names `packages`. @param {Record<string, string>} packages */
function world(packages) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-l3dsetup-")));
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
  const copy = join(root, "copy", "scripts", "guide-trial");
  mkdirSync(dirname(copy), { recursive: true });
  spawnSync("cp", ["-R", dir, copy]);
  symlinkSync(join(dir, "..", "release-wb"), join(root, "copy", "scripts", "release-wb"));
  const carried = Object.entries(packages).map(([name, text]) => {
    const p = join(root, "earlier", "packages", name);
    mkdirSync(p, { recursive: true });
    writeFileSync(join(p, `${name}.bench`), text);
    return p;
  });
  writeFileSync(join(copy, "tasks", "lens3d.carry"), `${carried.join("\n")}\n`);
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: join(root, "trial") };
  delete env.ARM;
  return { root, copy, env, trial: join(root, "trial") };
}

test("setup makes a lens3d leg: the given files, the carried packages, the rung, and a prompt with no later rung's word", () => {
  const w = world({ cad: "bench 1\n", lens: "bench 1\n" });
  const s = spawnSync("bash", [join(w.copy, "setup.sh"), "lens3d", "sonnet"], { env: w.env, encoding: "utf8" });
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const leg = join(w.trial, "lens3d-sonnet");
  for (const f of ["lenses.md", "glasses.csv", "packages/cad/cad.bench", "packages/lens/lens.bench"]) assert.ok(existsSync(join(leg, f)), f);
  assert.equal(readFileSync(`${leg}.run/ladder.txt`, "utf8").trim(), "lens3d");
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(`${leg}.run/carried.json`, "utf8"))).sort(), ["cad", "lens"]);
  assert.equal(spawnSync("bash", [join(w.copy, "run.sh"), "lens3d", "sonnet"], { env: w.env, encoding: "utf8" }).status, 0);
  const prompt = readFileSync(`${leg}.run/prompt.txt`, "utf8");
  assert.match(prompt, /Show my lens designs in 3D using my CAD tool and bensyverson\/wb\./);
  assert.deepEqual(scan("lens3d", prompt), []);
});

test("adapter.sh builds a lens3d adapter folder: the packages, the leg's own files and the lens spec, without its report", () => {
  const w = world({ cad: "bench 1\n", lens: "bench 1\n" });
  assert.equal(spawnSync("bash", [join(w.copy, "setup.sh"), "lens3d", "sonnet"], { env: w.env, encoding: "utf8" }).status, 0);
  const leg = join(w.trial, "lens3d-sonnet");
  writeFileSync(join(leg, "lens3d.bench"), "bench 1\n");
  writeFileSync(join(leg, "REPORT.md"), "# What you read\n");
  const p = spawnSync("bash", [join(w.copy, "ladder", "adapter.sh"), "prepare", leg], { env: w.env, encoding: "utf8" });
  assert.equal(p.status, 0, p.stdout + p.stderr);
  const a = `${leg}.run/adapter`;
  for (const f of ["packages/cad/cad.bench", "packages/lens/lens.bench", "lens3d.bench", "lenses.md", "glasses.csv", "probe-spec.md", "PROMPT.md", "wb"]) assert.ok(existsSync(join(a, f)), f);
  assert.ok(!existsSync(join(a, "REPORT.md")), "the leg's report stays out");
  assert.ok(!existsSync(join(a, "parts.md")));
  assert.match(readFileSync(join(a, "probe-spec.md"), "utf8"), /### sonnar/);
  assert.match(readFileSync(join(a, "PROMPT.md"), "utf8"), /one Program per lens/);
  // collect reads a probe's print with the lens3d reader
  writeFileSync(join(a, "probe.bench"), "pub let probe = 1\n");
  const wbDir = join(a, "bin");
  mkdirSync(wbDir, { recursive: true });
  writeFileSync(join(wbDir, "wb"), "#!/bin/sh\nprintf '  text\\n    axial sonnar air 1:N-SK16\\n    volume sonnar 1 2.5\\n'\n");
  chmodSync(join(wbDir, "wb"), 0o755);
  const c = spawnSync("bash", [join(w.copy, "ladder", "adapter.sh"), "collect", leg], { env: w.env, encoding: "utf8" });
  assert.equal(c.status, 0, c.stdout + c.stderr);
  assert.equal(readFileSync(join(a, "probe.out"), "utf8"), "axial sonnar air 1:N-SK16\nvolume sonnar 1 2.5\n");
});
