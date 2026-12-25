//! Clean outlines (CONTRATTO.md §2.4, M3B): the outline of a region rests on
//! the penetrations along its edge, not on the cells of the grid. Corners
//! are sharp nodes where the straight sides meet, sides are straight lines
//! or cubic Béziers.
//!
//! The thresholds were set on the boards of 15/12; lengths in mm, angles in
//! degrees.

use std::collections::{BTreeMap, BTreeSet};

use nsd_rec_model::{Node, OutlineConfig, Point, Region, Stitches, SubPath};
use serde_json::Map;

use crate::geom::{dist, douglas_peucker, length, point_polyline, point_segment, strays};

/// A closed outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub path: SubPath,
    /// Which nodes of the path are corners.
    pub corners: Vec<bool>,
}

impl Outline {
    /// The curve, sampled (closed: the first point comes back at the end).
    pub fn sampled(&self) -> Vec<Point> {
        let nodes = &self.path.nodes;
        let n = nodes.len();
        let mut out = vec![nodes[0].p];
        for k in 0..n {
            let (a, b) = (&nodes[k], &nodes[(k + 1) % n]);
            match (a.o, b.i) {
                (Some(o), Some(i)) => {
                    out.extend((1..=16).map(|u| bezier(&[a.p, o, i, b.p], f64::from(u) / 16.0)));
                }
                _ => out.push(b.p),
            }
        }
        out
    }
}

/// The outline of a region and its holes; a hole too small to have
/// penetrations around it is left out.
pub fn region_outlines(
    st: &Stitches,
    region: &Region,
    fill: bool,
    c: &OutlineConfig,
) -> Vec<Outline> {
    let needles = Needles::new(
        region
            .records
            .iter()
            .flat_map(|r| r.0..=r.1)
            .filter(|&i| st.records[i].command.is_penetration())
            .map(|i| [st.records[i].x, st.records[i].y]),
        c.reach,
    );
    std::iter::once(&region.outline)
        .chain(&region.holes)
        .filter_map(|ring| {
            (fill && region.rows)
                .then(|| small(ring, &needles, c))
                .flatten()
                .or_else(|| outline(ring, &needles, fill, c))
        })
        .collect()
}

/// The outline of a small tatami: at 3 mm the tolerances of a fill are as wide
/// as the points of a star. The edge of its rows, its corners on the nearest
/// penetration.
fn small(ring: &[Point], needles: &Needles, c: &OutlineConfig) -> Option<Outline> {
    let mut s = ring.to_vec();
    s.push(ring[0]);
    if length(&s) > c.small_ring {
        return None;
    }
    // Round from the point farthest from the middle: it is a corner, if any is.
    let n = ring.len() as f64;
    let middle = [0, 1].map(|d| ring.iter().map(|p| p[d]).sum::<f64>() / n);
    let far =
        (0..ring.len()).max_by(|&a, &b| dist(ring[a], middle).total_cmp(&dist(ring[b], middle)))?;
    let mut s: Vec<Point> = ring[far..].iter().chain(&ring[..=far]).copied().collect();
    s = (douglas_peucker(&s, c.small_tolerance).iter())
        .map(|&i| s[i])
        .collect();
    s.pop();
    for p in &mut s {
        // The rows are drawn as wide as their spacing.
        if let Some(q) = needles.nearest(*p).filter(|q| dist(*p, *q) <= 0.15) {
            *p = q;
        }
    }
    s.dedup();
    if s.len() > 1 && s.first() == s.last() {
        s.pop();
    }
    // The row that ends a point is as long as a stitch: the point is where the
    // two sides meet, not far from it.
    const END: f64 = 0.55;
    let mut k = 0;
    while s.len() > 4 && k < s.len() {
        let m = s.len();
        let [a, p, q, b] = [k + m - 1, k, k + 1, k + 2].map(|i| s[i % m]);
        let (u, v, w) = (unit(a, p), unit(p, q), unit(q, b));
        let same = angle(u, v) * angle(v, w) > 0.0 && angle(u, v).abs() + angle(v, w).abs() > 90.0;
        if same && dist(p, q) <= END {
            let middle = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let met = crossing((p, u), (q, w)).filter(|x| dist(*x, middle) <= END);
            s[k] = met.unwrap_or(middle);
            s.remove((k + 1) % m);
        }
        k += 1;
    }
    if s.len() < 3 {
        return None;
    }
    let m = s.len();
    let turns: Vec<f64> = (0..m)
        .map(|k| {
            let (a, b) = (s[(k + m - 1) % m], s[(k + 1) % m]);
            angle(unit(a, s[k]), unit(s[k], b))
        })
        .collect();
    // Gentle turns one after the other, all the same way, are a curve.
    let gentle = |k: usize| turns[k].abs() < c.corner;
    let sharp = |p: Point| {
        s.iter().position(|q| dist(*q, p) < 1e-3).is_some_and(|k| {
            // Three at least.
            let round = |by: [usize; 2]| {
                by.iter().all(|n| {
                    let n = (k + n) % m;
                    gentle(n) && turns[n] * turns[k] > 0.0
                })
            };
            !(gentle(k) && (round([1, 2]) || round([m - 1, 1]) || round([m - 2, m - 1])))
        })
    };
    let path = smooth_between(&s, true, c.small_tolerance, |_, b, _| sharp(b));
    let corners = path.nodes.iter().map(|x| sharp(x.p)).collect();
    Some(Outline { path, corners })
}

