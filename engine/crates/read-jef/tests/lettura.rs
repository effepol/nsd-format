//! Contract tests L.J.* (CONTRATTO.md §4.1) on files made by the testkit.
//! Every reading also runs G.1, G.3 and W.7.

use nsd_rec_model::{to_json_bytes, Command, Config, ReadConfig, Stitches};
use nsd_rec_read_jef::{is_jef, read_jef, ReadError};
use nsd_rec_testkit::check;
use nsd_rec_testkit::jef::Jef;
use proptest::prelude::*;

use Command::{Color, End, Jump, Stitch};

fn read_with(bytes: &[u8], cfg: &ReadConfig) -> Stitches {
    let read = || read_jef(bytes, "prova.jef", cfg).unwrap();
    let s = read();
    let out = to_json_bytes(&s);
    assert_eq!(out, to_json_bytes(&read()), "G.1");
    check::assert_valid("stitches", &out);
    check::assert_w7(&out);
    s
}

fn read_bytes(bytes: &[u8]) -> Stitches {
    read_with(bytes, &ReadConfig::default())
}

fn read(j: &Jef) -> Stitches {
    read_bytes(&j.build())
}

fn commands(s: &Stitches) -> Vec<Command> {
    s.records.iter().map(|r| r.command).collect()
}

fn positions(s: &Stitches) -> Vec<(f64, f64)> {
    s.records.iter().map(|r| (r.x, r.y)).collect()
}

/// Codes of the warnings but the hoop, which every JEF gives.
fn codes(s: &Stitches) -> Vec<&str> {
    let codes: Vec<&str> = s.warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(codes.iter().filter(|c| **c == "header.hoop").count(), 1);
    codes.into_iter().filter(|c| *c != "header.hoop").collect()
}

fn trims(s: &Stitches) -> Vec<(usize, usize)> {
    s.trims.iter().map(|r| (r.0, r.1)).collect()
}

/// Bytes, signs and the ends of the range; the y of the file points up.
#[test]
fn l_j1_records() {
    let j = Jef::default()
        .raw(&[0x7F, 0x81]) // +127, −127
        .raw(&[0xFF, 0x01]) // −1, +1
        .raw(&[0x05, 0x80]) // +5, −128: 0x80 is a command only in x
        .raw(&[0x80, 0x02, 0x0A, 0xF6]) // jump +10, −10
        .raw(&[0x80, 0x01, 0x00, 0x00])
        .raw(&[0x01, 0x01])
        .raw(&[0x80, 0x10]);
    let s = read(&j);
    assert_eq!(
        commands(&s),
        [Stitch, Stitch, Stitch, Jump, Color, Stitch, End]
    );
    assert_eq!(
        positions(&s),
        [
            (12.7, 12.7),
            (12.6, 12.6),
            (13.1, 25.4),
            (14.1, 26.4),
            (14.1, 26.4),
            (14.2, 26.3),
            (14.2, 26.3),
        ]
    );
    assert!(codes(&s).is_empty(), "{:?}", s.warnings);
    assert_eq!(s.source.format, "jef");
}

#[test]
fn l_j2_exact_sum() {
    let mut j = Jef::default();
    let (mut x, mut y, mut seed) = (0i64, 0i64, 11u64);
    let mut step = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 33) % 255) as i32 - 127
    };
    for _ in 0..1000 {
        let (dx, dy) = (step(), step());
        x += i64::from(dx);
        y += i64::from(dy);
        j = j.st(dx, dy);
    }
    let s = read(&j.end());
    let last = s.records.last().unwrap();
    assert_eq!((last.x, last.y), (x as f64 / 10.0, -y as f64 / 10.0));
    assert!(codes(&s).is_empty(), "{:?}", s.warnings);
}

/// A jump of zero length is a written cut; several in a row are one
/// (NOVAstitch writes three).
#[test]
fn l_j3_zero_jumps_are_one_trim() {
    let one = Jef::default().st(1, 0).jump(0, 0).st(1, 0).end();
    assert_eq!(trims(&read(&one)), [(1, 1)]);

    let three = Jef::default().st(1, 0).jump(0, 0).jump(0, 0).jump(0, 0);
    assert_eq!(trims(&read(&three.clone().st(1, 0).end())), [(1, 3)]);

    // With the travel after them it is still one cut: no stitch in between.
    let travel = three.jump(100, 0).jump(100, 0).st(1, 0).end();
    assert_eq!(trims(&read(&travel)), [(1, 5)]);

    // Two cuts, a stitch apart.
    let two = Jef::default().st(1, 0).jump(0, 0).st(1, 0).jump(0, 0);
    assert_eq!(trims(&read(&two.st(1, 0).end())), [(1, 1), (3, 3)]);
}

/// Without a jump of zero length, `read.trimJumps` as in the DST.
#[test]
fn l_j4_trims_from_jumps() {
    let jumps = |n: usize| {
        let j = (0..n).fold(Jef::default().st(1, 0), |j, _| j.jump(5, 0));
        j.st(1, 0).end().build()
    };
    assert!(read_bytes(&jumps(2)).trims.is_empty());
    assert_eq!(trims(&read_bytes(&jumps(3))), [(1, 3)]);
    assert_eq!(trims(&read_bytes(&jumps(5))), [(1, 5)]);
    let four = Config::from_json("{\"read\":{\"trimJumps\":4}}").unwrap();
    assert!(read_with(&jumps(3), &four.read).trims.is_empty());
}

