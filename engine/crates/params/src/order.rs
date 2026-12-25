//! Where the objects of a run begin and end, and how one leads to the next
//! (CONTRATTO.md §2.5, M3B): the fewest cuts, with the thread between two
//! objects under what is sewn later.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use nsd_rec_model::{Approximation, Node, Object, Point, Range, SubPath};
use nsd_rec_shape::geom::{dist, douglas_peucker, inside, point_segment};
use serde_json::Map;

/// A travel left in sight as in the original, with its mm.
pub const SHOWN_AS_ORIGINAL: &str = "link.shownAsOriginal";

/// An object to put in order.
pub struct Item {
    pub run: String,
    pub satin: bool,
    /// Where it can begin and end, the order of the original first.
    pub ways: Vec<[Point; 2]>,
    /// Stretches of its stitches: what it covers.
    pub cloth: Vec<(Point, Point)>,
    /// Its stitches as rows, or its line.
    pub rows: Vec<(Point, Point)>,
    /// The thread of the original from the object before it, if it went
    /// straight from one to the other.
    pub before: Vec<Point>,
    /// Where the cover of the original ends: its last long stretch.
    pub exit: Option<Point>,
    /// The outline of a satin of two rails.
    pub outline: Vec<Point>,
    /// Where the needle of the original begins and ends it.
    pub needle: Option<[Point; 2]>,
    /// The first and the last record of its cover, for a satin or a fill.
    pub sewn: Option<Range>,
    /// The beginning of the first row of a satin, if a way comes before it.
    pub row_start: Option<Point>,
    /// The end of the last row of a satin, if the thread goes on after it.
    pub row_end: Option<Point>,
    /// The first row of a satin leaves the hole where the needle already was,
    /// and the last one goes to the first hole of what comes next.
    pub reached: [Option<Point>; 2],
    /// The thread from the cover before to its own, if nothing else was sewn
    /// in between.
    pub straight_on: Vec<Point>,
    /// It begins on the rail that gives the slant (`params.ends` `"slant"`).
    pub slant: bool,
    /// It comes back to where it begins.
    pub ring: bool,
}

impl Item {
    /// Begins and ends where the needle of the original did, on the side it
    /// was, not in the middle of a cap (`params.ends`, 24/12).
    pub fn at_the_needle(&mut self) {
        let Some([a, b]) = self.needle else {
            return;
        };
        for w in &mut self.ways {
            let onwards = dist(w[0], a) + dist(w[1], b);
            let back = dist(w[0], b) + dist(w[1], a);
            *w = if onwards <= back { [a, b] } else { [b, a] };
        }
    }

    /// The way that goes as the original did.
    fn as_sewn(&self) -> Option<[Point; 2]> {
        let [a, b] = self.needle?;
        let off = |w: &[Point; 2]| dist(w[0], a) + dist(w[1], b);
        let best = (self.ways.iter()).min_by(|v, w| off(v).total_cmp(&off(w)));
        best.copied().or(self.needle)
    }
}

/// Side of a cell, mm.
const CELL: f64 = 0.25;