/// Penetrations by square of `reach`, to find the nearest one.
struct Needles {
    reach: f64,
    squares: BTreeMap<(i64, i64), Vec<Point>>,
}

impl Needles {
    fn square(p: Point, reach: f64) -> (i64, i64) {
        let k = |v: f64| libm::floor(v / reach) as i64;
        (k(p[0]), k(p[1]))
    }

    fn new(points: impl Iterator<Item = Point>, reach: f64) -> Needles {
        let mut squares: BTreeMap<(i64, i64), Vec<Point>> = BTreeMap::new();
        for p in points {
            squares
                .entry(Needles::square(p, reach))
                .or_default()
                .push(p);
        }
        Needles { reach, squares }
    }

    fn nearest(&self, p: Point) -> Option<Point> {
        let (x, y) = Needles::square(p, self.reach);
        let around = (y - 1..=y + 1).flat_map(|v| (x - 1..=x + 1).map(move |u| (u, v)));
        let mut best: Option<(f64, Point)> = None;
        for q in around.filter_map(|k| self.squares.get(&k)).flatten() {
            let d = dist(p, *q);
            if d <= self.reach && best.is_none_or(|b| d < b.0) {
                best = Some((d, *q));
            }
        }
        best.map(|b| b.1)
    }
}

fn unit(a: Point, b: Point) -> Point {
    let d = dist(a, b);
    if d == 0.0 {
        return [0.0, 0.0];
    }
    [(b[0] - a[0]) / d, (b[1] - a[1]) / d]
}

fn back(u: Point) -> Point {
    [-u[0], -u[1]]
}

/// Signed angle from `u` to `v`.
fn angle(u: Point, v: Point) -> f64 {
    libm::atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]).to_degrees()
}

/// Signed distance of `p` from the line through `a` in direction `u`.
fn aside(p: Point, a: Point, u: Point) -> f64 {
    (p[1] - a[1]) * u[0] - (p[0] - a[0]) * u[1]
}

/// A line: a point and a direction.
type Line = (Point, Point);

fn crossing(a: Line, b: Line) -> Option<Point> {
    let det = a.1[0] * b.1[1] - a.1[1] * b.1[0];
    if det.abs() < 1e-9 {
        return None;
    }
    let s = ((b.0[0] - a.0[0]) * b.1[1] - (b.0[1] - a.0[1]) * b.1[0]) / det;
    Some([a.0[0] + s * a.1[0], a.0[1] + s * a.1[1]])
}

/// Point at `w` mm along a polyline (its end if shorter).
fn along(s: &[Point], w: f64) -> Point {
    let mut left = w;
    for e in s.windows(2) {
        let d = dist(e[0], e[1]);
        if d > 0.0 && left <= d {
            let t = left / d;
            return [
                e[0][0] + (e[1][0] - e[0][0]) * t,
                e[0][1] + (e[1][1] - e[0][1]) * t,
            ];
        }
        left -= d;
    }
    s[s.len() - 1]
}

fn reversed(s: &[Point]) -> Vec<Point> {
    s.iter().rev().copied().collect()
}

