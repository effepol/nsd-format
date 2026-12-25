//! Segmentation of the recognition engine: step 2 of the chain
//! (spec/recognition/CONTRATTO.md §2.2 and §3.3).
//!
//! Cuts the records of `stitches.json` into colour blocks, runs and layers,
//! and measures every layer. It does not classify: ties are isolated as
//! layers at the ends of a run, their style is decided by step 3.
//!
//! A run has a start tie, a body and an end tie; the body is cut further at
//! its change points (`segment.changePoint`, [`changes`]), and layers shorter
//! than `segment.minLayerStitches` are merged with the neighbour they
//! resemble most.
//!
//! Penetrations are `stitch` and `sequinEject` records. A layer is a range of
//! records; a penetration belongs to the layer of the stitch that arrives at
//! it, so the penetration where a tie leaves the body is the body's last.

pub mod changes;
mod features;
pub mod grid;
pub mod regions;

use nsd_rec_model::{
    engine, Block, Command, Layer, Position, Range, Run, RunEnd, SegmentConfig, Segments, Stitches,
    FORMAT_VERSION, SEGMENTS_FORMAT,
};
use serde_json::Map;

use changes::ChangePointConfig;
pub use features::features;
pub use regions::regions;

/// `segment.changePoint` of `cfg`; the defaults of `config.default.json` if
/// the section is missing or unreadable.
pub fn change_point_config(cfg: &SegmentConfig) -> ChangePointConfig {
    cfg.extra
        .get("changePoint")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or(ChangePointConfig {
            window: 8,
            length_ratio: 1.6,
            spacing_ratio: 1.6,
            angle_change: 20.0,
            reversal_step: 0.5,
        })
}

/// Cuts `st` into blocks, runs and layers.
pub fn segment(st: &Stitches, cfg: &SegmentConfig) -> Segments {
    let blocks = st
        .blocks
        .iter()
        .enumerate()
        .map(|(i, block)| {
            let id = format!("b{}", i + 1);
            let runs = runs_of_block(st, *block)
                .into_iter()
                .enumerate()
                .map(|(j, raw)| {
                    let run_id = format!("{id}.r{}", j + 1);
                    let layers = layers_of_run(st, &raw, cfg)
                        .into_iter()
                        .enumerate()
                        .map(|(k, (records, position))| Layer {
                            id: format!("{run_id}.l{}", k + 1),
                            records,
                            position: Some(position),
                            features: features(st, records, cfg),
                            extra: Map::new(),
                        })
                        .collect();
                    Run {
                        id: run_id,
                        records: raw.records,
                        end: raw.end,
                        end_records: raw.end_records,
                        layers,
                        extra: Map::new(),
                    }
                })
                .collect();
            Block {
                id,
                thread: (i + 1) as u32,
                records: *block,
                runs,
                extra: Map::new(),
            }
        })
        .collect();
    Segments {
        format: SEGMENTS_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: st.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("SegmentConfig is JSON")),
        warnings: Vec::new(),
        blocks,
        extra: Map::new(),
    }
}

/// A run before its layers: records, what follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawRun {
    /// First and last penetration of the run.
    pub records: Range,
    pub end: RunEnd,
    pub end_records: Option<Range>,
}

/// The runs of a colour block: cut at every jump. Jumps before the first
/// penetration of the block do not make a run.
pub fn runs_of_block(st: &Stitches, block: Range) -> Vec<RawRun> {
    let mut out = Vec::new();
    let mut i = block.0;
    while i <= block.1 {
        if !st.records[i].command.is_penetration() {
            i += 1;
            continue;
        }
        let first = i;
        let mut last = i;
        // Jumps, colour changes and the end close a run; a sequin mode switch
        // does not.
        while i <= block.1 {
            if st.records[i].command.is_penetration() {
                last = i;
            } else if closes_run(st.records[i].command) {
                match long_pass(st, last, block) {
                    Some(next) => i = next - 1,
                    None => break,
                }
            }
            i += 1;
        }
        let (end, end_records) = run_end_after(st, last, block.1);
        out.push(RawRun {
            records: Range(first, last),
            end,
            end_records,
        });
        i = end_records.map_or(block.1 + 1, |r| r.1 + 1);
    }
    out
}

/// Shortest and longest pass written with jumps, mm: a DST record carries
/// 12.1 mm, the widest satin is 15 (`cover.maxSatinWidth`) and its rows lean.
const LONG: [f64; 2] = [12.0, 16.5];
/// A pass and the next one: how much longer or shorter, how straight back
/// (cosine).
const LIKE: f64 = 1.4;
const BACK: f64 = -0.94;
/// Passes of a zigzag, the long one included.
const PASSES: usize = 5;

