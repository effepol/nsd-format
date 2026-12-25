//! Regions of a run (CONTRATTO.md §2.2, points 3–5): the areas covered by
//! parallel thread, found on the painted grid.
//!
//! A single line of thread painted 0.4 mm wide is as dense under itself as a
//! cover, so density alone does not tell them apart. What makes a cover is
//! parallel thread side by side: the stitches are painted once per direction
//! (12 planes of 15°), and in each plane only what is at least
//! `coverage.minWidth` wide is cover. A stitch belongs to the cover if it
//! lies in the cover of its own direction.

use std::collections::BTreeMap;

use nsd_rec_model::{
    engine, CoverageConfig, Point, Range, Region, RegionBlock, RegionRun, Regions, Stitches,
    FORMAT_VERSION, REGIONS_FORMAT,
};
use serde_json::Map;

use crate::grid::{close, components, open, paint, rings, Frame, Strand};
use crate::{runs_of_block, RawRun};

/// Direction planes of the grid, 15° each.
const PLANES: usize = 12;
/// Stitches on each side that take part in a local measure.
const WINDOW: usize = 4;
/// Longest stretch of stitches mended inside a cover (a narrow fan, the way
/// between the two halves of a column).
const MAX_GAP: usize = 8;
/// Two adjacent groups sewn within this many stitches of each other along
/// their contact are one, whatever their directions (a sharp corner).
const SAME_PASS: usize = 12;

/// Cuts `st` into blocks and runs, and paints the regions of every run.
pub fn regions(st: &Stitches, cfg: &CoverageConfig) -> Regions {
    let blocks = st
        .blocks
        .iter()
        .enumerate()
        .map(|(i, block)| {
            let id = format!("b{}", i + 1);
            let runs = runs_of_block(st, *block)
                .into_iter()
                .enumerate()
                .map(|(j, raw)| run_regions(st, &raw, format!("{id}.r{}", j + 1), cfg))
                .collect();
            RegionBlock {
                id,
                thread: (i + 1) as u32,
                records: *block,
                runs,
                extra: Map::new(),
            }
        })
        .collect();
    Regions {
        format: REGIONS_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: st.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("CoverageConfig is JSON")),
        warnings: Vec::new(),
        blocks,
        extra: Map::new(),
    }
}

/// The stitches of a run on its grid, with their local measures.
struct Run {
    frame: Frame,
    strands: Vec<Strand>,
    length: Vec<f64>,
    /// Orientation in degrees, 0–180, y down.
    angle: Vec<f64>,
    /// The next stitch turns back on this one.
    back: Vec<bool>,
    /// Step across the stitch between penetrations of the same side, the
    /// smaller of the two sides (cells).
    step: Vec<f64>,
}

impl Run {
    fn new(points: &[(i32, i32)], cfg: &CoverageConfig) -> Run {
        let margin = 2 + (2.0 * (cfg.thread_width + cfg.min_width) / cfg.cell).ceil() as i32;
        let frame = Frame::around(points, margin);
        let q: Vec<(i32, i32)> = points
            .iter()
            .map(|p| (p.0 - frame.origin.0, p.1 - frame.origin.1))
            .collect();
        let strands: Vec<Strand> = q.windows(2).map(|w| Strand { a: w[0], b: w[1] }).collect();
        let n = strands.len();
        let length: Vec<f64> = strands.iter().map(Strand::length).collect();
        let angle = strands
            .iter()
            .map(|s| {
                let (dx, dy) = s.delta();
                orientation(f64::from(dx), f64::from(dy))
            })
            .collect();
        let mut back = vec![false; n];
        let mut step = vec![0.0; n];
        for i in 0..n.saturating_sub(1) {
            let (u, v) = (strands[i].delta(), strands[i + 1].delta());
            let dot = f64::from(u.0 * v.0 + u.1 * v.1);
            // Turns by more than 120°.
            back[i] = dot < -0.5 * length[i] * length[i + 1];
        }
        for i in 1..n.saturating_sub(2) {
            let u = strands[i].delta();
            let across = |a: (i32, i32), b: (i32, i32)| {
                f64::from(((b.0 - a.0) * u.1 - (b.1 - a.1) * u.0).abs()) / length[i].max(1.0)
            };
            step[i] = across(strands[i - 1].b, strands[i + 1].b)
                .min(across(strands[i].b, strands[i + 2].b));
        }
        Run {
            frame,
            strands,
            length,
            angle,
            back,
            step,
        }
    }

    fn len(&self) -> usize {
        self.strands.len()
    }

    /// Median step around stitch `i`, if most stitches there turn back.
    fn zigzag_step(&self, i: usize) -> Option<f64> {
        let w = i.saturating_sub(WINDOW)..(i + WINDOW + 1).min(self.len());
        let turning = w.clone().filter(|&k| self.back[k]).count();
        (5 * turning >= 3 * w.len()).then(|| median(&self.step[w]))
    }

    /// Orientation of the stitches in `which`, weighted with their length.
    fn mean_angle(&self, which: impl Iterator<Item = usize>) -> f64 {
        let (mut c, mut s) = (0.0, 0.0);
        for i in which {
            let a = (2.0 * self.angle[i]).to_radians();
            c += self.length[i] * libm::cos(a);
            s += self.length[i] * libm::sin(a);
        }
        (libm::atan2(s, c).to_degrees() / 2.0).rem_euclid(180.0)
    }
}

/// Orientation of a vector in degrees, 0–180, in the axes of the vector.
fn orientation(dx: f64, dy: f64) -> f64 {
    let d = libm::atan2(dy, dx).to_degrees().rem_euclid(180.0);
    if d >= 180.0 {
        0.0
    } else {
        d
    }
}

/// Angle between two orientations, 0–90.
fn between(a: f64, b: f64) -> f64 {
    let d = (a - b).abs() % 180.0;
    d.min(180.0 - d)
}

fn median(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        0.0
    } else {
        (v[(n - 1) / 2] + v[n / 2]) / 2.0
    }
}

/// Groups of stitches that grow by union; the name of a group is its first
/// stitch.
struct Groups(Vec<usize>);

