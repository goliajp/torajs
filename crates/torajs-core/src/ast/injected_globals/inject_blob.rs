//! `Blob` and `File` (File API §3, §4) as injected TypeScript
//! ([`super::blob_src`]).
//!
//! Injected for a program with a free read of either name (or a read of
//! `globalThis.<name>`): `File` extends `Blob`, so a read of `File`
//! brings both, and a read of `Blob` alone brings `Blob` alone. A
//! program that declares one of the names keeps its own, and the
//! injected class takes a hidden binding name. Both are serializable:
//! a program that also clones gets the copy `structuredClone` makes of
//! them.

use super::super::{Ast, toplevel_binds};
use super::blob_src as src;

pub(super) const BLOB: &str = "Blob";
pub(super) const FILE: &str = "File";

/// Run only for a program that spells one of the names (the entry scan
/// of `injected_globals`); `clones` says whether the program gets
/// `structuredClone`. Answers the line `structuredClone`'s walk copies
/// a blob with, `None` when nothing was injected.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, clones: bool) -> Option<String> {
    let free = super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts);
    let read = |name: &str| {
        super::reads_through_global_object(ast, name) || free.iter().any(|n| n == name)
    };
    let file = read(FILE);
    if !file && !read(BLOB) {
        return None;
    }
    let blob = binding(ast, BLOB, "__Blob");
    let file = file.then(|| binding(ast, FILE, "__File"));
    let hook = |s: &str, at: &str, with: &str| s.replace(at, if clones { with } else { "" });
    let mut out = String::new();
    if clones {
        out.push_str(src::CLONE_HEAD);
        if file.is_some() {
            out.push_str(src::CLONE_FILE_HEAD);
        }
    }
    out.push_str(&hook(src::BLOB_SRC, "$BLOB_CLONE", src::BLOB_CLONE));
    if file.is_some() {
        out.push_str(&hook(src::FILE_SRC, "$FILE_CLONE", src::FILE_CLONE));
    }
    if clones {
        let line = if file.is_some() {
            src::CLONE_FILE_LINE
        } else {
            ""
        };
        out.push_str(&src::CLONE_FN.replace("$CLONE_FILE", line));
    }
    if let Some((class, _)) = file {
        out = out.replace("$File", class);
    }
    out = out.replace("$Blob", blob.0);
    for (class, own) in [Some(blob), file].into_iter().flatten() {
        if !own {
            out = super::with_global_property(ast, &out, class);
        }
    }
    super::parse_in_front(ast, &out, BLOB);
    Some(if clones {
        format!(
            "\n    else if (v instanceof {}) out = __Blob_clone(v);",
            blob.0
        )
    } else {
        String::new()
    })
}

/// The name an injected class is declared as, and whether the program
/// declares the name itself.
fn binding(ast: &Ast, name: &'static str, hidden: &'static str) -> (&'static str, bool) {
    let own = toplevel_binds(ast, name) || super::declares_class(ast, name);
    (if own { hidden } else { name }, own)
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
    use crate::{lexer, parser};

    fn injected(src: &str, clones: bool) -> (Option<String>, Ast) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let copy = inject(&mut ast, clones);
        (copy, ast)
    }

    #[test]
    fn a_read_of_file_brings_both_and_of_blob_brings_blob() {
        let (copy, ast) = injected("console.log(new File([], \"a\").name);\n", false);
        assert_eq!(copy.as_deref(), Some(""));
        assert!(toplevel_binds(&ast, "Blob") && toplevel_binds(&ast, "File"));
        let (copy, ast) = injected("new Blob([\"hi\"]).text();\n", false);
        assert!(copy.is_some());
        assert!(toplevel_binds(&ast, "Blob") && !toplevel_binds(&ast, "File"));
        assert!(!toplevel_binds(&ast, "__Blob_clone"));
        let (_, ast) = injected("console.log(typeof globalThis.Blob);\n", false);
        assert!(toplevel_binds(&ast, "Blob"));
    }

    #[test]
    fn no_free_read_injects_nothing() {
        for src in [
            "console.log(1);\n",
            "function f(Blob: number) { return Blob; }\nconsole.log(f(1));\n",
            "const o = { File: 1 };\nconsole.log(o.File);\n",
        ] {
            assert!(injected(src, true).0.is_none(), "{src}");
        }
    }

    #[test]
    fn a_program_that_clones_gets_the_copy() {
        let (copy, ast) = injected("new File([], \"a\");\n", true);
        assert!(copy.unwrap().contains("instanceof Blob"));
        assert!(toplevel_binds(&ast, "__Blob_clone") && toplevel_binds(&ast, "__File_of"));
        let (_, ast) = injected("new Blob([]);\n", true);
        assert!(toplevel_binds(&ast, "__Blob_clone") && !toplevel_binds(&ast, "__File_of"));
    }

    #[test]
    fn a_declaration_of_one_name_hides_the_injected_class() {
        let src = "class Blob { x = 1; }\nconsole.log(new Blob().x, new File([], \"a\"));\n";
        let (copy, ast) = injected(src, false);
        assert!(copy.is_some());
        assert!(toplevel_binds(&ast, "__Blob") && toplevel_binds(&ast, "File"));
    }
}
