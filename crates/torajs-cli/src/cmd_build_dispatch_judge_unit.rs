//! What the dispatch judgment ([`crate::cmd_build_dispatch_judge`])
//! reads off the functions a precompiled unit placed into the program,
//! whose SSA the link does not hold: each call, folded into what the
//! judgment has seen as the program's own are, and the answers of the
//! walks that read a function's SSA beyond its calls — the constructor
//! cell's reach, the ToPrimitive hooks, the unseen RegExp protocol
//! call, a typed RegExp's escape and the plain-RegExp proof.
//!
//! Those walks follow a value from its definition to its uses, which
//! the unit's facts (`torajs_unit_build::link_facts`) do not carry.
//! The facts pin an argument only as a constant or a string literal,
//! and name the literals a function spells; each answer here keeps
//! wherever a walk over the unit's SSA would have had to follow a
//! value: an argument the facts do not pin is a run-time key, a spelled
//! key is used as one, and a RegExp the unit's code mints or takes
//! escapes. The run-time source entry's roads
//! ([`crate::cmd_build_dispatch_judge_code_entry`]) are read off each
//! call the same way ([`unit_call`]).

use std::cell::OnceCell;

use torajs_core::ssa::{Operand, ValueId};
use torajs_unit_build::back::units::PlacedFacts;
use torajs_unit_build::link_facts::Arg;

use crate::cmd_build_dispatch_judge::MID_CARRIERS;
use crate::cmd_build_dispatch_judge_callee::CalleeFacts;
use crate::cmd_build_dispatch_judge_code_entry::{
    ALL_DESCRIPTORS_STATIC, ATTR_DEFINE, BULK_DEFINE, CODE_GLOBALS, DESC_DEFINES, FP_SOURCES,
    HANDOUTS, INDEX_CALL, KEYED_STATICS, Kind, NAMED_CALLS, READS, REFLECT_NS, Roads, SPECIES_IDX,
    SYMBOL_WALKS, TAGGED_HANDOUTS, WELL_KNOWN, function_tag,
};
use crate::cmd_build_dispatch_judge_coerce_hooks::{DEFINER_KEYS, HOOK_KEYS, LITERAL_KEY_READERS};
use crate::cmd_build_dispatch_judge_coerce_roles::{Role, listed_role};
use crate::cmd_build_dispatch_judge_ctor_reach::{CLASS_REGISTER, GET_PAIR, OPEN_READERS};
use crate::cmd_build_dispatch_judge_ctor_uses::{CTOR_KEY, KEYED_READERS};
use crate::cmd_build_dispatch_judge_regexp_unseen::{
    KEY_TAKER_NAMES, KEY_WALKERS, KEYED_CALLS, PROTOCOL_NAMES, PROTOCOL_SYMBOL_IDX,
    walks_keys_by_value,
};
use crate::cmd_build_dispatch_judge_regexp_world::{makes_unplain, mints_regexp};
use crate::cmd_build_dispatch_judge_scan::Seen;
use crate::cmd_build_dispatch_judge_synth_error::is_synth_error_fn;

pub(crate) const NS_STATIC_CELL: &str = "__torajs_ns_static_cell";

/// The walks' answers over the placed functions the link keeps; each
/// true keeps what the walk guards.
#[derive(Default)]
pub(crate) struct UnitReads<'a> {
    pub(crate) flags: Flags,
    placed: Vec<&'a PlacedFacts>,
    /// Worked out on first ask, as the program's own answer is
    /// ([`crate::cmd_build_dispatch_judge_coerce_hooks::HookPremise`]).
    hooks_open: OnceCell<bool>,
    diag: bool,
}

/// The answers read off every call as it is folded in.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub(crate) struct Flags {
    /// A builtin constructor cell can reach the any world
    /// ([`crate::cmd_build_dispatch_judge_ctor_reach`]).
    pub(crate) ctor_cell: bool,
    /// A RegExp protocol method can be reached under an id the scan
    /// does not see ([`crate::cmd_build_dispatch_judge_regexp_unseen`]).
    pub(crate) unseen_protocol: bool,
    /// A RegExp cell can leave the typed lanes
    /// ([`crate::cmd_build_dispatch_judge_regexp_escape`]).
    pub(crate) regexp_escapes: bool,
    /// A call can leave a RegExp unplain
    /// ([`crate::cmd_build_dispatch_judge_regexp_world`]).
    pub(crate) unplain: bool,
}

