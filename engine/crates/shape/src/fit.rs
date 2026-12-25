//! The rails of a satin as a designer draws them (CONTRATTO.md §2.4):
//! few rungs, each a direction line, and the rails between two rungs as one
//! cubic Bézier curve (or a straight line).
//!
//! 1. **Short stitches out.** An end of a rung inside the column sewn by the
//!    rungs around it (more than `shape.bezierTolerance` from its edge) is
//!    the end of a short stitch of the original, not a point of the rail:
//!    its rungs are left out. Then each rung becomes the middle of two
//!    consecutive crossings, square to the column.
//! 2. **Rungs.** From the first rung, the next one is the farthest that
//!    still gives, between the two: both rails as one curve within
//!    `shape.bezierTolerance`; the stitch direction of every rung in
//!    between within `shape.lineAngleTolerance` of the one the reference
//!    engine makes there (same fraction of length on both rails); a turn of
//!    the stitches up to `shape.lineMaxTurn`. A corner of a rail ends the
//!    curve, so the rung through it is kept, with the last straight rung
//!    before it and the first one after it.
//! 3. **Curves.** Each piece of rail between two rungs is a straight line
//!    when its points are within the tolerance of the chord, otherwise a
//!    cubic with the end tangents of the rail; where the rail goes on
//!    smoothly the two curves share the tangent (`shape.cornerAngle`).

use nsd_rec_model::{Node, Point, SubPath};
use serde_json::Map;

use crate::geom::{dist, orientation_diff, point_polyline};

/// Thresholds of the fit (`config.shape`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitConfig {
    /// Mean distance of the points from a piece (`shape.bezierTolerance`).
    pub tolerance: f64,
    /// Largest distance of a point from a piece (`shape.bezierMaxDeviation`):
    /// the penetrations of a rail scatter by a step of the DST and by the
    /// short stitches left.
    pub max_deviation: f64,
    pub angle_tolerance: f64,
    pub max_turn: f64,
    pub corner_angle: f64,
    /// A column that comes back this near to its first rung is a ring, mm
    /// (`shape.joinDistance`).
    pub join: f64,
    /// Stitches that lean less than this between two parallel sides are meant
    /// to be square to them, degrees (`shape.squareAngle`),
    pub square_angle: f64,
    /// unless they lean by more than this (`shape.leanAngle`) and
    pub lean_angle: f64,
    /// by the same all along the column, within this (`shape.leanSpread`).
    pub lean_spread: f64,
    /// The stitches of a line lie square to it within this (`shape.lineSquare`).
    pub line_square: f64,
    /// Least turn of the stitches over a dozen passes in a fan, degrees
    /// (`shape.fanTurn`).
    pub fan_turn: f64,
    /// A rung that turns the stitches by less says nothing (`shape.idleTurn`).
    pub idle_turn: f64,
    /// Passes of a column; with fewer, only if the cover has no better one
    /// (`shape.minPasses`, `shape.minPassesAlone`).
    pub min_passes: f64,
    pub min_passes_alone: f64,
    /// Share of the thread of a cover that may lie outside its columns, this
    /// far from their passes, mm (`shape.lostShare`, `shape.lostDistance`).
    pub lost_share: f64,
    pub lost_distance: f64,
    /// A column is a line when it is this many times as long as wide and its
    /// width changes less than this, mm or share of it (`shape.lineLength`,
    /// `shape.lineWidth`, `shape.lineWidthShare`).
    pub line_length: f64,
    pub line_width: f64,
    pub line_width_share: f64,
    /// A start on the way is this far from both ends at least, mm
    /// (`shape.startOnTheWay`).
    pub start_on_the_way: f64,
}

impl FitConfig {
    fn tolerances(&self) -> (f64, f64) {
        (self.tolerance, self.max_deviation)
    }
}

impl Default for FitConfig {
    fn default() -> Self {
        FitConfig {
            tolerance: 0.1,
            max_deviation: 0.3,
            angle_tolerance: 15.0,
            max_turn: 150.0,
            corner_angle: 30.0,
            join: 1.5,
            square_angle: 25.0,
            lean_angle: 5.0,
            lean_spread: 8.0,
            line_square: 8.0,
            fan_turn: 25.0,
            idle_turn: 8.0,
            min_passes: 6.0,
            min_passes_alone: 3.0,
            lost_share: 0.1,
            lost_distance: 0.6,
            line_length: 6.0,
            line_width: 0.3,
            line_width_share: 0.15,
            start_on_the_way: 1.5,
        }
    }
}

/// The fitted rails: the rungs kept (indices into the cleaned rails), the
/// two rails as sub-paths with handles, the cleaned points and the distance
/// of these from the curves.
#[derive(Debug, Clone, PartialEq)]
pub struct SatinFit {
    pub a: Vec<Point>,
    pub b: Vec<Point>,
    pub rungs: Vec<usize>,
    pub paths: [SubPath; 2],
    pub mean: f64,
    pub max: f64,
    /// A ring: the column comes back to its first rung (step 9); the rails
    /// are closed and `rungs` does not repeat the first one at the end.
    pub closed: bool,
}

/// Each end of a rung on the rail it continues: the crossings alternate
/// sides, but a stitch along an edge (at a sharp turn of the column) shifts
/// the alternation by one and would swap the rails from there on.
pub fn sides(a: &[Point], b: &[Point]) -> (Vec<Point>, Vec<Point>) {
    let n = a.len().min(b.len());
    let (mut na, mut nb) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let (p, q) = (a[i], b[i]);
        if i == 0 {
            na.push(p);
            nb.push(q);
            continue;
        }
        let (pa, pb) = (na[i - 1], nb[i - 1]);
        if dist(q, pa) + dist(p, pb) < dist(p, pa) + dist(q, pb) {
            na.push(q);
            nb.push(p);
        } else {
            na.push(p);
            nb.push(q);
        }
    }
    (na, nb)
}

/// The rungs across the column, without the lean of the zig-zag: each
/// crossing shares one end with the next, so it leans by half a step one way
/// and the next the other way; the middle of two consecutive crossings is
/// square to the column. The first and the last crossing stay too: they
/// are the cut of the column.
pub fn balanced(a: &[Point], b: &[Point]) -> (Vec<Point>, Vec<Point>) {
    let n = a.len().min(b.len());
    if n < 3 {
        return (a[..n].to_vec(), b[..n].to_vec());
    }
    let mut na = Vec::with_capacity(n + 1);
    let mut nb = Vec::with_capacity(n + 1);
    for i in 0..n - 1 {
        na.push(mul(add(a[i], a[i + 1]), 0.5));
        nb.push(mul(add(b[i], b[i + 1]), 0.5));
    }
    // The ends stay the first and the last crossing: the cut of the column.
    na.insert(0, a[0]);
    nb.insert(0, b[0]);
    na.push(a[n - 1]);
    nb.push(b[n - 1]);
    (na, nb)
}

/// Rungs at the ends that are not part of the column (a travel or a tie
/// that stayed in the cover): the middles of consecutive rungs of a satin
/// move by about one spacing; a jump of more than four median steps (and
/// 0.3 mm) near an end cuts what lies beyond it. Returns the first and the
/// last rung kept.
pub fn trim_ends(a: &[Point], b: &[Point]) -> (usize, usize) {
    let n = a.len().min(b.len());
    if n < 12 {
        return (0, n.saturating_sub(1));
    }
    let mid: Vec<Point> = (0..n).map(|i| mul(add(a[i], b[i]), 0.5)).collect();
    let step: Vec<f64> = (1..n).map(|i| dist(mid[i - 1], mid[i])).collect();
    let med = crate::geom::median(&step).unwrap_or(0.0);
    let jump = 4.0 * med + 0.3;
    // step[i-1] is between rung i-1 and rung i.
    let mut last = n - 1;
    let mut calm = 0;
    for i in (1..n).rev() {
        if step[i - 1] > jump {
            last = i - 1;
            calm = 0;
        } else {
            calm += 1;
            if calm >= 5 {
                break;
            }
        }
    }
    let mut first = 0;
    calm = 0;
    for i in 1..n {
        if step[i - 1] > jump {
            first = i;
            calm = 0;
        } else {
            calm += 1;
            if calm >= 5 {
                break;
            }
        }
    }
    if first >= last || last - first < n / 2 {
        return (0, n - 1);
    }
    (first, last)
}

