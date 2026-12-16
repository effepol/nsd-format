//! classified.json from the covers (CONTRATTO.md §2.3, M3B): one layer for
//! every stretch of a cover, of visible running stitch and of service. The
//! layers of one cover name it in `cover`; the first one carries what step 4
//! needs of it (the kinds of underlay, the region of a fill).

use crate::geom::Rails;
use nsd_rec_model::{
    engine, Candidate, Classified, ClassifiedLayer, Config, LayerClass, Point, Range, Region,
    RegionRun, Regions, Stitches, TieAt, TieInfo, CLASSIFIED_FORMAT, FORMAT_VERSION,
};
use nsd_rec_shape::columns::columns;
use nsd_rec_shape::teeth::{teeth, Method};
use serde_json::{json, Map, Value};

use crate::cfg::Cfg;
use crate::covers::{covers, Cover, Kind, Role, Service, Underlay};
use crate::{analyze, end_ties, passes_along, pens_of, tie_info};

/// Confidence of a cover, and of one decided by the others of its colour.
const SURE: f64 = 0.9;
const DOUBTFUL: f64 = 0.65;

/// Penetrations of a visible line next to a cover.
const MIN_LINE: usize = 3;

/// What the records of a run are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Tie(TieAt),
    Cover(usize),
    Under(usize, Option<Underlay>),
    Link,
    Running,
}

/// Name of a kind in `underlay.kind`.
fn kind_name(k: Option<Underlay>) -> &'static str {
    match k {
        Some(Underlay::Center) => "centerWalk",
        Some(Underlay::Contour) => "contour",
        Some(Underlay::Zigzag) => "zigzag",
        Some(Underlay::Fill) => "fillRows",
        None => "other",
    }
}

/// Step 3 on the painted regions.
pub fn layers(st: &Stitches, rg: &Regions, cfg: &Config) -> Classified {
    let c = Cfg::new(&cfg.classify, None);
    let mut found = covers(st, rg, cfg);
    // A zigzag dense enough to be painted with the column over it.
    let mut inner: Vec<(usize, Range)> = Vec::new();
    for (k, c) in found.covers.iter_mut().enumerate() {
        if c.kind == Kind::Fill {
            continue;
        }
        let cols = columns(st, &c.records, cfg.coverage.direction_break, &cfg.columns);
        let under = cols.iter().filter(|x| x.underlay);
        let passes: Vec<Range> = under.flat_map(|x| x.pieces.iter().copied()).collect();
        if !passes.is_empty() && !c.underlay.contains(&Underlay::Zigzag) {
            c.underlay.push(Underlay::Zigzag);
            c.underlay.sort_unstable();
        }
        inner.extend(passes.into_iter().map(|r| (k, r)));
    }
    let regions: Vec<&Region> = (rg.blocks.iter())
        .flat_map(|b| b.runs.iter().flat_map(|r| r.regions.iter()))
        .collect();
    let mut out = Vec::new();
    for run in rg.blocks.iter().flat_map(|b| b.runs.iter()) {
        let own: Vec<usize> = (0..found.covers.len())
            .filter(|&k| found.covers[k].run == run.id)
            .collect();
        let service: Vec<&Service> = found.service.iter().filter(|s| s.run == run.id).collect();
        let parts = parts(
            st,
            run,
            &found.covers,
            &own,
            &service,
            &inner,
            &c,
            cfg.strokes.tie_sized,
        );
        let mut found_here = run_layers(st, run, &found.covers, &regions, parts, &c, cfg);
        also_under(&mut found_here, &service);
        out.extend(found_here);
    }
    Classified {
        format: CLASSIFIED_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: rg.source.clone(),
        engine: engine(),
        config: Some(json!({
            "cover": cfg.cover, "service": cfg.service, "classify": cfg.classify,
        })),
        warnings: Vec::new(),
        layers: out,
        extra: Map::new(),
    }
}

