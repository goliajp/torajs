//! The JSX configuration every file of a `tr build` / `tr run` starts
//! from before its own `@jsx*` pragmas, read as bun 1.4.4 reads it.
//!
//! The four `compilerOptions.jsx*` options come from the config in the
//! working directory (`tsconfig.json`, else `jsconfig.json`, along its
//! `extends` chain), for every file of the program. `jsx` picks the
//! runtime: `react` the classic one, `react-jsx` / `react-jsxdev` the
//! automatic one; any other value (`preserve`, `react-native`) is
//! reported and leaves the default. `jsxFactory` and
//! `jsxFragmentFactory` name the classic factories whatever `jsx` says,
//! and `jsxImportSource` the automatic runtime's module.
//!
//! Which form of the automatic runtime: `NODE_ENV=production` picks the
//! production form and `NODE_ENV=development` (or set but empty) the
//! development form, any other value or none leaving it to
//! `tr build --production`; `react-jsx` turns that default to
//! production, and `tr build` under `react-jsxdev` takes the
//! production form only with `--production` (and `NODE_ENV` not
//! development). `tr run` under `react-jsx` always takes the
//! production form.

use torajs_core::ast::{JsxConfig, JsxRuntime};
use torajs_core::modules::tsconfig::{JsxOptions, jsx_options};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Command {
    Run,
    Build { production: bool },
}

/// What `compilerOptions.jsx` names, among the values read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    React,
    ReactJsx,
    ReactJsxDev,
}

/// The base configuration for `cmd` in the process's working
/// directory and under its `NODE_ENV`.
pub(crate) fn jsx_base(cmd: Command) -> JsxConfig {
    let mut cfg = JsxConfig::default();
    let mode = std::env::current_dir()
        .ok()
        .and_then(|dir| jsx_options(&dir))
        .and_then(|o| apply(&mut cfg, &o));
    let env = std::env::var("NODE_ENV").ok();
    cfg.production = production(cmd, mode, env.as_deref());
    cfg
}

/// Puts what `o` sets over `cfg`, reporting each value it does not
/// read; the mode `jsx` names.
fn apply(cfg: &mut JsxConfig, o: &JsxOptions) -> Option<Mode> {
    let ignore = |key: &str, value: &str, why: &str| {
        eprintln!(
            "warning: ignoring compilerOptions.{key} \"{value}\" in {}: {why}",
            o.file.display()
        );
    };
    let mode = o
        .jsx
        .as_deref()
        .and_then(|v| match v.to_ascii_lowercase().as_str() {
            "react" => Some(Mode::React),
            "react-jsx" => Some(Mode::ReactJsx),
            "react-jsxdev" => Some(Mode::ReactJsxDev),
            _ => {
                ignore("jsx", v, "only react, react-jsx and react-jsxdev are read");
                None
            }
        });
    cfg.runtime = mode.map(|m| match m {
        Mode::React => JsxRuntime::Classic,
        Mode::ReactJsx | Mode::ReactJsxDev => JsxRuntime::Automatic,
    });
    let factories = [
        ("jsxFactory", &o.factory, &mut cfg.factory),
        ("jsxFragmentFactory", &o.fragment, &mut cfg.fragment),
    ];
    for (key, value, slot) in factories {
        let Some(value) = value else { continue };
        match JsxConfig::dotted_name(value) {
            Some(path) => *slot = path,
            None => ignore(key, value, "not a dotted name"),
        }
    }
    if let Some(source) = &o.import_source {
        cfg.import_source = source.clone();
    }
    mode
}

fn production(cmd: Command, mode: Option<Mode>, node_env: Option<&str>) -> bool {
    match (cmd, mode) {
        (Command::Run, Some(Mode::ReactJsx)) => true,
        (Command::Run, _) => by_env(node_env, false),
        (Command::Build { .. }, Some(Mode::ReactJsx)) => by_env(node_env, true),
        (Command::Build { production }, Some(Mode::ReactJsxDev)) => {
            production && by_env(node_env, true)
        }
        (Command::Build { production }, _) => by_env(node_env, production),
    }
}

fn by_env(node_env: Option<&str>, otherwise: bool) -> bool {
    match node_env {
        Some("production") => true,
        Some("development" | "") => false,
        _ => otherwise,
    }
}

#[cfg(test)]
#[path = "jsx_base_tests.rs"]
mod tests;
