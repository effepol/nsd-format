//! Columns of a satin cover (CONTRATTO.md §2.4, M3B): the sewing says where
//! one ends. A column ends where the stitches jump to another direction,
//! where the sewing turns back over itself (the legs of an A) and where a way
//! interrupts it; two pieces that go on into each other are one again (a
//! column sewn in two halves, the bowl of a B).
//!
//! Set on the boards of 15/12. Lengths in mm, angles in degrees.

use std::collections::BTreeSet;

use nsd_rec_model::{ColumnsConfig, Point, Range, Stitches};

use crate::geom::{dist, median, point_segment};

/// Pieces sewn within this many records of each other are one.
const SAME_PIECE: usize = 4;
/// Fewer passes are no column.
const LEAST: usize = 3;
/// Passes on each side that take part in a local measure.
const WINDOW: usize = 5;
/// Rows of a column long enough to say where its edges go.
const ROWS: usize = 8;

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
    /// Under a later column too, but only a handful of long stitches: ways,
    /// no underlay of a kind.
    pub ways: bool,
}

impl Column {
    fn new(passes: Vec<Pass>) -> Column {
        let records = Range(passes[0].records.0, passes[passes.len() - 1].records.1);
        Column {
            passes,
            pieces: vec![records],
            underlay: false,
            ways: false,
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
pub fn columns(
    st: &Stitches,
    records: &[Range],
    direction_break: f64,
    cfg: &ColumnsConfig,
) -> Vec<Column> {
    let mut ranges: Vec<Range> = Vec::new();
    for r in records {
        match ranges.last_mut() {
            Some(l) if r.0 - l.1 <= SAME_PIECE => l.1 = r.1,
            _ => ranges.push(*r),
        }
    }
    let mut out: Vec<Column> = Vec::new();
    let mut sewn: Vec<Vec<Pass>> = Vec::new();
    for r in ranges {
        let all = entered(st, r, passes(st, r));
        sewn.push(all.clone());
        for passes in without_ways(all) {
            let cuts = cuts(&passes, direction_break);
            let mut pieces: Vec<(usize, usize)> = Vec::new();
            for w in cuts.windows(2) {
                let last = w[1] == passes.len();
                let piece = trimmed(&passes[w[0]..w[1]], last);
                if piece.len() >= LEAST {
                    let first = passes.partition_point(|p| p.records.0 < piece[0].records.0);
                    pieces.push((first, first + piece.len()));
                }
            }
            // What was trimmed from a piece may be the beginning of the next:
            // the bar of the Z of 612 goes back from its very end.
            for k in 0..pieces.len() {
                let free = if k > 0 { pieces[k - 1].1 } else { 0 };
                let first = &mut pieces[k].0;
                while *first > free && goes_on(&passes[*first - 1], &passes[*first..]) {
                    *first -= 1;
                }
            }
            for (a, b) in pieces {
                out.push(Column::new(passes[a..b].to_vec()));
            }
        }
    }
    underlay(&mut out, cfg);
    let mut out = join(out, direction_break, cfg);
    absorb(&mut out, direction_break);
    for c in &mut out {
        without_sidesteps(&mut c.passes, direction_break);
        from_the_edge(&mut c.passes);
        without_exit(&mut c.passes, cfg);
        without_entry(&mut c.passes);
        c.passes.reverse();
        from_the_edge(&mut c.passes);
        without_exit(&mut c.passes, cfg);
        without_entry(&mut c.passes);
        c.passes.reverse();
    }
    to_the_last_row(&mut out, &sewn, cfg);
    out
}

/// A column goes on to the first and the last row of its piece. The steps
/// above take the rows at the ends for a way when they get short, but a way
/// does not go back and forth: a stitch that turns back over the one before,
/// one row further on, as wide as the taper of the column says, is a row (tufts
/// of 012, fan of 019). A shorter or a longer one is the way out, and stays out
/// (leg of the A of 614). Only where no other column takes over: the rows
/// between two columns are the corner of a letter.
fn to_the_last_row(columns: &mut [Column], sewn: &[Vec<Pass>], cfg: &ColumnsConfig) {
    let mut held: BTreeSet<usize> = (columns.iter())
        .flat_map(|c| &c.passes)
        .map(|p| p.records.1)
        .collect();
    // A scrap of a few passes is no column to leave a tip to.
    let real = columns.iter().filter(|c| c.passes.len() >= ROWS);
    let mut taken: BTreeSet<usize> = (real.flat_map(|c| &c.passes))
        .map(|p| p.records.1)
        .collect();
    for c in columns.iter_mut().filter(|c| !c.underlay) {
        for _ in 0..2 {
            c.passes.reverse();
            let n = c.passes.len();
            if n < ROWS {
                continue;
            }
            let at = |p: &Pass| {
                (sewn.iter().enumerate())
                    .find_map(|(i, s)| Some((i, s.iter().position(|q| q.records == p.records)?)))
            };
            let (Some((i, k)), Some((j, before))) = (at(&c.passes[n - 1]), at(&c.passes[n - 2]))
            else {
                continue;
            };
            if i != j || k.abs_diff(before) != 1 {
                continue;
            }
            // Out of the column, in the order of sewing or against it.
            let rest: Vec<Pass> = if k > before {
                sewn[i][k + 1..].to_vec()
            } else {
                sewn[i][..k].iter().rev().copied().collect()
            };
            let mut more = 0;
            while more < rest.len()
                && (next_row(&c.passes, &rest[more], cfg) || fans_out(&c.passes, &rest[more], cfg))
            {
                c.passes.push(rest[more]);
                more += 1;
            }
            // Of this column itself, sewn in two halves, is not another one.
            let mine: BTreeSet<usize> = c.passes.iter().map(|p| p.records.1).collect();
            let free = |p: &Pass| !held.contains(&p.records.1) || mine.contains(&p.records.1);
            let alone = rest.iter().all(free);
            let near = rest.iter().skip(more).take(MOST_ROWS).all(free);
            let back =
                near && more + 2 <= MOST_ROWS && there_and_back(&c.passes, &rest[more..], cfg);
            if back {
                c.passes.extend_from_slice(&rest[more..more + 2]);
                more += 2;
            }
            let tip = if more <= MOST_ROWS {
                to_the_tip(&c.passes, &rest[more..])
            } else {
                0
            };
            // Beside another column of the piece only whole rows: the short
            // ones there are its corner.
            let whole = |w: &[Pass]| w[1].width() >= 0.9 * w[0].width();
            let own = (rest[..more].iter()).all(|p| !held.contains(&p.records.1))
                && (alone || back || c.passes[n - 1..].windows(2).all(whole));
            if !own || more > MOST_ROWS {
                c.passes.truncate(n);
            } else {
                let tip = rest[more..more + tip].iter();
                let free = tip.take_while(|p| !taken.contains(&p.records.1));
                c.passes.extend(free.copied());
            }
            held.extend(c.passes[n..].iter().map(|p| p.records.1));
            taken.extend(c.passes[n..].iter().map(|p| p.records.1));
        }
    }
}

/// How many of the passes after the last of `p` are the tip of an arm cut
/// aslant: its rows got shorter by the same length, and these go on so to a
/// point, too short to have a direction of their own.
fn to_the_tip(p: &[Pass], rest: &[Pass]) -> usize {
    const N: usize = 6;
    const OFF: f64 = 0.35;
    let Some(w) = p.len().checked_sub(N).map(|k| &p[k..]) else {
        return 0;
    };
    let middle = (N as f64 - 1.0) / 2.0;
    let mean = w.iter().map(Pass::width).sum::<f64>() / N as f64;
    let (mut up, mut down) = (0.0, 0.0);
    for (j, w) in w.iter().enumerate() {
        up += (j as f64 - middle) * (w.width() - mean);
        down += (j as f64 - middle).powi(2);
    }
    let step = up / down;
    let at = |j: usize| mean + step * (j as f64 - middle);
    let straight = (0..N).all(|j| (w[j].width() - at(j)).abs() <= OFF);
    let tip = rest.iter().enumerate();
    let short = tip.take_while(|(j, q)| (q.width() - at(N + j).max(0.0)).abs() <= OFF);
    let n = short.count();
    if step < 0.0 && straight && n + 2 >= rest.len() && at(N + n) <= OFF {
        n
    } else {
        0
    }
}

/// The most rows put back at an end.
const MOST_ROWS: usize = 4;

/// How far `q` goes from the row `a`, square to it, at the end they do not
/// share; the sign is the side.
fn advance(a: &Pass, q: &Pass) -> f64 {
    let (v, l) = (a.vector(), a.width().max(1e-9));
    let off = |x: Point| ((x[0] - a.from[0]) * v[1] - (x[1] - a.from[1]) * v[0]) / l;
    let (x, y) = (off(q.from), off(q.to));
    if x.abs() > y.abs() {
        x
    } else {
        y
    }
}

/// The median step of the last rows, mm.
fn last_step(p: &[Pass]) -> f64 {
    let steps: Vec<f64> = (p[p.len() - WINDOW..].windows(2))
        .map(|w| advance(&w[0], &w[1]).abs())
        .collect();
    median(&steps).unwrap_or(0.0).max(0.4)
}

/// From one row to another, degrees with sign.
fn turned(x: &Pass, y: &Pass) -> f64 {
    (orientation(&[*y]) - orientation(&[*x]) + 90.0).rem_euclid(180.0) - 90.0
}

/// The last two rows of a point that ends blunt (leaves of 601, 019): much
/// shorter, but one goes and the other comes back, one step further each. A
/// way out does not come back. Only where the rows were getting shorter: a
/// column as wide as before that closes with half a row keeps its square end
/// (bar of the H of 018).
fn there_and_back(p: &[Pass], rest: &[Pass], cfg: &ColumnsConfig) -> bool {
    let l = p[p.len() - 1].width();
    let step = last_step(p);
    let row = |b: &Pass, a: &Pass, q: &Pass, far: f64| {
        advance(a, q) * advance(a, b) < 0.0
            && advance(a, q).abs() <= far * step
            && turned(a, q).abs() <= cfg.row_turn
            && (cfg.row_back * l..=1.35 * l).contains(&q.width())
    };
    let [x, y, ..] = rest else { return false };
    let (b, a) = (&p[p.len() - 2], &p[p.len() - 1]);
    let widths: Vec<f64> = p[p.len() - ROWS..].iter().map(Pass::width).collect();
    let narrows = l < 0.9 * median(&widths).unwrap_or(0.0);
    let far = cfg.row_step;
    // The very last one turns into the point.
    narrows
        && row(b, a, x, far)
        && row(a, x, y, far.max(2.0))
        && !rest.get(2).is_some_and(|z| row(x, y, z, far))
}

/// `q` goes on with a fan: against the row two before it, sewn the same way,
/// it turns to the side to which the ones before turned (arms of 007).
fn fans_out(p: &[Pass], q: &Pass, cfg: &ColumnsConfig) -> bool {
    /// The least turn of a fan in two rows, and its widest step, mm.
    const TURN: f64 = 5.0;
    const STEP: f64 = 1.0;
    let n = p.len();
    let (a, b) = (&p[n - 1], &p[n - 2]);
    let (now, before) = (turned(b, q), turned(&p[n - 3], a));
    now.abs() >= TURN
        && now * before > 0.0
        && turned(a, q).abs() <= cfg.row_turn
        && advance(a, q).abs() <= STEP
        && q.width() >= cfg.row_share * a.width().min(b.width())
        && q.width() <= 1.5 * a.width().max(b.width())
}

/// `q` is the row after the last of `p`.
fn next_row(p: &[Pass], q: &Pass, cfg: &ColumnsConfig) -> bool {
    let n = p.len();
    let (a, b) = (p[n - 1], p[n - 2]);
    let l = a.width().max(1e-9);
    let step = last_step(p);
    let expected = (2.0 * l - b.width()).clamp(0.5 * l, l);
    // The rows of a star cross: they go on turning the same way.
    let turns = [turned(&p[n - 3], &b), turned(&b, &a), turned(&a, q)];
    let star = turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0);
    (star || advance(&a, q) * advance(&a, &b) < 0.0)
        && advance(&a, q).abs() <= cfg.row_step * step
        && between(orientation(&[a]), orientation(&[*q])) <= cfg.row_turn
        && q.width() >= cfg.row_share * expected
        // Wide and narrow in turn (002).
        && q.width() <= 1.35 * l.max(b.width())
}

/// The first stitch of a piece begins where the needle already is, at the end
/// of the underlay, and the last one may go on into the next underlay: they are
/// passes of the column when they go across like the ones next to them (K, P,
/// Y of 612, where they lie along the serif).
fn entered(st: &Stitches, r: Range, mut p: Vec<Pass>) -> Vec<Pass> {
    let at = |i: usize| [st.records[i].x, st.records[i].y];
    let stitch = |i: usize| {
        let sewn = |i: usize| (st.records.get(i)).is_some_and(|r| r.command.is_penetration());
        (i > 0 && sewn(i - 1) && sewn(i)).then(|| Pass {
            from: at(i - 1),
            to: at(i),
            records: Range(i, i),
        })
    };
    if p.len() < 2 * LEAST {
        return p;
    }
    // The rows of a zigzag lean in turn: like the next one or the one after it
    // (003, where a tie is sewn on the first row).
    let across = |q: &Pass, next: &Pass, second: &Pass, near: &[Pass]| {
        let (u, v) = (q.vector(), next.vector());
        let widths: Vec<f64> = near.iter().map(Pass::width).collect();
        q.width() >= 0.7 * median(&widths).unwrap_or(0.0)
            && u[0] * v[0] + u[1] * v[1] < 0.0
            && [next, second]
                .iter()
                .any(|r| between(orientation(&[*q]), orientation(&[**r])) <= 8.0)
            && dist(q.middle(), next.middle()) <= 0.8
    };
    if let Some(q) = stitch(r.0).filter(|q| across(q, &p[0], &p[1], &p[..WINDOW])) {
        p.insert(0, q);
    }
    let n = p.len();
    if let Some(q) = stitch(r.1 + 1).filter(|q| across(q, &p[n - 1], &p[n - 2], &p[n - WINDOW..])) {
        p.push(q);
    }
    p
}

/// A pass like the ones after it, one step before them.
fn goes_on(p: &Pass, next: &[Pass]) -> bool {
    let near = &next[..WINDOW.min(next.len())];
    let widths: Vec<f64> = near.iter().map(Pass::width).collect();
    p.width() >= 0.7 * median(&widths).unwrap_or(0.0)
        && between(orientation(&[*p]), orientation(&near[..1])) <= 15.0
        && dist(p.middle(), near[0].middle()) <= 0.8
}

/// A column that begins a row or two inside, goes out to its edge and comes
/// back (stem of the B of 612) begins at the edge.
fn from_the_edge(p: &mut Vec<Pass>) {
    if p.len() < 3 * WINDOW {
        return;
    }
    let (a, b) = (p[WINDOW].middle(), p[2 * WINDOW].middle());
    // Square to the stitches, away from the column.
    let t = orientation(&p[..2 * WINDOW]).to_radians();
    let out = [-libm::sin(t), libm::cos(t)];
    let side = (a[0] - b[0]) * out[0] + (a[1] - b[1]) * out[1];
    let out = [out[0] * side.signum(), out[1] * side.signum()];
    // The end of a pass that is less far out: a pass along the edge has both.
    let far = |q: &Pass| {
        let d = |x: Point| (x[0] - a[0]) * out[0] + (x[1] - a[1]) * out[1];
        d(q.from).min(d(q.to))
    };
    let edge = (0..WINDOW).fold(0, |k, i| if far(&p[i]) > far(&p[k]) { i } else { k });
    if far(&p[edge]) > far(&p[0]) + 0.15 {
        p.drain(..edge);
    }
}

/// The thread enters by a part of a row and goes back over it before the first
/// whole one (the end of the C of 612): that part is no row.
fn without_entry(p: &mut Vec<Pass>) {
    /// On the line of the whole row, mm.
    const ON: f64 = 0.15;
    while p.len() >= ROWS {
        let (a, b) = (p[0], p[2]);
        let v = b.vector();
        let l = libm::hypot(v[0], v[1]).max(1e-9);
        let off = |q: Point| ((q[0] - b.from[0]) * v[1] - (q[1] - b.from[1]) * v[0]).abs() / l;
        let part = [p[0], p[1]].iter().all(|q| 1.25 * q.width() < b.width());
        if !(part && off(a.from) <= ON && off(a.to) <= ON) {
            return;
        }
        p.remove(0);
    }
}

/// The last stitch of a column may go straight on to where the next one
/// begins: one end in line with the column, the other far from its edge
/// (first leg of the small A of 605). It is a way, not a pass.
fn without_exit(p: &mut Vec<Pass>, cfg: &ColumnsConfig) {
    if p.len() < ROWS {
        return;
    }
    // Of three rows: how far the first one is from where the two after it
    // say, at each end.
    let side = |q: &Pass, r: &Pass| {
        if dist(q.from, r.from) + dist(q.to, r.to) <= dist(q.from, r.to) + dist(q.to, r.from) {
            (q.from, q.to)
        } else {
            (q.to, q.from)
        }
    };
    let (a, b) = (side(&p[0], &p[1]), (p[1].from, p[1].to));
    let c = side(&p[2], &p[1]);
    // At one end the rows of a zigzag share their hole.
    let off = |a: Point, b: Point, c: Point| {
        dist(a, b).min(dist(a, [2.0 * b[0] - c[0], 2.0 * b[1] - c[1]]))
    };
    let (x, y) = (off(a.0, b.0, c.0), off(a.1, b.1, c.1));
    let width = p[1].width();
    if x.max(y) >= cfg.exit.max(0.45 * width)
        && x.min(y) <= 0.5 * cfg.exit
        && p[0].width() > 1.25 * width
        && between(orientation(&p[..1]), orientation(&p[1..2])) > 15.0
    {
        p.remove(0);
    }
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

/// How far the middle of every pass is from the one before.
fn steps(p: &[Pass]) -> Vec<f64> {
    (p.windows(2))
        .map(|w| dist(w[0].middle(), w[1].middle()))
        .collect()
}

/// A pass that goes far from the one before and leads to another far one is
/// the way to the other end of a column sewn in two halves.
fn without_ways(p: Vec<Pass>) -> Vec<Vec<Pass>> {
    let steps = steps(&p);
    let widths: Vec<f64> = p.iter().map(Pass::width).collect();
    // The middles of split passes wave with the width of the column.
    let least = 1.0_f64.max(0.5 * median(&widths).unwrap_or(0.0));
    let far = |i: usize| {
        let near = &steps[i.saturating_sub(WINDOW)..(i + WINDOW + 1).min(steps.len())];
        steps[i] > least.max(5.0 * median(near).unwrap_or(0.0))
    };
    let n = p.len();
    let mut out = vec![Vec::new()];
    for (i, pass) in p.iter().enumerate() {
        let before = i > 0 && far(i - 1);
        let after = i + 1 < n && far(i);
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

/// A short stitch along an edge in the middle of a column, on the way to an
/// underlay and back, is no row: it would swap the two rails from there on (J
/// of 019). Short and aslant against the rows on both sides of it.
fn without_sidesteps(p: &mut Vec<Pass>, direction_break: f64) {
    let row = |q: &[Pass]| {
        let w: Vec<f64> = q.iter().map(Pass::width).collect();
        median(&w).map(|w| (w, orientation(q)))
    };
    let beside = |i: usize| {
        let (Some(a), Some(b)) = (row(&p[i - WINDOW..i]), row(&p[i + 1..=i + WINDOW])) else {
            return false;
        };
        let here = orientation(&p[i..=i]);
        p[i].width() < 0.5 * a.0.min(b.0)
            && between(a.1, b.1) <= direction_break
            && between(here, a.1).min(between(here, b.1)) > direction_break
    };
    let last = p.len().saturating_sub(WINDOW);
    let gone: Vec<usize> = (WINDOW..last).filter(|&i| beside(i)).collect();
    for i in gone.into_iter().rev() {
        p.remove(i);
    }
}

/// Without the beginning of a way at the ends: a few passes that go on in
/// long steps, or one or two stubs much shorter than the passes next to them.
fn trimmed(mut p: &[Pass], last: bool) -> &[Pass] {
    let steps = steps(p);
    // Long against the steps next to it: where a corner is sewn with stitches
    // long and short in turn, all the steps are long.
    let far = |step: f64, near: &[f64]| step > 0.8_f64.max(4.0 * median(near).unwrap_or(0.0));
    let (n, reach) = (steps.len(), WINDOW + 1);
    if n > 4 * WINDOW {
        let last = (n - reach..n)
            .find(|&i| far(steps[i], &steps[i - 2 * WINDOW..i]))
            .unwrap_or(n);
        let first = (0..reach)
            .rev()
            .find(|&i| far(steps[i], &steps[i + 1..=i + 2 * WINDOW]));
        p = &p[first.map_or(0, |i| i + 1)..=last];
    }
    let stub = |tip: &Pass, next: &[Pass]| {
        let w: Vec<f64> = next.iter().map(Pass::width).collect();
        median(&w).is_some_and(|m| tip.width() < 0.7 * m)
    };
    // The way out may begin with a stub and go on with two or three whole
    // stitches (one alone is a row of a fan, 007): the rows end at the stub,
    // where the sewing turns back (a serif in two halves joined at the wrong
    // end, for two stitches back into the leg of the letter).
    let way_out = |p: &[Pass]| {
        let n = p.len();
        (n.saturating_sub(WINDOW - 1).max(2 * LEAST)..n.saturating_sub(2)).find(|&i| {
            let w: Vec<f64> = p[i - 3..i].iter().map(Pass::width).collect();
            let row = median(&w).unwrap_or(0.0);
            let whole = |q: &Pass| q.width() >= 0.4 * row;
            let (x, y, z) = (p[i - 3].middle(), p[i - 1].middle(), p[n - 1].middle());
            let on = (y[0] - x[0]) * (z[0] - y[0]) + (y[1] - x[1]) * (z[1] - y[1]);
            on < 0.0 && !whole(&p[i]) && p[i - 3..i].iter().chain(&p[i + 1..]).all(whole)
        })
    };
    // Not where another column follows: the stub is the corner between them.
    if let Some(i) = way_out(p).filter(|_| last) {
        p = &p[..i];
    }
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

/// The second passes go off on the other side of the stitches than the first,
/// the turn of the stitches between them taken the short way.
fn back(before: &[Pass], after: &[Pass]) -> bool {
    let (a, b) = (orientation(before), orientation(after));
    let turned = (b - a + 90.0).rem_euclid(180.0) - 90.0;
    let side = |p: &[Pass], t: f64| {
        let (u, v) = (p[0].middle(), p[p.len() - 1].middle());
        (v[1] - u[1]) * libm::cos(t.to_radians()) - (v[0] - u[0]) * libm::sin(t.to_radians())
    };
    side(before, a) * side(after, a + turned) < 0.0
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
    // The same where one or two passes go from a column to the next, leaning
    // halfway between the two (arm and leg of the K of 612): the four passes
    // on each side of them count, each side with one direction. Only where the
    // sewing turns back: at a corner the column goes on.
    for i in WINDOW..n.saturating_sub(WINDOW) {
        let (before, after) = (&p[i - WINDOW..i - 1], &p[i + 2..(i + WINDOW + 1).min(n)]);
        let jump = between(orientation(before), orientation(after));
        let steady =
            |s: &[Pass]| between(orientation(&s[..2]), orientation(&s[s.len() - 2..])) < jump / 4.0;
        let far = out.iter().all(|c| c.abs_diff(i) >= WINDOW);
        if jump > direction_break && steady(before) && steady(after) && far && back(before, after) {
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
fn underlay(columns: &mut [Column], c: &ColumnsConfig) {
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
        let ways = !under && handful(&columns[i]) && hidden(columns, i, c);
        columns[i].underlay = under || hidden(columns, i, c);
        columns[i].ways = ways;
    }
}

/// Few rows, too far apart for a satin.
fn handful(c: &Column) -> bool {
    /// Rows this far apart are no satin, mm.
    const APART: f64 = 1.5;
    c.passes.len() < ROWS && median(&steps(&c.passes)).unwrap_or(0.0) >= APART
}

/// A sparse zigzag that runs under more than one later column (the underlay
/// of a whole word sewn in one go, 020): nine passes in ten have their middle
/// under rows at least twice as close.
fn hidden(columns: &[Column], i: usize, c: &ColumnsConfig) -> bool {
    let a = &columns[i];
    // A handful of long stitches: its length says little, and one of them is
    // easily on the edge (V of the M of 018).
    let real = |c: &Column| median(&steps(&c.passes)).unwrap_or(0.0);
    let few = handful(a);
    let step = |c: &Column| {
        if few {
            real(c)
        } else {
            c.length() / c.passes.len() as f64
        }
    };
    let after = a.pieces.iter().map(|r| r.1).max();
    let later: Vec<&Pass> = (columns.iter().enumerate())
        .filter(|(j, b)| *j != i && 2.0 * step(b) <= step(a))
        .flat_map(|(_, b)| &b.passes)
        .filter(|q| Some(q.records.0) > after)
        .collect();
    let under = |p: &&Pass| {
        let m = p.middle();
        later
            .iter()
            .any(|q| point_segment(m, q.from, q.to).0 <= c.under)
    };
    let (most, of) = if few { (2, 3) } else { (9, 10) };
    !later.is_empty() && of * a.passes.iter().filter(under).count() >= most * a.passes.len()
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
    // Four passes: with stitches long and short in turn two are not enough.
    let n = c.passes.len();
    let m = (WINDOW - 1).min(n / 2).max(1);
    let k = (WINDOW + 1).min(n - m);
    let (tip, inner) = if last {
        (&c.passes[n - m..], &c.passes[n - m - k..n - k])
    } else {
        (&c.passes[..m], &c.passes[k..k + m])
    };
    let mid = |p: &[Pass]| {
        let sum = p.iter().map(Pass::middle);
        let sum = sum.fold([0.0, 0.0], |s, q| [s[0] + q[0], s[1] + q[1]]);
        [sum[0] / p.len() as f64, sum[1] / p.len() as f64]
    };
    let (a, b) = (mid(tip), mid(inner));
    let pass = if last { c.passes[n - 1] } else { c.passes[0] };
    (pass, [b[0] - a[0], b[1] - a[1]], orientation(tip))
}

/// How far apart the ends of two columns are. With stitches long and short in
/// turn the last one may be a short one: the nearest of the last few count.
fn gap(a: &Column, x: bool, b: &Column, y: bool) -> f64 {
    fn tip(c: &Column, last: bool) -> &[Pass] {
        let (n, k) = (c.passes.len(), (WINDOW - 1).min(c.passes.len()));
        let from = if last { n - k } else { 0 };
        &c.passes[from..from + k]
    }
    let (a, b) = (tip(a, x), tip(b, y));
    let pairs = a.iter().flat_map(|p| b.iter().map(move |q| (p, q)));
    pairs
        .map(|(p, q)| {
            let gap = |from: Point, to: Point| dist(p.from, from).max(dist(p.to, to));
            gap(q.from, q.to).min(gap(q.to, q.from))
        })
        .fold(f64::INFINITY, f64::min)
}

/// The stitches of two ends are parallel and the columns go off on opposite
/// sides of them: one column, even where it is sewn around a bend.
fn opposite(a: (Point, f64), b: (Point, f64), c: &ColumnsConfig) -> bool {
    let along = |(way, stitch): (Point, f64)| {
        let t = stitch.to_radians();
        let side = way[1] * libm::cos(t) - way[0] * libm::sin(t);
        side / libm::hypot(way[0], way[1]).max(1e-9)
    };
    // The same stitch can be read at 1 and at 181 degrees.
    let turned = if (a.1 - b.1).abs() > 90.0 { -1.0 } else { 1.0 };
    let (x, y) = (along(a), turned * along(b));
    between(a.1, b.1) <= c.parallel && x * y < 0.0 && x.abs().min(y.abs()) >= 0.7
}

/// A tip sewn apart: a few rows, together shorter than they are wide, that go
/// on past the end of the other column (`into`: the way into that one). It has
/// no direction of its own to compare, only its rows (leaf of 601, from record
/// 8530: 6 passes 3.1 mm wide, 1 mm long, on the rows of the leaf within 1°).
fn tip_of(c: &Column, last: bool, into: Point) -> bool {
    let n = c.passes.len();
    let widths: Vec<f64> = c.passes.iter().map(Pass::width).collect();
    let (near, far) = if last { (n - 1, 0) } else { (0, n - 1) };
    let (near, far) = (c.passes[near].middle(), c.passes[far].middle());
    let on = (far[0] - near[0]) * into[0] + (far[1] - near[1]) * into[1] <= 0.0;
    n < 2 * WINDOW && c.length() < median(&widths).unwrap_or(0.0) && on
}

/// Another column goes through where the two pieces meet: the X is sewn in
/// three, so that its crossing is not twice as thick.
fn crossed(columns: &[Column], i: usize, j: usize, p: &Pass, q: &Pass, c: &ColumnsConfig) -> bool {
    if p.width().max(q.width()) < c.small {
        return false;
    }
    let (a, b) = (p.middle(), q.middle());
    let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    columns.iter().enumerate().any(|(k, c)| {
        let over = k != i
            && k != j
            && !c.underlay
            && (c.passes.iter()).any(|x| point_segment(m, x.from, x.to).0 <= 0.3);
        // Through, not at its end: a stem that ends on a serif is no crossing.
        let ends = [&c.passes[0], &c.passes[c.passes.len() - 1]];
        over && ends.iter().all(|e| dist(e.middle(), m) >= p.width())
    })
}

/// Pieces that go on into each other become one column.
fn join(mut columns: Vec<Column>, direction_break: f64, c: &ColumnsConfig) -> Vec<Column> {
    loop {
        let mut best: Option<(f64, usize, usize, bool, bool)> = None;
        for i in 0..columns.len() {
            for j in i + 1..columns.len() {
                if columns[i].underlay != columns[j].underlay {
                    continue;
                }
                for (x, y) in [(true, false), (true, true), (false, false), (false, true)] {
                    let gap = gap(&columns[i], x, &columns[j], y);
                    if gap > c.touch {
                        continue;
                    }
                    let (p, u, a) = end(&columns[i], x);
                    let (q, v, b) = end(&columns[j], y);
                    let dot = u[0] * v[0] + u[1] * v[1];
                    let cross = u[0] * v[1] - u[1] * v[0];
                    let apart = libm::atan2(cross, dot).abs().to_degrees();
                    let least = if gap <= 0.5 { c.onwards_met } else { c.onwards };
                    let on = (apart >= least && between(a, b) <= direction_break)
                        || (gap <= c.one_row && opposite((u, a), (v, b), c))
                        || (gap <= 0.5
                            && between(a, b) <= c.parallel
                            && (tip_of(&columns[i], x, v) || tip_of(&columns[j], y, u)));
                    let closer = on && best.is_none_or(|k| gap < k.0);
                    if closer && !crossed(&columns, i, j, &p, &q, c) {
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
