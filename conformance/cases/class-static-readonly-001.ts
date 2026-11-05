// `static` comes ahead of `readonly` on a static field; `readonly` with
// no name after it is the field's own name
class C {
  static readonly A: number = 1;
  static readonly B = "b";
  readonly x: number = 2;
}
class D {
  static readonly = 3;
}
console.log(C.A, C.B, new C().x, D.readonly);
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(C, "A")));
