//! The JSX configuration every file of a `tr build` / `tr run` starts
//! from before its own `@jsx*` pragmas: which form of the automatic
//! runtime it lowers to. Like bun, `NODE_ENV=production` picks the
//! production form and `NODE_ENV=development` (or set but empty) the
//! development form whatever the command line says; any other value,
//! or none, leaves it to `tr build --production`.

use torajs_core::ast::JsxConfig;

/// The base configuration under the process's `NODE_ENV`.
pub(crate) fn jsx_base(production_flag: bool) -> JsxConfig {
    let env = std::env::var("NODE_ENV").ok();
    JsxConfig {
        production: production(env.as_deref(), production_flag),
        ..JsxConfig::default()
    }
}

fn production(node_env: Option<&str>, flag: bool) -> bool {
    match node_env {
        Some("production") => true,
        Some("development" | "") => false,
        _ => flag,
    }
}

#[cfg(test)]
mod tests {
    use super::production;

    #[test]
    fn node_env_decides_before_the_flag() {
        assert!(production(Some("production"), false));
        assert!(!production(Some("development"), true));
        assert!(!production(Some(""), true));
        assert!(production(Some("test"), true));
        assert!(!production(Some("test"), false));
        assert!(production(None, true));
        assert!(!production(None, false));
    }
}
