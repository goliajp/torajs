//! How a script's top-level `var` name reached the global object.

/// How a script's top-level `var` name reached the global object, which
/// decides the property's attributes (§9.1.1.4.17 vs §9.1.1.4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptGlobalVar {
    /// A `var` the program wrote: `{writable, enumerable}`, NOT
    /// configurable (`delete this.v` answers false).
    Declared,
    /// A `var` `synthesize_sloppy_implicit_globals` invented for an
    /// assignment to an undeclared name: the property a [[Set]] would
    /// have created, so configurable too.
    Implicit,
    /// The hidden `any` slot holding a top-level `function`
    /// declaration's value (`script_global_fns`): the property is the
    /// function's — `{writable, enumerable}`, not configurable
    /// (§9.1.1.4.18 with D = false) — and its name is the slot's
    /// without [`crate::ast::script_global_fns::SCRIPT_GLOBAL_FN_SLOT_PREFIX`].
    Function,
    /// A `var` declared only by eval text (`(0, eval)("var x")`, a
    /// sloppy direct eval at the top level): §19.2.1.3 CreateGlobalVar-
    /// Binding with D = true — `{writable, enumerable, configurable}` —
    /// bound where the eval ran (the property does not exist before).
    EvalVar,
    /// A `var` declared only by a Script evaluated from the program
    /// (`$262.evalScript("var x")`): the written-`var` attributes
    /// (§16.1.7 step 17, not configurable), bound where the Script ran.
    ScriptVar,
    /// The hidden slot of a `function` declared only by eval text:
    /// §9.1.1.4.18 CreateGlobalFunctionBinding with D = true —
    /// configurable — bound where the eval ran.
    EvalFn,
    /// The hidden slot of a `function` declared only by a Script
    /// evaluated from the program: the function attributes (not
    /// configurable), bound where the Script ran.
    ScriptFn,
}
