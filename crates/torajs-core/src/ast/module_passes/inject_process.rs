//! The global `process` read as a value: an object built from the
//! members the lowering knows by their shape.
//!
//! `process.platform`, `process.cwd()`, `process.exit(c)`,
//! `process.env.NAME` and `process.stdout.write(s)` lower straight to
//! runtime calls and need no object. `process.argv` is one array: the
//! program reads and writes it through a binding that the runtime call
//! fills once, ahead of every statement of its own, or, once the object
//! is injected, through that object's own `argv`, so a write through an
//! alias of `process` is seen by every read. Any other read of `process`, or of
//! its `env` / `stdout` / `stderr` / `stdin` (passing one on, comparing,
//! enumerating, `in`, a write through `env`), reads the object this
//! pass injects instead: a TypeScript class over those same shapes, with
//! `env` filled once from the environment block. A value written to
//! `env` is stored as its string, as Node's environment object does. The import of
//! `node:process` has been resolved by now, so its bindings and its
//! namespace object read the reserved spelling of the same namespace.
//!
//! A program with no such read is left exactly as it was; `typeof
//! process` is no such read, the global name table answers it. Once one
//! reads `process.env` as an object, or `process` itself (an alias, a
//! destructuring, a namespace object's `default` can reach `env`), every
//! `process.env.NAME` of the program reads and writes that object too:
//! a write through it must be seen by the name read and the other way
//! round.
//!
//! Every name the pass injects starts with `__process_` or `__Process`;
//! when the program spells one of them itself, all of them take a
//! number after `process` / `Process` that the program spells in none.

use super::super::{Ast, Expr, ExprId, Stmt, toplevel_binds};
use super::builtin_calls::{Shape, top_sites};
use crate::check_type_of_ident::host_names;
use crate::modules::load_builtin::{RESERVED_PROCESS, is_process};
use std::collections::HashSet;

mod argv_once;

/// The injected process object and its `env` object.
const VALUE: &str = "__process_value";
const ENV: &str = "__process_env";
/// The binding every `process.argv` reads when no object is injected.
const ARGV: &str = "__process_argv";
/// Every top-level name the injected sources declare.
const OWN: [&str; 8] = [
    VALUE,
    ENV,
    ARGV,
    "__process_env_vars",
    "__Process",
    "__ProcessStdout",
    "__ProcessStderr",
    "__ProcessStdin",
];

const SRC: &str = r#"
class __ProcessStdout {
  write(s: string): boolean {
    return __torajs_process.stdout.write(s);
  }
}
class __ProcessStderr {
  write(s: string): boolean {
    return __torajs_process.stderr.write(s);
  }
}
class __ProcessStdin {}
const __process_env_vars: Record<string, string | undefined> = {};
{
  const kv: string[] = __torajs_process_env_pairs();
  for (let i = 0; i < kv.length; i += 2) {
    __process_env_vars[kv[i]] = kv[i + 1];
  }
}
const __process_env: Record<string, string | undefined> = new Proxy(__process_env_vars, {
  set(vars: any, name: any, value: any): boolean {
    vars[name] = String(value);
    return true;
  },
});
class __Process {
  argv: string[] = __torajs_process.argv;
  platform: string = __torajs_process.platform;
  env: Record<string, string | undefined> = __process_env;
  stdout: __ProcessStdout = new __ProcessStdout();
  stderr: __ProcessStderr = new __ProcessStderr();
  stdin: __ProcessStdin = new __ProcessStdin();
  cwd(): string {
    return __torajs_process.cwd();
  }
  exit(code: number): void {
    __torajs_process.exit(code);
  }
}
const __process_value: __Process = new __Process();
"#;

/// How one read of `process` is rewritten.
enum Read {
    /// The object itself.
    Process(ExprId),
    /// `stdout` / `stderr` / `stdin` as an object: the receiver.
    Stream(ExprId),
    /// `process.env` as an object: the member access, and the receiver.
    Env(ExprId, ExprId),
}

/// The `process.argv` accesses the entry scan saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Argv {
    None,
    /// Exactly one, and an index or `.length` reads it directly: the
    /// array it evaluates to is read once and reaches nothing else.
    Consumed(ExprId),
    Many,
}