fn between(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// For every cell the last object sewn over it: a thread laid before that
/// object is hidden there.
pub struct Cloth {
    low: Point,
    size: [usize; 2],
    /// How much of a hidden way may be seen, mm.
    link_shown: f64,
    /// A travel may also run in sight where the original did, this near to
    /// its thread, mm.
    same_road: Option<f64>,
    /// Ways of more than one straight stitch are allowed (as objects).
    travel: bool,
    last: Vec<u32>,
    search: RefCell<Search>,
}

/// Room for the search of a way, used again at every turn.
#[derive(Default)]
struct Search {
    turn: u32,
    /// For every cell the turn that reached it, its cost, the cell before.
    cost: Vec<(u32, u32, u32)>,
}

impl Cloth {
    pub fn new(
        items: &[Item],
        [link_shown, margin]: [f64; 2],
        same_road: Option<f64>,
        travel: bool,
    ) -> Cloth {
        let all = || items.iter().flat_map(|i| i.cloth.iter());
        let all = all().flat_map(|(a, b)| [*a, *b]);
        let all: Vec<Point> = all
            .chain(items.iter().flat_map(|i| i.ways.iter().copied().flatten()))
            .collect();
        let low = |d: usize| all.iter().map(|p| p[d]).fold(f64::INFINITY, f64::min) - 3.0;
        let high = |d: usize| all.iter().map(|p| p[d]).fold(f64::NEG_INFINITY, f64::max) + 3.0;
        let low_ = [low(0), low(1)];
        let size = [0, 1].map(|d| ((high(d) - low_[d]) / CELL) as usize + 1);
        let mut c = Cloth {
            low: low_,
            size,
            link_shown,
            same_road,
            travel,
            last: vec![0; size[0] * size[1]],
            search: RefCell::default(),
        };
        for (k, i) in items.iter().enumerate() {
            for (a, b) in &i.cloth {
                let l = dist(*a, *b);
                let inner = if i.satin { margin } else { 0.0 };
                if l <= 2.0 * inner {
                    continue;
                }
                let n = (l / (CELL / 2.0)) as usize + 1;
                for t in 0..=n {
                    let d = inner + (l - 2.0 * inner) * t as f64 / n as f64;
                    let p = between(*a, *b, d / l);
                    let (x, y) = c.cell(p);
                    for at in [(x, y), (x + 1, y), (x, y + 1)] {
                        let at = c.at(at);
                        c.last[at] = k as u32 + 1;
                    }
                }
            }
        }
        c
    }

    fn cell(&self, p: Point) -> (usize, usize) {
        let d = |d: usize| ((p[d] - self.low[d]) / CELL) as usize;
        (d(0), d(1))
    }

    fn at(&self, (x, y): (usize, usize)) -> usize {
        y * self.size[0] + x
    }

    /// Something sewn from object `k` on covers `p`.
    fn hidden(&self, p: Point, k: usize) -> bool {
        self.last[self.at(self.cell(p))] > k as u32
    }

    /// Length of the straight way that would be seen when object `k` (and
    /// what comes after) is sewn.
    fn shown(&self, a: Point, b: Point, k: usize) -> f64 {
        let l = dist(a, b);
        let n = (l / CELL) as usize + 1;
        let seen = (0..=n).filter(|t| {
            let p = between(a, b, *t as f64 / n as f64);
            self.last[self.at(self.cell(p))] <= k as u32
        });
        seen.count() as f64 * l / (n + 1) as f64
    }

    /// The way from `a` to `b` under what is sewn from object `k` on: its two
    /// ends if it can be straight, None if there is none.
    fn way(&self, a: Point, b: Point, k: usize) -> Option<Vec<Point>> {
        if self.shown(a, b, k) <= self.link_shown {
            return Some(vec![a, b]);
        }
        let (from, to) = (self.at(self.cell(a)), self.at(self.cell(b)));
        let [w, h] = self.size;
        let goal = (to % w, to / w);
        // What is left at least: the straight way, all hidden.
        let left = |x: usize, y: usize| {
            let (dx, dy) = (x.abs_diff(goal.0) as u32, y.abs_diff(goal.1) as u32);
            100 * dx.max(dy) + 41 * dx.min(dy)
        };
        let mut search = self.search.borrow_mut();
        let Search { turn, cost } = &mut *search;
        *turn += 1;
        let turn = *turn;
        cost.resize(self.last.len(), (0, 0, 0));
        // Hundredths of a cell; a cell in sight counts ten.
        let most = 100 * ((8.0 * dist(a, b) + 40.0) / CELL) as u32;
        let mut open = BinaryHeap::new();
        cost[from] = (turn, 0, from as u32);
        open.push(Reverse((left(from % w, from / w), 0_u32, from)));
        while let Some(Reverse((whole, c, at))) = open.pop() {
            if at == to || whole > most {
                break;
            }
            if c > cost[at].1 {
                continue;
            }
            let (x, y) = (at % w, at / w);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let next = self.at((nx, ny));
                    if next == at {
                        continue;
                    }
                    let step = if nx != x && ny != y { 141 } else { 100 };
                    let next_cost = c + if self.last[next] > k as u32 {
                        step
                    } else {
                        10 * step
                    };
                    if cost[next].0 != turn || next_cost < cost[next].1 {
                        cost[next] = (turn, next_cost, at as u32);
                        open.push(Reverse((next_cost + left(nx, ny), next_cost, next)));
                    }
                }
            }
        }
        if cost[to].0 != turn {
            return None;
        }
        let mut way = vec![b];
        let mut at = to;
        while at != from {
            at = cost[at].2 as usize;
            let (x, y) = (at % self.size[0], at / self.size[0]);
            way.push([
                self.low[0] + (x as f64 + 0.5) * CELL,
                self.low[1] + (y as f64 + 0.5) * CELL,
            ]);
        }
        *way.last_mut().expect("a point") = a;
        way.reverse();
        let way: Vec<Point> = douglas_peucker(&way, 0.3).iter().map(|&i| way[i]).collect();
        let shown: f64 = way.windows(2).map(|w| self.shown(w[0], w[1], k)).sum();
        (shown <= self.link_shown).then_some(way)
    }
}

