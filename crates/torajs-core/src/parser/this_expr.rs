//! The node a `this` token reads as, wherever the parser meets one:
//! the token itself, and the receiver a JSX element hands its
//! automatic runtime.

use super::*;

impl Parser<'_> {
    /// The expression `this` stands for at the current position.
    pub(super) fn this_expr(&mut self) -> ExprId {
        // P-SURF S2.1 — inside a hoisted class generator method
        // the receiver arrives as a parameter, and it has to be
        // named here rather than left to
        // `desugar_classes`: that pass runs after
        // `desugar_generators`, which by then has turned `this`
        // into a reference to the `__Gen%*` state-machine
        // instance. See `Parser::in_gen_class_method`.
        if self.in_gen_class_method {
            let recv = crate::ast::GEN_RECV_PARAM;
            // r295 — the fn-expression generator form reads
            // this to know its body actually used `this` (and
            // so needs the leading `__genrecv` param).
            self.gen_recv_minted = true;
            return self.ast.add_expr(Expr::Ident(recv.into()));
        }
        // P-SURF S2.37, reshaped by RFC 20260804-fn-this-channel
        // knife 2 — inside a static member body `this` is the
        // constructor object (ES §15.7.14). The class-name mint
        // moved down to `desugar_classes` pass 2 (driven by
        // `ast.static_this_sites`) so the AST keeps a real
        // `Expr::This` node a receiver-generic twin can later
        // rebind. Checked after the generator arm: a static
        // generator body's receiver already arrives as
        // GEN_RECV_PARAM.
        if let Some(cls) = self.static_this_class.clone() {
            let eid = self.ast.add_expr(Expr::This);
            self.ast.static_this_sites.insert(eid, cls);
            return eid;
        }
        self.ast.add_expr(Expr::This)
    }
}
