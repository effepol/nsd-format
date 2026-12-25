//! Types of the intermediate files of steps 2–5: `segments.json`,
//! `classified.json`, `shapes.json`, `objects.json`
//! (spec/recognition/schema/, CONTRATTO.md §2.1).
//!
//! Same rules as `types.rs`: field names in camelCase as in the schemas,
//! unknown fields kept in `extra`, no map that depends on a hash.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::types::{Bounds, Engine, Range, Source, Warning};

/// `format` of segments.json.
pub const SEGMENTS_FORMAT: &str = "nsd-recognition/segments";
/// `format` of regions.json.
pub const REGIONS_FORMAT: &str = "nsd-recognition/regions";
/// `format` of classified.json.
pub const CLASSIFIED_FORMAT: &str = "nsd-recognition/classified";
/// `format` of shapes.json.
pub const SHAPES_FORMAT: &str = "nsd-recognition/shapes";
/// `format` of objects.json.
pub const OBJECTS_FORMAT: &str = "nsd-recognition/objects";

/// A point `[x, y]` in mm.
pub type Point = [f64; 2];

// ---------------------------------------------------------------- segments

/// segments.json: blocks → runs → layers (step 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segments {
    pub format: String,
    pub version: u32,
    pub source: Source,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    pub warnings: Vec<Warning>,
    pub blocks: Vec<Block>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A colour block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    /// `b1`, `b2`…
    pub id: String,
    /// Thread number, 1-based.
    pub thread: u32,
    pub records: Range,
    pub runs: Vec<Run>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What follows a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunEnd {
    Trim,
    Jump,
    Color,
    End,
}

/// A run: continuous stitching between jumps, trims and colour changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    /// `b1.r1`, `b1.r2`…
    pub id: String,
    /// From the first to the last penetration of the run.
    pub records: Range,
    pub end: RunEnd,
    /// The jump / colour / end records after the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_records: Option<Range>,
    pub layers: Vec<Layer>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Where a layer sits in its run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Position {
    Start,
    Middle,
    End,
    Whole,
}

