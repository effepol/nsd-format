//! Acceptance tests of M3 on the whole chain (brief M3): M3.1 (round trip
//! of the truth files), M3.2 (group 5 against `verita.json`), M3.4 (the
//! table of penetrations in `manual`, printed for the PR), W.5 with real
//! groups.

use std::collections::BTreeSet;

use nsd_rec_model::Config;
use nsd_rec_testkit::check::{self, RECOGNITION_KEY};
use nsd_recognize::recognize;
use serde_json::{json, Value};

fn nsd(bytes: &[u8], name: &str) -> Value {
    let r = recognize(bytes, name, &Config::default()).unwrap();
    serde_json::from_slice(&r.nsd.unwrap()).unwrap()
}

/// The underlay switches of a satin stitch.
fn underlay(stitch: &Value) -> BTreeSet<&'static str> {
    let mut out = BTreeSet::new();
    for (k, name) in [
        ("centerWalk", "centerWalk"),
        ("contourUnderlay", "contourUnderlay"),
        ("zigzagUnderlay", "zigzagUnderlay"),
    ] {
        if stitch[k] == true {
            out.insert(name);
        }
    }
    out
}

/// Start and end lock style of an object, resolved against `machine`
/// (`None` where the object has no tie).
fn locks(o: &Value, machine: &Value) -> (Option<String>, Option<String>) {
    let ties = o["ties"].as_str().unwrap_or("both");
    let style = |end: &str, key: &str| {
        o["lock"][end]
            .as_str()
            .or_else(|| machine[key].as_str())
            .unwrap_or("halfStitch")
            .to_owned()
    };
    (
        matches!(ties, "both" | "start").then(|| style("start", "lockStart")),
        matches!(ties, "both" | "end").then(|| style("end", "lockEnd")),
    )
}

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_else(|| panic!("manca {k}: {v}"))
}

/// M3.1: every truth file, `.nsd` → DST (NOVAstitch Designer, committed) →
/// `.nsd` (engine): the same types, underlay and ties as the original; the
/// parameters within the tolerances of §4.5.
#[test]
fn m3_1_round_trip() {
    let files = check::truth_files();
    assert!(files.len() >= 30);
    // The alphabets are M3.7's: letters of many columns, checked column by
    // column there.
    for t in files
        .into_iter()
        .filter(|t| !t.name.starts_with("alfabeto-"))
    {
        let original = t.design();
        let got = nsd(&t.dst_bytes(), &t.file_name());
        // A way that keeps the road of the original is not an object of the
        // drawing (`comandi`: from the corner of a satin).
        let drawn = |o: &&Value| o[RECOGNITION_KEY]["recognized"] != "link";
        let (oo, go): (_, Vec<&Value>) = (
            original["objects"].as_array().unwrap(),
            got["objects"]
                .as_array()
                .unwrap()
                .iter()
                .filter(drawn)
                .collect(),
        );
        let name = &t.name;
        // Reported apart (Architetto TIMEMACHINE, 16/12).
        let links = got["objects"].as_array().unwrap().len() - go.len();
        if links > 0 {
            println!("M3.1 {name}: passaggi («link») {links}");
        }
        assert_eq!(oo.len(), go.len(), "{name}: numero di oggetti");
        for (a, b) in oo.iter().zip(go) {
            let (sa, sb) = (&a["stitch"], &b["stitch"]);
            assert_eq!(sa["type"], sb["type"], "{name} {}: tipo", a["id"]);
            assert_eq!(underlay(sa), underlay(sb), "{name} {}: sottopunto", a["id"]);
            assert_eq!(
                locks(a, &original["machine"]),
                locks(b, &got["machine"]),
                "{name} {}: fermature",
                a["id"]
            );
            match sa["type"].as_str().unwrap() {
                "running" => {
                    assert!(
                        (f(sa, "length") - f(sb, "length")).abs() <= 0.05,
                        "{name}: P.1"
                    );
                    assert_eq!(sa["repeats"], sb["repeats"], "{name}: repeats");
                    assert_eq!(sa["beanRepeats"], sb["beanRepeats"], "{name}: beanRepeats");
                }
                "satin" => {
                    // 0.02 at 0.4: the same share for teeth far apart.
                    let (want, got) = (f(sa, "spacing"), f(sb, "spacing"));
                    // Around the corner of a centre line the editor spreads the
                    // rows so that the outer edge has them farther apart than
                    // asked: 0.5 sewn for 0.4 at 60° (K.7 checks these).
                    let corner = name.starts_with("satin-angolo-");
                    let close = corner || (want - got).abs() <= 0.05 * want;
                    assert!(close, "{name}: P.2 {got}");
                    // Of the underlay the switches, not how it is sewn.
                    for k in ["contourUnderlay", "zigzagUnderlay", "centerWalk"] {
                        assert_eq!(sa[k] == true, sb[k] == true, "{name}: {k}");
                    }
                }
                "fill" => {
                    // P.3 and P.5; a missing switch is the default.
                    let number = |k: &str, by: f64| {
                        let (want, got) = (f(sa, k), f(sb, k));
                        assert!((want - got).abs() <= by, "{name}: {k} {got} per {want}");
                    };
                    assert_eq!(sa["method"], sb["method"], "{name}: metodo");
                    number("rowSpacing", 0.011);
                    // Rings are sewn in equal parts, a little under the
                    // longest stitch asked.
                    let tatami = sa["method"] == "tatami";
                    // By chance: the longest it was (`varieties_as_drawn`).
                    if sa.get("lengthRange").is_none() {
                        number("maxStitchLength", if tatami { 0.1 } else { 0.201 });
                    }
                    if tatami {
                        number("angle", 1.0);
                        assert_eq!(sa["staggers"], sb["staggers"], "{name}: staggers");
                    }
                    for k in ["underlay", "underlayEdge", "underlayAuto"] {
                        assert_eq!(sa[k], sb[k], "{name}: {k}");
                    }
                    assert_eq!(
                        sa["underlayCross"] == true,
                        sb["underlayCross"] == true,
                        "{name}: underlayCross"
                    );
                    let rings = |o: &Value| o["paths"].as_array().unwrap().len();
                    assert_eq!(rings(a), rings(b), "{name}: buchi");
                }
                _ => {}
            }
            // Commands: trim and jump as written; a join is kept between
            // objects of the same run.
            // A trim after the last object is sewn before the end code: the
            // DST has no trim there to read.
            if a != oo.last().unwrap() {
                assert_eq!(
                    a.get("trimAfter"),
                    b.get("trimAfter"),
                    "{name} {}: trimAfter",
                    a["id"]
                );
            }
            assert_eq!(a.get("link"), b.get("link"), "{name} {}: link", a["id"]);
        }
    }
}

