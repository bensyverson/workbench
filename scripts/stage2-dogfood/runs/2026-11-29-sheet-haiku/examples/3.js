import { sheet } from "../lang.grammar.js";
import { face } from "face";

export default ($) => {
  const head = face("Head").family("Garamond").weight(700).sizes(18, 72);
  const body = face("Body").family("Helvetica").weight(400).sizes(6, 14);
  return sheet("Nested")
    .face(head)
    .face(body)
    .page({
      size: { width: 210, height: 297 },
      margin: 10,
      down: [                                                    // box 2 deep
        { size: { width: 190, height: 40 }, text: { face: head, points: 30, words: "Title" } },
        {
          size: { width: 190, height: 240 },
          across: [                                              // box 3 deep
            {
              size: { width: 120, height: 240 },
              down: [                                            // box 4 deep
                {
                  size: { width: 120, height: 120 },
                  across: [                                      // box 5 deep
                    { size: { width: 60, height: 120 }, text: { face: body, points: 10, words: "Left." } },
                    { size: { width: 60, height: 120 }, view: head.view.glyphs },
                  ],
                },
                { size: { width: 120, height: 120 }, view: head.view.specimen },
              ],
            },
            { size: { width: 70, height: 240 }, text: { face: body, points: 8, words: "Side." } },   // box 3 deep
          ],
        },
      ],
    });
};
