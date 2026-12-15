//! Columns of a satin cover (CONTRATTO.md §2.4, M3B): the sewing says where
//! one ends. A column ends where the stitches jump to another direction,
//! where the sewing turns back over itself (the legs of an A) and where a way
//! interrupts it; two pieces that go on into each other are one again (a
//! column sewn in two halves, the bowl of a B).
//!
//! Set on the boards of 15/12. Lengths in mm, angles in degrees.

use nsd_rec_model::{Point, Range, Stitches};

use crate::geom::{dist, median, point_segment};

/// Pieces sewn within this many records of each other are one.
const SAME_PIECE: usize = 4;
/// Fewer passes are no column.
const LEAST: usize = 3;
/// Passes on each side that take part in a local measure.
const WINDOW: usize = 5;
/// Ends of two pieces that go on into each other: greatest distance between
/// their edges, least angle between the ways they go off.
const TOUCH: f64 = 1.5;
const ONWARDS: f64 = 155.0;
/// The same where the edges meet within half a millimetre.
const ONWARDS_MET: f64 = 140.0;

/// One way across the column, from edge to edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pass {
    pub from: Point,
    pub to: Point,
    /// Records of its stitches.
    pub records: Range,
}

impl Pass {
    fn middle(&self) -> Point {
        [
            (self.from[0] + self.to[0]) / 2.0,
            (self.from[1] + self.to[1]) / 2.0,
        ]
    }

    fn vector(&self) -> Point {
        [self.to[0] - self.from[0], self.to[1] - self.from[1]]
    }

    pub fn width(&self) -> f64 {
        dist(self.from, self.to)
    }
}

/// A column: its passes in order along it, whatever the order of sewing.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub passes: Vec<Pass>,
    /// The pieces it was sewn in, in the order of sewing.
    pub pieces: Vec<Range>,
    /// A sparse zigzag under a later column of the cover: its underlay.
    pub underlay: bool,
}

impl Column {
    fn new(passes: Vec<Pass>) -> Column {
        let records = Range(passes[0].records.0, passes[passes.len() - 1].records.1);
        Column {
            passes,
            pieces: vec![records],
            underlay: false,
        }
    }

    /// Both edges, from end to end: `rails.0[k]`–`rails.1[k]` is pass k.
    pub fn rails(&self) -> (Vec<Point>, Vec<Point>) {
        let (mut a, mut b): (Vec<Point>, Vec<Point>) = (Vec::new(), Vec::new());
        for p in &self.passes {
            let straight = match (a.last(), b.last()) {
                (Some(x), Some(y)) => {
                    dist(*x, p.from) + dist(*y, p.to) <= dist(*x, p.to) + dist(*y, p.from)
                }
                _ => true,
            };
            let (x, y) = if straight {
                (p.from, p.to)
            } else {
                (p.to, p.from)
            };
            a.push(x);
            b.push(y);
        }
        (a, b)
    }

    /// Length along the middle of the column.
    fn length(&self) -> f64 {
        let mut m: Vec<Point> = self.passes.iter().map(Pass::middle).collect();
        // Every second one: the middles of a zigzag wave.
        m = m.into_iter().step_by(2).collect();
        m.windows(2).map(|w| dist(w[0], w[1])).sum()
    }
}

/// The columns of a cover, in the order in which they begin.
pub fn columns(st: &Stitches, records: &[Range], direction_break: f64) -> Vec<Column> {
    let mut ranges: Vec<Range> = Vec::new();
    for r in records {
        match ranges.last_mut() {
            Some(l) if r.0 - l.1 <= SAME_PIECE => l.1 = r.1,
            _ => ranges.push(*r),
        }
    }
    let mut out: Vec<Column> = Vec::new();
    for r in ranges {
        for passes in without_ways(passes(st, r)) {
            let cuts = cuts(&passes, direction_break);
            for w in cuts.windows(2) {
                let piece = trimmed(&passes[w[0]..w[1]]);
                if piece.len() >= LEAST {
                    out.push(Column::new(piece.to_vec()));
                }
            }
        }
    }
    underlay(&mut out);
    let mut out = join(out, direction_break);
    absorb(&mut out, direction_break);
    out
}

