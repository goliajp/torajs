//! A conditional choosing between a generator's iterator and its
//! all-`any` twin's, handed to a slot the program typed with a class of
//! its own: each branch is held to that class as it would be alone, so
//! an `any` argument to one of the calls lets in nothing a typed
//! argument is refused for.

use std::collections::HashSet;

use torajs_core::parser::Dialect;
use torajs_core::{check, lexer, parser};

/// Check `src` with the twin of every generator in `seeded` already
/// cut, then compile again with what the check asks for, as the driver
/// does.
fn check_seeded(src: &str, seeded: &[&str]) -> Result<(), String> {
    let mut requests: HashSet<String> = seeded.iter().map(|s| s.to_string()).collect();
    loop {
        let tokens = lexer::tokenize(src).expect("fixture lexes");
        let mut ast = parser::parse_program_asked(src, &tokens, false, Dialect::Ts, &requests)
            .expect("fixture parses");
        ast.source = src.to_string();
        ast.warm_newline_cache();
        crate::ast_pipeline::run_ast_prelude(&mut ast).expect("prelude");
        crate::ast_pipeline::run_ast_desugar_pipeline(&mut ast).expect("desugar");
        let artifacts = check::check_with_arity(&ast)?;
        let asked = &artifacts.5.mono_ast.recompile_requests;
        if asked.is_subset(&requests) {
            return Ok(());
        }
        requests.extend(asked.iter().cloned());
    }
}

fn program(class: &str, arg: &str) -> String {
    format!(
        "class E {class}\nfunction* h(n: number) {{ yield n }}\nconst s: any = 1\n\
         const e: E = Date.now() < 0 ? h(1) : h({arg})\nconsole.log(e instanceof E)\n"
    )
}

#[test]
fn a_class_with_fields_refuses_the_iterator_whichever_call_is_the_twins() {
    for seeded in [&[][..], &["h"][..]] {
        for arg in ["2", "s"] {
            let src = program("{ x = 1 }", arg);
            let e = check_seeded(&src, seeded).expect_err(&src);
            assert!(e.contains("ClassRef(\"E\")"), "{e}\n{src}");
        }
    }
}

#[test]
fn a_class_the_iterator_fits_takes_it_whichever_call_is_the_twins() {
    for seeded in [&[][..], &["h"][..]] {
        for arg in ["2", "s"] {
            let src = program("{}", arg);
            check_seeded(&src, seeded).unwrap_or_else(|e| panic!("{e}\n{src}"));
        }
    }
}
