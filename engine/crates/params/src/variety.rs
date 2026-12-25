//! The variety of a tatami or of a split satin (CONTRATTO.md §2.5, D9; M5,
//! step 2): where the needle falls inside the rows. The editor lays the inner
//! penetrations on one lattice: stitch lengths in turn along the row, every
//! row shifted by a share of their sum. What repeats is written as a pattern,
//! what has no order as a range, and what is not sure not at all.
//!
//! After the order, because a satin counts from the rail it begins on.

use nsd_rec_model::{Approximation, Object, Point, Stitches};
use nsd_rec_shape::geom::{self, dist, point_polyline};
use serde_json::{json, Map, Value};

use crate::special::own_points;
use crate::{sides, step, Cfg};

/// Lengths of a sequence and rows of a pattern looked for, at most.
const LENGTHS: usize = 4;
const ROWS: usize = 8;

/// A row: where its penetrations are along it, mm, the two at its ends too.
type Row = Vec<f64>;

/// How the inner penetrations of the rows lie.
#[derive(Debug, Clone, PartialEq)]
enum Lengths {
    /// In turn along the row.
    Pattern(Vec<f64>),
    /// No order: between the two.
    Range([f64; 2]),
}

#[derive(Debug, Clone, PartialEq)]
enum Offsets {
    /// Even steps, back in line every so many rows.
    Staggers(usize),
    /// Shares of the sequence, in turn.
    Pattern(Vec<f64>),
    Range([f64; 2]),
}

#[derive(Debug, Clone, PartialEq)]
struct Found {
    lengths: Lengths,
    offsets: Option<Offsets>,
}

fn median(v: &[f64]) -> f64 {
    geom::median(v).unwrap_or(0.0)
}

/// From one place to another on a circle of length `sum`, the short way.
fn round(d: f64, sum: f64) -> f64 {
    let d = d.rem_euclid(sum);
    if d > sum / 2.0 {
        d - sum
    } else {
        d
    }
}

/// The mean place on a circle of length `sum`.
fn mean_place(v: &[f64], sum: f64) -> f64 {
    let k = 2.0 * core::f64::consts::PI / sum;
    let (s, c) = v.iter().fold((0.0, 0.0), |(s, c), x| {
        (s + libm::sin(k * x), c + libm::cos(k * x))
    });
    (libm::atan2(s, c) / k).rem_euclid(sum)
}

/// The sequence of lengths that goes on along the rows, if any: the shortest
/// that repeats in `share` of the places.
fn sequence(rows: &[Row], near: f64, share: f64) -> Option<Vec<f64>> {
    let inner: Vec<Vec<f64>> = (rows.iter())
        .filter(|r| r.len() > 3)
        .map(|r| r[1..r.len() - 1].windows(2).map(|w| w[1] - w[0]).collect())
        .collect();
    let all: Vec<f64> = inner.iter().flatten().copied().collect();
    if all.len() < 20 {
        return None;
    }
    let m = median(&all);
    let one = all.iter().filter(|l| (*l - m).abs() <= near).count();
    if one as f64 >= share * all.len() as f64 {
        let on: Vec<f64> = (all.iter().copied())
            .filter(|l| (l - m).abs() <= near)
            .collect();
        return Some(vec![on.iter().sum::<f64>() / on.len() as f64]);
    }
    for p in 2..=LENGTHS {
        let (mut n, mut same) = (0usize, 0usize);
        for r in &inner {
            for w in r.windows(p + 1) {
                n += 1;
                same += usize::from((w[p] - w[0]).abs() <= 1.5 * near);
            }
        }
        if n < 20 || (same as f64) < share * n as f64 {
            continue;
        }
        // The longest first; every row says it again from its own place.
        let guide = inner.iter().max_by_key(|r| r.len())?;
        let mut turn: Vec<Vec<f64>> = vec![Vec::new(); p];
        for r in inner.iter().filter(|r| r.len() >= p) {
            let off = |s: usize| -> f64 {
                (r.iter().enumerate())
                    .map(|(i, l)| (l - guide[(i + s) % p]).abs())
                    .sum()
            };
            let s = (0..p).min_by(|a, b| off(*a).total_cmp(&off(*b)))?;
            for (i, l) in r.iter().enumerate() {
                turn[(i + s) % p].push(*l);
            }
        }
        // The mean: on the grid of the DST the median of 2 mm aslant is 1.98,
        // and over a long row that is off the lattice.
        let mut out: Vec<f64> = (turn.iter())
            .map(|v| {
                let m = median(v);
                let on: Vec<f64> = (v.iter().copied())
                    .filter(|l| (l - m).abs() <= 1.5 * near)
                    .collect();
                on.iter().sum::<f64>() / on.len().max(1) as f64
            })
            .collect();
        let first = (0..p).fold(0, |m, i| if out[i] > out[m] + 0.05 { i } else { m });
        out.rotate_left(first);
        return Some(out);
    }
    None
}