/// The penetrations along a painted ring, in order.
fn snap(ring: &[Point], needles: &Needles) -> Vec<Point> {
    let n = ring.len();
    let mut out: Vec<Point> = Vec::new();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let m = (libm::round(dist(a, b) / 0.1) as u32).max(1);
        for t in 0..m {
            let t = f64::from(t) / f64::from(m);
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if let Some(q) = needles.nearest(p) {
                if out.last() != Some(&q) {
                    out.push(q);
                }
            }
        }
    }
    while out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    // There and back to the same penetration.
    let mut i = 0;
    while out.len() > 3 && i < out.len() {
        let n = out.len();
        if out[(i + n - 1) % n] == out[(i + 1) % n] {
            let j = (i + 1) % n;
            out.remove(i.max(j));
            out.remove(i.min(j));
            i = i.saturating_sub(2);
        } else {
            i += 1;
        }
    }
    out
}

/// The penetrations of a ring, closed.
struct Ring {
    p: Vec<Point>,
    /// Arc length at every point.
    at: Vec<f64>,
    perimeter: f64,
    /// Length on which a turn is measured: 1 mm, less on a small ring.
    w: f64,
    /// The edge of a fill: its rows may miss a corner by more than 1 mm.
    fill: bool,
    c: OutlineConfig,
}

impl Ring {
    fn new(p: Vec<Point>, fill: bool, c: OutlineConfig) -> Ring {
        let mut at = Vec::with_capacity(p.len());
        let mut sum = 0.0;
        for (i, q) in p.iter().enumerate() {
            if i > 0 {
                sum += dist(p[i - 1], *q);
            }
            at.push(sum);
        }
        let perimeter = sum + dist(p[p.len() - 1], p[0]);
        Ring {
            w: (perimeter / 14.0).clamp(0.4, 1.0),
            p,
            at,
            perimeter,
            fill,
            c,
        }
    }

    fn len(&self) -> usize {
        self.p.len()
    }

    /// The points met from `i` on, up to `w` mm.
    fn from(&self, i: usize, forward: bool, w: f64) -> Vec<Point> {
        let n = self.len();
        let mut out = vec![self.p[i]];
        let mut sum = 0.0;
        for k in 1..=n {
            let j = if forward { i + k } else { i + n - k % n } % n;
            sum += dist(out[out.len() - 1], self.p[j]);
            out.push(self.p[j]);
            if sum >= w {
                break;
            }
        }
        out
    }

    fn walk(&self, i: usize, forward: bool, w: f64) -> Point {
        along(&self.from(i, forward, w), w)
    }

    fn turn(&self, i: usize, w: f64) -> f64 {
        let p = self.p[i];
        let (a, b) = (self.walk(i, false, w), self.walk(i, true, w));
        angle([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]])
    }

    fn gap(&self, i: usize, j: usize) -> f64 {
        let d = (self.at[i] - self.at[j]).abs();
        d.min(self.perimeter - d)
    }

    /// The corners, in order along the ring. With a point: the corner is there,
    /// the rows of the fill missed it.
    fn corners(&self) -> Vec<(usize, Option<Point>)> {
        let w = self.w;
        let mut bends: Vec<(usize, f64, f64)> = (0..self.len())
            .map(|i| (i, self.turn(i, w).abs()))
            .filter(|b| b.1 >= self.c.bend)
            .map(|(i, t)| (i, t, self.turn(i, w / 2.0).abs()))
            .collect();
        // The sharpest first; next to it the others are the same corner.
        bends.sort_by(|a, b| (b.1 + b.2).total_cmp(&(a.1 + a.2)).then(a.0.cmp(&b.0)));
        let mut out: Vec<(usize, f64, Option<Point>)> = Vec::new();
        for (i, turn, half) in bends {
            let sharp = half >= 0.75 * turn;
            // Two corners that close: the narrow end of a column.
            let same = out.iter().any(|&(j, ..)| {
                let gap = self.gap(i, j);
                gap < w && (gap < 0.6 * w || !sharp || half < self.c.corner)
            });
            if same {
                continue;
            }
            let ends = || self.turn(i, 2.0 * w).abs() <= 1.2 * turn;
            let corner = turn >= self.c.corner
                || self.missing(i, 1.0).is_some()
                || turn >= 50.0 && half >= turn && ends()
                // A gentle one: next to a straight side, and no curve.
                || sharp && ends() && [true, false].iter().any(|&f| {
                    lead(&self.from(i, f, self.perimeter.min(50.0)), self.c.side) > 0
                });
            if corner {
                out.push((i, turn, None));
            } else if let Some(x) = self.missing(i, 2.0).filter(|_| self.fill) {
                // Found from both ends of the cut.
                if !out.iter().any(|c| c.2.is_some_and(|y| dist(x, y) < 0.5)) {
                    out.push((i, self.c.corner, Some(x)));
                }
            }
        }
        // One gentle bend alone on a ring is a curve.
        if let [(_, turn, _)] = out[..] {
            if turn < self.c.corner {
                out.clear();
            }
        }
        let mut out: Vec<_> = out.into_iter().map(|c| (c.0, c.2)).collect();
        out.sort_by_key(|c| c.0);
        out
    }

    /// Two straight sides that would meet here, with no penetration on an arc
    /// between them: the corner the original program cut short.
    fn missing(&self, i: usize, from: f64) -> Option<Point> {
        let to = from + 2.0;
        if self.turn(i, to).abs() < self.c.corner {
            return None;
        }
        let mut lines: Vec<Line> = Vec::new();
        for forward in [false, true] {
            let (a, b) = (self.walk(i, forward, from), self.walk(i, forward, to));
            let side = self.from(i, forward, to);
            let mut sum = 0.0;
            for e in side.windows(2) {
                sum += dist(e[0], e[1]);
                if (from..=to).contains(&sum) && point_segment(e[1], a, b).0 > 0.12 {
                    return None;
                }
            }
            lines.push((a, unit(a, b)));
        }
        let x = crossing(lines[0], lines[1])?;
        let off = |p: Point| {
            lines
                .iter()
                .map(|l| aside(p, l.0, l.1).abs())
                .fold(f64::INFINITY, f64::min)
        };
        let near = self.p.iter().filter(|p| dist(**p, x) < 2.0);
        let arc = near.filter(|p| off(**p) > 0.08).count();
        (dist(x, self.p[i]) <= from && arc <= 1).then_some(x)
    }
}

