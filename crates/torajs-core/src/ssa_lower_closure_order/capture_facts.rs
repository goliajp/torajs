/// What a closure's construction site knows of the bindings it
/// captures, which the closure's body, lowered after it, reads.
pub(crate) struct CaptureFacts {
    /// 556-02 — the captures that were VARIADIC bindings in the constructing
    /// frame (`variadic_locals` there). The body preamble re-registers them so a
    /// call through one takes the boxed dual entry (the fixed-prefix
    /// CallIndirect fed a rest body its argv slots as plain params, exit 139).
    pub(crate) variadic: Vec<String>,
    /// Annotated captures and their annotations (the body's `let_anns`, `binding_ann`).
    pub(crate) anns: Vec<(String, String)>,
    /// Captures holding a namespace-static read ([`crate::ssa_lower_ns_static_alias`]).
    pub(crate) ns_static: Vec<(String, (i64, bool))>,
}
