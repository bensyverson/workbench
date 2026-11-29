import { sheet } from "../client.grammar.js";

// A form: eight rows, each a label beside a blank spacer, then a footer.
// The label stories are declared in a loop at build time; the rows are plain data.
const labels = ["Name", "Address", "Postcode", "Phone", "Email", "Date of birth", "Member number", "Signature"];

export default ($) => {
  let b = sheet("form")
    .size({ width: 210, height: 297 })
    .style("label", { family: "Sans", size: 10, weight: "bold" })
    .style("footer", { family: "Sans", size: 8, weight: "regular" });
  const rows = [];
  labels.forEach((text, i) => {
    b = b.story(`label${i + 1}`, { style: "label", text });
    rows.push({
      share: 2,
      across: [
        { share: 1, story: `label${i + 1}` },
        { share: 3 },
      ],
    });
  });
  b = b.story("footer", { style: "footer", text: "Return to the front desk. Please write in capitals." });
  return b.page({
    down: [...rows, { share: 1, story: "footer" }],
  });
};
