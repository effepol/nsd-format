//! Engine configuration (CONTRATTO.md §3.1).
//!
//! The defaults are `spec/recognition/config.default.json`, built into the
//! binary. A configuration given by the user is merged over them: objects
//! field by field, every other value replaced. Sections this milestone does
//! not know yet are kept as they are in `extra`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `spec/recognition/config.default.json`, as built into the binary.
pub const DEFAULT_CONFIG_JSON: &str =
    include_str!("../../../../spec/recognition/config.default.json");

/// The engine configuration. Each section is typed for the values the
/// engine uses so far; the others stay in the section's `extra`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u32,
    pub mode: Mode,
    pub read: ReadConfig,
    pub segment: SegmentConfig,
    pub coverage: CoverageConfig,
    pub cover: CoverConfig,
    pub service: ServiceConfig,
    pub classify: ClassifyConfig,
    pub shape: ShapeConfig,
    pub columns: ColumnsConfig,
    pub outline: OutlineConfig,
    pub strokes: StrokesConfig,
    pub teeth: TeethConfig,
    pub params: ParamsConfig,
    pub groups: GroupsConfig,
    pub check: CheckConfig,
    pub write: WriteConfig,
    /// Unknown sections, kept as read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// How far the engine goes (D12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The commands of the machine file translated, every run a `manual`.
    Commands,
    /// The whole engine.
    Recognized,
}

impl Mode {
    /// `commands`, `recognized`.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Commands => "commands",
            Mode::Recognized => "recognized",
        }
    }

    /// The mode called `name`.
    pub fn from_name(name: &str) -> Option<Mode> {
        [Mode::Commands, Mode::Recognized]
            .into_iter()
            .find(|m| m.name() == name)
    }
}

/// Section `read` (step 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadConfig {
    /// A run of at least this many consecutive `jump` records is a trim.
    pub trim_jumps: u32,
    /// Unknown fields, kept as read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `segment` (step 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentConfig {
    /// Two consecutive stitches turning by more than this (degrees) are a
    /// reversal.
    pub reversal_angle: f64,
    pub tie: TieSegmentConfig,
    /// Layers with fewer penetrations are merged with a neighbour; a tie
    /// needs at least this many.
    pub min_layer_stitches: u32,
    /// `changePoint` (M3) and unknown fields, kept as read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `segment.tie`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TieSegmentConfig {
    /// At most this many penetrations in a tie.
    pub max_stitches: u32,
    /// Every penetration of a tie is within this distance (mm) of the end
    /// of the run.
    pub radius: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `coverage` (step 2, regions: CONTRATTO.md §2.2 and §2.9).
