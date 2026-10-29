//! The `package.json` fields resolution reads.

use crate::json::{self, JsonError, Object, Value};

/// The `"type"` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageType {
    /// `"module"`: `.js` files are ES modules.
    Module,
    /// `"commonjs"`.
    CommonJs,
}

/// A parsed `package.json`. Fields of the wrong JSON type read as absent,
/// as in Node's package.json reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageJson {
    root: Value,
}

impl Default for PackageJson {
    /// `{}`: every field absent.
    fn default() -> Self {
        PackageJson {
            root: Value::Object(Object::default()),
        }
    }
}

impl PackageJson {
    /// Parse the text of a `package.json`.
    ///
    /// ```
    /// use torajs_resolve::{PackageJson, PackageType};
    /// let p = PackageJson::parse(r#"{"name": "x", "type": "module", "exports": null}"#).unwrap();
    /// assert_eq!(p.name(), Some("x"));
    /// assert_eq!(p.package_type(), Some(PackageType::Module));
    /// assert!(p.exports().is_none());
    /// ```
    ///
    /// # Errors
    ///
    /// The [`JsonError`] of text that is not JSON. Fields of the wrong
    /// type are not an error here; their accessors answer `None`.
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        json::parse(text).map(|root| PackageJson { root })
    }

    /// The whole document.
    pub fn value(&self) -> &Value {
        &self.root
    }

    fn field(&self, key: &str) -> Option<&Value> {
        self.root.as_object()?.get(key)
    }

    /// `"name"`.
    pub fn name(&self) -> Option<&str> {
        self.field("name")?.as_str()
    }

    /// `"main"`.
    pub fn main(&self) -> Option<&str> {
        self.field("main")?.as_str()
    }

    /// `"type"`; any value other than `"module"` / `"commonjs"` reads as
    /// absent.
    pub fn package_type(&self) -> Option<PackageType> {
        match self.field("type")?.as_str()? {
            "module" => Some(PackageType::Module),
            "commonjs" => Some(PackageType::CommonJs),
            _ => None,
        }
    }

    /// `"exports"`, unless absent or `null` (then `"main"` applies,
    /// `PACKAGE_RESOLVE` step 9).
    pub fn exports(&self) -> Option<&Value> {
        self.field("exports").filter(|v| **v != Value::Null)
    }

    /// `"imports"`, when it is an object.
    pub fn imports(&self) -> Option<&Value> {
        self.field("imports").filter(|v| v.as_object().is_some())
    }

    /// The declaration file named by `"types"`, else `"typings"`.
    pub fn types(&self) -> Option<&str> {
        self.field("types")
            .and_then(Value::as_str)
            .or_else(|| self.field("typings")?.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields() {
        let p = PackageJson::parse(
            r#"{"name": 1, "type": "esm", "main": "./m.js", "imports": "./x",
                "typings": "./t.d.ts", "exports": {"./a": "./a.js"}}"#,
        )
        .unwrap();
        assert_eq!(p.name(), None);
        assert_eq!(p.package_type(), None);
        assert_eq!(p.main(), Some("./m.js"));
        assert_eq!(p.imports(), None);
        assert_eq!(p.types(), Some("./t.d.ts"));
        assert!(p.exports().is_some());
        let q = PackageJson::parse(r#"{"types": "./a.d.ts", "typings": "./b.d.ts"}"#).unwrap();
        assert_eq!(q.types(), Some("./a.d.ts"));
        let r = PackageJson::parse("[]").unwrap();
        assert_eq!(r.main(), None);
    }
}
