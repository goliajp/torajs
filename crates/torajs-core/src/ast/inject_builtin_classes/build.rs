//! The synthesized `Error` hierarchy's class bodies — the root
//! §20.5.1 `class Error` and the §20.5.5 NativeError subclass shape.
//!
//! [`super`] answers *which* classes a program gets and where they are
//! spliced; this one answers *what one of them is made of*.

use super::cause::build_options_param;
use crate::ast::{Ast, ClassCtor, ClassMethod, Expr, Param, Stmt, Visibility};

/// The runtime kernel that is the root ctor's whole body
/// (`torajs-anyvalue` `error_ctor`): §20.5.1.1 steps 3-5 on the
/// receiver's shared field prefix, in spec order.
const CTOR_INIT: &str = "__torajs_error_ctor_init";

/// Synthetic root `class Error { message: string; name: string;
/// stack: string; constructor(message?: any, options?: any) { ... } }`
/// (spec §20.5.1). The three fields are the layout prefix every
/// subclass inherits; the ctor hands the receiver and both arguments
/// to one runtime call that installs `message` (an undefined one
/// leaves the slot at the own-absence sentinel), leaves `name` to the
/// prototype (§20.5.3.2), writes the §20.5.3.4 `stack` header, and
/// runs §20.5.8.1 InstallErrorCause.
pub(super) fn build_error_class(ast: &mut Ast) -> Stmt {
    // §20.5.1.1 — `message` is optional (`new Error()` is legal); the
    // default is plain `undefined`, which the kernel reads as absent.
    let msg_default = ast.add_expr(Expr::Ident("undefined".to_string()));
    let options_param = build_options_param(ast);
    let this = ast.add_expr(Expr::This);
    let msg = ast.add_expr(Expr::Ident("__bi_message".to_string()));
    let opts = ast.add_expr(Expr::Ident("__bi_options".to_string()));
    let callee = ast.add_expr(Expr::Ident(CTOR_INIT.to_string()));
    let init = ast.add_expr(Expr::Call {
        callee,
        args: vec![this, msg, opts],
    });
    let ctor = ClassCtor {
        params: vec![
            Param {
                name: "__bi_message".to_string(),
                type_ann: Some("any".to_string()),
                default: Some(msg_default),
                is_rest: false,
            },
            options_param,
        ],
        body: vec![Stmt::Expr(init)],
    };

    // `static isError(x)` (ES2025 §20.5.2.1)
    // rides the ordinary static-method pipeline (desugar emits
    // `__sm_Error__isError`, class_globals reifies the own function
    // entry on `__class_Error`); the body is the runtime
    // [[ErrorData]] probe (`FLAG_ERROR` header bit).
    let probe_arg = ast.add_expr(Expr::Ident("__bi_x".to_string()));
    let probe_callee = ast.add_expr(Expr::Ident("__torajs_error_is_error".to_string()));
    let probe_call = ast.add_expr(Expr::Call {
        callee: probe_callee,
        args: vec![probe_arg],
    });
    let is_error = ClassMethod {
        name: "isError".into(),
        type_params: Vec::new(),
        params: vec![Param {
            name: "__bi_x".to_string(),
            type_ann: Some("any".to_string()),
            default: None,
            is_rest: false,
        }],
        return_type: Some("boolean".to_string()),
        body: vec![Stmt::Return(Some(probe_call))],
        is_abstract: false,
        visibility: Visibility::Public,
        accessor_kind: None,
        span: crate::lexer::Span { start: 0, end: 0 },
    };

    let decl_id = ast.mint_class_decl_id();
    Stmt::ClassDecl {
        name: "Error".to_string(),
        decl_id,
        type_params: Vec::new(),
        parent: None,
        is_abstract: false,
        fields: vec![
            ("message".into(), "string".to_string()),
            ("name".into(), "string".to_string()),
            ("stack".into(), "string".to_string()),
        ],
        static_init: Vec::new(),
        ctor: Some(ctor),
        methods: Vec::new(),
        static_methods: vec![is_error],
    }
}

