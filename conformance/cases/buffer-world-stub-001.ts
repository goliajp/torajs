// A program with no buffer: its any lane's index, length, delete, `in`,
// property and print faces all branch on buffer cells and must answer
// the ordinary way.
const a: any = [1, 2, 3];
const o: any = { x: 1, length: 7 };
console.log(a[1], a.length, o.length, 1 in a, "x" in o);
a[3] = 4;
delete o.x;
console.log(a, o, Object.keys(o));
for (const v of a) console.log(v * 2);
const s: any = "abc";
console.log(s.length, s[1], typeof a.constructor, a.constructor === Array);
console.log(ArrayBuffer.isView(a), ArrayBuffer.isView(o));