pub fn inject_process(ast: &mut Ast) {
    // one arena scan answers the common case: no `process` read as a
    // value, and no `process.argv`
    let (known, argv) = only_known_shapes(ast);
    match argv {
        Argv::None if known => return,
        // evaluated at most once, a fresh array from the runtime call is
        // the same array a binding would hold, and no top-level binding
        // costs every later pass that looks names up
        Argv::Consumed(member) if known && argv_once::at_top(ast, member) => return,
        _ => {}
    }
    inject(ast, !known);
}

/// Whether every `process` of the arena is one [`inject`] leaves as it
/// is, and the `process.argv` reads: the receiver of a member other than `env` / `stdout` / `stderr` /
/// `stdin`, of `process.env.NAME` read, or of a `process.stdout.write(s)`
/// / `process.stderr.write(s)` call; or the operand of `typeof`. One
/// pass, no allocation: each `process` is counted once, and once more
/// from the node that makes it such a receiver. A write to a member of
/// `process` or of one of its members sends the program to [`inject`]:
/// a compound write reads a copy of its target sharing the receiver,
/// which would be counted twice. Each `process.argv` is counted, and so
/// is each index or `.length` read of one.
fn only_known_shapes(ast: &Ast) -> (bool, Argv) {
    let is_p = |e: ExprId| matches!(ast.get_expr(e), Expr::Ident(n) if is_process(n));
    // the member name of `process.<name>`
    let on_p = |e: ExprId| match ast.get_expr(e) {
        Expr::Member { obj, name } if is_p(*obj) => Some(name.as_str()),
        _ => None,
    };
    let (mut sites, mut known) = (0usize, 0usize);
    // the `process.argv` accesses, the last of them, and the reads of one
    let (mut argvs, mut last, mut consumed) = (0usize, ExprId(0), 0usize);
    let argv = |argvs: usize, last: ExprId, consumed: usize| match argvs {
        0 => Argv::None,
        1 if consumed == 1 => Argv::Consumed(last),
        _ => Argv::Many,
    };
    for (i, e) in ast.exprs.iter().enumerate() {
        match e {
            Expr::Ident(n) if is_process(n) => sites += 1,
            Expr::TypeOf { expr } if is_p(*expr) => known += 1,
            // a child is allocated before its parent, so a program with no
            // `process.argv` seen yet skips the lookup; a miss only
            // undercounts, which keeps the binding
            Expr::Index { obj, .. } if argvs > 0 => {
                consumed += usize::from(on_p(*obj) == Some("argv"))
            }
            Expr::Member { obj, name } => {
                let other = !matches!(name.as_str(), "env" | "stdout" | "stderr" | "stdin");
                if (other && is_p(*obj)) || on_p(*obj) == Some("env") {
                    known += 1;
                }
                if name == "argv" && is_p(*obj) {
                    (argvs, last) = (argvs + 1, ExprId(i as u32));
                }
                consumed +=
                    usize::from(argvs > 0 && name == "length" && on_p(*obj) == Some("argv"));
            }
            Expr::Call { callee, .. } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    continue;
                };
                match on_p(*obj) {
                    // `process.env.NAME(...)` reads env as an object
                    Some("env") => return (false, argv(argvs, last, consumed)),
                    Some("stdout" | "stderr") if name == "write" => known += 1,
                    _ => {}
                }
            }
            Expr::Assign { target, .. }
            | Expr::PostIncr { target, .. }
            | Expr::Delete { expr: target } => {
                if let Expr::Member { obj, .. } | Expr::Index { obj, .. } = ast.get_expr(*target)
                    && (is_p(*obj) || on_p(*obj).is_some())
                {
                    return (false, argv(argvs, last, consumed));
                }
            }
            _ => {}
        }
    }
    (sites == known, argv(argvs, last, consumed))
}