impl Cloth {
    /// From a row of the satin `i`, already sewn, to `b` under what is sewn
    /// from object `k` on: the middle of the row, its end, the hidden way.
    /// Along its own row the thread is not seen.
    fn way_out(&self, i: &Item, b: Point, k: usize) -> Option<Vec<Point>> {
        let [w, h] = self.size;
        let mut goals: Vec<(usize, Point, Point)> = (i.cloth.iter())
            .flat_map(|r| [(r, r.0), (r, r.1)])
            .map(|(r, end)| (self.at(self.cell(end)), between(r.0, r.1, 0.5), end))
            .collect();
        goals.sort_by_key(|g| g.0);
        let goal = |at: usize| {
            goals
                .binary_search_by_key(&at, |g| g.0)
                .ok()
                .map(|g| goals[g])
        };
        let from = self.at(self.cell(b));
        let mut search = self.search.borrow_mut();
        let Search { turn, cost } = &mut *search;
        *turn += 1;
        let turn = *turn;
        cost.resize(self.last.len(), (0, 0, 0));
        // Only what stays hidden, but for the little that may be seen.
        let most = (100.0 * WALK / CELL) as u32;
        let mut open = BinaryHeap::new();
        cost[from] = (turn, 0, from as u32);
        open.push(Reverse((0_u32, from)));
        let mut found = None;
        while let Some(Reverse((c, at))) = open.pop() {
            if c > cost[at].1 {
                continue;
            }
            if let Some(g) = goal(at) {
                found = Some((at, g));
                break;
            }
            let (x, y) = (at % w, at / w);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let next = self.at((nx, ny));
                    let step = if nx != x && ny != y { 141 } else { 100 };
                    let seen = self.last[next] <= k as u32;
                    let next_cost = c + if seen { 10 * step } else { step };
                    if next == at || next_cost > most {
                        continue;
                    }
                    if cost[next].0 != turn || next_cost < cost[next].1 {
                        cost[next] = (turn, next_cost, at as u32);
                        open.push(Reverse((next_cost, next)));
                    }
                }
            }
        }
        let (mut at, (_, middle, end)) = found?;
        let mut way = vec![end];
        while at != from {
            at = cost[at].2 as usize;
            way.push([
                self.low[0] + ((at % w) as f64 + 0.5) * CELL,
                self.low[1] + ((at / w) as f64 + 0.5) * CELL,
            ]);
        }
        if way.len() == 1 {
            way.push(b);
        }
        *way.last_mut().expect("a point") = b;
        let way: Vec<Point> = douglas_peucker(&way, 0.3).iter().map(|&i| way[i]).collect();
        let shown: f64 = way.windows(2).map(|w| self.shown(w[0], w[1], k)).sum();
        (shown <= self.link_shown).then(|| [vec![middle], way].concat())
    }
}

/// The longest way out of a column, mm (in sight it counts ten times).
const WALK: f64 = 60.0;

