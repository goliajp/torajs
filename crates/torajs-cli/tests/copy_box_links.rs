//! A program whose capture boxes all hold numbers releases them through
//! the Copy release alone, inline in a loop and by a call elsewhere, so
//! its product carries none of the payload release: not the box's
//! out-of-line drop, the universal drop or the cycle collector's buffer.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::process::Command;

const PROGRAM: &str = "function counter(start: number): () => number {
  let n = start;
  return () => {
    n += 1;
    return n;
  };
}
const rounds = parseInt(process.argv[2], 10);
let t = 0;
for (let k = 0; k < rounds; k++) {
  const c = counter(k);
  c();
  t += c();
}
console.log(t);
console.log(counter(100)());
";

const ABSENT: [&str; 5] = [
    "__torajs_capture_box_drop",
    "__torajs_capture_box_release",
    "__torajs_value_drop_heap",
    "__torajs_cycle_buffer",
    "__torajs_anyv_rc_dec",
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_program_with_only_copy_boxes_links_no_payload_release() {
    let dir = std::env::temp_dir().join(format!("tr-copy-box-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("counter.ts");
    std::fs::write(&src, PROGRAM).unwrap();
    let bin = dir.join("counter");
    let o = Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["build", "--no-strip", "-o"])
        .arg(&bin)
        .arg(&src)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let run = Command::new(&bin).arg("4").output().unwrap();
    assert_eq!(text(&run.stdout), "14\n101\n");
    let nm = Command::new("nm").arg(&bin).output().unwrap();
    assert!(nm.status.success(), "{}", text(&nm.stderr));
    let syms = text(&nm.stdout);
    std::fs::remove_dir_all(&dir).unwrap();
    // the box itself is linked: the measure has something to see
    assert!(syms.contains("___torajs_capture_box_alloc_copy"), "{syms}");
    // a release outside every loop stays a call to the Copy release
    assert!(
        syms.contains("___torajs_capture_box_release_copy"),
        "{syms}"
    );
    let linked: Vec<&str> = ABSENT
        .iter()
        .copied()
        .filter(|s| syms.lines().any(|l| l.ends_with(&format!(" _{s}"))))
        .collect();
    assert!(linked.is_empty(), "linked: {linked:?}");
}
