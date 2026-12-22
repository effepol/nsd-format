//! Contract tests L.P.* (CONTRATTO.md §4.1) on files made by the testkit.
//! Every reading also runs G.1, G.3 and W.7.

use nsd_rec_model::{to_json_bytes, Command, ReadConfig, Stitches};
use nsd_rec_read_pes::{read_pes, ReadError};
use nsd_rec_testkit::check;
use nsd_rec_testkit::pes::Pes;
use proptest::prelude::*;

use Command::{Color, End, Jump, Stitch};

fn read_bytes(bytes: &[u8]) -> Stitches {
    let read = || read_pes(bytes, "prova.pes", &ReadConfig::default()).unwrap();
    let s = read();
    let out = to_json_bytes(&s);
    assert_eq!(out, to_json_bytes(&read()), "G.1");
    check::assert_valid("stitches", &out);
    check::assert_w7(&out);
    s
}

fn read(p: &Pes) -> Stitches {
    read_bytes(&p.build())
}

fn commands(s: &Stitches) -> Vec<Command> {
    s.records.iter().map(|r| r.command).collect()
}

fn positions(s: &Stitches) -> Vec<(f64, f64)> {
    s.records.iter().map(|r| (r.x, r.y)).collect()
}

fn codes(s: &Stitches) -> Vec<&str> {
    s.warnings.iter().map(|w| w.code.as_str()).collect()
}

fn trims(s: &Stitches) -> Vec<(usize, usize)> {
    s.trims.iter().map(|r| (r.0, r.1)).collect()
}

/// A file with the start point and the size of its stitches.
fn boxed(start: (i32, i32), size: (u16, u16)) -> Pes {
    Pes {
        start: Some(start),
        width: size.0,
        height: size.1,
        ..Pes::default()
    }
}

/// Every form of a value, byte by byte: 7 bits, 12 bits, the signs and the
/// ends of both ranges.
#[test]
fn l_p1_records() {
    let p = boxed((1000, 1000), (2000, 2000))
        .raw(&[0x3F, 0x40]) // +63, −64
        .raw(&[0x7F, 0x00]) // −1, 0
        .raw(&[0x80, 0x40, 0x8F, 0xBF]) // +64, −65
        .raw(&[0x87, 0xFF, 0x05]) // +2047 long, +5 short
        .raw(&[0x05, 0x88, 0x00]) // +5 short, −2048 long
        .raw(&[0x90, 0x0A, 0x9F, 0xF6]) // jump +10, −10
        .raw(&[0xA0, 0x0A, 0xAF, 0xF6]) // trim +10, −10
        .raw(&[0xFE, 0xB0, 0x02])
        .raw(&[0x01, 0x01])
        .raw(&[0xFF]);
    let s = read(&p);
    assert_eq!(
        commands(&s),
        [Stitch, Stitch, Stitch, Stitch, Stitch, Jump, Jump, Color, Stitch, End]
    );
    assert_eq!(
        positions(&s),
        [
            (6.3, -6.4),
            (6.2, -6.4),
            (12.6, -12.9),
            (217.3, -12.4),
            (217.8, -217.2),
            (218.8, -218.2),
            (219.8, -219.2),
            (219.8, -219.2),
            (219.9, -219.1),
            (219.9, -219.1),
        ]
    );
    assert_eq!(s.source.format, "pes");
    assert_eq!(s.header.label.as_deref(), Some("Prova"));
}

/// The sum is exact and the grid is 0.1 mm.
#[test]
fn l_p2_exact_sum() {
    let mut p = Pes::default();
    let (mut x, mut y, mut seed) = (0i64, 0i64, 7u64);
    let mut step = |max: i64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 33) as i64 % (2 * max + 1) - max) as i32
    };
    for i in 0..1000 {
        let max = if i % 3 == 0 { 2047 } else { 60 };
        let (dx, dy) = (step(max), step(max));
        x += i64::from(dx);
        y += i64::from(dy);
        p = p.st(dx, dy);
    }
    let s = read(&p.end());
    let last = s.records.last().unwrap();
    assert_eq!((last.x, last.y), (x as f64 / 10.0, y as f64 / 10.0));
    for r in &s.records {
        for v in [r.x, r.y] {
            let text = nsd_rec_model::format_number(v);
            assert!(text.split_once('.').is_none_or(|(_, d)| d.len() == 1));
        }
    }
}

