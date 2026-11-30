// The harness's own solution of the press task: it shows the packages can do the task. No leg is given it.
import { workbench } from "kit/workbench";
import { layout } from "layout";
import { face } from "face";
import { chart } from "chart";
import { label } from "label";

export default ($) => {
  const body = face("body").family("Garamond").cut({ weight: 400, slant: false });
  const heading = face("heading").family("Futura").cut({ weight: 700, slant: false });
  const book = layout("book").face(body).face(heading)
    .page({ width: 148, height: 210 })
    .text({ role: "heading", words: "On presses" })
    .text({ role: "body", words: "A press sets lines of text." });
  const figure = chart("figure").bars([12, 40, 33]);
  const caption = label("caption").words("Sheets per hour").source("https://example.org/figures");
  return workbench("press")
    .part(body).part(heading).part(book).part(figure).part(caption)
    .wire(body.out.measures, book.in.metrics.body)
    .wire(heading.out.measures, book.in.metrics.heading)
    .edge(caption.frame.card, figure.frame.plot, { scale: 1, anchor: ["center", "max"] })
    .clock("none")
    .show({ dir: "row", items: [
      { share: 3, cell: book.view.pages },
      { share: 1, cell: { tabs: [body.view.specimen, heading.view.specimen] } },
      { share: 2, cell: { stack: [figure.view.figure, { view: caption.view.caption, hits: "none" }] } },
    ] });
};
