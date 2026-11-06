// Compound and logical assignment through a type assertion: the
// operator reads and writes the reference under the assertion.

let k = 1;
(k as any) += 2;
(k as number) *= 5;
(k!) -= 1;
(k as any) <<= 1;
console.log(k);

const o: { x: number; y?: number; z: string } = { x: 1, z: "" };
(o.x as any) += 10;
(o["x"] as any) *= 2;
o.y! ??= 4;
(o.z as any) ||= "filled";
console.log(o.x, o.y, o.z);

let n = 0;
(n as any) ||= "z";
console.log(n);

// the result of the operator need not fit the binding's type
let s: string = "ab";
(s as any) -= 1;
console.log(s, typeof s);