impl<'a> UnitReads<'a> {
    /// Fold the calls of each function of `unit` the link keeps (`live`,
    /// by slot) into `seen`, and answer the walks over them.
    pub(crate) fn of(seen: &mut Seen, unit: &'a [PlacedFacts], live: &[bool], diag: bool) -> Self {
        // an argument the facts give no constant for is no constant
        let unknown = Operand::Value(ValueId(u32::MAX));
        let placed: Vec<&PlacedFacts> = (unit.iter())
            .filter(|p| live.get(p.slot) == Some(&true))
            .collect();
        let mut flags = Flags::default();
        for p in &placed {
            let caller = (p.symbol.as_str(), is_synth_error_fn(&p.symbol));
            for c in &p.facts.calls {
                let ops: Vec<Operand> = (c.args.iter())
                    .map(|a| a.int().map_or(unknown, Operand::ConstI64))
                    .collect();
                seen.call(caller, &c.callee, &CalleeFacts::of(&c.callee), &ops, diag);
                let was = diag.then(|| flags.clone());
                flags.call(&c.callee, &c.args);
                if was.is_some_and(|w| w != flags) {
                    eprintln!("[judge] unit: {} calls {}: {flags:?}", p.symbol, c.callee);
                }
            }
            for s in &p.facts.strings {
                let was = diag.then(|| flags.clone());
                flags.spelled(s);
                if was.is_some_and(|w| w != flags) {
                    let s = String::from_utf8_lossy(s);
                    eprintln!("[judge] unit: {} spells {s:?}: {flags:?}", p.symbol);
                }
            }
        }
        if diag {
            eprintln!("[judge] unit: {flags:?}");
        }
        UnitReads {
            flags,
            placed,
            hooks_open: OnceCell::new(),
            diag,
        }
    }

    /// The placed functions the link keeps.
    pub(crate) fn placed(&self) -> &[&'a PlacedFacts] {
        &self.placed
    }

    /// Whether a placed function can install a ToPrimitive hook
    /// ([`crate::cmd_build_dispatch_judge_coerce_hooks`]): a call whose
    /// key the facts do not pin as a literal, or a spelled hook or
    /// definer key.
    pub(crate) fn hooks_open(&self) -> bool {
        *self.hooks_open.get_or_init(|| {
            let why = self.placed.iter().find_map(|p| {
                let call =
                    (p.facts.calls.iter()).find(|c| installs(&c.callee, &c.args, c.has_body));
                let key =
                    |s: &&Vec<u8>| HOOK_KEYS.contains(&&s[..]) || DEFINER_KEYS.contains(&&s[..]);
                (call.map(|c| c.callee.as_str()))
                    .or_else(|| p.facts.strings.iter().find(key).map(|_| "a hook key"))
                    .map(|why| (p.symbol.as_str(), why))
            });
            if self.diag {
                eprintln!("[judge] unit to-primitive hooks open: {why:?}");
            }
            why.is_some()
        })
    }
}

impl Flags {
    fn call(&mut self, name: &str, args: &[Arg]) {
        let lit = |at: usize| matches!(args.get(at), Some(Arg::Lit(_)));
        self.ctor_cell |= (name == CLASS_REGISTER.0
            && !matches!(args.get(CLASS_REGISTER.1), Some(Arg::Int(t)) if *t < 0))
            || OPEN_READERS.contains(&name)
            || ((KEYED_READERS.contains(&name) || name == GET_PAIR) && !lit(1));
        self.unseen_protocol |= (name == "__torajs_symbol_well_known"
            && !matches!(args.first(), Some(Arg::Int(i)) if !PROTOCOL_SYMBOL_IDX.contains(i)))
            || KEY_WALKERS.iter().any(|p| name.starts_with(p))
            || name == REFLECT_NS
            || (name == NS_STATIC_CELL
                && walks_keys_by_value(match args.first() {
                    Some(Arg::Int(id)) => Some(*id),
                    _ => None,
                }))
            || ((KEYED_READERS.contains(&name) || KEYED_CALLS.iter().any(|p| name.starts_with(p)))
                && !lit(1));
        self.regexp_escapes |= mints_regexp(name);
        self.unplain |= makes_unplain(name);
    }

