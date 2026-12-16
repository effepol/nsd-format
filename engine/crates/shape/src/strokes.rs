//! Running stitch as it was drawn, as far as a machine file can tell
//! (CONTRATTO.md §2.4, M3B; Signor Poletti, 16/12): what is attached is one
//! path. A dot sewn on its own is an object, the thread from one dot to the
//! next a join. A ring gone over again is drawn once, and the path through it
//! and all that hangs on it goes back over itself as little as it can.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use nsd_rec_model::{Node, Point, SubPath};
use serde_json::Map;

use crate::geom::{dist, length, orientation, orientation_diff, turn};
use crate::outline::smooth_line;

/// A part of a running line.
#[derive(Debug, Clone)]
pub enum Part {
    /// A star: its penetrations from the first to the last.
    Dot(usize, usize),
    /// Drawn as it is sewn, from the first to the last point.
    Line(usize, usize),
    /// Passes over one another brought together: one path, gone over
    /// `repeats` times.
    Route {
        points: (usize, usize),
        path: SubPath,
        repeats: u64,
    },
}

/// A line of the drawing, inside the search of a route.
#[derive(Debug, Clone)]
struct Stroke {
    line: Vec<Point>,
    closed: bool,
    repeats: u64,
    /// A scribble: sharp turns only.
    sharp: bool,
    /// The points of the path sewn on it.
    points: Vec<usize>,
}

/// Distance between two samples of the path, mm.
const STEP: f64 = 0.25;
/// Two passes of one line are this near at most, mm, and this parallel; part
/// of the way they are as near as `TOUCH`, or they are two lines side by side.
const NEAR: f64 = 1.0;
const PARALLEL: f64 = 30.0;
const TOUCH: f64 = 0.25;
const TOUCH_SHARE: f64 = 0.2;
/// A stretch shorter than this is not a stroke, mm.
const SHORT: f64 = 2.0;
/// A scrap that is no stroke on its own, mm.
const SCRAP: f64 = 1.0;
/// The same stitch is not its own second pass within this length, mm.
const AWAY: f64 = 4.0;
/// Sharp turns of a star, degrees, and how many.
const SHARP: f64 = 100.0;
const SPIKES: usize = 6;
/// A turn after which the path goes back over itself, degrees.
const BACK: f64 = 150.0;
/// The number of passes must hold this long to cut a line, mm.
const CHANGE: f64 = 8.0;
/// Two strokes are one when they meet this near (mm), go on this straight
/// (degrees) and differ by one pass at most.
const MEET: f64 = 0.6;
const STRAIGHT: f64 = 30.0;
/// A path shorter than this is not taken apart, mm.
const LEAST: f64 = 40.0;
/// Share of the path sewn more than once, and the most strokes and passes:
/// beyond, the path is not a drawing gone over again.
const AGAIN: f64 = 0.25;
const MOST_STROKES: usize = 24;
const MOST_PASSES: f64 = 4.5;

#[derive(Clone, Copy)]
struct Sample {
    p: Point,
    angle: f64,
    /// Length of the path up to here, and the times it turned back.
    at: f64,
    turns: usize,
    /// The point of the path its stitch ends at.
    point: usize,
    stretch: usize,
}

/// A dot: its stitches go across its middle, so it is no wider than this many
/// of them.
const ACROSS: f64 = 0.75;
/// A stretch between two dots this long at most (mm), and at most this many
/// times the straight way, is a way and not a line.
const WAY: f64 = 15.0;
const WAY_ROUND: f64 = 1.5;
/// A ring gone over again is what the drawing is about when it is this share
/// of its lines.
const RING: f64 = 0.4;
/// More ends that meet oddly than these are not looked at.
const ODD: usize = 10;
/// A corner of a line, degrees; how near its curves keep to it, mm.
const CORNER: f64 = 30.0;
const KEEP: f64 = 0.08;

