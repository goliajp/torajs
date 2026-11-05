# torajs-target

Compilation targets as data. One table, `TABLE`, lists every target
triple the toolchain knows of; each row names its instruction set,
operating system, environment, executable format, host profile and
whether it is implemented or only planned. Parsing a `--target`
argument, finding the host's own target, listing the supported triples
and choosing the executable format all read that table, so a triple is
spelled exactly once.

- `no_std` without `alloc`, no dependencies, no `unsafe`
- triples are spelled the way Rust spells them
  (`aarch64-apple-darwin`, `aarch64-unknown-linux-musl`, …)
- a planned triple parses to `TargetError::NotYetSupported`, never to a
  silent fallback
- `Profile` says which kind of host a target's programs run under
  (`Native`, `Wasi`, `Freestanding`), and `Profile::available` the
  `CapabilitySet` of host capabilities (`fs-read`, `net-out`, …) that
  host can offer

```rust
use torajs_target::{Capability, Format, Profile, Target};

let t: Target = "aarch64-unknown-linux-musl".parse().unwrap();
assert_eq!(t.format(), Format::Elf64);
assert_eq!(t.profile(), Profile::Native);
assert!(t.profile().available().contains(Capability::Spawn));
assert!("x86_64-pc-windows-msvc".parse::<Target>().is_err());
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
