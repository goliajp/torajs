//! Whether the program can reach the point that refuses to compile a
//! source string at run time (HostEnsureCanCompileStrings, ECMA-262
//! §19.2.1.2): a way to hold the eval function or the Function
//! constructor (or one of the generator, async and async generator
//! function constructors) as a value. A diagnostic reading only
//! (`TORAJS_DISPATCH_JUDGE_DIAG`): it decides no stub, and it is worked
//! out only when the diagnostic asks for it.
//!
//! The roads ([`crate::cmd_build_dispatch_judge_code_roads`] collects
//! every one, without stopping at the first):
//!
//! - R1 a value the compiler hands out directly: the global object, the
//!   eval value, a function's typed `constructor`, the Function cell of
//!   a builtin tag, a class extending Function, every descriptor of a
//!   value at once;
//! - R2 the `"constructor"` literal used other than as a read's key
//!   whose answer stays benign, or a write's or `in`'s key (a define
//!   from a literal descriptor counts as a road: it may change only the
//!   attributes);
//! - R3 %Function.prototype% (or a function value's [[Prototype]]): it
//!   compiles nothing itself, but its `constructor` is the Function
//!   constructor, so it counts only when the program has some read
//!   that could take that key off it (see [`Roads::fp_breaker`]);
//! - R4 a key computed at run time used for a read whose answer is not
//!   benign, a method call by a run-time name, a descriptor read or a
//!   define of any kind under a run-time key: `runtime-key`, the class
//!   that throws EvalError at run time without a compiler linked;
//! - R5 `@@species` held as a value with a use other than a class
//!   body's own definition or a read's key: a getter installed under
//!   it on the Function constructor's chain receives that constructor
//!   as `this` when a species-aware builtin reads `C[@@species]`.
//!
//! An answer is benign when it is only compared, `typeof`-ed, tested,
//! retained or dropped, or read for `name` or `length`: both are own
//! data properties of the constructors, so no accessor the program
//! installed on a prototype receives the constructor as `this`.

use torajs_core::ssa::Operand;

/// The builtin tag of the Function constructor.
pub(crate) const FUNCTION_TAG: i64 = 13;

/// The species symbol's index among the well-known symbols.
pub(crate) const SPECIES_IDX: i64 = 10;

/// R1 entries that hand a road out whatever their operands.
pub(crate) const HANDOUTS: [&str; 8] = [
    "__torajs_globalthis_object",
    "__torajs_global_eval_value",
    "__torajs_closure_ctor_value",
    "__torajs_fnprops_ctor_value",
    "__torajs_genfn_ctor",
    "__torajs_asyncfn_ctor",
    // the bag of every own property holds `constructor` under `value`
    "__torajs_anyv_get_property_descriptors",
    // `super(src)` in a class extending Function compiles `src`
    "__torajs_function_subclass_alloc",
];

/// R1 entries that hand out the builtin named by the tag at the given
/// operand: a road when that tag is Function's or not a constant.
pub(crate) const TAGGED_HANDOUTS: [(&str, usize); 2] = [
    ("__torajs_builtin_ctor_value", 0),
    // a class whose heritage is that builtin
    ("__torajs_anyv_class_register", 4),
];

/// R3 entries that can answer %Function.prototype% (or one of its
/// three kin), tagged at the given operand (None: any receiver's
/// [[Prototype]], or always a function prototype).
pub(crate) const FP_SOURCES: [(&str, Option<usize>); 9] = [
    ("__torajs_get_builtin_prototype", Some(0)),
    ("__torajs_builtin_proto_method_value", Some(0)),
    ("__torajs_builtin_method_cell_tagged", Some(0)),
    ("__torajs_proto_chain_builtin", Some(1)),
    ("__torajs_asyncfn_proto", None),
    ("__torajs_genfn_proto", None),
    ("__torajs_anyv_get_proto_of_any", None),
    ("__torajs_anyv_proto_get", None),
    // `v.__proto__`
    ("__torajs_anyv_proto_member_get", None),
];

