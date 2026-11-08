// TextEncoder / TextDecoder (WHATWG Encoding §8): encode, encodeInto,
// decode with its BOM, fatal, replacement and stream handling, and the
// UTF-8 labels.
const enc = new TextEncoder();
console.log(enc.encoding, Object.keys(enc), JSON.stringify(enc));
console.log(Object.prototype.toString.call(enc), typeof TextEncoder, TextEncoder.name);

console.log(enc.encode("héllo 中"));
console.log(enc.encode());
console.log(enc.encode("😀"));
// lone surrogates become U+FFFD
console.log(enc.encode("a\ud800b\udc00"));
console.log(enc.encode("\udc00\ud800"));

function into(s: string, n: number): void {
  const dest = new Uint8Array(n);
  const r = enc.encodeInto(s, dest);
  console.log(r.read, r.written, dest);
}
into("abc", 8);
into("abc", 2);
into("éé", 3);
into("😀", 3);
into("a😀b", 6);
into("\ud800x", 8);
into("", 0);
console.log(enc.encodeInto("hi", new Uint8Array(4)));

const dec = new TextDecoder();
console.log(dec.encoding, dec.fatal, dec.ignoreBOM, Object.keys(dec), JSON.stringify(dec));
console.log(Object.prototype.toString.call(dec), typeof TextDecoder, TextDecoder.name);
const bytes = enc.encode("héllo 中 😀");
console.log(dec.decode(bytes));
console.log(dec.decode(bytes.buffer));
console.log(dec.decode(new DataView(bytes.buffer, 1, 2)));
console.log(dec.decode(new Uint16Array([0x6968])));
console.log(JSON.stringify(dec.decode()));

// the BOM: stripped once, kept when ignored
const bom = new Uint8Array([0xef, 0xbb, 0xbf, 0xef, 0xbb, 0xbf, 0x41]);
console.log(JSON.stringify(dec.decode(bom)));
const keep = new TextDecoder("utf-8", { ignoreBOM: true });
console.log(keep.ignoreBOM, JSON.stringify(keep.decode(bom)));

// each maximal subpart of an ill-formed sequence is one U+FFFD
const bad = new Uint8Array([
  0xf0, 0x80, 0x80, 0x41, 0xe0, 0xa0, 0x41, 0xed, 0xa0, 0x80, 0xc0, 0xaf, 0xf4, 0x90, 0x80, 0x80,
  0xff, 0xe2, 0x82,
]);
console.log(JSON.stringify(dec.decode(bad)));

// fatal throws a TypeError instead
const fatal = new TextDecoder("utf8", { fatal: true });
console.log(fatal.fatal);
for (const b of [[0x41, 0xff], [0xe2, 0x82], [0xed, 0xa0, 0x80]]) {
  try {
    console.log(fatal.decode(new Uint8Array(b)));
  } catch (e: any) {
    console.log(e instanceof TypeError, e.message);
  }
}
console.log(fatal.decode(new Uint8Array([0xe2, 0x82, 0xac])));

// a stream keeps a sequence split between chunks
const stream = new TextDecoder();
let out = "";
for (const b of [0xef, 0xbb, 0xbf, 0xf0, 0x9f, 0x98, 0x80, 0x41, 0xe4, 0xb8]) {
  out += "[" + stream.decode(new Uint8Array([b]), { stream: true }) + "]";
}
out += "[" + stream.decode(new Uint8Array([0xad])) + "]";
console.log(out);
const cut = new TextDecoder();
console.log(JSON.stringify(cut.decode(new Uint8Array([0x61, 0xe2, 0x82]), { stream: true })));
console.log(JSON.stringify(cut.decode()));
console.log(JSON.stringify(cut.decode(new Uint8Array([0xef, 0xbb, 0xbf, 0x62]))));
try {
  dec.decode("abc" as any);
} catch (e: any) {
  console.log(e instanceof TypeError, e.message);
}

// the labels of UTF-8, and labels that name no encoding
for (const l of ["UTF8", "\t\n\f\r utf-8 \r", "unicode-1-1-utf-8", "unicode11utf8", "unicode20utf8", "x-unicode20utf8"]) {
  console.log(JSON.stringify(l), new TextDecoder(l).encoding);
}
for (const l of ["foo", "", "replacement", " utf-8", "utf 8"]) {
  try {
    new TextDecoder(l);
    console.log("no throw");
  } catch (e: any) {
    console.log(e instanceof RangeError, e.message);
  }
}
