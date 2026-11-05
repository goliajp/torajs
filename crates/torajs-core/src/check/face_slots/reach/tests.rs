//! A `F | undefined` handed to a `G | undefined` of another face is
//! admitted where the census routes the calls that read it, and keeps
//! its refusal where none does; so does a nullable object whose field
//! the slot types otherwise.

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

fn refused(body: &str, needle: &str) {
    let src = format!("{FACES}{body}");
    let err = check_src(&src).expect_err("program must be refused");
    assert!(err.contains(needle), "{err}");
}

fn accepted(body: &str) {
    let src = format!("{FACES}{body}");
    assert!(check_src(&src).is_ok(), "{:?}", check_src(&src));
}

const FACES: &str = "type F = (x: number) => number\ntype G = (x: number) => unknown\n\
     const fu: F | undefined = (x: number): number => x + 1\n";

const RETURN: &str = "return type mismatch: function expects Nullable(Function([Number], Any), Undefined), \
     got Nullable(Function([Number], Number), Undefined)";

#[test]
fn a_return_a_call_names_rides_the_census() {
    accepted("function get(): G | undefined { return fu }\nconsole.log(get()!(1))\n");
    accepted(
        "class K { m(): G | undefined { return fu } }\nconst k = new K()\n\
         console.log(k.m()!(1))\n",
    );
    accepted("const get = function (): G | undefined { return fu }\nconsole.log(get()!(1))\n");
}

#[test]
fn a_return_no_call_names_keeps_its_refusal() {
    // a closure handed on as a value
    refused(
        "function mk(): () => G | undefined { return function (): G | undefined { return fu } }\n\
         console.log(mk()()!(1))\n",
        RETURN,
    );
    // a getter is read, not called
    refused(
        "class K { get g(): G | undefined { return fu } }\nconsole.log(new K().g!(1))\n",
        RETURN,
    );
    // a static method's receiver is the class
    refused(
        "class K { static m(): G | undefined { return fu } }\nconsole.log(K.m()!(1))\n",
        RETURN,
    );
    // a named function handed on as a value is called by another name
    refused(
        "function get(): G | undefined { return fu }\nconst h: () => G | undefined = get\n\
         console.log(h()!(1))\n",
        RETURN,
    );
    // a promise's value reaches its reader through the job queue
    refused(
        "async function get(): Promise<G | undefined> { return fu }\n\
         get().then((g) => console.log(g!(1)))\n",
        "return type mismatch",
    );
}

#[test]
fn a_nullable_object_of_another_field_type_keeps_its_refusal() {
    refused(
        "const o: { a: { v: number } | undefined } = { a: { v: 1 } }\n\
         const p: { a: { v: any } | undefined } = o\n",
        "type mismatch on `p`",
    );
    accepted(
        "const o: { a: number[] | undefined } = { a: [1, 2] }\n\
         const p: { a: any[] | undefined } = o\n",
    );
    accepted(
        "class A { x: number = 1 }\nclass B extends A { y: number = 2 }\n\
         const bs: (B | undefined)[] = [new B()]\nconst as2: (A | undefined)[] = bs\n",
    );
}
