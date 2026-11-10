// atob / btoa (HTML §8.3, forgiving-base64): the DOMString conversion of
// the argument, Latin-1 code units in, the whitespace and padding the
// decoder forgives, the input each one rejects with an
// InvalidCharacterError DOMException, and every byte through both.
function tryAtob(s: any): void {
  try {
    console.log(JSON.stringify(atob(s)));
  } catch (e: any) {
    console.log("atob throws", e.name, e.code, e instanceof DOMException);
  }
}
function tryBtoa(s: any): void {
  try {
    console.log(btoa(s));
  } catch (e: any) {
    console.log("btoa throws", e.name, e.code, e instanceof DOMException);
  }
}

tryBtoa("");
tryBtoa("a");
tryBtoa("ab");
tryBtoa("abc");
tryBtoa("Hello, World!");
tryBtoa("ÿþ\u0080\u0000");
tryBtoa(null);
tryBtoa(undefined);
tryBtoa(12345);
tryBtoa(true);
tryBtoa({ toString(): string { return "x"; }, valueOf(): number { return 1; } });
tryBtoa("Ā");
tryBtoa("café €");
tryBtoa("😀");
tryBtoa("\ud800");

tryAtob("");
tryAtob("YQ==");
tryAtob("YQ=");
tryAtob("YQ");
tryAtob("YWI=");
tryAtob("YWI");
tryAtob("YWJj");
tryAtob("  Y W\tJ\nj\r\fZA = = ");
tryAtob("YR==");
tryAtob("/4A=");
tryAtob("_-A=");
tryAtob("Y");
tryAtob("YWJjZ");
tryAtob("YQ=a");
tryAtob("YQ===");
tryAtob("YWJj=");
tryAtob("====");
tryAtob("YQ==YQ==");
tryAtob("YW I=");
tryAtob("YW*I");
tryAtob(undefined);
tryAtob(null);
tryAtob(1234);

const all: string[] = [];
for (let i = 0; i < 256; i++) {
  all.push(String.fromCharCode(i));
}
const bytes = all.join("");
const enc = btoa(bytes);
console.log(enc.length, enc.slice(0, 24), enc.slice(-24));
const dec = atob(enc);
console.log(dec.length, dec === bytes);
let same = true;
for (let i = 0; i < 256; i++) {
  if (dec.charCodeAt(i) !== i) {
    same = false;
  }
}
console.log(same);

try {
  btoa(Symbol("s") as any);
} catch (e: any) {
  console.log(e instanceof TypeError);
}
console.log(typeof atob, typeof btoa, atob.length, btoa.length, atob.name, btoa.name);
console.log(typeof globalThis.atob, globalThis.btoa("hi"), "atob" in globalThis);
