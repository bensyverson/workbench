import { workbench } from "kit/workbench";
import { layout } from "layout";
import { face } from "face";
import { chart } from "chart";
import { label } from "label";

export default ($) => {
  const body = face("body")
    .family("Source Serif")
    .cut({ weight: 400, slant: false });
  const heading = face("heading")
    .family("Source Sans")
    .cut({ weight: 700, slant: false });

  // A text's role is the opening name of a face the layout holds.
  const pages = layout("pages")
    .face(body)
    .face(heading)
    .page({ width: 148, height: 210 })
    .text({ role: "heading", words: "A Year at the Press" })
    .text({ role: "body", words: "Set from its own measurements." });

  const figure = chart("figure").bars([35, 50, 42, 68, 80, 74]);
  const caption = label("caption")
    .words("Sheets printed by month")
    .source("https://example.com/press-figures");

  return workbench("press")
    .part(body)
    .part(heading)
    .part(pages)
    .part(figure)
    .part(caption)
    .wire(body.out.measures, pages.in.metrics.body)
    .wire(heading.out.measures, pages.in.metrics.heading)
    .edge(caption.frame.card, figure.frame.plot, { scale: 1, anchor: ["center", "max"] })
    .clock("none")
    .show({ dir: "row", items: [
      { share: 2, cell: pages.view.pages },
      { share: 1, cell: { dir: "column", items: [
        { share: 1, cell: { tabs: [body.view.specimen, heading.view.specimen] } },
        { share: 1, cell: { stack: [figure.view.figure, { view: caption.view.caption, hits: "none" }] } },
      ] } },
    ] });
};
