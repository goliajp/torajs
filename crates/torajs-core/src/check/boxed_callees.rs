//! The function values a call reaches through their boxed entry with
//! an argument their typed face cannot read, whose closures take the
//! all-`any` twin.

use std::collections::{HashMap, HashSet};

use super::Type;

#[derive(Default)]
pub(crate) struct BoxedCallees {
    /// The function-value bindings a call hands an `any` argument for
    /// an object-typed parameter, with their parameter types
    /// (`check_type_of_call::any_struct_slot`).
    pub(crate) by_name: HashMap<String, Vec<Type>>,
    /// The parameter types of the callees the calls in
    /// `FaceSlots::boxed_calls` reach (`check_type_of_call::fn_face`).
    pub(crate) faces: Vec<Vec<Type>>,
    /// The bindings those calls name as their callee.
    pub(crate) bound: HashSet<String>,
}

impl BoxedCallees {
    pub(crate) fn is_empty(&self) -> bool {
        self.by_name.is_empty() && self.faces.is_empty()
    }
}
