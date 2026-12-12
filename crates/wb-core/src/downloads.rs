//! Downloads, decided here and not in the thin layer: a save carries a tag, the page answers `saved(tag, outcome, code)`,
//! and a file the platform refuses by its extension is offered again as the one entry of a store-only zip. The core keeps no
//! list of extensions: the platform's refusal (`rejected_extension`) is the whole rule. One instance can hold several
//! `Downloads`, and the page answers them through the one `saved` export, so their tag ranges are apart: the editor core's
//! own downloads (a page or a package) number from 1, an action's files from `ACTION_FIRST_TAG`
//! (`session_run::action_run`), the run's step `Save`s from `FIRST_TAG` and its pictures from `FIRST_PICTURE_TAG`
//! (`session_run::effects`).

use wb_abi::Request;
use wb_abi::schema::{mime, save_outcome};
use wb_package::{ZipEntry, zip_stored};

/// The code the artifact host answers a save of an extension it does not take.
pub const REJECTED_EXTENSION: &str = "rejected_extension";

struct Pending {
    tag: u32,
    name: String,
    kind: u32,
    bytes: Vec<u8>,
    /// The name of the file this one is the zip of, when it is one.
    zipped_from: Option<String>,
}

/// What an outcome came to: the line to show beside the button, and the offer to make again, if any.
#[derive(Debug)]
pub struct Saved {
    /// Empty when the tag is not one this instance asked.
    pub line: String,
    pub again: Option<Request>,
}

#[derive(Default)]
pub struct Downloads {
    last: u32,
    pending: Vec<Pending>,
}

fn size(n: usize) -> String {
    if n == 1 {
        "1 byte".to_owned()
    } else {
        format!("{n} bytes")
    }
}

impl Downloads {
    /// Tags from `last` + 1, so a second set of downloads of one instance answers apart from the first.
    pub fn starting_after(last: u32) -> Self {
        Downloads {
            last,
            pending: Vec::new(),
        }
    }

    /// The request that offers `bytes` as the file `name`, under a tag of its own (never 0).
    pub fn offer(&mut self, name: &str, kind: u32, bytes: Vec<u8>) -> Request {
        self.queue(name, kind, bytes, None)
    }

    fn queue(&mut self, name: &str, kind: u32, bytes: Vec<u8>, zipped_from: Option<String>) -> Request {
        self.last += 1;
        let tag = self.last;
        self.pending.push(Pending {
            tag,
            name: name.to_owned(),
            kind,
            bytes: bytes.clone(),
            zipped_from,
        });
        Request::Download {
            name: name.to_owned(),
            mime: kind,
            bytes,
            tag,
        }
    }

    /// The page's answer for `tag`.
    pub fn answer(&mut self, tag: u32, outcome: u32, code: &str) -> Saved {
        let Some(at) = self.pending.iter().position(|p| p.tag == tag) else {
            return Saved {
                line: String::new(),
                again: None,
            };
        };
        let p = self.pending.remove(at);
        let how = |verb: &str| match &p.zipped_from {
            Some(from) => format!(
                "{verb} {} ({}), zipped: {from} was not accepted as it is",
                p.name,
                size(p.bytes.len())
            ),
            None => format!("{verb} {} ({})", p.name, size(p.bytes.len())),
        };
        match outcome {
            save_outcome::SAVED => Saved {
                line: how("saved"),
                again: None,
            },
            save_outcome::DOWNLOADED => Saved {
                line: how("downloaded"),
                again: None,
            },
            _ if code == REJECTED_EXTENSION && p.kind != mime::ZIP && p.zipped_from.is_none() => {
                let zip = zip_stored(&[ZipEntry {
                    name: &p.name,
                    bytes: &p.bytes,
                }]);
                match zip {
                    Ok(z) => {
                        let zname = format!("{}.zip", p.name);
                        let line = format!("{} was not accepted as it is; offering {zname}", p.name);
                        Saved {
                            line,
                            again: Some(self.queue(&zname, mime::ZIP, z, Some(p.name))),
                        }
                    }
                    Err(e) => Saved {
                        line: format!("not saved: {code} ({e})"),
                        again: None,
                    },
                }
            }
            _ => Saved {
                line: format!("not saved: {code}"),
                again: None,
            },
        }
    }
}
