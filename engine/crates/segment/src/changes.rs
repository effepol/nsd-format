//! Change points inside the body of a run (CONTRATTO.md §2.2, point 3).
//!
//! On a moving window of `changePoint.window` stitches on each side of a
//! penetration the engine compares:
//!
//! - the median stitch length (ratio > `lengthRatio`);
//! - the median distance between parallel stitches, i.e. between a
//!   penetration and the one two places on (ratio > `spacingRatio`);
//! - the median orientation (> `angleChange` degrees), only where a side is a
//!   zig-zag (median turn above 90°): the orientation of a running line is its
//!   path, not its kind;
//! - the share of reversals (difference > `reversalStep`).
//!
//! Where at least one exceeds its threshold a new layer starts. Each stretch
//! of consecutive penetrations over a threshold gives one cut, at the
//! penetration where the contrast between the two windows (means instead of
//! medians, so it peaks at the true boundary) is largest. Layers shorter than
//! `minLayerStitches` are then merged with the neighbour they resemble most.

use nsd_rec_model::Point;
use serde::{Deserialize, Serialize};

/// `segment.changePoint`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePointConfig {
    pub window: u32,
    pub length_ratio: f64,
    pub spacing_ratio: f64,
    pub angle_change: f64,
    pub reversal_step: f64,
}

/// One stitch between consecutive moving penetrations.
#[derive(Debug, Clone, Copy)]
struct Stitch {
    len: f64,
    orient: f64,
    /// Turn from the previous stitch (0 for the first).
    turn: f64,
    /// Distance from the penetration where this stitch starts to the one two
    /// places on (None at the end).
    spacing: Option<f64>,
}

/// Below this (mm) a median spacing is «back and forth», not a spacing.
const MIN_SPACING: f64 = 0.05;

fn dist(a: Point, b: Point) -> f64 {
    // The square root is the same on every machine, and four times as fast as
    // `hypot`.
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    (x * x + y * y).sqrt()
}

fn orient(a: Point, b: Point) -> f64 {
    let o = libm::atan2(-(b[1] - a[1]), b[0] - a[0])
        .to_degrees()
        .rem_euclid(180.0);
    if o >= 180.0 {
        0.0
    } else {
        o
    }
}

fn turn(u: (f64, f64), v: (f64, f64)) -> f64 {
    let cross = u.0 * v.1 - u.1 * v.0;
    let dot = u.0 * v.0 + u.1 * v.1;
    libm::atan2(libm::fabs(cross), dot).to_degrees()
}

fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

/// Median orientation of a set of orientations (0–180) and its spread
/// (interquartile range): the values are taken relative to their circular
/// mean, so 1° and 179° are 2° apart.
pub fn orientation_stats(orients: &[f64]) -> Option<(f64, f64)> {
    if orients.is_empty() {
        return None;
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for o in orients {
        let a = (2.0 * o).to_radians();
        sx += libm::cos(a);
        sy += libm::sin(a);
    }
    let reference = if sx == 0.0 && sy == 0.0 {
        orients[0]
    } else {
        libm::atan2(sy, sx).to_degrees() / 2.0
    };
    let mut rel: Vec<f64> = orients
        .iter()
        .map(|o| {
            let d = (o - reference).rem_euclid(180.0);
            if d > 90.0 {
                d - 180.0
            } else {
                d
            }
        })
        .collect();
    rel.sort_by(f64::total_cmp);
    let n = rel.len();
    let med = median(&mut rel.clone()).unwrap_or(0.0);
    let q = |f: f64| rel[((n - 1) as f64 * f).round() as usize];
    let spread = q(0.75) - q(0.25);
    let mut angle = (reference + med).rem_euclid(180.0);
    if angle >= 180.0 {
        angle = 0.0;
    }
    Some((angle, spread))
}

fn stitches(pts: &[Point]) -> Vec<Stitch> {
    let n = pts.len();
    let mut out: Vec<Stitch> = Vec::with_capacity(n.saturating_sub(1));
    for k in 0..n.saturating_sub(1) {
        let (a, b) = (pts[k], pts[k + 1]);
        let v = (b[0] - a[0], b[1] - a[1]);
        let t = if k > 0 {
            let u = (a[0] - pts[k - 1][0], a[1] - pts[k - 1][1]);
            turn(u, v)
        } else {
            0.0
        };
        out.push(Stitch {
            len: dist(a, b),
            orient: orient(a, b),
            turn: t,
            spacing: (k + 2 < n).then(|| dist(pts[k], pts[k + 2])),
        });
    }
    out
}

/// What a window of stitches looks like.
#[derive(Debug, Clone, Copy)]
struct Window {
    len_med: f64,
    len_mean: f64,
    spacing_med: f64,
    spacing_mean: f64,
    orient: f64,
    turn_med: f64,
    reversal: f64,
    /// Share of penetrations that come back to the one two places before
    /// (bean stitches, ties): not parallel stitches.
    repeat: f64,
}

fn window(s: &[Stitch], reversal_angle: f64) -> Window {
    let mut len: Vec<f64> = s.iter().map(|x| x.len).collect();
    let len_mean = len.iter().sum::<f64>() / len.len().max(1) as f64;
    // A spacing of 0 is the same stitch sewn back (ties, bean stitches), not
    // the distance between two parallel stitches.
    let mut sp: Vec<f64> = s
        .iter()
        .filter_map(|x| x.spacing)
        .filter(|&d| d > MIN_SPACING)
        .collect();
    let spacing_mean = sp.iter().sum::<f64>() / sp.len().max(1) as f64;
    let mut turns: Vec<f64> = s.iter().skip(1).map(|x| x.turn).collect();
    let reversal = if turns.is_empty() {
        0.0
    } else {
        turns.iter().filter(|&&t| t > reversal_angle).count() as f64 / turns.len() as f64
    };
    let orients: Vec<f64> = s.iter().map(|x| x.orient).collect();
    let with_spacing: Vec<f64> = s.iter().filter_map(|x| x.spacing).collect();
    let repeat = if with_spacing.is_empty() {
        0.0
    } else {
        with_spacing.iter().filter(|&&d| d <= MIN_SPACING).count() as f64
            / with_spacing.len() as f64
    };
    Window {
        repeat,
        len_med: median(&mut len).unwrap_or(0.0),
        len_mean,
        spacing_med: median(&mut sp).unwrap_or(0.0),
        spacing_mean,
        orient: orientation_stats(&orients).map_or(0.0, |o| o.0),
        turn_med: median(&mut turns).unwrap_or(0.0),
        reversal,
    }
}

fn ratio(a: f64, b: f64) -> f64 {
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    if hi <= 0.0 {
        1.0
    } else if lo <= 1e-9 {
        f64::INFINITY
    } else {
        hi / lo
    }
}

fn odiff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(180.0);
    d.min(180.0 - d)
}

