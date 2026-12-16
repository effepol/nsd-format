//! Strokes of a polyline read from standard input (`x y` per line), for the
//! boards.
use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let path: Vec<[f64; 2]> = (s.lines())
        .map(|l| {
            let mut v = l.split_whitespace().map(|x| x.parse().unwrap());
            [v.next().unwrap(), v.next().unwrap()]
        })
        .collect();
    for p in nsd_rec_shape::strokes::parts(&path, &nsd_rec_model::Config::default().strokes)
        .unwrap_or_default()
    {
        println!("{p:?}");
    }
}
