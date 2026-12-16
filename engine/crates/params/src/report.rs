//! What was lost or decided on the way, object by object (CONTRATTO.md
//! §2.7), and the corners of a satin (§2.5, D11).

use std::collections::BTreeMap;

use nsd_rec_model::{Approximation, ClassifiedLayer, LayerClass, Point, Shape, ShapeKind, SubPath};
use nsd_rec_shape::geom::{self, dist};
use serde_json::Value;

use crate::sides::sampled;

/// Service stitches that became no parameter.
pub const SERVICE_DROPPED: &str = "service.dropped";
/// An underlay under more than one cover or column, given to each.
pub const MULTI_COVER: &str = "underlay.multiCover";
/// A variety that was not recognised: no parameter says it (D9).
pub const VARIETY_GENERIC: &str = "variety.generic";
/// A corner put where it was drawn, beyond the rounding (D11).
pub const CORNER_RECONSTRUCTED: &str = "corner.reconstructed";
/// A corner whose style is not clear: `cornerStyle` is not written.
pub const CORNER_STYLE_UNKNOWN: &str = "corner.styleUnknown";

/// A turn from which a corner is sharp, degrees (as the editor, **[D]**).
const SHARP: f64 = 30.0;

/// The paths as the file keeps them: a restart from `shapes.json` sees the
/// same.
pub fn kept(paths: &[SubPath]) -> Vec<SubPath> {
    let r6 = |p: Point| p.map(|v| (v * 1e6).round() / 1e6);
    let mut out = paths.to_vec();
    for n in out.iter_mut().flat_map(|p| &mut p.nodes) {
        (n.p, n.i, n.o) = (r6(n.p), n.i.map(r6), n.o.map(r6));
    }
    out
}

fn unit(a: Point, b: Point) -> Option<Point> {
    let l = dist(a, b);
    (l > 1e-6).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
}

/// Signed turn of `path` at node `i`, degrees; 0 at the ends of an open one.
/// Nodes in the same place count as one.
fn turn(path: &SubPath, i: usize) -> f64 {
    let n = path.nodes.len();
    let here = path.nodes[i].p;
    let step = |k: usize, on: bool| match (on, path.closed) {
        (true, true) => Some((k + 1) % n),
        (true, false) => (k + 1 < n).then_some(k + 1),
        (false, true) => Some((k + n - 1) % n),
        (false, false) => k.checked_sub(1),
    };
    // The direction of the piece that comes to the node, or leaves it.
    let way = |on: bool| -> Option<Point> {
        let mut k = i;
        for _ in 0..n {
            let j = step(k, on)?;
            let (near, far) = (&path.nodes[k], &path.nodes[j]);
            let (h, g) = if on { (near.o, far.i) } else { (near.i, far.o) };
            if let Some(u) = [h, g, Some(far.p)]
                .iter()
                .flatten()
                .find_map(|p| unit(here, *p))
            {
                return Some(u);
            }
            k = j;
        }
        None
    };
    let (Some(a), Some(b)) = (way(false), way(true)) else {
        return 0.0;
    };
    let a = [-a[0], -a[1]];
    libm::atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]).to_degrees()
}

/// The style of the corners of a satin that is one column: the stitches go
/// around them, so a direction line joins the inner vertex to the outer one
/// (`normal`, **[D]**). `None` where the two edges turn together but no line
/// joins the two vertices. The other styles cut the column in two or make
/// its arms overlap: they are in the group.
pub fn corner_style(paths: &[SubPath]) -> Option<&'static str> {
    let [a, b] = paths else {
        return Some("normal");
    };
    if a.nodes.len() != b.nodes.len() {
        return Some("normal");
    }
    let turns = |p: &SubPath| -> Vec<f64> { (0..p.nodes.len()).map(|i| turn(p, i)).collect() };
    let (ta, tb) = (turns(a), turns(b));
    let sharp = |t: f64| t.abs() >= SHARP;
    let joined = |i: usize| sharp(ta[i]) && sharp(tb[i]) && (ta[i] > 0.0) == (tb[i] > 0.0);
    let n = ta.len();
    for i in (0..n).filter(|&i| sharp(ta[i]) && !joined(i)) {
        let width = dist(a.nodes[i].p, b.nodes[i].p);
        let same = |j: &usize| {
            let same = |p: &SubPath, k: usize, l: usize| dist(p.nodes[k].p, p.nodes[l].p) < 1e-6;
            // Either vertex may be repeated: one of its lines is enough.
            let met = (0..n).any(|k| joined(k) && (same(a, k, i) || same(b, k, *j)));
            sharp(tb[*j])
                && (ta[i] > 0.0) == (tb[*j] > 0.0)
                && dist(a.nodes[i].p, b.nodes[*j].p) <= 2.0 * width
                && !met
        };
        if (0..n).any(|j| same(&j)) {
            return None;
        }
    }
    Some("normal")
}

