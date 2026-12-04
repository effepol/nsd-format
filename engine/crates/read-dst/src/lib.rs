//! DST reader of the recognition engine: step 1 of the chain
//! (spec/recognition/CONTRATTO.md §1 and §3.2).
//!
//! Reads every record of a DST file into [`Stitches`]. It does not interpret
//! the stitches and drops no record: everything that is not as expected
//! becomes a warning (codes of §1.5). Written from scratch from the public
//! descriptions of the format cited in §0.2.

use std::fmt;

use nsd_rec_model::{ReadConfig, Stitches};

/// Name of the engine written in `engine`.
pub const ENGINE_NAME: &str = "dst2nsd";
/// Version of the engine written in `engine`: the version of this crate.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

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
pub fn read_dst(bytes: &[u8], name: &str, cfg: &ReadConfig) -> Result<Stitches, ReadError> {
    todo!("{} {name} {cfg:?}", bytes.len())
}