/// Passes on each side among which a short stitch of a fan has long ones.
const FAN: usize = 12;

/// Rungs left after the short stitches are taken out (step 1): an end of a
/// rung that lies inside the column sewn by the rungs around it, more than
/// `margin` from its edge, is the end of a short stitch, not a point of the
/// rail. Every rung that ends there goes. The first and the last rung stay.
pub fn clean(a: &[Point], b: &[Point], margin: f64, fan_turn: f64) -> Vec<usize> {
    let n = a.len().min(b.len());
    const WINDOW: usize = 6;
    let covered = |q: Point, i: usize| -> bool {
        let lo = i.saturating_sub(WINDOW);
        let hi = (i + WINDOW).min(n - 1);
        let others: Vec<usize> = (lo..=hi)
            .filter(|&t| a[t] != q && b[t] != q && dist(a[t], b[t]) > 1e-9)
            .collect();
        others.windows(2).any(|w| {
            let ring = [a[w[0]], b[w[0]], b[w[1]], a[w[1]]];
            crate::geom::inside(q, &ring)
                && point_polyline(q, &crate::geom::close(&ring)).0 > margin
        })
    };
    // Depth of an end: its distance from the other rail (near it). A short
    // stitch ends less deep than the rungs on both sides of it.
    let depth = |own: &[Point], other: &[Point], i: usize| -> f64 {
        let lo = i.saturating_sub(20);
        let hi = (i + 20).min(n - 1);
        point_polyline(own[i], &other[lo..=hi]).0
    };
    let da: Vec<f64> = (0..n).map(|i| depth(a, b, i)).collect();
    let db: Vec<f64> = (0..n).map(|i| depth(b, a, i)).collect();
    let deepest = |d: &[f64]| d.iter().copied().fold(0.0, f64::max);
    // Where the two rails come near each other end to end, in a star sewn all
    // round, every rung ends near the other rail, and none is short (019).
    let width: Vec<f64> = (0..n).map(|i| dist(a[i], b[i])).collect();
    let shallow = |d: &[f64], i: usize| -> bool {
        let near = i.saturating_sub(3)..(i + 4).min(d.len());
        let left = deepest(&d[near.start..i]);
        let right = deepest(&d[i + 1..near.end]);
        d[i] < left.min(right) - 2.5 * margin && width[i] < deepest(&width[near]) - 2.5 * margin
    };
    // In a tight fan most of the stitches are short, in two or three lengths:
    // shorter than the longest on both sides, a dozen away at most (G and S of
    // 602). Where the stitches do not turn it is the column that narrows.
    let short = |i: usize| -> bool {
        let longest = |w: &[f64]| w.iter().copied().fold(0.0, f64::max);
        let left = longest(&width[i.saturating_sub(FAN)..i]);
        let right = longest(&width[i + 1..(i + 1 + FAN).min(n)]);
        let (p, q) = (i.saturating_sub(FAN), (i + FAN).min(n - 1));
        let turn = orientation_diff(rung_angle(a[p], b[p]), rung_angle(a[q], b[q]));
        turn >= fan_turn && width[i] < 0.85 * left.min(right)
    };
    let kept: Vec<usize> = (0..n)
        .filter(|&i| {
            i == 0
                || i + 1 == n
                || !(covered(a[i], i)
                    || covered(b[i], i)
                    || shallow(&da, i)
                    || shallow(&db, i)
                    || short(i))
        })
        .collect();
    // Four short stitches in a row hide the first or the last of them from the
    // long ones: once more among what is left, for what is as short as the two
    // or more taken out next to it (r of 614). Only where the column turns: a
    // tuft has long and short ones on purpose (010).
    let of = |d: &[f64]| -> Vec<f64> { kept.iter().map(|&i| d[i]).collect() };
    let (ka, kb) = (of(&da), of(&db));
    let end = kept.len().saturating_sub(1);
    let same = |d: &[f64], i: usize, j: usize| (d[i] - d[j]).abs() <= 2.5 * margin;
    let row = |d: &[f64], k: usize| -> bool {
        let i = kept[k];
        let before = i - kept[k - 1] > 2 && same(d, i, i - 1) && same(d, i, i - 2);
        let after = kept[k + 1] - i > 2 && same(d, i, i + 1) && same(d, i, i + 2);
        before || after
    };
    let fan = |k: usize| {
        let (p, q) = (kept[k].saturating_sub(FAN), (kept[k] + FAN).min(n - 1));
        // Already where the fan begins.
        orientation_diff(rung_angle(a[p], b[p]), rung_angle(a[q], b[q])) >= 0.8 * fan_turn
    };
    let hid = |d: &[f64], kd: &[f64], k: usize| shallow(kd, k) && row(d, k) && fan(k);
    (kept.iter().enumerate())
        .filter(|&(k, _)| k == 0 || k == end || !(hid(&da, &ka, k) || hid(&db, &kb, k)))
        .map(|(_, &i)| i)
        .collect()
}

fn sub(p: Point, q: Point) -> Point {
    [p[0] - q[0], p[1] - q[1]]
}
fn add(p: Point, q: Point) -> Point {
    [p[0] + q[0], p[1] + q[1]]
}
fn mul(p: Point, k: f64) -> Point {
    [p[0] * k, p[1] * k]
}
fn dot(p: Point, q: Point) -> f64 {
    p[0] * q[0] + p[1] * q[1]
}
fn norm(p: Point) -> f64 {
    libm::sqrt(dot(p, p))
}
fn unit(p: Point) -> Option<Point> {
    let n = norm(p);
    (n > 1e-9).then(|| [p[0] / n, p[1] / n])
}

/// A piece of rail: straight, or a cubic with its two inner handles.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    Line,
    Cubic(Point, Point),
}

fn bez(p0: Point, p1: Point, p2: Point, p3: Point, u: f64) -> Point {
    let v = 1.0 - u;
    let (c0, c1, c2, c3) = (v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u);
    [
        c0 * p0[0] + c1 * p1[0] + c2 * p2[0] + c3 * p3[0],
        c0 * p0[1] + c1 * p1[1] + c2 * p2[1] + c3 * p3[1],
    ]
}

/// Cumulative chord length of `pts`.
fn chords(pts: &[Point]) -> Vec<f64> {
    let mut out = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        out[i] = out[i - 1] + dist(pts[i - 1], pts[i]);
    }
    out
}

/// Distances of the points from the sampled curve: (mean, max).
fn curve_error(pts: &[Point], p0: Point, p1: Point, p2: Point, p3: Point) -> (f64, f64) {
    const SAMPLES: usize = 48;
    let line: Vec<Point> = (0..=SAMPLES)
        .map(|k| bez(p0, p1, p2, p3, k as f64 / SAMPLES as f64))
        .collect();
    let mut sum = 0.0;
    let mut max: f64 = 0.0;
    for p in pts {
        let d = point_polyline(*p, &line).0;
        sum += d;
        max = max.max(d);
    }
    // Both ways: the curve must not leave the points either (no loop, no
    // bulge past a corner).
    for q in &line {
        max = max.max(point_polyline(*q, pts).0);
    }
    (sum / pts.len().max(1) as f64, max)
}

