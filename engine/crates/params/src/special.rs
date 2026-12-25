//! Appliqué and foam (M4, step 7): objects the chain has already found, put
//! together as the program that digitised them did.
//!
//! - **Appliqué** (7.01): a closed running line (placement), a stop or a
//!   colour change (the fabric is laid), maybe a tack-down on the same line,
//!   and a satin all round whose band holds the line. One NSD `applique`, as
//!   `verita.json` wants (CONTRATTO.md §6): placement, tack-down and cover.
//! - **Foam** (7.02): a dense satin with a cap, a short narrow satin across
//!   one of its open ends (Signor Poletti, 702: «contano i cappucci e la
//!   densità del pezzo principale»). The satin, and the columns of its group,
//!   get the `foam` block; the cap is the block's `caps`.

use nsd_rec_model::{Absorbed, Approximation, Command, LayerClass, Object, Point, Range, Stitches};
use nsd_rec_shape::geom::{self, dist, inside, point_polyline, share_near};
use serde_json::{json, Map, Value};

use crate::{penetrations, step, Cfg};

fn kind(o: &Object) -> &str {
    o.stitch.get("type").and_then(Value::as_str).unwrap_or("")
}

fn num(o: &Object, k: &str) -> Option<f64> {
    o.stitch.get(k).and_then(Value::as_f64)
}

/// The needle points of an object that are its own (not what it absorbed).
pub(crate) fn own_points(st: &Stitches, o: &Object) -> Vec<Point> {
    let taken: Vec<Range> = (o.recognition.absorbed.iter().flatten())
        .map(|a| a.records)
        .collect();
    let mut out = Vec::new();
    for r in &o.recognition.records {
        for (i, rec) in st.records.iter().enumerate().take(r.1 + 1).skip(r.0) {
            if rec.command.is_penetration() && !taken.iter().any(|t| t.0 <= i && i <= t.1) {
                out.push([rec.x, rec.y]);
            }
        }
    }
    out
}

/// The needle points of what an object absorbed as link or underlay.
fn absorbed_points(st: &Stitches, o: &Object) -> (Vec<Point>, Vec<Range>) {
    let mut pts = Vec::new();
    let mut ranges = Vec::new();
    for a in o.recognition.absorbed.iter().flatten() {
        if matches!(a.class, LayerClass::Link | LayerClass::Underlay) {
            pts.extend(penetrations(st, a.records));
            ranges.push(a.records);
        }
    }
    (pts, ranges)
}

fn first_record(o: &Object) -> usize {
    o.recognition.records.iter().map(|r| r.0).min().unwrap_or(0)
}

fn last_record(o: &Object) -> usize {
    o.recognition.records.iter().map(|r| r.1).max().unwrap_or(0)
}

/// Stops and colour changes between two records.
fn stops_between(st: &Stitches, a: usize, b: usize) -> usize {
    (a..b.min(st.records.len()))
        .filter(|i| st.records[*i].command == Command::Color)
        .count()
}

/// A satin's width and the middle of its passes: the midpoints of the
/// stitches that go across (longer than 0,6 of the median).
fn satin_middle(pts: &[Point]) -> Option<(f64, Vec<Point>)> {
    let lengths: Vec<f64> = pts.windows(2).map(|w| dist(w[0], w[1])).collect();
    let w = geom::median(&lengths)?;
    let mid: Vec<Point> = (pts.windows(2))
        .filter(|p| dist(p[0], p[1]) > 0.6 * w)
        .map(|p| [(p[0][0] + p[1][0]) / 2.0, (p[0][1] + p[1][1]) / 2.0])
        .collect();
    (mid.len() >= 8).then_some((w, mid))
}

