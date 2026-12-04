//! G.5 (reading): 10,000 random files of 0 to 4,096 bytes never make the
//! reader panic. Every result is `Ok` with warnings or a `ReadError`; every
//! `Ok` is deterministic and valid against the schema.

mod common;

use nsd_rec_model::{to_json_bytes, ReadConfig};
use nsd_rec_read_dst::read_dst;
use proptest::prelude::*;

fn any_file() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        // Random bytes.
        proptest::collection::vec(any::<u8>(), 0..=4096),
        // Random bytes after something that looks like a header.
        proptest::collection::vec(any::<u8>(), 0..=4093).prop_map(|mut tail| {
            let mut file = b"LA:".to_vec();
            file.append(&mut tail);
            file
        }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 10_000, ..ProptestConfig::default() })]

    #[test]
    fn g5_random_files_never_panic(bytes in any_file()) {
        let cfg = ReadConfig::default();
        match read_dst(&bytes, "casuale.dst", &cfg) {
            Ok(s) => {
                let a = to_json_bytes(&s);
                let b = to_json_bytes(&read_dst(&bytes, "casuale.dst", &cfg).unwrap());
                prop_assert_eq!(&a, &b);
                prop_assert_eq!(s.source.bytes, bytes.len() as u64);
            }
            Err(_) => {}
        }
    }
}

/// G.3 on a sample of the random files (the schema check is slow for 10,000).
#[test]
fn g3_random_outputs_are_valid() {
    let mut rng = common::Lcg(5);
    for n in 0..200 {
        let len = (rng.next() % 4097) as usize;
        let mut bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        if n % 2 == 0 && bytes.len() >= 3 {
            bytes[..3].copy_from_slice(b"LA:");
        }
        if let Ok(s) = read_dst(&bytes, "casuale.dst", &ReadConfig::default()) {
            let out = to_json_bytes(&s);
            common::assert_schema_valid(&out);
            common::assert_w7(&out);
        }
    }
}
