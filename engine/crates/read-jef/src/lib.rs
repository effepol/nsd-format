//! JEF reader of the recognition engine: step 1 of the chain
//! (spec/recognition/CONTRATTO.md §1.7 and §3.2).
//!
//! No record is dropped: everything that is not as expected becomes a warning
//! (§1.5). Written from scratch from the public descriptions of the format
//! cited in §0.2.

mod body;
mod palette;

use nsd_rec_model::{Extents, Header, HeaderFields, HeaderThread, ReadConfig, Stitches, Warning};
use nsd_rec_read_common::{mm, stitches, Extent, Totals};
use serde_json::Map;

pub use nsd_rec_read_common::ReadError;

use body::Body;
use palette::PALETTE;

/// The fixed part of the header, before the colours.
const HEADER_LEN: usize = 0x74;
/// What JEF+ adds between the colours and the stitches.
const PLUS_LEN: usize = 22;

/// Hoop codes and sizes in mm (pyembroidery; not checked on a machine).
const HOOPS: [&str; 5] = [
    "110 × 110",
    "50 × 50",
    "140 × 200",
    "126 × 110",
    "200 × 200",
];

/// The header holds together: a JEF has no signature, but its stitches begin
/// right after the two tables of the colours (22 bytes later in a JEF+).
pub fn is_jef(bytes: &[u8]) -> bool {
    let (Some(offset), Some(tables)) = (u32_at(bytes, 0), tables_end(bytes)) else {
        return false;
    };
    let offset = offset as usize;
    tables > HEADER_LEN && offset < bytes.len() && (offset == tables || offset == tables + PLUS_LEN)
}

/// End of the two tables of the colours, if inside the file.
fn tables_end(bytes: &[u8]) -> Option<usize> {
    let colors = u32_at(bytes, 0x18)? as usize;
    let end = colors.checked_mul(8)?.checked_add(HEADER_LEN)?;
    (end <= bytes.len()).then_some(end)
}

/// Reads a JEF file.
///
/// `name` goes into `source.name`; `cfg` is the `read` section of the
/// configuration. Returns [`ReadError`] only for an empty file or one without
/// a complete record; every other problem is a warning.
pub fn read_jef(bytes: &[u8], name: &str, cfg: &ReadConfig) -> Result<Stitches, ReadError> {
    if bytes.is_empty() {
        return Err(ReadError::Empty);
    }
    let mut warnings = Vec::new();
    let present = is_jef(bytes);
    let start = if present {
        u32_at(bytes, 0).ok_or(ReadError::NoRecords)? as usize
    } else {
        let start = tables_end(bytes).ok_or(ReadError::NoRecords)?;
        warnings.push(Warning::new(
            "header.missing",
            format!(
                "l'inizio dei punti dichiarato non torna con il numero dei colori: \
                 letti dal byte {start}"
            ),
        ));
        start
    };
    let body = Body::decode(&bytes[start..], cfg.trim_jumps as usize);
    if body.records.is_empty() {
        return Err(ReadError::NoRecords);
    }

    let field = |at: usize| u32_at(bytes, at).unwrap_or(0);
    let edges = [0x24, 0x28, 0x2C, 0x30].map(|at| field(at) as i32);
    let hoop = field(0x20);
    let mut fields = HeaderFields::new();
    let date: String = (bytes[8..22].iter())
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .collect();
    let mut add = |key: &str, value: String| fields.insert_first(key.to_owned(), value);
    add("flags", field(4).to_string());
    add("date", date);
    add("colors", field(0x18).to_string());
    add("points", field(0x1C).to_string());
    add("hoop", hoop.to_string());
    for (key, v) in ["left", "top", "right", "bottom"].iter().zip(edges) {
        add(key, v.to_string());
    }
    let size = HOOPS
        .get(hoop as usize)
        .map_or("misura sconosciuta".to_owned(), |s| format!("{s} mm"));
    warnings.push(Warning::new(
        "header.hoop",
        format!("telaio {hoop} nell'intestazione ({size}): non si usa"),
    ));

    if let Some(record) = body.first_invalid {
        warnings.push(
            Warning::new(
                "record.invalid",
                format!(
                    "{} record con un comando sconosciuto: letti come salti",
                    body.invalid
                ),
            )
            .at(record),
        );
    }
    if body.truncated > 0 {
        warnings.push(Warning::new(
            "record.truncated",
            format!(
                "ultimo record incompleto ({} byte), scartato",
                body.truncated
            ),
        ));
    }
    match body.trailing {
        None => warnings.push(Warning::new(
            "end.missing",
            "nessun codice di fine: il file finisce all'ultimo record",
        )),
        Some(0) => {}
        Some(n) => warnings.push(
            Warning::new(
                "end.trailing",
                format!("{n} byte dopo il codice di fine, ignorati"),
            )
            .at(body.records.len() - 1),
        ),
    }
    let totals = Totals::of(&body.records);
    let threads = threads(&bytes[HEADER_LEN..tables_end(bytes).unwrap_or(HEADER_LEN)]);
    if present {
        let points = u64::from(field(0x1C));
        if points != body.words {
            warnings.push(Warning::new(
                "header.stCount",
                format!(
                    "l'intestazione dice {points} parole di punti, i record ne occupano {}",
                    body.words
                ),
            ));
        }
        check_header(edges, threads.len(), &totals, &mut warnings);
    }

    let positive = |v: i32| Some(mm(i64::from(v).max(0)));
    let header = Header {
        present,
        body_start: Some(start as u64),
        fields,
        extents: present.then(|| Extents {
            minus_x: positive(edges[0]),
            plus_y: positive(edges[1]),
            plus_x: positive(edges[2]),
            minus_y: positive(edges[3]),
        }),
        threads: Some(threads),
        ..Header::default()
    };
    Ok(stitches(
        bytes,
        name,
        "jef",
        cfg,
        header,
        &body.records,
        body.trims,
        warnings,
    ))
}

