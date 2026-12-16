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
    match nsd_rec_shape::strokes::strokes(&path) {
        None => println!("none"),
        Some(all) => {
            for s in all {
                println!(
                    "{} points, {:.1} mm, closed {}, x{}, sharp {}, sewn {}, from {:.1?} to {:.1?}",
                    s.line.len(),
                    nsd_rec_shape::geom::length(&s.line),
                    s.closed,
                    s.repeats,
                    s.sharp,
                    s.points.len(),
                    s.line[0],
                    s.line[s.line.len() - 1]
                );
            }
        }
    }
}
