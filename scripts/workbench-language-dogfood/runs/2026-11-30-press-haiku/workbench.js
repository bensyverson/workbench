import { workbench } from "kit/workbench";
import { face } from "face";
import { layout } from "layout";
import { chart } from "chart";
import { label } from "label";

export default ($) => {
  // Two typefaces: one for body text, one for headings.
  const body = face("body")
    .family("Georgia")
    .cut({ weight: 400, slant: false });
  const heading = face("heading")
    .family("Helvetica")
    .cut({ weight: 700, slant: false });

  // The layout sets one line in each face. It holds both faces; its
  // metrics inputs are wired from the faces' measures below.
  const sheet = layout("sheet")
    .face(body)
    .face(heading)
    .page({ width: 210, height: 297 })
    .text({ role: "heading", words: "A Press of Two Faces" })
    .text({ role: "body", words: "Set in one face for body text and one for headings." });

  const figure = chart("figure").bars([4, 7, 5, 9]);

  // The caption links to the figure's source. The source address is a
  // placeholder: the task gave none.
  const caption = label("caption")
    .words("Figure 1. Four bars.")
    .source("https://example.com/figure-source");

  return workbench("press")
    .part(body)
    .part(heading)
    .part(sheet)
    .part(figure)
    .part(caption)
    .wire(body.out.measures, sheet.in["metrics.body"])
    .wire(heading.out.measures, sheet.in["metrics.heading"])
    // The caption sits inside the figure's bottom edge, centered:
    // its bottom centre on the figure's bottom centre, at scale 1 (pixels).
    .edge(caption.frame.card, figure.frame.plot, {
      scale: 1,
      anchor: { from: ["center", "max"], to: ["center", "max"] },
    })
    // Nothing animates: the run steps only when an input arrives.
    .clock("none")
    .show({
      dir: "row",
      items: [
        { share: 3, cell: sheet.view.pages },
        { share: 2, cell: { tabs: [body.view.specimen, heading.view.specimen] } },
        {
          share: 2,
          cell: {
            // Bottom first. The figure takes every press in its box;
            // the caption takes none, so presses reach the figure beneath it.
            stack: [
              { view: figure.view.figure, hits: "all" },
              { view: caption.view.caption, hits: "none" },
            ],
          },
        },
      ],
    });
};
