//! Writes the regions of a DST: `regioni disegno.dst regions.json`. For the
//! boards of M3B; the chain takes them over with step 3.

use std::time::Instant;

use nsd_rec_model::{to_json_bytes, Config};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::default();
    let bytes = std::fs::read(&args[0]).expect("DST leggibile");
    let st = nsd_rec_read_dst::read_dst(&bytes, "disegno.dst", &cfg.read).expect("DST valido");
    let t = Instant::now();
    let r = nsd_rec_segment::regions(&st, &cfg.coverage);
    let regions: usize = r
        .blocks
        .iter()
        .flat_map(|b| &b.runs)
        .map(|r| r.regions.len())
        .sum();
    eprintln!(
        "{} record, {regions} regioni, {:?}",
        st.records.len(),
        t.elapsed()
    );
    if let Some(out) = args.get(1) {
        std::fs::write(out, to_json_bytes(&r)).expect("file scritto");
    }
}
