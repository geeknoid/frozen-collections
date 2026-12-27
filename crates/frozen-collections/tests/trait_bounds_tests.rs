//! Compile-time trait bound assertions (`Send`, `Sync`, `Unpin`, and dyn compatibility).

use core::cell::Cell;
use core::marker::PhantomData;
use frozen_collections::{
    FzHashMap, FzHashSet, FzOrderedMap, FzOrderedSet, FzScalarMap, FzScalarSet, FzStringMap, FzStringSet, MapQuery, SetQuery,
};

const fn assert_send_sync_unpin<T: Send + Sync + Unpin>() {}

fn assert_map_query_dyn<Q: ?Sized, V>(_: &dyn MapQuery<Q, V>) {}
fn assert_set_query_dyn<Q: ?Sized>(_: &dyn SetQuery<Q>) {}

#[test]
fn public_types_are_send_sync_unpin() {
    assert_send_sync_unpin::<FzHashMap<i32, String>>();
    assert_send_sync_unpin::<FzOrderedMap<i32, String>>();
    assert_send_sync_unpin::<FzScalarMap<i32, String>>();
    assert_send_sync_unpin::<FzStringMap<Box<str>, i32>>();
    assert_send_sync_unpin::<FzStringMap<&'static str, i32>>();

    assert_send_sync_unpin::<FzHashSet<i32>>();
    assert_send_sync_unpin::<FzOrderedSet<i32>>();
    assert_send_sync_unpin::<FzScalarSet<i32>>();
    assert_send_sync_unpin::<FzStringSet<Box<str>>>();
    assert_send_sync_unpin::<FzStringSet<&'static str>>();
}

#[test]
fn mutable_iterators_can_be_sent_without_sync_keys() {
    #[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
    struct NotSync(i32, PhantomData<Cell<()>>);

    const fn assert_send<T: Send>(_: &T) {}

    let entries = || (0..5).map(|i| (NotSync(i, PhantomData), i)).collect::<Vec<_>>();

    let mut map = FzOrderedMap::new(entries());
    assert_send(&map.iter_mut());
    assert_send(&map.values_mut());

    let mut map = FzHashMap::new(entries());
    assert_send(&map.iter_mut());
    assert_send(&map.values_mut());
}

#[test]
fn query_traits_are_dyn_compatible() {
    let m = FzStringMap::<Box<str>, i32>::from([("a", 1)]);
    assert_map_query_dyn::<&str, i32>(&m);

    let s = FzStringSet::<Box<str>>::from(["a"]);
    assert_set_query_dyn::<&str>(&s);
}
