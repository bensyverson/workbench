import { camera, project, inside, groundDepth } from "./lens.js";

// The nearest shape at a picture cell is the least z of those that cover it, so no sort is needed.
function depthAt(shapes, lens, eye, backdrop, u, v) {
  const cam = camera(lens, eye);
  let found = false;
  let nearest = 0;
  for (const s of shapes) {
    const p = project(cam, s);
    const r = Math.max(p.r, 1.5);
    if (inside(s.kind, (u - p.u) / r, (v - p.v) / r) && (!found || s.z < nearest)) {
      found = true;
      nearest = s.z;
    }
  }
  return found ? nearest : groundDepth(cam, backdrop, v);
}
