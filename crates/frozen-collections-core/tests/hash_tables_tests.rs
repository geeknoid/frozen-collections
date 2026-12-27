//! Tests for hash tables.

#[cfg(any(feature = "emit", feature = "macros"))]
mod hash_table_slot {
    use frozen_collections_core::hash_tables::HashTableSlot;
    use frozen_collections_core::traits::LargeCollection;
    use quote::ToTokens;

    #[test]
    fn test_to_tokens() {
        let slot: HashTableSlot<LargeCollection> = HashTableSlot::new(1, 3);
        let tokens = ToTokens::to_token_stream(&slot).to_string();
        assert_eq!(tokens, ":: frozen_collections :: hash_tables :: HashTableSlot :: new (1 , 3)");
    }
}

mod inline_hash_table {
    use frozen_collections_core::hash_tables::{HashTableSlot, InlineHashTable};
    use frozen_collections_core::traits::SmallCollection;

    #[test]
    #[should_panic(expected = "slot max_index exceeds number of entries")]
    fn new_raw_panics_on_max_index_exceeding_entries() {
        // max_index 3 exceeds SZ=2
        let _table: InlineHashTable<i32, 2, 4, SmallCollection> = InlineHashTable::new_raw(
            [
                HashTableSlot::new(0, 1),
                HashTableSlot::new(0, 3),
                HashTableSlot::new(0, 0),
                HashTableSlot::new(0, 0),
            ],
            [10, 20],
        );
    }

    #[test]
    #[should_panic(expected = "number of hash slots must be greater than zero")]
    fn new_raw_panics_on_zero_hash_slots() {
        let _table: InlineHashTable<i32, 0, 0, SmallCollection> = InlineHashTable::new_raw([], []);
    }

    #[test]
    #[should_panic(expected = "number of hash slots must be a power of two")]
    fn new_raw_panics_on_non_power_of_two_hash_slots() {
        let _table: InlineHashTable<i32, 2, 3, SmallCollection> = InlineHashTable::new_raw(
            [HashTableSlot::new(0, 1), HashTableSlot::new(1, 2), HashTableSlot::new(0, 0)],
            [10, 20],
        );
    }
}

mod inline_hash_table_no_collisions {
    use frozen_collections_core::hash_tables::InlineHashTableNoCollisions;
    use frozen_collections_core::traits::SmallCollection;

    #[test]
    #[should_panic(expected = "slot value exceeds number of entries")]
    fn new_raw_panics_on_slot_value_exceeding_entries() {
        // Slot value 3 exceeds SZ=2
        let _table: InlineHashTableNoCollisions<i32, 2, 4, SmallCollection> = InlineHashTableNoCollisions::new_raw([1, 3, 0, 0], [10, 20]);
    }

    #[test]
    #[should_panic(expected = "number of hash slots must be greater than zero")]
    fn new_raw_panics_on_zero_hash_slots() {
        let _table: InlineHashTableNoCollisions<i32, 0, 0, SmallCollection> = InlineHashTableNoCollisions::new_raw([], []);
    }

    #[test]
    #[should_panic(expected = "number of hash slots must be a power of two")]
    fn new_raw_panics_on_non_power_of_two_hash_slots() {
        let _table: InlineHashTableNoCollisions<i32, 2, 3, SmallCollection> = InlineHashTableNoCollisions::new_raw([1, 2, 0], [10, 20]);
    }
}

mod inline_perfect_hash_table {
    use frozen_collections_core::hash_tables::InlinePerfectHashTable;

    #[test]
    #[should_panic(expected = "number of buckets must be greater than zero")]
    fn new_raw_panics_without_buckets() {
        _ = InlinePerfectHashTable::<i32, 1, 0, 0>::new_raw([], [], [1]);
    }

    #[test]
    #[should_panic(expected = "number of entries must be greater than zero")]
    fn new_raw_panics_without_entries() {
        _ = InlinePerfectHashTable::<i32, 0, 1, 0>::new_raw([0], [], []);
    }

    #[test]
    #[should_panic(expected = "number of tags must be zero or match the number of entries")]
    fn new_raw_panics_with_missing_tags() {
        _ = InlinePerfectHashTable::<i32, 2, 1, 1>::new_raw([0], [0], [1, 2]);
    }
}