/// The parts of `path` in sewing order; None if it is one line as it is.
pub fn parts(path: &[Point]) -> Option<Vec<Part>> {
    let n = path.len();
    let dots: Vec<(usize, usize)> = (sharp_parts(path).0.into_iter())
        .filter_map(|(a, b)| dot(path, a, b))
        .collect();
    // One dot with its first and last stitch: nothing else is drawn.
    if let [(a, b)] = dots[..] {
        if wide(path) <= 1.5 * wide(&path[a..=b]) {
            return None;
        }
    }
    let mut out = Vec::new();
    let mut from = 0;
    let rest = |a: usize, b: usize, out: &mut Vec<Part>| {
        if b <= a {
            return;
        }
        let long = length(&path[a..=b]);
        // From a dot to the next, or to the first one from where the thread
        // came in.
        let beside = !dots.is_empty() && b < n - 1;
        let straight = long <= WAY_ROUND * dist(path[a], path[b]);
        if beside && long <= WAY && straight {
            return;
        }
        out.push(match merged(&path[a..=b]) {
            Some((path, repeats)) => Part::Route {
                points: (a, b),
                path,
                repeats,
            },
            None => Part::Line(a, b),
        });
    };
    for &(a, b) in &dots {
        rest(from, a, &mut out);
        out.push(Part::Dot(a, b));
        from = b;
    }
    rest(from, n - 1, &mut out);
    let whole = matches!(out[..], [Part::Line(..) | Part::Dot(..)]);
    (!out.is_empty() && !whole).then_some(out)
}

/// The greater side of the box around `p`.
fn wide(p: &[Point]) -> f64 {
    let side = |d: usize| {
        let v = || p.iter().map(|q| q[d]);
        v().fold(f64::NEG_INFINITY, f64::max) - v().fold(f64::INFINITY, f64::min)
    };
    side(0).max(side(1))
}

/// The dot between two points of the path, without the stitches that come to
/// it and leave it.
fn dot(path: &[Point], mut a: usize, mut b: usize) -> Option<(usize, usize)> {
    while b - a >= SPIKES {
        let p = &path[a..=b];
        let n = p.len() as f64;
        let c = [0, 1].map(|d| p.iter().map(|q| q[d]).sum::<f64>() / n);
        let mut far: Vec<f64> = p.iter().map(|q| dist(*q, c)).collect();
        let (first, last) = (far[0], far[far.len() - 1]);
        far.sort_by(f64::total_cmp);
        let (middle, most) = (far[far.len() / 2], far[far.len() - 1]);
        if first.max(last) > 1.5 * middle {
            if first > last {
                a += 1;
            } else {
                b -= 1;
            }
            continue;
        }
        return (most <= ACROSS * length(p) / (n - 1.0)).then_some((a, b));
    }
    None
}

/// `path` as one route over its lines, if it goes round a ring again.
fn merged(path: &[Point]) -> Option<(SubPath, u64)> {
    if length(path) < LEAST {
        return None;
    }
    // A quick look first: most long paths never go over themselves.
    let (_, stretches) = sharp_parts(path);
    let rough = sample(path, &stretches, 4.0 * STEP);
    let again = passes(&rough).iter().filter(|l| l.is_some()).count();
    if (again as f64) < 0.7 * AGAIN * rough.len() as f64 {
        return None;
    }
    let back: Vec<Point> = path.iter().rev().copied().collect();
    // The line is the pass the others are nearest to.
    let strokes = match (read(path), read(&back)) {
        (Some(a), Some(b)) if b.1 < a.1 => b.0,
        (Some(a), _) => a.0,
        (None, b) => b?.0,
    };
    let all: f64 = strokes.iter().map(|s| length(&s.line)).sum();
    let ring = |s: &&Stroke| s.closed && s.repeats > 1;
    let rings: f64 = strokes.iter().filter(ring).map(|s| length(&s.line)).sum();
    if rings < RING * all {
        return None;
    }
    let (route, long) = route(&strokes, path[0])?;
    let repeats = (length(path) / long).round().max(1.0) as u64;
    Some((route, repeats))
}

/// A stretch of line between two junctions.
struct Edge {
    ends: [usize; 2],
    long: f64,
    nodes: Vec<Node>,
}

