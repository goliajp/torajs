// Single-byte encodings through literal labels (Encoding §9.1): bytes
// 0x00-0x7F are ASCII, 0x80-0xFF come from the encoding's index, a byte
// the index lacks is U+FFFD (a TypeError when fatal), and no BOM is
// stripped. x-user-defined (§14.5) maps 0x80-0xFF to U+F780-U+F7FF.
const high = new Uint8Array(129);
high[0] = 0x41;
for (let i = 0; i < 128; i++) {
  high[i + 1] = 0x80 + i;
}
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
const decoders = [
  new TextDecoder("latin1"),
  new TextDecoder("iso-8859-2"),
  new TextDecoder("koi8-r"),
  new TextDecoder("ibm866"),
  new TextDecoder("macintosh"),
  new TextDecoder("windows-874"),
  new TextDecoder("iso-8859-8-i"),
  new TextDecoder("x-user-defined"),
];
for (const d of decoders) {
  console.log(d.encoding, hex(d.decode(high)));
}
console.log(hex(new TextDecoder("windows-1252").decode(new Uint8Array([0xef, 0xbb, 0xbf]))));
const fatal = new TextDecoder("windows-874", { fatal: true });
try {
  fatal.decode(new Uint8Array([0x41, 0xdb]));
} catch (e) {
  console.log((e as Error).name, (e as Error).message);
}
console.log(fatal.decode(new Uint8Array([0x41, 0xa1])), fatal.decode(undefined).length);
try {
  new TextDecoder("latin1").decode(12 as any);
} catch (e) {
  console.log((e as Error).name);
}
// a UTF-8 decoder beside them
console.log(new TextDecoder().encoding, new TextDecoder().decode(new Uint8Array([0xc3, 0xa9])));
