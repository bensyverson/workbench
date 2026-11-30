// The built-in page's name, which no author's Dialect or package may take: kit/compose, kit/run and the hosts tell the
// page's part and its wires by it. A part may be named it. No imports, so kit/package can read it too.

/** The page part's name and its Dialect's. */
export const PAGE_NAME = "page";

/** Why the name is refused, as a diagnostic's tip says it. */
export const PAGE_NAME_REASON = `'${PAGE_NAME}' is the built-in page's name (the glue's page.out.<control> and the page's own part)`;
