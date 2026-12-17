//! Clean outlines (CONTRATTO.md §2.4): the boards the Signor Poletti
//! corrected on 15/12, F.3 and F.4.

use nsd_rec_model::{Config, Point, Region, Stitches};
use nsd_rec_read_dst::read_dst;
use nsd_rec_shape::geom::{dist, point_polyline};
use nsd_rec_shape::outline::{region_outlines, Outline};
use nsd_rec_testkit::check;

fn real(prefix: &str) -> (Stitches, Vec<Region>) {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(prefix))
        .unwrap();
    let cfg = Config::default();
    let st = read_dst(&f.bytes(), &f.file_name(), &cfg.read).unwrap();
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let runs = rg.blocks.into_iter().flat_map(|b| b.runs);
    (st, runs.flat_map(|r| r.regions).collect())
}

fn outlines(prefix: &str, id: &str, fill: bool) -> Vec<Outline> {
    let (st, rg) = real(prefix);
    let r = rg.iter().find(|r| r.id == id).unwrap();
    region_outlines(&st, r, fill, &Config::default().outline)
}

fn corners(o: &Outline) -> Vec<Point> {
    let nodes = o.path.nodes.iter().zip(&o.corners);
    nodes.filter(|n| *n.1).map(|n| n.0.p).collect()
}

fn straight(o: &Outline) -> bool {
    o.path.nodes.iter().all(|n| n.i.is_none() && n.o.is_none())
}

fn corner_near(o: &Outline, p: Point, r: f64) -> bool {
    corners(o).iter().any(|c| dist(*c, p) <= r)
}

fn area(o: &Outline) -> f64 {
    let s = o.sampled();
    let cross = s.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]);
    (cross.sum::<f64>() / 2.0).abs()
}

/// Six sharp corners, six straight square sides.
#[test]
fn board_507() {
    let o = &outlines("507", "b1.r1.a1", false)[0];
    assert_eq!(corners(o).len(), 6);
    assert_eq!(o.path.nodes.len(), 6);
    assert!(straight(o));
    let c = corners(o);
    for k in 0..6 {
        let (a, b) = (c[k], c[(k + 1) % 6]);
        let (dx, dy) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
        assert!(dx.min(dy) <= 0.1, "{a:?} {b:?}");
    }
}

/// The A straight to its rebuilt corners; the B with straight sides that end
/// in a node where the curve begins; the corner of its upper hole is kept.
#[test]
fn board_509() {
    let a = &outlines("509", "b1.r1.a2", false)[0];
    assert_eq!(corners(a).len(), 7);
    assert!(straight(a));
    let b = outlines("509", "b1.r1.a3", false);
    let b = if b.len() == 3 {
        b
    } else {
        panic!("{}", b.len())
    };
    assert_eq!(corners(&b[0]).len(), 3);
    for o in &b {
        // From the stem, both horizontal sides are lines.
        let nodes = &o.path.nodes;
        let lines = nodes.iter().filter(|n| n.o.is_none()).count();
        assert!(lines >= 3, "{lines}");
    }
    assert_eq!(b.iter().skip(1).map(|o| corners(o).len()).sum::<usize>(), 5);
}

/// The handle and the hole of the brush are curves, and so is the side from
/// the bristles to the handle; the bar of the G meets its bowl in a corner.
#[test]
fn board_602() {
    let brush = outlines("602", "b3.r1.a2", true);
    assert_eq!(corners(&brush[0]).len(), 4, "{:?}", corners(&brush[0]));
    assert!(corners(&brush[1]).is_empty());
    let g = &outlines("602", "b2.r1.a1", false)[0];
    assert!(corner_near(g, [-20.7, 2.5], 0.6), "{:?}", corners(g));
    assert_eq!(corners(g).len(), 6, "{:?}", corners(g));
}

/// The outer edge of the border was drawn rounded, the inner one sharp.
#[test]
fn board_604() {
    let o = outlines("604", "b4.r1.a1", false);
    assert!(corners(&o[0]).is_empty());
    assert_eq!(corners(&o[1]).len(), 4);
    assert!(straight(&o[1]));
    assert!(o[0].path.nodes.iter().any(|n| n.o.is_some()));
}

/// F.3: a 30 × 30 mm square.
#[test]
fn f3_square() {
    let o = &outlines("501-quadrato-tatami", "b1.r1.a1", true)[0];
    assert_eq!(corners(o).len(), 4, "{:?}", o.path.nodes);
    assert!((area(o) / 900.0 - 1.0).abs() <= 0.02, "{}", area(o));
}

/// F.4: a ring, 40 mm wide with a 15 mm hole (505).
#[test]
fn f4_ring() {
    let o = outlines("505", "b1.r1.a1", true);
    assert_eq!(o.len(), 2);
    for (o, d) in o.iter().zip([40.0, 15.0]) {
        assert!(corners(o).is_empty());
        let found = 2.0 * (area(o) / std::f64::consts::PI).sqrt();
        assert!((found - d).abs() <= 0.3, "{found} {d}");
    }
}

/// Every region of every file: the outline exists, is the same twice, and
/// stays near the painted edge.
#[test]
fn every_file() {
    let cfg = Config::default();
    for f in check::dst_files() {
        let st = read_dst(&f.bytes(), &f.file_name(), &cfg.read).unwrap();
        let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
        for r in rg
            .blocks
            .iter()
            .flat_map(|b| &b.runs)
            .flat_map(|r| &r.regions)
        {
            let o = region_outlines(&st, r, false, &Config::default().outline);
            assert_eq!(
                o,
                region_outlines(&st, r, false, &Config::default().outline),
                "G.1 {} {}",
                f.name,
                r.id
            );
            assert!(!o.is_empty(), "{} {}", f.name, r.id);
            let s = o[0].sampled();
            let mut far: Vec<f64> = r.outline.iter().map(|p| point_polyline(*p, &s).0).collect();
            far.sort_by(f64::total_cmp);
            let most = far[(far.len() - 1) * 95 / 100];
            if most > 0.6 {
                println!(
                    "{} {} {most:.2} max {:.2}",
                    f.name,
                    r.id,
                    far[far.len() - 1]
                );
            }
            assert!(most <= 2.0, "{} {} {most}", f.name, r.id);
        }
    }
}

/// The star of 601: ten corners and straight sides to the tips.
#[test]
fn star_of_601() {
    let (st, rg) = real("601");
    let stars: Vec<_> = rg
        .iter()
        .flat_map(|r| region_outlines(&st, r, false, &Config::default().outline))
        .filter(|o| corners(o).len() == 10 && area(o) > 800.0)
        .collect();
    assert!(!stars.is_empty());
    for o in &stars {
        let c: Vec<_> = o.path.nodes.iter().map(|n| (n.p, n.o.is_some())).collect();
        assert!(straight(o), "{c:?}");
    }
}
