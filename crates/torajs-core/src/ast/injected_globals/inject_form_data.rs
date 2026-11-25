//! `FormData` (XMLHttpRequest Standard §5) as injected TypeScript
//! ([`super::form_data_src`]).
//!
//! Injected for a program with a free read of `FormData` (or of
//! `globalThis.FormData`); a program that declares the name keeps its
//! own, and the injected class takes the hidden name
//! ([`super::hidden_names`]). The Blob branch of an entry comes only
//! with a free read of `Blob` or `File` by a program that declares
//! neither: it names `File`, so the injection runs before the Blob
//! injection, which then brings both classes.

use super::super::{Ast, toplevel_binds};
use super::form_data_src::{BLOB_ENTRY, SRC, STRING_ENTRY};
use super::hidden_names::Binding;

pub(super) const NAME: &str = "FormData";

/// Run only for a program that spells `FormData` (the entry scan of
/// `injected_globals`). Answers the class's name when it was injected,
/// and whether its entries take Blobs.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) -> Option<(&'static str, bool)> {
    let helpers = ["__FormData_entry", "__FormData_arity"];
    if helpers
        .iter()
        .any(|n| ast.source_dunder_idents.contains(*n))
    {
        return None;
    }
    let b = Binding::read(ast, NAME)?;
    let own = |n: &str| toplevel_binds(ast, n) || super::declares_class(ast, n);
    let blobs = !own("Blob")
        && !own("File")
        && (super::read_free(ast, "Blob") || super::read_free(ast, "File"));
    let entry = if blobs {
        BLOB_ENTRY.replace("$Blob", "Blob").replace("$File", "File")
    } else {
        STRING_ENTRY.to_string()
    };
    let src = SRC.replace("$BLOB_ENTRY", &entry).replace("$FD", b.class);
    let src = b.on_global(ast, &src);
    super::parse_in_front(ast, &src, NAME);
    Some((b.class, blobs))
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, Expr, Stmt, toplevel_binds};
    use crate::{lexer, parser};

    /// (what the injection answered, whether `File` is read free after it)
    fn injected(src: &str) -> (Option<(&'static str, bool)>, bool) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let r = inject(&mut ast);
        (
            r,
            super::super::read_free(&ast, "File") && !toplevel_binds(&ast, "File"),
        )
    }

    #[test]
    fn a_free_read_injects_the_class() {
        let (r, file) = injected("const f = new FormData();\nf.append(\"a\", \"b\");\n");
        assert_eq!(r, Some(("FormData", false)));
        assert!(!file);
        let (r, file) = injected("const f = new FormData();\nf.append(\"a\", new Blob([]));\n");
        assert_eq!(r, Some(("FormData", true)));
        assert!(file);
    }

    #[test]
    fn its_own_declaration_keeps_it() {
        assert_eq!(injected("console.log(1);\n").0, None);
        let own = "class FormData {}\nconsole.log(new FormData());\n";
        assert_eq!(injected(own).0, None);
        let unread = "class FormData {}\nconsole.log(new FormData());\n";
        assert_eq!(injected(unread).0, None);
        let blob = "class Blob {}\nconsole.log(new FormData(), new Blob());\n";
        assert_eq!(injected(blob).0, Some(("FormData", false)));
    }

    #[test]
    fn a_read_beside_the_programs_own_class_injects_the_hidden_one() {
        // a read of the global object, cast or not (a cast in a `new` head
        // reads as a direct one), brings the injected class under the
        // hidden name beside the program's own class of the name
        let reads = [
            "const G: any = (globalThis as any).FormData;\nconsole.log(G);\n",
            "const G: any = globalThis.FormData;\nconsole.log(typeof G);\n",
            "console.log(new (globalThis as any).FormData());\n",
        ];
        for (i, read) in reads.into_iter().enumerate() {
            let src = format!("class FormData {{ mine = 1; }}\n{read}");
            let tokens = lexer::tokenize(&src).expect("lexes");
            let mut ast: Ast = parser::parse(&src, &tokens).expect("parses");
            assert_eq!(inject(&mut ast), Some(("__FormData", false)), "{src}");
            assert!(toplevel_binds(&ast, "__FormData"));
            let own = |s: &Stmt| matches!(s, Stmt::ClassDecl { name, .. } if name == "FormData");
            assert_eq!(ast.stmts.iter().filter(|s| own(s)).count(), 1, "{src}");
            let declare =
                |e: &Expr| matches!(e, Expr::Ident(n) if n == "__torajs_global_fn_declare");
            let named = |e: &Expr| matches!(e, Expr::String(s) if s == "FormData");
            assert!(ast.exprs.iter().any(named));
            assert!(i == 2 || ast.exprs.iter().any(declare), "{src}");
        }
    }
}