/// The corners of `paths` that lie beyond the stitches: how many are more
/// than `far` from the nearest of `needles`, and the farthest, mm.
pub fn rebuilt(paths: &[SubPath], needles: &[Point], far: f64) -> Option<Approximation> {
    let mut found: Vec<(Point, f64)> = Vec::new();
    for p in paths {
        for i in 0..p.nodes.len() {
            let at = p.nodes[i].p;
            if turn(p, i).abs() < SHARP || found.iter().any(|f| f.0 == at) {
                continue;
            }
            let off = needles.iter().map(|q| dist(*q, at));
            found.push((at, off.fold(f64::INFINITY, f64::min)));
        }
    }
    found.retain(|f| f.1.is_finite() && f.1 > far);
    let most = found.iter().map(|f| f.1).fold(0.0, f64::max);
    (!found.is_empty()).then(|| {
        let mut a = Approximation::new(
            CORNER_RECONSTRUCTED,
            &format!(
                "Spigoli ricostruiti dove si incontrano i bordi: {}, al massimo a {most:.2} mm \
                 dal punto più vicino dell'originale",
                found.len()
            ),
        );
        let most = (most * 100.0).round() / 100.0;
        a.extra.insert("corners".into(), found.len().into());
        a.extra.insert("most".into(), most.into());
        a
    })
}

/// The stitches of the links among `absorbed`: the editor makes its own.
pub fn dropped(absorbed: &[&ClassifiedLayer]) -> Option<Approximation> {
    let links = absorbed.iter().filter(|l| l.class == LayerClass::Link);
    let records: usize = links.map(|l| l.records.1 - l.records.0 + 1).sum();
    (records > 0).then(|| {
        let mut a = Approximation::new(
            SERVICE_DROPPED,
            &format!(
                "Punti di collegamento non tradotti, il programma fa i suoi passaggi: \
                 {records} record"
            ),
        );
        a.extra.insert("records".into(), records.into());
        a
    })
}

/// The satin of a split column: its rows are cut in equal pieces. Where the
/// original cuts them elsewhere, by more than `beside`, its variety is lost.
pub fn split_variety(pts: &[Point], beside: f64) -> Option<Approximation> {
    let mut off: Vec<f64> = Vec::new();
    for c in geom::crossings(pts).iter().filter(|c| c.last > c.first + 1) {
        let (a, b) = (pts[c.first], pts[c.last]);
        let n = (c.last - c.first) as f64;
        for k in 1..c.last - c.first {
            let t = k as f64 / n;
            let even = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            off.push(dist(pts[c.first + k], even));
        }
    }
    off.sort_by(f64::total_cmp);
    let far = *off.get(off.len() * 4 / 5)?;
    (far > beside).then(|| {
        Approximation::new(
            VARIETY_GENERIC,
            &format!(
                "Varietà del satin spezzato non riconosciuta: righe divise in parti uguali, \
                 l'originale se ne scosta fino a {far:.1} mm"
            ),
        )
    })
}

