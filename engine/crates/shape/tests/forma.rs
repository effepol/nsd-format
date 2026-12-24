//! Shapes (CONTRATTO.md §2.4, §3.5, §4.4; brief M3 §4): F.1, F.2 on the DST
//! files made by NOVAstitch Designer; every penetration in one shape.

use nsd_rec_classify::layers::layers;
use nsd_rec_model::{
    to_json_bytes, Classified, Config, Geometry, LayerClass, Point, ReadConfig, ShapeKind, Shapes,
    Stitches,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::regions;
use nsd_rec_shape::chain::shapes;
use nsd_rec_testkit::check;

fn chain(st: &Stitches) -> (Classified, Shapes) {
    let cfg = Config::default();
    let cl = layers(st, &regions(st, &cfg.coverage), &cfg);
    let sh = shapes(st, &cl, &cfg);
    let bytes = to_json_bytes(&sh);
    assert_eq!(bytes, to_json_bytes(&shapes(st, &cl, &cfg)));
    check::assert_valid("shapes", &bytes);
    check::assert_w7(&bytes);
    (cl, sh)
}

fn truth(name: &str) -> Stitches {
    let f = check::truth_file(name);
    read_dst(&f.dst_bytes(), &f.file_name(), &ReadConfig::default()).unwrap()
}

fn dist(a: Point, b: Point) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// F.1: a 20 mm square in running stitch: 4 nodes, each within 0.1 mm of a
/// true corner, `closed`.
#[test]
fn f1_square() {
    let st = truth("steso-quadrato");
    let (_, sh) = chain(&st);
    let running: Vec<_> = sh
        .shapes
        .iter()
        .filter(|s| s.kind == ShapeKind::Running)
        .collect();
    assert_eq!(running.len(), 1, "{:#?}", sh.shapes);
    let Geometry::Running { polyline, closed } = &running[0].geometry else {
        panic!("non running");
    };
    assert!(closed);
    assert_eq!(polyline.len(), 4, "{polyline:?}");
    // The corners in the frame of the DST: the start point is the first
    // corner of the square (65, 65 in the design), the others 20 mm away.
    let o = polyline[0];
    let corners = [
        o,
        [o[0] + 20.0, o[1]],
        [o[0] + 20.0, o[1] + 20.0],
        [o[0], o[1] + 20.0],
    ];
    for c in corners {
        let d = polyline
            .iter()
            .map(|p| dist(*p, c))
            .fold(f64::INFINITY, f64::min);
        assert!(d <= 0.1, "angolo {c:?}: nodo più vicino a {d}");
    }
}

/// F.2: a satin with rails y = 0 and y = 4, 40 long: rails within 0.1 mm,
/// the same number of nodes on both.
#[test]
fn f2_satin_rails() {
    let st = truth("satin-colonna");
    let (_, sh) = chain(&st);
    let satin: Vec<_> = sh
        .shapes
        .iter()
        .filter(|s| s.kind == ShapeKind::Satin)
        .collect();
    assert_eq!(satin.len(), 1);
    let Geometry::Satin { rails } = &satin[0].geometry else {
        panic!("non satin");
    };
    assert_eq!(rails[0].len(), rails[1].len());
    assert_eq!(rails[0].len(), 2, "{rails:?}");
    // In the DST frame the first rail starts at the start point (0, 0)
    // (55, 73 in the design) and the second is 4 mm below.
    let (a, b) = (&rails[0], &rails[1]);
    let y0 = a[0][1];
    for p in a {
        assert!((p[1] - y0).abs() <= 0.1);
    }
    for p in b {
        assert!((p[1] - (y0 + 4.0)).abs() <= 0.1);
    }
    let length = (a[1][0] - a[0][0]).abs();
    assert!((length - 40.0).abs() <= 0.1, "{length}");
    assert!(satin[0].deviation.unwrap().max <= 0.1);
}

/// Every penetration of every file is in the records of exactly one shape
/// (its cover or its absorbed layers): nothing is lost on the way.
#[test]
fn every_file_keeps_every_penetration() {
    let mut files: Vec<(String, Stitches)> = check::dst_files()
        .into_iter()
        .map(|f| {
            let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
            (f.name, st)
        })
        .collect();
    for f in check::truth_files() {
        files.push((f.name.clone(), truth(&f.name)));
    }
    for (name, st) in files {
        let (cl, sh) = chain(&st);
        let mut owner = vec![0u32; st.records.len()];
        for s in &sh.shapes {
            // One cover gives a shape for each of its columns.
            let absorbed = (s.absorbed.iter())
                .map(|id| cl.layers.iter().find(|l| &l.id == id).unwrap().records);
            for r in s.records.iter().flatten().copied().chain(absorbed) {
                for slot in &mut owner[r.0..=r.1] {
                    *slot += 1;
                }
            }
            if s.kind == ShapeKind::Manual {
                let Geometry::Manual { points } = &s.geometry else {
                    panic!("{name}: manual senza punti");
                };
                assert!(!points.is_empty());
            }
        }
        for (i, r) in st.records.iter().enumerate() {
            if r.command.is_penetration() {
                assert_eq!(owner[i], 1, "{name}: record {i} in {} forme", owner[i]);
            }
        }
    }
}

/// The rails of a satin truth file: the two sub-paths of its object.
fn truth_rails(name: &str) -> Vec<Vec<Point>> {
    let nsd = check::truth_file(name).design();
    nsd["objects"][0]["paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            p["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| [n["p"][0].as_f64().unwrap(), n["p"][1].as_f64().unwrap()])
                .collect()
        })
        .collect()
}

