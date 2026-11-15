// an object literal with a method named like a class method keeps its own defaults
class C {
  set(k: number, v = 5): number {
    return k + v;
  }
}
const o = {
  set(k: number, v = 7): number {
    return k + v;
  },
};
console.log(o.set(1), new C().set(1));
console.log(o.set(1, undefined), new C().set(1, undefined));
