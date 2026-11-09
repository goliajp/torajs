use super::instance_shape_observable;
use crate::ast::Ast;

fn parse(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    crate::parser::parse(src, &tokens).expect("parse")
}

fn observable(src: &str) -> bool {
    instance_shape_observable(&parse(src))
}

const LATER: &str = "async function later(v: number): Promise<number> { await null; return v }\n";

fn with_later(body: &str) -> String {
    format!("{LATER}{body}\n")
}

#[test]
fn one_arg_then_and_await_stay_closed() {
    let src = with_later(
        "function add1(v: number): number { return v + 1 }
         async function run(n: number): Promise<number> {
           let t = 0
           for (let i = 0; i < n; i = i + 1) { t = t + (await later(i).then(add1)) }
           return t
         }
         const n = parseInt(process.argv[2], 10)
         console.log(await run(n))",
    );
    assert!(!observable(&src));
}

#[test]
fn a_plain_program_stays_closed() {
    assert!(!observable("console.log(Object.keys({ a: 1 }).length)\n"));
    assert!(!observable(
        "const xs = [1, 2]\nlet k = 1\nconsole.log(xs[k])\n"
    ));
}

#[test]
fn every_handler_spelling_opens() {
    for body in [
        "later(1).then((v: number) => v, (e: any) => console.log(e))",
        "later(1).catch((e: any) => console.log(e))",
        "later(1).finally(() => {})",
        "const fs: any[] = []\nlater(1).then(...fs)",
        "const t = later(1).then\nconsole.log(typeof t)",
        "later(1)?.then((v: number) => v, (e: any) => e)",
    ] {
        assert!(observable(&with_later(body)), "{body}");
    }
}

#[test]
fn a_then_without_async_still_opens_on_reflection() {
    assert!(!observable(
        "const o: any = { then(f: any) { f(1) } }\no.then(console.log)\n"
    ));
    assert!(observable(
        "const o: any = { then(f: any) { f(1) } }\no.then(console.log)\nconsole.log(Object.keys(o))\n"
    ));
}

#[test]
fn reaching_a_handler_unnamed_opens() {
    for body in [
        "const p: any = later(1)\nconst k = 'th' + 'en'\np[k](console.log)",
        "const p: any = later(1)\np['then'](console.log, console.log)",
        "const p: any = later(1)\np.constructor.allSettled([p])",
        "const p: any = later(1)\nconsole.log(Object.getPrototypeOf(p))",
        "const p: any = later(1)\nconsole.log(Reflect.ownKeys(p))",
        "process.on('unhandledRejection', (r: any) => console.log(r))",
        "const q: any = process\nconsole.log(q.argv.length)",
    ] {
        assert!(observable(&with_later(body)), "{body}");
    }
}

#[test]
fn numbered_reads_and_quiet_process_members_stay_closed() {
    let src = with_later(
        "const xs = [1, 2, 3]\nconsole.log(xs[1], process.argv[0].length)\nlater(1).then(console.log)",
    );
    assert!(!observable(&src));
    // a string key is the member it spells: one argument, no reason
    assert!(!observable(&with_later(
        "const p: any = later(1)\np['then'](console.log)"
    )));
}

#[test]
fn catch_face_and_promise_globals_open() {
    assert!(observable(&with_later(
        "try { later(1) } catch (e) { console.log(e) }"
    )));
    assert!(observable(&with_later(
        "Promise.resolve(1).then(console.log)"
    )));
    assert!(observable(&with_later("queueMicrotask(() => {})")));
}

#[test]
fn a_try_around_an_await_in_a_body_opens() {
    assert!(observable(&with_later(
        "async function run(): Promise<void> {
           try { await later(1) } catch (e) { console.log((e as Error).name) }
         }
         await run()",
    )));
}

#[test]
fn a_destructured_then_opens() {
    assert!(observable(&with_later(
        "const p = later(1)\nconst { then } = p\nconsole.log(typeof then)",
    )));
}
