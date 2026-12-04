//! Shapes (CONTRATTO.md §2.4, §3.5, §4.4; brief M3 §4): F.1, F.2 on the DST
//! files made by NOVAstitch Designer; every penetration in one shape.

use nsd_rec_classify::classify;
use nsd_rec_model::{
    to_json_bytes, Classified, ClassifyConfig, Geometry, Point, ReadConfig, SegmentConfig,
    ShapeConfig, ShapeKind, Shapes, Stitches,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::segment;
use nsd_rec_shape::shapes;
use nsd_rec_testkit::check;

fn chain(st: &Stitches) -> (Classified, Shapes) {
    let seg = segment(st, &SegmentConfig::default());
    let cl = classify(st, &seg, &ClassifyConfig::default());
    let sh = shapes(st, &cl, &ShapeConfig::default());
    let bytes = to_json_bytes(&sh);
    assert_eq!(
        bytes,
        to_json_bytes(&shapes(st, &cl, &ShapeConfig::default()))
    );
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
            for id in s.cover.iter().chain(&s.absorbed) {
                let l = cl.layers.iter().find(|l| &l.id == id).unwrap();
                for slot in &mut owner[l.records.0..=l.records.1] {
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