/// A satin wider than a DST record can carry comes out of some programs with a
/// jump, or a cut and jumps, in the place of every long pass (V of the M of
/// 018, 12.5–16 mm). The jumps after the penetration `last` are such a pass if
/// they lie in a zigzag of passes as long as they are, each one back over the
/// one before: no way does that. Returns the penetration they go to.
fn long_pass(st: &Stitches, last: usize, block: Range) -> Option<usize> {
    let pen = |i: &usize| st.records[*i].command.is_penetration();
    let stops = |i: &usize| matches!(st.records[*i].command, Command::Color | Command::End);
    let next = (last + 1..=block.1)
        .find(|i| pen(i) || stops(i))
        .filter(pen)?;
    let at = |i: usize| [st.records[i].x, st.records[i].y];
    let way = |a: usize, b: usize| [at(b)[0] - at(a)[0], at(b)[1] - at(a)[1]];
    let long = |v: [f64; 2]| libm::hypot(v[0], v[1]);
    let own = way(last, next);
    if !(LONG[0]..=LONG[1]).contains(&long(own)) {
        return None;
    }
    let like = |u: [f64; 2], v: [f64; 2]| {
        let (a, b) = (long(u), long(v));
        a.max(b) <= LIKE * a.min(b) && u[0] * v[0] + u[1] * v[1] <= BACK * a * b
    };
    let mut passes = 1;
    let (mut v, mut from) = (own, last);
    while passes < PASSES {
        let Some(p) = (block.0..from).rev().find(pen) else {
            break;
        };
        let u = way(p, from);
        if !like(u, v) {
            break;
        }
        (v, from, passes) = (u, p, passes + 1);
    }
    let (mut v, mut to) = (own, next);
    while passes < PASSES {
        let Some(p) = (to + 1..=block.1).find(pen) else {
            break;
        };
        let w = way(to, p);
        if !like(v, w) {
            break;
        }
        (v, to, passes) = (w, p, passes + 1);
    }
    (passes >= PASSES).then_some(next)
}

fn closes_run(c: Command) -> bool {
    matches!(c, Command::Jump | Command::Color | Command::End)
}

/// What follows the penetration `last` inside a block ending at `block_end`:
/// the records up to the next penetration (or the end of the block), and
/// their meaning. In order: the end of the file; a colour change; a trim
/// (`stitches.trims`); 1–2 jumps (any group of jumps that is not a trim).
pub fn run_end_after(st: &Stitches, last: usize, block_end: usize) -> (RunEnd, Option<Range>) {
    let start = last + 1;
    let mut stop = start;
    while stop <= block_end && !st.records[stop].command.is_penetration() {
        stop += 1;
    }
    if start >= stop {
        // Nothing after the run: the file ends here without an end code.
        return (RunEnd::End, None);
    }
    let gap = Range(start, stop - 1);
    let commands = || st.records[gap.0..=gap.1].iter().map(|r| r.command);
    let end = if commands().any(|c| c == Command::End)
        || (gap.1 == st.records.len() - 1 && stop > block_end && !commands().any(is_color))
    {
        RunEnd::End
    } else if commands().any(is_color) {
        RunEnd::Color
    } else if st.trims.iter().any(|t| gap.0 <= t.0 && t.1 <= gap.1) {
        RunEnd::Trim
    } else {
        RunEnd::Jump
    };
    (end, Some(gap))
}

fn is_color(c: Command) -> bool {
    c == Command::Color
}

/// The run ending at penetration `last`, as [`run_end_after`] inside its
/// block. `None` if `last` is not in a block.
pub fn run_end_of(st: &Stitches, last: usize) -> Option<(RunEnd, Option<Range>)> {
    let block = st.blocks.iter().find(|b| b.0 <= last && last <= b.1)?;
    Some(run_end_after(st, last, block.1))
}

/// Index of the block that holds record `i`, 0-based.
pub fn block_of(st: &Stitches, i: usize) -> Option<usize> {
    st.blocks.iter().position(|b| b.0 <= i && i <= b.1)
}