/// Reads of a property by a key at the given operand. The ones that
/// answer through a slot or as a descriptor are judged apart
/// ([`SLOT_READS`]).
pub(crate) const READS: [(&str, usize); 21] = [
    ("__torajs_any_member_get_tag", 1),
    ("__torajs_any_member_get_value", 1),
    ("__torajs_any_member_get_with_receiver", 1),
    ("__torajs_any_accessor_get", 1),
    ("__torajs_dynobj_dict_get", 1),
    ("__torajs_dynobj_dict_get_entry", 1),
    ("__torajs_any_index_get_keyed", 1),
    ("__torajs_arr_member_value", 1),
    ("__torajs_anyv_super_prop_get", 1),
    ("__torajs_anyv_super_prop_call", 1),
    ("__torajs_anyv_super_prop_opt_call", 1),
    ("__torajs_dynobj_get_tag", 1),
    ("__torajs_dynobj_get_value", 1),
    ("__torajs_arrprops_get_tag", 1),
    ("__torajs_arrprops_get_value", 1),
    ("__torajs_obj_field_get_exotic", 1),
    ("__torajs_obj_deleted_member_get", 1),
    // the global object's own names: `Function` and `eval` are R1
    ("__torajs_global_ident_get", 0),
    // judged apart: the answer lands in a slot (GET_PAIR follows its
    // loads, the own-property read hands the slot to no one we follow)
    // or is a descriptor holding the value under `value`
    ("__torajs_any_member_get_pair", 1),
    ("__torajs_fnprops_get_own", 1),
    (GOPD, 1),
];

/// Reads in [`READS`] whose answer is not their result.
pub(crate) const SLOT_READS: [&str; 2] =
    ["__torajs_any_member_get_pair", "__torajs_fnprops_get_own"];

/// The single descriptor read: under a run-time key it is R4 whatever
/// happens to its answer; under the literal it is an R2 escape.
pub(crate) const GOPD: &str = crate::cmd_build_dispatch_judge_ctor_uses::GOPD;

/// The global names whose read is R1.
pub(crate) const CODE_GLOBALS: [&[u8]; 2] = [b"Function", b"eval"];

/// Method calls by name: the operand of the method id and of the name.
pub(crate) const NAMED_CALLS: [(&str, usize, usize); 5] = [
    ("__torajs_any_method_call", 1, 2),
    ("__torajs_any_method_call_opt", 1, 2),
    ("__torajs_any_method_call_spread", 1, 2),
    ("__torajs_any_method_probe", 1, 2),
    ("__torajs_struct_own_method_call", 1, 2),
];

/// `recv[key](…)` and the operand of its key.
pub(crate) const INDEX_CALL: (&str, usize) = ("__torajs_any_index_method_call", 1);

/// Property defines from a descriptor, with the operand of the key;
/// the bulk define takes its keys from an object at run time.
pub(crate) const DESC_DEFINES: [(&str, usize); 2] = [
    ("__torajs_dynobj_define_from_desc", 1),
    ("__torajs_dynobj_define_from_desc_soft", 1),
];
pub(crate) const BULK_DEFINE: &str = "__torajs_dynobj_define_properties_from";

/// The define a literal descriptor lowers to, with the operand of the
/// key. Without the value bit it changes only the attributes of what is
/// there, so `{ enumerable: true }` under `constructor` lets a walk by
/// value hand the Function constructor out: the literal key is a road
/// (R2) and a run-time key is R4, whatever the flags.
pub(crate) const ATTR_DEFINE: (&str, usize) = ("__torajs_dynobj_define", 1);

/// R5: the well-known symbol mint, and the walks that answer every own
/// symbol key of a value (a builtin constructor owns `@@species`).
pub(crate) const WELL_KNOWN: &str = "__torajs_symbol_well_known";
pub(crate) const SYMBOL_WALKS: [&str; 2] =
    ["__torajs_anyv_own_symbols", "__torajs_anyv_own_keys_all"];

/// Class body definers keyed at operand 1: they define on the class
/// object or its prototype under construction, neither of which is on
/// the Function constructor's chain unless the program relinks one
/// (which takes %Function.prototype%, R3).
pub(crate) const CLASS_DEFINERS: [&str; 8] = [
    "__torajs_class_static_accessor_define",
    "__torajs_class_static_field_define",
    "__torajs_class_static_method_define",
    "__torajs_class_unit_static_accessor_define",
    "__torajs_class_unit_static_field_define",
    "__torajs_class_unit_static_method_define",
    "__torajs_class_computed_accessor_define",
    "__torajs_class_computed_method_define",
];

/// Reified namespace statics that read a property by a key they take
/// as an argument (R4), and the one that answers every descriptor (R1).
pub(crate) const KEYED_STATICS: [(&str, &str); 3] = [
    ("Reflect", "get"),
    ("Object", "getOwnPropertyDescriptor"),
    ("Reflect", "getOwnPropertyDescriptor"),
];
pub(crate) const ALL_DESCRIPTORS_STATIC: (&str, &str) = ("Object", "getOwnPropertyDescriptors");

