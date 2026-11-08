//! Field offsets of an `Error` instance: a [`Tag::Obj`](crate::Tag::Obj)
//! cell flagged [`FLAG_ERROR`](crate::FLAG_ERROR), whose first declared
//! fields are `message`, `name` and `stack`, one Str slot each. Every
//! NativeError subclass shares this prefix.
//!
//! The `name` slot normally holds the own-absence sentinel (the name is
//! inherited), so a reader of the name goes through the resolver; a
//! writer that gives the instance its own name stores a Str there.

use crate::obj::FIELDS_OFF;

/// `message`, field 0.
pub const MESSAGE_OFF: usize = FIELDS_OFF;

/// `name`, field 1.
pub const NAME_OFF: usize = FIELDS_OFF + 8;

/// `stack`, field 2.
pub const STACK_OFF: usize = FIELDS_OFF + 16;

const _: () = {
    assert!(MESSAGE_OFF == 32);
    assert!(NAME_OFF == 40);
    assert!(STACK_OFF == 48);
};
