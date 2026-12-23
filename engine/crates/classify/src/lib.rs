//! Classification of the recognition engine: step 3 of the chain
//! (spec/recognition/CONTRATTO.md §2.3 and §3.4).
//!
//! - [`covers`]: the type of every painted region, and what the stitches
//!   outside the regions are;
//! - [`layers`]: the same as layers of `classified.json`, one after the
//!   other along every run;
//! - [`ties`]: the figure of a tie, where it is clear.

mod analyze;
mod cfg;
pub mod covers;
pub mod layers;
pub mod ties;

use nsd_rec_model::{LayerClass, Point, Range, Stitches, TieAt, TieInfo};
use nsd_rec_shape::geom::{self, Rails};
use serde_json::{json, Map};

pub use analyze::{down, up};
pub use cfg::Cfg;

/// The last penetration before `records`, inside the run `run`.
pub fn entry(st: &Stitches, run: Range, records: Range) -> Option<Point> {
    (run.0..records.0)
        .rev()
        .find(|&i| st.records[i].command.is_penetration())
        .map(|i| [st.records[i].x, st.records[i].y])
}

/// The penetrations of `records`, in order.
pub fn points(st: &Stitches, records: Range) -> Vec<Point> {
    st.records[records.0..=records.1]
        .iter()
        .filter(|r| r.command.is_penetration())
        .map(|r| [r.x, r.y])
        .collect()
}