/// The Reflect namespace held as a value: its `get` and
/// `getOwnPropertyDescriptor` are then called as methods with keys the
/// scan does not follow (R4).
pub(crate) const REFLECT_NS: &str = "__torajs_ns_object_reflect";

/// The reading, ordered by priority: a higher class wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Class {
    No,
    RuntimeKey,
    Unknown,
    Yes,
}

impl Class {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Class::No => "no",
            Class::RuntimeKey => "runtime-key",
            Class::Unknown => "unknown",
            Class::Yes => "yes",
        }
    }
}

/// What a hit is on its own: `Fp` counts only through the proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Yes,
    Fp,
    RuntimeKey,
    Unknown,
}

/// Every road the collection met, and the first thing that could take
/// `constructor` off %Function.prototype%: a read keyed by the literal
/// (benign or not) or by a run-time key, a descriptor bag, a run-time
/// keyed define, a unit function that spells the key or reads with one
/// its facts do not pin, or R5.
#[derive(Default, Debug)]
pub(crate) struct Roads {
    pub(crate) hits: Vec<(Kind, String)>,
    pub(crate) fp_breaker: Option<String>,
}

/// The verdict over [`Roads`].
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Verdict {
    pub(crate) class: Class,
    pub(crate) via: String,
    /// Yes only because %Function.prototype% is held.
    pub(crate) fp: bool,
    pub(crate) roads: Vec<String>,
}

impl Roads {
    pub(crate) fn hit(&mut self, kind: Kind, road: String) {
        if !self.hits.iter().any(|(k, r)| *k == kind && *r == road) {
            self.hits.push((kind, road));
        }
    }

    pub(crate) fn breaks(&mut self, why: impl FnOnce() -> String) {
        if self.fp_breaker.is_none() {
            self.fp_breaker = Some(why());
        }
    }

    pub(crate) fn verdict(&self) -> Verdict {
        let class_of = |k: Kind| match k {
            Kind::Yes => Some(Class::Yes),
            Kind::Unknown => Some(Class::Unknown),
            Kind::RuntimeKey => Some(Class::RuntimeKey),
            Kind::Fp => None,
        };
        let base = (self.hits.iter())
            .filter_map(|(k, _)| class_of(*k))
            .max()
            .unwrap_or(Class::No);
        let fp_road = (self.hits.iter())
            .find(|(k, _)| *k == Kind::Fp)
            .and_then(|(_, r)| Some(format!("proto:{r}+{}", self.fp_breaker.as_ref()?)));
        let fp = base != Class::Yes && fp_road.is_some();
        let class = if fp { Class::Yes } else { base };
        let via = match (fp, fp_road) {
            (true, Some(r)) => r,
            _ => (self.hits.iter())
                .find(|(k, _)| class_of(*k) == Some(class))
                .map_or_else(|| "-".to_string(), |(_, r)| r.clone()),
        };
        let roads = (self.hits.iter())
            .map(|(k, r)| match k {
                Kind::Fp => format!("proto:{r}"),
                _ => r.clone(),
            })
            .collect();
        Verdict {
            class,
            via,
            fp,
            roads,
        }
    }

    /// The diagnostic line.
    pub(crate) fn report(&self) -> String {
        let v = self.verdict();
        let roads = if v.roads.is_empty() {
            "-".to_string()
        } else {
            v.roads.join(",")
        };
        format!(
            "code_entry={} via={} fp={} roads={roads}",
            v.class.label(),
            v.via,
            u8::from(v.fp)
        )
    }
}

/// The judge-only exit (`TORAJS_DISPATCH_JUDGE_DIAG=code-entry`): one
/// line `code_entry\t<class>\t<road>\t<fp>` on stdout, then exit 0
/// before anything is linked or written.
pub(crate) fn print_and_exit(v: &Verdict) -> ! {
    println!(
        "code_entry\t{}\t{}\t{}",
        v.class.label(),
        v.via,
        u8::from(v.fp)
    );
    std::process::exit(0)
}

/// Whether a builtin tag operand may name Function.
pub(crate) fn function_tag(op: Option<&Operand>) -> bool {
    !matches!(op, Some(Operand::ConstI64(t)) if *t != FUNCTION_TAG)
}

/// The benign fixed keys of a read off an answer.
pub(crate) fn own_data_key(k: &[u8]) -> bool {
    k == b"name" || k == b"length"
}