/// Type and underlay of an object.
type Kind = (String, BTreeSet<&'static str>);

/// NSD type of a `tipo` of verita.json.
fn nsd_type(tipo: &str) -> &'static str {
    match tipo {
        "satin" | "satin spezzato" => "satin",
        "punto steso" | "punto triplo" => "running",
        "tatami" | "spirale" | "contorno" | "circolare" => "fill",
        "appliqué" => "applique",
        "schiuma" => "satin",
        _ => "?",
    }
}

fn verita_underlay(o: &Value) -> BTreeSet<&'static str> {
    o["sottopunto"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| match s.as_str() {
            Some("centrale") => Some("centerWalk"),
            Some("contorno") => Some("contourUnderlay"),
            Some("zigzag") => Some("zigzagUnderlay"),
            _ => None,
        })
        .collect()
}

/// Consecutive equal entries counted once: the engine makes one object per
/// column (decision 1 → b), verita.json one per letter.
fn compress<T: PartialEq + Clone>(v: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for x in v {
        if out.last() != Some(x) {
            out.push(x.clone());
        }
    }
    out
}

/// What the engine made of a file of group 5, next to verita.json.
fn group5(name: &str) -> (Vec<Kind>, Vec<Kind>, usize) {
    let file = check::dst_files()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap();
    let truth: Value =
        serde_json::from_slice(&std::fs::read(file.path.with_file_name("verita.json")).unwrap())
            .unwrap();
    let v = nsd(&file.bytes(), &file.file_name());
    let got: Vec<(String, BTreeSet<&'static str>)> = v["objects"]
        .as_array()
        .unwrap()
        .iter()
        // A way from one object to the next is not an object of the drawing.
        .filter(|o| o[RECOGNITION_KEY]["recognized"] != "link")
        .map(|o| {
            let t = o["stitch"]["type"].as_str().unwrap().to_owned();
            let u = if t == "satin" {
                underlay(&o["stitch"])
            } else {
                BTreeSet::new()
            };
            (t, u)
        })
        .collect();
    let want: Vec<(String, BTreeSet<&'static str>)> = truth["oggetti"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                nsd_type(o["tipo"].as_str().unwrap()).to_owned(),
                verita_underlay(o),
            )
        })
        .collect();
    let manual = v["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["stitch"]["type"] == "manual")
        .count();
    (got, want, manual)
}

