//! Shape reconstruction of the recognition engine: step 4 of the chain
//! (spec/recognition/CONTRATTO.md §2.4 and §3.5).
//!
//! One shape per cover layer of `classified.json` (running, satin; fill and
//! unknown become `manual` until M4), with the layers it absorbs:
//!
//! - a start tie: the first cover of its run (a tie in the middle of a run:
//!   the cover after it); an end tie: the last cover (in the middle: the one
//!   before it);
//! - an underlay: the cover named in its `of`;
//! - a link: the cover before it (the first of the run if none).
//!
//! Geometry (§2.4):
//!
//! - **running**: the penetrations, from the point where the needle enters
//!   the cover, once (a bean stitch's forward path, a repeated path's first
//!   pass), simplified with Douglas–Peucker within `shape.simplifyTolerance`;
//!   `closed` when it ends where it starts;
//! - **satin**: the rails as a designer draws them, few rungs (direction
//!   lines) and a straight line or a cubic Bézier between two ([`fit`]);
//!   the rungs in `geometry`, the curves in `paths`;
//! - **manual**: every penetration of the cover and of what it absorbs, in
//!   order and as it is (ties stay among the nodes, CONTRATTO.md §2.6).
//!
//! Every shape declares its `deviation` from the penetrations it comes from.

pub mod chain;
pub mod columns;
pub mod fit;
pub mod geom;
pub mod outline;
pub mod strokes;
pub mod teeth;

use nsd_rec_model::{
    engine, Classified, ClassifiedLayer, Deviation, Geometry, LayerClass, Point, Range, Shape,
    ShapeConfig, ShapeKind, Shapes, Stitches, TieAt, FORMAT_VERSION, SHAPES_FORMAT,
};
use serde_json::{Map, Value};

use geom::Rails;

