// `with { type: "bytes" }` (import-bytes): the module's one export,
// `default`, is a Uint8Array over an immutable ArrayBuffer holding the
// file's bytes exactly as stored — no decoding, a byte order mark
// kept. Any file can be read this way, a source file included, and
// that bytes module is a module of its own beside the file's source
// and text modules. Every importer of one bytes module sees the same
// object. bun does not implement import-bytes; main.expected follows
// the proposal text.
import hello from "./hello.txt" with { type: "bytes" };
import * as ns from "./hello.txt" with { type: "bytes" };
import { again } from "./other";
import empty from "./empty.bin" with { type: "bytes" };
import data from "./data.bin" with { type: "bytes" };
import libBytes from "./lib.ts" with { type: "bytes" };
import libText from "./lib.ts" with { type: "text" };
import { b } from "./lib.ts";

function err(f: () => unknown): string {
  try {
    f();
    return "no throw";
  } catch (e) {
    return (e as Error).name;
  }
}

console.log(hello instanceof Uint8Array, hello.buffer instanceof ArrayBuffer, hello.length);
console.log(hello.buffer.immutable, hello.buffer.byteLength, hello.byteOffset);
console.log(new TextDecoder().decode(hello) === "Hello World!\n", hello[0], hello[12]);
console.log(Object.getOwnPropertyNames(ns).join(","), ns.default === hello, again === hello);
console.log(empty.length, empty.buffer.byteLength, empty.buffer.immutable);
console.log(Array.from(data).join(","));
console.log(libBytes.length, new TextDecoder().decode(libBytes) === libText, b);
console.log(err(() => hello.buffer.resize(0)), err(() => hello.buffer.transfer()));
console.log(
  err(() => {
    hello[0] = 0;
  }),
  hello[0],
);
console.log(err(() => empty.buffer.transfer()), err(() => empty.fill(1)));
