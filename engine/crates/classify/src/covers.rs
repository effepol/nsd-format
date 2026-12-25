//! Covers and service (CONTRATTO.md §2.3, M3B): the type of every painted
//! region, and what the stitches outside the regions are: underlay, tie,
//! link or visible running stitch.
//!
//! The covers come first. The service is asked the questions of the contract
//! in their order; of underlay, ties and links only the kind is kept.

use std::collections::{BTreeMap, BTreeSet};

use nsd_rec_model::{Config, Point, Range, Region, RegionRun, Regions, ServiceConfig, Stitches};
use nsd_rec_segment::grid::{close, open, paint, rings, Frame, Strand};
use serde::Serialize;

/// Cells of the masks, mm.
const CELL: f64 = 0.1;
/// Pieces sewn within this many records of each other are one.
const SAME_PIECE: usize = 4;
/// Fewer stitches than this say nothing about a piece.
const SMALL_PIECE: usize = 12;

/// Type of a cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Satin,
    SplitSatin,
    Fill,
}

/// Kind of underlay of a cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Underlay {
    Center,
    Contour,
    Zigzag,
    /// Under a fill; its rows and its edge run are told apart in M4.
    Fill,
}

/// What a stretch of service is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Tie,
    /// Under a cover sewn later. Which kinds are switched on is in the cover.
    Underlay,
    /// From one cover to the next, or hidden: its stitches are dropped.
    Link,
    /// Visible running stitch: an object.
    Running,
}

/// A cover: a region, or a part of it of its own type.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cover {
    /// The id of the region; `…a1.1`, `…a1.2` if it holds two covers.
    pub id: String,
    pub region: String,
    pub run: String,
    pub thread: u32,
    pub kind: Kind,
    pub records: Vec<Range>,
    /// Switched on, in the order of [`Underlay`].
    pub underlay: Vec<Underlay>,
    /// The kinds above were decided by the other columns of the colour.
    pub doubtful: bool,
    /// A fill that shares its region with a satin, from its own stitches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<OwnShape>,
}

/// What a region says of itself ([`Region`]), for a fill that is a part of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnShape {
    pub outline: Vec<Point>,
    /// Holes, and the outlines of any other piece.
    pub holes: Vec<Vec<Point>>,
    /// Degrees, counter-clockwise.
    pub direction: f64,
    /// Thread per area, mm/mm².
    pub density: f64,
    /// Drawn around the rows (`to_the_points`).
    pub rows: bool,
}

/// A stretch of service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub run: String,
    pub records: Range,
    pub role: Role,
    /// Underlay: the cover it is under and its kind, where it is clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// The other covers of the run that it is under too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Underlay>,
}

/// Result of step 3 on the regions. It becomes `classified.json` when the
/// chain moves from layers to regions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Covers {
    pub covers: Vec<Cover>,
    pub service: Vec<Service>,
}

/// Classifies regions and service.
pub fn covers(st: &Stitches, rg: &Regions, cfg: &Config) -> Covers {
    let design = Design::new(st);
    // A sparse region is a cover only as a satin with no underlay (018); a
    // sparse fill is not yet one (M4, step 5): its records go back to service.
    let mut rg = rg.clone();
    for b in &mut rg.blocks {
        let thread = b.thread;
        for run in &mut b.runs {
            let sparse: Vec<usize> = (0..run.regions.len())
                .filter(|&i| {
                    let r = &run.regions[i];
                    r.sparse
                        && Area::of(&design, run, r, 0, thread, cfg)
                            .0
                            .iter()
                            .any(|a| a.cover.kind == Kind::Fill)
                })
                .collect();
            for &i in sparse.iter().rev() {
                let r = run.regions.remove(i);
                run.service.extend(r.records);
            }
            if !sparse.is_empty() {
                run.service.sort_by_key(|r| r.0);
                let mut merged: Vec<Range> = Vec::new();
                for r in run.service.drain(..) {
                    match merged.last_mut() {
                        Some(l) if r.0 <= l.1 + 1 => l.1 = l.1.max(r.1),
                        _ => merged.push(r),
                    }
                }
                run.service = merged;
            }
        }
    }
    let rg = &rg;
    let mut runs: Vec<(&RegionRun, u32)> = Vec::new();
    for b in &rg.blocks {
        runs.extend(b.runs.iter().map(|r| (r, b.thread)));
    }
    let mut areas: Vec<Area> = Vec::new();
    // What a divided region gives back is service, with the rest of its run.
    let mut given: Vec<RegionRun> = Vec::with_capacity(runs.len());
    for (k, (run, thread)) in runs.iter().enumerate() {
        let mut run = (*run).clone();
        for n in 0..run.regions.len() {
            let points = (run.regions[n].holes.is_empty())
                .then(|| to_the_points(&design, &mut run, n, cfg))
                .flatten();
            let (mut own, back) = Area::of(&design, &run, &run.regions[n], k, *thread, cfg);
            if let [one] = own.as_mut_slice() {
                if one.cover.kind == Kind::Fill && points.is_some() {
                    one.cover.own = points;
                }
            }
            areas.extend(own);
            run.service.extend(back);
        }
        run.service.sort_by_key(|r| r.0);
        given.push(run);
    }
    let runs: Vec<(&RegionRun, u32)> = (given.iter().zip(&runs)).map(|(g, r)| (g, r.1)).collect();

    let sc = &cfg.service;
    let mut places: BTreeMap<usize, Place> = BTreeMap::new();
    for (k, (run, _)) in runs.iter().enumerate() {
        place_run(&design, run, k, &areas, cfg, &mut places);
    }
    drop_stray_ties(&runs, &mut places);
    switch_on(&design, &mut areas, &places, sc);

    let mut service = Vec::new();
    for (run, _) in &runs {
        let roles = roles(&design, run, &areas, &places, cfg);
        for range in &run.service {
            let mut open: Option<Service> = None;
            for i in (range.0..=range.1).filter(|&i| design.sewn[i]) {
                // The first penetration of a run goes with the next stitch.
                let role = roles
                    .get(&i)
                    .or_else(|| roles.get(&(i + 1)))
                    .copied()
                    .unwrap_or(Role::Link);
                let (of, also, kind) = match places.get(&i) {
                    Some(Place::Under(u, k)) if role == Role::Underlay => {
                        let id = |&a: &usize| areas[a].cover.id.clone();
                        (Some(id(&u[0])), u[1..].iter().map(id).collect(), *k)
                    }
                    _ => (None, Vec::new(), None),
                };
                match &mut open {
                    Some(s)
                        if s.role == role
                            && s.of == of
                            && (kind.is_none() || s.kind.is_none() || s.kind == kind) =>
                    {
                        s.records.1 = i;
                        s.kind = s.kind.or(kind);
                        s.also.extend(also);
                        s.also.sort_unstable();
                        s.also.dedup();
                    }
                    _ => {
                        service.extend(open.take());
                        open = Some(Service {
                            run: run.id.clone(),
                            records: Range(i, i),
                            role,
                            of,
                            also,
                            kind,
                        });
                    }
                }
            }
            service.extend(open);
        }
    }
    let covers = areas.into_iter().map(|a| a.cover).collect();
    Covers { covers, service }
}

/// Positions of the records.
struct Design {
    at: Vec<(f64, f64)>,
    sewn: Vec<bool>,
    /// The penetration before each record.
    before: Vec<Option<usize>>,
}

