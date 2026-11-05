# torajs-abi

Heap object layout shared by the torajs compiler and runtime: the
numbers compiled code bakes in when it reads or writes a heap cell
inline, and the runtime's cell structs are checked against.

- the 8-byte heap header `{ refcount: u32, type_tag: u16, flags: u16 }`,
  the type tags and the header flag bits
- the NaN-boxed 64-bit value encoding (`nanbox`), with `const fn`
  predicates and encoders
- field offsets of the string, array, dynamic-object, promise, closure,
  object and primitive wrapper cells
- the `f64` bits an unboxed `number` slot holds for `undefined`
- the allocator's small size classes and the thread-local cache rows
  compiled code pops and pushes

`no_std` without `alloc`, no dependencies, no `unsafe`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
