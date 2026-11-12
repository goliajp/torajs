//! A refused call names the declared function as the source spells it,
//! whatever name the module merge gave the declaration or the binding.

use super::{Project, SELF_DTS, SELF_JS};

fn refusal(tag: &str, main: &str, helper: &str) -> String {
    let files = [
        ("node_modules/pkg/index.js", SELF_JS),
        ("node_modules/pkg/index.d.ts", SELF_DTS),
        ("helper.ts", helper),
        ("main.ts", main),
    ];
    Project::with(tag, &files).check().unwrap_err()
}

#[test]
fn a_refusal_through_a_namespace_names_the_export() {
    // the entry's own `greet` makes the merge rename the package's
    let main = "import * as p from \"pkg\";\nconst greet = 1;\nconsole.log(p.greet(), greet);\n";
    let err = refusal("spelled", main, "");
    assert!(err.contains("expected 1 argument(s) to `greet`"), "{err}");
}

#[test]
fn a_refusal_names_the_binding_the_caller_imported() {
    let alias = "import { greet as hi } from \"pkg\";\nexport const h = () => hi();\n";
    let plain = "import { greet } from \"pkg\";\nexport const h = () => greet();\n";
    for (i, (main, helper, name)) in [
        // the entry's `hi` makes the merge rename the helper's binding
        ("const hi = 1;\n", alias, "hi"),
        // the entry's `greet` makes it rename the package's declaration
        ("const greet = 1;\n", plain, "greet"),
        // the entry's own import lands the declaration under its name
        (
            "import { greet } from \"pkg\";\nconst hi = greet(\"x\");\n",
            alias,
            "hi",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let main = format!("import {{ h }} from \"./helper.ts\";\n{main}console.log(h());\n");
        let err = refusal(&format!("spelled{i}"), &main, helper);
        let want = format!("expected 1 argument(s) to `{name}`");
        assert!(err.contains(&want), "{main}{helper}: {err}");
    }
}
