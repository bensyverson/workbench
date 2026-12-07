// What the page forwards of devices to the live views, raw: the core's `DEVICES` request names the devices some Control
// takes; the page's first gesture goes to the core (which plays nothing from a device before it) and starts MIDI; a pad is
// read once a frame and sent when it changed. It scales and maps nothing: what a reading means to a Control is the core's.
import { EVENT, encodeEvent } from "./abi.js";
import { createDevices } from "./devices.js";

/**
 * @param {{
 *   navigator: Parameters<typeof createDevices>[0]["navigator"],
 *   send: (event: Uint8Array) => void,
 *   requestFrame: (cb: () => void) => void,
 *   now: () => number,
 * }} hooks `send` takes an encoded event for the live views; `now` is device time in ms
 */
export function createDeviceFeed({ navigator, send, requestFrame, now }) {
  /** @param {number} kind @param {string} value */
  const emit = (kind, value) => send(encodeEvent({ node: 0, target: 0, kind, value }));
  let wantsPad = false, wantsMidi = false, gestured = false, polling = false;
  let lastPad = "";
  const devices = createDevices({
    navigator,
    onPad: (pad, stamp) => {
      const body = JSON.stringify({ buttons: pad.buttons, axes: pad.axes });
      if (body === lastPad) return;
      lastPad = body;
      emit(EVENT.GAMEPAD, JSON.stringify({ t: stamp, buttons: pad.buttons, axes: pad.axes }));
    },
    onMidi: (bytes, stamp) => emit(EVENT.MIDI, JSON.stringify({ t: stamp, bytes })),
    onProblem: (what) => console.warn(what),
  });
  const poll = () => {
    devices.poll(now());
    requestFrame(poll);
  };
  const start = () => {
    if (wantsPad && !polling) { polling = true; requestFrame(poll); }
    if (wantsMidi && gestured) void devices.listen();
  };
  return {
    /** The devices the core named (again, on each view shown). @param {{ gamepad: boolean, midi: boolean }} w */
    want(w) {
      wantsPad = wantsPad || w.gamepad;
      wantsMidi = wantsMidi || w.midi;
      start();
    },
    /** The live views were opened afresh (a new job): they have not heard of a gesture that came before them. */
    reopened() {
      if (gestured) emit(EVENT.GESTURE, "");
    },
    /** Whether the page has had its first gesture. */
    gestured: () => gestured,
    /** The page's first user gesture: forwarded once, and MIDI is asked for from it. */
    gesture() {
      if (gestured) return;
      gestured = true;
      emit(EVENT.GESTURE, "");
      start();
    },
  };
}
