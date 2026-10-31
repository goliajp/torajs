//! Statistical constant-time checks in the style of dudect (Reparaz,
//! Balasch and Verbauwhede, "Dude, is my code constant time?", 2017).
//!
//! Each check times an operation on two classes of secret input, a fixed
//! one and a random one, interleaved in random order, and applies Welch's
//! t-test to the two timing distributions. `|t| > 10` means the running
//! time depends on the secret. The checks are timing measurements, so
//! they are ignored by default; run them on an idle machine with
//!
//! ```text
//! cargo test --release --test dudect -- --ignored --nocapture --test-threads=1
//! ```
//!
//! `DUDECT_SAMPLES` sets the number of measurements per check (default
//! one million).

mod aead;
mod dh;
mod harness;
mod sign;
