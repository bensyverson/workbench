// What write-back is told a text is, for a test that imports its Program text as a data: URL: the module URLs of
// exactly these texts, so a call made in any other module is another file's.

/** The data: URL a test imports a text by. @param {string} text */
export const dataUrl = (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`;

/** @param {...string} texts @returns {{ name: string, urls: Set<string> }} */
export const textFile = (...texts) => ({ name: "program.js", urls: new Set(texts.map(dataUrl)) });
