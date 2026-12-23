//! Records of the JEF: two bytes per stitch, `80` and a command for the rest
//! (CONTRATTO.md §1.7).

use nsd_rec_model::{Command, Range};
use nsd_rec_read_common::{jump_runs, RawRecord};

const ESCAPE: u8 = 0x80;

/// The decoded records.
pub(crate) struct Body {
    pub records: Vec<RawRecord>,
    /// The cuts.
    pub trims: Vec<Range>,
    /// Records with an unknown command.
    pub invalid: usize,
    pub first_invalid: Option<usize>,
    /// Bytes after the end code; `None` without an end code.
    pub trailing: Option<usize>,
    /// Bytes of an incomplete last record.
    pub truncated: usize,
    /// Length of the records in 2-byte words, as the header counts them.
    pub words: u64,
}

impl Body {
    /// Decodes records up to the end code or the last complete record.
    pub fn decode(mut bytes: &[u8], trim_jumps: usize) -> Body {
        let mut out = Body {
            records: Vec::with_capacity(bytes.len() / 2),
            trims: Vec::new(),
            invalid: 0,
            first_invalid: None,
            trailing: None,
            truncated: 0,
            words: 0,
        };
        while !bytes.is_empty() {
            let signed = |b: u8| i32::from(b as i8);
            let (command, dx, dy, used) = match *bytes {
                [ESCAPE, 0x10, ..] => (Command::End, 0, 0, 2),
                [ESCAPE, code, dx, dy, ..] => {
                    let command = match code {
                        0x01 => Command::Color,
                        0x02 => Command::Jump,
                        _ => {
                            out.invalid += 1;
                            out.first_invalid.get_or_insert(out.records.len());
                            Command::Jump
                        }
                    };
                    (command, signed(dx), signed(dy), 4)
                }
                [dx, dy, ..] if dx != ESCAPE => (Command::Stitch, signed(dx), signed(dy), 2),
                _ => {
                    out.truncated = bytes.len();
                    break;
                }
            };
            out.records.push(RawRecord { dx, dy, command });
            out.words += used as u64 / 2;
            bytes = &bytes[used..];
            if command == Command::End {
                out.trailing = Some(bytes.len());
                break;
            }
        }
        // A jump of zero length is a written cut, and one group of jumps is
        // one cut; without it, enough jumps in a row, as in the DST.
        out.trims = jump_runs(&out.records)
            .into_iter()
            .filter(|&Range(a, b)| {
                let mut run = out.records[a..=b].iter();
                b - a + 1 >= trim_jumps || run.any(|r| (r.dx, r.dy) == (0, 0))
            })
            .collect();
        out
    }
}