/// One path over all the strokes, from where the thread came in, going back
/// over as little as it can; and its length.
fn route(strokes: &[Stroke], from: Point) -> Option<(SubPath, f64)> {
    let (edges, start) = edges(strokes, from);
    let n = edges.iter().flat_map(|e| e.ends).max()? + 1;
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (k, e) in edges.iter().enumerate() {
        at[e.ends[0]].push(k);
        at[e.ends[1]].push(k);
    }
    let other = |k: usize, v: usize| edges[k].ends[usize::from(edges[k].ends[0] == v)];
    // The shortest ways from a junction: length in microns, edge come by.
    let ways = |from: usize| -> Vec<(u64, usize)> {
        let mut best = vec![(u64::MAX, usize::MAX); n];
        best[from].0 = 0;
        let mut open = BinaryHeap::from([Reverse((0_u64, from))]);
        while let Some(Reverse((c, v))) = open.pop() {
            if c > best[v].0 {
                continue;
            }
            for &k in &at[v] {
                let c = c + (edges[k].long * 1000.0).round() as u64 + 1;
                let w = other(k, v);
                if c < best[w].0 {
                    best[w] = (c, k);
                    open.push(Reverse((c, w)));
                }
            }
        }
        best
    };
    if ways(0).iter().any(|w| w.0 == u64::MAX) {
        return None;
    }
    // It begins at `start` and ends at another junction where an odd number
    // of lines meet, or at `start` again.
    let odd: Vec<usize> = (0..n)
        .filter(|&v| (at[v].len() % 2 == 1) != (v == start))
        .collect();
    if odd.len() > ODD {
        return None;
    }
    let far: Vec<Vec<(u64, usize)>> = odd.iter().map(|&v| ways(v)).collect();
    // One of them is the end; the others go in pairs, joined by going over
    // the lines between them again.
    let cost = |i: usize, j: usize| far[i][odd[j]].0;
    let all: Vec<usize> = (0..odd.len()).collect();
    let (_, pairs) = pair(&all, odd.len() % 2 == 1, &cost);
    let mut left: Vec<usize> = vec![1; edges.len()];
    for &(i, j) in &pairs {
        let mut v = odd[j];
        while v != odd[i] {
            let k = far[i][v].1;
            left[k] += 1;
            v = other(k, v);
        }
    }
    // One trail over every edge as many times as it must.
    let mut trail: Vec<(usize, usize)> = Vec::new();
    let mut open: Vec<(usize, usize)> = vec![(start, usize::MAX)];
    while let Some(&(v, by)) = open.last() {
        if let Some(&k) = at[v].iter().find(|&&k| left[k] > 0) {
            left[k] -= 1;
            open.push((other(k, v), k));
        } else {
            open.pop();
            trail.push((v, by));
        }
    }
    // Backwards: every entry says the edge that comes to it.
    let mut nodes: Vec<Node> = Vec::new();
    let mut long = 0.0;
    for &(v, by) in &trail {
        if by == usize::MAX {
            continue;
        }
        long += edges[by].long;
        let mut part = edges[by].nodes.clone();
        if edges[by].ends[0] != v {
            part.reverse();
            for x in &mut part {
                std::mem::swap(&mut x.i, &mut x.o);
            }
        }
        if let Some(l) = nodes.last_mut() {
            l.o = part.remove(0).o;
        }
        nodes.extend(part);
    }
    let closed = nodes.len() > 3 && nodes[0].p == nodes[nodes.len() - 1].p;
    if closed {
        let last = nodes.pop().expect("a node");
        nodes[0].i = last.i;
    }
    let path = SubPath {
        closed,
        nodes,
        extra: Map::new(),
    };
    Some((path, long))
}

/// The cheapest way to put `all` in pairs; with `alone` one of them has none.
fn pair(
    all: &[usize],
    alone: bool,
    cost: &impl Fn(usize, usize) -> u64,
) -> (u64, Vec<(usize, usize)>) {
    let Some((&first, others)) = all.split_first() else {
        return (0, Vec::new());
    };
    let mut best = if alone {
        pair(others, false, cost)
    } else {
        (u64::MAX, Vec::new())
    };
    for k in 0..others.len() {
        let mut rest = others.to_vec();
        let with = rest.remove(k);
        let (c, mut p) = pair(&rest, alone, cost);
        let c = c.saturating_add(cost(first, with));
        if c < best.0 {
            p.push((first, with));
            best = (c, p);
        }
    }
    best
}

