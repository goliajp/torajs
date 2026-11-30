//! The initialization of a generator's lifted local, checked against
//! the slot type the desugar gave the field.
//!
//! A generator's body is a state-machine class before anything is
//! checked: each local is a field of it, and a local the program left
//! unannotated took a type read off its initializer by syntax
//! (`desugar_generators_walkers::local_ann`). That reading is a guess.
//! Where the checker types the initializer otherwise, the store either
//! is refused (`number[]` for a map that builds strings) or is admitted
//! into a slot of the wrong layout (`number[]` for a map whose callback
//! returns `any`, read back as raw bits). The field is asked to take the
//! checker's type instead, and the driver compiles the program again
//! with the request seeded.
//!
//! Requests and answers belong to one state-machine class: a generator's
//! all-`any` twin is a class of its own, whose locals the checker types
//! under `any` parameters, and asks about apart from the original's. A
//! class is asked about at most twice. The first time, every field whose
//! guess differs is asked to take its initializer's type. A class seeded
//! with such an answer that still has a field differing (a local typed
//! off another one, which reads otherwise once that one is retyped) is
//! asked once more, as a whole ([`class_any_request`]): the next round
//! types every unannotated lifted local of that class `any`, which no
//! store differs from, and leaves every other class as it was.
//!
//! A slot whose type already mentions `any` is left as it is: such a
//! field holds whatever the initializer builds. A field the program
//! annotated is no guess and is not asked about: its store is checked
//! against the annotation as any binding's is.

use crate::ast::type_ann::kw;
use crate::ast::{Ast, ExprId, PropKey};
use crate::check::{Checker, Type};

/// The request that types lifted local `field` of iterator class
/// `class` as `ann`, the type the checker gave its initializer.
pub(crate) fn guessed_field_request(class: &str, field: &str, ann: &str) -> String {
    format!("{class}.{field}={ann}")
}

/// The request that types every unannotated lifted local of iterator
/// class `class` as `any`. It starts with `!`, which no class, function
/// or field request does, so no `<class>.<field>=` prefix reads it.
pub(crate) fn class_any_request(class: &str) -> String {
    format!("!{class}")
}

/// Whether `ast` was seeded with an answer typing a field of `class`.
fn class_answered(ast: &Ast, class: &str) -> bool {
    let prefix = format!("{class}.");
    (ast.recompile_requests.iter())
        .any(|r| r.strip_prefix(&prefix).is_some_and(|f| f.contains('=')))
}

/// Whether the store `eid` of `value` (typed `value_ty`) into `field`
/// (declared `field_ty`) of class `obj` is a lifted local's
/// initialization whose slot type differs from the initializer's: true
/// leaves the store to the next compile, which types the field by the
/// request this writes: the field's own the first time `class` is asked
/// about, the whole class's once it was answered.
pub(super) fn asks_field_type(
    checker: &mut Checker,
    ast: &Ast,
    (eid, obj): (ExprId, &Type),
    (field, field_ty): (&str, &Type),
    (value, value_ty): (ExprId, &Type),
) -> bool {
    if !ast.lifted_init_assigns.contains(&eid) {
        return false;
    }
    let Type::ClassRef(class) = obj else {
        return false;
    };
    let guessed = (class.to_string(), PropKey::from(field));
    if ast.field_modifiers.lifted_annotated.contains(&guessed) {
        return false;
    }
    if mentions_any(field_ty) || iterator_class(ast, field_ty) {
        return false;
    }
    let init_ty =
        crate::check_stmt_let_decl::widen_binding_ty(checker, ast, value, None, value_ty.clone());
    let init_ty = match init_ty {
        Type::Void => Type::Undefined,
        t => t,
    };
    if init_ty == *field_ty || iterator_class(ast, &init_ty) {
        return false;
    }
    let key = if class_answered(ast, class) {
        class_any_request(class)
    } else {
        guessed_field_request(class, field, &slot_ann(checker, &init_ty))
    };
    if ast.recompile_requests.contains(&key) {
        return false;
    }
    checker.recompile_requests.insert(key);
    true
}

thread_local! {
    /// The refusals of the stores this round asked to retype, by message.
    static HELD: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The refusal of the store of a `value_ty` into `field`, a `field_ty`
/// slot. When the store `asked` for the field to be retyped, the
/// refusal is held: reported as written when the round is refused for
/// another error too, so the program reads the error it always did;
/// alone, it stands for the request, and the next round checks the
/// store again.
pub(super) fn refusal(asked: bool, field: &str, field_ty: &Type, value_ty: &Type) -> String {
    let message = format!(
        "type mismatch assigning to `{field}`: field is {field_ty:?}, value is {value_ty:?}"
    );
    if asked {
        HELD.with(|h| h.borrow_mut().push(message.clone()));
    }
    message
}

/// Whether a round of `checker` with `errors` is refused, which the
/// refusals it held do not do alone: such a round asked for requests
/// `ast` was not seeded with, and the next one checks those stores
/// again. Takes the round's held refusals.
pub(crate) fn refuses(checker: &Checker, ast: &Ast, errors: &[String]) -> bool {
    let held = HELD.with(|h| std::mem::take(&mut *h.borrow_mut()));
    let asked = !(checker.recompile_requests).is_subset(&ast.recompile_requests);
    !errors.is_empty() && !(asked && errors.iter().all(|e| held.contains(e)))
}

/// The field annotation that reads back as `ty`, or `any` for a type
/// no annotation spells.
fn slot_ann(checker: &Checker, ty: &Type) -> String {
    let ann = crate::check_type_to_ann::field_ann(ty);
    let back = crate::check_type_ann::resolve_type_ann_field(
        &ann,
        &checker.aliases,
        &[],
        &checker.generic_alias_decls,
    );
    if back.as_ref() == Some(ty) {
        ann
    } else {
        kw::any()
    }
}

/// A generator's iterator class, which the twin requests retype
/// (`twin_field`), not this one.
fn iterator_class(ast: &Ast, ty: &Type) -> bool {
    let class = match ty {
        Type::ClassRef(c) => c,
        Type::Nullable(inner, _) => match &**inner {
            Type::ClassRef(c) => c,
            _ => return false,
        },
        _ => return false,
    };
    ast.generator_machine_classes.contains(class)
        || (ast.generator_factory_classes.values()).any(|c| c == class)
}

/// Whether `any` appears anywhere in `ty`.
fn mentions_any(ty: &Type) -> bool {
    match ty {
        Type::Any => true,
        Type::Array(t) | Type::Promise(t) | Type::Rest(t) | Type::MapIter(t) => mentions_any(t),
        Type::Nullable(t, _) => mentions_any(t),
        Type::Map(k, v) | Type::Dict(k, v) => mentions_any(k) || mentions_any(v),
        Type::Function(args, ret) => args.iter().any(mentions_any) || mentions_any(ret),
        Type::Struct(fields) => fields.iter().any(|(_, t)| mentions_any(t)),
        Type::Union(members) => members.iter().any(mentions_any),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::mentions_any;
    use crate::check::Type;

    #[test]
    fn any_inside_a_container_counts() {
        let arr = |t: Type| Type::Array(Box::new(t));
        assert!(mentions_any(&arr(Type::Any)));
        assert!(mentions_any(&Type::Promise(Box::new(Type::Any))));
        assert!(mentions_any(&Type::Function(
            vec![Type::Number],
            Box::new(Type::Any)
        )));
        assert!(!mentions_any(&arr(arr(Type::Number))));
        assert!(!mentions_any(&Type::Function(
            vec![],
            Box::new(Type::String)
        )));
    }
}
