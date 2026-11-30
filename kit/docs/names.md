# Names, namespaces and refs

Read this when a name must be unique only inside one instance (a flow within an account), or a `ref` must resolve there.

- **`name(ns)`** declares a name in namespace `ns`. A namespace spans the **whole Program**: two declarations of one name anywhere are B002.
- **`name(ns, { within: "account" })`** makes it unique only within each `account` instance: the construct declaring it, or an ancestor. A `state` construct's names stay Program-wide, so they cannot repeat.
- **`ref(ns)`** names a declared one, earlier or later in the Program (B003, with a did-you-mean). When `ns` has `within`, the ref resolves within the enclosing instance. A `ref` outside every such instance is D011.
- **The shape of a name:** a JavaScript identifier. `_x` and `h$t` pass; `9jet` and `a-b` are B004. No option narrows it: refuse more with your own check. The root's opening name, the Program's own, is any non-empty string.
- **`program(ns)`** declares a name too: the opening name of the Program handed to it, `.<slot>(<part>)`. A `ref(ns)` of such a namespace takes the Program itself (`<part>`, the builder chain), never its name as text (B004), and must be one the Program holds there (B003, resolved forward). A namespace is declared into by `name()` or by `program()`, not both (D011).
- **`handle(<side>, { of: ns })`** names a member of a Program held in `ns` (`<part>.in.<port>`): the kit checks the Program is held and the member exists (B003, with a did-you-mean), so a member of another Program never needs a text address ([API.md](../API.md) ▸ `defineGrammar`, "Arguments").
- **`ref` inside a shape** works too: `data({ forces: listOf(ref("force")) })`.
- **Record keys:** an opening argument's spec takes `{ as: "key" }` last to name its record key; a slot's `as` names the slot's key ([record.md](record.md)).

## Names that make ports

A port declared `each: "<ns>"` has one member per name your Program declares in `<ns>`: `<part>.out.<port>.<name>`. A port declared `to: "<ns>"` has one per input of a held Program you name with a handle: `<part>.out.<port>.<held>.<input>`. A member's handle exists once the declaring call is made, so declare first and take the handle after (API.md ▸ Seams, "Port families").