/// What a join in sight costs more than a hidden one, and how near to an end
/// a row is the last one there, mm.
const IN_SIGHT: f64 = 10.0;
const ROW: f64 = 0.6;

/// From the end `a` of the object before to the beginning `b` of object `k`:
/// hidden under what comes later, or in sight where the original left it in
/// sight too. With its cost.
fn join(cloth: &Cloth, items: &[Item], k: usize, a: Point, b: Point) -> Option<(f64, Vec<Point>)> {
    let long = |w: &[Point]| w.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
    if let Some(way) = cloth.way(a, b, k) {
        // Without travel objects only one straight stitch, or where the
        // original went in one stitch: the editor's join from its own corner
        // (`comandi`, records 151–152). A hidden way that bends is no join,
        // but the road of the original may still be one (019 o47).
        if cloth.travel || way.len() == 2 {
            return Some((0.1 * long(&way), way));
        }
    }
    // In sight, where the original left the thread in sight, and on the same
    // road (Architetto TIMEMACHINE, 16/12).
    let road = cloth.same_road?;
    let own = &items[k].before;
    let (first, last) = (own.first()?, own.last()?);
    let seen: f64 = own.windows(2).map(|w| cloth.shown(w[0], w[1], k)).sum();
    if seen <= cloth.link_shown {
        return None;
    }
    let mut way = vec![a];
    way.extend(own);
    // Once it is under object `k` it may go to where that begins.
    match cloth.way(*last, b, k) {
        Some(hidden) => way.extend(&hidden[1..]),
        None => way.push(b),
    }
    let keep = douglas_peucker(&way, 0.75 * road);
    let way: Vec<Point> = keep.iter().map(|&i| way[i]).collect();
    // The thread of the original, and the last row before it and the first
    // one after it: from the middle of an end to the hole it left from.
    let beside = |i: &Item, p: Point, q: Point| -> Vec<(Point, Point)> {
        let near = |r: &&(Point, Point)| {
            point_segment(p, r.0, r.1).0 <= ROW || point_segment(q, r.0, r.1).0 <= ROW
        };
        i.rows.iter().filter(near).copied().collect()
    };
    let mut old: Vec<(Point, Point)> = own.windows(2).map(|w| (w[0], w[1])).collect();
    old.extend(beside(&items[k - 1], a, *first));
    old.extend(beside(&items[k], b, *last));
    let off = |p: Point| {
        let d = old.iter().map(|r| point_segment(p, r.0, r.1).0);
        d.fold(f64::INFINITY, f64::min)
    };
    // From one to the other it went straight: a join does it. Not at the end
    // of a satin: which corner the needle leaves from is the editor's choice,
    // and from the other one it would be another road.
    let satin = items[k - 1].satin || items[k].satin;
    let (before, after) = (
        beside(&items[k - 1], a, *first),
        beside(&items[k], b, *last),
    );
    let there = |rows: &[(Point, Point)], p: Point| {
        rows.iter().any(|r| point_segment(p, r.0, r.1).0 <= 0.1)
    };
    let from = own.iter().rposition(|p| there(&before, *p)).unwrap_or(0);
    let to = own.iter().position(|p| there(&after, *p));
    let to = to.unwrap_or(own.len() - 1);
    if !satin && from < to && there(&before, a) && there(&after, b) {
        // The join that is written, not the thread of the original: from the
        // far end of a line there and back it went across (019 o47).
        let n = (dist(a, b) / CELL).ceil().max(1.0) as usize;
        let straight = (0..=n).all(|t| {
            let p = between(a, b, t as f64 / n as f64);
            cloth.hidden(p, k) || off(p) <= road
        });
        if straight {
            return Some((IN_SIGHT + 0.1 * dist(a, b), vec![a, b]));
        }
    }
    let on = way.windows(2).all(|w| {
        let n = (dist(w[0], w[1]) / CELL).ceil().max(1.0) as usize;
        (0..=n).all(|t| {
            let p = between(w[0], w[1], t as f64 / n as f64);
            cloth.hidden(p, k) || off(p) <= road
        })
    });
    // Without travel objects only a road of one straight stitch (the join
    // of the editor in `comandi`).
    // or from the end of a satin, whose corner is the editor's choice: its
    // own join walks the road (`comandi`, records 151–152).
    // But the join is straight: what is seen of it must be near that road (604:
    // the original went round, under the cross).
    let near_road = |cap: f64| {
        let l = dist(a, b);
        let n = (l / CELL).ceil().max(1.0) as usize;
        let bare = (0..=n).filter(|t| {
            let p = between(a, b, *t as f64 / n as f64);
            !cloth.hidden(p, k) && off(p) > cap
        });
        bare.count() as f64 * l / (n + 1) as f64 <= cloth.link_shown
    };
    if on && !cloth.travel && satin {
        // From the middle of the end, and the original from a corner of it:
        // half the last row may lie between.
        let near = |r: &&(Point, Point)| dist(between(r.0, r.1, 0.5), a);
        let row = (items[k - 1].cloth.iter()).min_by(|p, q| near(p).total_cmp(&near(q)));
        let half = row.map_or(0.0, |r| dist(r.0, r.1) / 2.0);
        if !near_road(half.max(ASTRAY)) {
            return None;
        }
        return Some((IN_SIGHT + 0.1 * dist(a, b), vec![a, b]));
    }
    let straight = cloth.travel || way.len() == 2;
    (on && straight).then(|| (IN_SIGHT + 0.1 * long(&way), way))
}

