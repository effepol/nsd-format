//! Tie recognition (CONTRATTO.md §2.6, table «Fermature»).
//!
//! - `halfStitch` and `backForth` from their profile: penetrations aligned
//!   with the first stitch of the path, 0 · ½ · 1 · ½ · 0 of a length `E`.
//!   The two have the same shape; the reference engine makes the half stitch
//!   as long as the first stitch, limited to 0.5–1.5 mm **[D]**. If `E` is
//!   that length, it is a half stitch; otherwise a back-and-forth with
//!   `length` = E / 2, which the reference engine reproduces exactly.
//! - The 7 figures by comparison with normalised reference shapes
//!   ([`FIGURES`]): position (anchor at 0), rotation (along the first stitch
//!   of the path), scale (least squares). Mean distance relative to the size
//!   of the figure, under `classify.tie.shapeMatch`.
//!
//! An end tie is the start tie of the reversed path, sewn backwards **[D]**:
//! its penetrations, read from the end and turned so that the path runs
//! along +x, are a start tie (the return to the anchor may be missing).

use nsd_rec_model::Point;

/// The reference shapes of the figure locks at 100 %, start tie, path along
/// +x from the anchor at 0,0, y down; first and last point are the anchor.
///
/// Measured on DST files written by NOVAstitch Designer (`novastitch convert`,
/// pre-release cli-v0.5.0) with `machine.lockScale` 400, divided by 4: facts
/// about its output, no code (brief M3, §3).
pub const FIGURES: [(&str, &[Point]); 7] = [
    (
        "arrow",
        &[
            [0.0, 0.0],
            [0.0, -0.1],
            [1.0, 0.1],
            [0.375, 0.5],
            [0.375, -0.5],
            [1.0, -0.1],
            [0.0, 0.0],
        ],
    ),
    (
        "bowtie",
        &[
            [0.0, 0.0],
            [0.975, 0.4],
            [0.025, -0.3],
            [1.025, -0.15],
            [0.0, 0.0],
        ],
    ),
    (
        "cross",
        &[
            [0.0, 0.0],
            [0.7, -0.7],
            [-0.7, 0.7],
            [0.0, 0.0],
            [-0.7, -0.7],
            [0.7, 0.7],
            [0.0, 0.0],
        ],
    ),
    (
        "star",
        &[
            [0.0, 0.0],
            [0.2, 0.675],
            [-0.275, -0.675],
            [-0.325, 0.575],
            [0.275, -0.5],
            [-0.675, 0.0],
            [0.0, 0.0],
        ],
    ),
    (
        "simple",
        &[
            [0.0, 0.0],
            [0.0, 0.025],
            [0.8, -0.1],
            [1.5, 0.0],
            [0.0, 0.0],
        ],
    ),
    (
        "triangle",
        &[
            [0.0, 0.0],
            [0.2, 0.375],
            [0.525, -0.375],
            [0.775, 0.325],
            [0.0, 0.0],
        ],
    ),
    (
        "zigzag",
        &[
            [0.0, 0.0],
            [2.8, -0.25],
            [2.225, 0.175],
            [1.55, -0.2],
            [0.95, 0.225],
            [0.0, 0.0],
        ],
    ),
];

/// Half-stitch length limits of the reference engine (mm) **[D]**.
pub const HALF_STITCH_MIN: f64 = 0.5;
pub const HALF_STITCH_MAX: f64 = 1.5;

