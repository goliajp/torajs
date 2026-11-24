//! Whether a program can reach the global object as a value, asked by
//! an injection that leaves a class off a program that cannot reach it.
//!
//! A static-name member read off `globalThis` reads that one name. It
//! hands out no more than the name's value when the read never goes up
//! a prototype chain, is no callee (which would get the global object
//! as its receiver) and is no write target; everything else spelled
//! with `globalThis` may reach the object itself.

use std::collections::HashSet;

use super::super::scoped_type_decls::stream_names;
use super::super::{Ast, Expr, ExprId, StreamTypeNames};
use super::GLOBAL;
use crate::globals_table::is_known_builtin_global;
use crate::ssa_lower_call_timers::is_timer_name;

/// The program uses the global object as a value other than to read a
/// known builtin global off it directly, a read the later rewrite of
/// `globalThis` member reads turns into the bare name.
pub(in crate::ast) fn global_value_use(ast: &Ast) -> bool {
    let mut rewritten: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        if let Expr::Member { obj, name: n } = e
            && is_known_builtin_global(n)
            && n != GLOBAL
        {
            rewritten.insert(*obj);
        }
    }
    (ast.exprs.iter().enumerate()).any(|(i, e)| {
        matches!(e, Expr::Ident(g) if g == GLOBAL) && !rewritten.contains(&ExprId(i as u32))
    })
}

/// A known global that a read off the global object answers without
/// going up any prototype chain the program could have reached: the
/// runtime global object has it as an own property, or a miss throws a
/// TypeError. Before it throws, a miss walks the global object's own
/// user prototype chain, and giving the global object a prototype
/// takes using it as a value or writing it, which is judged on its own.
///
/// `globalThis` is left out because its value is the global object. The
/// six timer names are left out because the runtime puts them on the
/// global object only for a program that spells the name as an
/// identifier or a string; read only as a member name, the read misses
/// and goes on to the prototype chain.
pub(in crate::ast) fn read_without_prototype(n: &str) -> bool {
    is_known_builtin_global(n) && n != GLOBAL && !is_timer_name(n)
}

/// The expression `e` is, under any `as`, `!` or parentheses.
fn strip_as(ast: &Ast, mut e: ExprId) -> ExprId {
    while let Expr::As { expr, .. } = ast.get_expr(e) {
        e = *expr;
    }
    e
}

fn is_global(ast: &Ast, e: ExprId) -> bool {
    matches!(ast.get_expr(e), Expr::Ident(g) if g == GLOBAL)
}

/// The stream class names the program reads off `globalThis` through
/// at least one `as`, `!` or parentheses, which
/// [`super::reads_through_global_object`] does not see.
pub(in crate::ast) fn cast_reads(ast: &Ast) -> StreamTypeNames {
    let mut names = StreamTypeNames::default();
    for e in &ast.exprs {
        if let Expr::Member { obj, name } = e
            && stream_names::spelled(name)
            && matches!(ast.get_expr(*obj), Expr::As { .. })
            && is_global(ast, strip_as(ast, *obj))
        {
            names = names.with_name(name);
        }
    }
    names
}

/// The program can reach the global object as a value. A sloppy
/// program answers [`global_value_use`]: binding a sloppy function's
/// `this` and the top-level `this` spell `globalThis` after the
/// injections run, where no judgment here sees it.
pub(in crate::ast) fn reaches(ast: &Ast) -> bool {
    if !global_value_use(ast) {
        return false;
    }
    if ast.program_is_sloppy() {
        return true;
    }
    debug_assert!(each_global_chain_has_one_parent(ast));
    let mut not_read: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Call { callee: c, .. }
            | Expr::OptCall { callee: c, .. }
            | Expr::NewDynamic { callee: c, .. }
            | Expr::Assign { target: c, .. }
            | Expr::PostIncr { target: c, .. }
            | Expr::Delete { expr: c } => {
                not_read.insert(strip_as(ast, *c));
            }
            _ => {}
        }
    }
    let mut passed: HashSet<ExprId> = HashSet::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::Member { obj, name } = e else {
            continue;
        };
        // a call's callee gets the global object as its receiver, and a
        // constructor callee is judged the same way; a write,
        // `delete` among them, keeps the member shape and changes what a
        // later read off the object finds
        if not_read.contains(&ExprId(i as u32)) {
            continue;
        }
        // a direct read of a known builtin global, which the later
        // rewrite of `globalThis` member reads turns into the bare name;
        // that rewrite takes only a direct object, so a read through a
        // cast is judged by the name below
        if is_global(ast, *obj) && is_known_builtin_global(name) && name != GLOBAL {
            passed.insert(*obj);
            continue;
        }
        let g = strip_as(ast, *obj);
        if is_global(ast, g) && reads_one_name(name) {
            passed.insert(g);
        }
    }
    (ast.exprs.iter().enumerate()).any(|(i, e)| {
        matches!(e, Expr::Ident(n) if n == GLOBAL) && !passed.contains(&ExprId(i as u32))
    })
}

