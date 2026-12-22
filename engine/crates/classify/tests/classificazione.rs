//! Classification (CONTRATTO.md §2.3, §2.6, §3.4, §4.3; brief M3 §2–3).
//!
//! C.1–C.6, C.10 on the DST files made by NOVAstitch Designer from the truth
//! files (`engine/tests/verita/`); C.5 and C.6 without the satin, C.12 and
//! C.13 on synthetic files of the testkit; G.3 on every file.

use nsd_rec_classify::{classify, classify_with, LayerClassifier, LayerContext};
use nsd_rec_model::{
    to_json_bytes, Candidate, Classified, ClassifiedLayer, ClassifyConfig, LayerClass, ReadConfig,
    SegmentConfig, Stitches, TieAt,
};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::segment;
use nsd_rec_testkit::check;
use nsd_rec_testkit::synth::Seq;
use serde_json::{Map, Value};

fn read(desc: &str) -> Stitches {
    let bytes = nsd_rec_testkit::build(desc).expect("descrizione valida");
    read_dst(&bytes, "prova.dst", &ReadConfig::default()).unwrap()
}

fn truth(name: &str) -> Stitches {
    let f = check::truth_file(name);
    read_dst(&f.dst_bytes(), &f.file_name(), &ReadConfig::default()).unwrap()
}

/// Classifies twice (same bytes, G.1) and checks the schema (G.3) and W.7.
fn cl(st: &Stitches) -> Classified {
    let seg = segment(st, &SegmentConfig::default());
    let a = classify(st, &seg, &ClassifyConfig::default());
    let bytes = to_json_bytes(&a);
    assert_eq!(
        bytes,
        to_json_bytes(&classify(st, &seg, &ClassifyConfig::default()))
    );
    check::assert_valid("classified", &bytes);
    check::assert_w7(&bytes);
    a
}

fn covers(c: &Classified) -> Vec<&ClassifiedLayer> {
    c.layers
        .iter()
        .filter(|l| {
            matches!(
                l.class,
                LayerClass::Running | LayerClass::Satin | LayerClass::Fill | LayerClass::Unknown
            )
        })
        .collect()
}

fn ties(c: &Classified) -> Vec<&ClassifiedLayer> {
    c.layers
        .iter()
        .filter(|l| l.class == LayerClass::Tie)
        .collect()
}

fn underlay_kind(l: &ClassifiedLayer) -> Option<&str> {
    l.underlay.as_ref()?.get("kind")?.as_str()
}

/// C.1: straight running line 50 mm, stitches 2.5 mm → `running`, ≥ 0.9.
#[test]
fn c1_running() {
    for st in [truth("steso-dritto"), {
        let mut q = Seq::new();
        q.st(0, 0).run_to(500, 0, 25);
        read(&q.desc())
    }] {
        let c = cl(&st);
        let cv = covers(&c);
        assert_eq!(cv.len(), 1, "{:#?}", c.layers);
        assert_eq!(cv[0].class, LayerClass::Running);
        assert!(cv[0].confidence >= 0.9, "{}", cv[0].confidence);
    }
}

/// C.2: half stitch with l = 1.0 → `halfStitch` (≥ 0.8); back and forth with
/// a = 0.7 → `backForth`, length 0.7 ± 0.05. Both ends.
#[test]
fn c2_profile_ties() {
    let c = cl(&truth("fermatura-halfStitch-l1"));
    let t = ties(&c);
    assert_eq!(t.len(), 2);
    for l in &t {
        let tie = l.tie.as_ref().unwrap();
        assert_eq!(tie.style, "halfStitch");
        assert!(l.confidence >= 0.8);
        assert!((tie.length.unwrap() - 1.0).abs() <= 0.05);
    }
    let c = cl(&truth("fermatura-backForth"));
    let t = ties(&c);
    assert_eq!(t.len(), 2);
    for l in &t {
        let tie = l.tie.as_ref().unwrap();
        assert_eq!(tie.style, "backForth");
        assert!((tie.length.unwrap() - 0.7).abs() <= 0.05, "{tie:?}");
    }
    assert_eq!(t[0].tie.as_ref().unwrap().at, TieAt::Start);
    assert_eq!(t[1].tie.as_ref().unwrap().at, TieAt::End);
}

