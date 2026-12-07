//! What a layer looks like, and how well each NSD type reproduces it
//! (CONTRATTO.md §2.3): the evidence behind the confidence (trapezoids on
//! the criteria of each class, edges from the configuration) and the fit
//! (a geometric reconstruction with the code of the shape module, measured
//! within `classify.fitTolerance`).

use nsd_rec_model::{LayerClass, Point};
use nsd_rec_shape::geom::{self, Rails};

use crate::cfg::Cfg;

/// 1 up to `full`, falling linearly to 0 at `zero` (`zero` > `full`).
pub fn down(x: f64, full: f64, zero: f64) -> f64 {
    if x <= full {
        1.0
    } else if x >= zero || zero <= full {
        0.0
    } else {
        (zero - x) / (zero - full)
    }
}

/// 0 up to `zero`, rising linearly to 1 at `full` (`full` > `zero`).
pub fn up(x: f64, zero: f64, full: f64) -> f64 {
    1.0 - down(x, zero, full)
}

/// The moving penetrations of a stretch: consecutive repetitions dropped.
pub fn moving(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last() != Some(p) {
            out.push(*p);
        }
    }
    out
}

/// Running evidence.
#[derive(Debug, Clone, PartialEq)]
pub struct RunningInfo {
    /// The path once (forward passes of a bean stitch, first pass of a
    /// repeated path).
    pub path: Vec<Point>,
    pub length: f64,
    pub repeats: u32,
    pub bean_repeats: u32,
    pub confidence: f64,
    pub fit: f64,
}

/// Satin evidence.
#[derive(Debug, Clone, PartialEq)]
pub struct SatinInfo {
    pub rails: Rails,
    pub spacing: f64,
    pub width: f64,
    /// Crossings made of more than one stitch.
    pub split: bool,
    pub confidence: f64,
    pub fit: f64,
}

/// Fill evidence (the fill itself arrives with M4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillInfo {
    pub rows: usize,
    pub confidence: f64,
}

/// Everything known of a stretch of penetrations.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub running: Option<RunningInfo>,
    pub satin: Option<SatinInfo>,
    pub fill: Option<FillInfo>,
}

impl Evidence {
    /// (class, confidence, fit) for every class considered.
    pub fn candidates(&self) -> Vec<(LayerClass, f64, f64)> {
        let mut out = Vec::new();
        if let Some(r) = &self.running {
            out.push((LayerClass::Running, r.confidence, r.fit));
        }
        if let Some(s) = &self.satin {
            out.push((LayerClass::Satin, s.confidence, s.fit));
        }
        if let Some(f) = &self.fill {
            // M3 does not translate fills: their «fit» is the manual's.
            out.push((LayerClass::Fill, f.confidence, 1.0));
        }
        out
    }
}

fn turn_median(pts: &[Point]) -> f64 {
    let t: Vec<f64> = pts
        .windows(3)
        .map(|w| geom::turn(w[0], w[1], w[2]))
        .collect();
    geom::median(&t).unwrap_or(0.0)
}

/// Bean stitch: each stitch sewn forward, back, forward (`2·k` extra passes).
/// Returns the forward path and the bean repeats when at least 80 % of the
/// stitches follow the pattern.
fn bean(pts: &[Point], tol: f64) -> Option<(Vec<Point>, u32)> {
    if pts.len() < 4 {
        return None;
    }
    for extra in [2usize, 4] {
        // a_k → a_k+1 sewn as a_k+1, a_k, a_k+1 (and twice more for 4).
        let step = extra + 1;
        let mut path = vec![pts[0]];
        let (mut ok, mut total, mut i) = (0usize, 0usize, 0usize);
        while i + step < pts.len() {
            let (a, b) = (pts[i], pts[i + 1]);
            let good = (0..=step).all(|k| {
                let want = if k % 2 == 0 { a } else { b };
                geom::dist(pts[i + k], want) <= tol
            });
            total += 1;
            path.push(b);
            if good {
                ok += 1;
                i += step;
            } else {
                i += 1;
            }
        }
        // Most stitches in the pattern (a corner or the phase at the start
        // may break it once or twice).
        if ok >= 2 && (ok * step) as f64 >= 0.6 * (pts.len() - 1) as f64 {
            let _ = total;
            path.extend(pts[i + 1..].iter().copied());
            return Some((moving(&path), extra as u32));
        }
    }
    None
}

/// Repeated path: the stitches turn back (more than `reversal` degrees) at a
/// few points and every pass retraces the first within `tol`. Returns the
/// first pass and the number of passes.
fn repeated(pts: &[Point], reversal: f64, tol: f64) -> Option<(Vec<Point>, u32)> {
    let turns: Vec<usize> = (1..pts.len().saturating_sub(1))
        .filter(|&k| geom::turn(pts[k - 1], pts[k], pts[k + 1]) > reversal)
        .collect();
    if turns.is_empty() || turns.len() > 3 {
        return None;
    }
    let first: Vec<Point> = pts[..=turns[0]].to_vec();
    if first.len() < 2 {
        return None;
    }
    let near = pts
        .iter()
        .skip(turns[0])
        .all(|p| geom::point_polyline(*p, &first).0 <= tol);
    near.then(|| (first, turns.len() as u32 + 1))
}

