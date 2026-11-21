//! A checker type in TypeScript syntax. Unlike the annotation encoding
//! the lowering reads back (`type_to_ann`), nothing is folded to the
//! lane a value travels as: a `Map` keeps its parameters, a nullable
//! type its `null` / `undefined`, a union its members. A type whose
//! parameters the checker does not keep (`Set`, `WeakMap`, an iterator)
//! has no spelling and answers `None`, as does anything holding one.

use std::collections::HashMap;

use crate::ast::type_ann::literal::Lit;
use crate::check::Type;

pub(super) fn type_to_ts(t: &Type) -> Option<String> {
    type_to_ts_with(t, Vec::new(), HashMap::new())
}

/// [`type_to_ts`], the parameters of `t` when it is a function type
/// named `names` (`argN` past their end), the fields of `t` when it is
/// an object type that `fields` holds spelled as it gives them.
pub(super) fn type_to_ts_with(
    t: &Type,
    names: Vec<String>,
    fields: HashMap<String, String>,
) -> Option<String> {
    Ts {
        bound: Vec::new(),
        names,
        fields,
    }
    .ts(t)
}

struct Ts {
    /// the type parameters the functions around the type being spelled
    /// declare
    bound: Vec<String>,
    /// taken by the first function type spelled
    names: Vec<String>,
    /// taken by the first object type spelled
    fields: HashMap<String, String>,
}

impl Ts {
    fn ts(&mut self, t: &Type) -> Option<String> {
        Some(match t {
            Type::Number => "number".into(),
            Type::String => "string".into(),
            Type::Boolean => "boolean".into(),
            Type::Void => "void".into(),
            Type::Never => "never".into(),
            Type::BigInt => "bigint".into(),
            Type::Symbol => "symbol".into(),
            Type::Any => "any".into(),
            Type::Null => "null".into(),
            Type::Undefined => "undefined".into(),
            Type::RegExp => "RegExp".into(),
            Type::Date => "Date".into(),
            Type::Map(k, v) => format!("Map<{}, {}>", self.ts(k)?, self.ts(v)?),
            Type::Promise(v) => format!("Promise<{}>", self.ts(v)?),
            Type::Array(e) => format!("{}[]", self.operand(e)?),
            Type::Function(ps, r) => {
                // a generic function value names the type parameters no
                // function around it declares, in the order they appear
                let mut vars = Vec::new();
                type_vars(t, &mut vars);
                vars.retain(|v| !self.bound.contains(v));
                let depth = self.bound.len();
                self.bound.extend(vars.iter().cloned());
                let names = std::mem::take(&mut self.names);
                let mut params = Vec::with_capacity(ps.len());
                for (i, p) in ps.iter().enumerate() {
                    let name = names.get(i).cloned().unwrap_or_else(|| format!("arg{i}"));
                    params.push(match p {
                        Type::Rest(e) => format!("...{name}: {}[]", self.operand(e)?),
                        p => format!("{name}: {}", self.ts(p)?),
                    });
                }
                let ret = self.ts(r)?;
                self.bound.truncate(depth);
                let tps = if vars.is_empty() {
                    String::new()
                } else {
                    format!("<{}>", vars.join(", "))
                };
                format!("{tps}({}) => {ret}", params.join(", "))
            }
            Type::Struct(fields) => {
                if fields.is_empty() {
                    return Some("{}".into());
                }
                let mut spelled = std::mem::take(&mut self.fields);
                let mut out = Vec::with_capacity(fields.len());
                for (name, ft) in fields.iter() {
                    let opt = if fields.is_optional(name) { "?" } else { "" };
                    let name = name.lossy();
                    let ft = match spelled.remove(name.as_ref()) {
                        Some(s) => s,
                        None => self.ts(ft)?,
                    };
                    out.push(format!("{}{opt}: {ft}", key(&name)));
                }
                format!("{{ {} }}", out.join("; "))
            }
            Type::ClassRef(name) | Type::TypeVar(name) => name.clone(),
            Type::Nullable(inner, n) => {
                let mut s = match **inner {
                    Type::Union(_) => self.ts(inner)?,
                    _ => self.operand(inner)?,
                };
                if n.has_null() {
                    s.push_str(" | null");
                }
                if n.has_undefined() {
                    s.push_str(" | undefined");
                }
                s
            }
            Type::Union(ms) => {
                // tsc writes `true | false` as the `boolean` it is
                let both = has_both_bools(ms);
                let mut out = Vec::with_capacity(ms.len());
                for m in tsc_order(ms)? {
                    match m {
                        Type::Literal(Lit::Bool(false)) if both => {}
                        Type::Literal(Lit::Bool(true)) if both => out.push("boolean".into()),
                        m => out.push(self.operand(m)?),
                    }
                }
                out.join(" | ")
            }
            Type::Literal(Lit::Str(s)) => quoted(&s.to_string_lossy()),
            Type::Literal(Lit::Num(n)) => number(*n),
            Type::Literal(Lit::Bool(b)) => b.to_string(),
            Type::Dict(k, v) => match **k {
                Type::String | Type::Number => {
                    format!("{{ [x: {}]: {} }}", self.ts(k)?, self.ts(v)?)
                }
                _ => format!("Record<{}, {}>", self.ts(k)?, self.ts(v)?),
            },
            Type::WeakRef
            | Type::WeakMap
            | Type::WeakSet
            | Type::Set
            | Type::MapIter(_)
            | Type::ArrIter
            | Type::Object(_)
            | Type::Rest(_) => return None,
        })
    }

