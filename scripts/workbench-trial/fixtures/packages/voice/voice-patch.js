customElements.define("voice-patch", class extends HTMLElement { set snapshot(s) { this.textContent = `depth ${s.reads.depth}, ${s.reads.notes} notes`; } });