/// Deviations from the chord of `s`: the greatest, and the mean of the middle
/// third, which tells a gentle curve from an uneven straight line.
fn bow(s: &[Point]) -> (f64, f64) {
    let u = unit(s[0], s[s.len() - 1]);
    let z: Vec<f64> = s.iter().map(|p| aside(*p, s[0], u)).collect();
    let k = z.len() / 3;
    let middle = &z[k..z.len() - k];
    (
        z.iter().fold(0.0, |m, v| f64::max(m, v.abs())),
        (middle.iter().sum::<f64>() / middle.len() as f64).abs(),
    )
}

/// How many points from the start are on a straight part (0: none).
fn lead(s: &[Point], side: f64) -> usize {
    let mut best = 0;
    for k in 3..s.len().saturating_sub(2) {
        if dist(s[0], s[k]) < side {
            continue;
        }
        let (max, mean) = bow(&s[..=k]);
        if max > 0.3 {
            break;
        }
        if max <= 0.12 && mean <= 0.05 {
            best = k;
        }
    }
    best
}

/// The line of a straight side, from the points away from its corners.
fn straight(s: &[Point], cut: [f64; 2]) -> Option<Line> {
    let (first, last) = (s[0], s[s.len() - 1]);
    if dist(first, last) < 0.3 {
        return None;
    }
    let far = |p: &&Point| dist(**p, first) > cut[0] && dist(**p, last) > cut[1];
    let m: Vec<Point> = s.iter().filter(far).copied().collect();
    if m.len() < 4 {
        let near = s.iter().all(|p| point_segment(*p, first, last).0 <= 0.15);
        return near.then(|| (first, unit(first, last)));
    }
    let n = m.len() as f64;
    let o = [
        m.iter().map(|p| p[0]).sum::<f64>() / n,
        m.iter().map(|p| p[1]).sum::<f64>() / n,
    ];
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in &m {
        let (x, y) = (p[0] - o[0], p[1] - o[1]);
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let a = libm::atan2(2.0 * xy, xx - yy) / 2.0;
    let u = [libm::cos(a), libm::sin(a)];
    let z: Vec<f64> = m.iter().map(|p| aside(*p, o, u)).collect();
    let mut e: Vec<f64> = z.iter().map(|v| v.abs()).collect();
    e.sort_by(f64::total_cmp);
    let most = e[libm::round((e.len() - 1) as f64 * 0.9) as usize];
    // A long side may drift: 1.5 mm in 100.
    let drift = 0.015 * dist(first, last);
    let allowed = if m.len() < 40 { 0.15 } else { 0.2 };
    let ends = if cut[0].max(cut[1]) > 1.0 {
        f64::max(0.8, 0.07 * dist(first, last))
    } else {
        0.8
    };
    if most > drift.max(allowed)
        || e[e.len() - 1] > 0.5
        || s.iter().any(|p| aside(*p, o, u).abs() > ends)
    {
        return None;
    }
    let k = z.len() / 3;
    if k >= 2 {
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let ends = (mean(&z[..k]) + mean(&z[z.len() - k..])) / 2.0;
        if (mean(&z[k..z.len() - k]) - ends).abs() > f64::max(0.08, 0.6 * drift) {
            return None;
        }
    }
    Some((o, u))
}

/// A piece of outline between two points: straight, or with two handles.
type Piece = (Point, Option<(Point, Point)>, Point);

fn bezier(c: &[Point; 4], u: f64) -> Point {
    let v = 1.0 - u;
    let w = [v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u];
    let at = |k: usize| (0..4).map(|i| w[i] * c[i][k]).sum();
    [at(0), at(1)]
}

/// The cubic with the given tangents that runs closest to the points, and its
/// greatest distance from them, at the points and between them; and whether it
/// strays between them more than at them. No handle is longer than the chord.
fn cubic(s: &[Point], t0: Point, t3: Point) -> (f64, [Point; 4], bool) {
    let (p0, p3) = (s[0], s[s.len() - 1]);
    let total = length(s);
    let chord = dist(p0, p3);
    let mut sum = 0.0;
    let mut u: Vec<f64> = vec![0.0];
    for e in s.windows(2) {
        sum += dist(e[0], e[1]);
        u.push(sum / total);
    }
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1];
    let mut best: Option<(f64, [Point; 4], bool)> = None;
    for _ in 0..6 {
        let (mut a11, mut a12, mut a22, mut x1, mut x2) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (p, &u) in s.iter().zip(&u) {
            let v = 1.0 - u;
            let (b0, b1) = (v * v * v, 3.0 * v * v * u);
            let (b2, b3) = (3.0 * v * u * u, u * u * u);
            let r = [
                p[0] - (b0 + b1) * p0[0] - (b2 + b3) * p3[0],
                p[1] - (b0 + b1) * p0[1] - (b2 + b3) * p3[1],
            ];
            a11 += b1 * b1;
            a12 += b1 * b2 * dot(t0, t3);
            a22 += b2 * b2;
            x1 += b1 * dot(t0, r);
            x2 += b2 * dot(t3, r);
        }
        let det = a11 * a22 - a12 * a12;
        let mut h = [total / 3.0; 2];
        if det.abs() > 1e-12 {
            let g = [(x1 * a22 - x2 * a12) / det, (x2 * a11 - x1 * a12) / det];
            if g.iter().all(|v| (0.05 * total..=1.2 * total).contains(v)) {
                h = g;
            }
        }
        let h = h.map(|v| v.min(chord));
        let c = [
            p0,
            [p0[0] + h[0] * t0[0], p0[1] + h[0] * t0[1]],
            [p3[0] + h[1] * t3[0], p3[1] + h[1] * t3[1]],
            p3,
        ];
        let line: Vec<Point> = (0..=64).map(|k| bezier(&c, f64::from(k) / 64.0)).collect();
        let at = (s.iter())
            .map(|p| point_polyline(*p, &line).0)
            .fold(0.0, f64::max);
        let between = strays(&line, s);
        let off = at.max(between);
        if best.is_none_or(|b| off < b.0) {
            best = Some((off, c, between > at));
        }
        // Again, every point at the place of the curve nearest to it.
        let last = s.len() - 1;
        for (i, p) in s.iter().enumerate().take(last).skip(1) {
            let mut near = (f64::INFINITY, 0);
            for (k, q) in line.iter().enumerate() {
                let d = dist(*p, *q);
                if d < near.0 {
                    near = (d, k);
                }
            }
            u[i] = near.1 as f64 / 64.0;
        }
    }
    best.expect("six rounds")
}

