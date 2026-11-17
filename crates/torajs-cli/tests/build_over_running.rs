//! `tr build -o` over an executable that is still running: the new
//! product runs (the kernel does not kill it over the old one's code
//! signature) and the old process runs on to its end with its own code.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Stdio};

const ROUNDS: usize = 10;

// with a flag path the program waits for that file to appear, so it
// stays alive across the rebuild
fn program(version: usize) -> String {
    format!(
        "import {{ existsSync }} from \"fs\";
const V = \"v{version}\";
const flag = process.argv[2];
if (flag === undefined) {{
  console.log(V);
}} else {{
  const iv = setInterval(() => {{
    if (existsSync(flag)) {{
      clearInterval(iv);
      console.log(V + \" done\");
    }}
  }}, 2);
}}
"
    )
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn build(src: &Path, bin: &Path, version: usize) {
    std::fs::write(src, program(version)).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["build", "-o"])
        .arg(bin)
        .arg(src)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
}

#[test]
fn a_build_over_a_running_product_neither_kills_the_new_nor_the_old() {
    let dir = std::env::temp_dir().join(format!("tr-build-over-running-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("p.ts");
    let bin = dir.join("p");
    build(&src, &bin, 0);
    for round in 0..ROUNDS {
        let flag = dir.join(format!("go-{round}"));
        let old = Command::new(&bin)
            .arg(&flag)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        build(&src, &bin, round + 1);
        let new = Command::new(&bin).output().unwrap();
        assert_eq!(
            (new.status.code(), new.status.signal()),
            (Some(0), None),
            "round {round}: the new product: {}",
            text(&new.stderr)
        );
        assert_eq!(text(&new.stdout), format!("v{}\n", round + 1));
        std::fs::write(&flag, b"").unwrap();
        let old = old.wait_with_output().unwrap();
        assert_eq!(
            (old.status.code(), old.status.signal()),
            (Some(0), None),
            "round {round}: the old process"
        );
        assert_eq!(text(&old.stdout), format!("v{round} done\n"));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_build_over_a_product_that_just_ran_is_not_killed() {
    let dir = std::env::temp_dir().join(format!("tr-build-over-ran-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("p.ts");
    let bin = dir.join("p");
    for round in 0..ROUNDS {
        build(&src, &bin, round);
        let o = Command::new(&bin).output().unwrap();
        assert_eq!(
            (o.status.code(), o.status.signal()),
            (Some(0), None),
            "round {round}: {}",
            text(&o.stderr)
        );
        assert_eq!(text(&o.stdout), format!("v{round}\n"));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
