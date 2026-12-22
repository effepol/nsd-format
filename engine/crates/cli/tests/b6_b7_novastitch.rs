//! B.6 and B.7 (CONTRATTO.md §4.9; Architetto TIMEMACHINE, 16/12): every
//! object of every file is sewn again on its own by NOVAstitch Designer
//! (`novastitch convert`, as in W.3), without underlay and ties, and put over
//! the stitches of the original it comes from.
//!
//! - B.6: the area the two have in common, `2·|A∩B| / (|A|+|B|)`, is at least
//!   `check.areaMatch`;
//! - B.7: the mean error of direction, over the squares of 1 mm where both
//!   have thread, is at most `check.directionError`.
//!
//! An object within both is good. At least nine in ten of each type must be;
//! the others are listed with their measure, and so are the travels (`link`),
//! which are counted apart, file by file, and `manual`.
//!
//! Beside the share of good objects stands the share by covered area, which
//! decides nothing: it tells small sparse objects from large ones.
//!
//! The binary is given by `NOVASTITCH`; without it the test says so and
//! passes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use nsd_rec_model::{Command as Sewn, Config, ReadConfig, Stitches};
use nsd_rec_read_dst::read_dst;
use nsd_rec_testkit::check::{self, RECOGNITION_KEY};
use serde_json::{json, Value};

type Point = [f64; 2];
type Stitch = (Point, Point);

/// Objects of a type that must be good, per cent.
const GOOD: usize = 90;

/// Side of a cell, half the width of the thread, the gap between two rows that
/// counts as covered (its half), mm.
const CELL: f64 = 0.1;
const THREAD: f64 = 0.2;
const GAP: f64 = 0.5;
/// A sparse object (Architetto TIMEMACHINE, 22/12): when the rows of the
/// ORIGINAL are farther apart than this, mm, the gap closed is their spacing,
/// on both sides, at most `WIDEST`. Below it stays `2·GAP`.
const SPARSE: f64 = 1.0;
const WIDEST: f64 = 3.0;

/// Shorter stitches say nothing about the direction; thread in a square that
/// is enough to have one, mm.
const SHORT: f64 = 0.8;
const ENOUGH: f64 = 0.3;

fn length((a, b): &Stitch) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

/// What is covered: the thread, and the gaps between its rows.
fn covered(sewn: &[Stitch], low: Point, w: usize, h: usize, gap: f64) -> Vec<bool> {
    let reach = THREAD + gap;
    let mut wide = vec![false; w * h];
    let cell = |v: f64, d: usize| ((v - low[d]) / CELL).max(0.0) as usize;
    for (a, b) in sewn {
        let l2 = length(&(*a, *b)).powi(2);
        let y = [a[1].min(b[1]) - reach, a[1].max(b[1]) + reach];
        for j in cell(y[0], 1)..=cell(y[1], 1).min(h - 1) {
            // Only the stretch of the row the stitch can reach.
            let p = low[1] + (j as f64 + 0.5) * CELL;
            let d = b[1] - a[1];
            let (mut t0, mut t1) = (0.0, 1.0);
            if d.abs() > 1e-9 {
                let (u, v) = ((p - reach - a[1]) / d, (p + reach - a[1]) / d);
                (t0, t1) = (u.min(v).max(0.0), u.max(v).min(1.0));
            }
            let at = |t: f64| a[0] + t * (b[0] - a[0]);
            let x = [at(t0).min(at(t1)) - reach, at(t0).max(at(t1)) + reach];
            for i in cell(x[0], 0)..=cell(x[1], 0).min(w - 1) {
                let q = [low[0] + (i as f64 + 0.5) * CELL, p];
                let t = ((q[0] - a[0]) * (b[0] - a[0]) + (q[1] - a[1]) * d) / l2.max(1e-12);
                let t = t.clamp(0.0, 1.0);
                let o = [a[0] + t * (b[0] - a[0]), a[1] + t * d];
                if length(&(q, o)) <= reach {
                    wide[j * w + i] = true;
                }
            }
        }
    }
    // Back by the gap, from the cells at the edge.
    let mut out = wide.clone();
    let r = (gap / CELL) as isize;
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let k = j * w + i;
            if wide[k] || !(wide[k - 1] || wide[k + 1] || wide[k - w] || wide[k + w]) {
                continue;
            }
            for dj in -r..=r {
                for di in -r..=r {
                    let (x, y) = (i as isize + di, j as isize + dj);
                    let inside = x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h;
                    if inside && di * di + dj * dj <= r * r {
                        out[y as usize * w + x as usize] = false;
                    }
                }
            }
        }
    }
    out
}