    fn spelled(&mut self, s: &[u8]) {
        self.ctor_cell |= s == CTOR_KEY;
        self.unseen_protocol |= PROTOCOL_NAMES.contains(&s) || KEY_TAKER_NAMES.contains(&s);
    }
}

/// Whether the call of `name` with `args` can install a hook, as the
/// program's own walk judges a call by the callee's role; a callee with
/// a body is judged as one of the unit's own functions.
fn installs(name: &str, args: &[Arg], has_body: bool) -> bool {
    let lit = |at: usize| matches!(args.get(at), Some(Arg::Lit(_)));
    let role = match has_body {
        true => Role::Inert,
        false => listed_role(name).unwrap_or(Role::Installer),
    };
    match role {
        Role::Inert | Role::Fresh => false,
        Role::Reader => LITERAL_KEY_READERS.contains(&name) && !lit(1),
        Role::MethodCall { mid } => !matches!(args.get(mid), Some(Arg::Int(m))
            if !(torajs_rc::ANY_METHOD_DEFINE_GETTER..=torajs_rc::ANY_METHOD_LOOKUP_SETTER)
                .contains(m)),
        Role::Keyed { key, .. } => !lit(key),
        Role::Installer => true,
    }
}

/// A reified namespace static (F9): a non-constant id is unknowable, a
/// keyed reader is called with arguments the scan does not follow.
pub(crate) fn ns_static(fname: &str, id: Option<i64>, roads: &mut Roads) {
    let Some(id) = id else {
        roads.hit(Kind::Unknown, format!("ns-static:{fname}"));
        return;
    };
    let Some(row) = torajs_rc::ns_static_meta(id) else {
        return;
    };
    let road = format!("ns-static:{}.{}", row.ns, row.name);
    if (row.ns, row.name) == ALL_DESCRIPTORS_STATIC {
        roads.hit(Kind::Yes, road.clone());
        roads.breaks(|| road);
    } else if KEYED_STATICS.contains(&(row.ns, row.name)) {
        roads.hit(Kind::RuntimeKey, format!("key:{fname}:{road}"));
        roads.breaks(|| road);
    }
}

/// The roads of one call of a placed unit function, read off its facts:
/// an argument they do not pin is no constant and no fixed key, and a
/// read's answer, which they do not follow, escapes.
pub(crate) fn unit_call(symbol: &str, name: &str, args: &[Arg], roads: &mut Roads) {
    let road = format!("unit:{symbol}:{name}");
    let int = |i: usize| args.get(i).and_then(Arg::int).map(Operand::ConstI64);
    let lit = |i: usize| matches!(args.get(i), Some(Arg::Lit(_)));
    let mut kind = None;
    if HANDOUTS.contains(&name)
        || TAGGED_HANDOUTS
            .iter()
            .any(|(n, at)| *n == name && function_tag(int(*at).as_ref()))
        || (name == "__torajs_global_ident_get"
            && matches!(args.first(), Some(Arg::Lit(k)) if CODE_GLOBALS.contains(&&k[..])))
        || SYMBOL_WALKS.contains(&name)
        || (name == WELL_KNOWN && function_species(int(0)))
    {
        kind = Some(Kind::Yes);
    }
    if FP_SOURCES
        .iter()
        .any(|(n, at)| *n == name && at.is_none_or(|i| function_tag(int(i).as_ref())))
    {
        roads.hit(Kind::Fp, road.clone());
    }
    if (MID_CARRIERS.iter()).any(|(n, mid)| *n == name && int(*mid).is_none())
        || (name == NS_STATIC_CELL && int(0).is_none())
    {
        roads.hit(Kind::Unknown, road.clone());
    }
    if name == NS_STATIC_CELL
        && let Some(Operand::ConstI64(id)) = int(0)
    {
        ns_static(symbol, Some(id), roads);
    }
    let runtime_key = (NAMED_CALLS.iter())
        .any(|&(n, mid, at)| n == name && int(mid) == Some(Operand::ConstI64(0)) && !lit(at))
        || (name == INDEX_CALL.0 && !lit(INDEX_CALL.1))
        || DESC_DEFINES.iter().any(|&(n, at)| n == name && !lit(at))
        || (name == ATTR_DEFINE.0 && !lit(ATTR_DEFINE.1))
        || name == BULK_DEFINE
        || name == REFLECT_NS
        || READS.iter().any(|&(n, at)| n == name && !lit(at));
    if runtime_key && kind.is_none() {
        kind = Some(Kind::RuntimeKey);
    }
    if let Some(kind) = kind {
        roads.hit(kind, road.clone());
        roads.breaks(|| road);
    }
}