/// `value_reads`: the entry scan found a read of `process` as a value.
#[inline(never)]
fn inject(ast: &mut Ast, value_reads: bool) {
    if !host_names::available("process", host_names::profile(ast)) {
        return;
    }
    let mut names = HashSet::from([RESERVED_PROCESS.to_string()]);
    if !toplevel_binds(ast, "process") {
        names.insert("process".to_string());
    }
    let shape = Shape::of(ast);
    let operands = |of_delete: bool| -> HashSet<ExprId> {
        (ast.exprs.iter())
            .filter_map(|e| match e {
                Expr::TypeOf { expr } if !of_delete => Some(*expr),
                Expr::Delete { expr } if of_delete => Some(*expr),
                _ => None,
            })
            .collect()
    };
    let (typeof_operands, deleted) = (operands(false), operands(true));
    let mut reads = Vec::new();
    // the `process.env.NAME` reads, in case `env` is read as an object
    let mut env_names = Vec::new();
    // the receivers of `process.argv`
    let mut argv = Vec::new();
    for (site, _) in top_sites(ast, &names) {
        if shape.written(site) {
            continue;
        }
        let Some(&member) = shape.member_of.get(&site) else {
            if !typeof_operands.contains(&site) {
                reads.push(Read::Process(site));
            }
            continue;
        };
        let Expr::Member { name, .. } = ast.get_expr(member) else {
            continue;
        };
        // the access this member access is itself the receiver of
        let next = shape.member_of.get(&member).copied();
        let next_name = next.and_then(|m| match ast.get_expr(m) {
            Expr::Member { name, .. } => Some(name.as_str()),
            _ => None,
        });
        let called = next.is_some_and(|m| shape.callees.contains(&m));
        let read_only = !shape.written_receivers.contains(&member);
        match name.as_str() {
            // a binding cannot be deleted: the object's own `argv` can
            "argv" if deleted.contains(&member) => reads.push(Read::Process(site)),
            "argv" => argv.push(site),
            _ if shape.written(member) => {}
            "env" if read_only && next_name.is_some() && !called => {
                env_names.push(Read::Env(member, site));
            }
            "env" => reads.push(Read::Env(member, site)),
            "stdout" | "stderr" if next_name == Some("write") && called => {}
            "stdout" | "stderr" | "stdin" => reads.push(Read::Stream(site)),
            // the other members lower by their shape, or not at all
            _ => {}
        }
    }
    if !value_reads {
        reads.clear();
    }
    if reads.is_empty() && argv.is_empty() {
        return;
    }
    let k = free_suffix(ast);
    if reads.is_empty() {
        let written = argv_to_binding(ast, &shape, &argv, &mangle(ARGV, &k));
        let decl = if written { "let" } else { "const" };
        let src = format!("{decl} {ARGV}: string[] = __torajs_process.argv;\n");
        splice(ast, &mangle(&src, &k));
        annotate_bindings(ast, &k);
        return;
    }
    // the object's own `argv` is the one array every read and write reaches
    reads.extend(argv.into_iter().map(Read::Process));
    if (reads.iter()).any(|r| matches!(r, Read::Env(..) | Read::Process(_))) {
        reads.append(&mut env_names);
    }
    let (value, env) = (mangle(VALUE, &k), mangle(ENV, &k));
    for read in reads {
        match read {
            Read::Process(site) | Read::Stream(site) => {
                ast.exprs[site.0 as usize] = Expr::Ident(value.clone())
            }
            Read::Env(member, site) => {
                ast.exprs[member.0 as usize] = Expr::Ident(env.clone());
                ast.tombstone_expr(site);
            }
        }
    }
    splice(ast, &mangle(SRC, &k));
    annotate_bindings(ast, &k);
}

/// Rewrite every `process.argv` over the receivers `sites` to read
/// `binding`; whether one of them is written. A compound write reads a
/// copy of its target over the same receiver, so a receiver can hold
/// more than one access.
fn argv_to_binding(ast: &mut Ast, shape: &Shape, sites: &[ExprId], binding: &str) -> bool {
    let sites: HashSet<ExprId> = sites.iter().copied().collect();
    let members: Vec<usize> = (ast.exprs.iter().enumerate())
        .filter(|(_, e)| {
            matches!(e, Expr::Member { obj, name } if name == "argv" && sites.contains(obj))
        })
        .map(|(i, _)| i)
        .collect();
    let mut written = false;
    for i in members {
        written |= shape.written(ExprId(i as u32));
        ast.exprs[i] = Expr::Ident(binding.to_string());
    }
    for site in sites {
        ast.tombstone_expr(site);
    }
    written
}

/// The number the injected names take: none, unless the program spells
/// one of them, then the first one under which it spells none.
fn free_suffix(ast: &Ast) -> String {
    let taken = |k: &str| (OWN.iter()).any(|n| ast.source_dunder_idents.contains(&mangle(n, k)));
    let mut k = String::new();
    let mut i = 0u32;
    while taken(&k) {
        i += 1;
        k = i.to_string();
    }
    k
}