/// An underlay under more than one cover: the others, by their first layer.
fn also_under(layers: &mut [ClassifiedLayer], service: &[&Service]) {
    let first = |cover: &String| {
        let of = |l: &&ClassifiedLayer| l.extra.get("cover") == Some(&json!(cover));
        layers.iter().find(of).map(|l| l.id.clone())
    };
    let also: Vec<Vec<String>> = (layers.iter())
        .map(|l| {
            let on = |s: &&&Service| s.records.0 <= l.records.1 && l.records.0 <= s.records.1;
            let mut v: Vec<String> = (service.iter().filter(on))
                .flat_map(|s| s.also.iter())
                .filter_map(first)
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        })
        .collect();
    for (l, also) in layers.iter_mut().zip(also) {
        if let (false, Some(Value::Object(u))) = (also.is_empty(), l.underlay.as_mut()) {
            u.insert("alsoOf".into(), json!(also));
        }
    }
}

/// A run as one layer that nothing recognised: the level `commands`.
pub fn unrecognised(st: &Stitches, runs: &[(String, Range)], cfg: &Config) -> Classified {
    let layer = |(id, records): &(String, Range)| {
        let mut l = new_layer(format!("{id}.l1"), id, *records, LayerClass::Unknown, 1.0);
        // Nothing was looked for.
        l.candidates = Vec::new();
        l
    };
    Classified {
        format: CLASSIFIED_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: st.source.clone(),
        engine: engine(),
        config: Some(json!({ "classify": cfg.classify })),
        warnings: Vec::new(),
        layers: runs.iter().map(layer).collect(),
        extra: Map::new(),
    }
}

fn new_layer(
    id: String,
    run: &str,
    records: Range,
    class: LayerClass,
    confidence: f64,
) -> ClassifiedLayer {
    ClassifiedLayer {
        id,
        run: run.to_owned(),
        records,
        class,
        confidence,
        fit: None,
        tie: None,
        underlay: None,
        running: None,
        satin: None,
        fill: None,
        link: None,
        candidates: vec![Candidate {
            class,
            confidence,
            fit: None,
            extra: Map::new(),
        }],
        extra: Map::new(),
    }
}

