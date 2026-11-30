// A page-layout press: pages set in two typefaces, their specimens, and a captioned figure.
import { workbench } from "kit/workbench";
import { layout } from "layout";
import { face } from "face";
import { chart } from "chart";
import { label } from "label";

export default ($) => {
  // The two typefaces: body text and headings.
  const body = face("body")
    .family("Press Serif")
    .cut({ weight: 400, slant: false });
  const heading = face("heading")
    .family("Press Sans")
    .cut({ weight: 700, slant: false });

  // The pages. `role` is the opening name of one of the faces above.
  const book = layout("book")
    .face(body)
    .face(heading)
    .page({ width: 148, height: 210 })
    .text({ role: "heading", words: "On Setting Type" })
    .text({ role: "body", words: "A line is only as even as the measurements it was set by." });

  // The figure and its caption.
  const figure = chart("figure")
    .bars([12, 19, 7, 15, 23]);
  const caption = label("caption")
    .words("Pages set per day")
    .source("https://example.com/pages-per-day");

  return workbench("press")
    .part(body).part(heading).part(book).part(figure).part(caption)
    .wire(body.out.measures, book.in.metrics.body)
    .wire(heading.out.measures, book.in.metrics.heading)
    .edge(caption.frame.card, figure.frame.plot, { scale: 1, anchor: ["center", "max"] })
    .clock("none")
    .show({ dir: "row", items: [
      { share: 2, cell: book.view.pages },
      { share: 1, cell: { dir: "column", items: [
        { share: 1, cell: { tabs: [body.view.specimen, heading.view.specimen] } },
        { share: 1, cell: { stack: [figure.view.figure, { view: caption.view.caption, hits: "none" }] } },
      ] } },
    ] });
};