/// Lengths in mm, angles in degrees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageConfig {
    /// Side of a cell of the grid.
    pub cell: f64,
    /// Width a stitch is painted with.
    pub thread_width: f64,
    /// Least density of a region (mm of its own thread per mm²).
    pub min_density: f64,
    /// Least density of a sparse region, a cover only if nothing sewn later
    /// in the run lies over it.
    pub sparse_density: f64,
    /// Share of a sparse region under a later one from which it is service.
    pub sparse_under: f64,
    /// Share of the stitches of a sparse region that turn back: a zigzag.
    pub sparse_zigzag: f64,
    /// Stitches within this angle in a row are one pass split in pieces.
    pub sparse_straight: f64,
    /// Penetrations of two rows this close along the row are in line (mm).
    pub sparse_lattice: f64,
    /// A sparse region with this share in line is a fill, not yet a cover.
    pub sparse_regular: f64,
    /// A smaller sparse piece is a corner or a link, not a satin (mm²).
    pub sparse_area: f64,
    /// Passes of a sparse satin differ from the next by less than this share.
    pub sparse_uneven: f64,
    /// Rows of a sparse column told by its sewing alone, the least and the
    /// most of their step.
    pub zigzag_rows: u32,
    pub zigzag_step: f64,
    pub zigzag_most: f64,
    /// Small columns told the same way (the bars of an E): the least and the
    /// most width (mm), rows and step, and how much width and step may change (mean
    /// difference, share).
    pub short_width: f64,
    pub short_most: f64,
    pub short_rows: u32,
    pub short_step: f64,
    pub short_uneven: f64,
    /// Parallel thread narrower than this is a line, not a cover.
    pub min_width: f64,
    /// Least area of a region (mm²).
    pub min_area: f64,
    /// Least number of stitches of a region.
    pub min_stitches: u32,
    /// Share of a stitch that lies in cover for the stitch to be cover.
    pub min_share: f64,
    /// Two stitches within this angle are parallel thread.
    pub direction_tolerance: f64,
    /// A jump of direction beyond this separates two regions.
    pub direction_break: f64,
    /// A zigzag with at least this step on both sides is not a cover.
    pub sparse_step: f64,
    /// A zigzag sewn over by a cover is sparse from this many times the step
    /// of the cover.
    pub sparse_ratio: f64,
    /// A region with this share of its area under a later one of the same
    /// run is service.
    pub hidden_share: f64,
    /// Distance between the samples of the direction field.
    pub field_step: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `cover` (step 3: the type of a painted region, CONTRATTO.md §2.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverConfig {
    /// Share of passes with penetrations inside from which a cover is split.
    pub split_share: f64,
    /// A split cover whose direction stays within this many degrees is a fill.
    pub fill_angle_spread: f64,
    /// Share of satin stitches that makes satin of the whole letter.
    pub letter_share: f64,
    /// Longest passes against the median, above which the passes do not go
    /// from edge to edge of a column.
    pub row_ratio: f64,
    /// An area this wide (mm) whose widest passes are `unevenRatio` times the
    /// narrowest is a fill, even if its direction turns.
    pub wide: f64,
    pub uneven_ratio: f64,
    /// Wider than this, rows of one direction are a fill even without
    /// stagger, mm.
    pub max_satin_width: f64,
    /// A tatami by its level rows: how many of its stitches are level, and how
    /// many rows end with a short stitch to the next, at least.
    pub level_share: f64,
    pub level_steps: f64,
    /// Rows end beside those before within this, mm: no stagger.
    pub aligned_rows: f64,
    /// Passes it takes to say that an area is uneven.
    pub uneven_rows: usize,
    /// Passes on each side of the cut between a fill and its border.
    pub border_rows: usize,
    /// How much the stitches of a cover agree on a direction, below which it
    /// is thread in no order (C.12).
    pub ordered: f64,
    /// Penetrations of two rows this close along the row are in line (mm).
    pub lattice: f64,
    /// Share of penetrations in line, over the best repeat, below which
    /// split rows are a satin.
    pub lattice_share: f64,
    /// Such a satin is as wide everywhere: long passes over short ones.
    pub lattice_width: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `service` (step 3: what the stitches outside the covers are).
/// Lengths in mm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceConfig {
    pub tie_radius: f64,
    pub tie_max_stitches: u32,
    /// A link is at most this many times the straight distance…
    pub link_detour: f64,
    /// …and at most this long.
    pub link_max_length: f64,
    /// A few stitches out of a cover and back are no detail if they stay
    /// within this distance of it.
    pub bulge_depth: f64,
    /// Centre walk: distance from the middle, as a share of the width.
    pub center_band: f64,
    /// Contour underlay: greatest distance from the edge.
    pub contour_inset: f64,
    /// Zigzag underlay: share of the width a stitch crosses.
    pub zigzag_across: f64,
    /// Share of the column an underlay kind runs under to be switched on.
    pub kind_share: f64,
    /// The same for the centre walk.
    pub center_share: f64,
    /// From this share up to `kindShare` the kind is in doubt: the columns of
    /// the same colour decide.
    pub doubt_share: f64,
    /// Underlay of a fill: mm of thread per mm².
    pub fill_density: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `classify` (step 3). M2 uses no value of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassifyConfig {
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `shape` (step 4). M2 uses no value of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeConfig {
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `strokes`: running stitch as a drawing (step 4, §2.4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrokesConfig {
    /// Two passes of one line are this near at most, mm,
    pub pass_distance: f64,
    /// and this parallel, degrees.
    pub pass_angle: f64,
    /// A sharp turn, degrees, and how many of them make a star.
    pub star_turn: f64,
    pub star_turns: usize,
    /// A dot is no wider, from its middle, than this many of its stitches.
    pub star_width: f64,
    /// The longest way from a dot to the next, mm.
    pub way_length: f64,
    /// A ring gone over again is drawn once when it is this share of the
    /// lines.
    pub ring_share: f64,
    /// A piece at most this many times as wide as its ties is all drawing.
    pub tie_sized: f64,
    /// Two passes are one line where they are this near, mm, for this share
    /// of the way: otherwise they run side by side.
    pub touch: f64,
    pub touch_share: f64,
    /// Share of the path sewn more than once, and the most lines and passes:
    /// beyond, it is not a drawing gone over again.
    pub again: f64,
    pub most_strokes: usize,
    pub most_passes: f64,
    /// Two lines are one when they meet this near, mm, and go on this
    /// straight, degrees.
    pub meet: f64,
    pub straight: f64,
    /// A path shorter than this is not taken apart, mm.
    pub least: f64,
    /// Shorter than this is no line; a scrap, shorter than this, goes, mm.
    pub short: f64,
    pub scrap: f64,
    /// The number of passes must hold this long to cut a line, mm.
    pub change: f64,
    /// A stretch between two dots at most this many times the straight way is
    /// a way and not a line.
    pub way_round: f64,
}

/// Section `teeth`: lines of teeth, blanket stitch and zigzag (step 3, §2.4).
/// Lengths in mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeethConfig {
    /// Teeth it takes at least, and the share of them that must be even.
    pub least: usize,
    pub share: f64,
    /// Narrower or nearer than this they are no teeth.
    pub min_width: f64,
    pub min_spacing: f64,
    /// How far the width may go from its median, mm or share of it.
    pub width: f64,
    pub width_share: f64,
    /// The same for the way from a tooth to the next, share of it.
    pub uneven: f64,
    /// A tooth goes out and back through the same hole within this.
    pub back: f64,
    /// How much a tooth may lean along the line, share of the width.
    pub lean: f64,
    /// The line: how far from the teeth, what is straight, a corner (degrees).
    pub tolerance: f64,
    pub straight: f64,
    pub corner: f64,
}

/// Section `columns`: where a satin cover is cut into columns and which
/// pieces are one (step 4, §2.4). Lengths in mm, angles in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnsConfig {
    /// Two pieces are one column when their ends are this near,
    pub touch: f64,
    /// and one goes on into the other with at least this angle between them,
    pub onwards: f64,
    /// or this one where the edges meet within half a millimetre,
    pub onwards_met: f64,
    /// or the stitches of the two ends are this parallel, this near.
    pub parallel: f64,
    pub one_row: f64,
    /// Columns narrower than this are joined even under one that crosses them.
    pub small: f64,
    /// The last stitch is the way out when it ends this far off its edge.
    pub exit: f64,
    /// A sparse zigzag is under the rows sewn later that are this near.
    pub under: f64,
    /// A stitch after the last row is a row too when it goes this many rows
    /// further at most,
    pub row_step: f64,
    /// is at least this share as wide as the rows before it say,
    pub row_share: f64,
    /// and turns this little against the row before.
    pub row_turn: f64,
    pub row_back: f64,
}

/// Section `groups`: the columns of one letter as a «Dividi e dirigi» group
/// (step 5, §2.4). Lengths in mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupsConfig {
    /// The end of a column this near another one meets it.
    pub touch: f64,
    /// Two ends in a corner lie one over the other when the columns share
    /// this much, against the square of the narrower.
    pub lap_share: f64,
    /// An end is drawn out by this, at most, into the column it meets.
    pub reach: f64,
    /// Lines end at a node of the outline this near.
    pub snap: f64,
    /// Least overlap at the cuts.
    pub overlap: f64,
    /// Smaller holes are gaps between columns, mm².
    pub hole: f64,
    /// Deviation of the curves of the outline.
    pub tolerance: f64,
    /// Share of the underlay of a letter sewn before its covers from which
    /// the original sews the underlay first.
    pub under_first: f64,
}

/// Section `outline`: the edge of a shape from its penetrations (step 4,
/// §2.4). Lengths in mm, angles in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineConfig {
    /// A penetration this far from the painted edge is on it.
    pub reach: f64,
    /// Turn of a corner, and the least turn looked at.
    pub corner: f64,
    pub bend: f64,
    /// Turn at the tip of a star or of a leaf, which the original rounds.
    pub tip: f64,
    /// Deviation from the penetrations, and the same for a fill, whose edge
    /// goes in steps.
    pub tolerance: f64,
    pub fill_tolerance: f64,
    /// Shortest straight side from a corner, and inside a curve.
    pub side: f64,
    pub side_in_curve: f64,
    /// A fill drawn on its rows with a perimeter up to this keeps its points:
    /// the greatest distance from the edge of the rows.
    pub small_ring: f64,
    pub small_tolerance: f64,
}

/// Section `params` (step 5). M2 uses no value of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamsConfig {
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `check`: an object sewn again against its original (§4.9).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckConfig {
    /// Share of the area the two have in common, at least.
    pub area_match: f64,
    /// Mean error of direction, degrees at most.
    pub direction_error: f64,
}

/// Section `write` (step 6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteConfig {
    /// Sides of the square hoops (mm), smallest first.
    pub hoop_sizes: Vec<f64>,
    /// After the last size, hoops grow by this step (mm).
    pub hoop_step_after: f64,
    /// Free space per side between the design and the hoop (mm).
    pub margin: f64,
    /// The offset into the hoop is rounded to this (mm); 0: not rounded.
    pub snap_offset: f64,
    /// Labels that are not a name: the file name is used instead.
    pub placeholder_labels: Vec<String>,
    /// One group per run with more than one object.
    pub group_runs: bool,
    /// Thread colours from the `TC` header lines when present.
    pub use_header_colors: bool,
    /// Thread colours `#rrggbb`, used in turn.
    pub palette: Vec<String>,
    /// Thread name, `{n}` = thread number.
    pub thread_name: String,
    /// Group name, `{thread}` and `{run}` = numbers.
    pub group_name: String,
    /// Name of a «Dividi e dirigi» group; `{n}` is its number.
    pub split_name: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A configuration that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// Not JSON, or not a JSON object.
    Syntax(String),
    /// JSON, but a field has the wrong type or an impossible value.
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Syntax(m) => write!(f, "configurazione non leggibile: {m}"),
            ConfigError::Invalid(m) => write!(f, "configurazione non valida: {m}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Reads a configuration and merges it over the defaults.
    pub fn from_json(text: &str) -> Result<Config, ConfigError> {
        let given: Value =
            serde_json::from_str(text).map_err(|e| ConfigError::Syntax(e.to_string()))?;
        if !given.is_object() {
            return Err(ConfigError::Syntax("non è un oggetto JSON".to_owned()));
        }
        let mut merged: Value =
            serde_json::from_str(DEFAULT_CONFIG_JSON).expect("config.default.json is valid JSON");
        merge(&mut merged, given);
        let cfg: Config =
            serde_json::from_value(merged).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        cfg.check()?;
        Ok(cfg)
    }

    /// Values the engine cannot work with.
    fn check(&self) -> Result<(), ConfigError> {
        let invalid = |m: &str| Err(ConfigError::Invalid(m.to_owned()));
        if self.read.trim_jumps == 0 {
            return invalid("read.trimJumps deve essere almeno 1");
        }
        if self.segment.tie.radius < 0.0 || !self.segment.tie.radius.is_finite() {
            return invalid("segment.tie.radius deve essere un numero ≥ 0");
        }
        let c = &self.coverage;
        let positive = [
            c.cell,
            c.thread_width,
            c.min_width,
            c.direction_tolerance,
            c.field_step,
        ];
        if positive.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
            return invalid("coverage: cell, threadWidth, minWidth, directionTolerance e fieldStep devono essere > 0");
        }
        if c.cell > c.thread_width {
            return invalid("coverage.cell non può superare coverage.threadWidth");
        }
        let w = &self.write;
        if w.hoop_sizes.is_empty() || w.hoop_sizes.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
            return invalid("write.hoopSizes deve avere almeno un lato > 0");
        }
        if !(w.hoop_step_after.is_finite() && w.hoop_step_after > 0.0) {
            return invalid("write.hoopStepAfter deve essere > 0");
        }
        if !(w.margin.is_finite() && w.margin >= 0.0) {
            return invalid("write.margin deve essere ≥ 0");
        }
        if !(w.snap_offset.is_finite() && w.snap_offset >= 0.0) {
            return invalid("write.snapOffset deve essere ≥ 0");
        }
        if w.palette.is_empty() {
            return invalid("write.palette deve avere almeno un colore");
        }
        Ok(())
    }
}

