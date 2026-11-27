// The assertion keeps the caught array's identity when it sits under
// `??`, a comma, a logical assignment, or names the array type through
// an alias or the generic spelling.
type Nums = number[];
const xs = [10, 20, 30];

let a: number[] = [];
try { throw xs; } catch (e) { a = (e as number[]) ?? []; }
a.push(1);
console.log(xs.length, a === xs);

let n = 0;
let b: number[] = [];
try { throw xs; } catch (e) { b = (n++, e as number[]); }
b.push(2);
console.log(xs.length, b === xs, n);

let c: number[] | null = null;
try { throw xs; } catch (e) { c ??= e as number[]; }
c!.push(3);
console.log(xs.length, c === xs);

let d: Nums = [];
try { throw xs; } catch (e) { d = e as Nums; }
d.push(4);
console.log(xs.length, d === xs);

let f: Array<number> = [];
try { throw xs; } catch (e) { f = e as Array<number>; }
f.push(5);
console.log(xs.length, f === xs, xs[xs.length - 1]);
