customElements.define("mixer-strip", class extends HTMLElement { set snapshot(s) { this.textContent = `${s.reads.mix} at ${s.reads.level}`; } });
