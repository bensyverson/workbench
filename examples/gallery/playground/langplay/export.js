// The file action: the language, the grammar and the source as one JSON file, to keep or to share.
export function exportPlayground({ state }) {
  const body = { language: state.language, grammar: state.grammar, source: state.source };
  const bytes = new TextEncoder().encode(`${JSON.stringify(body, null, 2)}\n`);
  return { name: `${state.language}-playground.json`, type: "application/json", bytes };
}
