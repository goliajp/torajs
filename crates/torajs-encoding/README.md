# torajs-encoding

The encodings of the [WHATWG Encoding Standard](https://encoding.spec.whatwg.org/):

- `Encoding`: every encoding of the standard's table, its name, and
  `Encoding::for_label`, the standard's "get an encoding" (ASCII
  whitespace trimmed, ASCII case folded).
- Decoders to UTF-8 for the legacy single-byte encodings (`single_byte`,
  with the standard's indexes as static tables), for `x-user-defined`, and
  for UTF-16LE / UTF-16BE (`utf16`, resumable across chunks).

Each decoder reports an error where the standard's decoder returns error
when asked to be fatal, and otherwise writes U+FFFD there and goes on. The
multi-byte CJK encodings are named and labelled but have no decoder yet.

The tables are generated from the standard's `encodings.json` and
`index-<name>.txt` files. `no_std` with `alloc`, no dependencies.
