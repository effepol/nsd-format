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
use crate::ties::TieMatch;
use crate::{analyze, end_ties, passes_along, pens_of, tie_info};

/// Confidence of a cover, and of one decided by the others of its colour.
const SURE: f64 = 0.9;
const DOUBTFUL: f64 = 0.65;

/// Penetrations of a visible line next to a cover.
const MIN_LINE: usize = 3;

/// A bar (Architetto TIMEMACHINE, 22/12, §2.3): straight stitches back and
/// forth on one line, at least `BAR` mm, the stitch before and the one after
/// not along it (so not the last passes of a satin), with `SHOWN` mm or more
/// in one piece that nothing sewn later in the run covers, and not inside the
/// column sewn right after (its underlay). The crossbar of the small A of 605:
/// 2.5 and 3.0 mm, sewn before the legs. Records of the stitches.
fn bars(st: &Stitches, run: Range, what: &[Option<Part>]) -> Vec<(usize, usize)> {
    use nsd_rec_shape::geom::{dist, point_segment};
    let first = run.0;
    let pens: Vec<(usize, Point)> = (run.0..=run.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .map(|i| (i, [st.records[i].x, st.records[i].y]))
        .collect();
    let unit = |a: Point, b: Point| {
        let l = dist(a, b).max(1e-9);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let dot = |u: Point, v: Point| u[0] * v[0] + u[1] * v[1];
    // Stitch k: from pens[k - 1] to pens[k], when sewn one after the other.
    let stitch = |k: usize| {
        (k >= 1 && k < pens.len() && pens[k].0 == pens[k - 1].0 + 1)
            .then(|| (pens[k - 1].1, pens[k].1))
    };
    let along = |s: (Point, Point), line: (Point, Point)| {
        let u = unit(line.0, line.1);
        let v = unit(s.0, s.1);
        dot(u, v).abs() >= ALONG && {
            // Off the line itself, not off the stitch: the way back may go on.
            let w = [s.1[0] - line.0[0], s.1[1] - line.0[1]];
            (w[0] * u[1] - w[1] * u[0]).abs() <= BAR_WIDTH
        }
    };
    let mut out = Vec::new();
    let mut k = 1;
    while k < pens.len() {
        let Some(line) = stitch(k).filter(|s| dist(s.0, s.1) >= BAR) else {
            k += 1;
            continue;
        };
        let mut end = k;
        while let Some(s) = stitch(end + 1) {
            let back = dot(unit(s.0, s.1), unit(line.0, line.1))
                * if (end - k) % 2 == 0 { -1.0 } else { 1.0 };
            if back < ALONG || !along(s, line) || dist(s.0, s.1) < BAR {
                break;
            }
            end += 1;
        }
        let n = end - k + 1;
        let lone = |s: Option<(Point, Point)>| {
            s.is_none_or(|s| dot(unit(s.0, s.1), unit(line.0, line.1)).abs() < PARALLEL)
        };
        // Only what is service today: a line already is one (the triple
        // stitch of 009).
        let service =
            (pens[k].0..=pens[end].0).all(|i| !matches!(what[i - first], Some(Part::Running)));
        if !service || !(2..=4).contains(&n) || !lone(stitch(k - 1)) || !lone(stitch(end + 1)) {
            k += 1;
            continue;
        }
        // What is sewn later over it, and the column sewn right after.
        let last = pens[end].0;
        let later: Vec<(Point, Point)> = (end + 2..pens.len()).filter_map(stitch).collect();
        let next = (last + 1..=run.1).find(|&i| matches!(what[i - first], Some(Part::Cover(_))));
        let next = next.map(|i| what[i - first]);
        let column: Vec<(Point, Point)> = (end + 2..pens.len())
            .filter(|&j| next.is_some() && what[pens[j].0 - first] == next.unwrap())
            .filter_map(stitch)
            .collect();
        let long = (k..=end)
            .filter_map(stitch)
            .max_by(|a, b| dist(a.0, a.1).total_cmp(&dist(b.0, b.1)));
        let Some((a, b)) = long else {
            k += 1;
            continue;
        };
        let steps = (dist(a, b) / STEP) as usize;
        let (mut best, mut run_len, mut from) = ((0.0, a), 0.0, a);
        for t in 0..=steps {
            let q = [
                a[0] + (b[0] - a[0]) * t as f64 / steps as f64,
                a[1] + (b[1] - a[1]) * t as f64 / steps as f64,
            ];
            let covered = later.iter().any(|s| point_segment(q, s.0, s.1).0 <= THREAD);
            if covered {
                run_len = 0.0;
            } else {
                if run_len == 0.0 {
                    from = q;
                }
                run_len += STEP;
                if run_len > best.0 {
                    best = (run_len, [0.5 * (from[0] + q[0]), 0.5 * (from[1] + q[1])]);
                }
            }
        }
        if best.0 >= SHOWN - 1e-6 && !inside(&column, best.1) {
            out.push((pens[k].0, last));
        }
        k = end + 1;
    }
    out
}

/// `q` is inside the area that the stitches `s` of a column cover: between
/// two of them sewn one after the other.
fn inside(s: &[(Point, Point)], q: Point) -> bool {
    let side = |a: Point, b: Point| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
    s.windows(2).filter(|w| w[0].1 == w[1].0).any(|w| {
        let (a, b, c) = (w[0].0, w[0].1, w[1].1);
        let (x, y, z) = (side(a, b), side(b, c), side(c, a));
        (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
    })
}

/// A bar: its stitches at least this long, on one line within `BAR_WIDTH`,
/// within `ALONG` of it (cosine); the stitches next to it off it by more than
/// `PARALLEL` (cosine); shown in one piece at least `SHOWN`; a thread covers
/// what is within `THREAD` of it; measured every `STEP` (mm).
const BAR: f64 = 1.5;
const BAR_WIDTH: f64 = 0.2;
const ALONG: f64 = 0.996;
const PARALLEL: f64 = 0.94;
const SHOWN: f64 = 1.0;
const THREAD: f64 = 0.2;
const STEP: f64 = 0.05;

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
    let mut inner: Vec<(usize, Range, Option<Underlay>)> = Vec::new();
    for (k, c) in found.covers.iter_mut().enumerate() {
        if c.kind == Kind::Fill {
            continue;
        }
        let cols = columns(st, &c.records, cfg.coverage.direction_break, &cfg.columns);
        let under = || cols.iter().filter(|x| x.underlay);
        if under().any(|x| !x.ways) && !c.underlay.contains(&Underlay::Zigzag) {
            c.underlay.push(Underlay::Zigzag);
            c.underlay.sort_unstable();
        }
        inner.extend(under().flat_map(|x| {
            let kind = (!x.ways).then_some(Underlay::Zigzag);
            x.pieces.iter().map(move |r| (k, *r, kind))
        }));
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
    inner: &[(usize, Range, Option<Underlay>)],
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
    for (k, r, kind) in inner.iter().filter(|x| own.contains(&x.0)) {
        // The record a pass begins at is the end of the one before.
        what[r.0 + 1 - first..=r.1 - first].fill(Some(Part::Under(*k, *kind)));
    }

    // Strokes of a drawing that cross where they are close (603): what was
    // painted is not a column but bits of them, with the rest in between.
    for &k in own {
        if let Some(r) = strokes(&what, k) {
            for w in &mut what[r.0..=r.1] {
                if matches!(w, Some(Part::Cover(_) | Part::Link)) {
                    *w = Some(Part::Running);
                }
            }
        }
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
    // The tips of two arms cut aslant one against the other: the rows get
    // short on one side and long again on the other, and go on being rows.
    let mut k = 0;
    while k < n {
        let end = (k..n).find(|&j| what[j] != what[k]).unwrap_or(n);
        if let (Some(Part::Link), true, true) = (what[k], k > 0, end < n) {
            if let (Some(Part::Cover(x)), Some(Part::Cover(y))) = (what[k - 1], what[end]) {
                let satin = |c: usize| covers[c].kind == Kind::Satin;
                let way = Range(first + k, first + end - 1);
                // The last rows of a point, on the grid of the DST, say little of
                // its taper: it may be read a row or two before them.
                let wider = |by: usize| {
                    (0..=by).find_map(|l| {
                        let way = Range(way.0.checked_sub(l)?, way.1 + by - l);
                        corner(st, run.records, way)
                    })
                };
                let narrow = (x != y && satin(x) && satin(y))
                    .then(|| (0..=2 * WIDER).find_map(wider))
                    .flatten()
                    .filter(|m| (way.0..=way.1 + 1).contains(m));
                if let Some(m) = narrow {
                    what[k..m - first].fill(Some(Part::Cover(x)));
                    what[m - first..end].fill(Some(Part::Cover(y)));
                }
            }
        }
        k = end;
    }
    // A zigzag drawn with single stitches begins with its first one, not where
    // it gets far from what is under it (tufts of 010).
    let mut k = 0;
    while k < n {
        let end = (k..n).find(|&j| what[j] != what[k]).unwrap_or(n);
        if what[k] == Some(Part::Running) {
            let link = |i: usize| what[i] == Some(Part::Link);
            let before = zigzag(st, (0..k).rev().take_while(|&i| link(i)).count(), |j| {
                (first + k).checked_sub(j)
            });
            let after = zigzag(st, (end..n).take_while(|&i| link(i)).count(), |j| {
                Some(first + end - 1 + j)
            });
            what[k - before..end + after].fill(Some(Part::Running));
            k = end + after;
            continue;
        }
        k = end;
    }
    for (a, b) in bars(st, run.records, &what) {
        what[a - first..=b - first].fill(Some(Part::Running));
    }
    let body = |p: &Option<Part>| matches!(p, Some(Part::Cover(_) | Part::Running));
    if !what.iter().any(body) {
        what.fill(Some(Part::Running));
    }

    // The ties, by their shape.
    let pens = pens_of(st, run.records);
    let m = pens.len();
    let (mut start, mut end) = end_ties(&pens, c);
    // The first rows of a small column look like a bow tie (M5): they are the
    // rows that go on after them.
    let ahead: Vec<Point> = pens.iter().map(|p| p.1).collect();
    let back: Vec<Point> = ahead.iter().rev().copied().collect();
    let column = |i: usize| matches!(what[pens[i].0 - first], Some(Part::Cover(k)) if covers[k].kind != Kind::Fill);
    if (start.as_ref()).is_some_and(|t| column(t.count.min(m - 1)) && rows_go_on(&ahead, t.count)) {
        start = None;
    }
    if (end.as_ref())
        .is_some_and(|t| column(m - 1 - t.count.min(m - 1)) && rows_go_on(&back, t.count))
    {
        end = None;
    }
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
    // A wide tie over the line says nothing of how small the drawing is.
    let small =
        |t: &&TieMatch| (t.approximation.as_ref()).is_none_or(|a| a.0 != crate::OVER_THE_LINE);
    let tie = (start.iter().filter(small).map(|t| size(0..t.count)))
        .chain(end.iter().filter(small).map(|t| size(m - t.count..m)))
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
                // Thread in no order (points at random, C.12): no cover type
                // fits, it stays as it is sewn.
                let all: Vec<Range> = (parts.iter())
                    .filter(|p| p.1 == Part::Cover(k))
                    .map(|p| p.0)
                    .collect();
                let class = if ordered(st, &all) < cfg.cover.ordered {
                    LayerClass::Unknown
                } else {
                    match cover.kind {
                        Kind::Fill => LayerClass::Fill,
                        _ => LayerClass::Satin,
                    }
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
                                "direction": o.direction, "density": o.density, "rows": o.rows,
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

/// The records, inside the run, from the first bit of the cover `k` to the
/// last, if it is only bits: three or more, none longer than `BIT`, and not
/// much more than what is between them, with no other cover there.
fn strokes(what: &[Option<Part>], k: usize) -> Option<Range> {
    /// Records of a bit; how much more than the rest they may be together.
    const BIT: usize = 6;
    const MORE: f64 = 1.5;
    let mine = |w: &Option<Part>| *w == Some(Part::Cover(k));
    let (a, b) = (what.iter().position(mine)?, what.iter().rposition(mine)?);
    let here = &what[a..=b];
    let bits: Vec<usize> = here
        .chunk_by(|x, y| mine(x) == mine(y))
        .filter(|c| mine(&c[0]))
        .map(<[_]>::len)
        .collect();
    let own: usize = bits.iter().sum();
    let rest = |w: &&Option<Part>| matches!(w, Some(Part::Link | Part::Running));
    let other = here.iter().filter(|w| !mine(w)).all(|w| rest(&w));
    let between = here.iter().filter(rest).count();
    (other
        && bits.len() >= 3
        && bits.iter().all(|&n| n <= BIT)
        && (own as f64) < MORE * between as f64)
        .then_some(Range(a, b))
}

/// Of the `n` stitches next to a zigzag, how many go on with it: each one back
/// over the one before, almost as long. `at(j)` is the record of the j-th from
/// the zigzag; `at(0)` is its own last one. Fewer than three are a way.
fn zigzag(st: &Stitches, n: usize, at: impl Fn(usize) -> Option<usize>) -> usize {
    /// Shortest stitch of a zigzag, mm; least and most of its neighbour; how
    /// straight back it goes (cosine).
    const LEAST: f64 = 0.8;
    const LIKE: [f64; 2] = [0.6, 1.6];
    const BACK: f64 = -0.77;
    let stitch = |i: usize| {
        let (p, q) = (st.records.get(i.checked_sub(1)?)?, st.records.get(i)?);
        let sewn = p.command.is_penetration() && q.command.is_penetration();
        sewn.then_some([q.x - p.x, q.y - p.y])
    };
    let long = |v: Point| libm::hypot(v[0], v[1]);
    let goes_on = |j: usize| {
        let (Some(u), Some(v)) = (at(j - 1).and_then(stitch), at(j).and_then(stitch)) else {
            return false;
        };
        let (a, b) = (long(u), long(v));
        a.min(b) >= LEAST
            && (LIKE[0]..=LIKE[1]).contains(&(b / a))
            && u[0] * v[0] + u[1] * v[1] <= BACK * a * b
    };
    let more = (1..=n).take_while(|&j| goes_on(j)).count();
    if more >= 3 {
        more
    } else {
        0
    }
}

/// Rows of an arm from which its taper is read, the longest way that may be
/// two tips, and how far from the taper a row may be, mm.
const TAPER: usize = 6;
const TIPS: usize = 12;
/// Rows on each side of the way from which the taper may be read too.
const WIDER: usize = 2;
const OFF_TAPER: f64 = 0.35;

/// Whether `way` is the last rows of an arm that ends in a point and the first
/// ones of the next, which begins there: the record where the second begins.
fn corner(st: &Stitches, run: Range, way: Range) -> Option<usize> {
    let (a, b) = (way.0.checked_sub(TAPER + 1)?, way.1 + TAPER);
    let inside = run.0 <= a && b <= run.1;
    if !inside || way.1 - way.0 >= TIPS {
        return None;
    }
    let sewn = st.records[a..=b].iter().all(|r| r.command.is_penetration());
    let long = |i: usize| {
        let (p, q) = (&st.records[i - 1], &st.records[i]);
        libm::hypot(q.x - p.x, q.y - p.y)
    };
    // What the taper of the rows says of the one `j` rows after them.
    let taper = |rows: &dyn Fn(usize) -> usize| {
        let n = TAPER as f64;
        let w: Vec<f64> = (0..TAPER).map(|j| long(rows(j))).collect();
        let (mean, middle) = (w.iter().sum::<f64>() / n, (n - 1.0) / 2.0);
        let (mut up, mut down) = (0.0, 0.0);
        for (j, w) in w.iter().enumerate() {
            up += (j as f64 - middle) * (w - mean);
            down += (j as f64 - middle).powi(2);
        }
        let step = up / down;
        let at = move |j: usize| mean + step * ((TAPER + j) as f64 - middle);
        let straight =
            (0..TAPER).all(|j| (w[j] - mean - step * (j as f64 - middle)).abs() <= OFF_TAPER);
        (straight && step < 0.0).then_some(at)
    };
    let one = taper(&|j| way.0 - TAPER + j)?;
    let two = taper(&|j| way.1 + TAPER - j)?;
    let fits = |i: usize, w: f64| (long(i) - w.max(0.0)).abs() <= OFF_TAPER;
    let split = (way.0..=way.1 + 1)
        .filter(|&m| {
            (way.0..m).all(|i| fits(i, one(i - way.0)))
                && (m..=way.1).all(|i| fits(i, two(way.1 - i)))
        })
        .min_by(|&x, &y| {
            let off = |m: usize| one(m - way.0).max(0.0) + two(way.1 + 1 - m).max(0.0);
            off(x).total_cmp(&off(y))
        });
    // Both come to a point there.
    split.filter(|&m| sewn && one(m - way.0) <= OFF_TAPER && two(way.1 + 1 - m) <= OFF_TAPER)
}

/// The first `n` points are rows of the zigzag that goes on after them: every
/// stitch turns back, as long as those after it, and they all go the same way.
fn rows_go_on(pts: &[Point], n: usize) -> bool {
    /// Rows of the column to look at after the tie.
    const AFTER: usize = 5;
    /// How much longer or shorter a row may be than those.
    const LIKE: f64 = 1.35;
    /// A row turns back on the one before (cosine): with steps as wide as half
    /// the column too.
    const BACK: f64 = -0.7;
    if pts.len() < n + AFTER {
        return false;
    }
    let way = |i: usize| [pts[i + 1][0] - pts[i][0], pts[i + 1][1] - pts[i][1]];
    let long = |i: usize| nsd_rec_shape::geom::dist(pts[i], pts[i + 1]);
    let last = n + AFTER - 1;
    let mut after: Vec<f64> = (n..last).map(long).collect();
    after.sort_by(f64::total_cmp);
    let row = after[after.len() / 2];
    let like = (0..last).all(|i| long(i) <= LIKE * row && row <= LIKE * long(i));
    let turns = (1..last).all(|i| {
        let (u, v) = (way(i - 1), way(i));
        u[0] * v[0] + u[1] * v[1] <= BACK * long(i - 1) * long(i)
    });
    if !like || !turns {
        return false;
    }
    // From a row to the one after the next.
    let step = |i: usize| [pts[i + 2][0] - pts[i][0], pts[i + 2][1] - pts[i][1]];
    let all = [0, 1].map(|d| pts[last][d] + pts[last - 1][d] - pts[0][d] - pts[1][d]);
    (0..last - 1).all(|i| step(i)[0] * all[0] + step(i)[1] * all[1] > 0.0)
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

/// How much the stitches of a cover agree on a direction, a few at a time:
/// the median, over every 8 stitches in a row, of the length of their mean
/// axial direction (1: parallel; points at random, C.12: about 0,3). The
/// passes of a satin agree even round a curve, the rows of a fill too.
fn ordered(st: &Stitches, parts: &[Range]) -> f64 {
    const W: usize = 8;
    let mut dirs: Vec<(f64, f64)> = Vec::new();
    for r in parts {
        let p = crate::points(st, *r);
        for w in p.windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = libm::hypot(dx, dy);
            if l >= 0.3 {
                dirs.push((l, 2.0 * libm::atan2(dy, dx)));
            }
        }
    }
    if dirs.len() < 2 * W {
        return 1.0;
    }
    let mut agree: Vec<f64> = dirs
        .windows(W)
        .map(|w| {
            let (c, s, l) = w.iter().fold((0.0, 0.0, 0.0), |(c, s, l), (len, a)| {
                (c + len * libm::cos(*a), s + len * libm::sin(*a), l + len)
            });
            libm::hypot(c, s) / l
        })
        .collect();
    agree.sort_by(f64::total_cmp);
    agree[agree.len() / 2]
}
