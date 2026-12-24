//! Geometry shared by step 3 (to measure the fit) and step 4 (to build the
//! shapes): distances, Douglas–Peucker, satin crossings and rails, the
//! (s, t) frame of a satin column. Only `libm`, total orders, no hash.

use nsd_rec_model::Point;

/// Distance between two points.
pub fn dist(a: Point, b: Point) -> f64 {
    // The square root is the same on every machine, and four times as fast as
    // `hypot`.
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    (x * x + y * y).sqrt()
}

/// Distance from `p` to the segment `a`–`b`, and the parameter (0–1) of the
/// nearest point on it.
pub fn point_segment(p: Point, a: Point, b: Point) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return (dist(p, a), 0.0);
    }
    let u = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
    let q = [a[0] + u * dx, a[1] + u * dy];
    (dist(p, q), u)
}

/// Distance from `p` to a polyline, and the arc length (mm from the first
/// node) of the nearest point. A polyline of one node is a point.
pub fn point_polyline(p: Point, line: &[Point]) -> (f64, f64) {
    if line.len() == 1 {
        return (dist(p, line[0]), 0.0);
    }
    let mut best = (f64::INFINITY, 0.0);
    let mut along = 0.0;
    for w in line.windows(2) {
        let (d, u) = point_segment(p, w[0], w[1]);
        let seg = dist(w[0], w[1]);
        if d < best.0 {
            best = (d, along + u * seg);
        }
        along += seg;
    }
    best
}

/// Length of a polyline.
pub fn length(line: &[Point]) -> f64 {
    line.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Orientation of the vector `a`→`b` in degrees, 0–180, counter-clockwise
/// **on screen** (the y of the engine points down, so it is flipped).
pub fn orientation(a: Point, b: Point) -> f64 {
    let deg = libm::atan2(-(b[1] - a[1]), b[0] - a[0]).to_degrees();
    let o = deg.rem_euclid(180.0);
    if o >= 180.0 {
        0.0
    } else {
        o
    }
}

/// Smallest difference between two orientations (0–90).
pub fn orientation_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(180.0);
    d.min(180.0 - d)
}

/// Turning angle (0–180) between the stitch `a`→`b` and the stitch `b`→`c`.
pub fn turn(a: Point, b: Point, c: Point) -> f64 {
    let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
    let (vx, vy) = (c[0] - b[0], c[1] - b[1]);
    let cross = ux * vy - uy * vx;
    let dot = ux * vx + uy * vy;
    if cross == 0.0 && dot == 0.0 {
        return 0.0;
    }
    libm::atan2(libm::fabs(cross), dot).to_degrees()
}

/// Median of a slice (sorted copy; mean of the two middle values).
pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

