use crate::cell::{self, Timeout};
use crate::heap::Heap;
use crate::{delay_ms, source};

fn timer(when: u64, seq: u64) -> *mut Timeout {
    let t = unsafe { cell::alloc(0, core::ptr::null_mut(), 0, 0) };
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
            assert!(std::ptr::eq(unsafe { h.remove(slot) }, t));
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
