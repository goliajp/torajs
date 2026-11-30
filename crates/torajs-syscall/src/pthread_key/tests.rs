use std::cell::{Cell, RefCell};

use super::*;

// a destructor takes only the value, so what it reads and writes is
// per test thread
thread_local! {
    static TABLE: Keys = const { Keys::new() };
    static VALUES: Values = const { Values::new() };
    static LOG: RefCell<String> = const { RefCell::new(String::new()) };
    static B_KEY: Cell<u32> = const { Cell::new(0) };
    static B_SETS_AGAIN: Cell<usize> = const { Cell::new(0) };
}

fn value(n: usize) -> *mut c_void {
    core::ptr::without_provenance_mut(n)
}

unsafe extern "C" fn drop_a(_: *mut c_void) {
    LOG.with_borrow_mut(|l| l.push('A'));
}

unsafe extern "C" fn drop_b(v: *mut c_void) {
    LOG.with_borrow_mut(|l| l.push('B'));
    if B_SETS_AGAIN.get() > 0 {
        B_SETS_AGAIN.set(B_SETS_AGAIN.get() - 1);
        TABLE.with(|k| VALUES.with(|vals| vals.set(k, B_KEY.get(), v).unwrap()));
    }
}

fn run_exit() {
    TABLE.with(|k| VALUES.with(|v| unsafe { v.run_destructors(k) }));
}

fn log() -> String {
    LOG.with_borrow(Clone::clone)
}

#[test]
fn a_destructor_setting_its_value_again_gets_a_second_pass() {
    TABLE.with(|k| {
        let a = k.create(Some(drop_a)).unwrap();
        let b = k.create(Some(drop_b)).unwrap();
        assert_eq!((a, b), (1, 2));
        B_KEY.set(b);
        B_SETS_AGAIN.set(1);
        VALUES.with(|v| {
            v.set(k, a, value(1)).unwrap();
            v.set(k, b, value(2)).unwrap();
        });
        run_exit();
        assert_eq!(log(), "ABB");
        VALUES.with(|v| {
            assert!(v.get(k, a).is_null());
            assert!(v.get(k, b).is_null());
        });
    });
}

#[test]
fn a_destructor_that_always_sets_its_value_again_runs_four_times() {
    TABLE.with(|k| {
        let b = k.create(Some(drop_b)).unwrap();
        B_KEY.set(b);
        B_SETS_AGAIN.set(usize::MAX);
        VALUES.with(|v| v.set(k, b, value(2)).unwrap());
        run_exit();
        assert_eq!(log(), "BBBB");
    });
}

#[test]
fn every_key_is_created_and_the_next_is_eagain() {
    TABLE.with(|k| {
        for n in 1..=KEYS as u32 {
            assert_eq!(k.create(None), Ok(n));
        }
        assert_eq!(k.create(Some(drop_a)), Err(KeyError::Exhausted));
        assert_eq!(KeyError::Exhausted.errno(), 11);
    });
}

#[test]
fn a_deleted_key_runs_no_destructor_and_takes_no_value() {
    TABLE.with(|k| {
        let a = k.create(Some(drop_a)).unwrap();
        VALUES.with(|v| v.set(k, a, value(1)).unwrap());
        k.delete(a).unwrap();
        run_exit();
        assert_eq!(log(), "");
        VALUES.with(|v| {
            assert_eq!(v.set(k, a, value(1)), Err(KeyError::Invalid));
            assert!(v.get(k, a).is_null());
        });
        assert_eq!(k.delete(a), Err(KeyError::Invalid));
        // numbers are not reused
        assert_eq!(k.create(Some(drop_a)), Ok(a + 1));
    });
}

#[test]
fn numbers_naming_no_live_key_are_einval() {
    TABLE.with(|k| {
        VALUES.with(|v| {
            assert_eq!(v.set(k, 0, value(1)), Err(KeyError::Invalid));
            assert_eq!(v.set(k, 1, value(1)), Err(KeyError::Invalid));
            assert_eq!(v.set(k, KEYS as u32 + 1, value(1)), Err(KeyError::Invalid));
        });
        assert_eq!(KeyError::Invalid.errno(), 22);
    });
}

#[test]
fn null_values_and_keys_without_a_destructor_are_left_alone() {
    TABLE.with(|k| {
        let plain = k.create(None).unwrap();
        let a = k.create(Some(drop_a)).unwrap();
        VALUES.with(|v| v.set(k, plain, value(3)).unwrap());
        run_exit();
        assert_eq!(log(), "");
        VALUES.with(|v| {
            assert_eq!(v.get(k, plain), value(3));
            assert!(v.get(k, a).is_null());
        });
    });
}
