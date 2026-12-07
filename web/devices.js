// Forwards what a gamepad and MIDI input report, raw: a pad's buttons as pressed or not and its axes as
// the browser gives them, and each MIDI message's bytes. It scales nothing and maps nothing; what a
// reading means to a Control is the core's (wb-ui's `devices`). It says why MIDI is unavailable and carries on.

/**
 * A gamepad as the core reads it: which buttons are down, and where each axis is.
 * @param {{ buttons?: ArrayLike<{ pressed?: boolean }>, axes?: ArrayLike<number> }} pad
 * @returns {{ buttons: boolean[], axes: number[] }}
 */
export function rawPad(pad) {
  return { buttons: Array.from(pad.buttons ?? [], (b) => !!b?.pressed), axes: Array.from(pad.axes ?? [], Number) };
}

/**
 * The first connected pad, read once a frame (`poll`), and MIDI listened to once the page has had its one gesture
 * (`listen`), inputs plugged in later too.
 * @param {{
 *   navigator: { getGamepads?: () => ArrayLike<any>, requestMIDIAccess?: () => Promise<any> },
 *   onPad: (pad: { buttons: boolean[], axes: number[] }, stamp: number) => void,
 *   onMidi: (bytes: number[], stamp: number) => void,
 *   onProblem: (what: string) => void,
 * }} hooks
 */
export function createDevices({ navigator, onPad, onMidi, onProblem }) {
  let stopped = false;
  /** @type {any} */
  let access = null;
  /** The inputs already bound. @type {Set<any>} */
  const bound = new Set();
  const bind = () => {
    if (stopped || !access) return;
    for (const input of access.inputs.values()) {
      if (bound.has(input)) continue;
      bound.add(input);
      input.onmidimessage = (/** @type {{ data: ArrayLike<number>, timeStamp: number }} */ e) => { if (!stopped) onMidi(Array.from(e.data), e.timeStamp); };
    }
  };
  return {
    /** Reads the first connected pad: call it once a frame. @param {number} stamp */
    poll(stamp) {
      if (stopped || typeof navigator.getGamepads !== "function") return;
      const pad = Array.from(navigator.getGamepads() ?? []).find((p) => p && p.connected !== false);
      if (pad) onPad(rawPad(pad), stamp);
    },
    /** Asks for MIDI: call it from the page's one gesture. */
    async listen() {
      if (typeof navigator.requestMIDIAccess !== "function") { onProblem("this browser gives the page no MIDI (navigator.requestMIDIAccess is absent)"); return; }
      try { access = await navigator.requestMIDIAccess(); } catch (e) { onProblem(`MIDI access was refused (${e instanceof Error ? e.message : e})`); return; }
      if (stopped) return;
      access.onstatechange = bind;
      bind();
    },
    /** Takes every listener off; a `listen` still pending binds nothing. */
    stop() {
      stopped = true;
      for (const input of bound) input.onmidimessage = null;
      bound.clear();
      if (access) access.onstatechange = null;
    },
  };
}