/// The passes of a satin that all split at the same places from the rail they
/// begin on, whatever the width: the pieces from that rail. The last one is
/// cut by the other rail, so it says only that its length is no shorter.
fn in_phase(rows: &[Row], near: f64, share: f64) -> Option<Vec<f64>> {
    let split: Vec<&Row> = rows.iter().filter(|r| r.len() > 2).collect();
    let longest = split.iter().map(|r| r.len()).max()?;
    let mut at = vec![0.0];
    for k in 1..longest - 1 {
        let v: Vec<f64> = (split.iter())
            .filter(|r| r.len() > k + 1)
            .map(|r| r[k])
            .collect();
        // A place few passes reach says little.
        if v.len() < 6 {
            break;
        }
        at.push(median(&v));
    }
    let on = |r: &&&Row| {
        (r[1..r.len() - 1].iter().zip(&at[1..])).all(|(x, a)| (x - a).abs() <= 1.5 * near)
    };
    if (split.iter().filter(on).count() as f64) < share * split.len() as f64 {
        return None;
    }
    let mut l: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
    let k = at.len() - 1;
    let end: Vec<f64> = (split.iter())
        .filter(|r| r.len() == k + 2)
        .map(|r| r[k + 1] - at[k])
        .collect();
    let last = end.iter().copied().fold(0.0, f64::max);
    // The shortest sequence that goes on as they do.
    let fits = |p: usize| {
        (p..l.len()).all(|i| (l[i] - l[i - p]).abs() <= 1.5 * near)
            && last <= l[l.len() % p] + 2.0 * near
    };
    match (1..=l.len()).find(|p| fits(*p)) {
        Some(p) => l.truncate(p),
        None => l.push(last),
    }
    Some(l)
}

/// Where the sequence begins in a row (0 to its sum), if the inner
/// penetrations lie on it.
fn place(row: &Row, lengths: &[f64], near: f64) -> Option<f64> {
    let sum: f64 = lengths.iter().sum();
    let mut at = vec![0.0];
    for l in &lengths[..lengths.len() - 1] {
        at.push(at[at.len() - 1] + l);
    }
    let inner = &row[1..row.len() - 1];
    let first = *inner.first()?;
    let mut best: Option<(f64, f64)> = None;
    for a in &at {
        let from = first - a;
        // Every penetration on the lattice; and the places it says.
        let mut says = Vec::new();
        let mut worst: f64 = 0.0;
        for x in inner {
            let (d, b) = (at.iter().map(|b| (round(x - b - from, sum), *b)))
                .min_by(|p, q| p.0.abs().total_cmp(&q.0.abs()))?;
            worst = worst.max(d.abs());
            says.push(x - b);
        }
        // None missing between the first and the last.
        let mut full = true;
        for w in inner.windows(2) {
            let l = w[1] - w[0];
            full &= lengths.iter().any(|x| (x - l).abs() <= 2.0 * near);
        }
        if full && worst <= 1.5 * near && best.is_none_or(|b| worst < b.0) {
            best = Some((worst, mean_place(&says, sum)));
        }
    }
    best.map(|b| b.1)
}

