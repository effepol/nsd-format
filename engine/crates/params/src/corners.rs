//! The corners of a «Dividi e dirigi» group (CONTRATTO.md §2.5, D11): the
//! style of each is in the lines of the group, as the editor draws them
//! (`CornerStyle` in the schema of the standard, **[D]**).
//!
//! * `mitred`: a cut from the outer vertex to the inner one;
//! * `capped`: a cut through the inner vertex, across one of the two arms;
//! * `overlap`: no cut, the two arms lie one over the other up to the tip;
//! * `normal`: one direction line from the inner vertex to the outer one.

use nsd_rec_model::{Point, SubPath};
use nsd_rec_shape::geom::{dist, point_segment};

use crate::report::{vertices, SHARP};

/// The two edges of a corner turn by the same angle, degrees.
const ALIKE: f64 = 35.0;
/// How far from a corner its edges are looked at, in lengths of its line:
/// beyond the nicks of a tip.
const NEAR: f64 = 0.3;
const FAR: f64 = 0.6;
/// The outer vertex of a capped corner is within this many lengths of the cut.
const CAP: f64 = 2.0;
/// A line ends on the vertex this near to it, mm.
const ON: f64 = 0.5;

const STYLES: [&str; 4] = ["normal", "mitred", "capped", "overlap"];

/// A closed edge by the way along it.
struct Edge<'a> {
    points: &'a [Point],
    way: Vec<f64>,
}

impl Edge<'_> {
    fn new(points: &[Point]) -> Edge<'_> {
        let mut way = vec![0.0];
        for w in points.windows(2) {
            way.push(way[way.len() - 1] + dist(w[0], w[1]));
        }
        Edge { points, way }
    }

    fn round(&self) -> f64 {
        self.way[self.way.len() - 1]
    }

    /// How far `q` is, and where along the edge.
    fn place(&self, q: Point) -> (f64, f64) {
        let mut best = (f64::INFINITY, 0.0);
        for (k, w) in self.points.windows(2).enumerate() {
            let (d, t) = point_segment(q, w[0], w[1]);
            if d < best.0 {
                let l = self.way[k + 1] - self.way[k];
                best = (d, self.way[k] + t.clamp(0.0, 1.0) * l);
            }
        }
        best
    }

    fn at(&self, s: f64) -> Point {
        let s = s.rem_euclid(self.round());
        let k = self
            .way
            .partition_point(|w| *w <= s)
            .clamp(1, self.way.len() - 1);
        let l = (self.way[k] - self.way[k - 1]).max(1e-9);
        let (a, b, t) = (
            self.points[k - 1],
            self.points[k],
            (s - self.way[k - 1]) / l,
        );
        [0, 1].map(|d| a[d] + t * (b[d] - a[d]))
    }

    /// How much the edge turns around `s`, degrees: to the left is out of the
    /// shape, the thread being on the left.
    fn turn(&self, s: f64, length: f64) -> f64 {
        let (a, b) = (self.at(s - FAR * length), self.at(s - NEAR * length));
        let (c, d) = (self.at(s + NEAR * length), self.at(s + FAR * length));
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
        libm::atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]).to_degrees()
    }
}

/// An end of a line: its path, where along it, how the edge turns there.
#[derive(Clone, Copy)]
struct At {
    path: usize,
    s: f64,
    turn: f64,
}

fn at(edges: &[Edge], q: Point, length: f64) -> At {
    let all = edges.iter().enumerate().map(|(i, e)| (e.place(q), i));
    let best = all.min_by(|a, b| a.0 .0.total_cmp(&b.0 .0));
    best.map_or(
        At {
            path: 0,
            s: 0.0,
            turn: 0.0,
        },
        |((_, s), path)| At {
            path,
            s,
            turn: edges[path].turn(s, length),
        },
    )
}

/// How the edge nearest to `q` turns there, degrees.
pub fn turn(lines: &[Vec<Point>], q: Point, length: f64) -> f64 {
    let edges: Vec<Edge> = lines.iter().map(|l| Edge::new(l)).collect();
    at(&edges, q, length).turn
}

/// The inner and the outer vertex of a corner.
fn pair(inner: &At, outer: &At) -> bool {
    inner.turn <= -SHARP && outer.turn >= SHARP && (inner.turn + outer.turn).abs() <= ALIKE
}

