// The Bench the hit fixtures are written in. A fixture draws shapes into one 600 by 300 svg through a `Scene`: a control is a
// shape (or a group) that sends `Pick(id: N)` when pressed and carries `title: "eN"`, so the page's DOM names it and `wb run`
// can read which one a press reached; a cover is a plain shape that takes no gesture. A point no control takes is answered `none`
// (`wb run` refuses the press, WB030, and the browser finds no control above the element it lands on).

/** The box a fixture draws in, in CSS pixels from its top left corner (the svg is given this size). */
export const BOX = { width: 600, height: 300 };
/** The answer for a point that no control takes. */
export const NONE = "none";
/** The most controls a scene holds (a `Pick`'s id is `0...MAX_CONTROLS`). */
export const MAX_CONTROLS = 99;

/** The title of control `id` (the page's DOM attribute, and the `label` of `wb run`'s `names`). @param {number} id */
export const titleOf = (id) => `e${id}`;

/** A number as a Bench `f64` literal. @param {number} n */
export const f = (n) => (Number.isInteger(n) ? `${n}.0` : String(n));

/**
 * One fixture's shapes. `controls` says, by id, what each control is, for a failure message.
 */
export class Scene {
  /** @type {string[]} */
  controls = [];

  /** @param {string} what @returns {number} the next control's id */
  #next(what) {
    const id = this.controls.length;
    if (id >= MAX_CONTROLS) throw new Error(`a scene holds at most ${MAX_CONTROLS} controls`);
    this.controls.push(what);
    return id;
  }

  /** @param {number} id @returns {string} the attributes that make a shape control `id` */
  #on(id) {
    return `title: "${titleOf(id)}", on: send(pick, Pick(id: ${id}))`;
  }

  /** @param {string} what @param {number} x @param {number} y @param {number} w @param {number} h @param {string} [extra] @returns {string} */
  rect(what, x, y, w, h, extra = "") {
    const id = this.#next(what);
    return `el(.rect, .(x: ${f(x)}, y: ${f(y)}, width: ${f(w)}, height: ${f(h)}, ${this.#on(id)}${extra ? `, ${extra}` : ""}), [])`;
  }

  /** @param {string} what @param {number} cx @param {number} cy @param {number} r @param {string} [extra] @returns {string} */
  circle(what, cx, cy, r, extra = "") {
    const id = this.#next(what);
    return `el(.circle, .(cx: ${f(cx)}, cy: ${f(cy)}, r: ${f(r)}, ${this.#on(id)}${extra ? `, ${extra}` : ""}), [])`;
  }

  /**
   * An ellipse as VIEWS.md gives it (`rx` and `ry` only; the table has no `cx` or `cy` for an ellipse): placed by a translate.
   * @param {string} what @param {number} cx @param {number} cy @param {number} rx @param {number} ry @returns {string}
   */
  ellipse(what, cx, cy, rx, ry) {
    const id = this.#next(what);
    return `el(.g, .(transform: [.translate(x: ${f(cx)}, y: ${f(cy)})]), [el(.ellipse, .(rx: ${f(rx)}, ry: ${f(ry)}, ${this.#on(id)}), [])])`;
  }

  /**
   * A group. With `what` it is a control itself (the press goes to the group); without, only its transform and its kids.
   * @param {string | null} what @param {string[]} transform each as Bench writes it: `.translate(x: 1.0, y: 2.0)` @param {string[]} kids @returns {string}
   */
  g(what, transform, kids) {
    const attrs = [];
    if (transform.length > 0) attrs.push(`transform: [${transform.join(", ")}]`);
    if (what !== null) attrs.push(this.#on(this.#next(what)));
    return `el(.g, .(${attrs.join(", ")}), [${kids.join(", ")}])`;
  }

  /** A plain shape: it paints and takes no gesture. @param {"rect" | "circle" | "ellipse"} tag @param {string} attrs `x: 1.0, ...` @returns {string} */
  cover(tag, attrs) {
    return `el(.${tag}, .(${attrs}), [])`;
  }

  /** A plain rectangle. @param {number} x @param {number} y @param {number} w @param {number} h @param {string} [extra] @returns {string} */
  plate(x, y, w, h, extra = "") {
    return this.cover("rect", `x: ${f(x)}, y: ${f(y)}, width: ${f(w)}, height: ${f(h)}${extra ? `, ${extra}` : ""}`);
  }
}

/**
 * The Program a fixture's shapes make: a `board` view (the svg) and a `readout` view that says how many presses the run has
 * heard and which control the last one reached.
 * @param {readonly string[]} body the svg's children
 * @returns {string}
 */
export function program(body) {
  return `bench 1
use view { Node, View, el, text, send }

record Pick { id: int in 0...${MAX_CONTROLS} }
record State { out last: int, out n: int }
pub builder Hits { gain: int in 1...5 = 1 }
pub language Hits {
  fn init(p: Hits) -> State { return State(last: -1, n: 0) }
  fn step(st: inout State, p: Hits, pick: [Pick max 8]) {
    for x in pick {
      st.last = x.id
      st.n += 1
    }
  }
  fn text(st: State, p: Hits) -> String { return "n={st.n} last={st.last}" }
}

pub let hits = Hits()

pub ui Hits {
  control pick = .record
  /// Readout
  fn readout(st: State, p: Hits, w: View) -> Node {
    return el(.div, .(), [text("n={st.n} last={st.last}")])
  }
  /// Board
  fn board(st: State, p: Hits, w: View) -> Node {
    return el(.svg, .(width: ${f(BOX.width)}, height: ${f(BOX.height)}), [
${body.map((b) => `      ${b},`).join("\n")}
    ])
  }
}
`;
}
