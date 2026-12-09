//! A binding that holds an `any` value keeps its declared type for the
//! TypeScript rules: what tsc refuses through the declared type is
//! refused, what it accepts still compiles.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

fn refused(src: &str, needle: &str) {
    let err = check_src(src).expect_err("program must be refused");
    assert!(err.contains(needle), "{err}");
}

fn accepted(src: &str) {
    assert!(check_src(src).is_ok(), "{:?}", check_src(src));
}

const HELD_NUMBER: &str = "const x: any = \"str\";\nconst n: number = x;\n";

#[test]
fn a_held_scalar_flows_out_at_its_declared_type() {
    refused(
        &format!("{HELD_NUMBER}const s: string = n;\n"),
        "type mismatch on `s`: declared String, init has Number",
    );
    refused(
        &format!("{HELD_NUMBER}function g(a: string) {{ return a; }}\ng(n);\n"),
        "argument 0: expected String, got Number",
    );
    refused(
        "const x: any = \"str\";\nfunction h(): string { const n: number = x; return n; }\n",
        "return type mismatch: function expects String, got Number",
    );
    refused(
        &format!("{HELD_NUMBER}const s: string = n + 1;\n"),
        "init has Number",
    );
    refused(
        &format!("{HELD_NUMBER}const m: number = n + \"\";\n"),
        "init has String",
    );
}

#[test]
fn a_held_scalar_reads_only_its_declared_members() {
    refused(
        &format!("{HELD_NUMBER}console.log(n.toUpperCase());\n"),
        "no member `.toUpperCase` on type Number",
    );
    refused(
        &format!("{HELD_NUMBER}console.log(n.foo);\n"),
        "no member `.foo` on type Number",
    );
    refused(
        "const x: any = 1;\nconst s: string = x;\nconst b: boolean = s.length;\n",
        "init has Number",
    );
}

#[test]
fn a_store_into_a_held_scalar_fits_its_declared_type() {
    refused(
        "const x: any = 3;\nlet w: number = x;\nw += \"s\";\n",
        "type mismatch assigning to `w`: declared Number, value is String",
    );
    refused(
        "const str: any = \"s\";\nlet gl: string = str;\nfunction f() { gl = 5; }\nf();\n",
        "type mismatch assigning to `gl`: declared String, value is Number",
    );
    refused(
        &format!("{HELD_NUMBER}let t: string = \"\";\nt = n;\n"),
        "type mismatch assigning to `t`: declared String, value is Number",
    );
}

#[test]
fn what_tsc_accepts_still_compiles() {
    accepted(&format!(
        "{HELD_NUMBER}const k: number = n + 1;\nconst t: string = \"\" + n;\n\
         const u: number | string = n;\nconsole.log(n.toFixed(1), k, t, u);\n\
         function g(a: number): number {{ return a; }}\n\
         function h(): number {{ return n; }}\nconsole.log(g(n), h());\n\
         let w: number = x;\nw = w * 2;\nw += 1;\nw = n;\n"
    ));
    accepted(
        "const x: any = 1;\nconst s: string = x;\nconst m: number = s.length;\n\
         console.log(s.toUpperCase(), m);\n",
    );
}

const HELD_SHAPE: &str = "type Shape = { w: number };\nconst raw: any = { w: 2 };\n\
                          const s: Shape = raw;\n";

#[test]
fn a_held_object_flows_out_at_its_declared_type() {
    refused(
        &format!("{HELD_SHAPE}const t: string = s;\n"),
        "type mismatch on `t`: declared String, init has",
    );
    refused(
        &format!("{HELD_SHAPE}function g(a: number) {{ return a; }}\ng(s);\n"),
        "argument 0: expected Number, got",
    );
    refused(
        &format!("{HELD_SHAPE}function h(): string {{ return s; }}\n"),
        "return type mismatch: function expects String, got",
    );
    accepted(&format!(
        "{HELD_SHAPE}const u: Shape = s;\nconst v: any = s;\n\
         function g(a: Shape): number {{ return a.w; }}\nconsole.log(g(s), u.w, v, s.w);\n"
    ));
}