impl Groups {
    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// A region before it is written.
struct Draft {
    stitches: Vec<usize>,
    /// The part of the grid the mask is on.
    window: Window,
    /// Painted cells, gaps between stitches filled.
    mask: Vec<u16>,
    cells: usize,
    /// Thinner than `coverage.minDensity`: a cover only if nothing sewn
    /// later in the run lies over it.
    sparse: bool,
    /// Told by its rows (`zigzags`): they go from edge to edge.
    rows: bool,
}

fn run_regions(st: &Stitches, raw: &RawRun, id: String, cfg: &CoverageConfig) -> RegionRun {
    let records: Vec<usize> = (raw.records.0..=raw.records.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .collect();
    let points: Vec<(i32, i32)> = records
        .iter()
        .map(|&i| {
            let r = &st.records[i];
            let cell = |v: f64| libm::round(v / cfg.cell) as i32;
            (cell(r.x), cell(r.y))
        })
        .collect();
    let run = Run::new(&points, cfg);
    let drafts = if run.len() < cfg.min_stitches as usize {
        Vec::new()
    } else {
        find(&run, cfg)
    };

    // Stitch k arrives at penetration k + 1. The first penetration of the run
    // and the stitches of length 0 go with the stitch next to them.
    let mut owner: Vec<Option<usize>> = vec![None; run.len()];
    for (k, d) in drafts.iter().enumerate() {
        d.stitches.iter().for_each(|&i| owner[i] = Some(k));
    }
    for i in 1..run.len() {
        if run.length[i] == 0.0 {
            owner[i] = owner[i - 1];
        }
    }
    let of_penetration = |p: usize| {
        if p == 0 {
            owner.first().copied().flatten()
        } else {
            owner[p - 1]
        }
    };
    let ranges = |k: Option<usize>| {
        let mut out: Vec<Range> = Vec::new();
        let mut open = false;
        for (p, &rec) in records.iter().enumerate() {
            if of_penetration(p) != k {
                open = false;
            } else if open {
                out.last_mut().expect("an open range").1 = rec;
            } else {
                out.push(Range(rec, rec));
                open = true;
            }
        }
        out
    };
    let regions = drafts
        .iter()
        .enumerate()
        .map(|(k, d)| write_region(&run, d, format!("{id}.a{}", k + 1), ranges(Some(k)), cfg))
        .collect();
    RegionRun {
        id,
        records: raw.records,
        end: raw.end,
        end_records: raw.end_records,
        regions,
        service: ranges(None),
        extra: Map::new(),
    }
}

/// The regions of a run, in the order of their first stitch.
fn find(run: &Run, cfg: &CoverageConfig) -> Vec<Draft> {
    let n = run.len();
    let cells = |mm: f64| mm / cfg.cell;
    let width = cells(cfg.thread_width);
    let half = (cells(cfg.min_width) / 2.0).floor() as i32;

    // Cover per direction.
    let step = 180.0 / PLANES as f64;
    let mut planes = vec![0u16; run.frame.cells()];
    let mut last = vec![u32::MAX; run.frame.cells()];
    for (i, s) in run.strands.iter().enumerate() {
        let bits = (0..PLANES)
            .filter(|&k| between(run.angle[i], k as f64 * step) <= cfg.direction_tolerance)
            .fold(0u16, |m, k| m | 1 << k);
        paint(&run.frame, s, width, |c| {
            planes[c] |= bits;
            last[c] = i as u32;
        });
    }
    let planes = open(&run.frame, &close(&run.frame, &planes, 1), half);
    let mut cover: Vec<bool> = (0..n)
        .map(|i| {
            let k = libm::round(run.angle[i] / step) as usize % PLANES;
            run.length[i] > 0.0
                && share(&run.frame, &run.strands[i], |c| planes[c] & (1 << k) != 0)
                    >= cfg.min_share
        })
        .collect();
    drop(planes);

    // A sparse zigzag is not a cover, even where a later cover of the same
    // direction hides it.
    let zigzag: Vec<Option<f64>> = (0..n).map(|i| run.zigzag_step(i)).collect();
    let sparse: Vec<bool> = (0..n)
        .map(|i| {
            let Some(z) = zigzag[i] else { return false };
            if z >= cells(cfg.sparse_step) {
                return true;
            }
            let s = &run.strands[i];
            let top = last[run.frame.at((s.a.0 + s.b.0) / 2, (s.a.1 + s.b.1) / 2)];
            let top = top as usize;
            top < n
                && top > i + 2 * WINDOW
                && zigzag[top].is_some_and(|t| t > 0.0 && z >= cfg.sparse_ratio * t)
        })
        .collect();
    for i in 0..n {
        cover[i] &= !sparse[i];
    }
    drop(last);

    // Short stitches at the turns of the rows follow their neighbours.
    let turn = cells(0.8);
    for i in 1..n.saturating_sub(1) {
        if !cover[i] && !sparse[i] && run.length[i] < turn {
            let before = cover[i.saturating_sub(2)..i].iter().any(|c| *c);
            let after = cover[i + 1..(i + 3).min(n)].iter().any(|c| *c);
            cover[i] = before && after;
        }
    }
    let halves = mend(run, &mut cover, &sparse, cells);
    trim(run, &mut cover);

    // Local direction of the cover.
    let direction: Vec<f64> = (0..n)
        .map(|i| {
            let w = i.saturating_sub(2)..(i + 3).min(n);
            run.mean_angle(w.filter(|&k| cover[k]))
        })
        .collect();

    // Along the sewing: consecutive stitches of like direction.
    let mut groups = Groups((0..n).collect());
    for i in 1..n {
        if cover[i - 1]
            && cover[i]
            && between(direction[i - 1], direction[i]) <= cfg.direction_break
        {
            groups.join(i - 1, i);
        }
    }
    let mut joined = Vec::new();
    for &(i, j) in &halves {
        if same_column(run, &cover, &direction, i, j, cells(0.3)) {
            groups.join(i - 2, i - 1);
            groups.join(j, j + 1);
            groups.join(i - 2, j + 1);
            joined.push((i - 2, j + 1));
        }
    }

    // Across the cloth: neighbours on the grid, the stitch on top.
    let mut top = vec![u32::MAX; run.frame.cells()];
    for i in (0..n).filter(|&i| cover[i]) {
        paint(&run.frame, &run.strands[i], width, |c| top[c] = i as u32);
    }
    // Contacts inside a group say nothing new.
    let group: Vec<usize> = (0..n).map(|i| groups.find(i)).collect();
    let contacts = contacts(&run.frame, &top, &group);
    drop(top);
    for &(a, b, count) in &contacts {
        if count >= 3 && between(direction[a], direction[b]) <= cfg.direction_break {
            groups.join(a, b);
        }
    }
    loop {
        // Total contact and contact within one pass, per pair of groups.
        let mut pairs: BTreeMap<(usize, usize), (usize, usize)> = BTreeMap::new();
        for &(a, b, count) in &contacts {
            let (x, y) = (groups.find(a), groups.find(b));
            if x != y {
                let e = pairs.entry((x.min(y), x.max(y))).or_default();
                e.0 += count;
                if b - a <= SAME_PASS {
                    e.1 += count;
                }
            }
        }
        let same: Vec<(usize, usize)> = pairs
            .iter()
            .filter(|(_, (all, pass))| *all >= 5 && 5 * pass > 4 * all)
            .map(|(k, _)| *k)
            .collect();
        if same.is_empty() {
            break;
        }
        same.iter().for_each(|&(a, b)| groups.join(a, b));
    }

    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in (0..n).filter(|&i| cover[i]) {
        members.entry(groups.find(i)).or_default().push(i);
    }
    let mut out = Vec::new();
    for group in members.into_values() {
        split(run, &group, &joined, width, half, cfg, &mut out);
    }
    columns_of_rows(run, &mut out, width, half, cfg);
    out.sort_by_key(|d| d.stitches[0]);
    let mut out = hide(out, cfg);
    follow(run, &mut out, width, half, cfg);
    small_columns(run, &mut out, width, half, cfg);
    follow(run, &mut out, width, half, cfg);
    united(run, out, width, half, cfg)
}

/// The sparse columns that the paint leaves in bits, read from the sewing
/// (018, rows 0.8 mm apart with a thread of 0.4). Each one takes its stitches
/// back from the bits, and what is left of a bit is measured again.
fn columns_of_rows(
    run: &Run,
    drafts: &mut Vec<Draft>,
    width: f64,
    half: i32,
    cfg: &CoverageConfig,
) {
    let margin = 2 * half + width.ceil() as i32;
    let draft = |stitches: Vec<usize>, sparse: bool, rows: bool| {
        let window = Window::around(run, &stitches, margin);
        let painted = window.mask(run, &stitches, width);
        let closed = if rows {
            close(&window.frame, &painted, half)
        } else {
            painted
        };
        let mask = largest(&window.frame, closed);
        let cells = mask.iter().filter(|c| **c != 0).count();
        Draft {
            stitches,
            window,
            mask,
            cells,
            sparse,
            rows,
        }
    };
    let mut columns = halves(run, zigzags(run, cfg, false), cfg);
    // A column painted whole stays in its region, unless another one leaves
    // it: then all of them do (stem and V of the third M of 018).
    let holds = |d: &Draft, c: &[usize]| {
        let shared = (d.stitches.iter())
            .filter(|i| c.binary_search(i).is_ok())
            .count();
        (shared > 0, 10 * shared >= 9 * c.len())
    };
    let mut out: Vec<bool> = (columns.iter())
        .map(|c| !drafts.iter().any(|d| holds(d, c).1))
        .collect();
    loop {
        let left = |d: &&Draft| (columns.iter().zip(&out)).any(|(c, o)| *o && holds(d, c).0);
        let broken: Vec<&Draft> = drafts.iter().filter(left).collect();
        let more: Vec<bool> = (columns.iter().zip(&out))
            .map(|(c, o)| *o || broken.iter().any(|d| holds(d, c).1))
            .collect();
        if more == out {
            break;
        }
        out = more;
    }
    let mut leaves = out.into_iter();
    columns.retain(|_| leaves.next().unwrap_or(false));
    for column in columns {
        let mut mine = vec![false; run.len()];
        column.iter().for_each(|&i| mine[i] = true);
        let shared = |d: &Draft| d.stitches.iter().filter(|&&i| mine[i]).count();
        let mut kept = Vec::new();
        for d in drafts.drain(..) {
            let n = shared(&d);
            if n == 0 {
                kept.push(d);
                continue;
            }
            let rest: Vec<usize> = d.stitches.into_iter().filter(|&i| !mine[i]).collect();
            // What is left is a cover only if it is rows too: around a column
            // the paint also gathers its ways and its underlay.
            let turns = turning(run, &rest, cfg.sparse_straight) as f64;
            let rows = turns >= cfg.sparse_zigzag * rest.len() as f64;
            if rows && rest.len() >= n.max(cfg.min_stitches as usize) {
                kept.push(draft(rest, d.sparse, d.rows));
            }
        }
        kept.push(draft(column, true, true));
        *drafts = kept;
    }
}

/// A draft told by its rows.
fn of_rows(run: &Run, stitches: Vec<usize>, width: f64, half: i32) -> Draft {
    let window = Window::around(run, &stitches, 2 * half + width.ceil() as i32);
    let painted = window.mask(run, &stitches, width);
    let mask = largest(&window.frame, close(&window.frame, &painted, half));
    let cells = mask.iter().filter(|c| **c != 0).count();
    Draft {
        stitches,
        window,
        mask,
        cells,
        sparse: true,
        rows: true,
    }
}

/// The small columns that no region has, not even in part: after the regions
/// have gone on as far as their zigzag does (`follow`), or a tip of a leaf is
/// one or the other for a tenth of a millimetre (601 as DST and as PES).
fn small_columns(run: &Run, drafts: &mut Vec<Draft>, width: f64, half: i32, cfg: &CoverageConfig) {
    let mut taken = vec![false; run.len()];
    for d in drafts.iter() {
        d.stitches.iter().for_each(|&i| taken[i] = true);
    }
    for column in zigzags(run, cfg, true) {
        // Going on as a region does it is the end of that one (601).
        let (a, z) = (column[0], column[column.len() - 1]);
        let on = |i: usize, j: usize, back: usize| {
            taken[i] && run.back[back] && between(run.angle[i], run.angle[j]) <= cfg.direction_break
        };
        let goes_on = (a > 0 && on(a - 1, a, a - 1)) || (z + 1 < run.len() && on(z + 1, z, z));
        if goes_on {
            continue;
        }
        if 10 * column.iter().filter(|&&i| taken[i]).count() <= column.len() {
            let free = column.into_iter().filter(|&i| !taken[i]).collect();
            drafts.push(of_rows(run, free, width, half));
        }
    }
}

/// A column sewn in two halves, with a branch in between (stem of the H of
/// 018), is one: a row at an end of a half next to a row at an end of the
/// other, with the same direction and the same two edges.
fn halves(run: &Run, columns: Vec<Vec<usize>>, cfg: &CoverageConfig) -> Vec<Vec<usize>> {
    /// Between the ends of the two rows, mm; between their directions, degrees.
    const NEAR: f64 = 1.5;
    const ANGLE: f64 = 15.0;
    // The longest stitches near an end give the two edges there.
    let row = |c: &[usize], last: bool| {
        let n = c.len().min(2 * WINDOW);
        let part = if last { &c[c.len() - n..] } else { &c[..n] };
        let at = if last { part[n - 1] } else { part[0] };
        let (mut a, mut b) = (at, at);
        while a > c[0] && !run.back[a - 1] {
            a -= 1;
        }
        while b < c[c.len() - 1] && !run.back[b] {
            b += 1;
        }
        (run.strands[a].a, run.strands[b].b)
    };
    let gap = |p: (i32, i32), q: (i32, i32)| {
        libm::hypot(f64::from(p.0 - q.0), f64::from(p.1 - q.1)) * cfg.cell
    };
    let angle = |r: &((i32, i32), (i32, i32))| {
        orientation(f64::from(r.1 .0 - r.0 .0), f64::from(r.1 .1 - r.0 .1))
    };
    let mut same = Groups((0..columns.len()).collect());
    for i in 0..columns.len() {
        for j in i + 1..columns.len() {
            let meet = [true, false].iter().any(|&x| {
                [true, false].iter().any(|&y| {
                    let (p, q) = (row(&columns[i], x), row(&columns[j], y));
                    let on = gap(p.0, q.0).max(gap(p.1, q.1));
                    let back = gap(p.0, q.1).max(gap(p.1, q.0));
                    on.min(back) <= NEAR && between(angle(&p), angle(&q)) <= ANGLE
                })
            });
            if meet {
                same.join(i, j);
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, c) in columns.into_iter().enumerate() {
        out.entry(same.find(i)).or_default().extend(c);
    }
    let mut out: Vec<Vec<usize>> = out.into_values().collect();
    out.iter_mut().for_each(|c| c.sort_unstable());
    out
}

/// The stitches of every sparse satin column, told by its rows alone: at
/// least `coverage.zigzagRows` one after the other, each back over the one
/// before and as long, all going on to the same side, from
/// `coverage.zigzagStep` to `coverage.zigzagMost` every two rows.
///
/// `short`: the small columns instead (the bars of an E), narrower than
/// `coverage.minWidth` and with fewer rows, but all as long and as far apart.
fn zigzags(run: &Run, cfg: &CoverageConfig, short: bool) -> Vec<Vec<usize>> {
    let (width, least, close) = if short {
        (cfg.short_width, cfg.short_rows, cfg.short_step)
    } else {
        (cfg.min_width, cfg.zigzag_rows, cfg.zigzag_step)
    };
    /// A row and the next one: how straight back (cosine), how much longer.
    const BACK: f64 = -0.94;
    /// The same where the step is as much as half the width.
    const SHORT_BACK: f64 = -0.8;
    const LIKE: f64 = 1.35;
    /// How far off the line of its row a penetration may be, cells.
    const OFF: f64 = 2.0;
    let straight = |first: usize, last: usize| {
        let (a, b) = (run.strands[first].a, run.strands[last].b);
        let (dx, dy) = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
        let l = libm::hypot(dx, dy).max(1e-9);
        (first..last).all(|i| {
            let p = run.strands[i].b;
            let (x, y) = (f64::from(p.0 - a.0), f64::from(p.1 - a.1));
            let along = (x * dx + y * dy) / l;
            (x * dy - y * dx).abs() / l <= OFF && (0.0..=l).contains(&along)
        })
    };
    // Rows: a stitch, or several in a straight line.
    let mut rows: Vec<(usize, usize)> = Vec::new();
    for i in (0..run.len()).filter(|&i| run.length[i] > 0.0) {
        match rows.last_mut() {
            // On the line of the row, not by its angle: that of a piece of
            // two or three cells says nothing.
            // A small column has one stitch a row: two are a row and the way
            // to the next bar.
            Some(r) if !short && !run.back[r.1] && straight(r.0, i) => {
                r.1 = i;
            }
            _ => rows.push((i, i)),
        }
    }
    let at = |p: (i32, i32)| (f64::from(p.0) * cfg.cell, f64::from(p.1) * cfg.cell);
    let ends = |k: usize| {
        let (a, b) = (at(run.strands[rows[k].0].a), at(run.strands[rows[k].1].b));
        (a, (b.0 - a.0, b.1 - a.1))
    };
    let long = |k: usize| {
        let (_, v) = ends(k);
        libm::hypot(v.0, v.1)
    };
    let back = if short { SHORT_BACK } else { BACK };
    let follows = |k: usize| {
        let ((_, u), (_, v)) = (ends(k - 1), ends(k));
        let (a, b) = (long(k - 1), long(k));
        a.min(b) >= width && a.max(b) < LIKE * a.min(b) && u.0 * v.0 + u.1 * v.1 < back * a * b
    };
    // From the row two before, square to the row; the sign is the side.
    let step = |k: usize| {
        let middle = |k: usize| {
            let (a, v) = ends(k);
            (a.0 + v.0 / 2.0, a.1 + v.1 / 2.0)
        };
        let ((x, y), (p, q), (_, v)) = (middle(k), middle(k - 2), ends(k));
        let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        side * ((x - p) * v.1 - (y - q) * v.0) / long(k).max(1e-9)
    };
    let mut out = Vec::new();
    let mut first = 0;
    while first < rows.len() {
        let mut end = first + 1;
        let mut steps: Vec<f64> = Vec::new();
        while end < rows.len() && follows(end) {
            if end >= first + 2 {
                let s = step(end);
                let on = steps.last().is_none_or(|l| l * s > 0.0);
                if !on || !(0.15..=2.0 * cfg.sparse_step).contains(&s.abs()) {
                    break;
                }
                steps.push(s);
            }
            end += 1;
        }
        let n = end - first;
        let far: Vec<f64> = steps.iter().map(|s| s.abs()).collect();
        let sparse = (close..cfg.zigzag_most).contains(&median(&far));
        let even = |v: &[f64]| {
            let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
            let off = v.iter().map(|x| (x - mean).abs()).sum::<f64>() / v.len().max(1) as f64;
            off <= cfg.short_uneven * mean
        };
        // Small: a drawing sewn to and fro has rows as well (008).
        let wide = (first..end).map(long).collect::<Vec<_>>();
        let same = || median(&wide) <= cfg.short_most && even(&far) && even(&wide);
        if n >= least as usize && sparse && (!short || same()) {
            let stitches: Vec<usize> = (rows[first].0..=rows[end - 1].1).collect();
            let satin = short
                || regular(run, &stitches, cfg.sparse_lattice / cfg.cell) < cfg.sparse_regular;
            if satin {
                out.push(stitches);
            }
        }
        first = if n >= 3 { end - 1 } else { first + 1 };
    }
    out
}

/// A sparse column goes on as far as its zigzag does: the slits between its
/// rows cut it nowhere. Sparse regions sewn one straight after the other, with
/// stitches of like direction that turn back, are one (the satin ring of 020,
/// from record 26539, was ten).
fn united(
    run: &Run,
    drafts: Vec<Draft>,
    width: f64,
    half: i32,
    cfg: &CoverageConfig,
) -> Vec<Draft> {
    let mut owner: Vec<Option<usize>> = vec![None; run.len()];
    for (k, d) in drafts.iter().enumerate().filter(|(_, d)| d.sparse) {
        d.stitches.iter().for_each(|&i| owner[i] = Some(k));
    }
    let mut same = Groups((0..drafts.len()).collect());
    for i in 1..run.len() {
        let on = run.back[i - 1] && between(run.angle[i - 1], run.angle[i]) <= cfg.direction_break;
        if let (true, Some(a), Some(b)) = (on, owner[i - 1], owner[i]) {
            same.join(a, b);
        }
    }
    let mut parts: BTreeMap<usize, Vec<Draft>> = BTreeMap::new();
    for (k, d) in drafts.into_iter().enumerate() {
        parts.entry(same.find(k)).or_default().push(d);
    }
    let mut out: Vec<Draft> = Vec::new();
    for mut part in parts.into_values() {
        if part.len() == 1 {
            out.append(&mut part);
            continue;
        }
        let rows = part.iter().any(|d| d.rows);
        let mut stitches: Vec<usize> = part.into_iter().flat_map(|d| d.stitches).collect();
        stitches.sort_unstable();
        let margin = 2 * half + width.ceil() as i32;
        let window = Window::around(run, &stitches, margin);
        let painted = window.mask(run, &stitches, width);
        let mask = largest(&window.frame, close(&window.frame, &painted, half));
        let cells = mask.iter().filter(|c| **c != 0).count();
        out.push(Draft {
            stitches,
            window,
            mask,
            cells,
            sparse: true,
            rows,
        });
    }
    // A piece of a zigzag that goes on at both its ends is not a satin of its
    // own: the whole is told in step 3 (004), or it is a corner of the
    // covers beside it (011).
    out.retain(|d| {
        let (first, last) = (d.stitches[0], d.stitches[d.stitches.len() - 1]);
        let goes_on = |i: usize, j: usize| {
            run.back[i.min(j)]
                && between(run.angle[i], run.angle[j]) <= cfg.direction_break
                && 2.0 * run.length[j] > run.length[i]
        };
        !(d.sparse
            && !d.rows
            && first > 0
            && goes_on(first, first - 1)
            && last + 1 < run.len()
            && goes_on(last, last + 1))
    });
    out.sort_by_key(|d| d.stitches[0]);
    out
}

/// A column goes on as far as its zigzag does: into a tip narrower than
/// `coverage.minWidth`, through a stitch longer than its neighbours, across a
/// gap of few stitches. From both ends of every piece of zigzag, the next
/// stitch is of the column if it turns back on the one before, its step is
/// that of a cover, its direction that of the column and it goes on in the same
/// sense (a tie stays in place or
/// comes back, an underlay zigzag is sparse).
fn follow(run: &Run, drafts: &mut [Draft], width: f64, half: i32, cfg: &CoverageConfig) {
    /// A stitch leans no more than this for its step, degrees.
    const LEAN: f64 = 20.0;
    let n = run.len();
    let side = 2 * WINDOW;
    let mut owner: Vec<Option<usize>> = vec![None; n];
    for (k, d) in drafts.iter().enumerate() {
        d.stitches.iter().for_each(|&i| owner[i] = Some(k));
    }
    // How far the zigzag goes on across stitch i, seen from stitch j next to
    // it; the sign tells the sense along the column.
    let advance = |j: usize, i: usize| -> f64 {
        let middle = |s: &Strand| (f64::from(s.a.0 + s.b.0), f64::from(s.a.1 + s.b.1));
        let (p, q) = (middle(&run.strands[j]), middle(&run.strands[i]));
        let (dx, dy) = run.strands[i].delta();
        let flip = if i & 1 == 0 { 0.5 } else { -0.5 };
        flip * ((q.0 - p.0) * f64::from(dy) - (q.1 - p.1) * f64::from(dx)) / run.length[i].max(1.0)
    };
    // In a narrow tip the stitches turn back less sharply than 120°.
    let turns: Vec<bool> = (0..n.saturating_sub(1))
        .map(|i| {
            let (u, v) = (run.strands[i].delta(), run.strands[i + 1].delta());
            u.0 * v.0 + u.1 * v.1 < 0
        })
        .chain([false])
        .collect();
    let mut grown = vec![false; drafts.len()];
    for (k, draft) in drafts.iter_mut().enumerate() {
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        for &i in &draft.stitches {
            match pieces.last_mut() {
                Some(p) if p.1 + 1 == i => p.1 = i,
                _ => pieces.push((i, i)),
            }
        }
        for (first, last) in pieces {
            for forward in [true, false] {
                // The stitches next to the end, most of them of the column.
                let end = if forward {
                    (last + 1).saturating_sub(side)..last + 1
                } else {
                    first..(first + side).min(n)
                };
                let own = end.clone().filter(|&i| owner[i] == Some(k)).count();
                if end.len() < side || 2 * own < side {
                    continue;
                }
                let turning = end.clone().filter(|&i| turns[i]).count();
                if 4 * turning < 3 * side {
                    continue;
                }
                let pitch = median(&run.step[end.clone()]);
                let limit = (cfg.sparse_ratio * pitch).min(cfg.sparse_step / cfg.cell);
                // Of the column alone: past the end of a short piece the
                // sewing goes elsewhere, and says nothing of its sense.
                let mine = |i: usize| owner[i] == Some(k);
                let sense: f64 = (end.clone().skip(1))
                    .filter(|&i| mine(i - 1) && mine(i))
                    .map(|i| advance(i - 1, i))
                    .sum();
                let longest = end.clone().map(|i| run.length[i]).fold(0.0, f64::max);
                let mut walk: Vec<usize> = Vec::new();
                let mut at = if forward { last } else { first };
                let mut closed = false;
                loop {
                    let next = if forward { at + 1 } else { at.wrapping_sub(1) };
                    if next >= n || owner[next].is_some() || run.length[next] == 0.0 {
                        closed = next < n && owner[next] == Some(k);
                        break;
                    }
                    let (a, b) = (at.min(next), at.max(next));
                    let beside = if forward {
                        next.saturating_sub(WINDOW)..next
                    } else {
                        next + 1..(next + 1 + WINDOW).min(n)
                    };
                    // A stitch leans to either side of its row by half a step:
                    // on a narrow column only two of them give the direction.
                    let rows = run.mean_angle(beside);
                    let aside = between(run.mean_angle(a..=b), rows);
                    // By the step of the column, no more: the way out turns off
                    // the rows too, and so does the other arm of a miter, whose
                    // first rows are as short as their step.
                    let lean = libm::atan2(pitch, run.length[next]).to_degrees();
                    let lean = lean.min(LEAN);
                    let alone = between(run.angle[next], rows) - lean;
                    if !turns[a]
                        || run.step[next] >= limit
                        || advance(a, b) * sense <= 0.0
                        || aside.max(alone) > cfg.direction_break
                    {
                        break;
                    }
                    walk.push(next);
                    at = next;
                }
                // A longer stitch is an uneven edge inside the column, the
                // way to somewhere else at its end.
                if !closed {
                    let long = |&i: &usize| run.length[i] > 1.25 * longest;
                    walk.truncate(walk.iter().position(long).unwrap_or(walk.len()));
                }
                grown[k] |= !walk.is_empty();
                walk.iter().for_each(|&i| owner[i] = Some(k));
                draft.stitches.extend(walk);
            }
        }
    }
    for (draft, _) in drafts.iter_mut().zip(grown).filter(|(_, g)| *g) {
        draft.stitches.sort_unstable();
        let margin = 2 * half + width.ceil() as i32;
        draft.window = Window::around(run, &draft.stitches, margin);
        let painted = draft.window.mask(run, &draft.stitches, width);
        draft.mask = largest(&draft.window.frame, painted);
        draft.cells = draft.mask.iter().filter(|c| **c != 0).count();
    }
    drafts.sort_by_key(|d| d.stitches[0]);
}

/// Share of a stitch on cells where `f` holds.
fn share(frame: &Frame, s: &Strand, f: impl Fn(usize) -> bool) -> f64 {
    let (dx, dy) = s.delta();
    let n = dx.abs().max(dy.abs());
    let hit = (0..=n)
        .filter(|&k| {
            let on = |a: i32, d: i32| {
                a + libm::round(f64::from(d) * f64::from(k) / f64::from(n.max(1))) as i32
            };
            f(frame.at(on(s.a.0, dx), on(s.a.1, dy)))
        })
        .count();
    hit as f64 / f64::from(n + 1)
}

/// Short stretches left out between two pieces of cover. A dense fan turns
/// too fast for the direction planes: it goes back in the cover. A straight
/// way may join the two halves of a column: returned for [`same_column`].
fn mend(
    run: &Run,
    cover: &mut [bool],
    sparse: &[bool],
    cells: impl Fn(f64) -> f64,
) -> Vec<(usize, usize)> {
    let n = run.len();
    let mut halves = Vec::new();
    let mut i = 0;
    while i < n {
        if cover[i] {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && !cover[j] {
            j += 1;
        }
        let inside = i >= WINDOW
            && j + WINDOW <= n
            && j - i <= MAX_GAP
            && cover[i - WINDOW..i].iter().all(|c| *c)
            && cover[j..j + WINDOW].iter().all(|c| *c)
            && !sparse[i..j].iter().any(|s| *s);
        if inside {
            let back = run.back[i..j].iter().filter(|b| **b).count();
            if 5 * back >= 3 * (j - i) && median(&run.step[i..j]) <= cells(0.5) {
                cover[i..j].iter_mut().for_each(|c| *c = true);
            } else if !run.back[i..j - 1].iter().any(|b| *b) {
                halves.push((i, j));
            }
        }
        i = j;
    }
    halves
}

/// The way to or from a column may go in the direction of its stitches. In a
/// zigzag every stitch turns back: those at the ends of a piece that go
/// straight on are the way, not the column.
fn trim(run: &Run, cover: &mut [bool]) {
    let n = run.len();
    let side = 2 * WINDOW;
    let mut i = 0;
    while i < n {
        if !cover[i] {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && cover[j] {
            j += 1;
        }
        if j - i > 2 * side {
            // `back[k]`: stitch k + 1 turns back on stitch k.
            let zigzag = |w: std::ops::Range<usize>| {
                let turning = w.clone().filter(|&k| run.back[k]).count();
                4 * turning >= 3 * w.len()
            };
            let straight = |k: usize| !run.back[k];
            let tail = (i + 1..j).rev().take_while(|&k| straight(k - 1)).count();
            if tail <= WINDOW && zigzag(j - 1 - tail - side..j - 1 - tail) {
                cover[j - tail..j].iter_mut().for_each(|c| *c = false);
            }
            let head = (i..j - 1).take_while(|&k| straight(k)).count();
            if head <= WINDOW && zigzag(i + head..i + head + side) {
                cover[i..i + head].iter_mut().for_each(|c| *c = false);
            }
        }
        i = j;
    }
}

/// The stitches before `i` and from `j` on are two halves of a column: same
/// direction and same two edges.
fn same_column(
    run: &Run,
    cover: &[bool],
    direction: &[f64],
    i: usize,
    j: usize,
    tolerance: f64,
) -> bool {
    if i < 2 * WINDOW || j + 2 * WINDOW > run.len() {
        return false;
    }
    let (a, b) = (i - 2 * WINDOW..i - 1, j + 1..j + 2 * WINDOW);
    if !a.clone().chain(b.clone()).all(|k| cover[k]) {
        return false;
    }
    let (da, db) = (median(&direction[a.clone()]), median(&direction[b.clone()]));
    if between(da, db) > 15.0 {
        return false;
    }
    // Edges across the way between the halves, which runs along the column.
    let (from, to) = (run.strands[i].a, run.strands[j - 1].b);
    let (dx, dy) = (f64::from(to.0 - from.0), f64::from(to.1 - from.1));
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return false;
    }
    let (c, s) = (-dy / len, dx / len);
    let edges = |w: std::ops::Range<usize>| {
        w.map(|k| f64::from(run.strands[k].b.0) * c + f64::from(run.strands[k].b.1) * s)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |e, v| {
                (e.0.min(v), e.1.max(v))
            })
    };
    let (ea, eb) = (edges(a), edges(b));
    (ea.0 - eb.0).abs() <= tolerance && (ea.1 - eb.1).abs() <= tolerance
}

/// Pairs of stitches `(a, b)`, a < b, of different groups on top of
/// neighbouring cells, with how many times they meet.
fn contacts(frame: &Frame, top: &[u32], group: &[usize]) -> Vec<(usize, usize, usize)> {
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let mut meet = |a: u32, b: u32| {
        let cover = a != b && a != u32::MAX && b != u32::MAX;
        if cover && group[a as usize] != group[b as usize] {
            pairs.push((a.min(b), a.max(b)));
        }
    };
    for y in 0..frame.h {
        for x in 0..frame.w {
            let i = y * frame.w + x;
            if x + 1 < frame.w {
                meet(top[i], top[i + 1]);
            }
            if y + 1 < frame.h {
                meet(top[i], top[i + frame.w]);
            }
        }
    }
    pairs.sort_unstable();
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (a, b) in pairs {
        match out.last_mut() {
            Some(l) if (l.0, l.1) == (a as usize, b as usize) => l.2 += 1,
            _ => out.push((a as usize, b as usize, 1)),
        }
    }
    out
}

/// A part of the grid of a run around some stitches.
#[derive(Debug, Clone, Copy)]
struct Window {
    frame: Frame,
    /// Cell of the run's grid where the window starts.
    at: (i32, i32),
}

impl Window {
    fn around(run: &Run, stitches: &[usize], margin: i32) -> Window {
        let ends: Vec<(i32, i32)> = stitches
            .iter()
            .flat_map(|&i| [run.strands[i].a, run.strands[i].b])
            .collect();
        let f = Frame::around(&ends, margin);
        Window {
            at: f.origin,
            frame: Frame {
                origin: (
                    f.origin.0 + run.frame.origin.0,
                    f.origin.1 + run.frame.origin.1,
                ),
                ..f
            },
        }
    }

    /// Stitch `i` of the run in the cells of the window.
    fn strand(&self, run: &Run, i: usize) -> Strand {
        let s = &run.strands[i];
        Strand {
            a: (s.a.0 - self.at.0, s.a.1 - self.at.1),
            b: (s.b.0 - self.at.0, s.b.1 - self.at.1),
        }
    }

    /// The painted cells of some stitches, gaps of the thread filled.
    fn mask(&self, run: &Run, stitches: &[usize], width: f64) -> Vec<u16> {
        let mut m = vec![0u16; self.frame.cells()];
        for &i in stitches {
            paint(&self.frame, &self.strand(run, i), width, |c| m[c] = 1);
        }
        close(&self.frame, &m, 2)
    }
}

/// Cells two masks have in common.
fn common(a: &Draft, b: &Draft) -> usize {
    let (fa, fb) = (&a.window, &b.window);
    let (dx, dy) = (fa.at.0 - fb.at.0, fa.at.1 - fb.at.1);
    let x0 = 0.max(-dx);
    let x1 = (fa.frame.w as i32).min(fb.frame.w as i32 - dx);
    if x0 >= x1 {
        return 0;
    }
    (0.max(-dy)..(fa.frame.h as i32).min(fb.frame.h as i32 - dy))
        .map(|y| {
            let i = fa.frame.at(x0, y);
            let j = fb.frame.at(x0 + dx, y + dy);
            let n = (x1 - x0) as usize;
            let both = a.mask[i..i + n].iter().zip(&b.mask[j..j + n]);
            both.filter(|(p, q)| **p & **q != 0).count()
        })
        .sum()
}

/// Cuts a group where it is only as wide as a line (a way from one column to
/// the next sewn in the direction of the cover), keeps the parts that are
/// covers.
fn split(
    run: &Run,
    group: &[usize],
    joined: &[(usize, usize)],
    width: f64,
    half: i32,
    cfg: &CoverageConfig,
    out: &mut Vec<Draft>,
) {
    if group.len() < cfg.min_stitches as usize {
        return;
    }
    let margin = 2 * half + width.ceil() as i32;
    let window = Window::around(run, group, margin);
    let whole = window.mask(run, group, width);
    let core = open(&window.frame, &whole, half - 1);
    let (label, n) = components(&window.frame, &core);
    let mut part_of: BTreeMap<usize, usize> = BTreeMap::new();
    for &i in group {
        let s = window.strand(run, i);
        let l = label[window.frame.at((s.a.0 + s.b.0) / 2, (s.a.1 + s.b.1) / 2)];
        if l > 0 && share(&window.frame, &s, |c| label[c] == l) >= 0.8 {
            part_of.insert(i, l as usize);
        }
    }
    // In a sparse column a pass split in a straight line goes whole: its piece
    // at the edge has its middle outside the core (018).
    let thread: f64 = group.iter().map(|&i| run.length[i]).sum::<f64>() * cfg.cell;
    let painted = whole.iter().filter(|c| **c != 0).count() as f64 * cfg.cell * cfg.cell;
    let zigzag =
        turning(run, group, cfg.sparse_straight) as f64 >= cfg.sparse_zigzag * group.len() as f64;
    let sparse = thread < cfg.min_density * painted && zigzag;
    if sparse {
        let n = run.strands.len();
        let on = |i: usize| {
            !run.back[i] && between(run.angle[i], run.angle[i + 1]) < cfg.sparse_straight
        };
        // Along the sewing one way and the other.
        for i in 1..n {
            if let Some(&l) = part_of.get(&(i - 1)).filter(|_| on(i - 1)) {
                part_of.entry(i).or_insert(l);
            }
        }
        for i in (1..n).rev() {
            if let Some(&l) = part_of.get(&i).filter(|_| on(i - 1)) {
                part_of.entry(i - 1).or_insert(l);
            }
        }
    }
    // The two halves of a column may leave a slit between them.
    let mut same = Groups((0..=n as usize).collect());
    for (a, b) in joined {
        if let (Some(&a), Some(&b)) = (part_of.get(a), part_of.get(b)) {
            same.join(a, b);
        }
    }
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, l) in part_of {
        parts.entry(same.find(l)).or_default().push(i);
    }
    let cell2 = cfg.cell * cfg.cell;
    for stitches in parts.into_values() {
        if stitches.len() < cfg.min_stitches as usize {
            continue;
        }
        let (window, painted) = if stitches.len() == group.len() {
            (window, whole.clone())
        } else {
            let window = Window::around(run, &stitches, margin);
            let painted = window.mask(run, &stitches, width);
            (window, painted)
        };
        let mask = largest(&window.frame, painted);
        let cells = mask.iter().filter(|c| **c != 0).count();
        let thread: f64 = stitches.iter().map(|&i| run.length[i]).sum::<f64>() * cfg.cell;
        let area = cells as f64 * cell2;
        let density = thread / area;
        // Thinner than a cover, it is one only as the zigzag of a satin with
        // no underlay (018); a sparse spiral or contour fill is not yet (M4).
        let zigzag = turning(run, &stitches, cfg.sparse_straight) as f64
            >= cfg.sparse_zigzag * stitches.len() as f64;
        let thick = density >= cfg.min_density && !sparse;
        // Rows of a sparse fill have their penetrations in a pattern; a
        // sparse fill is not yet a cover (M4, step 5).
        let satin = || {
            regular(run, &stitches, cfg.sparse_lattice / cfg.cell) < cfg.sparse_regular
                && uneven(run, &stitches) < cfg.sparse_uneven
        };
        let thin = || area >= cfg.sparse_area && density >= cfg.sparse_density && zigzag && satin();
        if area >= cfg.min_area && (thick || thin()) {
            out.push(Draft {
                stitches,
                window,
                mask,
                cells,
                sparse: !thick,
                rows: false,
            });
        }
    }
}

/// How much a pass differs in length from the next, as a share of a pass:
/// the passes of a satin are even, those of a hand-drawn tuft are not (010).
fn uneven(run: &Run, stitches: &[usize]) -> f64 {
    let mut rows: Vec<f64> = Vec::new();
    for (k, &i) in stitches.iter().enumerate() {
        match rows.last_mut() {
            Some(r) if k > 0 && stitches[k - 1] + 1 == i && !run.back[i - 1] => *r += run.length[i],
            _ => rows.push(run.length[i]),
        }
    }
    let steps: Vec<f64> = rows.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    median(&steps) / median(&rows).max(1.0)
}

/// Stitches of passes that turn back at their end. A pass is one stitch or
/// several in a straight line (a long stitch split by the program that made
/// the file, 018).
fn turning(run: &Run, stitches: &[usize], straight: f64) -> usize {
    let n = run.strands.len();
    let along = |i: usize| {
        let d = (run.angle[i] - run.angle[i + 1]).abs();
        i + 1 < n && d.min(180.0 - d) < straight && !run.back[i]
    };
    let end = |mut i: usize| {
        while i + 1 < n && along(i) {
            i += 1;
        }
        i
    };
    stitches.iter().filter(|&&i| run.back[end(i)]).count()
}

/// A row: its direction and the penetrations inside it.
type Row = ((f64, f64), Vec<(f64, f64)>);

/// The best share, over a repeat of 1 to 6 rows, of the penetrations inside
/// a row in line with one of the row that many rows later (within `near`
/// cells along the row). 1 when no row has penetrations inside.
fn regular(run: &Run, stitches: &[usize], near: f64) -> f64 {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for (k, &i) in stitches.iter().enumerate() {
        let joined = k > 0 && stitches[k - 1] + 1 == i && !run.back[i - 1];
        match rows.last_mut() {
            Some(r) if joined => r.push(i),
            _ => rows.push(vec![i]),
        }
    }
    let rows: Vec<Row> = rows
        .iter()
        .filter(|r| r.len() > 1)
        .map(|r| {
            let (a, b) = (run.strands[r[0]].a, run.strands[r[r.len() - 1]].b);
            let (dx, dy) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
            let len = libm::hypot(dx, dy).max(1.0);
            let inside = r[..r.len() - 1].iter().map(|&i| {
                let p = run.strands[i].b;
                (p.0 as f64, p.1 as f64)
            });
            ((dx / len, dy / len), inside.collect())
        })
        .collect();
    let mut best: f64 = 0.0;
    let mut counted = false;
    for k in 1..=6 {
        let (mut all, mut lined) = (0usize, 0usize);
        for j in k..rows.len() {
            let ((u, a), (_, b)) = (&rows[j - k], &rows[j]);
            for p in a {
                let dist = |q: &(f64, f64)| libm::hypot(q.0 - p.0, q.1 - p.1);
                let Some(q) = b.iter().min_by(|x, y| dist(x).total_cmp(&dist(y))) else {
                    continue;
                };
                all += 1;
                if ((q.0 - p.0) * u.0 + (q.1 - p.1) * u.1).abs() < near {
                    lined += 1;
                }
            }
        }
        if all >= 20 {
            counted = true;
            best = best.max(lined as f64 / all as f64);
        }
    }
    if counted {
        best
    } else {
        0.0
    }
}

/// The largest connected part of `m`, the first in reading order at par.
fn largest(frame: &Frame, m: Vec<u16>) -> Vec<u16> {
    let (label, n) = components(frame, &m);
    if n <= 1 {
        return m;
    }
    let mut count = vec![0usize; n as usize + 1];
    label.iter().for_each(|&l| count[l as usize] += 1);
    let best = (1..=n as usize)
        .rev()
        .max_by_key(|&l| count[l])
        .unwrap_or(1) as u32;
    label.iter().map(|&l| u16::from(l == best)).collect()
}

/// Regions that lie under a later one of the run are its underlay: service.
fn hide(drafts: Vec<Draft>, cfg: &CoverageConfig) -> Vec<Draft> {
    let middle = |d: &Draft| d.stitches[d.stitches.len() / 2];
    let hidden: Vec<bool> = drafts
        .iter()
        .map(|a| {
            drafts.iter().any(|b| {
                let after = middle(b) > middle(a);
                let under = common(a, b) as f64;
                // A sparse satin without underlay is on top; a sparse
                // underlay has its cover over it (018).
                (a.sparse && after && under >= cfg.sparse_under * a.cells as f64)
                    || (after && b.cells > a.cells && under >= cfg.hidden_share * a.cells as f64)
            })
        })
        .collect();
    drafts
        .into_iter()
        .zip(hidden)
        .filter_map(|(d, h)| (!h).then_some(d))
        .collect()
}

fn write_region(
    run: &Run,
    d: &Draft,
    id: String,
    records: Vec<Range>,
    cfg: &CoverageConfig,
) -> Region {
    let cell2 = cfg.cell * cfg.cell;
    // Holes smaller than a thread is wide are gaps between stitches.
    let gap = cfg.thread_width * cfg.thread_width * 2.0;
    let mut outline = Vec::new();
    let mut holes: Vec<Vec<Point>> = Vec::new();
    let mut cells = 0i64;
    for (ring, a) in rings(&d.window.frame, &d.mask) {
        let points = || {
            ring.iter()
                .map(|&(x, y)| d.window.frame.corner(x, y, cfg.cell))
                .collect()
        };
        if a > 0 {
            outline = points();
            cells += a;
        } else if -a as f64 * cell2 >= gap {
            holes.push(points());
            cells += a;
        }
    }
    let area = cells as f64 * cell2;
    let thread: f64 = d.stitches.iter().map(|&i| run.length[i]).sum::<f64>() * cfg.cell;
    Region {
        id,
        records,
        outline,
        holes,
        area,
        sparse: d.sparse,
        rows: d.rows,
        density: thread / area,
        field: field(run, d, cfg),
        extra: Map::new(),
    }
}

/// The direction of the region's own stitches, sampled on a square lattice
/// fixed to the start point of the design.
fn field(run: &Run, d: &Draft, cfg: &CoverageConfig) -> Vec<[f64; 3]> {
    let frame = &d.window.frame;
    let step = (libm::round(cfg.field_step / cfg.cell) as i32).max(1);
    let (tx, ty) = (
        frame.origin.0.div_euclid(step),
        frame.origin.1.div_euclid(step),
    );
    let tile =
        |v: usize, origin: i32, first: i32| ((v as i32 + origin).div_euclid(step) - first) as usize;
    let nx = tile(frame.w, frame.origin.0, tx) + 1;
    let ny = tile(frame.h, frame.origin.1, ty) + 1;
    let column: Vec<usize> = (0..frame.w).map(|x| tile(x, frame.origin.0, tx)).collect();
    let row: Vec<usize> = (0..frame.h)
        .map(|y| tile(y, frame.origin.1, ty) * nx)
        .collect();
    let mut sum = vec![(0.0f64, 0.0f64); nx * ny];
    for &i in &d.stitches {
        let a = (2.0 * run.angle[i]).to_radians();
        let (c, s) = (libm::cos(a), libm::sin(a));
        let width = cfg.thread_width / cfg.cell;
        paint(frame, &d.window.strand(run, i), width, |k| {
            let e = &mut sum[row[k / frame.w] + column[k % frame.w]];
            e.0 += c;
            e.1 += s;
        });
    }
    let mut out = Vec::new();
    for (k, (c, s)) in sum.into_iter().enumerate() {
        // Middle of the tile, in cells of the design.
        let x = (tx + (k % nx) as i32) * step + step / 2;
        let y = (ty + (k / nx) as i32) * step + step / 2;
        let (wx, wy) = (x - frame.origin.0, y - frame.origin.1);
        let inside = wx >= 0 && wy >= 0 && wx < frame.w as i32 && wy < frame.h as i32;
        if !inside || d.mask[frame.at(wx, wy)] == 0 || (c == 0.0 && s == 0.0) {
            continue;
        }
        // y down in the grid, counter-clockwise on screen in the file.
        let up = (-libm::atan2(s, c).to_degrees() / 2.0).rem_euclid(180.0);
        let up = libm::round(up * 10.0) / 10.0;
        out.push([
            f64::from(x) * cfg.cell,
            f64::from(y) * cfg.cell,
            if up >= 180.0 { 0.0 } else { up },
        ]);
    }
    out
}