/// Douglas–Peucker: indices of the points kept so that every point is within
/// `tol` of the simplified polyline. First and last are always kept. The
/// farthest point wins, ties to the lower index: deterministic.
pub fn douglas_peucker(pts: &[Point], tol: f64) -> Vec<usize> {
    let n = pts.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let mut far = (0.0, a);
        for (i, p) in pts.iter().enumerate().take(b).skip(a + 1) {
            let d = point_segment(*p, pts[a], pts[b]).0;
            if d > far.0 {
                far = (d, i);
            }
        }
        if far.0 > tol {
            keep[far.1] = true;
            stack.push((a, far.1));
            stack.push((far.1, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

/// Largest distance of `pts[a..=b]` from the segment `pts[a]`–`pts[b]`.
fn worst(pts: &[Point], a: usize, b: usize) -> (f64, usize) {
    let mut far = (0.0, a);
    for (i, p) in pts.iter().enumerate().take(b).skip(a + 1) {
        let d = point_segment(*p, pts[a], pts[b]).0;
        if d > far.0 {
            far = (d, i);
        }
    }
    far
}

/// Two polylines with the same number of points (the rails of a satin)
/// simplified **together**: an index is kept if either rail needs it, so the
/// rails keep the same number of nodes and node i of one rail and node i of
/// the other stay a rung (CONTRATTO.md §2.4).
pub fn simplify_together(a: &[Point], b: &[Point], tol: f64) -> Vec<usize> {
    let n = a.len().min(b.len());
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep: Vec<usize> = douglas_peucker(&a[..n], tol);
    keep.extend(douglas_peucker(&b[..n], tol));
    keep.sort_unstable();
    keep.dedup();
    // The union may still leave a point out of tolerance on the other rail:
    // add the worst one until both rails are within it.
    loop {
        let mut added = false;
        let mut next = Vec::with_capacity(keep.len());
        for w in keep.windows(2) {
            next.push(w[0]);
            let (da, ia) = worst(a, w[0], w[1]);
            let (db, ib) = worst(b, w[0], w[1]);
            if da > tol || db > tol {
                next.push(if da >= db { ia } else { ib });
                added = true;
            }
        }
        next.push(keep[keep.len() - 1]);
        next.sort_unstable();
        next.dedup();
        keep = next;
        if !added {
            return keep;
        }
    }
}

/// For a polyline `pts` simplified to the indices `keep` (Douglas–Peucker:
/// increasing, first and last included): the distance of each point from
/// the segment of the simplification it lies on. Linear time.
pub fn distances_to_simplified(pts: &[Point], keep: &[usize]) -> Vec<f64> {
    let mut out = vec![0.0; pts.len()];
    for w in keep.windows(2) {
        let (a, b) = (pts[w[0]], pts[w[1]]);
        for (i, p) in pts.iter().enumerate().take(w[1]).skip(w[0] + 1) {
            out[i] = point_segment(*p, a, b).0;
        }
    }
    out
}

impl Rails {
    /// The same rails with fewer rungs: simplified together within `tol`
    /// (for distance and containment tests on long columns).
    pub fn simplified(&self, tol: f64) -> Rails {
        let keep = simplify_together(&self.a, &self.b, tol);
        Rails {
            a: keep.iter().map(|&i| self.a[i]).collect(),
            b: keep.iter().map(|&i| self.b[i]).collect(),
            crossings: self.crossings.clone(),
        }
    }
}

/// Distances of `pts` from a polyline: mean and maximum.
pub fn deviation(pts: &[Point], line: &[Point]) -> (f64, f64) {
    if pts.is_empty() || line.is_empty() {
        return (0.0, 0.0);
    }
    let mut sum = 0.0;
    let mut max: f64 = 0.0;
    for p in pts {
        let d = point_polyline(*p, line).0;
        sum += d;
        max = max.max(d);
    }
    (sum / pts.len() as f64, max)
}

/// A crossing of a satin: consecutive stitches going the same way, from one
/// edge of the column to the other (one stitch, or several for a split
/// satin). `first` and `last` are indices of the penetrations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    pub first: usize,
    pub last: usize,
}

/// Stitches between consecutive penetrations whose turn is below this
/// angle continue the same crossing (split satin).
pub const SPLIT_TURN: f64 = 25.0;

/// The crossings of a zig-zag (satin, zig-zag underlay): maximal runs of
/// stitches that turn by less than [`SPLIT_TURN`] from one to the next.
/// Stitches of length 0 are skipped.
pub fn crossings(pts: &[Point]) -> Vec<Crossing> {
    let mut out = Vec::new();
    if pts.len() < 2 {
        return out;
    }
    let mut start = 0;
    let mut prev: Option<usize> = None; // index of the point before the last moved one
    let mut last = 0;
    for i in 1..pts.len() {
        if pts[i] == pts[last] {
            continue;
        }
        if let Some(p) = prev {
            if turn(pts[p], pts[last], pts[i]) >= SPLIT_TURN {
                out.push(Crossing { first: start, last });
                start = last;
            }
        }
        prev = Some(last);
        last = i;
    }
    if last > start {
        out.push(Crossing { first: start, last });
    }
    out
}

/// The rails of a satin rebuilt from its penetrations: the ends of the
/// crossings, alternately on one side and the other.
#[derive(Debug, Clone, PartialEq)]
pub struct Rails {
    /// Rail A (where the first crossing starts) and rail B, one point per
    /// rung, same length.
    pub a: Vec<Point>,
    pub b: Vec<Point>,
    /// The crossings they come from.
    pub crossings: Vec<Crossing>,
}

impl Rails {
    /// From the crossings of `pts`: rung i is (start of crossing i, end of
    /// crossing i), with the sides swapped every other crossing. `None` with
    /// fewer than 2 crossings.
    pub fn from_points(pts: &[Point]) -> Option<Rails> {
        let cr = crossings(pts);
        if cr.len() < 2 {
            return None;
        }
        let mut a = Vec::with_capacity(cr.len());
        let mut b = Vec::with_capacity(cr.len());
        for (k, c) in cr.iter().enumerate() {
            let (p, q) = (pts[c.first], pts[c.last]);
            if k % 2 == 0 {
                a.push(p);
                b.push(q);
            } else {
                a.push(q);
                b.push(p);
            }
        }
        Some(Rails {
            a,
            b,
            crossings: cr,
        })
    }

    /// The rail that is longer (A on a tie).
    pub fn longer(&self) -> &[Point] {
        if length(&self.b) > length(&self.a) {
            &self.b
        } else {
            &self.a
        }
    }

    /// Median width of the rungs.
    pub fn width(&self) -> f64 {
        let w: Vec<f64> = self
            .a
            .iter()
            .zip(&self.b)
            .map(|(p, q)| dist(*p, *q))
            .collect();
        median(&w).unwrap_or(0.0)
    }

    /// Closed outline of the column: rail A forward, rail B back.
    pub fn outline(&self) -> Vec<Point> {
        let mut out = self.a.clone();
        out.extend(self.b.iter().rev());
        out
    }

    /// Position of `p` across the column: distance to rail A, distance to
    /// rail B, and `t` = dA / (dA + dB) (0 on A, 1 on B).
    pub fn across(&self, p: Point) -> (f64, f64, f64) {
        let da = point_polyline(p, &self.a).0;
        let db = point_polyline(p, &self.b).0;
        let t = if da + db > 0.0 { da / (da + db) } else { 0.5 };
        (da, db, t)
    }

    /// Position of `p` along the column (arc length on rail A of the
    /// nearest point of the centre line, mm).
    pub fn along(&self, p: Point) -> f64 {
        let centre: Vec<Point> = self
            .a
            .iter()
            .zip(&self.b)
            .map(|(x, y)| [(x[0] + y[0]) / 2.0, (x[1] + y[1]) / 2.0])
            .collect();
        point_polyline(p, &centre).1
    }

    /// `p` lies inside the column, or within `tol` of its outline.
    pub fn contains(&self, p: Point, tol: f64) -> bool {
        let ring = self.outline();
        inside(p, &ring) || point_polyline(p, &close(&ring)).0 <= tol
    }
}

/// The ring with its first point repeated at the end.
pub fn close(ring: &[Point]) -> Vec<Point> {
    let mut out = ring.to_vec();
    if let Some(f) = ring.first() {
        out.push(*f);
    }
    out
}

/// Point in polygon (even-odd rule), ring closed implicitly.
pub fn inside(p: Point, ring: &[Point]) -> bool {
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut c = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0];
            if p[0] < x {
                c = !c;
            }
        }
        j = i;
    }
    c
}

