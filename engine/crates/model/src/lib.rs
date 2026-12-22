//! Shared model of the DST -> NSD recognition engine
//! (spec/recognition/CONTRATTO.md, section 3.1).
//!
//! - [`Stitches`] and the common types: the file of step 1, equal to
//!   `spec/recognition/schema/stitches.schema.json` and `common.schema.json`;
//! - [`Config`]: the engine configuration, merged over
//!   `spec/recognition/config.default.json`;
//! - [`to_json_bytes`]: the only function of the engine that writes JSON.
//!
//! - [`Segments`], [`Regions`], [`Classified`], [`Shapes`], [`Objects`]: the files of
//!   steps 2–5 (M2).

mod chain;
mod config;
mod json;
mod types;

pub use chain::{
    Absorbed, Approximation, Area, Block, Candidate, Classified, ClassifiedLayer, Deviation,
    Features, Geometry, Layer, LayerClass, LengthStats, Line, Machine, Node, Object,
    ObjectRecognition, Objects, Point, Position, Region, RegionBlock, RegionRun, Regions, Run,
    RunEnd, Segments, Shape, ShapeKind, Shapes, SplitGroup, SubPath, TieAt, TieInfo,
    CLASSIFIED_FORMAT, OBJECTS_FORMAT, REGIONS_FORMAT, SEGMENTS_FORMAT, SHAPES_FORMAT,
};
pub use config::{
    CheckConfig, ClassifyConfig, ColumnsConfig, Config, ConfigError, CoverConfig, CoverageConfig,
    GroupsConfig, Mode, OutlineConfig, ParamsConfig, ReadConfig, SegmentConfig, ServiceConfig,
    ShapeConfig, StrokesConfig, TeethConfig, TieSegmentConfig, WriteConfig, DEFAULT_CONFIG_JSON,
};
pub use json::{format_number, to_json_bytes};
pub use types::{
    Bounds, Command, Engine, Extents, Header, HeaderFields, HeaderThread, Range, Record, Source,
    Stitches, Warning, FRAME_START_Y_DOWN, STITCHES_FORMAT, UNIT_MM,
};

/// Version of the intermediate formats written by the engine.
pub const FORMAT_VERSION: u32 = 1;

/// Name of the engine, written in `engine` and in `nova.app`.
pub const ENGINE_NAME: &str = "dst2nsd";
/// Version of the engine: the version of this crate.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// `engine` of the files written by steps 2–6.
pub fn engine() -> Engine {
    Engine {
        name: ENGINE_NAME.to_owned(),
        version: ENGINE_VERSION.to_owned(),
        extra: serde_json::Map::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::FORMAT_VERSION;

    #[test]
    fn format_version_is_one() {
        assert_eq!(FORMAT_VERSION, 1);
    }
}
