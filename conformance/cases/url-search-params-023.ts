// another URLSearchParams as the init reads its @@iterator once: a
// getter installed for it on the prototype runs once per conversion
let reads = 0;
const proto: any = URLSearchParams.prototype;
const own = proto[Symbol.iterator];
Object.defineProperty(proto, Symbol.iterator, {
  get() {
    reads++;
    return own;
  },
  configurable: true,
});
const p = new URLSearchParams("a=1&b=2");
const c = new URLSearchParams(p);
console.log(reads, c.get("a"), c.get("b"), c.size);
const anyP: any = new URLSearchParams("m=4");
const d = new URLSearchParams(anyP);
console.log(reads, d.get("m"), d.size);
class Sub extends URLSearchParams {}
const e = new URLSearchParams(new Sub("x=3&y=5"));
console.log(reads, e.get("x"), e.get("y"), e.size);