/// A recognised tie.
#[derive(Debug, Clone, PartialEq)]
pub struct TieMatch {
    pub style: &'static str,
    /// Penetrations of the tie, counted from the end of the run where it is
    /// (anchor included).
    pub count: usize,
    /// Figures: size in % of the reference.
    pub scale: Option<f64>,
    /// halfStitch / backForth: `length` (mm); for halfStitch the whole
    /// length, for backForth the step `a`.
    pub length: Option<f64>,
    /// 0–1.
    pub confidence: f64,
    /// Approximation code and text, if any.
    pub approximation: Option<(&'static str, String)>,
}

/// Configuration used here (`classify.tie`).
#[derive(Debug, Clone, Copy)]
pub struct TieConfig {
    pub max_amplitude: f64,
    pub return_tolerance: f64,
    pub shape_match: f64,
    /// Every point of a halfStitch / backForth profile within this (mm) of
    /// the path.
    pub profile_tolerance: f64,
    /// A half stitch is as long as the reference engine makes it within
    /// this (mm): otherwise it is a back-and-forth.
    pub length_tolerance: f64,
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn norm(a: Point) -> f64 {
    libm::hypot(a[0], a[1])
}

/// Points without consecutive repetitions.
fn dedup(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().is_none_or(|q| norm(sub(*p, *q)) > 1e-9) {
            out.push(*p);
        }
    }
    out
}

/// `pts` in the frame of the anchor `o` with `dir` along +x.
fn to_frame(pts: &[Point], o: Point, dir: Point) -> Vec<Point> {
    let n = norm(dir);
    let (c, s) = if n > 0.0 {
        (dir[0] / n, dir[1] / n)
    } else {
        (1.0, 0.0)
    };
    pts.iter()
        .map(|p| {
            let d = sub(*p, o);
            [d[0] * c + d[1] * s, -d[0] * s + d[1] * c]
        })
        .collect()
}

/// Scale and mean relative distance of `q` against `t` (same length).
fn fit_figure(q: &[Point], t: &[Point]) -> (f64, f64) {
    let (mut num, mut den) = (0.0, 0.0);
    for (a, b) in q.iter().zip(t) {
        num += a[0] * b[0] + a[1] * b[1];
        den += b[0] * b[0] + b[1] * b[1];
    }
    if den <= 0.0 {
        return (0.0, f64::INFINITY);
    }
    let s = num / den;
    if s <= 0.0 {
        return (s, f64::INFINITY);
    }
    let size = t.iter().map(|p| norm(*p)).fold(0.0, f64::max) * s;
    let mean = q
        .iter()
        .zip(t)
        .map(|(a, b)| norm(sub(*a, [b[0] * s, b[1] * s])))
        .sum::<f64>()
        / q.len() as f64;
    (s, mean / size.max(1e-9))
}

/// The best figure for the tie points `q` (anchor first, frame of the path).
/// The return to the anchor may be missing; mirrored figures count.
fn best_figure(q: &[Point]) -> Option<(&'static str, f64, f64)> {
    let mut best: Option<(&'static str, f64, f64)> = None;
    for (name, t) in FIGURES {
        let t = dedup(t);
        // The anchor may be missing at either end (an end tie written
        // backwards does not always come back to it).
        let variants = [t.clone(), t[1..].to_vec(), t[..t.len() - 1].to_vec()];
        for v in variants {
            if v.len() != q.len() {
                continue;
            }
            for mirror in [false, true] {
                let tv: Vec<Point> = if mirror {
                    v.iter().map(|p| [p[0], -p[1]]).collect()
                } else {
                    v.clone()
                };
                let (s, d) = fit_figure(q, &tv);
                if best.is_none_or(|b| d < b.2) {
                    best = Some((name, s, d));
                }
            }
        }
    }
    best
}

/// A half stitch / back and forth profile: aligned with the path (every
/// point within `profile_tolerance` of the x axis), from the anchor out to
/// `E` and back, not beyond it, starting and ending at the anchor. Returns
/// `E`.
fn profile(q: &[Point], cfg: &TieConfig) -> Option<f64> {
    if q.len() < 3 {
        return None;
    }
    if q.iter().any(|p| p[1].abs() > cfg.profile_tolerance) {
        return None;
    }
    let far = q.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let back = q.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    if far <= cfg.profile_tolerance || back < -cfg.profile_tolerance {
        return None;
    }
    if norm(q[0]) > cfg.return_tolerance || norm(q[q.len() - 1]) > cfg.return_tolerance {
        return None;
    }
    Some(far)
}

/// Two penetrations in the same hole (mm).
const SAME_HOLE: f64 = 0.05;

/// Under this a stitch on the grid of the DST may be 20° or more off (mm).
const TINY_STITCH: f64 = 0.35;

/// Recognises a tie at an end of a run.
///
/// `pts`: the penetrations of the run, read **from that end** (for an end
/// tie: reversed); `first_stitch`: the length of the first stitch of the
/// path the reference engine would see. Tries every length a tie can have
/// and keeps the best match; `None` if nothing is a tie.
pub fn recognise(pts: &[Point], max_count: usize, cfg: &TieConfig) -> Option<TieMatch> {
    let mut best: Option<TieMatch> = None;
    let consider = |m: TieMatch, best: &mut Option<TieMatch>| {
        if m.confidence <= 0.0 {
            return;
        }
        let better = match best {
            None => true,
            Some(b) => {
                m.confidence > b.confidence + 1e-12
                    || ((m.confidence - b.confidence).abs() <= 1e-12 && m.count > b.count)
            }
        };
        if better {
            *best = Some(m);
        }
    };
    let n = pts.len();
    for count in 3..=max_count.min(n.saturating_sub(2)) {
        let tie = &pts[..count];
        // The anchor is where the path goes on: the last point of the tie.
        // Direction of the path: from there to the first penetration that is
        // not on it.
        let anchor = tie[count - 1];
        let Some(next) = pts[count..].iter().find(|p| norm(sub(**p, anchor)) > 1e-9) else {
            continue;
        };
        let dir = sub(*next, anchor);
        let first_stitch = norm(dir);
        // A first stitch of two or three steps of the DST has no direction of
        // its own: the tie says it, if it goes about the same way (the last
        // rows of a tatami in a corner).
        let far = (tie.iter())
            .map(|p| sub(*p, anchor))
            .fold(
                [0.0, 0.0],
                |a: Point, b| if norm(b) > norm(a) { b } else { a },
            );
        let cos = (far[0] * dir[0] + far[1] * dir[1]) / (norm(far) * first_stitch).max(1e-9);
        let dir = if first_stitch < TINY_STITCH && cos > 0.82 {
            far
        } else {
            dir
        };
        let q = dedup(&to_frame(tie, anchor, dir));
        if q.len() < 3 {
            continue;
        }
        let amplitude = q.iter().map(|p| norm(*p)).fold(0.0, f64::max);
        let profile_e = profile(&q, cfg);
        // A regular profile: 0 · ½ · 1 · ½ · 0.
        if let Some(e) = profile_e.filter(|e| regular(&q, *e, cfg)) {
            let expected = first_stitch.clamp(HALF_STITCH_MIN, HALF_STITCH_MAX);
            let conf_size = trapezoid_down(e, cfg.max_amplitude, 2.0 * cfg.max_amplitude);
            // The first stitch may be a stitch of the original cut in two: the
            // half stitch is as long as the two together (a spiral).
            let whole = pts[count..]
                .windows(2)
                .find(|w| w[0] == *next && first_stitch < HALF_STITCH_MIN)
                .map(|w| norm(sub(w[1], anchor)));
            let as_long = |x: f64| (e - x).abs() <= cfg.length_tolerance;
            let m = if as_long(expected) || whole.is_some_and(as_long) {
                TieMatch {
                    style: "halfStitch",
                    count,
                    scale: None,
                    length: Some(e),
                    confidence: 0.95 * conf_size,
                    approximation: None,
                }
            } else {
                TieMatch {
                    style: "backForth",
                    count,
                    scale: None,
                    length: Some(e / 2.0),
                    confidence: 0.9 * conf_size,
                    approximation: None,
                }
            };
            consider(m, &mut best);
            continue;
        }
        // Out and back over the same holes to one that the path uses right
        // after: a half stitch, even where the path leaves another way (the
        // first rows of a tatami in a corner).
        if let [p0, p1, p2, p3, p4] = tie {
            let same = |a: Point, b: Point| norm(sub(a, b)) <= SAME_HOLE;
            let half = [(p0[0] + p2[0]) / 2.0, (p0[1] + p2[1]) / 2.0];
            let e = norm(sub(*p2, *p0));
            if same(*p0, *p4)
                && same(*p1, *p3)
                && norm(sub(*p1, half)) <= cfg.length_tolerance
                && (HALF_STITCH_MIN - cfg.length_tolerance..=HALF_STITCH_MAX).contains(&e)
                && pts[count..].iter().take(6).any(|p| same(*p, *p2))
            {
                consider(
                    TieMatch {
                        style: "halfStitch",
                        count,
                        scale: None,
                        length: Some(e),
                        confidence: 0.9,
                        approximation: None,
                    },
                    &mut best,
                );
                continue;
            }
        }
        // Back and forth on one line that is not the path (in place, or
        // across it), at least twice and small: no figure has all its points
        // on a line, so this is an irregular back and forth, not the nearest
        // figure.
        // The way the path goes on, seen from farther away (at least 1 mm):
        // the first stitch after an in-place tie may still be on its line.
        let far_dir = pts[count..]
            .iter()
            .find(|p| norm(sub(**p, anchor)) >= 1.0)
            .map_or(dir, |p| sub(*p, anchor));
        let q_far = dedup(&to_frame(tie, anchor, far_dir));
        if let Some(extent) =
            on_a_line(&q_far, cfg).filter(|e| q_far.len() >= 4 && *e <= 2.0 * cfg.max_amplitude)
        {
            let conf_size =
                trapezoid_down(extent, 2.0 * cfg.max_amplitude, 3.0 * cfg.max_amplitude);
            consider(
                TieMatch {
                    style: "backForth",
                    count,
                    scale: None,
                    length: Some(extent / 2.0),
                    confidence: 0.7 * conf_size,
                    approximation: Some((
                        "tie.irregular",
                        format!(
                            "Fermatura avanti e indietro su una linea fuori dal percorso \
                             ({} punti, {:.2} mm): tradotta come avanti e indietro",
                            q_far.len(),
                            extent
                        ),
                    )),
                },
                &mut best,
            );
            continue;
        }
        // Figures.
        if let Some((name, s, d)) = best_figure(&q) {
            if d <= cfg.shape_match && s > 0.0 {
                // The figures are larger than a half stitch (the zig-zag lock
                // is 2.8 mm at 100 %): up to three times `maxAmplitude`.
                let conf_size =
                    trapezoid_down(amplitude, 3.0 * cfg.max_amplitude, 4.0 * cfg.max_amplitude);
                let confidence = (1.0 - d).clamp(0.0, 1.0) * conf_size;
                let approximation = (d > cfg.shape_match / 2.0).then(|| {
                    (
                        "tie.nearestShape",
                        format!(
                            "Fermatura vicina alla figura «{name}» (distanza {:.2}): \
                             rigenerata con quella figura",
                            d
                        ),
                    )
                });
                consider(
                    TieMatch {
                        style: name,
                        count,
                        scale: Some(s * 100.0),
                        length: None,
                        confidence,
                        approximation,
                    },
                    &mut best,
                );
                continue;
            }
        }
        // Back and forth along the path, irregular (e.g. «three small
        // stitches»): the nearest of halfStitch and backForth.
        if let Some(e) = profile_e {
            let expected = first_stitch.clamp(HALF_STITCH_MIN, HALF_STITCH_MAX);
            let half = (e - expected).abs() <= cfg.length_tolerance;
            let conf_size = trapezoid_down(e, cfg.max_amplitude, 2.0 * cfg.max_amplitude);
            consider(
                TieMatch {
                    style: if half { "halfStitch" } else { "backForth" },
                    count,
                    scale: None,
                    length: Some(if half { e } else { e / 2.0 }),
                    confidence: 0.5 * conf_size,
                    approximation: Some((
                        "tie.irregular",
                        format!(
                            "Fermatura avanti e indietro irregolare ({} punti, {:.2} mm): \
                             tradotta nello stile più vicino",
                            q.len(),
                            e
                        ),
                    )),
                },
                &mut best,
            );
        }
    }
    best
}

/// All the points of the tie (in the frame of the path) on one line turned
/// away from the path: the
/// largest distance from the line through the anchor and the farthest point
/// is within `profileTolerance` of the extent (at least 0.1 mm, a step of the
/// DST). Returns the extent.
fn on_a_line(q: &[Point], cfg: &TieConfig) -> Option<f64> {
    let far = q
        .iter()
        .copied()
        .max_by(|a, b| norm(*a).total_cmp(&norm(*b)))?;
    let extent = norm(far);
    if extent < 1e-9 {
        return None;
    }
    let d = [far[0] / extent, far[1] / extent];
    let off = q
        .iter()
        .map(|p| (p[0] * d[1] - p[1] * d[0]).abs())
        .fold(0.0, f64::max);
    // Along the path it is a profile or the figure «simple»: only a line
    // turned away from the path (more than 20°) counts here.
    let across = d[1].abs() > libm::sin(20f64.to_radians());
    (across && off <= (cfg.profile_tolerance * extent).max(0.1)).then_some(extent)
}

/// The profile 0 · ½ · 1 · ½ · 0 of length `e`: five points, the middle ones
/// at half the length.
fn regular(q: &[Point], e: f64, cfg: &TieConfig) -> bool {
    q.len() == 5
        && (q[1][0] - e / 2.0).abs() <= cfg.length_tolerance
        && (q[3][0] - e / 2.0).abs() <= cfg.length_tolerance
        && (q[2][0] - e).abs() <= cfg.length_tolerance
}

/// 1 up to `full`, falling to 0 at `zero`.
pub fn trapezoid_down(x: f64, full: f64, zero: f64) -> f64 {
    if x <= full {
        1.0
    } else if x >= zero || zero <= full {
        0.0
    } else {
        (zero - x) / (zero - full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: TieConfig = TieConfig {
        max_amplitude: 1.5,
        return_tolerance: 0.3,
        shape_match: 0.35,
        profile_tolerance: 0.15,
        length_tolerance: 0.08,
    };

    fn with_path(tie: &[Point]) -> Vec<Point> {
        let mut v = tie.to_vec();
        for k in 1..6 {
            v.push([k as f64 * 2.5, 0.0]);
        }
        v
    }

    #[test]
    fn half_stitch() {
        let p = with_path(&[[0.0, 0.0], [0.8, 0.0], [1.5, 0.0], [0.8, 0.0], [0.0, 0.0]]);
        let m = recognise(&p, 8, &CFG).unwrap();
        assert_eq!((m.style, m.count), ("halfStitch", 5));
        let p = with_path(&[[0.0, 0.0], [0.7, 0.0], [1.4, 0.0], [0.7, 0.0], [0.0, 0.0]]);
        let m = recognise(&p, 8, &CFG).unwrap();
        assert_eq!(m.style, "backForth");
        assert!((m.length.unwrap() - 0.7).abs() < 1e-9);
    }

    #[test]
    fn figures_turned_and_scaled() {
        for (name, t) in FIGURES {
            let (c, s) = (libm::cos(0.5), libm::sin(0.5));
            let pts: Vec<Point> = t
                .iter()
                .map(|p| [1.5 * (p[0] * c - p[1] * s), 1.5 * (p[0] * s + p[1] * c)])
                .chain((1..6).map(|k| [k as f64 * 2.5 * c, k as f64 * 2.5 * s]))
                .collect();
            let m = recognise(&pts, 9, &CFG).unwrap();
            assert_eq!(m.style, name);
            assert!((m.scale.unwrap() - 150.0).abs() < 1.0, "{name} {m:?}");
        }
    }
}
