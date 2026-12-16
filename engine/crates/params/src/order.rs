//! Where the objects of a run begin and end, and how one leads to the next
//! (CONTRATTO.md §2.5, M3B): the fewest cuts, with the thread between two
//! objects under what is sewn later.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use nsd_rec_model::{Node, Object, Point, SubPath};
use nsd_rec_shape::geom::{dist, douglas_peucker, point_segment};
use serde_json::Map;

/// An object to put in order.
pub struct Item {
    pub run: String,
    pub satin: bool,
    /// Where it can begin and end, the order of the original first.
    pub ways: Vec<[Point; 2]>,
    /// Stretches of its stitches: what it covers.
    pub cloth: Vec<(Point, Point)>,
    /// A stroke of a drawing in running stitch: another thread laid on it
    /// is not seen.
    pub line: Vec<Point>,
    /// The thread of the original from the object before it, if it went
    /// straight from one to the other.
    pub before: Vec<Point>,
}

/// Side of a cell, how far from an edge a thread is hidden, how much of a way
/// may stay uncovered (the two edges it crosses), mm.
const CELL: f64 = 0.25;
const MARGIN: f64 = 0.4;
const SHOWN: f64 = 2.0;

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
    /// A travel may also run in sight: where the original did, or on a line
    /// already drawn.
    in_sight: bool,
    last: Vec<usize>,
    search: RefCell<Search>,
    /// The strokes of every run that has any.
    tracks: BTreeMap<String, Track>,
}

/// Room for the search of a way, used again at every turn.
#[derive(Default)]
struct Search {
    turn: u32,
    /// For every cell the turn that reached it, its cost, the cell before.
    cost: Vec<(u32, u32, usize)>,
}

