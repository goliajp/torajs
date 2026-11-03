// §16.1.7 — a typed `var` read before its declaration through a
// closure, a callback, a getter or a class method reads undefined; a
// call through it or a member read of it throws a TypeError
const readX = (): string => typeof x + ":" + x;
console.log(readX());
const out: string[] = [];
[1].forEach(() => { out.push(typeof arr + ":" + String(arr)); });
console.log(out.join(","));
const obj = { get v(): string { return typeof s + ":" + s; } };
console.log(obj.v);
class C { m(): string { return typeof b + ":" + b; } }
console.log(new C().m());
function len(): number { return arr.length; }
try { console.log(len()); } catch (e) { console.log((e as Error).constructor.name); }
try { console.log(f(1)); } catch (e) { console.log((e as Error).constructor.name); }
var x: number = 1;
var arr = [1, 2];
var s: string = "s";
var b: boolean = true;
var f = (n: number): number => n + 1;
console.log(readX(), obj.v, new C().m(), len(), f(1));
[1].forEach(() => { out.push(typeof arr + ":" + String(arr)); });
console.log(out.join(","));
