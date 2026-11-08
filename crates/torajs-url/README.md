# torajs-url

URL parsing as the [WHATWG URL Standard](https://url.spec.whatwg.org/)
defines it, for `no_std` targets with an allocator.

- the basic URL parser, with an optional base URL, and with a state
  override for the `URL` interface's setters
- the host parser: IPv4 in every form the standard accepts (hex, octal,
  fewer than four parts), IPv6 with compression and an embedded IPv4
  tail, opaque hosts, and ASCII domains
- the percent-encode sets, percent-encoding and percent-decoding
- the URL serializer and origin serialization
- `application/x-www-form-urlencoded` parsing and serializing
- `no_std` + `alloc`, no dependencies, no `unsafe`

A parsed `Url` is one serialized string plus the offsets of its
components; the getters return what the `URL` interface's attributes of
the same names return, and the setters (`set_pathname`, ...) do what
assigning them does.

Domains that need UTS #46 processing (not ASCII after percent-decoding,
or with a label starting with `xn--`) are reported as
`ParseError::IdnaUnsupported` instead of being guessed at, after the
checks whose outcome UTS #46 cannot change. `Url::origin` returns the
same error for a `blob` URL whose inner URL has such a domain.

```rust
use torajs_url::Url;

let base = Url::parse("https://example.com/a/b", None).unwrap();
let url = Url::parse("../c?x=1", Some(&base)).unwrap();
assert_eq!(url.href(), "https://example.com/c?x=1");
assert_eq!(url.origin().unwrap().to_string(), "https://example.com");
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