/// Running evidence of `pts` (moving penetrations).
pub fn running(pts: &[Point], cfg: &Cfg) -> Option<RunningInfo> {
    if pts.len() < 2 {
        return None;
    }
    let tol = cfg.fit_tolerance;
    let (path, repeats, bean_repeats) = if let Some((p, b)) = bean(pts, tol) {
        (p, 1, b)
    } else if let Some((p, r)) = repeated(pts, cfg.reversal_angle, tol) {
        (p, r, 0)
    } else {
        (pts.to_vec(), 1, 0)
    };
    let lens: Vec<f64> = path.windows(2).map(|w| geom::dist(w[0], w[1])).collect();
    let length = geom::median(&lens)?;
    if length <= 0.0 {
        return None;
    }
    let mean = lens.iter().sum::<f64>() / lens.len() as f64;
    let sd =
        libm::sqrt(lens.iter().map(|l| (l - mean) * (l - mean)).sum::<f64>() / lens.len() as f64);
    let cv = sd / mean.max(1e-9);
    // Path stitches shorter than the median at the corners are normal for
    // the reference engine (each segment divided in equal stitches): the
    // variation is measured on the stitches of the path, ties excluded.
    let turn = turn_median(&path);
    let reversals = if path.len() < 3 {
        0.0
    } else {
        path.windows(3)
            .filter(|w| geom::turn(w[0], w[1], w[2]) > cfg.reversal_angle)
            .count() as f64
            / (path.len() - 2) as f64
    };
    let confidence = down(cv, cfg.running.length_cv, 2.0 * cfg.running.length_cv)
        * down(turn, cfg.running.max_turn, 2.0 * cfg.running.max_turn)
        * down(
            reversals,
            cfg.running.max_reversal,
            2.0 * cfg.running.max_reversal,
        );
    // Fit: the path simplified within the tolerance and sewn again at
    // `length` the way the reference engine sews a running line (each
    // segment in equal stitches); the regenerated penetrations must lie on
    // the original line and the original ones on the simplified line. The
    // exact place of each penetration along the line is not asked: real files
    // vary the length a little from stitch to stitch.
    let keep = geom::douglas_peucker(&path, cfg.simplify_tolerance / 2.0);
    let nodes: Vec<Point> = keep.iter().map(|&i| path[i]).collect();
    // Original penetrations on the simplified line (each against its own
    // segment: linear time).
    let d = geom::distances_to_simplified(&path, &keep);
    let on_simplified = d.iter().filter(|x| **x <= tol).count() as f64 / path.len() as f64;
    // Regenerated penetrations on the original line: each segment of the
    // simplification against the original stretch it replaces.
    let mut near = 0usize;
    let mut total = 0usize;
    for w in keep.windows(2) {
        let stretch = &path[w[0]..=w[1]];
        let again = geom::resample(&[path[w[0]], path[w[1]]], length);
        for q in &again[1..] {
            total += 1;
            if geom::point_polyline(*q, stretch).0 <= tol {
                near += 1;
            }
        }
    }
    let regenerated = if total == 0 {
        1.0
    } else {
        near as f64 / total as f64
    };
    let _ = &nodes;
    let fit = on_simplified.min(regenerated);
    Some(RunningInfo {
        path,
        length,
        repeats,
        bean_repeats,
        confidence,
        fit,
    })
}

