//! Writing the `.nsd` (CONTRATTO.md §1.3, §1.4, §3.7, §4.6; brief M2 §5).
//!
//! W.1, W.4, W.5, M2.1, M2.2 (synthetic), the design name, the validation of
//! the feature `validate`. The tests over every file are in the crate
//! `nsd-recognize`.

use nsd_rec_classify::layers::layers;
use nsd_rec_model::{to_json_bytes, Config, Objects, ReadConfig, Stitches};
use nsd_rec_params::params;
use nsd_rec_read_dst::read_dst;
use nsd_rec_segment::regions;
use nsd_rec_shape::chain::shapes;
use nsd_rec_testkit::check;
use nsd_rec_write_nsd::{validate_nsd, write_nsd, WriteError};
use serde_json::Value;

fn objects(st: &Stitches, cfg: &Config) -> Objects {
    let cl = layers(st, &regions(st, &cfg.coverage), cfg);
    let sh = shapes(st, &cl, cfg);
    params(st, &cl, &sh, &cfg.params, &cfg.check)
}

/// The `.nsd` of a DST, checked: W.6 (schemas, both validators), W.7.
fn nsd_of(bytes: &[u8], name: &str, cfg: &Config) -> Value {
    let st = read_dst(bytes, name, &cfg.read).unwrap();
    let out = write_nsd(&st, &objects(&st, cfg), cfg).unwrap();
    check::assert_valid("nsd", &out);
    assert_eq!(validate_nsd(&out), Ok(()));
    check::assert_w7(&out);
    serde_json::from_slice(&out).unwrap()
}

fn nsd(desc: &str) -> Value {
    let bytes = nsd_rec_testkit::build(desc).expect("descrizione valida");
    nsd_of(&bytes, "prova.dst", &Config::default())
}

/// A rectangle of `w` × `h` units (0.1 mm) sewn from the start point, y up.
fn rectangle(w: i32, h: i32) -> String {
    let mut desc = String::new();
    for (dx, dy) in [(w, 0), (0, h), (-w, 0), (0, -h)] {
        let steps = (dx.abs().max(dy.abs()) + 99) / 100;
        for k in 0..steps {
            // The last step takes the remainder.
            let (sx, sy) = if k == steps - 1 {
                (dx - dx / steps * (steps - 1), dy - dy / steps * (steps - 1))
            } else {
                (dx / steps, dy / steps)
            };
            desc += &format!("st {sx} {sy}\n");
        }
    }
    desc
}

fn content(v: &Value) -> (f64, f64) {
    let c = &v["nova"]["ext"]["io.github.effepol.recognition"]["hoop"]["content"];
    (c["width"].as_f64().unwrap(), c["height"].as_f64().unwrap())
}