/// A read of `n` off the global object answers only `n`'s value: a
/// known global [`read_without_prototype`] holds for, or a stream
/// class name, which the injection puts on the global object as an own
/// property whether or not the program declares the name itself (a
/// script's top-level `var` or function of the name is that property).
fn reads_one_name(n: &str) -> bool {
    read_without_prototype(n) || stream_names::spelled(n)
}

/// No `globalThis` identifier, and no `as`, `!` or parentheses node
/// standing over one, is a child of two expressions: the judgment marks
/// the identifier node after looking through the casts above it, which
/// stands for one read only when each node on that chain has one
/// parent. One held by a statement, or left over from a rewrite, is
/// held by none.
fn each_global_chain_has_one_parent(ast: &Ast) -> bool {
    let mut seen: HashSet<ExprId> = HashSet::new();
    let mut ok = true;
    for i in 0..ast.exprs.len() {
        super::super::desugar_with::walk::for_each_expr_child(ast, ExprId(i as u32), |c| {
            if is_global(ast, strip_as(ast, c)) && !seen.insert(c) {
                ok = false;
            }
        });
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    fn reaches_src(src: &str) -> bool {
        let ast = parsed(src);
        assert!(each_global_chain_has_one_parent(&ast), "{src}");
        reaches(&ast)
    }

    #[test]
    fn a_read_of_one_name_reaches_nothing() {
        for src in [
            "console.log((globalThis as any).Math === Math);\n",
            "console.log((globalThis as any)!.JSON === JSON);\n",
            "console.log(((globalThis as any) as any).Array);\n",
            "console.log(globalThis.CompressionStream);\n",
            "console.log((globalThis as any).ReadableStream);\n",
            "if (typeof (globalThis as any).Bun !== \"undefined\") console.log(1);\n",
            "const f = (a: any, b: any) => a === b;\nconsole.log(f(Array, (globalThis as any).Array));\n",
            "console.log((globalThis satisfies any).TransformStream);\n",
            // the parser folds a string-literal key into the member read
            "console.log((globalThis as any)[\"Math\"]);\n",
            // every `globalThis` is a direct read of a known builtin
            // global, which `global_value_use` answers in any position
            "console.log(globalThis.parseInt(\"1\"));\n",
            "console.log(new (globalThis as any).Array(2).length);\n",
            // a stream class the program declares itself: the injected
            // class is still the global object's property of the name
            "class ReadableStream {}\nconsole.log((globalThis as any).ReadableStream);\n",
            "const TransformStream = 1;\nconsole.log((globalThis as any).TransformStream);\n",
        ] {
            assert!(!reaches_src(src), "{src}");
        }
    }

    #[test]
    fn every_other_use_reaches_the_object() {
        for src in [
            "const g: any = globalThis;\nconsole.log(g.Math);\n",
            "const k = \"Math\";\nconsole.log((globalThis as any)[k]);\n",
            "console.log(Object.keys(globalThis));\n",
            "function f() { return globalThis; }\nconsole.log(f());\n",
            "console.log({ g: globalThis });\n",
            "console.log(\"Math\" in globalThis);\n",
            "console.log({ ...globalThis });\n",
            "const { Math: M } = globalThis as any;\nconsole.log(M);\n",
            "console.log((globalThis as any)?.Math);\n",
            "console.log(globalThis?.Math);\n",
            // a callee gets the global object as its receiver; beside a
            // cast read, a direct read is judged by position too
            "console.log((globalThis as any).Math, globalThis.parseInt(\"1\"));\n",
            "console.log((globalThis as any).parseInt(\"1\"));\n",
            "console.log(((globalThis as any).parseInt as any)(\"1\"));\n",
            "console.log((globalThis as any).parseInt?.(\"1\"));\n",
            "console.log((globalThis as any).parseInt`1`);\n",
            // `new (E as T)` peels the cast, leaving a direct read that is
            // a constructor callee
            "console.log((globalThis as any).Math, new (globalThis as any).Array(2).length);\n",
            // a write
            "console.log((globalThis as any).JSON);\nglobalThis.Math = 1;\n",
            "(globalThis as any).Math = 1;\n",
            "((globalThis as any).Math as any) = 1;\n",
            "delete (globalThis as any).Math;\n",
            // with its own `Math` deleted, a read off the global object
            // finds a getter on Object.prototype, which hands the object out
            "Object.defineProperty(Object.prototype, \"Math\", { get() { return this; }, configurable: true });\ndelete globalThis.Math;\nconst g: any = (globalThis as any).Math;\nconsole.log(typeof g.TransformStream, typeof new CompressionStream(\"gzip\").readable);\n",
            "Object.defineProperty(Object.prototype, \"parseInt\", { get() { return this; }, configurable: true });\ndelete globalThis.parseInt;\nconst g: any = (globalThis as any).parseInt;\nconsole.log(typeof g.TransformStream, typeof new CompressionStream(\"gzip\").readable);\n",
            "(globalThis as any).NaN++;\n",
            // names off the list
            "console.log((globalThis as any).setTimeout);\n",
            "console.log((globalThis as any).nope);\n",
            "console.log((globalThis as any).self);\n",
            "console.log((globalThis as any).globalThis);\n",
            "console.log(globalThis.globalThis);\n",
        ] {
            assert!(reaches_src(src), "{src}");
        }
    }

    #[test]
    fn a_sloppy_program_keeps_the_old_answer() {
        let src = "console.log((globalThis as any).Math === Math);\n";
        let mut ast = parsed(src);
        assert!(!reaches(&ast));
        ast.sloppy_script_goal = true;
        assert!(ast.program_is_sloppy());
        assert!(reaches(&ast));
    }

    #[test]
    fn no_global_means_nothing_to_reach() {
        assert!(!reaches_src("console.log(Math.max(1, 2));\n"));
        assert!(!reaches_src("console.log(globalThis.Math);\n"));
    }

    #[test]
    fn a_global_held_twice_fails_the_parent_check() {
        let mut ast = parsed("console.log(globalThis);\n");
        let g = (0..ast.exprs.len())
            .map(|i| ExprId(i as u32))
            .find(|e| is_global(&ast, *e))
            .expect("one globalThis");
        assert!(each_global_chain_has_one_parent(&ast));
        ast.exprs.push(Expr::TypeOf { expr: g });
        assert!(!each_global_chain_has_one_parent(&ast));
    }

    #[test]
    fn a_cast_over_the_global_held_twice_fails_the_parent_check() {
        let mut ast = parsed("console.log((globalThis as any).Math);\n");
        let cast = (0..ast.exprs.len())
            .map(|i| ExprId(i as u32))
            .find(|e| matches!(ast.get_expr(*e), Expr::As { .. }))
            .expect("one cast");
        assert!(each_global_chain_has_one_parent(&ast));
        ast.exprs.push(Expr::TypeOf { expr: cast });
        assert!(!each_global_chain_has_one_parent(&ast));
    }

    #[test]
    fn cast_reads_name_only_reads_through_a_cast() {
        let ast = parsed(
            "console.log((globalThis as any).WritableStream, globalThis.ReadableStream, (globalThis as any).Math, (globalThis!).TextEncoderStream);\n",
        );
        let names = cast_reads(&ast);
        assert!(names.has("WritableStream"));
        assert!(names.has("TextEncoderStream"));
        assert!(!names.has("ReadableStream"));
        assert!(!cast_reads(&parsed("console.log(1);\n")).any());
    }

    /// The byte-string literals between `from` and the next `];` of `src`.
    fn listed(src: &str, from: &str) -> Vec<String> {
        let start = src.find(from).expect("list present");
        let end = start + src[start..].find("];").expect("list closed");
        byte_literals(&src[start..end])
    }

    fn byte_literals(src: &str) -> Vec<String> {
        src.split("b\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
            .map(str::to_string)
            .collect()
    }

    /// The runtime global object's fill list and its `MISSING_KNOWN`
    /// list are the facts [`read_without_prototype`] stands on: each
    /// name it holds for is filled or throws on a miss, and each name
    /// those tables hold is either on the list or one of a few left
    /// off on purpose. A name added to a table fails here until the
    /// list is decided for it.
    #[test]
    fn the_list_follows_the_runtime_global_object() {
        const OBJECT: &str =
            include_str!("../../../../torajs-anyvalue/src/method_value/globalthis_object.rs");
        const ERRORS: &str =
            include_str!("../../../../torajs-rc/src/builtin_proto/native_error_class.rs");
        let missing = listed(OBJECT, "const MISSING_KNOWN");
        assert_eq!(missing.len(), 10);
        let errors: Vec<String> = {
            let start = ERRORS.find("NATIVE_ERROR_FAMILY").expect("family");
            let end = start + ERRORS[start..].find("];").expect("closed");
            (ERRORS[start..end].split('"').skip(1).step_by(2))
                .map(str::to_string)
                .collect()
        };
        assert_eq!(errors.len(), 9);
        let mut tables: HashSet<String> = byte_literals(OBJECT).into_iter().collect();
        tables.extend(errors);
        for n in &missing {
            assert!(tables.contains(n), "{n}");
        }
        // the global object itself; and names the compiler knows no
        // builtin global by, so no read of them was ever passed
        let left_off = ["globalThis", "Reflect", "AggregateError", "SuppressedError"];
        for n in &tables {
            assert!(
                read_without_prototype(n) || left_off.contains(&n.as_str()),
                "{n} is on the runtime global object but not on the list"
            );
        }
        let on_list: Vec<&str> = crate::globals_table::names()
            .filter(|n| read_without_prototype(n))
            .collect();
        for n in &on_list {
            assert!(
                tables.contains(*n),
                "{n} is on the list but not on the global object"
            );
        }
        assert_eq!(on_list.len(), 46);
    }
}
