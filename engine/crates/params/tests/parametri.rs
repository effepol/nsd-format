//! Parameters (CONTRATTO.md §2.5–2.7, §4.5; brief M3 §5): P.1, P.2, P.4
//! (satin), P.6, P.7, P.9 (satin) on the DST files made by NOVAstitch
//! Designer; M3.6 (`machine.maxStitch`); P.8 and G.3 on every file.

use nsd_rec_classify::layers::layers;
use nsd_rec_model::{to_json_bytes, Config, Object, Objects, ReadConfig, Stitches};
use nsd_rec_params::{longest_stitch, params, FILL_NOT_YET, SEQUINS};
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::regions;
use nsd_rec_shape::chain::shapes;
use nsd_rec_testkit::check;
use serde_json::{json, Value};

fn chain(st: &Stitches) -> Objects {
    chain_with(st, &Config::default())
}

fn chain_with(st: &Stitches, cfg: &Config) -> Objects {
    let cl = layers(st, &regions(st, &cfg.coverage), cfg);
    let sh = shapes(st, &cl, cfg);
    let ob = params(st, &cl, &sh, &cfg.params, &cfg.check);
    let bytes = to_json_bytes(&ob);
    check::assert_valid("objects", &bytes);
    check::assert_w7(&bytes);
    ob
}

fn truth(name: &str) -> Objects {
    let f = check::truth_file(name);
    let st = read_dst(&f.dst_bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
    chain(&st)
}

fn real(name: &str) -> (Stitches, Objects) {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap();
    let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
    let ob = chain(&st);
    (st, ob)
}

fn num(o: &Object, k: &str) -> f64 {
    o.stitch[k]
        .as_f64()
        .unwrap_or_else(|| panic!("manca stitch.{k}: {:?}", o.stitch))
}

fn kind(o: &Object) -> &str {
    o.stitch["type"].as_str().unwrap()
}

/// P.1: running `length` 2.5 → 2.5 ± 0.05.
#[test]
fn p1_running_length() {
    for name in ["steso-dritto", "steso-quadrato", "fermatura-halfStitch"] {
        let ob = truth(name);
        assert_eq!(ob.objects.len(), 1);
        assert_eq!(kind(&ob.objects[0]), "running");
        assert!(
            (num(&ob.objects[0], "length") - 2.5).abs() <= 0.05,
            "{name}"
        );
        assert_eq!(ob.objects[0].stitch["repeats"], 1);
        assert_eq!(ob.objects[0].stitch["beanRepeats"], 0);
    }
    let ob = truth("steso-triplo");
    assert_eq!(ob.objects[0].stitch["beanRepeats"], 2);
    let ob = truth("steso-ripetuto");
    assert_eq!(ob.objects[0].stitch["repeats"], 2);
}

/// P.2: satin `spacing` 0.4 → 0.4 ± 0.02, on the longer rail.
#[test]
fn p2_satin_spacing() {
    for name in [
        "satin-colonna",
        "satin-centrale",
        "satin-contorno",
        "satin-zigzag",
        "satin-spezzato",
    ] {
        let ob = truth(name);
        let s: Vec<&Object> = ob.objects.iter().filter(|o| kind(o) == "satin").collect();
        assert_eq!(s.len(), 1, "{name}");
        assert!(
            (num(s[0], "spacing") - 0.4).abs() <= 0.02,
            "{name}: {}",
            num(s[0], "spacing")
        );
    }
    let ob = truth("satin-curvo");
    assert!((num(&ob.objects[0], "spacing") - 0.5).abs() <= 0.02);
}

/// The keys that say how an underlay is sewn: never written (Signor Poletti,
/// 23/12).
const SEWN: [&str; 9] = [
    "centerWalkRepeats",
    "centerWalkPosition",
    "contourInset",
    "contourUnderlayRepeats",
    "secondRail",
    "zigzagUnderlaySpacing",
    "zigzagUnderlayInset",
    "underlayStitchLength",
    "underlayZigzagSpacing",
];

/// P.4 (satin): contour and zig-zag, centre walk: the switches, every one
/// written, and nothing of how they are sewn.
#[test]
fn p4_satin_underlay() {
    let ob = truth("satin-contorno-zigzag");
    let o = &ob.objects[0];
    assert_eq!(o.stitch["contourUnderlay"], true);
    assert_eq!(o.stitch["zigzagUnderlay"], true);
    assert_eq!(o.stitch["centerWalk"], false);
    assert_eq!(o.stitch["underlayAuto"], false);
    for k in SEWN {
        assert!(o.stitch.get(k).is_none(), "{k}");
    }
    // The loss is said once, for the whole file.
    let said = |w: &&nsd_rec_model::Warning| w.code == "service.sizeNotKept";
    assert_eq!(ob.warnings.iter().filter(said).count(), 1);

    let o = &truth("satin-centrale").objects[0];
    assert_eq!(o.stitch["centerWalk"], true);
    for k in SEWN {
        assert!(o.stitch.get(k).is_none(), "{k}");
    }

    let o = &truth("satin-colonna").objects[0];
    for k in [
        "centerWalk",
        "contourUnderlay",
        "zigzagUnderlay",
        "underlayAuto",
    ] {
        assert_eq!(o.stitch[k], false, "{k}");
    }
}

/// P.6: 10 objects with `halfStitch`, 2 with `triangle` →
/// `machine.lockStart = halfStitch`; their own `lock` only on the 2.
#[test]
fn p6_machine_locks() {
    let ob = truth("fermature-miste");
    assert_eq!(ob.machine.lock_start, "halfStitch");
    assert_eq!(ob.machine.lock_end, "halfStitch");
    assert_eq!(ob.objects.len(), 12);
    let own: Vec<usize> = ob
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.lock.is_some())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(own, [4, 9]);
    for i in own {
        let l = ob.objects[i].lock.as_ref().unwrap();
        assert_eq!(l["start"], "triangle");
        assert_eq!(l["end"], "triangle");
        // The style only (Signor Poletti, 23/12).
        assert_eq!(l.as_object().unwrap().len(), 2, "{l}");
    }
    for o in &ob.objects {
        assert_eq!(o.ties, "both");
    }
}