#[test]
fn l_j5_colours_and_stop() {
    let j = Jef {
        // 0 is a stop without a thread: the colour before it goes on.
        colors: vec![10, 0, 1],
        ..Jef::default()
    };
    let s = read(&j.clone().st(1, 0).color().st(1, 0).color().st(1, 0).end());
    let blocks: Vec<_> = s.blocks.iter().map(|r| (r.0, r.1)).collect();
    assert_eq!(blocks, [(0, 1), (2, 3), (4, 5)]);
    let t = s.header.threads.as_ref().unwrap();
    let colors: Vec<&str> = t.iter().map(|t| t.color.as_str()).collect();
    assert_eq!(colors, ["#ff0000", "#ff0000", "#000000"]);
    assert!(codes(&s).is_empty(), "{:?}", s.warnings);

    assert_eq!(codes(&read(&j.st(1, 0).end())), ["header.coCount"]);
    let s = read(&Jef::default().color().st(1, 0).end());
    assert_eq!(codes(&s), ["color.empty"]);
}

#[test]
fn l_j6_truncated() {
    let whole = Jef::default().st(1, 0).st(1, 0).build();
    let s = read_bytes(&whole);
    assert_eq!(codes(&s), ["end.missing"]);
    let cases: [&[u8]; 4] = [&[0x05], &[0x80], &[0x80, 0x02], &[0x80, 0x02, 0x01]];
    for tail in cases {
        let t = read_bytes(&[&whole[..], tail].concat());
        assert_eq!(codes(&t), ["record.truncated", "end.missing"], "{tail:x?}");
        assert_eq!(t.records, s.records, "{tail:x?}");
    }
    let t = read(&Jef::default().st(1, 0).end().raw(&[0, 0, 7]));
    let w = t.warnings.iter().find(|w| w.code == "end.trailing");
    assert!(w.unwrap().message.contains('3'));
}

#[test]
fn l_j7_header() {
    let j = Jef::default().st(10, 20).st(-30, -50).end();
    let s = read(&j);
    let w = s.warnings.iter().find(|w| w.code == "header.hoop").unwrap();
    assert!(w.message.contains("126 × 110"), "{}", w.message);
    let e = s.header.extents.unwrap();
    assert_eq!(
        (e.minus_x, e.plus_y, e.plus_x, e.minus_y),
        (Some(2.0), Some(2.0), Some(1.0), Some(3.0))
    );

    let wrong = Jef {
        extents: Some([1, 2, 3, 4]),
        points: Some(99),
        hoop: 77,
        ..j
    };
    assert_eq!(codes(&read(&wrong)), ["header.stCount", "header.extents"]);
}

/// Stitches not where the header says: found from the number of colours.
#[test]
fn l_j8_wrong_offset() {
    let good = Jef::default().st(1, 0).end().build();
    for offset in [0u32, 3, 100_000, u32::MAX] {
        let mut file = good.clone();
        file[..4].copy_from_slice(&offset.to_le_bytes());
        assert!(!is_jef(&file));
        let s = read_bytes(&file);
        assert_eq!(codes(&s), ["header.missing"], "{offset}");
        assert_eq!(commands(&s), [Stitch, End]);
    }
}

#[test]
fn l_j9_signature() {
    let mut file = Jef::default().st(1, 0).end().build();
    assert!(is_jef(&file));
    // JEF+: 22 bytes more before the stitches.
    let at = file.len() - 4;
    file.splice(at..at, [0u8; 22]);
    file[..4].copy_from_slice(&(at as u32 + 22).to_le_bytes());
    assert!(is_jef(&file));
    assert_eq!(commands(&read_bytes(&file)), [Stitch, End]);

    assert!(!is_jef(b""));
    assert!(!is_jef(&[0; 200]));
    for f in check::dst_files() {
        assert!(!is_jef(&f.bytes()), "{}", f.name);
    }
}

#[test]
fn l_j10_nothing_to_read() {
    let read = |b: &[u8]| read_jef(b, "a.jef", &ReadConfig::default());
    assert_eq!(read(b""), Err(ReadError::Empty));
    assert_eq!(read(&[0x74, 0, 0]), Err(ReadError::NoRecords));
    assert_eq!(read(&Jef::default().build()), Err(ReadError::NoRecords));
}

/// A command never seen in a file: its move is kept as a jump.
#[test]
fn l_j11_unknown_command() {
    let s = read(&Jef::default().raw(&[0x80, 0x33, 0x05, 0x00]).st(0, 0).end());
    assert_eq!(commands(&s), [Jump, Stitch, End]);
    assert_eq!(positions(&s)[0], (0.5, 0.0));
    assert!(codes(&s).contains(&"record.invalid"));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 10_000, ..ProptestConfig::default() })]

    /// G.5: random bytes, alone or as records.
    #[test]
    fn g5_random_files_never_panic(
        tail in proptest::collection::vec(any::<u8>(), 0..=2048),
        records in any::<bool>(),
        cut in 0usize..4096,
    ) {
        let mut file = if records { Jef::default().raw(&tail).build() } else { tail };
        file.truncate(cut.max(1));
        let cfg = ReadConfig::default();
        let read = || read_jef(&file, "casuale.jef", &cfg);
        prop_assert_eq!(read(), read());
    }
}
