// the source reaches the receiver through another name: an annotated
// alias, a reassigned binding, a call result, a field, a closure,
// a container element, a parameter pair
const c1: number[] = [1, 2];
const b1: number[] = c1;
c1.push(...b1);
console.log(c1.length, c1.join(","));

const c2: number[] = [1, 2];
let b2: number[] = [];
b2 = c2;
c2.push(...b2);
console.log(c2.length, c2.join(","));

const c3: number[] = [1, 2];
const g3 = (): number[] => c3;
const b3: number[] = g3();
c3.push(...b3);
console.log(c3.length, c3.join(","));

class Holder {
  xs: number[] = [1, 2];
}
const h4 = new Holder();
const c4: number[] = h4.xs;
const d4: number[] = h4.xs;
c4.push(...d4);
console.log(h4.xs.length, h4.xs.join(","));

const c5: string[] = ["a", "b"];
function grow5(): void {
  const d5: string[] = c5;
  c5.push(...d5);
}
grow5();
grow5();
console.log(c5.length, c5.join(","));

function make6(): () => number {
  const c6: number[] = [1, 2];
  return () => {
    c6.push(...c6);
    return c6.length;
  };
}
const g6 = make6();
console.log(g6(), g6());

const c7: number[] = [1, 2];
const box7: number[][] = [c7];
const d7: number[] = box7[0];
c7.push(...d7);
console.log(c7.length, c7.join(","), box7[0].length);

const m8 = new Map<string, number[]>();
const c8: number[] = [4, 5, 6];
m8.set("k", c8);
const d8: number[] = m8.get("k")!;
d8.push(...c8);
console.log(c8.length, c8.join(","));

function app(a: number[], b: number[]): void {
  a.push(...b);
}
const x9: number[] = [1, 2];
const y9: number[] = [3, 4];
app(x9, y9);
app(x9, x9);
app(y9, y9);
console.log(x9.length, x9.join(","), y9.length, y9.join(","));

type P = { v: number };
function appObj(a: P[], b: P[]): void {
  a.push(...b);
}
const x10: P[] = [{ v: 1 }, { v: 2 }, { v: 3 }];
appObj(x10, x10);
console.log(x10.length, x10.map((p) => p.v).join(","));
