#![expect(missing_docs, reason = "Tests")]

mod common;

use common::*;
use frozen_collections::*;
use frozen_collections_core::hashers::BridgeHasher;
use frozen_collections_core::inline_maps::InlineEytzingerSearchMap;
use frozen_collections_core::inline_sets::InlineEytzingerSearchSet;
use frozen_collections_core::macros::fz_scalar_map_macro;
use frozen_collections_core::maps::*;
use frozen_collections_core::sets::ScanSet;
use hashbrown::HashMap as HashbrownMap;
use hashbrown::HashSet as HashbrownSet;
use quote::quote;

macro_rules! test_str {
    ( $( $input:expr ),* ; $( $other:literal ),*) => {
        // handle &str cases

        let set_reference = HashbrownSet::<&str>::from_iter(vec![ $( $input, )* ].into_iter());
        let set_other = HashbrownSet::<&str>::from_iter(vec![ $( $other, )* ].into_iter());

        let map_reference = HashbrownMap::<_, _>::from_iter(vec![ $( ($input, ()), )* ].into_iter());
        let map_other = HashbrownMap::<_, _>::from_iter(vec![ $( ($other, ()), )* ].into_iter());

        let mut m = fz_string_map!({ $( $input: (),)* });
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);

        let s = fz_string_set!({ $( $input,)* });
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
    }
}

