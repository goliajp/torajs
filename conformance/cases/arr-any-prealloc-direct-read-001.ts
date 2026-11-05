// Element reads of a new Array(n) array in the function that made it:
// they skip the dense test and always test the slot for a hole, so
// every kind of cell such an array can be must still read right: one
// created empty and grown by push (no slot-hole mark), one created with
// holes and filled, one with holes left, one whose length came from a
// non-integer number, and one with an accessor on the prototype.
const argc = process.argv.length;
const n = 5 + (argc > 99 ? 1 : 0);

const empty: any[] = new Array(argc > 99 ? 3 : 0);
for (let j = 0; j < n; j++) empty.push(j * 2);
let t0: any = 0;
for (let i = 0; i < 20; i++) t0 = t0 + empty[i % n];
console.log("grown from empty", empty.length, t0, empty[0], empty[4], empty[5]);

const filled: any[] = new Array(n);
for (let j = 0; j < n; j++) filled[j] = j + 0.25;
let t1: any = 0;
for (let i = 0; i < 37; i++) t1 = t1 + filled[i % n];
console.log("filled", t1, filled[n - 1], filled[n]);

const gaps: any[] = new Array(n);
gaps[1] = "b";
gaps[3] = 7;
let s = "";
for (let i = 0; i < n + 1; i++) s += String(gaps[i]) + ",";
console.log("gaps", s);

const len = argc > 99 ? 2.5 : 4;
const fromNumber: any[] = new Array(len);
for (let j = 0; j < 4; j++) fromNumber[j] = "x" + j;
let s2 = "";
for (let i = 0; i < 9; i++) s2 += fromNumber[i % 4];
console.log("from number", s2);
try {
  const bad: any[] = new Array(len + 0.5);
  console.log("bad length", bad.length, bad[0]);
} catch (e: any) {
  console.log("bad length", e instanceof RangeError);
}

let calls = 0;
Object.defineProperty(Array.prototype, "2", {
  get() {
    calls++;
    return "proto";
  },
  configurable: true,
});
const withProto: any[] = new Array(n);
withProto[0] = 1;
withProto[1] = 2;
let s3 = "";
for (let i = 0; i < 2 * n; i++) s3 += String(withProto[i % n]) + ";";
console.log("proto accessor", s3, calls > 0);
Object.defineProperty(withProto, "2", { value: "own", writable: true, enumerable: true, configurable: true });
let s4 = "";
for (let i = 0; i < n; i++) s4 += String(withProto[i]) + ";";
console.log("own wins", s4);
delete (Array.prototype as any)[2];
console.log("after", withProto[2], withProto[3]);