    /// `t` where it is an operand of `|` or `[]`: a function type or a
    /// union in parentheses.
    fn operand(&mut self, t: &Type) -> Option<String> {
        let s = self.ts(t)?;
        Some(match t {
            Type::Union(ms) if ms.len() == 2 && has_both_bools(ms) => s,
            Type::Function(..) | Type::Union(_) | Type::Nullable(..) => format!("({s})"),
            _ => s,
        })
    }
}

/// The members of a union in the order tsc writes them, which is the
/// order its types were made in: the built-in primitives first
/// (`string`, `number`, `bigint`, `boolean`, `symbol`, `void`), then
/// literals and object types, `null` and `undefined` last. `None` when
/// two or more members are literals or object types, whose order
/// depends on what tsc happened to make first.
fn tsc_order(ms: &[Type]) -> Option<Vec<&Type>> {
    let rank = |t: &Type| match t {
        Type::String => 0,
        Type::Number => 1,
        Type::BigInt => 2,
        Type::Boolean | Type::Literal(Lit::Bool(_)) => 3,
        Type::Symbol => 4,
        Type::Void => 5,
        Type::Null => 8,
        Type::Undefined => 9,
        _ => 6,
    };
    if ms.iter().filter(|m| rank(m) == 6).count() > 1 {
        return None;
    }
    let mut out: Vec<&Type> = ms.iter().collect();
    out.sort_by_key(|m| rank(m));
    Some(out)
}

/// Does a union hold both `true` and `false`?
fn has_both_bools(ms: &[Type]) -> bool {
    [true, false]
        .into_iter()
        .all(|b| ms.contains(&Type::Literal(Lit::Bool(b))))
}

/// A property name: as is when it is an identifier, else quoted.
fn key(name: &str) -> String {
    let mut chars = name.chars();
    let ident = chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    if ident {
        name.to_string()
    } else {
        quoted(name)
    }
}

/// The type variables in `t`, each once, in the order they appear.
fn type_vars(t: &Type, out: &mut Vec<String>) {
    match t {
        Type::TypeVar(n) => {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        Type::Map(a, b) | Type::Dict(a, b) => {
            type_vars(a, out);
            type_vars(b, out);
        }
        Type::Array(e)
        | Type::Rest(e)
        | Type::Promise(e)
        | Type::MapIter(e)
        | Type::Nullable(e, _) => type_vars(e, out),
        Type::Function(ps, r) => {
            ps.iter().for_each(|p| type_vars(p, out));
            type_vars(r, out);
        }
        Type::Union(ms) => ms.iter().for_each(|m| type_vars(m, out)),
        Type::Struct(fields) => fields.iter().for_each(|(_, f)| type_vars(f, out)),
        _ => {}
    }
}

/// A number literal type as tsc spells it: the number's ToString.
pub(super) fn number(n: f64) -> String {
    let mut buf = [0u8; 32];
    let len = torajs_fmt::dtoa::format_f64_into(n, &mut buf);
    String::from_utf8_lossy(&buf[..len]).into_owned()
}

/// A string literal type, double-quoted.
pub(super) fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
