//! A headless page with no picture codecs of its own (the in-page agent's) refuses a `Decode` and says why
//! (bench/HOST.md `[host.decode]`). `wb run`'s, which has codecs, is tested in wb-cli.

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const OPEN: &str = r#"bench 1
use host { File, Decode, Decoded }
use view { Node, View, el, text }

record State { said: String = "" }
pub builder Photo { x: int = 0 }
pub language Photo {
  fn init(p: Photo) -> State { return State() }
  fn step(st: inout State, p: Photo, source: [File last 1], opens: inout [Decode max 1], opened: [Decoded max 1]) {
    for f in source { opens.push(Decode(blob: f.blob)) }
    for d in opened {
      match d {
        .done(request, picture) => { st.said = "opened" }
        .refused(request, why) => { st.said = "refused {why}" }
        .failed(request, why) => { st.said = why }
      }
    }
  }
  fn text(st: State, p: Photo) -> String { return st.said }
}
pub let photo = Photo()

pub ui Photo {
  /// Photo
  control source = .file()
  /// Board
  fn board(st: State, p: Photo, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

#[test]
fn without_codecs_a_decode_is_refused_as_not_offered_and_noted() {
    let mut page = Page::open(program(OPEN)).with_files(|_| Some(vec![1, 2, 3]));
    let batch = page.run_script(
        "pick input=source path=a.png\nexpect text=photo value=\"refused notOffered\"\npick input=source path=a.png\n",
    );
    let said = batch_text(&batch);
    assert!(!batch.failed(), "{said}");
    assert!(said.contains("no picture codecs"), "{said}");
}