/// Satin evidence of `pts` (moving penetrations).
pub fn satin(pts: &[Point], cfg: &Cfg) -> Option<SatinInfo> {
    let rails = Rails::from_points(pts)?;
    let n = rails.crossings.len();
    // A handful of crossings is not a column (scattered points cross too).
    if n < 2 * cfg.min_layer_stitches {
        return None;
    }
    // Zig-zag: consecutive crossings turn back (more than 90°).
    let back = rails
        .crossings
        .windows(2)
        .filter(|w| {
            let a = pts[w[0].last.saturating_sub(1).max(w[0].first)];
            let b = pts[w[0].last];
            let c = pts[(w[1].first + 1).min(w[1].last)];
            geom::turn(a, b, c) > 90.0
        })
        .count() as f64
        / (n - 1) as f64;
    let width = rails.width();
    let longer = rails.longer();
    let gaps: Vec<f64> = longer
        .windows(2)
        .map(|w| geom::dist(w[0], w[1]))
        .filter(|d| *d > 1e-9)
        .collect();
    // The same distance measured on the penetrations, one and the one two
    // places on: a sparse zig-zag whose crossings break in pieces can look
    // dense on its rebuilt rails, never here.
    let pairs: Vec<f64> = pts
        .windows(3)
        .map(|w| geom::dist(w[0], w[2]))
        .filter(|d| *d > 0.05)
        .collect();
    let split_now = rails
        .crossings
        .iter()
        .filter(|c| c.last > c.first + 1)
        .count()
        * 2
        > n;
    let on_rails = geom::median(&gaps).unwrap_or(0.0);
    // A split satin has its pieces in between: there the rails say it.
    let spacing = if split_now {
        on_rails
    } else {
        on_rails.max(geom::median(&pairs).unwrap_or(0.0))
    };
    let split = rails
        .crossings
        .iter()
        .filter(|c| c.last > c.first + 1)
        .count()
        * 2
        > n;
    let s = &cfg.satin;
    let confidence = up(back, s.min_reversal - 0.3, s.min_reversal)
        * down(spacing, s.max_spacing, 4.0 * s.max_spacing)
        * down(width, s.max_width, 1.2 * s.max_width)
        * up(width, 0.0, 2.0 * cfg.fit_tolerance);
    // Fit: the rails simplified together; share of the crossing ends within
    // the tolerance of their rail.
    let keep = geom::simplify_together(&rails.a, &rails.b, cfg.simplify_tolerance);
    let near = geom::distances_to_simplified(&rails.a, &keep)
        .iter()
        .chain(geom::distances_to_simplified(&rails.b, &keep).iter())
        .filter(|d| **d <= cfg.fit_tolerance)
        .count();
    // A satin has one spacing: the gaps along the longer rail must be
    // regular against the gaps around them (`classify.satin.regularWindow`
    // on each side): a turning corner opens the outer rail a little, a
    // column that turns about a point (a fan) little by little.
    let regular = if gaps.is_empty() {
        0.0
    } else {
        (0..gaps.len())
            .filter(|&i| {
                let lo = i.saturating_sub(s.regular_window);
                let hi = (i + s.regular_window + 1).min(gaps.len());
                let local = geom::median(&gaps[lo..hi]).unwrap_or(spacing).max(spacing);
                gaps[i] >= 0.5 * spacing && gaps[i] <= 2.0 * local
            })
            .count() as f64
            / gaps.len() as f64
    };
    // Up to a fifth of irregular gaps (ends, a corner) costs nothing.
    let fit = near as f64 / (2 * n) as f64 * back * (regular / 0.8).min(1.0);
    Some(SatinInfo {
        rails,
        spacing,
        width,
        split,
        confidence,
        fit,
    })
}

/// Fill evidence: rows (crossings of several stitches, or wider than a
/// satin) at a constant angle (CONTRATTO.md §2.3, C.7).
pub fn fill(pts: &[Point], satin: Option<&SatinInfo>, cfg: &Cfg) -> Option<FillInfo> {
    let s = satin?;
    let rows = s.rails.crossings.len();
    if rows < cfg.fill.min_rows {
        return None;
    }
    let orients: Vec<f64> = s
        .rails
        .crossings
        .iter()
        .map(|c| geom::orientation(pts[c.first], pts[c.last]))
        .collect();
    let spread = angle_spread(&orients);
    let length = geom::length(&s.rails.a).max(geom::length(&s.rails.b));
    let aspect = length / s.width.max(1e-9);
    // Satin if the stitches turn along the shape or the shape is long, and
    // the crossings are not wider than a satin can be.
    let wide = s.width > cfg.satin.max_width;
    // One stitch per crossing is a satin, whatever its shape.
    if !wide && !s.split {
        return None;
    }
    let satin_like =
        !wide && (spread > cfg.satin.row_angle_variation || aspect >= cfg.satin.min_aspect);
    if satin_like {
        return None;
    }
    let confidence = up(
        rows as f64,
        cfg.fill.min_rows as f64 - 1.0,
        cfg.fill.min_rows as f64,
    ) * down(
        spread,
        cfg.fill.angle_tolerance,
        3.0 * cfg.fill.angle_tolerance,
    )
    .max(if wide { 0.7 } else { 0.0 });
    (confidence > 0.0).then_some(FillInfo { rows, confidence })
}

/// Largest difference between the orientations and their circular mean.
fn angle_spread(orients: &[f64]) -> f64 {
    if orients.is_empty() {
        return 0.0;
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for o in orients {
        let a = (2.0 * o).to_radians();
        sx += libm::cos(a);
        sy += libm::sin(a);
    }
    let mean = libm::atan2(sy, sx).to_degrees() / 2.0;
    let mut d: Vec<f64> = orients
        .iter()
        .map(|o| geom::orientation_diff(*o, mean))
        .collect();
    d.sort_by(f64::total_cmp);
    // 90th percentile: a few odd rows (turns at the ends) do not count.
    d[((d.len() - 1) as f64 * 0.9).round() as usize]
}

/// All the evidence of a stretch.
pub fn evidence(pts: &[Point], cfg: &Cfg) -> Evidence {
    let m = moving(pts);
    let running = running(&m, cfg);
    let satin = satin(&m, cfg);
    let fill = fill(&m, satin.as_ref(), cfg);
    // A fill is not a satin (and the other way round): the fill evidence
    // takes the satin's place only when it is there.
    let satin = if fill.is_some() { None } else { satin };
    Evidence {
        running,
        satin,
        fill,
    }
}
