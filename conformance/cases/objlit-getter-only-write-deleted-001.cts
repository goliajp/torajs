// Sloppy code: once the getter-only accessor is deleted through the any
// lane, the next typed write creates an ordinary data property (the
// refusal applies only while the accessor exists).
var b = { get p() { return 1; } };
var r0 = (b.p = 3);
console.log(r0, b.p);
delete (b as any).p;
var r1 = (b.p = 4);
console.log(r1, b.p);
var h = { get arr() { return [0]; } };
var a1 = (h.arr = [1, 2]);
console.log(a1.length, h.arr.length);
delete (h as any).arr;
h.arr = [7, 8, 9];
console.log(h.arr.length, h.arr[2]);
