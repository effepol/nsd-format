//! Writes covers and service of a DST: `coperture disegno.dst covers.json`.
//! For the boards of M3B.

use std::time::Instant;

use nsd_rec_model::{to_json_bytes, Config};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::default();
    let bytes = std::fs::read(&args[0]).expect("DST leggibile");
    let st = nsd_rec_read_dst::read_dst(&bytes, "disegno.dst", &cfg.read).expect("DST valido");
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let t = Instant::now();
    let out = nsd_rec_classify::covers::covers(&st, &rg, &cfg);
    eprintln!("{} coperture, {:?}", out.covers.len(), t.elapsed());
    if let Some(path) = args.get(1) {
        std::fs::write(path, to_json_bytes(&out)).expect("file scritto");
    }
}
