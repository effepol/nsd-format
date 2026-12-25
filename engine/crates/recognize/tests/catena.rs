//! The whole chain on every DST of the test collection (CONTRATTO.md §4.6,
//! §4.7; brief M2, acceptance tests).
//!
//! G.1 (two runs, same bytes), G.3 (every intermediate valid), W.2, W.6,
//! W.7, W.8, W.9, W.11, M2.2 (largest real file), M2.3, run_from (M2.4 at
//! library level), G.4, G.7.

use std::collections::BTreeSet;

use nsd_rec_model::{format_number, to_json_bytes, Config, Range};
use nsd_rec_testkit::check::{self, DstFile, RECOGNITION_KEY};
use nsd_recognize::{recognize, run_from, Error, Intermediate, Recognition, Step};
use serde_json::{json, Value};

const STEPS: [Step; 5] = [
    Step::Read,
    Step::Regions,
    Step::Classify,
    Step::Shape,
    Step::Params,
];

fn kind(step: Step) -> &'static str {
    match step {
        Step::Read => "stitches",
        Step::Regions => "regions",
        Step::Classify => "classified",
        Step::Shape => "shapes",
        Step::Params => "objects",
    }
}

/// Runs the chain twice on `f` (G.1) and checks every intermediate (G.3).
fn run(f: &DstFile, cfg: &Config) -> (Recognition, Value) {
    let bytes = f.bytes();
    let a = recognize(&bytes, &f.file_name(), cfg).unwrap();
    let b = recognize(&bytes, &f.file_name(), cfg).unwrap();
    assert_eq!(a.nsd, b.nsd, "G.1: {}", f.name);
    for step in STEPS {
        let x = a.intermediate_bytes(step).unwrap();
        assert_eq!(Some(&x), b.intermediate_bytes(step).as_ref(), "G.1");
        check::assert_valid(kind(step), &x);
        check::assert_w7(&x);
    }
    let nsd = a.nsd.clone().unwrap();
    check::assert_valid("nsd", &nsd); // W.6
    assert_eq!(
        nsd_rec_write_nsd::validate_nsd(&nsd),
        Ok(()),
        "W.6: {}",
        f.name
    );
    check::assert_w7(&nsd); // W.7
    let v = serde_json::from_slice(&nsd).unwrap();
    (a, v)
}

fn schema() -> (Value, Value) {
    let root = check::repo_root();
    let load = |p: &str| -> Value {
        serde_json::from_slice(&std::fs::read(root.join(p)).unwrap()).unwrap()
    };
    (
        load("schema/core.schema.json"),
        load("schema/nsd.schema.json"),
    )
}

fn keys(v: &Value, pointer: &str) -> BTreeSet<String> {
    v.pointer(pointer)
        .and_then(Value::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// W.8: no simple key (without a dot) outside the standard's schema; the
/// engine's own data only under `io.github.effepol.recognition`.
fn assert_w8(v: &Value, name: &str) {
    let (core, nsd) = schema();
    let check_level = |obj: &Value, allowed: &BTreeSet<String>, at: &str| {
        for key in obj.as_object().unwrap().keys() {
            assert!(
                key == RECOGNITION_KEY || allowed.contains(key),
                "W.8 {name}: chiave «{key}» in {at}"
            );
        }
    };
    let mut doc = keys(&core, "/properties");
    doc.extend(keys(&nsd, "/properties"));
    check_level(v, &doc, "documento");
    check_level(&v["hoop"], &keys(&core, "/$defs/Hoop/properties"), "hoop");
    check_level(
        &v["machine"],
        &keys(&core, "/$defs/MachineSettings/properties"),
        "machine",
    );
    check_level(
        &v["options"],
        &keys(&core, "/$defs/DesignOptions/properties"),
        "options",
    );
    let mut nova = keys(&nsd, "/$defs/NovaDocument/properties");
    nova.insert("schemaVersion".into());
    check_level(&v["nova"], &nova, "nova");
    for key in v["nova"]["ext"].as_object().unwrap().keys() {
        assert_eq!(key, RECOGNITION_KEY, "W.8 {name}: nova.ext");
    }
    let mut thread = keys(&core, "/$defs/Thread/properties");
    thread.extend(keys(&nsd, "/$defs/NovaThreadEntry/properties"));
    for t in v["threads"].as_array().unwrap() {
        check_level(t, &thread, "threads");
    }
    let mut object = keys(&core, "/$defs/Object/properties");
    object.extend(keys(&nsd, "/$defs/InterfaceObject/properties"));
    let params = |def: &str| {
        let mut k = keys(&core, &format!("/$defs/{def}/properties"));
        k.insert("type".into());
        k
    };
    let lock = keys(&core, "/$defs/LockOverride/properties");
    for o in v["objects"].as_array().unwrap() {
        check_level(o, &object, "oggetto");
        let allowed = match o["stitch"]["type"].as_str().unwrap() {
            "running" => params("RunningParams"),
            "satin" => params("SatinParams"),
            "fill" => params("FillParams"),
            "applique" => params("AppliqueParams"),
            _ => params("ManualParams"),
        };
        check_level(&o["stitch"], &allowed, "stitch");
        if let Some(l) = o.get("lock") {
            check_level(l, &lock, "lock");
        }
    }
}

/// W.2: applying `transform` to each record gives exactly the NSD nodes of
/// the `manual` objects; W.9: every stitch record is in an object's
/// `records`. Both on the same walk.
fn assert_w2_w9(r: &Recognition, v: &Value, name: &str) {
    let rec = &v["nova"]["ext"][RECOGNITION_KEY];
    let t = &rec["transform"];
    assert_eq!(t["unit"], 0.1);
    assert_eq!(t["flipY"], true);
    let off = [
        t["offset"][0].as_f64().unwrap(),
        t["offset"][1].as_f64().unwrap(),
    ];
    assert_eq!(
        v["options"]["origin"], t["offset"],
        "{name}: origin = offset"
    );
    let off_units = off.map(|o| (o * 10.0).round() as i64);
    let st = &r.stitches;
    let mut covered = vec![false; st.records.len()];
    for o in v["objects"].as_array().unwrap() {
        let ranges: Vec<Range> =
            serde_json::from_value(o[RECOGNITION_KEY]["records"].clone()).unwrap();
        let mut expected = Vec::new();
        for range in ranges {
            for (i, rec) in st
                .records
                .iter()
                .enumerate()
                .take(range.1 + 1)
                .skip(range.0)
            {
                if rec.command.is_penetration() {
                    assert!(!covered[i], "{name}: record {i} in due oggetti");
                    covered[i] = true;
                    // Position in file units (0.1 mm, y up) from the start.
                    let dx = (rec.x * 10.0).round() as i64;
                    let dy_up = -(rec.y * 10.0).round() as i64;
                    let x = format_number((dx + off_units[0]) as f64 / 10.0);
                    let y = format_number((-dy_up + off_units[1]) as f64 / 10.0);
                    expected.push(format!("{x},{y}"));
                }
            }
        }
        // W.2 holds for the nodes of a `manual`: recognised objects have
        // shapes, not penetrations.
        if o["stitch"]["type"] != "manual" {
            continue;
        }
        let nodes: Vec<String> = o["paths"][0]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| {
                format!(
                    "{},{}",
                    format_number(n["p"][0].as_f64().unwrap()),
                    format_number(n["p"][1].as_f64().unwrap())
                )
            })
            .collect();
        assert_eq!(nodes, expected, "W.2 {name}: {}", o["id"]);
    }
    for (i, rec) in st.records.iter().enumerate() {
        if rec.command.is_penetration() {
            assert!(covered[i], "W.9 {name}: record {i} in nessun oggetto");
        }
    }
}

/// Everything above on every file, with the M2 checks; prints, for the PR,
/// objects, threads, hoop and warnings of each real DST.
#[test]
fn every_file() {
    let cfg = Config::default();
    let mut largest: Option<(usize, String, Value)> = None;
    for f in check::dst_files() {
        let (r, v) = run(&f, &cfg);
        assert_w8(&v, &f.name);
        assert_w2_w9(&r, &v, &f.name);
        // W.11
        assert_eq!(v["fabric"], "cotton");
        assert_eq!(v["options"]["threadWeight"], 40);
        for t in v["threads"].as_array().unwrap() {
            assert_eq!(t["weight"], 40);
        }
        // The summary counts what the objects say; a manual keeps its ties
        // among the nodes.
        let s = &v["nova"]["ext"][RECOGNITION_KEY]["summary"];
        assert_eq!(s["records"], r.stitches.records.len());
        let objects = v["objects"].as_array().unwrap();
        let manual = objects
            .iter()
            .filter(|o| o["stitch"]["type"] == "manual")
            .count();
        assert_eq!(s["manualObjects"], manual, "{}", f.name);
        assert_eq!(s["objects"], objects.len());
        for o in objects {
            if o["stitch"]["type"] == "manual" {
                assert_eq!(o["ties"], "none");
                assert!(o.get("nova").is_none());
            }
        }
        let warnings: Vec<&str> = v["nova"]["ext"][RECOGNITION_KEY]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["code"].as_str().unwrap())
            .collect();
        println!(
            "{:<42} oggetti {:>4}  fili {:>2}  telaio {:>3}  ingombro {} × {}  avvisi {:?}",
            f.name,
            v["objects"].as_array().unwrap().len(),
            v["threads"].as_array().unwrap().len(),
            v["hoop"]["width"],
            v["nova"]["ext"][RECOGNITION_KEY]["hoop"]["content"]["width"],
            v["nova"]["ext"][RECOGNITION_KEY]["hoop"]["content"]["height"],
            warnings
        );
        let n = r.stitches.records.len();
        if largest.as_ref().is_none_or(|(m, _, _)| n > *m) {
            largest = Some((n, f.name.clone(), v));
        }
    }
    // M2.2 on the largest real DST: the hoop of §3.7.
    let (_, name, v) = largest.unwrap();
    let c = &v["nova"]["ext"][RECOGNITION_KEY]["hoop"]["content"];
    let side = nsd_rec_write_nsd::hoop_side(
        c["width"].as_f64().unwrap(),
        c["height"].as_f64().unwrap(),
        &cfg.write,
    );
    assert_eq!(v["hoop"]["width"], side, "M2.2 {name}");
    println!(
        "M2.2 {name}: ingombro {} × {} → telaio {side}",
        c["width"], c["height"]
    );
}

