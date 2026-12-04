// Builds the large test file: the optics source repeated with every declared name suffixed _<k>,
// until it reaches `lines` lines. A classic script (the page loads it) and, in node, read as text.
function generateLarge(optics, lines) {
  const body = optics.replace(/^bench 1\n/, "");
  const names = new Set();
  for (const m of body.matchAll(/^(?:pub )?(?:fn|record|enum|union|type|let|var|const) (\w+)/gm)) names.add(m[1]);
  const re = new RegExp("\\b(" + [...names].join("|") + ")\\b", "g");
  const out = ["bench 1\n"];
  let n = 1, k = 0;
  while (n < lines) {
    k++;
    const copy = body.replace(re, (w) => w + "_" + k);
    out.push(copy, "\n");
    n += copy.split("\n").length;
  }
  return out.join("");
}
