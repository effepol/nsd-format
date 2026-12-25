//! Columns (CONTRATTO.md §2.4, K.6): the boards the Signor Poletti corrected
//! on 15/12.

use nsd_rec_classify::covers::{covers, Kind};
use nsd_rec_model::Config;
use nsd_rec_read_dst::read_dst;
use nsd_rec_shape::columns::{columns, Column};
use nsd_rec_testkit::check;

/// The columns of every satin cover of a file, with the name of the cover.
fn real(prefix: &str) -> Vec<(String, Vec<Column>)> {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(prefix))
        .unwrap();
    let cfg = Config::default();
    let st = read_dst(&f.bytes(), &f.file_name(), &cfg.read).unwrap();
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let out = covers(&st, &rg, &cfg);
    let satin = out.covers.into_iter().filter(|c| c.kind != Kind::Fill);
    satin
        .map(|c| {
            (
                c.id,
                columns(&st, &c.records, cfg.coverage.direction_break, &cfg.columns),
            )
        })
        .collect()
}

fn counts(prefix: &str) -> Vec<usize> {
    real(prefix).iter().map(|c| c.1.len()).collect()
}

/// The corner of the L is sewn as a fan: one column.
#[test]
fn board_507() {
    assert_eq!(counts("507"), [1]);
}

/// Crossbar, two legs, the B in one column (its bowl is sewn in two pieces
/// that meet), the C.
#[test]
fn boards_508_509() {
    for f in ["508", "509"] {
        let c = real(f);
        let n: Vec<usize> = c.iter().map(|c| c.1.len()).collect();
        assert_eq!(n, [1, 2, 1, 1], "{f}");
        assert_eq!(c[2].1[0].pieces.len(), 2, "{f}");
    }
}

/// R: its leg, and the stem with the bowl. G, S, strip and ring: one.
#[test]
fn board_602() {
    assert_eq!(counts("602"), [2, 1, 1, 1, 1]);
}

/// The zigzag underlay of split stitches inside the cover is told apart.
#[test]
fn underlay_of_510() {
    let c = &real("510")[0].1;
    let cover: Vec<_> = c.iter().filter(|c| !c.underlay).collect();
    assert_eq!(
        cover.len(),
        1,
        "{:?}",
        c.iter().map(|c| &c.pieces).collect::<Vec<_>>()
    );
    assert!(cover[0].pieces.iter().all(|r| r.0 >= 514));
    assert!(c.iter().any(|c| c.underlay));
}

/// K.6 on the alphabet with serifs: serifs and stems sewn in two halves are
/// one column; M and W have four legs, N and K three, V, A and Y two, X three so that its crossing is not double (the stem of the Y goes on into an arm).
#[test]
fn board_612() {
    let c = real("612");
    let of = |id: &str| c.iter().find(|c| c.0 == id).unwrap().1.len();
    for (id, n) in [
        ("b1.r1.a1", 1),
        ("b1.r1.a2", 2),
        ("b1.r2.a3", 1),
        ("b1.r8.a3", 1),
        ("b1.r11.a3", 3),
        ("b1.r13.a2", 4),
        ("b1.r14.a3", 3),
        ("b1.r14.a1", 1),
        ("b1.r15.a1", 1),
        ("b1.r21.a1", 1),
        ("b1.r17.a1", 2),
        ("b1.r18.a2", 4),
        ("b1.r19.a1", 3),
        ("b1.r20.a1", 2),
    ] {
        assert_eq!(of(id), n, "{id}");
    }
}

/// The letters of BABBINI RACING: the B in one column, the A in two legs, the
/// N in three, the R in its stem with the bowl and its bar with the leg; no scrap of passes sewn back over a column.
#[test]
fn board_605() {
    let c = real("605");
    let n: Vec<usize> = c.iter().take(16).map(|c| c.1.len()).collect();
    assert_eq!(n, [1, 1, 2, 1, 1, 1, 3, 1, 2, 1, 2, 1, 1, 3, 1, 1]);
}

/// The tips of the star of 601, sewn with stitches long and short in turn, are
/// of its columns.
#[test]
fn star_of_601() {
    let c = real("601");
    let star = &c.iter().find(|c| c.0 == "b3.r1.a1").unwrap().1;
    for i in [4706, 4709, 5118, 5123] {
        let inside = |c: &Column| c.pieces.iter().any(|r| r.0 <= i && i <= r.1);
        assert!(star.iter().any(inside), "record {i}");
    }
}

