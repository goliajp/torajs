//! Rebuilds a reference file from its non-zero runs.
//!
//! The files were produced outside this crate (LLVM's `llvm-mc` and
//! `llvm-lib` for x86_64-pc-windows-msvc, and an
//! image assembled field by field), and the values the tests expect
//! are those `llvm-readobj` / `llvm-nm` print for the same files.

pub fn fill(out: &mut [u8], runs: &[(usize, &str)]) {
    for &(at, hex) in runs {
        let hex = hex.as_bytes();
        for (i, pair) in hex.chunks(2).enumerate() {
            let digit = |c: u8| (c as char).to_digit(16).unwrap() as u8;
            out[at + i] = digit(pair[0]) << 4 | digit(pair[1]);
        }
    }
}
