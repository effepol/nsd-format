//! PES and PEC reader of the recognition engine: step 1 of the chain
//! (spec/recognition/CONTRATTO.md §1.6 and §3.2).
//!
//! A PES file holds the design as the program edits it, and a PEC block with
//! the stitches as the machine sews them. Only the PEC block is read. No
//! record is dropped: everything that is not as expected becomes a warning
//! (§1.5). Written from scratch from the public descriptions of the format
//! cited in §0.2.

mod body;
mod palette;

use nsd_rec_model::{Header, HeaderFields, HeaderThread, ReadConfig, Stitches, Warning};
use nsd_rec_read_common::{stitches, Extent, Totals};
use serde_json::Map;

pub use nsd_rec_read_common::ReadError;

use body::Body;
use palette::PALETTE;

/// The PEC block, from its start: header, stitch header, start point, records.
const HEADER_LEN: usize = 512;
const START: usize = HEADER_LEN + 16;
const RECORDS: usize = START + 4;

/// Versions seen in files or named by the sources of §1.6.
const VERSIONS: [&str; 13] = [
    "0001", "0020", "0022", "0030", "0040", "0050", "0055", "0056", "0060", "0070", "0080", "0090",
    "0100",
];

/// The file begins with `#PES` or `#PEC`.
pub fn is_pes(bytes: &[u8]) -> bool {
    bytes.starts_with(b"#PES") || bytes.starts_with(b"#PEC")
}

