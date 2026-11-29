customElements.define("voice-face", class extends HTMLElement { set snapshot(s) { this.textContent = `${s.reads.pitch} : ${s.reads.signal}`; } });