fn line_error(pts: &[Point]) -> (f64, f64) {
    let (p, q) = (pts[0], pts[pts.len() - 1]);
    let mut sum = 0.0;
    let mut max: f64 = 0.0;
    for x in pts {
        let d = point_polyline(*x, &[p, q]).0;
        sum += d;
        max = max.max(d);
    }
    (sum / pts.len() as f64, max)
}

/// One-sided tangent at the start of `pts` (pointing into the piece). The
/// chord to a point at distance r leans from the tangent by about half the
/// turn over r; with the chords to r and 2r the lean cancels (2·θ(r) −
/// θ(2r)). Short pieces: the chord to the farthest point.
fn start_tangent(pts: &[Point], reach: f64) -> Option<Point> {
    let p = pts[0];
    let at = |r: f64| pts.iter().skip(1).find(|q| dist(p, **q) >= r).copied();
    let angle = |q: Point| libm::atan2(q[1] - p[1], q[0] - p[0]);
    match (at(reach), at(2.0 * reach)) {
        (Some(q1), Some(q2)) => {
            let (a1, a2) = (angle(q1), angle(q2));
            let mut d = a2 - a1;
            while d > std::f64::consts::PI {
                d -= 2.0 * std::f64::consts::PI;
            }
            while d < -std::f64::consts::PI {
                d += 2.0 * std::f64::consts::PI;
            }
            let a0 = a1 - d;
            Some([libm::cos(a0), libm::sin(a0)])
        }
        (Some(q), None) => unit(sub(q, p)),
        _ => unit(sub(*pts.last()?, p)),
    }
}

/// Best cubic through the ends of `pts` with the given end tangents
/// (`t0` leaving the start, `t3` leaving the end backwards).
fn cubic(pts: &[Point], t0: Point, t3: Point) -> (Point, Point, f64, f64) {
    let (p0, p3) = (pts[0], pts[pts.len() - 1]);
    let total = dist(p0, p3);
    let c = chords(pts);
    let len = c[c.len() - 1].max(1e-12);
    let mut u: Vec<f64> = c.iter().map(|x| x / len).collect();
    let mut handles = (add(p0, mul(t0, total / 3.0)), add(p3, mul(t3, total / 3.0)));
    for _ in 0..4 {
        // Least squares on the two handle lengths (Schneider).
        let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (p, &t) in pts.iter().zip(&u) {
            let v = 1.0 - t;
            let a1 = mul(t0, 3.0 * v * v * t);
            let a2 = mul(t3, 3.0 * v * t * t);
            c00 += dot(a1, a1);
            c01 += dot(a1, a2);
            c11 += dot(a2, a2);
            let base = bez(p0, p0, p3, p3, t);
            let r = sub(*p, base);
            x0 += dot(a1, r);
            x1 += dot(a2, r);
        }
        let det = c00 * c11 - c01 * c01;
        let (mut l0, mut l1) = if det.abs() > 1e-12 {
            ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
        } else {
            (total / 3.0, total / 3.0)
        };
        if l0 <= 1e-6 * total || l1 <= 1e-6 * total || !l0.is_finite() || !l1.is_finite() {
            l0 = total / 3.0;
            l1 = total / 3.0;
        }
        // A handle longer than the chord goes past the node and the curve
        // comes back (605 o14): what does not fit then takes another rung.
        l0 = l0.min(total);
        l1 = l1.min(total);
        handles = (add(p0, mul(t0, l0)), add(p3, mul(t3, l1)));
        // Newton step on the parameters.
        let (p1, p2) = handles;
        for (k, p) in pts.iter().enumerate() {
            if k == 0 || k + 1 == pts.len() {
                continue;
            }
            let t = u[k];
            let q = bez(p0, p1, p2, p3, t);
            let v = 1.0 - t;
            let d1 = add(
                add(mul(sub(p1, p0), 3.0 * v * v), mul(sub(p2, p1), 6.0 * v * t)),
                mul(sub(p3, p2), 3.0 * t * t),
            );
            let d2 = add(
                mul(sub(add(p2, p0), mul(p1, 2.0)), 6.0 * v),
                mul(sub(add(p3, p1), mul(p2, 2.0)), 6.0 * t),
            );
            let diff = sub(q, *p);
            let den = dot(d1, d1) + dot(diff, d2);
            if den.abs() > 1e-12 {
                u[k] = (t - dot(diff, d1) / den).clamp(0.0, 1.0);
            }
        }
    }
    let (mean, max) = curve_error(pts, p0, handles.0, handles.1, p3);
    (handles.0, handles.1, mean, max)
}

/// A piece of rail between two rungs within `tol`: a line when the chord
/// is enough, a cubic with the given (or one-sided) tangents otherwise.
fn piece(
    pts: &[Point],
    tol: (f64, f64),
    t0: Option<Point>,
    t3: Option<Point>,
) -> Option<(Piece, f64, f64)> {
    let ok = |m: f64, x: f64| m <= tol.0 && x <= tol.1;
    if pts.len() <= 2 || dist(pts[0], pts[pts.len() - 1]) < 1e-9 {
        let (m, x) = if pts.len() > 2 {
            spread(pts)
        } else {
            (0.0, 0.0)
        };
        return ok(m, x).then_some((Piece::Line, m, x));
    }
    let (m, x) = line_error(pts);
    let line = ok(m, x).then_some((Piece::Line, m, x));
    // Half the largest distance is not scatter: a small arc (tufts of 012).
    if line.is_some() && x <= 0.5 * tol.1 {
        return line;
    }
    let curve = || {
        let reach = 1.5_f64.min(chords(pts)[pts.len() - 1] / 4.0);
        let t0 = t0.or_else(|| start_tangent(pts, reach))?;
        let rev: Vec<Point> = pts.iter().rev().copied().collect();
        let t3 = t3.or_else(|| start_tangent(&rev, reach))?;
        let (p1, p2, m, x) = cubic(pts, t0, t3);
        ok(m, x).then_some((Piece::Cubic(p1, p2), m, x))
    };
    match (line, curve()) {
        (Some(l), Some(c)) if c.2 > 0.5 * l.2 => Some(l),
        (line, curve) => curve.or(line),
    }
}

/// The closer of the line and the cubic, whatever the distance (a piece
/// that no tolerance holds: it should not happen).
fn best_piece(pts: &[Point]) -> Option<(Piece, f64, f64)> {
    let line = if pts.len() > 2 {
        line_error(pts)
    } else {
        (0.0, 0.0)
    };
    let inf = (f64::INFINITY, f64::INFINITY);
    match piece(pts, inf, None, None) {
        Some((Piece::Line, ..)) if pts.len() > 2 && dist(pts[0], pts[pts.len() - 1]) > 1e-9 => {
            let reach = 1.5_f64.min(chords(pts)[pts.len() - 1] / 4.0);
            let rev: Vec<Point> = pts.iter().rev().copied().collect();
            match (start_tangent(pts, reach), start_tangent(&rev, reach)) {
                (Some(t0), Some(t3)) => {
                    let (p1, p2, m, x) = cubic(pts, t0, t3);
                    if x < line.1 {
                        Some((Piece::Cubic(p1, p2), m, x))
                    } else {
                        Some((Piece::Line, line.0, line.1))
                    }
                }
                _ => Some((Piece::Line, line.0, line.1)),
            }
        }
        other => other,
    }
}

