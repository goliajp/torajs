// A getter of a plain class: its result, not the field it reads, is
// what a read of the property answers.
class Plain {
  v: number;
  constructor(v: number) { this.v = v }
  get val(): number { return this.v }
  get half(): number { return this.v / 2 }
}
function viaPlain(p: Plain): number { return p.val + 1 }
console.log(viaPlain(new Plain(1.5)), new Plain(3).half)