impl Design {
    fn new(st: &Stitches) -> Design {
        let mut last = None;
        let mut before = Vec::with_capacity(st.records.len());
        for (i, r) in st.records.iter().enumerate() {
            before.push(last);
            if r.command.is_penetration() {
                last = Some(i);
            }
        }
        Design {
            at: st.records.iter().map(|r| (r.x, r.y)).collect(),
            sewn: st
                .records
                .iter()
                .map(|r| r.command.is_penetration())
                .collect(),
            before,
        }
    }

    /// Start and end of the stitch that arrives at record `i`.
    fn stitch(&self, i: usize) -> Option<((f64, f64), (f64, f64))> {
        (self.sewn[i]).then_some(())?;
        Some((self.at[self.before[i]?], self.at[i]))
    }

    fn length(&self, i: usize) -> f64 {
        self.stitch(i).map_or(0.0, |(a, b)| distance(a, b))
    }

    fn middle(&self, i: usize) -> Option<(f64, f64)> {
        let (a, b) = self.stitch(i)?;
        Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
    }

    /// The two stitches run opposite ways, within 30°.
    fn opposed(&self, i: usize, j: usize) -> bool {
        match (self.stitch(i), self.stitch(j)) {
            (Some((a, b)), Some((c, d))) => {
                let dot = (b.0 - a.0) * (d.0 - c.0) + (b.1 - a.1) * (d.1 - c.1);
                dot < -0.866 * distance(a, b) * distance(c, d)
            }
            _ => false,
        }
    }

    /// Stitch `j` turns back on stitch `i`.
    fn back(&self, i: usize, j: usize) -> bool {
        match (self.stitch(i), self.stitch(j)) {
            (Some((a, b)), Some((c, d))) => {
                (b.0 - a.0) * (d.0 - c.0) + (b.1 - a.1) * (d.1 - c.1) < 0.0
            }
            _ => false,
        }
    }
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}

fn cell(v: f64) -> i32 {
    libm::round(v / CELL) as i32
}

/// Angle between two orientations, 0–90.
fn between(a: f64, b: f64) -> f64 {
    let d = (a - b).abs() % 180.0;
    d.min(180.0 - d)
}

/// Value below which the share `q` of `v` lies.
fn quantile(v: &[f64], q: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n => v[libm::round((n - 1) as f64 * q) as usize],
    }
}

/// One way across the cover, from turn to turn: records and length.
struct Pass {
    first: usize,
    last: usize,
    from: (f64, f64),
    to: (f64, f64),
    length: f64,
}

/// A piece of a region sewn in one go.
struct Piece {
    records: Range,
    stitches: usize,
    kind: Kind,
    /// Median pass length.
    pass: f64,
    /// Longest passes over the median.
    ratio: f64,
    /// A fill by its uneven width.
    uneven: bool,
    /// The satin around a fill sewn just before or after it.
    border: bool,
    /// A fill by its level rows (`level_rows`).
    level: bool,
}

/// The step from a row to the next along the edge, at most (mm).
const ROW_STEP: f64 = 1.0;
/// How far from its direction the ends of a level row may be: the grid of a DST.
const LEVEL: f64 = 0.11;

fn passes(d: &Design, first: usize, last: usize) -> Vec<Pass> {
    let ids: Vec<usize> = (first..=last).filter(|&i| d.length(i) > 0.0).collect();
    let mut out: Vec<Pass> = Vec::new();
    // At the end of a level row the reference engine takes one short step along
    // the edge and comes back: the turn is there.
    let steps = |k: usize| {
        k > 0
            && k + 1 < ids.len()
            && d.length(ids[k]) <= ROW_STEP
            && !d.back(ids[k], ids[k + 1])
            && d.opposed(ids[k - 1], ids[k + 1])
    };
    for (k, &i) in ids.iter().enumerate() {
        let (a, b) = d.stitch(i).expect("a stitch with a length");
        if k > 0 && !d.back(ids[k - 1], i) && !steps(k) {
            let p = out.last_mut().expect("a pass is open");
            p.last = i;
            p.to = b;
            p.length += distance(a, b);
        } else {
            out.push(Pass {
                first: i,
                last: i,
                from: a,
                to: b,
                length: distance(a, b),
            });
        }
    }
    out
}

/// The rows of a tatami lie all level, and at the end of each one the thread
/// takes a short stitch of its own to the next. A satin comes back aslant: no
/// such stitch, and only every other row is level. Told so, a tatami is one
/// also where most rows are a single stitch (stars of 3 mm, rows of 0.25).
fn level_rows(d: &Design, records: Range, rows: usize, cfg: &Config) -> Option<f64> {
    /// Shortest stitch that says a direction, how far from it the ends of a
    /// level one may be (the grid of a DST), longest step to the next row, mm.
    const LONG: f64 = 0.8;
    /// A stitch so near the mean direction is a row, degrees.
    const NEAR: f64 = 10.0;
    let all: Vec<usize> = (records.0..=records.1)
        .filter(|&i| d.length(i) > 0.0)
        .collect();
    let vector = |i: usize| {
        d.stitch(i)
            .map_or((0.0, 0.0), |(a, b)| (b.0 - a.0, b.1 - a.1))
    };
    let long: Vec<usize> = (all.iter().copied())
        .filter(|&i| d.length(i) >= LONG)
        .collect();
    if long.len() < 6 || rows < 6 {
        return None;
    }
    // The mean of them all, then of those within `NEAR` of it: a few aslant,
    // the ways between the rows, are enough to tilt it off the grid.
    let direction = |near: Option<f64>| {
        let (mut x, mut y) = (0.0, 0.0);
        for &i in &long {
            let (u, v) = vector(i);
            let t = libm::atan2(v, u);
            if near.is_none_or(|n| between((t - n).to_degrees(), 0.0) <= NEAR) {
                x += d.length(i) * libm::cos(2.0 * t);
                y += d.length(i) * libm::sin(2.0 * t);
            }
        }
        libm::atan2(y, x) / 2.0
    };
    let t = direction(Some(direction(None)));
    let level = |i: usize| {
        let (u, v) = vector(i);
        (v * libm::cos(t) - u * libm::sin(t)).abs() <= LEVEL
    };
    let flat = long.iter().filter(|&&i| level(i)).count() as f64;
    // Shorter than the rows: the way back of a satin 0.8 wide is a row too.
    let lengths: Vec<f64> = long.iter().map(|&i| d.length(i)).collect();
    let short = ROW_STEP.min(0.6 * quantile(&lengths, 0.5));
    let steps = (all.windows(3))
        .filter(|w| level(w[0]) && !level(w[1]) && level(w[2]) && d.length(w[1]) <= short)
        .count() as f64;
    (flat >= cfg.cover.level_share * long.len() as f64
        && steps >= cfg.cover.level_steps * (rows - 1) as f64)
        .then_some(t)
}

/// Cell of the outline drawn through the ends of the rows, mm.
const FINE: f64 = 0.02;