/// How far `curve` strays from the points it was drawn through, looked at
/// between them too (019 o63: 5.1 mm out between two points 32 mm apart). The
/// needle leaves a chord where the line drawn was an arc: its rise is allowed,
/// from the smaller turn at the ends of the chord. A chord beside a corner or
/// a straight stretch has none.
pub fn strays(curve: &[Point], pts: &[Point]) -> f64 {
    let n = pts.len();
    if n < 2 {
        return 0.0;
    }
    let bend = |i: usize| {
        if i == 0 || i + 1 >= n {
            f64::INFINITY
        } else {
            turn(pts[i - 1], pts[i], pts[i + 1]).to_radians()
        }
    };
    let rise: Vec<f64> = (0..n - 1)
        .map(|i| {
            let least = bend(i).min(bend(i + 1));
            // One chord alone says nothing: it is taken as straight.
            if least.is_finite() {
                dist(pts[i], pts[i + 1]) * least.min(1.0) / 8.0
            } else {
                0.0
            }
        })
        .collect();
    let mut worst: f64 = 0.0;
    for q in curve {
        let near = (0..n - 1)
            .map(|i| point_segment(*q, pts[i], pts[i + 1]).0 - rise[i])
            .fold(f64::INFINITY, f64::min);
        worst = worst.max(near);
    }
    worst
}

