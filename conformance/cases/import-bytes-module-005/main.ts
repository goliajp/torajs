// An empty file is a bytes module of length 0 over an immutable,
// attached buffer, also when nothing else in the program is a string.
import e from "./empty.bin" with { type: "bytes" };
console.log(e.length, e.buffer.byteLength, e.buffer.immutable, e.byteOffset);