/// Tangent at the start, from two chords: the difference takes away the turn
/// of the curve along them.
fn tangent(s: &[Point]) -> Point {
    let w = (length(s) / 2.0).min(1.2);
    let (a, b) = (unit(s[0], along(s, w)), unit(s[0], along(s, 2.0 * w)));
    unit([0.0, 0.0], [2.0 * a[0] - b[0], 2.0 * a[1] - b[1]])
}

/// Curves through `s`, leaving its ends in the directions `t0` and `t3`.
fn curves(s: &[Point], t0: Point, t3: Point, tol: f64, depth: u32, out: &mut Vec<Piece>) {
    let (a, b) = (s[0], s[s.len() - 1]);
    let d = unit(a, b);
    let flat = angle(t0, d).abs() < 15.0 && angle(back(t3), d).abs() < 15.0;
    if flat && s.iter().all(|p| point_segment(*p, a, b).0 <= tol) {
        out.push((a, None, b));
        return;
    }
    if s.len() < 4 {
        // Few points: the curve of the sides' tangents.
        let turn = angle(t0, back(t3)).abs();
        let h = dist(a, b) * (0.33 + 0.06 * (turn / 90.0).min(1.0));
        let handle = |p: Point, t: Point| [p[0] + h * t[0], p[1] + h * t[1]];
        let c = [a, handle(a, t0), handle(b, t3), b];
        let line: Vec<Point> = (0..=64).map(|k| bezier(&c, f64::from(k) / 64.0)).collect();
        if strays(&line, s) <= tol {
            out.push((a, Some((c[1], c[2])), b));
        } else {
            // Few points far apart: the line they make.
            out.extend(s.windows(2).map(|w| (w[0], None, w[1])));
        }
        return;
    }
    let (off, c, out_between) = cubic(s, t0, t3);
    if off <= tol {
        out.push((a, Some((c[1], c[2])), b));
        return;
    }
    if depth > 6 || s.len() < 6 {
        if !out_between {
            out.push((a, Some((c[1], c[2])), b));
            return;
        }
        out.extend(s.windows(2).map(|w| (w[0], None, w[1])));
        return;
    }
    let half = length(s) / 2.0;
    let mut sum = 0.0;
    let mut k = 1;
    for (i, e) in s.windows(2).enumerate() {
        sum += dist(e[0], e[1]);
        if sum >= half {
            k = i + 1;
            break;
        }
    }
    let k = k.clamp(2, s.len() - 3);
    let w = (half / 2.0).min(1.2);
    let t = unit(along(&reversed(&s[..=k]), w), along(&s[k..], w));
    curves(&s[..=k], t0, back(t), tol, depth + 1, out);
    curves(&s[k..], t, t3, tol, depth + 1, out);
}

