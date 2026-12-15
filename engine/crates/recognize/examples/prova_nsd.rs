//! A trial `.nsd` from the new way (regions, covers, columns, rails), before
//! the chain moves to it: `prova_nsd disegno.dst out.nsd [name] [o4,o21]`.
//! Satins between two rails with their underlay switched on, fills by their outline,
//! visible running lines. For the boards and the machine tests of M3B only.

use nsd_rec_classify::covers::{covers, Kind, Role, Underlay};
use nsd_rec_model::*;
use nsd_rec_params::params;
use nsd_rec_shape::columns::columns;
use nsd_rec_shape::fit::fit_satin;
use nsd_rec_shape::geom::{dist, douglas_peucker};
use nsd_rec_shape::outline::region_outlines;
use nsd_rec_shape::{fit_config, points};
use serde_json::{json, Map, Value};

/// What an object is, besides what `params` finds.
enum What {
    Satin(Vec<Underlay>),
    Fill {
        paths: Vec<SubPath>,
        stitch: Map<String, Value>,
    },
    Line,
}

struct Item {
    first: usize,
    layer: ClassifiedLayer,
    shape: Shape,
    what: What,
}

fn layer(id: &str, run: &str, records: Range, class: LayerClass) -> ClassifiedLayer {
    serde_json::from_value(json!({
        "id": id, "run": run, "records": records, "class": class,
        "confidence": 1.0, "candidates": [],
    }))
    .expect("a layer")
}

fn shape(id: &str, run: &str, kind: ShapeKind, geometry: Geometry) -> Shape {
    Shape {
        id: format!("s-{id}"),
        run: run.to_owned(),
        kind,
        cover: vec![id.to_owned()],
        absorbed: Vec::new(),
        geometry,
        paths: None,
        tolerance: None,
        deviation: None,
        extra: Map::new(),
    }
}

fn round(x: f64, step: f64) -> f64 {
    ((x / step).round() * step * 1e6).round() / 1e6
}

