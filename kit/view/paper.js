// A render view's paper: light in both of the host's themes, because a view's author writes dark ink on a white page
// and has no way to ask which theme is showing. `color-scheme` makes the view's native widgets light too. No
// specificity, so any rule of a host's or a view's own wins. A panel (<wb-panel>) is the kit's to draw and follows the
// theme.

import { SHELL_TAG } from "./tag.js";

export const PAPER_STYLE = `:where(${SHELL_TAG}) { color-scheme: light; background: #fff; color: #1a1a1a; }`;