/// M2.4 at library level: every intermediate, read back, restarts the chain
/// with the same bytes.
#[test]
fn restart_from_every_intermediate() {
    let cfg = Config::default();
    for f in check::dst_files().into_iter().take(8) {
        let full = recognize(&f.bytes(), &f.file_name(), &cfg).unwrap();
        for step in STEPS {
            let bytes = full.intermediate_bytes(step).unwrap();
            let from = Intermediate::from_json(&bytes).unwrap();
            assert_eq!(from.step(), step);
            let st = nsd_recognize::read(&f.bytes(), &f.file_name(), &cfg).unwrap();
            let again = run_from(st, Some(from), None, &cfg).unwrap();
            assert_eq!(again.nsd, full.nsd, "{} da {}", f.name, step.name());
        }
        // Stopping after a step gives the same intermediate and no .nsd.
        let st = nsd_recognize::read(&f.bytes(), &f.file_name(), &cfg).unwrap();
        let part = run_from(st, None, Some(Step::Classify), &cfg).unwrap();
        assert_eq!(part.nsd, None);
        assert_eq!(part.shapes, None);
        assert_eq!(part.classified, full.classified);
    }
}

/// G.7: intermediates of another file → `source.mismatch`.
#[test]
fn g7_source_mismatch() {
    let cfg = Config::default();
    let files = check::dst_files();
    let a = recognize(&files[0].bytes(), "a.dst", &cfg).unwrap();
    let b = recognize(&files[1].bytes(), "b.dst", &cfg).unwrap();
    for step in STEPS {
        let from = Intermediate::from_json(&b.intermediate_bytes(step).unwrap()).unwrap();
        assert_eq!(
            run_from(a.stitches.clone(), Some(from), None, &cfg),
            Err(Error::SourceMismatch),
            "{}",
            step.name()
        );
    }
    assert!(matches!(
        Intermediate::from_json(b"{\"format\":\"altro\"}"),
        Err(Error::Intermediate(_))
    ));
    assert!(matches!(
        recognize(b"", "vuoto.dst", &cfg),
        Err(Error::Read(_))
    ));
}

/// G.4: a threshold changed in the configuration changes the result as
/// expected (L.7: with `trimJumps` 4, three jumps are not a trim any more),
/// and the configuration used is in the provenance.
#[test]
fn g4_configuration() {
    let bytes = nsd_rec_testkit::build(
        "st 25 0\nst 25 0\njump 2 2\njump -4 -4\njump 52 2\nst 25 0\nst 25 0\nend",
    )
    .unwrap();
    let def = Config::default();
    let v: Value =
        serde_json::from_slice(&recognize(&bytes, "p.dst", &def).unwrap().nsd.unwrap()).unwrap();
    assert_eq!(v["objects"][0]["trimAfter"], true);
    assert!(v["objects"][0].get("link").is_none());

    let cfg = Config::from_json("{\"read\":{\"trimJumps\":4}}").unwrap();
    let v: Value =
        serde_json::from_slice(&recognize(&bytes, "p.dst", &cfg).unwrap().nsd.unwrap()).unwrap();
    assert!(v["objects"][0].get("trimAfter").is_none());
    assert_eq!(v["objects"][0]["link"], "jump");
    let used = &v["nova"]["ext"][RECOGNITION_KEY]["config"];
    assert_eq!(used["read"]["trimJumps"], 4);
    let written: Value = serde_json::from_slice(&to_json_bytes(&cfg)).unwrap();
    assert_eq!(used, &written);
}

