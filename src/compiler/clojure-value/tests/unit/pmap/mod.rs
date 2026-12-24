//! Unit tests for pmap.rs and hamt.rs: array and hash maps, sets and the
//! JVM iteration order.

use super::*;
use crate::in_hash_order;

/// The keyword `:k<n>`.
fn key(n: i64) -> Value {
    Value::keyword(clojure_syntax::Name::simple(format!("k{n}")))
}

/// `{:k0 0 … :k<n-1> n-1}` in insertion order.
fn pairs(n: i64) -> Vec<(Value, Value)> {
    (0..n).map(|i| (key(i), Value::Int(i))).collect()
}

/// The keys of `map` in iteration order.
fn keys_of(map: &PMap) -> Vec<Value> {
    map.keys().cloned().collect()
}

#[test]
fn small_maps_keep_insertion_order_up_to_the_limit() {
    let map = PMap::from_pairs(pairs(ARRAY_MAP_MAX as i64));
    assert!(!map.is_hashed());
    let expected: Vec<_> = pairs(ARRAY_MAP_MAX as i64)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys_of(&map), expected);
}

#[test]
fn assoc_past_the_limit_makes_a_hash_map_in_hash_order() {
    let map = PMap::from_pairs(pairs(8)).assoc(key(8), Value::Int(8));
    assert!(map.is_hashed());
    assert_eq!(map.len(), 9);
    let expected = in_hash_order(pairs(9).into_iter().map(|(k, _)| k).collect());
    assert_eq!(keys_of(&map), expected);
    assert_eq!(PMap::from_pairs(pairs(9)).to_vec(), map.to_vec());
}

#[test]
fn an_existing_key_keeps_its_place_and_the_later_value() {
    let map = PMap::from_pairs(pairs(3)).assoc(key(0), Value::Nil);
    assert_eq!(keys_of(&map), vec![key(0), key(1), key(2)]);
    assert_eq!(map.get(&key(0)), Some(&Value::Nil));
    let array = PMap::array(vec![(key(1), Value::Int(1)), (key(1), Value::Int(2))]);
    assert_eq!(array.len(), 1);
    assert_eq!(array.get(&key(1)), Some(&Value::Int(2)));
}

#[test]
fn dissoc_keeps_the_representation() {
    let hashed = PMap::hashed(pairs(3)).dissoc(&key(1));
    assert!(hashed.is_hashed());
    assert_eq!(hashed.len(), 2);
    assert!(!hashed.contains_key(&key(1)));
    let array = PMap::from_pairs(pairs(3)).dissoc(&key(1));
    assert!(!array.is_hashed());
    assert_eq!(keys_of(&array), vec![key(0), key(2)]);
    assert!(hashed.dissoc(&key(7)).ptr_eq(&hashed));
}

#[test]
fn large_maps_find_every_key_and_empty_out() {
    let mut map = PMap::hashed(pairs(2000));
    assert_eq!(map.len(), 2000);
    for (k, v) in pairs(2000) {
        assert_eq!(map.get(&k), Some(&v));
    }
    assert_eq!(map.iter().count(), 2000);
    for (k, _) in pairs(2000) {
        map = map.dissoc(&k);
    }
    assert!(map.is_empty());
    assert_eq!(map.iter().next(), None);
}

#[test]
fn colliding_keys_share_a_node_in_insertion_order() {
    // "Aa" and "BB" share their String.hashCode, so their hasheq too.
    let (aa, bb) = (Value::str("Aa"), Value::str("BB"));
    assert_eq!(crate::hasheq(&aa), crate::hasheq(&bb));
    let map = PMap::hashed(vec![
        (aa.clone(), Value::Int(1)),
        (bb.clone(), Value::Int(2)),
    ]);
    assert_eq!(keys_of(&map), vec![aa.clone(), bb.clone()]);
    assert_eq!(map.get(&bb), Some(&Value::Int(2)));
    let without = map.dissoc(&aa);
    assert_eq!(keys_of(&without), vec![bb.clone()]);
    assert_eq!(without.dissoc(&bb).len(), 0);
}

#[test]
fn nil_key_iterates_first() {
    let map = PMap::hashed(vec![(key(1), Value::Int(1)), (Value::Nil, Value::Int(0))]);
    assert_eq!(map.first(), Some((&Value::Nil, &Value::Int(0))));
    assert_eq!(map.entry(&Value::Nil), Some((&Value::Nil, &Value::Int(0))));
    assert_eq!(map.dissoc(&Value::Nil).len(), 1);
}

#[test]
fn empty_like_keeps_the_kind() {
    assert!(PMap::hashed(pairs(2)).empty_like().is_hashed());
    assert!(!PMap::from_pairs(pairs(2)).empty_like().is_hashed());
}

#[test]
fn sets_iterate_in_hash_order_without_duplicates() {
    let items: Vec<Value> = (0..40)
        .chain(0..5)
        .map(Value::Int)
        .chain([Value::Nil])
        .collect();
    let set = PSet::from(items.clone());
    assert_eq!(set.len(), 41);
    let mut distinct = items;
    distinct.truncate(40);
    distinct.push(Value::Nil);
    assert_eq!(set.to_vec(), in_hash_order(distinct));
    assert_eq!(set.first(), Some(&Value::Nil));
}