impl Cloth {
    pub fn new(items: &[Item], link_shown: f64, in_sight: bool) -> Cloth {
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
            in_sight,
            last: vec![0; size[0] * size[1]],
            search: RefCell::default(),
            tracks: BTreeMap::new(),
        };
        for i in (items.iter()).filter(|i| in_sight && !i.line.is_empty()) {
            if !c.tracks.contains_key(&i.run) {
                let same = items.iter().filter(|x| x.run == i.run);
                let track = Track::new(same.map(|x| &x.line));
                c.tracks.insert(i.run.clone(), track);
            }
        }
        for (k, i) in items.iter().enumerate() {
            for (a, b) in &i.cloth {
                let l = dist(*a, *b);
                let inner = if i.satin { MARGIN } else { 0.0 };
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
                        c.last[at] = k + 1;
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

    /// Length of the straight way that would be seen when object `k` (and
    /// what comes after) is sewn.
    fn shown(&self, a: Point, b: Point, k: usize) -> f64 {
        let l = dist(a, b);
        let n = (l / CELL) as usize + 1;
        let seen = (0..=n).filter(|t| {
            let p = between(a, b, *t as f64 / n as f64);
            self.last[self.at(self.cell(p))] <= k
        });
        seen.count() as f64 * l / (n + 1) as f64
    }

    /// The way from `a` to `b` under what is sewn from object `k` on: its two
    /// ends if it can be straight, None if there is none.
    fn way(&self, a: Point, b: Point, k: usize) -> Option<Vec<Point>> {
        if self.shown(a, b, k) <= SHOWN {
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
        cost[from] = (turn, 0, from);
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
                    let next_cost = c + if self.last[next] > k { step } else { 10 * step };
                    if cost[next].0 != turn || next_cost < cost[next].1 {
                        cost[next] = (turn, next_cost, at);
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
            at = cost[at].2;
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

/// How far from the thread of the original the ends of its join may be, mm.
const SAME_JOIN: f64 = 4.0;

/// From the end `a` of the object before to the beginning `b` of object `k`:
/// hidden under what comes later, or in sight where the original left it in
/// sight too. With its cost.
fn join(cloth: &Cloth, items: &[Item], k: usize, a: Point, b: Point) -> Option<(f64, Vec<Point>)> {
    let long = |w: &[Point]| w.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
    if let Some(way) = cloth.way(a, b, k) {
        return Some((0.1 * long(&way), way));
    }
    let strokes = cloth.in_sight && !items[k].line.is_empty() && !items[k - 1].line.is_empty();
    let track = cloth.tracks.get(&items[k].run).filter(|_| strokes);
    if let Some(way) = track.and_then(|t| t.way(a, b)) {
        return Some((5.0 + 0.1 * long(&way), way));
    }
    let own = &items[k].before;
    let (first, last) = (own.first()?, own.last()?);
    let seen: f64 = own.windows(2).map(|w| cloth.shown(w[0], w[1], k)).sum();
    if seen <= SHOWN || dist(a, *first) > SAME_JOIN || dist(b, *last) > SAME_JOIN {
        return None;
    }
    // Straight, unless the original went round by more than this.
    const ROUND: f64 = 2.0;
    let round = |p: &&Point| point_segment(**p, a, b).0 > ROUND;
    let mut way = vec![a];
    way.extend(own[1..own.len() - 1].iter().filter(round));
    way.push(b);
    let way: Vec<Point> = (douglas_peucker(&way, 0.3).iter())
        .map(|&i| way[i])
        .collect();
    // A way round in sight would be an object nobody covers (D7).
    (way.len() == 2 || cloth.in_sight).then(|| (10.0 + 0.1 * long(&way), way))
}

/// The strokes of a run as points joined one to the next, and where two
/// strokes touch.
struct Track {
    at: Vec<Point>,
    next: Vec<Vec<usize>>,
    grid: BTreeMap<[i64; 2], Vec<usize>>,
}

impl Track {
    /// Between two points of a line, and between lines that touch, mm.
    const STEP: f64 = 0.5;
    const JOINED: f64 = 0.6;

    fn new<'a>(lines: impl Iterator<Item = &'a Vec<Point>>) -> Track {
        let mut t = Track {
            at: Vec::new(),
            next: Vec::new(),
            grid: BTreeMap::new(),
        };
        for w in lines.flat_map(|l| l.windows(2)) {
            let n = (dist(w[0], w[1]) / Track::STEP).ceil().max(1.0) as usize;
            for k in 0..=n {
                let j = t.at.len();
                t.at.push(between(w[0], w[1], k as f64 / n as f64));
                t.next.push(Vec::new());
                if k > 0 {
                    t.next[j].push(j - 1);
                    t.next[j - 1].push(j);
                }
            }
        }
        for (j, p) in t.at.iter().enumerate() {
            t.grid.entry(Track::cell(*p)).or_default().push(j);
        }
        let near: Vec<Vec<usize>> = t.at.iter().map(|p| t.near(*p)).collect();
        for (j, n) in near.into_iter().enumerate() {
            t.next[j].extend(n.into_iter().filter(|&i| i != j));
        }
        t
    }

    fn cell(p: Point) -> [i64; 2] {
        [0, 1].map(|d| (p[d] / Track::JOINED).floor() as i64)
    }

    fn near(&self, p: Point) -> Vec<usize> {
        let [x, y] = Track::cell(p);
        let around = (x - 1..=x + 1).flat_map(move |x| (y - 1..=y + 1).map(move |y| [x, y]));
        around
            .flat_map(|c| self.grid.get(&c).into_iter().flatten().copied())
            .filter(|&j| dist(p, self.at[j]) <= Track::JOINED)
            .collect()
    }

    /// The shortest way from `a` to `b` along the strokes.
    fn way(&self, a: Point, b: Point) -> Option<Vec<Point>> {
        // Microns, so that the order does not hang on a rounding.
        let cost = |p: Point, q: Point| (dist(p, q) * 1000.0).round() as u64 + 1;
        let goal = self.near(b);
        let mut best: Vec<(u64, usize)> = vec![(u64::MAX, usize::MAX); self.at.len()];
        let mut open = BinaryHeap::new();
        for i in self.near(a) {
            best[i].0 = cost(a, self.at[i]);
            open.push(Reverse((best[i].0, i)));
        }
        let mut found: Option<(u64, usize)> = None;
        while let Some(Reverse((c, i))) = open.pop() {
            if found.is_some_and(|f| f.0 <= c) {
                break;
            }
            if c > best[i].0 {
                continue;
            }
            if goal.contains(&i) {
                let c = c + cost(self.at[i], b);
                if found.is_none_or(|f| c < f.0) {
                    found = Some((c, i));
                }
            }
            for &j in &self.next[i] {
                let c = c + cost(self.at[i], self.at[j]);
                if c < best[j].0 {
                    best[j] = (c, i);
                    open.push(Reverse((c, j)));
                }
            }
        }
        let mut i = found?.1;
        let mut way = vec![b];
        while i != usize::MAX {
            way.push(self.at[i]);
            i = best[i].1;
        }
        way.push(a);
        way.reverse();
        let keep = douglas_peucker(&way, 0.1);
        Some(keep.iter().map(|&i| way[i]).collect())
    }
}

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
                    let a = items[i - 1].ways[u][1];
                    let cost = join(cloth, items, i, a, way[0]).map_or(100.0, |j| j.0);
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
    o.end = None;
    o.force_lock = None;
    o
}

/// Turns the objects and links them: a straight join where it is hidden, a
/// running line under what comes later, otherwise a cut.
pub fn order(objects: Vec<Object>, items: &[Item], link_shown: f64, in_sight: bool) -> Vec<Object> {
    if items.iter().any(|i| i.ways.is_empty()) {
        return objects;
    }
    let cloth = Cloth::new(items, link_shown, in_sight);
    let chosen = directions(items, &cloth);
    let ends = |k: usize| items[k].ways.get(chosen[k]).copied();
    let mut out: Vec<Object> = Vec::with_capacity(objects.len());
    let mut walks = 0;
    for (k, mut o) in objects.into_iter().enumerate() {
        // A manual begins and ends where its points do.
        if let Some([a, b]) = ends(k).filter(|_| o.stitch["type"] != "manual") {
            (o.start, o.end) = (Some(a), Some(b));
        }
        let linked = k > 0 && items[k].run == items[k - 1].run;
        if let (true, Some(a), Some(b)) = (linked, k.checked_sub(1).and_then(ends), ends(k)) {
            let one = out.last_mut().expect("an object");
            if let Some((cost, way)) = join(&cloth, items, k, a[1], b[0]) {
                // The needle comes out at a corner of the last row: the
                // straight way must be hidden from there too.
                let near = |r: &&(Point, Point)| dist(between(r.0, r.1, 0.5), a[1]);
                let row = (items[k - 1].cloth.iter())
                    .min_by(|a, b| near(a).total_cmp(&near(b)))
                    .filter(|_| items[k - 1].satin);
                let hidden = |c: &&Point| cloth.shown(**c, way[1], k) <= SHOWN;
                let straight = way.len() == 2
                    && (cost >= 10.0 || row.is_none_or(|(p, q)| [p, q].iter().all(hidden)));
                one.link = Some("join".to_owned());
                one.trim_after = None;
                if !straight {
                    walks += 1;
                    let walk = travel(one, &way, walks);
                    out.push(walk);
                }
            } else {
                one.link = None;
                one.trim_after = Some(true);
                // A cut needs a tie on both sides.
                if one.stitch["type"] != "manual" {
                    let start = one.ties == "start" || one.ties == "both";
                    one.ties = if start { "both" } else { "end" }.to_owned();
                }
                if o.stitch["type"] != "manual" {
                    o.ties = if o.ties == "end" || o.ties == "both" {
                        "both"
                    } else {
                        "start"
                    }
                    .to_owned();
                }
            }
        }
        out.push(o);
    }
    out
}