/// `src` with every injected name under the number `k`.
fn mangle(src: &str, k: &str) -> String {
    if k.is_empty() {
        return src.to_string();
    }
    (src.replace("__process_", &format!("__process{k}_")))
        .replace("__Process", &format!("__Process{k}"))
}

/// Give a top-level binding of one of the objects the type it holds: a
/// namespace object's field over it is a cell over its slot, and an
/// unannotated binding of a member read gets none.
fn annotate_bindings(ast: &mut Ast, k: &str) {
    let (value, argv, env) = (mangle(VALUE, k), mangle(ARGV, k), mangle(ENV, k));
    // the env object's type as the parser spelled it in the injected source
    let env_ty = (ast.stmts.iter()).find_map(|s| match s {
        Stmt::LetDecl { name, type_ann, .. } if *name == env => type_ann.clone(),
        _ => None,
    });
    for i in 0..ast.stmts.len() {
        let Stmt::LetDecl {
            type_ann: None,
            init,
            ..
        } = &ast.stmts[i]
        else {
            continue;
        };
        let held = match ast.get_expr(*init) {
            Expr::Ident(n) if *n == value => "__Process",
            Expr::Ident(n) if *n == argv => "string[]",
            Expr::Ident(n) if *n == env => match &env_ty {
                Some(ty) => ty.as_str(),
                None => continue,
            },
            Expr::Member { obj, name } if matches!(ast.get_expr(*obj), Expr::Ident(n) if *n == value) => {
                match name.as_str() {
                    "argv" => "string[]",
                    "stdout" => "__ProcessStdout",
                    "stderr" => "__ProcessStderr",
                    "stdin" => "__ProcessStdin",
                    _ => continue,
                }
            }
            // the members the lowering reads by their shape
            Expr::Member { obj, name } if matches!(ast.get_expr(*obj), Expr::Ident(n) if is_process(n)) => {
                match name.as_str() {
                    "platform" => "string",
                    _ => continue,
                }
            }
            _ => continue,
        };
        let held = mangle(held, k);
        if let Stmt::LetDecl { type_ann, .. } = &mut ast.stmts[i] {
            *type_ann = Some(held);
        }
    }
}

