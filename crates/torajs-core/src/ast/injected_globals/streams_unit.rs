//! The source the streams unit is compiled from: every stream class the
//! injection can splice ([`Want::unit`]), each by its hidden name, so a
//! program that declares a class of a global name links the unit as
//! one that does not. The statements that define the classes on the
//! global object are the linking program's, not the unit's.

use super::super::{Ast, Stmt};
use super::streams_compose::{Want, compose};
use crate::ast::unit_marks::UnitSource;

/// Splice the unit's source in front of its (empty) program and record
/// what it exports, when the unit compiled is the streams unit; whether
/// it was.
pub(in crate::ast) fn inject(ast: &mut Ast) -> bool {
    let streams = (ast.units.unit.as_ref()).is_some_and(|u| u.source == UnitSource::Streams);
    if !streams {
        return false;
    }
    let (src, public) = unit_source(ast);
    // the unit's own program is empty, so this parse starts an empty
    // arena and keeps the class spans it records; they index the
    // spliced source, not the program text every span slices
    let spans = (
        ast.class_decl_spans.clone(),
        ast.class_decl_spans_by_decl.clone(),
    );
    super::parse_in_front(ast, &src, "Streams");
    (ast.class_decl_spans, ast.class_decl_spans_by_decl) = spans;
    crate::ast::unit_marks::note_streams(ast, &public);
    true
}

/// The source of every class the streams unit holds, which no program
/// reading decides, and the names its public classes are declared as.
pub(in crate::ast) fn source() -> (String, Vec<&'static str>) {
    unit_source(&Ast::default())
}

/// The function the streams unit exports so that each public generic
/// class has a factory: nothing in the unit constructs
/// `TransformStream`, and a class's factory is instantiated only where
/// some `new` names it. Its body runs only when a program calls it.
pub(in crate::ast) const FACTORIES: &str = "__streams_unit_factories";

/// The spliced classes, then [`FACTORIES`] constructing each public
/// generic class with every type argument `any`; the public classes'
/// names.
fn unit_source(ast: &Ast) -> (String, Vec<&'static str>) {
    let (mut src, classes) = compose(ast, &Want::unit());
    let public: Vec<&'static str> = classes.iter().map(|b| b.class).collect();
    let tokens = crate::lexer::tokenize(&src).unwrap_or_else(|e| panic!("Streams lex: {e:?}"));
    let parsed =
        crate::parser::parse(&src, &tokens).unwrap_or_else(|e| panic!("Streams parse: {e:?}"));
    let news: Vec<String> = (parsed.stmts.iter())
        .filter_map(|s| match s {
            Stmt::ClassDecl {
                name, type_params, ..
            } if !type_params.is_empty() && public.contains(&name.as_str()) => {
                let args = vec!["any"; type_params.len()].join(", ");
                Some(format!("new {name}<{args}>()"))
            }
            _ => None,
        })
        .collect();
    src.push_str(&format!(
        "\nfunction {FACTORIES}(): any[] {{\n  return [{}];\n}}\n",
        news.join(", ")
    ));
    (src, public)
}

#[cfg(test)]
mod tests {
    use super::source;
    use crate::{lexer, parser};

    #[test]
    fn the_unit_source_holds_every_public_class_but_the_decoder_stream() {
        let (src, mut named) = source();
        let tokens = lexer::tokenize(&src).expect("lexes");
        let ast = parser::parse(&src, &tokens).expect("parses");
        let classes: Vec<&str> = (ast.stmts.iter())
            .filter_map(|s| match s {
                crate::ast::Stmt::ClassDecl { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        let mut public: Vec<&str> = (classes.iter().copied())
            .filter(|c| super::super::hidden_names::global_of(c).is_some())
            .collect();
        assert_eq!(public.len(), 13, "{public:?}");
        public.sort();
        named.sort();
        assert_eq!(public, named);
        assert!(!public.contains(&"__TextDecoderStream"));
        assert!(public.contains(&"__ReadableStream"));
        assert!(!src.contains("__torajs_global_fn_declare"));
        // no abort signal is spliced, so none of its placeholders is left
        assert!(!src.contains("$S.") && !src.contains("$S)"));
        assert!(src.contains("pipeTo(") && src.contains("pipeThrough("));
        // each public generic class has its factory instantiated
        for c in ["__ReadableStream<any>()", "__WritableStream<any>()"] {
            assert!(src.contains(&format!("new {c}")), "{c}");
        }
        assert!(src.contains("new __TransformStream<any, any>()"));
    }
}