/// The points of a small tatami: rows too short and too few for the cloth to
/// be covered there, left to the service (a star of 3 mm came out without its
/// tips). Rows level as the others, each beside one already of the fill and
/// where there is none yet, come back to it, from one to the next; and the
/// outline is drawn around the rows.
fn to_the_points(d: &Design, run: &mut RegionRun, k: usize, cfg: &Config) -> Option<OwnShape> {
    // Small: one whose outline may be `outline.smallRing` long at most.
    let ring = cfg.outline.small_ring;
    if run.regions[k].area > ring * ring / (4.0 * std::f64::consts::PI) {
        return None;
    }
    let pieces = merged(&run.regions[k].records);
    let t = (pieces.iter()).find_map(|r| level_rows(d, *r, passes(d, r.0, r.1).len(), cfg))?;
    let (c, s) = (libm::cos(t), libm::sin(t));
    // Along the rows and across them.
    let turned = |p: (f64, f64)| (p.0 * c + p.1 * s, p.1 * c - p.0 * s);
    // The first penetration of a run comes from the run before, across a trim:
    // that is no row (a star of `606` had a tip 5.9 mm long).
    let first = (run.records.0..=run.records.1).find(|&i| d.sewn[i]);
    let row = |i: usize| -> Option<[f64; 3]> {
        let (a, b) = d.stitch(i).filter(|_| first != Some(i))?;
        let (a, b) = (turned(a), turned(b));
        ((a.1 - b.1).abs() <= LEVEL && (a.0 - b.0).abs() > (a.1 - b.1).abs())
            .then(|| [a.0.min(b.0), a.0.max(b.0), (a.1 + b.1) / 2.0])
    };
    let mut rows: Vec<[f64; 3]> = (run.regions[k].records.iter())
        .flat_map(|r| r.0..=r.1)
        .filter_map(row)
        .collect();
    let mut at: Vec<f64> = rows.iter().map(|r| r[2]).collect();
    at.sort_by(f64::total_cmp);
    let gaps: Vec<f64> = (at.windows(2).map(|w| w[1] - w[0]))
        .filter(|g| *g > 0.5 * LEVEL)
        .collect();
    // On the grid of a DST rows 0.25 apart are 0.2 or 0.3: their mean, without
    // the holes where a row is missing.
    let most = 2.0 * quantile(&gaps, 0.5);
    let near: Vec<f64> = gaps.iter().copied().filter(|g| *g <= most).collect();
    let step = near.iter().sum::<f64>() / near.len().max(1) as f64;
    if !(CELL..=ROW_STEP).contains(&step) {
        return None;
    }
    let mut found: BTreeSet<usize> = BTreeSet::new();
    let free: Vec<usize> = (run.service.iter().flat_map(|r| r.0..=r.1))
        .filter(|i| {
            !run.regions
                .iter()
                .any(|x| x.records.iter().any(|r| (r.0..=r.1).contains(i)))
        })
        .collect();
    loop {
        let before = found.len();
        for &i in free.iter().filter(|i| row(**i).is_some()) {
            if found.contains(&i) {
                continue;
            }
            let Some(r) = row(i) else { continue };
            let over = |q: &[f64; 3], by: f64| q[0] - by < r[1] && r[0] < q[1] + by;
            let off = |q: &[f64; 3]| (q[2] - r[2]).abs();
            let there = rows
                .iter()
                .any(|q| over(q, -0.5 * CELL) && off(q) < 0.6 * step);
            let beside = rows.iter().any(|q| over(q, step) && off(q) <= 2.6 * step);
            if beside && !there {
                rows.push(r);
                found.insert(i);
            }
        }
        if found.len() == before {
            break;
        }
    }
    // The short steps between them.
    for w in found.clone().iter().collect::<Vec<_>>().windows(2) {
        let between = w[0] + 1..*w[1];
        if between.len() <= 2 && between.clone().all(|i| d.length(i) <= ROW_STEP) {
            found.extend(between.filter(|i| free.contains(i)));
        }
    }
    let gone = |i: usize| found.contains(&i);
    let kept: Vec<usize> = (run.service.iter().flat_map(|r| r.0..=r.1))
        .filter(|&i| !gone(i))
        .collect();
    run.service = consecutive(&kept);
    let region = &mut run.regions[k];
    let mut own: BTreeSet<usize> = region.records.iter().flat_map(|r| r.0..=r.1).collect();
    own.extend(&found);
    region.records = consecutive(&own.into_iter().collect::<Vec<_>>());

    // One span for the stitches of a row that touch.
    rows.sort_by(|a, b| a[2].total_cmp(&b[2]).then(a[0].total_cmp(&b[0])));
    let mut spans: Vec<[f64; 3]> = Vec::new();
    for r in &rows {
        let same = |q: &&mut [f64; 3]| {
            (q[2] - r[2]).abs() < 0.5 * step && q[0] - CELL <= r[1] && r[0] <= q[1] + CELL
        };
        match spans.iter_mut().rev().find(same) {
            Some(q) => *q = [q[0].min(r[0]), q[1].max(r[1]), q[2]],
            None => spans.push(*r),
        }
    }
    // The cloth between a row and the next: the sides go through their ends.
    let fine = |v: f64| libm::round(v / FINE) as i32;
    let points: Vec<(i32, i32)> = (spans.iter())
        .flat_map(|r| [(fine(r[0]), fine(r[2])), (fine(r[1]), fine(r[2]))])
        .collect();
    let frame = Frame::around(&points, 8);
    let mut cells = vec![0u16; frame.cells()];
    let mut fill = |x: (f64, f64), y: i32| {
        for x in fine(x.0)..=fine(x.1) {
            cells[frame.at(x - frame.origin.0, y - frame.origin.1)] = 1;
        }
    };
    for (n, p) in spans.iter().enumerate() {
        fill((p[0], p[1]), fine(p[2]));
        for q in &spans[n + 1..] {
            let off = q[2] - p[2];
            let over = |a: &[f64; 3], b: &[f64; 3]| a[0] < b[1] && b[0] < a[1];
            // The next one, or the one after it where a row is missing: in a
            // point the shortest may not be sewn.
            let between = |r: &[f64; 3]| {
                r[2] - p[2] > 0.5 * step && q[2] - r[2] > 0.5 * step && over(r, p) && over(r, q)
            };
            let next = off <= 1.6 * step || off <= 2.6 * step && !spans.iter().any(between);
            if off > 0.5 * step && next && over(p, q) {
                let (from, to) = (fine(p[2]), fine(q[2]));
                for y in from..=to {
                    let f = f64::from(y - from) / f64::from((to - from).max(1));
                    fill((p[0] + f * (q[0] - p[0]), p[1] + f * (q[1] - p[1])), y);
                }
            }
        }
    }
    let mut all = rings(&frame, &cells);
    all.sort_by_key(|r| std::cmp::Reverse(r.1));
    let area = all.first()?.1 as f64 * FINE * FINE;
    let outline: Vec<Point> = (all.first()?.0.iter())
        .map(|&(x, y)| {
            let [x, y] = frame.corner(x, y, FINE);
            [x * c - y * s, x * s + y * c]
        })
        .collect();
    // From row to row on average: with so few of them the thread over the
    // area leaves out half a row at either end.
    let mut at: Vec<f64> = spans.iter().map(|r| r[2]).collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|b, a| *b - *a < 0.5 * step);
    let mean = (at[at.len() - 1] - at[0]) / (at.len().max(2) - 1) as f64;
    region.outline.clone_from(&outline);
    region.area = area;
    Some(OwnShape {
        outline,
        holes: Vec::new(),
        direction: ((-t.to_degrees()).rem_euclid(180.0) * 1e6).round() / 1e6,
        density: 1.0 / mean.max(FINE),
        rows: true,
    })
}

/// Records in one go.
fn consecutive(records: &[usize]) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    for &i in records {
        match out.last_mut() {
            Some(l) if l.1 + 1 == i => l.1 = i,
            _ => out.push(Range(i, i)),
        }
    }
    out
}

