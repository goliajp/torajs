// A decoder constructed through the global object
// `Function("return this")()` hands out (§20.2.1.1: the body is sloppy
// global code), under a key computed at run time, takes any label the
// standard knows (Encoding §8.2).
const be = "utf-" + ["16", "be"].join("");
const key = ["Text", "Decoder"].join("");
const g: any = Function("return this")();
const d: any = new g[key](be);
console.log(d.encoding, d.decode(new Uint8Array([0x00, 0x41, 0x20, 0xac])));
console.log(new TextDecoder("latin1").decode(new Uint8Array([0xe9])));
