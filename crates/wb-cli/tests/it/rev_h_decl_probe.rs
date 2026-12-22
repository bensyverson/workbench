//! What `wb bundle` declares against what a page may call (bench/HOST.md `[host.invoke]`).

use crate::run_fetch::Dir;

const OWN: &str = r#"bench 1
use host { Tool, Invoke, Invoked }

let store: Tool = Tool(server: "artifacts_data", name: "get", effect: .reads)
FIND_TOOL

record State { n: int = 0 }
pub builder App { x: int = 0 }
pub language App {
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, go: [bool max 1], calls: inout [Invoke max 2], got: [Invoked max 2]) {
    for g in go {
      calls.push(Invoke(to: store))
      FIND
    }
  }
}
pub let app = App()
"#;

fn bundled(name: &str, text: &str) -> (Dir, String) {
    let d = Dir::new(name);
    d.put("own.bench", text);
    d.put("core.wasm", "\u{0}asm");
    let o = d.ok(
        &["bundle", "own.bench", "--wasm", "core.wasm", "--out", "page.html"],
        "",
    );
    (d, o)
}

fn declaration(printed: &str) -> &str {
    let line = printed.lines().find(|l| l.starts_with("artifact declaration: "));
    line.unwrap_or_else(|| panic!("a declaration: {printed}"))
}

/// No page may call `artifacts_data` through `mcp`, and it takes no manifest entry, so none is declared for it.
#[test]
fn a_tool_no_page_may_call_is_not_declared() {
    let both = OWN
        .replace(
            "FIND_TOOL",
            r#"let find: Tool = Tool(server: "Desk", name: "find", effect: .reads)"#,
        )
        .replace("FIND", "calls.push(Invoke(to: find))");
    let (_d, o) = bundled("decl-both", &both);
    let line = declaration(&o);
    assert!(!line.contains("artifacts_data"), "{o}");
    assert!(line.contains(r#""server": "Desk""#), "{o}");
    assert!(
        o.contains("not declared, as no page may call it: artifacts_data get\n"),
        "{o}"
    );
}

#[test]
fn a_page_whose_tools_are_all_refused_declares_no_mcp() {
    let own = OWN.replace("FIND_TOOL\n", "").replace("      FIND\n", "");
    let (_d, o) = bundled("decl-own", &own);
    assert!(!declaration(&o).contains("mcp"), "{o}");
}