/// How far from the road of the original a join in sight may go, mm.
const ASTRAY: f64 = 1.0;

/// Out of the satin `i`, already sewn, halfway along its column (Architetto
/// TIMEMACHINE, 17/12; **[D]** from cli-v0.7.0 on), to where object `k` begins:
/// where that is on the column itself (a stem on its serif) from the middle of
/// the row under it, otherwise under what comes later. Not from a ring, which
/// comes out where it went in.
fn halfway(cloth: &Cloth, i: &Item, a: Point, k: usize, b: Point) -> Option<(f64, Vec<Point>)> {
    if !i.satin || i.ring {
        return None;
    }
    let off = |r: &(Point, Point)| point_segment(b, r.0, r.1).0;
    let row = (i.cloth.iter()).min_by(|p, q| off(p).total_cmp(&off(q)))?;
    let on = off(row) <= ROW;
    // Right at the cap it came in from, or off the column, the editor does
    // not come out there but at the other cap, and the join goes across (601
    // o16, o22): the first row it does come out at.
    let good = |r: &&(Point, Point)| {
        let m = between(r.0, r.1, 0.5);
        dist(m, a) >= INWARD && (i.outline.is_empty() || inside(m, &i.outline))
    };
    let row = if good(&row) || !on {
        row
    } else {
        let next = (i.cloth.iter().filter(good)).min_by(|p, q| off(p).total_cmp(&off(q)))?;
        (dist(between(next.0, next.1, 0.5), b) <= AWAY).then_some(next)?
    };
    // On the column itself the original may come out of the cap and go back
    // over the column (002 o3): then the way from the cap comes first, and
    // halfway only beats a cut. Under what comes later the original goes from
    // the cap anyway.
    let cap = |e: Point| {
        let all = i.ways.iter().flatten().map(|c| dist(*c, e));
        all.fold(f64::INFINITY, f64::min)
    };
    let other = if on
        && i.exit
            .is_some_and(|e| cap(e) <= ON_CAP && dist(e, b) > AWAY)
    {
        NOT_THERE
    } else {
        0.0
    };
    let way = if on {
        vec![between(row.0, row.1, 0.5), b]
    } else if cloth.travel {
        cloth.way_out(i, b, k)?
    } else {
        return None;
    };
    let long: f64 = way.windows(2).map(|w| dist(w[0], w[1])).sum();
    Some((HALFWAY + other + 0.1 * long, way))
}