/// Like [`curves`], with the long straight parts kept straight.
fn side(s: &[Point], t0: Point, t3: Point, [tol, long]: [f64; 2], out: &mut Vec<Piece>) {
    let n = s.len();
    let mut best: Option<(usize, usize)> = None;
    if length(s) > long {
        let mut i = 0;
        while i + 3 < n {
            let mut end = None;
            for k in i + 3..n {
                if dist(s[i], s[k]) < long {
                    continue;
                }
                let (max, mean) = bow(&s[i..=k]);
                if max > 0.25 {
                    break;
                }
                if max <= 0.15 && mean <= 0.05 {
                    end = Some(k);
                }
            }
            let longer = |k: usize| best.is_none_or(|(a, b)| dist(s[i], s[k]) > dist(s[a], s[b]));
            if let Some(k) = end.filter(|&k| longer(k)) {
                best = Some((i, k));
            }
            i += end.map_or(1, |k| ((k - i) / 4).max(1));
        }
    }
    let Some((a, b)) = best else {
        curves(s, t0, t3, tol, 0, out);
        return;
    };
    let t = unit(s[a], s[b]);
    if a > 0 {
        side(&s[..=a], t0, back(t), [tol, long], out);
    }
    out.push((s[a], None, s[b]));
    if b + 1 < n {
        side(&s[b..], t, t3, [tol, long], out);
    }
}

/// A drawn line as curves, its corners kept: where it turns by at least
/// `corner` degrees.
pub fn smooth_line(line: &[Point], closed: bool, tol: f64, corner: f64) -> SubPath {
    let line: Vec<Point> = (douglas_peucker(line, 0.02).iter())
        .map(|&i| line[i])
        .collect();
    smooth_between(&line, closed, tol, |a, b, c| {
        angle(unit(a, b), unit(b, c)).abs() >= corner
    })
}