fn satin_of(sh: &Shapes) -> (Vec<Vec<Point>>, &nsd_rec_model::Shape) {
    let satin: Vec<_> = sh
        .shapes
        .iter()
        .filter(|s| s.kind == ShapeKind::Satin)
        .collect();
    assert_eq!(satin.len(), 1, "{:#?}", sh.shapes);
    let Geometry::Satin { rails } = &satin[0].geometry else {
        panic!("non satin");
    };
    (rails.clone(), satin[0])
}

/// The orientation of a rung, 0–180°.
fn rung(p: Point, q: Point) -> f64 {
    (q[1] - p[1])
        .atan2(q[0] - p[0])
        .to_degrees()
        .rem_euclid(180.0)
}

/// F.6: an L drawn with five direction lines (cut, square at the inner
/// corner, mitre, square, cut) comes back with the same five: the leg and
/// the foot square to their rails, the mitre through both corners.
#[test]
fn f6_l_five_rungs() {
    let st = truth("satin-elle");
    let (_, sh) = chain(&st);
    let (rails, shape) = satin_of(&sh);
    let truth = truth_rails("satin-elle");
    assert_eq!(rails[0].len(), 5, "{rails:?}");
    assert_eq!(rails[1].len(), 5);
    // Same lines as the truth, up to the shift of the DST frame: compare
    // the angles of the rungs and their lengths.
    for k in 0..5 {
        let (got, want) = (
            rung(rails[0][k], rails[1][k]),
            rung(truth[0][k], truth[1][k]),
        );
        let d = (got - want).rem_euclid(180.0);
        assert!(d.min(180.0 - d) <= 3.0, "linea {k}: {got} invece di {want}");
        let (lg, lw) = (
            dist(rails[0][k], rails[1][k]),
            dist(truth[0][k], truth[1][k]),
        );
        assert!((lg - lw).abs() <= 0.3, "linea {k}: {lg} invece di {lw}");
    }
    // Straight rails: no handles.
    let paths = shape.paths.as_ref().expect("binari come curve");
    for p in paths {
        assert!(p.nodes.iter().all(|n| n.i.is_none() && n.o.is_none()));
    }
}

/// F.7: a C drawn with three direction lines (the two cuts and one in the
/// middle, rails as Bézier curves) comes back with three, and the curves
/// stay within `shape.bezierMaxDeviation` of the penetrations.
#[test]
fn f7_c_three_rungs() {
    let st = truth("satin-ci");
    let (_, sh) = chain(&st);
    let (rails, shape) = satin_of(&sh);
    assert_eq!(rails[0].len(), 3, "{rails:?}");
    let paths = shape.paths.as_ref().expect("binari come curve");
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|p| p.nodes.len() == 3));
    assert!(
        paths[0].nodes.iter().any(|n| n.o.is_some()),
        "curve senza maniglie"
    );
    let dev = shape.deviation.unwrap();
    assert!(dev.mean <= 0.1 && dev.max <= 0.3, "{dev:?}");
}

/// F.8: a column sewn by another program with short stitches on the inside
/// of its corner (the L of `tests/dst/507-lettera-l-satin`, program of origin): the ends of the
/// short stitches are not the rail, so the L comes back with five lines
/// and the leg square to its rails.
#[test]
fn f8_short_stitches_out() {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with("507"))
        .expect("507");
    let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
    let (_, sh) = chain(&st);
    let (rails, _) = satin_of(&sh);
    assert_eq!(rails[0].len(), 5, "{rails:?}");
    // Rungs 1 (square at the inner corner) and 3: square to the leg and to
    // the foot.
    let leg = rung(rails[0][0], rails[0][1]);
    let d = (rung(rails[0][1], rails[1][1]) - leg).rem_euclid(180.0);
    assert!((d - 90.0).abs() <= 2.0, "{d}");
    let foot = rung(rails[0][3], rails[0][4]);
    let d = (rung(rails[0][3], rails[1][3]) - foot).rem_euclid(180.0);
    assert!((d - 90.0).abs() <= 2.0, "{d}");
}

fn real(prefix: &str) -> Stitches {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(prefix))
        .expect(prefix);
    read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap()
}

/// F.10: a back and forth in place at the start of a file (`509`, program of origin:
/// five penetrations between two points 0,6 mm apart, across the path) is
/// a back and forth tie, declared irregular, not the nearest figure.
#[test]
fn f10_back_and_forth_in_place_is_a_tie() {
    let st = real("509");
    let (cl, _) = chain(&st);
    let first = &cl.layers[0];
    assert_eq!(first.class, LayerClass::Tie, "{first:?}");
    let tie = first.tie.as_ref().unwrap();
    assert_eq!(tie.style, "backForth");
    assert_eq!(
        tie.extra["approximation"]["code"],
        serde_json::json!("tie.irregular")
    );
}