/// For every shape, under how many covers or columns the most shared of its
/// underlays runs, itself counted.
pub fn shared_underlay(
    layers: &BTreeMap<&str, &ClassifiedLayer>,
    shapes: &[Shape],
    needles: impl Fn(&ClassifiedLayer) -> Vec<Point>,
) -> Vec<usize> {
    const ENOUGH: usize = 3;
    const PER_PIECE: usize = 8;
    let cover = |s: &Shape| {
        let l = s.cover.first().and_then(|id| layers.get(id.as_str()))?;
        l.extra.get("cover").cloned()
    };
    let covers: Vec<Option<Value>> = shapes.iter().map(cover).collect();
    let rings: Vec<Vec<Vec<Point>>> = (shapes.iter())
        .map(|s| {
            let paths = kept(s.paths.as_deref().unwrap_or_default());
            let all = paths.iter().filter(|p| p.nodes.len() > 1);
            let mut r: Vec<Vec<Point>> = all.map(|p| sampled(p, PER_PIECE)).collect();
            if let (ShapeKind::Satin, [a, b], Some([p, _])) =
                (s.kind, &mut r[..], s.paths.as_deref())
            {
                if !p.closed {
                    b.reverse();
                    let mut ring = std::mem::take(a);
                    ring.append(b);
                    r = vec![ring];
                }
            }
            r
        })
        .collect();
    let mut out = vec![1; shapes.len()];
    for l in layers.values().filter(|l| l.class == LayerClass::Underlay) {
        let Some(u) = l.underlay.as_ref() else {
            continue;
        };
        let also = u.get("alsoOf").and_then(Value::as_array);
        let named = (u.get("of").into_iter().chain(also.into_iter().flatten()))
            .filter_map(Value::as_str)
            .filter_map(|id| layers.get(id)?.extra.get("cover").cloned());
        let named: Vec<Value> = named.collect();
        let pts = needles(l);
        let held = |k: &usize| {
            let inside = |p: &&Point| rings[*k].iter().filter(|r| geom::inside(**p, r)).count() % 2;
            covers[*k].as_ref().is_some_and(|c| named.contains(c))
                && pts.iter().filter(|p| inside(p) == 1).count() >= ENOUGH
        };
        let over: Vec<usize> = (0..shapes.len()).filter(held).collect();
        for &k in &over {
            out[k] = out[k].max(over.len());
        }
    }
    out
}

/// The report of an underlay under `n` covers or columns.
pub fn multi_cover(n: usize) -> Approximation {
    Approximation::new(
        MULTI_COVER,
        &format!("Un sottopunto corre sotto {n} forme: è acceso in ognuna"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsd_rec_model::Node;

    fn path(p: &[Point]) -> SubPath {
        SubPath {
            closed: false,
            nodes: p.iter().map(|p| Node::at(*p)).collect(),
            extra: serde_json::Map::new(),
        }
    }

    /// An L: with the line from vertex to vertex its corner is normal, with
    /// the inner one repeated too; with the two vertices on two lines it is
    /// not known.
    #[test]
    fn corners_of_an_l() {
        let (o, i) = ([0.0, 0.0], [4.0, 4.0]);
        let outer = [[0.0, 40.0], o, [40.0, 0.0]];
        let inner = [[4.0, 40.0], i, [40.0, 4.0]];
        assert_eq!(corner_style(&[path(&outer), path(&inner)]), Some("normal"));
        let five = [[0.0, 40.0], [0.0, 4.0], o, [4.0, 0.0], [40.0, 0.0]];
        let inside = [[4.0, 40.0], i, i, i, [40.0, 4.0]];
        assert_eq!(corner_style(&[path(&five), path(&inside)]), Some("normal"));
        let four = [[0.0, 40.0], o, [4.0, 0.0], [40.0, 0.0]];
        let apart = [[4.0, 40.0], [4.0, 6.0], i, [40.0, 4.0]];
        assert_eq!(corner_style(&[path(&four), path(&apart)]), None);
    }

    #[test]
    fn a_corner_beyond_the_stitches() {
        let l = path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
        let near = [[0.0, 0.0], [9.5, 0.0], [10.0, 0.5], [10.0, 10.0]];
        let a = rebuilt(std::slice::from_ref(&l), &near, 0.2).unwrap();
        assert_eq!(
            (&a.extra["corners"], &a.extra["most"]),
            (&1.into(), &0.5.into())
        );
        assert_eq!(rebuilt(&[l], &[[10.0, 0.1]], 0.2), None);
    }
}
