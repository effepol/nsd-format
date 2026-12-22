//! Records of the PEC block: moves of one or two bytes per axis
//! (CONTRATTO.md §1.6).

use nsd_rec_model::{Command, Range};
use nsd_rec_read_common::{jump_runs, RawRecord};

const JUMP: u8 = 0x10;
const TRIM: u8 = 0x20;
const UNKNOWN: u8 = 0x40;
const LONG: u8 = 0x80;

/// The decoded records.
pub(crate) struct Body {
    pub records: Vec<RawRecord>,
    /// Groups of jumps with a trim flag: the cuts, as the file writes them.
    pub trims: Vec<Range>,
    /// Records with the flag 0x40.
    pub invalid: usize,
    pub first_invalid: Option<usize>,
    /// The end code was found.
    pub end: bool,
    /// Bytes of an incomplete last record.
    pub truncated: usize,
}

/// Low nibble of the first byte and the second byte, two's complement.
pub(crate) fn signed12(high: u8, low: u8) -> i32 {
    let v = i32::from(high & 0x0F) << 8 | i32::from(low);
    if v > 0x7FF {
        v - 0x1000
    } else {
        v
    }
}

/// One value: displacement, flags, bytes used.
fn value(bytes: &[u8]) -> Option<(i32, u8, usize)> {
    let &first = bytes.first()?;
    if first & LONG == 0 {
        let v = i32::from(first);
        return Some((if v > 63 { v - 128 } else { v }, 0, 1));
    }
    let &second = bytes.get(1)?;
    Some((signed12(first, second), first & (JUMP | TRIM | UNKNOWN), 2))
}

/// One record: command, displacement (y down), flags, bytes used.
fn record(bytes: &[u8]) -> Option<(Command, i32, i32, u8, usize)> {
    match bytes {
        [0xFF, ..] => Some((Command::End, 0, 0, 0, 1)),
        // The third byte alternates 2 and 1: nothing to read in it.
        [0xFE, 0xB0, _, ..] => Some((Command::Color, 0, 0, 0, 3)),
        [0xFE, 0xB0] | [0xFE] => None,
        _ => {
            let (dx, fx, nx) = value(bytes)?;
            let (dy, fy, ny) = value(&bytes[nx..])?;
            let flags = fx | fy;
            let command = if flags & (JUMP | TRIM) != 0 {
                Command::Jump
            } else {
                Command::Stitch
            };
            Some((command, dx, dy, flags, nx + ny))
        }
    }
}

impl Body {
    /// Decodes records up to the end code or the last complete record.
    pub fn decode(mut bytes: &[u8]) -> Body {
        let mut out = Body {
            records: Vec::with_capacity(bytes.len() / 2),
            trims: Vec::new(),
            invalid: 0,
            first_invalid: None,
            end: false,
            truncated: 0,
        };
        let mut cuts = Vec::new();
        while !bytes.is_empty() && !out.end {
            let Some((command, dx, dy, flags, used)) = record(bytes) else {
                out.truncated = bytes.len();
                break;
            };
            let i = out.records.len();
            if flags & UNKNOWN != 0 {
                out.invalid += 1;
                out.first_invalid.get_or_insert(i);
            }
            if flags & TRIM != 0 {
                cuts.push(i);
            }
            out.records.push(RawRecord {
                dx,
                dy: -dy, // the file has y down, a raw record y up
                command,
            });
            out.end = command == Command::End;
            bytes = &bytes[used..];
        }
        // One cut per group of jumps, however many of them carry the flag.
        let mut cuts = cuts.into_iter().peekable();
        out.trims = jump_runs(&out.records)
            .into_iter()
            .filter(|run| {
                let mut cut = false;
                while cuts.next_if(|&c| c <= run.1).is_some() {
                    cut = true;
                }
                cut
            })
            .collect();
        out
    }
}
