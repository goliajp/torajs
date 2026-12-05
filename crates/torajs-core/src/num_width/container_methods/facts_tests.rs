use super::{kept_positions, stores, writes_array_elems, written_args, written_positions};
use crate::ast::{Ast, ExprId};
use crate::num_width::{SlotKey, analyze};
use crate::{lexer, parser};
use std::collections::{BTreeSet, HashMap};

/// The runtime's method dispatch tables for the receivers whose slots a
/// typed lane may hold: each `*_supports` row names a method the runtime
/// answers on that receiver kind.
const SUPPORT_SRC: &str = include_str!("../../../../torajs-anyvalue/src/method_support.rs");
const ID_SRCS: [&str; 2] = [
    include_str!("../../../../torajs-rc/src/any_method.rs"),
    include_str!("../../../../torajs-rc/src/any_method_buffer.rs"),
];
const TABLES: [&str; 4] = [
    "arr_supports",
    "typedarray_supports",
    "map_supports",
    "set_supports",
];

/// Every runtime method that stores no argument into an element slot,
/// and why.
const STORES_NO_ARGUMENT: &[&str] = &[
    // read or answer elements, or build a product from callback returns
    "at",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "pop",
    "reduce",
    "reduceRight",
    "shift",
    "slice",
    "some",
    "subarray",
    "toBase64",
    "toHex",
    "toLocaleString",
    "toString",
    "values",
    "get",
    "has",
    "delete",
    "clear",
    "union",
    "intersection",
    "difference",
    "symmetricDifference",
    "isSubsetOf",
    "isSupersetOf",
    "isDisjointFrom",
    // move the receiver's own elements; the product shares its class
    "reverse",
    "sort",
    "copyWithin",
    "toReversed",
    "toSorted",
    // copies its container arguments' slots and is wired on its own
    "concat",
    // decode a string into bytes
    "setFromBase64",
    "setFromHex",
    // store the value with its runtime tag
    "getOrInsert",
    "getOrInsertComputed",
];

fn const_ids() -> HashMap<&'static str, i64> {
    let mut ids = HashMap::new();
    for src in ID_SRCS {
        for line in src.lines() {
            let Some(rest) = line.strip_prefix("pub const ") else {
                continue;
            };
            let Some((name, v)) = rest.split_once(": i64 = ") else {
                continue;
            };
            let v = v.split(';').next().unwrap_or_default();
            if let Ok(id) = v.trim().parse() {
                ids.insert(name, id);
            }
        }
    }
    ids
}

/// The method names one `*_supports` body lists.
fn table_names(table: &str, ids: &HashMap<&str, i64>) -> Vec<&'static str> {
    let head = format!("fn {table}(");
    let at = SUPPORT_SRC
        .find(&head)
        .expect("table in the runtime source");
    let body = &SUPPORT_SRC[at..];
    let body = &body[..body.find("\n}\n").expect("table end")];
    let mut out = Vec::new();
    for tok in body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if !tok.starts_with("ANY_METHOD_") {
            continue;
        }
        let id = *ids.get(tok).unwrap_or_else(|| panic!("{tok} has no id"));
        let (name, _) = torajs_rc::any_method_meta(id).unwrap_or_else(|| panic!("{tok} unnamed"));
        out.push(name);
    }
    out
}

/// A stand-in argument list long enough for every row's positions.
fn args4() -> (Ast, Vec<ExprId>) {
    let src = "f(1, 2, 3, 4);";
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    let args = (0..ast.exprs.len() as u32)
        .map(ExprId)
        .filter(|e| matches!(ast.get_expr(*e), crate::ast::Expr::Number(_)))
        .collect();
    (ast, args)
}

#[test]
fn every_runtime_element_store_is_in_the_table() {
    let ids = const_ids();
    let (ast, args) = args4();
    let mut seen = BTreeSet::new();
    let mut unsorted = Vec::new();
    for table in TABLES {
        let names = table_names(table, &ids);
        assert!(names.len() >= 8, "{table}: {names:?}");
        for name in names {
            seen.insert(name);
            let writes = !written_args(&ast, name, &args).is_empty();
            if writes == STORES_NO_ARGUMENT.contains(&name) {
                unsorted.push((table, name, writes));
            }
            // an array row the element escape and the source graph
            // would miss; a typed array's `set` converts each value
            let array =
                table == "arr_supports" || (table == "typedarray_supports" && name != "set");
            if array && writes && !writes_array_elems(name) {
                unsorted.push((table, name, writes));
            }
        }
    }
    assert!(seen.len() >= 50, "{seen:?}");
    assert!(unsorted.is_empty(), "classify these: {unsorted:?}");
    for name in ["push", "unshift", "fill", "splice", "toSpliced", "with"] {
        assert!(seen.contains(name) && writes_array_elems(name), "{name}");
    }
    for name in ["set", "add"] {
        assert!(!writes_array_elems(name), "{name}");
    }
}

const ESCAPED: &str = "const d: number[] = [1, 2];\nconst u: any = d;\n";

/// The element-storing array methods the behaviour test below writes
/// an escaped value through, one row each.
const WRITTEN_BY_TEST: [&str; 6] = ["with", "toSpliced", "fill", "splice", "unshift", "push"];

#[test]
fn the_behaviour_test_writes_through_every_runtime_array_store() {
    let ids = const_ids();
    let (ast, args) = args4();
    let runtime: BTreeSet<&str> = table_names("arr_supports", &ids)
        .into_iter()
        .filter(|n| writes_array_elems(n) && !written_args(&ast, n, &args).is_empty())
        .collect();
    let tested: BTreeSet<&str> = WRITTEN_BY_TEST.into_iter().collect();
    assert_eq!(runtime, tested);
}

