// §13.4.2.1 / §16.1.7 — an update of a typed `var` before its declaration
// runs steps undefined, which is NaN; the declaration then overwrites it
function bumpA(): void { a++; }
bumpA();
console.log(a, typeof a);
var a: any = 3;
console.log(a);
bumpA();
console.log(a);

type N = number;
function bumpN(): void { n--; }
bumpN();
console.log(n, typeof n);
var n: N = 2;
bumpN();
console.log(n);

// directly in the list, prefix and postfix
x++;
console.log(x, typeof x, x + 1);
var x: number = 3;
console.log(x);
const pre = ++y;
console.log(pre, y);
var y: number = 1;
console.log(y);

// a string read through another function, which a never-taken write
// still counts as written early
function g(): string { return typeof s + ":" + s + ":" + String(s); }
function w(): void { if (false) s = "x"; }
w();
console.log(g());
var s: string = "d";
console.log(g());

// an unannotated var whose initializer runs code, written directly
function one(): number { return 1; }
q = [7];
console.log(String(q), q.length);
var q = [one()];
console.log(String(q));

// a class method's own var, written and updated before its declaration
class C {
  m(): string {
    v = 4;
    const r = String(v);
    var v: number = 1;
    return r + ":" + v;
  }
  k(): string {
    u++;
    const r = typeof u + ":" + u;
    var u: any = 1;
    return r + ":" + u;
  }
}
console.log(new C().m(), new C().k());