/// The direction of the thread in every square of 1 mm, as a double angle.
fn directions(sewn: &[Stitch]) -> BTreeMap<(i64, i64), Point> {
    let mut out = BTreeMap::new();
    for (a, b) in sewn {
        let l = length(&(*a, *b));
        if l < SHORT {
            continue;
        }
        let t = 2.0 * (b[1] - a[1]).atan2(b[0] - a[0]);
        let n = (l / 0.25) as usize + 1;
        for i in 0..n {
            let u = (i as f64 + 0.5) / n as f64;
            let at = |d: usize| (a[d] + (b[d] - a[d]) * u).floor() as i64;
            let sum: &mut Point = out.entry((at(0), at(1))).or_default();
            sum[0] += l / n as f64 * t.cos();
            sum[1] += l / n as f64 * t.sin();
        }
    }
    out
}

/// The spacing of the rows of an original: from the middle of every stitch
/// across it to the nearest other thread (not the stitch before or after,
/// which meet it at the ends), the median, mm. Up to `WIDEST` + 1 mm.
fn spacing(sewn: &[Stitch]) -> f64 {
    const BIN: f64 = 4.0;
    let key = |p: Point| ((p[0] / BIN).floor() as i64, (p[1] / BIN).floor() as i64);
    let mut grid: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (k, (a, b)) in sewn.iter().enumerate() {
        let (ka, kb) = (key(*a), key(*b));
        for x in ka.0.min(kb.0)..=ka.0.max(kb.0) {
            for y in ka.1.min(kb.1)..=ka.1.max(kb.1) {
                grid.entry((x, y)).or_default().push(k);
            }
        }
    }
    let mut gaps: Vec<f64> = Vec::new();
    for (i, st) in sewn.iter().enumerate() {
        let l = length(st);
        if l < 0.5 {
            continue;
        }
        let (a, b) = st;
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
        let (cx, cy) = key(m);
        let mut best = f64::INFINITY;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &j in grid.get(&(x, y)).into_iter().flatten() {
                    if j + 1 >= i && j <= i + 1 {
                        continue;
                    }
                    let (p, q) = sewn[j];
                    // The line m + t·n against the segment p–q.
                    let e = [q[0] - p[0], q[1] - p[1]];
                    let den = n[0] * e[1] - n[1] * e[0];
                    if den.abs() < 1e-9 {
                        continue;
                    }
                    let w = [p[0] - m[0], p[1] - m[1]];
                    let t = (w[0] * e[1] - w[1] * e[0]) / den;
                    let u = (w[0] * n[1] - w[1] * n[0]) / den;
                    if (0.0..=1.0).contains(&u) && t.abs() > 1e-6 {
                        best = best.min(t.abs());
                    }
                }
            }
        }
        if best.is_finite() {
            gaps.push(best);
        }
    }
    if gaps.is_empty() {
        return 0.0;
    }
    gaps.sort_by(f64::total_cmp);
    gaps[gaps.len() / 2]
}

/// The gap closed for an original whose rows are `spacing` apart.
fn closing(spacing: f64) -> f64 {
    if spacing > SPARSE {
        spacing.min(WIDEST) / 2.0
    } else {
        GAP
    }
}

/// B.6 and B.7 of one object, and the area of the original, mm².
fn compare(one: &[Stitch], two: &[Stitch]) -> (f64, f64, f64) {
    compare_with(one, two, GAP)
}

