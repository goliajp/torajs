//! The names the parser gives a class generator method it hoists into
//! a top-level `function*`, and that body's receiver and argv slots.

/// P-SURF S2.1 — prefix of the top-level `function*` the parser hoists a
/// class generator method into (`__cm_gen_<Class>__<method>`). The class
/// name is embedded because `desugar_classes` has to claim these bodies
/// back when rewriting `super.<m>()`: they belong to the class even
/// though they no longer sit in its `methods`.
pub(crate) const GEN_METHOD_PREFIX: &str = "__cm_gen_";

/// P-SURF S2.1 — the parameter carrying the receiver into such a hoisted
/// body. Deliberately not `__this`, which is load-bearing as the first
/// parameter of every `__cm_*` method: the generator desugar turns this
/// parameter into a field of the `__Gen_*` state-machine class, and a
/// field named `__this` collides with the `__this` that class's own
/// `next()` receives.
pub(crate) const GEN_RECV_PARAM: &str = "__genrecv";

/// RFC 20260801-arguments-method-face knife 2b — the trailing param
/// carrying a generator METHOD's real argv into the hoisted
/// `function*`. The body's `arguments` idents are renamed to this
/// while the method parses (same reasoning as [`GEN_RECV_PARAM`]:
/// once the state machine owns the body, `arguments` would denote
/// the `next()` method's own object), and the class-side forwarder
/// passes `[...arguments]` — which the method static-argv face
/// expands to the exact call-site argv.
pub(crate) const GEN_ARGV_PARAM: &str = "__torajs_gen_argv";
