// `(k as any)++` on a `string` parameter of sloppy code, whose
// `arguments` object maps its index 0 to the binding (§10.4.4.6): the
// step stores the number in the binding, which `arguments[0]` reads,
// and a store to `arguments[0]` reaches the binding the update reads.
// A class method's parameter steps the same way.
function h(k: string) {
  (k as any)++;
  return [arguments[0], typeof arguments[0], k];
}
console.log(h("5"));
function h2(k: string) {
  arguments[0] = "9";
  (k as any)++;
  return [arguments[0], k];
}
console.log(h2("5"));
class K {
  m(k: string) {
    (k as any)--;
    console.log(k, typeof k);
  }
  static s(b: boolean) {
    ++(b as any);
    console.log(b, typeof b);
  }
}
new K().m("7");
K.s(true);
