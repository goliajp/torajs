// UTF-16LE and UTF-16BE (Encoding §14.2, §14.3) through literal labels:
// one leading BOM goes unless ignoreBOM, a lone surrogate or an odd
// trailing byte is one U+FFFD, or a TypeError when fatal, and a stream
// keeps a split code unit or surrogate pair for the next call.
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const le = new TextDecoder("utf-16le");
const be = new TextDecoder("UTF-16BE");
console.log(le.encoding, be.encoding, le.fatal, le.ignoreBOM);
console.log(hex(le.decode(new Uint8Array([0xff, 0xfe, 0x41, 0x00, 0xe9, 0x00, 0x3d, 0xd8, 0x00, 0xde]))));
console.log(hex(be.decode(new Uint8Array([0xfe, 0xff, 0x00, 0x41, 0x4e, 0x2d, 0xd8, 0x3d, 0xde, 0x00]))));
// only the first BOM goes, and a BOM in the other byte order is U+FFFE
console.log(hex(le.decode(new Uint8Array([0xff, 0xfe, 0xff, 0xfe, 0x42, 0x00]))));
console.log(hex(le.decode(new Uint8Array([0xfe, 0xff, 0x42, 0x00]))));
const keep = new TextDecoder("utf-16", { ignoreBOM: true });
console.log(keep.ignoreBOM, hex(keep.decode(new Uint8Array([0xff, 0xfe, 0x43, 0x00]))));
// lone low, high before a non-surrogate, high before a high, odd tail
const bad = new Uint8Array([0x00, 0xdc, 0x00, 0xd8, 0x41, 0x00, 0x00, 0xd8, 0x00, 0xd8, 0x00, 0xdc, 0x42]);
console.log(hex(le.decode(bad)));
console.log(hex(le.decode(new Uint8Array([0x00, 0xd8, 0x42]))));
const fatal = new TextDecoder("utf-16le", { fatal: true });
for (const bytes of [[0x00, 0xdc], [0x41, 0x00, 0x42], [0x3d, 0xd8], [0x3d, 0xd8, 0x41, 0x00]]) {
  try {
    console.log("decoded", hex(fatal.decode(new Uint8Array(bytes))));
  } catch (e) {
    console.log((e as Error).name, (e as Error).message);
  }
}
console.log(hex(fatal.decode(new Uint8Array([0x3d, 0xd8, 0x00, 0xde]))));
// a stream fed one byte at a time, then flushed with a dangling half
const all = [0xff, 0xfe, 0x3d, 0xd8, 0x00, 0xde, 0x41, 0x00, 0x3d, 0xd8];
let out = "";
for (const b of all) {
  out += le.decode(new Uint8Array([b]), { stream: true });
}
out += le.decode();
console.log(hex(out));
// after a flush the next call starts over: its BOM goes again
console.log(hex(be.decode(new Uint8Array([0xfe, 0xff, 0x00, 0x44]), { stream: true })));
console.log(hex(be.decode(new Uint8Array([0xfe, 0xff, 0x00, 0x45]))));
console.log(hex(be.decode(new Uint8Array([0xfe, 0xff, 0x00, 0x46]))));
console.log(hex(le.decode(new Uint16Array([0x263a, 0x41]))), hex(le.decode(new ArrayBuffer(2))));