/// The colours: the first of the two tables, half of `tables`.
fn threads(tables: &[u8]) -> Vec<HeaderThread> {
    let mut last = 0;
    let (indices, _) = tables[..tables.len() / 2].as_chunks::<4>();
    indices
        .iter()
        .map(|b| {
            // 0 is a stop without a thread: the colour before it goes on.
            let index = i32::from_le_bytes(*b).unsigned_abs() as usize % PALETTE.len();
            if index != 0 {
                last = index;
            }
            let (color, name, code) = PALETTE[last];
            let text = |t: &str| (!t.is_empty()).then(|| t.to_owned());
            HeaderThread {
                color: format!("#{color:06x}"),
                description: text(name),
                catalog: text(code),
                extra: Map::new(),
            }
        })
        .collect()
}

fn check_header(edges: [i32; 4], colors: usize, totals: &Totals, warnings: &mut Vec<Warning>) {
    if colors as u64 > totals.colors + 1 {
        warnings.push(Warning::new(
            "header.coCount",
            format!(
                "l'intestazione ha {colors} colori, i cambi colore sono {}",
                totals.colors
            ),
        ));
    }
    let [left, top, right, bottom] = edges.map(i64::from);
    let sides = |e: Option<Extent>| {
        let e = e.unwrap_or_default();
        [-e.min_x, e.max_up, e.max_x, -e.min_up]
    };
    let near = |given: [i64; 4]| {
        [totals.penetrations, totals.all]
            .into_iter()
            .any(|e| given.iter().zip(sides(e)).all(|(g, s)| (g - s).abs() <= 1))
    };
    // JEF+ writes top, left, bottom, right.
    if !near([left, top, right, bottom]) && !near([top, left, bottom, right]) {
        let s = sides(totals.penetrations);
        warnings.push(Warning::new(
            "header.extents",
            format!(
                "ingombro dell'intestazione: sinistra {left}, alto {top}, destra {right}, \
                 basso {bottom}; dei punti {}, {}, {}, {} (0,1 mm)",
                s[0], s[1], s[2], s[3]
            ),
        ));
    }
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk::<4>()?))
}
