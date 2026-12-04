//! Parameters of M2: one `manual` object per run (brief M2 §4).

use nsd_rec_classify::classify;
use nsd_rec_model::{
    to_json_bytes, ClassifyConfig, Objects, ParamsConfig, Range, ReadConfig, SegmentConfig,
    ShapeConfig, Stitches,
};
use nsd_rec_params::{params, MANUAL_ONLY};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::segment;
use nsd_rec_shape::shapes;
use nsd_rec_testkit::check;
use serde_json::{json, Value};

fn chain(st: &Stitches) -> Objects {
    let seg = segment(st, &SegmentConfig::default());
    let cl = classify(st, &seg, &ClassifyConfig::default());
    let sh = shapes(st, &cl, &ShapeConfig::default());
    let ob = params(st, &cl, &sh, &ParamsConfig::default());
    let bytes = to_json_bytes(&ob);
    check::assert_valid("objects", &bytes);
    check::assert_w7(&bytes);
    ob
}

fn read(desc: &str) -> Stitches {
    let bytes = nsd_rec_testkit::build(desc).expect("descrizione valida");
    read_dst(&bytes, "prova.dst", &ReadConfig::default()).unwrap()
}

/// Trim → `trimAfter`; 1–2 jumps → `link: "jump"`; colour change and end →
/// neither. Threads from the colour blocks.
#[test]
fn ends_and_threads() {
    let st = read(
        "st 25 0\nst 25 0\n\
         jump 2 2\njump -4 -4\njump 2 2\njump 30 0\n\
         st 25 0\nst 25 0\n\
         jump 40 0\n\
         st 25 0\nst 25 0\n\
         color\n\
         st 25 0\nst 25 0\nend",
    );
    let ob = chain(&st);
    let got: Vec<(u32, Option<bool>, Option<&str>)> = ob
        .objects
        .iter()
        .map(|o| (o.thread, o.trim_after, o.link.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            (1, Some(true), None),
            (1, None, Some("jump")),
            (1, None, None),
            (2, None, None),
        ]
    );
    let ids: Vec<&str> = ob.objects.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["o1", "o2", "o3", "o4"]);
}

/// The fields required by the brief, on esempio.dst.
#[test]
fn manual_objects_of_the_example() {
    let bytes =
        std::fs::read(check::repo_root().join("spec/recognition/examples/esempio.dst")).unwrap();
    let st = read_dst(&bytes, "esempio.dst", &ReadConfig::default()).unwrap();
    let ob = chain(&st);
    assert!(ob.machine.ties);
    assert_eq!(ob.machine.lock_start, "halfStitch");
    assert_eq!(ob.machine.lock_end, "halfStitch");
    assert_eq!(ob.objects.len(), 2);
    let o = &ob.objects[0];
    assert_eq!(Value::Object(o.stitch.clone()), json!({"type": "manual"}));
    assert_eq!(o.ties, "none");
    assert_eq!(o.trim_after, Some(true));
    assert_eq!(o.group, None);
    assert_eq!(o.recognition.confidence, 0.0);
    assert_eq!(o.recognition.recognized, "unknown");
    assert_eq!(o.recognition.equivalent, "manual");
    assert_eq!(o.recognition.records, [Range(0, 12)]);
    assert_eq!(o.recognition.approximations.len(), 1);
    assert_eq!(o.recognition.approximations[0].code, MANUAL_ONLY);
    assert_eq!(
        o.recognition.approximations[0].detail,
        "Tappa tecnica: nessun riconoscimento"
    );
    assert_eq!(o.paths.len(), 1);
    assert_eq!(o.paths[0].nodes.len(), 13);
    assert!(!o.paths[0].closed);
    let o2 = &ob.objects[1];
    assert_eq!((o2.trim_after, o2.link.as_deref()), (None, None));
    assert_eq!(o2.recognition.records, [Range(17, 51)]);
}

/// Every file: valid objects.json, and every penetration is in the records
/// of one object.
#[test]
fn every_file() {
    for f in check::dst_files() {
        let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
        let ob = chain(&st);
        let mut owner = vec![0u32; st.records.len()];
        for o in &ob.objects {
            for r in &o.recognition.records {
                for slot in &mut owner[r.0..=r.1] {
                    *slot += 1;
                }
            }
        }
        for (i, r) in st.records.iter().enumerate() {
            if r.command.is_penetration() {
                assert_eq!(owner[i], 1, "{}: record {i}", f.name);
            }
        }
    }
}

/// Sequins: kept in the provenance with `sequins.notInNsd` (§1.5, D3 → a).
#[test]
fn sequins() {
    let st = read("st 10 0\nseqmode\neject 30 0\neject 30 0\nseqmode\nst 10 0\nend");
    let ob = chain(&st);
    assert_eq!(ob.objects.len(), 1);
    let codes: Vec<&str> = ob.objects[0]
        .recognition
        .approximations
        .iter()
        .map(|a| a.code.as_str())
        .collect();
    assert_eq!(codes, [MANUAL_ONLY, "sequins.notInNsd"]);
    assert!(ob.objects[0].recognition.approximations[1]
        .detail
        .starts_with("2 lanci"));
}
