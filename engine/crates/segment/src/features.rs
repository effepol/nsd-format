//! Measurements of a layer (segments.schema.json `$defs/features`).
//!
//! - `stitches`: penetrations in the layer;
//! - `zeroLength`: penetrations at the same position as the record before
//!   them (anchors after a jump, repeated points);
//! - the other measurements use the stitches between consecutive
//!   penetrations of the layer, without those of length 0.
//!
//! `angle`, `angleSpread`, `spacing` and `width` describe rows and satin
//! stitches: they arrive with the classification of M3.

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

    Features {
        stitches: pens.len() as u64,
        zero_length: zero_length as u64,
        length,
        reversal_rate,
        turn_median,
        angle: None,
        angle_spread: None,
        spacing: None,
        width: None,
        extent,
        extra: Map::new(),
    }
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