/// Coming out halfway costs more than going on under what comes later.
const HALFWAY: f64 = 2.0;
/// Where the original comes out of the cap it costs more than any way from
/// there, less than a cut (100).
const NOT_THERE: f64 = 50.0;
/// The original comes out on the cap within this, and this far from the
/// next one, mm.
const ON_CAP: f64 = 1.0;
const AWAY: f64 = 2.0;
/// How far from the cap it came in from a satin may come out, mm (tried on
/// the editor: 0.3 is passed over, 1.0 is kept).
const INWARD: f64 = 1.1;

/// Which of its ways every object takes: the fewest cuts, then the shortest
/// travels, then the order of the original.
fn directions(items: &[Item], cloth: &Cloth) -> Vec<usize> {
    // What each place in `ways` costs: the order of the original first.
    const OWN: [f64; 4] = [0.0, 0.5, 1.0, 1.5];
    let mut out = vec![0; items.len()];
    let mut k = 0;
    while k < items.len() {
        let same = |i: &&Item| i.run == items[k].run;
        let n = items[k..].iter().take_while(same).count();
        // For every way: what it costs up to here, the way of the one before.
        let mut best: Vec<Vec<(f64, usize)>> = Vec::new();
        for i in k..k + n {
            let row = (items[i].ways.iter().enumerate()).map(|(t, way)| {
                let own = OWN[t.min(3)];
                let Some(before) = best.last() else {
                    return (own, 0);
                };
                let costs = before.iter().enumerate().map(|(u, b)| {
                    let [first, a] = items[i - 1].ways[u];
                    let half = halfway(cloth, &items[i - 1], first, i, way[0]);
                    let half = half.map_or(f64::INFINITY, |h| h.0);
                    let cost = join(cloth, items, i, a, way[0])
                        .map_or(100.0, |j| j.0)
                        .min(half);
                    (b.0 + own + cost, u)
                });
                costs.fold((f64::INFINITY, 0), |m, c| if c.0 < m.0 { c } else { m })
            });
            let row = row.collect();
            best.push(row);
        }
        let ends = best[n - 1].iter().enumerate();
        let mut t = ends.fold(0, |m, (t, c)| if c.0 < best[n - 1][m].0 { t } else { m });
        for i in (0..n).rev() {
            out[k + i] = t;
            t = best[i][t].1;
        }
        k += n;
    }
    out
}

/// A running line from one object to the next, under what is sewn after it.
fn travel(one: &Object, way: &[Point], n: usize) -> Object {
    let mut o = one.clone();
    o.id = format!("p{n}");
    o.paths = vec![SubPath {
        closed: false,
        nodes: way.iter().map(|p| Node::at(*p)).collect(),
        extra: Map::new(),
    }];
    o.stitch = Map::new();
    o.stitch.insert("type".into(), "running".into());
    o.stitch.insert("length".into(), 2.5.into());
    o.ties = "none".to_owned();
    o.lock = None;
    o.link = Some("join".to_owned());
    o.trim_after = None;
    o.nova = None;
    "link".clone_into(&mut o.recognition.recognized);
    "running".clone_into(&mut o.recognition.equivalent);
    o.recognition.approximations.clear();
    o.recognition.absorbed = None;
    o.recognition.alternatives = None;
    o.recognition.records = Vec::new();
    o.recognition.confidence = 1.0;
    o.start = None;
    o.routed = None;
    o.end = None;
    o.force_lock = None;
    o
}

