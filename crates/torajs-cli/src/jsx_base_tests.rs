use super::{Command, Mode, apply, production};
use std::path::PathBuf;
use torajs_core::ast::{JsxConfig, JsxRuntime};
use torajs_core::modules::tsconfig::JsxOptions;

/// bun 1.4.4 on macOS, per working directory (no config; a config
/// with no `jsx`, as `{}`; `react-jsx`; `react-jsxdev`): whether `bun
/// run`, `bun build --compile` and `bun build --compile --production`
/// lower to the production form (P) or the development form (D), with
/// `NODE_ENV` unset, empty, `development`, `production` and `test`.
#[test]
fn production_form_matches_bun() {
    let envs = [
        None,
        Some(""),
        Some("development"),
        Some("production"),
        Some("test"),
    ];
    let table: [(bool, Option<Mode>, [&str; 3]); 4] = [
        (false, None, ["DDDPD", "DDDPD", "PDDPP"]),
        (true, None, ["DDDPD", "DDDDD", "PDDPP"]),
        (true, Some(Mode::ReactJsx), ["PPPPP", "PDDPP", "PDDPP"]),
        (true, Some(Mode::ReactJsxDev), ["DDDPD", "DDDDD", "PDDPP"]),
    ];
    let cmds = [
        Command::Run,
        Command::Build { production: false },
        Command::Build { production: true },
    ];
    for (config, mode, rows) in table {
        for (cmd, row) in cmds.iter().zip(rows) {
            for (env, want) in envs.iter().zip(row.chars()) {
                let got = if production(*cmd, config, mode, *env) {
                    'P'
                } else {
                    'D'
                };
                assert_eq!(got, want, "{config} {mode:?} {cmd:?} NODE_ENV={env:?}");
            }
        }
    }
    // the classic runtime has no forms; the flag is kept as without a mode
    for (cmd, env) in cmds.iter().flat_map(|c| envs.iter().map(move |e| (*c, *e))) {
        assert_eq!(
            production(cmd, true, Some(Mode::React), env),
            production(cmd, true, None, env)
        );
    }
}

fn options(jsx: Option<&str>, factory: Option<&str>, fragment: Option<&str>) -> JsxOptions {
    JsxOptions {
        file: PathBuf::from("tsconfig.json"),
        jsx: jsx.map(String::from),
        factory: factory.map(String::from),
        fragment: fragment.map(String::from),
        import_source: None,
    }
}

#[test]
fn reads_the_mode_case_blind_and_factories_whatever_the_mode() {
    let mut cfg = JsxConfig::default();
    let mode = apply(&mut cfg, &options(Some("React"), Some("h"), Some("x.F")));
    assert_eq!(mode, Some(Mode::React));
    assert!(cfg.classic());
    assert_eq!(
        (cfg.factory, cfg.fragment),
        (vec!["h".into()], vec!["x".into(), "F".into()])
    );

    let mut cfg = JsxConfig::default();
    assert_eq!(apply(&mut cfg, &options(None, Some("h"), None)), None);
    assert_eq!((cfg.runtime, cfg.factory), (None, vec!["h".into()]));

    let mut cfg = JsxConfig::default();
    let mut o = options(Some("react-jsxdev"), None, None);
    o.import_source = Some("preact".into());
    assert_eq!(apply(&mut cfg, &o), Some(Mode::ReactJsxDev));
    assert_eq!(cfg.runtime, Some(JsxRuntime::Automatic));
    assert_eq!(cfg.import_source, "preact");
}

#[test]
fn values_not_read_leave_the_default() {
    let mut cfg = JsxConfig::default();
    let o = options(Some("preserve"), Some("1bad"), Some("a.b-c"));
    assert_eq!(apply(&mut cfg, &o), None);
    assert_eq!(cfg, JsxConfig::default());
    assert_eq!(
        apply(&mut cfg, &options(Some("react-native"), None, None)),
        None
    );
}
