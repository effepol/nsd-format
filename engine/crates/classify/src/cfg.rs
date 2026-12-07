//! The values of `classify` used by this step, read from the configuration
//! (CONTRATTO.md §3.4). Every threshold comes from `config.default.json`;
//! the configuration given by the user is merged over it before it gets
//! here, so a missing value means a broken configuration file and the
//! default of this milestone is used.

use nsd_rec_model::ClassifyConfig;
use serde::Deserialize;
use serde_json::Value;

use crate::ties::TieConfig;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TieCfg {
    pub max_amplitude: f64,
    pub return_tolerance: f64,
    pub shape_match: f64,
    pub profile_tolerance: f64,
    pub length_tolerance: f64,
    pub max_stitches: usize,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnderlayCfg {
    pub covered_share: f64,
    pub min_zigzag_spacing: f64,
    pub min_inset: f64,
    pub center_band: f64,
    pub min_span: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatinCfg {
    pub max_spacing: f64,
    pub max_width: f64,
    pub row_angle_variation: f64,
    pub min_aspect: f64,
    pub min_reversal: f64,
    /// Gaps on each side of a gap along the rail that give its local
    /// spacing (`classify.satin.regularWindow`).
    pub regular_window: usize,
    /// A short running piece after a satin is tried as part of it when its
    /// median stitch is at least this share of the satin's width
    /// (`classify.satin.fragmentAcross`).
    pub fragment_across: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillCfg {
    pub angle_tolerance: f64,
    pub min_rows: usize,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningCfg {
    pub length_cv: f64,
    pub max_turn: f64,
    pub max_reversal: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCfg {
    pub max_length: f64,
}

/// `classify`, typed.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cfg {
    pub accept: f64,
    pub min_fit: f64,
    pub fit_tolerance: f64,
    pub max_resplit_depth: u32,
    pub tie: TieCfg,
    pub underlay: UnderlayCfg,
    pub satin: SatinCfg,
    pub fill: FillCfg,
    pub running: RunningCfg,
    pub link: LinkCfg,
    /// `segment.reversalAngle`, from the configuration of segments.json.
    #[serde(skip, default = "default_reversal")]
    pub reversal_angle: f64,
    /// `segment.minLayerStitches`, from the configuration of segments.json.
    #[serde(skip, default = "default_min_layer")]
    pub min_layer_stitches: usize,
    /// The reconstruction that measures the fit simplifies within
    /// `fitTolerance` too.
    #[serde(skip)]
    pub simplify_tolerance: f64,
}

fn default_reversal() -> f64 {
    150.0
}

fn default_min_layer() -> usize {
    3
}

impl Cfg {
    /// From `classify` and the configuration of the segmentation.
    pub fn new(cfg: &ClassifyConfig, segment_config: Option<&Value>) -> Cfg {
        let value = serde_json::to_value(cfg).expect("ClassifyConfig is JSON");
        let defaults: Value = serde_json::from_str(nsd_rec_model::DEFAULT_CONFIG_JSON)
            .expect("config.default.json is JSON");
        let mut c: Cfg = serde_json::from_value(value)
            .or_else(|_| serde_json::from_value(defaults["classify"].clone()))
            .expect("config.default.json has every classify value");
        c.simplify_tolerance = c.fit_tolerance;
        c.reversal_angle = segment_config
            .and_then(|v| v.get("reversalAngle"))
            .and_then(Value::as_f64)
            .or_else(|| defaults["segment"]["reversalAngle"].as_f64())
            .unwrap_or(150.0);
        c.min_layer_stitches = segment_config
            .and_then(|v| v.get("minLayerStitches"))
            .and_then(Value::as_u64)
            .or_else(|| defaults["segment"]["minLayerStitches"].as_u64())
            .unwrap_or(3) as usize;
        c
    }

    pub fn tie(&self) -> TieConfig {
        TieConfig {
            max_amplitude: self.tie.max_amplitude,
            return_tolerance: self.tie.return_tolerance,
            shape_match: self.tie.shape_match,
            profile_tolerance: self.tie.profile_tolerance,
            length_tolerance: self.tie.length_tolerance,
        }
    }
}