/// Layers of a run in M2: start tie, body, end tie (§2.2, point 3).
///
/// A tie is the longest stretch at an end of the run whose penetrations all
/// lie within `segment.tie.radius` of that end; it counts only with at least
/// `segment.minLayerStitches` and at most `segment.tie.maxStitches`
/// penetrations, one stitch longer than 0 among them, and if a body is left
/// between the ties.
fn layers_of_run(st: &Stitches, run: &RawRun, cfg: &SegmentConfig) -> Vec<(Range, Position)> {
    let pens: Vec<usize> = (run.records.0..=run.records.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .collect();
    let n = pens.len();
    let r2 = cfg.tie.radius * cfg.tie.radius + 1e-9;
    let near = |a: usize, b: usize| {
        let (p, q) = (&st.records[a], &st.records[b]);
        let (dx, dy) = (p.x - q.x, p.y - q.y);
        dx * dx + dy * dy <= r2
    };
    let max = cfg.tie.max_stitches as usize;
    let min = (cfg.min_layer_stitches as usize).max(2);
    let moves = |from: usize, to: usize| {
        // A stitch longer than 0 between consecutive penetrations pens[from..to].
        (from + 1..to).any(|k| {
            let (p, q) = (&st.records[pens[k - 1]], &st.records[pens[k]]);
            p.x != q.x || p.y != q.y
        })
    };

    // Start: pens[0..k] within the radius of pens[0].
    let mut k = pens.iter().take_while(|&&i| near(i, pens[0])).count();
    if !(min..=max).contains(&k) || !moves(0, k) {
        k = 0;
    }
    // End: pens[m..n] within the radius of the last; the tie leaves pens[m].
    let first_near = n - pens
        .iter()
        .rev()
        .take_while(|&&i| near(i, pens[n - 1]))
        .count();
    let mut c = n - 1 - first_near;
    if !(min..=max).contains(&c) || !moves(n - c - 1, n) {
        c = 0;
    }
    // A body must remain.
    if k + c >= n {
        c = 0;
    }
    if k >= n {
        k = 0;
    }

    let mut out = Vec::new();
    if k > 0 {
        out.push((Range(pens[0], pens[k - 1]), Position::Start));
    }
    let body_first = if k > 0 {
        pens[k - 1] + 1
    } else {
        run.records.0
    };
    let body_last = if c > 0 {
        pens[n - c - 1]
    } else {
        run.records.1
    };
    let body_position = if k == 0 && c == 0 {
        Position::Whole
    } else {
        Position::Middle
    };
    let body = body_layers(st, Range(body_first, body_last), cfg);
    let single = body.len() == 1;
    for r in body {
        out.push((
            r,
            if single {
                body_position
            } else {
                Position::Middle
            },
        ));
    }
    if c > 0 {
        out.push((Range(pens[n - c], run.records.1), Position::End));
    }
    out
}

/// The body of a run cut at its change points (§2.2): record ranges in order,
/// covering `body` exactly.
fn body_layers(st: &Stitches, body: Range, cfg: &SegmentConfig) -> Vec<Range> {
    // Moving penetrations: the first of the body, then every one that is not
    // at the position of the one before (stitches of length 0 are counted,
    // not measured). `idx[k]` is the record of `pts[k]`.
    let mut idx: Vec<usize> = Vec::new();
    let mut pts: Vec<nsd_rec_model::Point> = Vec::new();
    for (i, r) in st.records.iter().enumerate().take(body.1 + 1).skip(body.0) {
        if !r.command.is_penetration() {
            continue;
        }
        let p = [r.x, r.y];
        if pts.last() == Some(&p) {
            continue;
        }
        idx.push(i);
        pts.push(p);
    }
    let min = cfg.min_layer_stitches.max(1) as usize;
    let cp = change_point_config(cfg);
    let mut cut = changes::cuts(&pts, &cp, cfg.reversal_angle, min);
    // Merge layers shorter than `min` penetrations with the neighbour they
    // resemble most, until none is left.
    loop {
        let bounds: Vec<(usize, usize)> = {
            let mut b = Vec::new();
            let mut first = 0;
            for &c in &cut {
                b.push((first, c));
                first = c + 1;
            }
            b.push((first, pts.len().saturating_sub(1)));
            b
        };
        let short = bounds
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| b + 1 - a < min)
            .min_by_key(|(_, (a, b))| (b + 1 - a, *a))
            .map(|(i, _)| i);
        let Some(i) = short else { break };
        if cut.is_empty() {
            break;
        }
        let part = |k: usize| &pts[bounds[k].0..=bounds[k].1];
        let with_prev = i > 0;
        let with_next = i + 1 < bounds.len();
        let merge_prev = match (with_prev, with_next) {
            (true, true) => {
                let a = changes::similarity(part(i), part(i - 1), cfg.reversal_angle);
                let b = changes::similarity(part(i), part(i + 1), cfg.reversal_angle);
                a <= b
            }
            (true, false) => true,
            _ => false,
        };
        // Cut i-1 separates layers i-1 and i; cut i separates i and i+1.
        if merge_prev {
            cut.remove(i - 1);
        } else {
            cut.remove(i);
        }
    }
    let mut out = Vec::new();
    let mut first = body.0;
    for &c in &cut {
        let last = idx[c];
        out.push(Range(first, last));
        first = last + 1;
    }
    out.push(Range(first, body.1));
    out
}