/// Distance from the line, positive inside the closed `ring`.
fn inward(p: Point, ring: &[Point]) -> f64 {
    let d = point_polyline(p, ring).0;
    if inside(p, ring) {
        d
    } else {
        -d
    }
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn merged_records(objs: &[Object]) -> Vec<Range> {
    let mut v: Vec<Range> = objs
        .iter()
        .flat_map(|o| o.recognition.records.clone())
        .collect();
    v.sort_by_key(|r| r.0);
    v
}

/// Appliqué (7.01). `objects` in sewing order.
pub(crate) fn applique(st: &Stitches, objects: &mut Vec<Object>, c: &Cfg) {
    let mut i = 0;
    while i < objects.len() {
        if let Some((end, merged)) = applique_at(st, objects, i, c) {
            objects.splice(i..=end, [merged]);
        }
        i += 1;
    }
}

fn applique_at(st: &Stitches, objects: &[Object], i: usize, c: &Cfg) -> Option<(usize, Object)> {
    let a = &objects[i];
    if kind(a) != "running" || a.paths.len() != 1 || !a.paths[0].closed {
        return None;
    }
    let placed = own_points(st, a);
    let ring = geom::resample(&geom::close(&placed), 0.5);
    let length = geom::length(&ring);
    if length < c.applique_min {
        return None;
    }
    // The cover: the last satin after it, within a few objects and after a
    // stop, whose band holds the line all along it; between the two only a
    // tack-down, in the band (a running, maybe in pieces, or a zigzag).
    let last = (i + c.applique_reach).min(objects.len() - 1);
    let (k, width, middle, stops, tack, zigzag) = (i + 1..=last).rev().find_map(|k| {
        let b = &objects[k];
        if kind(b) != "satin" {
            return None;
        }
        let stops = stops_between(st, last_record(a), first_record(b));
        let (width, middle) = satin_middle(&own_points(st, b))?;
        let band = width / 2.0 + c.applique_band;
        if stops == 0
            || share_near(&ring, &middle, band) < c.applique_share
            || share_near(&middle, &ring, band) < c.applique_share
        {
            return None;
        }
        let mut tack: Vec<Point> = Vec::new();
        let mut zigzag: Option<&Object> = None;
        for o in &objects[i + 1..k] {
            let p = own_points(st, o);
            if share_near(&p, &middle, band) < c.applique_share {
                return None;
            }
            match kind(o) {
                "running" => tack.extend(p),
                "satin" if zigzag.is_none() => zigzag = Some(o),
                _ => return None,
            }
        }
        Some((k, width, middle, stops, tack, zigzag))
    })?;
    let b = &objects[k];
    let between = &objects[i + 1..k];
    let mut tack = tack;
    // A tack-down the cover took as its link or underlay: on the line.
    let (taken, taken_ranges) = absorbed_points(st, b);
    let on_line: Vec<Point> = (taken.iter())
        .filter(|p| point_polyline(**p, &ring).0 <= c.applique_band)
        .copied()
        .collect();
    let mut tack_ranges = Vec::new();
    if on_line.len() >= 8
        && share_near(&ring, &on_line, 2.0 * c.applique_band + 1.5) >= c.applique_share
    {
        tack.extend(&on_line);
        tack_ranges = taken_ranges;
    }

    let mut s = Map::new();
    s.insert("type".into(), json!("applique"));
    s.insert("placement".into(), json!(true));
    let lengths: Vec<f64> = placed.windows(2).map(|w| dist(w[0], w[1])).collect();
    if let Some(l) = geom::median(&lengths) {
        s.insert("placementLength".into(), json!(c.len(l)));
    }
    s.insert("placementInset".into(), json!(0.0));
    s.insert("stops".into(), json!(true));
    let found_tack;
    if let Some(z) = zigzag {
        let p = own_points(st, z);
        let (w, mid) = satin_middle(&p).unwrap_or((num(z, "width").unwrap_or(1.6), p.clone()));
        let inset: Vec<f64> = mid.iter().map(|q| inward(*q, &ring)).collect();
        s.insert("tackdown".into(), json!("zigzag"));
        s.insert("tackdownWidth".into(), json!(c.len(w)));
        if let Some(sp) = num(z, "spacing") {
            s.insert("tackdownSpacing".into(), json!(sp));
        }
        s.insert("tackdownInset".into(), json!(c.len(mean(&inset).max(0.0))));
        found_tack = "zigzag";
    } else if tack.len() >= 8 {
        let inset: Vec<f64> = tack.iter().map(|q| inward(*q, &ring)).collect();
        s.insert("tackdown".into(), json!("run"));
        s.insert("tackdownInset".into(), json!(c.len(mean(&inset).max(0.0))));
        found_tack = "run";
    } else {
        s.insert("tackdown".into(), json!("none"));
        found_tack = "none";
    }
    s.insert("cover".into(), json!("satin"));
    s.insert("coverWidth".into(), json!(c.len(width)));
    if let Some(sp) = num(b, "spacing") {
        s.insert("coverSpacing".into(), json!(sp));
    }
    let offset: Vec<f64> = middle.iter().map(|q| -inward(*q, &ring)).collect();
    s.insert("coverOffset".into(), json!(c.len(mean(&offset))));
    let underlay = ["centerWalk", "contourUnderlay", "zigzagUnderlay"]
        .iter()
        .any(|k| b.stitch.get(*k) == Some(&Value::Bool(true)));
    s.insert("coverUnderlay".into(), json!(underlay));
    s.insert("pullComp".into(), json!(0.0));

    let mut o = a.clone();
    o.stitch = s;
    o.end = b.end;
    o.trim_after = b.trim_after;
    o.ties = match (a.ties.as_str(), b.ties.as_str()) {
        ("both" | "start", "both" | "end") => "both",
        ("both" | "start", _) => "start",
        (_, "both" | "end") => "end",
        _ => "none",
    }
    .to_owned();
    o.nova = Some(json!({"edited": ["stitch.pullComp"]}));
    let parts = &objects[i..=k];
    let r = &mut o.recognition;
    r.records = merged_records(parts);
    r.recognized = "applique".into();
    r.equivalent = "applique".into();
    r.confidence = parts
        .iter()
        .map(|p| p.recognition.confidence)
        .fold(1.0, f64::min);
    let mut absorbed = vec![Absorbed {
        class: LayerClass::Underlay,
        records: a.recognition.records[0],
        as_field: "stitch.placement".into(),
        confidence: None,
        extra: Map::new(),
    }];
    for p in between {
        for rr in &p.recognition.records {
            absorbed.push(Absorbed {
                class: LayerClass::Underlay,
                records: *rr,
                as_field: "stitch.tackdown".into(),
                confidence: None,
                extra: Map::new(),
            });
        }
    }
    for x in b.recognition.absorbed.iter().flatten() {
        let mut x = x.clone();
        if tack_ranges.contains(&x.records) {
            x.as_field = "stitch.tackdown".into();
        }
        absorbed.push(x);
    }
    r.absorbed = Some(absorbed);
    let mut approx: Vec<Approximation> = (b.recognition.approximations.iter())
        .filter(|x| x.code != "service.dropped" || tack_ranges.is_empty())
        .cloned()
        .collect();
    approx.push(Approximation::new(
        "applique.found",
        &format!(
            "Linea di posizionamento, {} e copertura satin larga {:.1} mm tradotte in un appliqué; fissaggio: {found_tack}",
            if stops == 1 { "una sosta" } else { "soste" },
            width
        ),
    ));
    if stops == 1 {
        approx.push(Approximation::new(
            "applique.oneStop",
            "Nell'originale una sola sosta, dopo il posizionamento: l'appliqué NSD si ferma anche dopo il fissaggio",
        ));
    }
    // The cover of the NSD appliqué goes straight across the edge, with fans
    // at the corners (no direction or corner style in AppliqueParams): how
    // far the original's passes lean from it (701: the original program starts leaning and
    // straightens halfway along a side, and mitres the corners).
    let own = own_points(st, b);
    let mut lean: Vec<f64> = (own.windows(2))
        .filter(|w| dist(w[0], w[1]) > 0.6 * width)
        .map(|w| {
            let m = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
            let n = ring.len();
            let k = (0..n)
                .min_by(|x, y| dist(ring[*x], m).total_cmp(&dist(ring[*y], m)))
                .unwrap_or(0);
            let along = geom::orientation(ring[(k + n - 1) % n], ring[(k + 1) % n]);
            90.0 - geom::orientation_diff(geom::orientation(w[0], w[1]), along)
        })
        .collect();
    lean.sort_by(f64::total_cmp);
    if let (Some(m), Some(far)) = (geom::median(&lean), lean.get(lean.len() * 9 / 10)) {
        if *far > c.direction_error {
            approx.push(Approximation::new(
                "applique.coverDirection",
                &format!(
                    "La copertura dell'originale pende dalla perpendicolare al bordo (mediana {m:.0}°, un punto su dieci oltre {far:.0}°): l'appliqué NSD cuce dritto, con gli angoli a ventaglio"
                ),
            ));
        }
    }
    r.approximations = approx;
    Some((k, o))
}

/// The two rails of an open satin, sampled.
fn rails(o: &Object) -> Option<(Vec<Point>, Vec<Point>)> {
    if o.paths.len() != 2 || o.paths.iter().any(|p| p.closed) {
        return None;
    }
    Some((
        crate::sides::sampled(&o.paths[0], 8),
        crate::sides::sampled(&o.paths[1], 8),
    ))
}

/// The two open ends of a column: the segments between the ends of its rails.
fn ends(o: &Object) -> Vec<(Point, Point)> {
    let Some((a, b)) = rails(o) else {
        return Vec::new();
    };
    let (a0, a1, b0, b1) = (a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
    if dist(a0, b0) + dist(a1, b1) <= dist(a0, b1) + dist(a1, b0) {
        vec![(a0, b0), (a1, b1)]
    } else {
        vec![(a0, b1), (a1, b0)]
    }
}

/// A cap: a narrow satin whose middle lies across the end `e` of a column,
/// about as long as the column is wide.
fn caps(cap: &Object, e: (Point, Point), c: &Cfg) -> bool {
    let Some((a, b)) = rails(cap) else {
        return false;
    };
    let wide = dist(e.0, e.1);
    let width = point_polyline(a[a.len() / 2], &b).0;
    let long = (geom::length(&a) + geom::length(&b)) / 2.0;
    let (m, n) = (a[a.len() / 2], b[b.len() / 2]);
    let middle = [(m[0] + n[0]) / 2.0, (m[1] + n[1]) / 2.0];
    let centre = [(e.0[0] + e.1[0]) / 2.0, (e.0[1] + e.1[1]) / 2.0];
    let along = geom::orientation_diff(
        geom::orientation(a[0], a[a.len() - 1]),
        geom::orientation(e.0, e.1),
    );
    width <= c.foam_cap
        && width < long / 2.0
        && (long - wide).abs() <= 0.3 * wide
        && dist(middle, centre) <= wide / 2.0
        && along <= 20.0
}

/// The objects of `found` whose group comes right after a stop: a colour
/// change, a stop, or the beginning, where the material is laid. A group right
/// after another one with foam is under the same piece of it. The serif of a
/// letter looks like a cap, and its machine never stops (M5).
fn after_a_stop(
    st: &Stitches,
    objects: &[Object],
    mut found: Vec<(usize, usize)>,
) -> Vec<(usize, usize)> {
    let mates = |j: usize| -> Vec<usize> {
        let of = |o: &Object| o.group.is_some() && o.group == objects[j].group;
        (0..objects.len())
            .filter(|&n| n == j || of(&objects[n]))
            .collect()
    };
    let first = |n: usize| objects[n].recognition.records.iter().map(|r| r.0).min();
    let mut covered: Vec<usize> = Vec::new();
    found.sort_unstable();
    loop {
        let mut more = false;
        for &(j, k) in &found {
            if covered.contains(&j) && covered.contains(&k) {
                continue;
            }
            let mut all = mates(j);
            all.extend(found.iter().filter(|f| f.0 == j).map(|f| f.1));
            let Some(&head) = all.iter().min_by_key(|&&n| first(n)) else {
                continue;
            };
            let at = first(head).unwrap_or(0);
            let before = st.records[..at].iter().rev();
            let stop = (before.map(|r| r.command))
                .find(|k| *k != Command::Jump)
                .is_none_or(|k| k != Command::Stitch);
            if stop || (head > 0 && covered.contains(&(head - 1))) {
                covered.extend(all);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    found.retain(|f| covered.contains(&f.0));
    found
}

/// Foam (7.02).
pub(crate) fn foam(st: &Stitches, objects: &mut Vec<Object>, c: &Cfg) {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (j, s) in objects.iter().enumerate() {
        if kind(s) != "satin" || num(s, "spacing").is_none_or(|x| x > c.foam_spacing) {
            continue;
        }
        let near = j.saturating_sub(3)..(j + 4).min(objects.len());
        for k in near {
            let cap = &objects[k];
            if k == j
                || kind(cap) != "satin"
                || cap.thread != s.thread
                || found.iter().any(|f| f.1 == k)
            {
                continue;
            }
            if ends(s).into_iter().any(|e| caps(cap, e, c)) {
                found.push((j, k));
            }
        }
    }
    let found = after_a_stop(st, objects, found);
    if found.is_empty() {
        return;
    }
    // The satins with a cap and the columns of their groups.
    let groups: Vec<Option<String>> = found.iter().map(|f| objects[f.0].group.clone()).collect();
    let mut gone: Vec<usize> = found.iter().map(|f| f.1).collect();
    for (n, o) in objects.iter_mut().enumerate() {
        let own = found.iter().any(|f| f.0 == n);
        let mate = o.group.is_some() && groups.contains(&o.group);
        if gone.contains(&n) || !(own || mate) || kind(o) != "satin" {
            continue;
        }
        if let Some(sp) = num(o, "spacing") {
            o.stitch
                .insert("spacing".into(), json!(step(sp * c.foam_density, 0.01)));
        }
        o.stitch.insert(
            "foam".into(),
            json!({"caps": true, "contourPasses": 1, "densityFactor": c.foam_density}),
        );
        o.recognition.equivalent = format!("{}+foam", o.recognition.equivalent);
        o.recognition.approximations.push(Approximation::new(
            "foam.found",
            &format!(
                "Satin fitto con cappucci sui capi aperti: schiuma; `spacing` è quello cucito per {}",
                c.foam_density
            ),
        ));
    }
    // The caps go into their satin.
    for (j, k) in &found {
        let cap = objects[*k].clone();
        let r = &mut objects[*j].recognition;
        r.records.extend(cap.recognition.records.iter().copied());
        r.records.sort_by_key(|x| x.0);
        let a = r.absorbed.get_or_insert_with(Vec::new);
        for rr in &cap.recognition.records {
            a.push(Absorbed {
                class: LayerClass::Underlay,
                records: *rr,
                as_field: "stitch.foam.caps".into(),
                confidence: None,
                extra: Map::new(),
            });
        }
    }
    gone.sort_unstable();
    for k in gone.into_iter().rev() {
        objects.remove(k);
    }
}
