// Plays the blocks of samples the run makes (MODULES.md "Audio out"). The run worker makes a block when this module asks
// for one: the device's ring runs low, `pull` asks, the blocks come back through the relay (`blocks`), and an AudioWorklet
// plays them. Every branch here is about the browser: a context opens only after the page's first gesture; the worklet's
// module loads from a blob: URL (a published artifact; data: is refused there by its CSP) or a data: URL (file://; blob:
// is refused there), each the other's fallback; scheduled buffers play when both are refused. The ring's depth is a time,
// the one dial between latency and glitches (the audio spike measured it). Underruns are counted and handed to the page.
// This module knows no program: a sample is a number, a block a count of them.

export const WORKLET_NAME = "wb-audio-out";

/** The ring's depth as a time: 8192 samples at 48 kHz, about 170 ms (survives a 100 ms stall of the page's main thread). */
const RING_SECONDS = 8192 / 48000;
/** The most blocks one pull asks for: a bounded call for the run worker. */
const MOST_BLOCKS = 64;
/** After a pull that brought nothing (paused, stopped), the next waits this long. */
const RETRY_MS = 50;
/** The scheduled-buffer fallback: how far ahead it keeps sound scheduled, the longest chunk, and its timer. */
const LEAD_SECONDS = 0.15;
const CHUNK_SECONDS = 0.05;
const TICK_MS = 25;

/**
 * How many samples a ring holds at `rate`: the depth as a time (`seconds`, the default one when none), and at least two blocks.
 * @param {number} rate
 * @param {number} block
 * @param {number} [seconds]
 */
export function ringSamples(rate, block, seconds = RING_SECONDS) {
  return Math.max(Math.round(rate * seconds), 2 * block);
}

/** The worklet's code, a processor that plays queued blocks and counts the quanta it had none for. It runs in the audio
 * thread, so it is a string the page loads as a module. */
export const WORKLET_SOURCE = [
  "class WbAudioOut extends AudioWorkletProcessor {",
  "  constructor() {",
  "    super();",
  "    this.queue = [];",
  "    this.fill = 0;",
  "    this.under = 0;",
  "    this.idle = true;",
  "    this.quanta = 0;",
  "    this.port.onmessage = (e) => {",
  "      const m = e.data;",
  "      if (m.idle !== undefined) { this.idle = m.idle; return; }",
  "      const per = m.channels * m.block;",
  "      for (let at = 0; at + per <= m.samples.length; at += per) {",
  "        const ch = [];",
  "        for (let c = 0; c < m.channels; c++) ch.push(m.samples.subarray(at + c * m.block, at + (c + 1) * m.block));",
  "        this.queue.push({ ch, pos: 0, len: m.block });",
  "        this.fill += m.block;",
  "      }",
  "      this.idle = false;",
  "    };",
  "  }",
  "  process(inputs, outputs) {",
  "    const out = outputs[0];",
  "    const need = out[0].length;",
  "    let changed = false;",
  "    if (this.fill >= need) {",
  "      let at = 0;",
  "      while (at < need) {",
  "        const c = this.queue[0];",
  "        const n = Math.min(need - at, c.len - c.pos);",
  "        for (let k = 0; k < out.length; k++) out[k].set(c.ch[Math.min(k, c.ch.length - 1)].subarray(c.pos, c.pos + n), at);",
  "        c.pos += n;",
  "        at += n;",
  "        if (c.pos === c.len) this.queue.shift();",
  "      }",
  "      this.fill -= need;",
  "    } else if (!this.idle) {",
  "      this.under++;",
  "      changed = true;",
  "    }",
  "    if (changed || ++this.quanta % 4 === 0) this.port.postMessage({ fill: this.fill, under: this.under });",
  "    return true;",
  "  }",
  "}",
  'registerProcessor("' + WORKLET_NAME + '", WbAudioOut);',
].join("\n");

/**
 * What the page gives the audio: the browser's parts (so a test supplies fakes), the page's clock and timers, and where
 * its calls go.
 * @typedef {object} AudioEnv
 * @property {any} AudioContext undefined where the browser has none
 * @property {any} AudioWorkletNode
 * @property {any} Blob
 * @property {{ createObjectURL: (b: any) => string, revokeObjectURL: (u: string) => void }} URL
 * @property {number} [ringSeconds] the person's ring depth as a time, which wins over the run's ask and the default
 * @property {string} protocol the page's (`file:` loads the worklet from data: first)
 * @property {() => number} now milliseconds
 * @property {(fn: () => void, ms: number) => unknown} setTimer
 * @property {(h: unknown) => void} clearTimer
 * @property {(blocks: number) => Promise<unknown>} pull asks the run for that many blocks; they arrive through `blocks`
 * @property {(total: number) => void} underruns the underruns counted so far
 * @property {(text: string) => void} say
 */