macro_rules! test_all {
    ( $( $input:expr ),* ; $( $other:literal ),*) => {
        let set_reference = HashbrownSet::from_iter(vec![ $( $input, )* ].into_iter());
        let set_other = HashbrownSet::from_iter(vec![ $( $other, )* ].into_iter());
        let set_input = vec![ $($input,)* ];

        let map_reference = HashbrownMap::<_, _>::from_iter(vec![ $( ($input, ()), )* ].into_iter());
        let map_other = HashbrownMap::<_, _>::from_iter(vec![ $( ($other, ()), )* ].into_iter());
        let map_input = vec![ $( ($input, ()), )* ];

        let mut m = fz_scalar_map!({ $( $input: (), )* });
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzScalarMap<_, _>>(&m);

        let s = fz_scalar_set!({ $($input,)* });
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzScalarSet<_>>(&s);

        let mut m = fz_hash_map!({ $( $input: (), )* });
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzHashMap<_, _>>(&m);

        let s = fz_hash_set!({ $($input,)* });
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzHashSet<_>>(&s);

        let mut m = fz_ordered_map!({ $( $input: (), )* });
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let s = fz_ordered_set!({ $($input,)* });
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let mut m = OrderedSearchMap::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let mut m = ScanMap::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzHashMap<_, _>>(&m);

        let s = ScanSet::from(ScanMap::new(map_input.clone()));
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzHashSet<_>>(&s);

        if let Ok(mut m) = DenseScalarLookupMap::new(map_input.clone()) {
            test_map(&m, &map_reference, &map_other);
            test_map_ops(&m, &map_reference);
            test_map_iter(&m, &map_reference);
            test_map_iter_mut(&mut m, &map_reference);
            test_map_serialization::<_, _, _, FzScalarMap<_, _>>(&m);
        }

        let mut m = SparseScalarLookupMap::<_, _>::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzScalarMap<_, _>>(&m);

        let mut m = HashMap::<_, _>::with_hasher(map_input.clone(), BridgeHasher::default()).unwrap();
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzHashMap<_, _>>(&m);

        let mut m = FzOrderedMap::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let mut m = FzOrderedMap::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let mut m = FzOrderedMap::from([ $( ($input, ()), )* ]);
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let s = FzOrderedSet::from(m);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzOrderedSet::new(set_input.clone());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzOrderedSet::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzOrderedSet::from([ $( $input, )* ]);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let mut m = FzScalarMap::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzScalarMap<_, _>>(&m);

        let mut m = FzScalarMap::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let mut m = FzScalarMap::from([ $( ($input, ()), )* ]);
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let s = FzScalarSet::from(m);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzScalarSet<_>>(&s);

        let s = FzScalarSet::new(set_input.clone());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzScalarSet::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzScalarSet::from([ $( $input, )* ]);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let mut m = FzHashMap::<_, _>::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzHashMap<_, _>>(&m);

        let mut m = FzHashMap::<_, _>::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let mut m = FzHashMap::<_, _>::from([ $( ($input, ()), )* ]);
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

        let s = FzHashSet::from(m);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzHashSet<_>>(&s);

        let s = FzHashSet::new(set_input.clone());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzHashSet::<_>::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let s = FzHashSet::<_>::from([ $( $input, )* ]);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzOrderedSet<_>>(&s);

        let m = std::collections::HashMap::<_, _>::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);

        let s = std::collections::HashSet::<_>::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);

        let m = std::collections::BTreeMap::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);

        let s = std::collections::BTreeSet::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);

        let m = hashbrown::HashMap::<_, _>::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);

        let s = hashbrown::HashSet::<_>::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);

        // handle FzStringMap/FzStringSet cases (Box<str> keys)

        let set_input = vec![ $( stringify!($input), )* ];
        let map_input = vec![ $( (stringify!($input), ()), )* ];
        let map_reference: HashbrownMap<Box<str>, ()> = map_input.iter().map(|(k, v)| (Box::from(*k), *v)).collect();
        let map_other: HashbrownMap<Box<str>, ()> = vec![ $( (Box::from(stringify!($other)), ()), )* ].into_iter().collect();
        let set_reference: HashbrownSet<Box<str>> = set_input.iter().map(|k| Box::from(*k)).collect();
        let set_other: HashbrownSet<Box<str>> = vec![ $( Box::from(stringify!($other)), )* ].into_iter().collect();

        let mut m = FzStringMap::new(map_input.clone());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzStringMap<Box<str>, _>>(&m);

        let mut m: FzStringMap<Box<str>, ()> = FzStringMap::from_iter(map_input.clone().into_iter());
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzStringMap<Box<str>, _>>(&m);

        let mut m: FzStringMap<Box<str>, ()> = FzStringMap::from([ $( (stringify!($input), ()), )* ]);
        test_map(&m, &map_reference, &map_other);
        test_map_ops(&m, &map_reference);
        test_map_iter(&m, &map_reference);
        test_map_iter_mut(&mut m, &map_reference);
        test_map_serialization::<_, _, _, FzStringMap<Box<str>, _>>(&m);

        let s = FzStringSet::from(m);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);

        let s = FzStringSet::new(set_input.clone());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);

        let s: FzStringSet<Box<str>> = FzStringSet::from_iter(set_input.clone().into_iter());
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);

        let s: FzStringSet<Box<str>> = FzStringSet::from([ $( stringify!($input), )* ]);
        test_set(&s, &set_reference, &set_other);
        test_set_ops(&s, &set_reference, &set_other);
        test_set_iter(&s, &set_reference);
        test_set_serialization::<_, _, FzStringSet<Box<str>>>(&s);

        // handle FzStringMap cases (&str keys)

        let map_input_str = vec![ $( (stringify!($input), ()), )* ];
        let map_reference_str: HashbrownMap<&str, ()> = map_input_str.iter().copied().collect();
        let map_other_str: HashbrownMap<&str, ()> = vec![ $( (stringify!($other), ()), )* ].into_iter().collect();

        let mut m = FzStringMap::new_for_str(map_input_str.clone());
        test_map(&m, &map_reference_str, &map_other_str);
        test_map_ops(&m, &map_reference_str);
        test_map_iter(&m, &map_reference_str);
        test_map_iter_mut(&mut m, &map_reference_str);

        let mut m: FzStringMap<&str, ()> = FzStringMap::from_iter(map_input_str.clone().into_iter());
        test_map(&m, &map_reference_str, &map_other_str);
        test_map_ops(&m, &map_reference_str);
        test_map_iter(&m, &map_reference_str);
        test_map_iter_mut(&mut m, &map_reference_str);

        let mut m: FzStringMap<&str, ()> = FzStringMap::from([ $( (stringify!($input), ()), )* ]);
        test_map(&m, &map_reference_str, &map_other_str);
        test_map_ops(&m, &map_reference_str);
        test_map_iter(&m, &map_reference_str);
        test_map_iter_mut(&mut m, &map_reference_str);

        // handle FzStringSet cases (&str keys)

        let set_input_str = vec![ $( stringify!($input), )* ];
        let set_reference_str: HashbrownSet<&str> = set_input_str.iter().copied().collect();
        let set_other_str: HashbrownSet<&str> = vec![ $( stringify!($other), )* ].into_iter().collect();

        let s = FzStringSet::new_for_str(set_input_str.clone());
        test_set(&s, &set_reference_str, &set_other_str);
        test_set_ops(&s, &set_reference_str, &set_other_str);
        test_set_iter(&s, &set_reference_str);

        let s: FzStringSet<&str> = FzStringSet::from_iter(set_input_str.clone().into_iter());
        test_set(&s, &set_reference_str, &set_other_str);
        test_set_ops(&s, &set_reference_str, &set_other_str);
        test_set_iter(&s, &set_reference_str);

        let s: FzStringSet<&str> = FzStringSet::from([ $( stringify!($input), )* ]);
        test_set(&s, &set_reference_str, &set_other_str);
        test_set_ops(&s, &set_reference_str, &set_other_str);
        test_set_iter(&s, &set_reference_str);
    }
}

