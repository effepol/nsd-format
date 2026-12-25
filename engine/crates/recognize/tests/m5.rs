//! Tests of M5, step 6: the shape of what the engine writes. The drawings of
//! `engine/tests/inventati/` are made up (`genera.py` there): the `.nsd` is the
//! right answer, the `.dst` what the engine reads.

use nsd_rec_model::{Command, Config};
use nsd_rec_testkit::check::{self, RECOGNITION_KEY};
use nsd_recognize::{recognize, Recognition};
use serde_json::Value;

type Pt = [f64; 2];

fn chain(bytes: &[u8], name: &str) -> (Recognition, Value) {
    let r = recognize(bytes, name, &Config::default()).unwrap();
    let v = serde_json::from_slice(r.nsd.as_ref().unwrap()).unwrap();
    (r, v)
}

fn invented(name: &str) -> (Vec<u8>, Value) {
    let dir = check::repo_root().join("engine/tests/inventati");
    let read = |ext: &str| std::fs::read(dir.join(format!("{name}.{ext}"))).unwrap();
    (read("dst"), serde_json::from_slice(&read("nsd")).unwrap())
}

fn real(name: &str) -> Value {
    let files = check::dst_files();
    let f = files.iter().find(|f| f.name.starts_with(name)).unwrap();
    chain(&f.bytes(), &f.file_name()).1
}

fn objects(v: &Value) -> &Vec<Value> {
    v["objects"].as_array().unwrap()
}

fn kind(o: &Value) -> &str {
    o["stitch"]["type"].as_str().unwrap()
}

fn pt(v: &Value) -> Pt {
    serde_json::from_value(v.clone()).unwrap()
}

