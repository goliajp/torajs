//! Goal triage: the early errors that depend on whether the program is
//! strict code.
//!
//! The parser cannot judge these sites, as the goal (a module is strict
//! code, `ast.program_is_sloppy()`) is stamped only after the parse. It
//! admits each site and records it; a gate here raises the SyntaxError
//! under the strict goal and leaves the sloppy goal as parsed.

mod annexb_fn_goal;
mod annexb_forin_init_goal;
mod await_ident_goal;
mod dup_param_goal;
mod strict_reserved_goal;
mod yield_ident_goal;

pub use annexb_fn_goal::triage_annexb_fn_decls;
pub use annexb_forin_init_goal::triage_annexb_forin_init;
pub use await_ident_goal::triage_await_idents;
pub use dup_param_goal::triage_duplicate_params;
pub use strict_reserved_goal::triage_strict_reserved_idents;
pub use yield_ident_goal::triage_yield_idents;
