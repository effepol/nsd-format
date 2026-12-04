//! Segmentation (CONTRATTO.md §2.2, §3.3, §4.2; brief M2 §1).
//!
//! S.1, S.2, S.3, S.6 on synthetic files from the testkit; S.7 and G.3 on
//! every file of the test collection.

use nsd_rec_model::{
    to_json_bytes, Config, Position, Range, ReadConfig, RunEnd, SegmentConfig, Segments, Stitches,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::segment;
use nsd_rec_testkit::check;

fn read(desc: &str) -> Stitches {
    let bytes = nsd_rec_testkit::build(desc).expect("descrizione valida");
    read_dst(&bytes, "prova.dst", &ReadConfig::default()).unwrap()
}

/// Segments twice (same bytes) and checks the schema and the layout.
fn seg_with(st: &Stitches, cfg: &SegmentConfig) -> Segments {
    let a = segment(st, cfg);
    let b = segment(st, cfg);
    let bytes = to_json_bytes(&a);
    assert_eq!(
        bytes,
        to_json_bytes(&b),
        "G.1: due esecuzioni, byte diversi"
    );
    check::assert_valid("segments", &bytes);
    check::assert_w7(&bytes);
    a
}

fn seg(st: &Stitches) -> Segments {
    seg_with(st, &SegmentConfig::default())
}

/// S.7: every penetration in one and only one layer; layers inside their run,
/// runs inside their block.
fn assert_s7(st: &Stitches, s: &Segments) {
    let mut owner = vec![0usize; st.records.len()];
    for b in &s.blocks {
        for r in &b.runs {
            assert!(b.records.0 <= r.records.0 && r.records.1 <= b.records.1);
            for l in &r.layers {
                assert!(r.records.0 <= l.records.0 && l.records.1 <= r.records.1);
                for slot in &mut owner[l.records.0..=l.records.1] {
                    *slot += 1;
                }
            }
        }
    }
    for (i, rec) in st.records.iter().enumerate() {
        if rec.command.is_penetration() {
            assert_eq!(owner[i], 1, "S.7: record {i} in {} strati", owner[i]);
        }
    }
}

/// S.1: two colour changes give three blocks, threads 1, 2, 3.
#[test]
fn s1_blocks() {
    let st = read("st 10 0\nst 10 0\ncolor\nst 10 0\nst 10 0\ncolor\nst 10 0\nst 10 0\nend");
    let s = seg(&st);
    let threads: Vec<u32> = s.blocks.iter().map(|b| b.thread).collect();
    assert_eq!(threads, [1, 2, 3]);
    let ids: Vec<&str> = s.blocks.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["b1", "b2", "b3"]);
    let ends: Vec<RunEnd> = s.blocks.iter().map(|b| b.runs[0].end).collect();
    assert_eq!(ends, [RunEnd::Color, RunEnd::Color, RunEnd::End]);
    assert_eq!(s.blocks[0].runs[0].end_records, Some(Range(2, 2)));
    assert_s7(&st, &s);
}

/// S.2: run · 2 jumps · run · trim · run → ends `jump`, `trim`, `end`.
#[test]
fn s2_runs() {
    let st = read(
        "st 25 0\nst 25 0\nst 25 0\n\
         jump 30 0\njump 30 0\n\
         st 25 0\nst 25 0\n\
         jump 2 2\njump -4 -4\njump 2 2\njump 50 0\n\
         st 25 0\nst 25 0\nend",
    );
    let s = seg(&st);
    assert_eq!(s.blocks.len(), 1);
    let runs = &s.blocks[0].runs;
    let ends: Vec<RunEnd> = runs.iter().map(|r| r.end).collect();
    assert_eq!(ends, [RunEnd::Jump, RunEnd::Trim, RunEnd::End]);
    let records: Vec<Range> = runs.iter().map(|r| r.records).collect();
    assert_eq!(records, [Range(0, 2), Range(5, 6), Range(11, 12)]);
    let end_records: Vec<Option<Range>> = runs.iter().map(|r| r.end_records).collect();
    assert_eq!(
        end_records,
        [Some(Range(3, 4)), Some(Range(7, 10)), Some(Range(13, 13))]
    );
    let ids: Vec<&str> = runs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["b1.r1", "b1.r2", "b1.r3"]);
    assert_s7(&st, &s);
}

/// A half-stitch tie of length `l` units along +x, as records: out, out,
/// back, back.
fn half_tie(l: i32) -> String {
    let h = l / 2;
    format!("st {h} 0\nst {h} 0\nst -{h} 0\nst -{h} 0\n")
}

