//! The same hostile picture headers through every route that can judge them (bench/HOST.md, [host.blob-cap]):
/// headless `wb run` (the codecs `wb` brings) and the page host's core (a `SessionRun` at `Place::Page`, the
/// session the wasm page drives). Both hosts' cores share one header judgment (wb-core session_run's `decode`);
/// what differs is what each does after it, so a case is a disagreement when the two hosts answer differently
/// for one input. Hostile sizes are claimed in headers only; no pixels are allocated here.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use wb_abi::schema::job_kind;
use wb_abi::{Request, RunJob};
use wb_core::files::GivenFile;
use wb_core::session_run::SessionRun;
use wb_host::Place;

const WB: &str = env!("CARGO_BIN_EXE_wb");

/// A program that decodes what it picks and says what the answer was.
fn program(fit: &str) -> String {
    const LOOK: &str = r#"bench 1
use host { File, Picture, Decode, Decoded }
use view { Node, View, el, text }

record State { said: String = "" }
pub builder Look { fit: int = __FIT__ }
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
    LOOK.replace("__FIT__", fit)
}

/// A PNG that is only a header claiming width x height; a decoder that goes past the size check fails on it.
fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    out
}

/// A JPEG whose frame header (SOF0) claims width x height, and nothing after it.
fn jpeg_sof(width: u16, height: u16) -> Vec<u8> {
    let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0, 4, 0xff, 0xc0];
    out.extend_from_slice(&[0xff, 0xff, 0xc0, 0, 17, 8]);
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&[1, 1, 0x11, 0]);
    out
}

/// The page host's core: picks bytes on a SessionRun at Place::Page, and says whether the page was asked to
/// decode and what the state says (the pattern crates/wb-core/tests/it/decode_cap.rs keeps).
fn page_host(bytes: Vec<u8>, fit_default: &str) -> (bool, String) {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let job = RunJob {
        job: 1,
        name: "look.bench".into(),
        text: program(fit_default),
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

/// Headless wb run: the codecs wb brings, through the whole command.
fn headless_run(bytes: &[u8], name: &str, fit_default: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-blob-cap-routes-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("look.bench"), program(fit_default)).expect("write");
    std::fs::write(dir.join("in.png"), bytes).expect("fixture");
    let mut child = Command::new(WB)
        .arg("run")
        .arg(dir.join("look.bench"))
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"pick input=source path=in.png\n")
        .expect("write script");
    let o: Output = child.wait_with_output().expect("wait");
    let said = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    assert!(o.status.code() == Some(0), "{name}: wb run failed: {said}");
    said
}

/// One hostile input: its name, the bytes, the fit the program asks with, and what the spec says must happen
/// (true when the answer must be refused .tooLarge before any decoder allocates, from bench/HOST.md [host.picture]:
/// a source past 2^26 pixels, or what fit gives past 128 MiB of pixels).
struct Case {
    name: &'static str,
    bytes: Vec<u8>,
    fit: &'static str,
    too_large: bool,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "png-1x1",
            bytes: png_header(1, 1),
            fit: "0",
            too_large: false,
        },
        Case {
            name: "png-0x0",
            bytes: png_header(0, 0),
            fit: "0",
            too_large: false,
        },
        Case {
            name: "png-at-cap",
            bytes: png_header(8192, 4096),
            fit: "0",
            too_large: false,
        },
        Case {
            name: "png-one-over",
            bytes: png_header(8192, 4097),
            fit: "0",
            too_large: true,
        },
        Case {
            name: "png-u32-product",
            bytes: png_header(65536, 65536),
            fit: "0",
            too_large: true,
        },
        Case {
            name: "png-u32max",
            bytes: png_header(u32::MAX, u32::MAX),
            fit: "0",
            too_large: true,
        },
        Case {
            name: "png-fit-shrinks",
            bytes: png_header(8192, 4097),
            fit: "4096",
            too_large: false,
        },
        Case {
            name: "jpeg-one-over",
            bytes: jpeg_sof(8192, 4097),
            fit: "0",
            too_large: true,
        },
        Case {
            name: "jpeg-at-cap",
            bytes: jpeg_sof(8192, 4096),
            fit: "0",
            too_large: false,
        },
    ]
}

#[test]
fn the_same_hostile_headers_get_the_same_answer_from_both_hosts() {
    let mut rows = Vec::new();
    let mut disagreements = Vec::new();
    for case in cases() {
        let header = wb_host::header_size(&case.bytes);
        let (asked, said) = page_host(case.bytes.clone(), case.fit);
        let headless = headless_run(&case.bytes, case.name, case.fit);
        let page_answer = if case.too_large {
            if !asked && said == "refused tooLarge" {
                "refused tooLarge (never asked)"
            } else {
                disagreements.push(format!("{}: page host asked={asked} said={said:?}", case.name));
                "DISAGREES"
            }
        } else if asked {
            "let through to the page's codec"
        } else {
            disagreements.push(format!(
                "{}: page host refused a picture under the cap: said={said:?}",
                case.name
            ));
            "DISAGREES"
        };
        let headless_answer = if headless.contains("why: .tooLarge") {
            if case.too_large {
                "refused tooLarge (from the header, before the codecs)"
            } else {
                disagreements.push(format!("{}: headless refused a picture under the cap", case.name));
                "DISAGREES"
            }
        } else if headless.contains(".failed(") || headless.contains(".done(") {
            if case.too_large {
                disagreements.push(format!("{}: headless did not refuse: {headless}", case.name));
                "DISAGREES"
            } else {
                "let through to wb's codec (which failed on the header-only file)"
            }
        } else {
            disagreements.push(format!("{}: headless said neither: {headless}", case.name));
            "DISAGREES"
        };
        rows.push(format!(
            "{:<16} header={header:?} too_large={} page=[{page_answer}] headless=[{headless_answer}]",
            case.name, case.too_large
        ));
    }
    println!("{}", rows.join("\n"));
    assert!(
        disagreements.is_empty(),
        "the hosts disagree:\n{}",
        disagreements.join("\n")
    );
}