/// The same, closing gaps of `2·gap` on both sides.
fn compare_with(one: &[Stitch], two: &[Stitch], gap: f64) -> (f64, f64, f64) {
    let points = || one.iter().chain(two).flat_map(|(a, b)| [*a, *b]);
    let low = [0, 1].map(|d| points().map(|p| p[d]).fold(f64::INFINITY, f64::min) - 1.0);
    let high = [0, 1].map(|d| points().map(|p| p[d]).fold(f64::NEG_INFINITY, f64::max) + 1.0);
    let [w, h] = [0, 1].map(|d| ((high[d] - low[d]) / CELL) as usize + 2);
    let (a, b) = (covered(one, low, w, h, gap), covered(two, low, w, h, gap));
    let count = |v: &[bool]| v.iter().filter(|c| **c).count();
    let both = a.iter().zip(&b).filter(|(x, y)| **x && **y).count();
    let size = count(&a) as f64 * CELL * CELL;
    let area = 2.0 * both as f64 / (count(&a) + count(&b)).max(1) as f64;
    let (a, b) = (directions(one), directions(two));
    let off: Vec<f64> = (a.iter())
        .filter_map(|(k, u)| Some((u, b.get(k)?)))
        .filter(|(u, v)| u[0].hypot(u[1]) > ENOUGH && v[0].hypot(v[1]) > ENOUGH)
        .map(|(u, v)| {
            let (dot, cross) = (u[0] * v[0] + u[1] * v[1], u[0] * v[1] - u[1] * v[0]);
            cross.atan2(dot).abs().to_degrees() / 2.0
        })
        .collect();
    let off = off.iter().sum::<f64>() / off.len().max(1) as f64;
    (area, off, size)
}

fn is_stitch(st: &Stitches, i: usize) -> bool {
    st.records[i].command == Sewn::Stitch
}

fn stitch(st: &Stitches, i: usize) -> Stitch {
    let p = |i: usize| [st.records[i].x, st.records[i].y];
    (p(i - 1), p(i))
}

/// The records an object says it comes from.
fn records(v: &Value) -> BTreeSet<usize> {
    let n = |v: &Value| v.as_u64().unwrap() as usize;
    (v.as_array().unwrap().iter())
        .flat_map(|r| n(&r[0])..=n(&r[1]))
        .collect()
}

/// The stitches of the original that are the object: no underlay, ties and
/// travels.
fn own(st: &Stitches, o: &Value) -> Vec<Stitch> {
    let mut own = records(&o[RECOGNITION_KEY]["records"]);
    for a in o[RECOGNITION_KEY]["absorbed"]
        .as_array()
        .into_iter()
        .flatten()
    {
        own.remove(&(a["records"][0].as_u64().unwrap() as usize));
        for i in records(&json!([a["records"]])) {
            own.remove(&i);
        }
    }
    let satin = o["stitch"]["type"] == "satin";
    (own.iter().copied())
        .filter(|&i| i > 0 && is_stitch(st, i) && is_stitch(st, i - 1))
        .filter(|&i| !satin || own.contains(&(i - 1)))
        .map(|i| stitch(st, i))
        .collect()
}

/// The object on its own, without what is not seen.
fn bare(design: &Value, o: &Value) -> Value {
    let mut v = design.clone();
    let mut o = o.clone();
    let point = |p: &Value| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()];
    // A walk along the middle that comes back once changes the end the rows
    // begin from: without it they begin from the other one.
    let s = &o["stitch"];
    let odd = s["centerWalkRepeats"].as_u64().is_some_and(|n| n % 2 == 1);
    let rails: Vec<Value> = o["paths"].as_array().unwrap().clone();
    if s["type"] == "satin" && odd && o["start"].is_array() && rails[0]["closed"] == false {
        let cap = |last: bool| {
            let mut sum = [0.0, 0.0];
            for r in &rails {
                let n = r["nodes"].as_array().unwrap();
                let p = point(&n[if last { n.len() - 1 } else { 0 }]["p"]);
                sum = [sum[0] + p[0], sum[1] + p[1]];
            }
            sum.map(|v| v / rails.len() as f64)
        };
        let start = point(&o["start"]);
        let (a, b) = (cap(false), cap(true));
        let (near, far) = if length(&(a, start)) <= length(&(b, start)) {
            (a, b)
        } else {
            (b, a)
        };
        o["start"] = json!(far);
        o["end"] = json!(near);
    }
    let kind = o["stitch"]["type"].as_str().unwrap().to_owned();
    let stitch = o["stitch"].as_object_mut().unwrap();
    match kind.as_str() {
        "satin" => {
            for k in ["centerWalk", "contourUnderlay", "zigzagUnderlay"] {
                stitch.insert(k.into(), false.into());
            }
        }
        "fill" => {
            stitch.insert("underlay".into(), false.into());
        }
        _ => {}
    }
    let object = o.as_object_mut().unwrap();
    object.insert("ties".into(), "none".into());
    object.remove("trimAfter");
    object.remove("link");
    v["objects"] = json!([o]);
    v.as_object_mut().unwrap().remove("groups");
    v
}

