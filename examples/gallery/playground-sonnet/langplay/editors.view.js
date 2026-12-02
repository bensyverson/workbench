const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const s = snapshot.state;
  const place = s.grammarOk && !s.parsed
    ? `<pre style="margin:0;color:#b00020">line ${esc(s.errorLine)}, column ${esc(s.errorColumn)}: ${esc(s.errorMessage)}\n${esc(s.errorLineText)}\n${esc(s.errorCaret)}</pre>`
    : `<pre style="margin:0;color:#666">${s.grammarOk ? "no parse error" : "the grammar is not usable"}</pre>`;
  return `<div style="display:flex;flex-direction:column;gap:4px;padding:6px;font-family:monospace;font-size:12px;box-sizing:border-box">`
    + `<label>Source</label>`
    + `<textarea wb-control="source" maxlength="2000" rows="12" style="width:100%;box-sizing:border-box;font-family:monospace" value="${esc(s.source)}"></textarea>`
    + place
    + `<label>Grammar</label>`
    + `<textarea wb-control="grammar" maxlength="4096" rows="18" style="width:100%;box-sizing:border-box;font-family:monospace" value="${esc(s.grammar)}"></textarea>`
    + `</div>`;
}
