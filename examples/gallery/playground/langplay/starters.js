// The starter languages, read from the package's data files (ctx.files).
export const DEPTH_MAX = 24;

export const languagesOf = (files) => files.languages.languages.map(({ id, title, blurb }) => ({ id, title, blurb }));

// A language's example: its grammar (the language's own, unless the example swaps one in), its source,
// and the list of its examples. null when no such language exists.
export function exampleOf(files, language, example) {
  const lang = files.languages.languages.find((l) => l.id === language);
  if (!lang || !Object.hasOwn(files, language)) return null;
  const place = Number.isInteger(example) && example >= 0 && example < lang.samples.length ? example : 0;
  const sample = lang.samples[place];
  return {
    language,
    example: place,
    samples: lang.samples.map(({ title, note }) => ({ title, note })),
    grammar: sample.grammar ?? files[language],
    source: sample.source,
  };
}
