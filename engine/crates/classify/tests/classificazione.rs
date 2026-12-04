//! Classification skeleton of M2 (brief M2 §2; CONTRATTO.md §3.4).

use nsd_rec_classify::{
    classify, classify_with, LayerClassifier, LayerContext, PROVISIONAL_TIE_STYLE,
};
use nsd_rec_model::{
    to_json_bytes, Candidate, ClassifyConfig, LayerClass, ReadConfig, SegmentConfig, Stitches,
    TieAt,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::segment;
use nsd_rec_testkit::check;
use serde_json::Map;

fn read(desc: &str) -> Stitches {
    let bytes = nsd_rec_testkit::build(desc).expect("descrizione valida");
    read_dst(&bytes, "prova.dst", &ReadConfig::default()).unwrap()
}

const TIED: &str = "st 0 0\nst 5 0\nst 5 0\nst -5 0\nst -5 0\n\
                    st 25 0\nst 25 0\nst 25 0\nst 25 0\n\
                    st -5 0\nst -5 0\nst 5 0\nst 5 0\n\
                    jump 2 2\njump -4 -4\njump 2 2\njump 60 0\n\
                    st 25 0\nst 25 0\nst 25 0\nend";

/// Ties: `tie`, `halfStitch`, confidence 0; every other layer `unknown`.
#[test]
fn m2_ties_and_unknown() {
    let st = read(TIED);
    let seg = segment(&st, &SegmentConfig::default());
    let cl = classify(&st, &seg, &ClassifyConfig::default());
    let bytes = to_json_bytes(&cl);
    check::assert_valid("classified", &bytes);
    check::assert_w7(&bytes);
    let got: Vec<(&str, LayerClass, Option<TieAt>)> = cl
        .layers
        .iter()
        .map(|l| (l.id.as_str(), l.class, l.tie.as_ref().map(|t| t.at)))
        .collect();
    assert_eq!(
        got,
        [
            ("b1.r1.l1", LayerClass::Tie, Some(TieAt::Start)),
            ("b1.r1.l2", LayerClass::Unknown, None),
            ("b1.r1.l3", LayerClass::Tie, Some(TieAt::End)),
            ("b1.r2.l1", LayerClass::Unknown, None),
        ]
    );
    for l in &cl.layers {
        assert_eq!(l.confidence, 0.0);
        assert_eq!(l.candidates.len(), 1);
        assert_eq!(l.candidates[0].class, l.class);
        if let Some(t) = &l.tie {
            assert_eq!(t.style, PROVISIONAL_TIE_STYLE);
        }
    }
    assert_eq!(cl.layers[3].run, "b1.r2");
    assert_eq!(cl.source, st.source);
}

/// Another classifier through the trait; candidates sorted by confidence,
/// then by class name.
#[test]
fn custom_classifier() {
    struct Everything;
    impl LayerClassifier for Everything {
        fn classify(&self, ctx: &LayerContext) -> Vec<Candidate> {
            assert!(!ctx.layer.id.is_empty());
            [
                (LayerClass::Unknown, 0.1),
                (LayerClass::Satin, 0.7),
                (LayerClass::Running, 0.7),
            ]
            .into_iter()
            .map(|(class, confidence)| Candidate {
                class,
                confidence,
                fit: Some(0.9),
                extra: Map::new(),
            })
            .collect()
        }
    }
    let st = read(TIED);
    let seg = segment(&st, &SegmentConfig::default());
    let cl = classify_with(&st, &seg, &ClassifyConfig::default(), &Everything);
    let first = &cl.layers[0];
    assert_eq!(first.class, LayerClass::Running);
    assert_eq!(first.confidence, 0.7);
    assert_eq!(first.fit, Some(0.9));
    let order: Vec<LayerClass> = first.candidates.iter().map(|c| c.class).collect();
    assert_eq!(
        order,
        [LayerClass::Running, LayerClass::Satin, LayerClass::Unknown]
    );
    check::assert_valid("classified", &to_json_bytes(&cl));

    struct Nothing;
    impl LayerClassifier for Nothing {
        fn classify(&self, _: &LayerContext) -> Vec<Candidate> {
            Vec::new()
        }
    }
    let cl = classify_with(&st, &seg, &ClassifyConfig::default(), &Nothing);
    assert!(cl.layers.iter().all(|l| l.class == LayerClass::Unknown));
}

/// G.3 on every file of the collection; every layer of segments.json is
/// classified, in order.
#[test]
fn every_file() {
    for f in check::dst_files() {
        let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
        let seg = segment(&st, &SegmentConfig::default());
        let cl = classify(&st, &seg, &ClassifyConfig::default());
        check::assert_valid("classified", &to_json_bytes(&cl));
        let layers: Vec<&str> = seg
            .blocks
            .iter()
            .flat_map(|b| &b.runs)
            .flat_map(|r| &r.layers)
            .map(|l| l.id.as_str())
            .collect();
        let classified: Vec<&str> = cl.layers.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(layers, classified, "{}", f.name);
    }
}