/// The stretches of a region, one where they are within `SAME_PIECE`.
fn merged(records: &[Range]) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    for r in records {
        match out.last_mut() {
            Some(l) if r.0 - l.1 <= SAME_PIECE => l.1 = r.1,
            _ => out.push(*r),
        }
    }
    out
}

impl Piece {
    fn new(d: &Design, records: Range, cfg: &Config) -> Piece {
        let ways = passes(d, records.0, records.1);
        let lengths: Vec<f64> = ways.iter().map(|p| p.length).collect();
        let half = 0.5 * quantile(&lengths, 0.5);
        let long: Vec<&Pass> = ways.iter().filter(|p| p.length > half).collect();
        let lengths: Vec<f64> = long.iter().map(|p| p.length).collect();
        let pass = quantile(&lengths, 0.5);
        let split = long.iter().filter(|p| p.last > p.first).count();
        let split = split as f64 >= cfg.cover.split_share * long.len().max(1) as f64;
        // The width of a split satin follows its column. A wide area whose
        // rows go from narrow to several times as wide is a fill, even if its
        // direction turns (frond of 601).
        let all: Vec<f64> = ways.iter().map(|p| p.length).collect();
        let (low, mid, high) = (
            quantile(&all, 0.1),
            quantile(&all, 0.5),
            quantile(&all, 0.9),
        );
        let uneven = ways.len() >= cfg.cover.uneven_rows
            && high >= cfg.cover.wide
            && high >= cfg.cover.uneven_ratio * low
            && high >= 1.6 * mid;
        let turns = spread(&long) > cfg.cover.fill_angle_spread;
        // Passes all as wide, as in the bar of a letter.
        let steady = quantile(&lengths, 0.9) <= cfg.cover.lattice_width * quantile(&lengths, 0.1);
        let level = level_rows(d, records, ways.len(), cfg).is_some();
        let kind = match (split, turns) {
            _ if level => Kind::Fill,
            (false, _) => Kind::Satin,
            (true, true) if uneven => Kind::Fill,
            (true, true) => Kind::SplitSatin,
            // Rows broken all at the same place are the passes of a satin.
            (true, false)
                if pass <= cfg.cover.max_satin_width
                    && quantile(&lengths, 0.95) < cfg.cover.row_ratio * pass
                    && aligned(d, &long, cfg.cover.aligned_rows) =>
            {
                Kind::SplitSatin
            }
            // The penetrations of a fill fall in regular rows, repeated
            // every few rows. Scattered, in passes all as wide, they split a
            // satin (018); the fronds of 601, uneven, are fills all the same.
            (true, false)
                if steady
                    // Wider than a satin may be it is a fill whose stitches
                    // fall by chance (M5, a tatami of random lengths).
                    && pass <= cfg.cover.max_satin_width
                    && regular(d, &long, cfg.cover.lattice) < cfg.cover.lattice_share =>
            {
                Kind::SplitSatin
            }
            (true, false) => Kind::Fill,
        };
        Piece {
            records,
            stitches: records.1 - records.0 + 1,
            kind,
            pass,
            ratio: quantile(&lengths, 0.95) / pass.max(CELL),
            uneven: uneven && split && turns,
            border: false,
            level,
        }
    }
}

/// A fill and its satin border sewn in one go (the crown of 013): where the
/// rows, broken by penetrations, give way to passes from edge to edge, at
/// most half as long. Each side has enough passes and is what it seems alone.
fn bordered(d: &Design, r: Range, cfg: &Config) -> Option<[Piece; 2]> {
    let ways = passes(d, r.0, r.1);
    let n = ways.len();
    let least = cfg.cover.border_rows;
    if n < 2 * least {
        return None;
    }
    // The cut that leaves the most broken passes on one side and the most
    // whole ones on the other.
    let broken: Vec<i64> = (ways.iter())
        .map(|p| if p.last > p.first { 1 } else { -1 })
        .collect();
    let all: i64 = broken.iter().sum();
    let mut sum: i64 = broken[..least].iter().sum();
    let (mut best, mut cut) = (0, 0);
    for (k, next) in broken.iter().enumerate().take(n - least + 1).skip(least) {
        let apart = (2 * sum - all).abs();
        if apart > best {
            (best, cut) = (apart, k);
        }
        sum += next;
    }
    if cut == 0 {
        return None;
    }
    let at = ways[cut].first;
    let mut two = [Range(r.0, at - 1), Range(at, r.1)].map(|r| Piece::new(d, r, cfg));
    let fill = two.iter().position(|p| p.kind == Kind::Fill)?;
    let border = 1 - fill;
    if two[border].kind != Kind::Satin || 2.0 * two[border].pass > two[fill].pass {
        return None;
    }
    // It goes around it: the narrow passes of a tip do not (504).
    let size = |r: Range| {
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in (r.0..=r.1).filter(|&i| d.sewn[i]).map(|i| d.at[i]) {
            b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
        }
        b
    };
    let (f, b) = (size(two[fill].records), size(two[border].records));
    if b[0] > f[0] || b[1] > f[1] || b[2] < f[2] || b[3] < f[3] {
        return None;
    }
    two[border].border = true;
    Some(two)
}

/// The stitches of a row end beside those of the row before: no stagger.
fn aligned(d: &Design, ways: &[&Pass], beside: f64) -> bool {
    let inner = |p: &Pass| -> Vec<(f64, f64)> {
        let all = (p.first..p.last).filter(|&i| d.sewn[i]);
        all.map(|i| d.at[i]).collect()
    };
    let mut off: Vec<f64> = Vec::new();
    for w in ways.windows(2) {
        let (a, b) = (inner(w[0]), inner(w[1]));
        for p in &a {
            let near = b.iter().map(|q| distance(*p, *q));
            off.push(near.fold(f64::INFINITY, f64::min));
        }
    }
    off.len() >= 10 && quantile(&off, 0.8) <= beside
}

/// A row: its direction and the penetrations inside it.
type Row = ((f64, f64), Vec<(f64, f64)>);

/// The best share, over a repeat of 1 to 6 rows, of the penetrations inside
/// a row with one of the row that many rows later within `near` mm along the
/// row: a fill repeats its pattern (501: 0,95), a split satin may not (018:
/// 0,34 at most).
fn regular(d: &Design, ways: &[&Pass], near: f64) -> f64 {
    let rows: Vec<Row> = ways
        .iter()
        .filter(|p| p.last > p.first)
        .map(|p| {
            let len = distance(p.from, p.to).max(CELL);
            let along = ((p.to.0 - p.from.0) / len, (p.to.1 - p.from.1) / len);
            let inside = (p.first..p.last).filter_map(|i| d.stitch(i).map(|s| s.1));
            (along, inside.collect())
        })
        .collect();
    let mut best: f64 = 0.0;
    for k in 1..=6 {
        let (mut all, mut lined) = (0usize, 0usize);
        for j in k..rows.len() {
            let ((u, a), (_, b)) = (&rows[j - k], &rows[j]);
            for p in a {
                let Some(q) = b
                    .iter()
                    .min_by(|x, y| distance(*p, **x).total_cmp(&distance(*p, **y)))
                else {
                    continue;
                };
                all += 1;
                if ((q.0 - p.0) * u.0 + (q.1 - p.1) * u.1).abs() < near {
                    lined += 1;
                }
            }
        }
        if all >= 20 {
            best = best.max(lined as f64 / all as f64);
        }
    }
    if best == 0.0 {
        return 1.0;
    }
    best
}

