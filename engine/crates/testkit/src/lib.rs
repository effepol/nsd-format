//! DST generator for the tests of the recognition engine, and the checks
//! shared by the tests of steps 2–6 ([`check`]: the test files, schema
//! validation, JSON layout).
//!
//! [`build`] turns a description, one record per line, into the bytes of a
//! DST file, with or without header. It can also write files that are broken
//! on purpose: a truncated record, bytes after the end, a missing or foreign
//! header, wrong control bits.
//!
//! Displacements are in DST units (0.1 mm) and DST axes (**y up**), exactly as
//! they go into the file.
//!
//! ```text
//! # comment
//! header                     write a 512-byte header computed from the records
//! label Logo prova           LA (implies `header`)
//! field ST 999               raw value of a header field (implies `header`);
//!                            `\xNN` writes the byte NN
//! tc #ff0000,Rosso,1747      a TC line (implies `header`)
//! junkheader                 512 bytes of spaces in place of a header
//! st 13 0                    stitch
//! jump 0 0                   jump
//! color [dx dy]              colour change or stop
//! seqmode                    sequin mode on/off
//! eject dx dy                sequin eject (a jump in sequin mode)
//! end                        end
//! badbits dx dy              stitch with bits 0 and 1 of b2 cleared
//! raw 05 01                  these bytes as they are (truncated records,
//!                            bytes after the end…)
//! ```
//!
//! Every displacement must be within ±121 per axis. The header lists LA, ST,
//! CO, +X, -X, +Y, -Y, AX, AY, MX, MY, PD (Tajima widths), then the other
//! fields and the TC lines, each ended by CR; then 0x1A and spaces up to 512
//! bytes. The values are computed from the records (ST counts every record,
//! `end` included; extents over the penetrations) unless `field` replaces
//! them.

use std::fmt;

pub mod check;
pub mod jef;
pub mod pes;
pub mod synth;

/// b2 of a stitch (bits 0 and 1 set, no command bits).
pub const B2_STITCH: u8 = 0x03;
/// b2 of a jump.
pub const B2_JUMP: u8 = 0x83;
/// b2 of a colour change or stop.
pub const B2_COLOR: u8 = 0xC3;
/// b2 of the sequin mode switch.
pub const B2_SEQUIN_MODE: u8 = 0x43;
/// b2 of the end.
pub const B2_END: u8 = 0xF3;

/// Largest displacement of one record, per axis.
pub const MAX_STEP: i32 = 121;

/// Size of the header.
pub const HEADER_LEN: usize = 512;

/// A description that cannot be turned into a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for DescError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "riga {}: {}", self.line, self.message)
    }
}

impl std::error::Error for DescError {}

/// Encodes a displacement (DST units, y up) and a b2 command into a record.
pub fn encode(dx: i32, dy: i32, b2_command: u8) -> Result<[u8; 3], String> {
    if dx.abs() > MAX_STEP || dy.abs() > MAX_STEP {
        return Err(format!("spostamento ({dx}, {dy}) oltre ±{MAX_STEP}"));
    }
    // (byte, bit for +, bit for -) for the weights 1, 3, 9, 27, 81.
    const X_BITS: [(usize, u8, u8); 5] = [(0, 0, 1), (1, 0, 1), (0, 2, 3), (1, 2, 3), (2, 2, 3)];
    const Y_BITS: [(usize, u8, u8); 5] = [(0, 7, 6), (1, 7, 6), (0, 5, 4), (1, 5, 4), (2, 5, 4)];
    let mut b = [0u8, 0u8, b2_command];
    for (value, table) in [(dx, &X_BITS), (dy, &Y_BITS)] {
        let mut v = value;
        for &(byte, plus, minus) in table.iter() {
            let digit = v.rem_euclid(3);
            match digit {
                1 => {
                    b[byte] |= 1 << plus;
                    v -= 1;
                }
                2 => {
                    b[byte] |= 1 << minus;
                    v += 1;
                }
                _ => {}
            }
            v /= 3;
        }
        debug_assert_eq!(v, 0);
    }
    Ok(b)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Stitch,
    Jump,
    Color,
    SequinMode,
    Eject,
    End,
    BadBits,
}

enum Item {
    Record(Kind, i32, i32),
    Raw(Vec<u8>),
}