/// Parse `src` into the program, ahead of every statement of its own.
fn splice(ast: &mut Ast, src: &str) {
    let tokens = crate::lexer::tokenize(src).expect("process lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let offset = crate::parser::parse_into(src, &tokens, ast).expect("process parse");
    // the parsed spans index this source, not the program's
    let sentinel = crate::lexer::Span { start: 0, end: 0 };
    for sp in ast.type_ann_spans.iter_mut().skip(type_ann_base) {
        *sp = sentinel;
    }
    for sp in ast.expr_spans.iter_mut().skip(expr_base) {
        *sp = sentinel;
    }
    for s in &mut ast.stmts[offset..] {
        crate::modules::splice::clear_injected_spans(s);
    }
    let injected: Vec<Stmt> = ast.stmts.split_off(offset);
    ast.stmts.splice(0..0, injected);
}

#[cfg(test)]
mod tests {
    use super::{ARGV, Argv, ENV, VALUE, inject_process, only_known_shapes};
    use crate::ast::{Ast, Expr, Stmt, toplevel_binds};
    use crate::{lexer, parser};

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    /// Whether the object was injected, and how many expressions read
    /// the object and its `env`. The entry scan never answers "nothing
    /// to do" for a program the full walk rewrites.
    fn injected(src: &str) -> (bool, usize, usize) {
        let mut ast = parsed(src);
        let before = ast.stmts.len();
        let fast = only_known_shapes(&ast).0;
        inject_process(&mut ast);
        let class = toplevel_binds(&ast, "__Process");
        let argv = toplevel_binds(&ast, ARGV);
        assert_eq!(class || argv, ast.stmts.len() > before, "{src}");
        assert!(!(fast && class), "{src}");
        let count = |name: &str| {
            (ast.exprs.iter())
                .filter(|e| matches!(e, Expr::Ident(n) if n == name))
                .count()
        };
        (class, count(VALUE), count(ENV))
    }

    #[test]
    fn the_shapes_the_lowering_knows_leave_the_program_as_it_was() {
        for src in [
            "console.log(process.platform, process.cwd());\n",
            "console.log(process.env.HOME);\nprocess.stdout.write(\"x\");\n",
            "process.stderr.write(\"x\");\nprocess.exit(0);\n",
            "console.log(typeof process, typeof __torajs_process);\n",
        ] {
            let mut ast = parsed(src);
            assert_eq!(only_known_shapes(&ast), (true, Argv::None), "{src}");
            let before = format!("{:?}{:?}", ast.exprs, ast.stmts);
            inject_process(&mut ast);
            assert_eq!(format!("{:?}{:?}", ast.exprs, ast.stmts), before, "{src}");
        }
    }

    /// The `__process_argv` declaration, if any: whether it is `let`,
    /// and how many expressions read it.
    fn argv_binding(ast: &Ast, name: &str) -> Option<(bool, usize)> {
        let mutable = ast.stmts.iter().find_map(|s| match s {
            Stmt::LetDecl {
                name: n, mutable, ..
            } if n == name => Some(*mutable),
            _ => None,
        })?;
        let reads = (ast.exprs.iter())
            .filter(|e| matches!(e, Expr::Ident(n) if n == name))
            .count();
        Some((mutable, reads))
    }

    #[test]
    fn every_argv_read_reads_one_binding() {
        for (src, reads, mutable) in [
            (
                "console.log(process.argv.length, process.argv[0]);\n",
                2,
                false,
            ),
            (
                "const w = process.argv[3].split(\",\");\nconst a = process.argv;\n",
                2,
                false,
            ),
            (
                "function f() { return process.argv; }\nconsole.log(f() === process.argv);\n",
                2,
                false,
            ),
            // a write reaches the binding every read reads
            (
                "process.argv = [\"a\"];\nconsole.log(process.argv);\n",
                2,
                true,
            ),
            (
                "process.argv ??= [];\nconsole.log(process.argv);\n",
                3,
                true,
            ),
        ] {
            let mut ast = parsed(src);
            assert_ne!(only_known_shapes(&ast).1, Argv::None, "{src}");
            inject_process(&mut ast);
            assert!(!toplevel_binds(&ast, "__Process"), "{src}");
            assert_eq!(argv_binding(&ast, ARGV), Some((mutable, reads)), "{src}");
        }
        // a parameter of the name is its own
        let mut ast = parsed("function f(process: any) { return process.argv; }\nf(1);\n");
        inject_process(&mut ast);
        assert!(!toplevel_binds(&ast, ARGV));
    }

    #[test]
    fn one_read_evaluated_once_reads_the_runtime_call() {
        for src in [
            "const n = parseInt(process.argv[2], 10);\n",
            "console.log(process.argv.length, process.platform);\n",
            "let s = 1;\ns = (process.argv[3] ?? \"d\").length + s;\n",
            "export const t: string = process.argv[1] as string;\n",
        ] {
            let mut ast = parsed(src);
            assert!(
                matches!(only_known_shapes(&ast), (true, Argv::Consumed(_))),
                "{src}"
            );
            let before = format!("{:?}{:?}", ast.exprs, ast.stmts);
            inject_process(&mut ast);
            assert_eq!(format!("{:?}{:?}", ast.exprs, ast.stmts), before, "{src}");
        }
        // evaluated more than once, or the array itself escapes
        for src in [
            "for (let i = 0; i < 2; i++) console.log(process.argv[0]);\n",
            "function f() { return process.argv[0]; }\nf();\n",
            "const f = () => process.argv.length;\nf();\n",
            "if (Math.random() > 0.5) console.log(process.argv[0]);\n",
            "const t = Math.random() > 0.5 ? process.argv[1] : \"\";\n",
            "const v = Math.random() > 0.5 && process.argv[1];\n",
            "const w = \"d\" ?? process.argv[1];\n",
            "class C { x = process.argv[0]; }\nnew C();\n",
            "const a = process.argv;\n",
            "console.log(process.argv.slice(1));\n",
        ] {
            let mut ast = parsed(src);
            inject_process(&mut ast);
            assert_eq!(argv_binding(&ast, ARGV), Some((false, 1)), "{src}");
        }
        // a program's own top-level `process` is not the global one
        let src = "const process = { argv: [\"a\"] };\nconsole.log(process.argv[0]);\n";
        let mut ast = parsed(src);
        assert!(!super::argv_once::at_top(&ast, ast_argv(&ast)), "{src}");
        inject_process(&mut ast);
        assert_eq!(argv_binding(&ast, ARGV), None);
    }

    /// The program's one `process.argv` access.
    fn ast_argv(ast: &Ast) -> crate::ast::ExprId {
        let i = (ast.exprs.iter())
            .position(|e| matches!(e, Expr::Member { name, .. } if name == "argv"))
            .expect("an argv access");
        crate::ast::ExprId(i as u32)
    }

    #[test]
    fn with_the_object_every_argv_reads_its_own_field() {
        for src in [
            "const p = process;\nconsole.log(p.argv === process.argv);\n",
            "const p = process;\np.argv = [\"a\"];\nconsole.log(process.argv);\n",
            "process.argv = [\"a\"];\nconsole.log(Object.keys(process));\n",
            "delete process.argv;\nconsole.log(process.argv);\n",
        ] {
            let (class, value, _) = injected(src);
            assert!(class, "{src}");
            assert!(value >= 2, "{src}");
            let mut ast = parsed(src);
            inject_process(&mut ast);
            assert_eq!(argv_binding(&ast, ARGV), None, "{src}");
        }
    }

    #[test]
    fn a_name_the_program_spells_moves_every_injected_name_apart() {
        let src = "const __process_argv = 1;\nconsole.log(__process_argv, process.argv);\n";
        let mut ast = parsed(src);
        inject_process(&mut ast);
        assert_eq!(argv_binding(&ast, ARGV), Some((false, 1)));
        assert_eq!(argv_binding(&ast, "__process1_argv"), Some((false, 1)));
        let src = "let __Process = 0, __Process1Stdout = 0, __process2_env = 0;\n\
                   console.log(process, __Process, __Process1Stdout, __process2_env);\n";
        let mut ast = parsed(src);
        inject_process(&mut ast);
        assert!(toplevel_binds(&ast, "__Process3"));
        assert!(toplevel_binds(&ast, "__process3_value"));
        assert!(!toplevel_binds(&ast, "__process_value"));
    }

    #[test]
    fn what_the_entry_scan_cannot_answer_the_walk_leaves_alone() {
        for src in [
            "function f(process: number) { return process; }\nconsole.log(f(1));\n",
            "const process = { a: 1 };\nconsole.log(process);\n",
            "process.exitCode = 1;\n",
            "process.argv[0] += \"x\";\n",
        ] {
            assert!(!only_known_shapes(&parsed(src)).0, "{src}");
            assert!(!injected(src).0, "{src}");
        }
    }

    #[test]
    fn a_read_as_a_value_reads_the_object() {
        for src in [
            "const o = process;\n",
            "const out = process.stdout;\n",
            "console.log(typeof process.stdin);\n",
            "console.log(__torajs_process === process);\n",
            "console.log(typeof process.argv, Object.keys(process));\n",
            "process.stdout.write?.(\"x\");\n",
            "console.log(process.env.HOME());\n",
        ] {
            let (class, value, env) = injected(src);
            assert!(class, "{src}");
            // the program's own reads, besides the injected source's one env
            assert!(value + env >= 2, "{src}");
        }
    }

    #[test]
    fn env_read_as_an_object_takes_every_name_read_with_it() {
        let src = "const e = process.env;\nconsole.log(process.env.HOME);\n\
                   process.env.X = \"1\";\ndelete process.env.X;\n";
        let (class, _, env) = injected(src);
        assert!(class);
        // the four in the program, and the injected source's own
        assert_eq!(env, 4 + 1);
        // a write through a name alone makes env an object too
        let (class, _, env) = injected("process.env.X = \"1\";\nconsole.log(process.env.X);\n");
        assert!(class);
        assert_eq!(env, 2 + 1);
    }

    #[test]
    fn process_read_as_a_value_takes_every_name_read_with_it() {
        // an alias of process reaches env
        let src = "const p = process;\np.env.X = \"1\";\nconsole.log(process.env.X);\n";
        let (class, value, env) = injected(src);
        assert!(class && value >= 1);
        // the name read, and the injected source's own
        assert_eq!(env, 1 + 1);
        // a stream member read as a value reaches no env
        let (class, _, env) =
            injected("const out = process.stdout;\nconsole.log(process.env.X);\n");
        assert!(class);
        assert_eq!(env, 1);
    }
}
