//! DST reader of the recognition engine: step 1 of the chain
//! (spec/recognition/CONTRATTO.md §1 and §3.2).
//!
//! Reads every record of a DST file into [`Stitches`]. It does not interpret
//! the stitches and drops no record: everything that is not as expected
//! becomes a warning (codes of §1.5). Written from scratch from the public
//! descriptions of the format cited in §0.2.
//!
//! Positions are summed as integers (0.1 mm) in `i64` and converted to mm
//! once, when the record is stored (§1.2). The DST y axis points up; it is
//! flipped here, once (§1.4).

mod body;
mod header;

use std::fmt;

use nsd_rec_model::{
    Bounds, Command, Engine, Range, ReadConfig, Record, Source, Stitches, Warning, FORMAT_VERSION,
    FRAME_START_Y_DOWN, STITCHES_FORMAT, UNIT_MM,
};
use serde_json::Map;
use sha2::{Digest, Sha256};

use body::{Body, RawRecord};
use header::ParsedHeader;

/// Name of the engine written in `engine`.
pub const ENGINE_NAME: &str = "dst2nsd";
/// Version of the engine written in `engine`: the version of this crate.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Size of the DST header.
pub const HEADER_LEN: usize = 512;

/// A file that has nothing to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// Zero bytes.
    Empty,
    /// Not one complete record after the header.
    NoRecords,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Empty => write!(f, "il file è vuoto"),
            ReadError::NoRecords => write!(f, "il file non contiene nessun record DST"),
        }
    }
}

impl std::error::Error for ReadError {}

/// Reads a DST file.
///
/// `name` goes into `source.name`; `cfg` is the `read` section of the
/// configuration. Returns [`ReadError`] only for an empty file or one without
/// a complete record; every other problem is a warning.
pub fn read_dst(bytes: &[u8], name: &str, cfg: &ReadConfig) -> Result<Stitches, ReadError> {
    if bytes.is_empty() {
        return Err(ReadError::Empty);
    }
    let mut warnings = Vec::new();

    // 1–2. Header and start of the body.
    let present = bytes.starts_with(b"LA:");
    let mut parsed = if present {
        header::parse(&bytes[..bytes.len().min(HEADER_LEN)])
    } else {
        ParsedHeader::absent()
    };
    let (body, body_start) = if present {
        (
            Body::decode(bytes.get(HEADER_LEN..).unwrap_or(&[])),
            HEADER_LEN,
        )
    } else {
        warnings.push(Warning::new(
            "header.missing",
            "il file non comincia con l'intestazione «LA:»",
        ));
        let at0 = Body::decode(bytes);
        match bytes.get(HEADER_LEN..) {
            Some(rest) if rest.len() >= 3 => {
                let at512 = Body::decode(rest);
                // Fewer invalid records wins; on a tie, 0 keeps every byte.
                if at512.invalid < at0.invalid {
                    (at512, HEADER_LEN)
                } else {
                    (at0, 0)
                }
            }
            _ => (at0, 0),
        }
    };
    parsed.header.body_start = Some(body_start as u64);
    if body.records.is_empty() {
        return Err(ReadError::NoRecords);
    }
    if parsed.latin1_lines > 0 {
        warnings.push(Warning::new(
            "header.encoding",
            format!(
                "{} righe dell'intestazione non sono UTF-8: lette in Latin-1",
                parsed.latin1_lines
            ),
        ));
    }

    // 3. Records.
    if let Some(first) = body.first_invalid {
        warnings.push(
            Warning::new(
                "record.invalid",
                format!(
                    "{} record con i bit 0 e 1 di b2 non impostati, decodificati comunque",
                    body.invalid
                ),
            )
            .at(first),
        );
    }
    match body.end {
        Some(end) => {
            // `1A` and `1A 00 00` after the end are known trailers (§1.5).
            if body.trailing > 0 && !body.eof_mark {
                warnings.push(
                    Warning::new(
                        "end.trailing",
                        format!("{} byte dopo il codice di fine, ignorati", body.trailing),
                    )
                    .at(end),
                );
            }
        }
        None => {
            if body.truncated > 0 {
                warnings.push(Warning::new(
                    "record.truncated",
                    format!(
                        "ultimo record di {} byte invece di 3, scartato",
                        body.truncated
                    ),
                ));
            }
            warnings.push(Warning::new(
                "end.missing",
                "nessun codice di fine: il file finisce all'ultimo record",
            ));
        }
    }

    // 4. Coordinates.
    let records = positions(&body.records);

    // 5. Blocks, trims, bounds.
    let blocks = blocks(&records, &mut warnings);
    let trims = trims(&records, cfg.trim_jumps as usize);
    let sequins = records
        .iter()
        .filter(|r| r.command == Command::SequinEject)
        .count();
    if sequins > 0 || records.iter().any(|r| r.command == Command::SequinMode) {
        warnings.push(Warning::new(
            "sequins.present",
            format!("paillettes nel file: {sequins} lanci"),
        ));
    }
    let totals = Totals::of(&body.records);
    let bounds = match totals.penetrations {
        Some(e) => Bounds {
            min_x: mm(e.min_x),
            min_y: mm(-e.max_up),
            max_x: mm(e.max_x),
            max_y: mm(-e.min_up),
        },
        None => Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 0.0,
            max_y: 0.0,
        },
    };

    // 7. Consistency with the header.
    if present {
        check_header(&parsed, &totals, records.len(), &mut warnings);
    }

    // 8. Source, engine, configuration.
    let digest = Sha256::digest(bytes);
    let sha256 = digest.iter().map(|b| format!("{b:02x}")).collect();
    Ok(Stitches {
        format: STITCHES_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: Source {
            name: name.to_owned(),
            format: "dst".to_owned(),
            sha256,
            bytes: bytes.len() as u64,
            extra: Map::new(),
        },
        engine: Engine {
            name: ENGINE_NAME.to_owned(),
            version: ENGINE_VERSION.to_owned(),
            extra: Map::new(),
        },
        config: Some(serde_json::to_value(cfg).expect("ReadConfig is JSON")),
        warnings,
        unit: UNIT_MM.to_owned(),
        frame: FRAME_START_Y_DOWN.to_owned(),
        header: parsed.header,
        records,
        blocks,
        trims,
        bounds,
        extra: Map::new(),
    })
}

