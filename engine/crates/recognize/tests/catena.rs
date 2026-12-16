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

fn by_name(name: &str, cfg: &Config) -> (Recognition, Value) {
    let f = check::dst_files();
    run_mode(f.iter().find(|f| f.name.starts_with(name)).unwrap(), cfg)
}

/// The drawing in running stitch of 605 (Signor Poletti, 16/12): what is
/// attached is one path, the oval drawn once with the belt that hangs on it;
/// the three dots are apart and the thread between them is a join.
#[test]
fn attached_is_one_path_605() {
    let (_, v) = by_name("605", &Config::default());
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
    let off = Config::from_json(r#"{"params": {"linkInSight": false}}"#).unwrap();
    assert!(shown(&by_name("605", &off).1).is_empty());
    let (r, v) = by_name("605", &Config::default());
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
    assert_eq!(g["stitch"]["spacing"], 0.45);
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
                        let (u, w) = (k as f64 / 32.0, 1.0 - k as f64 / 32.0);
                        [0, 1].map(|d| {
                            w * w * w * p[d]
                                + 3.0 * w * w * u * o[d]
                                + 3.0 * w * u * u * i[d]
                                + u * u * u * q[d]
                        })
                    };
                    edge.extend((0..32).map(|k| [at(k), at(k + 1)]));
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
                    assert!(d < 0.02, "{} {} {p:?}: {d}", f.name, g["id"]);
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
