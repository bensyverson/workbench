// Prints the CPU tier's depth measurement under this node (V8): node scripts/cpu-depth/measure.js
import { measure } from "./probe.js";

console.log(JSON.stringify({ engine: `V8 ${process.versions.v8} (node ${process.version})`, ...measure() }));
