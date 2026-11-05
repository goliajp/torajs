use super::hoist_scoped_type_decls;
use crate::ast::{Ast, Expr, Stmt};

fn hoisted(src: &str) -> Ast {
    let toks = crate::lexer::tokenize(src).expect("lex");
    let mut ast = crate::parser::parse(src, &toks).expect("parse");
    hoist_scoped_type_decls(&mut ast);
    ast
}

/// Every `let` annotation in the program, by binding name, wherever it
/// sits (nested statement lists and arrow bodies included).
fn let_anns(ast: &Ast) -> Vec<(String, Option<String>)> {
    fn walk(stmts: &[Stmt], out: &mut Vec<(String, Option<String>)>) {
        for s in stmts {
            if let Stmt::LetDecl { name, type_ann, .. } = s {
                out.push((name.clone(), type_ann.clone()));
            }
            crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| walk(inner, out));
        }
    }
    let mut out = Vec::new();
    walk(&ast.stmts, &mut out);
    for e in &ast.exprs {
        if let Expr::ArrowFn { body, .. } = e {
            walk(body, &mut out);
        }
    }
    out
}

fn ann_of(ast: &Ast, binding: &str) -> String {
    let_anns(ast)
        .into_iter()
        .find(|(n, _)| n == binding)
        .and_then(|(_, a)| a)
        .unwrap_or_else(|| panic!("no annotated binding {binding}"))
}