/// A tatami with the direction, the rows and the stitch length of the region.
fn fill(st: &Stitches, region: &Region, records: &[Range], underlay: bool) -> What {
    let (mut x, mut y) = (0.0, 0.0);
    for f in &region.field {
        let a = 2.0 * f[2].to_radians();
        x += a.cos();
        y += a.sin();
    }
    let angle = (y.atan2(x).to_degrees() / 2.0).rem_euclid(180.0);
    let mut lens: Vec<f64> = Vec::new();
    for r in records {
        let p = points(st, *r);
        lens.extend(p.windows(2).map(|w| dist(w[0], w[1])));
    }
    lens.sort_by(f64::total_cmp);
    let longest = lens.get(lens.len() * 9 / 10).copied().unwrap_or(4.0);
    let rows = round(1.0 / region.density.max(0.5), 0.01).clamp(0.2, 2.0);
    let mut s = Map::new();
    s.insert("type".into(), "fill".into());
    s.insert("method".into(), "tatami".into());
    s.insert("angle".into(), round(angle, 1.0).into());
    s.insert("rowSpacing".into(), rows.into());
    let longest = round(longest, 0.1).clamp(1.0, 7.0);
    s.insert("maxStitchLength".into(), longest.into());
    s.insert("pullComp".into(), 0.into());
    s.insert("underlay".into(), underlay.into());
    let outlines = region_outlines(st, region, true);
    What::Fill {
        paths: outlines.into_iter().map(|o| o.path).collect(),
        stitch: s,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::default();
    let bytes = std::fs::read(&args[0]).expect("DST leggibile");
    let name = args.get(2).map_or("disegno.dst", String::as_str);
    let st = nsd_rec_read_dst::read_dst(&bytes, name, &cfg.read).expect("DST valido");
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let found = covers(&st, &rg, &cfg);
    let fc = fit_config(&cfg.shape);
    let regions: Vec<&Region> = (rg.blocks.iter())
        .flat_map(|b| b.runs.iter().flat_map(|r| r.regions.iter()))
        .collect();

    let mut items: Vec<Item> = Vec::new();
    for c in &found.covers {
        if c.kind == Kind::Fill {
            let region = regions.iter().find(|r| r.id == c.region).expect("region");
            let points = points(&st, c.records[0]);
            items.push(Item {
                first: c.records[0].0,
                layer: layer(&c.id, &c.run, c.records[0], LayerClass::Fill),
                shape: shape(
                    &c.id,
                    &c.run,
                    ShapeKind::Manual,
                    Geometry::Manual { points },
                ),
                what: fill(&st, region, &c.records, !c.underlay.is_empty()),
            });
            continue;
        }
        let cols = columns(&st, &c.records, cfg.coverage.direction_break);
        for (k, col) in cols.into_iter().enumerate() {
            if col.underlay || col.passes.len() < 6 {
                continue;
            }
            let (a, b) = col.rails();
            let f = fit_satin(&a, &b, &fc);
            let id = format!("{}.c{}", c.id, k + 1);
            // The longest piece says spacing and split.
            let longest = col.pieces.iter().max_by_key(|r| r.1 - r.0);
            let records = *longest.expect("a piece");
            let rails = vec![
                f.rungs.iter().map(|&r| f.a[r]).collect(),
                f.rungs.iter().map(|&r| f.b[r]).collect(),
            ];
            let mut s = shape(&id, &c.run, ShapeKind::Satin, Geometry::Satin { rails });
            s.paths = Some(f.paths.to_vec());
            items.push(Item {
                first: col.pieces[0].0,
                layer: layer(&id, &c.run, records, LayerClass::Satin),
                shape: s,
                what: What::Satin(c.underlay.clone()),
            });
        }
    }
    for (k, s) in found.service.iter().enumerate() {
        let p = points(&st, s.records);
        if s.role != Role::Running || p.len() < 3 {
            continue;
        }
        let polyline = douglas_peucker(&p, 0.1).iter().map(|&i| p[i]).collect();
        let id = format!("{}.l{}", s.run, k + 1);
        let line = Geometry::Running {
            polyline,
            closed: false,
        };
        items.push(Item {
            first: s.records.0,
            layer: layer(&id, &s.run, s.records, LayerClass::Running),
            shape: shape(&id, &s.run, ShapeKind::Running, line),
            what: What::Line,
        });
    }
    items.sort_by_key(|i| i.first);

    let segments = nsd_rec_segment::segment(&st, &cfg.segment);
    let mut cl = nsd_rec_classify::classify(&st, &segments, &cfg.classify);
    let mut sh = nsd_rec_shape::shapes(&st, &cl, &cfg.shape);
    cl.layers = items.iter().map(|i| i.layer.clone()).collect();
    sh.shapes = items.iter().map(|i| i.shape.clone()).collect();
    let mut ob = params(&st, &cl, &sh, &cfg.params);
    assert_eq!(ob.objects.len(), items.len());
    for (o, i) in ob.objects.iter_mut().zip(&items) {
        o.ties = "both".to_owned();
        match &i.what {
            What::Satin(under) => {
                let on = |u: Underlay| Value::from(under.contains(&u));
                let s = &mut o.stitch;
                s.insert("centerWalk".into(), on(Underlay::Center));
                s.insert("contourUnderlay".into(), on(Underlay::Contour));
                s.insert("zigzagUnderlay".into(), on(Underlay::Zigzag));
                // The fans have short stitches, as sewn.
                s.remove("shortStitchInset");
            }
            What::Fill { paths, stitch } => {
                o.paths.clone_from(paths);
                o.stitch.clone_from(stitch);
                "fill".clone_into(&mut o.recognition.equivalent);
                o.recognition.approximations.clear();
            }
            What::Line => {}
        }
    }
    // Between two objects of a run: joined where they touch, cut otherwise.
    // Where the editor begins and ends a column is its choice: a thread that
    // shows in the converted DST is cut by naming the object before it.
    let cut_after: Vec<&str> = args.get(3).map_or(Vec::new(), |a| a.split(',').collect());
    let cut = |o: &Object, last: bool| -> Vec<Point> {
        let node = |p: &SubPath| {
            let n = if last {
                p.nodes.last()
            } else {
                p.nodes.first()
            };
            n.map(|n| n.p)
        };
        o.paths.iter().filter_map(node).collect()
    };
    for k in 1..ob.objects.len() {
        if items[k].layer.run != items[k - 1].layer.run {
            continue;
        }
        let (a, b) = (cut(&ob.objects[k - 1], true), cut(&ob.objects[k], false));
        let gaps = a.iter().flat_map(|p| b.iter().map(|q| dist(*p, *q)));
        let touch = gaps.fold(f64::INFINITY, f64::min) <= 3.0;
        let hidden = touch && !cut_after.contains(&ob.objects[k - 1].id.as_str());
        if hidden {
            ob.objects[k - 1].link = Some("join".to_owned());
            ob.objects[k - 1].trim_after = None;
        } else {
            ob.objects[k - 1].link = None;
            ob.objects[k - 1].trim_after = Some(true);
        }
    }
    let out = nsd_rec_write_nsd::write_nsd(&st, &ob, &cfg).expect("NSD scritto");
    std::fs::write(&args[1], &out).expect("file scritto");
    println!("{} oggetti", ob.objects.len());
}