#[test]
fn b6_b7_every_object_sewn_again() {
    let Some(bin) = std::env::var_os("NOVASTITCH") else {
        println!("B.6/B.7 non eseguiti: variabile NOVASTITCH non impostata (job w3-novastitch)");
        return;
    };
    let limits = Config::default().check;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("b6b7");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (nsd, dst) = (dir.join("uno.nsd"), dir.join("uno.dst"));
    let cfg = ReadConfig::default();
    // For every type: how many, with the area, with the direction, good.
    let mut types: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    // Area of all of them and of the good ones, mm².
    let mut areas: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    let (mut links, mut manual) = (Vec::new(), Vec::new());
    println!("Oggetti fuori soglia (area, direzione):");
    for f in check::dst_files() {
        if f.name == "esempio" {
            continue;
        }
        let st = read_dst(&f.bytes(), &f.file_name(), &cfg).unwrap();
        let out = dir.join(format!("{}.nsd", f.name));
        let o = Command::new(env!("CARGO_BIN_EXE_dst2nsd"))
            .args([f.path.as_os_str(), "-o".as_ref(), out.as_os_str()])
            .output()
            .unwrap();
        assert!(o.status.success(), "dst2nsd {}", f.name);
        let design: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        let objects = design["objects"].as_array().unwrap();
        let mut n = [0, 0];
        for o in objects {
            if o[RECOGNITION_KEY]["recognized"] == "link" {
                n[0] += 1;
                continue;
            }
            let kind = o["stitch"]["type"].as_str().unwrap();
            if kind == "manual" {
                n[1] += 1;
                continue;
            }
            let one = own(&st, o);
            if one.len() < 2 {
                continue;
            }
            std::fs::write(&nsd, bare(&design, o).to_string()).unwrap();
            let run = Command::new(&bin)
                .arg("convert")
                .args([&nsd, &dst])
                .output()
                .unwrap();
            assert!(run.status.success(), "{} {}", f.name, o["id"]);
            let again = read_dst(&std::fs::read(&dst).unwrap(), "uno.dst", &cfg).unwrap();
            let two: Vec<Stitch> = (1..again.records.len())
                .filter(|&i| is_stitch(&again, i) && is_stitch(&again, i - 1))
                .map(|i| stitch(&again, i))
                .collect();
            let (raw, off, size) = compare(&one, &two);
            // A sparse original: the area that counts is the closed one.
            // Rows only: a running line has no rows to close.
            let rows = kind == "fill" || kind == "satin";
            let gap = if rows { closing(spacing(&one)) } else { GAP };
            let closed = if gap > GAP {
                compare_with(&one, &two, gap).0
            } else {
                raw
            };
            let area = closed;
            let (a, mut d) = (area >= limits.area_match, off <= limits.direction_error);
            // An appliqué: the area only (Architetto, 22/12). Its cover in the
            // Designer goes straight across, fans at the corners, and
            // AppliqueParams cannot say otherwise; the direction is reported.
            if kind == "applique" {
                d = true;
                println!(
                    "  {} {} applique: {:.0}%, direzione {off:.0}° (riportata, non conta)",
                    f.name,
                    o["id"].as_str().unwrap(),
                    100.0 * area
                );
            }
            let t = types.entry(kind.to_owned()).or_default();
            t[0] += 1;
            t[1] += usize::from(a);
            t[2] += usize::from(d);
            t[3] += usize::from(a && d);
            let s = areas.entry(kind.to_owned()).or_default();
            s[0] += size;
            s[1] += if a && d { size } else { 0.0 };
            if !(a && d) {
                let id = o["id"].as_str().unwrap();
                let (what, by) = match (a, d) {
                    (false, true) => ("area", ""),
                    (true, false) => ("direzione", ""),
                    _ => ("area", " e direzione"),
                };
                let sparse = if gap > GAP {
                    format!(
                        " (rado: grezza {:.0}%, chiusa a {:.1} mm)",
                        100.0 * raw,
                        2.0 * gap
                    )
                } else {
                    String::new()
                };
                println!(
                    "  {} {id} {kind}: {:.0}%, {off:.0}° ({what}{by}), {size:.1} mm²{sparse}",
                    f.name,
                    100.0 * area
                );
            }
        }
        for (list, n) in [(&mut links, n[0]), (&mut manual, n[1])] {
            if n > 0 {
                list.push(format!("{} {n}", &f.name[..3]));
            }
        }
    }
    println!("Passaggi («link») per file: {}", links.join(", "));
    println!("`manual` per file: {}", manual.join(", "));
    let mut poor = Vec::new();
    for (kind, [n, area, direction, good]) in &types {
        let share = |k: &usize| 100.0 * *k as f64 / *n as f64;
        println!(
            "{kind}: {n} oggetti, area {:.1}%, direzione {:.1}%, buoni {:.1}%, pesati per area {:.1}%",
            share(area),
            share(direction),
            share(good),
            100.0 * areas[kind][1] / areas[kind][0]
        );
        if 100 * good < GOOD * n {
            poor.push(kind.clone());
        }
    }
    assert!(poor.is_empty(), "B.6/B.7 sotto {GOOD}%: {poor:?}");
}

