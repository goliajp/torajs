// A generator over a union with an object yields undefined for an object
// that is undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function ta(x: any): string { return x === undefined ? "undef" : x === null ? "null" : typeof x; }
function* g(): Generator<Foo | number | undefined> { yield mko(no); yield mko(!no); yield 3; }
const out: string[] = [];
for (const v of g()) out.push(ta(v) + (v === undefined));
const it = g(); const s = it.next(); out.push("n:" + ta(s.value) + (s.value === undefined));
function* h(): Generator<Foo | undefined> { yield mko(no); }
for (const v of h()) out.push("h:" + ta(v));
function* k(): Generator<any> { const o = mko(no); yield o; }
for (const v of k()) out.push("k:" + ta(v));
console.log("RESULT", out.join(","));
