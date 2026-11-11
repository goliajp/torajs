// Every single-byte index through a label read at run time (Encoding
// §9.1), so each decoder is reached by the run-time dispatch; then a
// stream that alternates encodings and a UTF-16 stream over it.
const names: string[] = [
  "ibm866", "iso-8859-2", "iso-8859-3", "iso-8859-4", "iso-8859-5", "iso-8859-6",
  "iso-8859-7", "iso-8859-8", "iso-8859-8-i", "iso-8859-10", "iso-8859-13", "iso-8859-14",
  "iso-8859-15", "iso-8859-16", "koi8-r", "koi8-u", "macintosh", "windows-874",
  "windows-1250", "windows-1251", "windows-1252", "windows-1253", "windows-1254",
  "windows-1255", "windows-1256", "windows-1257", "windows-1258", "x-mac-cyrillic",
  "x-user-defined",
];
const high = new Uint8Array(128);
for (let i = 0; i < 128; i++) {
  high[i] = 0x80 + i;
}
const hex = (s: string): string =>
  Array.from(s, (c: string) => c.codePointAt(0)!.toString(16)).join(" ");
for (const n of names) {
  const d = new TextDecoder(n.toUpperCase());
  console.log(d.encoding, hex(d.decode(high, { stream: true }) + d.decode()));
}
const ds = names.map((n: string) => new TextDecoder(n));
let mixed = "";
for (let i = 0; i < ds.length; i++) {
  mixed += ds[i].decode(new Uint8Array([0x41 + i, 0xc0 + i]));
}
console.log(hex(mixed));
const u16 = new TextDecoder(["utf-16be"][0]);
const parts = [[0xfe], [0xff, 0xd8], [0x3d, 0xde], [0x00, 0x00], [0x5a, 0xd8]];
let s = "";
for (const p of parts) {
  s += u16.decode(new Uint8Array(p), { stream: true });
}
console.log(u16.encoding, hex(s + u16.decode()));
try {
  new TextDecoder(["UTF-16BE", "replacement"][1]);
} catch (e) {
  console.log((e as Error).name, (e as Error).message);
}
