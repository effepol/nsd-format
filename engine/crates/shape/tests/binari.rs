//! Rails and direction lines of the columns (CONTRATTO.md §2.4, M3B; boards
//! of 15/12): few lines, where the column turns or changes width, with the
//! direction of the stitches sewn.

use nsd_rec_classify::covers::{covers, Kind};
use nsd_rec_model::{Config, Point};
use nsd_rec_shape::columns::{columns, Column};
use nsd_rec_shape::fit::{fit_satin, SatinFit};
use nsd_rec_shape::fit_config;
use nsd_rec_testkit::check;

/// The satin columns of a file with their rails.
fn real(file: &str) -> Vec<(Column, SatinFit)> {
    let cfg = Config::default();
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(file))
        .expect("DST");
    let st = nsd_rec_read_dst::read_dst(&f.bytes(), &f.file_name(), &cfg.read).expect("DST valido");
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let fc = fit_config(&cfg.shape);
    (covers(&st, &rg, &cfg).covers.iter())
        .filter(|c| c.kind != Kind::Fill)
        .flat_map(|c| columns(&st, &c.records, cfg.coverage.direction_break, &cfg.columns))
        .filter(|c| !c.underlay)
        .map(|c| {
            let (a, b) = c.rails();
            let fit = fit_satin(&a, &b, &fc);
            (c, fit)
        })
        .collect()
}

fn at(c: &[(Column, SatinFit)], record: usize) -> &(Column, SatinFit) {
    c.iter()
        .find(|c| c.0.pieces.iter().any(|r| r.0 <= record && record <= r.1))
        .expect("column")
}

fn lines(f: &SatinFit) -> Vec<(Point, Point)> {
    f.rungs.iter().map(|&i| (f.a[i], f.b[i])).collect()
}

fn angle((p, q): &(Point, Point)) -> f64 {
    libm::atan2(q[1] - p[1], q[0] - p[0])
        .to_degrees()
        .rem_euclid(180.0)
}

/// The thin stem of the X is sewn level: its lines are level, not square to
/// the stem.
#[test]
fn oblique_stem_of_612() {
    let c = real("612");
    let (_, f) = at(&c, 15440);
    for l in lines(f) {
        let a = angle(&l);
        assert!(a.min(180.0 - a) <= 10.0, "{a}");
    }
}

/// The K: the arm is one column, the leg another.
#[test]
fn arm_and_leg_of_612() {
    let c = real("612");
    assert_eq!(at(&c, 8470).0, at(&c, 8510).0);
    assert_ne!(at(&c, 8510).0, at(&c, 8560).0);
}

/// No line crosses another one and no side jumps across the letter: stem
/// and bar of the B are parallel, but do not face each other.
#[test]
fn letters_of_508() {
    let c = real("508");
    let all: usize = c.iter().map(|c| c.1.rungs.len()).sum();
    assert!(all <= 24, "{all} lines");
    for (column, f) in &c {
        let (a, b) = column.rails();
        for path in &f.paths {
            for w in path.nodes.windows(2) {
                let (p, q) = (w[0].p, w[1].p);
                let (o, i) = (w[0].o.unwrap_or(p), w[1].i.unwrap_or(q));
                for k in 1..8 {
                    let t = f64::from(k) / 8.0;
                    let v = 1.0 - t;
                    let x: Vec<f64> = (0..2)
                        .map(|d| {
                            v * v * v * p[d]
                                + 3.0 * v * v * t * o[d]
                                + 3.0 * v * t * t * i[d]
                                + t * t * t * q[d]
                        })
                        .collect();
                    let near = a.iter().chain(&b);
                    let near = near.map(|s| libm::hypot(s[0] - x[0], s[1] - x[1]));
                    let near = near.fold(f64::INFINITY, f64::min);
                    assert!(near <= 1.0, "{x:?} {near}");
                }
            }
        }
    }
}

/// The fans of G and S of 602 turn around one point, whatever the short
/// stitches: few lines.
#[test]
fn fans_of_602() {
    let c = real("602");
    assert!(at(&c, 2000).1.rungs.len() <= 7, "G");
    assert!(at(&c, 3700).1.rungs.len() <= 7, "S");
}

/// The stems of B, K, P and Y of 612 reach the serif: their first row, as wide
/// as the serif lets them, is the first line.
#[test]
fn stems_of_612_reach_the_serif() {
    let c = real("612");
    for (letter, record, y) in [
        ("B", 1160, -44.3),
        ("K", 8340, -44.2),
        ("P", 12680, -12.9),
        ("Y left", 16090, 18.1),
        ("Y right", 16160, 18.1),
    ] {
        let l = lines(&at(&c, record).1);
        let ends = [l[0], l[l.len() - 1]];
        let on = |q: &Point| (q[1] - y).abs() < 0.11;
        assert!(
            ends.iter().any(|(p, q)| on(p) && on(q)),
            "{letter} {ends:?}"
        );
    }
}

/// A leaning leg sewn level all along (W of 611 and 612) keeps its stitches
/// level (Signor Poletti, 15/12); one whose stitches turn little by little is
/// squared (the band of 604).
#[test]
fn constant_lean_is_kept() {
    for (file, record) in [("611", 7090), ("612", 13240)] {
        let c = real(file);
        for l in lines(&at(&c, record).1) {
            let a = angle(&l);
            assert!(a.min(180.0 - a) <= 8.0, "{file}: {a}");
        }
    }
    let c = real("604");
    let l = lines(&at(&c, 12500).1);
    let square = l
        .iter()
        .map(angle)
        .filter(|a| (a - 121.0).abs() <= 8.0 || (a - 59.0).abs() <= 8.0);
    assert!(
        square.count() >= 1,
        "{:?}",
        l.iter().map(angle).collect::<Vec<_>>()
    );
}