/// Distance of the points from the first one (a rail that stays on one
/// point, the inner corner of a fan).
fn spread(pts: &[Point]) -> (f64, f64) {
    let d: Vec<f64> = pts.iter().map(|p| dist(*p, pts[0])).collect();
    (
        d.iter().sum::<f64>() / d.len() as f64,
        d.iter().copied().fold(0.0, f64::max),
    )
}

/// Orientation of a rung in degrees, 0..180.
fn rung_angle(p: Point, q: Point) -> f64 {
    let a = libm::atan2(q[1] - p[1], q[0] - p[0]).to_degrees();
    a.rem_euclid(180.0)
}

/// The stitch directions between rungs `s` and `e` are the ones the
/// reference engine makes (same fraction of length on both rails), and the
/// stitches turn by at most `max_turn`.
fn directions_ok(a: &[Point], b: &[Point], s: usize, e: usize, cfg: &FitConfig) -> bool {
    let mut turn = 0.0;
    for j in s + 1..=e {
        turn += orientation_diff(rung_angle(a[j - 1], b[j - 1]), rung_angle(a[j], b[j]));
    }
    if turn > cfg.max_turn {
        return false;
    }
    let (ra, rb) = (&a[s..=e], &b[s..=e]);
    let (ca, cb) = (chords(ra), chords(rb));
    let (la, lb) = (ca[ca.len() - 1], cb[cb.len() - 1]);
    // The longer rail leads; the point at the same fraction of the other is
    // found with a cursor (the fractions only grow).
    let (lead, lc, ll, other, oc, ol) = if la >= lb {
        (ra, &ca, la, rb, &cb, lb)
    } else {
        (rb, &cb, lb, ra, &ca, la)
    };
    let mut j = 1;
    for (k, (&p, &c)) in lead
        .iter()
        .zip(lc.iter())
        .enumerate()
        .take(lead.len() - 1)
        .skip(1)
    {
        let target = if ll > 0.0 { c / ll * ol } else { 0.0 };
        while j + 1 < other.len() && oc[j] < target {
            j += 1;
        }
        let seg = oc[j] - oc[j - 1];
        let f = if seg > 0.0 {
            ((target - oc[j - 1]) / seg).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = add(other[j - 1], mul(sub(other[j], other[j - 1]), f));
        if dist(p, q) < 1e-9 {
            continue;
        }
        let want = rung_angle(ra[k], rb[k]);
        let made = if la >= lb {
            rung_angle(p, q)
        } else {
            rung_angle(q, p)
        };
        if orientation_diff(made, want) > cfg.angle_tolerance {
            return false;
        }
    }
    true
}

/// Indices of the sharp corners of a rail: where its Douglas–Peucker
/// polyline turns by `corner_angle` or more between two pieces at least
/// 0.5 mm long.
///
/// Not the vertex between two chords of an arc: on a radius of 1.5 mm the
/// chords of a 0.1 mm simplification turn by 40° and there is no corner (M5).
fn corner_points(pts: &[Point], tol: f64, corner_angle: f64) -> Vec<usize> {
    if pts.len() < 3 {
        return Vec::new();
    }
    let keep = crate::geom::douglas_peucker(pts, tol);
    keep.windows(3)
        .filter(|w| {
            let (p, q, r) = (pts[w[0]], pts[w[1]], pts[w[2]]);
            dist(p, q) >= 0.5
                && dist(q, r) >= 0.5
                && crate::geom::turn(p, q, r) >= corner_angle
                && !chords_of_an_arc(&pts[w[0]..=w[1]], &pts[w[1]..=w[2]])
        })
        .map(|w| w[1])
        .collect()
}

/// Two chords of one arc, not two sides that meet in a corner: their points
/// stand out of them as much as those of the arc that turns so in that way
/// (half of it at least); those of a side lie on it.
fn chords_of_an_arc(before: &[Point], after: &[Point]) -> bool {
    let ends = |l: &[Point]| Some((*l.first()?, *l.last()?));
    let (Some((a, b)), Some((c, d))) = (ends(before), ends(after)) else {
        return false;
    };
    let (Some(u), Some(v)) = (unit(sub(b, a)), unit(sub(d, c))) else {
        return false;
    };
    // Chords of the same arc are about as long; next to a side ten times as
    // long it is the flare of a serif (612).
    let (l, m) = (dist(a, b), dist(c, d));
    if l.min(m) < 0.4 * l.max(m) {
        return false;
    }
    let turn = libm::acos(dot(u, v).clamp(-1.0, 1.0));
    let side = if u[0] * v[1] - u[1] * v[0] > 0.0 {
        1.0
    } else {
        -1.0
    };
    let radius = (0.5 * dist(a, b) + dist(b, c) + 0.5 * dist(c, d)) / turn.max(1e-9);
    let (mut out, mut want) = (0.0, 0.0);
    for (line, from, way) in [(before, a, u), (after, c, v)] {
        let n = line.len();
        if n < 3 {
            continue;
        }
        let long = dist(from, line[n - 1]);
        for p in &line[1..n - 1] {
            let w = sub(*p, from);
            let along = dot(w, way);
            // How far the arc is from its chord there.
            want += along * (long - along) / (2.0 * radius);
            out -= side * (way[0] * w[1] - way[1] * w[0]);
        }
    }
    want > 0.0 && out >= 0.5 * want
}

/// The rail moves on both sides of corner `c` inside the piece s..=e: the
/// piece would go round the corner.
fn rounds(pts: &[Point], s: usize, e: usize, c: usize) -> bool {
    if c <= s || c >= e {
        return false;
    }
    let q = pts[c];
    pts[s..c].iter().any(|p| dist(*p, q) > 1e-6)
        && pts[c + 1..=e].iter().any(|p| dist(*p, q) > 1e-6)
}

/// Corners of rail A, of rail B, and the square rungs of the bands: no
/// piece goes past one of them.
type Stops = (Vec<usize>, Vec<usize>, Vec<usize>);

fn piece_ok(
    a: &[Point],
    b: &[Point],
    s: usize,
    e: usize,
    cfg: &FitConfig,
    corners: &Stops,
) -> bool {
    !corners.2.iter().any(|&c| c > s && c < e)
        && !corners.0.iter().any(|&c| rounds(a, s, e, c))
        && !corners.1.iter().any(|&c| rounds(b, s, e, c))
        && directions_ok(a, b, s, e, cfg)
        && piece(&a[s..=e], cfg.tolerances(), None, None).is_some()
        && piece(&b[s..=e], cfg.tolerances(), None, None).is_some()
}

/// The rungs to keep (step 6 of §2.4): greedy, each piece as long as it
/// can be.
pub fn rungs(a: &[Point], b: &[Point], fixed: &[bool], cfg: &FitConfig) -> Vec<usize> {
    let n = a.len().min(b.len());
    if n <= 2 {
        return (0..n).collect();
    }
    let corners = (
        corner_points(a, cfg.tolerance, cfg.corner_angle),
        corner_points(b, cfg.tolerance, cfg.corner_angle),
        (0..n)
            .filter(|&i| fixed.get(i).copied().unwrap_or(false))
            .collect::<Vec<usize>>(),
    );
    let mut out = vec![0];
    let mut s = 0;
    while s + 1 < n {
        // Doubling, then halving: a piece that holds up to e almost always
        // holds up to any rung before e.
        let mut best = s + 1;
        let mut step = 2;
        let mut failed = None;
        loop {
            let e = (s + step).min(n - 1);
            if e <= best {
                break;
            }
            if piece_ok(a, b, s, e, cfg, &corners) {
                best = e;
                if e == n - 1 {
                    break;
                }
                step *= 2;
            } else {
                failed = Some(e);
                break;
            }
        }
        if let Some(mut hi) = failed {
            while hi - best > 1 {
                let mid = best + (hi - best) / 2;
                if piece_ok(a, b, s, mid, cfg, &corners) {
                    best = mid;
                } else {
                    hi = mid;
                }
            }
        }
        out.push(best);
        s = best;
    }
    // A rung within half a millimetre of the next on both rails says
    // nothing more: it goes when the piece without it still holds.
    let mut k = 1;
    while k + 1 < out.len() {
        let (i, j) = (out[k], out[k + 1]);
        let (h, l) = (out[k - 1], out[k + 1]);
        let near = |p: usize, q: usize| dist(a[p], a[q]) < 0.5 && dist(b[p], b[q]) < 0.5;
        if (near(i, j) || near(h, i)) && piece_ok(a, b, h, l, cfg, &corners) {
            out.remove(k);
        } else {
            k += 1;
        }
    }
    // Next to an end a rung within half a millimetre of it on both rails
    // goes anyway: the piece only gets that much longer.
    let near = |p: usize, q: usize| dist(a[p], a[q]) < 0.5 && dist(b[p], b[q]) < 0.5;
    if out.len() > 2 && near(out[out.len() - 2], out[out.len() - 1]) {
        out.remove(out.len() - 2);
    }
    if out.len() > 2 && near(out[0], out[1]) {
        out.remove(1);
    }
    out
}

/// Straight stretches of a rail: the pieces of its Douglas–Peucker
/// simplification within `tol` that are at least `min_len` long: (first,
/// last) indices.
fn stretches(pts: &[Point], tol: f64, min_len: f64) -> Vec<(usize, usize)> {
    if pts.len() < 2 {
        return Vec::new();
    }
    // A side sewn a step of the DST off in the middle is still one: two pieces
    // that go on almost straight are joined.
    let mut keep = crate::geom::douglas_peucker(pts, tol);
    let mut k = 1;
    while k + 1 < keep.len() {
        let (p, q, r) = (keep[k - 1], keep[k], keep[k + 1]);
        let bend = crate::geom::turn(pts[p], pts[q], pts[r]);
        let short = dist(pts[p], pts[q]).min(dist(pts[q], pts[r])) < min_len;
        if short && bend <= 3.0 && line_error(&pts[p..=r]).1 <= 1.2 * tol {
            keep.remove(k);
        } else {
            k += 1;
        }
    }
    (keep.windows(2))
        .filter(|w| dist(pts[w[0]], pts[w[1]]) >= min_len)
        .map(|w| (w[0], w[1]))
        .collect()
}

/// The stretches that are sides and not chords of an arc: a chord goes on,
/// with a small turn, into another one of about its length.
fn straight_sides(pts: &[Point], tol: f64, min_len: f64) -> Vec<(usize, usize)> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let keep = crate::geom::douglas_peucker(pts, tol);
    let len = |k: usize| dist(pts[keep[k]], pts[keep[k + 1]]);
    let bend = |k: usize| crate::geom::turn(pts[keep[k - 1]], pts[keep[k]], pts[keep[k + 1]]);
    let chord = |k: usize, next: usize, node: usize| {
        let b = bend(node);
        let arc = || {
            chords_of_an_arc(
                &pts[keep[node - 1]..=keep[node]],
                &pts[keep[node]..=keep[node + 1]],
            )
        };
        b >= 3.0 && (b < 30.0 || arc()) && len(next) >= 0.5 * len(k)
    };
    let last = keep.len() - 2;
    (0..=last)
        .filter(|&k| len(k) >= min_len)
        .filter(|&k| !(k > 0 && chord(k, k - 1, k) || k < last && chord(k, k + 1, k + 1)))
        .map(|k| (keep[k], keep[k + 1]))
        .collect()
}