/// P.7: three objects — trim, 2 jumps, sewn join → `trimAfter: true`;
/// `link: "jump"`; `link: "join"` (the join is a link absorbed by the first
/// satin).
#[test]
fn p7_commands() {
    let ob = truth("comandi");
    // A way on the road of the original is not an object of the drawing.
    let drawn = |o: &&Object| o.recognition.recognized != "link";
    let o: Vec<&Object> = ob.objects.iter().filter(drawn).collect();
    let kinds: Vec<&str> = o.iter().map(|o| kind(o)).collect();
    assert_eq!(kinds, ["running", "running", "satin", "satin"]);
    assert_eq!(o[0].trim_after, Some(true));
    assert_eq!(o[0].link, None);
    assert_eq!(o[1].link.as_deref(), Some("jump"));
    assert_eq!(o[1].trim_after, None);
    assert_eq!(o[2].link.as_deref(), Some("join"));
    assert_eq!((o[2].ties.as_str(), o[3].ties.as_str()), ("start", "end"));
    // The two satins come from one run: one group.
    assert!(o[2].group.is_some());
    assert_eq!(o[2].group, o[3].group);
    assert_eq!(o[0].group, None);
}

/// P.9 (satin): compensation 0 and its parameters in `nova.edited`; a
/// `manual` (a fill left as its points) without `nova`.
#[test]
fn p9_compensation() {
    let o = &truth("satin-colonna").objects[0];
    assert_eq!(o.stitch["pullComp"], 0);
    assert_eq!(o.stitch["pullCompPct"], 0);
    assert_eq!(
        o.nova,
        Some(json!({"edited": ["stitch.pullComp", "stitch.pullCompPct"]}))
    );
    let codes: Vec<&str> = o
        .recognition
        .approximations
        .iter()
        .map(|a| a.code.as_str())
        .collect();
    assert!(codes.contains(&"compensation.inShape"));
    let (st, _) = real("515-satin-tatami");
    let mut cfg = Config::default();
    cfg.params.extra.insert("fills".into(), "manual".into());
    let ob = chain_with(&st, &cfg);
    let manual: Vec<&Object> = ob.objects.iter().filter(|o| kind(o) == "manual").collect();
    assert!(!manual.is_empty());
    for m in manual {
        assert!(m.nova.is_none());
        assert_eq!(m.ties, "none");
        assert!(m
            .recognition
            .approximations
            .iter()
            .any(|a| a.code == FILL_NOT_YET));
    }
}

/// M3.6: `machine.maxStitch` absent on 001; on 004, 018, 702 not above
/// 17.2 and never below the longest stitch.
#[test]
fn m3_6_max_stitch() {
    let (st, ob) = real("001-giaguaro");
    assert!(longest_stitch(&st) <= 12.1);
    assert!(!ob.machine.extra.contains_key("maxStitch"));
    for name in ["004-test", "018-nnn-1", "702-schiuma"] {
        let (st, ob) = real(name);
        let longest = longest_stitch(&st);
        let m = ob.machine.extra["maxStitch"].as_f64().unwrap();
        println!("{name}: punto più lungo {longest:.3} mm → maxStitch {m}");
        assert!(longest > 12.1, "{name}");
        assert!(
            m <= 17.2 && m + 1e-9 >= longest.min(17.2),
            "{name}: {m} per {longest}"
        );
        assert_eq!((m * 10.0).round(), m * 10.0, "{name}: passo 0,1");
    }
}

/// P.8 and G.3 on every file: every `stitch` with only parameters of the
/// standard's schema for its type; sequins declared.
#[test]
fn every_file() {
    let core: Value = serde_json::from_slice(
        &std::fs::read(check::repo_root().join("schema/core.schema.json")).unwrap(),
    )
    .unwrap();
    let keys = |def: &str| -> Vec<String> {
        core["$defs"][def]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .chain(std::iter::once("type".to_owned()))
            .collect()
    };
    let (running, satin, fill, manual, applique) = (
        keys("RunningParams"),
        keys("SatinParams"),
        keys("FillParams"),
        keys("ManualParams"),
        keys("AppliqueParams"),
    );
    for f in check::dst_files() {
        let st = read_dst(&f.bytes(), &f.file_name(), &ReadConfig::default()).unwrap();
        let ob = chain(&st);
        for o in &ob.objects {
            let allowed = match kind(o) {
                "running" => &running,
                "satin" => &satin,
                "fill" => &fill,
                "applique" => &applique,
                _ => &manual,
            };
            for k in o.stitch.keys() {
                assert!(allowed.contains(k), "P.8 {}: {} ha {k}", f.name, o.id);
            }
        }
        if f.name == "703-paillettes" {
            assert!(ob.objects.iter().any(|o| o
                .recognition
                .approximations
                .iter()
                .any(|a| a.code == SEQUINS)));
        }
    }
}
