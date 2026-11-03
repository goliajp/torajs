// An instance of a class that declares the fields of another class in
// another order is admitted where the other class is expected, and
// reads, writes and runs its own members there: through a binding, an
// array element, a parameter, a return value, a field and a nullable
// slot.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + this.y + 100;
  }
}
class P {
  z = "p";
  y = 7;
  x = 2;
  sum(): number {
    return this.x * 1000 + this.y;
  }
}

function show(tag: string, n: N): void {
  console.log(tag, n.x, n.y, n.sum());
}

const n: N = new P();
show("bind", n);
n.x = 3;
n.y += 4;
show("bind-write", n);

const a: N[] = [new N(), new P()];
a.push(new P());
for (const e of a) show("elem", e);
a[1].x = 5;
a[2] = new P();
a[2].y = 9;
console.log(a.map((e) => e.x + e.y).join(","), a.map((e) => e.sum()).join(","));

function rd(v: N): number {
  v.y = v.y * 2;
  return v.x + v.y + v.sum();
}
console.log("param", rd(new P()), rd(new N()));

function mk(k: number): N {
  if (k > 0) return new P();
  return new N();
}
show("ret", mk(1));
show("ret-own", mk(0));

class H {
  n: N = new N();
}
const h = new H();
h.n = new P();
h.n.x = 6;
show("field", h.n);

function maybe(k: number): N | null {
  return k > 0 ? new P() : null;
}
function opt(v: N | null): string {
  if (v === null) return "none";
  v.y = 8;
  return v.x + " " + v.y + " " + v.sum();
}
const m = maybe(1);
if (m) show("nullable", m);
console.log("nullable-param", opt(new P()), opt(maybe(0)));
const ps: (P | null)[] = [new P(), null];
const nm: (N | null)[] = ps;
for (const e of nm) console.log("nullable-elem", e ? e.x + e.y + e.sum() : "none");
