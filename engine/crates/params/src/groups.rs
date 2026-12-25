//! «Dividi e dirigi» (CONTRATTO.md §2.4, M3B; Signor Poletti, 16/12): the
//! satin columns of one letter as a group, with the shape they came from, the
//! cuts between them and the corners where they lie one over the other. The
//! columns stay as they are; the group is for changing the letter.

use nsd_rec_model::{GroupsConfig, LayerClass, Object, Point, Range, SplitGroup, SubPath};
use nsd_rec_shape::geom::{dist, median, point_polyline, point_segment};
use nsd_rec_shape::outline::smooth_between;
use serde_json::{Map, Value};

use crate::corners;
use crate::report::SHARP;
use crate::sides::sampled;

type Rung = (Point, Point);
type Segment = (Point, Point);

/// How far a point may be from the columns and still be in them, mm.
const HAIR: f64 = 0.05;
/// How far from a line its two sides are looked at; points this near are one;
/// step along a side (mm).
const ASIDE: f64 = 0.02;
const SAME: f64 = 0.06;
/// A gap this wide in an edge is bridged; an open piece of edge this short is
/// nothing, mm.
const JUMP: f64 = 0.25;
const SCRAP: f64 = 2.0;
const STEP: f64 = 0.1;
/// Points on every curve of a side or of the outline.
const FINE: usize = 16;
/// The same where a line ends on a curve.
const CLOSE: usize = 128;

fn add(p: Point, d: Point, k: f64) -> Point {
    [p[0] + k * d[0], p[1] + k * d[1]]
}