/// The strokes cut where others meet them and where the thread comes in at
/// `from`, with their junctions; and the junction of `from`.
fn edges(strokes: &[Stroke], from: Point) -> (Vec<Edge>, usize) {
    // Every end goes to the nearest point of another stroke (of a scribble
    // only its ends).
    let mut same: Vec<[(usize, usize); 2]> = Vec::new();
    for (i, s) in strokes.iter().enumerate().filter(|s| !s.1.closed) {
        for e in [0, s.line.len() - 1] {
            let mut best: Option<(f64, usize, usize)> = None;
            for (j, t) in strokes.iter().enumerate().filter(|t| t.0 != i) {
                for (k, p) in t.line.iter().enumerate() {
                    if t.sharp && k > 0 && k + 1 < t.line.len() {
                        continue;
                    }
                    let d = dist(s.line[e], *p);
                    if d <= NEAR && best.is_none_or(|b| d < b.0) {
                        best = Some((d, j, k));
                    }
                }
            }
            if let Some((_, j, k)) = best {
                same.push([(i, e), (j, k)]);
            }
        }
    }
    // And where two lines cross.
    for (i, s) in strokes.iter().enumerate().filter(|s| !s.1.sharp) {
        for (j, t) in strokes.iter().enumerate().skip(i + 1) {
            if t.sharp {
                continue;
            }
            let mut best: Option<(f64, usize, usize)> = None;
            for (k, p) in s.line.iter().enumerate() {
                let near = (t.line.iter().enumerate())
                    .map(|(l, q)| (dist(*p, *q), l))
                    .fold((f64::INFINITY, 0), |m, x| if x.0 < m.0 { x } else { m });
                if near.0 <= TOUCH {
                    if best.is_none_or(|b| near.0 < b.0) {
                        best = Some((near.0, k, near.1));
                    }
                } else if let Some((_, k, l)) = best.take() {
                    same.push([(i, k), (j, l)]);
                }
            }
            if let Some((_, k, l)) = best {
                same.push([(i, k), (j, l)]);
            }
        }
    }
    // Junctions: ends and cuts that are one place.
    let mut place: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (i, s) in strokes.iter().enumerate() {
        if !s.closed {
            let k = place.len();
            place.insert((i, 0), k);
            place.insert((i, s.line.len() - 1), k + 1);
        }
    }
    let mut begin = (f64::INFINITY, (0, 0));
    for (i, s) in strokes.iter().enumerate() {
        for (k, p) in s.line.iter().enumerate() {
            let free = !s.sharp || k == 0 || k + 1 == s.line.len();
            if free && dist(*p, from) < begin.0 {
                begin = (dist(*p, from), (i, k));
            }
        }
    }
    for p in same.iter().flatten().chain([&begin.1]) {
        let k = place.len();
        place.entry(*p).or_insert(k);
    }
    for (i, s) in strokes.iter().enumerate() {
        let k = place.len();
        if s.closed && !place.keys().any(|p| p.0 == i) {
            place.insert((i, 0), k);
        }
    }
    for [a, b] in &same {
        let (x, y) = (place[a], place[b]);
        for v in place.values_mut() {
            if *v == x {
                *v = y;
            }
        }
    }
    let names: BTreeMap<usize, usize> = {
        let mut all: Vec<usize> = place.values().copied().collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter().enumerate().map(|(k, v)| (v, k)).collect()
    };
    // A junction is where the line that goes through it is.
    let mut spot: BTreeMap<usize, (bool, Point)> = BTreeMap::new();
    for (&(i, k), v) in &place {
        let s = &strokes[i];
        let through = s.closed || (k > 0 && k + 1 < s.line.len());
        let own = spot.entry(names[v]).or_insert((through, s.line[k]));
        if through && !own.0 {
            *own = (true, s.line[k]);
        }
    }
    let mut out = Vec::new();
    for (i, s) in strokes.iter().enumerate() {
        let cuts: Vec<(usize, usize)> = (place.range((i, 0)..(i + 1, 0)))
            .map(|(k, v)| (k.1, names[v]))
            .collect();
        let mut add = |line: Vec<Point>, a: usize, b: usize| {
            let mut line = line;
            let last = line.len() - 1;
            line[0] = spot[&a].1;
            line[last] = spot[&b].1;
            let long = length(&line);
            if long < 1e-6 {
                return;
            }
            let nodes = if s.sharp {
                line.iter().map(|p| Node::at(r4(*p))).collect()
            } else {
                smooth_line(&line, false, KEEP, CORNER).nodes
            };
            out.push(Edge {
                ends: [a, b],
                long,
                nodes,
            });
        };
        for w in cuts.windows(2) {
            add(s.line[w[0].0..=w[1].0].to_vec(), w[0].1, w[1].1);
        }
        if s.closed {
            let (first, last) = (cuts[0], cuts[cuts.len() - 1]);
            let mut line = s.line[last.0..].to_vec();
            line.extend(&s.line[..=first.0]);
            add(line, last.1, first.1);
        }
    }
    (out, names[&place[&begin.1]])
}