/// Every record of a run with what it is, consecutive equal ones together.
#[allow(clippy::too_many_arguments)]
fn parts(
    st: &Stitches,
    run: &RegionRun,
    covers: &[Cover],
    own: &[usize],
    service: &[&Service],
    inner: &[(usize, Range)],
    c: &Cfg,
    tie_sized: f64,
) -> Vec<(Range, Part, Option<TieInfo>)> {
    let first = run.records.0;
    let n = run.records.1 - first + 1;
    let mut what: Vec<Option<Part>> = vec![None; n];
    for s in service {
        let of = || {
            own.iter()
                .copied()
                .find(|&k| Some(&covers[k].id) == s.of.as_ref())
        };
        let part = match s.role {
            Role::Running => Part::Running,
            Role::Underlay => of().map_or(Part::Link, |k| {
                // A pass of a kind that the column does not have is a way.
                let kinds = &covers[k].underlay;
                if kinds.contains(&Underlay::Fill) {
                    Part::Under(k, Some(Underlay::Fill))
                } else if s.kind.is_none_or(|x| kinds.contains(&x)) && !kinds.is_empty() {
                    Part::Under(k, s.kind)
                } else {
                    Part::Link
                }
            }),
            Role::Link | Role::Tie => Part::Link,
        };
        for i in s.records.0..=s.records.1 {
            what[i - first] = Some(part);
        }
    }
    for &k in own {
        for r in &covers[k].records {
            for i in r.0..=r.1 {
                what[i - first] = Some(Part::Cover(k));
            }
        }
    }
    for (k, r) in inner.iter().filter(|x| own.contains(&x.0)) {
        // The record a pass begins at is the end of the one before.
        what[r.0 + 1 - first..=r.1 - first].fill(Some(Part::Under(*k, Some(Underlay::Zigzag))));
    }

    // Two or three penetrations between two covers are a way, not a line; a
    // run where nothing else was found is a line.
    let mut k = 0;
    while k < n {
        let end = (k..n).find(|&j| what[j] != what[k]).unwrap_or(n);
        if what[k] == Some(Part::Running) && !own.is_empty() {
            let r = Range(first + k, first + end - 1);
            if crate::points(st, r).len() < MIN_LINE {
                what[k..end].fill(Some(Part::Link));
            }
        }
        k = end;
    }
    let body = |p: &Option<Part>| matches!(p, Some(Part::Cover(_) | Part::Running));
    if !what.iter().any(body) {
        what.fill(Some(Part::Running));
    }

    // The ties, by their shape.
    let pens = pens_of(st, run.records);
    let m = pens.len();
    let (start, end) = end_ties(&pens, c);
    let mut infos = [None, None];
    let before = what.clone();
    if let Some(t) = &start {
        let last = pens[t.count - 1].0;
        what[..=last - first].fill(Some(Part::Tie(TieAt::Start)));
        infos[0] = Some((tie_info(TieAt::Start, t, false), t.confidence));
    }
    if let Some(t) = &end {
        let from = pens[m - t.count].0 + 1;
        what[from - first..].fill(Some(Part::Tie(TieAt::End)));
        infos[1] = Some((tie_info(TieAt::End, t, false), t.confidence));
    }

    // Nothing but ties, or so small a thing that its ties are as big as it is
    // (a dot, a freckle of 603): the whole run is what it was.
    let size = |r: std::ops::Range<usize>| {
        let p = &pens[r];
        let side = |d: usize| {
            let v = || p.iter().map(|x| x.1[d]);
            v().fold(f64::NEG_INFINITY, f64::max) - v().fold(f64::INFINITY, f64::min)
        };
        side(0).max(side(1))
    };
    let tie = (start.iter().map(|t| size(0..t.count)))
        .chain(end.iter().map(|t| size(m - t.count..m)))
        .fold(0.0, f64::max);
    let dot = own.is_empty() && tie > 0.0 && size(0..m) <= tie_sized * tie;
    if dot || !what.iter().any(body) {
        what = before;
    }

    let mut out: Vec<(Range, Part, Option<TieInfo>)> = Vec::new();
    for (k, w) in what.iter().enumerate() {
        let i = first + k;
        let part = match (w, out.last()) {
            // A jump inside the run goes with what comes before it.
            (None, Some(l)) => l.1,
            (None, None) => Part::Running,
            (Some(p), _) => *p,
        };
        match out.last_mut() {
            Some(l) if l.1 == part => l.0 .1 = i,
            _ => {
                let info = match part {
                    Part::Tie(TieAt::Start) => infos[0].clone(),
                    Part::Tie(TieAt::End) => infos[1].clone(),
                    _ => None,
                };
                out.push((Range(i, i), part, info.map(|x| x.0)));
            }
        }
    }
    let confidence = |at: usize| infos[at].as_ref().map_or(0.0, |x| x.1);
    for p in &mut out {
        if let (Part::Tie(at), Some(t)) = (p.1, p.2.as_mut()) {
            let at = usize::from(at == TieAt::End);
            t.extra.insert("found".into(), json!(confidence(at)));
        }
    }
    out
}