/// The road of the original (`params.route` `"original"`, Signor Poletti,
/// 24/12): every object begins and ends as the original did; a join where the original went straight from one to the next,
/// a cut where its way was hidden and is no join. A way in sight that is no
/// straight stitch is left to the editor.
pub fn as_original(
    mut out: Vec<Object>,
    items: &[Item],
    shown: [f64; 2],
    road: f64,
    outside: [f64; 2],
    trim_hidden: bool,
) -> Vec<Object> {
    let cloth = Cloth::new(items, shown, None, false);
    for k in 0..out.len() {
        if let Some([a, b]) = items[k]
            .as_sewn()
            .filter(|_| out[k].stitch["type"] != "manual")
        {
            (out[k].start, out[k].end) = (Some(a), Some(b));
            // The last hole is out of the satin: it belongs to the way to the
            // next one (614, leg of the A). The link is still read from there.
            // The first hole likewise belongs to the way that comes to it.
            let needle = |i: usize, p| items[k].needle.is_some_and(|n| dist(n[i], p) < 1e-6);
            let out_of = |p| crate::sides::out_of(&out[k], p);
            let start = (items[k].row_start).filter(|_| needle(0, a) && out_of(a) > outside[0]);
            let end = (items[k].row_end).filter(|_| needle(1, b) && out_of(b) > outside[1]);
            let [first, last] = items[k].reached;
            out[k].start = first.filter(|_| needle(0, a)).or(start).or(out[k].start);
            out[k].end = last.filter(|_| needle(1, b)).or(end).or(out[k].end);
        }
        if items[k].satin && out[k].stitch["type"] == "satin" {
            let leans = crate::sides::like_original(&mut out[k], &items[k].cloth);
            if leans && items[k].slant {
                crate::sides::start_on_the_first_rail(&mut out[k]);
            }
        }
        if k == 0 || items[k].run != items[k - 1].run {
            continue;
        }
        let ways = [&items[k].straight_on, &items[k].before];
        let way = ways[usize::from(ways[0].is_empty())];
        let joined = match (items[k - 1].as_sewn(), items[k].as_sewn()) {
            (Some([_, a]), Some([b, _])) => {
                // From a satin or to it: half its last row may lie between
                // the corner of the original and the way it took.
                let half = |i: &Item, p: Point| {
                    let off = |r: &&(Point, Point)| point_segment(p, r.0, r.1).0;
                    let row = (i.cloth.iter().filter(|_| i.satin))
                        .min_by(|r, q| off(r).total_cmp(&off(q)));
                    row.map_or(0.0, |r| (dist(r.0, r.1) / 2.0).max(ASTRAY))
                };
                let road = road.max(half(&items[k - 1], a)).max(half(&items[k], b));
                let n = (dist(a, b) / CELL).ceil().max(1.0) as usize;
                let on = |way: &&Vec<Point>| {
                    let off = |p: Point| {
                        let d = way.windows(2).map(|w| point_segment(p, w[0], w[1]).0);
                        d.fold(dist(p, way[0]), f64::min)
                    };
                    !way.is_empty()
                        && (0..=n).all(|t| off(between(a, b, t as f64 / n as f64)) <= road)
                        && way.iter().all(|p| point_segment(*p, a, b).0 <= road)
                };
                ways.iter().any(on)
            }
            _ => false,
        };
        let seen: f64 = way.windows(2).map(|w| cloth.shown(w[0], w[1], k)).sum();
        let hidden = !way.is_empty() && seen <= shown[0];
        let (before, after) = out.split_at_mut(k);
        let (one, o) = (&mut before[k - 1], &mut after[0]);
        one.link = joined.then(|| "join".to_owned());
        one.trim_after = None;
        if joined && !hidden {
            one.recognition.approximations.push(in_sight(seen));
        }
        if !joined && hidden && trim_hidden {
            cut(one, o);
        }
    }
    out
}

/// What of a join stays in sight, for the report.
fn in_sight(mm: f64) -> Approximation {
    let mut a = Approximation::new(
        SHOWN_AS_ORIGINAL,
        &format!("Passaggio in vista sulla strada dell'originale: {mm:.1} mm"),
    );
    a.extra
        .insert("shown".into(), ((mm * 10.0).round() / 10.0).into());
    a
}

/// A cut after `one`: it needs a tie on both sides.
fn cut(one: &mut Object, o: &mut Object) {
    one.link = None;
    one.trim_after = Some(true);
    if one.stitch["type"] != "manual" {
        let start = one.ties == "start" || one.ties == "both";
        one.ties = if start { "both" } else { "end" }.to_owned();
    }
    if o.stitch["type"] != "manual" {
        let end = o.ties == "end" || o.ties == "both";
        o.ties = if end { "both" } else { "start" }.to_owned();
    }
}