fn passes(st: &Stitches, r: Range) -> Vec<Pass> {
    let at = |i: usize| [st.records[i].x, st.records[i].y];
    let sewn: Vec<usize> = (r.0..=r.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .collect();
    let mut out: Vec<Pass> = Vec::new();
    let mut last = [0.0, 0.0];
    for w in sewn.windows(2) {
        let (p, q) = (at(w[0]), at(w[1]));
        if p == q {
            continue;
        }
        let v = [q[0] - p[0], q[1] - p[1]];
        let on = last[0] * v[0] + last[1] * v[1] > 0.0;
        match out.last_mut() {
            Some(l) if on => {
                l.to = q;
                l.records.1 = w[1];
            }
            _ => out.push(Pass {
                from: p,
                to: q,
                records: Range(w[1], w[1]),
            }),
        }
        last = v;
    }
    out
}

/// A pass that goes far from the one before and leads to another far one is
/// the way to the other end of a column sewn in two halves.
fn without_ways(p: Vec<Pass>) -> Vec<Vec<Pass>> {
    let gap = |a: &Pass, b: &Pass| dist(a.middle(), b.middle());
    let steps: Vec<f64> = p.windows(2).map(|w| gap(&w[0], &w[1])).collect();
    let widths: Vec<f64> = p.iter().map(Pass::width).collect();
    // The middles of split passes wave with the width of the column.
    let far = [
        5.0 * median(&steps).unwrap_or(0.0),
        0.5 * median(&widths).unwrap_or(0.0),
    ]
    .into_iter()
    .fold(1.0, f64::max);
    let n = p.len();
    let mut out = vec![Vec::new()];
    for (i, pass) in p.iter().enumerate() {
        let before = i > 0 && steps[i - 1] > far;
        let after = i + 1 < n && steps[i] > far;
        if before && after {
            out.push(Vec::new());
            continue;
        }
        if before && !out[out.len() - 1].is_empty() {
            out.push(Vec::new());
        }
        let last = out.len() - 1;
        out[last].push(*pass);
    }
    out
}

/// Without the beginning of a way at the ends: a few passes that go on in
/// long steps, or one or two stubs much shorter than the passes next to them.
fn trimmed(mut p: &[Pass]) -> &[Pass] {
    let steps: Vec<f64> = (p.windows(2))
        .map(|w| dist(w[0].middle(), w[1].middle()))
        .collect();
    let far = 0.8_f64.max(4.0 * median(&steps).unwrap_or(0.0));
    let (n, reach) = (steps.len(), WINDOW + 1);
    if n > 4 * WINDOW {
        let last = (n - reach..n).find(|&i| steps[i] > far).unwrap_or(n);
        let first = (0..reach).rev().find(|&i| steps[i] > far);
        p = &p[first.map_or(0, |i| i + 1)..=last];
    }
    let stub = |tip: &Pass, next: &[Pass]| {
        let w: Vec<f64> = next.iter().map(Pass::width).collect();
        median(&w).is_some_and(|m| tip.width() < 0.7 * m)
    };
    for _ in 0..2 {
        if p.len() > 2 * LEAST && stub(&p[0], &p[1..4]) {
            p = &p[1..];
        }
        let n = p.len();
        if n > 2 * LEAST && stub(&p[n - 1], &p[n - 4..n - 1]) {
            p = &p[..n - 1];
        }
    }
    p
}

/// Angle between two orientations, 0–90.
fn between(a: f64, b: f64) -> f64 {
    let d = (a - b).abs() % 180.0;
    d.min(180.0 - d)
}

/// Orientation of some passes together, weighted with their length.
fn orientation(p: &[Pass]) -> f64 {
    let (mut c, mut s) = (0.0, 0.0);
    for v in p.iter().map(Pass::vector) {
        let a = 2.0 * libm::atan2(v[1], v[0]);
        let l = libm::hypot(v[0], v[1]);
        c += l * libm::cos(a);
        s += l * libm::sin(a);
    }
    (libm::atan2(s, c).to_degrees() / 2.0).rem_euclid(180.0)
}

/// Where the passes of a piece are cut, both ends included.
fn cuts(p: &[Pass], direction_break: f64) -> Vec<usize> {
    let n = p.len();
    let turn: Vec<f64> = (0..n)
        .map(|i| orientation(&p[i.saturating_sub(1)..(i + 2).min(n)]))
        .collect();
    let mut out = vec![0];
    // A jump of direction, not a fan that turns little by little.
    for i in 2..n.saturating_sub(1) {
        let before = &turn[i.saturating_sub(WINDOW - 1)..i - 1];
        let after = &turn[i + 1..(i + WINDOW).min(n)];
        let (Some(a), Some(b)) = (before.last(), after.first()) else {
            continue;
        };
        let jump = between(*a, *b);
        let steps = before.windows(2).chain(after.windows(2));
        let gradual = steps.map(|w| between(w[0], w[1])).fold(0.0, f64::max);
        let far = i - out[out.len() - 1] >= LEAST;
        if jump > direction_break && gradual < jump / 2.0 && far {
            out.push(i);
        }
    }
    // The sewing turns back, the stitches keep their direction.
    let mut back: Vec<(f64, usize)> = Vec::new();
    for i in WINDOW..n.saturating_sub(WINDOW) {
        let (a, m, b) = (p[i - WINDOW], p[i], p[i + WINDOW]);
        let t = turn[i].to_radians();
        let across =
            |u: Point, v: Point| (v[1] - u[1]) * libm::cos(t) - (v[0] - u[0]) * libm::sin(t);
        let before = across(a.middle(), m.middle());
        let after = across(m.middle(), b.middle());
        let least = before.abs().min(after.abs());
        let same = between(turn[i - WINDOW], turn[i + WINDOW]) < direction_break;
        if before * after < 0.0 && least > 0.4 && same {
            back.push((least, i));
        }
    }
    back.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, i) in back {
        if out.iter().all(|c| c.abs_diff(i) >= 2 * WINDOW) {
            out.push(i);
        }
    }
    out.sort_unstable();
    out.push(n);
    out
}

