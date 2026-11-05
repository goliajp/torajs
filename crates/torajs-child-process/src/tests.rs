use super::*;

const PIPE_ALL: u32 = 1 | 2 | 4;

fn sh(script: &str, env: &[u8], input: &[u8], flags: u32) -> Outcome {
    let argv = format!("/usr/bin:/bin\0/bin/sh\0-c\0{script}\0");
    run(argv.as_bytes(), env, b"", input, flags)
}

#[test]
fn packed_items_end_with_a_null_pointer() {
    let packed = b"a\0\0bc\0";
    let got = items(packed);
    assert_eq!(got.len(), 4);
    assert!(got[3].is_null());
    let texts: Vec<_> = (got[..3].iter())
        .map(|&p| unsafe { core::ffi::CStr::from_ptr(p) }.to_bytes())
        .collect();
    assert_eq!(texts, [&b"a"[..], b"", b"bc"]);
    assert_eq!(items(b"").len(), 1);
}

#[test]
fn a_name_is_searched_along_path_and_a_path_is_not() {
    let only = |want: &'static [u8]| move |c: &[u8]| c == want;
    assert_eq!(
        resolve(b"sh", b"/nope::/bin", only(b"/bin/sh\0")),
        Some(b"/bin/sh\0".to_vec())
    );
    assert_eq!(
        resolve(b"sh", b"/nope::/bin", only(b"./sh\0")),
        Some(b"./sh\0".to_vec())
    );
    assert_eq!(resolve(b"sh", b"/nope", only(b"/bin/sh\0")), None);
    assert_eq!(
        resolve(b"./x/y", b"", |_: &[u8]| false),
        Some(b"./x/y\0".to_vec())
    );
}

#[test]
fn decimal_spells_signs_and_extremes() {
    let mut buf = [0u8; 12];
    assert_eq!(decimal(0, &mut buf), b"0");
    assert_eq!(decimal(-2, &mut buf), b"-2");
    assert_eq!(decimal(i32::MIN as i64, &mut buf), b"-2147483648");
}

#[test]
fn both_outputs_past_a_pipe_buffer_come_back_whole() {
    let script =
        "head -c 300000 /dev/zero | tr '\\0' a; head -c 300000 /dev/zero | tr '\\0' b 1>&2; exit 7";
    let Outcome::Done { exit, out, err, .. } = sh(script, b"", b"", PIPE_ALL) else {
        panic!("did not run");
    };
    assert_eq!(exit, Exit::Code(7));
    assert!(out.len() == 300_000 && out.iter().all(|&b| b == b'a'));
    assert!(err.len() == 300_000 && err.iter().all(|&b| b == b'b'));
}

#[test]
fn input_larger_than_a_pipe_buffer_reaches_the_child() {
    let input = vec![b'x'; 500_000];
    let Outcome::Done { exit, out, .. } = sh("cat", b"", &input, PIPE_ALL) else {
        panic!("did not run");
    };
    assert_eq!(exit, Exit::Code(0));
    assert_eq!(out, input);
}

#[test]
fn a_child_that_reads_no_input_does_not_end_the_parent() {
    let input = vec![b'x'; 500_000];
    let got = sh("exit 0", b"", &input, PIPE_ALL);
    assert!(
        matches!(
            got,
            Outcome::Done {
                exit: Exit::Code(0),
                ..
            }
        ),
        "{got:?}"
    );
}

#[test]
fn a_missing_program_and_a_missing_directory_fail_differently() {
    let missing = run(b"/bin\0no-such-program-xyz\0", b"", b"", b"", PIPE_ALL);
    assert_eq!(missing, Outcome::NotFound);
    let no_dir = run(b"\0/bin/sh\0", b"", b"/no/such/dir\0", b"", PIPE_ALL);
    assert_eq!(
        no_dir,
        Outcome::Failed {
            errno: 2,
            path: b"/bin/sh".to_vec()
        }
    );
}

#[test]
fn a_directory_along_path_is_passed_over() {
    // `/bin` and `/usr/bin` are directories, not programs named `bin`
    assert_eq!(resolve(b"bin", b"/:/usr", is_executable), None);
    assert_eq!(
        resolve(b"sh", b"/:/bin", is_executable),
        Some(b"/bin/sh\0".to_vec())
    );
}

#[test]
fn ignored_streams_read_and_write_nothing() {
    let got = sh("echo out; echo err 1>&2", b"", b"", 16 | 32 | 64);
    let Outcome::Done { exit, out, err, .. } = got else {
        panic!("did not run");
    };
    assert_eq!((exit, out.len(), err.len()), (Exit::Code(0), 0, 0));
}