#[test]
fn test_common() {
    let m = OrderedSearchMap::new(vec![(1, 2)]);
    test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

    test_all!(1, 2, 3 ; 3, 4, 5);
    test_all!(0, 1 ; 0, 1);
    test_all!(3, 1, 2, 3, 3 ; 3, 4, 5);
    test_all!(1, 2, 3 ; 1, 2, 3, 4, 5);
    test_all!(1, 2, 3 ; 1, 2);
    test_all!(1, 2, 3 ; 2);
    test_all!(1, 2, 4 ; 2);
    test_all!(1, 2, 4 ; 3);
    test_all!(1, 2, 4, 1500 ; 3);
    test_all!(1, 2, 4, 1500 ; 2500);
    test_all!(1 ; 3);
    test_all!(1, 2 ; 3);
    test_all!(1, 2, 3 ; 3);
    test_all!(1, 2, 3, 4 ; 3);
    test_all!(1, 2, 3, 4, 5 ; 3);
    test_all!(1, 2, 3, 4, 5, 6 ; 3);
    test_all!(1, 2, 3, 4, 5, 6, 7 ; 3, 5);
    test_all!(1, 2, 3, 4, 5, 6, 7, 8 ; 3);
    test_all!(1, 2, 3, 4, 5, 6, 7, 8, 9 ; 3, 10);
    test_all!(1, 2, 3, 4, 5, 6, 7, 8, 9, 10 ; 3);
    test_all!(1, 2, 3, 4, 5, 6, 7, 8, 9, 10 ; 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 20);
    test_all!(11_111, 11_112, 11_114, 11_115, 111_165, 111_175 ; 2500, 333_333_333);

    // trigger the eytzinger facade code
    test_all!(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9,
        110, 111, 112, 113, 114, 115, 116, 117, 118, 119,
        220, 221, 222, 223, 224, 225, 226, 227, 228, 229,
        330, 331, 332, 333, 334, 335, 336, 337, 338, 339,
        440, 441, 442, 443, 444, 445, 446, 447, 448, 449,
        550, 551, 552, 553, 554, 555, 556, 557, 558, 559,
        660, 661, 662, 663, 664, 665, 666, 667, 668, 669; 2500, 333_333_333);

    test_str!("1", "2", "3" ; "3", "4", "5");
    test_str!("0", "1" ; "0", "1");
    test_str!("3", "1", "2", "3", "3" ; "3", "4", "5");
    test_str!("1", "2", "3" ; "1", "2", "3", "4", "5");
    test_str!("1", "2", "3" ; "1", "2");
    test_str!("1", "2", "3" ; "2");
    test_str!("1", "2", "4" ; "2");
    test_str!("1", "2", "4" ; "3");
    test_str!("1", "2", "4", "1500" ; "3");
    test_str!("1", "2", "4", "1500" ; "2500");
    test_str!("1" ; "3");
    test_str!("1", "2" ; "3");
    test_str!("1", "2", "3" ; "3");
    test_str!("1", "2", "3", "4" ; "3");
    test_str!("1", "2", "3", "4", "5" ; "3");
    test_str!("1", "2", "3", "4", "5", "6" ; "3");
    test_str!("1", "2", "3", "4", "5", "6", "7" ; "3", "5");
    test_str!("1", "2", "3", "4", "5", "6", "7", "8" ; "3");
    test_str!("1", "2", "3", "4", "5", "6", "7", "8", "9" ; "3", "10");
    test_str!("1", "2", "3", "4", "5", "6", "7", "8", "9", "10" ; "3");
    test_str!("1", "2", "3", "4", "5", "6", "7", "8", "9", "10" ; "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "20");
    test_str!("11111", "11112", "11114", "11115", "111165", "111175" ; "2500", "333333333");
    test_str!("11111", "11112", "11114", "11115", "111165", "111175", "111185" ; "2500", "333333333");
    test_str!("1", "22", "333", "4444", "55555", "666666", "7777777" ; "2500", "333333333");
}

#[test]
fn test_set_defaults() {
    test_set_default::<FzHashSet<i32>, i32>();
    test_set_default::<FzOrderedSet<i32>, i32>();
    test_set_default::<FzScalarSet<i32>, i32>();
    test_set_default::<FzStringSet<Box<str>>, Box<str>>();
    test_set_default::<FzStringSet<&str>, &str>();
}

#[test]
fn test_map_defaults() {
    test_map_default::<ScanMap<i32, i32>, i32>();
    test_map_default::<DenseScalarLookupMap<i32, i32>, i32>();
    test_map_default::<SparseScalarLookupMap<i32, i32>, i32>();
    test_map_default::<HashMap<i32, i32>, i32>();

    test_map_default::<FzHashMap<i32, i32>, i32>();
    test_map_default::<FzOrderedMap<i32, i32>, i32>();
    test_map_default::<FzScalarMap<i32, i32>, i32>();
    test_map_default::<FzStringMap<Box<str>, i32>, Box<str>>();
    test_map_default::<FzStringMap<&str, i32>, &str>();
}

#[test]
fn test_set_empties() {
    test_set_empty(&std::collections::HashSet::<i32>::default());
    test_set_empty(&std::collections::HashSet::<i32>::from_iter(vec![]));

    test_set_empty(&std::collections::BTreeSet::<i32>::default());
    test_set_empty(&std::collections::BTreeSet::<i32>::from_iter(vec![]));

    test_set_empty(&hashbrown::HashSet::<i32>::default());
    test_set_empty(&hashbrown::HashSet::<i32>::from_iter(vec![]));

    test_set_empty(&ScanSet::<i32>::from(ScanMap::default()));

    test_set_empty(&FzHashSet::<i32>::default());
    test_set_empty(&FzHashSet::<i32>::from(FzHashMap::new(vec![])));

    test_set_empty(&FzOrderedSet::<i32>::default());
    test_set_empty(&FzOrderedSet::<i32>::from(FzOrderedMap::new(vec![])));

    test_set_empty(&FzScalarSet::<i32>::default());
    test_set_empty(&FzScalarSet::<i32>::from(FzScalarMap::new(vec![])));

    let v: Vec<(&str, ())> = Vec::new();
    test_set_empty::<FzStringSet<Box<str>>, Box<str>>(&FzStringSet::default());
    test_set_empty(&FzStringSet::from(FzStringMap::new(v)));

    test_set_empty::<FzStringSet<&str>, &str>(&FzStringSet::default());
}

#[test]
fn test_map_empties() {
    test_map_empty(&std::collections::HashMap::<i32, i32>::default());
    test_map_empty(&std::collections::HashMap::<i32, i32>::from_iter(vec![]));

    test_map_empty(&std::collections::BTreeMap::<i32, i32>::default());
    test_map_empty(&std::collections::BTreeMap::<i32, i32>::from_iter(vec![]));

    test_map_empty(&hashbrown::HashMap::<i32, i32>::default());
    test_map_empty(&hashbrown::HashMap::<i32, i32>::from_iter(vec![]));

    test_map_empty(&OrderedSearchMap::<i32, i32>::default());
    test_map_empty(&OrderedSearchMap::<i32, i32>::new(vec![]));

    test_map_empty(&ScanMap::<i32, i32>::default());
    test_map_empty(&ScanMap::<i32, i32>::new(vec![]));

    test_map_empty(&DenseScalarLookupMap::<i32, i32>::default());
    test_map_empty(&DenseScalarLookupMap::<i32, i32>::new(vec![]).unwrap());

    test_map_empty(&SparseScalarLookupMap::<i32, i32>::default());
    test_map_empty(&SparseScalarLookupMap::<i32, i32>::new(vec![]));

    test_map_empty(&HashMap::<i32, i32>::default());
    test_map_empty(&HashMap::<i32, i32>::with_hasher(vec![], BridgeHasher::default()).unwrap());

    test_map_empty(&FzHashMap::<i32, i32>::default());
    test_map_empty(&FzHashMap::<i32, i32>::new(vec![]));

    test_map_empty(&FzOrderedMap::<i32, i32>::default());
    test_map_empty(&FzOrderedMap::<i32, i32>::new(vec![]));

    test_map_empty(&FzScalarMap::<i32, i32>::default());
    test_map_empty(&FzScalarMap::<i32, i32>::new(vec![]));

    let v: Vec<(&str, i32)> = Vec::new();
    test_map_empty(&FzStringMap::<Box<str>, i32>::default());
    test_map_empty(&FzStringMap::<Box<str>, i32>::new(v));

    let v: Vec<(&str, i32)> = Vec::new();
    test_map_empty(&FzStringMap::<Box<str>, i32>::default());
    test_map_empty(&FzStringMap::<Box<str>, i32>::new(v));

    test_map_empty(&FzStringMap::<&str, i32>::default());

    fz_hash_map!(let m: MyHashMap<i32, i32>, {});
    test_map_empty(&m);

    fz_ordered_map!(let m: MyOrderedMap<i32, i32>, {});
    test_map_empty(&m);

    fz_string_map!(let m: MyStringMap<&'static str, i32>, {});
    test_map_empty(&m);

    fz_scalar_map!(let m: MyScalarMap<i32, i32>, {});
    test_map_empty(&m);
}

#[test]
fn edge_cases() {
    let b = "B";
    #[cfg(feature = "compact_str")]
    let set_reference = HashbrownSet::from_iter(["A", b, "C"].into_iter().map(CompactString::from));
    #[cfg(not(feature = "compact_str"))]
    let set_reference = HashbrownSet::from_iter(["A", b, "C"]);
    let set_other = set_reference.clone();

    let s = fz_string_set!({ "A", b, "C", });
    test_set(&s, &set_reference, &set_other);
    test_set_ops(&s, &set_reference, &set_other);
    test_set_iter(&s, &set_reference);

    let a = 1;
    let b = 2;
    let set_reference = HashbrownSet::from_iter(vec![a, b]);
    let set_other = HashbrownSet::from_iter(vec![a, b]);

    let s = fz_scalar_set!({ a, b, });
    test_set(&s, &set_reference, &set_other);
    test_set_ops(&s, &set_reference, &set_other);
    test_set_iter(&s, &set_reference);

    let map_reference = HashbrownMap::from_iter(vec![(a, 1), (b, 2), (32, 3), (42, 4), (55, 5)]);
    let map_other = HashbrownMap::from_iter(vec![(a, 2), (b, 3)]);

    _ = fz_scalar_map_macro(quote!({ a:1, b:2, 32: 3, 42: 4, 55: 5}));
    let m = fz_scalar_map!({ a:1, b:2, 32: 3, 42: 4, 55: 5});
    test_map(&m, &map_reference, &map_other);
    test_map_ops(&m, &map_reference);
    test_map_iter(&m, &map_reference);
}

#[test]
fn str_type_serialization() {
    let m1 = FzStringMap::<Box<str>, _>::from([("A", 1), ("B", 2)]);
    let json = serde_json::to_string(&m1).unwrap();
    let m2: FzStringMap<Box<str>, i32> = serde_json::from_str(&json).unwrap();
    assert_eq_map(&m1, &m2);

    let s1: FzStringSet<Box<str>> = FzStringSet::from(["A", "B"]);
    let json = serde_json::to_string(&s1).unwrap();
    let s2: FzStringSet<Box<str>> = serde_json::from_str(&json).unwrap();
    assert_eq_set(&s1, &s2);

    let m: serde_json::Result<FzStringMap<Box<str>, i32>> = serde_json::from_str("[\"123\": 2]");
    let _ = m.unwrap_err();

    let s: serde_json::Result<FzStringSet<Box<str>>> = serde_json::from_str("{XXX: XXX,}");
    let _ = s.unwrap_err();
}

#[test]
fn string_type_serialization() {
    let m1 = FzStringMap::<Box<str>, _>::from([("A".to_string(), 1), ("B".to_string(), 2)]);
    let json = serde_json::to_string(&m1).unwrap();
    let m2: FzStringMap<Box<str>, i32> = serde_json::from_str(&json).unwrap();
    assert_eq_map(&m1, &m2);

    let s1: FzStringSet<Box<str>> = FzStringSet::from(["A".to_string(), "B".to_string()]);
    let json = serde_json::to_string(&s1).unwrap();
    let s2: FzStringSet<Box<str>> = serde_json::from_str(&json).unwrap();
    assert_eq_set(&s1, &s2);

    let m: serde_json::Result<FzStringMap<Box<str>, i32>> = serde_json::from_str("[\"123\": 2]");
    let _ = m.unwrap_err();

    let s: serde_json::Result<FzStringSet<Box<str>>> = serde_json::from_str("{XXX: XXX,}");
    let _ = s.unwrap_err();
}

#[test]
fn eytzinger_search() {
    let mut m = InlineEytzingerSearchMap::<i32, (), 10>::new_raw([7, 4, 9, 2, 6, 8, 10, 1, 3, 5], [(); 10]);
    let map_reference = HashbrownMap::<i32, ()>::from_iter(m.clone());
    let map_other = HashbrownMap::<i32, ()>::from_iter(m.clone());

    test_map(&m, &map_reference, &map_other);
    test_map_ops(&m, &map_reference);
    test_map_iter(&m, &map_reference);
    test_map_iter_mut(&mut m, &map_reference);
    test_map_serialization::<_, _, _, FzOrderedMap<_, _>>(&m);

    let s = InlineEytzingerSearchSet::<i32, 10>::new(m);
    let set_reference = HashbrownSet::<i32>::from_iter(s.clone());
    let set_other = HashbrownSet::<i32>::from_iter(s.clone());

    test_set(&s, &set_reference, &set_other);
    test_set_iter(&s, &set_reference);
    test_set_ops(&s, &set_reference, &set_other);
    test_set_serialization::<_, _, FzOrderedSet<_>>(&s);
}

#[test]
fn multibyte_utf8_string_collections() {
    let keys = ["αβγ", "αβδ", "🦀a", "🦀b", "日本語1", "日本語2"];
    let other_keys = ["αβε", "🦀c", "日本語3", "αβγ"];

    let map_input: Vec<(&str, usize)> = keys.iter().enumerate().map(|(i, &k)| (k, i)).collect();
    let map_reference: HashbrownMap<Box<str>, usize> = map_input.iter().map(|&(k, v)| (Box::from(k), v)).collect();
    let map_other: HashbrownMap<Box<str>, usize> = other_keys.iter().enumerate().map(|(i, &k)| (Box::from(k), i)).collect();

    let mut m = FzStringMap::new(map_input.clone());
    test_map(&m, &map_reference, &map_other);
    test_map_ops(&m, &map_reference);
    test_map_iter(&m, &map_reference);
    test_map_iter_mut(&mut m, &map_reference);
    test_map_serialization::<_, _, _, FzStringMap<Box<str>, _>>(&m);

    let set_reference: HashbrownSet<Box<str>> = keys.iter().map(|&k| Box::from(k)).collect();
    let set_other: HashbrownSet<Box<str>> = other_keys.iter().map(|&k| Box::from(k)).collect();
    let s = FzStringSet::new(keys.to_vec());
    test_set(&s, &set_reference, &set_other);
    test_set_ops(&s, &set_reference, &set_other);
    test_set_iter(&s, &set_reference);
    test_set_serialization::<_, _, FzStringSet<Box<str>>>(&s);
}

#[cfg(feature = "compact_str")]
#[test]
fn compact_str_collections() {
    use compact_str::CompactString;

    let empty_map = FzStringMap::<CompactString, i32>::default();
    assert!(empty_map.is_empty());

    let empty_set = FzStringSet::<CompactString>::default();
    assert!(empty_set.is_empty());

    let map_from_new = FzStringMap::new_compact(vec![("alpha", 1), ("beta", 2)]);
    let map_from_array = FzStringMap::<CompactString, i32>::from([("alpha", 1), ("beta", 2)]);
    let map_from_iter: FzStringMap<CompactString, i32> = [("alpha", 1), ("beta", 2)].into_iter().collect();
    assert_eq!(map_from_new, map_from_array);
    assert_eq!(map_from_new, map_from_iter);
    assert_eq!(map_from_new.get("alpha"), Some(&1));

    let heap_key = CompactString::from("a-very-long-heap-backed-compact-string-key");
    let heap_ptr = heap_key.as_ptr();
    let map_owned = FzStringMap::<CompactString, i32>::from([(heap_key, 42)]);
    assert_eq!(
        map_owned
            .get_key_value("a-very-long-heap-backed-compact-string-key")
            .unwrap()
            .0
            .as_ptr(),
        heap_ptr
    );

    let map_json = serde_json::to_string(&map_from_new).unwrap();
    let map_rt: FzStringMap<CompactString, i32> = serde_json::from_str(&map_json).unwrap();
    assert_eq!(map_from_new, map_rt);
    let map_err: serde_json::Result<FzStringMap<CompactString, i32>> = serde_json::from_str("[\"123\": 2]");
    let _ = map_err.unwrap_err();

    let set_from_new = FzStringSet::new_compact(vec!["alpha", "beta"]);
    let set_from_array = FzStringSet::<CompactString>::from(["alpha", "beta"]);
    let set_from_iter: FzStringSet<CompactString> = ["alpha", "beta"].into_iter().collect();
    assert_eq!(set_from_new, set_from_array);
    assert_eq!(set_from_new, set_from_iter);
    assert!(set_from_new.contains("alpha"));

    let heap_set_key = CompactString::from("a-very-long-heap-backed-compact-string-key");
    let heap_set_ptr = heap_set_key.as_ptr();
    let set_owned = FzStringSet::<CompactString>::from([heap_set_key]);
    assert_eq!(
        set_owned.get("a-very-long-heap-backed-compact-string-key").unwrap().as_ptr(),
        heap_set_ptr
    );

    let set_json = serde_json::to_string(&set_from_new).unwrap();
    let set_rt: FzStringSet<CompactString> = serde_json::from_str(&set_json).unwrap();
    assert_eq!(set_from_new, set_rt);
    let set_err: serde_json::Result<FzStringSet<CompactString>> = serde_json::from_str("{XXX: XXX,}");
    let _ = set_err.unwrap_err();
}
