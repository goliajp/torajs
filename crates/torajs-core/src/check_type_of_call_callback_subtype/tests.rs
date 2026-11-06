//! A function value's nullish members against the face it is handed to:
//! a parameter may admit more members than the face passes, never
//! fewer; a return may admit fewer than the face reads, never more.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

const PRELUDE: &str = "type Nd = { n: number };\n\
     function mu(): Nd | undefined { return { n: 3 } }\n\
     function mn(): Nd | null { return null }\n\
     function mb(): Nd | null | undefined { return undefined }\n\
     function eB(x: Nd | null | undefined): number { return x ? x.n : 0 }\n\
     function eU(x: Nd | undefined): number { return x ? x.n : 1 }\n\
     function eN(x: Nd | null): number { return x ? x.n : 2 }\n\
     function rU(): Nd | undefined { return undefined }\n\
     function rN(): Nd | null { return null }\n\
     function rB(): Nd | null | undefined { return null }\n";

fn refused(body: &str) {
    let src = format!("{PRELUDE}{body}");
    check_src(&src).expect_err(&src);
}

fn accepted(body: &str) {
    let src = format!("{PRELUDE}{body}");
    let r = check_src(&src);
    assert!(r.is_ok(), "{r:?}\n{src}");
}

#[test]
fn a_parameter_may_admit_more_members_than_the_face_passes() {
    accepted("const v: Nd | undefined = mu();\nconsole.log([v].map(eB).length);\n");
    accepted("const v: Nd | null = mn();\n[v].forEach(eB);\n");
    accepted("const f: (x: Nd | undefined) => number = eB;\nconsole.log(f(mu()));\n");
    accepted(
        "function app(cb: (x: Nd | undefined) => number): number { return cb(mu()) }\n\
         console.log(app(eB));\n",
    );
    accepted("let f: (x: Nd | null) => number = eN;\nf = eB;\nconsole.log(f(null));\n");
}

#[test]
fn a_parameter_admitting_fewer_members_is_refused() {
    refused("const v: Nd | null | undefined = mb();\nconsole.log([v].map(eU).length);\n");
    refused("const v: Nd | null = mn();\nconsole.log([v].map(eU).length);\n");
    refused("const f: (x: Nd | null | undefined) => number = eU;\nconsole.log(f(mb()));\n");
    refused(
        "function app(cb: (x: Nd | null | undefined) => number): number { return cb(mb()) }\n\
         console.log(app(eN));\n",
    );
}

#[test]
fn a_method_parameter_compares_both_ways() {
    accepted(
        "type I = { m(x: Nd | undefined): number };\n\
         const o: I = { m(x: Nd | null | undefined): number { return x ? x.n : 0 } };\n\
         console.log(o.m(mu()));\n",
    );
    accepted(
        "type I = { m(x: Nd | null | undefined): number };\n\
         const o: I = { m(x: Nd | undefined): number { return x ? x.n : 0 } };\n\
         console.log(o.m(mu()));\n",
    );
    refused(
        "type I = { m(x: Nd | null): number };\n\
         const o: I = { m(x: Nd | undefined): number { return x ? x.n : 0 } };\n\
         console.log(o.m(null));\n",
    );
}

#[test]
fn a_return_may_admit_fewer_members_than_the_face_reads() {
    accepted("const f: () => Nd | null | undefined = rN;\nconsole.log(f() === null);\n");
    accepted(
        "function take(cb: () => Nd | null | undefined): boolean { return cb() === undefined }\n\
         console.log(take(rU));\n",
    );
    refused("const f: () => Nd | null = rB;\nconsole.log(f() === null);\n");
    refused("const f: () => Nd | undefined = rN;\nconsole.log(f() === undefined);\n");
    refused(
        "function take(cb: () => Nd | undefined): boolean { return cb() === undefined }\n\
         console.log(take(rB));\n",
    );
}