/// The pivots of the fans of a rail: where the needle goes back and forth
/// within `reach` while the stitches turn, it goes around one point and stops
/// short of it now and then. All of them become that point, the one that best
/// goes on from the rail before to the rail after. A small round goes on instead, and stays.
fn pivots(pts: &mut [Point], other: &[Point], reach: f64, fan_turn: f64) {
    let n = pts.len().min(other.len());
    let raw = pts.to_vec();
    let angle = |i: usize| rung_angle(raw[i], other[i]);
    let mut free = vec![true; n];
    loop {
        let mut best: Option<(usize, usize)> = None;
        for s in 0..n {
            if !free[s] {
                continue;
            }
            let (mut way, mut e, mut turn) = (0.0, s, 0.0);
            while e + 1 < n && free[e + 1] && dist(raw[s], raw[e + 1]) <= reach {
                way += dist(raw[e], raw[e + 1]);
                turn += orientation_diff(angle(e), angle(e + 1));
                e += 1;
            }
            let wide = (s..=e).map(|i| dist(raw[s], raw[i])).fold(0.0, f64::max);
            let back_and_forth = wide > 1e-9 && way >= 2.5 * wide;
            if e >= s + 4
                && turn >= fan_turn
                && back_and_forth
                && best.is_none_or(|(a, b)| e - s > b - a)
            {
                best = Some((s, e));
            }
        }
        let Some((s, e)) = best else {
            return;
        };
        // The ones next to it may stop short too: the longest of a few.
        let deep = |r: std::ops::RangeInclusive<usize>, none: usize| {
            r.max_by(|&i, &j| dist(raw[i], other[i]).total_cmp(&dist(raw[j], other[j])))
                .unwrap_or(none)
        };
        let i = deep(s.saturating_sub(FAN / 2)..=s.saturating_sub(1), s);
        let j = deep((e + 1).min(n - 1)..=(e + FAN / 2).min(n - 1), e);
        let (p, q) = (raw[i], raw[j]);
        let off = |i: usize| dist(raw[i], p) + dist(raw[i], q);
        let (pivot, s, e) = if dist(p, q) <= reach {
            (mul(add(p, q), 0.5), i.min(s), j.max(e))
        } else {
            let best = (s..=e).min_by(|&i, &j| off(i).total_cmp(&off(j)));
            (best.map_or(raw[s], |i| raw[i]), s, e)
        };
        for i in s..=e {
            pts[i] = pivot;
            free[i] = false;
        }
    }
}

/// Sharp corners of a rail rebuilt: where two straight stretches meet at
/// `corner_angle` or more, and the needle went within `3·tol` of the point
/// where their lines cross, the points between the two stretches (ends of
/// short stitches around an inner corner) become that point. A rounded
/// corner, with no penetration near the crossing, stays as it is. `needles`:
/// every penetration of the rail, those taken out as short stitches too (the
/// inner vertex of a corner looks like one).
pub fn sharp_corners(
    pts: &mut [Point],
    needles: &[Point],
    tol: f64,
    corner_angle: f64,
    max_gap: f64,
) {
    let st = stretches(pts, tol, max_gap.max(1.0));
    for w in st.windows(2) {
        let ((i1, j1), (i2, j2)) = (w[0], w[1]);
        if i2 < j1 {
            continue;
        }
        let arc = chords_of_an_arc(&pts[i1..=j1], &pts[i2..=j2]);
        let (Some(d1), Some(d2)) = (unit(sub(pts[j1], pts[i1])), unit(sub(pts[j2], pts[i2])))
        else {
            continue;
        };
        let cross = d1[0] * d2[1] - d1[1] * d2[0];
        if libm::acos(dot(d1, d2).clamp(-1.0, 1.0)).to_degrees() < corner_angle
            || cross.abs() < 1e-9
        {
            continue;
        }
        // Lines p1 + s·d1 and p2 + t·d2.
        let (p1, p2) = (pts[i1], pts[i2]);
        let r = sub(p2, p1);
        let sp = (r[0] * d2[1] - r[1] * d2[0]) / cross;
        let x = add(p1, mul(d1, sp));
        if dist(x, pts[j1]) > max_gap || dist(x, pts[i2]) > max_gap {
            continue;
        }
        let near = |k: f64| move |p: &Point| dist(*p, x) <= k * tol;
        if !pts[j1..=i2].iter().any(near(3.0)) && !needles.iter().any(near(1.5)) {
            continue;
        }
        // On an arc the needle never goes out to where the chords cross.
        if arc && !needles.iter().any(near(0.7)) {
            continue;
        }
        for p in &mut pts[j1..=i2] {
            *p = x;
        }
    }
}

