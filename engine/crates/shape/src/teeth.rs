//! Lines decorated with teeth (CONTRATTO.md §2.4, D10): blanket stitch,
//! square teeth, zigzag and the sparse satin. Too far apart to cover the
//! cloth, they are no painted region: what says them is the motif that goes
//! on along a middle line, always as wide.

use nsd_rec_model::{Point, SubPath, TeethConfig};

use crate::geom::{dist, douglas_peucker, length, median};
use crate::outline::smooth_line;

/// How the needle goes from a tooth to the next (NSD `stitch.method`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Across, and back aslant.
    Satin,
    /// Aslant both ways.
    Zigzag,
    /// Across, along, across, along.
    Square,
    /// Along one edge; every tooth out and back through the same hole.
    Blanket,
}

impl Method {
    /// The name in the file.
    pub fn name(self) -> &'static str {
        match self {
            Method::Satin => "satin",
            Method::Zigzag => "zigzag",
            Method::Square => "sStitch",
            Method::Blanket => "eStitch",
        }
    }
}

/// A line of teeth.
#[derive(Debug, Clone, PartialEq)]
pub struct Teeth {
    pub method: Method,
    /// The line halfway between the two edges, in the order of sewing.
    pub path: SubPath,
    pub width: f64,
    /// How far the width goes from it.
    pub spread: f64,
    /// From a tooth to the next along the longer edge.
    pub spacing: f64,
    /// Begun from the other edge than the editor does.
    pub swapped: bool,
    /// The two edges, one point for every tooth.
    pub edges: [Vec<Point>; 2],
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn middle(a: Point, b: Point) -> Point {
    [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
}

/// The motif of the stitches `p` (no two equal in a row), if they are one
/// from the first to the last.
pub fn teeth(p: &[Point], c: &TeethConfig) -> Option<Teeth> {
    let two = |v: Vec<(Point, Point)>| -> [Vec<Point>; 2] { v.into_iter().unzip().into() };
    // Every other tooth the other way round, so that an edge is one side.
    let turned = |(k, (a, b)): (usize, (Point, Point))| if k % 2 == 0 { (a, b) } else { (b, a) };
    let blanket = |from: usize| {
        let t = p[from.min(p.len())..].as_chunks::<3>().0.iter();
        let on = |t: &&[Point; 3]| dist(t[0], t[2]) <= c.back;
        let (n, back) = (t.len(), t.clone().filter(on).count());
        (back as f64 >= c.share * n as f64).then(|| two(t.map(|t| (t[0], t[1])).collect()))
    };
    let square = |from: usize| {
        let t = p[from.min(p.len())..].as_chunks::<2>().0.iter();
        two(t.map(|t| (t[0], t[1])).enumerate().map(turned).collect())
    };
    let aslant = two((p.windows(2).map(|w| (w[0], w[1])).enumerate().map(turned)).collect());
    (0..3)
        .filter_map(blanket)
        .map(|e| (Method::Blanket, e))
        .chain((0..2).map(|k| (Method::Square, square(k))))
        .chain([(Method::Zigzag, aslant)])
        .find_map(|(m, e)| line(m, e, c))
}

/// The teeth between two edges, if they are even.
fn line(mut method: Method, edges: [Vec<Point>; 2], c: &TeethConfig) -> Option<Teeth> {
    let [a, b] = &edges;
    let n = a.len();
    if n < c.least.max(4) {
        return None;
    }
    let mid: Vec<Point> = (a.iter().zip(b)).map(|(a, b)| middle(*a, *b)).collect();
    let steps: Vec<f64> = mid.windows(2).map(|w| dist(w[0], w[1])).collect();
    let step = median(&steps)?;
    if step < 0.1 {
        return None;
    }
    // Across and along the line, tooth by tooth.
    let (mut across, mut along) = (Vec::new(), Vec::new());
    for i in 0..n {
        let d = sub(mid[(i + 1).min(n - 1)], mid[i.saturating_sub(1)]);
        let l = libm::hypot(d[0], d[1]);
        if l < 1e-9 {
            return None;
        }
        let t = sub(b[i], a[i]);
        across.push((d[0] * t[1] - d[1] * t[0]) / l);
        // As sewn: a tooth every other goes from the second edge.
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        along.push(way * (d[0] * t[0] + d[1] * t[1]) / l);
    }
    let most = |found: usize, of: usize| found as f64 >= c.share * of as f64;
    let width = median(&across.iter().map(|w| w.abs()).collect::<Vec<_>>())?;
    let side = median(&across)?.signum();
    let off: Vec<f64> = across.iter().map(|w| (side * w - width).abs()).collect();
    let close = c.width.max(c.width_share * width);
    if width < c.min_width || !most(off.iter().filter(|d| **d <= close).count(), n) {
        return None;
    }
    let even = |s: &&f64| (**s - step).abs() <= c.uneven * step;
    if !most(steps.iter().filter(even).count(), n - 1) {
        return None;
    }
    let teeth = match method {
        Method::Blanket | Method::Square => {
            let leans = |s: &&f64| s.abs() <= c.lean * width;
            if !most(along.iter().filter(leans).count(), n) {
                return None;
            }
            1.0
        }
        _ => {
            // Both ways go on as much, or one is across and the other makes
            // the whole step; anything else is no motif.
            let half = |k: usize| {
                let v: Vec<f64> = along.iter().skip(k).step_by(2).copied().collect();
                median(&v).map(|m| m / step)
            };
            let (x, y) = (half(0)?, half(1)?);
            if (x + y - 2.0).abs() > 4.0 * c.uneven {
                return None;
            }
            let slow = x.min(y);
            method = if slow < 0.5 {
                Method::Satin
            } else {
                Method::Zigzag
            };
            2.0
        }
    };
    if teeth * step < c.min_spacing {
        return None;
    }
    let gap = dist(mid[0], mid[n - 1]);
    let closed = gap <= 1.5 * step && length(&mid) > 3.0 * width;
    let mut nodes = mid;
    if closed {
        if gap < 0.5 * step {
            nodes.pop();
        }
    } else if method == Method::Zigzag {
        // The first stitch begins where the line does, its middle is a
        // quarter of a tooth on.
        let on = |p: Point, q: Point| {
            let t = 0.5 * step / dist(p, q).max(1e-9);
            [p[0] + t * (p[0] - q[0]), p[1] + t * (p[1] - q[1])]
        };
        let last = n - 1;
        (nodes[0], nodes[last]) = (on(nodes[0], nodes[1]), on(nodes[last], nodes[last - 1]));
    }
    let nodes = corners(&nodes, closed, width, c);
    // The spacing is that of the longer edge **[D]**. Around a corner the
    // teeth are not as far apart as on a side: the whole edge says it better,
    // if nothing is missing.
    let gaps = |e: &[Point]| -> Vec<f64> {
        let all = e.windows(2).map(|w| dist(w[0], w[1]));
        all.filter(|d| *d > 1e-9).collect()
    };
    let edge = if length(b) > length(a) { b } else { a };
    let gaps = gaps(edge);
    let (one, mean) = (median(&gaps)?, gaps.iter().sum::<f64>() / gaps.len() as f64);
    let spacing = if (mean - one).abs() <= 0.1 * one {
        mean
    } else {
        one
    };
    let mut spread = off;
    spread.sort_by(f64::total_cmp);
    Some(Teeth {
        method,
        path: smooth_line(&nodes, closed, c.tolerance, c.corner),
        width,
        spread: spread[n - 1 - n / 20],
        spacing,
        // The square teeth begin from the other edge **[D]**.
        swapped: (side < 0.0) != (method == Method::Square),
        edges,
    })
}

/// The corners as they were drawn (D11): where two straight stretches stop
/// short of each other, the point where they meet.
fn corners(p: &[Point], closed: bool, width: f64, c: &TeethConfig) -> Vec<Point> {
    let mut p = p.to_vec();
    if closed {
        // From the middle of the longest straight stretch, so that no corner
        // is at the seam.
        let keep = douglas_peucker(&p, c.straight);
        let at = keep.windows(2).max_by_key(|w| w[1] - w[0]);
        p.rotate_left(at.map_or(0, |w| (w[0] + w[1]) / 2));
        p.push(p[0]);
    }
    let keep = douglas_peucker(&p, c.straight);
    let sides: Vec<(usize, usize)> = (keep.windows(2))
        .map(|w| (w[0], w[1]))
        .filter(|w| w.1 - w.0 >= 3 && dist(p[w.0], p[w.1]) >= width)
        .collect();
    let mut out: Vec<Point> = p[..=sides.first().map_or(p.len() - 1, |s| s.0)].to_vec();
    for (k, s) in sides.iter().enumerate() {
        out.extend(&p[s.0 + 1..s.1]);
        let Some(next) = sides.get(k + 1) else {
            out.extend(&p[s.1..]);
            break;
        };
        // The lines of the two sides, without the points at their ends.
        let (u, v) = (
            sub(p[s.1 - 1], p[s.0 + 1]),
            sub(p[next.1 - 1], p[next.0 + 1]),
        );
        let cross = u[0] * v[1] - u[1] * v[0];
        let turn = libm::atan2(cross, u[0] * v[0] + u[1] * v[1]);
        let met = (turn.abs().to_degrees() >= c.corner && cross.abs() > 1e-9).then(|| {
            let w = sub(p[next.0 + 1], p[s.0 + 1]);
            let t = (w[0] * v[1] - w[1] * v[0]) / cross;
            [p[s.0 + 1][0] + t * u[0], p[s.0 + 1][1] + t * u[1]]
        });
        let near = |x: &Point| dist(*x, p[s.1]).max(dist(*x, p[next.0])) <= 1.5 * width;
        match met.filter(near) {
            Some(x) => {
                // What lies beyond the corner on either side is the rounding.
                let before = |q: &Point| {
                    let (a, b) = (sub(x, *q), u);
                    a[0] * b[0] + a[1] * b[1] > 0.0
                };
                while out.len() > 1 && !before(&out[out.len() - 1]) {
                    out.pop();
                }
                out.push(x);
            }
            None => out.extend(&p[s.1..=next.0]),
        }
    }
    if closed {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> TeethConfig {
        nsd_rec_model::Config::default().teeth
    }

    /// Teeth 3 mm wide every 2 mm along x.
    fn sewn(method: Method) -> Vec<Point> {
        let mut out = Vec::new();
        for i in 0..20 {
            let x = 2.0 * f64::from(i);
            match method {
                Method::Blanket => out.extend([[x, 0.0], [x, 3.0], [x, 0.0]]),
                Method::Square if i % 2 == 0 => out.extend([[x, 0.0], [x, 3.0]]),
                Method::Square => out.extend([[x, 3.0], [x, 0.0]]),
                Method::Zigzag => out.extend([[x, 0.0], [x + 1.0, 3.0]]),
                Method::Satin => out.extend([[x, 0.0], [x, 3.0]]),
            }
        }
        out
    }

    #[test]
    fn four_motifs() {
        for m in [
            Method::Blanket,
            Method::Square,
            Method::Zigzag,
            Method::Satin,
        ] {
            let t = teeth(&sewn(m), &cfg()).unwrap();
            assert_eq!(t.method, m);
            assert!(
                (t.width - 3.0).abs() < 0.01 && (t.spacing - 2.0).abs() < 0.01,
                "{m:?}"
            );
            assert_eq!(t.path.nodes.len(), 2, "{m:?}");
            assert!((t.path.nodes[0].p[1] - 1.5).abs() < 0.01);
        }
    }

    /// A triple stitch, a line that only wavers and a column of any width
    /// are no teeth.
    #[test]
    fn no_motif() {
        let triple: Vec<Point> = (0..30)
            .flat_map(|i| [[f64::from(i), 0.0], [f64::from(i + 1), 0.0]])
            .collect();
        assert_eq!(teeth(&triple, &cfg()), None);
        let wide = |i: i32| {
            if i % 2 == 0 {
                0.0
            } else {
                1.5 + 0.1 * f64::from(i)
            }
        };
        let cone: Vec<Point> = (0..60).map(|i| [f64::from(i), wide(i)]).collect();
        assert_eq!(teeth(&cone, &cfg()), None);
    }
}
