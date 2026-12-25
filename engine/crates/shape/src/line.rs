//! A running line as curves with the fewest nodes (CONTRATTO.md §2.4, M5): its
//! corners stay, its straight stretches are straight, the rest are cubics, and
//! no needle of the original is farther from it than the tolerance.

use nsd_rec_model::{Node, Point, SubPath};
use serde_json::Map;

use crate::geom::{dist, point_polyline, point_segment, strays, turn};

/// `shape.bezierTolerance` as the greatest distance, `shape.cornerAngle`,
/// `shape.sharpAngle`.
#[derive(Debug, Clone, Copy)]
pub struct LineConfig {
    pub tolerance: f64,
    pub corner: f64,
    pub sharp: f64,
}

/// Points of a curve looked at.
const SAMPLES: usize = 32;
/// Nodes tried after the last that fitted before giving up.
const TRIES: usize = 4;
/// Points looked at on each side for a tangent, and this far at most, mm.
const NEAR: usize = 3;
const REACH: f64 = 4.0;

/// A piece from one point to another: straight, or with two handles.
type Handles = Option<(Point, Point)>;

fn unit(a: Point, b: Point) -> Point {
    let l = dist(a, b).max(1e-12);
    [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn signed(a: Point, b: Point, c: Point) -> f64 {
    let (u, v) = (unit(a, b), unit(b, c));
    if u[0] * v[1] - u[1] * v[0] < 0.0 {
        -turn(a, b, c)
    } else {
        turn(a, b, c)
    }
}

/// Where the line has a corner: it turns by `sharp`, or by `corner` without
/// going on turning the same way at the points beside it (a tight curve does).
fn corners(p: &[Point], closed: bool, c: &LineConfig) -> Vec<bool> {
    let n = p.len();
    let at = |i: i64| -> f64 {
        let m = n as i64 - 1;
        let k = |i: i64| -> Option<usize> {
            if closed {
                Some(i.rem_euclid(m) as usize)
            } else {
                (0..=m).contains(&i).then_some(i as usize)
            }
        };
        match (k(i - 1), k(i), k(i + 1)) {
            (Some(a), Some(b), Some(d)) => signed(p[a], p[b], p[d]),
            _ => 0.0,
        }
    };
    (0..n as i64)
        .map(|i| {
            let t = at(i);
            let goes_on = [at(i - 1), at(i + 1)]
                .iter()
                .any(|v| v * t > 0.0 && v.abs() >= t.abs() / 2.0 && v.abs() < c.sharp);
            t.abs() >= c.sharp || (t.abs() >= c.corner && !goes_on)
        })
        .collect()
}

/// The direction of the line at `i`, between the points `lo` and `hi`: from a
/// parabola through the points near it, by the length of the line.
fn tangent(p: &[Point], i: usize, [lo, hi]: [usize; 2]) -> Point {
    let (mut a, mut b) = (i, i);
    let (mut back, mut on) = (0.0, 0.0);
    let mut at = vec![(0.0, p[i])];
    while a > lo && i - a < NEAR && back < REACH {
        back += dist(p[a - 1], p[a]);
        a -= 1;
        at.push((-back, p[a]));
    }
    while b < hi && b - i < NEAR && on < REACH {
        on += dist(p[b], p[b + 1]);
        b += 1;
        at.push((on, p[b]));
    }
    if at.len() < 3 {
        return unit(p[a], p[b]);
    }
    // x = p + s·t + s²·k by least squares, through the point itself.
    let sum = |f: &dyn Fn(f64) -> f64| at.iter().map(|q| f(q.0)).sum::<f64>();
    let (s2, s3, s4) = (
        sum(&|s| s * s),
        sum(&|s| s * s * s),
        sum(&|s| s * s * s * s),
    );
    let det = s2 * s4 - s3 * s3;
    let d = [0, 1].map(|k| {
        let r = |e: i32| {
            at.iter()
                .map(|q| (if e == 1 { q.0 } else { q.0 * q.0 }) * (q.1[k] - p[i][k]))
                .sum::<f64>()
        };
        if det.abs() > 1e-9 {
            (r(1) * s4 - r(2) * s3) / det
        } else {
            r(1) / s2.max(1e-12)
        }
    });
    unit([0.0, 0.0], d)
}

fn bezier(c: &[Point; 4], u: f64) -> Point {
    let v = 1.0 - u;
    let w = [v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u];
    [0, 1].map(|k| (0..4).map(|i| w[i] * c[i][k]).sum())
}

/// One piece through the points of `s`, if all of them are within `tol` of it
/// and it does not stray between them.
fn piece(s: &[Point], t0: Point, t3: Point, tol: f64) -> Option<Handles> {
    let (a, b) = (s[0], s[s.len() - 1]);
    if s.iter().all(|p| point_segment(*p, a, b).0 <= tol) && onwards(s) {
        return Some(None);
    }
    let chord = dist(a, b);
    if s.len() < 3 || chord < 1e-6 {
        return None;
    }
    let mut at = vec![0.0];
    for w in s.windows(2) {
        at.push(at[at.len() - 1] + dist(w[0], w[1]));
    }
    let total = at[at.len() - 1];
    let mut u: Vec<f64> = at.iter().map(|x| x / total).collect();
    let mut found = None;
    for _ in 0..4 {
        let (mut a11, mut a12, mut a22, mut x1, mut x2) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (p, &u) in s.iter().zip(&u) {
            let v = 1.0 - u;
            let (b0, b1) = (v * v * v, 3.0 * v * v * u);
            let (b2, b3) = (3.0 * v * u * u, u * u * u);
            let r = [0, 1].map(|k| p[k] - (b0 + b1) * a[k] - (b2 + b3) * b[k]);
            a11 += b1 * b1;
            a12 += b1 * b2 * dot(t0, t3);
            a22 += b2 * b2;
            x1 += b1 * dot(t0, r);
            x2 += b2 * dot(t3, r);
        }
        let det = a11 * a22 - a12 * a12;
        let mut h = [total / 3.0; 2];
        if det.abs() > 1e-9 {
            let g = [(x1 * a22 - x2 * a12) / det, (x2 * a11 - x1 * a12) / det];
            if g.iter().all(|v| *v > 0.05 * total) {
                h = g;
            }
        }
        // Never past the other node.
        let h = h.map(|v| v.min(chord));
        let c = [
            a,
            [a[0] + h[0] * t0[0], a[1] + h[0] * t0[1]],
            [b[0] + h[1] * t3[0], b[1] + h[1] * t3[1]],
            b,
        ];
        let line: Vec<Point> = (0..=SAMPLES)
            .map(|k| bezier(&c, k as f64 / SAMPLES as f64))
            .collect();
        let mut off: f64 = 0.0;
        for (p, u) in s.iter().zip(&mut u) {
            let (d, _) = point_polyline(*p, &line);
            off = off.max(d);
            let near = (0..line.len()).min_by(|&i, &j| {
                let d = |k: usize| dist(*p, line[k]);
                d(i).total_cmp(&d(j))
            });
            *u = near.unwrap_or(0) as f64 / SAMPLES as f64;
        }
        if off <= tol && strays(&line, s) <= tol {
            found = Some(Some((c[1], c[2])));
            break;
        }
    }
    found
}

/// The points go on from the first to the last, never back.
fn onwards(s: &[Point]) -> bool {
    let u = unit(s[0], s[s.len() - 1]);
    s.windows(2)
        .all(|w| dot([w[1][0] - w[0][0], w[1][1] - w[0][1]], u) > -0.05)
}

/// The points of `path` as the fewest pieces. A closed path comes with its
/// first point again at the end.
pub fn smooth(path: &[Point], closed: bool, c: &LineConfig) -> SubPath {
    let r4 = |p: Point| p.map(|v| (v * 1e4).round() / 1e4);
    let n = path.len();
    let corner = corners(path, closed, c);
    let round = closed && n > 4 && !corner[0];
    // Where the smooth stretch of every point begins and ends.
    let mut stops: Vec<usize> = (1..n - 1).filter(|&i| corner[i]).collect();
    stops.insert(0, 0);
    stops.push(n - 1);
    let mut nodes = vec![Node::at(r4(path[0]))];
    // The one direction of a closed line at its seam.
    let seam = round.then(|| {
        let k = NEAR.min(n - 2);
        let mut s: Vec<Point> = path[n - 1 - k..n - 1].to_vec();
        s.extend(&path[..=k]);
        tangent(&s, k, [0, 2 * k])
    });
    for w in stops.windows(2) {
        let [lo, hi] = [w[0], w[1]];
        let direction = |i: usize| match seam {
            Some(t) if i == 0 || i == n - 1 => t,
            _ => tangent(path, i, [lo, hi]),
        };
        let mut from = lo;
        while from < hi {
            let t0 = direction(from);
            // The farthest point one piece reaches: in strides, then by ones.
            let fits = |to: usize| {
                let t = direction(to);
                piece(&path[from..=to], t0, [-t[0], -t[1]], c.tolerance)
            };
            let mut best = (from + 1, None);
            let mut stride = 1;
            let mut missed = 0;
            let mut to = from + 2;
            while to <= hi && missed < TRIES {
                if let Some(h) = fits(to) {
                    best = (to, h);
                    missed = 0;
                    stride = (2 * stride).min(16);
                } else {
                    missed += 1;
                    if stride > 1 {
                        // Back to where it still fitted.
                        stride = 1;
                        to = best.0;
                    }
                }
                to = if to == hi {
                    hi + 1
                } else {
                    (to + stride).min(hi)
                };
            }
            if let Some((o, i)) = best.1 {
                nodes.last_mut().expect("a node").o = Some(r4(o));
                let mut e = Node::at(r4(path[best.0]));
                e.i = Some(r4(i));
                nodes.push(e);
            } else {
                nodes.push(Node::at(r4(path[best.0])));
            }
            from = best.0;
        }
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
