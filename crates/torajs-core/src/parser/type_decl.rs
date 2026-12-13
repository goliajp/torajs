//! Type-declaration cluster (chunk 415).
//!
//! Extracted verbatim from parser.rs — the three methods behind
//! TS type-side declarations:
//! - parse_interface_decl — `interface X { ... }`, treated as alias
//!   for `type X = { ... }` (no declaration merging / heritage)
//! - parse_type_decl — `type Name = { f1: T1; f2: T2 };` incl.
//!   type-params, `,` / `;` / ASI field separators
//! - parse_type_decl_field — one `name: T` field with `readonly` /
//!   optional-`?` wedges
//!
//! parse_interface_decl + parse_type_decl are called from
//! parse_stmt (parse_stmt.rs sibling); parse_type_decl_field is
//! internal to this cluster. All promoted `pub(super)` per the
//! sibling-impl pack pattern. Body unchanged.

mod member_name;
mod method_shape;
mod type_params;

use super::*;
use crate::ast::type_ann::alias::alias_fields;
use std::sync::Arc;

impl<'a> Parser<'a> {
    /// V3-18 wedge — `interface X { ... }` parsing. Per TS spec
    /// §3.7, interfaces are nominal type-side declarations; the
    /// subset treats them as alias for `type X = { ... }` (no
    /// declaration-merging / heritage clauses are honored beyond
    /// what's already covered by `type`).
    pub(super) fn parse_interface_decl(&mut self) -> Result<Stmt, String> {
        self.with_literal_types(Self::parse_interface_decl_body)
    }

