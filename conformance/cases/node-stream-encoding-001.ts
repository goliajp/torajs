// a byte Readable with an encoding decodes UTF-8 as the bytes arrive,
// carrying a character cut at a chunk boundary over to the next chunk;
// without an encoding a pushed string becomes its UTF-8 bytes
import { Readable } from "node:stream";

function codes(s: string): string {
  const out: string[] = [];
  for (let i = 0; i < s.length; i++) out.push(s.charCodeAt(i).toString(16));
  return out.join(" ");
}

function showBytes(c: any): string {
  return c.length + " [" + Array.from(c as Uint8Array).join(",") + "]";
}

// "a€b😀" in four chunks, two characters split across them
const pieces = [[0x61, 0xe2], [0x82], [0xac, 0x62, 0xf0, 0x9f], [0x98, 0x80]];

const p = new Readable({ read() {} });
p.setEncoding("utf8");
for (const b of pieces) p.push(new Uint8Array(b));
console.log("paused", p.readableLength, codes(p.read()));

const q = new Readable({ encoding: "utf-8", read() {} });
const parts: string[] = [];
q.on("data", (c: string): void => {
  parts.push(codes(c));
});
q.on("end", (): void => {
  console.log("flowing", parts.join(" | "));
  later();
});
for (const b of pieces) q.push(new Uint8Array(b));
q.push(null);

function later(): void {
  // bytes buffered before setEncoding are decoded by it
  const s = new Readable({ read() {} });
  s.push(new Uint8Array([0xc3]));
  s.push(new Uint8Array([0xa9, 0x21]));
  s.setEncoding("utf8");
  console.log("set late", s.readableLength, codes(s.read()));

  // an unfinished character at the end reads as U+FFFD
  const t = new Readable({ read() {} });
  t.setEncoding("utf8");
  t.push(new Uint8Array([0x7a, 0xe2, 0x82]));
  t.push(null);
  console.log("cut", codes(t.read()));

  // no encoding: strings and bytes all read back as bytes
  const u = new Readable({ read() {} });
  u.push("hé");
  u.push(new Uint8Array([0x21]));
  u.push("€");
  console.log("bytes", u.readableLength, showBytes(u.read(2)), showBytes(u.read(u.readableLength)));

  try {
    u.setEncoding("bogus");
  } catch (e: any) {
    console.log("bogus", e.name, e.code);
  }
}
