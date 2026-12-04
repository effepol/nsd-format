//! Shapes of M2: one `manual` per run, every penetration, ties included
//! (brief M2 §3).

use nsd_rec_classify::classify;
use nsd_rec_model::{
    to_json_bytes, ClassifyConfig, Geometry, ReadConfig, SegmentConfig, ShapeConfig, ShapeKind,
    Shapes, Stitches,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::segment;
use nsd_rec_shape::shapes;
use nsd_rec_testkit::check;

fn chain(st: &Stitches) -> Shapes {
    let seg = segment(st, &SegmentConfig::default());
    let cl = classify(st, &seg, &ClassifyConfig::default());
    let sh = shapes(st, &cl, &ShapeConfig::default());
    let bytes = to_json_bytes(&sh);
    check::assert_valid("shapes", &bytes);
    check::assert_w7(&bytes);
    sh
}

#[test]
fn one_manual_per_run_with_the_ties() {
    let bytes =
        std::fs::read(check::repo_root().join("spec/recognition/examples/esempio.dst")).unwrap();
    let st = read_dst(&bytes, "esempio.dst", &ReadConfig::default()).unwrap();
    let sh = chain(&st);
    assert_eq!(sh.shapes.len(), 2);
    let s1 = &sh.shapes[0];
    assert_eq!((s1.id.as_str(), s1.run.as_str()), ("s1", "b1.r1"));
    assert_eq!(s1.kind, ShapeKind::Manual);
    assert_eq!(s1.cover, ["b1.r1.l1", "b1.r1.l2", "b1.r1.l3"]);
    assert!(s1.absorbed.is_empty());
    let Geometry::Manual { points } = &s1.geometry else {
        panic!("non manual");
    };
    // Records 0–12 of esempio.dst: start tie, running, end tie.
    let expected: Vec<[f64; 2]> = st.records[0..=12].iter().map(|r| [r.x, r.y]).collect();
    assert_eq!(points, &expected);
    let Geometry::Manual { points } = &sh.shapes[1].geometry else {
        panic!("non manual");
    };
    assert_eq!(points.len(), 35, "record 17–51");
}

/// Every penetration of every file is a point of exactly one shape, in order.
#[test]
fn every_file_keeps_every_penetration() {
    for f in check::dst_files() {
        let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
        let sh = chain(&st);
        let all: Vec<[f64; 2]> = sh
            .shapes
            .iter()
            .flat_map(|s| match &s.geometry {
                Geometry::Manual { points } => points.clone(),
                _ => panic!("{}: solo manual in M2", f.name),
            })
            .collect();
        let pens: Vec<[f64; 2]> = st
            .records
            .iter()
            .filter(|r| r.command.is_penetration())
            .map(|r| [r.x, r.y])
            .collect();
        assert_eq!(all, pens, "{}", f.name);
    }
}