/// C.3: each of the 7 figures at 100 % and at 150 % turned by 30° → the
/// right style, scale 100 ± 10 and 150 ± 15, at both ends.
#[test]
fn c3_figures() {
    for style in [
        "arrow", "bowtie", "cross", "star", "simple", "triangle", "zigzag",
    ] {
        for (name, scale, tol) in [
            (format!("fermatura-{style}"), 100.0, 10.0),
            (format!("fermatura-{style}-150-30"), 150.0, 15.0),
        ] {
            let c = cl(&truth(&name));
            let t = ties(&c);
            assert_eq!(t.len(), 2, "{name}: {:#?}", c.layers);
            for l in t {
                let tie = l.tie.as_ref().unwrap();
                assert_eq!(tie.style, style, "{name}");
                let s = tie.scale.unwrap();
                assert!((s - scale).abs() <= tol, "{name}: scala {s}");
            }
        }
    }
}

/// C.4: satin 40 × 4 mm, spacing 0.4 → `satin` ≥ 0.9.
#[test]
fn c4_satin() {
    let c = cl(&truth("satin-colonna"));
    let cv = covers(&c);
    assert_eq!(cv.len(), 1);
    assert_eq!(cv[0].class, LayerClass::Satin);
    assert!(cv[0].confidence >= 0.9);
}

/// C.5: centre walk followed by its satin → `underlay` `centerWalk` with
/// `of` = the satin; the same running stitches without a satin → `running`.
#[test]
fn c5_centre_walk_or_running() {
    let c = cl(&truth("satin-centrale"));
    let satin = covers(&c)
        .into_iter()
        .find(|l| l.class == LayerClass::Satin)
        .unwrap();
    let under: Vec<_> = c
        .layers
        .iter()
        .filter(|l| l.class == LayerClass::Underlay)
        .collect();
    assert_eq!(under.len(), 1, "{:#?}", c.layers);
    assert_eq!(underlay_kind(under[0]), Some("centerWalk"));
    assert_eq!(under[0].underlay.as_ref().unwrap()["of"], satin.id.as_str());
    assert_eq!(under[0].underlay.as_ref().unwrap()["passes"], 2);

    // The same walk, there and back, alone.
    let mut q = Seq::new();
    q.st(0, 0).run_to(400, 0, 25).run_to(0, 0, 25);
    let c = cl(&read(&q.desc()));
    let cv = covers(&c);
    assert_eq!(cv.len(), 1);
    assert_eq!(cv[0].class, LayerClass::Running);
    assert!(c.layers.iter().all(|l| l.class != LayerClass::Underlay));
}

/// C.6: zig-zag with spacing 3.0, inset 0.6, under a satin → `underlay`
/// `zigzag`; the same zig-zag without a satin → `satin` (sparse).
#[test]
fn c6_zigzag_or_sparse_satin() {
    let c = cl(&truth("satin-zigzag"));
    let under: Vec<_> = c
        .layers
        .iter()
        .filter(|l| l.class == LayerClass::Underlay)
        .collect();
    assert!(!under.is_empty(), "{:#?}", c.layers);
    assert!(under.iter().all(|l| underlay_kind(l) == Some("zigzag")));

    // Alone: tips every 3.0 mm on each edge, 2.8 mm apart.
    let mut q = Seq::new();
    q.st(0, 6);
    let mut x = 0;
    while x < 400 {
        q.st(x + 15, 34).st(x + 30, 6);
        x += 30;
    }
    let c = cl(&read(&q.desc()));
    let cv = covers(&c);
    assert_eq!(cv.len(), 1, "{:#?}", c.layers);
    assert_eq!(cv[0].class, LayerClass::Satin);
}