/// Reads a PES file, or a bare PEC file.
///
/// `name` goes into `source.name`; `cfg` is the `read` section of the
/// configuration. Returns [`ReadError`] only for an empty file or one without
/// a complete record; every other problem is a warning.
pub fn read_pes(bytes: &[u8], name: &str, cfg: &ReadConfig) -> Result<Stitches, ReadError> {
    if bytes.is_empty() {
        return Err(ReadError::Empty);
    }
    let mut warnings = Vec::new();
    let mut fields = HeaderFields::new();
    if is_pes(bytes) {
        let version = latin1(bytes.get(4..8).unwrap_or_default());
        if bytes.starts_with(b"#PES") && !VERSIONS.contains(&version.as_str()) {
            warnings.push(Warning::new(
                "header.version",
                format!("versione PES sconosciuta: «{version}»; il blocco PEC si legge lo stesso"),
            ));
        }
        fields.insert_first(latin1(&bytes[1..4]), version);
    } else {
        warnings.push(Warning::new(
            "header.missing",
            "il file non comincia con «#PES» né con «#PEC»",
        ));
    }
    let at = find_block(bytes, &mut warnings).ok_or(ReadError::NoRecords)?;
    let pec = &bytes[at..];
    let threads = read_header(pec, &mut fields, &mut warnings);

    let size = [u16_at(pec, HEADER_LEN + 8), u16_at(pec, HEADER_LEN + 10)];
    fields.insert_first("width".to_owned(), size[0].to_string());
    fields.insert_first("height".to_owned(), size[1].to_string());

    // The pictures come after the stitches: never read them as records.
    let graphics = pec[HEADER_LEN + 2..]
        .first_chunk::<3>()
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], 0]) as usize);
    let end = match HEADER_LEN + graphics {
        e if e > START && e <= pec.len() => e,
        _ => pec.len(),
    };
    let (body, first) = match start_point(pec, end, size) {
        Some((x, y, body)) => {
            fields.insert_first("start".to_owned(), format!("{x} {y}"));
            (body, RECORDS)
        }
        None => {
            warnings.push(Warning::new(
                "pec.startMissing",
                "manca il punto d'inizio prima dei record (lo tralascia pyembroidery): \
                 letti come record anche quei byte",
            ));
            (Body::decode(&pec[START..end]), START)
        }
    };
    if body.records.is_empty() {
        return Err(ReadError::NoRecords);
    }
    if let Some(record) = body.first_invalid {
        warnings.push(
            Warning::new(
                "record.invalid",
                format!(
                    "{} record con il bit 0x40, che nessuna fonte spiega: letti senza quel bit",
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
    if !body.end {
        warnings.push(Warning::new(
            "end.missing",
            "nessun codice di fine: il file finisce all'ultimo record",
        ));
    }
    check_header(
        size,
        threads.len(),
        &Totals::of(&body.records),
        &mut warnings,
    );

    let label = fields.get("LA").unwrap_or_default().to_owned();
    let header = Header {
        present: true,
        body_start: Some((at + first) as u64),
        label: Some(label),
        fields,
        threads: Some(threads),
        ..Header::default()
    };
    Ok(stitches(
        bytes,
        name,
        "pes",
        cfg,
        header,
        &body.records,
        body.trims,
        warnings,
    ))
}

/// Where the PEC block begins: after the signature of a bare PEC, where the
/// PES points to, or else where its fixed bytes are (`pec.offset`).
fn find_block(bytes: &[u8], warnings: &mut Vec<Warning>) -> Option<usize> {
    let fits = |at: usize| bytes.len() > START && at < bytes.len() - START;
    let label = |at: usize| fits(at) && bytes[at..].starts_with(b"LA:");
    let marked = |at: usize| fits(at) && bytes[at + HEADER_LEN + 5..].starts_with(b"\x31\xFF\xF0");
    let declared = if bytes.starts_with(b"#PEC") {
        Some(8)
    } else if bytes.starts_with(b"#PES") {
        let pointer = bytes.get(8..)?.first_chunk::<4>()?;
        usize::try_from(u32::from_le_bytes(*pointer)).ok()
    } else {
        None
    };
    if let Some(at) = declared.filter(|&at| label(at) || marked(at)) {
        return Some(at);
    }
    let found = (0..bytes.len()).find(|&at| label(at) && marked(at))?;
    if declared.is_some() {
        warnings.push(Warning::new(
            "pec.offset",
            format!("il blocco PEC non è dove dice il file: trovato al byte {found}"),
        ));
    }
    Some(found)
}

/// Label and colours: the first 512 bytes of the block.
fn read_header(
    pec: &[u8],
    fields: &mut HeaderFields,
    warnings: &mut Vec<Warning>,
) -> Vec<HeaderThread> {
    let label = &pec[3..19];
    if !label.is_ascii() {
        warnings.push(Warning::new(
            "header.encoding",
            "il nome del disegno non è ASCII: letto in Latin-1",
        ));
    }
    let blank = |c: char| c.is_whitespace() || c == '\0';
    fields.insert_first(
        "LA".to_owned(),
        latin1(label).trim_matches(blank).to_owned(),
    );
    // Colours − 1; 0xFF is none.
    let count = usize::from(pec[48].wrapping_add(1));
    pec[49..49 + count]
        .iter()
        .map(|&index| {
            let (color, name, code) = PALETTE[usize::from(index) % PALETTE.len()];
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

/// The start point and the records after it, or `None` when the file leaves
/// the start point out.
///
/// It is two long values with the jump flag, exactly like a jump: what tells
/// them apart is the value. The start point is the distance from the left and
/// top edges of the design, so it is minus the smallest x and y of the
/// records; or it is the centre of the declared size, in the programs that
/// declare the hoop. One unit is left for rounding.
fn start_point(pec: &[u8], end: usize, size: [u16; 2]) -> Option<(i32, i32, Body)> {
    let [a, b, c, d] = *pec.get(START..end)?.first_chunk::<4>()?;
    if a & 0xF0 != 0x90 || c & 0xF0 != 0x90 {
        return None;
    }
    let (x, y) = (body::signed12(a, b), body::signed12(c, d));
    let body = Body::decode(&pec[RECORDS..end]);
    let totals = Totals::of(&body.records);
    let near = |a: i64, b: i64| (a - b).abs() <= 1;
    let at = |px: i64, py: i64| near(i64::from(x), px) && near(i64::from(y), py);
    let corner = |e: Extent| at(-e.min_x, e.max_up);
    let centre = at(i64::from(size[0]) / 2, i64::from(size[1]) / 2);
    let known = centre || totals.penetrations.is_some_and(corner) || totals.all.is_some_and(corner);
    known.then_some((x, y, body))
}

fn check_header(size: [u16; 2], colors: usize, totals: &Totals, warnings: &mut Vec<Warning>) {
    if colors as u64 > totals.colors + 1 {
        warnings.push(Warning::new(
            "header.coCount",
            format!(
                "l'intestazione ha {colors} colori, i cambi colore sono {}",
                totals.colors
            ),
        ));
    }
    let measure = |e: Option<Extent>| {
        let e = e.unwrap_or_default();
        [e.max_x - e.min_x, e.max_up - e.min_up]
    };
    let declared = size.map(i64::from);
    let sewn = measure(totals.penetrations);
    let near = |m: [i64; 2]| (0..2).all(|i| (m[i] - declared[i]).abs() <= 1);
    if !near(sewn) && !near(measure(totals.all)) {
        warnings.push(Warning::new(
            "header.extents",
            format!(
                "misura dell'intestazione {} × {}, dei punti {} × {} (0,1 mm)",
                size[0], size[1], sewn[0], sewn[1]
            ),
        ));
    }
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}