fn r4(p: Point) -> Point {
    p.map(|v| (v * 1e4).round() / 1e4)
}

/// The strokes, and how far on average the passes are from their lines.
fn read(path: &[Point]) -> Option<(Vec<Stroke>, f64)> {
    let (stars, stretches) = sharp_parts(path);
    let samples = sample(path, &stretches, STEP);
    let mut line = passes(&samples);
    smooth(&samples, &mut line);
    let again = line.iter().filter(|l| l.is_some()).count();
    if (again as f64) < AGAIN * samples.len() as f64 {
        return None;
    }
    let mut out = curves(&samples, &line);
    for (a, b) in stars {
        out.push(Stroke {
            line: path[a..=b].to_vec(),
            closed: false,
            repeats: 1,
            sharp: true,
            points: (a + 1..=b).collect(),
        });
    }
    join(&mut out);
    // A scrap between two strokes goes with the one sewn before it.
    out.sort_by_key(|s| s.points.first().copied());
    let mut k = 0;
    while k < out.len() {
        if out.len() > 1 && !out[k].sharp && length(&out[k].line) < SCRAP {
            let points = out.remove(k).points;
            let to = k.saturating_sub(1);
            out[to].points.extend(points);
            out[to].points.sort_unstable();
        } else {
            k += 1;
        }
    }
    let many = out.iter().any(|s| s.repeats as f64 > MOST_PASSES);
    if many || out.len() > MOST_STROKES {
        return None;
    }
    let off = (samples.iter().zip(&line))
        .filter_map(|(s, l)| l.map(|l| dist(s.p, samples[l].p)))
        .sum::<f64>();
    Some((out, off / again.max(1) as f64))
}

/// Strokes that go on one into the other become one.
fn join(all: &mut Vec<Stroke>) {
    // The end of a line, and the direction it comes out with.
    let end = |s: &Stroke, last: bool| -> (Point, f64) {
        let l: Vec<Point> = if last {
            s.line.iter().rev().copied().collect()
        } else {
            s.line.clone()
        };
        let far = l.iter().find(|p| dist(**p, l[0]) >= 1.5);
        let far = *far.unwrap_or(&l[l.len() - 1]);
        let v = [l[0][0] - far[0], l[0][1] - far[1]];
        (l[0], libm::atan2(v[1], v[0]).to_degrees())
    };
    loop {
        let mut best: Option<(f64, usize, bool, usize, bool)> = None;
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                let (a, b) = (&all[i], &all[j]);
                let line = |s: &Stroke| !s.closed && !s.sharp && s.line.len() > 1;
                if !line(a) || !line(b) || a.repeats.abs_diff(b.repeats) > 1 {
                    continue;
                }
                for (x, y) in [(false, false), (false, true), (true, false), (true, true)] {
                    let ((p, u), (q, v)) = (end(a, x), end(b, y));
                    let bend = ((u - v).rem_euclid(360.0) - 180.0).abs();
                    if dist(p, q) <= MEET && bend <= STRAIGHT && best.is_none_or(|b| bend < b.0) {
                        best = Some((bend, i, x, j, y));
                    }
                }
            }
        }
        let Some((_, i, x, j, y)) = best else {
            return;
        };
        let b = all.remove(j);
        let a = &mut all[i];
        let (la, lb) = (length(&a.line), length(&b.line));
        if !x {
            a.line.reverse();
        }
        let mut more = b.line;
        if y {
            more.reverse();
        }
        a.line.extend(more);
        let mean = (la * a.repeats as f64 + lb * b.repeats as f64) / (la + lb).max(1e-9);
        a.repeats = mean.round().max(1.0) as u64;
        a.points.extend(b.points);
        a.points.sort_unstable();
        a.points.dedup();
    }
}

