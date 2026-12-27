// A stdio MCP server that holds no logic: each line goes to the harness's server, with the variable `wb` gave this
// process, and each reply comes back as a line. Run by `wb`, so that a secret in `env` has a place to be.
import { createInterface } from "node:readline";

const url = process.argv[2];
let turn = Promise.resolve();
createInterface({ input: process.stdin }).on("line", (line) => {
  turn = turn.then(async () => {
    const res = await fetch(url, { method: "POST", headers: { "content-type": "application/json", "x-env": process.env.WB_CHECK_MAILKEY ?? "" }, body: line });
    const text = await res.text();
    if (res.status !== 202 && text !== "") process.stdout.write(`${text}\n`);
  });
});