/// The same, with the corners where `sharp` says: the point before, the point
/// and the one after.
pub fn smooth_between(
    line: &[Point],
    closed: bool,
    tol: f64,
    sharp: impl Fn(Point, Point, Point) -> bool,
) -> SubPath {
    let mut s = line.to_vec();
    if closed && s.first() != s.last() {
        s.push(s[0]);
    }
    let end = s.len() - 1;
    let seam = closed && end > 2 && !sharp(s[end - 1], s[0], s[1]);
    let mut cuts = vec![0];
    cuts.extend((1..end).filter(|&i| sharp(s[i - 1], s[i], s[i + 1])));
    cuts.push(end);
    let mut pieces: Vec<Piece> = Vec::new();
    for w in cuts.windows(2) {
        let part = &s[w[0]..=w[1]];
        let rev = reversed(part);
        let round = unit(s[end - 1], s[1.min(end)]);
        let t0 = if seam && w[0] == 0 {
            round
        } else {
            tangent(part)
        };
        let t3 = if seam && w[1] == end {
            back(round)
        } else {
            tangent(&rev)
        };
        if part.len() == 2 {
            pieces.push((part[0], None, part[1]));
        } else {
            curves(part, t0, t3, tol, 0, &mut pieces);
        }
    }
    let r4 = |p: Point| p.map(|v| (v * 1e4).round() / 1e4);
    let mut nodes: Vec<Node> = vec![Node::at(r4(pieces[0].0))];
    for (_, handles, b) in &pieces {
        let mut n = Node::at(r4(*b));
        if let Some((o, i)) = handles {
            nodes.last_mut().expect("a node").o = Some(r4(*o));
            n.i = Some(r4(*i));
        }
        nodes.push(n);
    }
    if closed && nodes.len() > 2 {
        let last = nodes.pop().expect("a node");
        nodes[0].i = last.i;
    }
    SubPath {
        closed,
        nodes,
        extra: Map::new(),
    }
}

fn outline(ring: &[Point], needles: &Needles, fill: bool, c: &OutlineConfig) -> Option<Outline> {
    let tol = if fill { c.fill_tolerance } else { c.tolerance };
    let points = snap(ring, needles);
    let distinct: BTreeSet<[u64; 2]> = points.iter().map(|p| p.map(f64::to_bits)).collect();
    if distinct.len() < 3 {
        return None;
    }
    let r = Ring::new(points, fill, *c);
    let corners = r.corners();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut sharp: Vec<Point> = Vec::new();
    if corners.is_empty() {
        let t = unit(r.walk(0, false, 1.0), r.walk(0, true, 1.0));
        let mut s = r.p.clone();
        s.push(r.p[0]);
        side(&s, t, back(t), [tol, c.side_in_curve], &mut pieces);
    } else {
        let n = corners.len();
        let sides: Vec<Vec<Point>> = (0..n)
            .map(|k| {
                let (a, from) = corners[k];
                let (mut b, to) = corners[(k + 1) % n];
                if b <= a {
                    b += r.len();
                }
                let mut s: Vec<Point> = (a..=b).map(|i| r.p[i % r.len()]).collect();
                let last = s.len() - 1;
                s[0] = from.unwrap_or(s[0]);
                s[last] = to.unwrap_or(s[last]);
                s
            })
            .collect();
        let cut = |k: usize| {
            let tip = r.turn(corners[k].0, 4.0 * r.w).abs() >= c.tip;
            if tip {
                2.0 * r.w
            } else {
                0.6 * r.w
            }
        };
        let lines: Vec<Option<Line>> = (sides.iter().enumerate())
            .map(|(k, s)| straight(s, [cut(k), cut((k + 1) % n)]))
            .collect();
        // The line of a side next to a corner.
        let next_to = |s: &[Point], l: Option<Line>| {
            l.or_else(|| {
                (length(s) >= 2.0 * r.w).then(|| {
                    let (a, b) = (along(s, 0.6 * r.w), along(s, 1.6 * r.w));
                    (a, unit(a, b))
                })
            })
        };
        for k in 0..n {
            let j = (k + n - 1) % n;
            let p = sides[k][0];
            let before = next_to(&reversed(&sides[j]), lines[j]);
            let after = next_to(&sides[k], lines[k]);
            // A rounded tip is rebuilt further, between two straight sides.
            let both = lines[j].is_some() && lines[k].is_some();
            let reach = if both { r.w.max(cut(k)) } else { r.w };
            let met = before
                .zip(after)
                .and_then(|(a, b)| crossing(a, b))
                .filter(|x| dist(*x, p) <= reach);
            let on_line = || {
                let (o, u) = lines[k].or(lines[j])?;
                let w = (p[0] - o[0]) * u[0] + (p[1] - o[1]) * u[1];
                Some([o[0] + w * u[0], o[1] + w * u[1]]).filter(|x| dist(*x, p) <= 0.2)
            };
            sharp.push(met.or_else(on_line).unwrap_or(p));
        }
        for (k, s) in sides.iter().enumerate() {
            let (a, b) = (sharp[k], sharp[(k + 1) % n]);
            if lines[k].is_some() {
                pieces.push((a, None, b));
                continue;
            }
            // The points around a rebuilt corner are not of the side.
            let (first, last) = (s[0], s[s.len() - 1]);
            let near = |x: Point, p: Point| (0.6 * r.w).min(1.5 * dist(x, p));
            let (ca, cb) = (near(a, first), near(b, last));
            let mut t = vec![a];
            let inner = &s[1..s.len() - 1];
            let far = |p: &&Point| dist(**p, first) > ca && dist(**p, last) > cb;
            t.extend(inner.iter().filter(far));
            t.push(b);
            let end = t.len() - 1;
            let rev = reversed(&t);
            let (mut f, mut g) = (lead(&t, c.side), end - lead(&rev, c.side));
            if g < f {
                (f, g) = (0, end);
            }
            let t0 = if f > 0 { unit(t[0], t[f]) } else { tangent(&t) };
            let t3 = if g < end {
                unit(t[end], t[g])
            } else {
                tangent(&rev)
            };
            if f > 0 {
                pieces.push((t[0], None, t[f]));
            }
            if g > f {
                side(&t[f..=g], t0, t3, [tol, c.side_in_curve], &mut pieces);
            }
            if g < end {
                pieces.push((t[g], None, t[end]));
            }
        }
    }
    pieces.retain(|p| p.1.is_some() || dist(p.0, p.2) > 0.0);
    if pieces.len() < 2 {
        return None;
    }
    let n = pieces.len();
    let nodes: Vec<Node> = (0..n)
        .map(|k| {
            let mut node = Node::at(pieces[k].0);
            node.o = pieces[k].1.map(|h| h.0);
            node.i = pieces[(k + n - 1) % n].1.map(|h| h.1);
            node
        })
        .collect();
    let found = Outline {
        corners: nodes.iter().map(|x| sharp.contains(&x.p)).collect(),
        path: SubPath {
            closed: true,
            nodes,
            extra: Map::new(),
        },
    };
    // With no corner, within the tolerance of a circle it is a circle: four
    // nodes on the quadrants, as one draws it (503, 505).
    if corners.is_empty() {
        if let Some(circle) = circle(&found.sampled(), tol) {
            return Some(circle);
        }
    }
    Some(found)
}