#[test]
fn an_unannotated_copy_keeps_the_declared_type() {
    let copy = format!("{HELD_NUMBER}const t = n;\n");
    refused(
        &format!("{copy}const s: string = t;\n"),
        "type mismatch on `s`: declared String, init has Number",
    );
    refused(
        &format!("{copy}console.log(t.toUpperCase());\n"),
        "no member `.toUpperCase` on type Number",
    );
    refused(
        &format!("{copy}function g(a: string) {{ return a; }}\ng(t);\n"),
        "argument 0: expected String, got Number",
    );
    refused(
        &format!("{copy}function f() {{ const u = t + 1; const s: string = u; return s; }}\n"),
        "type mismatch on `s`: declared String, init has Number",
    );
    refused(
        &format!("{copy}let v = t;\nv = \"s\";\n"),
        "type mismatch assigning to `v`: declared Number, value is String",
    );
    accepted(&format!(
        "{copy}const k: number = t + 1;\nlet v = t;\nv = v * 2;\n\
         function g(a: number): number {{ return a; }}\n\
         console.log(t.toFixed(1), k, v, g(t), typeof t);\n"
    ));
}

/// A receiver that is not a held binding is typed by the route that
/// reads the member, exactly as in a program with no held value.
#[test]
fn a_builtin_receiver_checks_as_without_a_held_value() {
    let calls = "try { Error.captureStackTrace({}); } catch (e) {}\n\
                 console.log(TypeError.name.length, typeof fetch.call, queueMicrotask.length);\n\
                 console.log(fetch.toString().length, TypeError.toString().length);\n\
                 queueMicrotask.call(undefined, () => console.log(\"q\"));\n";
    let to_string = "console.log(Error.prototype.toString.call(new TypeError(\"t\")));\n";
    for body in [calls, to_string] {
        let held = check_src(&format!("{HELD_NUMBER}{body}"));
        let plain = check_src(&format!("const n: number = 1;\n{body}"));
        assert_eq!(held.is_ok(), plain.is_ok(), "{held:?} / {plain:?}");
        if let (Err(h), Err(p)) = (&held, &plain) {
            assert_eq!(h, p);
        }
    }
}

const HELD_STRINGS: &str = "const t0: any = [\"a\", 1];\nconst c: string[] = t0;\n";

#[test]
fn a_held_array_is_stored_and_read_at_its_declared_type() {
    for (body, needle) in [
        ("const [p] = c;\nconst n: number = p;\n", "init has String"),
        (
            "const outer: number[][] = [];\nouter.push(c);\n",
            "expected Array(Number), got Array(String)",
        ),
        (
            "const outer: number[][] = [];\nouter.unshift([1], c);\n",
            "got Array(String)",
        ),
        (
            "const outer: number[][] = [];\nouter.splice(0, 0, c);\n",
            "got Array(String)",
        ),
        (
            "const outer: number[][] = [[1]];\nouter.fill(c);\n",
            "got Array(String)",
        ),
        (
            "type B = { xs: number[] };\nconst b: B = { xs: [] };\nb.xs = c;\n",
            "field is Array(Number), value is Array(String)",
        ),
        (
            "console.log(c[0].toFixed());\n",
            "no member `.toFixed` on type String",
        ),
    ] {
        refused(&format!("{HELD_STRINGS}{body}"), needle);
    }
    for body in [
        "const [p, ...r] = c;\nconst s: string = p;\nconsole.log(r.length);\n",
        "const outer: string[][] = [];\nouter.push(c);\nouter.push(c, c);\nouter.fill(c);\n",
        "type B = { xs: readonly string[] };\nconst b: B = { xs: [] };\nb.xs = c;\n",
        "console.log(c[0].toUpperCase(), c[1].length);\n",
    ] {
        accepted(&format!("{HELD_STRINGS}{body}"));
    }
}
