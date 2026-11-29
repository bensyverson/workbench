import { sheet } from "../client.grammar.js";

export default ($) => sheet("form")
  .size({ width: 210, height: 297 })
  .style("label", { family: "Univers", size: 11, weight: "medium" })
  .style("small", { family: "Univers", size: 8, weight: "light" })
  .story("name", "label", "Name")
  .story("address", "label", "Address")
  .story("town", "label", "Town")
  .story("postcode", "label", "Postcode")
  .story("phone", "label", "Telephone")
  .story("email", "label", "Email")
  .story("date", "label", "Date")
  .story("signature", "label", "Signature")
  .story("foot", "small", "Return this form to the front desk. We keep your details for one year.")
  .fill({ margin: 18, down: [
    { share: 1, across: [{ share: 1, story: "name" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "address" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "town" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "postcode" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "phone" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "email" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "date" }, { share: 3, spacer: true }] },
    { share: 1, across: [{ share: 1, story: "signature" }, { share: 3, spacer: true }] },
    { share: 0.8, story: "foot" },
  ] });
