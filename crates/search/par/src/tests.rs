use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use super::{
    Part, find_map_any, find_map_any_init, find_map_chunks, lease, map, map_init, on_helper, run,
    scope, threads,
};

#[test]
fn threads_is_at_least_one() {
    assert!(threads() >= 1);
}

#[test]
fn find_map_any_returns_the_only_match() {
    assert_eq!(
        find_map_any(1_000_000u64, |i| (i == 777_777).then_some(i)),
        Some(777_777)
    );
}

#[test]
fn find_map_any_returns_one_of_several_matches() {
    let found = find_map_any(100_000usize, |i| (i % 1000 == 999).then_some(i)).unwrap();
    assert_eq!(found % 1000, 999);
}

#[test]
fn find_map_any_returns_none_without_a_match() {
    assert_eq!(find_map_any(50_000u64, |_| None::<u64>), None);
}

#[test]
fn find_map_any_calls_nothing_for_an_empty_range() {
    let calls = AtomicUsize::new(0);
    let found = find_map_any(0usize, |_| {
        calls.fetch_add(1, Ordering::Relaxed);
        Some(())
    });
    assert_eq!(found, None);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
}

#[test]
fn find_map_any_visits_every_index_once_without_a_match() {
    let len = 100_003u64;
    let sum = AtomicU64::new(0);
    let calls = AtomicU64::new(0);
    let found = find_map_any(len, |i| {
        sum.fetch_add(i, Ordering::Relaxed);
        calls.fetch_add(1, Ordering::Relaxed);
        None::<()>
    });
    assert_eq!(found, None);
    assert_eq!(calls.load(Ordering::Relaxed), len);
    assert_eq!(sum.load(Ordering::Relaxed), len * (len - 1) / 2);
}

#[test]
fn find_map_any_runs_on_the_caller_alone_or_on_helpers_alone() {
    let caller = AtomicUsize::new(0);
    let helpers = AtomicUsize::new(0);
    let found = find_map_any(10_000usize, |_| {
        if on_helper() { &helpers } else { &caller }.fetch_add(1, Ordering::Relaxed);
        None::<()>
    });
    assert_eq!(found, None);
    let (caller, helpers) = (caller.into_inner(), helpers.into_inner());
    assert_eq!(caller + helpers, 10_000);
    assert!(
        caller == 0 || helpers == 0,
        "{caller} on the caller, {helpers} on helpers"
    );
}

#[test]
fn find_map_any_takes_u128_lengths() {
    assert_eq!(
        find_map_any(5000u128, |i| (i == 4999).then_some(i)),
        Some(4999)
    );
}

#[test]
fn find_map_any_init_builds_at_most_one_state_per_thread() {
    let inits = AtomicUsize::new(0);
    let found = find_map_any_init(
        10_000u64,
        || inits.fetch_add(1, Ordering::Relaxed),
        |_, _| None::<()>,
    );
    assert_eq!(found, None);
    let inits = inits.load(Ordering::Relaxed);
    assert!(inits >= 1 && inits <= threads(), "{inits} states");
}

#[test]
fn find_map_any_init_passes_the_state_to_each_call() {
    let found = find_map_any_init(
        1000u64,
        || vec![7u8],
        |state, i| (i == 500).then(|| state.clone()),
    );
    assert_eq!(found, Some(vec![7]));
}

#[test]
fn find_map_chunks_passes_chunks_of_the_given_size_with_the_rest_last() {
    let items: Vec<u32> = (0..25).collect();
    let lens = Mutex::new(Vec::new());
    let found = find_map_chunks(&items, 10, |chunk| {
        lens.lock().unwrap().push((chunk[0], chunk.len()));
        None::<()>
    });
    assert_eq!(found, None);
    let mut lens = lens.into_inner().unwrap();
    lens.sort_unstable();
    assert_eq!(lens, vec![(0, 10), (10, 10), (20, 5)]);
}

