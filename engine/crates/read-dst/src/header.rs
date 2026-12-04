//! Header of the DST file: `XX:value` lines in the first 512 bytes
//! (CONTRATTO.md §1.1).

use nsd_rec_model::{Extents, Header, HeaderFields, HeaderThread};
use serde_json::Map;

/// The header as read, with the numbers in DST units for the checks.
pub(crate) struct ParsedHeader {
    pub header: Header,
    /// `+X -X +Y -Y` in 0.1 mm.
    pub extents_units: [Option<u64>; 4],
    /// `AX`, `AY` in 0.1 mm, y up.
    pub last_units: Option<(i64, i64)>,
    /// Lines that were not UTF-8 and were read as Latin-1.
    pub latin1_lines: usize,
    /// Numeric fields that do not read as numbers: (prefix, text).
    pub unreadable: Vec<(String, String)>,
}

impl ParsedHeader {
    pub fn absent() -> ParsedHeader {
        ParsedHeader {
            header: Header {
                present: false,
                fields: HeaderFields::new(),
                ..Header::default()
            },
            extents_units: [None; 4],
            last_units: None,
            latin1_lines: 0,
            unreadable: Vec::new(),
        }
    }
}

/// UTF-8 if it is, Latin-1 otherwise (every byte one character).
fn decode(bytes: &[u8], latin1: &mut bool) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => {
            *latin1 = true;
            bytes.iter().map(|&b| char::from(b)).collect()
        }
    }
}

/// Trims spaces and NUL padding at both ends.
fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c == ' ' || c == '\0' || c == '\t')
}

/// A count such as `ST:     53`.
fn count(text: &str) -> Option<u64> {
    let t: String = text.chars().filter(|c| *c != ' ').collect();
    t.strip_prefix('+').unwrap_or(&t).parse().ok()
}

/// A signed value such as `AX:+  300` or `AY:-   30`.
fn signed(text: &str) -> Option<i64> {
    let t: String = text.chars().filter(|c| *c != ' ').collect();
    t.strip_prefix('+').unwrap_or(&t).parse().ok()
}

/// `TC:#rrggbb,description,catalogue`.
fn thread(value: &str) -> Option<HeaderThread> {
    let mut parts = value.splitn(3, ',');
    let color = trim(parts.next()?);
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let text = |p: Option<&str>| p.map(trim).filter(|t| !t.is_empty()).map(str::to_owned);
    Some(HeaderThread {
        color: color.to_owned(),
        description: text(parts.next()),
        catalog: text(parts.next()),
        extra: Map::new(),
    })
}

/// Reads the header from its bytes (at most 512, starting with `LA:`).
pub(crate) fn parse(bytes: &[u8]) -> ParsedHeader {
    let text_end = bytes.iter().position(|&b| b == 0x1A).unwrap_or(bytes.len());
    let mut fields = HeaderFields::new();
    let mut threads = Vec::new();
    let mut latin1_lines = 0;
    for line in bytes[..text_end].split(|&b| b == b'\r' || b == b'\n') {
        if line.len() < 3 || line[2] != b':' {
            continue;
        }
        let mut latin1 = false;
        let key = decode(&line[..2], &mut latin1);
        let value = decode(&line[3..], &mut latin1);
        if latin1 {
            latin1_lines += 1;
        }
        let value = trim(&value).to_owned();
        if key == "TC" {
            if let Some(t) = thread(&value) {
                threads.push(t);
            }
        }
        // The first line of each prefix wins; TC lines are all in `threads`.
        fields.insert_first(key, value);
    }

    let get = |k: &str| fields.get(k);
    let mut unreadable = Vec::new();
    for key in ["ST", "CO"] {
        if let Some(text) = get(key) {
            if count(text).is_none() {
                unreadable.push((key.to_owned(), text.to_owned()));
            }
        }
    }
    for key in ["+X", "-X", "+Y", "-Y", "AX", "AY"] {
        if let Some(text) = get(key) {
            if signed(text).is_none() {
                unreadable.push((key.to_owned(), text.to_owned()));
            }
        }
    }
    let extents_units =
        ["+X", "-X", "+Y", "-Y"].map(|k| get(k).and_then(signed).map(i64::unsigned_abs));
    let last_units = match (get("AX").and_then(signed), get("AY").and_then(signed)) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    let mm = |u: u64| u as f64 / 10.0;
    let extents = extents_units.iter().any(Option::is_some).then(|| Extents {
        plus_x: extents_units[0].map(mm),
        minus_x: extents_units[1].map(mm),
        plus_y: extents_units[2].map(mm),
        minus_y: extents_units[3].map(mm),
    });
    let header = Header {
        present: true,
        body_start: None,
        label: get("LA").map(str::to_owned),
        stitch_count: get("ST").and_then(count),
        color_changes: get("CO").and_then(count),
        extents,
        last: last_units.map(|(x, y)| [x as f64 / 10.0, (-y) as f64 / 10.0]),
        threads: Some(threads),
        fields,
        extra: Map::new(),
    };
    ParsedHeader {
        header,
        extents_units,
        last_units,
        latin1_lines,
        unreadable,
    }
}