#[test]
fn an_array_written_an_escaped_element_by_any_method_escapes() {
    let src = format!(
        "{ESCAPED}const a0 = [1, 2].with(0, d[1]);\nconst a1 = [1, 2].toSpliced(0, 1, d[1]);\nconst a2 = [1, 2];\na2.fill(d[1]);\nconst a3 = [1, 2];\na3.splice(0, 1, d[1]);\nconst a4 = [1, 2];\na4.unshift(d[1]);\nconst a5 = [1, 2];\na5.push(d[1]);\nconst a6 = [1, 2];\na6[0] = d[1];\nconst a7 = [1, 2].toSpliced(0, 0, 3, d[1]);\nconst a8 = [1, 2];\na8.push(3, d[1]);\nconst b0 = [1, 2].with(0, 3);\nconst b1 = [1, 2].toSpliced(0, 1, 3);\nconsole.log(a0, a1, a2, a3, a4, a5, a6, a7, a8, b0, b1);"
    );
    let tokens = lexer::tokenize(&src).expect("lex");
    let ast = parser::parse(&src, &tokens).expect("parse");
    let (_, types) = crate::check::check_with_types(&ast).expect("check");
    let t = analyze(
        &ast,
        &HashMap::new(),
        &HashMap::new(),
        &types,
        &HashMap::new(),
    );
    let escapes = |n: &str| t.slot_escapes_any(&SlotKey::Global(n.into()));
    for n in ["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"] {
        assert!(escapes(n), "{n}");
    }
    assert!(!escapes("b0") && !escapes("b1"));
}

#[test]
fn only_with_and_to_spliced_store_into_a_product() {
    for name in ["push", "unshift", "fill", "splice", "set", "add"] {
        assert!(stores(name).is_some_and(|s| s.in_place), "{name}");
    }
    for name in ["toSpliced", "with", "concat"] {
        assert!(stores(name).is_some_and(|s| !s.in_place), "{name}");
    }
    for name in ["copyWithin", "map", "at"] {
        assert!(stores(name).is_none(), "{name}");
    }
}

/// `concat` keeps every argument, but none of them is known to land as
/// one element: the readers of the written positions see no row.
#[test]
fn concat_keeps_every_argument_and_writes_none_as_it_is() {
    let (ast, args) = args4();
    assert!(stores("concat").is_some_and(|s| s.spreads && s.array_elems));
    assert!(!writes_array_elems("concat"));
    assert_eq!(written_positions(&ast, "concat", &args), 0..0);
    assert_eq!(kept_positions(&ast, "concat", &args), 0..4);
    let src = "f(1, ...xs, 3);";
    let tokens = lexer::tokenize(src).expect("lex");
    let spread = parser::parse(src, &tokens).expect("parse");
    let sargs: Vec<ExprId> = (0..spread.exprs.len() as u32)
        .map(ExprId)
        .filter(|e| {
            matches!(
                spread.get_expr(*e),
                crate::ast::Expr::Number(_) | crate::ast::Expr::Spread { .. }
            )
        })
        .collect();
    assert_eq!(written_positions(&spread, "concat", &sargs), 0..0);
    assert_eq!(kept_positions(&spread, "concat", &sargs), 0..3);
    for name in [
        "push",
        "unshift",
        "fill",
        "splice",
        "toSpliced",
        "with",
        "set",
        "add",
    ] {
        assert!(stores(name).is_some_and(|s| !s.spreads), "{name}");
        assert_eq!(
            kept_positions(&ast, name, &args),
            written_positions(&ast, name, &args),
            "{name}"
        );
    }
}

/// A fn-typed parameter stored by any row of the table is stored into
/// the heap, so its callers hand it a closure cell.
#[test]
fn a_parameter_stored_by_any_row_seeds_the_store_sink() {
    let calls = [
        "xs.splice(0, 0, f)",
        "xs.fill(f, 1)",
        "xs.push(f)",
        "xs.unshift(f)",
        "xs.with(0, f)",
        "xs.toSpliced(0, 0, f)",
        "xs.concat(f)",
    ];
    for call in calls {
        let src = format!(
            "type F = (n: number) => number;\nfunction put(xs: F[], f: F) {{\n  {call};\n}}\nfunction dbl(n: number) {{\n  return n * 2;\n}}\nconst xs: F[] = [(n) => n + 1];\nput(xs, dbl);\nconsole.log(xs.length, xs.map((g) => g(5)).join(\",\"));\n"
        );
        let tokens = lexer::tokenize(&src).expect("lex");
        let ast = parser::parse(&src, &tokens).expect("parse");
        let params = HashMap::from([("put".to_string(), vec![(1, "f".to_string())])]);
        let seeds = crate::ast_closure_param_tag_axes::store_sink_param_seeds(&ast, &params);
        assert!(seeds.contains(&("put".to_string(), 1)), "{call}");
    }
}

/// A row's own positions, spreads aside, for the readers that take the
/// value of a Map's `set`, a Set's `add` or `with` by its index.
#[test]
fn a_row_answers_its_value_position() {
    let at = |m: &str, n: usize| stores(m).map(|s| s.positions(n));
    assert_eq!(at("set", 2), Some(1..2));
    assert_eq!(at("set", 1), Some(1..1));
    assert_eq!(at("set", 3), Some(1..2));
    assert_eq!(at("add", 1), Some(0..1));
    assert_eq!(at("with", 2), Some(1..2));
    assert_eq!(at("with", 1), Some(1..1));
    assert!(stores("set").is_some_and(|s| !s.array_elems));
    assert!(stores("add").is_some_and(|s| !s.array_elems));
}