/// The bounding box of every node, in hoop coordinates.
fn node_bounds(v: &Value) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for o in v["objects"].as_array().unwrap() {
        for p in o["paths"].as_array().unwrap() {
            for n in p["nodes"].as_array().unwrap() {
                let (x, y) = (n["p"][0].as_f64().unwrap(), n["p"][1].as_f64().unwrap());
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
    }
    b
}

/// W.1: sizes 92 × 60, 30 × 30, 31 × 10, 120 × 40 → hoops 150, 50, 100, 150;
/// the design in the middle within 0.05 mm.
#[test]
fn w1_hoops() {
    for (w, h, side) in [
        (920, 600, 150.0),
        (300, 300, 50.0),
        (310, 100, 100.0),
        (1200, 400, 150.0),
        (305, 15, 100.0),
    ] {
        let v = nsd(&format!("{}end", rectangle(w, h)));
        assert_eq!(v["hoop"]["width"], side, "{w} × {h}");
        assert_eq!(v["hoop"]["height"], side);
        assert_eq!(v["hoop"]["shape"], "rect");
        assert_eq!(
            v["hoop"]["name"],
            format!("Telaio {} × {} cm", side / 10.0, side / 10.0)
        );
        assert_eq!(content(&v), (w as f64 / 10.0, h as f64 / 10.0));
        let b = node_bounds(&v);
        let centre = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        for c in centre {
            assert!(
                (c - side / 2.0).abs() <= 0.05 + 1e-9,
                "{w} × {h}: {centre:?}"
            );
        }
    }
}

/// M2.2: a design 92 mm wide gets a 150 hoop.
#[test]
fn m2_2_synthetic() {
    let v = nsd(&format!("{}end", rectangle(920, 100)));
    assert_eq!(v["hoop"]["width"], 150.0);
}

/// W.4: three blocks without `TC`: t1–t3, «Colore 1–3», palette; then with
/// `TC`: the colours of the header. W.11: cotton, thread weight 40.
#[test]
fn w4_threads() {
    let body = "st 10 0\nst 10 0\ncolor\nst 10 0\nst 10 0\ncolor\nst 10 0\nst 10 0\nend";
    let v = nsd(body);
    let palette = Config::default().write.palette;
    let threads = v["threads"].as_array().unwrap();
    assert_eq!(threads.len(), 3);
    for (i, t) in threads.iter().enumerate() {
        assert_eq!(t["id"], format!("t{}", i + 1));
        assert_eq!(t["name"], format!("Colore {}", i + 1));
        assert_eq!(t["color"], palette[i].as_str());
        assert_eq!(t["weight"], 40);
        assert!(t.get("brand").is_none() && t.get("code").is_none());
    }
    let things: Vec<&str> = v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["thread"].as_str().unwrap())
        .collect();
    assert_eq!(things, ["t1", "t2", "t3"]);
    assert_eq!(v["fabric"], "cotton");
    assert_eq!(v["options"]["threadWeight"], 40);

    let v = nsd(&format!(
        "tc #ff0000,Rosso,1747\ntc #00ff00,Verde,1748\ntc #0000ff,Blu,1749\n{body}"
    ));
    let colors: Vec<&str> = v["threads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["color"].as_str().unwrap())
        .collect();
    assert_eq!(colors, ["#ff0000", "#00ff00", "#0000ff"]);

    // Fewer TC lines than blocks: the palette for the others; with
    // `useHeaderColors: false`, the palette for all.
    let v = nsd(&format!("tc #ff0000,Rosso,1747\n{body}"));
    assert_eq!(v["threads"][1]["color"], palette[1].as_str());
    let bytes = nsd_rec_testkit::build(&format!("tc #ff0000,Rosso,1747\n{body}")).unwrap();
    let cfg = Config::from_json("{\"write\":{\"useHeaderColors\":false}}").unwrap();
    let v = nsd_of(&bytes, "prova.dst", &cfg);
    assert_eq!(v["threads"][0]["color"], palette[0].as_str());
}

/// More blocks than colours in the palette: the palette starts again.
#[test]
fn palette_wraps() {
    let mut desc = String::new();
    for _ in 0..17 {
        desc += "st 10 0\nst 10 0\ncolor\n";
    }
    desc += "st 10 0\nend";
    let v = nsd(&desc);
    let palette = Config::default().write.palette;
    assert_eq!(v["threads"].as_array().unwrap().len(), 18);
    assert_eq!(v["threads"][16]["color"], palette[0].as_str());
}

/// Name: `LA`, or the file name when `LA` is empty or `Untitled`.
#[test]
fn design_name() {
    assert_eq!(nsd("label Logo prova\nst 10 0\nend")["name"], "Logo prova");
    assert_eq!(nsd("label Untitled\nst 10 0\nend")["name"], "prova");
    assert_eq!(nsd("st 10 0\nend")["name"], "prova");
    let bytes = nsd_rec_testkit::build("field LA    \nst 10 0\nend").unwrap();
    assert_eq!(
        nsd_of(&bytes, "cartella/Mio disegno.DST", &Config::default())["name"],
        "Mio disegno"
    );
}

/// W.5: objects of a run with more than one object share a `group` named
/// «Colore 1 · tratto 2»; an object alone in its run has no group.
#[test]
fn w5_groups() {
    let bytes = nsd_rec_testkit::build(
        "st 25 0\nst 25 0\njump 30 0\nst 25 0\nst 25 0\nst 25 0\nst 25 0\nst 25 0\nst 25 0\nend",
    )
    .unwrap();
    let cfg = Config::default();
    let st = read_dst(&bytes, "prova.dst", &cfg.read).unwrap();
    let mut ob = objects(&st, &cfg);
    assert_eq!(ob.objects.len(), 2);
    // Split the second run in three objects of the same group.
    let second = ob.objects.pop().unwrap();
    for (k, range) in [(3usize, 4usize), (5, 6), (7, 8)].into_iter().enumerate() {
        let mut o = second.clone();
        o.id = format!("o{}", k + 2);
        o.group = Some("b1.r2".to_owned());
        o.recognition.records = vec![nsd_rec_model::Range(range.0, range.1)];
        o.link = (k < 2).then(|| "join".to_owned());
        ob.objects.push(o);
    }
    let out = write_nsd(&st, &ob, &cfg).unwrap();
    check::assert_valid("nsd", &out);
    let v: Value = serde_json::from_slice(&out).unwrap();
    let groups: Vec<Option<&str>> = v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["group"].as_str())
        .collect();
    assert_eq!(groups, [None, Some("b1.r2"), Some("b1.r2"), Some("b1.r2")]);
    assert_eq!(v["groupNames"]["b1.r2"], "Colore 1 · tratto 2");

    // Two runs of one object each: no group.
    let v = nsd_of(&bytes, "prova.dst", &cfg);
    assert!(v.get("groupNames").is_none());
    assert!(v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .all(|o| o.get("group").is_none()));
}

