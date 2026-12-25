//! Regions (CONTRATTO.md §2.2, §4.2, §4.2 bis): S.3–S.5 and S.7 read on the
//! regions, K.1 (native part), K.2, K.3 and the boards the Signor Poletti
//! corrected on 15/12.

use std::collections::BTreeSet;

use nsd_rec_model::{
    to_json_bytes, CoverageConfig, ReadConfig, Region, RegionRun, Regions, Stitches,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::regions;
use nsd_rec_testkit::{check, synth::Seq};

fn paint(st: &Stitches) -> Regions {
    let cfg = CoverageConfig::default();
    let out = regions(st, &cfg);
    let bytes = to_json_bytes(&out);
    assert_eq!(bytes, to_json_bytes(&regions(st, &cfg)), "G.1");
    check::assert_valid("regions", &bytes);
    assert_s7(st, &out);
    out
}

/// S.7: every penetration in one region or in the service, once.
fn assert_s7(st: &Stitches, r: &Regions) {
    let mut owner = vec![0u32; st.records.len()];
    for run in runs(r) {
        let all = run.regions.iter().flat_map(|a| &a.records);
        for range in all.chain(&run.service) {
            assert!(run.records.0 <= range.0 && range.0 <= range.1 && range.1 <= run.records.1);
            owner[range.0..=range.1].iter_mut().for_each(|n| *n += 1);
        }
    }
    for (i, rec) in st.records.iter().enumerate() {
        if rec.command.is_penetration() {
            assert_eq!(owner[i], 1, "S.7: record {i}");
        }
    }
}

fn runs(r: &Regions) -> impl Iterator<Item = &RegionRun> {
    r.blocks.iter().flat_map(|b| &b.runs)
}

fn all(r: &Regions) -> Vec<&Region> {
    runs(r).flat_map(|r| &r.regions).collect()
}

fn synth(seq: &Seq) -> (Stitches, Regions) {
    let bytes = nsd_rec_testkit::build(&seq.desc()).unwrap();
    let st = read_dst(&bytes, "prova.dst", &ReadConfig::default()).unwrap();
    let r = paint(&st);
    (st, r)
}

fn truth(name: &str) -> Regions {
    let f = check::truth_file(name);
    paint(&read_dst(&f.dst_bytes(), &f.file_name(), &ReadConfig::default()).unwrap())
}

fn real(prefix: &str) -> Regions {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(prefix))
        .unwrap();
    paint(&read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap())
}

/// The region that holds record `i`.
fn region_of(r: &Regions, i: usize) -> Option<&Region> {
    all(r)
        .into_iter()
        .find(|a| a.records.iter().any(|k| k.0 <= i && i <= k.1))
}

/// S.3: ties and running stitch make no region, whatever the density of the
/// painted line.
#[test]
fn s3_lines_are_service() {
    let mut s = Seq::new();
    s.st(0, 0).half_tie((1000, 0), 10).run_to(200, 0, 25);
    s.half_tie((-1000, 0), 10);
    assert!(all(&synth(&s).1).is_empty());
    for file in ["511", "512", "513"] {
        assert!(all(&real(file)).is_empty(), "{file}");
    }
}

/// S.4: centre underlay there and back, then a 40 × 4 mm satin: one region,
/// the underlay is service.
#[test]
fn s4_underlay_is_service() {
    let mut s = Seq::new();
    s.st(0, 20).run_to(400, 20, 25).run_to(0, 20, 25);
    let first = s.stitches;
    s.satin_x(0, 0, 400, 40, 4);
    let (_, r) = synth(&s);
    let a = all(&r);
    assert_eq!(a.len(), 1);
    let start = a[0].records[0].0;
    assert!(start.abs_diff(first) <= 1, "{start} invece di {first}");
    assert!((a[0].area - 164.0).abs() < 8.0, "area {}", a[0].area);
}

/// S.5: satin, then tatami, in the same run: two regions.
#[test]
fn s5_satin_and_fill() {
    let r = real("515");
    assert_eq!(all(&r).len(), 2);
}

/// S.7 and G.3 on every file of the collection and every truth file.
#[test]
fn s7_every_file() {
    for f in check::dst_files() {
        paint(&read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap());
    }
    for f in check::truth_files() {
        paint(&read_dst(&f.dst_bytes(), &f.file_name(), &ReadConfig::default()).unwrap());
    }
}

/// K.2: a satin with contour, zigzag or centre underlay is one region.
#[test]
fn k2_one_region_per_column() {
    for name in [
        "satin-colonna",
        "satin-centrale",
        "satin-contorno",
        "satin-contorno-zigzag",
        "satin-zigzag",
        "satin-curvo",
        "satin-elle",
        "satin-ci",
        "satin-spezzato",
    ] {
        assert_eq!(all(&truth(name)).len(), 1, "{name}");
    }
}

/// K.3: the bowl of the R of 602, whole and split stitches in turn, is in
/// one region with the rest of the letter.
#[test]
fn k3_r_of_602() {
    let r = real("602");
    let per_run: Vec<usize> = runs(&r).map(|r| r.regions.len()).collect();
    assert_eq!(per_run, [1, 1, 1, 2]);
    let ids: BTreeSet<&str> = (480..=540)
        .map(|i| region_of(&r, i).expect("nella R").id.as_str())
        .collect();
    assert_eq!(ids.len(), 1);
}

/// Board 507: one region, the centre underlay (records 8–40) is service.
#[test]
fn board_507() {
    let r = real("507");
    assert_eq!(all(&r).len(), 1);
    assert!((8..=40).all(|i| region_of(&r, i).is_none()));
}