/// 0.1 mm units -> mm. Called once per stored value.
fn mm(units: i64) -> f64 {
    units as f64 / 10.0
}

/// Absolute positions, y flipped once.
fn positions(raw: &[RawRecord]) -> Vec<Record> {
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
fn blocks(records: &[Record], warnings: &mut Vec<Warning>) -> Vec<Range> {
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

/// Runs of at least `min` consecutive `jump` records.
fn trims(records: &[Record], min: usize) -> Vec<Range> {
    let mut out = Vec::new();
    let mut run_start: Option<usize> = None;
    for (i, r) in records.iter().enumerate() {
        match (r.command == Command::Jump, run_start) {
            (true, None) => run_start = Some(i),
            (false, Some(s)) => {
                if i - s >= min {
                    out.push(Range(s, i - 1));
                }
                run_start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = run_start {
        if records.len() - s >= min {
            out.push(Range(s, records.len() - 1));
        }
    }
    out
}

/// Extents in DST units, y up.
#[derive(Clone, Copy)]
struct Extent {
    min_x: i64,
    max_x: i64,
    min_up: i64,
    max_up: i64,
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

/// What the records say, in DST units, for the header checks.
struct Totals {
    colors: u64,
    last_x: i64,
    last_up: i64,
    penetrations: Option<Extent>,
    all: Option<Extent>,
}

impl Totals {
    fn of(raw: &[RawRecord]) -> Totals {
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

fn check_header(
    parsed: &ParsedHeader,
    totals: &Totals,
    record_count: usize,
    warnings: &mut Vec<Warning>,
) {
    let h = &parsed.header;
    for (key, text) in &parsed.unreadable {
        warnings.push(Warning::new(
            "header.unreadable",
            format!("{key} non si legge come numero: «{text}»; controllo saltato"),
        ));
    }
    // ST: every record, or every record but the end, are both normal.
    if let Some(st) = h.stitch_count {
        let n = record_count as u64;
        if st != n && st + 1 != n {
            warnings.push(Warning::new(
                "header.stCount",
                format!("ST dice {st}, i record sono {record_count}"),
            ));
        }
    }
    // CO: anything up to colour changes + 1 is normal; less happens when a
    // program does not count stops, which are the same C3 (§1.5, draft 6).
    if let Some(co) = h.color_changes {
        if co > totals.colors + 1 {
            warnings.push(Warning::new(
                "header.coCount",
                format!("CO dice {co}, i cambi colore sono {}", totals.colors),
            ));
        }
    }
    let ext = parsed.extents_units;
    if ext.iter().any(Option::is_some) {
        // The header stores absolute values. Programs compute them over the
        // penetrations or over every record: either is accepted.
        let matches = |e: Option<Extent>, swapped: bool| {
            let e = e.unwrap_or(Extent {
                min_x: 0,
                max_x: 0,
                min_up: 0,
                max_up: 0,
            });
            let actual = if swapped {
                [e.max_x, e.min_x, e.min_up, e.max_up]
            } else {
                [e.max_x, e.min_x, e.max_up, e.min_up]
            }
            .map(i64::unsigned_abs);
            ext.iter()
                .zip(actual)
                .all(|(given, a)| given.is_none_or(|g| g == a))
        };
        let straight = matches(totals.penetrations, false) || matches(totals.all, false);
        let swapped = matches(totals.penetrations, true) || matches(totals.all, true);
        if !straight && swapped {
            warnings.push(Warning::new(
                "header.extentsSwapped",
                "+Y e −Y dell'intestazione corrispondono ai record solo scambiati",
            ));
        } else if !straight {
            let e = totals.penetrations.unwrap_or(Extent {
                min_x: 0,
                max_x: 0,
                min_up: 0,
                max_up: 0,
            });
            let show = |v: Option<u64>| v.map_or("—".to_owned(), |v| v.to_string());
            warnings.push(Warning::new(
                "header.extents",
                format!(
                    "ingombro dell'intestazione +X {} −X {} +Y {} −Y {}, dei punti +X {} −X {} +Y {} −Y {} (0,1 mm)",
                    show(ext[0]),
                    show(ext[1]),
                    show(ext[2]),
                    show(ext[3]),
                    e.max_x.unsigned_abs(),
                    e.min_x.unsigned_abs(),
                    e.max_up.unsigned_abs(),
                    e.min_up.unsigned_abs()
                ),
            ));
        }
    }
    // AX = AY = 0 is what many writers leave: not a warning (draft 6).
    if let Some((ax, ay)) = parsed.last_units {
        if (ax, ay) != (0, 0) && (ax, ay) != (totals.last_x, totals.last_up) {
            warnings.push(Warning::new(
                "header.last",
                format!(
                    "AX/AY dicono ({ax}, {ay}), l'ultima posizione è ({}, {}) (0,1 mm, y in alto)",
                    totals.last_x, totals.last_up
                ),
            ));
        }
    }
}