/**
 * One open output: its context and, once the module has loaded, the worklet node or the scheduler that plays for it.
 * @typedef {{ ctx: any, rate: number, channels: number, node: any, sched: ReturnType<typeof scheduler> | null, backlog: any[], closed: boolean, under: number }} Sink
 */

/**
 * Loads the worklet's module into `ctx` and makes its node; null when the module cannot load either way.
 * @param {AudioEnv} env
 * @param {any} ctx
 * @param {number} channels
 */
async function loadWorklet(env, ctx, channels) {
  if (!ctx.audioWorklet || !env.AudioWorkletNode) return null;
  const forms = env.protocol === "file:" ? ["data", "blob"] : ["blob", "data"];
  for (const form of forms) {
    let url = "";
    try {
      url =
        form === "blob"
          ? env.URL.createObjectURL(new env.Blob([WORKLET_SOURCE], { type: "text/javascript" }))
          : "data:text/javascript," + encodeURIComponent(WORKLET_SOURCE);
      await ctx.audioWorklet.addModule(url);
    } catch {
      continue;
    } finally {
      if (form === "blob" && url) env.URL.revokeObjectURL(url);
    }
    try {
      return new env.AudioWorkletNode(ctx, WORKLET_NAME, { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [channels] });
    } catch {
      return null;
    }
  }
  return null;
}

/**
 * The fallback for a browser that refuses the worklet's module: blocks wrapped in buffers and started at exact times,
 * 150 ms ahead in chunks of up to 50 ms. It reads the context's clock afresh at each tick (an idle graph's clock lags).
 * @param {AudioEnv} env
 * @param {Sink} sink
 * @param {(fill: number, under: number) => void} report
 */
function scheduler(env, sink, report) {
  /** @type {{ ch: Float32Array[], len: number }[]} */
  const queue = [];
  let idle = true;
  let until = 0;
  /** The context time the last scheduled buffer ends, 0 until the first one is scheduled. The underrun check reads this,
   * not `until`: `until` is a watermark that moves even when nothing was scheduled, so reading it would count the
   * first buffers' lead-in as an underrun. Sound that was scheduled and ran out is an underrun; the first sound is not. */
  let fed = 0;
  let under = 0;
  let queued = 0;
  /** @type {unknown} */
  let timer = null;
  const chunk = Math.round(sink.rate * CHUNK_SECONDS);
  const tick = () => {
    timer = null;
    if (sink.closed) return;
    const now = sink.ctx.currentTime;
    if (fed !== 0 && fed < now + 0.05 && !idle) under++;
    until = Math.max(until, now + 0.05);
    while (until < now + LEAD_SECONDS && queue.length) {
      let len = 0;
      const taken = [];
      while (queue.length && len < chunk) {
        const b = /** @type {{ ch: Float32Array[], len: number }} */ (queue.shift());
        taken.push(b);
        len += b.len;
      }
      const buf = sink.ctx.createBuffer(sink.channels, len, sink.rate);
      let at = 0;
      for (const b of taken) {
        for (let c = 0; c < sink.channels; c++) buf.getChannelData(c).set(b.ch[Math.min(c, b.ch.length - 1)], at);
        at += b.len;
      }
      const src = sink.ctx.createBufferSource();
      src.buffer = buf;
      src.connect(sink.ctx.destination);
      src.start(until);
      until += len / sink.rate;
      fed = until;
      queued -= len;
    }
    report(queued + Math.max(0, until - sink.ctx.currentTime) * sink.rate, under);
    timer = env.setTimer(tick, TICK_MS);
  };
  timer = env.setTimer(tick, TICK_MS);
  return {
    /** @param {number} channels @param {number} block @param {Float32Array} samples */
    push(channels, block, samples) {
      for (let at = 0; at + channels * block <= samples.length; at += channels * block) {
        queue.push({ ch: Array.from({ length: channels }, (_, c) => samples.subarray(at + c * block, at + (c + 1) * block)), len: block });
        queued += block;
      }
      idle = false;
    },
    /** @param {boolean} on */
    idle(on) { idle = on; },
    stop() { if (timer !== null) env.clearTimer(timer); },
  };
}

