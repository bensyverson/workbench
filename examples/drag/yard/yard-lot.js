// The yard in its frame: each truck is a circle at its point, and a drag handle. wb-at is a frame point, so the drag
// moves that point as far as the pointer travels, and the truck does not jump to the pointer.

export function render(snapshot) {
  const trucks = snapshot.state.trucks.map((t) => `<g id="truck-${t.id}" wb-drag="move" wb-value='{"id":${t.id}}' wb-point="to" wb-phase="phase" wb-at="${t.x} ${t.y}">
      <circle r="12" fill="${t.id === snapshot.state.carried ? "#93c5fd" : "#2563eb"}"/>
      <text dy="4" text-anchor="middle" font-size="11" fill="white">${t.id}</text>
    </g>`).join("");
  return `<svg>
    <rect x="0" y="0" width="100" height="60" fill="#f1f5f9" stroke="#94a3b8" stroke-width="1"/>
    ${trucks}
  </svg>`;
}
