// Saves a recorded leg's closing reply (the transcript's result text) as REPLY.md, marked as saved by the integrator:
//   node scripts/lens-trial/reply.js <record dir>

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { readTranscript, metricsOf } from "./metrics.js";

const dir = process.argv[2];
if (!dir) { console.error("usage: node scripts/lens-trial/reply.js <record dir>"); process.exit(2); }
const { reply } = metricsOf(readTranscript(dir), dir);
writeFileSync(join(dir, "REPLY.md"), `*The leg's closing reply, from its transcript, saved by the integrator.*\n\n${reply ?? "(no reply: the leg ended without a result line)"}\n`);
console.log(`wrote ${join(dir, "REPLY.md")}`);
