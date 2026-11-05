// A number field that an any-lane write leaves holding a string, read
// through a receiver of another class that lays the field out
// elsewhere, answers the string, as a read through the instance's own
// class does.

class N { a: number[] = [1]; ps: number = 1; y = 2 }
class P { y = 3; ps: number = 4; a: number[] = [4] }
const p = new P();
const n: N = p;
const anyv: any = "str";
p.y = anyv;
console.log(n.y, p.y);
const ps: P[] = [new P()];
const ns: N[] = ps;
ns[0].y = anyv;
console.log(ps[0].y, ns[0].y, ns[0].a.length, ps[0].a === ns[0].a);
for (let i = 0; i < 3; i++) ns[0].a.push(i);
console.log(ps[0].a.length, ns[0].a.length);
const copy = { ...n };
console.log(copy.y, Object.values(n).length, JSON.stringify(n));
