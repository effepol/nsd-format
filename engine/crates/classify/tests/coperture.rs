//! Covers and service (CONTRATTO.md §2.3): the boards the Signor Poletti
//! corrected on 15/12, and C.16.

use nsd_rec_classify::covers::{covers, Covers, Kind, Role, Underlay};
use nsd_rec_model::{Config, Stitches};
use nsd_rec_read_dst::read_dst;
use nsd_rec_testkit::{check, synth::Seq};

use Underlay::{Center, Contour, Fill, Zigzag};

fn run(st: &Stitches) -> Covers {
    let cfg = Config::default();
    let rg = nsd_rec_segment::regions(st, &cfg.coverage);
    let out = covers(st, &rg, &cfg);
    assert_eq!(out, covers(st, &rg, &cfg), "G.1");
    // Every penetration has one place: a cover or a role.
    let mut n = vec![0; st.records.len()];
    let of_covers = out.covers.iter().flat_map(|c| &c.records);
    for r in of_covers.chain(out.service.iter().map(|s| &s.records)) {
        n[r.0..=r.1].iter_mut().for_each(|k| *k += 1);
    }
    for (i, r) in st.records.iter().enumerate() {
        if r.command.is_penetration() {
            assert_eq!(n[i], 1, "record {i}");
        }
    }
    out
}

fn real(prefix: &str) -> Covers {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(prefix))
        .unwrap();
    run(&read_dst(&f.bytes(), &f.file_name(), &Config::default().read).unwrap())
}

fn truth(name: &str) -> Covers {
    let f = check::truth_file(name);
    run(&read_dst(&f.dst_bytes(), &f.file_name(), &Config::default().read).unwrap())
}

fn kinds(c: &Covers) -> Vec<Kind> {
    c.covers.iter().map(|c| c.kind).collect()
}

fn at(c: &Covers, record: usize) -> &nsd_rec_classify::covers::Cover {
    c.covers
        .iter()
        .find(|c| c.records.iter().any(|r| r.0 <= record && record <= r.1))
        .unwrap()
}

fn visible(c: &Covers) -> Vec<(usize, usize)> {
    c.service
        .iter()
        .filter(|s| s.role == Role::Running)
        .map(|s| (s.records.0, s.records.1))
        .collect()
}

fn has_tie(c: &Covers) -> bool {
    c.service.iter().any(|s| s.role == Role::Tie)
}

/// C.1: running stitch alone stays visible.
#[test]
fn lines_are_visible_running() {
    for f in ["511", "512", "513"] {
        let c = real(f);
        assert!(c.covers.is_empty(), "{f}");
        assert!(!visible(&c).is_empty(), "{f}");
    }
}

#[test]
fn board_507() {
    let c = real("507");
    assert_eq!(kinds(&c), [Kind::Satin]);
    assert_eq!(c.covers[0].underlay, [Center]);
    assert!(has_tie(&c));
    assert!(visible(&c).is_empty());
}

/// The pass along the middle of some columns is the way, not underlay.
#[test]
fn boards_508_509() {
    for (f, want) in [("508", vec![Contour]), ("509", vec![Contour, Zigzag])] {
        let c = real(f);
        assert_eq!(kinds(&c), [Kind::Satin; 4], "{f}");
        for a in &c.covers {
            assert_eq!(a.underlay, want, "{f} {}", a.id);
        }
        assert!(visible(&c).is_empty(), "{f}");
    }
}

#[test]
fn board_515() {
    assert_eq!(kinds(&real("515")), [Kind::Satin, Kind::Fill]);
}

/// Whole letters are satin, the brush is a satin ring and a fill; the centre
/// walk is decided per colour.
#[test]
fn board_602() {
    let c = real("602");
    use Kind::{Fill as F, Satin as S, SplitSatin as P};
    assert_eq!(kinds(&c), [P, P, P, S, S, F]);
    let u: Vec<&[Underlay]> = c.covers.iter().map(|c| &c.underlay[..]).collect();
    assert_eq!(u[0], [Center, Contour]);
    assert_eq!(u[1], [Contour]);
    assert_eq!(u[2], [Contour]);
    assert_eq!(u[3], [Center, Contour]);
    assert_eq!(u[4], [Contour]);
    assert_eq!(u[5], [Fill]);
    assert!(visible(&c).is_empty());
}