/// Penetrations regenerated along `nodes` the way a running stitch is sewn:
/// every segment divided into the fewest equal stitches not longer than
/// `length` (a small slack for rounding).
pub fn resample(nodes: &[Point], len: f64) -> Vec<Point> {
    let mut out = Vec::new();
    if nodes.is_empty() || len <= 0.0 {
        return nodes.to_vec();
    }
    out.push(nodes[0]);
    for w in nodes.windows(2) {
        let d = dist(w[0], w[1]);
        let n = libm::ceil(d / len - 0.05).max(1.0) as usize;
        for k in 1..=n {
            let u = k as f64 / n as f64;
            out.push([
                w[0][0] + (w[1][0] - w[0][0]) * u,
                w[0][1] + (w[1][1] - w[0][1]) * u,
            ]);
        }
    }
    out
}

/// Share of `pts` within `tol` of some point of `cloud` (a uniform grid
/// keeps it O(n)).
pub fn share_near(pts: &[Point], cloud: &[Point], tol: f64) -> f64 {
    if pts.is_empty() {
        return 1.0;
    }
    if cloud.is_empty() || tol <= 0.0 {
        return 0.0;
    }
    let cell = tol.max(1e-6);
    let key = |p: Point| {
        (
            libm::floor(p[0] / cell) as i64,
            libm::floor(p[1] / cell) as i64,
        )
    };
    let mut grid: Vec<((i64, i64), Point)> = cloud.iter().map(|p| (key(*p), *p)).collect();
    grid.sort_by_key(|x| x.0);
    let mut hit = 0usize;
    for p in pts {
        let (kx, ky) = key(*p);
        let mut found = false;
        'cells: for gx in kx - 1..=kx + 1 {
            for gy in ky - 1..=ky + 1 {
                let lo = grid.partition_point(|e| e.0 < (gx, gy));
                for e in &grid[lo..] {
                    if e.0 != (gx, gy) {
                        break;
                    }
                    if dist(*p, e.1) <= tol {
                        found = true;
                        break 'cells;
                    }
                }
            }
        }
        if found {
            hit += 1;
        }
    }
    hit as f64 / pts.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dp_square() {
        let mut pts = Vec::new();
        for i in 0..8 {
            pts.push([i as f64 * 2.5, 0.0]);
        }
        for i in 0..8 {
            pts.push([20.0, i as f64 * 2.5]);
        }
        pts.push([20.0, 20.0]);
        let k = douglas_peucker(&pts, 0.1);
        assert_eq!(k, vec![0, 8, 16]);
    }

    #[test]
    fn orientations() {
        // y down: a stitch going up-right on screen is 45.
        assert!((orientation([0.0, 0.0], [1.0, -1.0]) - 45.0).abs() < 1e-9);
        assert_eq!(orientation([0.0, 0.0], [-1.0, 0.0]), 0.0);
        assert_eq!(orientation_diff(179.0, 1.0), 2.0);
    }

    #[test]
    fn satin_rails() {
        let mut pts = Vec::new();
        for i in 0..20 {
            let x = i as f64 * 0.4;
            pts.push([x, 0.0]);
            pts.push([x, 4.0]);
        }
        let r = Rails::from_points(&pts).unwrap();
        assert_eq!(r.a.len(), r.b.len());
        assert!(r.a.iter().all(|p| p[1] == 0.0));
        assert!(r.b.iter().all(|p| p[1] == 4.0));
        assert!((r.width() - 4.0).abs() < 1e-9);
        let k = simplify_together(&r.a, &r.b, 0.1);
        assert_eq!(k, vec![0, r.a.len() - 1]);
    }

    #[test]
    fn split_crossings() {
        let pts = [
            [0.0, -6.0],
            [0.0, 0.0],
            [0.0, 6.0],
            [0.2, 0.0],
            [0.4, -6.0],
            [0.4, 0.0],
            [0.4, 6.0],
        ];
        let c = crossings(&pts);
        assert_eq!(
            c,
            vec![
                Crossing { first: 0, last: 2 },
                Crossing { first: 2, last: 4 },
                Crossing { first: 4, last: 6 }
            ]
        );
    }

    #[test]
    fn near() {
        let cloud = [[0.0, 0.0], [1.0, 1.0]];
        assert_eq!(share_near(&[[0.05, 0.0], [5.0, 5.0]], &cloud, 0.2), 0.5);
    }
}
