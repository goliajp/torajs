# torajs-fetch

[![Crates.io](https://img.shields.io/crates/v/torajs-fetch?style=flat-square&logo=rust)](https://crates.io/crates/torajs-fetch)
[![docs.rs](https://img.shields.io/docsrs/torajs-fetch?style=flat-square&logo=docs.rs)](https://docs.rs/torajs-fetch)
[![License](https://img.shields.io/crates/l/torajs-fetch?style=flat-square)](#license)
[![Downloads](https://img.shields.io/crates/d/torajs-fetch?style=flat-square)](https://crates.io/crates/torajs-fetch)

Synchronous HTTP fetch for the [torajs] AOT TypeScript runtime. The
request goes through the host's HTTP client, which `torajs-syscall`
provides (libcurl-easy on macOS); on a host without one (Linux today)
the Promise rejects with a TypeError.

A program gets one of two shapes of `Response`:

- a program that calls `fetch` with a string input alone and reads
  neither the headers nor the body stream gets a native `Response`
  cell: `__torajs_fetch_response(url)` sends the GET and answers the
  Promise of the cell, `__torajs_response_text` reads its body once,
  and `__torajs_response_drop` frees it;
- any other program gets the `Response` class the compiler injects,
  built from the string `__torajs_fetch_sync(url, method, headers,
  body, hasBody)` answers: status, URL, reason phrase, header lines and
  body.

## Why synchronous (for now)

torajs's runtime is single-threaded today and exposes a Promise-
shaped JS API. The fetch implementation runs synchronously under
the hood (`curl_easy_perform` blocks the caller) but is wrapped at
codegen into a Promise so user code follows the expected `.then` /
`await` shape. When threading lands post-v1.0, the fetch backend
becomes a proper non-blocking implementation; user code doesn't
change.

## Response cell layout

```text
+0   heap header (refcount + type_tag=Response + flags)
+8   status, i64
+16  body, *Str
+24  statusText, *Str
+32  url, *Str
+40  redirected, i64 (0 or 1)
+48  bodyUsed, i64 (0 or 1)
+56  ok, i64 (0 or 1)
+64  type, *Str
```

## ABI

```rust
pub unsafe extern "C" fn __torajs_fetch_response(url: *mut c_void) -> *mut c_void;
pub unsafe extern "C" fn __torajs_response_text(r: *mut c_void) -> *mut c_void;
pub unsafe extern "C" fn __torajs_response_drop(p: *mut c_void);
pub unsafe extern "C" fn __torajs_fetch_sync(
    url: *mut c_void,
    method: *mut c_void,
    headers: *mut c_void,
    body: *mut c_void,
    has_body: f64,
) -> *mut c_void;
```

A build with `--deny-net` links `__torajs_fetch_not_capable` in place
of both request entries: the Promise rejects with a `NotCapable` error.

## What's NOT in scope yet

- **Streaming response**: the full body is read before the Response
  is returned.
- **TLS configuration**: uses libcurl defaults (system CA bundle).
- **Cookies / authentication / timeouts**: not yet configurable.
- **Async / cancellation**: synchronous-only as documented above.

## License

Dual-licensed under either of

- Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

[torajs]: https://torajs.com
