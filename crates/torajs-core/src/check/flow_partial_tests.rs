//! A binding a test or a write has narrowed to one of its nullish
//! members gets the other back where control joins from a place that
//! still held it, and where a closure that may run after a later write
//! reads it.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const PRELUDE: &str = "type Nd = { n: number };\n\
     function k(): Nd | null { return { n: 7 } }\n\
     function g(n: Nd): number { return n.n }\n";

fn refused(body: &str) {
    let src = format!("{PRELUDE}{body}");
    let err = check_src(&src).expect_err(&src);
    assert!(err.to_lowercase().contains("null"), "{err}\n{src}");
}

fn accepted(body: &str) {
    let src = format!("{PRELUDE}{body}");
    let r = check_src(&src);
    assert!(r.is_ok(), "{r:?}\n{src}");
}

#[test]
fn a_labeled_block_exit_joins_the_break() {
    refused(
        "function h(d: boolean): number { let x: Nd | null | undefined = undefined;\n\
         out: { if (d) break out; x = k(); }\n\
         if (x !== null) return g(x); return 0 }\n",
    );
    accepted(
        "function h(d: boolean): number { let x: Nd | null | undefined = undefined;\n\
         out: { if (d) break out; x = k(); }\n\
         if (x != null) return g(x); return 0 }\n",
    );
}

#[test]
fn a_loop_exit_joins_the_break() {
    refused(
        "function h(c: () => boolean): number { let x: Nd | null | undefined = undefined;\n\
         while (c()) { if (x === undefined) break; x = k(); }\n\
         if (x !== null) return g(x); return 0 }\n",
    );
    accepted(
        "function h(c: () => boolean): number { let x: Nd | null | undefined = undefined;\n\
         while (c()) { if (x === undefined) break; x = k(); }\n\
         if (x != null) return g(x); return 0 }\n",
    );
}

#[test]
fn a_closure_reads_the_binding_when_it_runs() {
    refused(
        "function h(): number { let x: Nd | null | undefined = undefined; x = k();\n\
         const f = (): number => (x !== null ? g(x) : 0);\n\
         x = undefined; return f() }\n",
    );
    accepted(
        "function h(): number { let x: Nd | null | undefined = undefined; x = k();\n\
         const f = (): number => (x != null ? g(x) : 0);\n\
         x = undefined; return f() }\n",
    );
}