/// The stars, and the stretches of path between them: first and last point.
#[allow(clippy::type_complexity)]
fn sharp_parts(path: &[Point]) -> (Vec<(usize, usize)>, Vec<(usize, usize)>) {
    let n = path.len();
    let sharp: Vec<usize> = (1..n.saturating_sub(1))
        .filter(|&i| turn(path[i - 1], path[i], path[i + 1]) > SHARP)
        .collect();
    let mut stars: Vec<(usize, usize)> = Vec::new();
    let mut k = 0;
    while k < sharp.len() {
        let mut e = k;
        while e + 1 < sharp.len() && sharp[e + 1] - sharp[e] <= 2 {
            e += 1;
        }
        if e + 1 - k >= SPIKES {
            stars.push((sharp[k], sharp[e]));
        }
        k = e + 1;
    }
    let mut rest = Vec::new();
    let mut from = 0;
    for &(a, b) in &stars {
        if a > from {
            rest.push((from, a));
        }
        from = b;
    }
    if from + 1 < n {
        rest.push((from, n - 1));
    }
    (stars, rest)
}

fn sample(path: &[Point], stretches: &[(usize, usize)], step: f64) -> Vec<Sample> {
    let mut out = Vec::new();
    let (mut at, mut turns) = (0.0, 0);
    for (stretch, &(a, b)) in stretches.iter().enumerate() {
        for i in a + 1..=b {
            let (p, q) = (path[i - 1], path[i]);
            let l = dist(p, q);
            if i > a + 1 && turn(path[i - 2], p, q) > BACK {
                turns += 1;
            }
            if l < 1e-9 {
                continue;
            }
            let n = (l / step).ceil() as usize;
            for t in 0..n {
                // Every penetration is a sample: the corners are there.
                let t = (t + 1) as f64 / n as f64;
                out.push(Sample {
                    p: [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t],
                    angle: orientation(p, q),
                    at: at + l * t,
                    turns,
                    point: i,
                    stretch,
                });
            }
            at += l;
        }
        // Two stretches are never one after the other.
        at += 2.0 * AWAY;
    }
    out
}

/// For every sample the one of an earlier pass it lies on, if any.
fn passes(s: &[Sample]) -> Vec<Option<usize>> {
    let cell = |p: Point| [0, 1].map(|d| (p[d] / NEAR).floor() as i64);
    let mut grid: BTreeMap<[i64; 2], Vec<usize>> = BTreeMap::new();
    let mut out: Vec<Option<usize>> = vec![None; s.len()];
    for (i, x) in s.iter().enumerate() {
        let [cx, cy] = cell(x.p);
        let mut best: Option<(f64, usize)> = None;
        for c in (cx - 1..=cx + 1).flat_map(|a| (cy - 1..=cy + 1).map(move |b| [a, b])) {
            for &j in grid.get(&c).into_iter().flatten() {
                let d = dist(x.p, s[j].p);
                if d <= NEAR
                    && (x.at - s[j].at > AWAY || x.turns > s[j].turns)
                    && orientation_diff(x.angle, s[j].angle) <= PARALLEL
                    && best.is_none_or(|b| d < b.0)
                {
                    best = Some((d, j));
                }
            }
        }
        out[i] = best.map(|b| b.1);
        if best.is_none() {
            grid.entry([cx, cy]).or_default().push(i);
        }
    }
    out
}

/// Groups of samples with the same answer, within a stretch.
fn groups(s: &[Sample], line: &[Option<usize>]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for i in 0..s.len() {
        match out.last_mut() {
            Some(g)
                if line[g.1].is_some() == line[i].is_some() && s[g.1].stretch == s[i].stretch =>
            {
                g.1 = i;
            }
            _ => out.push((i, i)),
        }
    }
    out
}

