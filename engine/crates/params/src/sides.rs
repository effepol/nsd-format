//! Which rail a satin begins from (CONTRATTO.md §2.5). The editor sews one
//! row along the rungs and the way back aslant, by one row: from the other
//! rail the slant is the other way. On a narrow column that is many degrees.

use nsd_rec_model::{Node, Object, Point, SubPath};
use nsd_rec_shape::geom::{dist, inside, median, point_polyline};

/// Points taken on every piece of rail, and the gain that is worth a change
/// (degrees).
const PER_PIECE: usize = 8;
const GAIN: f64 = 1.0;

/// From the direction of `u` to that of `v`, as lines: -90° to 90°.
fn turn(u: Point, v: Point) -> f64 {
    let a = libm::atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
    (a.to_degrees() + 90.0).rem_euclid(180.0) - 90.0
}

fn sub(p: Point, q: Point) -> Point {
    [p[0] - q[0], p[1] - q[1]]
}

fn middle((a, b): (Point, Point)) -> Point {
    [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
}

pub(crate) fn sampled(path: &SubPath, per_piece: usize) -> Vec<Point> {
    let n = path.nodes.len();
    let last = if path.closed { n } else { n - 1 };
    let mut out = vec![path.nodes[0].p];
    for i in 0..last {
        let (p, q) = (&path.nodes[i], &path.nodes[(i + 1) % n]);
        let c = match (p.o, q.i) {
            (None, None) => None,
            (o, i) => Some((o.unwrap_or(p.p), i.unwrap_or(q.p))),
        };
        for k in 1..=per_piece {
            let u = k as f64 / per_piece as f64;
            let v = 1.0 - u;
            out.push([0, 1].map(|d| match c {
                None => v * p.p[d] + u * q.p[d],
                Some((g, h)) => {
                    v * v * v * p.p[d]
                        + 3.0 * v * v * u * g[d]
                        + 3.0 * v * u * u * h[d]
                        + u * u * u * q.p[d]
                }
            }));
        }
    }
    out
}

/// How far `p` is out of an open satin of two rails; 0 inside, and for any
/// other satin.
pub(crate) fn out_of(o: &Object, p: Point) -> f64 {
    let [a, b] = &o.paths[..] else { return 0.0 };
    if a.closed || b.closed {
        return 0.0;
    }
    let mut ring = sampled(a, PER_PIECE);
    ring.extend(sampled(b, PER_PIECE).into_iter().rev());
    if inside(p, &ring) {
        return 0.0;
    }
    ring.push(ring[0]);
    point_polyline(p, &ring).0
}

/// The rungs as the editor takes them, from the rail it begins on.
pub(crate) fn rungs(o: &Object, per_piece: usize) -> Option<Vec<(Point, Point)>> {
    match &o.paths[..] {
        [a, b] if a.nodes.len() == b.nodes.len() && a.nodes.len() > 1 => Some(
            sampled(a, per_piece)
                .into_iter()
                .zip(sampled(b, per_piece))
                .collect(),
        ),
        [line] if line.nodes.len() > 1 && !line.closed => {
            let half = 0.5 * o.stitch.get("width")?.as_f64()?;
            let p = sampled(line, per_piece);
            let last = p.len() - 1;
            let rung = |i: usize| {
                let d = sub(p[(i + 1).min(last)], p[i.saturating_sub(1)]);
                let l = libm::hypot(d[0], d[1]).max(1e-9);
                let n = [half * d[1] / l, -half * d[0] / l];
                ([p[i][0] + n[0], p[i][1] + n[1]], sub(p[i], n))
            };
            Some((0..=last).map(rung).collect())
        }
        _ => None,
    }
}

fn reversed(path: &mut SubPath) {
    path.nodes.reverse();
    for Node { i, o, .. } in &mut path.nodes {
        std::mem::swap(i, o);
    }
}

/// Begins the satin from the rail that gives its rows (`rows`, in the order
/// of sewing) the slant of the original. Whether the rail matters: from the
/// other one the rows would lean by more than `GAIN` otherwise.
pub fn like_original(o: &mut Object, rows: &[(Point, Point)]) -> bool {
    let (Some(rungs), Some(start)) = (rungs(o, PER_PIECE), o.start) else {
        return false;
    };
    let Some(spacing) = o.stitch.get("spacing").and_then(|v| v.as_f64()) else {
        return false;
    };
    let n = rungs.len();
    let mid: Vec<Point> = rungs.iter().map(|r| middle(*r)).collect();
    let closed = o.paths[0].closed;
    let from_last = !closed && dist(start, mid[n - 1]) < dist(start, mid[0]);
    // Half the slant of the way back at each rung, as it is and from the other
    // rail.
    let slant = |i: usize, other: bool| {
        let (a, b) = rungs[i];
        let (a, b) = if other { (b, a) } else { (a, b) };
        let d = sub(mid[(i + 1).min(n - 1)], mid[i.saturating_sub(1)]);
        let l = libm::hypot(d[0], d[1]).max(1e-9) * if from_last { -1.0 } else { 1.0 };
        let to = [a[0] + spacing * d[0] / l, a[1] + spacing * d[1] / l];
        0.5 * turn(sub(a, b), sub(to, b))
    };
    let mut own = Vec::new();
    let mut made = Vec::new();
    for w in rows.windows(2) {
        let (u, v) = (sub(w[0].1, w[0].0), sub(w[1].1, w[1].0));
        let m = middle((middle(w[0]), middle(w[1])));
        let i = (0..n).min_by(|&i, &j| dist(mid[i], m).total_cmp(&dist(mid[j], m)));
        let Some(i) = i else { continue };
        let along = sub(rungs[i].0, rungs[i].1);
        let (u, v) = (turn(along, u), turn(along, v));
        // A row along an edge is no row.
        if u.abs().max(v.abs()) > 60.0 {
            continue;
        }
        own.push(0.5 * (u + v));
        made.push([slant(i, false), slant(i, true)]);
    }
    let off = |k: usize| {
        let d: Vec<f64> = (own.iter().zip(&made))
            .map(|(o, m)| (o - m[k]).abs())
            .collect();
        median(&d)
    };
    let (Some(now), Some(other)) = (off(0), off(1)) else {
        return false;
    };
    if other + GAIN > now {
        return now + GAIN <= other;
    }
    match &mut o.paths[..] {
        [a, b] => std::mem::swap(a, b),
        [line] => reversed(line),
        _ => {}
    }
    true
}

/// Where the satin advances (CONTRATTO.md §2.7): on the stitch that comes
/// back to the rail of `start`, the first hole (`"square"`, as the editor
/// sews), on the one that leaves it (`"slant"`), half on each (`"split"`).
/// The share of the advance on the first stitch, against the rungs, must be
/// within `near` of 0, 1 or 1/2, and the two stitches open by at least
/// `least` of what the spacing asks for; otherwise the file does not say it.
pub fn first_pass(
    o: &Object,
    rows: &[(Point, Point)],
    start: Point,
    [near, least]: [f64; 2],
) -> Option<&'static str> {
    let rungs = rungs(o, PER_PIECE)?;
    let spacing = o.stitch.get("spacing")?.as_f64()?;
    let mid: Vec<Point> = rungs.iter().map(|r| middle(*r)).collect();
    let (mut to_b, mut to_a, mut widths) = (Vec::new(), Vec::new(), Vec::new());
    for &(p, q) in rows {
        let m = middle((p, q));
        let i = (0..mid.len()).min_by(|&i, &j| dist(mid[i], m).total_cmp(&dist(mid[j], m)))?;
        let (across, u) = (sub(rungs[i].1, rungs[i].0), sub(q, p));
        let width = dist(rungs[i].0, rungs[i].1);
        let long = dist(p, q) / width.max(1e-9);
        let lean = turn(across, u);
        // A row along an edge, or half of one, is no row.
        if !(0.6..1.6).contains(&long) || lean.abs() > 60.0 {
            continue;
        }
        let there = across[0] * u[0] + across[1] * u[1] > 0.0;
        if there { &mut to_b } else { &mut to_a }.push(lean);
        widths.push(width);
    }
    if to_b.len().min(to_a.len()) < 2 {
        return None;
    }
    let (b, a) = (median(&to_b)?, median(&to_a)?);
    let rail = |side: fn(&(Point, Point)) -> Point| {
        let line: Vec<Point> = rungs.iter().map(side).collect();
        point_polyline(start, &line).0
    };
    let (first, back) = if rail(|r| r.0) <= rail(|r| r.1) {
        (b, a)
    } else {
        (a, b)
    };
    let open = first - back;
    let asked = libm::atan2(spacing, median(&widths)?).to_degrees();
    if open.abs() < least * asked {
        return None;
    }
    let share = first / open;
    [(0.0, "square"), (0.5, "split"), (1.0, "slant")]
        .into_iter()
        .find(|(s, _)| (share - s).abs() <= near)
        .map(|(_, name)| name)
}