/// Synthetic `class <N> extends Error { constructor(message: string)
/// { super(message); } }` for the four standard NativeError
/// subclasses (spec §20.5.5). No own fields: `message` / `name` are
/// inherited from Error via desugar field-flattening (which panics on
/// parent-field redeclaration), so the ctor only forwards to Error's
/// ctor through `super`. The `super(message)` site is rewritten to
/// `__cm_Error__ctor(...)` by the existing Pass 1.5 super-rewrite in
/// `desugar_classes` — identical to a user-written subclass.
///
/// The body used to carry two more statements, and the `name` fix
/// (§20.5.3.2) retires both: `this.name = "<N>"` is what shadowed
/// `<N>.prototype.name` with an enumerable own copy, and the `stack`
/// re-run existed only to pick the overridden name back up. Error's
/// ctor now resolves the name off the receiver's own prototype chain,
/// so the header line it writes already reads `<N>: msg`.
pub(super) fn build_error_subclass(ast: &mut Ast, sub_name: &str) -> Stmt {
    let msg_ident = ast.add_expr(Expr::Ident("__bi_message".to_string()));
    // §20.5.8.1 is installed once, in Error's ctor; every subclass
    // only has to forward `options` to it rather than repeat the test.
    let opts_ident = ast.add_expr(Expr::Ident("__bi_options".to_string()));
    let super_call = ast.add_expr(Expr::Super {
        args: vec![msg_ident, opts_ident],
    });

    // Same §20.5.1.1 optional-message face as the Error root ctor,
    // and the same §20.5.8.1 options tail it forwards to. Plain
    // `undefined` default — absence resolves in the root ctor's
    // message install; the sentinel must not ride the `any` param.
    let msg_default = ast.add_expr(Expr::Ident("undefined".to_string()));
    let options_param = build_options_param(ast);
    let ctor = ClassCtor {
        params: vec![
            Param {
                name: "__bi_message".to_string(),
                type_ann: Some("any".to_string()),
                default: Some(msg_default),
                is_rest: false,
            },
            options_param,
        ],
        body: vec![Stmt::Expr(super_call)],
    };

    let parent_ident = ast.add_expr(Expr::Ident("Error".to_string()));
    let decl_id = ast.mint_class_decl_id();
    Stmt::ClassDecl {
        name: sub_name.to_string(),
        decl_id,
        type_params: Vec::new(),
        parent: Some(parent_ident),
        is_abstract: false,
        fields: Vec::new(),
        static_init: Vec::new(),
        ctor: Some(ctor),
        methods: Vec::new(),
        static_methods: Vec::new(),
    }
}

/// The standard NativeError subclasses (spec §20.5.5). The two
/// data-carrying subclasses whose ctors do NOT share the (message)
/// shape — AggregateError (errors, message) §20.5.7 and
/// SuppressedError (error, suppressed, message) §20.5.8 — ride
/// `build_error_data_subclass` instead: this array's builder makes
/// the one (message) shape only.
pub(super) const ERROR_SUBCLASSES: [&str; 6] = [
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "EvalError",
    "URIError",
];

/// The data-carrying subclasses (§20.5.7 / §20.5.8): own params land
/// as own `any` fields ahead of the shared optional message.
pub(super) const DATA_SUBCLASSES: [(&str, &[&str]); 2] = [
    ("AggregateError", &["errors"]),
    ("SuppressedError", &["error", "suppressed"]),
];

/// A name this pass may inject as a class ahead of the whole program,
/// so a module that does not bind it reads the injected class (or the
/// program's own top-level `Error` hierarchy, which replaces it).
pub(crate) fn names_error_class(name: &str) -> bool {
    name == "Error"
        || ERROR_SUBCLASSES.contains(&name)
        || DATA_SUBCLASSES.iter().any(|(n, _)| *n == name)
}