/// Turns the objects and links them: a straight join where it is hidden, a
/// running line under what comes later, otherwise a cut.
pub fn order(
    objects: Vec<Object>,
    items: &[Item],
    [link_shown, margin]: [f64; 2],
    same_road: Option<f64>,
    walks_allowed: bool,
) -> Vec<Object> {
    if items.iter().any(|i| i.ways.is_empty()) {
        return objects;
    }
    let cloth = Cloth::new(items, [link_shown, margin], same_road, walks_allowed);
    let chosen = directions(items, &cloth);
    let ends = |k: usize| items[k].ways.get(chosen[k]).copied();
    let mut out: Vec<Object> = Vec::with_capacity(objects.len());
    let mut walks = 0;
    for (k, mut o) in objects.into_iter().enumerate() {
        // A manual begins and ends where its points do.
        if let Some([a, b]) = ends(k).filter(|_| o.stitch["type"] != "manual") {
            (o.start, o.end) = (Some(a), Some(b));
        }
        if items[k].satin && o.stitch["type"] == "satin" {
            let leans = crate::sides::like_original(&mut o, &items[k].cloth);
            if leans && items[k].slant {
                crate::sides::start_on_the_first_rail(&mut o);
            }
        }
        let linked = k > 0 && items[k].run == items[k - 1].run;
        if let (true, Some(a), Some(b)) = (linked, k.checked_sub(1).and_then(ends), ends(k)) {
            let one = out.last_mut().expect("an object");
            let found = join(&cloth, items, k, a[1], b[0]);
            let half = halfway(&cloth, &items[k - 1], a[0], k, b[0])
                .filter(|_| one.stitch["type"] == "satin")
                .filter(|h| found.as_ref().is_none_or(|f| h.0 < f.0));
            if let Some((_, way)) = half {
                one.end = Some(way[0]);
                one.link = Some("join".to_owned());
                one.trim_after = None;
                if way.len() > 2 {
                    walks += 1;
                    let walk = travel(one, &way, walks);
                    out.push(walk);
                }
            } else if let Some((cost, way)) = found.filter(|(cost, way)| {
                // Without travel objects a join must be straight and hidden
                // from the corner the needle comes out at.
                let near = |r: &&(Point, Point)| dist(between(r.0, r.1, 0.5), a[1]);
                let row = (items[k - 1].cloth.iter())
                    .min_by(|a, b| near(a).total_cmp(&near(b)))
                    .filter(|_| items[k - 1].satin);
                let hidden = |c: &&Point| cloth.shown(**c, way[1], k) <= link_shown;
                // In sight it is the road of the original, from its corner.
                walks_allowed
                    || (way.len() == 2
                        && (*cost >= IN_SIGHT
                            || row.is_none_or(|(p, q)| [p, q].iter().all(hidden))))
            }) {
                // The needle comes out at a corner of the last row: the
                // straight way must be hidden from there too.
                let near = |r: &&(Point, Point)| dist(between(r.0, r.1, 0.5), a[1]);
                let row = (items[k - 1].cloth.iter())
                    .min_by(|a, b| near(a).total_cmp(&near(b)))
                    .filter(|_| items[k - 1].satin);
                let hidden = |c: &&Point| cloth.shown(**c, way[1], k) <= link_shown;
                let straight = way.len() == 2
                    && (cost >= IN_SIGHT || row.is_none_or(|(p, q)| [p, q].iter().all(hidden)));
                one.link = Some("join".to_owned());
                one.trim_after = None;
                // What stays in sight goes into the report.
                let seen = (cost >= IN_SIGHT).then(|| {
                    let mm: f64 = way.windows(2).map(|w| cloth.shown(w[0], w[1], k)).sum();
                    in_sight(mm)
                });
                if !straight {
                    walks += 1;
                    let mut walk = travel(one, &way, walks);
                    walk.recognition.approximations.extend(seen);
                    out.push(walk);
                } else {
                    one.recognition.approximations.extend(seen);
                }
            } else {
                cut(one, &mut o);
            }
        }
        out.push(o);
    }
    out
}
