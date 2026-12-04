//! Shape reconstruction of the recognition engine: step 4 of the chain
//! (spec/recognition/CONTRATTO.md §2.4 and §3.5).
//!
//! M2 builds only `manual` shapes: one per run, with every penetration of the
//! run in order and as it is, ties included (NOVAstitch Designer adds no
//! locks to a `manual`, CONTRATTO.md §2.6). Running, satin and fill shapes
//! arrive with M3–M4.

use nsd_rec_model::{
    engine, Classified, ClassifiedLayer, Deviation, Geometry, Point, Range, Shape, ShapeConfig,
    ShapeKind, Shapes, Stitches, FORMAT_VERSION, SHAPES_FORMAT,
};
use serde_json::Map;

/// One shape per run of `cl`, in sewing order.
pub fn shapes(st: &Stitches, cl: &Classified, cfg: &ShapeConfig) -> Shapes {
    let mut out = Vec::new();
    for run in runs(&cl.layers) {
        let first = run[0].records.0;
        let last = run[run.len() - 1].records.1;
        out.push(Shape {
            id: format!("s{}", out.len() + 1),
            run: run[0].run.clone(),
            kind: ShapeKind::Manual,
            cover: run.iter().map(|l| l.id.clone()).collect(),
            absorbed: Vec::new(),
            geometry: Geometry::Manual {
                points: manual_points(st, Range(first, last)),
            },
            paths: None,
            tolerance: None,
            // The points are the penetrations themselves.
            deviation: Some(Deviation {
                mean: 0.0,
                max: 0.0,
            }),
            extra: Map::new(),
        });
    }
    Shapes {
        format: SHAPES_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: cl.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("ShapeConfig is JSON")),
        warnings: Vec::new(),
        shapes: out,
        extra: Map::new(),
    }
}

/// Consecutive layers of the same run.
fn runs(layers: &[ClassifiedLayer]) -> Vec<&[ClassifiedLayer]> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..=layers.len() {
        if i == layers.len() || layers[i].run != layers[start].run {
            out.push(&layers[start..i]);
            start = i;
        }
    }
    out
}

/// `manual`: every penetration of `records`, in order and as it is.
pub fn manual_points(st: &Stitches, records: Range) -> Vec<Point> {
    st.records[records.0..=records.1]
        .iter()
        .filter(|r| r.command.is_penetration())
        .map(|r| [r.x, r.y])
        .collect()
}