/// F.11: a ring sewn as one satin column (`satin-anello`, two closed rails
/// Ø 30 and Ø 24 drawn in NOVAstitch Designer) comes back as one satin with
/// two closed rails: no seam of two rungs where the stitching starts and
/// ends, no rung after the last that goes over the first again, and the
/// curves within `shape.bezierTolerance` / `shape.bezierMaxDeviation`.
#[test]
fn f11_ring_is_closed() {
    let st = truth("satin-anello");
    let (_, sh) = chain(&st);
    let (rails, shape) = satin_of(&sh);
    let paths = shape.paths.as_ref().expect("binari come curve");
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|p| p.closed), "binari aperti: {paths:?}");
    assert_eq!(paths[0].nodes.len(), paths[1].nodes.len());
    // Every rung, the seam included (last against first), apart from the
    // next by more than the join distance.
    let n = rails[0].len();
    assert!(n >= 2, "{rails:?}");
    for k in 0..n {
        let j = (k + 1) % n;
        let d = dist(rails[0][k], rails[0][j]).min(dist(rails[1][k], rails[1][j]));
        assert!(d > 1.5, "linee {k} e {j} a {d} mm: {rails:?}");
    }
    let dev = shape.deviation.unwrap();
    assert!(dev.mean <= 0.1 && dev.max <= 0.3, "{dev:?}");
    println!("anello: {n} linee di direzione");
}

/// F.12: the outer satin border of `605` (a shield, one column sewn all
/// round) is one satin with two closed rails.
#[test]
fn f12_real_ring_is_closed() {
    let st = real("605");
    let (_, sh) = chain(&st);
    let ring = sh
        .shapes
        .iter()
        .filter(|s| s.kind == ShapeKind::Satin)
        .filter_map(|s| s.paths.as_ref())
        .filter(|p| p.len() == 2 && p.iter().all(|q| q.closed))
        .count();
    assert!(ring >= 1, "nessun anello");
}

/// Points of the curve of a sub-path.
fn sampled(p: &nsd_rec_model::SubPath) -> Vec<[f64; 2]> {
    let n = p.nodes.len();
    let mut out = Vec::new();
    for k in 0..if p.closed { n } else { n - 1 } {
        let (a, b) = (&p.nodes[k], &p.nodes[(k + 1) % n]);
        let c = [a.p, a.o.unwrap_or(a.p), b.i.unwrap_or(b.p), b.p];
        for t in 0..64 {
            let (u, v) = (t as f64 / 64.0, 1.0 - t as f64 / 64.0);
            let w = [v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u];
            out.push([0, 1].map(|d| (0..4).map(|i| w[i] * c[i][d]).sum()));
        }
    }
    out
}

/// F.5: a circle of 20 mm in running stitch, as a machine file has it (0.1 mm
/// grid): at most 8 nodes, never more than 0.1 mm from the circle.
#[test]
fn f5_circle_in_few_nodes() {
    use nsd_rec_shape::{line::LineConfig, running_curves};
    let cfg = LineConfig {
        tolerance: 0.1,
        corner: 30.0,
        sharp: 60.0,
    };
    for (stitches, turned) in [(25, 0.0), (32, 0.7), (25, 2.1), (42, 1.3)] {
        let path: Vec<[f64; 2]> = (0..=stitches)
            .map(|k| {
                let a = turned + 2.0 * std::f64::consts::PI * k as f64 / stitches as f64;
                [10.0 * a.cos(), 10.0 * a.sin()].map(|v: f64| (v * 10.0).round() / 10.0)
            })
            .collect();
        let p = running_curves(&path, true, path.len(), &cfg).unwrap();
        assert!(p.closed && p.nodes.len() <= 8, "{} nodi", p.nodes.len());
        let off = (sampled(&p).iter())
            .map(|q| (q[0].hypot(q[1]) - 10.0).abs())
            .fold(0.0, f64::max);
        assert!(off <= 0.1, "{stitches} punti: {off}");
    }
}

/// A square stays a square, its corners without handles, and a line sewn
/// there and back over itself never becomes one straight piece.
#[test]
fn corners_stay() {
    use nsd_rec_shape::{geom::resample, line};
    let cfg = line::LineConfig {
        tolerance: 0.1,
        corner: 30.0,
        sharp: 60.0,
    };
    let square = [
        [0.0, 0.0],
        [20.0, 0.0],
        [20.0, 20.0],
        [0.0, 20.0],
        [0.0, 0.0],
    ];
    let p = line::smooth(&resample(&square, 2.5), true, &cfg);
    assert_eq!(p.nodes.len(), 4);
    assert!(p.nodes.iter().all(|n| n.i.is_none() && n.o.is_none()));
    let back = [[0.0, 0.0], [10.0, 0.0], [5.0, 0.0]];
    let p = line::smooth(&resample(&back, 2.5), false, &cfg);
    assert_eq!(p.nodes.len(), 3);
}
