use crate::cell::{self, Timeout};
use crate::heap::Heap;
use crate::ids::{Table, decimal};
use crate::methods::Method;
use crate::values::TimerFn;
use crate::{delay_ms, source};

fn timer(when: u64, seq: u64) -> *mut Timeout {
    let t = unsafe { cell::alloc(0, core::ptr::null_mut(), 0, 0, false) };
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
fn the_four_timer_functions_are_numbered_in_the_compilers_order() {
    let all: Vec<_> = (0..4).map(|k| TimerFn::of(k).unwrap()).collect();
    assert_eq!(all, TimerFn::ALL);
    let names: Vec<_> = all.iter().map(|f| f.name()).collect();
    assert_eq!(
        names,
        [
            &b"setTimeout"[..],
            b"setInterval",
            b"clearTimeout",
            b"clearInterval"
        ]
    );
    assert_eq!(TimerFn::of(4), None);
}
