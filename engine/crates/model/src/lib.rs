//! Shared model of the DST -> NSD recognition engine.
//!
//! This crate will hold the types of the intermediate files, the configuration
//! and the number writing (spec/recognition/CONTRATTO.md, section 3.1).
//! For now it only declares the version of the intermediate formats.

/// Version of the intermediate formats written by the engine.
pub const FORMAT_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::FORMAT_VERSION;

    #[test]
    fn format_version_is_one() {
        assert_eq!(FORMAT_VERSION, 1);
    }
}