/// A layer: a part of a run that looks alike.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// `b1.r1.l1`…
    pub id: String,
    pub records: Range,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    pub features: Features,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Length statistics of the stitches of a layer (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LengthStats {
    pub median: f64,
    pub mean: f64,
    pub min: f64,
    pub max: f64,
}

/// Measurements of a layer (segments.schema.json `$defs/features`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    pub stitches: u64,
    pub zero_length: u64,
    pub length: LengthStats,
    pub reversal_rate: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_median: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_spread: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    pub extent: Bounds,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ----------------------------------------------------------------- regions

/// regions.json: blocks → runs → painted regions and service (step 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Regions {
    pub format: String,
    pub version: u32,
    pub source: Source,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    pub warnings: Vec<Warning>,
    pub blocks: Vec<RegionBlock>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A colour block of regions.json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionBlock {
    pub id: String,
    pub thread: u32,
    pub records: Range,
    pub runs: Vec<RegionRun>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A run of regions.json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionRun {
    pub id: String,
    pub records: Range,
    pub end: RunEnd,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_records: Option<Range>,
    /// In the order of their first record.
    pub regions: Vec<Region>,
    /// Records in no region: candidates for underlay, tie, link and visible
    /// running stitch.
    pub service: Vec<Range>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A connected area covered by parallel thread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Region {
    /// `b1.r1.a1`…
    pub id: String,
    pub records: Vec<Range>,
    /// Closed, first point not repeated.
    pub outline: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
    /// mm², holes excluded.
    pub area: f64,
    /// mm of the region's own thread per mm².
    pub density: f64,
    /// Thinner than a cover: only as a satin with no underlay it is one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sparse: bool,
    /// Told by its sewing, row after row from edge to edge: never a fill.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rows: bool,
    /// Samples `[x, y, direction]`, direction 0–180 counter-clockwise on
    /// screen.
    pub field: Vec<[f64; 3]>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// -------------------------------------------------------------- classified

/// classified.json: class and confidence of every layer (step 3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Classified {
    pub format: String,
    pub version: u32,
    pub source: Source,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    pub warnings: Vec<Warning>,
    pub layers: Vec<ClassifiedLayer>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What a layer is (common.schema.json `$defs/class`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerClass {
    Tie,
    Running,
    Satin,
    Fill,
    Underlay,
    Link,
    Unknown,
}

/// Which end of a run a tie is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TieAt {
    Start,
    End,
}

/// Details of a tie layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TieInfo {
    pub at: TieAt,
    /// A lock style of the reference engine, e.g. `halfStitch`.
    /// Only the style: how large it is, the reference engine decides
    /// (Signor Poletti, 23/12).
    pub style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mid_run: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A class considered for a layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub class: LayerClass,
    pub confidence: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One layer of classified.json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassifiedLayer {
    pub id: String,
    pub run: String,
    pub records: Range,
    pub class: LayerClass,
    pub confidence: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<TieInfo>,
    /// The details of the other classes arrive with M3–M4; kept as read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub satin: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Value>,
    pub candidates: Vec<Candidate>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ------------------------------------------------------------------ shapes

/// shapes.json: one shape per future NSD object (step 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shapes {
    pub format: String,
    pub version: u32,
    pub source: Source,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    pub warnings: Vec<Warning>,
    pub shapes: Vec<Shape>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Kind of a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeKind {
    Running,
    Satin,
    Fill,
    Manual,
}

/// A fill area: outer ring and holes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub outer: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
}

/// Geometry of a shape: one of the four forms of shapes.schema.json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Geometry {
    Running {
        polyline: Vec<Point>,
        closed: bool,
    },
    Satin {
        rails: Vec<Vec<Point>>,
    },
    Fill {
        areas: Vec<Area>,
    },
    /// Every needle penetration, in order.
    Manual {
        points: Vec<Point>,
    },
}

/// Mean and maximum distance (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Deviation {
    pub mean: f64,
    pub max: f64,
}

/// A column of constant width as a line (D10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub path: SubPath,
    /// mm.
    pub width: f64,
    /// How far the width goes from it, mm.
    pub spread: f64,
    /// How its teeth are sewn (NSD `stitch.method`), their spacing in mm and
    /// whether the first edge is the one on the right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swapped: Option<bool>,
}

/// One shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    /// `s1`, `s2`…
    pub id: String,
    pub run: String,
    pub kind: ShapeKind,
    pub cover: Vec<String>,
    pub absorbed: Vec<String>,
    /// The records of the cover layers that are this shape: one cover can
    /// give more than one (the columns of a letter). Without it, all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<Vec<Range>>,
    pub geometry: Geometry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<SubPath>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deviation: Option<Deviation>,
    /// A line taken from one that goes over itself: its own passes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<u64>,
    /// A satin of constant width: its middle line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
    /// Where it can begin and end, the order of the original first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ways: Option<Vec<[Point; 2]>>,
    /// A satin column: from the first to the last record of its rows, without
    /// the thread that comes to it and leaves it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Range>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ----------------------------------------------------------------- objects

/// An NSD node: anchor and optional absolute handles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub p: Point,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub i: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub o: Option<Point>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Node {
    /// A node without handles.
    pub fn at(p: Point) -> Node {
        Node {
            p,
            i: None,
            o: None,
            extra: Map::new(),
        }
    }
}

