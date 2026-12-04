//! Classification of the recognition engine: step 3 of the chain
//! (spec/recognition/CONTRATTO.md §2.3 and §3.4).
//!
//! M2 is the skeleton: the public interface, the [`LayerClassifier`] trait
//! and a classifier that knows only where the ties are. Ties get the class
//! `tie` with the provisional style `halfStitch` and confidence 0; every
//! other layer is `unknown`. The real recognition arrives with M3.

use nsd_rec_model::{
    engine, Block, Candidate, Classified, ClassifiedLayer, ClassifyConfig, Layer, LayerClass,
    Position, Run, Segments, Stitches, TieAt, TieInfo, CLASSIFIED_FORMAT, FORMAT_VERSION,
};
use serde_json::Map;

/// The lock style given to every tie until M3 measures it.
pub const PROVISIONAL_TIE_STYLE: &str = "halfStitch";

/// What a classifier sees of a layer.
pub struct LayerContext<'a> {
    pub stitches: &'a Stitches,
    pub block: &'a Block,
    pub run: &'a Run,
    pub layer: &'a Layer,
    pub config: &'a ClassifyConfig,
}

/// A classifier of layers. Another implementation, also a learned one, can
/// replace the engine's through [`classify_with`].
pub trait LayerClassifier {
    /// Every class considered for the layer, in any order.
    fn classify(&self, ctx: &LayerContext) -> Vec<Candidate>;
}

/// The classifier of M2: `tie` for the layers at the ends of a run,
/// `unknown` for the others, always with confidence 0.
#[derive(Debug, Clone, Copy, Default)]
pub struct SkeletonClassifier;

impl LayerClassifier for SkeletonClassifier {
    fn classify(&self, ctx: &LayerContext) -> Vec<Candidate> {
        let class = match ctx.layer.position {
            Some(Position::Start | Position::End) => LayerClass::Tie,
            _ => LayerClass::Unknown,
        };
        vec![candidate(class, 0.0)]
    }
}

fn candidate(class: LayerClass, confidence: f64) -> Candidate {
    Candidate {
        class,
        confidence,
        fit: None,
        extra: Map::new(),
    }
}

/// Classifies every layer of `seg` with the engine's classifier.
pub fn classify(st: &Stitches, seg: &Segments, cfg: &ClassifyConfig) -> Classified {
    classify_with(st, seg, cfg, &SkeletonClassifier)
}

/// Classifies every layer of `seg` with `classifier`. Candidates are sorted
/// by confidence, then by class name; the first is the chosen class. A layer
/// without candidates is `unknown`.
pub fn classify_with(
    st: &Stitches,
    seg: &Segments,
    cfg: &ClassifyConfig,
    classifier: &dyn LayerClassifier,
) -> Classified {
    let mut layers = Vec::new();
    for block in &seg.blocks {
        for run in &block.runs {
            for layer in &run.layers {
                let ctx = LayerContext {
                    stitches: st,
                    block,
                    run,
                    layer,
                    config: cfg,
                };
                let mut candidates = classifier.classify(&ctx);
                candidates.sort_by(|a, b| {
                    b.confidence
                        .total_cmp(&a.confidence)
                        .then_with(|| class_name(a.class).cmp(class_name(b.class)))
                });
                if candidates.is_empty() {
                    candidates.push(candidate(LayerClass::Unknown, 0.0));
                }
                let chosen = candidates[0].clone();
                let tie = (chosen.class == LayerClass::Tie).then(|| TieInfo {
                    at: if layer.position == Some(Position::End) {
                        TieAt::End
                    } else {
                        TieAt::Start
                    },
                    style: PROVISIONAL_TIE_STYLE.to_owned(),
                    scale: None,
                    length: None,
                    mid_run: None,
                    extra: Map::new(),
                });
                layers.push(ClassifiedLayer {
                    id: layer.id.clone(),
                    run: run.id.clone(),
                    records: layer.records,
                    class: chosen.class,
                    confidence: chosen.confidence,
                    fit: chosen.fit,
                    tie,
                    underlay: None,
                    running: None,
                    satin: None,
                    fill: None,
                    link: None,
                    candidates,
                    extra: Map::new(),
                });
            }
        }
    }
    Classified {
        format: CLASSIFIED_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: seg.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("ClassifyConfig is JSON")),
        warnings: Vec::new(),
        layers,
        extra: Map::new(),
    }
}

/// The name of a class as in the schema.
pub fn class_name(c: LayerClass) -> &'static str {
    match c {
        LayerClass::Tie => "tie",
        LayerClass::Running => "running",
        LayerClass::Satin => "satin",
        LayerClass::Fill => "fill",
        LayerClass::Underlay => "underlay",
        LayerClass::Link => "link",
        LayerClass::Unknown => "unknown",
    }
}
