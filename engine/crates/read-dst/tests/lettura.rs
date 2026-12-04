//! Contract tests L.1–L.11, L.13 (CONTRATTO.md §4.1) on testkit files,
//! the other warnings of §1.5, and M1.1. Every reading also runs G.1, G.3 and
//! W.7 (see `common::read_bytes_with`).

mod common;

use common::*;
use nsd_rec_model::{format_number, Command, ReadConfig, Stitches};
use nsd_rec_read_dst::{read_dst, ReadError, ENGINE_NAME, ENGINE_VERSION};
use nsd_rec_testkit::build;
use serde_json::Value;

use Command::{Color, End, Jump, SequinEject, SequinMode, Stitch};

#[test]
fn l1_records() {
    let s = read("raw 05 01 03 40 00 03 0A 0A 0B 00 00 83 00 00 C3 00 00 F3");
    assert_eq!(commands(&s), [Stitch, Stitch, Stitch, Jump, Color, End]);
    assert_eq!(
        positions(&s),
        [
            (1.3, 0.0),
            (1.3, 0.1),
            (-10.8, 0.1),
            (-10.8, 0.1),
            (-10.8, 0.1),
            (-10.8, 0.1)
        ]
    );
    assert_eq!(codes(&s), ["header.missing"]);
}

#[test]
fn l2_thousand_random_records() {
    let mut rng = Lcg(2);
    let mut desc = String::from("header\n");
    let (mut sx, mut sy) = (0i64, 0i64);
    for _ in 0..1000 {
        let (dx, dy) = (rng.step(121), rng.step(121));
        sx += i64::from(dx);
        sy += i64::from(dy);
        desc.push_str(&format!("st {dx} {dy}\n"));
    }
    desc.push_str("end\n");
    let s = read(&desc);
    assert_eq!(s.records.len(), 1001);
    let last = s.records.last().unwrap();
    assert_eq!(last.x, sx as f64 / 10.0);
    assert_eq!(last.y, -sy as f64 / 10.0);
    for r in &s.records {
        for v in [r.x, r.y] {
            let text = format_number(v);
            let decimals = text.split_once('.').map_or(0, |(_, d)| d.len());
            assert!(decimals <= 1, "{text}");
        }
    }
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

#[test]
fn l3_label_and_wrong_st() {
    let s = read("label Logo prova\nfield ST 999\nst 10 0\nst 10 0\nend");
    assert!(s.header.present);
    assert_eq!(s.header.body_start, Some(512));
    assert_eq!(s.header.label.as_deref(), Some("Logo prova"));
    assert_eq!(s.header.fields.get("LA"), Some("Logo prova"));
    assert_eq!(s.header.stitch_count, Some(999));
    assert_eq!(codes(&s), ["header.stCount"]);
    assert_eq!(s.records.len(), 3);
}

#[test]
fn l4_body_without_header() {
    // 200 records = 600 bytes: both 0 and 512 are possible starts.
    let mut desc = String::new();
    for i in 0..199 {
        desc.push_str(&format!("st {} 1\n", i % 7));
    }
    desc.push_str("end\n");
    let s = read(&desc);
    assert!(!s.header.present);
    assert!(s.header.fields.is_empty());
    assert_eq!(s.header.body_start, Some(0));
    assert_eq!(codes(&s), ["header.missing"]);
    assert_eq!(s.records.len(), 200);
    assert_eq!((s.records[0].x, s.records[0].y), (0.0, -0.1));
}

#[test]
fn foreign_header_is_skipped() {
    let s = read("junkheader\nst 5 0\nst 5 0\nend");
    assert!(!s.header.present);
    assert_eq!(s.header.body_start, Some(512));
    assert_eq!(codes(&s), ["header.missing"]);
    assert_eq!(commands(&s), [Stitch, Stitch, End]);
    assert_eq!(s.records[1].x, 1.0);
}

#[test]
fn l5_truncated_last_record() {
    let s = read("header\nst 1 0\nst 1 0\nend\n");
    let t = read("header\nfield ST 2\nst 1 0\nst 1 0\nraw 05 01");
    assert_eq!(codes(&t), ["record.truncated", "end.missing"]);
    assert_eq!(t.records[..], s.records[..2]);
}

#[test]
fn l6_end_missing_then_trailing() {
    let s = read("header\nfield ST 2\nst 1 0\nst 1 0");
    assert_eq!(codes(&s), ["end.missing"]);
    assert_eq!(s.records.len(), 2);

    let t = read("header\nst 1 0\nend\nst 1 0\nst 1 0\nst 1 0");
    // ST counts the records written, the three after the end too.
    assert_eq!(commands(&t), [Stitch, End]);
    let w = warning(&t, "end.trailing");
    assert!(w.message.contains('9'), "{}", w.message);
    assert_eq!(w.record, Some(1));
}

#[test]
fn l7_trims() {
    let two = read("st 1 0\njump 5 0\njump 5 0\nst 1 0\nend");
    assert!(two.trims.is_empty());

    let three = "st 1 0\njump 5 0\njump 5 0\njump 5 0\nst 1 0\nend";
    assert_eq!(pairs(&read(three).trims), [(1, 3)]);

    let five = read("st 1 0\njump 1 0\njump 1 0\njump 1 0\njump 1 0\njump 1 0\nst 1 0\nend");
    assert_eq!(pairs(&five.trims), [(1, 5)]);

    let four = read_cfg(three, "{\"read\":{\"trimJumps\":4}}");
    assert!(four.trims.is_empty());
    assert_eq!(four.config, Some(serde_json::json!({"trimJumps": 4})));
}

#[test]
fn l8_long_move_is_a_trim() {
    let s = read("st 0 0\njump 121 0\njump 121 0\njump 58 0\nst 0 0\nend");
    assert_eq!(pairs(&s.trims), [(1, 3)]);
    assert_eq!(s.records[3].x, 30.0);
}

#[test]
fn l9_color_change_moves() {
    let s = read("st 0 0\ncolor 5 0\nst 0 0\nend");
    assert_eq!(s.records[1].x, 0.5);
    assert_eq!(s.records[1].command, Color);
    assert_eq!(pairs(&s.blocks), [(0, 1), (2, 3)]);
}

#[test]
fn l10_sequins() {
    let s = read("st 1 0\nseqmode\neject 20 0\neject 20 0\nseqmode\njump -50 0\nst 1 0\nend");
    assert_eq!(
        commands(&s),
        [
            Stitch,
            SequinMode,
            SequinEject,
            SequinEject,
            SequinMode,
            Jump,
            Stitch,
            End
        ]
    );
    assert_eq!(codes(&s), ["header.missing", "sequins.present"]);
    // Penetrations: stitches and ejects.
    assert_eq!((s.bounds.min_x, s.bounds.max_x), (-0.8, 4.1));
}

#[test]
fn l11_tc_lines() {
    let s = read("header\ntc #ff0000,Rosso,1747\ntc #00FF00,Verde chiaro,\nst 1 0\nend");
    let t = s.header.threads.as_ref().unwrap();
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].color, "#ff0000");
    assert_eq!(t[0].description.as_deref(), Some("Rosso"));
    assert_eq!(t[0].catalog.as_deref(), Some("1747"));
    assert_eq!(t[1].color, "#00FF00");
    assert_eq!(t[1].description.as_deref(), Some("Verde chiaro"));
    assert_eq!(t[1].catalog, None);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