/// Merges `given` over `base`: objects field by field, other values replaced.
fn merge(base: &mut Value, given: Value) {
    match (base, given) {
        (Value::Object(base), Value::Object(given)) => {
            for (key, value) in given {
                match base.get_mut(&key) {
                    Some(slot) => merge(slot, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (slot, value) => *slot = value,
    }
}

impl Default for Config {
    /// The values of `config.default.json`.
    fn default() -> Self {
        Config::from_json("{}").expect("config.default.json is a valid configuration")
    }
}

impl Default for ReadConfig {
    fn default() -> Self {
        Config::default().read
    }
}

impl Default for SegmentConfig {
    fn default() -> Self {
        Config::default().segment
    }
}

impl Default for CoverageConfig {
    fn default() -> Self {
        Config::default().coverage
    }
}

impl Default for ClassifyConfig {
    fn default() -> Self {
        Config::default().classify
    }
}

impl Default for ShapeConfig {
    fn default() -> Self {
        Config::default().shape
    }
}

impl Default for ParamsConfig {
    fn default() -> Self {
        Config::default().params
    }
}

impl Default for WriteConfig {
    fn default() -> Self {
        Config::default().write
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError};
    use serde_json::Value;

    #[test]
    fn defaults_are_the_file() {
        let cfg = Config::default();
        assert_eq!(cfg.version, 1);
        assert_eq!(cfg.read.trim_jumps, 3);
        assert!(cfg.read.extra.is_empty());
        assert_eq!(cfg.segment.reversal_angle, 150.0);
        assert_eq!(cfg.segment.tie.max_stitches, 8);
        assert_eq!(cfg.write.palette.len(), 16);
        assert_eq!(cfg.write.placeholder_labels, ["Untitled"]);
        // The values of later milestones are kept.
        assert_eq!(cfg.segment.extra["changePoint"]["window"], Value::from(8));
        assert_eq!(cfg.classify.extra["accept"], Value::from(0.6));
        assert!(cfg.extra.is_empty());
    }

    /// M1.2: one value given, the rest from the defaults.
    #[test]
    fn m1_2_merge() {
        let cfg = Config::from_json("{\"read\":{\"trimJumps\":4}}").unwrap();
        assert_eq!(cfg.read.trim_jumps, 4);
        let default = Config::default();
        assert_eq!(cfg.version, default.version);
        assert_eq!(cfg.extra, default.extra);
    }

    #[test]
    fn merge_is_deep_and_keeps_unknown_fields() {
        let cfg =
            Config::from_json("{\"read\":{\"nuovo\":true},\"segment\":{\"tie\":{\"radius\":3}}}")
                .unwrap();
        assert_eq!(cfg.read.trim_jumps, 3);
        assert_eq!(cfg.read.extra["nuovo"], Value::Bool(true));
        assert_eq!(cfg.segment.tie.radius, 3.0);
        assert_eq!(cfg.segment.tie.max_stitches, 8);
    }

    #[test]
    fn errors() {
        assert!(matches!(
            Config::from_json("nope"),
            Err(ConfigError::Syntax(_))
        ));
        assert!(matches!(
            Config::from_json("[]"),
            Err(ConfigError::Syntax(_))
        ));
        assert!(matches!(
            Config::from_json("{\"read\":{\"trimJumps\":\"3\"}}"),
            Err(ConfigError::Invalid(_))
        ));
        for bad in [
            "{\"read\":{\"trimJumps\":0}}",
            "{\"write\":{\"hoopSizes\":[]}}",
            "{\"write\":{\"hoopStepAfter\":0}}",
            "{\"write\":{\"palette\":[]}}",
            "{\"coverage\":{\"cell\":0}}",
            "{\"coverage\":{\"cell\":0.5}}",
            "{\"segment\":{\"tie\":{\"radius\":-1}}}",
        ] {
            assert!(
                matches!(Config::from_json(bad), Err(ConfigError::Invalid(_))),
                "{bad}"
            );
        }
    }
}