/// K.11: the mode `commands` keeps every run as it is sewn, one `manual`
/// each, and the `.nsd` says which mode wrote it.
#[test]
fn k11_modes() {
    let commands = Config::from_json(r#"{"mode": "commands"}"#).unwrap();
    for f in check::dst_files().into_iter().take(6) {
        let (r, v) = run_mode(&f, &commands);
        assert_w2_w9(&r, &v, &f.name);
        let objects = v["objects"].as_array().unwrap();
        assert!(objects.iter().all(|o| o["stitch"]["type"] == "manual"));
        let runs: usize = (r.segments.as_ref().unwrap().blocks.iter())
            .map(|b| b.runs.len())
            .sum();
        assert_eq!(objects.len(), runs, "{}", f.name);
        let rec = |v: &Value| v["nova"]["ext"][RECOGNITION_KEY]["mode"].clone();
        assert_eq!(rec(&v), "commands");
        let (_, v) = run_mode(&f, &Config::default());
        assert_eq!(rec(&v), "recognized");
    }
    assert!(Config::from_json(r#"{"mode": "altro"}"#).is_err());
}

fn run_mode(f: &DstFile, cfg: &Config) -> (Recognition, Value) {
    let r = recognize(&f.bytes(), &f.file_name(), cfg).unwrap();
    let nsd = r.nsd.clone().unwrap();
    check::assert_valid("nsd", &nsd);
    let v = serde_json::from_slice(&nsd).unwrap();
    (r, v)
}

/// A cover whose columns would leave a hole stays stitch by stitch: no file
/// loses a part of its drawing (the crown of 013, when its fill and its border
/// are not told apart). Told apart, nothing is left stitch by stitch.
#[test]
fn no_hole() {
    let f = check::dst_files();
    let f = f.iter().find(|f| f.name == "013-bert").unwrap();
    let mut cfg = Config::default();
    let has_manual = |cfg: &Config| {
        let (_, v) = run_mode(f, cfg);
        let objects = v["objects"].as_array().unwrap();
        objects.iter().any(|o| o["stitch"]["type"] == "manual")
    };
    assert!(!has_manual(&cfg));
    cfg.cover.border_rows = 1000;
    assert!(has_manual(&cfg));
}

/// Where every satin begins and ends is written, at two ends or on the way,
/// never on a travel or a `manual`.
#[test]
fn starts_and_ends() {
    for f in check::dst_files().into_iter().take(12) {
        let (_, v) = run_mode(&f, &Config::default());
        for o in v["objects"].as_array().unwrap() {
            let travel = o[RECOGNITION_KEY]["recognized"] == "link";
            let written = o.get("start").is_some() && o.get("end").is_some();
            let expected = !travel && o["stitch"]["type"] != "manual";
            assert_eq!(written, expected, "{} {}", f.name, o["id"]);
            // A travel is always sewn on to what comes next.
            assert!(!travel || o["link"] == "join");
        }
    }
}

/// K.4: a border, or a long column, of constant width is one line with its
/// width (D10): closed for the border of 605, open for its band.
#[test]
fn k4_lines() {
    let f = check::dst_files();
    let of = |name: &str| {
        let f = f.iter().find(|f| f.name.starts_with(name)).unwrap();
        run_mode(f, &Config::default()).1
    };
    let v = of("605");
    let lines: Vec<(bool, f64)> = (v["objects"].as_array().unwrap().iter())
        .filter(|o| o["stitch"].get("width").is_some())
        .map(|o| {
            assert_eq!(o["paths"].as_array().unwrap().len(), 1);
            let closed = o["paths"][0]["closed"].as_bool().unwrap();
            (closed, o["stitch"]["width"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(!lines[0].0 && (lines[0].1 - 5.0).abs() <= 0.1);
    assert!(lines[1].0 && (lines[1].1 - 3.5).abs() <= 0.1);
    // Letters stay between two rails.
    let v = of("612");
    let mut all = v["objects"].as_array().unwrap().iter();
    assert!(all.all(|o| o["stitch"].get("width").is_none()));
}

/// Ways under what comes later as running objects: off by default (Signor
/// Poletti, 22/12), the tests of those ways turn them on. They belong to the
/// road with the fewest cuts (`params.route`).
fn travel_on() -> Config {
    let text = r#"{"params": {"travelObjects": true, "route": "fewerTrims", "ends": "middle"}}"#;
    Config::from_json(text).unwrap()
}

/// No travel objects (Signor Poletti, 22/12: «togliere; più tagli fa niente»):
/// a join is one straight stitch, hidden, otherwise a cut. RACING C–I of 605 is
/// a cut on the road with the fewest cuts.
#[test]
fn no_travel_objects() {
    for name in ["605", "612"] {
        let (_, v) = by_name(name, &Config::default());
        let objects = v["objects"].as_array().unwrap();
        let walks = objects
            .iter()
            .filter(|o| o[RECOGNITION_KEY]["recognized"] == "link");
        assert_eq!(walks.count(), 0, "{name}");
        for o in objects.iter().filter(|o| o["link"] == "join") {
            assert!(o["trimAfter"] != true, "{name} {}", o["id"]);
        }
    }
    let (_, v) = by_name("605", &road("fewerTrims", "middle"));
    let objects = v["objects"].as_array().unwrap();
    let c = objects.iter().position(|o| {
        let r = &o[RECOGNITION_KEY]["records"];
        r[0][0] == 1403
    });
    assert_eq!(objects[c.unwrap()]["trimAfter"], true, "C di RACING");
}

fn by_name(name: &str, cfg: &Config) -> (Recognition, Value) {
    let f = check::dst_files();
    run_mode(f.iter().find(|f| f.name.starts_with(name)).unwrap(), cfg)
}

/// A stem sewn square that fans only at its end (601, record 2350): the
/// square rung goes beside the cut aslant, or the whole stem would turn.
#[test]
fn a_fan_at_the_end_stays_at_the_end() {
    let (_, v) = by_name("601", &Config::default());
    let holds = |o: &&Value| {
        let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
        r.iter()
            .any(|x| (x[0].as_u64().unwrap()..=x[1].as_u64().unwrap()).contains(&2350))
    };
    let stem = v["objects"].as_array().unwrap().iter().find(holds).unwrap();
    let nodes = |k: usize| stem["paths"][k]["nodes"].as_array().unwrap();
    assert_eq!((nodes(0).len(), nodes(1).len()), (3, 3));
    let at = |k: usize, i: usize| {
        let p = &nodes(k)[i]["p"];
        [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]
    };
    let angle = |i: usize| {
        let (p, q) = (at(0, i), at(1, i));
        (q[1] - p[1]).atan2(q[0] - p[0]).to_degrees()
    };
    // From the first rung to the second the stitches turn little, then a lot.
    let turn = |i: usize, j: usize| {
        let d = (angle(i) - angle(j)).rem_euclid(180.0);
        d.min(180.0 - d)
    };
    assert!(turn(0, 1) < 10.0, "{}", turn(0, 1));
    assert!(turn(1, 2) > 25.0, "{}", turn(1, 2));
}

/// The yellow cross of 604. The bar (records 14059-16665) is sewn last, over
/// the cross, though scraps of its underlay come first; the two bands leaning
/// 60° are as dense as the others (measured across the stitches, not along the
/// edge); no thread goes straight over the flag to the top of the cross.
#[test]
fn the_cross_of_604() {
    let (_, v) = by_name("604", &Config::default());
    let all: Vec<&Value> = v["objects"].as_array().unwrap().iter().collect();
    let at = |record: u64| -> usize {
        let on = |o: &&Value| {
            let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
            r.iter()
                .any(|x| (x[0].as_u64().unwrap()..=x[1].as_u64().unwrap()).contains(&record))
        };
        all.iter().position(on).unwrap()
    };
    let bar = at(15000);
    for record in [11000, 11600, 12000, 12500, 13000, 13800] {
        assert!(at(record) < bar, "record {record}");
    }
    for record in [11600, 12000] {
        let spacing = all[at(record)]["stitch"]["spacing"].as_f64().unwrap();
        assert!((spacing - 0.4).abs() <= 0.05, "record {record}: {spacing}");
    }
    assert_ne!(all[at(12500)]["link"], "join");
}

/// No column comes out packed where the original is sparse: the V of the M of
/// 018, whose stitches run along its rails (4.3 mm apart, not 0.2).
#[test]
fn nothing_packed_in_018() {
    let (_, v) = by_name("018", &Config::default());
    for o in v["objects"].as_array().unwrap() {
        if o["stitch"]["type"] == "satin" {
            let spacing = o["stitch"]["spacing"].as_f64().unwrap();
            assert!(spacing >= 0.35, "{}: {spacing}", o["id"]);
        }
    }
}

/// The editor passes over an `end` right at the cap a satin came in from, or
/// off its column: it comes out at the other cap and the join goes across
/// (601, the blue spoke and the top leaf). There a cut, or an end further in.
#[test]
fn no_end_at_the_cap_it_came_from_601() {
    let (_, v) = by_name("601", &Config::default());
    for record in [2200, 6400] {
        let on = |o: &&Value| {
            let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
            r.iter()
                .any(|x| (x[0].as_u64().unwrap()..=x[1].as_u64().unwrap()).contains(&record))
        };
        let o = v["objects"].as_array().unwrap().iter().find(on).unwrap();
        if o["link"] != "join" {
            continue;
        }
        let (a, b) = (point(&o["start"]), point(&o["end"]));
        let far = (a[0] - b[0]).hypot(a[1] - b[1]);
        assert!(far >= 1.0, "record {record}: {far:.2}");
        let nodes = o["paths"].as_array().unwrap().iter();
        let nodes = nodes.flat_map(|p| p["nodes"].as_array().unwrap());
        let near = nodes.map(|n| {
            let p = point(&n["p"]);
            (p[0] - b[0]).hypot(p[1] - b[1])
        });
        let near = near.fold(f64::INFINITY, f64::min);
        assert!(near <= 6.0, "record {record}: {near:.2}");
    }
}

/// Sparse satins with no underlay (Signor Poletti, 23/12). A zigzag thinner
/// than a cover is underlay only when something is sewn over it; with nothing
/// over it, it is the satin itself. In 018 the letters S, H, M and O are all
/// satins, also those whose long passes are split: what is left as a fill or a
/// running stitch are scraps at the corners. The ring of 020 and 022 is one
/// satin (it was ten, or running stitch). The fronds of 601, with passes of
/// uneven width, are fills as before, and the tufts of 010 are no new satins.
#[test]
fn sparse_satins() {
    let (_, v) = by_name("018", &Config::default());
    let size = |o: &Value| -> u64 {
        let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
        let ends = |x: &Value| (x[0].as_u64().unwrap(), x[1].as_u64().unwrap());
        r.iter().map(ends).map(|(a, b)| b - a + 1).sum()
    };
    let of = |v: &Value, kind: &str| -> Vec<u64> {
        let all = v["objects"].as_array().unwrap().iter();
        all.filter(|o| o["stitch"]["type"] == kind)
            .map(size)
            .collect()
    };
    let (satin, all): (u64, u64) = (
        of(&v, "satin").iter().sum(),
        v["objects"].as_array().unwrap().iter().map(size).sum(),
    );
    assert!(satin as f64 > 0.93 * all as f64, "{satin} of {all}");
    // What is seen of a running stitch, without the links that go with it.
    for o in v["objects"].as_array().unwrap() {
        let gone: u64 = (o[RECOGNITION_KEY]["absorbed"]
            .as_array()
            .into_iter()
            .flatten())
        .map(|a| a["records"][1].as_u64().unwrap() - a["records"][0].as_u64().unwrap() + 1)
        .sum();
        assert!(
            o["stitch"]["type"] != "running" || size(o) - gone < 60,
            "{}",
            o["id"]
        );
    }

    for (name, from, to) in [("020", 26537, 27280), ("022", 1283, 2026)] {
        let (_, v) = by_name(name, &Config::default());
        let whole = serde_json::json!([[from, to]]);
        let ring = (v["objects"].as_array().unwrap().iter())
            .find(|o| o[RECOGNITION_KEY]["records"] == whole)
            .unwrap_or_else(|| panic!("{name}: the ring is not one object"));
        assert_eq!(ring["stitch"]["type"], "satin", "{name}");
        assert_eq!(ring["stitch"]["zigzagUnderlay"], false, "{name}");
    }

    // The spiral of 020 under the ring keeps its outer laps: through a sparse
    // satin the thread below is seen, it is no hidden travel.
    let (_, v) = by_name("020", &Config::default());
    let spiral = (v["objects"].as_array().unwrap().iter())
        .find(|o| o["stitch"]["method"] == "spiral")
        .unwrap();
    let links = |a: &Value| a["class"] == "link";
    let absorbed = spiral[RECOGNITION_KEY]["absorbed"].as_array().unwrap();
    assert!(!absorbed.iter().any(links), "{absorbed:?}");

    let count = |name: &str, kind: &str| of(&by_name(name, &Config::default()).1, kind).len();
    assert_eq!(count("601", "fill"), 8);
    assert_eq!(count("010", "satin"), 40);
}

/// Scraps (Architetto TIMEMACHINE, 22/12): a manual of one or two records is
/// no object. A penetration with a trim on both sides lays no thread (the
/// return home at the end of 010, 011, 012, 024; the lone penetrations of 015
/// and 018): it goes to the object next to it as `service.dropped`. Long
/// stitches cut into straight jumps lay thread and stay: 023-025, and two
/// places more, 018 [1277] and [1279] (one stitch of 12.5 mm in two halves) and
/// 604 [3476] (between stitches of 18 and 16 mm).
#[test]
fn no_scraps_as_objects() {
    let keep = [("018", 1277), ("018", 1279), ("604", 3476)];
    let mut found = Vec::new();
    for f in check::dst_files() {
        let n = &f.name[..3];
        if ["023", "024", "025"].contains(&n) {
            continue;
        }
        let (_, v) = run_mode(&f, &Config::default());
        for o in v["objects"].as_array().unwrap() {
            let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
            let count = |x: &Value| x[1].as_u64().unwrap() - x[0].as_u64().unwrap() + 1;
            let records: u64 = r.iter().map(count).sum();
            if o["stitch"]["type"] == "manual" && records < 3 {
                let at = r[0][0].as_u64().unwrap();
                if !keep.contains(&(n, at)) {
                    found.push(format!("{n} {} {at}", o["id"]));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
    let (_, v) = by_name("010", &Config::default());
    let objects = v["objects"].as_array().unwrap();
    let report = &objects.last().unwrap()[RECOGNITION_KEY]["approximations"];
    let dropped = report
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["code"] == "service.dropped" && a["scraps"][0][0] == 1680);
    assert!(dropped, "{report}");
}

/// A tie is a property of the object, like an underlay: the file says which
/// one, never how large (Signor Poletti, 23/12). The loss is said once for the
/// whole file. No file of the collection has a scale or a length of a tie.
///
/// The last passes of a satin are not a tie even when the very last stitch is
/// half a pass, the step into the middle that closes the column (605, from
/// record 8079: 3.4, 3.5, 3.5 and 1.8 mm; it was a bowtie at 307 %).
#[test]
fn ties_say_only_their_style() {
    let sizes = [
        "startScale",
        "endScale",
        "startLength",
        "endLength",
        "lockScale",
        "lockLength",
    ];
    for f in check::dst_files() {
        let (_, v) = run_mode(&f, &Config::default());
        let none = |m: &Value, at: &str| {
            for k in sizes {
                assert!(m.get(k).is_none(), "{} {at}: {k}", f.name);
            }
        };
        none(&v["machine"], "machine");
        let mut service = false;
        for o in v["objects"].as_array().unwrap() {
            let id = o["id"].as_str().unwrap();
            none(&o["lock"], id);
            let report = o[RECOGNITION_KEY]["approximations"].as_array().unwrap();
            for a in report {
                let code = a["code"].as_str().unwrap();
                assert!(!code.ends_with("sizeNotKept"), "{} {id}: {code}", f.name);
            }
            let absorbed = o[RECOGNITION_KEY]["absorbed"].as_array();
            service |= absorbed.is_some_and(|a| a.iter().any(|x| x["class"] != "link"));
        }
        // Said once for the whole file, and only where there is something.
        let all = v["nova"]["ext"][RECOGNITION_KEY]["warnings"].as_array();
        let said = all.map_or(0, |w| {
            let one = |x: &&Value| x["code"] == "service.sizeNotKept";
            w.iter().filter(one).count()
        });
        assert_eq!(said, usize::from(service), "{}", f.name);
    }
    // A bean stitch ends with stitches like all its others: no tie either.
    for (name, last) in [("513", 67), ("514", 60), ("009", 359)] {
        let (_, v) = by_name(name, &Config::default());
        let objects = v["objects"].as_array().unwrap();
        let o = (objects.iter())
            .find(|o| {
                let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
                r.iter().any(|x| x[1] == last)
            })
            .unwrap();
        assert_eq!(o["ties"], "none", "{name}");
    }
    // The object that ends a satin with half a pass: no tie there.
    for (name, last) in [("605", 8082), ("506", 214), ("003", 1393), ("007", 596)] {
        for f in check::dst_files()
            .iter()
            .filter(|f| f.name.starts_with(name))
        {
            let (_, v) = run_mode(f, &Config::default());
            let holds = |o: &&Value| {
                let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
                r.iter().any(|x| x[1] == last)
            };
            for o in v["objects"].as_array().unwrap().iter().filter(holds) {
                let t = o["ties"].as_str().unwrap();
                assert!(
                    ["none", "start"].contains(&t),
                    "{} {}: {t}",
                    f.name,
                    o["id"]
                );
                assert!(o["lock"].get("end").is_none(), "{} {}", f.name, o["id"]);
            }
        }
    }
}

/// The underlay of the large frond of 601 is the frond's, not the small leaf's
/// next to it, sewn in the same go: from record 8070 some of it was taken for
/// the leaf. The file as DST gave a false satin, as PES and JEF, with the
/// points rounded otherwise, the whole leaf as `manual`. Now the three agree.
#[test]
fn frond_and_leaf_601() {
    let folder = check::repo_root().join("engine/tests");
    let types = |path: &str| -> Vec<(String, usize)> {
        let bytes = std::fs::read(folder.join(path)).unwrap();
        let r = recognize(&bytes, path.rsplit('/').next().unwrap(), &Config::default()).unwrap();
        let v: Value = serde_json::from_slice(&r.nsd.unwrap()).unwrap();
        let all = v["objects"].as_array().unwrap();
        let of = |t: &str| (all.iter()).filter(|o| o["stitch"]["type"] == t).count();
        ["satin", "fill", "manual"]
            .map(|t| (t.to_owned(), of(t)))
            .into()
    };
    let dst = types("dst/601-stemma-repubblica/disegno.dst");
    assert_eq!(dst[2].1, 0, "{dst:?}");
    for f in ["pes", "jef"] {
        // The points of the converter, five in six a tenth of a millimetre off
        // those of the DST: the same shapes all the same. A tip of the frond was
        // a satin or not by how its rows lean (`params`), and nine stitches at the
        // root of the leaf were a column of their own (`small_columns`).
        let other = types(&format!("formati/novastitch/601-stemma-repubblica.{f}"));
        assert_eq!(other, dst, "{f}");
        // The points of the DST themselves: the same objects, stitch by stitch.
        let same = types(&format!("formati/pyembroidery/601-stemma-repubblica.{f}"));
        assert_eq!(same, dst, "{f}");
    }
    // The tip of the leaf, sewn before the rest (from record 8530), is of the
    // leaf: one satin. The same for a tip of a column of 020.
    for (name, a, b) in [("601", 8535, 8600), ("020", 14800, 14000)] {
        let (_, v) = by_name(name, &Config::default());
        let at = |record: u64| {
            let holds = |o: &&Value| {
                let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
                (r.iter()).any(|x| (x[0].as_u64()..=x[1].as_u64()).contains(&Some(record)))
            };
            let all = v["objects"].as_array().unwrap();
            let o = all.iter().find(holds).unwrap();
            (o["id"].clone(), o["stitch"]["type"].clone())
        };
        assert_eq!(at(a), at(b), "{name}");
        assert_eq!(at(a).1, "satin", "{name}");
    }
}

/// The seven squares of 514, the same bean stitch with seven ties
/// (`verita.json`): none, small ones (squares 2–4), and wide ones sewn back
/// over the line itself (5–7, up to 26 stitches).
#[test]
fn ties_of_the_seven_squares() {
    let (_, v) = by_name("514", &Config::default());
    let ties: Vec<&str> = (v["objects"].as_array().unwrap().iter())
        .map(|o| o["ties"].as_str().unwrap())
        .collect();
    assert_eq!(
        ties,
        ["none", "both", "both", "both", "both", "both", "both"]
    );
}

/// An underlay belongs to the shape it is under, like a tie: the file says
/// that it is there and its kind, the Designer sews it by its own rules
/// (Signor Poletti, 23/12). Nowhere in the collection a measure of it.
///
/// It is one thing for the whole letter: in 611, 612 and 614 every group has
/// the underlay of all its columns first, in 613 none, whatever splinter of
/// one or two stitches is left between the covers (612, last letter, records
/// 17703–17704).
#[test]
fn underlay_says_only_its_kind() {
    let sewn = [
        "centerWalkRepeats",
        "centerWalkPosition",
        "contourInset",
        "contourUnderlayRepeats",
        "secondRail",
        "zigzagUnderlaySpacing",
        "zigzagUnderlayInset",
        "underlayStitchLength",
        "underlayAngle",
        "underlayAngles",
        "underlaySpacing",
        "underlayInset",
    ];
    for f in check::dst_files() {
        let (_, v) = run_mode(&f, &Config::default());
        for o in v["objects"].as_array().unwrap() {
            for k in sewn {
                assert!(o["stitch"].get(k).is_none(), "{} {}: {k}", f.name, o["id"]);
            }
        }
        let want = match &f.name[..3] {
            "611" | "612" | "614" => "first",
            "613" => "perPart",
            _ => continue,
        };
        for g in split_groups(&v) {
            assert_eq!(g["underlay"], want, "{} {}", f.name, g["id"]);
        }
    }
}

/// The small letters of 605 (test of the Signor Poletti, 22/12). The B of
/// BABBINI in the oval, 4 mm high, is two pieces that touch: they are one
/// group, with a cut, all three of them; before, the lower bowl (2.3 mm) had no
/// side near the end of the other piece and the group was not made. The crossbar of the A is a line.
#[test]
fn small_letters_605() {
    let (_, v) = by_name("605", &Config::default());
    let objects = v["objects"].as_array().unwrap();
    // The object a record of the original is in.
    let holding = |record: u64| {
        objects
            .iter()
            .find(|o| {
                let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
                r.iter()
                    .any(|x| x[0].as_u64().unwrap() <= record && record <= x[1].as_u64().unwrap())
            })
            .unwrap()
    };
    let group_of = |record: u64| holding(record)["group"].as_str().unwrap().to_owned();
    // The two pieces of each B: the big one and the lower bowl.
    for (a, b) in [(5470, 5535), (5630, 5695), (5730, 5795)] {
        assert_eq!(group_of(a), group_of(b), "{a} {b}");
        let g = (split_groups(&v).iter())
            .find(|g| g["id"] == group_of(a).as_str())
            .unwrap()
            .clone();
        // One at the foot; at the waist too where the two bowls touch.
        assert!([1, 2].contains(&g["cuts"].as_array().unwrap().len()), "{a}");
    }
    // The crossbar of the small A: two straight stitches back and forth,
    // 1 mm in sight between the legs (Architetto TIMEMACHINE, 22/12, §2.3).
    assert_eq!(
        holding(5552)["stitch"]["type"],
        "running",
        "traversa della A"
    );
    // The C of RACING has a centre walk; how many passes, and so the end the
    // cover begins from, the Designer decides (Signor Poletti, 23/12).
    assert_eq!(holding(1450)["stitch"]["centerWalk"], true);
}

/// The drawing in running stitch of 605 (Signor Poletti, 16/12): what is
/// attached is one path, the oval drawn once with the belt that hangs on it;
/// the three dots are apart and the thread between them is a join.
#[test]
fn attached_is_one_path_605() {
    let (_, v) = by_name("605", &travel_on());
    let objects = v["objects"].as_array().unwrap();
    let k = objects.iter().position(|o| o["routed"] == true).unwrap();
    assert_eq!(objects.iter().filter(|o| o["routed"] == true).count(), 1);
    let path = &objects[k];
    assert_eq!(path["stitch"]["repeats"], 3);
    assert_eq!(path["paths"].as_array().unwrap().len(), 1);
    assert!(path["paths"][0]["nodes"].as_array().unwrap().len() <= 80);
    let way = |o: &&Value| o[RECOGNITION_KEY]["recognized"] == "link";
    let dots: Vec<&Value> = objects[..k]
        .iter()
        .rev()
        .filter(|o| !way(o))
        .take(3)
        .collect();
    for dot in dots {
        let nodes = dot["paths"][0]["nodes"].as_array().unwrap();
        assert!((11..=12).contains(&nodes.len()), "{}", nodes.len());
        assert_eq!(dot["link"], "join");
    }
}

/// 603: every path as it is sewn, its double lines kept; a freckle is whole,
/// not two ties with a stitch between them.
#[test]
fn portrait_603() {
    let (_, v) = by_name("603", &Config::default());
    let objects = v["objects"].as_array().unwrap();
    assert!(objects.len() <= 25, "{}", objects.len());
    assert!(objects.iter().all(|o| o.get("routed").is_none()));
    let nodes = |o: &Value| o["paths"][0]["nodes"].as_array().unwrap().len();
    let freckles = objects.iter().filter(|o| (7..=10).contains(&nodes(o)));
    assert!(freckles.count() >= 11);
}

/// The green brush of 602 (Architetto TIMEMACHINE, 16/12): records 4764–4874
/// are the underlay of what is sewn at 5090–5255, not a line in sight; the
/// stitches over them are kept, and no object lies there in running stitch.
#[test]
fn brush_of_602() {
    let (_, v) = by_name("602", &Config::default());
    let objects = v["objects"].as_array().unwrap();
    assert!(objects.iter().all(|o| o["stitch"]["type"] != "running"));
    let brush = (objects.iter())
        .find(|o| {
            let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
            r.iter()
                .any(|r| r[0].as_u64() <= Some(5090) && r[1].as_u64() >= Some(5255))
        })
        .unwrap();
    assert_eq!(brush["stitch"]["type"], "fill");
    assert_eq!(brush["stitch"]["underlay"], true);
    let absorbed = brush[RECOGNITION_KEY]["absorbed"].as_array().unwrap();
    assert!(absorbed.iter().all(|a| a["class"] == "underlay"));
}

/// A travel in sight is on the road of the original and says so in the report
/// with its mm (Architetto TIMEMACHINE, 16/12); with `params.linkInSight`
/// off there is none.
#[test]
fn travels_in_sight() {
    const CODE: &str = "link.shownAsOriginal";
    let shown = |v: &Value| -> Vec<(Value, f64)> {
        let mut out = Vec::new();
        for o in v["objects"].as_array().unwrap() {
            let a = o[RECOGNITION_KEY]["approximations"].as_array();
            for x in a.into_iter().flatten().filter(|x| x["code"] == CODE) {
                out.push((o.clone(), x["shown"].as_f64().unwrap()));
            }
        }
        out
    };
    let off =
        Config::from_json(r#"{"params": {"linkInSight": false, "route": "fewerTrims"}}"#).unwrap();
    assert!(shown(&by_name("605", &off).1).is_empty());
    let (r, v) = by_name("605", &travel_on());
    let found = shown(&v);
    // To the three dots and on to the path.
    assert!(found.len() >= 3, "{}", found.len());
    assert!(found.iter().all(|x| x.1 > 0.0 && x.1 < 20.0));
    let origin = &v["options"]["origin"];
    let o = |d: usize| origin[d].as_f64().unwrap();
    let pens: Vec<[f64; 2]> = r.stitches.records.iter().map(|x| [x.x, x.y]).collect();
    for (walk, _) in found
        .iter()
        .filter(|x| x.0[RECOGNITION_KEY]["recognized"] == "link")
    {
        for n in walk["paths"][0]["nodes"].as_array().unwrap() {
            let p = [0, 1].map(|d| n["p"][d].as_f64().unwrap() - o(d));
            let off = (pens.windows(2))
                .map(|w| nsd_rec_shape::geom::point_segment(p, w[0], w[1]).0)
                .fold(f64::INFINITY, f64::min);
            assert!(off <= 0.4, "{off}");
        }
    }
}

/// `params.fills = manual` keeps the fills stitch by stitch.
#[test]
fn fills_as_points() {
    let cfg = Config::from_json(r#"{"params": {"fills": "manual"}}"#).unwrap();
    let (_, v) = by_name("605", &cfg);
    let objects = v["objects"].as_array().unwrap();
    assert!(objects.iter().all(|o| o["stitch"]["type"] != "fill"));
    assert!(objects.iter().any(|o| o["stitch"]["type"] == "manual"));
}

/// ELENA of 003: the second E and the N touch and are one region, but no
/// object holds both letters.
#[test]
fn elena_003() {
    let (_, v) = by_name("003", &Config::default());
    for o in v["objects"].as_array().unwrap() {
        let has = |a: u64, b: u64| {
            (o[RECOGNITION_KEY]["records"]
                .as_array()
                .into_iter()
                .flatten())
            .any(|r| r[0].as_u64().unwrap() <= b && a <= r[1].as_u64().unwrap())
        };
        assert!(!(has(3850, 3980) && has(4000, 4170)), "{}", o["id"]);
    }
}

fn split_groups(v: &Value) -> &[Value] {
    v["nova"]["splitGroups"].as_array().map_or(&[], |g| g)
}

fn point(v: &Value) -> [f64; 2] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]
}

/// The A of 508 as a «Dividi e dirigi» group (Signor Poletti, 16/12): the
/// legs whole to the top, one over the other; a cut at each end of the bar;
/// the density of the longest column; 0.3 mm at the cuts; it begins and ends
/// where the original does.
#[test]
fn group_a_508() {
    let (_, v) = by_name("508", &Config::default());
    let g = &split_groups(&v)[0];
    let nodes = |k: usize| g["source"]["paths"][k]["nodes"].as_array().unwrap().len();
    assert_eq!((nodes(0), nodes(1)), (8, 3));
    let count = |k: &str| g[k].as_array().unwrap().len();
    assert_eq!((count("cuts"), count("laps"), count("pieceIds")), (2, 1, 3));
    // Across the stitches: along the leaning leg it is 0.45.
    assert_eq!(g["stitch"]["spacing"], 0.4);
    assert_eq!(
        (&g["overlap"], &g["underlay"]),
        (&json!(0.3), &json!("first"))
    );
    let o = v["objects"].as_array().unwrap();
    assert_eq!((&g["start"], &g["end"]), (&o[0]["start"], &o[2]["end"]));
    let (a, b) = (point(&g["laps"][0][0]), point(&g["laps"][0][1]));
    assert!((a[1] - b[1]).abs() > 6.0, "{a:?} {b:?}");
}

/// The X of 612: the thin leg, sewn last, stays whole and the two halves of
/// the wide one stop at its sides.
#[test]
fn group_x_612() {
    let (_, v) = by_name("612", &Config::default());
    let all = split_groups(&v);
    assert_eq!(all.len(), 21);
    let x = all.iter().find(|g| g["pieceIds"][0] == "o78").unwrap();
    let count = |k: &str| x[k].as_array().unwrap().len();
    assert_eq!((count("cuts"), count("laps"), count("pieceIds")), (6, 0, 7));
    // The two cuts of the crossing run side by side.
    let slant: Vec<f64> = (x["cuts"].as_array().unwrap().iter())
        .map(|c| (point(&c[0]), point(&c[1])))
        .map(|(a, b)| ((b[1] - a[1]) / (b[0] - a[0])).atan().to_degrees())
        .filter(|t| t.abs() > 20.0)
        .collect();
    assert!(
        slant.len() == 2 && (slant[0] - slant[1]).abs() < 15.0,
        "{slant:?}"
    );
}

/// In every file: the pieces and the links of a group carry its name, no
/// object is in two, letters that only come near stay apart (E and N of 003),
/// and every line ends on the outline.
#[test]
fn groups_hold_together() {
    for f in check::dst_files() {
        let (_, v) = run_mode(&f, &Config::default());
        let objects = v["objects"].as_array().unwrap();
        let group = |id: &Value| &objects.iter().find(|o| o["id"] == *id).unwrap()["group"];
        let mut seen = std::collections::BTreeSet::new();
        for g in split_groups(&v) {
            for id in ["pieceIds", "linkIds"]
                .iter()
                .flat_map(|k| g[*k].as_array().unwrap())
            {
                assert_eq!(group(id), &g["id"], "{}", f.name);
                assert!(seen.insert(id.to_string()), "{} {id}", f.name);
            }
            let mut edge: Vec<[[f64; 2]; 2]> = Vec::new();
            for p in g["source"]["paths"].as_array().unwrap() {
                let n = p["nodes"].as_array().unwrap();
                for (a, b) in n.iter().zip(n.iter().cycle().skip(1)) {
                    let (p, q) = (point(&a["p"]), point(&b["p"]));
                    let o = a.get("o").map_or(p, point);
                    let i = b.get("i").map_or(q, point);
                    let at = |k: usize| {
                        let (u, w) = (k as f64 / 128.0, 1.0 - k as f64 / 128.0);
                        [0, 1].map(|d| {
                            w * w * w * p[d]
                                + 3.0 * w * w * u * o[d]
                                + 3.0 * w * u * u * i[d]
                                + u * u * u * q[d]
                        })
                    };
                    edge.extend((0..128).map(|k| [at(k), at(k + 1)]));
                }
            }
            for l in ["cuts", "laps"]
                .iter()
                .flat_map(|k| g[*k].as_array().unwrap())
            {
                for p in [point(&l[0]), point(&l[1])] {
                    let d = (edge.iter())
                        .map(|s| nsd_rec_shape::geom::point_segment(p, s[0], s[1]).0)
                        .fold(f64::INFINITY, f64::min);
                    // On the curve itself: on 16 chords of it the V of 018 was
                    // 0.024 off.
                    assert!(d < 0.002, "{} {} {p:?}: {d}", f.name, g["id"]);
                }
            }
        }
    }
    let (_, v) = by_name("003", &Config::default());
    let pieces: Vec<&Value> = split_groups(&v).iter().map(|g| &g["pieceIds"]).collect();
    assert!(pieces.contains(&&json!(["o15", "o16"])));
    assert!(pieces.contains(&&json!(["o17", "o18", "o19"])));
}

/// K.5: a blanket stitch and a zigzag of constant width are one line with
/// their method, their width and their spacing.
#[test]
fn k5_teeth() {
    for (file, method) in [("festone", "eStitch"), ("zigzag", "zigzag")] {
        for form in ["dritto", "curvo", "chiuso"] {
            let name = format!("linea-{file}-{form}");
            let t = check::truth_file(&name);
            let r = recognize(&t.dst_bytes(), &t.file_name(), &Config::default()).unwrap();
            let v: Value = serde_json::from_slice(&r.nsd.unwrap()).unwrap();
            let objects = v["objects"].as_array().unwrap();
            assert_eq!(objects.len(), 1, "{name}");
            let s = &objects[0]["stitch"];
            assert_eq!(
                (&s["type"], &s["method"]),
                (&"satin".into(), &method.into())
            );
            let near = |k: &str, want: f64, tol: f64| {
                let got = s[k].as_f64().unwrap();
                assert!((got - want).abs() <= tol, "{name} {k}: {got}");
            };
            near("width", 3.0, 0.1);
            near("spacing", 2.0, 0.05);
            let paths = objects[0]["paths"].as_array().unwrap();
            assert_eq!(paths.len(), 1, "{name}");
            assert_eq!(paths[0]["closed"], form == "chiuso", "{name}");
            assert!(paths[0]["nodes"].as_array().unwrap().len() <= 6, "{name}");
        }
    }
}

fn recognized(bytes: &[u8], name: &str) -> Value {
    let r = recognize(bytes, name, &Config::default()).unwrap();
    let nsd = r.nsd.unwrap();
    check::assert_valid("nsd", &nsd);
    serde_json::from_slice(&nsd).unwrap()
}

/// The report of an object with this code.
fn report<'a>(o: &'a Value, code: &str) -> Option<&'a Value> {
    let all = o[RECOGNITION_KEY]["approximations"].as_array().unwrap();
    all.iter().find(|a| a["code"] == code)
}

fn off(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// K.7, geometry: a satin 4 mm wide around a corner of 60°, 90° and 120°.
/// The two vertices are where the straight sides meet, within 0.2 mm, and the
/// style is written.
#[test]
fn k7_corners() {
    for degrees in [60.0_f64, 90.0, 120.0] {
        let t = check::truth_file(&format!("satin-angolo-{degrees}"));
        let (v, want) = (recognized(&t.dst_bytes(), &t.file_name()), t.design());
        let origin = |v: &Value| point(&v["options"]["origin"]);
        let (a, b) = (origin(&v), origin(&want));
        // The vertex of the middle line, half the width of the diagonal away.
        let m = point(&want["objects"][0]["paths"][0]["nodes"][1]["p"]);
        let half = 2.0 / (degrees / 2.0).to_radians().sin();
        let objects = v["objects"].as_array().unwrap();
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0]["stitch"]["cornerStyle"], "normal");
        let nodes: Vec<[f64; 2]> = (objects[0]["paths"].as_array().unwrap().iter())
            .flat_map(|p| p["nodes"].as_array().unwrap())
            .map(|n| point(&n["p"]))
            .collect();
        for y in [-half, half] {
            let vertex = [m[0] + a[0] - b[0], m[1] + y + a[1] - b[1]];
            let d = nodes.iter().map(|n| off(*n, vertex));
            let d = d.fold(f64::INFINITY, f64::min);
            assert!(d <= 0.2, "{degrees}°: vertice a {d:.2} mm");
        }
    }
}

/// K.7, styles (D11): the same corners sewn as two arms, cut aslant (`mitred`),
/// one past the end of the other (`capped`), one over the other (`overlap`).
/// The two arms are a group, its line is on the corner and its style is
/// written; the corner of 702 is mitred.
#[test]
fn k7_styles() {
    for degrees in [60.0_f64, 90.0, 120.0] {
        for style in ["mitred", "capped", "overlap"] {
            let name = format!("satin-angolo-{degrees}-{style}");
            let t = check::truth_file(&name);
            let (v, want) = (recognized(&t.dst_bytes(), &t.file_name()), t.design());
            let (a, b) = (
                point(&v["options"]["origin"]),
                point(&want["options"]["origin"]),
            );
            let groups = split_groups(&v);
            assert_eq!(groups.len(), 1, "{name}");
            let g = &groups[0];
            assert_eq!(g["stitch"]["cornerStyle"], style, "{name}");
            let count = |k: &str| g[k].as_array().unwrap().len();
            let lap = usize::from(style == "overlap");
            assert_eq!((count("cuts"), count("laps")), (1 - lap, lap), "{name}");
            let nodes = g["source"]["paths"][0]["nodes"].as_array().unwrap();
            assert!(nodes.iter().all(|n| n.get("corner").is_none()), "{name}");
            // From the inner vertex to the outer one, or across an arm.
            let half = 2.0 / (degrees / 2.0).to_radians().sin();
            let m = [75.0 + a[0] - b[0], 55.0 + a[1] - b[1]];
            let l = &g[if lap == 1 { "laps" } else { "cuts" }][0];
            let l = [point(&l[0]), point(&l[1])];
            let near = |q: [f64; 2]| off(l[0], q).min(off(l[1], q));
            let (inner, outer) = ([m[0], m[1] + half], [m[0], m[1] - half]);
            assert!(near(inner) <= 0.35, "{name}: {l:?} {inner:?}");
            if style != "capped" {
                // Rows under 1 mm at a point are no rows of the column: the tip is
                // 0.8 mm short at 120°.
                assert!(near(outer) <= 0.85, "{name}: {l:?} {outer:?}");
            }
        }
    }
    let (_, v) = by_name("702", &Config::default());
    assert_eq!(split_groups(&v)[0]["stitch"]["cornerStyle"], "mitred");
}

/// `Node.corner` (NOVAstitch rev 2205): three corners in a row, mitred, capped,
/// mitred. The group is mitred, and capped is on the node of its source nearest
/// to the inner vertex of the second corner, nowhere else.
#[test]
fn corner_exception_on_inner_vertex() {
    let t = check::truth_file("satin-scala-eccezione");
    let (v, want) = (recognized(&t.dst_bytes(), &t.file_name()), t.design());
    let (a, b) = (
        point(&v["options"]["origin"]),
        point(&want["options"]["origin"]),
    );
    let groups = split_groups(&v);
    assert_eq!(groups.len(), 1);
    let g = &groups[0];
    assert_eq!(g["stitch"]["cornerStyle"], "mitred");
    let mut marked = Vec::new();
    for p in g["source"]["paths"].as_array().unwrap() {
        for n in p["nodes"].as_array().unwrap() {
            if let Some(c) = n.get("corner") {
                marked.push((c.as_str().unwrap().to_string(), point(&n["p"])));
            }
        }
    }
    assert_eq!(marked.len(), 1, "{marked:?}");
    assert_eq!(marked[0].0, "capped");
    // The inner vertex of the second corner, in the truth file at (62, 68).
    let inner = [62.0 + a[0] - b[0], 68.0 + a[1] - b[1]];
    assert!(off(marked[0].1, inner) <= 0.3, "{marked:?} {inner:?}");
}

/// A column against the side of another is no corner: the stem of a T, a serif,
/// the crossing of an X. The legs of A, M, N, V and W are one over the other.
#[test]
fn corners_of_letters() {
    let (_, v) = by_name("611", &Config::default());
    let styles: Vec<&str> = (split_groups(&v).iter())
        .map(|g| g["stitch"]["cornerStyle"].as_str().unwrap())
        .collect();
    let over = |k: &usize| styles[*k] == "overlap";
    // A, M, N, V, W.
    assert_eq!((0..15).filter(over).collect::<Vec<_>>(), [0, 6, 7, 11, 12]);
    for name in ["611", "612", "613", "614"] {
        let (_, v) = by_name(name, &Config::default());
        for g in split_groups(&v) {
            let s = &g["stitch"]["cornerStyle"];
            assert!(s == "normal" || s == "overlap", "{name} {} {s}", g["id"]);
        }
    }
}

/// The way out in the middle of a column (Architetto TIMEMACHINE, 17/12): the
/// next piece of the letter begins on it, so the thread goes on and is not
/// cut. The original cuts 612 23 times.
#[test]
fn way_out_in_mid_column() {
    let (_, v) = by_name("612", &travel_on());
    let objects = v["objects"].as_array().unwrap();
    let trims = objects.iter().filter(|o| o["trimAfter"] == true).count();
    assert!(trims <= 24, "{trims} tagli");
    let last = |g: &Value| g["pieceIds"].as_array().unwrap().last().unwrap().clone();
    let ends: Vec<Value> = split_groups(&v).iter().map(last).collect();
    let mut halfway = 0;
    for o in objects.iter().filter(|o| o["stitch"]["type"] == "satin") {
        let inside =
            o["trimAfter"] == true && o["group"].as_str().is_some_and(|g| g.starts_with('g'));
        assert!(!inside || ends.contains(&o["id"]), "{} tagliato", o["id"]);
        let paths = o["paths"].as_array().unwrap();
        let (Some(end), [a, b]) = (o.get("end"), &paths[..]) else {
            continue;
        };
        let (a, b) = (
            a["nodes"].as_array().unwrap(),
            b["nodes"].as_array().unwrap(),
        );
        let cap = |k: usize| {
            let (p, q) = (point(&a[k]["p"]), point(&b[k]["p"]));
            [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])]
        };
        let far = [cap(0), cap(a.len() - 1)].map(|c| off(c, point(end)));
        halfway += usize::from(far[0].min(far[1]) > 1.0);
    }
    assert!(halfway >= 20, "{halfway}");
}

/// The arch of the m of 614: the short stitches of the bend made the inner
/// edge look the longer one, and the spacing 0.98 mm.
#[test]
fn spacing_on_a_bend() {
    let (_, v) = by_name("614", &Config::default());
    for o in v["objects"].as_array().unwrap() {
        if o["stitch"]["type"] == "satin" {
            let s = o["stitch"]["spacing"].as_f64().unwrap();
            assert!(s <= 0.6, "{}: {s}", o["id"]);
        }
    }
}

/// Every satin says the style of its corners. In one column the stitches turn
/// around them little by little, so it is `normal`: 23 satins whose edges turn
/// far from each other had none, and they are curves (Signor Poletti, 17/12 and
/// 22/12; at most 17° from a pass to the next, where 35° cut a column).
#[test]
fn corner_styles_are_written() {
    for name in ["001", "508", "601", "602", "605", "612"] {
        let (_, v) = by_name(name, &Config::default());
        for o in v["objects"].as_array().unwrap() {
            if o["stitch"]["type"] == "satin" {
                assert_eq!(o["stitch"]["cornerStyle"], "normal", "{name} {}", o["id"]);
            }
            assert!(report(o, "corner.styleUnknown").is_none());
        }
    }
}

/// The two rails of a column never cross: a stitch along the edge in the
/// middle of the J of 019 swapped them, four short stitches in a row made a
/// spike in the r of 614.
#[test]
fn rails_do_not_cross() {
    let cross = |p: [f64; 2], q: [f64; 2], r: [f64; 2], s: [f64; 2]| {
        let side = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        side(p, q, r) * side(p, q, s) < -1e-6 && side(r, s, p) * side(r, s, q) < -1e-6
    };
    for (file, ids) in [("019", &["o21", "o30"][..]), ("614", &["o34"])] {
        let (_, v) = by_name(file, &Config::default());
        for o in v["objects"].as_array().unwrap() {
            if !ids.iter().any(|i| o["id"] == *i) {
                continue;
            }
            let rail = |k: usize| -> Vec<[f64; 2]> {
                let nodes = o["paths"][k]["nodes"].as_array().unwrap().iter();
                nodes.map(|n| point(&n["p"])).collect()
            };
            let (a, b) = (rail(0), rail(1));
            let crossed = a.windows(2).any(|p| {
                let mut q = b.windows(2);
                q.any(|q| cross(p[0], p[1], q[0], q[1]))
            });
            assert!(!crossed, "{file} {}", o["id"]);
            assert_eq!(o["stitch"]["cornerStyle"], "normal", "{file} {}", o["id"]);
        }
    }
}

/// K.8: the tips of A and V of the program of origin (611–614). The outer corners of the
/// letter at its tip lie on its legs, prolonged from where they are straight,
/// and reach the last row.
#[test]
fn k8_tips_of_a_and_v() {
    // Where the letter begins (left, top of its box), mm; the tip on top.
    for (file, group, on_top) in [
        ("611", "g1", true),
        ("611", "g12", false),
        ("612", "g1", true),
        ("612", "g16", false),
        ("613", "g15", false),
        ("614", "g17", false),
    ] {
        let (r, v) = by_name(file, &Config::default());
        let o = point(&v["options"]["origin"]);
        let needles: Vec<[f64; 2]> = (r.stitches.records.iter())
            .filter(|x| x.command.is_penetration())
            .map(|x| [x.x + o[0], x.y + o[1]])
            .collect();
        let g = split_groups(&v).iter().find(|g| g["id"] == group).unwrap();
        let ring: Vec<[f64; 2]> = (g["source"]["paths"][0]["nodes"].as_array().unwrap().iter())
            .map(|n| point(&n["p"]))
            .collect();
        let n = ring.len();
        let ys = ring.iter().map(|p| if on_top { p[1] } else { -p[1] });
        let tip = ys.fold(f64::INFINITY, f64::min);
        let at_tip = |p: [f64; 2]| ((if on_top { p[1] } else { -p[1] }) - tip).abs() <= 0.3;
        let mut legs = 0;
        for i in 0..n {
            // A leg: what comes to the tip from far, straight, on either way
            // around; a node in the middle of it does not end it.
            for step in [1, n - 1] {
                let (to, next) = (ring[i], ring[(i + step) % n]);
                if !at_tip(to) || at_tip(next) {
                    continue;
                }
                let way = |p: [f64; 2], q: [f64; 2]| (q[1] - p[1]).atan2(q[0] - p[0]).to_degrees();
                let (mut k, mut from) = ((i + step) % n, next);
                while (way(from, ring[(k + step) % n]) - way(to, next)).abs() < 3.0 {
                    k = (k + step) % n;
                    from = ring[k];
                }
                let l = off(from, to);
                if l < 6.0 {
                    continue;
                }
                // The needles along it, away from its ends: their line.
                let u = [(to[0] - from[0]) / l, (to[1] - from[1]) / l];
                let place = |p: &[f64; 2]| {
                    let d = [p[0] - from[0], p[1] - from[1]];
                    (d[0] * u[0] + d[1] * u[1], d[1] * u[0] - d[0] * u[1])
                };
                let on: Vec<(f64, f64)> = (needles.iter().map(place))
                    .filter(|(t, w)| w.abs() <= 0.35 && (0.15 * l..0.75 * l).contains(t))
                    .collect();
                assert!(on.len() >= 5, "{file} {group}");
                let k = on.len() as f64;
                let (mt, mw) = on
                    .iter()
                    .fold((0.0, 0.0), |s, p| (s.0 + p.0 / k, s.1 + p.1 / k));
                let (mut num, mut den) = (0.0, 0.0);
                for (t, w) in &on {
                    num += (t - mt) * (w - mw);
                    den += (t - mt) * (t - mt);
                }
                let w = mw + num / den * (l - mt);
                assert!(
                    w.abs() <= 0.2,
                    "{file} {group}: punta a {w:.2} mm dal fianco"
                );
                legs += 1;
            }
        }
        assert!(legs >= 2, "{file} {group}: {legs} fianchi");
    }
}

/// K.9: under the R of 602 one underlay runs below more than one column: it
/// is on in each, and the report says so.
#[test]
fn k9_one_underlay_many_covers() {
    let (_, v) = by_name("602", &Config::default());
    let shared: Vec<&Value> = (v["objects"].as_array().unwrap().iter())
        .filter(|o| report(o, "underlay.multiCover").is_some())
        .collect();
    // The two columns of the R.
    let r = shared.iter().filter(|o| o["group"] == "g1");
    assert_eq!(r.count(), 2);
    for o in shared {
        let kinds = [
            "centerWalk",
            "contourUnderlay",
            "zigzagUnderlay",
            "underlay",
        ];
        assert!(kinds.iter().any(|k| o["stitch"][*k] == true), "{}", o["id"]);
    }
}

/// K.10, C.16: two columns with the short way from one to the other, then a
/// line sewn over the edge of both: the way is dropped and reported, the line
/// is an object of its own.
#[test]
fn k10_way_and_detail() {
    let mut s = nsd_rec_testkit::synth::Seq::new();
    s.satin_x(0, 0, 300, 40, 2);
    // The short way to the second column, 8 mm on.
    s.run_to(380, 0, 20);
    s.satin_x(380, 0, 300, 40, 2);
    // Back over the upper edge of both, beyond it by a step.
    s.run_to(680, 42, 20);
    s.run_to(0, 42, 25);
    let bytes = nsd_rec_testkit::build(&s.desc()).unwrap();
    let v = recognized(&bytes, "prova.dst");
    let objects = v["objects"].as_array().unwrap();
    let kinds: Vec<&str> = (objects.iter())
        .filter(|o| o[RECOGNITION_KEY]["recognized"] != "link")
        .map(|o| o["stitch"]["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["satin", "satin", "running"]);
    let dropped: Vec<u64> = (objects.iter())
        .filter_map(|o| report(o, "service.dropped")?["records"].as_u64())
        .collect();
    assert!(
        !dropped.is_empty() && dropped.iter().sum::<u64>() <= 10,
        "{dropped:?}"
    );
    let line = objects.last().unwrap();
    let long = line["paths"][0]["nodes"].as_array().unwrap();
    let (a, b) = (point(&long[0]["p"]), point(&long[long.len() - 1]["p"]));
    assert!((off(a, b) - 68.0).abs() <= 0.5, "{a:?} {b:?}");
}

/// Circles and rings are circles (Signor Poletti, 22/12): four nodes on the
/// quadrants, the hole too, at the radius of the original (503: 40 mm,
/// 505: 40 and 15 mm).
#[test]
fn circles_are_circles() {
    let all = check::dst_files();
    for (name, radii) in [
        ("503-cerchio-tatami", vec![20.0]),
        ("505-anello-tatami", vec![20.0, 7.5]),
    ] {
        let f = all.iter().find(|f| f.name == name).unwrap();
        let (_, v) = run_mode(f, &Config::default());
        let fills: Vec<&Value> = (v["objects"].as_array().unwrap().iter())
            .filter(|o| o["stitch"]["type"] == "fill")
            .collect();
        assert_eq!(fills.len(), 1, "{name}");
        let paths = fills[0]["paths"].as_array().unwrap();
        assert_eq!(paths.len(), radii.len(), "{name}");
        for (p, r) in paths.iter().zip(radii) {
            let nodes = p["nodes"].as_array().unwrap();
            assert_eq!(nodes.len(), 4, "{name}");
            let at = |k: usize, i: usize| nodes[k]["p"][i].as_f64().unwrap();
            let c = [(at(0, 0) + at(2, 0)) / 2.0, (at(0, 1) + at(2, 1)) / 2.0];
            for (k, node) in nodes.iter().enumerate() {
                let d = ((at(k, 0) - c[0]).powi(2) + (at(k, 1) - c[1]).powi(2)).sqrt();
                assert!((d - r).abs() <= 0.3, "{name}: raggio {d}");
                assert!(node.get("o").is_some() && node.get("i").is_some());
            }
            // On the quadrants: two nodes on a level, two on a vertical.
            assert!((at(0, 1) - at(2, 1)).abs() < 1e-6 && (at(1, 0) - at(3, 0)).abs() < 1e-6);
        }
    }
}

/// M4, step 1: the tatami of 501–505 from its rows: rows 0,2 mm apart
/// (0,21 on the squares), stitches of 4 mm, the pattern back every 4 rows,
/// the NSD angle (45° clockwise in the original program = 135°).
#[test]
fn tatami_from_its_rows() {
    let all = check::dst_files();
    for (name, angle) in [
        ("501-quadrato-tatami", 135.0),
        ("502-quadrato-tatami-perpendicolare", 135.0),
        ("503-cerchio-tatami", 0.0),
        ("504-stella-tatami", 0.0),
        ("505-anello-tatami", 0.0),
    ] {
        let f = all.iter().find(|f| f.name == name).unwrap();
        let (_, v) = run_mode(f, &Config::default());
        let fills: Vec<&Value> = (v["objects"].as_array().unwrap().iter())
            .filter(|o| o["stitch"]["type"] == "fill")
            .collect();
        assert_eq!(fills.len(), 1, "{name}");
        let s = &fills[0]["stitch"];
        let num = |k: &str| s[k].as_f64().unwrap();
        assert_eq!(num("angle"), angle, "{name}");
        assert!((num("rowSpacing") - 0.2).abs() <= 0.011, "{name}: {s}");
        assert_eq!(num("maxStitchLength"), 4.0, "{name}");
        assert_eq!(s["staggers"], 4, "{name}");
    }
}

/// M4, step 3: the travels of the original between the sections of a fill.
/// Inside the shape: `underpath: true` with their stitch length (501, the
/// way from the corner to the middle; 505, around the hole). Along the
/// outline only: `false` (601 o18). Without travels nothing is written.
#[test]
fn underpath_from_the_travels() {
    let all = check::dst_files();
    let fill = |name: &str, holding: usize| -> Value {
        let f = all.iter().find(|f| f.name == name).unwrap();
        let (_, v) = run_mode(f, &Config::default());
        let o = (v["objects"].as_array().unwrap().iter())
            .find(|o| {
                let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
                o["stitch"]["type"] == "fill"
                    && r.iter().any(|r| {
                        r[0].as_u64().unwrap() as usize <= holding
                            && holding <= r[1].as_u64().unwrap() as usize
                    })
            })
            .unwrap();
        o["stitch"].clone()
    };
    for (name, at) in [("501-quadrato-tatami", 700), ("505-anello-tatami", 900)] {
        let s = fill(name, at);
        assert_eq!(s["underpath"], true, "{name}");
        let t = s["travelLength"].as_f64().unwrap();
        assert!((2.5..=3.0).contains(&t), "{name}: {t}");
    }
    let s = fill("515-satin-tatami", 300);
    assert!(s.get("underpath").is_none());
}

/// M4, step 4: the underlay of a fill against what the original program was told
/// (`verita.json` of 501–505): none; perpendicular; edge and
/// perpendicular; crossed; edge only. The kind, not how it is sewn.
#[test]
fn fill_underlay_as_digitised() {
    let all = check::dst_files();
    let stitch = |name: &str| -> Value {
        let f = all.iter().find(|f| f.name == name).unwrap();
        let (_, v) = run_mode(f, &Config::default());
        let o = (v["objects"].as_array().unwrap().iter())
            .find(|o| o["stitch"]["type"] == "fill")
            .unwrap();
        o["stitch"].clone()
    };
    let s = stitch("501-quadrato-tatami");
    assert_eq!(
        (s["underlay"].clone(), s["underlayEdge"].clone()),
        (json!(false), json!(false))
    );
    for (name, edge, cross) in [
        ("502-quadrato-tatami-perpendicolare", false, false),
        ("503-cerchio-tatami", true, false),
        ("504-stella-tatami", false, true),
    ] {
        let s = stitch(name);
        assert_eq!(s["underlay"], true, "{name}");
        assert_eq!(s["underlayEdge"], edge, "{name}");
        assert_eq!(s["underlayCross"], cross, "{name}");
    }
    let s = stitch("505-anello-tatami");
    assert_eq!(
        (s["underlay"].clone(), s["underlayEdge"].clone()),
        (json!(true), json!(true))
    );
}

/// M4, step 5 (Signor Poletti, 22/12: fills, 512 too): a running thread
/// that fills its shape going round is a fill. Circles round a point that
/// the outline cuts: `circular` (512, 019 o63); rings that follow the
/// outline joined by steps: `contour` (004); one thread winding in: `spiral`
/// (020). Round something else (020 o14, a face) it stays running.
#[test]
fn ring_fills() {
    let all = check::dst_files();
    let method_at = |name: &str, holding: usize| -> Value {
        let f = all.iter().find(|f| f.name == name).unwrap();
        let (_, v) = run_mode(f, &Config::default());
        let o = (v["objects"].as_array().unwrap().iter())
            .find(|o| {
                let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
                r.iter().any(|r| {
                    r[0].as_u64().unwrap() as usize <= holding
                        && holding <= r[1].as_u64().unwrap() as usize
                })
            })
            .unwrap();
        o["stitch"].clone()
    };
    for (name, at, method, spacing) in [
        ("512-quadrato-spirale-punto-steso", 500, "circular", 1.0),
        ("019-test100k", 95000, "circular", 1.0),
        ("020-63", 25500, "spiral", 3.0),
    ] {
        let s = method_at(name, at);
        assert_eq!(s["type"], "fill", "{name}");
        assert_eq!(s["method"], method, "{name}");
        assert_eq!(s["rowSpacing"].as_f64(), Some(spacing), "{name}");
    }
    let s = method_at("020-63", 26000);
    assert_eq!(s["type"], "running");
}

/// C.12 (M4, step 6): a run with a satin, then 100 points scattered at
/// random in 10 × 10 mm, then a running line. After the ladder only those
/// points are `manual`; the satin and the line stay recognized.
#[test]
fn c12_scattered_points() {
    use nsd_rec_testkit::synth::Seq;
    let mut s = Seq::new();
    s.satin_x(0, 0, 300, 40, 4)
        .run_to(400, 20, 25)
        .scatter(400, 0, 100, 100, 7)
        .run_to(550, 50, 25)
        .run_to(800, 50, 25);
    let bytes = nsd_rec_testkit::build(&s.desc()).unwrap();
    let r = recognize(&bytes, "c12.dst", &Config::default()).unwrap();
    let v: Value = serde_json::from_slice(&r.nsd.unwrap()).unwrap();
    let kinds: Vec<(String, Value)> = (v["objects"].as_array().unwrap().iter())
        .map(|o| {
            (
                o["stitch"]["type"].as_str().unwrap().to_owned(),
                o[RECOGNITION_KEY]["records"].clone(),
            )
        })
        .collect();
    println!("{kinds:?}");
    assert!(kinds.iter().any(|k| k.0 == "satin"), "{kinds:?}");
    let manual: Vec<&(String, Value)> = kinds.iter().filter(|k| k.0 == "manual").collect();
    assert_eq!(manual.len(), 1, "{kinds:?}");
    assert!(
        kinds.iter().filter(|k| k.0 == "running").count() >= 1,
        "{kinds:?}"
    );
}

/// The object sewn from the record `k`.
fn holding(v: &Value, k: u64) -> &Value {
    let holds = |o: &&Value| {
        let r = o[RECOGNITION_KEY]["records"].as_array().unwrap();
        r.iter()
            .any(|x| (x[0].as_u64().unwrap()..=x[1].as_u64().unwrap()).contains(&k))
    };
    v["objects"].as_array().unwrap().iter().find(holds).unwrap()
}

/// A configuration with the road and the ends given.
fn road(route: &str, ends: &str) -> Config {
    let text = json!({"params": {"route": route, "ends": ends}}).to_string();
    Config::from_json(&text).unwrap()
}

/// 019 o47 (M5, 24/12): a line there and back begins where the thread comes
/// in, not at its far end, 40 mm across the design. In both roads.
#[test]
fn there_and_back_from_the_near_end() {
    for route in ["original", "fewerTrims"] {
        let (_, v) = by_name("019", &road(route, "middle"));
        let o = holding(&v, 10820);
        assert_eq!(o["start"], json!([362, 495]), "{route}");
        assert_eq!(o["end"], json!([362, 495]), "{route}");
    }
}

/// `params.ends`: a satin begins and ends at the first and the last hole of
/// its cover, on the rail (605, records 1997 and 1072).
#[test]
fn a_satin_begins_on_its_rail() {
    let (r, v) = by_name("605", &Config::default());
    let at = |k: usize| {
        let x = &r.stitches.records[k];
        let t = &v["nova"]["ext"][RECOGNITION_KEY]["transform"]["offset"];
        [x.x + t[0].as_f64().unwrap(), x.y + t[1].as_f64().unwrap()]
    };
    let o = holding(&v, 1150);
    let end: [f64; 2] = serde_json::from_value(o["end"].clone()).unwrap();
    let want = at(1203);
    assert!(
        (end[0] - want[0]).hypot(end[1] - want[1]) < 1e-6,
        "{end:?} {want:?}"
    );
}

/// A column goes on to its last row (24/12): the rows at the end of a tuft
/// that gets narrow (012, record 97), of a star (019, 102396) and the last
/// whole one before the next column (611, 6364). The way out does not make it
/// longer (614, 14118).
#[test]
fn a_column_goes_to_its_last_row() {
    // How far from the nearest node of the rails the needle stops.
    let off = |name: &str, record: u64| {
        let (_, v) = by_name(name, &Config::default());
        let o = holding(&v, record);
        let end: [f64; 2] = serde_json::from_value(o["end"].clone()).unwrap();
        let nodes = (o["paths"].as_array().unwrap().iter())
            .flat_map(|p| p["nodes"].as_array().unwrap().clone());
        nodes
            .map(|n| {
                let p: [f64; 2] = serde_json::from_value(n["p"].clone()).unwrap();
                (p[0] - end[0]).hypot(p[1] - end[1])
            })
            .fold(f64::INFINITY, f64::min)
    };
    for (name, record) in [("012", 100), ("019", 102_410), ("611", 6800)] {
        let d = off(name, record);
        assert!(d < 0.15, "{name} {record}: {d}");
    }
    // It ends on its last row all the same: the hole after it is the way to
    // the next object, and the link is read from there (Signor Poletti, 24/12).
    for record in [14_550, 6_600] {
        let d = off("614", record);
        // A hole of the original, as near its rail as the curve is.
        assert!(d < 0.3, "614 {record}: {d}");
    }
    let (_, v) = by_name("614", &Config::default());
    assert_eq!(holding(&v, 6_600)["link"], "join");
}

/// `start` is the first hole of the first row when the thread came from
/// outside (Signor Poletti, 25/12): 011 and 601. A first row the shape lost is
/// a row (601, 10661), and so are the ones of 018. The link does not change.
#[test]
fn a_satin_starts_on_its_first_row() {
    let start = |name: &str, record: u64, outside: f64| -> [f64; 2] {
        let mut cfg = Config::default();
        cfg.params
            .extra
            .insert("startOutside".into(), outside.into());
        let (_, v) = by_name(name, &cfg);
        serde_json::from_value(holding(&v, record)["start"].clone()).unwrap()
    };
    for (name, record, moved) in [
        ("011", 1180, true),
        ("601", 11_600, true),
        ("601", 10_670, false),
        ("018", 200, false),
    ] {
        let (a, b) = (start(name, record, 0.3), start(name, record, 1e9));
        assert_eq!(a != b, moved, "{name} {record}: {a:?} {b:?}");
    }
    let (_, v) = by_name("009", &Config::default());
    assert_eq!(holding(&v, 960)["link"], "join");
}

/// Two arms cut aslant one against the other come to the corner: their last
/// rows, under 1 mm, are rows and no way from one to the other.
#[test]
fn mitred_arms_reach_the_corner() {
    for degrees in [60.0_f64, 90.0, 120.0] {
        let t = check::truth_file(&format!("satin-angolo-{degrees}-mitred"));
        let (v, want) = (recognized(&t.dst_bytes(), &t.file_name()), t.design());
        let (a, b) = (
            point(&v["options"]["origin"]),
            point(&want["options"]["origin"]),
        );
        let half = 2.0 / (degrees / 2.0).to_radians().sin();
        let m = [75.0 + a[0] - b[0], 55.0 + a[1] - b[1]];
        let objects = v["objects"].as_array().unwrap();
        assert_eq!(objects.len(), 2, "{degrees}°");
        for o in objects {
            for y in [m[1] - half, m[1] + half] {
                let nodes = (o["paths"].as_array().unwrap().iter())
                    .flat_map(|p| p["nodes"].as_array().unwrap());
                let d = nodes
                    .map(|n| off(point(&n["p"]), [m[0], y]))
                    .fold(f64::INFINITY, f64::min);
                assert!(d <= 0.45, "{degrees}° {}: {d:.2} mm", o["id"]);
            }
        }
    }
}

/// Which stitch of the zigzag advances (`firstPass`), only on satins: the ring
/// of 022 half on each, one letter of 003 square and one aslant.
#[test]
fn the_first_pass_of_a_satin() {
    for (name, record, want) in [
        ("022", 1500, "split"),
        ("003", 1000, "square"),
        ("003", 1720, "slant"),
        // It starts on its first row since 25/12, and that one is the rung.
        ("006", 450, "square"),
    ] {
        let (_, v) = by_name(name, &Config::default());
        let got = &holding(&v, record)[RECOGNITION_KEY]["firstPass"];
        assert_eq!(got, want, "{name} {record}");
    }
    let (_, v) = by_name("604", &Config::default());
    for o in v["objects"].as_array().unwrap() {
        if o["stitch"]["type"] != "satin" {
            assert!(o[RECOGNITION_KEY].get("firstPass").is_none());
        }
    }
}

/// What NOVAstitch Designer counts on to keep an imported `manual` still in
/// its optimizer (CONTRATTO.md §2.7): the document says its format, every
/// object the records it comes from.
#[test]
fn every_object_says_its_records() {
    for f in check::dst_files() {
        let (_, v) = run_mode(&f, &Config::default());
        let source = &v["nova"]["ext"][RECOGNITION_KEY]["source"];
        assert_eq!(source["format"], "dst", "{}", f.name);
        assert!(source["name"].is_string() && source["sha256"].is_string());
        for o in v["objects"].as_array().unwrap() {
            let records = o[RECOGNITION_KEY]["records"].as_array();
            let records = records.unwrap_or_else(|| panic!("{} {}", f.name, o["id"]));
            assert!(!records.is_empty(), "{} {}", f.name, o["id"]);
            for r in records {
                assert!(r[0].as_u64().unwrap() <= r[1].as_u64().unwrap());
            }
        }
    }
}

/// No handle is longer than the chord of its piece (M5, 24/12: past the other
/// node the curve comes back, 605 o14, 601 o28), in the whole collection.
#[test]
fn no_handle_past_the_node() {
    let mut curves = 0;
    for f in check::dst_files() {
        let (_, v) = run_mode(&f, &Config::default());
        for o in v["objects"].as_array().unwrap() {
            for p in o["paths"].as_array().unwrap() {
                let n = p["nodes"].as_array().unwrap();
                let closed = p["closed"] == true;
                for k in 0..if closed { n.len() } else { n.len() - 1 } {
                    let (a, b) = (&n[k], &n[(k + 1) % n.len()]);
                    let far = |p: &Value, q: &Value| {
                        let (p, q) = (point(p), point(q));
                        (p[0] - q[0]).hypot(p[1] - q[1])
                    };
                    let chord = far(&a["p"], &b["p"]);
                    for (node, handle) in [(a, "o"), (b, "i")] {
                        if node[handle].is_array() {
                            curves += 1;
                            let h = far(&node["p"], &node[handle]);
                            assert!(h <= chord + 1e-3, "{} {}: {h} > {chord}", f.name, o["id"]);
                        }
                    }
                }
            }
        }
    }
    assert!(curves > 4000, "{curves}");
}

/// The outline of the circular fill of 019 (record 95000) keeps to the hull of
/// its thread between its points too: it stood 5.1 mm out.
#[test]
fn outline_between_its_points_019() {
    let (_, v) = by_name("019", &Config::default());
    let o = holding(&v, 95000);
    let n = o["paths"][0]["nodes"].as_array().unwrap();
    // The side from (99.4, 360.4) to (208.1, 273.9) is straight.
    let (a, b) = ([99.4, 360.4], [208.1, 273.9]);
    let l = f64::hypot(b[0] - a[0], b[1] - a[1]);
    let out = |p: [f64; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / l;
    for k in 0..n.len() {
        let (x, y) = (&n[k], &n[(k + 1) % n.len()]);
        let at = |v: &Value, h: &str| point(if v[h].is_array() { &v[h] } else { &v["p"] });
        let c = [point(&x["p"]), at(x, "o"), at(y, "i"), point(&y["p"])];
        for t in 0..=64 {
            let (u, w) = (t as f64 / 64.0, 1.0 - t as f64 / 64.0);
            let f = [w * w * w, 3.0 * w * w * u, 3.0 * w * u * u, u * u * u];
            let p = [0, 1].map(|d| (0..4).map(|i| f[i] * c[i][d]).sum::<f64>());
            if p[0] > a[0] && p[0] < b[0] && p[1] < 400.0 {
                assert!(out(p) > -0.6, "{p:?} fuori di {}", -out(p));
            }
        }
    }
}
