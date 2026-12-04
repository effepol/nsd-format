//! Segmentation of the recognition engine: step 2 of the chain
//! (spec/recognition/CONTRATTO.md §2.2 and §3.3).
//!
//! Cuts the records of `stitches.json` into colour blocks, runs and layers,
//! and measures every layer. It does not classify: ties are isolated as
//! layers at the ends of a run, their style is decided by step 3.
//!
//! In M2 a run has at most three layers: start tie, body, end tie. The change
//! points inside the body (`segment.changePoint`) arrive with M3.
//!
//! Penetrations are `stitch` and `sequinEject` records. A layer is a range of
//! records; a penetration belongs to the layer of the stitch that arrives at
//! it, so the penetration where a tie leaves the body is the body's last.

mod features;

use nsd_rec_model::{
    engine, Block, Command, Layer, Position, Range, Run, RunEnd, SegmentConfig, Segments, Stitches,
    FORMAT_VERSION, SEGMENTS_FORMAT,
};
use serde_json::Map;

pub use features::features;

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
        while i <= block.1 && !closes_run(st.records[i].command) {
            if st.records[i].command.is_penetration() {
                last = i;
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
    out.push((Range(body_first, body_last), body_position));
    if c > 0 {
        out.push((Range(pens[n - c], run.records.1), Position::End));
    }
    out
}
