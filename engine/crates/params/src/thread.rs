//! The last check of every object (M5): what its parameters would sew against
//! what the original sewed there. The thread follows from outline, spacing and
//! width: a wrong type or a wrong spacing shows as too much of it or too
//! little, with no need of the reference engine.

use nsd_rec_model::{Object, Point, Range, Stitches};
use nsd_rec_shape::geom;

use crate::sides::sampled;
use crate::{penetrations, Cfg};

const PIECE: usize = 12;

/// What the check says of an object.
pub(crate) enum Verdict {
    /// How far the two threads are, as a ratio over 1.
    Good(f64),
    /// Over `threadDoubt`.
    Doubt(String, f64),
    /// Over `threadManual`, or a satin no satin can be.
    Manual(&'static str, String, f64),
}

/// The thread (mm) the parameters of `o` ask for; none for a `manual`.
pub(crate) fn estimate(o: &Object) -> Option<f64> {
    let num = |k: &str| o.stitch.get(k).and_then(serde_json::Value::as_f64);
    let paths: Vec<Vec<Point>> = (o.paths.iter())
        .filter(|p| p.nodes.len() > 1)
        .map(|p| sampled(p, PIECE))
        .collect();
    let first = paths.first()?;
    match o.stitch.get("type")?.as_str()? {
        // A line of teeth has rows of its own.
        "satin" if paths.len() == 1 => {
            let plain = o.stitch.get("method").is_none();
            plain.then_some(())?;
            Some(2.0 * geom::length(first) * num("width")? / num("spacing")?)
        }
        "satin" if first.len() == paths[1].len() => {
            // Row by row: the spacing is across the rows, on the longer rail.
            let (a, b) = (first, &paths[1]);
            let row = |i: usize| [b[i][0] - a[i][0], b[i][1] - a[i][1]];
            let mut all = 0.0;
            for i in 1..a.len() {
                let (p, q) = (row(i - 1), row(i));
                let way = [p[0] + q[0], p[1] + q[1]];
                let size = geom::dist(way, [0.0, 0.0]);
                if size < 1e-9 {
                    continue;
                }
                let on = |r: &[Point]| {
                    let s = [r[i][0] - r[i - 1][0], r[i][1] - r[i - 1][1]];
                    (way[0] * s[1] - way[1] * s[0]).abs() / size
                };
                let wide = 0.5 * (geom::dist(p, [0.0; 2]) + geom::dist(q, [0.0; 2]));
                all += wide * on(a).max(on(b));
            }
            Some(2.0 * all / num("spacing")?)
        }
        "fill" => {
            let areas: Vec<f64> = paths.iter().map(|p| area(p)).collect();
            let outer = areas.iter().copied().fold(0.0, f64::max);
            let inside = 2.0 * outer - areas.iter().sum::<f64>();
            Some(inside.max(0.0) / num("rowSpacing")?)
        }
        "running" => {
            let long: f64 = paths.iter().map(|p| geom::length(p)).sum();
            let repeats = num("repeats").unwrap_or(1.0).max(1.0);
            Some(long * repeats * (num("beanRepeats").unwrap_or(0.0) + 1.0))
        }
        _ => None,
    }
}

fn area(p: &[Point]) -> f64 {
    let next = p.iter().cycle().skip(1);
    let twice: f64 = (p.iter().zip(next))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    0.5 * twice.abs()
}

/// The thread (mm) of the original in the records `own` of `o`.
fn sewn(st: &Stitches, o: &Object, own: &[Range]) -> f64 {
    let mut all = 0.0;
    for r in own {
        let p = penetrations(st, *r);
        all += geom::length(&p);
        // A line begins at the hole before its first stitch.
        if o.stitch["type"] == "running" && r.0 > 0 {
            if let (Some(a), Some(b)) =
                (penetrations(st, Range(r.0 - 1, r.0 - 1)).first(), p.first())
            {
                let on = |p: &nsd_rec_model::SubPath| {
                    p.nodes.len() > 1 && geom::point_polyline(*a, &sampled(p, PIECE)).0 <= 0.3
                };
                if o.paths.iter().any(on) {
                    all += geom::dist(*a, *b);
                }
            }
        }
    }
    all
}

/// The check of `o`, sewn by the original in `own`.
pub(crate) fn check(st: &Stitches, c: &Cfg, o: &Object, own: &[Range]) -> Verdict {
    let num = |k: &str| o.stitch.get(k).and_then(serde_json::Value::as_f64);
    if o.stitch["type"] == "satin" {
        let wide = num("width").unwrap_or_else(|| width(o));
        let apart = num("spacing").unwrap_or(0.0);
        let line = o.stitch.contains_key("method");
        if !line && (apart > c.satin_limits[0] || wide > c.satin_limits[1]) {
            let text = format!(
                "Non può essere un satin: passo {apart:.2} mm (massimo {}), larghezza {wide:.1} \
                 mm (massimo {}); i punti restano come sono",
                c.satin_limits[0], c.satin_limits[1]
            );
            return Verdict::Manual(crate::SATIN_LIMITS, text, c.thread_manual);
        }
    }
    let Some(asked) = estimate(o) else {
        return Verdict::Good(1.0);
    };
    let real = sewn(st, o, own);
    let ratio = (asked / real.max(1e-6)).max(real / asked.max(1e-6));
    if std::env::var_os("DBGT").is_some() {
        eprintln!(
            "DBGT {} {} {asked:.1} {real:.1} {ratio:.2}",
            own[0].0, o.stitch["type"]
        );
    }
    // A few stitches more or less say nothing.
    if ratio <= c.thread_doubt || (asked - real).abs() <= c.thread_slack {
        return Verdict::Good(ratio.min(c.thread_doubt));
    }
    let text = format!(
        "Il filo non torna: {:.2} m con questi parametri, {:.2} m nell'originale",
        asked / 1000.0,
        real / 1000.0
    );
    if ratio <= c.thread_manual {
        Verdict::Doubt(text, ratio)
    } else {
        let text = text + "; i punti restano come sono";
        Verdict::Manual(crate::THREAD, text, ratio)
    }
}

/// The width most of a satin has, mm.
fn width(o: &Object) -> f64 {
    if o.paths.len() != 2 || o.paths.iter().any(|p| p.nodes.len() < 2) {
        return 0.0;
    }
    let (a, b) = (sampled(&o.paths[0], PIECE), sampled(&o.paths[1], PIECE));
    let wide: Vec<f64> = a.iter().zip(&b).map(|(a, b)| geom::dist(*a, *b)).collect();
    geom::median(&wide).unwrap_or(0.0)
}

/// The confidence of an object with `base` from its type: down to `accept`
/// at the ratio where doubt begins, under it beyond.
pub(crate) fn confidence(c: &Cfg, base: f64, ratio: f64) -> f64 {
    let low = c.accept.min(base);
    let x = if ratio <= c.thread_doubt {
        base - (base - low) * (ratio - 1.0) / (c.thread_doubt - 1.0).max(1e-9)
    } else {
        low * c.thread_doubt / ratio
    };
    (x * 100.0).round() / 100.0
}
