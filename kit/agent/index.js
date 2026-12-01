// kit/agent: what a page hands its in-page agent. README.md is the spec; no DOM, no `claude` object, no Node built-ins.

export { createRequests, failureOf, SAMPLE_FAILURES } from "./ask.js";
export { createEvalTool, EVAL_TIMEOUT_MS } from "./tool.js";
export { requestPrompt, promptPackages } from "./request.js";
export { buildPrompt, guideFrom, byteLength, GUIDE_SECTIONS, MAX_PROMPT_BYTES } from "./prompt.js";
export { MAX_RESULT_BYTES } from "./format.js";
