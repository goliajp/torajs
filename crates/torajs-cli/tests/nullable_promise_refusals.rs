//! Programs awaiting or returning a nullable promise that `tr build`
//! refuses: a settled value assigned to a slot of another type, and an
//! async return whose declared result travels as a pointer the
//! returned promise cannot be converted into.

use std::process::Command;

/// The stderr of `tr build` on `src`, which must fail.
fn refusal(tag: &str, src: &str) -> String {
    let dir =
        std::env::temp_dir().join(format!("tr-nullable-promise-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("build")
        .arg(&file)
        .arg("-o")
        .arg(dir.join("main"))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!out.status.success(), "{tag}: the build must fail");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const MK: &str = "const no = Date.now() < 0;\n\
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }\n";

#[test]
fn settled_nullable_number_does_not_fit_a_string() {
    let src =
        format!("{MK}(async () => {{ const s: string = await mk(!no); console.log(s); }})();\n");
    let err = refusal("typed-wrong", &src);
    assert!(err.contains("type mismatch on `s`"), "{err}");
}

#[test]
fn async_return_of_nullable_object_promise_is_not_yet_supported() {
    let src = "type Foo = { n: number };\n\
function mf(c: boolean): Promise<Foo> | undefined { return c ? Promise.resolve({ n: 3 }) : undefined; }\n\
async function f(c: boolean): Promise<Foo | undefined> { return mf(c); }\n\
f(true).then((v) => console.log(v ? v.n : -1));\n";
    let err = refusal("object-inner", src);
    assert!(
        err.contains("not yet supported: an async function declared"),
        "{err}"
    );
}