/// `params.ends` `"slant"`: the needle begins at the cap where the original
/// did, but on the first rail, the one that gives the slant. The editor
/// begins from the rail `start` is on, whatever their order (cli-v0.7.1).
pub fn start_on_the_first_rail(o: &mut Object) {
    let (Some(start), [a, b]) = (o.start, &o.paths[..]) else {
        return;
    };
    if a.closed {
        return;
    }
    let cap = |p: &SubPath| {
        let (x, y) = (p.nodes[0].p, p.nodes[p.nodes.len() - 1].p);
        if dist(start, x) <= dist(start, y) {
            x
        } else {
            y
        }
    };
    if dist(start, cap(a)) > dist(start, cap(b)) {
        o.start = Some(cap(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A column 2 mm wide and 20 long, from the rail on the left.
    fn column(start: f64) -> Object {
        let rail = |x: f64| json!({"closed": false, "nodes": [{"p": [x, 0.0]}, {"p": [x, 20.0]}]});
        serde_json::from_value(json!({
            "id": "o1", "shape": "s1", "thread": 1, "paths": [rail(0.0), rail(2.0)],
            "stitch": {"type": "satin", "spacing": 0.4},
            "start": [1.0, start], "end": [1.0, 20.0 - start], "ties": "none",
            "recognition": {
                "recognized": "satin", "equivalent": "satin", "confidence": 1.0, "records": [], "approximations": []
            }
        }))
        .unwrap()
    }

    /// Rows going down, level from `x` to the other edge, the way back aslant.
    fn rows(x: f64) -> Vec<(Point, Point)> {
        let y = |i: usize| 0.4 * i as f64;
        (0..49)
            .flat_map(|i| {
                let (a, b) = ([x, y(i)], [2.0 - x, y(i)]);
                [(a, b), (b, [x, y(i + 1)])]
            })
            .collect()
    }

    /// The level stitch first, the slanted one first, half on each; rows with
    /// no advance of their own say nothing.
    #[test]
    fn which_pass_advances() {
        let sewn = |go: f64, back: f64| -> Vec<(Point, Point)> {
            (0..40)
                .flat_map(|i| {
                    let y = 0.4 * i as f64;
                    let turn = [2.0, y + go];
                    [([0.0, y], turn), (turn, [0.0, y + go + back])]
                })
                .collect()
        };
        let is =
            |go, back, start| first_pass(&column(0.0), &sewn(go, back), [start, 0.0], [0.15, 0.5]);
        assert_eq!(is(0.0, 0.4, 0.0), Some("square"));
        assert_eq!(is(0.4, 0.0, 0.0), Some("slant"));
        assert_eq!(is(0.2, 0.2, 0.0), Some("split"));
        // The first stitch lost: it began on the other rail.
        assert_eq!(is(0.4, 0.0, 2.0), Some("square"));
        assert_eq!(is(0.1, 0.3, 0.0), None);
        assert_eq!(is(0.02, 0.02, 0.0), None);
    }

    /// The editor sews the level row from the first rail: the column begins
    /// there where the original did, and from the other rail when it is sewn
    /// the other way.
    #[test]
    fn rows_lean_like_the_original() {
        for (x, start, swapped) in [
            (0.0, 0.0, false),
            (2.0, 0.0, true),
            (0.0, 20.0, true),
            (2.0, 20.0, false),
        ] {
            let mut o = column(start);
            like_original(&mut o, &rows(x));
            let first = o.paths[0].nodes[0].p[0];
            assert_eq!(first == 2.0, swapped, "{x} {start}");
        }
    }
}
