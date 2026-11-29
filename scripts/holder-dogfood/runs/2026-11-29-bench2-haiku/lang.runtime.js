// No runtime. The screen has no state and no run of its own, and sends and takes
// nothing through a port: a delivery is a wire the workbench makes between two
// parts, and "one step late" is that wire's delay option (draft, Part 3; API.md).
// The screen's own check (lang.grammar.js) reads the held parts' families; it does not step them.
