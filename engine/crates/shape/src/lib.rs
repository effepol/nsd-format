//! Shape reconstruction of the recognition engine: step 4 of the chain
//! (spec/recognition/CONTRATTO.md §2.4 and §3.5).
//!
//! [`chain`] makes the shapes of the layers: [`columns`] cuts a satin cover
//! into columns and [`fit`] draws their rails; [`outline`] draws a fill;
//! [`strokes`] a running line as a drawing, [`teeth`] a blanket stitch or a
//! zigzag. Every shape declares its `deviation` from the penetrations it
//! comes from.

pub mod chain;
pub mod columns;
pub mod fit;
pub mod geom;
pub mod line;
pub mod outline;
pub mod strokes;
pub mod teeth;

use nsd_rec_model::{ClassifiedLayer, LayerClass, Point, Range, ShapeConfig, Stitches};
use serde_json::Value;

/// `shape.simplifyTolerance` (default of `config.default.json` if missing).
pub fn simplify_tolerance(cfg: &ShapeConfig) -> f64 {
    cfg.extra
        .get("simplifyTolerance")
        .and_then(Value::as_f64)
        .unwrap_or(0.1)
}

/// The thresholds of a running line as curves.
pub fn line_config(cfg: &ShapeConfig) -> line::LineConfig {
    let get = |k: &str, v: f64| cfg.extra.get(k).and_then(Value::as_f64).unwrap_or(v);
    line::LineConfig {
        tolerance: get("bezierTolerance", 0.1),
        corner: get("cornerAngle", 30.0),
        sharp: get("sharpAngle", 60.0),
    }
}

/// The thresholds of the satin rails (`shape.*`, defaults of
/// `config.default.json` if missing).
pub fn fit_config(cfg: &ShapeConfig) -> fit::FitConfig {
    let d = fit::FitConfig::default();
    let get = |k: &str, v: f64| cfg.extra.get(k).and_then(Value::as_f64).unwrap_or(v);
    fit::FitConfig {
        tolerance: get("bezierTolerance", d.tolerance),
        max_deviation: get("bezierMaxDeviation", d.max_deviation),
        angle_tolerance: get("lineAngleTolerance", d.angle_tolerance),
        square_angle: get("squareAngle", d.square_angle),
        lean_angle: get("leanAngle", d.lean_angle),
        lean_spread: get("leanSpread", d.lean_spread),
        line_square: get("lineSquare", d.line_square),
        fan_turn: get("fanTurn", d.fan_turn),
        idle_turn: get("idleTurn", d.idle_turn),
        min_passes: get("minPasses", d.min_passes),
        min_passes_alone: get("minPassesAlone", d.min_passes_alone),
        lost_share: get("lostShare", d.lost_share),
        lost_distance: get("lostDistance", d.lost_distance),
        line_length: get("lineLength", d.line_length),
        line_width: get("lineWidth", d.line_width),
        line_width_share: get("lineWidthShare", d.line_width_share),
        start_on_the_way: get("startOnTheWay", d.start_on_the_way),
        max_turn: get("lineMaxTurn", d.max_turn),
        corner_angle: get("cornerAngle", d.corner_angle),
        join: get("joinDistance", d.join),
    }
}

/// Consecutive layers of the same run.
pub fn runs(layers: &[ClassifiedLayer]) -> Vec<&[ClassifiedLayer]> {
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

/// A layer that becomes an object.
pub fn is_cover(l: &ClassifiedLayer) -> bool {
    matches!(
        l.class,
        LayerClass::Running | LayerClass::Satin | LayerClass::Fill | LayerClass::Unknown
    )
}

/// Penetrations of `records`, in order.
pub fn points(st: &Stitches, records: Range) -> Vec<Point> {
    st.records[records.0..=records.1]
        .iter()
        .filter(|r| r.command.is_penetration())
        .map(|r| [r.x, r.y])
        .collect()
}

/// Consecutive repetitions dropped.
pub fn moving(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last() != Some(p) {
            out.push(*p);
        }
    }
    out
}

/// The point where the needle is when `records` starts: the last
/// penetration before it, inside the run.
fn entry(st: &Stitches, run: &[ClassifiedLayer], records: Range) -> Option<Point> {
    let run_first = run.iter().map(|l| l.records.0).min()?;
    (run_first..records.0)
        .rev()
        .find(|&i| st.records[i].command.is_penetration())
        .map(|i| [st.records[i].x, st.records[i].y])
}

/// The path of a running cover once: bean stitches and repeated passes
/// folded (as `classified.json` says), from the entry point.
pub fn running_path(st: &Stitches, run: &[ClassifiedLayer], cover: &ClassifiedLayer) -> Vec<Point> {
    let mut pts = Vec::new();
    if let Some(e) = entry(st, run, cover.records) {
        pts.push(e);
    }
    pts.extend(points(st, cover.records));
    let pts = moving(&pts);
    let get = |k: &str| {
        cover
            .running
            .as_ref()
            .and_then(|r| r.get(k))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    let bean = get("beanRepeats") as usize;
    let repeats = get("repeats").max(1) as usize;
    let mut path = if bean > 0 {
        // Each forward stitch is sewn 1 + bean times: keep a, b of a b a b….
        let step = bean + 1;
        let mut out = vec![pts[0]];
        let mut i = 0;
        while i + step < pts.len() {
            let (a, b) = (pts[i], pts[i + 1]);
            let regular = (0..=step).all(|k| {
                let want = if k % 2 == 0 { a } else { b };
                geom::dist(pts[i + k], want) <= 0.2
            });
            out.push(b);
            i += if regular { step } else { 1 };
        }
        out.extend(pts[i + 1..].iter().copied());
        moving(&out)
    } else {
        pts
    };
    if repeats > 1 {
        // The first pass: up to the first turn back.
        if let Some(k) = (1..path.len().saturating_sub(1))
            .find(|&k| geom::turn(path[k - 1], path[k], path[k + 1]) > 150.0)
        {
            path.truncate(k + 1);
        }
    }
    path
}

/// The polyline of a running path within `tol`, and whether it is closed.
pub fn running_polyline(path: &[Point], tol: f64) -> (Vec<Point>, bool) {
    let keep = geom::douglas_peucker(path, tol);
    let mut nodes: Vec<Point> = keep.iter().map(|&i| path[i]).collect();
    let closed = nodes.len() >= 4 && geom::dist(nodes[0], nodes[nodes.len() - 1]) <= tol;
    if closed {
        nodes.pop();
    }
    (nodes, closed)
}

/// The same path as curves, if that takes fewer nodes than its polyline.
pub fn running_curves(
    path: &[Point],
    closed: bool,
    nodes: usize,
    cfg: &line::LineConfig,
) -> Option<nsd_rec_model::SubPath> {
    let mut path = moving(path);
    if closed {
        // Within the tolerance the two ends are one point: the first.
        let last = path.len() - 1;
        path[last] = path[0];
    }
    if path.len() < 3 {
        return None;
    }
    let drawn = line::smooth(&path, closed, cfg);
    (drawn.nodes.len() < nodes).then_some(drawn)
}
