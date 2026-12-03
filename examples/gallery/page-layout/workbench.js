import { workbench, page } from "kit/workbench";
import { typeface } from "typeface";
import { setter } from "setter";

// Advance widths in thousandths of an em, after the standard Times Roman and Helvetica metrics.
const ROMAN = [
  { chars: "'", width: 180 }, { chars: "|", width: 200 }, { chars: " ,.", width: 250 }, { chars: "/:;\\ijlt", width: 278 },
  { chars: "!()-I[]`fr", width: 333 }, { chars: "Js", width: 389 }, { chars: "\"", width: 408 }, { chars: "?acez", width: 444 },
  { chars: "^", width: 469 }, { chars: "{}", width: 480 }, { chars: "#$*0123456789_bdghknopquvxy", width: 500 }, { chars: "~", width: 541 },
  { chars: "FPS", width: 556 }, { chars: "+<=>", width: 564 }, { chars: "ELTZ", width: 611 }, { chars: "BCR", width: 667 },
  { chars: "ADGHKNOQUVXYw", width: 722 }, { chars: "&m", width: 778 }, { chars: "%", width: 833 }, { chars: "M", width: 889 },
  { chars: "@", width: 921 }, { chars: "W", width: 944 },
];
const GROTESK = [
  { chars: "'", width: 191 }, { chars: "ijl", width: 222 }, { chars: "|", width: 260 }, { chars: " !,./:;I[\\]ft", width: 278 },
  { chars: "()-`r", width: 333 }, { chars: "{}", width: 334 }, { chars: "\"", width: 355 }, { chars: "*", width: 389 },
  { chars: "^", width: 469 }, { chars: "Jcksvxyz", width: 500 }, { chars: "#$0123456789?L_abdeghnopqu", width: 556 }, { chars: "+<=>~", width: 584 },
  { chars: "FTZ", width: 611 }, { chars: "&ABEKPSVXY", width: 667 }, { chars: "CDHNRUw", width: 722 }, { chars: "GOQ", width: 778 },
  { chars: "Mm", width: 833 }, { chars: "%", width: 889 }, { chars: "W", width: 944 }, { chars: "@", width: 1015 },
];

export default ($) => {
  const font = typeface("font")
    .face("roman", { family: "Times New Roman, Times, serif", line: 1200, ascent: 900, fallback: 500, widths: ROMAN })
    .face("grotesk", { family: "Helvetica, Arial, sans-serif", line: 1250, ascent: 940, fallback: 556, widths: GROTESK })
    .face("typewriter", { family: "Courier New, Courier, monospace", line: 1200, ascent: 880, fallback: 600, widths: [] })
    .start("roman");

  const book = setter("book")
    .param("measure", { value: 230, min: 60, max: 420 })
    .param("height", { value: 300, min: 60, max: 560 })
    .param("size", { value: 11, min: 6, max: 36 })
    .param("margin", { value: 28, min: 0, max: 60 })
    .param("indent", { value: 14, min: 0, max: 48 })
    .param("gap", { value: 0, min: 0, max: 2 })
    .param("align", { value: "justify", options: ["left", "justify", "center", "right"] })
    .param("breaks", { value: "balanced", options: ["firstfit", "balanced"] })
    .param("keep", { value: true })
    .text("The lighthouse keeper wrote one page every evening, and never more. He measured his lines by the width of the window sill, which was narrow, and his pages by the height of the lamp.\nWhen the winter came he found that the words would not sit still. A wide letter pushed its neighbor onto the next line; the next line pushed the paragraph over the page; and the page, once turned, would not turn back.\nHe tried a plainer hand, then a tighter one. He tried leaving more room between the lines, and less between the words. Each change moved everything that came after it.\nIn spring a visitor asked what he had written all winter. The keeper thought about it for a long while, and said that he had mostly been arranging it.");

  return workbench("typesetting")
    .part(font)
    .part(book)
    .edge(font.frame.em, book.frame.fu, { scale: 1 })
    .wire(font.out.metrics, book.in.metrics)
    .wire(page.out.write, book.in.write)
    .wire(page.out.choose, font.in.choose)
    .wire(page.out.widen, font.in.widen)
    .wire(page.out.tracking, font.in.tracking)
    .wire(page.out.leading, font.in.leading)
    .wire(page.out.wordspace, font.in.wordspace)
    .wire(page.out.glyph, font.in.glyph)
    .wire(page.out.nudge, font.in.nudge)
    .wire(page.out.reset, font.in.reset)
    .show({ dir: "row", items: [
      { share: 3, cell: { tabs: [book.view.draft, font.view.specimen] } },
      { share: 5, cell: { tabs: [book.view.proof, book.view.desk] } },
    ] });
};
