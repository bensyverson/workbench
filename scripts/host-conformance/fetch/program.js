// The Program the bundled page plays (fetch/prerelease), for an API on `port`: every request leaves at the start and
// each outcome is written into one line of the view. `/*PLANTED*/` comes from the test.

/** @param {number} port @param {string} planted */
export function program(port, planted) {
  const open = `http://localhost:${port}`;
  const keyed = `http://127.0.0.1:${port}`;
  const dropped = ["Date", "DNT", "Via", "Set-Cookie", "Accept-Charset", "Access-Control-Request-Method"];
  return `bench 1
use host { Endpoint, Secret, Fetch, Fetched, Method, Started, get }
use view { Node, View, el, text }

// ${planted}
let api: Endpoint = Endpoint(origin: "${open}")
let mine: Endpoint = Endpoint(origin: "${keyed}", auth: .bearer(key: Secret(name: "a_key")))

record State { said: String = "" }
pub builder Board { x: int = 0 }
pub language Board {
  fn init(p: Board) -> State { return State() }
  fn step(st: inout State, p: Board, s: [Started max 1], asks: inout [Fetch max 32], got: [Fetched max 32]) {
    for x in s {
      asks.push(api.get("/open", "read"))
      asks.push(api.get("/redirect", "redirect"))
      asks.push(Fetch(to: api, method: .post, path: "/closed", body: "plain-body".utf8, tag: "plain"))
      asks.push(Fetch(to: api, method: .post, path: "/closed", headers: [.(name: "X-Own", value: "1")], tag: "own"))
      asks.push(Fetch(to: api, method: .post, path: "/post", body: "entry".utf8, tag: "write"))
${dropped.map((name, i) => `      asks.push(Fetch(to: api, method: .get, path: "/dropped", headers: [.(name: "${name}", value: "v")], tag: "d${i}"))`).join("\n")}
      asks.push(Fetch(to: api, method: .get, path: "/agent", headers: [.(name: "User-Agent", value: "mine/1")], tag: "agent"))
      asks.push(Fetch(to: api, method: .get, path: "/dropped", headers: [.(name: "X-Snow", value: "snow ☃")], tag: "snow"))
      asks.push(Fetch(to: api, method: .get, path: "/headers", want: ["X-Hidden", "Content-Encoding"], tag: "headers"))
      asks.push(mine.get("/me", "me"))
      asks.push(mine.get("/echo", "echo"))
      asks.push(mine.get("/denied", "denied"))
    }
    for a in got {
      match a {
        .done(request, response) => {
          var names = ""
          for h in response.headers { names = names + h.name + "," }
          st.said = st.said + "|{request.tag} done {response.status} " + names
          if request.tag == "denied" { asks.push(mine.get("/me", "again")) }
        }
        .refused(request, why) => st.said = st.said + "|{request.tag} refused {why}"
        .failed(request, why) => st.said = st.said + "|{request.tag} failed " + why
      }
    }
  }
}
pub let board = Board()

pub ui Board {
  /// Board
  fn view(st: State, p: Board, v: View) -> Node { return el(.div, .(), [text("RES" + "[" + st.said + "]END")]) }
}
`;
}
