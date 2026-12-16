//! A running line that goes over itself, taken apart into what was drawn
//! (CONTRATTO.md §2.4, M3B): a ring sewn more than once is one ring with its
//! passes, what leaves it is a line of its own, a star stays as it is sewn.

use std::collections::BTreeMap;

use nsd_rec_model::Point;

use crate::geom::{dist, length, orientation, orientation_diff, turn};

/// A piece of the drawing.
#[derive(Debug, Clone)]
pub struct Stroke {
    pub line: Vec<Point>,
    pub closed: bool,
    pub repeats: u64,
    /// A star or a scribble: sharp turns only.
    pub sharp: bool,
    /// Where other strokes touch it.
    pub touches: Vec<Point>,
    /// The points of the path sewn on it.
    pub points: Vec<usize>,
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

/// The strokes of `path`, in sewing order; None if it does not go over itself
/// the way a drawing does.
pub fn strokes(path: &[Point]) -> Option<Vec<Stroke>> {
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
    let n = path.len();
    let back: Vec<Point> = path.iter().rev().copied().collect();
    let a = read(path);
    let b = read(&back);
    // The line is the pass the others are nearest to.
    let (mut out, turned) = match (a, b) {
        (Some(a), Some(b)) if b.1 < a.1 => (b.0, true),
        (Some(a), _) => (a.0, false),
        (None, b) => (b?.0, true),
    };
    if turned {
        for s in &mut out {
            s.line.reverse();
            // The stitch that ended at a point begins there now.
            for p in &mut s.points {
                *p = n - *p;
            }
            s.points.sort_unstable();
        }
    }
    // In the order of the middle of their stitches: a first touch is not yet
    // the stroke.
    out.sort_by_key(|s| s.points.get(s.points.len() / 2).copied());
    out.iter().all(|s| !s.points.is_empty()).then_some(out)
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
            touches: Vec::new(),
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
        a.touches.extend(b.touches);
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
    let mut touches: Vec<(usize, Point)> = Vec::new();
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
    for &(a, b) in &own {
        for j in [before(a), after(b)].into_iter().flatten() {
            touches.push((j, s[j].p));
        }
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
        let here = touches.iter().filter(|t| (a..=b).contains(&t.0));
        out.push(Stroke {
            line: l,
            closed,
            repeats: mean.round().max(1.0) as u64,
            sharp: false,
            touches: here.map(|t| t.1).collect(),
            points,
        });
    }
    out
}
