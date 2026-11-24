//! `FormData` (XMLHttpRequest Standard §5) as injected TypeScript
//! ([`super::form_data_src`]).
//!
//! Injected for a program with a free read of `FormData` (or of
//! `globalThis.FormData`); a program that declares the name keeps its
//! own. The Blob branch of an entry comes only with a free read of
//! `Blob` or `File` by a program that declares neither: it names
//! `File`, so the injection runs before the Blob injection, which then
//! brings both classes.

use super::super::{Ast, Expr, toplevel_binds};
use super::form_data_src::{BLOB_ENTRY, SRC, STRING_ENTRY};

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
    let own = |n: &str| toplevel_binds(ast, n) || super::declares_class(ast, n);
    // the program's own class keeps the name, and the injected class has
    // no hidden one beside it: a cast read of the global object brings
    // nothing, while a direct `globalThis.FormData` read still brings a
    // second class of the name, which fails to compile rather than
    // reading a wrong value
    if (own(NAME) && !reads_global_directly(ast)) || !super::read_free(ast, NAME) {
        return None;
    }
    let blobs = !own("Blob")
        && !own("File")
        && (super::read_free(ast, "Blob") || super::read_free(ast, "File"));
    let entry = if blobs {
        BLOB_ENTRY.replace("$Blob", "Blob").replace("$File", "File")
    } else {
        STRING_ENTRY.to_string()
    };
    let src = SRC.replace("$BLOB_ENTRY", &entry).replace("$FD", NAME);
    let src = super::with_global_property(ast, &src, NAME);
    super::parse_in_front(ast, &src, NAME);
    Some((NAME, blobs))
}

/// Some `globalThis.FormData` member read with no cast over `globalThis`.
fn reads_global_directly(ast: &Ast) -> bool {
    (ast.exprs.iter()).any(|e| match e {
        Expr::Member { obj, name } => {
            name == NAME && matches!(ast.get_expr(*obj), Expr::Ident(g) if g == super::GLOBAL)
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::inject;
    use crate::ast::{Ast, toplevel_binds};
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
        // beside the program's own class, a cast read of the global object
        // brings no second class of the name; a direct read still does
        let cast = "class FormData {}\nconsole.log(typeof (globalThis as any).FormData);\n";
        assert_eq!(injected(cast).0, None);
        let direct =
            "class FormData {}\nconst G: any = globalThis.FormData;\nconsole.log(typeof G);\n";
        assert_eq!(injected(direct).0, Some(("FormData", false)));
        let blob = "class Blob {}\nconsole.log(new FormData(), new Blob());\n";
        assert_eq!(injected(blob).0, Some(("FormData", false)));
    }
}