/// The circle through `points` (least squares), if none is farther than
/// `tol` from it: four nodes on the quadrants, in the same turn.
pub fn circle(points: &[Point], tol: f64) -> Option<Outline> {
    let n = points.len() as f64;
    if n < 8.0 {
        return None;
    }
    let (mx, my) = (
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    );
    let (mut suu, mut svv, mut suv, mut suuu, mut svvv, mut suvv, mut svuu) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (u, v) = (p[0] - mx, p[1] - my);
        suu += u * u;
        svv += v * v;
        suv += u * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    let det = suu * svv - suv * suv;
    if det.abs() < 1e-9 {
        return None;
    }
    let (bu, bv) = (0.5 * (suuu + suvv), 0.5 * (svvv + svuu));
    let uc = (bu * svv - bv * suv) / det;
    let vc = (bv * suu - bu * suv) / det;
    let c = [mx + uc, my + vc];
    let r = libm::sqrt(uc * uc + vc * vc + (suu + svv) / n);
    if points.iter().any(|p| (dist(*p, c) - r).abs() > tol) {
        return None;
    }
    // The turn of the ring, from its signed area.
    let area: f64 = points
        .windows(2)
        .map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1])
        .sum();
    let turn = if area >= 0.0 { 1.0 } else { -1.0 };
    let k = 0.552_284_749_830_793_6 * r;
    let nodes: Vec<Node> = (0..4)
        .map(|q| {
            let a = turn * f64::from(q) * core::f64::consts::FRAC_PI_2;
            let (s, co) = (libm::sin(a), libm::cos(a));
            let p = [c[0] + r * co, c[1] + r * s];
            let t = [-s * turn * k, co * turn * k];
            let mut node = Node::at(p);
            node.o = Some([p[0] + t[0], p[1] + t[1]]);
            node.i = Some([p[0] - t[0], p[1] - t[1]]);
            node
        })
        .collect();
    Some(Outline {
        corners: vec![false; 4],
        path: SubPath {
            closed: true,
            nodes,
            extra: Map::new(),
        },
    })
}