/// S.3: half tie (l = 1.0) + running 2.5 mm + half tie → three layers
/// `start`, `middle`, `end`, exact boundaries.
#[test]
fn s3_ties() {
    // Record 0 is the anchor at the start point, as in esempio.dst.
    let mut desc = String::from("st 0 0\n");
    desc += &half_tie(10); // 1–4
    desc += "st 25 0\nst 25 0\nst 25 0\nst 25 0\n"; // 5–8, ends at 10 mm
    desc += "st -5 0\nst -5 0\nst 5 0\nst 5 0\n"; // 9–12
    desc += "end";
    let st = read(&desc);
    let s = seg(&st);
    let run = &s.blocks[0].runs[0];
    let layers: Vec<(Range, Option<Position>)> =
        run.layers.iter().map(|l| (l.records, l.position)).collect();
    assert_eq!(
        layers,
        [
            (Range(0, 4), Some(Position::Start)),
            (Range(5, 8), Some(Position::Middle)),
            (Range(9, 12), Some(Position::End)),
        ]
    );
    let ids: Vec<&str> = run.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["b1.r1.l1", "b1.r1.l2", "b1.r1.l3"]);
    // Measurements, as in examples/segments.json.
    let f = &run.layers[1].features;
    assert_eq!(f.stitches, 4);
    assert_eq!(f.length.median, 2.5);
    assert_eq!(f.reversal_rate, 0.0);
    assert_eq!(f.extent.min_x, 2.5);
    assert_eq!(f.extent.max_x, 10.0);
    let t = &run.layers[2].features;
    assert_eq!((t.stitches, t.length.median), (4, 0.5));
    assert_eq!(t.reversal_rate, 0.5);
    assert_eq!(t.turn_median, Some(90.0));
    assert_s7(&st, &s);
}

/// A run without ties is one `whole` layer; a run too short for its ties
/// keeps a body.
#[test]
fn whole_layers() {
    let st = read("st 25 0\nst 25 0\nst 25 0\nst 25 0\nend");
    let s = seg(&st);
    let run = &s.blocks[0].runs[0];
    assert_eq!(run.layers.len(), 1);
    assert_eq!(run.layers[0].position, Some(Position::Whole));
    assert_eq!(run.layers[0].records, Range(0, 3));

    // Everything within 2 mm: no tie can leave a body, one layer.
    let st = read("st 5 0\nst 5 0\nst -5 0\nst -5 0\nst 5 0\nend");
    let s = seg(&st);
    assert_eq!(s.blocks[0].runs[0].layers.len(), 1);
    assert_s7(&st, &s);
}

/// More than `segment.tie.maxStitches` penetrations near the end is a small
/// detail, not a tie.
#[test]
fn too_many_for_a_tie() {
    let mut desc = String::from("st 0 0\n");
    for _ in 0..5 {
        desc += &half_tie(10);
    }
    desc += "st 25 0\nst 25 0\nst 25 0\nend";
    let st = read(&desc);
    let s = seg(&st);
    let run = &s.blocks[0].runs[0];
    assert_eq!(run.layers.len(), 1, "{:?}", run.layers);
}

/// S.6: stitches of length 0 after every jump are counted; no layer is made
/// only of stitches of length 0.
#[test]
fn s6_zero_length() {
    let mut desc = String::new();
    for _ in 0..3 {
        desc += "jump 60 0\nst 0 0\n"; // anchor
        desc += &half_tie(10);
        desc += "st 25 0\nst 25 0\nst 25 0\n";
        desc += "st -5 0\nst -5 0\nst 5 0\nst 5 0\n";
    }
    desc += "end";
    let st = read(&desc);
    let s = seg(&st);
    let runs = &s.blocks[0].runs;
    assert_eq!(runs.len(), 3);
    for run in runs {
        let zero: u64 = run.layers.iter().map(|l| l.features.zero_length).sum();
        assert_eq!(zero, 1, "{}: un punto d'ancoraggio", run.id);
        for l in &run.layers {
            assert!(
                l.features.zero_length < l.features.stitches,
                "{}: solo punti di lunghezza 0",
                l.id
            );
        }
        assert_eq!(run.layers.len(), 3, "{}", run.id);
        assert_eq!(run.layers[0].features.zero_length, 1);
    }
    assert_s7(&st, &s);
}