/// `shape.simplifyTolerance` (default of `config.default.json` if missing).
pub fn simplify_tolerance(cfg: &ShapeConfig) -> f64 {
    cfg.extra
        .get("simplifyTolerance")
        .and_then(Value::as_f64)
        .unwrap_or(0.1)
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

/// The satin columns of each run joined at their ends ([`fit::join_columns`]):
/// a column with a moved end is fitted again from its crossings with that
/// end given.
fn join_runs(out: &mut [Shape], raw: &[Option<(Vec<Point>, Vec<Point>)>], fc: &fit::FitConfig) {
    let mut runs: Vec<String> = out.iter().map(|s| s.run.clone()).collect();
    runs.dedup();
    for run in runs {
        let idx: Vec<usize> = (0..out.len())
            .filter(|&i| {
                out[i].run == run
                    && out[i].kind == ShapeKind::Satin
                    && out[i]
                        .paths
                        .as_ref()
                        .is_some_and(|p| p.iter().all(|q| !q.closed))
                    && raw[i].is_some()
            })
            .collect();
        if idx.len() < 2 {
            continue;
        }
        let cols: Vec<(Vec<Vec<Point>>, Vec<nsd_rec_model::SubPath>)> = idx
            .iter()
            .map(|&i| {
                let Geometry::Satin { rails } = &out[i].geometry else {
                    unreachable!("satin")
                };
                (rails.clone(), out[i].paths.clone().unwrap_or_default())
            })
            .collect();
        let moves = fit::join_columns(&cols, fc.join);
        for (k, &i) in idx.iter().enumerate() {
            let mut ends = [None, None];
            for &(c, last, a, b) in &moves {
                if c == k {
                    ends[usize::from(last)] = Some((a, b));
                }
            }
            if ends == [None, None] {
                continue;
            }
            let (ra, rb) = raw[i].as_ref().expect("raw rails");
            let f = fit::fit_satin_with(ra, rb, fc, ends);
            out[i].geometry = Geometry::Satin {
                rails: vec![
                    f.rungs.iter().map(|&r| f.a[r]).collect(),
                    f.rungs.iter().map(|&r| f.b[r]).collect(),
                ],
            };
            out[i].paths = Some(f.paths.to_vec());
            out[i].deviation = Some(Deviation {
                mean: f.mean,
                max: f.max,
            });
        }
    }
}

/// The shapes of `cl`, in sewing order of their covers.
pub fn shapes(st: &Stitches, cl: &Classified, cfg: &ShapeConfig) -> Shapes {
    let tol = simplify_tolerance(cfg);
    let fc = fit_config(cfg);
    let mut out = Vec::new();
    let mut raw = Vec::new();
    for run in runs(&cl.layers) {
        for (cover, absorbed) in assign(run) {
            let id = format!("s{}", out.len() + 1);
            out.push(build(st, id, cover, &absorbed, run, tol, &fc));
            raw.push(
                (cover.class == LayerClass::Satin)
                    .then(|| Rails::from_points(&moving(&satin_points(st, run, cover))))
                    .flatten()
                    .map(|r| (r.a, r.b)),
            );
        }
    }
    join_runs(&mut out, &raw, &fc);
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

/// Covers of a run with the layers each absorbs (indices into `run`).
pub fn assign(run: &[ClassifiedLayer]) -> Vec<(&ClassifiedLayer, Vec<&ClassifiedLayer>)> {
    let covers: Vec<usize> = (0..run.len()).filter(|&i| is_cover(&run[i])).collect();
    if covers.is_empty() {
        // Nothing to absorb into: the first layer carries the run (step 3
        // never gives such a run, but a classifier given by the user may).
        return vec![(&run[0], run[1..].iter().collect())];
    }
    let mut absorbed: Vec<Vec<&ClassifiedLayer>> = vec![Vec::new(); covers.len()];
    let first = 0usize;
    let last = covers.len() - 1;
    let before = |i: usize| covers.iter().rposition(|&c| c < i);
    let after = |i: usize| covers.iter().position(|&c| c > i);
    for (i, l) in run.iter().enumerate() {
        if is_cover(l) {
            continue;
        }
        let k = match l.class {
            LayerClass::Tie => {
                let tie = l.tie.as_ref();
                let mid = tie.and_then(|t| t.mid_run).unwrap_or(false);
                let at = tie.map_or(TieAt::Start, |t| t.at);
                match (at, mid) {
                    (TieAt::Start, false) => first,
                    (TieAt::End, false) => last,
                    (TieAt::Start, true) => after(i).or(before(i)).unwrap_or(first),
                    (TieAt::End, true) => before(i).or(after(i)).unwrap_or(last),
                }
            }
            LayerClass::Underlay => {
                let of = l
                    .underlay
                    .as_ref()
                    .and_then(|u| u.get("of"))
                    .and_then(Value::as_str);
                covers
                    .iter()
                    .position(|&c| Some(run[c].id.as_str()) == of)
                    .or(after(i))
                    .unwrap_or(last)
            }
            _ => {
                // A travel under a cover leads to it; any other link
                // belongs to the cover before it.
                let of = l
                    .link
                    .as_ref()
                    .and_then(|u| u.get("of"))
                    .and_then(Value::as_str);
                covers
                    .iter()
                    .position(|&c| Some(run[c].id.as_str()) == of)
                    .or(before(i))
                    .or(after(i))
                    .unwrap_or(first)
            }
        };
        absorbed[k].push(l);
    }
    covers
        .iter()
        .zip(absorbed)
        .map(|(&c, a)| (&run[c], a))
        .collect()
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

/// The penetrations of a satin cover; the entry point first when the stitch
/// from it is a rung like the first one (the start tie ends on the first
/// rail: the first rung starts there).
pub fn satin_points(st: &Stitches, run: &[ClassifiedLayer], cover: &ClassifiedLayer) -> Vec<Point> {
    let pts = moving(&points(st, cover.records));
    let Some(e) = entry(st, run, cover.records) else {
        return pts;
    };
    let Some(r) = Rails::from_points(&pts) else {
        return pts;
    };
    let w = r.width();
    let first = pts[0];
    let rung = geom::dist(e, first);
    let o1 = geom::orientation(e, first);
    let o2 = geom::orientation(pts[r.crossings[0].first], pts[r.crossings[0].last]);
    if (rung - w).abs() <= 0.35 * w && geom::orientation_diff(o1, o2) <= 45.0 && e != first {
        let mut v = vec![e];
        v.extend(pts);
        v
    } else {
        pts
    }
}

/// The rails of a satin cover, simplified together within `tol`.
pub fn satin_rails(pts: &[Point], tol: f64) -> Option<(Rails, Vec<Point>, Vec<Point>)> {
    let r = Rails::from_points(&moving(pts))?;
    let keep = geom::simplify_together(&r.a, &r.b, tol);
    let a = keep.iter().map(|&i| r.a[i]).collect();
    let b = keep.iter().map(|&i| r.b[i]).collect();
    Some((r, a, b))
}

fn build(
    st: &Stitches,
    id: String,
    cover: &ClassifiedLayer,
    absorbed: &[&ClassifiedLayer],
    run: &[ClassifiedLayer],
    tol: f64,
    fc: &fit::FitConfig,
) -> Shape {
    let mut paths = None;
    let mut used_tol = tol;
    let manual = |records: Vec<Range>| {
        let mut ranges = records;
        ranges.sort();
        let points: Vec<Point> = ranges.iter().flat_map(|r| points(st, *r)).collect();
        (
            ShapeKind::Manual,
            Geometry::Manual { points },
            Deviation {
                mean: 0.0,
                max: 0.0,
            },
        )
    };
    let all_records = || {
        let mut v = vec![cover.records];
        v.extend(absorbed.iter().map(|l| l.records));
        v
    };
    let (kind, geometry, deviation) = match cover.class {
        LayerClass::Running => {
            let path = running_path(st, run, cover);
            if path.len() < 2 {
                manual(all_records())
            } else {
                let (nodes, closed) = running_polyline(&path, tol);
                let mut line = nodes.clone();
                if closed {
                    line.push(nodes[0]);
                }
                let (mean, max) = geom::deviation(&path, &line);
                (
                    ShapeKind::Running,
                    Geometry::Running {
                        polyline: nodes,
                        closed,
                    },
                    Deviation { mean, max },
                )
            }
        }
        LayerClass::Satin => match Rails::from_points(&moving(&satin_points(st, run, cover))) {
            Some(r) => {
                let f = fit::fit_satin(&r.a, &r.b, fc);
                let a = f.rungs.iter().map(|&i| f.a[i]).collect();
                let b = f.rungs.iter().map(|&i| f.b[i]).collect();
                paths = Some(f.paths.to_vec());
                used_tol = fc.tolerance;
                (
                    ShapeKind::Satin,
                    Geometry::Satin { rails: vec![a, b] },
                    Deviation {
                        mean: f.mean,
                        max: f.max,
                    },
                )
            }
            None => manual(all_records()),
        },
        _ => manual(all_records()),
    };
    let r6 = |x: f64| (x * 1e6).round() / 1e6;
    Shape {
        id,
        run: cover.run.clone(),
        kind,
        cover: vec![cover.id.clone()],
        absorbed: absorbed.iter().map(|l| l.id.clone()).collect(),
        records: None,
        line: None,
        repeats: None,
        ways: None,
        geometry,
        paths,
        tolerance: (kind != ShapeKind::Manual).then_some(used_tol),
        deviation: Some(Deviation {
            mean: r6(deviation.mean),
            max: r6(deviation.max),
        }),
        extra: Map::new(),
    }
}
