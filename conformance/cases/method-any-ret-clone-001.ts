// a method handed `any` arguments at several call sites returns each
// value as passed, whichever specialization of it a call reaches
class P {
  id(x: number) {
    return x;
  }
  twice(x: number) {
    return this.id(x) + this.id(x);
  }
}
const p = new P();
const a: any = "3";
const vals: any[] = [1, "2", null];
console.log(p.id(a), typeof p.id(a), p.twice(a));
let out = "";
for (let i = 0; i < 3; i++) out += typeof p.id(vals[i]) + " ";
console.log(out, p.twice(vals[0]), p.twice(vals[1]));
