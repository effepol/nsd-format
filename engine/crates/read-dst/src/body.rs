//! Body of the DST file: 3-byte records in balanced ternary (CONTRATTO.md §1.1).

use nsd_rec_model::Command;

/// One record as read: displacement in 0.1 mm, DST axes (y up).
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawRecord {
    pub dx: i32,
    pub dy: i32,
    pub command: Command,
}

/// The decoded body.
pub(crate) struct Body {
    pub records: Vec<RawRecord>,
    /// Records whose b2 lacks bits 0 and 1.
    pub invalid: usize,
    pub first_invalid: Option<usize>,
    /// Index of the `end` record.
    pub end: Option<usize>,
    /// Bytes after the `end` record.
    pub trailing: usize,
    /// The bytes after the `end` record are a known trailer: `1A` (DOS
    /// end-of-file mark) or `1A 00 00` (Wings My Editor).
    pub eof_mark: bool,
    /// Bytes of an incomplete last record (only without `end`).
    pub truncated: usize,
}

/// (byte, bit for +, bit for −) for the weights 1, 3, 9, 27, 81.
const X_BITS: [(usize, u8, u8); 5] = [(0, 0, 1), (1, 0, 1), (0, 2, 3), (1, 2, 3), (2, 2, 3)];
const Y_BITS: [(usize, u8, u8); 5] = [(0, 7, 6), (1, 7, 6), (0, 5, 4), (1, 5, 4), (2, 5, 4)];
const WEIGHTS: [i32; 5] = [1, 3, 9, 27, 81];

fn axis(b: &[u8; 3], bits: &[(usize, u8, u8); 5]) -> i32 {
    bits.iter()
        .zip(WEIGHTS)
        .map(|(&(byte, plus, minus), w)| {
            let mut v = 0;
            if b[byte] & (1 << plus) != 0 {
                v += w;
            }
            if b[byte] & (1 << minus) != 0 {
                v -= w;
            }
            v
        })
        .sum()
}

impl Body {
    /// Decodes records from the start of `body` up to the `end` record or
    /// the last complete record.
    pub fn decode(body: &[u8]) -> Body {
        let mut out = Body {
            records: Vec::with_capacity(body.len() / 3),
            invalid: 0,
            first_invalid: None,
            end: None,
            trailing: 0,
            eof_mark: false,
            truncated: body.len() % 3,
        };
        let mut sequin_mode = false;
        let (chunks, _) = body.as_chunks::<3>();
        for (i, &b) in chunks.iter().enumerate() {
            let b2 = b[2];
            if b2 & 0x03 != 0x03 {
                out.invalid += 1;
                out.first_invalid.get_or_insert(i);
            }
            // Order of the checks: F3, C3, 43, 83, stitch.
            let command = if b2 & 0xF3 == 0xF3 {
                Command::End
            } else if b2 & 0xC3 == 0xC3 {
                Command::Color
            } else if b2 & 0x43 == 0x43 {
                sequin_mode = !sequin_mode;
                Command::SequinMode
            } else if b2 & 0x83 == 0x83 {
                if sequin_mode {
                    Command::SequinEject
                } else {
                    Command::Jump
                }
            } else {
                Command::Stitch
            };
            out.records.push(RawRecord {
                dx: axis(&b, &X_BITS),
                dy: axis(&b, &Y_BITS),
                command,
            });
            if command == Command::End {
                out.end = Some(i);
                out.trailing = body.len() - 3 * (i + 1);
                let rest = &body[3 * (i + 1)..];
                out.eof_mark = rest == [0x1A] || rest == [0x1A, 0x00, 0x00];
                out.truncated = 0;
                break;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Body;
    use nsd_rec_model::Command;

    #[test]
    fn every_bit_has_its_weight() {
        let b = Body::decode(&[0xFF, 0xFF, 0x3F]);
        // Every + and every − bit set: they cancel.
        assert_eq!((b.records[0].dx, b.records[0].dy), (0, 0));
        let b = Body::decode(&[0b1010_0101, 0b1010_0101, 0b0010_0111]);
        assert_eq!((b.records[0].dx, b.records[0].dy), (121, 121));
        assert_eq!(b.records[0].command, Command::Stitch);
        let b = Body::decode(&[0b0101_1010, 0b0101_1010, 0b0001_1011]);
        assert_eq!((b.records[0].dx, b.records[0].dy), (-121, -121));
    }
}