#[test]
fn set_members_are_found_inserted_and_removed() {
    let set: PSet = (0..3).map(Value::Int).collect();
    assert!(set.contains(&Value::Int(2)));
    assert_eq!(set.get(&Value::Int(1)), Some(&Value::Int(1)));
    assert!(set.insert(Value::Int(1)).ptr_eq(&set));
    assert_eq!(set.insert(Value::Int(9)).len(), 4);
    assert_eq!(set.remove(&Value::Int(0)).len(), 2);
    assert!(PSet::new().is_empty());
    assert_eq!(PSet::new().identity(), (0, 0));
}

#[test]
fn a_third_colliding_key_joins_and_an_absent_one_is_ignored() {
    // "Aa", "BB" and "C#" share their String.hashCode.
    let [aa, bb, cc] = ["Aa", "BB", "C#"].map(Value::str);
    let two = PMap::hashed(vec![
        (aa.clone(), Value::Int(1)),
        (bb.clone(), Value::Int(2)),
    ]);
    assert!(two.dissoc(&cc).ptr_eq(&two));
    let three = two
        .assoc(cc.clone(), Value::Int(3))
        .assoc(aa.clone(), Value::Int(4));
    assert_eq!(three.len(), 3);
    assert_eq!(keys_of(&three), vec![aa.clone(), bb, cc]);
    assert_eq!(three.get(&aa), Some(&Value::Int(4)));
}

/// An integer whose hash shares the lowest five bits of `hash` but differs.
fn same_slot_as(hash: i32) -> Value {
    (0..)
        .map(Value::Int)
        .find(|v| {
            let other = crate::hasheq(v);
            other != hash && (other ^ hash) & 0x1f == 0
        })
        .expect("some integer shares the slot")
}

#[test]
fn a_key_reaching_a_collision_node_with_another_hash_splits_it() {
    let (aa, bb) = (Value::str("Aa"), Value::str("BB"));
    let other = same_slot_as(crate::hasheq(&aa));
    let map = PMap::hashed(vec![
        (aa.clone(), Value::Int(1)),
        (bb.clone(), Value::Int(2)),
    ])
    .assoc(other.clone(), Value::Int(3));
    assert_eq!(map.len(), 3);
    for (k, v) in [(aa, 1), (bb, 2), (other.clone(), 3)] {
        assert_eq!(map.get(&k), Some(&Value::Int(v)));
    }
    assert_eq!(map.dissoc(&other).len(), 2);
}

#[test]
fn dissoc_of_an_absent_key_returns_the_same_trie() {
    let map = PMap::hashed(pairs(20));
    assert!(map.dissoc(&key(99)).ptr_eq(&map));
    assert!(map.dissoc(&Value::Nil).ptr_eq(&map));
    let other = same_slot_as(crate::hasheq(&key(0)));
    let single = PMap::hashed(pairs(1));
    assert!(single.dissoc(&other).ptr_eq(&single));
    assert!(PMap::hashed(Vec::new()).dissoc(&key(0)).is_empty());
}

#[test]
fn assoc_into_a_hash_map_replaces_and_adds() {
    let map = PMap::hashed(pairs(2))
        .assoc(key(0), Value::Nil)
        .assoc(key(5), Value::Int(5));
    assert!(map.is_hashed());
    assert_eq!(map.get(&key(0)), Some(&Value::Nil));
    assert_eq!(map.values().filter(|v| **v == Value::Nil).count(), 1);
    let collected: PMap = pairs(3).into_iter().collect();
    assert_eq!(collected.to_vec(), pairs(3));
}

#[test]
fn identity_compares_representation_and_allocation() {
    let array = PMap::from_pairs(pairs(2));
    let hashed = PMap::hashed(pairs(2));
    assert!(array.ptr_eq(&array.clone()));
    assert!(hashed.ptr_eq(&hashed.clone()));
    assert!(!array.ptr_eq(&hashed));
    assert!(!hashed.ptr_eq(&hashed.assoc(Value::Nil, Value::Nil)));
    assert!(!hashed
        .assoc(Value::Nil, Value::Int(1))
        .ptr_eq(&hashed.assoc(Value::Nil, Value::Int(1))));
    assert!(PMap::default().is_empty());
}

#[test]
fn identity_hashed_keys_are_distinct_per_allocation() {
    let cell = || {
        Value::Atom(std::rc::Rc::new(crate::AtomCell::new(
            crate::CellKind::Atom,
            Value::Int(0),
            Value::Nil,
        )))
    };
    let (a, b) = (cell(), cell());
    let map = PMap::hashed(vec![(a.clone(), Value::Int(1)), (b.clone(), Value::Int(2))]);
    assert_eq!(map.len(), 2);
    assert_eq!(map.get(&a), Some(&Value::Int(1)));
    assert_eq!(crate::hasheq(&a), crate::hasheq(&a.clone()));
}

#[test]
fn debug_shows_the_entries_in_iteration_order() {
    let map = PMap::from_pairs(vec![(Value::Int(1), Value::Int(2))]);
    let (one, two) = (Value::Int(1), Value::Int(2));
    assert_eq!(format!("{map:?}"), format!("{{{one:?}: {two:?}}}"));
    let set = PSet::from(vec![Value::Int(1)]);
    assert_eq!(format!("{set:?}"), format!("{{{one:?}}}"));
    let items = set.iter();
    assert_eq!(items.clone().count(), items.count());
}