/// Deviation from the mean direction that holds 90% of the thread, degrees.
fn spread(ways: &[&Pass]) -> f64 {
    let angle = |p: &Pass| libm::atan2(p.to.1 - p.from.1, p.to.0 - p.from.0);
    let (mut c, mut s, mut total) = (0.0, 0.0, 0.0);
    for p in ways {
        c += p.length * libm::cos(2.0 * angle(p));
        s += p.length * libm::sin(2.0 * angle(p));
        total += p.length;
    }
    let mean = libm::atan2(s, c).to_degrees() / 2.0;
    let mut off: Vec<(f64, f64)> = ways
        .iter()
        .map(|p| {
            let a = (angle(p).to_degrees() - mean).rem_euclid(180.0);
            (between(a, 0.0), p.length)
        })
        .collect();
    off.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut sum = 0.0;
    for (a, l) in off {
        sum += l;
        if sum >= 0.9 * total {
            return a;
        }
    }
    0.0
}

/// Two covers in one region, a satin and a fill: a piece of one that lies
/// under rows of the other sewn later is the underlay of that one, by the rule
/// of the regions (`coverage.hiddenShare`), and goes back to the service (the
/// stitches under the large frond of 601, from record 8070, taken for its
/// small leaf). Returns the records given back and the pieces that stay.
fn under_the_other(
    d: &Design,
    pieces: Vec<Piece>,
    region: &Region,
    share: f64,
) -> (Vec<Range>, Vec<Piece>) {
    let edge = |v: f64| libm::round(v / CELL + 0.5) as i32;
    let corners: Vec<(i32, i32)> = (region.outline.iter())
        .map(|p| (edge(p[0]), edge(p[1])))
        .collect();
    let frame = Frame::around(&corners, 2);
    let strand = |i: usize| {
        let ((a, b), (ox, oy)) = (d.stitch(i)?, frame.origin);
        Some(Strand {
            a: (cell(a.0) - ox, cell(a.1) - oy),
            b: (cell(b.0) - ox, cell(b.1) - oy),
        })
    };
    // The last record sewn on every cell, for each of the two.
    let mut last = [vec![0u32; frame.cells()], vec![0u32; frame.cells()]];
    for p in &pieces {
        let of = &mut last[usize::from(p.kind == Kind::Fill)];
        for i in p.records.0 + 1..=p.records.1 {
            if let Some(s) = strand(i) {
                paint(&frame, &s, 5.0, |c| of[c] = of[c].max(i as u32));
            }
        }
    }
    let hidden = |p: &Piece| {
        let other = &last[usize::from(p.kind != Kind::Fill)];
        let (mut under, mut all) = (0usize, 0usize);
        for s in (p.records.0..=p.records.1).filter_map(strand) {
            paint(&frame, &s, 1.0, |c| {
                all += 1;
                under += usize::from(other[c] as usize > p.records.1);
            });
        }
        all > 0 && under as f64 >= share * all as f64
    };
    let (gone, stay): (Vec<Piece>, Vec<Piece>) = pieces.into_iter().partition(hidden);
    (gone.into_iter().map(|p| p.records).collect(), stay)
}

/// A cover with its cells.
struct Area {
    cover: Cover,
    /// Index of its run in the file.
    run: usize,
    pieces: Vec<Piece>,
    frame: Frame,
    mask: Vec<bool>,
    /// Direction samples, by tile of `step` cells.
    field: BTreeMap<(i32, i32), f64>,
    step: i32,
    area: f64,
    /// The threads below show through it.
    sparse: bool,
}

impl Area {
    fn of(
        d: &Design,
        run: &RegionRun,
        region: &Region,
        k: usize,
        thread: u32,
        cfg: &Config,
    ) -> (Vec<Area>, Vec<Range>) {
        let ranges = merged(&region.records);
        let mut pieces: Vec<Piece> = Vec::new();
        for r in &ranges {
            match bordered(d, *r, cfg) {
                Some(two) => pieces.extend(two),
                None => pieces.push(Piece::new(d, *r, cfg)),
            }
        }
        for p in pieces
            .iter_mut()
            .filter(|p| region.rows && p.kind == Kind::Fill)
        {
            p.kind = Kind::SplitSatin;
        }
        // The whole letter decides: a column of constant direction next to one
        // that turns is satin too, if its passes go from edge to edge.
        let count = |p: &[Piece], f: &dyn Fn(Kind) -> bool| -> f64 {
            p.iter()
                .filter(|p| f(p.kind))
                .map(|p| p.stitches as f64)
                .sum()
        };
        let all = count(&pieces, &|_| true);
        // A border says nothing about what it goes around.
        let around: f64 = (pieces.iter().filter(|p| p.border))
            .map(|p| p.stitches as f64)
            .sum();
        let satin = count(&pieces, &|k| k != Kind::Fill) - around;
        if satin >= cfg.cover.letter_share * (all - around) && all > around {
            for p in &mut pieces {
                if p.kind == Kind::Fill && !p.uneven && !p.level && p.ratio < cfg.cover.row_ratio {
                    p.kind = Kind::SplitSatin;
                }
            }
        }
        // The point of a star is too few rows to tell; it is of the star.
        let most = (pieces.iter().filter(|p| p.level))
            .map(|p| p.stitches)
            .max()
            .unwrap_or(0);
        for p in pieces.iter_mut().filter(|p| p.stitches < most) {
            p.kind = Kind::Fill;
        }
        let uneven = pieces.iter().any(|p| p.uneven);
        // Next to such a fill, a narrow piece sewn on its own is a column.
        for p in pieces.iter_mut().filter(|p| uneven && !p.uneven) {
            if p.kind == Kind::Fill
                && !p.level
                && p.pass < 0.5 * cfg.cover.wide
                && p.ratio < cfg.cover.row_ratio
            {
                p.kind = Kind::SplitSatin;
            }
        }
        let fill = count(&pieces, &|k| k == Kind::Fill);
        // Two covers: both a good part of the shape, or a fill next to whole
        // columns sewn on their own.
        let satin = pieces.iter().filter(|p| p.kind != Kind::Fill);
        let columns = uneven && satin.map(|p| p.stitches).max().unwrap_or(0) >= 2 * SMALL_PIECE;
        let two = fill >= cfg.cover.letter_share * all
            && (all - fill >= cfg.cover.letter_share * all || columns || around > 0.0);
        let mut back: Vec<Range> = Vec::new();
        let groups: Vec<Vec<Piece>> = if two {
            let (hidden, pieces) = under_the_other(d, pieces, region, cfg.coverage.hidden_share);
            back = hidden;
            let (a, b): (Vec<Piece>, Vec<Piece>) =
                pieces.into_iter().partition(|p| p.kind != Kind::Fill);
            let mut g = vec![a, b];
            g.retain(|g| !g.is_empty());
            g.sort_by_key(|g| g[0].records.0);
            g
        } else {
            vec![pieces]
        };
        let mut out: Vec<Area> = groups
            .into_iter()
            .enumerate()
            .map(|(j, pieces)| {
                let mut votes: BTreeMap<Kind, usize> = BTreeMap::new();
                let telling = pieces.iter().any(|p| p.stitches >= SMALL_PIECE);
                for p in &pieces {
                    if !telling || p.stitches >= SMALL_PIECE {
                        *votes.entry(p.kind).or_default() += p.stitches;
                    }
                }
                let kind = votes
                    .iter()
                    .rev()
                    .max_by_key(|(_, n)| **n)
                    .map_or(Kind::Satin, |(k, _)| *k);
                let records = if !two {
                    region.records.clone()
                } else {
                    let own = |r: &Range| -> Vec<Range> {
                        (pieces.iter())
                            .map(|p| Range(r.0.max(p.records.0), r.1.min(p.records.1)))
                            .filter(|r| r.0 <= r.1)
                            .collect()
                    };
                    region.records.iter().flat_map(own).collect()
                };
                let cover = Cover {
                    id: if !two {
                        region.id.clone()
                    } else {
                        format!("{}.p{}", region.id, j + 1)
                    },
                    region: region.id.clone(),
                    run: run.id.clone(),
                    thread,
                    kind,
                    records,
                    underlay: Vec::new(),
                    doubtful: false,
                    own: None,
                };
                Area::new(cover, k, pieces, region, cfg)
            })
            .collect();
        if two {
            out.iter_mut().for_each(|a| a.keep_own(d));
        }
        // Only the records the region had.
        let back = (region.records.iter())
            .flat_map(|r| {
                (back.iter())
                    .map(|b| Range(r.0.max(b.0), r.1.min(b.1)))
                    .filter(|r| r.0 <= r.1)
                    .collect::<Vec<_>>()
            })
            .collect();
        (out, back)
    }

