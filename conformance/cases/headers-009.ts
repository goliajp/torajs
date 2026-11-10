// a pair iterator's @@iterator is the same function object as entries
// (WebIDL §3.7.9): one value under two keys, named "entries", writable,
// configurable and not enumerable; iterating a Headers with for-of or
// spread still steps through that list
const P: any = Headers.prototype;
const it: any = P[Symbol.iterator];
console.log(it === P.entries, it.name);
const d: any = Object.getOwnPropertyDescriptor(P, Symbol.iterator);
console.log(d.value === P.entries, d.writable, d.enumerable, d.configurable);
const h = new Headers({ b: "2", a: "1" });
for (const [k, v] of h) {
  console.log(k, v);
}
console.log(JSON.stringify([...h]));
const viaEntries: any = P.entries.call(h);
console.log(JSON.stringify(viaEntries.next()));