    fn parse_interface_decl_body(&mut self) -> Result<Stmt, String> {
        self.pos += 1; // consume `interface`
        let name = match self.peek() {
            Token::Ident(n) => n.clone(),
            t => {
                return Err(format!(
                    "expected interface name after `interface`, got {t:?} at {}",
                    self.at()
                ));
            }
        };
        self.pos += 1;
        let type_params = self.parse_decl_type_params(&name)?;
        // `extends Foo, Bar<T>` — each heritage type rides as a leading
        // field row that `ast::flatten_interface_extends` expands into
        // the parent's members.
        let mut fields: Vec<(PropKey, String)> = Vec::new();
        if matches!(self.peek(), Token::Extends) {
            self.pos += 1;
            loop {
                let parent = self.parse_type_ann()?;
                fields.push((
                    PropKey::from(crate::ast::interface_extends::EXTENDS_FIELD),
                    parent,
                ));
                if matches!(self.peek(), Token::Comma) {
                    self.pos += 1;
                    continue;
                }
                break;
            }
        }
        if matches!(self.peek(), Token::LBrace) && self.brace_body_has_index_sig() {
            return self.finish_dict_interface(name, type_params, fields);
        }
        match self.peek() {
            Token::LBrace => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `{{` to begin interface body, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        let members = self.parse_type_decl_fields(&name, &mut fields)?;
        match self.peek() {
            Token::RBrace => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `}}` to end interface body, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        if matches!(self.peek(), Token::Semi) {
            self.pos += 1;
        }
        Ok(Stmt::TypeDecl {
            name,
            type_params,
            fields,
            interface: true,
            optional: members.map(Arc::new),
        })
    }

    /// `type Name = { f1: T1, f2: T2 };`
    pub(super) fn parse_type_decl(&mut self) -> Result<Stmt, String> {
        self.with_literal_types(Self::parse_type_decl_body)
    }

    fn parse_type_decl_body(&mut self) -> Result<Stmt, String> {
        self.pos += 1; // consume `type`
        let name = match self.peek() {
            Token::Ident(n) => n.clone(),
            t => {
                return Err(format!(
                    "expected type name after `type`, got {t:?} at {}",
                    self.at()
                ));
            }
        };
        self.pos += 1;
        // M3.4 — optional type parameters: `type Pair<A, B> = { ... }`.
        let type_params = self.parse_decl_type_params(&name)?;
        match self.peek() {
            Token::Eq => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `=` after type name, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        // V3-18 wedge — bare type alias: `type ID = <type>` (RHS
        // is a non-struct type-ann like `number` / `string[]` /
        // `T | null` / `() => T`). Encoded as
        // Stmt::TypeDecl { fields = [("__alias__", "<ann>")] }
        // so check.rs can detect via the sentinel field name and
        // resolve to the alias's actual Type without wrapping in
        // a Struct. Real struct-shape `{ ... }` keeps the
        // existing Vec<(name, ty)> path untouched.
        if !matches!(self.peek(), Token::LBrace)
            || self.brace_type_is_operand()
            || self.brace_body_has_index_sig()
        {
            let ann = self.parse_type_ann()?;
            if matches!(self.peek(), Token::Semi) {
                self.pos += 1;
            }
            return Ok(Stmt::TypeDecl {
                name,
                type_params,
                fields: alias_fields(ann),
                interface: false,
                optional: None,
            });
        }
        match self.peek() {
            Token::LBrace => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `{{` to begin type body, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        let mut fields: Vec<(PropKey, String)> = Vec::new();
        let members = self.parse_type_decl_fields(&name, &mut fields)?;
        match self.peek() {
            Token::RBrace => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `}}` to end type body, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        if matches!(self.peek(), Token::Semi) {
            self.pos += 1;
        }
        Ok(Stmt::TypeDecl {
            name,
            type_params,
            fields,
            interface: false,
            optional: members.map(Arc::new),
        })
    }

    /// The members of a declaration body, up to (not consuming) its
    /// `}`. A member ends at `,`, `;` or a line break (TS §3.9: the
    /// separator of a type member list is optional before a newline).
    fn parse_type_decl_fields(
        &mut self,
        owner: &str,
        fields: &mut Vec<(PropKey, String)>,
    ) -> Result<Option<Vec<(PropKey, bool)>>, String> {
        let mut members = None;
        while !matches!(self.peek(), Token::RBrace) {
            fields.push(self.parse_type_decl_field(owner, &mut members)?);
            if matches!(self.peek(), Token::Comma | Token::Semi) {
                self.pos += 1;
            } else if !self.has_newline_before(self.pos) {
                break;
            }
        }
        Ok(members)
    }

    fn parse_type_decl_field(
        &mut self,
        owner: &str,
        members: &mut Option<Vec<(PropKey, bool)>>,
    ) -> Result<(PropKey, String), String> {
        // V3-18 wedge — `readonly` modifier on a type-body field
        // (`interface X { readonly id: number }`). TS-side only;
        // subset accepts and discards. Detect when followed by an
        // ident-shaped field name.
        if let Token::Ident(s) = self.peek()
            && s == "readonly"
            && self.at_type_member_name(1)
        {
            self.pos += 1;
        }
        let Some(name) = self.type_member_name() else {
            return Err(format!(
                "expected field name in type body, got {:?} at {}",
                self.peek(),
                self.at()
            ));
        };
        if matches!(self.peek(), Token::LParen | Token::Lt) {
            let ann = self.with_fn_type_params(Self::parse_method_shape_ann)?;
            return Ok((name, ann));
        }
        // V3-18 wedge — optional field `field?: T` in a `type X = {...}`
        // declaration. Same modeling as the inline-obj path: optional
        // promotes T → __undef(T), the spelling of `T | undefined`.
        let optional = matches!(self.peek(), Token::Question);
        if optional {
            self.pos += 1;
        }
        // `m?(p: T): R` — an optional method is an optional member of
        // the method's fn type
        if optional && matches!(self.peek(), Token::LParen | Token::Lt) {
            let ann = self.with_fn_type_params(Self::parse_method_shape_ann)?;
            let ann = crate::ast::type_ann::nullish::optional_ann(ann, true);
            self.record_type_decl_member(owner, &name, false, members);
            return Ok((name, ann));
        }
        match self.peek() {
            Token::Colon => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `:` after field name `{}`, got {t:?} at {}",
                    name.lossy(),
                    self.at()
                ));
            }
        }
        let ty_raw = self.parse_type_ann()?;
        if optional {
            let plain = !crate::ast::type_ann::nullish::is_nullish_marker(&ty_raw);
            self.record_type_decl_member(owner, &name, plain, members);
        }
        let ty = crate::ast::type_ann::nullish::optional_ann(ty_raw, optional);
        Ok((name, ty))
    }

    fn record_type_decl_member(
        &mut self,
        owner: &str,
        key: &PropKey,
        plain: bool,
        members: &mut Option<Vec<(PropKey, bool)>>,
    ) {
        if !self.ast.optional_members.defer_type_declarations
            && (self.stmt_depth == 1 || self.enum_exported())
        {
            self.ast.optional_members.publish_member(owner, key, plain);
        } else {
            members
                .get_or_insert_with(Vec::new)
                .push((key.clone(), plain));
        }
    }

    pub(super) fn note_deferred_type_members(&mut self) {
        if self.ast.optional_members.defer_type_declarations
            && (self.stmt_depth == 1 || self.enum_exported())
        {
            self.ast.optional_members.has_deferred_top_type = true;
        }
    }
}