/// A zigzag of few passes along a later column of many is under it (510).
fn underlay(columns: &mut [Column]) {
    for i in 0..columns.len() {
        let a = &columns[i];
        let under = columns[i + 1..].iter().any(|b| {
            let alike = (0.8..=1.25).contains(&(a.length() / b.length().max(0.1)));
            let ends = [&a.passes[0], &a.passes[a.passes.len() - 1]].map(Pass::middle);
            let along = ends.iter().all(|e| {
                let near = b.passes.iter().map(|p| dist(*e, p.middle()));
                near.fold(f64::INFINITY, f64::min) <= 2.0
            });
            alike && along && b.passes.len() >= 2 * a.passes.len()
        });
        columns[i].underlay = under;
    }
}

/// A few passes back over a column, at the end of it, are of the column.
fn absorb(columns: &mut Vec<Column>, direction_break: f64) {
    let mut i = 0;
    while i < columns.len() {
        let a = &columns[i];
        let over = |b: &Column| {
            let inside = |p: &&Pass| {
                let alike = |q: &&Pass| {
                    between(orientation(&[**p]), orientation(&[**q])) <= direction_break
                };
                let reach = |e: Point| {
                    let near = b.passes.iter().filter(alike);
                    near.map(|q| point_segment(e, q.from, q.to).0)
                        .fold(f64::INFINITY, f64::min)
                };
                reach(p.from).max(reach(p.to)) <= 0.5
            };
            let covered = a.passes.iter().filter(inside).count();
            10 * covered >= 9 * a.passes.len()
        };
        let into = (0..columns.len()).find(|&j| {
            let b = &columns[j];
            j != i && b.underlay == a.underlay && b.passes.len() >= 2 * a.passes.len() && over(b)
        });
        if let Some(j) = into {
            let a = columns.remove(i);
            let b = &mut columns[if j > i { j - 1 } else { j }];
            b.pieces.extend(a.pieces);
            b.pieces.sort_unstable_by_key(|r| r.0);
            i = 0;
        } else {
            i += 1;
        }
    }
}

/// One end of a column: its last pass and the way into the column.
fn end(c: &Column, last: bool) -> (Pass, Point, f64) {
    let n = c.passes.len();
    let k = (2 * WINDOW).min(n - 1);
    let (tip, inner) = if last {
        (&c.passes[n - 2..], &c.passes[n - 1 - k..n + 1 - k])
    } else {
        (&c.passes[..2], &c.passes[k - 1..k + 1])
    };
    let mid = |p: &[Pass]| {
        let (a, b) = (p[0].middle(), p[1].middle());
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    };
    let (a, b) = (mid(tip), mid(inner));
    let pass = if last { c.passes[n - 1] } else { c.passes[0] };
    (pass, [b[0] - a[0], b[1] - a[1]], orientation(tip))
}

/// Pieces that go on into each other become one column.
fn join(mut columns: Vec<Column>, direction_break: f64) -> Vec<Column> {
    loop {
        let mut best: Option<(f64, usize, usize, bool, bool)> = None;
        for i in 0..columns.len() {
            for j in i + 1..columns.len() {
                if columns[i].underlay != columns[j].underlay {
                    continue;
                }
                for (x, y) in [(true, false), (true, true), (false, false), (false, true)] {
                    let (p, u, a) = end(&columns[i], x);
                    let (q, v, b) = end(&columns[j], y);
                    let gap = |from: Point, to: Point| dist(p.from, from).max(dist(p.to, to));
                    let gap = gap(q.from, q.to).min(gap(q.to, q.from));
                    let dot = u[0] * v[0] + u[1] * v[1];
                    let cross = u[0] * v[1] - u[1] * v[0];
                    let apart = libm::atan2(cross, dot).abs().to_degrees();
                    let least = if gap <= 0.5 { ONWARDS_MET } else { ONWARDS };
                    let on = apart >= least && between(a, b) <= direction_break;
                    if on && gap <= TOUCH && best.is_none_or(|k| gap < k.0) {
                        best = Some((gap, i, j, x, y));
                    }
                }
            }
        }
        let Some((_, i, j, x, y)) = best else {
            return columns;
        };
        let other = columns.remove(j);
        let one = &mut columns[i];
        // One after the other: …one → other….
        let (mut a, mut b) = (std::mem::take(&mut one.passes), other.passes);
        if !x {
            a.reverse();
        }
        if y {
            b.reverse();
        }
        // Where the two overlap, the first one is enough.
        let tip = a[a.len() - 1].middle();
        let from = a[a.len().saturating_sub(2 * WINDOW)].middle();
        let behind = |p: &Pass| {
            let m = p.middle();
            (m[0] - tip[0]) * (tip[0] - from[0]) + (m[1] - tip[1]) * (tip[1] - from[1]) <= 0.0
        };
        let over = b.iter().take_while(|p| behind(p)).count();
        a.extend(b.drain(over.min(b.len() - 1)..));
        one.passes = a;
        one.pieces.extend(other.pieces);
        one.pieces.sort_unstable_by_key(|r| r.0);
    }
}
