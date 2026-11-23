# torajs-sab

SharedArrayBuffer cells for the [torajs](https://torajs.com) runtime.

A cell is `{ header:8 | block:8 | props:8 }`: the heap header tagged
`TAG_SHARED_ARRAY_BUFFER`, one counted handle to a `torajs-shared-mem`
shared data block, and a property bag slot. Every thread that can see
the buffer holds its own cell over the same block; the length, the
maximum and whether the buffer can grow are read from the block on every
access, so a grow through one cell is seen through every other.

The crate is built for macOS on arm64 only; on other targets it is
empty.