#[test]
fn the_measure() {
    let rows = |from: f64, to: f64, lean: f64| -> Vec<Stitch> {
        let n = ((to - from) / 0.4) as usize;
        let y = |i: usize| from + 0.4 * i as f64;
        (0..n)
            .map(|i| ([0.0, y(i)], [4.0, y(i) + 4.0 * lean.to_radians().tan()]))
            .collect()
    };
    let one = rows(0.0, 20.0, 0.0);
    let (area, off, _) = compare(&one, &one);
    assert!(area == 1.0 && off == 0.0, "{area} {off}");
    // Half of it: 2·½ / 1½.
    let (area, _, _) = compare(&one, &rows(0.0, 10.0, 0.0));
    assert!((area - 0.667).abs() < 0.03, "{area}");
    let (_, off, _) = compare(&one, &rows(0.0, 20.0, 12.0));
    assert!((off - 12.0).abs() < 0.5, "{off}");
    // Rows 2 mm apart: the spacing is measured, and closing it the same
    // rows shifted by half a row are all in common.
    // Back and forth, a short step along the edge between two rows.
    let sparse = |shift: f64| -> Vec<Stitch> {
        let mut out = Vec::new();
        for i in 0..10 {
            let y = shift + 2.0 * i as f64;
            let (a, b) = if i % 2 == 0 { (0.0, 8.0) } else { (8.0, 0.0) };
            out.push(([a, y], [b, y]));
            out.push(([b, y], [b, y + 2.0]));
        }
        out
    };
    let s = spacing(&sparse(0.0));
    assert!((s - 2.0).abs() < 0.01, "{s}");
    let (raw, _, _) = compare(&sparse(0.0), &sparse(1.0));
    let (closed, _, _) = compare_with(&sparse(0.0), &sparse(1.0), closing(s));
    // Only the half row the shift puts outside is not in common.
    assert!(raw < 0.5 && closed > 0.8, "{raw} {closed}");
    assert_eq!(closing(0.4), GAP);
    assert_eq!(closing(5.0), WIDEST / 2.0);
}
