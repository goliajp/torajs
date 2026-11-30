//! How many front-end rounds a program takes when the checker asks for
//! its generators' guessed local types. Each state-machine class is
//! asked about at most twice: once per field whose guess differs, then
//! once as a whole, which types that class's unannotated locals `any`.
//! A program whose wrong guesses are unrelated settles in two rounds
//! however many there are; one whose class still differs once answered
//! takes a third; a class cut a round late (a generator's `any` twin)
//! starts its own two asks from there.

use std::collections::{BTreeSet, HashSet};

use torajs_core::ast::{Ast, Stmt, toplevel_stmts_flat};
use torajs_core::parser::Dialect;
use torajs_core::{check, lexer, parser};

/// The rounds a program took to settle, what each one newly asked for,
/// and the last round's desugared program.
struct Settled {
    asked: Vec<BTreeSet<String>>,
    ast: Ast,
}

impl Settled {
    fn rounds(&self) -> usize {
        self.asked.len()
    }

    /// The requests typing a whole class `any`, over every round.
    fn class_asks(&self) -> Vec<&String> {
        (self.asked.iter().flatten())
            .filter(|r| r.starts_with('!'))
            .collect()
    }

    /// The slot type field `key` of class `class` took in the last round.
    fn field(&self, class: &str, key: &str) -> String {
        toplevel_stmts_flat(&self.ast)
            .into_iter()
            .find_map(|s| match s {
                Stmt::TypeDecl { name, fields, .. } | Stmt::ClassDecl { name, fields, .. }
                    if name == class =>
                {
                    fields
                        .iter()
                        .find(|(n, _)| *n == *key)
                        .map(|(_, a)| a.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{class} declares {key}; asked {:?}", self.asked))
    }
}

/// Compile `src` again with what each check asks for until a check asks
/// for nothing new, as the driver does.
fn settle(src: &str) -> Settled {
    let mut requests: HashSet<String> = HashSet::new();
    let mut asked = Vec::new();
    loop {
        let tokens = lexer::tokenize(src).expect("source lexes");
        let mut ast = parser::parse_program_asked(src, &tokens, false, Dialect::Ts, &requests)
            .expect("source parses");
        ast.source = src.to_string();
        ast.warm_newline_cache();
        torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
        torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
        let artifacts =
            check::check_with_arity(&ast).unwrap_or_else(|e| panic!("checks after {asked:?}: {e}"));
        let new: BTreeSet<String> = (artifacts.5.mono_ast.recompile_requests.iter())
            .filter(|r| !requests.contains(*r))
            .cloned()
            .collect();
        let done = new.is_empty();
        requests.extend(new.iter().cloned());
        asked.push(new);
        if done {
            return Settled { asked, ast };
        }
    }
}

const ARG: &str = "const n0 = process.argv.length > 100 ? 9 : 2;\n";

/// A local whose guess (`number[]`) the checker types otherwise
/// (`any[]`: the callback takes `any`).
fn wrong(name: &str) -> String {
    format!("  const {name} = [n].map((x: any) => x + 1);\n  yield {name}[0];\n")
}

fn generator(name: &str, body: &str) -> String {
    format!(
        "function* {name}(n: number) {{\n{body}}}\nfor (const v of {name}(n0)) console.log(v);\n"
    )
}

#[test]
fn unrelated_wrong_guesses_settle_in_two_rounds_however_many() {
    for n in [1, 3, 8] {
        let body: String = (0..n).map(|i| wrong(&format!("m{i}"))).collect();
        let one_class = settle(&format!("{ARG}{}", generator("g", &body)));
        assert_eq!(one_class.rounds(), 2, "{n} locals: {:?}", one_class.asked);
        assert_eq!(one_class.asked[0].len(), n, "{:?}", one_class.asked);
        for i in 0..n {
            assert_eq!(one_class.field("__Gen%g", &format!("m{i}")), "any[]");
        }
        let gens: String = (0..n)
            .map(|i| generator(&format!("g{i}"), &wrong("m")))
            .collect();
        let classes = settle(&format!("{ARG}{gens}"));
        assert_eq!(classes.rounds(), 2, "{n} generators: {:?}", classes.asked);
        assert!(classes.class_asks().is_empty(), "{:?}", classes.asked);
    }
}

#[test]
fn a_class_differing_once_answered_is_asked_once_more_and_alone() {
    for depth in [1, 8] {
        let mut body = String::from("  const m0 = [n, 4].map((x: any) => x + 1);\n");
        for i in 1..=depth {
            body += &format!("  const m{i} = m{}.map((x) => [x]);\n", i - 1);
        }
        body += &format!("  yield m{depth}.length + m0[0];\n  const k = [n, 1];\n  yield k[0];\n");
        let src = format!(
            "{ARG}{}{}{}",
            generator("chain", &body),
            generator("other", &wrong("m")),
            generator("right", "  const k = [n, 1];\n  yield k[1];\n"),
        );
        let s = settle(&src);
        assert_eq!(s.rounds(), 3, "depth {depth}: {:?}", s.asked);
        assert_eq!(s.class_asks(), [&"!__Gen%chain".to_string()]);
        for i in 0..=depth {
            assert_eq!(s.field("__Gen%chain", &format!("m{i}")), "any");
        }
        assert_eq!(s.field("__Gen%other", "m"), "any[]");
        assert_eq!(s.field("__Gen%right", "k"), "number[]");
    }
}

/// A local typed off a declared alias, which the checker reads as `any`
/// once an `any` argument reaches the generator holding it.
const TWICE: &str = "type Nums = number[];\nconst twice = (n: number): Nums => [n, n];\n";

#[test]
fn a_generator_and_its_any_twin_are_each_asked_once() {
    let src = format!(
        "{TWICE}function* h(k: number): Generator<number> {{
  const xs = twice(k);
  yield xs[0];
}}
function* outer(k: number): Generator<number> {{ yield* h(k); yield 99; }}
for (const v of outer(3)) console.log(v);
"
    );
    let s = settle(&src);
    assert_eq!(s.rounds(), 3, "{:?}", s.asked);
    assert!(s.class_asks().is_empty(), "{:?}", s.asked);
    // the round asking for the twin asks for nothing else: the original
    // class is asked about alongside the twin, once the twin is cut
    assert_eq!(s.asked[0], BTreeSet::from(["h".to_string()]));
    assert!(s.asked[1].contains("__Gen%h.xs=any"), "{:?}", s.asked);
    assert!(
        s.asked[1].contains("__Gen%__genany_h.xs=any"),
        "{:?}",
        s.asked
    );
    assert_eq!(s.field("__Gen%h", "xs"), "any");
    assert_eq!(s.field("__Gen%__genany_h", "xs"), "any");
}

/// `len` generators, each delegating to the one before it: the twin of
/// each is cut only once a round asks for it, so its locals are first
/// asked about a round after the originals'.
fn delegating(len: usize) -> String {
    let mut src = String::from(TWICE);
    for i in 0..len {
        let inner = match i {
            0 => String::new(),
            _ => format!("yield* h{}(k); ", i - 1),
        };
        src += &format!(
            "function* h{i}(k: number): Generator<number> {{ const x{i} = twice(k); {inner}yield x{i}[0]; }}\n"
        );
    }
    src += &format!(
        "function* outer(k: number): Generator<number> {{ yield* h{}(k); yield 99; }}\n\
         for (const v of outer(3)) console.log(v);\n",
        len - 1
    );
    src
}

#[test]
fn classes_cut_a_round_late_each_take_their_own_asks_within_the_bound() {
    for len in [1, 3, 6] {
        let s = settle(&delegating(len));
        let classes = 2 * len + 1;
        assert!(s.rounds() <= 1 + 2 * classes, "{len}: {:?}", s.asked);
        assert_eq!(s.rounds(), 3, "{len}: {:?}", s.asked);
        assert!(s.class_asks().is_empty(), "{len}: {:?}", s.asked);
        for i in 0..len {
            let (field, twin) = (format!("x{i}"), format!("__Gen%__genany_h{i}"));
            let late = format!("{twin}.{field}=any");
            assert!(s.asked[1].contains(&late), "{len}: {:?}", s.asked);
            assert_eq!(s.field(&format!("__Gen%h{i}"), &field), "any");
            assert_eq!(s.field(&twin, &field), "any");
        }
    }
}