/// Stem and arch of a small n, sewn one after the other around a bend with
/// stitches long and short in turn, are one column; the x is in three.
#[test]
fn letters_of_614() {
    let c = real("614");
    let of = |id: &str| c.iter().find(|c| c.0 == id).unwrap().1.len();
    assert_eq!(of("b1.r13.a4"), 1);
    assert_eq!(of("b1.r24.a3"), 3);
}

/// The last stitch of the first leg of the small A of 605 goes on to the top
/// of the other: it is not a row of the leg.
#[test]
fn leg_of_605() {
    let c = real("605");
    let leg = (c.iter().flat_map(|c| &c.1))
        .find(|c| {
            c.passes
                .iter()
                .any(|p| p.records.0 <= 5570 && p.records.1 >= 5570)
        })
        .unwrap();
    assert!(leg.passes.iter().all(|p| p.records.1 < 5578));
    assert!(leg.passes.iter().all(|p| p.width() < 1.6));
}

/// Every pass of a cover is in one column at most, and the columns are the
/// same twice.
#[test]
fn every_file() {
    for f in check::dst_files() {
        let c = real(&f.name);
        assert_eq!(c, real(&f.name), "G.1 {}", f.name);
        for (id, c) in &c {
            assert!(!c.is_empty(), "{} {id}", f.name);
            let mut records: Vec<_> = c
                .iter()
                .flat_map(|c| &c.passes)
                .map(|p| p.records)
                .collect();
            records.sort_unstable_by_key(|r| r.0);
            assert!(
                records.windows(2).all(|w| w[0].1 < w[1].0),
                "{} {id}",
                f.name
            );
        }
    }
}

/// The zigzag under the first letters of 020 goes on from one to the next:
/// no column sewn later is as long, but all of it is under their rows.
#[test]
fn zigzag_under_a_word_020() {
    for (name, c) in real("020") {
        let sparse = |c: &&Column| {
            let l: f64 = (c.passes.windows(2))
                .map(|w| {
                    let m =
                        |p: &nsd_rec_shape::columns::Pass, d: usize| 0.5 * (p.from[d] + p.to[d]);
                    libm::hypot(m(&w[1], 0) - m(&w[0], 0), m(&w[1], 1) - m(&w[0], 1))
                })
                .sum();
            c.passes.len() >= 20 && l > c.passes.len() as f64
        };
        for s in c.iter().filter(sparse) {
            assert!(s.underlay, "{name}: {:?}", s.pieces);
        }
    }
}

/// A serif sewn in two halves, from the left to the middle and from the right
/// to the middle, whose second half ends with a stub and two stitches back into
/// the leg: one column with the rows of both. The two were joined at the wrong
/// end, most rows of the second were lost, and the serif came out `manual`.
#[test]
fn a_serif_in_two_halves() {
    let mut s = nsd_rec_testkit::synth::Seq::new();
    s.st(0, 0);
    // Square rows, one every 0.3 mm, the way back aslant.
    for k in 0..4 {
        s.st(3 * k + 3, 8).st(3 * k + 3, 0);
    }
    let left = s.stitches;
    for y in [4, 5, 6] {
        s.st(30, y).st(15, 5);
    }
    s.st(33, 1);
    let from = s.stitches;
    let mut x = 33;
    for _ in 0..5 {
        s.st(x, 8).st(x - 3, 0);
        x -= 3;
    }
    // The stub, back, and out.
    s.st(x + 1, 2).st(x + 3, -3).st(x + 8, 2);
    let bytes = nsd_rec_testkit::build(&s.desc()).unwrap();
    let cfg = Config::default();
    let st = read_dst(&bytes, "grazia.dst", &cfg.read).unwrap();
    let records = [
        nsd_rec_model::Range(0, left - 1),
        nsd_rec_model::Range(from, s.stitches - 1),
    ];
    let c = columns(&st, &records, cfg.coverage.direction_break, &cfg.columns);
    let rows: Vec<usize> = c.iter().map(|c| c.passes.len()).collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0] >= 16, "{rows:?}");
}
