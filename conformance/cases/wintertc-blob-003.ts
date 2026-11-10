// Blob.prototype.slice(start, end, contentType) (File API §3.3.1): the
// indices are [Clamp] long long (NaN is 0, rounded to the nearest with
// ties to even), a negative one counts from the end, both are clamped
// to the size, and an end before the start is an empty blob; the
// contentType is normalized as the constructor's type, and empty when
// not given; the slice is a Blob, never a File or the receiver's class.
// The .expected follows the spec where bun 1.4.4 does not: bun truncates
// a fractional index (WebIDL §3.2.4.9 [Clamp] rounds ties to even),
// reads a string index as 0 instead of ToNumber of it, and keeps the
// blob's type when no contentType is given or the one given is not
// printable ASCII (File API §3.3.1 step 5 makes it the empty string);
// it answers a File for a file's slice (§3.3.1 answers a new Blob), and
// its slice has length 2 (an operation's length counts its required
// arguments, WebIDL §3.7.7, and slice has none).

// a missing index is undefined, which WebIDL treats as not passed
async function cut(b: Blob, start: any, end: any): Promise<string> {
  const s = b.slice(start, end);
  return `${String(start)},${String(end)} ${s.size}:${await s.text()}`;
}
const ten = new Blob(["0123456789"], { type: "text/plain" });
const cases: any[] = [
  undefined, undefined,
  3, undefined,
  -3, undefined,
  -30, undefined,
  30, undefined,
  2, 5,
  5, 2,
  2, -2,
  -4, -1,
  NaN, 4,
  undefined, 4,
  1.5, 4,
  2.5, 4,
  -2.5, undefined,
  "3", undefined,
  0, Infinity,
  -Infinity, 2,
];
for (let i = 0; i < cases.length; i += 2) {
  console.log(await cut(ten, cases[i], cases[i + 1]));
}
console.log(JSON.stringify(ten.slice().type), JSON.stringify(ten.slice(0, 1, "A/B").type));
console.log(JSON.stringify(ten.slice(0, 1, "ÿ").type));
console.log(await cut(ten.slice(2, 8), 1, -1));
const f = new File(["abc"], "f.txt");
console.log(f.slice() instanceof File, f.slice() instanceof Blob, f.slice(1).size);
class Mine extends Blob {}
console.log(new Mine(["ab"]).slice() instanceof Mine, Blob.prototype.slice.length);
