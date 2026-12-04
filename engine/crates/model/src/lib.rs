//! Shared model of the DST -> NSD recognition engine
//! (spec/recognition/CONTRATTO.md, section 3.1).
//!
//! - [`Stitches`] and the common types: the file of step 1, equal to
//!   `spec/recognition/schema/stitches.schema.json` and `common.schema.json`;
//! - [`Config`]: the engine configuration, merged over
//!   `spec/recognition/config.default.json`;
//! - [`to_json_bytes`]: the only function of the engine that writes JSON.
//!
//! The types of the later intermediate files arrive with their milestones.

mod config;
mod json;
mod types;

pub use config::{Config, ConfigError, ReadConfig, DEFAULT_CONFIG_JSON};
pub use json::{format_number, to_json_bytes};
pub use types::{
    Bounds, Command, Engine, Extents, Header, HeaderFields, HeaderThread, Range, Record, Source,
    Stitches, Warning, FRAME_START_Y_DOWN, STITCHES_FORMAT, UNIT_MM,
};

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
