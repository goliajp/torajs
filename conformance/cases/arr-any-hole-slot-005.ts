// Moves over an `any[]` that has both slot holes and an index with a
// non-default attribute: copyWithin and splice carry each hole with its
// element, and a splice under a read-only length leaves its tail absent.
const q1: any[] = new Array(5);
q1[0] = 1;
q1[2] = 3;
q1[3] = 4;
Object.defineProperty(q1, 4, { value: "X", writable: true, enumerable: true, configurable: false });
q1.copyWithin(1, 0, 3);
console.log(q1.join(), 1 in q1, 2 in q1, 3 in q1);

const q2: any[] = new Array(5);
q2[0] = 1;
q2[2] = 3;
q2[3] = 4;
Object.defineProperty(q2, 4, { value: "X", writable: true, enumerable: true, configurable: false });
(q2 as any).copyWithin(1, 0, 3);
console.log(q2.join(), 1 in q2, 2 in q2, 3 in q2);

const t1: any[] = new Array(4);
t1[0] = 1;
t1[1] = 2;
t1[3] = 4;
Object.defineProperty(t1, 3, { value: 4, enumerable: false, writable: true, configurable: true });
t1.splice(0, 1);
console.log(t1.length, 0 in t1, t1[0], 1 in t1, 2 in t1, t1[2]);

const r1: any[] = new Array(4);
r1[0] = "a";
r1[3] = "d";
Object.defineProperty(r1, 0, { value: "a", enumerable: false, writable: true, configurable: true });
r1.reverse();
console.log(0 in r1, 1 in r1, 2 in r1, 3 in r1, r1[0], r1[3]);

const s1: any[] = [1, 2, 3, 4, 5];
Object.defineProperty(s1, "length", { writable: false });
try {
  s1.splice(1, 2);
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}
console.log(s1.length, 1 in s1, 2 in s1, 3 in s1, 4 in s1, s1[1], s1[2]);

const s2: number[] = [1, 2, 3, 4, 5];
Object.defineProperty(s2, "length", { writable: false });
try {
  s2.splice(1, 2);
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}
console.log(s2.length, 1 in s2, 2 in s2, 3 in s2, 4 in s2, s2[1], s2[2]);

const s3: any[] = [1, 2, 3, 4, 5];
Object.defineProperty(s3, "length", { writable: false });
try {
  s3.splice(1, 2, "i");
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}
console.log(s3.length, 1 in s3, 3 in s3, 4 in s3, s3[1], s3[2], s3[3]);