    fn new(cover: Cover, run: usize, pieces: Vec<Piece>, region: &Region, cfg: &Config) -> Area {
        // The outline runs along the edges of the cells.
        let edge = |v: f64| libm::round(v / CELL + 0.5) as i32;
        let corners: Vec<(i32, i32)> = region
            .outline
            .iter()
            .map(|p| (edge(p[0]), edge(p[1])))
            .collect();
        let frame = Frame::around(&corners, 2);
        let mut mask = vec![false; frame.cells()];
        for ring in std::iter::once(&region.outline).chain(&region.holes) {
            let n = ring.len();
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                let (x, xb) = (edge(a[0]), edge(b[0]));
                if x != xb {
                    continue;
                }
                let (y0, y1) = (edge(a[1]).min(edge(b[1])), edge(a[1]).max(edge(b[1])));
                // Parity: every vertical edge flips the cells on its right.
                for y in y0..y1 {
                    let from = frame.at(x - frame.origin.0, y - frame.origin.1);
                    let to = frame.at(frame.w as i32 - 1, y - frame.origin.1);
                    mask[from..=to].iter_mut().for_each(|c| *c = !*c);
                }
            }
        }
        let step = (libm::round(cfg.coverage.field_step / CELL) as i32).max(1);
        let tile = |v: f64| cell(v).div_euclid(step);
        let field = region
            .field
            .iter()
            .map(|f| ((tile(f[0]), tile(f[1])), f[2]))
            .collect();
        Area {
            cover,
            run,
            pieces,
            frame,
            mask,
            field,
            step,
            area: region.area,
            sparse: region.sparse,
        }
    }

    fn strand(&self, a: (f64, f64), b: (f64, f64)) -> Strand {
        let (ox, oy) = self.frame.origin;
        Strand {
            a: (cell(a.0) - ox, cell(a.1) - oy),
            b: (cell(b.0) - ox, cell(b.1) - oy),
        }
    }

    /// Two covers in one region: each keeps the cells of its own stitches.
    fn keep_own(&mut self, d: &Design) {
        let mut own = vec![false; self.mask.len()];
        for p in &self.pieces {
            for i in p.records.0..=p.records.1 {
                if let Some((a, b)) = d.stitch(i).filter(|_| i > p.records.0) {
                    paint(&self.frame, &self.strand(a, b), 5.0, |c| own[c] = true);
                }
            }
        }
        self.mask.iter_mut().zip(own).for_each(|(m, o)| *m &= o);
        self.area = self.mask.iter().filter(|m| **m).count() as f64 * CELL * CELL;
        if self.cover.kind == Kind::Fill {
            self.cover.own = self.own_shape(d);
        }
    }

    /// The edge of the cells of a fill, without the ways across (half a
    /// millimetre wide), its direction and its density.
    fn own_shape(&self, d: &Design) -> Option<OwnShape> {
        const GAP: i32 = 5;
        const WAY: i32 = 3;
        let cells: Vec<u16> = self.mask.iter().map(|m| u16::from(*m)).collect();
        let cells = open(&self.frame, &close(&self.frame, &cells, GAP), WAY);
        let mut found = rings(&self.frame, &cells);
        let least = (1.0 / (CELL * CELL)) as i64;
        found.retain(|r| r.1.abs() >= least);
        found.sort_by_key(|r| std::cmp::Reverse(r.1));
        let area = found.iter().map(|r| r.1).sum::<i64>() as f64 * CELL * CELL;
        let mut rings = found.iter().map(|(ring, _)| -> Vec<Point> {
            (ring.iter())
                .map(|&(x, y)| self.frame.corner(x, y, CELL))
                .collect()
        });
        let outline = rings.next()?;
        let (mut x, mut y, mut thread) = (0.0, 0.0, 0.0);
        for p in &self.pieces {
            for i in p.records.0 + 1..=p.records.1 {
                let Some((a, b)) = d.stitch(i) else { continue };
                let l = distance(a, b);
                let t = 2.0 * libm::atan2(a.1 - b.1, b.0 - a.0);
                x += l * libm::cos(t);
                y += l * libm::sin(t);
                thread += l;
            }
        }
        let direction = (libm::atan2(y, x).to_degrees() / 2.0).rem_euclid(180.0);
        Some(OwnShape {
            outline,
            holes: rings.collect(),
            direction: (direction * 1e6).round() / 1e6,
            density: thread / area,
            rows: false,
        })
    }

    fn has(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x - self.frame.origin.0, y - self.frame.origin.1);
        x >= 0
            && y >= 0
            && x < self.frame.w as i32
            && y < self.frame.h as i32
            && self.mask[self.frame.at(x, y)]
    }

    fn holds(&self, p: (f64, f64)) -> bool {
        self.has(cell(p.0), cell(p.1))
    }

    /// Direction of the cover at a point, from the nearest sample, degrees
    /// counter-clockwise.
    fn direction(&self, p: (f64, f64)) -> Option<f64> {
        let (x, y) = (cell(p.0), cell(p.1));
        let (tx, ty) = (x.div_euclid(self.step), y.div_euclid(self.step));
        let mut best: Option<(i32, f64)> = None;
        for j in -3..=3 {
            for i in -3..=3 {
                if let Some(a) = self.field.get(&(tx + i, ty + j)) {
                    let middle = |t: i32| t * self.step + self.step / 2;
                    let (dx, dy) = (middle(tx + i) - x, middle(ty + j) - y);
                    let dist = dx * dx + dy * dy;
                    if best.is_none_or(|b| dist < b.0) {
                        best = Some((dist, *a));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Where a point lies across the column, along its stitches: share of the
    /// width (0–1) and distance from the nearer edge in mm.
    fn across(&self, p: (f64, f64)) -> Option<(f64, f64)> {
        self.holds(p).then_some(())?;
        let a = self.direction(p)?.to_radians();
        let (ux, uy) = (libm::cos(a), -libm::sin(a));
        let (x, y) = (f64::from(cell(p.0)), f64::from(cell(p.1)));
        let reach = |sign: f64| {
            let mut k = 0.0;
            while self.has(
                libm::round(x + sign * k * ux) as i32,
                libm::round(y + sign * k * uy) as i32,
            ) {
                k += 1.0;
            }
            k * CELL
        };
        let (f, b) = (reach(1.0), reach(-1.0));
        Some((f / (f + b), f.min(b)))
    }
}

/// First answer about a stitch of service.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    Tie,
    /// Under covers of its run sewn later; kind by its position.
    Under(Vec<usize>, Option<Underlay>),
    /// Under a cover of another run or thread sewn later: not a sparse one,
    /// the thread below shows through it (the spiral of 020 under its ring).
    Hidden,
    Open,
}

fn place_run(
    d: &Design,
    run: &RegionRun,
    k: usize,
    areas: &[Area],
    cfg: &Config,
    places: &mut BTreeMap<usize, Place>,
) {
    let (cfg, thread) = (&cfg.service, cfg.coverage.thread_width);
    let ids: Vec<usize> = run
        .service
        .iter()
        .flat_map(|r| r.0..=r.1)
        .filter(|&i| i > run.records.0 && d.sewn[i])
        .collect();
    for &i in &ids {
        let Some(m) = d.middle(i) else { continue };
        let under: Vec<usize> = (0..areas.len())
            .filter(|&a| {
                let a = &areas[a];
                let later = a.pieces.iter().any(|p| p.records.1 > i);
                a.run == k && later && a.holds(m)
            })
            .collect();
        let place = if !under.is_empty() {
            Place::Under(under, None)
        } else if areas.iter().any(|a| a.run > k && !a.sparse && a.holds(m)) {
            Place::Hidden
        } else {
            Place::Open
        };
        places.insert(i, place);
    }

    // Kind of underlay, from the position across the column.
    let mut kinds: BTreeMap<usize, Underlay> = BTreeMap::new();
    for &i in &ids {
        let Some(Place::Under(under, _)) = places.get(&i) else {
            continue;
        };
        let a = &areas[under[0]];
        let (Some((from, to)), Some(m)) = (d.stitch(i), d.middle(i)) else {
            continue;
        };
        let (Some((share, edge)), Some(dir)) = (a.across(m), a.direction(m)) else {
            continue;
        };
        let own = libm::atan2(from.1 - to.1, to.0 - from.0).to_degrees();
        let off = between(own.rem_euclid(180.0), dir);
        let crossing = match (a.across(from), a.across(to)) {
            (Some(p), Some(q)) => (p.0 - q.0).abs() > cfg.zigzag_across,
            _ => false,
        };
        // Along the middle: within a share of the width, or within a thread.
        let aside = (share - 0.5).abs();
        let width = edge / share.min(1.0 - share).max(0.01);
        let middle = aside <= cfg.center_band || aside * width <= thread;
        let kind = if crossing {
            Some(Underlay::Zigzag)
        } else if off > 40.0 && middle {
            Some(Underlay::Center)
        } else if off > 35.0 && edge <= cfg.contour_inset {
            Some(Underlay::Contour)
        } else {
            None
        };
        if let Some(k) = kind {
            kinds.insert(i, k);
        }
    }
    // A zigzag is a series: one crossing alone is the way to the other side.
    let zigzag = |i: usize| kinds.get(&i) == Some(&Underlay::Zigzag);
    for &i in &ids {
        if let Some(Place::Under(_, kind)) = places.get_mut(&i) {
            *kind = kinds.get(&i).copied().filter(|k| {
                *k != Underlay::Zigzag
                    || (i.saturating_sub(3)..=i + 3).filter(|&j| zigzag(j)).count() >= 3
            });
        }
    }

    // Ties: a few short stitches that turn back at the start or at the end.
    let starts: Vec<usize> = ids
        .iter()
        .copied()
        .take_while(|&i| i <= run.records.0 + cfg.tie_max_stitches as usize)
        .collect();
    let ends: Vec<usize> = ids
        .iter()
        .rev()
        .copied()
        .take_while(|&i| i + cfg.tie_max_stitches as usize > run.records.1)
        .collect();
    let anchors = [d.at[run.records.0], d.at[run.records.1]];
    for (seq, anchor) in [(starts, anchors[0]), (ends, anchors[1])] {
        let first = seq.first().copied();
        if first != Some(run.records.0 + 1) && first != Some(run.records.1) {
            continue;
        }
        let near = |i: usize| {
            let (a, b) = d.stitch(i).unwrap_or((anchor, anchor));
            distance(a, anchor) <= cfg.tie_radius && distance(b, anchor) <= cfg.tie_radius
        };
        let tie: Vec<usize> = seq.into_iter().take_while(|&i| near(i)).collect();
        let turns = tie.windows(2).any(|w| d.back(w[0], w[1]));
        if tie.len() >= 2 && turns {
            tie.iter().for_each(|&i| {
                places.insert(i, Place::Tie);
            });
        }
    }
}

/// A tie at the start (or at the end) of a single run out of many is a chance
/// shape of the last stitches, not a tie.
fn drop_stray_ties(runs: &[(&RegionRun, u32)], places: &mut BTreeMap<usize, Place>) {
    const MANY: usize = 5;
    if runs.len() < MANY {
        return;
    }
    let tied = |i: usize, places: &BTreeMap<usize, Place>| places.get(&i) == Some(&Place::Tie);
    let starts: Vec<usize> = (runs.iter().map(|r| r.0.records.0 + 1))
        .filter(|&i| tied(i, places))
        .collect();
    let ends: Vec<usize> = (runs.iter().map(|r| r.0.records.1))
        .filter(|&i| tied(i, places))
        .collect();
    for (found, forward) in [(starts, true), (ends, false)] {
        if let [mut i] = found[..] {
            while tied(i, places) {
                places.insert(i, Place::Hidden);
                i = if forward { i + 1 } else { i - 1 };
            }
        }
    }
}

/// Share of the passes of a cover that each kind of underlay runs under.
fn shares(
    d: &Design,
    a: &Area,
    index: usize,
    places: &BTreeMap<usize, Place>,
) -> BTreeMap<Underlay, f64> {
    let mut out = BTreeMap::new();
    for kind in [Underlay::Center, Underlay::Contour, Underlay::Zigzag] {
        let mut painted = vec![false; a.mask.len()];
        for (&i, p) in places {
            if let (Place::Under(under, Some(k)), Some((from, to))) = (p, d.stitch(i)) {
                if *k == kind && under.contains(&index) {
                    paint(&a.frame, &a.strand(from, to), 3.0, |c| painted[c] = true);
                }
            }
        }
        let (mut total, mut hit) = (0usize, 0usize);
        // Rows met on either side of the column, whichever way they go.
        let mut sides = [0usize; 2];
        let mut across: Option<(i32, i32)> = None;
        for piece in &a.pieces {
            for p in passes(d, piece.records.0 + 1, piece.records.1) {
                if p.length < 0.4 * piece.pass {
                    continue;
                }
                total += 1;
                let s = a.strand(p.from, p.to);
                let (dx, dy) = s.delta();
                let n = dx.abs().max(dy.abs()).max(1);
                let met = |k: i32| {
                    let on = |v: i32, dv: i32| {
                        v + libm::round(f64::from(dv) * f64::from(k) / f64::from(n)) as i32
                    };
                    let (x, y) = (on(s.a.0, dx), on(s.a.1, dy));
                    x >= 0
                        && y >= 0
                        && x < a.frame.w as i32
                        && y < a.frame.h as i32
                        && painted[a.frame.at(x, y)]
                };
                let (low, high) = ((0..n / 2).any(met), (n / 2..=n).any(met));
                let turned = across.is_some_and(|c| c.0 * dx + c.1 * dy < 0);
                across = Some(if turned { (-dx, -dy) } else { (dx, dy) });
                let (left, right) = if turned { (high, low) } else { (low, high) };
                sides[0] += usize::from(left);
                sides[1] += usize::from(right);
                // A contour runs along both edges: one edge alone is half.
                hit += if kind == Underlay::Contour {
                    usize::from(low) + usize::from(high)
                } else {
                    2 * usize::from(low || high)
                };
            }
        }
        // A zigzag goes from edge to edge: along one of them only it is a way
        // that passes by (stem of the M of 018, under the diagonal).
        if kind == Underlay::Zigzag && 3 * sides[0].min(sides[1]) < total {
            hit = 0;
        }
        out.insert(kind, hit as f64 / (2 * total.max(1)) as f64);
    }
    out
}

/// Decides the underlay of every cover: column by column, the columns of the
/// same colour in doubt.
fn switch_on(d: &Design, areas: &mut [Area], places: &BTreeMap<usize, Place>, cfg: &ServiceConfig) {
    let found: Vec<BTreeMap<Underlay, f64>> = areas
        .iter()
        .enumerate()
        .map(|(k, a)| match a.cover.kind {
            Kind::Fill => BTreeMap::new(),
            _ => shares(d, a, k, places),
        })
        .collect();
    let mut on: Vec<BTreeSet<Underlay>> = Vec::with_capacity(areas.len());
    for (k, a) in areas.iter().enumerate() {
        let mut set = BTreeSet::new();
        if a.cover.kind == Kind::Fill {
            let thread: f64 = places
                .iter()
                .filter(|(_, p)| matches!(p, Place::Under(u, _) if u.contains(&k)))
                .map(|(&i, _)| d.length(i))
                .sum();
            if thread >= cfg.fill_density * a.area {
                set.insert(Underlay::Fill);
            }
        } else {
            for kind in [Underlay::Contour, Underlay::Zigzag] {
                if found[k][&kind] >= cfg.kind_share {
                    set.insert(kind);
                }
            }
        }
        on.push(set);
    }
    // Satin columns of each colour that have something under them.
    let satin = |a: &Area| a.cover.kind != Kind::Fill;
    let mut colours: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    // Next to a fill in the same region, the pass along the middle is the way
    // from one to the other.
    let shared: Vec<bool> = areas.iter().map(|a| a.cover.id != a.cover.region).collect();
    let way = |k: usize| shared[k];
    for (k, a) in areas.iter().enumerate() {
        if satin(a) && found[k].values().any(|v| *v >= cfg.doubt_share) {
            colours.entry(a.cover.thread).or_default().push(k);
        }
    }
    for members in colours.values() {
        // With another underlay, a pass along the middle counts only if every
        // column of the colour has it: otherwise it is the way to the start.
        let all = members
            .iter()
            .all(|&k| way(k) || found[k][&Underlay::Center] >= cfg.center_share);
        for &k in members {
            let counts = all && !way(k) || on[k].is_empty();
            if found[k][&Underlay::Center] >= cfg.center_share && counts {
                on[k].insert(Underlay::Center);
            }
        }
        // Doubts: the kinds most of the sure columns have.
        let sure: Vec<usize> = members
            .iter()
            .copied()
            .filter(|&k| !on[k].is_empty())
            .collect();
        // More than half of them; at par, more than half of the area.
        let most = |u: Underlay| -> bool {
            let with: Vec<usize> = sure
                .iter()
                .copied()
                .filter(|&k| on[k].contains(&u))
                .collect();
            let area = |v: &[usize]| v.iter().map(|&k| areas[k].area).sum::<f64>();
            2 * with.len() > sure.len()
                || 2 * with.len() == sure.len() && 2.0 * area(&with) > area(&sure)
        };
        let usual: BTreeSet<Underlay> = [Underlay::Center, Underlay::Contour, Underlay::Zigzag]
            .into_iter()
            .filter(|u| most(*u))
            .collect();
        for &k in members {
            let missing: Vec<Underlay> = usual
                .iter()
                .copied()
                .filter(|u| !on[k].contains(u))
                .filter(|u| *u != Underlay::Center || !way(k))
                .filter(|u| on[k].is_empty() || found[k][u] >= cfg.doubt_share)
                .collect();
            if !missing.is_empty() {
                on[k].extend(missing);
                areas[k].cover.doubtful = true;
            }
        }
    }
    for (a, set) in areas.iter_mut().zip(on) {
        a.cover.underlay = set.into_iter().collect();
    }
}

/// The whole stitch runs within `reach` mm of the covers of its run.
fn close_to(d: &Design, run: &RegionRun, areas: &[Area], i: usize, reach: f64) -> bool {
    let Some((a, b)) = d.stitch(i) else {
        return true;
    };
    let r = cell(reach);
    let steps = (cell(distance(a, b)) / 2).max(1);
    (0..=steps).all(|k| {
        let t = f64::from(k) / f64::from(steps);
        let (x, y) = (cell(a.0 + t * (b.0 - a.0)), cell(a.1 + t * (b.1 - a.1)));
        areas.iter().filter(|a| a.cover.run == run.id).any(|a| {
            (-r..=r).any(|v| (-r..=r).any(|u| u * u + v * v <= r * r && a.has(x + u, y + v)))
        })
    })
}

/// The last two questions: link or visible running stitch.
fn roles(
    d: &Design,
    run: &RegionRun,
    areas: &[Area],
    places: &BTreeMap<usize, Place>,
    cfg: &Config,
) -> BTreeMap<usize, Role> {
    let (cfg, least) = (&cfg.service, cfg.coverage.min_stitches as usize);
    let mut out = BTreeMap::new();
    let mut open: Vec<Vec<usize>> = Vec::new();
    for (&i, p) in places.range(run.records.0..=run.records.1) {
        let role = match p {
            Place::Tie => Role::Tie,
            Place::Under(..) => Role::Underlay,
            Place::Hidden => Role::Link,
            Place::Open => {
                match open.last_mut() {
                    Some(g) if d.before[i] == g.last().copied() => g.push(i),
                    _ => open.push(vec![i]),
                }
                continue;
            }
        };
        out.insert(i, role);
    }
    for group in open {
        let (first, last) = (group[0], group[group.len() - 1]);
        let length: f64 = group.iter().map(|&i| d.length(i)).sum();
        let from = d.stitch(first).map_or(d.at[first], |s| s.0);
        let straight = distance(from, d.at[last]).max(0.3);
        let short = length <= cfg.link_detour * straight && length < cfg.link_max_length;
        // Out of the shape and back, between two covered stitches.
        let covered = |i: usize| {
            run.records.0 < i && i <= run.records.1 && places.get(&i) != Some(&Place::Open)
        };
        let bulge = group.len() < least
            && length <= cfg.link_max_length
            && covered(first - 1)
            && covered(last + 1)
            && group
                .iter()
                .all(|&i| close_to(d, run, areas, i, cfg.bulge_depth));
        let link = !run.regions.is_empty() && (short || bulge || length < cfg.tie_radius);
        let role = if link { Role::Link } else { Role::Running };
        group.into_iter().for_each(|i| {
            out.insert(i, role);
        });
    }
    out
}

impl Covers {
    /// Records of the service with a role.
    pub fn with_role(&self, role: Role) -> impl Iterator<Item = &Service> {
        self.service.iter().filter(move |s| s.role == role)
    }
}
