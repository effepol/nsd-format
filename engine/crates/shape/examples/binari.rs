//! Writes the rails and direction lines of the satin columns of a DST:
//! `binari disegno.dst
//! out.json`. For the boards of M3B.

use nsd_rec_classify::covers::{covers, Kind};
use nsd_rec_model::{to_json_bytes, Config};
use nsd_rec_shape::columns::columns;
use nsd_rec_shape::fit::fit_satin;
use nsd_rec_shape::fit_config;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::default();
    let bytes = std::fs::read(&args[0]).expect("DST leggibile");
    let st = nsd_rec_read_dst::read_dst(&bytes, "disegno.dst", &cfg.read).expect("DST valido");
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let fc = fit_config(&cfg.shape);
    let mut out = Vec::new();
    for c in covers(&st, &rg, &cfg).covers {
        if c.kind == Kind::Fill {
            continue;
        }
        for k in columns(&st, &c.records, cfg.coverage.direction_break, &cfg.columns) {
            if k.underlay {
                continue;
            }
            let (a, b) = k.rails();
            let f = fit_satin(&a, &b, &fc);
            let rungs: Vec<_> = f.rungs.iter().map(|&i| [f.a[i], f.b[i]]).collect();
            out.push(json!({
                "cover": c.id, "region": c.region, "pieces": k.pieces,
                "passes": k.passes.len(), "a": a, "b": b, "paths": f.paths,
                "rungs": rungs, "mean": f.mean, "max": f.max, "closed": f.closed,
            }));
        }
    }
    std::fs::write(&args[1], to_json_bytes(&out)).expect("file scritto");
}