/// Takes away what is too short to be a stroke, and the second lines that run
/// beside a first one without ever touching it.
fn smooth(s: &[Sample], line: &mut [Option<usize>]) {
    for (a, b) in groups(s, line) {
        if line[a].is_none() {
            continue;
        }
        let touch = |i: &usize| line[*i].is_some_and(|j| dist(s[*i].p, s[j].p) <= TOUCH);
        let near = (a..=b).filter(touch).count();
        if s[b].at - s[a].at < SHORT || (near as f64) < TOUCH_SHARE * (b - a + 1) as f64 {
            line[a..=b].fill(None);
        }
    }
    let all = groups(s, line);
    for w in all.windows(3) {
        let (a, b) = w[1];
        let one = s[w[0].0].stretch == s[w[2].0].stretch;
        // Out and back to the same place is a tip, however short.
        let long = s[b].at - s[a].at;
        let tip = long >= SCRAP && s[w[2].0].turns > s[w[0].1].turns;
        if one && line[a].is_none() && long < SHORT && !tip {
            // A wobble of the pass: it stays on the line it was on.
            let on = line[w[0].1];
            line[a..=b].fill(on);
        }
    }
    // What lay on a sample that is no line any more lies on its line.
    for i in 0..line.len() {
        while let Some(next) = line[i].and_then(|j| line[j]) {
            line[i] = Some(next);
        }
    }
}

/// The lines, cut where a pass closes a ring and where the passes change.
fn curves(s: &[Sample], line: &[Option<usize>]) -> Vec<Stroke> {
    let mut over = vec![1.0_f64; s.len()];
    let mut on: Vec<Vec<usize>> = vec![Vec::new(); s.len()];
    for (i, l) in line.iter().enumerate() {
        if let Some(j) = l {
            on[*j].push(i);
        }
    }
    let own: Vec<(usize, usize)> = (groups(s, line).into_iter())
        .filter(|g| line[g.0].is_none())
        .collect();
    let mut pieces: Vec<(usize, usize, bool)> = Vec::new();
    let before = |a: usize| {
        let i = a.checked_sub(1)?;
        (s[i].stretch == s[a].stretch).then(|| line[i]).flatten()
    };
    let after = |b: usize| {
        let same = b + 1 < s.len() && s[b + 1].stretch == s[b].stretch;
        same.then(|| line[b + 1]).flatten()
    };
    for &(a, b) in &own {
        // Passes over every sample, evened out.
        for (i, over) in over.iter_mut().enumerate().take(b + 1).skip(a) {
            let (x, y) = (i.saturating_sub(4).max(a), (i + 4).min(b));
            let n: usize = on[x..=y].iter().map(Vec::len).sum();
            *over = 1.0 + n as f64 / (y - x + 1) as f64;
        }
        let closes = after(b).filter(|j| (a..=b).contains(j));
        let ring = closes.filter(|&j| s[b].at - s[j].at > 2.0 * AWAY);
        let open = match ring {
            Some(j) => {
                pieces.push((j, b, true));
                if s[j].at - s[a].at < SHORT {
                    continue;
                }
                (a, j - 1)
            }
            None => (a, b),
        };
        // Cut where the number of passes changes for good.
        let passes = |i: usize| over[i].round() as i64;
        let mut from = open.0;
        let mut i = open.0 + 1;
        while i <= open.1 {
            let long = (CHANGE / STEP) as usize;
            if passes(i) != passes(from + (i - from) / 2)
                && i - from >= long
                && i + long <= open.1
                && (i..i + long).all(|k| passes(k) == passes(i))
            {
                pieces.push((from, i - 1, false));
                from = i;
            }
            i += 1;
        }
        pieces.push((from, open.1, false));
    }
    let mut out = Vec::new();
    for &(a, b, closed) in &pieces {
        let mut l: Vec<Point> = Vec::new();
        // An end that leaves another line begins on it.
        if !closed {
            let cut = a > 0 && line[a - 1].is_none() && s[a - 1].stretch == s[a].stretch;
            l.extend(before(a).map(|j| s[j].p).or(cut.then(|| s[a - 1].p)));
        }
        l.extend(s[a..=b].iter().map(|x| x.p));
        if !closed {
            l.extend(after(b).map(|j| s[j].p));
        }
        let mean = over[a..=b].iter().sum::<f64>() / (b - a + 1) as f64;
        let mut points: Vec<usize> = (a..=b)
            .flat_map(|i| on[i].iter().copied().chain([i]))
            .map(|i| s[i].point)
            .collect();
        points.sort_unstable();
        points.dedup();
        out.push(Stroke {
            line: l,
            closed,
            repeats: mean.round().max(1.0) as u64,
            sharp: false,
            points,
        });
    }
    out
}
