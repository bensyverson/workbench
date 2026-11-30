import { workbench } from "kit/workbench";
import { layout } from "layout";
import { face } from "face";
import { chart } from "chart";
import { label } from "label";

export default ($) => {
  const body = face("body").family("Times").cut({ weight: 400, slant: false });
  const heading = face("heading").family("Helvetica").cut({ weight: 700, slant: false });

  const setting = layout("typeset")
    .face(body)
    .face(heading)
    .page({ width: 210, height: 297 })
    .text({ role: "body", words: "The quick brown fox jumps over the lazy dog." })
    .text({ role: "heading", words: "Weekly figures" });

  const bars = chart("bars").bars([40, 70, 55, 90, 25]);

  const caption = label("caption")
    .words("Figure 1. Bars for each week.")
    .source("https://example.com/source-data");

  return workbench("press")
    .part(body)
    .part(heading)
    .part(setting)
    .part(bars)
    .part(caption)
    .wire(body.out.measures, setting.in.metrics.body)
    .wire(heading.out.measures, setting.in.metrics.heading)
    .edge(caption.frame.card, bars.frame.plot, {
      scale: 1,
      anchor: { from: ["center", "max"], to: ["center", "max"] },
    })
    .clock("none")
    .show({
      dir: "row",
      items: [
        { share: 3, cell: setting.view.pages },
        {
          share: 1,
          cell: {
            dir: "column",
            items: [
              { share: 1, cell: { tabs: [body.view.specimen, heading.view.specimen] } },
              {
                share: 1,
                cell: {
                  stack: [
                    bars.view.figure,
                    { view: caption.view.caption, hits: "none" },
                  ],
                },
              },
            ],
          },
        },
      ],
    });
};