/// Where both rails run straight and parallel for at least a column width,
/// the stitches are square to them (a designer draws them so; the original
/// program may lean them, CONTRATTO.md §2.4): the rungs inside such a band
/// go, and a square rung goes at each end of it, from the end of the rail
/// that ends later (the inner corner) to its foot on the other rail. A band
/// that reaches an end of the column keeps the cut of the column there.
pub fn square_bands(
    a: &[Point],
    b: &[Point],
    cfg: &FitConfig,
) -> (Vec<Point>, Vec<Point>, Vec<bool>) {
    let tol = cfg.tolerance;
    let n = a.len().min(b.len());
    if n < 3 {
        return (a[..n].to_vec(), b[..n].to_vec(), vec![false; n]);
    }
    let widths: Vec<f64> = (0..n).map(|i| dist(a[i], b[i])).collect();
    let width = crate::geom::median(&widths).unwrap_or(0.0);
    let min_len = width.max(2.0);
    let spread = turn_of(&a[..n], &b[..n]);
    let ring = ring_seam(&a[..n], &b[..n], cfg.join).is_some();
    let (ca, cb) = (chords(&a[..n]), chords(&b[..n]));
    // Rungs as (position on A, position on B, A, B).
    let mut rungs: Vec<(f64, f64, Point, Point)> =
        (0..n).map(|i| (ca[i], cb[i], a[i], b[i])).collect();
    let mut bands: Vec<[(f64, f64, Point, Point); 2]> = Vec::new();
    let sa = straight_sides(&a[..n], tol, min_len);
    let sb = straight_sides(&b[..n], tol, min_len);
    for &(ia, ja) in &sa {
        let Some(da) = unit(sub(a[ja], a[ia])) else {
            continue;
        };
        for &(ib, jb) in &sb {
            // Only sides that face each other, with rungs from one to the
            // other: stem and bar of a B run parallel too (508).
            if ia.max(ib) >= ja.min(jb) {
                continue;
            }
            let Some(db) = unit(sub(b[jb], b[ib])) else {
                continue;
            };
            if libm::acos(dot(da, db).clamp(-1.0, 1.0)).to_degrees() > 5.0 {
                continue;
            }
            // Positions along the band direction (A's), from A's start.
            let t = |p: Point| dot(sub(p, a[ia]), da);
            let (t0, t1) = (t(a[ia]).max(t(b[ib])), t(a[ja]).min(t(b[jb])));
            if t1 - t0 < min_len {
                continue;
            }
            // The stitches are about square there: on an oblique stem sewn
            // level they stay as they are (X, Y of 612).
            let square = rung_angle([0.0, 0.0], [-da[1], da[0]]);
            let lean: Vec<f64> = (0..n)
                .filter(|&i| (t0..=t1).contains(&t(mul(add(a[i], b[i]), 0.5))))
                .filter(|&i| (ia..=ja).contains(&i) || (ib..=jb).contains(&i))
                .map(|i| orientation_diff(rung_angle(a[i], b[i]), square))
                .collect();
            let keeps =
                |m: f64| m > cfg.square_angle || m > cfg.lean_angle && spread <= cfg.lean_spread;
            let lean = crate::geom::median(&lean);
            if lean.is_some_and(keeps) {
                continue;
            }
            // Square all along in the original, not turning little by little.
            let upright = lean.is_some_and(|m| m <= cfg.lean_spread);
            let on_a = |tt: f64| add(a[ia], mul(da, tt));
            let foot_b = |p: Point| add(b[ib], mul(db, dot(sub(p, b[ib]), db)));
            let end = |tt: f64| {
                let pa = on_a(tt);
                let pb = foot_b(pa);
                (ca[ia] + dist(a[ia], pa), cb[ib] + dist(b[ib], pb), pa, pb)
            };
            let mut ends = [end(t0), end(t1)];
            // A band reaching an end of the column keeps its cut. Not the seam
            // of a ring aslant, in a corner: it would turn the whole side
            // (701). Nor a cut aslant after a stem sewn square: the original
            // fans only at its end, and with no other rung the whole stem
            // would turn (601 o17). The square rung goes beside it.
            let cut = |k: usize| {
                let lean = orientation_diff(rung_angle(a[k], b[k]), square);
                !ring && !upright || lean <= cfg.angle_tolerance
            };
            if ia == 0 && ib == 0 && cut(0) {
                ends[0] = rungs[0];
            }
            if ja == n - 1 && jb == n - 1 && cut(n - 1) {
                ends[1] = rungs[n - 1];
            }
            bands.push(ends);
        }
    }
    if bands.is_empty() {
        return (a[..n].to_vec(), b[..n].to_vec(), vec![false; n]);
    }
    const EPS: f64 = 1e-6;
    // Inside on both rails, or well inside on one: the rungs of a fan end on
    // the inner vertex, which wavers by a step or two of the DST, and say where
    // the outer one is (first corner of 701).
    let within = |v: f64, s: f64, e: f64, by: f64| v > s + by && v < e - by;
    let slack = 2.5 * tol;
    rungs.retain(|r| {
        !bands.iter().any(|[s, e]| {
            let on = |by: f64| (within(r.0, s.0, e.0, by), within(r.1, s.1, e.1, by));
            on(EPS) == (true, true) || on(slack) != (false, false)
        })
    });
    for [s, e] in &bands {
        for x in [s, e] {
            if !rungs
                .iter()
                .any(|r| dist(r.2, x.2) < EPS && dist(r.3, x.3) < EPS)
            {
                rungs.push(*x);
            }
        }
    }
    rungs.sort_by(|x, y| (x.0 + x.1).total_cmp(&(y.0 + y.1)));
    let fixed = rungs
        .iter()
        .map(|r| {
            bands
                .iter()
                .flatten()
                .any(|x| dist(r.2, x.2) < EPS && dist(r.3, x.3) < EPS)
        })
        .collect();
    (
        rungs.iter().map(|r| r.2).collect(),
        rungs.iter().map(|r| r.3).collect(),
        fixed,
    )
}

/// How much the stitches turn along a column, degrees: four rungs in five
/// (the ends and a corner may turn), measured from the middle one.
fn turn_of(a: &[Point], b: &[Point]) -> f64 {
    let angles: Vec<f64> = a.iter().zip(b).map(|(p, q)| rung_angle(*p, *q)).collect();
    let (x, y) = angles.iter().fold((0.0, 0.0), |s, t| {
        let t = 2.0 * t.to_radians();
        (s.0 + libm::cos(t), s.1 + libm::sin(t))
    });
    let mean = (0.5 * libm::atan2(y, x)).to_degrees();
    let mut off: Vec<f64> = (angles.iter())
        .map(|t| (t - mean + 90.0).rem_euclid(180.0) - 90.0)
        .collect();
    off.sort_by(f64::total_cmp);
    let n = off.len();
    off[n - 1 - n / 10] - off[n / 10]
}