/// How the rows are shifted. `zero`: the sequence counts from the edge the
/// rows are measured from (a satin); otherwise only the steps say something.
fn shifts(places: &[Option<f64>], sum: f64, zero: bool, near: f64, share: f64) -> Option<Offsets> {
    let known = places.iter().flatten().count();
    if known < 12 {
        return None;
    }
    let mut most: f64 = 0.0;
    for n in 1..=ROWS {
        let (mut all, mut same) = (0usize, 0usize);
        for (a, b) in places.iter().zip(places.iter().skip(n)) {
            if let (Some(a), Some(b)) = (a, b) {
                all += 1;
                same += usize::from(round(b - a, sum).abs() <= 1.5 * near);
            }
        }
        if all < 8 {
            break;
        }
        let part = same as f64 / all as f64;
        most = most.max(part);
        if part < share {
            continue;
        }
        let of: Vec<f64> = (0..n)
            .map(|k| {
                let v: Vec<f64> = places
                    .iter()
                    .skip(k)
                    .step_by(n)
                    .flatten()
                    .copied()
                    .collect();
                mean_place(&v, sum)
            })
            .collect();
        // Rows one after the other with a hole in the count do not say it.
        let fits = (places.iter().enumerate())
            .filter_map(|(i, p)| p.map(|p| round(p - of[i % n], sum).abs() <= 1.5 * near));
        let (all, on) = fits.fold((0, 0), |(a, o), f| (a + 1, o + usize::from(f)));
        let steady = on as f64 >= share * f64::from(all);
        // Even steps, one way or the other: the plain stagger.
        let even = |s: f64| {
            (0..n).all(|k| {
                let want = of[0] + s * k as f64 * sum / n as f64;
                round(of[k] - want, sum).abs() <= 1.5 * near
            })
        };
        if n > 1 && steady && (even(1.0) || even(-1.0)) {
            return Some(Offsets::Staggers(n));
        }
        if n > 1 && !steady {
            // They come back after `n`, but not all along: no pattern.
            return None;
        }
        let base = if zero { 0.0 } else { of[0] };
        let shares = |k: usize| {
            let v = step((of[k] - base).rem_euclid(sum) / sum, 0.01);
            if v >= 0.995 {
                0.0
            } else {
                v
            }
        };
        // All on the places of a plain stagger of fewer rows: that stagger, with
        // some row lost in the count (604, three rows read as four).
        let plain = !zero
            && (2..n).any(|m| {
                (0..n).all(|k| {
                    let at = (of[k] - of[0]) * m as f64 / sum;
                    (at - at.round()).abs() * sum / m as f64 <= 1.5 * near
                })
            });
        if plain {
            return None;
        }
        return Some(Offsets::Pattern((0..n).map(shares).collect()));
    }
    // No repeat at any distance: by chance. Between the two ends of the
    // smallest arc that holds nine in ten.
    if most > 0.5 {
        return None;
    }
    let mut v: Vec<f64> = places.iter().flatten().map(|p| p / sum).collect();
    v.sort_by(f64::total_cmp);
    let (n, keep) = (v.len(), (v.len() * 9).div_ceil(10));
    let arc = (0..n)
        .map(|i| {
            let j = i + keep - 1;
            let end = v[j % n] + if j >= n { 1.0 } else { 0.0 };
            (end - v[i], v[i])
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    if arc.0 > 0.75 || !zero && arc.0 > 0.6 {
        return Some(Offsets::Range([0.0, 1.0]));
    }
    let from = if zero && arc.1 + arc.0 <= 1.0 {
        arc.1
    } else {
        0.0
    };
    Some(Offsets::Range([
        step(from, 0.05),
        step((from + arc.0).min(1.0), 0.05),
    ]))
}

/// The variety of rows in the order they were sewn.
fn variety(rows: &[Row], zero: bool, near: f64, share: f64) -> Option<Found> {
    if rows.iter().filter(|r| r.len() > 2).count() < 12 {
        return None;
    }
    if let Some(l) = zero.then(|| in_phase(rows, near, share)).flatten() {
        // With one length it must say that it counts from the edge, or the
        // rows are split in equal parts; a sequence always does.
        let offsets = (l.len() == 1).then(|| Offsets::Pattern(vec![0.0]));
        return (l.len() <= LENGTHS).then_some(Found {
            lengths: Lengths::Pattern(l),
            offsets,
        });
    }
    if let Some(lengths) = sequence(rows, near, share) {
        let sum: f64 = lengths.iter().sum();
        let places: Vec<Option<f64>> = (rows.iter()).map(|r| place(r, &lengths, near)).collect();
        let on = places.iter().flatten().count();
        let could = rows.iter().filter(|r| r.len() > 2).count();
        if (on as f64) < share * could as f64 {
            return None;
        }
        return Some(Found {
            offsets: shifts(&places, sum, zero, near, share),
            lengths: Lengths::Pattern(lengths),
        });
    }
    // Lengths with no order: many of them, far from one another. In a row not
    // much wider than a stitch a long one seldom falls whole, a short one often:
    // each counts as much as it was unlikely to (the stripes of 606, 4.9 mm
    // wide, lengths from 2.5 to 4.5).
    const SLACK: f64 = 0.5;
    let mut all: Vec<(f64, f64)> = (rows.iter())
        .filter(|r| r.len() > 3)
        .flat_map(|r| {
            let wide = r[r.len() - 1] - r[0];
            (r[1..r.len() - 1].windows(2)).map(move |w| {
                let long = w[1] - w[0];
                (long, wide / (wide - long).max(SLACK))
            })
        })
        .collect();
    if all.len() < 30 {
        return None;
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let whole: f64 = all.iter().map(|l| l.1).sum();
    // Around no length do half of them gather.
    let crowd = (0..all.len())
        .map(|i| {
            let near = all[i..].iter().take_while(|l| l.0 <= all[i].0 + 0.6);
            near.map(|l| l.1).sum::<f64>()
        })
        .fold(0.0, f64::max);
    if 2.0 * crowd >= whole {
        return None;
    }
    let at = |q: f64| all[((all.len() - 1) as f64 * q) as usize].0;
    Some(Found {
        lengths: Lengths::Range([step(at(0.02), 0.1), step(at(0.98), 0.1)]),
        offsets: None,
    })
}

/// The rows of a tatami along its own direction: as long as the needle goes on
/// the same way along it. (Not by the angle of every stitch: on the grid of
/// the DST a stitch of 2 mm may lean by 5°.)
fn fill_rows(st: &Stitches, o: &Object) -> Option<Vec<Row>> {
    let a = o.stitch.get("angle")?.as_f64()?.to_radians();
    // Up the screen is up in degrees, down in the coordinates.
    let u = [libm::cos(a), -libm::sin(a)];
    let p = nsd_rec_shape::moving(&own_points(st, o));
    let mut rows: Vec<Row> = Vec::new();
    let mut cur: Row = Vec::new();
    let mut way = 0.0;
    for w in p.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let along = d[0] * u[0] + d[1] * u[1];
        let across = (d[1] * u[0] - d[0] * u[1]).abs();
        let on = across <= 0.15_f64.max(0.03 * along.abs()) && along.abs() > 0.3;
        if !on || along * way < 0.0 {
            rows.push(std::mem::take(&mut cur));
            way = 0.0;
        }
        if on {
            let at = |q: Point| q[0] * u[0] + q[1] * u[1];
            if cur.is_empty() {
                cur.push(at(w[0]));
            }
            cur.push(at(w[1]));
            way = along;
        }
    }
    rows.push(cur);
    for r in &mut rows {
        r.sort_by(f64::total_cmp);
    }
    rows.retain(|r| r.len() > 1 && r[r.len() - 1] - r[0] > 2.0);
    Some(rows)
}

/// The passes of a satin, from the rail it begins on.
fn satin_rows(st: &Stitches, o: &Object) -> Option<(Vec<Row>, Vec<f64>)> {
    let [a, b] = &o.paths[..] else {
        return None;
    };
    let rails = [sides::sampled(a, 8), sides::sampled(b, 8)];
    let first = match o.start {
        Some(s) => usize::from(point_polyline(s, &rails[0]).0 > point_polyline(s, &rails[1]).0),
        None => 0,
    };
    let from = &rails[first];
    let pts = nsd_rec_shape::moving(&own_points(st, o));
    let mut rows = Vec::new();
    let mut wide = Vec::new();
    for c in geom::crossings(&pts) {
        let mut p: Vec<Point> = pts[c.first..=c.last].to_vec();
        if point_polyline(p[0], from).0 > point_polyline(p[p.len() - 1], from).0 {
            p.reverse();
        }
        let zero = p[0];
        rows.push(p.iter().map(|q| dist(*q, zero)).collect());
        wide.push(dist(zero, p[p.len() - 1]));
    }
    Some((rows, wide))
}

/// Split in equal parts, whatever the width: the plain split.
fn even(rows: &[Row], near: f64, share: f64) -> bool {
    let split: Vec<&Row> = rows.iter().filter(|r| r.len() > 2).collect();
    let on = (split.iter())
        .filter(|r| {
            let (n, w) = (r.len() - 1, r[r.len() - 1]);
            (r.iter().enumerate()).all(|(i, x)| (x - w * i as f64 / n as f64).abs() <= 1.5 * near)
        })
        .count();
    on as f64 >= share * split.len() as f64
}

/// The names of the parameters: in a fill, in a satin.
struct Names {
    stagger: &'static str,
    length: &'static str,
    lengths: &'static str,
    length_range: &'static str,
    offsets: &'static str,
    offset_range: &'static str,
}

const FILL: Names = Names {
    stagger: "staggers",
    length: "maxStitchLength",
    lengths: "lengthPattern",
    length_range: "lengthRange",
    offsets: "offsetPattern",
    offset_range: "offsetRange",
};
const SATIN: Names = Names {
    stagger: "splitStaggers",
    length: "maxStitchLength",
    lengths: "splitLengthPattern",
    length_range: "splitLengthRange",
    offsets: "splitOffsetPattern",
    offset_range: "splitOffsetRange",
};

/// Writes what was found; true if something is by chance.
fn write(s: &mut Map<String, Value>, f: &Found, n: &Names) -> bool {
    let mut chance = false;
    // The shifts win over the stagger, and random lengths leave none: one
    // measured before says nothing (a satin keeps its 0, rows in equal parts).
    let shifted = matches!(f.offsets, Some(Offsets::Pattern(_) | Offsets::Range(_)));
    if s.get("type") == Some(&json!("fill")) && (shifted || matches!(f.lengths, Lengths::Range(_)))
    {
        s.remove(n.stagger);
    }
    match &f.lengths {
        Lengths::Pattern(l) => {
            let l: Vec<f64> = l.iter().map(|v| step(*v, 0.1)).collect();
            let most = l.iter().copied().fold(0.0, f64::max);
            s.insert(n.length.into(), json!(most));
            if l.len() > 1 {
                s.insert(n.lengths.into(), json!(l));
            }
        }
        Lengths::Range(r) => {
            s.insert(n.length_range.into(), json!(r));
            s.insert(n.length.into(), json!(r[1]));
            chance = true;
        }
    }
    match &f.offsets {
        Some(Offsets::Staggers(k)) => {
            s.insert(n.stagger.into(), json!(k));
        }
        Some(Offsets::Pattern(p)) => {
            s.insert(n.offsets.into(), json!(p));
        }
        Some(Offsets::Range(r)) => {
            s.insert(n.offset_range.into(), json!(r));
            chance = true;
        }
        None => {}
    }
    chance
}

/// The varieties of all the objects.
pub(crate) fn varieties(st: &Stitches, objects: &mut [Object], c: &Cfg) {
    let (near, share) = (c.variety_near, c.variety_share);
    for o in objects {
        let kind = o.stitch.get("type").and_then(Value::as_str);
        let tatami = o.stitch.get("method") == Some(&json!("tatami"));
        let split = o.stitch.contains_key("splitStaggers");
        let (found, names, code) = match kind {
            Some("fill") if tatami => {
                let rows = fill_rows(st, o);
                let f = rows.and_then(|r| variety(&r, false, near, share));
                (f, FILL, "fill.irregularPattern")
            }
            Some("satin") if split => {
                let f = satin_rows(st, o).and_then(|(rows, _)| {
                    let whole = !even(&rows, near, share);
                    whole.then(|| variety(&rows, true, near, share))?
                });
                (f, SATIN, "satin.irregularSplit")
            }
            _ => continue,
        };
        // A plain tatami has its stagger already (M4, step 1).
        let plain = |f: &Found| {
            matches!(&f.lengths, Lengths::Pattern(l) if l.len() == 1)
                && match &f.offsets {
                    None | Some(Offsets::Staggers(_)) => true,
                    Some(Offsets::Pattern(p)) => p.len() == 1,
                    Some(Offsets::Range(_)) => false,
                }
        };
        let Some(found) = found.filter(|f| !(tatami && plain(f))) else {
            continue;
        };
        // Lengths alone, with rows shifted nobody knows how: only the lengths
        // when they are the variety.
        if found.offsets.is_none() && matches!(&found.lengths, Lengths::Pattern(l) if l.len() == 1)
        {
            continue;
        }
        if write(&mut o.stitch, &found, &names) {
            o.recognition.approximations.push(Approximation::new(
                code,
                "Punti senza una sequenza che si ripete: scritto l'intervallo misurato, il \
                 programma li sorteggia di nuovo",
            ));
        }
        (o.recognition.approximations).retain(|a| a.code != crate::report::VARIETY_GENERIC);
    }
}