/// Penetrations of a run: record index and position.
fn pens_of(st: &Stitches, r: Range) -> Vec<(usize, Point)> {
    (r.0..=r.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .map(|i| (i, [st.records[i].x, st.records[i].y]))
        .collect()
}

/// `x` rounded to 6 decimals (the precision of every file).
fn round(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn tie_info(at: TieAt, m: &ties::TieMatch, mid_run: bool, limit: Option<f64>) -> TieInfo {
    let mut extra = Map::new();
    // The largest scale this figure may have where it is: half the width of
    // its column (or `classify.tie.runningSize` on a running line).
    if let (Some(l), Some(size)) = (limit, ties::figure_size(m.style)) {
        extra.insert("maxScale".to_owned(), json!(round(100.0 * l / size)));
    }
    if let Some((code, detail)) = &m.approximation {
        extra.insert(
            "approximation".to_owned(),
            json!({"code": code, "detail": detail}),
        );
    }
    TieInfo {
        at,
        style: m.style.to_owned(),
        scale: m.scale.map(round),
        length: m.length.map(round),
        mid_run: mid_run.then_some(true),
        extra,
    }
}

/// The ties at the two ends of a run, from its penetrations.
type EndTies = (
    Option<ties::TieMatch>,
    Option<ties::TieMatch>,
    [Option<f64>; 2],
);

fn end_ties(pens: &[(usize, Point)], c: &Cfg) -> EndTies {
    let n = pens.len();
    let pts: Vec<Point> = pens.iter().map(|p| p.1).collect();
    let tcfg = c.tie();

    // 1. Ties at the two ends.
    let mut start = ties::recognise(&pts, c.tie.max_stitches, &tcfg);
    let rev: Vec<Point> = pts.iter().rev().copied().collect();
    let mut end = ties::recognise(&rev, c.tie.max_stitches, &tcfg);
    // A body of at least two penetrations must remain between the ties.
    let used = |s: &Option<ties::TieMatch>| s.as_ref().map_or(0, |m| m.count);
    if used(&start) + used(&end) + 1 > n {
        if start.as_ref().map_or(0.0, |m| m.confidence)
            >= end.as_ref().map_or(0.0, |m| m.confidence)
        {
            end = None;
        } else {
            start = None;
        }
        if used(&start) + used(&end) + 1 > n {
            start = None;
            end = None;
        }
    }
    // The first rungs of a satin are not a tie: a «tie» whose crossings are
    // all as wide as the satin that follows it is that satin.
    let rungs = |tie: &[Point], next: &[Point]| -> bool {
        let Some(s) = analyze::satin(&analyze::moving(next), c) else {
            return false;
        };
        if s.confidence < c.accept {
            return false;
        }
        // The stitch at the very end may be shorter: the step into the
        // middle that closes the column (605 o55: three passes of 3,4–3,5 mm
        // and a last stitch of 1,8 mm were taken for a bowtie at 311 %).
        let m = analyze::moving(tie);
        let w = s.width;
        let m = if m.len() >= 4 && geom::dist(m[0], m[1]) < 0.65 * w {
            &m[1..]
        } else {
            &m[..]
        };
        m.len() >= 2
            && m.windows(2).all(|x| {
                let d = geom::dist(x[0], x[1]);
                d >= 0.65 * w && d <= 1.35 * w
            })
    };
    // What follows a tie, without the other end of the run (its own tie).
    let next = |v: &[Point], k: usize| -> Vec<Point> {
        let stop = n.saturating_sub(c.tie.max_stitches).min(k - 1 + 40);
        if stop > k - 1 {
            v[k - 1..stop].to_vec()
        } else {
            Vec::new()
        }
    };
    if let Some(m) = &start {
        let k = m.count;
        if rungs(&pts[..k], &next(&pts, k)) {
            start = None;
        }
    }
    if let Some(m) = &end {
        let k = m.count;
        if rungs(&rev[..k], &next(&rev, k)) {
            end = None;
        }
    }
    // No tie larger than half its column (Signor Poletti, 23/12): the width
    // of the satin that follows it, or `classify.tie.runningSize` on a
    // running line. A figure that does not fit is measured again at the
    // limit, and is that figure only if it still matches.
    let half = |v: &[Point], k: usize| -> f64 {
        analyze::satin(&analyze::moving(&next(v, k)), c)
            .filter(|s| s.confidence >= c.accept)
            .map_or(c.tie.running_size, |s| s.width * HALF)
    };
    let (mut first, mut last) = (None, None);
    for (m, v, l) in [(&mut start, &pts, &mut first), (&mut end, &rev, &mut last)] {
        let Some(t) = m.as_ref() else {
            continue;
        };
        let lim = half(v, t.count);
        *l = Some(lim);
        let size = ties::figure_size(t.style).unwrap_or(0.0);
        if t.scale.is_some_and(|s| s / 100.0 * size > lim + 1e-9) {
            *m = ties::recognise_within(v, c.tie.max_stitches, &tcfg, Some(lim))
                .filter(|x| x.count + 1 <= n);
        }
    }
    (start, end, [first, last])
}

/// How many times a path runs the length of the column: 1 + the number of
/// times its position along the column turns back (by more than a tenth of
/// the column).
fn passes_along(pts: &[Point], rails: &Rails) -> u32 {
    if pts.len() < 2 {
        return 1;
    }
    let total = geom::length(rails.longer()).max(1e-9);
    let s: Vec<f64> = pts.iter().map(|p| rails.along(*p)).collect();
    let mut passes = 1;
    let mut dir = 0.0f64;
    let mut extreme = s[0];
    for &x in &s[1..] {
        let d = x - extreme;
        if dir == 0.0 {
            if d.abs() > 0.1 * total {
                dir = d.signum();
                extreme = x;
            }
        } else if d * dir > 0.0 {
            extreme = x;
        } else if d.abs() > 0.1 * total {
            passes += 1;
            dir = -dir;
            extreme = x;
        }
    }
    passes
}

/// The name of a class as in the schema.
pub fn class_name(c: LayerClass) -> &'static str {
    match c {
        LayerClass::Tie => "tie",
        LayerClass::Running => "running",
        LayerClass::Satin => "satin",
        LayerClass::Fill => "fill",
        LayerClass::Underlay => "underlay",
        LayerClass::Link => "link",
        LayerClass::Unknown => "unknown",
    }
}
const HALF: f64 = 1.0;