/// C.10: triple stitch → `running`, `beanRepeats` 2.
#[test]
fn c10_triple() {
    for st in [truth("steso-triplo"), {
        let mut q = Seq::new();
        q.st(0, 0).triple_to(500, 0, 25);
        read(&q.desc())
    }] {
        let c = cl(&st);
        let cv = covers(&c);
        assert_eq!(cv.len(), 1, "{:#?}", c.layers);
        assert_eq!(cv[0].class, LayerClass::Running);
        assert_eq!(cv[0].running.as_ref().unwrap()["beanRepeats"], 2);
    }
}

/// Penetrations of a layer.
fn pens(st: &Stitches, l: &ClassifiedLayer) -> usize {
    st.records[l.records.0..=l.records.1]
        .iter()
        .filter(|r| r.command.is_penetration())
        .count()
}

/// C.12: a run with 100 points scattered at random in 10 × 10 mm between two
/// running lines → `unknown` (manual) only for those points, the lines
/// recognised.
#[test]
fn c12_scattered() {
    let mut q = Seq::new();
    q.st(0, 0).run_to(300, 0, 25);
    q.scatter(300, 0, 100, 100, 12345);
    let scatter_last = q.stitches - 1;
    q.run_to(700, 0, 25);
    let st = read(&q.desc());
    let c = cl(&st);
    let unknown: usize = c
        .layers
        .iter()
        .filter(|l| l.class == LayerClass::Unknown)
        .map(|l| pens(&st, l))
        .sum();
    assert!(
        unknown > 0 && unknown <= 100 + 3,
        "{unknown} nel manual: {:#?}",
        c.layers
    );
    let running: Vec<_> = c
        .layers
        .iter()
        .filter(|l| l.class == LayerClass::Running)
        .collect();
    assert!(running.len() >= 2, "{:#?}", c.layers);
    let short: Vec<_> = c
        .layers
        .iter()
        .map(|l| (&l.id, l.records, l.class))
        .collect();
    assert!(running.iter().any(|l| l.records.1 <= 13), "{short:?}");
    assert!(running.iter().any(|l| l.records.0 >= scatter_last - 2));
}

/// C.13: satin + 20 irregular points + satin in one run → two satins and
/// at most 25 penetrations `unknown`.
#[test]
fn c13_mixed() {
    let mut q = Seq::new();
    q.satin_x(0, 0, 300, 40, 4);
    q.scatter(310, 0, 40, 20, 777);
    q.satin_x(360, 0, 300, 40, 4);
    let st = read(&q.desc());
    let c = cl(&st);
    let satins = c
        .layers
        .iter()
        .filter(|l| l.class == LayerClass::Satin)
        .count();
    let short: Vec<_> = c
        .layers
        .iter()
        .map(|l| (&l.id, l.records, l.class))
        .collect();
    assert_eq!(satins, 2, "{short:?}");
    let unknown: usize = c
        .layers
        .iter()
        .filter(|l| l.class == LayerClass::Unknown)
        .map(|l| pens(&st, l))
        .sum();
    assert!(unknown <= 25, "{unknown}");
}