const GROUP5: [&str; 11] = [
    "506-colonna-satin",
    "506-colonna-satin-bis",
    "507-lettera-l-satin",
    "508-abc-satin-contorno",
    "509-abc-satin-contorno-zigzag",
    "510-colonna-curva-satin-spezzato",
    "511-linea-punto-steso",
    "512-quadrato-spirale-punto-steso",
    "513-linea-punto-triplo",
    "514-fermature-sette-quadrati",
    "515-satin-tatami",
];

/// M3.2, first half: the type of every object as in verita.json (506–514,
/// consecutive objects of the same type counted once); no `manual` in
/// 506–509 and 511–513.
#[test]
fn m3_2_types_and_no_manual() {
    let mut failures = Vec::new();
    for name in &GROUP5[..10] {
        let (got, want, manual) = group5(name);
        let types = |v: &[(String, BTreeSet<&str>)]| {
            compress(&v.iter().map(|x| x.0.clone()).collect::<Vec<_>>())
        };
        if types(&got) != types(&want) {
            failures.push(format!(
                "{name}: tipi {:?}, verità {:?}",
                types(&got),
                types(&want)
            ));
        }
        let no_manual = !name.starts_with("510") && !name.starts_with("514");
        if no_manual && manual > 0 {
            failures.push(format!("{name}: {manual} manual"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// M3.2 complete: type and underlay of every object as in verita.json
/// (506–514, consecutive equal objects counted once).
#[test]
fn m3_2_complete() {
    let mut failures = Vec::new();
    for name in &GROUP5[..10] {
        let (got, want, _) = group5(name);
        if compress(&got) != compress(&want) {
            failures.push(format!(
                "{name}: {:?} contro {:?}",
                compress(&got),
                compress(&want)
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// For the PR: what the engine finds in group 5, against verita.json.
#[test]
fn m3_2_report() {
    for name in GROUP5 {
        let (got, want, manual) = group5(name);
        let show = |v: &[(String, BTreeSet<&str>)]| {
            compress(v)
                .iter()
                .map(|(t, u)| {
                    if u.is_empty() {
                        t.clone()
                    } else {
                        format!("{t}[{}]", u.iter().copied().collect::<Vec<_>>().join(","))
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!(
            "| {name} | {} | {} | {} | {manual} |",
            show(&want),
            show(&got),
            got.len()
        );
    }
}

/// M3.4: penetrations in `manual` per file, before (M2: 100 %) and now.
/// A report for the PR, not a limit (D2).
#[test]
fn m3_4_manual_table() {
    let (mut all, mut manual) = (0u64, 0u64);
    println!("| File | Penetrazioni | M2 manual | manual ora |");
    println!("|---|---:|---:|---:|");
    for f in check::dst_files() {
        let v = nsd(&f.bytes(), &f.file_name());
        let s = &v["nova"]["ext"][RECOGNITION_KEY]["summary"];
        let (n, m) = (
            s["stitches"].as_u64().unwrap(),
            s["manualStitches"].as_u64().unwrap(),
        );
        all += n;
        manual += m;
        println!(
            "| {} | {n} | 100 % | {:.1} % |",
            f.name,
            100.0 * m as f64 / n.max(1) as f64
        );
    }
    println!(
        "| **Totale** | {all} | 100 % | {:.1} % |",
        100.0 * manual as f64 / all.max(1) as f64
    );
    assert!(manual < all);
}

/// W.5 with real groups: a run with three satin columns gives one group
/// named after its run; a run with one object no group.
#[test]
fn w5_groups() {
    let t = check::truth_file("gruppo-tre-colonne");
    let v = nsd(&t.dst_bytes(), &t.file_name());
    let o = v["objects"].as_array().unwrap();
    assert_eq!(o.len(), 4);
    let g = o[0]["group"].as_str().unwrap();
    assert!(o[..3].iter().all(|x| x["group"] == g));
    assert!(o[3].get("group").is_none());
    assert_eq!(v["groupNames"][g], "Colore 1 · tratto 1");
    assert_eq!(o[0]["link"], "join");
    assert_eq!(o[1]["link"], "join");
    assert_eq!(o[2]["trimAfter"], true);
}

// ------------------------------------------------------------------ M3.7

type Pt = [f64; 2];

fn pt(v: &Value) -> Pt {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]
}

/// A sub-path sampled (cubic pieces where the nodes have handles).
fn sampled(path: &Value) -> Vec<Pt> {
    let nodes = path["nodes"].as_array().unwrap();
    let mut out = vec![pt(&nodes[0]["p"])];
    for w in nodes.windows(2) {
        let (p0, p3) = (pt(&w[0]["p"]), pt(&w[1]["p"]));
        let p1 = if w[0]["o"].is_null() {
            p0
        } else {
            pt(&w[0]["o"])
        };
        let p2 = if w[1]["i"].is_null() {
            p3
        } else {
            pt(&w[1]["i"])
        };
        for k in 1..=12 {
            let t = k as f64 / 12.0;
            let u = 1.0 - t;
            let c = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            out.push([
                c[0] * p0[0] + c[1] * p1[0] + c[2] * p2[0] + c[3] * p3[0],
                c[0] * p0[1] + c[1] * p1[1] + c[2] * p2[1] + c[3] * p3[1],
            ]);
        }
    }
    out
}

/// The outline of a satin between two rails.
fn outline(o: &Value) -> Vec<Pt> {
    let paths = o["paths"].as_array().unwrap();
    let mut ring = sampled(&paths[0]);
    let mut b = sampled(&paths[1]);
    b.reverse();
    ring.extend(b);
    ring
}

fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    (x * x + y * y).sqrt()
}

/// The point is inside the ring, or within `tol` of its edge.
fn near_or_inside(p: Pt, ring: &[Pt], tol: f64) -> bool {
    let n = ring.len();
    let mut inside = false;
    let mut near = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if seg_dist(p, a, b) <= tol {
            near = true;
        }
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside || near
}

fn center(objects: &[Value]) -> Pt {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for o in objects {
        for p in o["paths"].as_array().unwrap() {
            for n in p["nodes"].as_array().unwrap() {
                let q = pt(&n["p"]);
                x0 = x0.min(q[0]);
                y0 = y0.min(q[1]);
                x1 = x1.max(q[0]);
                y1 = y1.max(q[1]);
            }
        }
    }
    [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
}

/// Result of M3.7 on one alphabet: penetration-free counts and a line per
/// letter.
struct Alphabet {
    manual: usize,
    missing: usize,
    underlay: usize,
    rows: Vec<String>,
}

fn alphabet(t: &check::TruthFile) -> Alphabet {
    let truth = t.design();
    let got = nsd(&t.dst_bytes(), &t.file_name());
    let (to, go) = (
        truth["objects"].as_array().unwrap(),
        got["objects"].as_array().unwrap(),
    );
    let (ct, cg) = (center(to), center(go));
    let shift = [cg[0] - ct[0], cg[1] - ct[1]];
    let satins: Vec<(&Value, Vec<Pt>)> = go
        .iter()
        .filter(|o| {
            o["stitch"]["type"] == "satin" && o["paths"].as_array().is_some_and(|p| p.len() == 2)
        })
        .map(|o| (o, outline(o)))
        .collect();
    let manual = go
        .iter()
        .filter(|o| o["stitch"]["type"] == "manual")
        .count();
    let mut letters: Vec<(String, Vec<&Value>)> = Vec::new();
    for o in to {
        let g = o["group"]
            .as_str()
            .unwrap()
            .trim_start_matches("g-")
            .to_owned();
        match letters.last_mut() {
            Some((l, v)) if *l == g => v.push(o),
            _ => letters.push((g, vec![o])),
        }
    }
    let (mut missing, mut wrong_underlay) = (0, 0);
    let mut rows = Vec::new();
    for (letter, objs) in letters {
        let columns: Vec<&&Value> = objs
            .iter()
            .filter(|o| o["stitch"]["type"] == "satin")
            .collect();
        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut notes = Vec::new();
        for o in &columns {
            let paths = o["paths"].as_array().unwrap();
            let (a, b) = (
                paths[0]["nodes"].as_array().unwrap(),
                paths[1]["nodes"].as_array().unwrap(),
            );
            let k = a.len() / 2;
            let (pa, pb) = (pt(&a[k]["p"]), pt(&b[k]["p"]));
            let mid = [
                (pa[0] + pb[0]) / 2.0 + shift[0],
                (pa[1] + pb[1]) / 2.0 + shift[1],
            ];
            let Some((r, _)) = satins
                .iter()
                .find(|(_, ring)| near_or_inside(mid, ring, 0.3))
            else {
                missing += 1;
                notes.push(format!(
                    "{}: nessun satin",
                    o["name"].as_str().unwrap_or("?")
                ));
                continue;
            };
            used.insert(r["id"].as_str().unwrap().to_owned());
            if underlay(&r["stitch"]) != underlay(&o["stitch"]) {
                wrong_underlay += 1;
                notes.push(format!(
                    "{}: sottopunto {:?} invece di {:?}",
                    o["name"].as_str().unwrap_or("?"),
                    underlay(&r["stitch"]),
                    underlay(&o["stitch"])
                ));
            }
        }
        let lines: usize = satins
            .iter()
            .filter(|(r, _)| used.contains(r["id"].as_str().unwrap()))
            .map(|(r, _)| r["paths"][0]["nodes"].as_array().unwrap().len())
            .sum();
        rows.push(format!(
            "| {letter} | {} | {} | {lines} | {} |",
            columns.len(),
            used.len(),
            if notes.is_empty() {
                "—".to_owned()
            } else {
                notes.join("; ")
            }
        ));
    }
    Alphabet {
        manual,
        missing,
        underlay: wrong_underlay,
        rows,
    }
}

fn alphabets() -> Vec<check::TruthFile> {
    check::truth_files()
        .into_iter()
        .filter(|t| t.name.starts_with("alfabeto-"))
        .collect()
}

/// M3.7 report: for each alphabet, column by column against the truth
/// (type and underlay), and the direction lines per letter, reported and
/// not judged (D6). Printed for the PR (`--nocapture`).
#[test]
fn m3_7_report() {
    let files = alphabets();
    assert_eq!(files.len(), 4, "quattro alfabeti di verità");
    for t in &files {
        let a = alphabet(t);
        println!(
            "\n{}: manual {}, colonne senza satin {}, sottopunto diverso {}\n\n| Lettera | Colonne | Oggetti | Linee | Note |\n|---|---|---|---|---|",
            t.name, a.manual, a.missing, a.underlay
        );
        for r in &a.rows {
            println!("{r}");
        }
    }
}

/// M3.7: complete alphabets (two fonts of NOVAstitch Designer, capitals and
/// small letters): no `manual`; every satin column of the truth found as a
/// satin, with its underlay.
#[test]
#[ignore = "M3.7 in corso: sottopunto centrale delle colonne corte e colonne sottili del carattere con grazie (PR #16)"]
fn m3_7_alphabets() {
    for t in &alphabets() {
        let a = alphabet(t);
        assert_eq!(a.manual, 0, "{}: manual", t.name);
        assert_eq!(a.missing, 0, "{}: colonne senza satin", t.name);
        assert_eq!(a.underlay, 0, "{}: sottopunto diverso", t.name);
    }
}

/// M4, step 7: the appliqué of 701 is one `applique` (placement, the stop,
/// tack-down on the line, satin cover 3 mm outside by 0,8 mm); the foam of
/// 702 is dense satin with the `foam` block, its first cap gone into it.
#[test]
fn m4_7_applique_and_foam() {
    let (got, want, manual) = group5("701-applique");
    assert_eq!(manual, 0);
    let types: Vec<&str> = got.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(types, ["applique"], "verità {want:?}");
    let file = check::dst_files()
        .into_iter()
        .find(|f| f.name == "701-applique")
        .unwrap();
    let v = nsd(&file.bytes(), &file.file_name());
    let s = &v["objects"][0]["stitch"];
    assert_eq!(s["tackdown"], "run", "{s}");
    assert_eq!(s["stops"], true);
    assert!((s["coverWidth"].as_f64().unwrap() - 3.0).abs() < 0.1, "{s}");
    assert!(
        (s["coverOffset"].as_f64().unwrap() - 0.8).abs() < 0.1,
        "{s}"
    );

    let (got, _, manual) = group5("702-schiuma");
    assert_eq!(manual, 0);
    assert!(got.iter().all(|x| x.0 == "satin"), "{got:?}");
    let file = check::dst_files()
        .into_iter()
        .find(|f| f.name == "702-schiuma")
        .unwrap();
    let v = nsd(&file.bytes(), &file.file_name());
    let objects = v["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2, "il primo cappuccio sta nel satin");
    for o in objects {
        assert_eq!(o["stitch"]["foam"]["caps"], true, "{}", o["stitch"]);
    }
}

/// The varieties (M5, step 2, D9): what repeats is a pattern, what has no order
/// a range with its note, the plain ones none (every other truth file and the
/// collection: `varieties_of_the_collection`).
#[test]
fn varieties_as_drawn() {
    let near = |a: &Value, b: &Value, by: f64| -> bool {
        match (a.as_array(), b.as_array()) {
            (Some(a), Some(b)) => {
                a.len() == b.len()
                    && (a.iter().zip(b))
                        .all(|(x, y)| (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() <= by)
            }
            _ => false,
        }
    };
    let mut seen = 0;
    for t in check::truth_files() {
        if !t.name.starts_with("varieta-") {
            continue;
        }
        seen += 1;
        let (want, got) = (t.design(), nsd(&t.dst_bytes(), &t.file_name()));
        let (o, p) = (&want["objects"][0], &got["objects"][0]);
        let (a, b) = (&o["stitch"], &p["stitch"]);
        let name = &t.name;
        for (key, by) in [
            ("lengthPattern", 0.1),
            ("splitLengthPattern", 0.1),
            ("lengthRange", 0.3),
            ("splitLengthRange", 0.3),
            ("offsetRange", 0.05),
        ] {
            if a.get(key).is_some_and(Value::is_array) {
                assert!(near(&a[key], &b[key], by), "{name} {key}: {}", b[key]);
            } else {
                assert!(b.get(key).is_none(), "{name} {key}: {}", b[key]);
            }
        }
        let chance = ["lengthRange", "splitLengthRange", "offsetRange"]
            .iter()
            .any(|k| b.get(k).is_some());
        let notes = p[RECOGNITION_KEY]["approximations"].as_array().unwrap();
        let said = notes
            .iter()
            .any(|n| n["code"] == "fill.irregularPattern" || n["code"] == "satin.irregularSplit");
        assert_eq!(chance, said, "{name}: avviso");
        match name.as_str() {
            // From which row it counts is not in the file.
            "varieta-tatami-lunghezze" => {
                let of = &b["offsetPattern"];
                let two = near(of, &json!([0, 0.3]), 0.03) || near(of, &json!([0, 0.7]), 0.03);
                assert!(two, "{name}: {of}");
            }
            "varieta-tatami-sfalsato" => {
                let of: Vec<f64> = serde_json::from_value(b["offsetPattern"].clone()).unwrap();
                assert_eq!(of.len(), 4, "{name}");
                let step = |k: usize| (of[(k + 1) % 4] - of[k] + 1.5).rem_euclid(1.0) - 0.5;
                assert!(
                    (0..4).all(|k| (step(k).abs() - 0.25).abs() < 0.04),
                    "{of:?}"
                );
                assert_eq!((0..4).filter(|k| step(*k) > 0.0).count(), 2, "{of:?}");
            }
            // At 0.4 mm a tatami came out a spiral.
            "varieta-tatami-rado" => {
                assert_eq!(
                    (&b["method"], &b["staggers"]),
                    (&json!("tatami"), &json!(4))
                );
                assert!((b["rowSpacing"].as_f64().unwrap() - 0.4).abs() <= 0.02);
            }
            "varieta-satin-sfalsato" => assert_eq!(b["splitStaggers"], 3),
            _ => {}
        }
    }
    assert_eq!(seen, 8);
}

/// In the collection no plain tatami gets a variety; a split without order is
/// said only in the letters of 018 and in one satin of 019. The blue field of
/// 606 has a length by chance indeed: the range of its design (`verita.nsd`).
#[test]
fn varieties_of_the_collection() {
    let mut by_chance: Vec<String> = Vec::new();
    for f in check::dst_files() {
        let v = nsd(&f.bytes(), &f.file_name());
        for o in v["objects"].as_array().unwrap() {
            let s = o["stitch"].as_object().unwrap();
            // Told by its design, to the tenth: field 2.5–4.5.
            if f.name.starts_with("606") {
                if let Some(r) = s.get("lengthRange") {
                    assert_eq!((r, &s["rowSpacing"]), (&json!([2.5, 4.5]), &json!(0.25)));
                }
                continue;
            }
            for k in s.keys() {
                assert!(
                    !k.contains("Pattern") && k != "lengthRange" && k != "offsetRange",
                    "{} {} {k}",
                    f.name,
                    o["id"]
                );
            }
            if s.contains_key("splitLengthRange") {
                by_chance.push(f.name[..3].to_owned());
            }
        }
    }
    assert_eq!(by_chance, ["018", "018", "018", "018", "019"]);
}
