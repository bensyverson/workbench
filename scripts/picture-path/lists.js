// The files and folders of the older picture path that retire whole: the deletion plan's list as data, shared by
// sweep.js and broken.js.

/** Files and folders that retire whole, by group: code first, then the tests that go with it. */
export const WHOLE = {
  "kit/draw": { code: ["kit/draw"], tests: ["kit/draw/test"] },
  "kit/define (Draw ports)": { code: ["kit/define/draw-lower.js", "kit/define/draw-ports.js"], tests: ["kit/define/test/draw-lower.test.js", "kit/define/test/draw-ports.test.js", "kit/define/test/ui-draw-stage.test.js"] },
  "kit/run (lists, layers)": { code: ["kit/run/draw.js", "kit/run/layers.js"], tests: ["kit/run/test/draw.test.js", "kit/run/test/draw-chain.test.js", "kit/run/test/draw-restore.test.js", "kit/run/test/layer.test.js", "kit/run/test/layers-max.test.js", "kit/run/test/pointer.test.js"] },
  "kit/compose (Draw, layers)": { code: ["kit/compose/draw.js", "kit/compose/layer.js"], tests: ["kit/compose/test/draw.test.js", "kit/compose/test/layer.test.js"] },
  "kit/page (pointer, images)": { code: ["kit/page/pointer.js", "kit/page/sources.js"], tests: ["kit/page/test/pointer.test.js", "kit/page/test/layer.test.js", "kit/page/test/resize.test.js"] },
  "kit/page/host (canvas stage)": { code: ["kit/page/host/viewport.js", "kit/page/host/stage-wiring.js", "kit/page/host/stage-scale.js", "kit/page/host/layout.js"], tests: ["kit/page/host/test/viewport.test.js", "kit/page/host/test/stage-scale.test.js", "kit/page/host/test/layout.test.js", "kit/page/host/test/session-stage.test.js"] },
  "kit/seam (the Draw kind)": { code: [], tests: ["kit/seam/test/draw.test.js"] },
};