/// The jumps before the first stitch of the file do not make a run; a colour
/// change as first record does not make a block.
#[test]
fn leading_jumps() {
    let st = read("color\njump 50 0\njump 50 0\njump 50 0\nst 10 0\nst 10 0\nend");
    let s = seg(&st);
    assert_eq!(s.blocks.len(), 1);
    assert_eq!(s.blocks[0].runs.len(), 1);
    assert_eq!(s.blocks[0].runs[0].records, Range(4, 5));
    assert_eq!(s.blocks[0].runs[0].end, RunEnd::End);
}

/// Trim, then a colour change: the run ends with the colour change.
#[test]
fn trim_before_color() {
    let st =
        read("st 10 0\nst 10 0\njump 2 2\njump -4 -4\njump 2 2\ncolor\njump 30 0\nst 10 0\nend");
    let s = seg(&st);
    assert_eq!(s.blocks[0].runs[0].end, RunEnd::Color);
    assert_eq!(s.blocks[0].runs[0].end_records, Some(Range(2, 5)));
    assert_eq!(s.blocks[1].runs[0].records, Range(7, 7));
    // No end code: the last run ends with the file.
    let st = read("st 10 0\nst 10 0");
    let s = seg(&st);
    assert_eq!(s.blocks[0].runs[0].end, RunEnd::End);
    assert_eq!(s.blocks[0].runs[0].end_records, None);
}

/// G.4 on this step: a larger radius changes the ties, and the configuration
/// used is written in the file.
#[test]
fn g4_config() {
    let mut desc = String::from("st 0 0\n");
    desc += &half_tie(10);
    desc += "st 25 0\nst 25 0\nst 25 0\nst 25 0\nend";
    let st = read(&desc);
    let s = seg(&st);
    assert_eq!(s.blocks[0].runs[0].layers.len(), 2);
    let cfg = Config::from_json("{\"segment\":{\"tie\":{\"radius\":0.5}}}")
        .unwrap()
        .segment;
    let s = seg_with(&st, &cfg);
    assert_eq!(s.blocks[0].runs[0].layers.len(), 1);
    assert_eq!(s.config.as_ref().unwrap()["tie"]["radius"], 0.5);
}

/// S.7 and G.3 on every file of the test collection.
#[test]
fn s7_every_file() {
    for f in check::dst_files() {
        let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
        let s = seg(&st);
        assert_s7(&st, &s);
        assert_eq!(s.source, st.source, "{}", f.name);
    }
}

/// esempio.dst against examples/segments.json (corrected by #14): the
/// layers of the first run are the same, with the same measurements;
/// `zeroLength` per run is the same in both runs (the anchor after the jump,
/// record 17, counts 1). The other layer boundaries of the second run come
/// with the change points of M3.
#[test]
fn example_zero_length() {
    let root = check::repo_root().join("spec/recognition/examples");
    let bytes = std::fs::read(root.join("esempio.dst")).unwrap();
    let st = read_dst(&bytes, "esempio.dst", &ReadConfig::default()).unwrap();
    // As written (6 decimals), like the example.
    let ours: Segments = serde_json::from_slice(&to_json_bytes(&seg(&st))).unwrap();
    let text = std::fs::read_to_string(root.join("segments.json")).unwrap();
    let example: Segments = serde_json::from_str(&text).unwrap();

    let (a, b) = (&ours.blocks[0].runs[0], &example.blocks[0].runs[0]);
    assert_eq!(a.layers.len(), b.layers.len());
    for (x, y) in a.layers.iter().zip(&b.layers) {
        assert_eq!(x.records, y.records, "{}", x.id);
        assert_eq!(x.position, y.position, "{}", x.id);
        let (f, g) = (&x.features, &y.features);
        assert_eq!(
            (
                f.stitches,
                f.zero_length,
                f.length,
                f.reversal_rate,
                f.turn_median,
                f.extent
            ),
            (
                g.stitches,
                g.zero_length,
                g.length,
                g.reversal_rate,
                g.turn_median,
                g.extent
            ),
            "{}",
            x.id
        );
    }
    for (x, y) in ours.blocks[0].runs.iter().zip(&example.blocks[0].runs) {
        let zero = |r: &nsd_rec_model::Run| -> u64 {
            r.layers.iter().map(|l| l.features.zero_length).sum()
        };
        assert_eq!(zero(x), zero(y), "{}", x.id);
    }
    assert_eq!(ours.blocks[0].runs[1].layers[0].features.zero_length, 1);
    assert_eq!(example.blocks[0].runs[1].layers[0].features.zero_length, 1);
}