/// Whether a well-known index may be `@@species`.
fn function_species(idx: Option<Operand>) -> bool {
    !matches!(idx, Some(Operand::ConstI64(i)) if i != SPECIES_IDX)
}

#[cfg(test)]
mod tests {
    use torajs_core::ssa::Module;
    use torajs_core::{check, lexer, parser, ssa_lower};
    use torajs_unit_build::link_facts::{Arg, Call, FnFacts};

    use torajs_unit_build::back::units::PlacedFacts;

    fn lower(src: &str) -> Module {
        let tokens = lexer::tokenize(src).expect("fixture lexes");
        let mut ast = parser::parse(src, &tokens).expect("fixture parses");
        ast.source = src.to_string();
        ast.warm_newline_cache();
        torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
        torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
        let artifacts = check::check_with_arity(&ast).expect("fixture checks");
        ssa_lower::lower_with_arity(
            &ast,
            &artifacts,
            <torajs_codegen::isa::Arm64 as torajs_codegen::isa::Isa>::FACTS,
        )
    }

    /// Whether the judgment stubs the ns-static seam of a quiet program
    /// that links one function of a unit calling `callee` with `args`.
    fn ns_static_stubbed(callee: &str, args: Vec<Arg>) -> bool {
        let m = lower("console.log(1)\n");
        let slot = m.funcs.len();
        let placed = PlacedFacts {
            slot,
            symbol: "__tm.error.76d2739757769147.f".into(),
            facts: FnFacts {
                calls: vec![Call {
                    callee: callee.into(),
                    has_body: false,
                    args,
                }],
                ..FnFacts::default()
            },
        };
        let live = vec![true; slot + 1];
        crate::cmd_build_dispatch_judge::judge(&m, &live, &[placed]).stub_ns_static
    }

    /// The unit's class register with a builtin parent tag, and its
    /// keyed read with a key the facts do not pin, reach a builtin
    /// constructor cell as the program's own would; a non-builtin
    /// heritage and a literal key do not.
    #[test]
    fn a_unit_s_calls_reach_a_constructor_cell_as_the_program_s() {
        assert!(ns_static_stubbed("__torajs_print_i64", Vec::new()));
        let register = |parent| {
            let mut args = vec![Arg::Int(1), Arg::Other, Arg::Other, Arg::Other];
            args.push(Arg::Int(parent));
            ns_static_stubbed("__torajs_anyv_class_register", args)
        };
        assert!(register(-1));
        assert!(!register(3));
        let read = |key| ns_static_stubbed("__torajs_any_member_get_tag", vec![Arg::Other, key]);
        assert!(read(Arg::Lit(b"cause".to_vec())));
        assert!(!read(Arg::Other));
    }

    /// A keyed reader static held as a value, the Reflect namespace
    /// held as a value, and the names that take one off a constructor
    /// or the global object hide a protocol id; other statics and
    /// names do not.
    #[test]
    fn a_unit_s_keyed_reader_statics_hide_a_protocol_id() {
        use super::Flags;
        use torajs_rc::ns_static::ns_static_id;
        let spelled = |s: &[u8]| {
            let mut f = Flags::default();
            f.spelled(s);
            f.unseen_protocol
        };
        let called = |name: &str, args: &[Arg]| {
            let mut f = Flags::default();
            f.call(name, args);
            f.unseen_protocol
        };
        let (get, keys) = (
            ns_static_id("Reflect", "get"),
            ns_static_id("Object", "keys"),
        );
        assert!(get >= 0 && keys >= 0);
        assert!(spelled(b"Reflect"));
        assert!(spelled(b"getOwnPropertyDescriptor"));
        assert!(called("__torajs_ns_object_reflect", &[]));
        assert!(called("__torajs_ns_static_cell", &[Arg::Int(get)]));
        assert!(!spelled(b"keys"));
        assert!(!called("__torajs_ns_static_cell", &[Arg::Int(keys)]));
    }
}