/// Cuts of a body given as its moving penetrations `pts`: indices into `pts`
/// of the last penetration of each layer but the last.
pub fn cuts(pts: &[Point], cfg: &ChangePointConfig, reversal_angle: f64, min: usize) -> Vec<usize> {
    let s = stitches(pts);
    let w = cfg.window.max(2) as usize;
    // Windows of at least half the configured size: shorter ones see the
    // phase of periodic patterns (split satin: 4 stitches) as a change.
    let half = w.div_ceil(2).max(min.max(2).min(w));
    let n = s.len();
    if n < 2 * half {
        return Vec::new();
    }
    // Boundary j: stitches [j-w, j) on the left, [j, j+w) on the right; the
    // left layer ends at penetration j.
    let mut exceed = vec![false; n + 1];
    let mut contrast = vec![0.0f64; n + 1];
    for j in half..=n - half {
        let l = window(&s[j.saturating_sub(w)..j], reversal_angle);
        let r = window(&s[j..(j + w).min(n)], reversal_angle);
        // A zig-zag turns back at every stitch onto a new, parallel stitch; a
        // bean stitch turns back onto the same one.
        let zig_l = l.turn_med > 90.0 && l.repeat < 0.3;
        let zig_r = r.turn_med > 90.0 && r.repeat < 0.3;
        let zig = zig_l || zig_r;
        let e_len = ratio(l.len_med, r.len_med) / cfg.length_ratio;
        // Back and forth (ties, bean stitches) has parallel stitches at
        // distance 0: the spacing says nothing there.
        let spacing_known = l.spacing_med > MIN_SPACING && r.spacing_med > MIN_SPACING;
        let e_sp = if spacing_known {
            ratio(l.spacing_med, r.spacing_med) / cfg.spacing_ratio
        } else {
            0.0
        };
        let e_or = if zig {
            odiff(l.orient, r.orient) / cfg.angle_change.max(1e-9)
        } else {
            0.0
        };
        let e_rev = (l.reversal - r.reversal).abs() / cfg.reversal_step.max(1e-9);
        exceed[j] = e_len > 1.0 || e_sp > 1.0 || e_or > 1.0 || e_rev > 1.0;
        // Contrast with means (moves with every stitch of the other kind).
        let c_len = ratio(l.len_mean, r.len_mean) / cfg.length_ratio;
        let c_sp = if spacing_known {
            ratio(l.spacing_mean, r.spacing_mean) / cfg.spacing_ratio
        } else {
            0.0
        };
        contrast[j] = c_len.min(50.0) + c_sp.min(50.0) + e_or.min(50.0) + e_rev;
    }
    // In each stretch over a threshold: the peaks of the contrast, the
    // highest first, at least half a window apart (two changes close to
    // each other, as a few odd stitches between two covers, give two cuts).
    let mut out = Vec::new();
    let mut j = 0;
    while j <= n {
        if !exceed[j] {
            j += 1;
            continue;
        }
        let start = j;
        while j <= n && exceed[j] {
            j += 1;
        }
        let mut order: Vec<usize> = (start..j).collect();
        order.sort_by(|&a, &b| contrast[b].total_cmp(&contrast[a]).then(a.cmp(&b)));
        let mut chosen: Vec<usize> = Vec::new();
        for k in order {
            let peak = (k.saturating_sub(1)..=(k + 1).min(n))
                .all(|m| contrast[m] <= contrast[k] || !exceed[m]);
            if peak && chosen.iter().all(|&c| c.abs_diff(k) >= half) {
                chosen.push(k);
            }
        }
        if chosen.is_empty() {
            chosen.push(start);
        }
        chosen.sort_unstable();
        out.extend(chosen);
    }
    out
}

/// Measures used to merge a short layer with the neighbour it resembles most.
pub fn similarity(a: &[Point], b: &[Point], reversal_angle: f64) -> f64 {
    let (sa, sb) = (stitches(a), stitches(b));
    if sa.is_empty() || sb.is_empty() {
        return f64::INFINITY;
    }
    let (wa, wb) = (window(&sa, reversal_angle), window(&sb, reversal_angle));
    ratio(wa.len_med, wb.len_med).min(50.0) + (wa.reversal - wb.reversal).abs() * 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_wraps() {
        let (a, spread) = orientation_stats(&[1.0, 179.0, 0.0]).unwrap();
        assert!(!(1.0..=179.0).contains(&a), "{a}");
        assert!(spread <= 2.0);
    }
}
