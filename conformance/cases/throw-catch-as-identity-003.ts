// The thrown array keeps its identity on every way a throw reaches a
// catch: a destructuring parameter, a finally on the way out, a
// rethrow from a finally, a nested try, another function, a generator.
const xs = [10, 20, 30];

let a: number[] = [];
try { throw { inner: xs }; } catch ({ inner }) { a = inner as number[]; }
a.push(1);
console.log(xs.length, a === xs);

let b: number[] = [];
try { throw [xs]; } catch ([first]) { b = first as number[]; }
b.push(2);
console.log(xs.length, b === xs);

let fin = 0;
let c: number[] = [];
try { try { throw xs; } finally { fin = 1; } } catch (e) { c = e as number[]; }
c.push(3);
console.log(fin, xs.length, c === xs);

const ys = [1, 2];
let d: number[] = [];
try { try { throw xs; } finally { throw ys; } } catch (e) { d = e as number[]; }
d.push(3);
console.log(ys.length, d === ys);

let e1: number[] = [];
try { try { throw xs; } catch (e) { e1 = e as number[]; } } catch (e) { e1 = []; }
e1.push(4);
console.log(xs.length, e1 === xs);

function boom(arr: number[]): void { throw arr; }
let f: number[] = [];
try { boom(xs); } catch (e) { f = e as number[]; }
f.push(5);
console.log(xs.length, f === xs);

function* gen(): Generator<number, void, unknown> { yield 1; throw xs; }
const it = gen();
let g: number[] = [];
try { it.next(); it.next(); } catch (e) { g = e as number[]; }
g.push(6);
console.log(xs.length, g === xs);