/// Corners of the two rails at almost the same height, less than a quarter of
/// the width apart along the column (where a stem widens towards its serif),
/// are one pair: one rung from corner to corner, not one for each.
fn paired_corners(
    a: &[Point],
    b: &[Point],
    fixed: &[bool],
    cfg: &FitConfig,
) -> (Vec<Point>, Vec<Point>, Vec<bool>) {
    let n = a.len().min(b.len());
    let (mut a, mut b, mut fixed) = (a[..n].to_vec(), b[..n].to_vec(), fixed[..n].to_vec());
    let mid = |a: &[Point], b: &[Point], i: usize| mul(add(a[i], b[i]), 0.5);
    let mut from = 1;
    loop {
        let n = a.len();
        let ca = corner_points(&a, cfg.tolerance, cfg.corner_angle);
        let cb = corner_points(&b, cfg.tolerance, cfg.corner_angle);
        let near = |i: usize, j: usize| {
            let width = dist(a[i], b[i]).min(dist(a[j], b[j]));
            dist(mid(&a, &b, i), mid(&a, &b, j)) <= (0.25 * width).min(1.5)
        };
        let pair = (ca.iter())
            .flat_map(|&i| cb.iter().map(move |&j| (i, j)))
            .filter(|&(i, j)| i.min(j) >= from && i.max(j) + 1 < n && near(i, j))
            .min_by_key(|&(i, j)| (i.min(j), i.max(j)));
        let Some((i, j)) = pair else {
            return (a, b, fixed);
        };
        // The square rungs next to the pair say the same as the pair.
        let (mut lo, mut hi) = (i.min(j), i.max(j));
        let close = |k: usize| fixed[k] && near(i, k);
        while lo > 1 && close(lo - 1) {
            lo -= 1;
        }
        while hi + 2 < n && close(hi + 1) {
            hi += 1;
        }
        let (p, q) = (a[i], b[j]);
        a.splice(lo..=hi, [p]);
        b.splice(lo..=hi, [q]);
        fixed.splice(lo..=hi, [false]);
        from = lo + 1;
    }
}

/// Rungs without which the column is the same go: straight sides, and the
/// stitches keep their direction (the middle of a stem where a side is one
/// step of the DST off). A straight side stays straight: where both are, the
/// points between go too.
fn drop_idle(a: &mut Vec<Point>, b: &mut Vec<Point>, keep: &mut Vec<usize>, cfg: &FitConfig) {
    let strict = FitConfig {
        angle_tolerance: cfg.idle_turn,
        ..*cfg
    };
    let line = |pts: &[Point]| {
        let tol = cfg.tolerances();
        matches!(piece(pts, tol, None, None), Some((Piece::Line, ..)))
    };
    let mut k = 1;
    while k + 1 < keep.len() {
        let (h, i, l) = (keep[k - 1], keep[k], keep[k + 1]);
        let straight = |s: &[Point]| line(&s[h..=i]) && line(&s[i..=l]);
        let (sa, sb) = (straight(a), straight(b));
        // A side that turns at the rung and leaves it more than a step of the
        // DST off is a small arc (tufts of 012), not a straight side.
        let flat = |s: &[Point]| {
            let off = line_error(&s[h..=l]).1;
            let (u, v) = (unit(sub(s[i], s[h])), unit(sub(s[l], s[i])));
            let turn = u.zip(v).map_or(0.0, |(u, v)| {
                libm::acos(dot(u, v).clamp(-1.0, 1.0)).to_degrees()
            });
            off <= 0.5 * cfg.max_deviation || (off <= cfg.max_deviation && turn <= cfg.idle_turn)
        };
        if sa && sb && flat(a) && flat(b) && directions_ok(a, b, h, l, &strict) {
            a.drain(h + 1..l);
            b.drain(h + 1..l);
            keep.remove(k);
            for q in &mut keep[k..] {
                *q -= l - h - 1;
            }
            continue;
        }
        let corners = (
            corner_points(a, cfg.tolerance, cfg.corner_angle),
            corner_points(b, cfg.tolerance, cfg.corner_angle),
            Vec::new(),
        );
        let bent = (sa && !line(&a[h..=l])) || (sb && !line(&b[h..=l]));
        if !bent && piece_ok(a, b, h, l, &strict, &corners) {
            keep.remove(k);
        } else {
            k += 1;
        }
    }
}

/// The tangents of a rail at the kept rungs: one-sided on each side, shared
/// where the rail turns by less than `corner_angle` there.
fn tangents(pts: &[Point], keep: &[usize], corner: f64) -> Vec<(Option<Point>, Option<Point>)> {
    let mut out: Vec<(Option<Point>, Option<Point>)> = vec![(None, None); keep.len()];
    for (k, &i) in keep.iter().enumerate() {
        let before = (k > 0).then(|| {
            let seg: Vec<Point> = pts[keep[k - 1]..=i].iter().rev().copied().collect();
            let reach = 1.5_f64.min(chords(&seg)[seg.len() - 1] / 4.0);
            start_tangent(&seg, reach).map(|t| mul(t, -1.0))
        });
        let after = (k + 1 < keep.len()).then(|| {
            let seg = &pts[i..=keep[k + 1]];
            let reach = 1.5_f64.min(chords(seg)[seg.len() - 1] / 4.0);
            start_tangent(seg, reach)
        });
        // The two chords of an arc turn more than the arc does at the node.
        let arc = k > 0 && k + 1 < keep.len() && {
            let mut before = beside(pts, i, keep[k - 1]);
            before.reverse();
            chords_of_an_arc(&before, &beside(pts, i, keep[k + 1]))
        };
        let corner = if arc { 180.0 } else { corner };
        out[k] = shared(before.flatten(), after.flatten(), corner);
    }
    out
}

/// The points of the piece from node `i` to node `j` as far as a corner is
/// looked for, from the node on.
fn beside(pts: &[Point], i: usize, j: usize) -> Vec<Point> {
    const REACH: f64 = 2.0;
    let line: Vec<Point> = if j > i {
        pts[i..=j].to_vec()
    } else {
        pts[j..=i].iter().rev().copied().collect()
    };
    let along = chords(&line);
    let end = along.iter().position(|a| *a >= REACH);
    line[..=end.unwrap_or(line.len() - 1)].to_vec()
}

/// The tangents arriving at and leaving a node: one shared tangent where
/// the rail turns by less than `corner` there.
fn shared(tin: Option<Point>, tout: Option<Point>, corner: f64) -> (Option<Point>, Option<Point>) {
    match (tin, tout) {
        (Some(p), Some(q)) => {
            let ang = libm::acos(dot(p, q).clamp(-1.0, 1.0)).to_degrees();
            if ang < corner {
                let m = unit(add(p, q));
                (m, m)
            } else {
                (Some(p), Some(q))
            }
        }
        other => other,
    }
}