/// The first four bytes after the stitch header are the start point, not a
/// record (Brother PE-Design, Wilcom, NOVAstitch).
#[test]
fn l_p3_start_point_is_not_a_record() {
    let s = read(&boxed((10, 20), (30, 40)).st(-10, -20).st(30, 40).end());
    assert_eq!(positions(&s)[..2], [(-1.0, -2.0), (2.0, 2.0)]);
    assert!(codes(&s).is_empty(), "{:?}", s.warnings);
    assert_eq!(s.header.fields.get("start"), Some("10 20"));

    // The centre of the declared size counts too: Premier+ and My Editor
    // declare the hoop, not the design.
    let s = read(
        &boxed((1500, 1000), (3000, 2000))
            .st(-10, -20)
            .st(30, 40)
            .end(),
    );
    assert_eq!(commands(&s), [Stitch, Stitch, End]);
    assert_eq!(codes(&s), ["header.extents"]);
}

/// pyembroidery leaves the start point out: there the first four bytes are
/// already a record.
#[test]
fn l_p4_start_point_missing() {
    let p = Pes {
        start: None,
        width: 10,
        height: 5,
        ..Pes::default()
    };
    let s = read(&p.clone().jump(-45, -69).st(3, 4).st(10, 5).end());
    assert_eq!(commands(&s), [Jump, Stitch, Stitch, End]);
    assert_eq!(positions(&s)[..2], [(-4.5, -6.9), (-4.2, -6.5)]);
    assert_eq!(codes(&s), ["pec.startMissing"]);

    // The first record is a stitch.
    let s = read(&p.st(3, 4).st(10, 5).end());
    assert_eq!(commands(&s), [Stitch, Stitch, End]);
    assert_eq!(codes(&s), ["pec.startMissing"]);
}

/// The cut is written: bit 0x20, also on a single record; jumps without it
/// are not a cut, however many.
#[test]
fn l_p5_declared_trims() {
    let s = read(&boxed((0, 0), (0, 0)).st(1, 0).trim(5, 0).st(1, 0).end());
    assert_eq!(trims(&s), [(1, 1)]);

    let mut p = Pes::default().st(1, 0);
    for _ in 0..5 {
        p = p.jump(5, 0);
    }
    assert!(read(&p.st(1, 0).end()).trims.is_empty());

    // One cut per group of jumps, whichever record carries the bit.
    let p = Pes::default().st(1, 0).jump(1, 0).trim(5, 0).trim(5, 0);
    let s = read(&p.st(1, 0).trim(0, 0).color().jump(9, 9).st(0, 0).end());
    assert_eq!(trims(&s), [(1, 3), (5, 5)]);
}

#[test]
fn l_p6_colours() {
    let p = Pes {
        colors: vec![5, 20, 5],
        ..Pes::default()
    };
    let s = read(&p.clone().st(1, 0).color().st(1, 0).color().st(1, 0).end());
    let blocks: Vec<_> = s.blocks.iter().map(|r| (r.0, r.1)).collect();
    assert_eq!(blocks, [(0, 1), (2, 3), (4, 5)]);
    let t = s.header.threads.as_ref().unwrap();
    let colors: Vec<&str> = t.iter().map(|t| t.color.as_str()).collect();
    assert_eq!(colors, ["#ed171f", "#000000", "#ed171f"]);
    assert!(!codes(&s).contains(&"header.coCount"));

    // More colours in the header than blocks.
    let s = read(&p.st(1, 0).end());
    assert!(codes(&s).contains(&"header.coCount"));

    let s = read(&Pes::default().color().st(1, 0).end());
    assert!(codes(&s).contains(&"color.empty"));
    assert_eq!(s.blocks.len(), 1);
}

