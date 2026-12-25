//! Unit tests for pvec.rs: the trie and tail across level boundaries.

use super::*;

/// The integers `0..n` as values.
fn ints(n: i64) -> Vec<Value> {
    (0..n).map(Value::Int).collect()
}

/// The vector of `0..n` built by `push`.
fn pushed(n: i64) -> PVec {
    ints(n).into_iter().fold(PVec::new(), |v, x| v.push(x))
}

/// Sizes around the tail, the first trie level and the second.
const BOUNDARIES: [i64; 9] = [0, 1, 31, 32, 33, 64, 1056, 1057, 33_825];

#[test]
fn push_keeps_every_value_at_its_index() {
    for n in BOUNDARIES {
        let v = pushed(n);
        assert_eq!(v.len(), n as usize);
        assert_eq!(v.to_vec(), ints(n), "n = {n}");
        assert_eq!(v.get(n as usize), None);
    }
}

#[test]
fn building_from_a_vec_equals_pushing() {
    for n in BOUNDARIES {
        let built = PVec::from(ints(n));
        assert_eq!(built, pushed(n), "n = {n}");
        assert_eq!(built.to_vec(), ints(n));
        assert_eq!(
            built.push(Value::Nil).to_vec(),
            pushed(n).push(Value::Nil).to_vec()
        );
    }
}

#[test]
fn set_replaces_one_value_and_leaves_the_original() {
    let original = pushed(1057);
    for index in [0, 31, 32, 1023, 1024, 1056] {
        let changed = original.set(index, Value::Nil).expect("in range");
        assert_eq!(changed.get(index), Some(&Value::Nil));
        assert_eq!(original.get(index), Some(&Value::Int(index as i64)));
        assert_eq!(changed.len(), original.len());
    }
    assert!(original.set(1057, Value::Nil).is_none());
}

#[test]
fn pop_walks_back_through_every_boundary() {
    let mut v = pushed(1057);
    for n in (0..1057).rev() {
        v = v.pop().expect("not empty");
        assert_eq!(v.len(), n);
        assert_eq!(
            v.last(),
            n.checked_sub(1).map(|i| Value::Int(i as i64)).as_ref()
        );
    }
    assert!(v.pop().is_none());
    assert_eq!(v, PVec::new());
}

#[test]
fn pop_then_push_reuses_the_lowered_root() {
    let v = pushed(1057)
        .pop()
        .expect("not empty")
        .pop()
        .expect("not empty");
    assert_eq!(
        v.push(Value::Int(1055)).push(Value::Int(1056)).to_vec(),
        ints(1057)
    );
}

#[test]
fn iteration_runs_both_ways_and_clones() {
    let v = pushed(70);
    let backwards: Vec<_> = v.iter().rev().cloned().collect();
    assert_eq!(backwards, ints(70).into_iter().rev().collect::<Vec<_>>());
    let iter = v.iter().skip(40);
    assert_eq!(iter.clone().count(), 30);
    assert_eq!(iter.clone().next(), Some(&Value::Int(40)));
    assert_eq!(v.first(), Some(&Value::Int(0)));
    assert_eq!(PVec::new().first(), None);
}

#[test]
fn clones_share_storage_and_updates_do_not() {
    let v = pushed(40);
    let clone = v.clone();
    assert!(v.ptr_eq(&clone));
    assert_eq!(v.identity(), clone.identity());
    let pushed_once = v.push(Value::Nil);
    assert!(!v.ptr_eq(&pushed_once));
    assert_ne!(v.identity(), pushed_once.identity());
    assert_ne!(v, pushed_once);
}

#[test]
#[should_panic(expected = "PVec")]
fn indexing_past_the_end_panics() {
    let v = pushed(3);
    let _ = &v[3];
}

#[test]
fn pop_lowers_a_three_level_trie() {
    // 33 824 values fill two levels below the root; one more adds a third.
    let mut v = pushed(33_825);
    for n in (32_700..33_825).rev() {
        v = v.pop().expect("not empty");
        assert_eq!(v.len(), n);
        assert_eq!(v.last(), Some(&Value::Int(n as i64 - 1)));
    }
    assert_eq!(v.to_vec(), ints(32_700));
}

#[test]
fn debug_and_default_show_the_values() {
    let (zero, one) = (Value::Int(0), Value::Int(1));
    assert_eq!(
        format!("{:?}", PVec::from(ints(2))),
        format!("[{zero:?}, {one:?}]")
    );
    assert!(PVec::default().is_empty());
}