#[test]
fn l13_first_record_color() {
    let s = read("header\ncolor\nst 1 0\nst 1 0\nend");
    assert_eq!(pairs(&s.blocks), [(1, 3)]);
    assert_eq!(warning(&s, "color.empty").record, Some(0));
    assert_eq!(codes(&s), ["color.empty"]);
}

#[test]
fn color_before_end_is_not_an_empty_block() {
    let s = read("header\nst 1 0\ncolor\nst 1 0\ncolor\nend");
    assert_eq!(pairs(&s.blocks), [(0, 1), (2, 3)]);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

#[test]
fn invalid_control_bits() {
    let s = read("header\nst 1 0\nbadbits 2 0\nbadbits 2 0\nend");
    let w = warning(&s, "record.invalid");
    assert_eq!(w.record, Some(1));
    assert!(w.message.contains('2'), "{}", w.message);
    assert_eq!(commands(&s), [Stitch, Stitch, Stitch, End]);
    assert_eq!(s.records[2].x, 0.5);
}

#[test]
fn latin1_header() {
    let s = read("field LA Caf\\xe8\nst 1 0\nend");
    assert_eq!(s.header.label.as_deref(), Some("Cafè"));
    assert_eq!(codes(&s), ["header.encoding"]);
}

#[test]
fn header_checks() {
    let s = read("header\nfield CO 4\nfield +X 99\nfield AY +  700\nst 10 10\nend");
    assert_eq!(s.header.color_changes, Some(4));
    assert_eq!(
        codes(&s),
        ["header.coCount", "header.extents", "header.last"]
    );
    assert_eq!(s.header.last, Some([1.0, -70.0]));
    assert_eq!(s.header.extents.unwrap().plus_x, Some(9.9));
}

#[test]
fn header_values() {
    let s = read("label Prova\nst 10 -20\njump 50 0\nst -5 0\ncolor\nend");
    let h = &s.header;
    assert_eq!(h.fields.get("ST"), Some("5"));
    assert_eq!(h.fields.get("AX"), Some("+   55"));
    assert_eq!(h.fields.get("PD"), Some("******"));
    assert_eq!(h.stitch_count, Some(5));
    assert_eq!(h.color_changes, Some(1));
    let e = h.extents.unwrap();
    assert_eq!((e.plus_x, e.minus_x), (Some(5.5), Some(1.0)));
    assert_eq!((e.plus_y, e.minus_y), (Some(2.0), Some(2.0)));
    assert_eq!(h.last, Some([5.5, 2.0]));
    assert_eq!(h.threads.as_deref(), Some(&[][..]));
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

#[test]
fn bounds_count_only_penetrations() {
    let s = read("jump 100 100\nst 0 0\nst 10 -10\njump 100 100\nend");
    let b = s.bounds;
    assert_eq!(
        (b.min_x, b.min_y, b.max_x, b.max_y),
        (10.0, -10.0, 11.0, -9.0)
    );
    let none = read("jump 100 100\nend");
    let b = none.bounds;
    assert_eq!((b.min_x, b.min_y, b.max_x, b.max_y), (0.0, 0.0, 0.0, 0.0));
}

#[test]
fn source_engine_config() {
    let bytes = build("header\nst 1 0\nend").unwrap();
    let s = read_bytes_with(&bytes, "Logo.DST", &ReadConfig::default());
    assert_eq!(s.format, "nsd-recognition/stitches");
    assert_eq!(s.version, 1);
    assert_eq!(s.unit, "mm");
    assert_eq!(s.frame, "start-y-down");
    assert_eq!(s.source.name, "Logo.DST");
    assert_eq!(s.source.format, "dst");
    assert_eq!(s.source.bytes, 518);
    assert_eq!(s.source.sha256.len(), 64);
    assert_eq!(s.engine.name, ENGINE_NAME);
    assert_eq!(s.engine.version, ENGINE_VERSION);
    assert_eq!(s.config, Some(serde_json::json!({"trimJumps": 3})));
}

#[test]
fn sha256_of_a_known_input() {
    // SHA-256 of the three bytes 00 00 F3, computed outside the engine.
    let s = read_bytes(&[0x00, 0x00, 0xF3]);
    assert_eq!(
        s.source.sha256,
        "32032dc98cb241a86fc1476aab3738ab414cfbf66f5f2f1f72835d2d9f72d386"
    );
}

#[test]
fn errors() {
    assert_eq!(
        read_dst(&[], "x.dst", &ReadConfig::default()),
        Err(ReadError::Empty)
    );
    assert_eq!(
        read_dst(&[0x05, 0x01], "x.dst", &ReadConfig::default()),
        Err(ReadError::NoRecords)
    );
    let only_header = build("header").unwrap();
    assert_eq!(
        read_dst(&only_header, "x.dst", &ReadConfig::default()),
        Err(ReadError::NoRecords)
    );
}

/// The example of the contract, as a testkit description (DST units, y up).
fn example_description(example: &Stitches) -> String {
    let mut desc = String::from("label Esempio\n");
    let (mut px, mut py) = (0i64, 0i64);
    for r in &example.records {
        let x = (r.x * 10.0).round() as i64;
        let y = (r.y * 10.0).round() as i64;
        let (dx, dy) = (x - px, -(y - py));
        (px, py) = (x, y);
        let line = match r.command {
            Stitch => format!("st {dx} {dy}"),
            Jump => format!("jump {dx} {dy}"),
            Color => format!("color {dx} {dy}"),
            SequinEject => format!("eject {dx} {dy}"),
            SequinMode => "seqmode".into(),
            End => "end".into(),
        };
        desc.push_str(&line);
        desc.push('\n');
    }
    desc
}

fn example() -> Stitches {
    let text = std::fs::read_to_string(repo_root().join("spec/recognition/examples/stitches.json"))
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// M1.1: the records of the contract example, regenerated and read again.
#[test]
fn m1_1_example_records_blocks_bounds() {
    let ex = example();
    let s = read(&example_description(&ex));
    assert_eq!(s.records, ex.records);
    assert_eq!(s.blocks, ex.blocks);
    assert_eq!(s.bounds, ex.bounds);
    assert_eq!(s.header.fields, ex.header.fields);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

/// M1.1, trims: four consecutive jumps, 13–16, one trim (example fixed in
/// contract draft 5).
#[test]
fn m1_1_example_trims() {
    let ex = example();
    let s = read(&example_description(&ex));
    assert_eq!(s.trims, ex.trims);
    assert_eq!(pairs(&s.trims), [(13, 16)]);
}

/// The example written by the engine: same values as the contract file.
#[test]
fn m1_1_example_header_values() {
    let ex = example();
    let s = read(&example_description(&ex));
    let ours: Value = serde_json::to_value(&s.header).unwrap();
    let theirs: Value = serde_json::to_value(&ex.header).unwrap();
    assert_eq!(ours, theirs);
}

/// L.14: one 0x1A after the end is the DOS end-of-file mark, not data.
#[test]
fn l14_eof_mark_after_end() {
    let one = read("header\nst 1 0\nend\nraw 1A");
    assert!(one.warnings.is_empty(), "{:?}", one.warnings);
    // Wings My Editor writes 1A 00 00 (draft 6).
    let my_editor = read("header\nst 1 0\nend\nraw 1A 00 00");
    assert!(my_editor.warnings.is_empty(), "{:?}", my_editor.warnings);
    let two = read("header\nst 1 0\nend\nraw 1A 1A");
    assert_eq!(codes(&two), ["end.trailing"]);
    assert!(warning(&two, "end.trailing").message.contains('2'));
    let record = read("header\nst 1 0\nend\nraw 1A 05 01 03");
    assert_eq!(codes(&record), ["end.trailing"]);
    assert!(warning(&record, "end.trailing").message.contains('4'));
    let other = read("header\nst 1 0\nend\nraw 00");
    assert_eq!(codes(&other), ["end.trailing"]);
}

/// 52 stitches + end = 53 records.
fn fifty_three(st: u32) -> Stitches {
    let mut desc = format!("header\nfield ST {st}\n");
    for _ in 0..52 {
        desc.push_str("st 1 0\n");
    }
    desc.push_str("end\n");
    read(&desc)
}

/// L.15: ST = records or records − 1 are both normal.
#[test]
fn l15_st_conventions() {
    assert!(fifty_three(53).warnings.is_empty());
    assert!(fifty_three(52).warnings.is_empty());
    assert_eq!(codes(&fifty_three(50)), ["header.stCount"]);
}

/// L.16: CO up to colour changes + 1 is normal (programs that do not count
/// stops write less); more is `header.coCount` (draft 6).
#[test]
fn l16_co_conventions() {
    let file = |co: u32| {
        read(&format!(
            "header\nfield CO {co}\nst 1 0\ncolor\nst 1 0\ncolor\nst 1 0\nend"
        ))
    };
    assert!(file(0).warnings.is_empty(), "{:?}", file(0).warnings);
    assert!(file(2).warnings.is_empty(), "{:?}", file(2).warnings);
    assert!(file(3).warnings.is_empty());
    assert_eq!(codes(&file(5)), ["header.coCount"]);
}

/// L.17: a design going down 25.5 mm with `+Y 255 −Y 0`.
#[test]
fn l17_extents_swapped() {
    let right = read("header\nst 0 0\nst 0 -121\nst 0 -121\nst 0 -13\nend");
    assert!(right.warnings.is_empty(), "{:?}", right.warnings);
    assert_eq!(right.bounds.max_y, 25.5);
    let s = read("header\nfield +Y 255\nfield -Y 0\nst 0 0\nst 0 -121\nst 0 -121\nst 0 -13\nend");
    assert_eq!(codes(&s), ["header.extentsSwapped"]);
    let wrong =
        read("header\nfield +Y 200\nfield -Y 0\nst 0 0\nst 0 -121\nst 0 -121\nst 0 -13\nend");
    assert_eq!(codes(&wrong), ["header.extents"]);
}

/// L.18: `AX:- /..-` (−1223 with negative digits, Topwisdom firmware).
#[test]
fn l18_unreadable_field() {
    let s = read("header\nfield AX - /..-\nst 1 0\nend");
    let w = warning(&s, "header.unreadable");
    assert!(
        w.message.contains("AX") && w.message.contains("- /..-"),
        "{}",
        w.message
    );
    assert_eq!(s.header.fields.get("AX"), Some("- /..-"));
    assert_eq!(s.header.last, None);
    assert_eq!(codes(&s), ["header.unreadable"]);
    let st = read("header\nfield ST abc\nfield CO\nst 1 0\nend");
    assert_eq!(codes(&st), ["header.unreadable", "header.unreadable"]);
    assert_eq!(st.header.stitch_count, None);
}

/// L.19: esempio.dst of the contract gives examples/stitches.json, byte for
/// byte, hash included. Only `engine.version` differs (the example says
/// `0.0.0-esempio`): it is set to the example's before comparing.
#[test]
fn l19_contract_example_file() {
    let dir = repo_root().join("spec/recognition/examples");
    let bytes = std::fs::read(dir.join("esempio.dst")).unwrap();
    let mut s = read_bytes_with(&bytes, "esempio.dst", &ReadConfig::default());
    let expected = std::fs::read(dir.join("stitches.json")).unwrap();
    let ex: Stitches = serde_json::from_slice(&expected).unwrap();
    s.engine.version = ex.engine.version.clone();
    assert_eq!(
        String::from_utf8(nsd_rec_model::to_json_bytes(&s)).unwrap(),
        String::from_utf8(expected).unwrap()
    );
}

/// L.20: a design that does not go back to the start, with AX = AY = 0.
#[test]
fn l20_ax_ay_zero() {
    let s = read("header\nfield AX +    0\nfield AY +    0\nst 50 30\nst 10 0\nend");
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!(s.header.last, Some([0.0, 0.0]));
    let wrong = read("header\nfield AX +   10\nst 50 30\nend");
    assert_eq!(codes(&wrong), ["header.last"]);
}

/// L.21: `     0`, `    +0`, `+    0` all read as 0.
#[test]
fn l21_number_layouts() {
    for ay in ["     0", "    +0", "+    0"] {
        let s = read(&format!("header\nfield AY {ay}\nst 5 0\nst -5 0\nend"));
        assert!(s.warnings.is_empty(), "«{ay}»: {:?}", s.warnings);
        assert_eq!(s.header.last, Some([0.0, 0.0]), "«{ay}»");
    }
    let minus = read("header\nfield AX     -5\nst -5 0\nend");
    assert!(minus.warnings.is_empty(), "{:?}", minus.warnings);
    assert_eq!(minus.header.last, Some([-0.5, 0.0]));
}