/// End missing; last record cut in every possible place.
#[test]
fn l_p7_truncated() {
    let whole = Pes::default().st(1, 0).st(1, 0);
    let s = read(&whole);
    assert_eq!(codes(&s), ["end.missing"]);
    assert_eq!(s.records.len(), 2);

    let cases: [&[u8]; 5] = [
        &[0x05],
        &[0x90],
        &[0x90, 0x01],
        &[0x05, 0x90],
        &[0xFE, 0xB0],
    ];
    for tail in cases {
        let t = read(&whole.clone().raw(tail));
        assert!(codes(&t).contains(&"record.truncated"), "{tail:x?}");
        assert!(codes(&t).contains(&"end.missing"));
        assert_eq!(t.records, s.records, "{tail:x?}");
    }
}

/// Without an end the pictures after the stitches are not read as stitches.
#[test]
fn l_p8_pictures_are_not_stitches() {
    let mut file = Pes::default().st(1, 0).st(1, 0).build();
    file.extend_from_slice(&[0; 228]);
    let s = read_bytes(&file);
    assert_eq!(s.records.len(), 2);
    assert!(codes(&s).contains(&"end.missing"));
}

#[test]
fn l_p9_version_and_block() {
    let mut p = Pes::default().st(0, 0).end();
    assert!(codes(&read(&p)).is_empty());
    p.version = "0999".to_owned();
    assert_eq!(codes(&read(&p)), ["header.version"]);
    p.version = "PEC".to_owned();
    let s = read(&p);
    assert!(codes(&s).is_empty());
    assert_eq!(s.records.len(), 2);

    // A wrong pointer: the block is found by its own bytes.
    p.version = "0001".to_owned();
    for pointer in [0u32, 13, 100_000, u32::MAX] {
        let mut file = p.build();
        file[8..12].copy_from_slice(&pointer.to_le_bytes());
        let s = read_bytes(&file);
        assert_eq!(codes(&s), ["pec.offset"], "{pointer}");
        assert_eq!(s.records.len(), 2);
    }
}

#[test]
fn l_p10_nothing_to_read() {
    let read = |b: &[u8]| read_pes(b, "a.pes", &ReadConfig::default());
    assert_eq!(read(b""), Err(ReadError::Empty));
    assert_eq!(read(b"#PES0001"), Err(ReadError::NoRecords));
    assert_eq!(read(b"non un ricamo"), Err(ReadError::NoRecords));
    let file = Pes::default().build();
    assert_eq!(read(&file), Err(ReadError::NoRecords));
}

/// Bit 0x40, never seen in a file: read anyway, with a warning.
#[test]
fn l_p11_invalid_flag() {
    let s = read(&Pes::default().raw(&[0xC0, 0x05, 0x00]).end());
    assert_eq!(positions(&s)[0], (0.5, 0.0));
    assert!(codes(&s).contains(&"record.invalid"));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 10_000, ..ProptestConfig::default() })]

    /// G.5: random bytes, alone, after a signature, or as records.
    #[test]
    fn g5_random_files_never_panic(
        tail in proptest::collection::vec(any::<u8>(), 0..=2048),
        kind in 0..4,
        cut in 0usize..4096,
    ) {
        let mut file = match kind {
            0 => tail,
            1 => [b"#PES0001", &tail[..]].concat(),
            2 => [b"#PEC0001", &tail[..]].concat(),
            _ => Pes::default().raw(&tail).build(),
        };
        file.truncate(cut.max(1));
        let cfg = ReadConfig::default();
        let read = || read_pes(&file, "casuale.pes", &cfg);
        prop_assert_eq!(read(), read());
    }
}
