//! A function the `Function` constructor (or one of its generator and
//! async kinds) builds at run time, compiled on its own as a unit:
//! §20.2.1.1.1 CreateDynamicFunction assembles its source text, checks
//! the parameters and the body each on their own, and the unit's one
//! entry returns the function the text declares.

use torajs_core::ast::Stmt;
use torajs_core::ast::unit_marks::UnitSpec;
use torajs_core::dialect::Dialect;
use torajs_core::ssa::{Module, TargetFacts};
use torajs_core::{lexer, parser};
use torajs_link::phase_timer::PhaseTimer;

use crate::front::Front;

/// The name of the function a dynamic unit exports: called with no
/// arguments, it returns the function the source declares. A getter
/// rather than the declaration itself, which would need the unit's
/// init to have run.
pub const ENTRY: &str = torajs_core::ast::unit_marks::DYNAMIC_ENTRY;

/// Which constructor builds the function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FnKind {
    Plain,
    Generator,
    Async,
    AsyncGenerator,
}

impl FnKind {
    /// The kind the run-time service names by number: 1 `Function`,
    /// 2 `GeneratorFunction`, 3 `AsyncFunction`, 4 `AsyncGeneratorFunction`.
    pub fn from_service_kind(kind: i64) -> Option<FnKind> {
        match kind {
            1 => Some(FnKind::Plain),
            2 => Some(FnKind::Generator),
            3 => Some(FnKind::Async),
            4 => Some(FnKind::AsyncGenerator),
            _ => None,
        }
    }

    /// §20.2.1.1.1 steps 6–9: the text before the function's name.
    fn prefix(self) -> &'static str {
        match self {
            FnKind::Plain => "function",
            FnKind::Generator => "function*",
            FnKind::Async => "async function",
            FnKind::AsyncGenerator => "async function*",
        }
    }
}

/// Why a dynamic function was not compiled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicError {
    /// The source is not a function of the kind asked for: the
    /// constructor throws a SyntaxError carrying the parser's text.
    Syntax(String),
    /// The source is one, but the compiler cannot build it yet.
    Unsupported(String),
}

/// A dynamic function's unit, lowered.
pub struct DynamicUnit {
    pub module: Module,
    /// The function's `length` (§20.2.1.1.1 step 28).
    pub param_count: u32,
}

/// §20.2.1.1.1 steps 14–19: the source text of the function whose
/// parameter texts are `params` and whose body text is `body`. The
/// newline after the parameters keeps a `//` comment in them from
/// reaching the body.
pub fn source_text(kind: FnKind, params: &[&str], body: &str) -> String {
    let p = params.join(",");
    format!("{} anonymous({p}\n) {{\n{body}\n}}", kind.prefix())
}

/// The unit `seq`, whose class tags start after `tag_base`, of the
/// dynamic function `params` and `body` of `kind`, lowered for `facts`.
pub fn lower_dynamic(
    kind: FnKind,
    params: &[&str],
    body: &str,
    tag_base: u32,
    seq: u32,
    facts: TargetFacts,
) -> Result<DynamicUnit, DynamicError> {
    let param_count = check_syntax(kind, params, body)?;
    let src = format!(
        "export function {ENTRY}(): any {{\n  return {};\n}}\n",
        source_text(kind, params, body)
    );
    let spec = UnitSpec::dynamic(tag_base, seq);
    let front = Front {
        target: None,
        conditions: &[],
        jsx: Default::default(),
        test_patterns: &Default::default(),
        error_unit: None,
        paths_beside_executable: false,
        compiles_strings: false,
    };
    // the `.cts` name gives the sloppy goal: a dynamic function is
    // non-strict code unless its own body says otherwise
    let lowered = crate::front::lower(
        "dynamic.cts",
        &src,
        (&front, Some(&spec)),
        facts,
        (None, PhaseTimer::start(0)),
    );
    let (mut module, _) = lowered.map_err(|code| {
        DynamicError::Unsupported(format!("the front half refused the source ({code:?})"))
    })?;
    if !module.class_layouts.is_empty() {
        return Err(DynamicError::Unsupported(
            "a dynamic function that declares a class".to_string(),
        ));
    }
    crate::unit::compact(&mut module);
    let mut module = torajs_egraph::transform_module(module);
    // the getter is the one entry: its top level declares nothing, so
    // nothing calls the unit's init
    let entries = std::mem::take(&mut module.unit_entries);
    module.unit_entries = (entries.into_iter())
        .filter(|f| module.func_name(*f) == ENTRY)
        .collect();
    // the unit has no `main`: its entry is what keeps its bodies
    module.kept_fns.extend(module.unit_entries.clone());
    Ok(DynamicUnit {
        module,
        param_count,
    })
}

/// §20.2.1.1.1 steps 20–26: the parameters parse as the kind's
/// FormalParameters on their own, the body as its FunctionBody on its
/// own, and then the whole text. Each is parsed inside a function of
/// the kind, which has to be the one statement the text holds: a
/// parameter text that closes the list early (`a) {} function g(`)
/// parses as a program, but not as one function. Answers the
/// function's `length`.
fn check_syntax(kind: FnKind, params: &[&str], body: &str) -> Result<u32, DynamicError> {
    let prefix = kind.prefix();
    let p = params.join(",");
    let shell = parse_one_function(&format!("{prefix} anonymous({p}\n) {{}}"))?;
    parse_one_function(&format!("{prefix} anonymous() {{\n{body}\n}}"))?;
    parse_one_function(&source_text(kind, params, body))?;
    let Stmt::FnDecl { params, .. } = shell else {
        unreachable!("parse_one_function answers a function declaration")
    };
    let counted = params
        .iter()
        .take_while(|p| !p.is_rest && p.default.is_none())
        .count();
    Ok(counted as u32)
}

/// The one function declaration `src` holds, parsed as a Script.
fn parse_one_function(src: &str) -> Result<Stmt, DynamicError> {
    let tokens = lexer::tokenize_as(src, true, Dialect::Ts).map_err(DynamicError::Syntax)?;
    let ast =
        parser::parse_program(src, &tokens, true, Dialect::Ts).map_err(DynamicError::Syntax)?;
    let mut stmts = ast.stmts;
    let one = matches!(
        stmts.as_slice(),
        [Stmt::FnDecl { name, .. }] if name == "anonymous"
    );
    match stmts.pop() {
        Some(decl) if one => Ok(decl),
        _ => Err(DynamicError::Syntax(
            "the source is not one function".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests;