fn far(a: Pt, b: Pt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn ranges(v: &Value) -> Vec<(usize, usize)> {
    serde_json::from_value(v.clone()).unwrap()
}

fn holding(v: &Value, k: usize) -> &Value {
    let holds = |o: &&Value| {
        let r = ranges(&o[RECOGNITION_KEY]["records"]);
        r.iter().any(|r| (r.0..=r.1).contains(&k))
    };
    objects(v).iter().find(holds).unwrap()
}

/// The four corners of a satin: the ends of its rails.
fn corners(o: &Value) -> Vec<Pt> {
    let paths = o["paths"].as_array().unwrap();
    let ends = paths.iter().flat_map(|p| {
        let n = p["nodes"].as_array().unwrap();
        [pt(&n[0]["p"]), pt(&n[n.len() - 1]["p"])]
    });
    ends.collect()
}

/// The guarantee of the records (CONTRATTO.md §2.7), on the collection and the
/// invented drawings: every penetration is in the records of exactly one
/// object; a record is absorbed at most once, by the object whose it is.
#[test]
fn every_penetration_in_one_object() {
    let mut files: Vec<(String, Vec<u8>)> = (check::dst_files().iter())
        .map(|f| (f.file_name(), f.bytes()))
        .collect();
    for name in ["lettere", "lettere-fitte", "capi", "stelle", "schiuma"] {
        files.push((format!("{name}.dst"), invented(name).0));
    }
    let (mut penetrations, mut orphans, mut doubles) = (0, Vec::new(), Vec::new());
    for (name, bytes) in &files {
        let (r, v) = chain(bytes, name);
        let st = &r.stitches;
        let mut held = vec![0u32; st.records.len()];
        for o in objects(&v) {
            let x = &o[RECOGNITION_KEY];
            let mut own = vec![false; held.len()];
            for (a, b) in ranges(&x["records"]) {
                for k in a..=b {
                    held[k] += 1;
                    own[k] = true;
                }
            }
            let mut taken = vec![false; held.len()];
            for a in x["absorbed"].as_array().into_iter().flatten() {
                let (a, b): (usize, usize) = serde_json::from_value(a["records"].clone()).unwrap();
                for k in a..=b {
                    assert!(own[k], "{name} {}: {k} assorbito, non suo", o["id"]);
                    assert!(!taken[k], "{name} {}: {k} assorbito due volte", o["id"]);
                    taken[k] = true;
                }
            }
        }
        for (k, r) in st.records.iter().enumerate() {
            if r.command == Command::Stitch {
                penetrations += 1;
                match held[k] {
                    0 => orphans.push(format!("{name} {k}")),
                    1 => {}
                    _ => doubles.push(format!("{name} {k}")),
                }
            }
        }
    }
    assert!(orphans.is_empty(), "record orfani: {orphans:?}");
    assert!(doubles.is_empty(), "record doppi: {doubles:?}");
    assert!(penetrations > 380_000, "{penetrations}");
}

/// Serifs, the bars of an E, stems and arcs, sewn at 0.4 and at 0.3: satins,
/// none a line, none on foam. The bars were lines (narrow, or taken with the
/// thread that joins them) and at 0.3 the serifs were caps of foam.
#[test]
fn small_letters_are_satins() {
    for name in ["lettere", "lettere-fitte"] {
        let (bytes, truth) = invented(name);
        let (_, v) = chain(&bytes, name);
        for o in objects(&v) {
            assert_eq!(kind(o), "satin", "{name} {}", o["id"]);
            assert!(o["stitch"]["foam"].is_null(), "{name} {}", o["id"]);
        }
        // A serif may be one with its stem.
        let (got, want) = (objects(&v).len(), objects(&truth).len());
        assert!(got + 5 >= want && got <= want, "{name}: {got} di {want}");
    }
}

/// Foam needs a stop before it (or to be the first thing sewn): the same satin
/// with caps after a colour change is foam, without one it is not.
#[test]
fn foam_only_after_a_stop() {
    let with_foam = |bytes: &[u8]| -> Vec<bool> {
        let (_, v) = chain(bytes, "schiuma.dst");
        let satins = objects(&v).iter().filter(|o| kind(o) == "satin");
        satins.map(|o| !o["stitch"]["foam"].is_null()).collect()
    };
    let (bytes, _) = invented("schiuma");
    // The machine stops before every foam: the sample has both stops.
    assert_eq!(with_foam(&bytes), [true, true]);
    // The last stop taken away.
    let stop = |r: &[u8]| r[2] & 0xC3 == 0xC3;
    let records: Vec<&[u8]> = bytes[512..].chunks(3).collect();
    let last = records
        .iter()
        .rposition(|r| r.len() == 3 && stop(r) && r[2] != 0xF3);
    let mut without = bytes[..512].to_vec();
    for (k, r) in records.iter().enumerate() {
        if Some(k) != last {
            without.extend(*r);
        }
    }
    let got = with_foam(&without);
    assert!(got[0]);
    assert!(got[1..].iter().all(|f| !f), "{got:?}");
    // The first thing sewn, no stop in the file.
    let v = real("702");
    assert!(objects(&v).iter().all(|o| !o["stitch"]["foam"].is_null()));
}

/// The ends of a column are its last passes: straight, aslant and bent columns
/// with and without underlay, every corner within 0.1 mm. (The first rows of a
/// short column were taken for its tie.) Cut aslant they may be a little off.
#[test]
fn caps_on_the_last_pass() {
    let (bytes, truth) = invented("capi");
    let (_, v) = chain(&bytes, "capi.dst");
    // Where the design was centred.
    let least = |v: &Value| -> Pt {
        let all: Vec<Pt> = objects(v).iter().flat_map(corners).collect();
        [0, 1].map(|d| all.iter().map(|p| p[d]).fold(f64::INFINITY, f64::min))
    };
    let (a, b) = (least(&truth), least(&v));
    let by = [b[0] - a[0], b[1] - a[1]];
    assert_eq!(objects(&truth).len(), objects(&v).len());
    for (t, o) in objects(&truth).iter().zip(objects(&v)) {
        let limit = if t["id"].as_str().unwrap().starts_with("obliqua") {
            0.2
        } else {
            0.1
        };
        assert_eq!(kind(o), "satin", "{}", t["id"]);
        let got = corners(o);
        for c in corners(t) {
            let c = [c[0] + by[0], c[1] + by[1]];
            let d = got.iter().map(|g| far(*g, c)).fold(f64::INFINITY, f64::min);
            // The grid of the DST, on both: 0.05.
            assert!(d <= limit + 0.05, "{}: {d:.2}", t["id"]);
        }
    }
}

/// The same on the collection: first rows with the tie, tips cut off, fans.
#[test]
fn rows_at_the_ends() {
    for (file, record, corner) in [
        ("003", 3528, [40.9, 121.5]),
        ("003", 5735, [114.7, 83.2]),
        ("003", 7988, [123.2, 116.2]),
        ("007", 606, [104.2, 95.5]),
        ("007", 1922, [83.9, 79.3]),
        ("010", 1133, [44.3, 47.2]),
    ] {
        let v = real(file);
        let c = corners(holding(&v, record));
        assert!(
            c.iter().any(|p| far(*p, corner) <= 0.15),
            "{file} {record}: {c:?}"
        );
    }
}

/// An arc has no corners: looked for between the chords of its stitches, there
/// was one at almost every node.
#[test]
fn no_corners_on_an_arc() {
    let (bytes, _) = invented("lettere");
    let (_, v) = chain(&bytes, "lettere.dst");
    // They are the last six.
    let all = objects(&v);
    let arcs = &all[all.len() - 6..];
    let mut sharp = 0;
    for o in arcs {
        for p in o["paths"].as_array().unwrap() {
            for w in p["nodes"].as_array().unwrap().windows(3) {
                let at = |n: &Value, k: &str| pt(if n[k].is_array() { &n[k] } else { &n["p"] });
                let q = pt(&w[1]["p"]);
                let a = if w[1]["i"].is_array() {
                    at(&w[1], "i")
                } else {
                    pt(&w[0]["p"])
                };
                let b = if w[1]["o"].is_array() {
                    at(&w[1], "o")
                } else {
                    pt(&w[2]["p"])
                };
                let (u, t) = ([q[0] - a[0], q[1] - a[1]], [b[0] - q[0], b[1] - q[1]]);
                let turn = (u[0] * t[1] - u[1] * t[0]).atan2(u[0] * t[0] + u[1] * t[1]);
                sharp += usize::from(turn.to_degrees().abs() > 30.0);
            }
        }
    }
    assert!(sharp <= 4, "{sharp} spigoli su 6 archi");
}

/// Small stars whose rows are mostly a single stitch: fills by their level
/// rows, all with the angle of the rows. They were satins 1.5 mm apart.
#[test]
fn small_stars_are_fills() {
    let (bytes, truth) = invented("stelle");
    let (_, v) = chain(&bytes, "stelle.dst");
    let fills: Vec<&Value> = objects(&v).iter().filter(|o| kind(o) == "fill").collect();
    assert_eq!(fills.len(), objects(&truth).len());
    assert!(objects(&v).iter().all(|o| kind(o) != "satin"));
    for (t, o) in objects(&truth).iter().zip(fills) {
        let (a, b) = (&t["stitch"], &o["stitch"]);
        assert_eq!(b["angle"].as_f64().unwrap(), 0.0, "{}", t["id"]);
        let off = a["rowSpacing"].as_f64().unwrap() - b["rowSpacing"].as_f64().unwrap();
        assert!(off.abs() <= 0.06, "{}: passo {}", t["id"], b["rowSpacing"]);
        // A star: its five points, not the blob of where the rows are thick.
        let nodes = |o: &Value| -> Vec<Pt> {
            let n = o["paths"][0]["nodes"].as_array().unwrap();
            n.iter().map(|n| pt(&n["p"])).collect()
        };
        let (want, got) = (nodes(t), nodes(o));
        let mid = |p: &[Pt]| {
            [0, 1].map(|d| {
                let v = || p.iter().map(|p| p[d]);
                (v().fold(f64::INFINITY, f64::min) + v().fold(f64::NEG_INFINITY, f64::max)) / 2.0
            })
        };
        let (a, b) = (mid(&want), mid(&got));
        for tip in want.iter().step_by(2) {
            let tip = [tip[0] - a[0] + b[0], tip[1] - a[1] + b[1]];
            let d = got
                .iter()
                .map(|p| far(*p, tip))
                .fold(f64::INFINITY, f64::min);
            assert!(d <= 0.6, "{}: punta a {d:.2}", t["id"]);
        }
    }
}

/// Whatever step made a satin, it keeps the limits of a satin; and an object
/// whose thread is not the one of its records says so and is not trusted.
#[test]
fn satins_and_thread_checked_at_the_end() {
    // `classify.satin.maxSpacing`.
    let most = 1.1;
    let (mut doubt, mut manual) = (0, 0);
    for f in check::dst_files() {
        let (_, v) = chain(&f.bytes(), &f.file_name());
        for o in objects(&v) {
            if kind(o) == "satin" {
                let s = o["stitch"]["spacing"].as_f64().unwrap();
                assert!(s <= most, "{} {}: passo {s}", f.name, o["id"]);
            }
            let x = &o[RECOGNITION_KEY];
            let notes = x["approximations"].as_array();
            if (notes.into_iter().flatten()).any(|a| a["code"] == "threadMismatch") {
                doubt += 1;
                manual += usize::from(kind(o) == "manual");
                let c = x["confidence"].as_f64().unwrap();
                assert!(c <= 0.6, "{} {}: fiducia {c}", f.name, o["id"]);
            }
        }
    }
    assert!((15..=40).contains(&doubt), "{doubt}");
    assert!(manual <= 6, "{manual}");
}

/// The wide letters of 018, sewn sparse, are satins: 72 objects were pieces.
#[test]
fn letters_of_018() {
    let v = real("018");
    assert!(objects(&v).len() <= 40, "{}", objects(&v).len());
    let satins = objects(&v).iter().filter(|o| kind(o) == "satin").count();
    assert!(2 * satins >= objects(&v).len(), "{satins}");
}

/// The outline of an object, closed: the two rails, or the outline of a fill.
fn outline(o: &Value) -> Vec<Pt> {
    let paths = o["paths"].as_array().unwrap();
    let side = |p: &Value| -> Vec<Pt> {
        let n = p["nodes"].as_array().unwrap();
        let last = if p["closed"] == true {
            n.len()
        } else {
            n.len() - 1
        };
        let mut out = vec![pt(&n[0]["p"])];
        for k in 0..last {
            let (a, b) = (&n[k], &n[(k + 1) % n.len()]);
            let (p, q) = (pt(&a["p"]), pt(&b["p"]));
            let (o, i) = (a.get("o").map_or(p, pt), b.get("i").map_or(q, pt));
            out.extend((1..=16).map(|t| {
                let (t, u) = (f64::from(t) / 16.0, 1.0 - f64::from(t) / 16.0);
                [0, 1].map(|d| {
                    u * u * u * p[d]
                        + 3.0 * u * u * t * o[d]
                        + 3.0 * u * t * t * i[d]
                        + t * t * t * q[d]
                })
            }));
        }
        out
    };
    let mut a = side(&paths[0]);
    // A satin along a straight line, half its width on either side.
    if paths.len() == 1 && kind(o) == "satin" {
        let half = o["stitch"]["width"].as_f64().unwrap() / 2.0;
        let (p, q) = (a[0], a[a.len() - 1]);
        let n = [q[1] - p[1], p[0] - q[0]].map(|v| v / far(p, q) * half);
        let at = |p: Pt, k: f64| [p[0] + k * n[0], p[1] + k * n[1]];
        return vec![at(p, 1.0), at(q, 1.0), at(q, -1.0), at(p, -1.0)];
    }
    if paths.len() == 2 && paths[0]["closed"] != true {
        let mut b = side(&paths[1]);
        let (x, y) = (a[a.len() - 1], b[b.len() - 1]);
        if far(x, y) < far(x, b[0]) {
            b.reverse();
        }
        a.extend(b);
    }
    a
}

fn within(p: Pt, ring: &[Pt]) -> bool {
    let next = ring.iter().cycle().skip(1);
    let crossed = |(a, b): &(&Pt, &Pt)| {
        (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
    };
    ring.iter().zip(next).filter(crossed).count() % 2 == 1
}

/// The flag 606 against the design it was made from: 43 objects in its order,
/// each of its type and of its shape. Before: a star `manual`, two with a tip
/// 5.9 mm long, the others a sixth too large; stripes split by chance told as
/// split in equal parts.
#[test]
fn flag_606_as_drawn() {
    let dir = check::repo_root().join("engine/tests/dst/606-bandiera-america");
    let truth: Value =
        serde_json::from_slice(&std::fs::read(dir.join("verita.nsd")).unwrap()).unwrap();
    let v = real("606");
    let (want, got) = (objects(&truth), objects(&v));
    assert_eq!(want.len(), 43);
    assert_eq!(got.len(), 43);
    // The frame of the design is not that of the file: the gold border says how
    // far one is from the other.
    let low = |o: &Value| {
        let ring = outline(o);
        [0, 1].map(|d| ring.iter().map(|p| p[d]).fold(f64::INFINITY, f64::min))
    };
    let (a, b) = (low(&want[42]), low(&got[42]));
    let (mut stars, mut chance) = (Vec::new(), 0);
    for (t, o) in want.iter().zip(got) {
        assert_eq!(kind(t), kind(o), "{} {}", t["name"], o["id"]);
        let s = &o["stitch"];
        if kind(o) == "satin" {
            assert_eq!(s["spacing"], t["stitch"]["spacing"], "{}", o["id"]);
            chance += usize::from(s.get("splitLengthRange").is_some());
        } else {
            assert_eq!(s["angle"], t["stitch"]["angle"], "{}", o["id"]);
            assert_eq!(s["underlay"], true, "{}", o["id"]);
        }
        if t["paths"][0]["closed"] == true && kind(t) == "satin" {
            continue;
        }
        let x = outline(t);
        let y: Vec<Pt> = (outline(o).iter())
            .map(|p| [p[0] - b[0] + a[0], p[1] - b[1] + a[1]])
            .collect();
        let edge = |d: usize, f: fn(f64, f64) -> f64, from: f64| {
            x.iter().chain(&y).map(|p| p[d]).fold(from, f)
        };
        let (x0, y0) = (
            edge(0, f64::min, f64::INFINITY),
            edge(1, f64::min, f64::INFINITY),
        );
        let (w, h) = (
            edge(0, f64::max, f64::NEG_INFINITY) - x0,
            edge(1, f64::max, f64::NEG_INFINITY) - y0,
        );
        const N: usize = 160;
        let (mut both, mut any) = (0usize, 0usize);
        for i in 0..N * N {
            let at = |k: usize| (k as f64 + 0.5) / N as f64;
            let p = [x0 + w * at(i % N), y0 + h * at(i / N)];
            let (p, q) = (within(p, &x), within(p, &y));
            both += usize::from(p && q);
            any += usize::from(p || q);
        }
        let iou = both as f64 / any as f64;
        if h < 10.0 && kind(t) == "fill" {
            stars.push(iou);
            assert!(iou >= 0.84, "{} {}: {iou:.3}", t["name"], o["id"]);
        } else {
            assert!(iou >= 0.95, "{} {}: {iou:.3}", t["name"], o["id"]);
        }
    }
    assert_eq!(stars.len(), 28);
    let mean = stars.iter().sum::<f64>() / 28.0;
    assert!(mean >= 0.88, "{mean:.3}");
    // The two at the edges have one stitch a row inside: they do not say.
    assert!(chance >= 11, "{chance}");
}
