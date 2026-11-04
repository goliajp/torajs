//! The global `process` read as a value: an object built from the
//! members the lowering knows by their shape.
//!
//! `process.argv`, `process.platform`, `process.cwd()`, `process.exit(c)`,
//! `process.env.NAME` and `process.stdout.write(s)` lower straight to
//! runtime calls and need no object. Any other read of `process`, or of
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

use super::super::{Ast, Expr, ExprId, Stmt, toplevel_binds};
use super::builtin_calls::{Shape, top_sites};
use crate::check_type_of_ident::host_names;
use crate::modules::load_builtin::{RESERVED_PROCESS, is_process};
use std::collections::HashSet;

/// The injected process object and its `env` object.
const VALUE: &str = "__process_value";
const ENV: &str = "__process_env";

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

pub fn inject_process(ast: &mut Ast) {
    // one arena scan answers the common case: no `process` read as a value
    if only_known_shapes(ast) {
        return;
    }
    inject(ast);
}

/// Whether every `process` of the arena is one [`inject`] leaves as it
/// is: the receiver of a member other than `env` / `stdout` / `stderr` /
/// `stdin`, of `process.env.NAME` read, or of a `process.stdout.write(s)`
/// / `process.stderr.write(s)` call; or the operand of `typeof`. One
/// pass, no allocation: each `process` is counted once, and once more
/// from the node that makes it such a receiver. A write to a member of
/// `process` or of one of its members sends the program to [`inject`]:
/// a compound write reads a copy of its target sharing the receiver,
/// which would be counted twice.
fn only_known_shapes(ast: &Ast) -> bool {
    let is_p = |e: ExprId| matches!(ast.get_expr(e), Expr::Ident(n) if is_process(n));
    // the member name of `process.<name>`
    let on_p = |e: ExprId| match ast.get_expr(e) {
        Expr::Member { obj, name } if is_p(*obj) => Some(name.as_str()),
        _ => None,
    };
    let (mut sites, mut known) = (0usize, 0usize);
    for e in &ast.exprs {
        match e {
            Expr::Ident(n) if is_process(n) => sites += 1,
            Expr::TypeOf { expr } if is_p(*expr) => known += 1,
            Expr::Member { obj, name } => {
                let other = !matches!(name.as_str(), "env" | "stdout" | "stderr" | "stdin");
                if (other && is_p(*obj)) || on_p(*obj) == Some("env") {
                    known += 1;
                }
            }
            Expr::Call { callee, .. } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    continue;
                };
                match on_p(*obj) {
                    // `process.env.NAME(...)` reads env as an object
                    Some("env") => return false,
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
                    return false;
                }
            }
            _ => {}
        }
    }
    sites == known
}

#[inline(never)]
fn inject(ast: &mut Ast) {
    if !host_names::available("process", host_names::profile(ast)) {
        return;
    }
    let mut names = HashSet::from([RESERVED_PROCESS.to_string()]);
    if !toplevel_binds(ast, "process") {
        names.insert("process".to_string());
    }
    let shape = Shape::of(ast);
    let typeof_operands: HashSet<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::TypeOf { expr } => Some(*expr),
            _ => None,
        })
        .collect();
    let mut reads = Vec::new();
    // the `process.env.NAME` reads, in case `env` is read as an object
    let mut env_names = Vec::new();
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
    if reads.is_empty() {
        return;
    }
    if (reads.iter()).any(|r| matches!(r, Read::Env(..) | Read::Process(_))) {
        reads.append(&mut env_names);
    }
    for read in reads {
        match read {
            Read::Process(site) | Read::Stream(site) => {
                ast.exprs[site.0 as usize] = Expr::Ident(VALUE.to_string())
            }
            Read::Env(member, site) => {
                ast.exprs[member.0 as usize] = Expr::Ident(ENV.to_string());
                ast.tombstone_expr(site);
            }
        }
    }
    splice(ast);
    annotate_bindings(ast);
}

/// Give a top-level binding of one of the objects the type it holds: a
/// namespace object's field over it is a cell over its slot, and an
/// unannotated binding of a member read gets none.
fn annotate_bindings(ast: &mut Ast) {
    // the env object's type as the parser spelled it in the injected source
    let env_ty = (ast.stmts.iter()).find_map(|s| match s {
        Stmt::LetDecl { name, type_ann, .. } if name == ENV => type_ann.clone(),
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
            Expr::Ident(n) if n == VALUE => "__Process",
            Expr::Ident(n) if n == ENV => match &env_ty {
                Some(ty) => ty.as_str(),
                None => continue,
            },
            Expr::Member { obj, name } if matches!(ast.get_expr(*obj), Expr::Ident(n) if n == VALUE) => {
                match name.as_str() {
                    "stdout" => "__ProcessStdout",
                    "stderr" => "__ProcessStderr",
                    "stdin" => "__ProcessStdin",
                    _ => continue,
                }
            }
            _ => continue,
        };
        let held = held.to_string();
        if let Stmt::LetDecl { type_ann, .. } = &mut ast.stmts[i] {
            *type_ann = Some(held);
        }
    }
}

/// Parse [`SRC`] into the program, ahead of every statement of its own.
fn splice(ast: &mut Ast) {
    let tokens = crate::lexer::tokenize(SRC).expect("process lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let offset = crate::parser::parse_into(SRC, &tokens, ast).expect("process parse");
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
    use super::{ENV, VALUE, inject_process, only_known_shapes};
    use crate::ast::{Ast, Expr, toplevel_binds};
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
        let fast = only_known_shapes(&ast);
        inject_process(&mut ast);
        let class = toplevel_binds(&ast, "__Process");
        assert_eq!(class, ast.stmts.len() > before, "{src}");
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
            "console.log(process.argv.length, process.platform, process.cwd());\n",
            "const words = process.argv[3].split(\",\");\nconst a = process.argv;\n",
            "console.log(process.env.HOME);\nprocess.stdout.write(\"x\");\n",
            "process.stderr.write(\"x\");\nprocess.exit(0);\n",
            "console.log(typeof process, typeof __torajs_process);\n",
        ] {
            let mut ast = parsed(src);
            assert!(only_known_shapes(&ast), "{src}");
            let before = format!("{:?}{:?}", ast.exprs, ast.stmts);
            inject_process(&mut ast);
            assert_eq!(format!("{:?}{:?}", ast.exprs, ast.stmts), before, "{src}");
        }
    }

    #[test]
    fn what_the_entry_scan_cannot_answer_the_walk_leaves_alone() {
        for src in [
            "function f(process: number) { return process; }\nconsole.log(f(1));\n",
            "const process = { a: 1 };\nconsole.log(process);\n",
            "process.exitCode = 1;\n",
            "process.argv[0] += \"x\";\n",
        ] {
            assert!(!only_known_shapes(&parsed(src)), "{src}");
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