/// Fields and cross are fills, bands split satin, borders satin. Two of the
/// narrow bands have no underlay in the file, and none is made up. No link
/// becomes an object, even hidden by another thread.
#[test]
fn board_604() {
    let c = real("604");
    let n = |k| c.covers.iter().filter(|c| c.kind == k).count();
    assert_eq!(n(Kind::Fill), 11);
    assert_eq!(n(Kind::SplitSatin), 8);
    assert_eq!(n(Kind::Satin), 5);
    for a in &c.covers {
        let want: &[Underlay] = match a.kind {
            Kind::Fill => &[Fill],
            _ if (11386..12233).contains(&a.records[0].0) => &[],
            _ => &[Center, Contour],
        };
        assert_eq!(a.underlay, want, "{}", a.id);
    }
    assert!(visible(&c).is_empty());
}

/// The drawing around the oval, with stars and zigzag, is one visible
/// running stitch.
#[test]
fn board_605() {
    let c = real("605");
    assert_eq!(c.covers.len(), 37);
    for i in [2500, 3950, 4050, 5200] {
        assert_eq!(at(&c, i).kind, Kind::Fill, "record {i}");
    }
    assert_eq!(c.covers.iter().filter(|c| c.kind == Kind::Fill).count(), 4);
    assert_eq!(
        c.covers.iter().filter(|c| c.kind == Kind::Satin).count(),
        33
    );
    for a in &c.covers {
        let want: &[Underlay] = match a.records[0].0 {
            _ if a.kind == Kind::Fill => &[],
            // The red line, and the two red rectangles: only the way under them.
            3401..=3900 | 851 | 1644 => &[],
            5444..=5950 => &[Zigzag],
            _ => &[Center],
        };
        assert_eq!(a.underlay, want, "{} {:?}", a.id, a.records[0]);
    }
    let v = visible(&c);
    assert_eq!(v.len(), 1);
    assert!(v[0].0.abs_diff(3112) <= 1 && v[0].1 == 3392, "{v:?}");
}

/// Same underlay under every column of the alphabets; a tie at the start of
/// every letter, none at the end.
#[test]
fn alphabets() {
    for f in ["611", "612", "614"] {
        let c = real(f);
        for a in &c.covers {
            assert_eq!(a.kind, Kind::Satin, "{f} {}", a.id);
            assert_eq!(a.underlay, [Contour, Zigzag], "{f} {}", a.id);
        }
        assert!(visible(&c).is_empty(), "{f}");
    }
    let c = real("612");
    let ties = c.service.iter().filter(|s| s.role == Role::Tie).count();
    assert_eq!(ties, 22);
}

/// A few stitches that come out of the shape and go back are dropped only if
/// they stay next to it: a short detail of 2–5 stitches is kept.
#[test]
fn stitches_that_stick_out() {
    // Out of the column by `out` and back, three stitches, between two
    // halves of its underlay.
    let detail = |out: i32| {
        let mut s = Seq::new();
        s.run_to(200, 20, 25)
            .run_to(200, 40 + out, 100)
            .run_to(210, 40 + out, 100)
            .run_to(210, 20, 100)
            .run_to(400, 20, 25)
            .run_to(0, 20, 25)
            .satin_x(0, 0, 400, 40, 4);
        let st = read_dst(
            &nsd_rec_testkit::build(&s.desc()).unwrap(),
            "e.dst",
            &Config::default().read,
        )
        .unwrap();
        visible(&run(&st)).len()
    };
    assert_eq!(detail(6), 0);
    assert_eq!(detail(30), 1);
    // 605: 0.2 mm out of the small letters. 603: lines of the portrait.
    assert_eq!(visible(&real("605")).len(), 1);
    assert!(visible(&real("603")).contains(&(2015, 2018)));
}

