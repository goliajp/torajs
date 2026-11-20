use crate::arg_error::Setter;
use crate::cell::{self, Timeout};
use crate::clock;
use crate::heap::Heap;
use crate::ids::{Table, decimal};
use crate::immediate::Queue;
use crate::methods::Method;
use crate::tick::{Phase, Step, Turn};
use crate::values::TimerFn;
use crate::{delay_ms, source};

fn timer(when: u64, seq: u64) -> *mut Timeout {
    let t = unsafe { cell::alloc(0, core::ptr::null_mut(), 0, 0, cell::Kind::Timeout) };
    unsafe {
        (*t).when = when;
        (*t).seq = seq;
    }
    t
}

/// Pop every timer: their `(when, seq)` in run order, each checked to
/// sit at the slot it records while still in the heap.
fn drain(h: &mut Heap) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    while let Some(t) = h.peek() {
        assert_eq!(unsafe { (*t).slot }, 0);
        let t = unsafe { h.remove(0) };
        out.push(unsafe { ((*t).when, (*t).seq) });
    }
    out
}

#[test]
fn timers_run_by_expiry_then_arming_order() {
    let mut h = Heap::new();
    // a scrambled insertion over a few expiries, several per millisecond
    let keys: Vec<(u64, u64)> = (0..200u64).map(|i| ((i * 37) % 11, i)).collect();
    for &(when, seq) in &keys {
        unsafe { h.push(timer(when, seq)) };
    }
    let mut want = keys.clone();
    want.sort();
    assert_eq!(drain(&mut h), want);
}

#[test]
fn a_timer_due_in_the_same_millisecond_runs_after_the_ones_armed_before_it() {
    let mut h = Heap::new();
    for seq in [0, 1, 2, 3] {
        unsafe { h.push(timer(5, seq)) };
    }
    unsafe { h.push(timer(4, 4)) };
    assert_eq!(drain(&mut h), [(4, 4), (5, 0), (5, 1), (5, 2), (5, 3)]);
}

#[test]
fn removing_a_timer_from_the_middle_keeps_the_order_of_the_rest() {
    let mut h = Heap::new();
    let ts: Vec<*mut Timeout> = (0..64u64).map(|i| timer((i * 13) % 17, i)).collect();
    for &t in &ts {
        unsafe { h.push(t) };
    }
    // clear every third timer, through the slot each one records
    let mut kept = Vec::new();
    for (i, &t) in ts.iter().enumerate() {
        if i % 3 == 0 {
            let slot = unsafe { (*t).slot };
            assert!(std::ptr::eq(unsafe { h.remove(slot as usize) }, t));
        } else {
            kept.push(unsafe { ((*t).when, (*t).seq) });
        }
    }
    assert_eq!(h.len(), kept.len());
    kept.sort();
    assert_eq!(drain(&mut h), kept);
}

#[test]
fn a_delay_outside_one_to_the_maximum_is_one_millisecond() {
    for d in [0.0, -5.0, f64::NAN, 0.5, 2_147_483_648.0, f64::INFINITY] {
        assert_eq!(delay_ms(d), 1, "{d}");
    }
    assert_eq!(delay_ms(1.0), 1);
    assert_eq!(delay_ms(1.7), 1);
    assert_eq!(delay_ms(250.0), 250);
    assert_eq!(delay_ms(2_147_483_647.0), 2_147_483_647);
}

#[test]
fn the_clock_does_not_go_back() {
    let a = source::now_ms();
    let b = source::now_ms();
    assert!(b >= a);
}

/// A few hundred tick counts for `hz`: the edges, every millisecond
/// boundary near them, and a spread of the 64-bit range.
fn tick_samples(hz: u64) -> Vec<u64> {
    let mut v = vec![0, 1, hz - 1, hz, hz + 1, 1 << 63, u64::MAX, u64::MAX - 1];
    for ms in [1u64, 2, 999, 1000, 86_400_000, 1 << 40] {
        let b = (ms as u128 * hz as u128).div_ceil(1000);
        if b < u64::MAX as u128 {
            let b = b as u64;
            v.extend([b - 1, b, b + 1]);
        }
    }
    let mut x = 0x9e37_79b9_7f4a_7c15u64 ^ hz;
    for _ in 0..2000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.push(x);
        v.push(x >> (x % 64));
    }
    v
}

#[test]
fn the_millisecond_reading_equals_the_wide_quotient_for_every_rate() {
    let rates = [
        24_000_000u64,
        1_000_000_000,
        19_200_000,
        10_000_000,
        3_579_545,
        2_343_750,
        999_999_999,
        1_000_003,
        7,
        (1 << 54) - 1,
    ];
    for hz in rates {
        let c = clock::Consts::of(hz).unwrap();
        for t in tick_samples(hz) {
            assert_eq!(c.ms(t), clock::wide_ms(t, hz), "hz {hz} ticks {t}");
        }
    }
}

#[test]
fn a_rate_the_constants_do_not_cover_takes_the_wide_quotient() {
    // d < 2: the rate divides 1000
    for hz in [0, 1, 2, 8, 1000] {
        assert_eq!(clock::Consts::of(hz), None, "{hz}");
    }
    // r * k could pass 2^64
    assert_eq!(clock::Consts::of(u64::MAX / 999), None);
    assert!(clock::Consts::of(1001).is_some());
}

#[test]
fn timers_get_ascending_ids_from_one_call_to_the_next() {
    let a = timer(0, 0);
    let b = timer(0, 0);
    assert_eq!(unsafe { (*b).id }, unsafe { (*a).id } + 1);
}