fn unit(a: Point, b: Point) -> Point {
    let l = dist(a, b).max(1e-9);
    [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
}

fn dot(u: Point, v: Point) -> f64 {
    u[0] * v[0] + u[1] * v[1]
}

fn cross(a: Point, b: Point, p: Point) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn middle(r: Rung) -> Point {
    [0.5 * (r.0[0] + r.1[0]), 0.5 * (r.0[1] + r.1[1])]
}

/// The stretch of a column between two rungs.
struct Quad {
    p: [Point; 4],
    low: Point,
    high: Point,
}

impl Quad {
    fn new(a: Rung, b: Rung) -> Quad {
        let p = [a.0, b.0, b.1, a.1];
        let min = |d: usize| p.iter().map(|q| q[d]).fold(f64::INFINITY, f64::min);
        let max = |d: usize| p.iter().map(|q| q[d]).fold(f64::NEG_INFINITY, f64::max);
        Quad {
            p,
            low: [min(0), min(1)],
            high: [max(0), max(1)],
        }
    }

    fn holds(&self, q: Point) -> bool {
        if (0..2).any(|d| q[d] < self.low[d] || q[d] > self.high[d]) {
            return false;
        }
        let [a, b, c, d] = self.p;
        let within = |a: Point, b: Point, c: Point| {
            let s = [cross(a, b, q), cross(b, c, q), cross(c, a, q)];
            s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
        };
        within(a, b, c) || within(a, c, d)
    }
}

/// A column: its rungs, its two sides, and where each end points.
struct Piece {
    rungs: Vec<Rung>,
    sides: [Vec<Point>; 2],
    quads: Vec<Quad>,
    ends: [End; 2],
    /// Last record: who is on top.
    last: usize,
    length: f64,
}

#[derive(Clone, Copy)]
struct End {
    cap: Rung,
    mid: Point,
    /// Out of the column.
    out: Point,
    /// On the middle line, a width back.
    back: Point,
    width: f64,
}

fn end(rungs: &[Rung]) -> End {
    let cap = rungs[0];
    let (mid, width) = (middle(cap), dist(cap.0, cap.1));
    let (mut back, mut left) = (mid, width.max(2.0));
    for r in &rungs[1..] {
        let m = middle(*r);
        let l = dist(back, m);
        if l >= left {
            back = add(back, unit(back, m), left);
            break;
        }
        left -= l;
        back = m;
    }
    End {
        cap,
        mid,
        out: unit(back, mid),
        back,
        width,
    }
}

impl Piece {
    fn new(o: &Object) -> Option<Piece> {
        let fine: Vec<Rung> = crate::sides::rungs(o, FINE)?;
        let rungs = match &o.paths[..] {
            [a, b] => a
                .nodes
                .iter()
                .zip(&b.nodes)
                .map(|(a, b)| (a.p, b.p))
                .collect(),
            _ => vec![fine[0], fine[fine.len() - 1]],
        };
        if o.paths[0].closed || fine.len() < 2 {
            return None;
        }
        // The shape, whichever way it is sewn (018: the outline of a group
        // came out or not with the way of its columns).
        let (mut fine, mut rungs): (Vec<Rung>, Vec<Rung>) = (fine, rungs);
        let mid = |r: &Rung| [0.5 * (r.0[0] + r.1[0]), 0.5 * (r.0[1] + r.1[1])];
        let (a, b) = (mid(&fine[0]), mid(&fine[fine.len() - 1]));
        if (a[0], a[1]) > (b[0], b[1]) {
            fine.reverse();
            rungs.reverse();
        }
        let (a, b) = (mid(&fine[0]), mid(&fine[fine.len() - 1]));
        let (r, d) = (fine[0], [b[0] - a[0], b[1] - a[1]]);
        if d[0] * (r.1[1] - r.0[1]) - d[1] * (r.1[0] - r.0[0]) < 0.0 {
            let swap = |r: &mut Rung| *r = (r.1, r.0);
            fine.iter_mut().for_each(swap);
            rungs.iter_mut().for_each(swap);
        }
        // Straight stretches need no points inside.
        let mut kept: Vec<Rung> = vec![fine[0]];
        for w in fine.windows(3) {
            let on = |a: Point, b: Point, c: Point| point_segment(b, a, c).0 < 1e-3;
            let k = kept[kept.len() - 1];
            let same = dist(k.0, w[1].0) / dist(k.0, w[2].0).max(1e-9)
                - dist(k.1, w[1].1) / dist(k.1, w[2].1).max(1e-9);
            if !(on(k.0, w[1].0, w[2].0) && on(k.1, w[1].1, w[2].1) && same.abs() < 1e-3) {
                kept.push(w[1]);
            }
        }
        kept.push(fine[fine.len() - 1]);
        let blank = Piece {
            rungs,
            sides: [Vec::new(), Vec::new()],
            quads: Vec::new(),
            ends: [end(&kept); 2],
            last: o.recognition.records.last().map_or(0, |r| r.1),
            length: 0.0,
        };
        let mut p = blank.of(&kept);
        p.rungs = blank.rungs;
        Some(p)
    }

    /// The column near one end (two widths of it), and the rest: an end may
    /// come back to its own column (the bowl of an R).
    fn apart(&self, e: usize) -> Option<(Piece, Piece)> {
        let all: Vec<Rung> = (self.sides[0].iter().copied())
            .zip(self.sides[1].iter().copied())
            .collect();
        let all: Vec<Rung> = if e == 0 {
            all
        } else {
            all.into_iter().rev().collect()
        };
        let mut way = 0.0;
        let cut = (1..all.len()).find(|&k| {
            way += dist(middle(all[k - 1]), middle(all[k]));
            way >= 2.0 * self.ends[e].width
        })?;
        if cut + 2 > all.len() {
            return None;
        }
        Some((self.of(&all[..=cut]), self.of(&all[cut..])))
    }

    fn of(&self, kept: &[Rung]) -> Piece {
        let turned: Vec<Rung> = kept.iter().rev().copied().collect();
        Piece {
            rungs: Vec::new(),
            sides: [
                kept.iter().map(|r| r.0).collect(),
                kept.iter().map(|r| r.1).collect(),
            ],
            quads: kept.windows(2).map(|w| Quad::new(w[0], w[1])).collect(),
            ends: [end(kept), end(&turned)],
            last: self.last,
            length: (kept.windows(2))
                .map(|w| dist(middle(w[0]), middle(w[1])))
                .sum(),
        }
    }

    fn holds(&self, p: Point) -> bool {
        self.quads.iter().any(|q| q.holds(p))
    }

    /// The end runs out to a point: the column is cut aslant there.
    fn pointed(&self, e: usize) -> bool {
        let wide: Vec<f64> = self.quads.iter().map(|q| dist(q.p[0], q.p[3])).collect();
        let wide = wide.iter().copied().fold(0.0, f64::max);
        self.ends[e].width < 0.4 * wide
    }

    /// The end `e` meets `host`. Two that run out to a point together meet
    /// along their sides, so either corner will do.
    fn meets(&self, e: usize, host: &Piece, touch: f64) -> bool {
        let a = &self.ends[e];
        let at = [a.mid, a.cap.0, a.cap.1];
        let twin = |f: usize| host.pointed(f) && dist(host.ends[f].mid, a.mid) <= SCRAP;
        let two = self.pointed(e) && (twin(0) || twin(1));
        let n = if two { 3 } else { 1 };
        at[..n].iter().any(|q| host.away(*q) <= touch)
    }

    /// How far outside the column, 0 inside.
    fn away(&self, p: Point) -> f64 {
        if self.holds(p) {
            return 0.0;
        }
        let caps = self
            .ends
            .iter()
            .map(|e| point_segment(p, e.cap.0, e.cap.1).0);
        let sides = self.sides.iter().map(|s| point_polyline(p, s).0);
        caps.chain(sides).fold(f64::INFINITY, f64::min)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// An end against the side of another column.
    Cut,
    /// Two ends that go on into one another.
    HeadOn,
    /// Two ends in the same corner, one over the other.
    Lap,
}

/// Where the end of `guest` meets `host`.
struct Meeting {
    kind: Kind,
    guest: usize,
    host: usize,
    /// The end of the guest, and of the host when two ends meet.
    ends: (usize, Option<usize>),
    /// A lap whose ends look away from each other.
    wide: bool,
}

/// Area two columns share, mm², by points a quarter of a millimetre apart.
fn shared(a: &Piece, b: &Piece) -> f64 {
    const CELL: f64 = 0.25;
    let mut n = 0;
    let low = |d: usize| {
        a.quads
            .iter()
            .map(|q| q.low[d])
            .fold(f64::INFINITY, f64::min)
    };
    let high = |d: usize| {
        a.quads
            .iter()
            .map(|q| q.high[d])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let (x0, y0) = (low(0), low(1));
    let cells = |d: usize, from: f64| ((high(d) - from) / CELL) as usize + 1;
    for j in 0..cells(1, y0) {
        for i in 0..cells(0, x0) {
            // Off the grid of 0.1 mm: a side the two have in common is no
            // area, even when it runs aslant through the cells.
            let p = [x0 + (i as f64 + 0.47) * CELL, y0 + (j as f64 + 0.31) * CELL];
            n += usize::from(b.holds(p) && a.holds(p));
        }
    }
    n as f64 * CELL * CELL
}

/// `apart`: columns that do not lie over one another at a wide corner.
fn meetings(p: &[Piece], apart: &[(usize, usize)], cfg: &GroupsConfig) -> Vec<Meeting> {
    let mut out: Vec<Meeting> = Vec::new();
    for i in 0..p.len() {
        for (e, a) in p[i].ends.iter().enumerate() {
            let own = p[i].apart(e).map(|o| o.1);
            if own.is_some_and(|o| o.away(a.mid) <= cfg.touch) {
                out.push(Meeting {
                    kind: Kind::Cut,
                    guest: i,
                    host: i,
                    ends: (e, None),
                    wide: false,
                });
            }
            for j in (0..p.len()).filter(|&j| j != i) {
                if !p[i].meets(e, &p[j], cfg.touch) {
                    continue;
                }
                let mut found = (Kind::Cut, None);
                let mut wide_lap = false;
                let never = apart.contains(&(i.min(j), i.max(j)));
                for (f, b) in p[j].ends.iter().enumerate() {
                    let (near, wide) = (dist(a.mid, b.mid), a.width.max(b.width));
                    // Under a millimetre the cells of `shared` say nothing: two
                    // arms cut aslant touch at their points.
                    let narrow = a.width.min(b.width).max(1.0);
                    let way = dot(a.out, b.out);
                    // At a wide corner the ends look away from each other, and
                    // lie over one another in the whole of it.
                    let share = match way {
                        w if w > 0.2 => cfg.lap_share,
                        w if w > -0.7 && !never => cfg.lap_share.max(0.6),
                        _ => f64::INFINITY,
                    };
                    // The middles of the two ends are apart by the sine of half the
                    // corner: 0.87 of them at 120°.
                    let reach = if way > 0.2 { 0.8 } else { 0.95 };
                    if near < reach * wide
                        && p[i].away(b.mid) <= cfg.touch
                        && share.is_finite()
                        && shared(&p[i], &p[j]) > share * narrow * narrow
                    {
                        found = (Kind::Lap, Some(f));
                        wide_lap = way <= 0.2;
                    } else if near < 0.35 * wide && way < -0.8 {
                        found = (Kind::HeadOn, Some(f));
                    }
                }
                let (kind, f) = found;
                // Two ends that meet are one meeting; the later is on top.
                let (guest, host, ends) = match f {
                    Some(f) if p[i].last > p[j].last => (j, i, (f, Some(e))),
                    _ => (i, j, (e, f)),
                };
                let same = |m: &Meeting| {
                    kind != Kind::Cut && (m.kind, m.guest, m.host) == (kind, guest, host)
                };
                if !out.iter().any(same) {
                    out.push(Meeting {
                        kind,
                        guest,
                        host,
                        ends,
                        wide: wide_lap,
                    });
                }
            }
        }
    }
    // Two halves that meet under a third column (X of 612) stop at its sides.
    let under: Vec<bool> = (out.iter())
        .map(|m| {
            m.kind == Kind::HeadOn
                && (0..p.len()).any(|k| {
                    let stops = |i: usize| {
                        (out.iter()).any(|c| c.kind == Kind::Cut && (c.guest, c.host) == (i, k))
                    };
                    k != m.guest && k != m.host && stops(m.guest) && stops(m.host)
                })
        })
        .collect();
    let mut under = under.iter();
    out.retain(|_| !under.next().expect("one each"));
    out
}

/// The quads of all the columns, their ends drawn out over a small gap to the
/// column they meet, and the edges that may be an edge of the shape.
fn parts(p: &[Piece], met: &[Meeting], cfg: &GroupsConfig) -> (Vec<Quad>, Vec<Segment>) {
    let mut quads = Vec::new();
    let mut edges = Vec::new();
    for (i, c) in p.iter().enumerate() {
        for side in &c.sides {
            edges.extend(side.windows(2).map(|w| (w[0], w[1])));
        }
        // A rung is an edge of the shape where the column folds over itself.
        edges.extend(c.quads.iter().skip(1).map(|q| (q.p[0], q.p[3])));
        quads.extend(c.quads.iter().map(|q| Quad {
            p: q.p,
            low: q.low,
            high: q.high,
        }));
        for (e, a) in c.ends.iter().enumerate() {
            let hosts = met.iter().filter_map(|m| match m.ends {
                (x, _) if m.guest == i && x == e => Some(m.host),
                (_, Some(x)) if m.host == i && x == e => Some(m.guest),
                _ => None,
            });
            let far = [a.cap.0, a.cap.1].map(|q| add(q, a.out, cfg.reach));
            let into = add(a.mid, a.out, cfg.reach);
            let mut hosts = hosts.filter(|h| match *h == i {
                true => c.apart(e).is_some_and(|o| o.1.holds(into)),
                false => p[*h].holds(into),
            });
            if hosts.next().is_some() {
                let cap = (far[0], far[1]);
                quads.push(Quad::new(a.cap, cap));
                edges.extend([(a.cap.0, far[0]), (far[0], far[1]), (far[1], a.cap.1)]);
            } else {
                edges.push(a.cap);
            }
        }
    }
    // Two columns cut aslant lie side by side along the cut: the slit between
    // them is of the shape.
    for m in met
        .iter()
        .filter(|m| m.kind == Kind::Cut && m.guest != m.host)
    {
        let (g, h) = (&p[m.guest], &p[m.host]);
        if !g.pointed(m.ends.0) {
            continue;
        }
        // And so is the nick between their two points.
        let a = &g.ends[m.ends.0];
        for b in h.ends.iter().filter(|b| dist(a.mid, b.mid) <= SCRAP) {
            let c = b.cap;
            let straight = dist(a.cap.0, c.0) + dist(a.cap.1, c.1);
            let c = match straight <= dist(a.cap.0, c.1) + dist(a.cap.1, c.0) {
                true => c,
                false => (c.1, c.0),
            };
            quads.push(Quad::new(a.cap, c));
            edges.extend([a.cap, c, (a.cap.0, c.0), (a.cap.1, c.1)]);
        }
        for w in g.sides.iter().flat_map(|s| s.windows(2)) {
            let (u, l) = (unit(w[0], w[1]), dist(w[0], w[1]));
            let n = (l / 0.5) as usize + 1;
            for i in 0..n {
                let at = |k: usize| add(w[0], u, l * k as f64 / n as f64);
                let (a, b) = (at(i), at(i + 1));
                let m = middle((a, b));
                let d = h.away(m);
                if d == 0.0 || d > cfg.touch || l < 1e-3 {
                    continue;
                }
                for aside in [[-u[1], u[0]], [u[1], -u[0]]] {
                    if h.holds(add(m, aside, d + 2.0 * ASIDE)) {
                        let (c, e) = (add(a, aside, d + ASIDE), add(b, aside, d + ASIDE));
                        quads.push(Quad::new((a, c), (b, e)));
                        edges.extend([(a, c), (c, e), (b, e)]);
                        break;
                    }
                }
            }
        }
    }
    (quads, edges)
}

/// The edge of the union of `quads`: closed rings, the thread on their left.
fn rings(quads: &[Quad], edges: &[Segment]) -> Option<Vec<Vec<Point>>> {
    let inside = |q: Point| quads.iter().any(|k| k.holds(q));
    let mut kept: Vec<Segment> = Vec::new();
    for (i, &(a, b)) in edges.iter().enumerate() {
        let l = dist(a, b);
        if l < 1e-3 {
            continue;
        }
        let mut at = vec![0.0, 1.0];
        for (j, &(c, d)) in edges.iter().enumerate() {
            let apart = |k: usize| {
                a[k].max(b[k]) + ASIDE < c[k].min(d[k]) || c[k].max(d[k]) + ASIDE < a[k].min(b[k])
            };
            if i == j || apart(0) || apart(1) {
                continue;
            }
            let (s, t) = (cross(c, d, a), cross(c, d, b));
            let (u, v) = (cross(a, b, c), cross(a, b, d));
            if s * t < 0.0 && u * v <= 0.0 {
                at.push(s / (s - t));
            }
            for q in [c, d] {
                let k = dot([q[0] - a[0], q[1] - a[1]], unit(a, b)) / l;
                if k > 0.0 && k < 1.0 && point_segment(q, a, b).0 < 0.5 * ASIDE {
                    at.push(k);
                }
            }
        }
        at.sort_by(f64::total_cmp);
        let u = unit(a, b);
        for w in at.windows(2) {
            if (w[1] - w[0]) * l < 1e-3 {
                continue;
            }
            let (from, to) = (add(a, u, w[0] * l), add(a, u, w[1] * l));
            let m = middle((from, to));
            let one = inside([m[0] - ASIDE * u[1], m[1] + ASIDE * u[0]]);
            let two = inside([m[0] + ASIDE * u[1], m[1] - ASIDE * u[0]]);
            let s = match (one, two) {
                (true, false) => (from, to),
                (false, true) => (to, from),
                _ => continue,
            };
            let twin = |k: &Segment| dist(k.0, s.0) < ASIDE && dist(k.1, s.1) < ASIDE;
            if !kept.iter().any(twin) {
                kept.push(s);
            }
        }
    }
    let mut out: Vec<Vec<Point>> = Vec::new();
    // The longest edges first: what is left of two edges that nearly run
    // together is a scrap.
    kept.sort_by(|a, b| dist(a.0, a.1).total_cmp(&dist(b.0, b.1)));
    while let Some(first) = kept.pop() {
        let mut ring = vec![first.0, first.1];
        let closed = loop {
            let at = ring[ring.len() - 1];
            let next = (0..kept.len())
                .map(|k| (dist(kept[k].0, at), k))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let home = dist(at, ring[0]);
            // Home: what still starts here is the twin of an edge.
            let round = || ring.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
            if home <= SAME && round() > 2.0 * SCRAP {
                break true;
            }
            match next {
                Some((d, _)) if home <= JUMP && home <= d => break true,
                Some((d, k)) if d <= JUMP => {
                    let s = kept.remove(k);
                    ring.extend(if d > SAME { vec![s.0, s.1] } else { vec![s.1] });
                }
                _ if home <= JUMP => break true,
                // A spur between two edges that nearly run together.
                _ => {
                    let n = ring.len();
                    if n < 3 || dist(ring[n - 2], at) > SCRAP {
                        break false;
                    }
                    ring.pop();
                }
            }
        };
        if !closed {
            // What is left of two edges that nearly run together.
            continue;
        }
        if ring.len() > 3 {
            ring.pop();
            out.push(ring);
        }
    }
    Some(out)
}

/// Twice the signed area.
fn area2(ring: &[Point]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum()
}

/// The ring without steps shorter than `gap`: where a column meets another
/// out of line, and at a nick between two ends.
fn even(ring: &[Point], gap: f64, keep: &[Point]) -> Vec<Point> {
    let mut r: Vec<Point> = ring.to_vec();
    loop {
        let n = r.len();
        if n < 4 {
            return r;
        }
        // The point that least changes the shape goes, as long as it is little.
        let loss = |i: usize| point_segment(r[i], r[(i + n - 1) % n], r[(i + 1) % n]).0;
        // Two nodes side by side are one: a cap and the side it meets.
        let beside = |i: usize| {
            let d = |j: usize| dist(r[i], r[j % n]);
            d(i + 1).min(d(i + n - 1)) < JUMP
        };
        let best = (0..n)
            .filter(|&i| beside(i) || !keep.iter().any(|q| dist(*q, r[i]) < 1e-6))
            .map(|i| (loss(i), i))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match best {
            Some((l, i)) if l < gap => {
                r.remove(i);
            }
            _ => return r,
        }
    }
}

/// The ring without its small loops: where it comes back near itself after a short way around next to nothing (the folds of a fan).
fn unlooped(mut r: Vec<Point>) -> Vec<Point> {
    const WAY: f64 = 3.0;
    const AREA: f64 = 0.15;
    let mut i = 0;
    while i < r.len() && r.len() > 4 {
        let n = r.len();
        let (mut way, mut to) = (0.0, None);
        for k in 1..n - 2 {
            way += dist(r[(i + k - 1) % n], r[(i + k) % n]);
            if way > WAY {
                break;
            }
            let loop_: Vec<Point> = (0..=k).map(|j| r[(i + j) % n]).collect();
            let gap = dist(r[i], r[(i + k) % n]);
            let back = gap <= 2.0 * JUMP && way >= 2.0 * gap + JUMP;
            if back && area2(&loop_).abs() < 2.0 * AREA {
                to = Some(k);
            }
        }
        match to {
            Some(k) => {
                // What lies between the two goes.
                r.rotate_left(i);
                r.drain(1..k);
                i = 0;
            }
            None => i += 1,
        }
    }
    r
}

/// The shape of a group as it is written, and its edge as points.
struct Outline {
    paths: Vec<SubPath>,
    lines: Vec<Vec<Point>>,
    /// The same, so close to the curves that a point on one is on the other:
    /// with `FINE` chords a long curve bows 0.024 mm away from them (018).
    close: Vec<Vec<Point>>,
}

impl Outline {
    /// `round`: the points inside the curves of the columns; `nodes`: their
    /// nodes.
    fn new(
        quads: &[Quad],
        edges: &[Segment],
        round: &[Point],
        nodes: &[Point],
        cfg: &GroupsConfig,
    ) -> Option<Outline> {
        let mut found = rings(quads, edges)?;
        found.retain(|r| area2(r).abs() >= 2.0 * cfg.hole);
        found.sort_by(|a, b| area2(b).total_cmp(&area2(a)));
        // One outline, then its holes.
        if area2(found.first()?) <= 0.0 || found[1..].iter().any(|r| area2(r) > 0.0) {
            return None;
        }
        let paths: Vec<SubPath> = (found.iter())
            .map(|r| {
                let mut r = even(&unlooped(r.clone()), 0.02, nodes);
                // Begun at its sharpest corner.
                let n = r.len();
                let turn = |i: usize| {
                    let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
                    dot(unit(a, b), unit(b, c))
                };
                let first = (0..n).min_by(|&i, &j| turn(i).total_cmp(&turn(j)));
                r.rotate_left(first.unwrap_or(0));
                let sharp =
                    |_: Point, b: Point, _: Point| !round.iter().any(|q| dist(*q, b) < 1e-6);
                smooth_between(&r, true, cfg.tolerance, sharp)
            })
            .collect();
        let line = |by: usize| {
            (paths.iter())
                .map(|p| {
                    let mut l = sampled(p, by);
                    l.push(p.nodes[0].p);
                    l
                })
                .collect::<Vec<_>>()
        };
        let (lines, close) = (line(FINE), line(CLOSE));
        Some(Outline {
            paths,
            lines,
            close,
        })
    }

    /// The shape is the columns and nothing else, within three hundredths.
    fn covers(&self, quads: &[Quad]) -> bool {
        let low = |d: usize| quads.iter().map(|q| q.low[d]).fold(f64::INFINITY, f64::min);
        let high = |d: usize| {
            let h = quads.iter().map(|q| q.high[d]);
            h.fold(f64::NEG_INFINITY, f64::max)
        };
        let (w, h) = (high(0) - low(0), high(1) - low(1));
        let cell = (w.max(h) / 150.0).max(0.1);
        let (mut all, mut wrong) = (0usize, 0usize);
        for j in 0..(h / cell) as usize {
            for i in 0..(w / cell) as usize {
                let at = |d: usize, k: usize| low(d) + (k as f64 + 0.5) * cell;
                let p = [at(0, i), at(1, j)];
                let rings = self
                    .lines
                    .iter()
                    .filter(|l| nsd_rec_shape::geom::inside(p, l));
                let drawn = rings.count() % 2 == 1;
                let sewn = quads.iter().any(|q| q.holds(p));
                all += usize::from(sewn);
                wrong += usize::from(drawn != sewn);
            }
        }
        wrong as f64 <= 0.03 * all as f64
    }

    fn away(&self, p: Point) -> f64 {
        let d = self.lines.iter().map(|l| point_polyline(p, l).0);
        d.fold(f64::INFINITY, f64::min)
    }

    /// `p` on the outline: the node near it, or else the nearest point.
    fn on(&self, p: Point, snap: f64) -> Point {
        let nodes = self.paths.iter().flat_map(|s| &s.nodes).map(|n| n.p);
        let node = nodes.min_by(|a, b| dist(*a, p).total_cmp(&dist(*b, p)));
        if let Some(n) = node.filter(|n| dist(*n, p) <= snap) {
            return n;
        }
        let mut best = (f64::INFINITY, p);
        for w in self.close.iter().flat_map(|l| l.windows(2)) {
            let (d, t) = point_segment(p, w[0], w[1]);
            if d < best.0 {
                let t = t.clamp(0.0, 1.0);
                best = (
                    d,
                    [
                        w[0][0] + t * (w[1][0] - w[0][0]),
                        w[0][1] + t * (w[1][1] - w[0][1]),
                    ],
                );
            }
        }
        best.1.map(|v| (v * 1e4).round() / 1e4)
    }
}

/// The stretches of `side` that run inside the shape along `guest`.
fn stretches(side: &[Point], guest: &Piece, quads: &[Quad], reach: f64) -> Vec<Segment> {
    let inside = |q: Point| quads.iter().any(|k| k.holds(q));
    let mut runs: Vec<(Point, Point, f64)> = Vec::new();
    let mut open = false;
    for w in side.windows(2) {
        let l = dist(w[0], w[1]);
        let u = unit(w[0], w[1]);
        let n = (l / STEP) as usize + 1;
        for i in 0..=n {
            let q = add(w[0], u, l * i as f64 / n as f64);
            let aside = |k: f64| [q[0] - k * u[1], q[1] + k * u[0]];
            let within = inside(aside(SAME)) && inside(aside(-SAME)) && guest.away(q) <= reach;
            match runs.last_mut().filter(|_| open) {
                Some(r) if within => {
                    r.2 += dist(r.1, q);
                    r.1 = q;
                }
                _ if within => runs.push((q, q, 0.0)),
                _ => {}
            }
            open = within;
        }
    }
    (runs.iter().filter(|r| r.2 > 0.3))
        .map(|r| (r.0, r.1))
        .collect()
}

/// The line of a meeting, its ends on the outline.
fn line(m: &Meeting, p: &[Piece], quads: &[Quad], out: &Outline, c: &GroupsConfig) -> Option<Rung> {
    let own = (p[m.guest].apart(m.ends.0)).filter(|_| m.guest == m.host);
    let (guest, host) = match &own {
        Some((g, h)) => (g, h),
        None => (&p[m.guest], &p[m.host]),
    };
    let a = &p[m.guest].ends[m.ends.0];
    let runs = || {
        host.sides
            .iter()
            .flat_map(|s| stretches(s, guest, quads, c.reach))
    };
    let found = match (m.kind, m.ends.1) {
        (Kind::HeadOn, Some(f)) => {
            let cap = host.ends[f].cap;
            // Over the whole width, whatever the two ends leave uncovered.
            Some(cap)
        }
        // The side the column comes from, where this end is.
        // A piece too short to have sides near the end (the lower bowl of the
        // B of 605, 2.3 mm): the end itself, where it lies on it.
        (Kind::Cut, _) => runs()
            .min_by(|x, y| {
                let d = |s: &Segment| {
                    point_segment(a.back, s.0, s.1).0 + point_segment(a.mid, s.0, s.1).0
                };
                d(x).total_cmp(&d(y))
            })
            .or_else(|| (host.away(a.mid) <= c.touch).then_some(a.cap)),
        _ => runs().max_by(|x, y| dist(x.0, x.1).total_cmp(&dist(y.0, y.1))),
    }?;
    let (mut u, mut v) = (out.on(found.0, c.snap), out.on(found.1, c.snap));
    // In a corner the line goes from the inner vertex to the outer one: the tip
    // the two ends share, unless it ends on a corner already.
    let tip = match (m.kind, m.ends.1) {
        (Kind::Lap, Some(f)) => {
            let (a, b) = (a.cap, host.ends[f].cap);
            let all = [(a.0, b.0), (a.0, b.1), (a.1, b.0), (a.1, b.1)];
            let near = |q: &Segment| dist(q.0, q.1);
            let tip = all.into_iter().min_by(|p, q| near(p).total_cmp(&near(q)));
            tip.map(middle)
        }
        // Two columns cut aslant: the farthest they go.
        (Kind::Cut, _) if guest.pointed(m.ends.0) => {
            let ends = host.ends.iter().filter(|b| dist(a.mid, b.mid) <= SCRAP);
            let all = ends.flat_map(|b| [a.cap.0, a.cap.1, b.cap.0, b.cap.1]);
            let inner = if dist(u, a.mid) > dist(v, a.mid) {
                u
            } else {
                v
            };
            all.max_by(|p, q| dist(inner, *p).total_cmp(&dist(inner, *q)))
        }
        _ => None,
    };
    if let Some(tip) = tip.map(|t| out.on(t, c.snap)) {
        let length = dist(u, v);
        // At 120° the side of a kite is as long as its diagonal: the inner
        // vertex is the end where the edge turns in.
        let turn = |q: Point| corners::turn(&out.lines, q, length);
        let far = if turn(u) > turn(v) { &mut u } else { &mut v };
        if corners::turn(&out.lines, *far, length) < SHARP || m.kind == Kind::Cut {
            *far = tip;
        }
    }
    // Longer than any corner of these two is no corner.
    if m.wide && dist(u, v) > 2.5 * a.width.max(host.ends[0].width.max(host.ends[1].width)) {
        return None;
    }
    let m = middle((u, v));
    // A line along the edge divides nothing. A miter has its middle on the
    // edge the two columns share: a hair either side will do.
    let near = [
        [0.0, 0.0],
        [HAIR, 0.0],
        [-HAIR, 0.0],
        [0.0, HAIR],
        [0.0, -HAIR],
    ];
    let held = near.iter().any(|d| {
        let q = [m[0] + d[0], m[1] + d[1]];
        quads.iter().any(|k| k.holds(q))
    });
    let inside = held && out.away(m) >= STEP;
    (dist(u, v) >= 0.3 && inside).then_some((u, v))
}

/// The points of the sides of a column where the side goes on round: inside a
/// curve, and at a node between two curves with one tangent.
fn rounded(o: &Object) -> Vec<Point> {
    let mut out = Vec::new();
    for p in &o.paths {
        let all = sampled(p, FINE);
        for (k, n) in p.nodes.iter().enumerate() {
            let next = p.nodes.get(k + 1);
            if next.is_some_and(|m| n.o.is_some() || m.i.is_some()) {
                out.extend(&all[k * FINE + 1..(k + 1) * FINE]);
            }
            if let (Some(i), Some(o)) = (n.i, n.o) {
                if dot(unit(i, n.p), unit(n.p, o)) > 0.985 {
                    out.push(n.p);
                }
            }
        }
    }
    out
}

/// The columns `ids` of `objects` as a group; None if they make no shape.
fn group(objects: &[Object], ids: &[usize], cfg: &GroupsConfig) -> Option<SplitGroup> {
    let p: Vec<Piece> = ids
        .iter()
        .map(|&i| Piece::new(&objects[i]))
        .collect::<Option<_>>()?;
    // Two arms over one another at a wide corner look like a bar in two halves
    // over a stem: where a third column ends too, or the corner has no line,
    // they are cut.
    let mut apart: Vec<(usize, usize)> = Vec::new();
    loop {
        let met = meetings(&p, &apart, cfg);
        let at = |m: &Meeting| [(m.guest, Some(m.ends.0)), (m.host, m.ends.1)];
        let third = |m: &&Meeting| {
            let others = met.iter().filter(|o| {
                (o.guest, o.host) != (m.guest, m.host) && (o.host, o.guest) != (m.guest, m.host)
            });
            others.flat_map(at).any(|e| at(m).contains(&e))
        };
        let mut wide = met.iter().filter(|m| m.wide);
        let bad = match wide.clone().find(third) {
            Some(m) => m,
            None => match made(objects, ids, &p, &met, cfg) {
                Ok(g) => return Some(g),
                Err(lap) => match lap.map(|k| &met[k]).filter(|m| m.wide) {
                    Some(m) => m,
                    None => wide.next()?,
                },
            },
        };
        apart.push((bad.guest.min(bad.host), bad.guest.max(bad.host)));
    }
}

/// The group of the columns `p` that meet at `met`; or the meeting without a
/// line, None when it is the shape that fails.
fn made(
    objects: &[Object],
    ids: &[usize],
    p: &[Piece],
    met: &[Meeting],
    cfg: &GroupsConfig,
) -> Result<SplitGroup, Option<usize>> {
    let (quads, edges) = parts(p, met, cfg);
    let round: Vec<Point> = ids.iter().flat_map(|&i| rounded(&objects[i])).collect();
    let nodes = ids
        .iter()
        .flat_map(|&i| &objects[i].paths)
        .flat_map(|p| &p.nodes);
    let nodes: Vec<Point> = nodes.map(|n| n.p).collect();
    let outline = Outline::new(&quads, &edges, &round, &nodes, cfg).ok_or(None)?;
    if !outline.covers(&quads) {
        return Err(None);
    }
    let (mut cuts, mut laps): (Vec<Rung>, Vec<Rung>) = (Vec::new(), Vec::new());
    let (mut deep, mut aslant) = (Vec::new(), Vec::new());
    for (k, m) in met.iter().enumerate() {
        // Every meeting has its line, or the pieces would not come out again;
        // ends that meet only on the edge (the bowls of the B of 605) are
        // apart already by the cut between the same two pieces.
        let pair = |o: &Meeting| (o.guest.min(o.host), o.guest.max(o.host));
        let cut = |o: &Meeting| o.kind == Kind::Cut && pair(o) == pair(m);
        let Some(l) = line(m, p, &quads, &outline, cfg) else {
            if m.kind == Kind::HeadOn && met.iter().any(cut) {
                continue;
            }
            return Err(Some(k));
        };
        let twin = |k: &Rung| {
            let d = |a: Point, b: Point| dist(k.0, a) + dist(k.1, b);
            d(l.0, l.1).min(d(l.1, l.0)) < 1.0
        };
        if cuts.iter().chain(&laps).any(twin) {
            continue;
        }
        if m.kind == Kind::Lap {
            laps.push(l);
            continue;
        }
        cuts.push(l);
        aslant.push(m.kind == Kind::Cut && p[m.guest].pointed(m.ends.0));
        let a = p[m.guest].ends[m.ends.0].mid;
        let d = point_segment(a, l.0, l.1).0;
        deep.push(if p[m.host].holds(a) { d } else { 0.0 });
    }
    let mut rungs: Vec<Rung> = Vec::new();
    for (i, r) in p
        .iter()
        .enumerate()
        .flat_map(|(i, p)| p.rungs.iter().map(move |r| (i, *r)))
    {
        let covered = (0..p.len()).any(|j| j != i && p[j].holds(middle(r)));
        let far = outline.away(r.0).max(outline.away(r.1)) > cfg.snap;
        let r = (outline.on(r.0, cfg.snap), outline.on(r.1, cfg.snap));
        let twin = |k: &Rung| {
            let d = |a: Point, b: Point| dist(k.0, a) + dist(k.1, b);
            d(r.0, r.1).min(d(r.1, r.0)) < 1.0
        };
        if !covered && !far && !rungs.iter().chain(&cuts).any(twin) {
            rungs.push(r);
        }
    }
    let mut outline = outline;
    let style = corners::write(
        &mut outline.paths,
        &outline.lines,
        (&cuts, &aslant),
        &laps,
        &rungs,
    );
    let longest = (0..p.len()).max_by(|&a, &b| p[a].length.total_cmp(&p[b].length));
    let longest = longest.ok_or(None)?;
    let mut stitch = objects[ids[longest]].stitch.clone();
    for k in ["type", "width"] {
        stitch.remove(k);
    }
    if let Some(style) = style {
        stitch.insert("cornerStyle".into(), style.into());
    }
    let overlap = median(&deep).unwrap_or(0.0).max(cfg.overlap);
    Ok(SplitGroup {
        id: String::new(),
        thread: objects[ids[0]].thread,
        paths: outline.paths,
        cuts: cuts.iter().map(|r| [r.0, r.1]).collect(),
        rungs: rungs.iter().map(|r| [r.0, r.1]).collect(),
        laps: laps.iter().map(|r| [r.0, r.1]).collect(),
        start: objects[ids[0]].start,
        end: objects[ids[ids.len() - 1]].end,
        stitch,
        piece_ids: ids.iter().map(|&i| objects[i].id.clone()).collect(),
        link_ids: Vec::new(),
        overlap: (overlap * 100.0).round() / 100.0,
        underlay: if under_first(objects, ids, cfg.under_first) {
            "first"
        } else {
            "perPart"
        }
        .to_owned(),
        extra: Map::new(),
    })
}

/// The original sews the underlay of every column, then the covers.
///
/// The underlay belongs to the letter, all of it together, like a tie (Signor
/// Poletti, 23/12): a splinter of one or two stitches left between two covers
/// decides nothing. 612 and 614 sew at least 97 % of it first in every letter,
/// 613 at most 64 %; between 88 and 97 % there is no group.
fn under_first(objects: &[Object], ids: &[usize], share: f64) -> bool {
    let mut cover = usize::MAX;
    let mut under: Vec<Range> = Vec::new();
    let mut columns = 0;
    for &i in ids {
        let r = &objects[i].recognition;
        let absorbed = || r.absorbed.iter().flatten();
        let switches = ["centerWalk", "contourUnderlay", "zigzagUnderlay"];
        if (switches.iter()).any(|k| objects[i].stitch.get(*k) == Some(&true.into())) {
            let own = absorbed().filter(|a| a.class == LayerClass::Underlay);
            under.extend(own.map(|a| a.records));
            columns += 1;
        }
        // The longest stretch that is nothing else is the cover.
        let mut best = (0, usize::MAX);
        for s in &r.records {
            let mut from = s.0;
            let mut cut: Vec<_> = (absorbed().map(|a| a.records))
                .filter(|a| a.0 <= s.1 && s.0 <= a.1)
                .collect();
            cut.sort_by_key(|a| a.0);
            for a in cut.iter().map(|a| (a.0, a.1)).chain([(s.1 + 1, s.1 + 1)]) {
                if a.0 > from && a.0 - from > best.0 {
                    best = (a.0 - from, from);
                }
                from = from.max(a.1 + 1);
            }
        }
        cover = cover.min(best.1);
    }
    let sewn = |r: &Range| r.1 - r.0 + 1;
    let all: usize = under.iter().map(sewn).sum();
    let before: usize = under.iter().filter(|r| r.1 < cover).map(sewn).sum();
    columns > 1 && all > 0 && before as f64 >= share * all as f64
}

/// Groups the satin columns of every run that make one shape, and names the
/// group in the objects and in the links between them.
pub fn groups(objects: &mut [Object], cfg: &GroupsConfig) -> Vec<SplitGroup> {
    let named = objects;
    // Points as they are written: started again from `shapes.json` the groups
    // are the same.
    let mut objects: Vec<Object> = named.to_vec();
    let r6 = |p: &mut Point| *p = p.map(|v| (v * 1e6).round() / 1e6);
    for n in (objects.iter_mut()).flat_map(|o| o.paths.iter_mut().flat_map(|p| &mut p.nodes)) {
        r6(&mut n.p);
        n.i.iter_mut().chain(n.o.iter_mut()).for_each(r6);
    }
    let objects = &mut objects[..];
    let satin: Vec<usize> = (0..objects.len())
        .filter(|&i| objects[i].stitch.get("type").and_then(Value::as_str) == Some("satin"))
        // Teeth are no column.
        .filter(|&i| objects[i].stitch.get("method").is_none())
        .collect();
    let mut out: Vec<SplitGroup> = Vec::new();
    let mut runs: Vec<(&Option<String>, Vec<usize>)> = Vec::new();
    for &i in satin.iter().filter(|&&i| objects[i].group.is_some()) {
        match runs.iter_mut().find(|r| *r.0 == objects[i].group) {
            Some(r) => r.1.push(i),
            None => runs.push((&objects[i].group, vec![i])),
        }
    }
    let mut found: Vec<(Vec<usize>, SplitGroup)> = Vec::new();
    for (_, ids) in &runs {
        let pieces: Vec<(usize, Piece)> = (ids.iter())
            .filter_map(|&i| Some((i, Piece::new(&objects[i])?)))
            .collect();
        let (ids, pieces): (Vec<usize>, Vec<Piece>) = pieces.into_iter().unzip();
        // Columns that meet are of one shape.
        let mut of: Vec<usize> = (0..ids.len()).collect();
        for m in meetings(&pieces, &[], cfg) {
            let (a, b) = (of[m.guest], of[m.host]);
            of.iter_mut().filter(|k| **k == b).for_each(|k| *k = a);
        }
        for k in 0..ids.len() {
            let one: Vec<usize> = (0..ids.len())
                .filter(|&i| of[i] == k)
                .map(|i| ids[i])
                .collect();
            if one.len() > 1 {
                if let Some(g) = group(objects, &one, cfg) {
                    found.push((one, g));
                }
            }
        }
    }
    found.sort_by_key(|f| f.0[0]);
    for (n, (ids, mut g)) in found.into_iter().enumerate() {
        g.id = format!("g{}", n + 1);
        for &i in &ids {
            objects[i].group = Some(g.id.clone());
        }
        // Travels sewn between its columns.
        let (a, b) = (ids[0], ids[ids.len() - 1]);
        for k in (a..b).filter(|k| !ids.contains(k)) {
            let o = &objects[k];
            let before = (0..k)
                .rev()
                .find(|&i| objects[i].recognition.recognized != "link");
            let after = (k..objects.len()).find(|&i| objects[i].recognition.recognized != "link");
            let between = [before, after]
                .iter()
                .all(|i| i.is_some_and(|i| ids.contains(&i)));
            if o.recognition.recognized == "link" && between {
                g.link_ids.push(o.id.clone());
                objects[k].group = Some(g.id.clone());
            }
        }
        out.push(g);
    }
    for (n, o) in named.iter_mut().zip(objects) {
        n.group = o.group.clone();
    }
    out
}
