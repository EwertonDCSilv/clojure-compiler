//! Unit tests for shard.rs: parsing and a stable, complete partition.

use super::*;

#[test]
fn parse_accepts_k_of_n() {
    assert_eq!(Shard::parse("0/1"), Ok(Shard { index: 0, count: 1 }));
    assert_eq!(
        Shard::parse("11/12"),
        Ok(Shard {
            index: 11,
            count: 12
        })
    );
}

#[test]
fn parse_rejects_malformed_and_out_of_range_values() {
    for value in [
        "", "3", "1/", "/4", "a/4", "4/4", "5/4", "0/0", "-1/4", "1/2/3",
    ] {
        let error = Shard::parse(value).unwrap_err();
        assert!(error.contains("invalid --shard value"), "{value}: {error}");
    }
}

#[test]
fn every_id_is_in_exactly_one_shard() {
    let ids: Vec<String> = (0..500).map(|n| format!("b.case_{n}")).collect();
    for count in [1, 2, 5, 12] {
        for id in &ids {
            let owners = (0..count)
                .filter(|index| {
                    Shard {
                        index: *index,
                        count,
                    }
                    .contains(id)
                })
                .count();
            assert_eq!(owners, 1, "{id} in {count} shards");
        }
    }
}

#[test]
fn shards_are_stable_and_balanced() {
    // FNV-1a of "" is the offset basis: a fixed value pins the function.
    assert_eq!(fnv1a(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a("a"), 0xaf63_dc4c_8601_ec8c);
    let ids: Vec<String> = (0..1200)
        .map(|n| format!("c.clojure_core.case_{n}"))
        .collect();
    for index in 0..12 {
        let shard = Shard { index, count: 12 };
        let size = ids.iter().filter(|id| shard.contains(id)).count();
        assert!((60..=140).contains(&size), "shard {index} has {size} cases");
    }
}
