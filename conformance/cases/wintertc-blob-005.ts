// new File(fileBits, fileName, options) (File API §4.1): a Blob with a
// name (the USVString of the argument) and a lastModified (long long:
// NaN is 0, truncated, wrapped into the signed 64-bit range; the current
// time when not given); two arguments are required; the interface
// objects and prototypes have WebIDL's shape (§3.7: lengths 0 and 2,
// enumerable attributes and operations in declaration order, an
// @@toStringTag of the interface's name).
// The .expected follows the spec where bun 1.4.4 does not: bun's
// File.prototype is Blob.prototype (its @@toStringTag reads "Blob" and
// File.prototype has no prototype link to Blob.prototype), it adds
// ";charset=utf-8" to the type of a file built from a string, keeps a
// lone surrogate in the name (a USVString, WebIDL §3.2.12), keeps a
// fractional, negative-zero or out-of-range lastModified as it is,
// accepts a primitive as the options, ignores endings "native", makes
// the attributes non-configurable (WebIDL §3.7.6 makes them
// configurable), and has non-standard members on the prototype (bun's
// own file API).
function err(f: () => any): string {
  try {
    f();
    return "no error";
  } catch (e: any) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}
const f = new File(["abc", new Blob(["de"])], "a.txt", { type: "Text/Plain", lastModified: 42 });
console.log(f.name, f.size, f.type, f.lastModified, await f.text());
console.log(f instanceof File, f instanceof Blob, new Blob([]) instanceof File);
console.log(new File(["x"], "n\ud800m").name.charCodeAt(1), new File([], 7 as any).name);
for (const m of [NaN, 1.9, -1.9, -0, 1e20, 2 ** 63, -(2 ** 63) - 4096, "12", null]) {
  console.log(String(m), new File([], "t", { lastModified: m as any }).lastModified);
}
const now = Date.now();
const d = new File([], "now").lastModified;
console.log(typeof d, d >= now && d - now < 10000);
console.log(err(() => new (File as any)([])), err(() => new (File as any)()));
console.log(err(() => (File as any)([], "a")), err(() => (Blob as any)([])));
console.log(err(() => new File([], "a", 3 as any)));
console.log(new File(["a\r\nb"], "e", { endings: "native" }).size);
console.log(Blob.length, File.length, Blob.name, File.name);
console.log(Object.prototype.toString.call(new Blob([])), Object.prototype.toString.call(f));
console.log(Object.keys(Blob.prototype).join(","), Object.keys(File.prototype).join(","));
console.log(Object.getPrototypeOf(File) === Blob, Object.getPrototypeOf(File.prototype) === Blob.prototype);
const tag = Object.getOwnPropertyDescriptor(File.prototype, Symbol.toStringTag)!;
console.log(tag.value, tag.writable, tag.enumerable, tag.configurable);
const name = Object.getOwnPropertyDescriptor(File.prototype, "name")!;
console.log(typeof name.get, name.set, name.enumerable, name.configurable);
class Named extends File {
  extra = 1;
}
const n = new Named(["q"], "q.txt", { lastModified: 3 });
console.log(n instanceof Named, n.name, n.lastModified, n.size, n.extra);
console.log(typeof globalThis.Blob, typeof globalThis.File);