fn run_layers(
    st: &Stitches,
    run: &RegionRun,
    covers: &[Cover],
    regions: &[&Region],
    parts: Vec<(Range, Part, Option<TieInfo>)>,
    c: &Cfg,
    cfg: &Config,
) -> Vec<ClassifiedLayer> {
    let id = |n: usize| format!("{}.l{}", run.id, n + 1);
    // The first layer of every cover, and its longest one.
    let first_of = |k: usize| parts.iter().position(|p| p.1 == Part::Cover(k));
    let longest_of =
        |k: usize| (parts.iter().filter(|p| p.1 == Part::Cover(k))).max_by_key(|p| p.0 .1 - p.0 .0);
    let points = |r: Range| crate::points(st, r);
    let mut out = Vec::new();
    for (n, (records, part, tie)) in parts.iter().enumerate() {
        let records = *records;
        let layer = |class, confidence| new_layer(id(n), &run.id, records, class, confidence);
        out.push(match *part {
            Part::Tie(_) => {
                let mut tie = tie.clone().expect("a tie has its style");
                let found = tie.extra.remove("found").and_then(|v| v.as_f64());
                let mut l = layer(LayerClass::Tie, found.unwrap_or(0.5));
                l.tie = Some(tie);
                l
            }
            Part::Cover(k) => {
                let cover = &covers[k];
                let sure = if cover.doubtful { DOUBTFUL } else { SURE };
                let class = match cover.kind {
                    Kind::Fill => LayerClass::Fill,
                    _ => LayerClass::Satin,
                };
                let mut l = layer(class, sure);
                l.extra.insert("cover".into(), json!(cover.id));
                let kinds: Vec<&str> = cover.underlay.iter().map(|u| kind_name(Some(*u))).collect();
                if class == LayerClass::Satin {
                    l.satin = Some(json!({ "split": cover.kind == Kind::SplitSatin }));
                }
                if first_of(k) == Some(n) {
                    l.extra.insert("underlayKinds".into(), json!(kinds));
                    if class == LayerClass::Fill {
                        let region = regions.iter().find(|r| r.id == cover.region);
                        l.fill = region.map(|r| match &cover.own {
                            Some(o) => json!({
                                "method": "tatami", "outline": o.outline, "holes": o.holes,
                                "direction": o.direction, "density": o.density,
                            }),
                            None => json!({
                                "method": "tatami", "outline": r.outline, "holes": r.holes,
                                "direction": direction(r), "density": r.density,
                            }),
                        });
                    }
                }
                l
            }
            Part::Under(k, kind) => {
                let mut l = layer(LayerClass::Underlay, SURE);
                let mut u = Map::new();
                u.insert("of".into(), json!(id(first_of(k).unwrap_or(n))));
                u.insert("kind".into(), json!(kind_name(kind)));
                let rails = longest_of(k)
                    .filter(|_| covers[k].kind != Kind::Fill)
                    .and_then(|p| Rails::from_points(&analyze::moving(&points(p.0))));
                if let Some(rails) = rails {
                    let walk = analyze::moving(&points(records));
                    u.insert("passes".into(), json!(passes_along(&walk, &rails).max(1)));
                }
                l.underlay = Some(Value::Object(u));
                l
            }
            Part::Link => {
                let mut l = layer(LayerClass::Link, SURE);
                l.link = Some(json!({ "role": "travel" }));
                l
            }
            Part::Running => {
                let mut pts: Vec<Point> = (crate::entry(st, run.records, records))
                    .into_iter()
                    .collect();
                pts.extend(points(records));
                let pts = analyze::moving(&pts);
                // A blanket stitch, a zigzag: a line with a width (D10).
                if let Some(t) = teeth(&pts, &cfg.teeth) {
                    let mut l = layer(LayerClass::Satin, SURE);
                    // Rows across and back are a satin like the others, only
                    // sparse: step 4 finds its column.
                    l.satin = Some(match t.method {
                        Method::Satin => json!({ "split": false }),
                        m => json!({ "split": false, "method": m.name() }),
                    });
                    out.push(l);
                    continue;
                }
                let found = analyze::running(&pts, c);
                let mut l = layer(
                    LayerClass::Running,
                    found.as_ref().map_or(DOUBTFUL, |r| r.confidence),
                );
                l.running = Some(json!({
                    "repeats": found.as_ref().map_or(1, |r| r.repeats),
                    "beanRepeats": found.as_ref().map_or(0, |r| r.bean_repeats),
                }));
                l
            }
        });
    }
    out
}

/// Direction of the rows of a region, degrees counter-clockwise.
fn direction(r: &Region) -> f64 {
    let (mut x, mut y) = (0.0, 0.0);
    for f in &r.field {
        let a = 2.0 * f[2].to_radians();
        x += libm::cos(a);
        y += libm::sin(a);
    }
    let a = (libm::atan2(y, x).to_degrees() / 2.0).rem_euclid(180.0);
    (a * 1e6).round() / 1e6
}