/// Boards 508 and 509: the same four regions, with or without the zigzag
/// underlay, and the zigzag is in none of them.
#[test]
fn boards_508_509() {
    let (a, b) = (real("508"), real("509"));
    let areas = |r: &Regions| all(r).iter().map(|a| a.area).collect::<Vec<_>>();
    let (x, y) = (areas(&a), areas(&b));
    assert_eq!((x.len(), y.len()), (4, 4));
    for (p, q) in x.iter().zip(&y) {
        assert!((p - q).abs() / p < 0.01, "{p} e {q}");
    }
    for i in (600..=750).chain(1355..=1465) {
        assert!(region_of(&b, i).is_none(), "zigzag: record {i}");
    }
}

/// Board 604: 24 regions, as many as the pieces of the flag.
#[test]
fn board_604() {
    assert_eq!(all(&real("604")).len(), 24);
}

/// Board 605: the border is a ring; the oval drawing, stars and zigzag
/// (records 3112–3392) is service; the small B has no hole in its corner.
#[test]
fn board_605() {
    let r = real("605");
    let border = region_of(&r, 7000).unwrap();
    assert_eq!(border.holes.len(), 1);
    assert!((3160..=3390).all(|i| region_of(&r, i).is_none()));
    let b = region_of(&r, 5470).unwrap();
    assert!((5476..=5490).all(|i| region_of(&r, i).map(|a| &a.id) == Some(&b.id)));
}

/// Board 605, small BABBINI: the last two stitches of the A go straight on to
/// the B, in the direction of its stitches. They are the way between the two
/// letters, so the letters are two regions.
#[test]
fn board_605_small_a_and_b() {
    let r = real("605");
    let a = region_of(&r, 5590).unwrap();
    let b = region_of(&r, 5660).unwrap();
    assert_ne!(a.id, b.id);
    assert!(region_of(&r, 5603).is_none());
    // Seven letters, seven regions.
    let letters = runs(&r).find(|r| r.id == "b5.r1").unwrap();
    assert_eq!(letters.regions.len(), 7);
}

/// The way to the next letter keeps nothing together in 003 either: R and A
/// of SARA, L and E of ELENA.
#[test]
fn letters_of_003() {
    let r = real("003");
    let id = |i: usize| region_of(&r, i).unwrap().id.clone();
    assert_ne!(id(1850), id(2060));
    assert_ne!(id(3760), id(3950));
}

/// Board 612: a serif sewn in two halves is one region, not the leg's.
#[test]
fn board_612() {
    let r = real("612");
    let id = |i: usize| region_of(&r, i).map(|a| a.id.clone());
    for (first, second, leg) in [(11025, 11045, 11200), (15133, 15150, 15300)] {
        assert!(id(first).is_some());
        assert_eq!(id(first), id(second), "grazia {first}");
        assert_ne!(id(first), id(leg), "gamba {leg}");
    }
}

/// Board of the stitches that stick out: a column goes on into its tip, even
/// under 1 mm (601), and keeps the stitches of its own zigzag that are
/// longer than the others (010) or next to a gap (605).
#[test]
fn board_tips() {
    let r = real("601");
    for i in [7133, 10155] {
        assert!(region_of(&r, i).is_some(), "601 record {i}");
    }
    let r = real("010");
    for i in [78, 85] {
        assert!(region_of(&r, i).is_some(), "010 record {i}");
    }
    assert!(region_of(&real("605"), 5683).is_some());
    // The way to the crossbar of the A leans 55° from its stitches.
    assert!(region_of(&real("508"), 135).is_none());
    assert!(region_of(&real("509"), 256).is_none());
    // The drawn lines of the portrait are no column.
    assert!(region_of(&real("603"), 2016).is_none());
}

/// A satin that ends in a point is one region down to the point, and the
/// centre underlay under it stays service.
#[test]
fn satin_with_a_point() {
    let mut s = Seq::new();
    s.st(0, 0).run_to(300, 0, 25).run_to(0, 0, 25);
    let mut top = true;
    for x in (0..=300).step_by(2) {
        let h = 3 + 17 * (300 - x) / 300;
        s.st(x, if top { h } else { -h });
        top = !top;
    }
    let (st, r) = synth(&s);
    assert_eq!(all(&r).len(), 1);
    let last = st.records.iter().rposition(|r| r.command.is_penetration());
    assert!(region_of(&r, last.unwrap() - 2).is_some());
    assert!(region_of(&r, 12).is_none());
}

/// A satin that narrows at once from 1.4 to 0.4 mm goes on to its last row (the
/// foot of a G, the end of its crossbar): the direction of a row is that of two
/// stitches, one alone leans by half a step. The tip was left to a line.
#[test]
fn a_column_goes_on_in_a_narrow_tip() {
    for (width, step, lean) in [(4, 1, 2), (4, 2, 1), (7, 3, 2)] {
        let mut s = Seq::new();
        s.st(0, 0);
        let mut y = 2;
        for _ in 0..14 {
            s.st(20, y).st(34, y + step);
            y += 2 * step;
        }
        for k in 0..7 {
            s.st(34 - width + (k + 1) % 2, y + lean).st(34, y + step);
            y += 2 * step;
        }
        let (_, r) = synth(&s);
        let own = &all(&r)[0].records;
        let last = own.iter().map(|r| r.1).max();
        assert_eq!(last, Some(s.stitches - 1), "{width} {step} {lean}: {own:?}");
    }
}