/// The colour decides a doubt by the number of its columns; at par, by their
/// area: a scrap does not weigh as much as a letter.
#[test]
fn the_colour_decides_a_doubt() {
    let c = real("015");
    assert_eq!(at(&c, 2800).underlay, [Center]);
    assert!(at(&c, 2800).doubtful);
}

/// The fronds on the right of 601 are fills, the widest with a direction that
/// turns; the leaf sewn next to it, and the leaves on the left, are satin.
#[test]
fn frond_of_601() {
    let c = real("601");
    for i in [9000, 9950, 10310, 11100, 11250, 12130, 12210] {
        assert_eq!(at(&c, i).kind, Kind::Fill, "record {i}");
    }
    for i in [8600, 6150, 7500, 13000] {
        assert_ne!(at(&c, i).kind, Kind::Fill, "record {i}");
    }
}

/// The truth files of the reference editor.
#[test]
fn truth_underlays() {
    for (name, want) in [
        ("satin-colonna", vec![]),
        ("satin-centrale", vec![Center]),
        ("satin-contorno", vec![Contour]),
        ("satin-zigzag", vec![Zigzag]),
        ("satin-contorno-zigzag", vec![Contour, Zigzag]),
    ] {
        let c = truth(name);
        assert_eq!(kinds(&c), [Kind::Satin], "{name}");
        assert_eq!(c.covers[0].underlay, want, "{name}");
    }
}

/// C.16: the short way between two columns is a link; a line sewn on top
/// along the edge of a cover is an object.
#[test]
fn c16_link_or_detail() {
    let mut s = Seq::new();
    s.satin_x(0, 0, 200, 40, 4).run_to(260, 0, 25);
    s.satin_x(260, 0, 200, 40, 4);
    let st = read_dst(
        &nsd_rec_testkit::build(&s.desc()).unwrap(),
        "c.dst",
        &Config::default().read,
    )
    .unwrap();
    let c = run(&st);
    assert_eq!(c.covers.len(), 2);
    assert!(visible(&c).is_empty());

    let mut s = Seq::new();
    s.satin_x(0, 0, 400, 40, 4)
        .run_to(400, 0, 25)
        .run_to(0, 0, 25)
        .run_to(0, 40, 20)
        .run_to(400, 40, 25);
    let st = read_dst(
        &nsd_rec_testkit::build(&s.desc()).unwrap(),
        "d.dst",
        &Config::default().read,
    )
    .unwrap();
    assert!(!visible(&run(&st)).is_empty());
}

/// The crown of 013: the fill (four points and the body) and the satin border
/// sewn right after it are two covers, and the fill has its own outline. The
/// star of 504, all fill, stays whole: the short rows of a tip go around
/// nothing.
#[test]
fn fill_and_border_013() {
    let c = real("013");
    assert_eq!(kinds(&c), [Kind::Fill, Kind::Satin]);
    for (i, kind) in [
        (50, Kind::Fill),
        (600, Kind::Fill),
        (800, Kind::Satin),
        (1400, Kind::Satin),
    ] {
        assert_eq!(at(&c, i).kind, kind, "{i}");
    }
    let own = c.covers[0].own.as_ref().unwrap();
    let wide = |r: &[nsd_rec_model::Point], d: usize| {
        let v = r.iter().map(|p| p[d]);
        v.clone().fold(f64::NEG_INFINITY, f64::max) - v.fold(f64::INFINITY, f64::min)
    };
    assert!(
        own.holes.is_empty() && wide(&own.outline, 0) > 25.0,
        "{own:?}"
    );
    assert!(
        own.direction.min(180.0 - own.direction) < 2.0,
        "{}",
        own.direction
    );
    assert_eq!(kinds(&real("504")), [Kind::Fill]);
}
