// another URLSearchParams as the init is read through its @@iterator
// alone: a getter installed for toString on the prototype is never run
let reads = 0;
const proto: any = URLSearchParams.prototype;
const own = proto.toString;
Object.defineProperty(proto, "toString", {
  get() {
    reads++;
    return own;
  },
  configurable: true,
});
const p = new URLSearchParams("a=1&b=2");
const c = new URLSearchParams(p);
console.log(reads, c.get("a"), c.get("b"), c.size);
class Sub extends URLSearchParams {}
const s = new Sub("x=3");
const d = new URLSearchParams(s);
console.log(reads, d.get("x"), d.size);
