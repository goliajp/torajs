# torajs-http1

HTTP/1.0 and HTTP/1.1 messages as [RFC 9112](https://www.rfc-editor.org/rfc/rfc9112)
defines them, for `no_std` targets with an allocator.

- request lines and status lines, `HTTP/1.0` and `HTTP/1.1` (a higher
  `HTTP/1.x` reads as `HTTP/1.1`)
- field lines: token names, values without surrounding whitespace,
  obsolete line folding rejected
- body framing: `Content-Length` (repeated values must agree),
  `Transfer-Encoding: chunked` (extensions and trailers read past, up to
  16 KiB each by default), both at once rejected, read-to-close for
  responses
- keep-alive from the version and the `Connection` field
- incremental parsing: feed bytes as they arrive; how they are split
  never changes the result
- encoding of request heads, response heads and chunked bodies
- `no_std` + `alloc`, no dependencies, no `unsafe`, no I/O, no clock

```rust
use torajs_http1::{BodyDecoder, Limits, Progress, RequestHead};

let input = b"POST /echo HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
let Progress::Complete { consumed, value: req } = RequestHead::parse(input, &Limits::new()).unwrap()
else { unreachable!() };
assert_eq!(req.method(), "POST");
let mut body = Vec::new();
let mut decoder = BodyDecoder::new(req.body_kind());
decoder.decode(&input[consumed..], &mut body).unwrap();
assert!(decoder.is_done());
assert_eq!(body, b"hello");
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