/**
 * The page's audio output.
 * @param {AudioEnv} env
 */
export function createAudio(env) {
  /** @type {{ rate: number, channels: number, block: number, ring?: number } | null} */
  let fmt = null;
  let gestured = false;
  /** @type {Sink | null} */
  let sink = null;
  let pulling = false;
  let arrived = 0;
  let retryAt = 0;
  /** The underruns of outputs already closed, and the total last told. */
  let base = 0;
  let told = 0;
  let said = false;

  /** @param {Sink} s @param {any} m */
  function post(s, m) {
    if (s.node) s.node.port.postMessage(m, m.samples ? [m.samples.buffer] : []);
    else if (s.sched) {
      if (m.samples) s.sched.push(m.channels, m.block, m.samples);
      else s.sched.idle(m.idle);
    } else s.backlog.push(m);
  }

  /** What the output reports: its fill and its underruns so far. @param {Sink} s @param {number} fill @param {number} under */
  function status(s, fill, under) {
    if (s !== sink) return;
    s.under = under;
    if (base + under !== told) {
      told = base + under;
      env.underruns(told);
    }
    if (!fmt || pulling || env.now() < retryAt) return;
    const target = ringSamples(s.rate, fmt.block, env.ringSeconds ?? fmt.ring);
    if (fill >= target) return;
    const n = Math.min(MOST_BLOCKS, Math.ceil((target - fill) / fmt.block));
    pulling = true;
    arrived = 0;
    void Promise.resolve(env.pull(n)).finally(() => {
      pulling = false;
      if (arrived === 0 && sink === s) {
        post(s, { idle: true });
        retryAt = env.now() + RETRY_MS;
      }
    });
  }

  /** @param {{ rate: number, channels: number }} f */
  function open(f) {
    /** @type {Sink} */
    const s = { ctx: new env.AudioContext({ sampleRate: f.rate, latencyHint: "interactive" }), rate: f.rate, channels: f.channels, node: null, sched: null, backlog: [], closed: false, under: 0 };
    void s.ctx.resume();
    void (async () => {
      const node = await loadWorklet(env, s.ctx, f.channels);
      if (s.closed) return;
      if (node) {
        s.node = node;
        node.port.onmessage = (/** @type {{ data: { fill: number, under: number } }} */ e) => status(s, e.data.fill, e.data.under);
        node.connect(s.ctx.destination);
      } else {
        s.sched = scheduler(env, s, (fill, under) => status(s, fill, under));
      }
      for (const m of s.backlog.splice(0)) post(s, m);
    })();
    return s;
  }

  function close() {
    if (!sink) return;
    sink.closed = true;
    base += sink.under;
    try { sink.node?.disconnect(); } catch { /* already gone */ }
    sink.sched?.stop();
    void Promise.resolve(sink.ctx.close()).catch(() => {});
    sink = null;
    // `pulling` stays as it is: a pull out for this output comes back and clears it, and until then the next output
    // asks for nothing (one pull at a time)
  }

  function start() {
    if (!fmt || !gestured || sink) return;
    if (!env.AudioContext) {
      if (!said) { said = true; env.say("This browser cannot play the sound this page makes."); }
      return;
    }
    // a browser may refuse a rate (NotSupportedError); this runs inside the relay's loop over a frame's requests and
    // inside a gesture's handler, so it says so once and throws nothing
    try {
      sink = open(fmt);
    } catch {
      if (!said) { said = true; env.say(`This browser cannot play sound at ${fmt.rate} Hz.`); }
    }
  }

  return {
    /** The run's format arrived (rate 0: it has no sound). The output reopens when the rate or channels change, not the block or the ring. `ring` is the depth the run asks for, in seconds. @param {number} rate @param {number} channels @param {number} block @param {number} [ring] */
    format(rate, channels, block, ring) {
      if (rate === 0) {
        fmt = null;
        close();
        return;
      }
      const same = fmt && fmt.rate === rate && fmt.channels === channels;
      fmt = { rate, channels, block, ring };
      if (same) return;
      close();
      start();
    },
    /** Blocks the run made, planar by block: `channels` lists of `block` samples, block after block. @param {number} channels @param {number} block @param {Float32Array} samples */
    blocks(channels, block, samples) {
      arrived++;
      if (sink) post(sink, { channels, block, samples });
    },
    /** The page's first user gesture: a browser lets an audio context start only after one, and this runs inside the event. */
    gesture() {
      gestured = true;
      start();
    },
  };
}