/// A piece that a line gives back within the tolerance, between two nodes where
/// the rail goes on smooth, leaves a corner that the original does not have
/// (the last stretch of an arc): a curve with the tangents of the nodes, if it
/// is as near.
fn rounded(
    seg: &[Point],
    from: (Option<Point>, Option<Point>),
    to: (Option<Point>, Option<Point>),
    cfg: &FitConfig,
) -> Option<(Piece, f64, f64)> {
    /// Less than this is no corner to see, degrees.
    const SEEN: f64 = 5.0;
    let chord = unit(sub(*seg.last()?, *seg.first()?))?;
    let smooth = |t: (Option<Point>, Option<Point>)| t.0.filter(|_| t.0 == t.1);
    let off = |t: Point| libm::acos(dot(t, chord).clamp(-1.0, 1.0)).to_degrees();
    let (a, b) = (smooth(from), smooth(to));
    let most = (a.iter().chain(&b)).map(|t| off(*t)).fold(0.0, f64::max);
    if !(SEEN..60.0).contains(&most) {
        return None;
    }
    // At an end the arc goes on turning as much as at the other node.
    let mirror = |t: Point| sub(mul(chord, 2.0 * dot(t, chord)), t);
    let (t0, t3) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => (a, to.0.filter(|t| off(*t) > SEEN).unwrap_or(mirror(a))),
        (None, Some(b)) => (from.1.filter(|t| off(*t) > SEEN).unwrap_or(mirror(b)), b),
        (None, None) => return None,
    };
    let (p1, p2, m, x) = cubic(seg, t0, mul(t3, -1.0));
    // A side stays a side (the stems of 612 between two serifs, of the B of
    // 605): its points do not go out half as much as the curve would.
    let line = line_error(seg);
    let out = |p: Point| {
        let v = sub(p, seg[0]);
        (v[0] * chord[1] - v[1] * chord[0]).abs()
    };
    let bulge = 0.75 * out(p1).max(out(p2));
    let long = dist(seg[0], seg[seg.len() - 1]);
    let side = seg.len() > 3 && (m > line.0 || x > line.1 || line.1 < 0.5 * bulge);
    let near = m <= cfg.tolerance && x <= cfg.max_deviation;
    // No handle past the other node.
    let near = near && dist(p1, seg[0]) <= long && dist(p2, seg[seg.len() - 1]) <= long;
    (near && !side).then_some((Piece::Cubic(p1, p2), m, x))
}

/// One rail through the kept rungs (step 3).
fn rail(
    pts: &[Point],
    keep: &[usize],
    cfg: &FitConfig,
    closed: bool,
) -> (SubPath, f64, f64, usize) {
    let mut tan = tangents(pts, keep, cfg.corner_angle);
    let n = keep.len();
    if closed && n >= 3 {
        // The last rung is the first one again: the rail goes on through it.
        let (tin, tout) = shared(tan[n - 1].0, tan[0].1, cfg.corner_angle);
        tan[0] = (tin, tout);
        tan[n - 1] = (tin, tout);
    }
    let mut nodes: Vec<Node> = keep.iter().map(|&i| Node::at(pts[i])).collect();
    let (mut sum, mut max, mut count) = (0.0, 0.0_f64, 0usize);
    for k in 0..keep.len().saturating_sub(1) {
        let seg = &pts[keep[k]..=keep[k + 1]];
        // The tangent leaving node k forward, and the one leaving node k+1
        // backwards.
        let t0 = tan[k].1;
        let t3 = tan[k + 1].0.map(|t| mul(t, -1.0));
        let fitted = piece(seg, cfg.tolerances(), t0, t3)
            .or_else(|| piece(seg, cfg.tolerances(), None, None))
            .or_else(|| best_piece(seg));
        let (mut pc, mut m, mut x) = fitted.unwrap_or((Piece::Line, 0.0, 0.0));
        if matches!(pc, Piece::Line) {
            if let Some(round) = rounded(seg, tan[k], tan[k + 1], cfg) {
                (pc, m, x) = round;
            }
        }
        if let Piece::Cubic(p1, p2) = pc {
            nodes[k].o = Some(p1);
            nodes[k + 1].i = Some(p2);
        }
        sum += m * seg.len() as f64;
        count += seg.len();
        max = max.max(x);
    }
    if closed && nodes.len() >= 3 {
        let last = nodes.pop().expect("node");
        nodes[0].i = last.i;
    }
    (
        SubPath {
            closed: closed && nodes.len() >= 2,
            nodes,
            extra: Map::new(),
        },
        sum,
        max,
        count,
    )
}

/// Steps 1–3 on the raw rails (one point per crossing on each).
pub fn fit_satin(a: &[Point], b: &[Point], cfg: &FitConfig) -> SatinFit {
    let (a, b) = sides(a, b);
    let (a, b) = (&a[..], &b[..]);
    let (first, last) = trim_ends(a, b);
    let (a, b) = (&a[first..=last], &b[first..=last]);
    let kept = clean(a, b, cfg.tolerance, cfg.fan_turn);
    let needles = [a.to_vec(), b.to_vec()];
    let mut a: Vec<Point> = kept.iter().map(|&i| a[i]).collect();
    let mut b: Vec<Point> = kept.iter().map(|&i| b[i]).collect();
    let widths: Vec<f64> = a.iter().zip(&b).map(|(p, q)| dist(*p, *q)).collect();
    let gap = 0.5 * crate::geom::median(&widths).unwrap_or(0.0);
    let (ra, rb) = (a.clone(), b.clone());
    pivots(&mut a, &rb, 0.4 * gap, cfg.fan_turn);
    pivots(&mut b, &ra, 0.4 * gap, cfg.fan_turn);
    sharp_corners(&mut a, &needles[0], cfg.tolerance, cfg.corner_angle, gap);
    sharp_corners(&mut b, &needles[1], cfg.tolerance, cfg.corner_angle, gap);
    let (mut a, mut b) = balanced(&a, &b);
    // Again on the middles: a corner penetration can fall between two.
    sharp_corners(&mut a, &needles[0], cfg.tolerance, cfg.corner_angle, gap);
    sharp_corners(&mut b, &needles[1], cfg.tolerance, cfg.corner_angle, gap);
    let (mut a, mut b, mut fixed) = square_bands(&a, &b, cfg);
    let seam = ring_seam(&a, &b, cfg.join);
    if let Some(k) = seam {
        // Step 9: the rungs from the seam on sew the start again; the
        // column ends on its first rung.
        a.truncate(k);
        b.truncate(k);
        fixed.truncate(k);
        a.push(a[0]);
        b.push(b[0]);
        fixed.push(fixed[0]);
    }
    let closed = seam.is_some();
    let (mut a, mut b, fixed) = paired_corners(&a, &b, &fixed, cfg);
    let mut keep = rungs(&a, &b, &fixed, cfg);
    drop_idle(&mut a, &mut b, &mut keep, cfg);
    let (pa, sa, xa, na) = rail(&a, &keep, cfg, closed);
    let (pb, sb, xb, nb) = rail(&b, &keep, cfg, closed);
    if closed && keep.len() >= 3 {
        keep.pop();
    }
    SatinFit {
        closed: closed && pa.closed,
        rungs: keep,
        mean: (sa + sb) / (na + nb).max(1) as f64,
        max: xa.max(xb),
        paths: [pa, pb],
        a,
        b,
    }
}

/// The rung where a column comes back onto its first one (step 9), if it
/// is a ring: a later rung within `join` of the first on both rails, after
/// the column has gone away from it by more than twice `join` (a short
/// column whose two cuts are close is not a ring). The nearest such rung
/// among the last ones; the rungs from it on are left out.
fn ring_seam(a: &[Point], b: &[Point], join: f64) -> Option<usize> {
    let n = a.len();
    if n < 4 {
        return None;
    }
    let mid = |k: usize| mul(add(a[k], b[k]), 0.5);
    let m0 = mid(0);
    // Farthest the column goes from its first rung.
    let (far, reach) = (0..n)
        .map(|k| (k, dist(mid(k), m0)))
        .fold((0, 0.0_f64), |x, y| if y.1 > x.1 { y } else { x });
    if reach <= 2.0 * join {
        return None;
    }
    let mut best: Option<(f64, usize)> = None;
    for k in far + 1..n {
        let d = dist(a[k], a[0]).max(dist(b[k], b[0]));
        if d <= join && best.is_none_or(|x| d < x.0) {
            best = Some((d, k));
        }
    }
    best.map(|x| x.1)
}