/// Finds the corners, writes the less frequent styles on the node nearest to
/// their inner vertex (`Node.corner`, NOVAstitch rev 2205) and returns the most frequent one; None without corners.
/// `aslant`: the cuts where a column runs out to a point.
pub fn write(
    paths: &mut [SubPath],
    lines: &[Vec<Point>],
    (cuts, aslant): (&[(Point, Point)], &[bool]),
    laps: &[(Point, Point)],
    rungs: &[(Point, Point)],
) -> Option<&'static str> {
    let edges: Vec<Edge> = lines.iter().map(|l| Edge::new(l)).collect();
    // The sharp vertices: path, node, place.
    let mut sharp: Vec<(usize, usize, Point)> = Vec::new();
    for (i, p) in paths.iter().enumerate() {
        let all = vertices(p).into_iter().filter(|v| v.turn.abs() >= SHARP);
        sharp.extend(all.map(|v| (i, (v.nodes.0 + v.nodes.1) / 2, v.at)));
    }
    let node = |q: Point, within: f64| {
        let near = sharp.iter().map(|v| (dist(v.2, q), (v.0, v.1)));
        let near = near.filter(|v| v.0 <= within);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|v| v.1)
    };
    // The node of the source nearest to `q`.
    let nearest = |q: Point| {
        let all = paths.iter().enumerate().flat_map(|(i, p)| {
            p.nodes
                .iter()
                .enumerate()
                .map(move |(k, n)| (dist(n.p, q), (i, k)))
        });
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|v| v.1)
    };
    // Style and inner node of every corner.
    let mut found: Vec<(usize, (usize, usize))> = Vec::new();
    let mut add = |style: usize, v: Option<(usize, usize)>| {
        if let Some(v) = v.filter(|v| !found.iter().any(|f| f.1 == *v)) {
            found.push((style, v));
        }
    };
    let inside = |a: &At| nearest(edges[a.path].at(a.s));
    let ends = |l: &(Point, Point)| {
        let length = dist(l.0, l.1);
        let (a, b) = (at(&edges, l.0, length), at(&edges, l.1, length));
        // The inner one first.
        if a.turn <= b.turn {
            (a, b, l.1, length)
        } else {
            (b, a, l.0, length)
        }
    };
    for l in laps {
        // Two arms one over the other are nothing else, whatever the tip.
        add(3, inside(&ends(l).0));
    }
    for (l, aslant) in cuts.iter().zip(aslant) {
        let (inner, outer, q, length) = ends(l);
        // Two inner vertices: a column against the side of another, no corner.
        let branch = || {
            let e = &edges[outer.path];
            sharp.iter().any(|v| {
                let near = v.0 == outer.path && dist(v.2, q) <= FAR * length;
                near && e.turn(e.place(v.2).1, NEAR * length) <= -SHARP
            })
        };
        if *aslant && pair(&inner, &outer) {
            add(1, inside(&inner));
        } else if !aslant && inner.turn <= -SHARP && outer.turn.abs() < SHARP && !branch() {
            let e = &edges[outer.path];
            let tip = (sharp.iter().filter(|v| v.0 == outer.path))
                .filter_map(|v| {
                    let s = e.place(v.2).1;
                    let way = (s - outer.s).rem_euclid(e.round());
                    let way = way.min(e.round() - way);
                    let there = At {
                        path: v.0,
                        s,
                        turn: e.turn(s, length),
                    };
                    (way <= CAP * length && pair(&inner, &there)).then_some(way)
                })
                .min_by(|a, b| a.total_cmp(b));
            if tip.is_some() {
                add(2, inside(&inner));
            }
        }
    }
    for l in rungs {
        let (inner, outer, q, _) = ends(l);
        let i = edges[inner.path].at(inner.s);
        if pair(&inner, &outer) && node(i, ON).is_some() && node(q, ON).is_some() {
            add(0, inside(&inner));
        }
    }
    let mut count = [0usize; 4];
    found.iter().for_each(|f| count[f.0] += 1);
    let most = (0..4)
        .rev()
        .max_by_key(|&k| count[k])
        .filter(|&k| count[k] > 0)?;
    for (style, (p, n)) in found.iter().filter(|f| f.0 != most) {
        let extra = &mut paths[*p].nodes[*n].extra;
        extra.insert("corner".into(), STYLES[*style].into());
    }
    Some(STYLES[most])
}
