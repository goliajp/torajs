// A Set operation's product holds the members of its operands with their
// fractions intact; an all-integer operation still answers integers.

function f1(x: number) { console.log("u", x + 1); }
function f2(x: number) { console.log("i", x + 1); }
function f3(x: number) { console.log("d", x + 1); }
function f4(x: number) { console.log("s", x + 1); }
const a: Set<number> = new Set();
a.add(1);
a.add(0.5);
a.add(1.5);
const b: Set<number> = new Set();
b.add(2.5);
b.add(0.5);
a.union(b).forEach(f1);
a.intersection(b).forEach(f2);
a.difference(b).forEach(f3);
a.symmetricDifference(b).forEach(f4);
const c: Set<number> = new Set();
c.add(3);
function f5(x: number) { console.log("m", x + 1); }
const m: Map<number, string> = new Map();
m.set(0.25, "q");
c.union(m).forEach(f5);
function f6(x: number) { console.log("n", x + 1); }
const e: Set<number> = new Set();
e.add(4);
c.union(e).forEach(f6);
function f7(x: number) { console.log("fresh-recv", x + 1); }
new Set([1.5, 3]).union(e).forEach(f7);
function f8(x: number) { console.log("fresh-arg", x + 1); }
c.union(new Set([1.5])).forEach(f8);