/// Builds the bytes of a DST file from a description (see the crate docs).
pub fn build(desc: &str) -> Result<Vec<u8>, DescError> {
    let mut items = Vec::new();
    let mut header = false;
    let mut junk_header = false;
    let mut label = String::new();
    let mut fields: Vec<(String, Vec<u8>)> = Vec::new();
    let mut threads: Vec<String> = Vec::new();

    for (n, raw_line) in desc.lines().enumerate() {
        let line_no = n + 1;
        let err = |message: String| DescError {
            line: line_no,
            message,
        };
        let line = raw_line.split('#').next().unwrap_or("");
        // `tc` values start with `#`: read them from the raw line.
        let trimmed_raw = raw_line.trim();
        if let Some(rest) = trimmed_raw.strip_prefix("tc ") {
            header = true;
            threads.push(rest.trim().to_owned());
            continue;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (word, rest) = match line.split_once(char::is_whitespace) {
            Some((w, r)) => (w, r.trim()),
            None => (line, ""),
        };
        let numbers = |rest: &str| -> Result<Vec<i32>, DescError> {
            rest.split_whitespace()
                .map(|t| {
                    t.parse::<i32>()
                        .map_err(|_| err(format!("numero non valido: {t}")))
                })
                .collect()
        };
        let pair = |rest: &str, optional: bool| -> Result<(i32, i32), DescError> {
            let v = numbers(rest)?;
            match v.as_slice() {
                [] if optional => Ok((0, 0)),
                [dx, dy] => Ok((*dx, *dy)),
                _ => Err(err(format!("servono dx e dy: «{rest}»"))),
            }
        };
        let item = match word {
            "header" => {
                header = true;
                continue;
            }
            "junkheader" => {
                junk_header = true;
                continue;
            }
            "label" => {
                header = true;
                label = rest.to_owned();
                continue;
            }
            "field" => {
                header = true;
                let (key, value) = rest.split_once(' ').unwrap_or((rest, ""));
                if key.len() != 2 {
                    return Err(err(format!("il prefisso deve avere 2 caratteri: «{key}»")));
                }
                fields.push((key.to_owned(), unescape(value).map_err(err)?));
                continue;
            }
            "st" => {
                let (x, y) = pair(rest, false)?;
                Item::Record(Kind::Stitch, x, y)
            }
            "jump" => {
                let (x, y) = pair(rest, false)?;
                Item::Record(Kind::Jump, x, y)
            }
            "color" => {
                let (x, y) = pair(rest, true)?;
                Item::Record(Kind::Color, x, y)
            }
            "seqmode" => Item::Record(Kind::SequinMode, 0, 0),
            "eject" => {
                let (x, y) = pair(rest, false)?;
                Item::Record(Kind::Eject, x, y)
            }
            "end" => Item::Record(Kind::End, 0, 0),
            "badbits" => {
                let (x, y) = pair(rest, false)?;
                Item::Record(Kind::BadBits, x, y)
            }
            "raw" => {
                let bytes = rest
                    .split_whitespace()
                    .map(|t| {
                        u8::from_str_radix(t, 16).map_err(|_| err(format!("byte non valido: {t}")))
                    })
                    .collect::<Result<Vec<u8>, DescError>>()?;
                Item::Raw(bytes)
            }
            other => return Err(err(format!("comando sconosciuto: «{other}»"))),
        };
        if let Item::Record(_, dx, dy) = item {
            if dx.abs() > MAX_STEP || dy.abs() > MAX_STEP {
                return Err(err(format!("spostamento ({dx}, {dy}) oltre ±{MAX_STEP}")));
            }
        }
        items.push(item);
    }

    let mut body = Vec::new();
    let (mut x, mut y) = (0i64, 0i64);
    let mut records = 0u64;
    let mut colors = 0u64;
    let mut ext: Option<(i64, i64, i64, i64)> = None;
    for item in &items {
        match item {
            Item::Raw(bytes) => body.extend_from_slice(bytes),
            Item::Record(kind, dx, dy) => {
                let b2 = match kind {
                    Kind::Stitch => B2_STITCH,
                    Kind::Jump | Kind::Eject => B2_JUMP,
                    Kind::Color => B2_COLOR,
                    Kind::SequinMode => B2_SEQUIN_MODE,
                    Kind::End => B2_END,
                    Kind::BadBits => 0x00,
                };
                let rec = encode(*dx, *dy, b2).expect("checked above");
                body.extend_from_slice(&rec);
                records += 1;
                x += i64::from(*dx);
                y += i64::from(*dy);
                if *kind == Kind::Color {
                    colors += 1;
                }
                if matches!(kind, Kind::Stitch | Kind::Eject | Kind::BadBits) {
                    ext = Some(match ext {
                        None => (x, x, y, y),
                        Some((a, b, c, d)) => (a.min(x), b.max(x), c.min(y), d.max(y)),
                    });
                }
            }
        }
    }

    let mut out = Vec::new();
    if junk_header {
        out.resize(HEADER_LEN, b' ');
    } else if header {
        let (min_x, max_x, min_y, max_y) = ext.unwrap_or((0, 0, 0, 0));
        let signed = |v: i64| format!("{}{:5}", if v < 0 { '-' } else { '+' }, v.abs());
        let mut standard: Vec<(String, Vec<u8>)> = vec![
            ("LA".into(), format!("{label:<16}").into_bytes()),
            ("ST".into(), format!("{records:7}").into_bytes()),
            ("CO".into(), format!("{colors:3}").into_bytes()),
            ("+X".into(), format!("{:5}", max_x.abs()).into_bytes()),
            ("-X".into(), format!("{:5}", min_x.abs()).into_bytes()),
            ("+Y".into(), format!("{:5}", max_y.abs()).into_bytes()),
            ("-Y".into(), format!("{:5}", min_y.abs()).into_bytes()),
            ("AX".into(), signed(x).into_bytes()),
            ("AY".into(), signed(y).into_bytes()),
            ("MX".into(), signed(0).into_bytes()),
            ("MY".into(), signed(0).into_bytes()),
            ("PD".into(), b"******".to_vec()),
        ];
        for (key, value) in fields {
            match standard.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => standard.push((key, value)),
            }
        }
        for tc in threads {
            standard.push(("TC".into(), tc.into_bytes()));
        }
        for (key, value) in standard {
            out.extend_from_slice(key.as_bytes());
            out.push(b':');
            out.extend_from_slice(&value);
            out.push(b'\r');
        }
        out.push(0x1A);
        if out.len() > HEADER_LEN {
            return Err(DescError {
                line: 0,
                message: format!("intestazione di {} byte, oltre {HEADER_LEN}", out.len()),
            });
        }
        out.resize(HEADER_LEN, b' ');
    }
    out.extend_from_slice(&body);
    Ok(out)
}