/// Another classifier through the trait: candidates sorted by confidence,
/// then by class name; the first is chosen (step 1 of the scale).
#[test]
fn custom_classifier() {
    struct Everything;
    impl LayerClassifier for Everything {
        fn classify(&self, ctx: &LayerContext) -> Vec<Candidate> {
            assert!(!ctx.layer.id.is_empty());
            assert!(ctx.records.0 <= ctx.records.1);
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
    let st = truth("steso-dritto");
    let seg = segment(&st, &SegmentConfig::default());
    let c = classify_with(&st, &seg, &ClassifyConfig::default(), &Everything);
    let body = covers(&c)[0];
    assert_eq!(body.class, LayerClass::Running);
    assert_eq!(body.confidence, 0.7);
    assert_eq!(body.fit, Some(0.9));
    let order: Vec<LayerClass> = body.candidates.iter().map(|c| c.class).collect();
    assert_eq!(
        order,
        [LayerClass::Running, LayerClass::Satin, LayerClass::Unknown]
    );
    check::assert_valid("classified", &to_json_bytes(&c));

    struct Nothing;
    impl LayerClassifier for Nothing {
        fn classify(&self, _: &LayerContext) -> Vec<Candidate> {
            Vec::new()
        }
    }
    let c = classify_with(&st, &seg, &ClassifyConfig::default(), &Nothing);
    // Ties are geometry; every other layer is unknown.
    assert!(c
        .layers
        .iter()
        .all(|l| matches!(l.class, LayerClass::Unknown | LayerClass::Tie)));
}

/// G.3 on every file; the classified layers cover every penetration once,
/// in order; every underlay names a satin of its run; no class without its
/// details.
#[test]
fn every_file() {
    let mut files: Vec<(String, Stitches)> = check::dst_files()
        .into_iter()
        .map(|f| {
            let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
            (f.name, st)
        })
        .collect();
    for f in check::truth_files() {
        files.push((f.name.clone(), truth(&f.name)));
    }
    for (name, st) in files {
        let c = cl(&st);
        let mut owner = vec![0u8; st.records.len()];
        let mut last = None;
        for l in &c.layers {
            assert!(
                last.is_none_or(|x| x < l.records.0),
                "{name}: ordine {}",
                l.id
            );
            last = Some(l.records.1);
            for slot in &mut owner[l.records.0..=l.records.1] {
                *slot += 1;
            }
            match l.class {
                LayerClass::Tie => assert!(l.tie.is_some(), "{name} {}", l.id),
                LayerClass::Underlay => {
                    let of = l.underlay.as_ref().unwrap()["of"].as_str().unwrap();
                    let cover = c
                        .layers
                        .iter()
                        .find(|x| x.id == of)
                        .unwrap_or_else(|| panic!("{name}: {} sotto {of}, che non c'è", l.id));
                    assert_eq!(cover.class, LayerClass::Satin, "{name} {} sotto {of}", l.id);
                    assert_eq!(cover.run, l.run);
                }
                LayerClass::Running => assert!(l.running.is_some()),
                LayerClass::Satin => assert!(l.satin.is_some()),
                LayerClass::Link => assert!(l.link.as_ref().is_some_and(Value::is_object)),
                _ => {}
            }
        }
        for (i, r) in st.records.iter().enumerate() {
            if r.command.is_penetration() {
                assert_eq!(owner[i], 1, "{name}: record {i}");
            }
        }
        let ids: std::collections::BTreeSet<&str> =
            c.layers.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids.len(), c.layers.len(), "{name}: id ripetuti");
    }
}

fn real(prefix: &str) -> Stitches {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name.starts_with(prefix))
        .expect(prefix);
    read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap()
}

/// The layer that holds record `r`.
fn layer_at(c: &Classified, r: usize) -> &ClassifiedLayer {
    c.layers
        .iter()
        .find(|l| l.records.0 <= r && r <= l.records.1)
        .expect("strato")
}

/// C.14: the diagonal band at the top right of `604` (the program of origin: a split satin
/// 12,5 mm wide that ends in a fan against the cross, records 6402–7206,
/// fan from about 7100) is a satin: the outer rail of the fan opens little
/// by little, and each gap is judged against the gaps around it
/// (`classify.satin.regularWindow`). After it (7207–7475) the contour and
/// centre walk of the next column.
#[test]
fn c14_satin_ending_in_a_fan() {
    let c = cl(&real("604"));
    for r in [6500, 7000, 7150, 7200] {
        let l = layer_at(&c, r);
        assert_eq!(l.class, LayerClass::Satin, "record {r}: {l:#?}");
    }
    assert_eq!(layer_at(&c, 7300).class, LayerClass::Underlay);
}

/// C.15: the bowl of the R of `602` (the program of origin, split satin): where the column
/// turns towards the leg (records 473–543) a whole and a split stitch
/// alternate and the segmentation cuts every few stitches; the pieces are
/// part of the satin, not links (`classify.satin.fragmentAcross`).
#[test]
fn c15_satin_cut_in_pieces() {
    let c = cl(&real("602"));
    for r in [480, 500, 520, 540] {
        let l = layer_at(&c, r);
        assert_eq!(l.class, LayerClass::Satin, "record {r}: {l:#?}");
    }
}
