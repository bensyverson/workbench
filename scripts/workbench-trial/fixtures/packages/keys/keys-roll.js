customElements.define("keys-roll", class extends HTMLElement { set snapshot(s) { this.textContent = `step ${s.reads.at} (beat ${s.reads.beat})`; } });
