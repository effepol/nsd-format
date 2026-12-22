//! What the readers of the machine files (DST, PES, JEF) share: the error,
//! and the way from the records of a file to [`Stitches`]
//! (spec/recognition/CONTRATTO.md §1 and §3.2).
//!
//! A reader decodes its bytes into [`RawRecord`]s, with **y up** as in the
//! DST. Positions are summed here as integers (0.1 mm) in `i64`, converted to
//! mm once (§1.2), and the y axis is flipped here, once (§1.4).

use std::fmt;

use nsd_rec_model::{
    Bounds, Command, Header, Range, ReadConfig, Record, Source, Stitches, Warning, FORMAT_VERSION,
    FRAME_START_Y_DOWN, STITCHES_FORMAT, UNIT_MM,
};
use serde_json::Map;
use sha2::{Digest, Sha256};

/// A file that has nothing to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// Zero bytes.
    Empty,
    /// Not one complete record.
    NoRecords,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Empty => write!(f, "il file è vuoto"),
            ReadError::NoRecords => write!(f, "il file non contiene nessun record leggibile"),
        }
    }
}

impl std::error::Error for ReadError {}

/// One record as read: displacement in 0.1 mm, y up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawRecord {
    pub dx: i32,
    pub dy: i32,
    pub command: Command,
}

/// Extents in 0.1 mm from the start point, y up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Extent {
    pub min_x: i64,
    pub max_x: i64,
    pub min_up: i64,
    pub max_up: i64,
}

impl Extent {
    fn add(e: Option<Extent>, x: i64, up: i64) -> Option<Extent> {
        Some(match e {
            None => Extent {
                min_x: x,
                max_x: x,
                min_up: up,
                max_up: up,
            },
            Some(e) => Extent {
                min_x: e.min_x.min(x),
                max_x: e.max_x.max(x),
                min_up: e.min_up.min(up),
                max_up: e.max_up.max(up),
            },
        })
    }
}

/// What the records say, in 0.1 mm, for the header checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    pub colors: u64,
    pub last_x: i64,
    pub last_up: i64,
    /// Extents of the penetrations.
    pub penetrations: Option<Extent>,
    /// Extents of every record.
    pub all: Option<Extent>,
}

impl Totals {
    pub fn of(raw: &[RawRecord]) -> Totals {
        let (mut x, mut up) = (0i64, 0i64);
        let mut t = Totals {
            colors: 0,
            last_x: 0,
            last_up: 0,
            penetrations: None,
            all: None,
        };
        for r in raw {
            x += i64::from(r.dx);
            up += i64::from(r.dy);
            if r.command == Command::Color {
                t.colors += 1;
            }
            if r.command.is_penetration() {
                t.penetrations = Extent::add(t.penetrations, x, up);
            }
            t.all = Extent::add(t.all, x, up);
        }
        t.last_x = x;
        t.last_up = up;
        t
    }
}

/// 0.1 mm units -> mm. Called once per stored value.
pub fn mm(units: i64) -> f64 {
    units as f64 / 10.0
}

/// The [`Stitches`] of a file: positions, blocks, bounds, source and engine.
///
/// `trims` are ranges of consecutive `jump` records: how a format writes a
/// cut is the reader's business. `color.empty` goes at the end of `warnings`.
#[allow(clippy::too_many_arguments)]
pub fn stitches(
    bytes: &[u8],
    name: &str,
    format: &str,
    cfg: &ReadConfig,
    header: Header,
    raw: &[RawRecord],
    trims: Vec<Range>,
    mut warnings: Vec<Warning>,
) -> Stitches {
    let records = positions(raw);
    let blocks = blocks(&records, &mut warnings);
    let bounds = bounds(&Totals::of(raw));
    Stitches {
        format: STITCHES_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: source(bytes, name, format),
        engine: nsd_rec_model::engine(),
        config: Some(serde_json::to_value(cfg).expect("ReadConfig is JSON")),
        warnings,
        unit: UNIT_MM.to_owned(),
        frame: FRAME_START_Y_DOWN.to_owned(),
        header,
        records,
        blocks,
        trims,
        bounds,
        extra: Map::new(),
    }
}

/// `source`: name, format, SHA-256 and length of the file.
pub fn source(bytes: &[u8], name: &str, format: &str) -> Source {
    let digest = Sha256::digest(bytes);
    Source {
        name: name.to_owned(),
        format: format.to_owned(),
        sha256: digest.iter().map(|b| format!("{b:02x}")).collect(),
        bytes: bytes.len() as u64,
        extra: Map::new(),
    }
}

/// Bounding box of the penetrations, y flipped.
pub fn bounds(totals: &Totals) -> Bounds {
    let e = totals.penetrations.unwrap_or_default();
    Bounds {
        min_x: mm(e.min_x),
        min_y: mm(-e.max_up),
        max_x: mm(e.max_x),
        max_y: mm(-e.min_up),
    }
}

/// Absolute positions, y flipped once.
pub fn positions(raw: &[RawRecord]) -> Vec<Record> {
    let (mut x, mut up) = (0i64, 0i64);
    raw.iter()
        .map(|r| {
            x += i64::from(r.dx);
            up += i64::from(r.dy);
            Record {
                x: mm(x),
                y: mm(-up),
                command: r.command,
            }
        })
        .collect()
}

/// Colour blocks: a `color` record closes the block it ends. Blocks without
/// penetrations are not listed; one closed by a `color` record gives
/// `color.empty`.
pub fn blocks(records: &[Record], warnings: &mut Vec<Warning>) -> Vec<Range> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut stitched = false;
    for (i, r) in records.iter().enumerate() {
        stitched |= r.command.is_penetration();
        if r.command == Command::Color {
            if stitched {
                out.push(Range(start, i));
            } else {
                warnings.push(
                    Warning::new(
                        "color.empty",
                        "cambio colore senza punti prima: nessun blocco vuoto",
                    )
                    .at(i),
                );
            }
            start = i + 1;
            stitched = false;
        }
    }
    if stitched {
        out.push(Range(start, records.len() - 1));
    }
    out
}

/// Every group of consecutive `jump` records.
pub fn jump_runs(raw: &[RawRecord]) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    for (i, _) in (raw.iter().enumerate()).filter(|(_, r)| r.command == Command::Jump) {
        match out.last_mut() {
            Some(run) if run.1 + 1 == i => run.1 = i,
            _ => out.push(Range(i, i)),
        }
    }
    out
}
