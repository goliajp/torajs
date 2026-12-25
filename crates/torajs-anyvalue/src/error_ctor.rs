//! §20.5.1.1 Error ( message [ , options ] ) steps 3-5 — the body of
//! every injected Error constructor, run on the instance its factory
//! just minted.
//!
//! Every class in the Error family shares the layout prefix the
//! factory lays down: `message`, `name`, `stack` are the first three
//! declared fields, each a Str slot. The constructor writes them in
//! that order and then installs `cause`, and four of those steps can
//! run program code: ToString(message), the `name` read the `stack`
//! header resolves through the prototype chain, `"cause" in options`
//! on a Proxy, and the `options.cause` read. Each one that leaves a
//! throw pending stops construction there; the caller's throw check
//! propagates it.
//!
//! The slots are written in place rather than through `[[Set]]`: the
//! spec defines `message` with CreateNonEnumerableDataPropertyOrThrow,
//! which no setter or integrity level on the instance can intercept,
//! and the instance has not escaped to program code before step 3.

use core::ffi::c_void;

use crate::nanbox::{AnyValue, is_undefined};

const MESSAGE_OFF: usize = torajs_abi::obj::FIELDS_OFF;
const NAME_OFF: usize = MESSAGE_OFF + 8;
const STACK_OFF: usize = MESSAGE_OFF + 16;

unsafe extern "C" {
    fn __torajs_str_undef() -> *mut u8;
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_throw_check() -> i64;
    fn __torajs_error_to_string(p: *const u8) -> *mut u8;
    fn __torajs_in_op_any_str(v: i64, key: *const u8) -> bool;
}

/// A throw is pending; construction stops where it was raised.
struct Pending;

fn pending() -> Result<(), Pending> {
    match unsafe { __torajs_throw_check() } {
        0 => Ok(()),
        _ => Err(Pending),
    }
}

/// An Error-family instance seen through its shared field prefix.
struct ErrorInstance(*mut u8);

impl ErrorInstance {
    /// Store an owned Str into the slot at `off`, releasing the
    /// factory's seed it replaces.
    unsafe fn put_str(&self, off: usize, s: *mut u8) {
        unsafe {
            let slot = self.0.add(off).cast::<*mut u8>();
            let old = slot.read();
            slot.write(s);
            crate::__torajs_str_drop(old.cast::<c_void>());
        }
    }

    /// Store `s`, the result of a step that may have raised; under a
    /// pending throw the placeholder it answered is released instead.
    unsafe fn put_str_unless_pending(&self, off: usize, s: *mut u8) -> Result<(), Pending> {
        if let Err(p) = pending() {
            unsafe { crate::__torajs_str_drop(s.cast::<c_void>()) };
            return Err(p);
        }
        unsafe { self.put_str(off, s) };
        Ok(())
    }

    /// Step 3 — an undefined message defines no own `message`, which
    /// the slot spells as the own-absence sentinel; anything else is
    /// ToString'd (a Symbol raises the §7.1.17 TypeError).
    unsafe fn install_message(&self, message: AnyValue) -> Result<(), Pending> {
        if is_undefined(message) {
            unsafe { self.put_str(MESSAGE_OFF, __torajs_str_undef()) };
            return Ok(());
        }
        let s = unsafe { crate::nanbox_ffi::__torajs_anyv_to_str(message) }.cast::<u8>();
        unsafe { self.put_str_unless_pending(MESSAGE_OFF, s) }
    }

    /// §20.5.3.2 `name` lives on the prototype: the instance slot holds
    /// the own-absence sentinel until program code assigns one. The
    /// `stack` header is §20.5.3.4's `name: message` line, with the
    /// name read off the receiver's prototype chain.
    unsafe fn install_name_and_stack(&self) -> Result<(), Pending> {
        unsafe {
            self.put_str(NAME_OFF, __torajs_str_undef());
            let stack = __torajs_error_to_string(self.0);
            self.put_str_unless_pending(STACK_OFF, stack)
        }
    }

    /// §20.5.8.1 InstallErrorCause — HasProperty, not a defined value:
    /// `{ cause: undefined }` still installs one. `in` on a primitive
    /// would raise, so only an Object is asked.
    #[inline]
    unsafe fn install_cause(&self, options: AnyValue) -> Result<(), Pending> {
        if !crate::to_primitive::is_object_value(options) {
            return Ok(());
        }
        unsafe { self.install_cause_from(options) }
    }

    /// Entered only when `options` is an object; out of line so that a
    /// `new Error(message)` does not pay for its stack frame.
    #[cold]
    #[inline(never)]
    unsafe fn install_cause_from(&self, options: AnyValue) -> Result<(), Pending> {
        unsafe {
            let key = __torajs_str_alloc(b"cause".as_ptr(), 5);
            let has = __torajs_in_op_any_str(options as i64, key);
            let got = match pending() {
                Ok(()) if has => Some(crate::index_any_keyed::probe_key_cell(options, key.cast())),
                _ => None,
            };
            crate::__torajs_str_drop(key.cast::<c_void>());
            let Some(v) = got else {
                return pending();
            };
            if pending().is_err() {
                crate::nanbox_ffi::__torajs_anyv_rc_dec(v);
                return Err(Pending);
            }
            let recv = crate::nanbox::box_pointer(self.0.cast());
            crate::error_cause::install_cause(recv, v);
        }
        Ok(())
    }
}

/// Rewrites the `stack` header once the instance's prototype has been
/// replaced by newTarget's: §20.5.1.1 creates the object from newTarget
/// before any later step runs, so the header's `name` is read off that
/// chain. Nothing else depends on the prototype, and no program code
/// runs between the constructor and the replacement.
///
/// # Safety
/// `this` is a live Error-family instance.
pub(crate) unsafe fn refresh_stack_header(this: *mut u8) {
    let e = ErrorInstance(this);
    let _ = unsafe { e.put_str_unless_pending(STACK_OFF, __torajs_error_to_string(this)) };
}

/// The injected Error constructor's whole body.
///
/// # Safety
/// `this` is a live Error-family instance fresh from its factory;
/// `message` / `options` are borrowed NaN-box values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_error_ctor_init(
    this: *mut u8,
    message: AnyValue,
    options: AnyValue,
) {
    let e = ErrorInstance(this);
    let _ = unsafe {
        e.install_message(message)
            .and_then(|()| e.install_name_and_stack())
            .and_then(|()| e.install_cause(options))
    };
}