#[test]
fn find_map_chunks_returns_a_match_inside_a_chunk() {
    let words = ["alpha", "beta", "flag{par}", "gamma"];
    assert_eq!(
        find_map_chunks(&words, 3, |chunk| chunk
            .iter()
            .find(|w| w.starts_with("flag"))
            .copied()),
        Some("flag{par}")
    );
}

#[test]
fn map_keeps_the_order_of_the_indices() {
    assert_eq!(
        map(1000, |i| i * 2),
        (0..1000).map(|i| i * 2).collect::<Vec<_>>()
    );
}

#[test]
fn map_runs_on_the_caller_alone_or_on_helpers_alone() {
    let caller = AtomicUsize::new(0);
    let helpers = AtomicUsize::new(0);
    let out = map(10_000, |i| {
        if on_helper() { &helpers } else { &caller }.fetch_add(1, Ordering::Relaxed);
        i
    });
    assert_eq!(out, (0..10_000).collect::<Vec<_>>());
    let (caller, helpers) = (caller.into_inner(), helpers.into_inner());
    assert_eq!(caller + helpers, 10_000);
    assert!(
        caller == 0 || helpers == 0,
        "{caller} on the caller, {helpers} on helpers"
    );
}

#[test]
fn map_returns_nothing_for_an_empty_range() {
    assert_eq!(map(0, |i| i), Vec::<usize>::new());
}

#[test]
fn map_init_builds_at_most_one_state_per_thread() {
    let inits = AtomicUsize::new(0);
    let out = map_init(
        500,
        || {
            inits.fetch_add(1, Ordering::Relaxed);
            10
        },
        |base, i| *base + i,
    );
    assert_eq!(out, (10..510).collect::<Vec<_>>());
    let inits = inits.load(Ordering::Relaxed);
    assert!(inits >= 1 && inits <= threads(), "{inits} states");
}

#[test]
fn run_calls_the_work_on_the_caller_and_at_most_the_asked_workers() {
    let calls = AtomicUsize::new(0);
    run(3, || {
        calls.fetch_add(1, Ordering::Relaxed);
    });
    let calls = calls.load(Ordering::Relaxed);
    assert!((1..=3).contains(&calls), "{calls} calls");
}

#[test]
fn on_helper_is_true_only_on_spawned_threads() {
    let spawned = AtomicBool::new(false);
    scope(|scope| scope.spawn(|| spawned.store(on_helper(), Ordering::Relaxed)));
    assert!(spawned.load(Ordering::Relaxed));
    assert!(!on_helper());
}

#[test]
fn leases_never_grant_more_helpers_than_threads() {
    let first = lease(usize::MAX);
    let second = lease(usize::MAX);
    assert!(first.helpers() + second.helpers() <= threads());
}

#[test]
fn a_lease_of_zero_grants_no_helper() {
    assert_eq!(lease(0).helpers(), 0);
}

#[test]
fn split_covers_the_range_in_order_without_gaps() {
    for total in [
        1u128,
        7,
        1023,
        1025,
        1_000_003,
        u128::from(u64::MAX) + 5,
        u128::MAX,
    ] {
        for count in 1..=5 {
            let parts = Part::split(total, count);
            assert_eq!(parts[0].start, 0);
            assert_eq!(parts[count - 1].end, total);
            for pair in parts.windows(2) {
                assert_eq!(pair[0].end, pair[1].start);
            }
        }
    }
}

#[test]
fn claim_hands_out_blocks_until_the_part_ends() {
    let parts = Part::split(10_000, 1);
    let mut next = 0;
    while let Some((from, to)) = parts[0].claim() {
        assert_eq!(from, next);
        assert!(to > from && to <= 10_000);
        next = to;
    }
    assert_eq!(next, 10_000);
    assert_eq!(parts[0].claim(), None);
}

#[test]
fn claim_keeps_blocks_inside_a_part_that_ends_at_the_top_of_u128() {
    let parts = Part::split(u128::MAX, 2);
    let last = &parts[1];
    let (from, to) = last.claim().unwrap();
    assert_eq!(from, last.start);
    assert_eq!(to - from, last.block);
    assert_eq!(last.end, u128::MAX);
}
