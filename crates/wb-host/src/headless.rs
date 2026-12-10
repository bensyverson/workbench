//! The headless place's simulator settings (`[host.headless]`), shared by `wb run` and tests: the fixed defaults, and
//! what `--deny` takes away. A capability leaf adds the settings its simulator needs (the store file, the out folder).

use crate::capability::{Capability, Place};
use crate::decide::Offers;
use std::collections::BTreeSet;

/// `2026-01-01T12:00:00Z` in milliseconds since 1970-01-01T00:00Z: the headless wall clock's start.
pub const DEFAULT_NOW_EPOCH_MS: i64 = 1_767_268_800_000;
/// The headless zone: UTC.
pub const DEFAULT_NOW_OFFSET_MINUTES: i32 = 0;

/// An instant of the wall clock with the zone it is written in: what `now at=` and `--now` take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallInstant {
    /// Milliseconds since 1970-01-01T00:00Z.
    pub epoch_ms: i64,
    /// The zone's offset from UTC, east positive.
    pub offset_minutes: i32,
}

const SHAPE: &str = "an instant is `yyyy-mm-ddThh:mm:ss` and a zone, `Z` or `+hh:mm` or `-hh:mm`";

/// Days from 1970-01-01 to the civil date `y-m-d` (proleptic Gregorian; Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day number: the inverse of [`days_from_civil`].
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `2026-01-01T12:00:00Z` or `…-05:00`: whole seconds and a numeric zone, nothing looser. The error names the shape.
pub fn parse_instant(text: &str) -> Result<WallInstant, String> {
    let bad = |why: &str| format!("`{text}` is not an instant: {why}; {SHAPE}.");
    let b = text.as_bytes();
    if b.len() < 20 || !text.is_ascii() {
        return Err(bad("it is too short or not plain text"));
    }
    let num = |from: usize, len: usize, sep: Option<(usize, u8)>| -> Result<i64, String> {
        if let Some((at, c)) = sep
            && b[at] != c
        {
            return Err(bad(&format!("expected `{}` at character {}", c as char, at + 1)));
        }
        let digits = &text[from..from + len];
        if !digits.bytes().all(|c| c.is_ascii_digit()) {
            return Err(bad(&format!("`{digits}` is not {len} digits")));
        }
        digits.parse::<i64>().map_err(|_| bad("a number does not read"))
    };
    let year = num(0, 4, None)?;
    let month = num(5, 2, Some((4, b'-')))?;
    let day = num(8, 2, Some((7, b'-')))?;
    let hour = num(11, 2, Some((10, b'T')))?;
    let minute = num(14, 2, Some((13, b':')))?;
    let second = num(17, 2, Some((16, b':')))?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return Err(bad("no such date"));
    }
    if hour > 23 || minute > 59 || second > 59 {
        return Err(bad("no such time of day"));
    }
    let offset_minutes = match &text[19..] {
        "Z" => 0,
        zone if zone.len() == 6 && (zone.starts_with('+') || zone.starts_with('-')) => {
            // digits only: `parse` alone would take a second sign (`++5:00`)
            let digits = |s: &str| {
                s.bytes()
                    .all(|c| c.is_ascii_digit())
                    .then(|| s.parse::<i64>().ok())
                    .flatten()
            };
            let h = digits(&zone[1..3]).filter(|_| zone.as_bytes()[3] == b':');
            let m = digits(&zone[4..6]);
            match (h, m) {
                (Some(h), Some(m)) if h <= 23 && m <= 59 => {
                    let east = h * 60 + m;
                    (if zone.starts_with('-') { -east } else { east }) as i32
                }
                _ => return Err(bad("the zone is not `Z` or `±hh:mm`")),
            }
        }
        _ => return Err(bad("the zone is not `Z` or `±hh:mm`")),
    };
    let secs = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
    Ok(WallInstant {
        epoch_ms: (secs - i64::from(offset_minutes) * 60) * 1000,
        offset_minutes,
    })
}

impl WallInstant {
    /// The instant as `parse_instant` reads it, in its own zone: `2026-01-01T12:00:00Z`, `…-05:00`. Milliseconds are
    /// dropped (the clock moves with T, which is exact; a script names whole seconds).
    pub fn text(&self) -> String {
        let local = self.epoch_ms.div_euclid(1000) + i64::from(self.offset_minutes) * 60;
        let (days, rem) = (local.div_euclid(86_400), local.rem_euclid(86_400));
        let (y, m, d) = civil_from_days(days);
        let zone = match self.offset_minutes {
            0 => "Z".to_string(),
            o => format!(
                "{}{:02}:{:02}",
                if o < 0 { '-' } else { '+' },
                o.abs() / 60,
                o.abs() % 60
            ),
        };
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}{zone}",
            rem / 3600,
            rem % 3600 / 60,
            rem % 60
        )
    }
}

/// `--deny <name>` named no capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownCapability(pub String);

impl std::fmt::Display for UnknownCapability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let all: Vec<&str> = Capability::ALL.iter().map(|c| c.id()).collect();
        write!(f, "`{}` is not a capability; the names are {}.", self.0, all.join(", "))
    }
}

/// A list of capability names as the page takes them (`?deny=a,b`): each name is trimmed and an empty one skipped, as
/// `--deny` takes one name at a time. A name that is no capability is an error, never ignored (a denial that quietly
/// does nothing would offer what the person took away).
pub fn parse_denied(list: &str) -> Result<Vec<Capability>, UnknownCapability> {
    list.split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| Capability::parse(n).ok_or_else(|| UnknownCapability(n.to_string())))
        .collect()
}

/// How a headless run simulates the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    denied: BTreeSet<Capability>,
    /// The wall clock at the start.
    pub now_epoch_ms: i64,
    pub now_offset_minutes: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            denied: BTreeSet::new(),
            now_epoch_ms: DEFAULT_NOW_EPOCH_MS,
            now_offset_minutes: DEFAULT_NOW_OFFSET_MINUTES,
        }
    }
}

impl Settings {
    /// `--now <instant>`, or `now at=`: the wall clock reads `instant` from the start, in its zone, advancing with T.
    /// A text that is no instant is refused and changes nothing.
    pub fn set_now(&mut self, instant: &str) -> Result<(), String> {
        let at = parse_instant(instant)?;
        self.now_epoch_ms = at.epoch_ms;
        self.now_offset_minutes = at.offset_minutes;
        Ok(())
    }

    /// `--deny <capability>`: the place does not offer it from the start.
    pub fn deny(&mut self, name: &str) -> Result<(), UnknownCapability> {
        let cap = Capability::parse(name).ok_or_else(|| UnknownCapability(name.to_string()))?;
        self.denied.insert(cap);
        Ok(())
    }

    pub fn denied(&self) -> impl Iterator<Item = Capability> + '_ {
        self.denied.iter().copied()
    }

    pub fn is_denied(&self, cap: Capability) -> bool {
        self.denied.contains(&cap)
    }

    /// What this headless place offers.
    pub fn offers(&self) -> Offers<'static> {
        let mut o = Offers::new(Place::Headless);
        for c in &self.denied {
            o.deny(*c);
        }
        o
    }
}
