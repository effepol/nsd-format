//! Measurements of a layer (segments.schema.json `$defs/features`).
//!
//! - `stitches`: penetrations in the layer;
//! - `zeroLength`: penetrations at the same position as the record before
//!   them (anchors after a jump, repeated points);
//! - the other measurements use the stitches between consecutive
//!   penetrations of the layer, without those of length 0.
//!
//! `angle`, `angleSpread`, `spacing` and `width` describe rows and satin
//! stitches:
//!
//! - `angle` and `angleSpread`: median orientation of the long stitches
//!   (length at least the median) and its interquartile range;
//! - `spacing`: median distance between a penetration and the one two
//!   places on, only for zig-zags (reversal share ≥ ½): the distance
//!   between parallel satin stitches or rows;
//! - `width`: median length of a crossing (consecutive stitches going the
//!   same way, split stitches joined), only for zig-zags.

use nsd_rec_model::{Bounds, Features, LengthStats, Range, SegmentConfig, Stitches};
use serde_json::Map;

/// Measures the layer `records` of `st`.
pub fn features(st: &Stitches, records: Range, cfg: &SegmentConfig) -> Features {
    let pens: Vec<usize> = (records.0..=records.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .collect();
    let zero_length = pens
        .iter()
        .filter(|&&i| {
            i > 0 && {
                let (p, q) = (&st.records[i], &st.records[i - 1]);
                p.x == q.x && p.y == q.y
            }
        })
        .count();

    // Stitches between consecutive penetrations of the layer, length > 0.
    let vectors: Vec<(f64, f64)> = pens
        .windows(2)
        .map(|w| {
            let (p, q) = (&st.records[w[0]], &st.records[w[1]]);
            (q.x - p.x, q.y - p.y)
        })
        .filter(|&(dx, dy)| dx != 0.0 || dy != 0.0)
        .collect();
    let mut lengths: Vec<f64> = vectors
        .iter()
        .map(|&(dx, dy)| libm::sqrt(dx * dx + dy * dy))
        .collect();
    let length = if lengths.is_empty() {
        LengthStats {
            median: 0.0,
            mean: 0.0,
            min: 0.0,
            max: 0.0,
        }
    } else {
        let mean = lengths.iter().sum::<f64>() / lengths.len() as f64;
        lengths.sort_by(f64::total_cmp);
        LengthStats {
            median: median_sorted(&lengths),
            mean,
            min: lengths[0],
            max: lengths[lengths.len() - 1],
        }
    };

    let mut turns: Vec<f64> = vectors.windows(2).map(|w| turn_angle(w[0], w[1])).collect();
    let reversal_rate = if turns.is_empty() {
        0.0
    } else {
        turns.iter().filter(|&&t| t > cfg.reversal_angle).count() as f64 / turns.len() as f64
    };
    turns.sort_by(f64::total_cmp);
    let turn_median = (!turns.is_empty()).then(|| median_sorted(&turns));

    let mut extent = Bounds {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    for &i in &pens {
        let r = &st.records[i];
        extent.min_x = extent.min_x.min(r.x);
        extent.min_y = extent.min_y.min(r.y);
        extent.max_x = extent.max_x.max(r.x);
        extent.max_y = extent.max_y.max(r.y);
    }
    if pens.is_empty() {
        extent = Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 0.0,
            max_y: 0.0,
        };
    }

    // Moving penetrations, for the zig-zag measurements.
    let mut moving: Vec<[f64; 2]> = Vec::new();
    for &i in &pens {
        let p = [st.records[i].x, st.records[i].y];
        if moving.last() != Some(&p) {
            moving.push(p);
        }
    }
    let long: Vec<f64> = vectors
        .iter()
        .filter(|&&(dx, dy)| libm::sqrt(dx * dx + dy * dy) >= length.median)
        .map(|&(dx, dy)| {
            let o = libm::atan2(-dy, dx).to_degrees().rem_euclid(180.0);
            if o >= 180.0 {
                0.0
            } else {
                o
            }
        })
        .collect();
    let orientation = crate::changes::orientation_stats(&long);
    let zig = reversal_rate >= 0.5;
    let spacing = if zig {
        let mut v: Vec<f64> = moving
            .windows(3)
            .map(|w| libm::hypot(w[2][0] - w[0][0], w[2][1] - w[0][1]))
            .collect();
        v.sort_by(f64::total_cmp);
        (!v.is_empty()).then(|| median_sorted(&v))
    } else {
        None
    };
    let width = if zig {
        let mut v = crossing_lengths(&moving);
        v.sort_by(f64::total_cmp);
        (!v.is_empty()).then(|| median_sorted(&v))
    } else {
        None
    };

    Features {
        stitches: pens.len() as u64,
        zero_length: zero_length as u64,
        length,
        reversal_rate,
        turn_median,
        angle: orientation.map(|o| o.0),
        angle_spread: orientation.map(|o| o.1),
        spacing,
        width,
        extent,
        extra: Map::new(),
    }
}

/// Lengths of the crossings of a zig-zag: runs of stitches that turn by less
/// than 25° from one to the next, measured from the first penetration to the
/// last.
fn crossing_lengths(pts: &[[f64; 2]]) -> Vec<f64> {
    let mut out = Vec::new();
    if pts.len() < 2 {
        return out;
    }
    let mut start = 0;
    for k in 1..pts.len() {
        let end_here = k + 1 == pts.len() || {
            let u = (pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]);
            let v = (pts[k + 1][0] - pts[k][0], pts[k + 1][1] - pts[k][1]);
            turn_angle(u, v) >= 25.0
        };
        if end_here {
            out.push(libm::hypot(
                pts[k][0] - pts[start][0],
                pts[k][1] - pts[start][1],
            ));
            start = k;
        }
    }
    out
}

/// Median of sorted values (mean of the two middle ones for an even count).
fn median_sorted(v: &[f64]) -> f64 {
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Turning angle between two stitches, 0–180 degrees.
fn turn_angle(a: (f64, f64), b: (f64, f64)) -> f64 {
    let cross = a.0 * b.1 - a.1 * b.0;
    let dot = a.0 * b.0 + a.1 * b.1;
    libm::atan2(libm::fabs(cross), dot).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::{median_sorted, turn_angle};

    #[test]
    fn angles() {
        assert_eq!(turn_angle((1.0, 0.0), (1.0, 0.0)), 0.0);
        assert_eq!(turn_angle((1.0, 0.0), (-1.0, 0.0)), 180.0);
        assert!((turn_angle((1.0, 0.0), (0.0, -2.0)) - 90.0).abs() < 1e-12);
    }

    #[test]
    fn medians() {
        assert_eq!(median_sorted(&[0.0, 180.0]), 90.0);
        assert_eq!(median_sorted(&[0.0, 0.0, 180.0]), 0.0);
    }
}