/// M2.1, with M3: esempio.dst → a running line with ties and a trim, then
/// a satin with its centre walk; hoop 50, `options.origin` = [10, 23.5]
/// (the offset of esempio.nsd).
#[test]
fn m2_1_example() {
    let bytes =
        std::fs::read(check::repo_root().join("spec/recognition/examples/esempio.dst")).unwrap();
    let v = nsd_of(&bytes, "esempio.dst", &Config::default());
    let objects = v["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2);
    assert_eq!(objects[0]["stitch"]["type"], "running");
    assert_eq!(objects[1]["stitch"]["type"], "satin");
    assert_eq!(objects[1]["stitch"]["centerWalk"], true);
    assert_eq!(
        (objects[0]["ties"].as_str(), objects[1]["ties"].as_str()),
        (Some("both"), Some("end"))
    );
    for o in objects {
        assert_eq!(o["thread"], "t1");
        assert!(o.get("link").is_none());
    }
    assert_eq!(objects[0]["trimAfter"], true);
    assert!(objects[1].get("trimAfter").is_none());
    assert_eq!(v["hoop"]["width"], 50.0);
    let example: Value = serde_json::from_slice(
        &std::fs::read(check::repo_root().join("spec/recognition/examples/esempio.nsd")).unwrap(),
    )
    .unwrap();
    assert_eq!(v["options"]["origin"], example["options"]["origin"]);
    assert_eq!(v["options"]["origin"], serde_json::json!([10, 23.5]));
    let rec = &v["nova"]["ext"]["io.github.effepol.recognition"];
    assert_eq!(
        rec["transform"],
        example["nova"]["ext"]["io.github.effepol.recognition"]["transform"]
    );
    assert_eq!(
        rec["hoop"],
        example["nova"]["ext"]["io.github.effepol.recognition"]["hoop"]
    );
    assert_eq!(v["name"], "Esempio");
    assert_eq!(v["machine"]["ties"], true);
    // The ties of esempio.dst go 0.5 mm out and back with a first stitch of
    // 2.5 mm: the reference engine would make a half stitch of 1.5 mm, so
    // they are a back and forth of 0.5 mm (see the PR).
    assert_eq!(v["machine"]["lockStart"], "backForth");
    // Its length is not written: the reference engine has its own.
    assert!(v["machine"].get("lockLength").is_none());
    assert_eq!(v["nova"]["app"]["name"], "dst2nsd");
    // The running line starts at the start point, at the origin.
    assert_eq!(
        objects[0]["paths"][0]["nodes"][0]["p"],
        v["options"]["origin"]
    );
    // The whole configuration is in the provenance (G.4).
    let written: Value = serde_json::from_slice(&to_json_bytes(&Config::default())).unwrap();
    assert_eq!(rec["config"], written);
}

/// The writer refuses objects of another file, and threads that do not exist.
#[test]
fn errors() {
    let cfg = Config::default();
    let a = read_dst(
        &nsd_rec_testkit::build("st 10 0\nend").unwrap(),
        "a.dst",
        &cfg.read,
    )
    .unwrap();
    let b = read_dst(
        &nsd_rec_testkit::build("st 20 0\nend").unwrap(),
        "b.dst",
        &cfg.read,
    )
    .unwrap();
    let ob = objects(&b, &cfg);
    assert_eq!(write_nsd(&a, &ob, &cfg), Err(WriteError::SourceMismatch));
    let mut ob = objects(&a, &cfg);
    ob.objects[0].thread = 2;
    assert!(matches!(
        write_nsd(&a, &ob, &cfg),
        Err(WriteError::Thread { thread: 2, .. })
    ));
}

/// `validate_nsd` finds what is wrong.
#[test]
fn validation_finds_errors() {
    let cfg = Config::default();
    let st = read_dst(
        &nsd_rec_testkit::build("st 10 0\nend").unwrap(),
        "a.dst",
        &ReadConfig::default(),
    )
    .unwrap();
    let out = write_nsd(&st, &objects(&st, &cfg), &cfg).unwrap();
    let mut v: Value = serde_json::from_slice(&out).unwrap();
    v["objects"][0]["io.github.effepol.recognition"]
        .as_object_mut()
        .unwrap()
        .remove("records");
    v["fabric"] = Value::from("carta");
    let errors = validate_nsd(&to_json_bytes(&v)).unwrap_err();
    assert!(
        errors.iter().any(|e| e.contains("/objects/0")),
        "{errors:?}"
    );
    assert!(errors.len() >= 2, "{errors:?}");
    assert!(validate_nsd(b"non json").is_err());
}
