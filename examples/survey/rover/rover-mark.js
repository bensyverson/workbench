// The rover: its trail in meters, written once in the frame's units, and the rover itself marked with its frame point
// (wb-at) and drawn around the origin in pixels, so it is the same size on a field of any size. No background: stacked
// over another package's view, the ground shows through. Pure, and it decides nothing: where the rover is, which way it
// points and whether it is driving are the state's and a read's.

export function render(snapshot) {
  const { state, reads } = snapshot;
  const trail = state.trail.map((p) => `${p.x},${p.y}`).join(" ");
  return `<svg style="font-family: system-ui, sans-serif">
    <rect x="0" y="0" width="${state.width}" height="${state.height}" fill="none" stroke="#9fb4c8" stroke-width="1" stroke-dasharray="2 4"/>
    <polyline points="${trail} ${state.x},${state.y}" fill="none" stroke="#ffffff" stroke-opacity="0.55" stroke-width="2" stroke-dasharray="1 5" stroke-linecap="round"/>
    <g wb-at="${state.x} ${state.y}">
      <g transform="rotate(${state.heading})">
        <rect x="-8" y="-10" width="16" height="20" rx="4" fill="${reads.driving === true ? "#ff8a5b" : "#e8eef5"}" stroke="#14202b" stroke-width="1.5"/>
        <path d="M0 -17 L6 -9 H-6 Z" fill="#14202b"/>
      </g>
    </g>
    <text wb-at="${state.x} ${state.y}" dy="30" text-anchor="middle" font-size="11" fill="#ffffff">${state.driven.toFixed(0)} m</text>
  </svg>`;
}
