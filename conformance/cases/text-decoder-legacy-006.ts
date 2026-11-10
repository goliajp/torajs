// A decoder constructed through the global object's own `globalThis`
// property, under a key computed at run time, takes any label the
// standard knows (Encoding §8.2).
const cp1252 = ["windows", "1252"].join("-");
const be = "utf-" + ["16", "be"].join("");
const key = ["Text", "Decoder"].join("");
const g: any = globalThis.globalThis;
const d1: any = new g[key](cp1252);
console.log(d1.encoding, d1.decode(new Uint8Array([0x41, 0x80, 0xe9, 0x9f])));
const d2: any = new g[key](be);
console.log(d2.encoding, d2.decode(new Uint8Array([0x00, 0x41, 0xd8, 0x3d, 0xde, 0x00])));
console.log(new TextDecoder("latin1").decode(new Uint8Array([0xe9])));
