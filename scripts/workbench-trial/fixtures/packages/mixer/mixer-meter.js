customElements.define("mixer-meter", class extends HTMLElement { set snapshot(s) { this.textContent = String(s.reads.mix); } });