#[test]
fn the_id_table_finds_every_live_timer_through_removals_and_growth() {
    let mut tab = Table::new();
    let ts: Vec<*mut Timeout> = (0..300u64).map(|i| timer(i, i)).collect();
    for &t in &ts {
        tab.insert(t);
    }
    // take out every other one, then every one is found or not as it should be
    for &t in ts.iter().step_by(2) {
        let i = tab.index_of(unsafe { (*t).id }).unwrap();
        tab.remove_at(i);
    }
    for (k, &t) in ts.iter().enumerate() {
        let found = tab.index_of(unsafe { (*t).id }).map(|i| tab.at(i));
        if k % 2 == 0 {
            assert_eq!(found, None);
        } else {
            assert_eq!(found, Some(t));
        }
    }
    assert_eq!(tab.index_of(u32::MAX), None);
}

#[test]
fn a_timer_number_spelled_as_text_is_only_its_canonical_decimal() {
    assert_eq!(decimal(b"7"), Some(7));
    assert_eq!(decimal(b"4294967295"), Some(u32::MAX));
    for s in [
        &b""[..],
        b"0",
        b"07",
        b" 7",
        b"7 ",
        b"7.0",
        b"-7",
        b"4294967296",
        b"1e3",
    ] {
        assert_eq!(decimal(s), None, "{:?}", core::str::from_utf8(s));
    }
}

#[test]
fn the_timer_methods_are_named_as_node_names_them() {
    assert_eq!(Method::of(b"ref"), Some(Method::Ref));
    assert_eq!(Method::of(b"unref"), Some(Method::Unref));
    assert_eq!(Method::of(b"hasRef"), Some(Method::HasRef));
    assert_eq!(Method::of(b"refresh"), Some(Method::Refresh));
    assert_eq!(Method::of(b"close"), Some(Method::Close));
    assert_eq!(Method::of(b"hasref"), None);
    assert_eq!(Method::of(b"\xff"), None);
}

#[test]
fn the_six_timer_functions_are_numbered_in_the_compilers_order() {
    let all: Vec<_> = (0..6).map(|k| TimerFn::of(k).unwrap()).collect();
    assert_eq!(all, TimerFn::ALL);
    let names: Vec<_> = all.iter().map(|f| f.name()).collect();
    assert_eq!(
        names,
        [
            &b"setTimeout"[..],
            b"setInterval",
            b"clearTimeout",
            b"clearInterval",
            b"setImmediate",
            b"clearImmediate"
        ]
    );
    assert_eq!(TimerFn::of(6), None);
}

#[test]
fn the_immediate_queue_is_first_in_first_out_across_wraps_and_growth() {
    let mut q = Queue::new();
    let cells: Vec<_> = (0..100u64).map(|i| timer(0, i)).collect();
    let mut want = std::collections::VecDeque::new();
    let mut got = Vec::new();
    // interleave pushes and pops so the ring wraps before it grows
    for (i, &t) in cells.iter().enumerate() {
        q.push_back(t);
        want.push_back(t);
        if i % 3 == 2 {
            got.push(q.pop_front().unwrap());
            want.pop_front();
        }
        assert_eq!(q.len(), want.len());
    }
    while let Some(t) = q.pop_front() {
        got.push(t);
    }
    assert_eq!(got, cells);
    assert_eq!(q.pop_front(), None);
}

#[test]
fn a_turn_runs_its_queued_immediates_then_the_timers_due_when_they_are_done() {
    let mut turn = Turn::new();
    // two immediates queued when the turn begins, a timer due at 5
    assert_eq!(turn.next(2, Some(5), || unreachable!()), Step::Immediate);
    // an immediate queued meanwhile does not join this turn
    assert_eq!(turn.next(3, Some(5), || unreachable!()), Step::Immediate);
    assert_eq!(turn.next(1, Some(5), || 7), Step::Timer);
    assert_eq!(turn.cutoff, 7);
    // a timer that comes due after the cutoff waits for the next turn
    assert_eq!(turn.next(1, Some(8), || unreachable!()), Step::End);
    assert_eq!(turn.phase, Phase::Idle);
    assert_eq!(turn.next(1, Some(8), || unreachable!()), Step::Immediate);
    assert_eq!(turn.next(0, Some(8), || 8), Step::Timer);
    assert_eq!(turn.next(0, None, || unreachable!()), Step::End);
    // nothing queued and nothing due: the turn ends at once
    assert_eq!(turn.next(0, Some(9), || 8), Step::End);
    // with no timer armed the turn ends without reading the clock
    assert_eq!(turn.next(1, None, || unreachable!()), Step::Immediate);
    assert_eq!(turn.next(1, None, || unreachable!()), Step::End);
    assert_eq!(turn.phase, Phase::Idle);
    assert_eq!(turn.next(0, None, || unreachable!()), Step::End);
}

#[test]
fn a_missing_callback_and_a_wrong_one_read_as_bun_words_them() {
    let m = |s: Setter, argc| s.message(argc).to_str().unwrap();
    assert_eq!(m(Setter::Timeout, 1), "setTimeout expects a function");
    assert_eq!(m(Setter::Interval, 3), "setInterval expects a function");
    assert_eq!(
        m(Setter::Immediate, 0),
        "setImmediate requires 1 argument (a function)"
    );
    assert_eq!(
        m(Setter::Timeout, 0),
        "setTimeout requires 1 argument (a function)"
    );
}
