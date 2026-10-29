// A getter inherited from the parent class answers reads through a
// subclass-typed receiver.
class Plain {
  v: number;
  constructor(v: number) { this.v = v }
  get val(): number { return this.v }
}
class Sub extends Plain {
  constructor(v: number) { super(v) }
}
function viaSub(s: Sub): number { return s.val * 2 }
console.log(viaSub(new Sub(0.75)), viaSub(new Sub(2)))
