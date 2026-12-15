//! A picture the header already puts past the cap is refused before the page is asked to decode it, so the browser
//! allocates nothing for it (bench/HOST.md `[host.blob-cap]`).

use wb_abi::schema::job_kind;
use wb_abi::{Request, RunJob};
use wb_core::files::GivenFile;
use wb_core::session_run::SessionRun;
use wb_host::Place;

const LOOK: &str = r#"bench 1
use host { File, Picture, Decode, Decoded }
use view { Node, View, el, text }

record State { said: String = "" }
pub builder Look { fit: int = 0 }
pub language Look {
  fn clock(p: Look) -> Clock { return .demand }
  fn init(p: Look) -> State { return State() }
  fn step(st: inout State, p: Look, source: [File last 1], opens: inout [Decode max 1], opened: [Decoded max 1]) {
    for f in source { opens.push(Decode(blob: f.blob, fit: p.fit)) }
    for d in opened {
      st.said = match d {
        .done(request, picture) => "opened"
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
    }
  }
}
pub let look = Look()

pub ui Look {
  /// Photo
  control source = .file(accept: ["image/*"])
  fn said(st: State, p: Look, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A PNG that is only a header claiming `width` x `height`.
fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    out
}

/// Picks `bytes` on the page's run, and says whether the page was asked to decode and what the state says.
fn pick(bytes: Vec<u8>) -> (bool, String) {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let job = RunJob {
        job: 1,
        name: "look.bench".into(),
        text: LOOK.into(),
        step: 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    let a = s.take(&job, None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    s.requests();
    s.show_frame(0);
    let file = GivenFile {
        name: "a.png".into(),
        media: "image/png".into(),
        bytes,
    };
    let (frame, why) = s.give_files(0, "source", vec![file]);
    assert_eq!(why, None);
    let mut requests = frame.requests;
    for ms in (0..=500).step_by(100) {
        requests.extend(s.display_frame(f64::from(ms)).requests);
        while s.has_more() {
            requests.extend(s.continue_frame().requests);
        }
    }
    let asked = requests.iter().any(|r| matches!(r, Request::Decode { .. }));
    let state = s.live().expect("a run").state_json();
    let said = state.get("said").and_then(wb_base::Value::as_str).unwrap_or("");
    (asked, said.to_owned())
}

#[test]
fn a_picture_whose_header_passes_the_cap_is_refused_without_asking_the_page() {
    assert_eq!(pick(png_header(8192, 4097)), (false, "refused tooLarge".to_owned()));
}

#[test]
fn a_picture_at_the_cap_is_asked_of_the_page() {
    assert_eq!(pick(png_header(8192, 4096)), (true, String::new()));
}
