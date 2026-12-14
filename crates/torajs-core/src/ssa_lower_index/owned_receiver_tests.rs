use crate::ssa::{
    BinOp, BlockId, Function, GlobalTarget, IPred, Inst, InstKind, Module, Operand, RuntimeStatic,
    TargetFacts, Terminator, Type,
};

const CLASS: &str = "class D { x = 3; }";
const KEY: &str = "function key(): string { console.log('key'); return 'x'; }";
const GET: &str = "__torajs_any_member_get_pair";
const ACCESSOR: &str = "__torajs_any_accessor_get";
const TAKE: &str = "__torajs_throw_take";

fn lower(source: &str) -> Module {
    let tokens = crate::lexer::tokenize(source).expect("lexes");
    let mut ast = crate::parser::parse(source, &tokens).expect("parses");
    ast.source = source.to_owned();
    ast.warm_newline_cache();
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    let (artifacts, _) = crate::check::check_with_arity_warn(&ast).expect("checks");
    crate::ssa_lower::lower_with_arity(&ast, &artifacts, TargetFacts::default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Site(BlockId, usize);

struct Body<'a> {
    module: &'a Module,
    function: &'a Function,
}

impl<'a> Body<'a> {
    fn new(module: &'a Module, name: &str) -> Self {
        let function = module
            .funcs
            .iter()
            .find(|function| function.name.as_str() == name)
            .expect("fixture function");
        Self { module, function }
    }

    fn instructions(&self) -> impl Iterator<Item = (Site, &'a Inst)> + '_ {
        self.function.blocks.iter().flat_map(|block| {
            block
                .insts
                .iter()
                .enumerate()
                .map(move |(index, inst)| (Site(block.id, index), inst))
        })
    }

    fn site(&self, predicate: impl Fn(&Inst) -> bool) -> Site {
        let mut sites = self.instructions().filter(|(_, inst)| predicate(inst));
        let (site, _) = sites.next().expect("fixture instruction");
        assert!(sites.next().is_none(), "ambiguous fixture instruction");
        site
    }

    fn at(&self, Site(block, index): Site) -> &'a Inst {
        &self.function.blocks[block.0 as usize].insts[index]
    }

    fn definition(&self, operand: Operand) -> Option<&'a InstKind> {
        let Operand::Value(value) = operand else {
            return None;
        };
        self.instructions()
            .find(|(_, inst)| inst.result == Some(value))
            .map(|(_, inst)| &inst.kind)
    }

    fn value_at(&self, site: Site) -> Operand {
        Operand::Value(self.at(site).result.expect("fixture result"))
    }

    fn call<'i>(&self, inst: &'i Inst) -> Option<(&'a str, &'i [Operand])> {
        let InstKind::Call(callee, args) = &inst.kind else {
            return None;
        };
        let name = self.module.funcs[callee.fid().0 as usize].name.as_str();
        Some((name, args))
    }

    fn call_site(&self, name: &str) -> Site {
        self.site(|inst| self.call(inst).is_some_and(|(callee, _)| callee == name))
    }

    fn boxed_receiver(&self, probe: Site) -> (Site, Operand) {
        let (_, args) = self.call(self.at(probe)).expect("keyed probe");
        let boxed = args[0];
        let site = self.site(|inst| inst.result.map(Operand::Value) == Some(boxed));
        let InstKind::BoxAny(tag, receiver @ Operand::Value(value)) = self.at(site).kind else {
            panic!(
                "keyed probe did not borrow a typed receiver: {:?}",
                self.at(site)
            );
        };
        assert_eq!(tag, torajs_abi::AnySlotTag::Heap as i64);
        assert!(matches!(
            self.function.values[value.0 as usize].ty,
            Type::Obj(_)
        ));
        (site, receiver)
    }

    fn fresh_receiver(&self) -> (Site, Operand) {
        let site = self.call_site("__new_D");
        (site, self.value_at(site))
    }

    fn settles(&self, inst: &Inst, receiver: Operand) -> bool {
        if let InstKind::Call(target, args) = &inst.kind {
            let callee = self.module.funcs[target.fid().0 as usize].name.as_str();
            return args.as_slice() == [receiver]
                && (self.module.class_drop_fns.contains(&target.fid())
                    || callee == "__torajs_value_drop_heap");
        }
        let InstKind::Store(count, ptr, 0) = inst.kind else {
            return false;
        };
        if ptr != receiver {
            return false;
        }
        let Some(InstKind::BinOp(BinOp::Sub, old, Operand::ConstI32(1))) = self.definition(count)
        else {
            return false;
        };
        self.definition(*old) == Some(&InstKind::Load(Type::I32, receiver, 0))
    }

    fn takes_any(&self, inst: &Inst, value: Operand) -> bool {
        matches!(inst.kind, InstKind::RcIncAny(arg) if arg == value)
            || self.call(inst).is_some_and(|(name, args)| {
                matches!(name, "__torajs_anyv_retain" | "__torajs_anyv_rc_inc") && args == [value]
            })
    }

    fn drops_box(&self, inst: &Inst, value: Operand) -> bool {
        matches!(inst.kind, InstKind::RcDecAny(arg) if arg == value)
            || self.call(inst).is_some_and(|(name, args)| {
                matches!(name, "__torajs_anyv_rc_dec" | "__torajs_value_drop_heap")
                    && args == [value]
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Key,
    Probe,
    Getter,
    DataResult,
    GetterResult,
    Join,
    Release,
    Catch,
    ReadField,
    WriteField,
}

fn known_branch(body: &Body<'_>, cond: Operand, live: Operand) -> Option<bool> {
    match cond {
        Operand::ConstBool(value) => return Some(value),
        Operand::ConstI64(0) => return Some(false),
        Operand::ConstI64(1) => return Some(true),
        _ => {}
    }
    match body.definition(cond)? {
        InstKind::ICmp(pred @ (IPred::Eq | IPred::Ne), left, right) => {
            let other = if *left == live {
                *right
            } else if *right == live {
                *left
            } else {
                return None;
            };
            let absent = matches!(other, Operand::ConstPtrNull | Operand::ConstI64(0))
                || matches!(
                    body.definition(other),
                    Some(InstKind::GlobalRef(GlobalTarget::Runtime(
                        RuntimeStatic::UndefCell
                    )))
                );
            absent.then_some(*pred == IPred::Ne)
        }
        InstKind::BinOp(BinOp::Or, left, right) => {
            Some(known_branch(body, *left, live)? || known_branch(body, *right, live)?)
        }
        _ => None,
    }
}

fn paths(
    body: &Body<'_>,
    start: Site,
    receiver: Operand,
    events: impl Fn(Site, &Inst) -> Option<Step>,
) -> Vec<Vec<Step>> {
    let mut pending = vec![(Site(start.0, start.1 + 1), 0, Vec::new())];
    let mut finished = Vec::new();
    while let Some((Site(id, offset), depth, mut history)) = pending.pop() {
        assert!(
            depth < body.function.blocks.len(),
            "loop in ownership fixture"
        );
        let block = &body.function.blocks[id.0 as usize];
        for (index, inst) in block.insts.iter().enumerate().skip(offset) {
            if body.settles(inst, receiver) {
                history.push(Step::Release);
            } else if let Some(step) = events(Site(id, index), inst) {
                history.push(step);
            }
        }
        let next = |block| (Site(block, 0), depth + 1, history.clone());
        match block.term {
            Terminator::Br(block) => pending.push(next(block)),
            Terminator::CondBr {
                cond,
                then_blk,
                else_blk,
            } => {
                let known = known_branch(body, cond, receiver);
                if known != Some(false) {
                    pending.push(next(then_blk));
                }
                if known != Some(true) {
                    pending.push(next(else_blk));
                }
            }
            Terminator::Ret(_) | Terminator::Unreachable => finished.push(history),
        }
    }
    finished
}

fn stored_result(body: &Body<'_>, value: Operand) -> (Site, Operand) {
    let site =
        body.site(|inst| matches!(inst.kind, InstKind::Store(stored, _, 0) if stored == value));
    let InstKind::Store(_, slot, _) = body.at(site).kind else {
        unreachable!();
    };
    (site, slot)
}

fn result_sites(body: &Body<'_>, probe: Site, getter: Site) -> [(Site, Step); 3] {
    let getter_value = body.value_at(getter);
    assert!(
        !body
            .instructions()
            .any(|(_, inst)| body.takes_any(inst, getter_value))
    );
    let (getter_store, slot) = stored_result(body, getter_value);

    let pair_tag = body.value_at(probe);
    let (_, getter_args) = body.call(body.at(getter)).expect("accessor call");
    let pair_value = getter_args[2];
    let encoded = body.call_site_for("__torajs_anyv_box_from_pair", &[pair_tag, pair_value]);
    let retained = body.call_site_for("__torajs_anyv_retain", &[body.value_at(encoded)]);
    let (data_store, data_slot) = stored_result(body, body.value_at(retained));
    assert_eq!(data_slot, slot);
    let join = body.site(|inst| inst.kind == InstKind::Load(Type::Any, slot, 0));
    [
        (getter_store, Step::GetterResult),
        (data_store, Step::DataResult),
        (join, Step::Join),
    ]
}

impl Body<'_> {
    fn call_site_for(&self, name: &str, operands: &[Operand]) -> Site {
        self.site(|inst| self.call(inst) == Some((name, operands)))
    }
}

fn assert_releases(paths: &[Vec<Step>]) {
    assert!(!paths.is_empty(), "fixture path missing");
    for path in paths {
        let releases = path.iter().filter(|step| **step == Step::Release).count();
        assert_eq!(releases, 1, "typed receiver release count on {path:?}");
    }
}

fn getter_site(body: &Body<'_>, probe: Site) -> Site {
    let (_, probe_args) = body.call(body.at(probe)).expect("keyed probe call");
    body.site(|inst| {
        body.call(inst)
            .is_some_and(|(name, args)| name == ACCESSOR && args[..2] == probe_args[..2])
    })
}

fn owned_paths(body: &Body<'_>, key: &str) -> Vec<Vec<Step>> {
    let probe = body.call_site(GET);
    let getter = getter_site(body, probe);
    let (boxed, receiver) = body.boxed_receiver(probe);
    assert_eq!(receiver, body.fresh_receiver().1);

    let results = result_sites(body, probe, getter);
    let mut marks = vec![
        (body.call_site(key), Step::Key),
        (probe, Step::Probe),
        (getter, Step::Getter),
    ];
    marks.extend(results);
    let catch = body
        .instructions()
        .find(|(_, inst)| body.call(inst).is_some_and(|(name, _)| name == TAKE));
    if let Some((site, _)) = catch {
        marks.push((site, Step::Catch));
    }
    let boxed_value = body.value_at(boxed);
    eprintln!(
        "{} receiver {receiver:?}, box {boxed:?}, {:?}",
        body.function.name, marks
    );
    paths(body, boxed, receiver, |site, inst| {
        assert!(
            !body.drops_box(inst, boxed_value),
            "borrowed box dropped at {site:?}"
        );
        marks
            .iter()
            .find(|(candidate, _)| *candidate == site)
            .map(|(_, step)| *step)
    })
}

fn assert_owned_results(paths: &[Vec<Step>]) {
    use Step::{DataResult, Getter, GetterResult, Join, Key, Probe, Release};
    assert_releases(paths);
    let data = [Key, Probe, DataResult, Join, Release];
    let accessor = [Key, Probe, Getter, GetterResult, Join, Release];
    assert!(paths.iter().any(|path| path == &data), "{paths:?}");
    assert!(paths.iter().any(|path| path == &accessor), "{paths:?}");
    for path in paths.iter().filter(|path| path.contains(&Join)) {
        assert!(path == &data || path == &accessor, "{path:?}");
    }
}

#[test]
fn u1_owned_receiver_success() {
    let module = lower(&format!(
        "{CLASS}
{KEY}
console.log(new D()[key()]);"
    ));
    assert_owned_results(&owned_paths(&Body::new(&module, "main"), "key"));
}

#[test]
fn u1_owned_receiver_throw() {
    use Step::{Catch, Getter, Key, Probe, Release};
    let key_source = format!(
        "{CLASS}
function bad(): string {{ console.log('bad'); throw 'k'; }}
         try {{ console.log(new D()[bad()]); }} catch (e) {{ console.log(e); }}"
    );
    let get_source = format!(
        "class D {{ get x(): number {{ console.log('get'); throw 'g'; }} }}
{KEY}
         try {{ console.log(new D()[key()]); }} catch (e) {{ console.log(e); }}"
    );
    for (source, key, expected) in [
        (key_source, "bad", &[Key, Release, Catch][..]),
        (get_source, "key", &[Key, Probe, Getter, Release, Catch][..]),
    ] {
        let module = lower(&source);
        let body = Body::new(&module, "main");
        let paths = owned_paths(&body, key);
        assert_releases(&paths);
        assert!(
            paths.iter().any(|path| path.as_slice() == expected),
            "{paths:?}"
        );
        for path in paths.iter().filter(|path| path.contains(&Catch)) {
            assert!(
                path.ends_with(&[Release, Catch]),
                "catch before cleanup: {path:?}"
            );
        }
    }
}

fn assert_parameter_borrow() {
    let source = format!(
        "{CLASS}
{KEY}
function read(d: D): any {{ return d[key()]; }}
         console.log(read(new D()));"
    );
    let module = lower(&source);
    let body = Body::new(&module, "read");
    let probe = body.call_site(GET);
    let (boxed, receiver) = body.boxed_receiver(probe);
    let param = Operand::Value(body.function.params[0]);
    if receiver != param {
        let Some(InstKind::Load(Type::Obj(_), slot, 0)) = body.definition(receiver) else {
            panic!("borrowed receiver is not read from its parameter");
        };
        body.site(|inst| inst.kind == InstKind::Store(param, *slot, 0));
    }
    let boxed_value = body.value_at(boxed);
    let paths = paths(&body, boxed, receiver, |site, inst| {
        assert!(
            !body.drops_box(inst, boxed_value),
            "borrowed box dropped at {site:?}"
        );
        (site == probe).then_some(Step::Probe)
    });
    assert!(paths.iter().any(|path| path.contains(&Step::Probe)));
    assert!(
        paths.iter().all(|path| !path.contains(&Step::Release)),
        "{paths:?}"
    );
}

fn assert_shared_pin() {
    use Step::{ReadField, Release, WriteField};
    let source = "class D { x = 3; constructor() { console.log('recv'); } }
                  console.log(new D().x += 1);";
    let module = lower(source);
    let body = Body::new(&module, "main");
    let (constructed, receiver) = body.fresh_receiver();
    let write = body.site(|inst| {
        matches!(inst.kind, InstKind::Store(_, ptr, offset) if ptr == receiver && offset == crate::ssa_lower::OBJ_HEADER_SIZE)
    });
    let InstKind::Store(value, _, offset) = body.at(write).kind else {
        unreachable!();
    };
    let Some(InstKind::BinOp(BinOp::Add, before, Operand::ConstI64(1))) = body.definition(value)
    else {
        panic!("compound update did not use the field's prior value");
    };
    assert_eq!(
        body.definition(*before),
        Some(&InstKind::Load(Type::I64, receiver, offset))
    );
    let Operand::Value(prior) = *before else {
        unreachable!();
    };
    let read = body.site(|inst| inst.result == Some(prior));
    eprintln!(
        "shared pin receiver {receiver:?}, construct {constructed:?}, read {read:?}, write {write:?}"
    );
    let paths = paths(&body, constructed, receiver, |site, _| match site {
        site if site == read => Some(ReadField),
        site if site == write => Some(WriteField),
        _ => None,
    });
    assert!(
        paths.iter().any(|path| path.contains(&WriteField)),
        "{paths:?}"
    );
    for path in paths.iter().filter(|path| path.contains(&WriteField)) {
        assert_eq!(path, &[ReadField, WriteField, Release]);
    }
}

#[test]
fn u1_owned_receiver_borrow() {
    assert_parameter_borrow();
    assert_shared_pin();
}

#[test]
fn u1_owned_receiver_alias() {
    for class in [
        "class D { v = 3; get x(): D { return this; } }",
        "class C { v = 3; } class D { child = new C(); get x(): C { return this.child; } }",
        "class C { v = 3; } class D { x = new C(); }",
    ] {
        let source = format!("{class}\n{KEY}\nconst alias = new D()[key()]; console.log(alias.v);");
        let module = lower(&source);
        assert_owned_results(&owned_paths(&Body::new(&module, "main"), "key"));
    }
}
