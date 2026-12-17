//! Writes the clean outlines of a DST: `contorni disegno.dst out.json`. For
//! the boards of M3B.

use nsd_rec_classify::covers::{covers, Kind};
use nsd_rec_model::{to_json_bytes, Config};
use nsd_rec_shape::outline::region_outlines;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::default();
    let bytes = std::fs::read(&args[0]).expect("DST leggibile");
    let st = nsd_rec_read_dst::read_dst(&bytes, "disegno.dst", &cfg.read).expect("DST valido");
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let cv = covers(&st, &rg, &cfg);
    let mut out = Vec::new();
    for r in rg
        .blocks
        .iter()
        .flat_map(|b| &b.runs)
        .flat_map(|r| &r.regions)
    {
        let fill = cv
            .covers
            .iter()
            .any(|c| c.region == r.id && c.kind == Kind::Fill);
        for o in region_outlines(&st, r, fill, &cfg.outline) {
            out.push(json!({ "region": r.id, "path": o.path, "corners": o.corners }));
        }
    }
    std::fs::write(&args[1], to_json_bytes(&out)).expect("file scritto");
}
