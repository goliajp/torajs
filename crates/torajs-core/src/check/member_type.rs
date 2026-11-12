//! Field / method lookup on an object type, shared by the Member and
//! OptChain arms. Moved out of [`super::type_of`].

use super::*;

impl Checker {
    /// The class shapes the shadow census resolves a class instance's
    /// fields with.
    pub(crate) fn class_shapes(
        &self,
    ) -> crate::ast::named_prop_census::shadow_names::ClassShapes<'_> {
        crate::ast::named_prop_census::shadow_names::ClassShapes {
            structs: &self.class_structs,
            aliases: &self.aliases,
            generic_aliases: &self.generic_alias_decls,
        }
    }

    /// Look up `name` on `obj_ty` and return the field/method type.
    /// Pulled out so OptChain can reuse Member's resolution logic
    /// without re-implementing the alias / array / class / Math /
    /// console branches.
    pub(crate) fn member_type(&mut self, obj_ty: &Type, name: &str) -> Result<Type, String> {
        match (obj_ty, name) {
            (Type::String, "length") | (Type::Array(_), "length") => Ok(Type::Number),
            // §24.1.3.10 / §24.2.3.9 — the accessor the `.` spelling reads
            (Type::Map(..), "size") | (Type::Set, "size") => Ok(Type::Number),
            /* v0.3 #3 — process.platform constant string read. */
            (Type::Object("process"), "platform") => Ok(Type::String),
            (Type::Object("process"), "argv") | (Type::Object("Bun"), "argv") => {
                Ok(Type::Array(Box::new(Type::String)))
            }
            /* `process.env` — returns the env namespace, used as
             * the receiver for further `process.env.NAME` access. */
            (Type::Object("process"), "env") => Ok(Type::Object("env")),
            /* `process.env.NAME` — runtime getenv, Nullable<String>. */
            (Type::Object("env"), _name) => Ok(Type::or_undefined(Type::String)),
            /* T-03 (v0.3.0) — process.{stdout, stderr, stdin} expose
             * their own Object so `.write` / `.read` resolve at the
             * Call type-check arm (see member-Call dispatch above). */
            (Type::Object("process"), "stdout") => Ok(Type::Object("process_stdout")),
            (Type::Object("process"), "stderr") => Ok(Type::Object("process_stderr")),
            (Type::Object("process"), "stdin") => Ok(Type::Object("process_stdin")),
            // Chunk 791 — fn values expose `.length` (declared
            // arity) and `.name` per ES §20.2.4; reached via
            // OptChain on an optional fn-typed field
            // (`f.cb?.name`). The SSA member ladder already lowers
            // both (T-27.c / typed-props layer 7).
            (Type::Function(..), "length") => Ok(Type::Number),
            (Type::Function(..), "name") => Ok(Type::String),
            // §10.2.4: inherited from %Function.prototype%, answered by
            // the same lowering the `.` spelling takes
            (Type::Function(..), "caller" | "arguments") => Ok(Type::Any),
            (Type::Struct(fields), n) => fields
                .iter()
                .find(|(fn_, _)| fn_ == n)
                .map(|(_, t)| t.clone())
                .ok_or_else(|| format!("no field `{n}` on struct {obj_ty:?}")),
            // A class INSTANCE. This shim's doc has claimed since it
            // was pulled out that OptChain reuses the Member arm's
            // resolution, and for a class it never did — the class
            // ladder grew up next door in `check_type_of_member`, so
            // `a?.x` on any class instance answered "no field `x`
            // accessible on type ClassRef" about a field that is right
            // there. Resolved to the class's shape and asked the same
            // question.
            //
            // A DECLARED FIELD answers its own type; anything else
            // answers `Any` — which is what the ladder next door
            // (`check_type_of_member`) has always answered for the same
            // receiver, so `a.m` and `a.nosuch` already work and only
            // the chain spelling refused them. Rotation 512 opened the
            // fields half and held the rest back, because a method
            // reached this way handed the lowering a chain it had no
            // shape for; that shape exists now
            // (`ssa_lower_call_optchain`), so the two readings agree
            // again. A private name keeps the loud reject the ladder
            // gives it: `#x` is not a miss, it is a violation.
            (Type::ClassRef(_), n) => {
                if n.starts_with("__priv_") {
                    // Declared-but-static reaches the runtime brand
                    // check; declared nowhere is the early error.
                    if !self.declared_privates.contains(n) {
                        let field = crate::check_private_name::raw_private_name(n);
                        return Err(format!(
                            "private field `#{field}` is not declared in this class"
                        ));
                    }
                    return Ok(Type::Any);
                }
                let resolved = crate::check_resolve_class_ref::resolve_class_ref(
                    obj_ty,
                    &self.class_structs,
                    &self.aliases,
                    &self.generic_alias_decls,
                );
                Ok(match &resolved {
                    Type::Struct(fields) => fields
                        .iter()
                        .find(|(fn_, _)| fn_ == n)
                        .map(|(_, t)| t.clone())
                        .unwrap_or(Type::Any),
                    _ => Type::Any,
                })
            }
            // The Array-as-Object posture the member ladder gives
            // `xs.k`: an own expando, or the `index` / `input` /
            // `groups` an exec or match result carries (§22.2.7.2
            // steps 20-22), read through the arrprops lane as Any.
            // Missing here, `m?.index` refused what `m.index` takes.
            (Type::Array(_), n) if !crate::check::is_array_method_name(n) => Ok(Type::Any),
            (other, _) => Err(format!("no field `{name}` accessible on type {other:?}")),
        }
    }
}