/// `\xNN` -> byte NN; everything else as UTF-8.
fn unescape(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find("\\x") {
        out.extend_from_slice(&rest.as_bytes()[..pos]);
        let hex = rest
            .get(pos + 2..pos + 4)
            .ok_or_else(|| format!("\\x senza due cifre in «{text}»"))?;
        out.push(u8::from_str_radix(hex, 16).map_err(|_| format!("\\x{hex} non valido"))?);
        rest = &rest[pos + 4..];
    }
    out.extend_from_slice(rest.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{build, encode, B2_COLOR, B2_END, B2_JUMP, B2_STITCH, HEADER_LEN};

    /// The bytes of contract test L.1.
    #[test]
    fn encodes_the_l1_records() {
        assert_eq!(encode(13, 0, B2_STITCH).unwrap(), [0x05, 0x01, 0x03]);
        assert_eq!(encode(0, -1, B2_STITCH).unwrap(), [0x40, 0x00, 0x03]);
        assert_eq!(encode(-121, 0, B2_STITCH).unwrap(), [0x0A, 0x0A, 0x0B]);
        assert_eq!(encode(0, 0, B2_JUMP).unwrap(), [0x00, 0x00, 0x83]);
        assert_eq!(encode(0, 0, B2_COLOR).unwrap(), [0x00, 0x00, 0xC3]);
        assert_eq!(encode(0, 0, B2_END).unwrap(), [0x00, 0x00, 0xF3]);
        assert!(encode(122, 0, B2_STITCH).is_err());
    }

    #[test]
    fn every_step_is_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for dx in -121..=121 {
            for dy in -121..=121 {
                let b = encode(dx, dy, B2_STITCH).unwrap();
                assert!(seen.insert(b), "({dx}, {dy}) duplicato");
            }
        }
    }

    #[test]
    fn body_without_header() {
        let bytes = build("st 13 0\njump 0 0\ncolor\nend\n").unwrap();
        assert_eq!(
            bytes,
            [0x05, 0x01, 0x03, 0, 0, 0x83, 0, 0, 0xC3, 0, 0, 0xF3]
        );
    }

    #[test]
    fn header_layout() {
        let bytes = build("label Prova\nst 10 -20\nst -5 0\ncolor\nend\n").unwrap();
        assert_eq!(bytes.len(), HEADER_LEN + 12);
        let text = String::from_utf8_lossy(&bytes[..HEADER_LEN]);
        assert!(text.starts_with(
            "LA:Prova           \rST:      4\rCO:  1\r+X:   10\r-X:    5\r+Y:   20\r-Y:   20\rAX:+    5\rAY:-   20\rMX:+    0\rMY:+    0\rPD:******\r\x1a"
        ));
        assert!(bytes[..HEADER_LEN].ends_with(b"   "));
    }

    #[test]
    fn broken_files() {
        let b = build(
            "header\nfield ST 999\ntc #ff0000,Rosso,1747\nfield LA Caf\\xe8\nst 1 0\nraw 05 01",
        )
        .unwrap();
        let head = &b[..HEADER_LEN];
        assert!(head.windows(7).any(|w| w == b"ST:999\r"));
        assert!(head.windows(8).any(|w| w == b"LA:Caf\xe8\r"));
        assert!(head
            .windows(24)
            .any(|w| w == b"TC:#ff0000,Rosso,1747\r\x1a "));
        assert_eq!(&b[HEADER_LEN..], [0x01, 0x00, 0x03, 0x05, 0x01]);
        assert_eq!(build("badbits 1 0").unwrap(), [0x01, 0x00, 0x00]);
        assert_eq!(build("junkheader\nend").unwrap().len(), HEADER_LEN + 3);
        assert!(build("st 200 0").is_err());
        assert!(build("salta 1 1").is_err());
    }
}