fn top_type_names(ast: &Ast) -> Vec<String> {
    ast.stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::TypeDecl { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_nested_declaration_shadows_the_outer_one_in_its_scope_only() {
    let ast = hoisted(
        "type K = string;
         function f(): number { type K = number; const x: K = 41; return x + 1; }
         const s: K = \"a\";
         { type K = boolean; const b: K = true; { const c: K[] = []; } }",
    );
    assert_eq!(ann_of(&ast, "s"), "K");
    assert_eq!(ann_of(&ast, "x"), "K$$scope1");
    assert_eq!(ann_of(&ast, "b"), "K$$scope2");
    assert_eq!(ann_of(&ast, "c"), "K$$scope2[]");
    assert_eq!(top_type_names(&ast), ["K", "K$$scope1", "K$$scope2"]);
}

#[test]
fn a_function_signature_sees_its_body_declarations() {
    let ast = hoisted(
        "function f(p: P): R { interface P { v: number } type R = P[]; const q: R = [p]; return q; }",
    );
    let Some(Stmt::FnDecl {
        params,
        return_type,
        ..
    }) = ast.stmts.first()
    else {
        panic!("fn first")
    };
    assert_eq!(params[0].type_ann.as_deref(), Some("P$$scope1"));
    assert_eq!(return_type.as_deref(), Some("R$$scope1"));
    assert_eq!(ann_of(&ast, "q"), "R$$scope1");
    let r = ast.stmts.iter().find_map(|s| match s {
        Stmt::TypeDecl { name, fields, .. } if name == "R$$scope1" => Some(fields[0].1.clone()),
        _ => None,
    });
    assert_eq!(r.as_deref(), Some("P$$scope1[]"));
}

#[test]
fn a_type_parameter_shadows_a_nested_declaration() {
    let ast = hoisted(
        "function f() { type T = number; function g<T>(x: T): T { const y: T = x; return y; } const z: T = 1; }",
    );
    assert_eq!(ann_of(&ast, "y"), "T");
    assert_eq!(ann_of(&ast, "z"), "T$$scope1");
}

#[test]
fn a_declaration_naming_an_enclosing_type_parameter_stays_put() {
    let ast = hoisted("function f<T>(x: T) { type Pair = T[]; const p: Pair = [x]; }");
    assert_eq!(ann_of(&ast, "p"), "Pair");
    assert_eq!(top_type_names(&ast), Vec::<String>::new());
}

#[test]
fn a_declaration_that_stays_put_still_shadows_an_outer_one() {
    let ast = hoisted(
        "function f() { type Pair = string; function g<T>(x: T) { type Pair = T[]; const p: Pair = [x]; } const q: Pair = \"\"; }",
    );
    assert_eq!(ann_of(&ast, "p"), "Pair");
    assert_eq!(ann_of(&ast, "q"), "Pair$$scope1");
}

#[test]
fn arrow_bodies_and_switch_clauses_are_scopes() {
    let ast = hoisted(
        "const h = (n: number) => { type N = string; const m: N = \"\" + n; return m; };
         switch (1) { case 1: type S = number; break; default: const t: S = 2; }",
    );
    assert_eq!(ann_of(&ast, "m"), "N$$scope1");
    assert_eq!(ann_of(&ast, "t"), "S$$scope1");
}

#[test]
fn type_query_reads_the_binding_in_scope() {
    let ast = hoisted(
        "class C { x: number = 1 }
         let v = 5
         const o = { a: 1, b: \"s\" }
         function f(x: number) { return x * 2 }
         function g(v: string) { const s: typeof v = v; return s }
         function h() { const v = true; const t: typeof v = v; return t }
         const w: typeof v = 6
         const p: typeof o = o
         const k: typeof f = f
         const cs: (typeof C)[] = [C]
         const i: InstanceType<typeof C> = new C()
         const n: typeof nowhere | null = null",
    );
    assert_eq!(ann_of(&ast, "w"), "number");
    assert_eq!(ann_of(&ast, "p"), "__inlobj(a:number|b:string)");
    assert_eq!(ann_of(&ast, "k"), "__fn(number)->(number)");
    assert_eq!(ann_of(&ast, "s"), "string");
    assert_eq!(ann_of(&ast, "t"), "boolean");
    assert_eq!(ann_of(&ast, "cs"), "any[]");
    assert_eq!(ann_of(&ast, "i"), "C");
    assert_eq!(ann_of(&ast, "n"), "__nullable(any)");
}

#[test]
fn a_nested_alias_of_a_query_reads_its_own_scope() {
    let ast = hoisted(
        "const o = 1
         function f() { const o = \"s\"; type T = typeof o; const t: T = o; return t }",
    );
    assert_eq!(ann_of(&ast, "t"), "T$$scope1");
    let fields = ast.stmts.iter().find_map(|s| match s {
        Stmt::TypeDecl { name, fields, .. } if name == "T$$scope1" => Some(fields.clone()),
        _ => None,
    });
    assert_eq!(fields.expect("hoisted")[0].1, "string");
}

#[test]
fn unanswerable_lone_query_keeps_the_initializer_type() {
    let ast = hoisted("let u = Math.random()\nconst y: typeof u = u\n");
    let y = let_anns(&ast).into_iter().find(|(n, _)| n == "y");
    assert_eq!(y, Some(("y".to_string(), None)));
}

fn params_of(ast: &Ast, f: &str) -> (Vec<Option<String>>, Option<String>) {
    ast.stmts
        .iter()
        .find_map(|s| match s {
            Stmt::FnDecl {
                name,
                params,
                return_type,
                ..
            } if name == f => Some((
                params.iter().map(|p| p.type_ann.clone()).collect(),
                return_type.clone(),
            )),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no function {f}"))
}

fn hoisted_fields(ast: &Ast, name: &str) -> String {
    ast.stmts
        .iter()
        .find_map(|s| match s {
            Stmt::TypeDecl {
                name: n, fields, ..
            } if n == name => Some(fields[0].1.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no declaration {name}"))
}

#[test]
fn a_parameter_query_reads_the_parameter_scope_and_the_return_the_body() {
    let ast = hoisted(
        "const x = \"s\"
         function f(a: typeof x, b: number): typeof x { const x = [1, 2]; const c: typeof b = b; return x }
         function g(a: typeof x): typeof x { var x = 1; return a + x }",
    );
    let (params, ret) = params_of(&ast, "f");
    assert_eq!(params[0].as_deref(), Some("string"));
    assert_eq!(ret.as_deref(), Some("number[]"));
    assert_eq!(ann_of(&ast, "c"), "number");
    let (params, ret) = params_of(&ast, "g");
    assert_eq!(params[0].as_deref(), Some("string"));
    assert_eq!(ret.as_deref(), Some("string"));
}

#[test]
fn a_signature_name_declared_outside_reads_the_outer_declaration() {
    let ast = hoisted(
        "type T = string
         function f(a: T, b: U): T { type T = number; type U = boolean; const n: T = 1; return a + n }
         function g<V>(a: V) { type V = number; return a }",
    );
    let (params, ret) = params_of(&ast, "f");
    assert_eq!(params[0].as_deref(), Some("T"));
    assert_eq!(params[1].as_deref(), Some("U$$scope1"));
    assert_eq!(ret.as_deref(), Some("T"));
    assert_eq!(ann_of(&ast, "n"), "T$$scope1");
    assert_eq!(params_of(&ast, "g").0[0].as_deref(), Some("V"));
}

#[test]
fn a_query_finds_a_var_declared_in_a_nested_block() {
    let ast = hoisted(
        "function f(c: boolean) { const t: typeof v = \"q\"; if (c) { var v = \"s\" } for (;;) { var w = 1; break } const u: typeof w = 2; return t }",
    );
    assert_eq!(ann_of(&ast, "t"), "string");
    assert_eq!(ann_of(&ast, "u"), "number");
}

#[test]
fn an_alias_chain_over_a_query_moves_as_a_whole() {
    let ast = hoisted(
        "type A = boolean
         function f() { const x = \"s\"; type A = typeof x; type B = A; { type C = B[]; const c: C = [x] } const b: B = x; return b }",
    );
    assert_eq!(ann_of(&ast, "b"), "B$$scope1");
    assert_eq!(hoisted_fields(&ast, "A$$scope1"), "string");
    assert_eq!(hoisted_fields(&ast, "B$$scope1"), "A$$scope1");
    assert_eq!(hoisted_fields(&ast, "C$$scope1"), "B$$scope1[]");
    assert_eq!(ann_of(&ast, "c"), "C$$scope1");
}

#[test]
fn a_type_of_the_same_name_leaves_the_query_alone() {
    let ast = hoisted(
        "function f() { type v = number; const v = \"s\"; const t: typeof v = v; const n: v = 1; return t }",
    );
    assert_eq!(ann_of(&ast, "t"), "string");
    assert_eq!(ann_of(&ast, "n"), "v$$scope1");
}

#[test]
fn a_query_answer_is_spelled_where_its_binding_is_declared() {
    let ast = hoisted(
        "const a: string = \"h\"; const b: typeof a = a
         type T = string; const s: T = \"s\"
         function f() { const a: number = 1.5; const c: typeof b = b; return c }
         function g() { const n: number = 2; type T = typeof n; const t: T = n; const d: typeof s = s; return d + t }",
    );
    assert_eq!(ann_of(&ast, "c"), "string");
    assert_eq!(ann_of(&ast, "d"), "T");
    assert_eq!(ann_of(&ast, "t"), "T$$scope1");
}

#[test]
fn yield_and_split_bindings_shadow_an_outer_name() {
    let ast = hoisted(
        "const v: number = 1.5
         function* g() { const v = yield 1; const w: typeof v = v; const x: typeof v[] = [v] }
         function h(s: string) { for (const v of s.split(\",\")) { const y: typeof v[] = [v] } }",
    );
    assert_eq!(ann_of(&ast, "x"), "any[]");
    assert_eq!(ann_of(&ast, "y"), "any[]");
    let w = let_anns(&ast).into_iter().find(|(n, _)| n == "w");
    assert_eq!(w, Some(("w".to_string(), None)));
}

#[test]
fn a_parameter_query_sees_the_body_functions_and_classes() {
    let ast = hoisted(
        "function g(n: number): number { return n }
         function f(cb: typeof g, d: typeof z) { function g(s: string): string { return s } const z = 1; return cb(\"x\") }",
    );
    let (params, _) = params_of(&ast, "f");
    assert_eq!(params[0].as_deref(), Some("__fn(string)->(string)"));
    assert_eq!(params[1].as_deref(), Some("any"));
}

#[test]
fn a_signature_query_reads_the_function_scopes_from_outside_too() {
    let ast = hoisted(
        "const x: string = \"s\"; const r: string = \"t\"
         function g(x: number, y: typeof x): number { return x + y }
         function p(): typeof r { const r: number = 1.5; return r }
         const h: typeof g = g; const q: typeof p = p",
    );
    assert_eq!(ann_of(&ast, "h"), "__fn(number|number)->(number)");
    assert_eq!(ann_of(&ast, "q"), "__fn()->(number)");
}

#[test]
fn a_for_head_query_sees_the_head_bindings() {
    let ast = hoisted(
        "const i: string = \"a\"\nfor (let i: number = 0, j: typeof i = 0; j < 2; j++) {}\n",
    );
    assert_eq!(ann_of(&ast, "j"), "number");
}

#[test]
fn a_body_function_in_the_parameter_scope_spells_with_the_body_names() {
    let ast = hoisted(
        "type U = string; const seed: number = 1
         function f(cb: typeof g) { type U = typeof seed; function g(k: U): U { return k } return cb(3) }",
    );
    let (params, _) = params_of(&ast, "f");
    assert_eq!(params[0].as_deref(), Some("__fn(U$$scope1)->(U$$scope1)"));
}

#[test]
fn a_block_var_typed_by_a_block_type_reads_its_initializer() {
    let ast = hoisted(
        "type T = string; const q: number = 3
         function f() { { type T = typeof q; var v: T = 4 } const w: typeof v = v; return w }",
    );
    let w = let_anns(&ast).into_iter().find(|(n, _)| n == "w");
    assert_eq!(w, Some(("w".to_string(), None)));
}

#[test]
fn a_signature_read_from_outside_does_not_spell_a_body_type() {
    let ast = hoisted(
        "type U = string; const seed: number = 2
         function p(): typeof r { type U = typeof seed; const r: U = 1.5; return r }
         function f(cb: typeof g): number { type U = typeof seed; function g(k: U): U { return k } return cb(3) }
         function q(): typeof r { type U = number; const r: U = 1.5; return r }
         const p2: typeof p = p; const f2: typeof f = f; const q2: typeof q = q",
    );
    assert_eq!(ann_of(&ast, "p2"), "__fn()->(any)");
    assert_eq!(ann_of(&ast, "f2"), "__fn(any)->(number)");
    // a body type that moves out has a name of its own everywhere
    assert_eq!(ann_of(&ast, "q2"), "__fn()->(U$$scope1)");
}

#[test]
fn a_ring_of_signatures_reading_the_next_twice_stays_bounded() {
    let n = 24;
    let mut src: String = (0..n)
        .map(|i| {
            let next = (i + 1) % n;
            format!("function f{i}(a: typeof f{next}, b: typeof f{next}): number {{ return 1 }}\n")
        })
        .collect();
    src.push_str("const h: typeof f0 = f0\n");
    let ast = hoisted(&src);
    let h = let_anns(&ast).into_iter().find(|(n, _)| n == "h");
    let len = h.and_then(|(_, a)| a).map_or(0, |a| a.len());
    assert!(len <= 1 << 18, "answer of {len} bytes");
}

fn fn_type_params(ast: &Ast, name: &str) -> Vec<String> {
    fn walk(stmts: &[Stmt], name: &str, out: &mut Option<Vec<String>>) {
        for s in stmts {
            if let Stmt::FnDecl {
                name: n,
                type_params,
                ..
            } = s
                && n == name
            {
                *out = Some(type_params.clone());
            }
            crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |l| walk(l, name, out));
        }
    }
    let mut out = None;
    walk(&ast.stmts, name, &mut out);
    out.unwrap_or_else(|| panic!("no function {name}"))
}

#[test]
fn a_type_parameter_a_default_names_is_spelled_anew() {
    let ast = hoisted(
        "interface Item { n: number }
         class Box<T = Item> { v!: T }
         function g<Item>(tag: Item): number { const b: Box = new Box(); const t: Item = tag; return 1; }
         function h<Other>(x: Other) { const o: Other = x; }",
    );
    assert_eq!(fn_type_params(&ast, "g"), ["Item__tparam1"]);
    assert_eq!(ann_of(&ast, "b"), "Box<Item>");
    assert_eq!(ann_of(&ast, "t"), "Item__tparam1");
    assert_eq!(fn_type_params(&ast, "h"), ["Other"]);
    assert_eq!(ann_of(&ast, "o"), "Other");
}

#[test]
fn a_heritage_default_keeps_the_outer_name_in_a_generic_body() {
    let ast = hoisted(
        "interface Item { n: number }
         class P<T = Item> { v!: T }
         function f<Item>(x: Item) { type L = { x: Item }; const l: L = { x }; class D extends P { w: Item = x } }",
    );
    assert_eq!(fn_type_params(&ast, "f"), ["Item__tparam1"]);
    let parent_args = ast.class_parent_type_args.get("D");
    assert_eq!(parent_args, Some(&vec!["Item".to_string()]));
    // a declaration naming the respelled parameter stays in the body
    assert_eq!(ann_of(&ast, "l"), "L");
    assert_eq!(top_type_names(&ast), ["Item"]);
}

#[test]
fn a_new_type_parameter_name_avoids_an_outer_one() {
    let ast = hoisted(
        "interface Item { n: number }
         class Box<T = Item> { v!: T }
         function outer<Item__tparam1>(a: Item__tparam1) {
           function g<Item>(tag: Item): number { const b: Box = new Box(); const u: Item__tparam1 = a; const t: Item = tag; return 1; }
         }",
    );
    assert_eq!(fn_type_params(&ast, "g"), ["Item__tparam2"]);
    assert_eq!(ann_of(&ast, "u"), "Item__tparam1");
    assert_eq!(ann_of(&ast, "t"), "Item__tparam2");
}

#[test]
fn a_new_type_parameter_name_avoids_one_declared_further_in() {
    let ast = hoisted(
        "interface Item { n: number }
         class Box<T = Item> { v!: T }
         function g<Item>(tag: Item) {
           const b: Box = new Box();
           function h<Item__tparam1>(x: Item__tparam1): Item { const r: Item = tag; const y: Item__tparam1 = x; return r; }
           return h<number>(1);
         }",
    );
    assert_eq!(fn_type_params(&ast, "g"), ["Item__tparam2"]);
    assert_eq!(fn_type_params(&ast, "h"), ["Item__tparam1"]);
    assert_eq!(ann_of(&ast, "r"), "Item__tparam2");
    assert_eq!(ann_of(&ast, "y"), "Item__tparam1");
}