/// An NSD sub-path (SPEC §6.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubPath {
    pub closed: bool,
    pub nodes: Vec<Node>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// objects.json: the NSD objects, still in the start-y-down frame (step 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Objects {
    pub format: String,
    pub version: u32,
    pub source: Source,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    pub warnings: Vec<Warning>,
    pub machine: Machine,
    pub objects: Vec<Object>,
    /// «Dividi e dirigi» groups (NSD `nova.splitGroups`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub split_groups: Vec<SplitGroup>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The satin columns of one shape, and what they were made from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitGroup {
    pub id: String,
    pub thread: u32,
    /// The shape before the split: its outline, then its holes.
    pub paths: Vec<SubPath>,
    /// Lines from edge to edge: where a column ends against another, the
    /// direction of the stitches, the corners where two lie one on the other.
    pub cuts: Vec<[Point; 2]>,
    pub rungs: Vec<[Point; 2]>,
    pub laps: Vec<[Point; 2]>,
    pub start: Option<Point>,
    pub end: Option<Point>,
    /// The satin settings of the longest column.
    pub stitch: Map<String, Value>,
    pub piece_ids: Vec<String>,
    pub link_ids: Vec<String>,
    /// How far a column goes into the next at a cut, mm.
    pub overlap: f64,
    /// `first` or `perPart`.
    pub underlay: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Design-wide lock settings (NSD `machine`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    pub ties: bool,
    pub lock_start: String,
    pub lock_end: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One NSD object with its recognition data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Object {
    /// `o1`, `o2`…
    pub id: String,
    pub shape: String,
    /// Thread number, 1-based.
    pub thread: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub paths: Vec<SubPath>,
    /// NSD `stitch` (SPEC §7), `type` first.
    pub stitch: Map<String, Value>,
    /// The line goes back over itself on purpose (NSD `routed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routed: Option<bool>,
    /// Where the object begins and ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Point>,
    /// `both`, `start`, `end`, `none`.
    pub ties: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_lock: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_after: Option<bool>,
    /// `join` or `jump`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nova: Option<Value>,
    pub recognition: ObjectRecognition,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A part translated into a parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Absorbed {
    pub class: LayerClass,
    pub records: Range,
    #[serde(rename = "as")]
    pub as_field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// An entry of the loss report (CONTRATTO.md §2.7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Approximation {
    pub code: String,
    pub detail: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Approximation {
    pub fn new(code: &str, detail: &str) -> Self {
        Approximation {
            code: code.to_owned(),
            detail: detail.to_owned(),
            extra: Map::new(),
        }
    }
}

/// Recognition data of an object (recognition.schema.json `$defs/object`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectRecognition {
    pub confidence: f64,
    pub recognized: String,
    pub equivalent: String,
    pub records: Vec<Range>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absorbed: Option<Vec<Absorbed>>,
    pub approximations: Vec<Approximation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deviation: Option<Deviation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alternatives: Option<Vec<Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::{Classified, Geometry, Objects, Segments, Shapes};
    use crate::to_json_bytes;
    use serde::de::DeserializeOwned;
    use serde::Serialize;
    use serde_json::Value;

    const DIR: &str = "../../../spec/recognition/examples/";

    fn numbers_as_f64(v: Value) -> Value {
        match v {
            Value::Number(n) => Value::from(n.as_f64().unwrap()),
            Value::Array(a) => Value::Array(a.into_iter().map(numbers_as_f64).collect()),
            Value::Object(o) => {
                Value::Object(o.into_iter().map(|(k, v)| (k, numbers_as_f64(v))).collect())
            }
            other => other,
        }
    }

    /// Every example reads and is written again with the same values.
    fn round_trip<T: DeserializeOwned + Serialize>(name: &str) -> T {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(DIR)
            .join(name);
        let text = std::fs::read_to_string(path).unwrap();
        let parsed: T = serde_json::from_str(&text).unwrap();
        let again: Value = serde_json::from_slice(&to_json_bytes(&parsed)).unwrap();
        let original: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(numbers_as_f64(again), numbers_as_f64(original), "{name}");
        parsed
    }

    #[test]
    fn the_examples_round_trip() {
        let seg: Segments = round_trip("segments.json");
        assert_eq!(seg.blocks[0].runs.len(), 2);
        let cl: Classified = round_trip("classified.json");
        assert_eq!(cl.layers.len(), 7);
        let sh: Shapes = round_trip("shapes.json");
        assert!(matches!(sh.shapes[1].geometry, Geometry::Satin { .. }));
        let ob: Objects = round_trip("objects.json");
        assert_eq!(ob.objects[0].trim_after, Some(true));
    }

    #[test]
    fn manual_geometry() {
        let g: Geometry = serde_json::from_str("{\"points\":[[0,0],[1,2]]}").unwrap();
        assert_eq!(
            g,
            Geometry::Manual {
                points: vec![[0.0, 0.0], [1.0, 2.0]]
            }
        );
        let r: Geometry = serde_json::from_str("{\"polyline\":[[0,0]],\"closed\":true}").unwrap();
        assert!(matches!(r, Geometry::Running { closed: true, .. }));
    }
}
