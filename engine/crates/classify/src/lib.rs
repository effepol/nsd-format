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

fn tie_info(at: TieAt, m: &ties::TieMatch, mid_run: bool) -> TieInfo {
    let mut extra = Map::new();
    if let Some((code, detail)) = &m.approximation {
        extra.insert(
            "approximation".to_owned(),
            json!({"code": code, "detail": detail}),
        );
    }
    TieInfo {
        at,
        style: m.style.to_owned(),
        mid_run: mid_run.then_some(true),
        extra,
    }
}

/// The ties at the two ends of a run, from its penetrations.
fn end_ties(pens: &[(usize, Point)], c: &Cfg) -> (Option<ties::TieMatch>, Option<ties::TieMatch>) {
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
        // Passes never come back into the same holes; a tie does (the last
        // rows of a tatami, tiny in a corner, look like a satin).
        let same_hole = |i: usize| {
            let again = |j: usize| geom::dist(tie[i], tie[j]) < 0.05;
            (i + 2..tie.len()).any(again)
        };
        if (0..tie.len()).filter(|&i| same_hole(i)).count() >= 2 {
            return false;
        }
        let Some(s) = analyze::satin(&analyze::moving(next), c) else {
            return false;
        };
        if s.confidence < c.accept {
            return false;
        }
        let m = analyze::moving(tie);
        let w = s.width;
        // The stitch at the very end may be shorter: the step into the
        // middle that closes the column (605 o55: three passes of 3.4–3.5 mm
        // and a last stitch of 1.8 mm were taken for a bowtie).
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
    // Nor are the last stitches of a bean stitch, back and forth like all the
    // others and as long: a tie is made of smaller ones (513, 514: 2.5 mm in a
    // line of 2.5 mm, taken for a zigzag at 182 %).
    let same = |tie: &[Point], next: &[Point]| -> bool {
        let lengths = |v: &[Point]| -> Vec<f64> {
            let m = analyze::moving(v);
            m.windows(2).map(|x| geom::dist(x[0], x[1])).collect()
        };
        let (own, line) = (lengths(tie), lengths(next));
        let Some(l) = geom::median(&line).filter(|_| line.len() >= 2 * own.len()) else {
            return false;
        };
        let back = next
            .windows(3)
            .filter(|w| geom::turn(w[0], w[1], w[2]) > 150.0);
        let bean = 2 * back.count() >= next.len().saturating_sub(2);
        bean && own.len() >= 2 && own.iter().all(|x| (0.8 * l..=1.25 * l).contains(x))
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
        if rungs(&pts[..k], &next(&pts, k)) || same(&pts[..k], &next(&pts, k)) {
            start = None;
        }
    }
    if let Some(m) = &end {
        let k = m.count;
        if rungs(&rev[..k], &next(&rev, k)) || same(&rev[..k], &next(&rev, k)) {
            end = None;
        }
    }
    // The wide ties of a bean stitch, sewn on the line itself.
    if start.is_none() {
        start = over_the_line(&pts);
    }
    if end.is_none() {
        end = over_the_line(&rev);
    }
    if used(&start) + used(&end) + 1 > n {
        (start, end) = (None, None);
    }
    (start, end)
}

/// Records from the end of a line where a tie sewn over it may begin.
const NEAR_END: usize = 12;

/// The tie of a bean stitch that goes back over its own line, two or more
/// stitches one after the other, and comes again (V, Z and W of the squares 5–7
/// of 514). In the bean stitch itself every way back is of one stitch. `pts`
/// from the end where the tie would be. Which figure it was in the original
/// program no file says: it is a back and forth along the line.
fn over_the_line(pts: &[Point]) -> Option<ties::TieMatch> {
    let p = analyze::moving(pts);
    let near = |a: Point, b: Point| geom::dist(a, b) <= 0.15;
    let turns = |k: usize| geom::turn(p[k - 1], p[k], p[k + 1]) > 150.0;
    if p.len() < 3 * NEAR_END {
        return None;
    }
    // Stitch k, from p[k] to p[k + 1], lies on one sewn before it.
    let again = |k: usize| {
        (0..k).any(|j| {
            (near(p[j], p[k]) && near(p[j + 1], p[k + 1]))
                || (near(p[j], p[k + 1]) && near(p[j + 1], p[k]))
        })
    };
    let mut last = None;
    let mut reach = NEAR_END;
    let mut k = 1;
    while k + 1 < p.len() - 1 && k <= reach {
        if again(k) && again(k + 1) && !turns(k + 1) {
            last = Some(k + 2);
            reach = k + NEAR_END;
        }
        k += 1;
    }
    // The line after it is a bean stitch: two stitches in three go over one
    // sewn before. In a satin after its centre walk none does.
    let from = last?;
    let body = from..(from + 3 * NEAR_END).min(p.len() - 1);
    let over = body.clone().filter(|&k| again(k)).count();
    if body.len() < 2 * NEAR_END || 2 * over < body.len() {
        return None;
    }
    // Up to where the line goes on, in the points as they are.
    let stop = p[from];
    let count = 1
        + (0..pts.len())
            .filter(|&i| near(pts[i], stop))
            .find(|&i| i >= from)?;
    Some(ties::TieMatch {
        style: "backForth",
        count,
        scale: None,
        length: None,
        confidence: 0.7,
        approximation: Some((
            OVER_THE_LINE,
            "Fermatura larga, cucita avanti e indietro sulla linea: tradotta come avanti e \
             indietro"
                .to_owned(),
        )),
    })
}

/// The code of such a tie.
const OVER_THE_LINE: &str = "tie.overTheLine";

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
