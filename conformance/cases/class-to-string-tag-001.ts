// `x.toString()` on a class instance with no toString of its own is
// Object.prototype.toString (§20.1.3.6): a `Symbol.toStringTag` getter
// of the class or of a parent gives the tag, as `String(x)` does.
class K {
  get [Symbol.toStringTag](): string {
    return "K";
  }
}
class L extends K {}
class Plain {
  n = 1;
}
console.log(new K().toString(), String(new K()));
console.log(new L().toString(), new Plain().toString());
const k: K = new K();
console.log(k.toString() === Object.prototype.toString.call(k));
console.log(navigator.toString());
console.log({ a: 1 }.toString());
