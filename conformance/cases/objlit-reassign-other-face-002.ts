// Object literals stored into a binding another object literal
// initialized, differing from it only in fields the first layout takes
// as they are (a nullable type and its inner one, `any` and a scalar,
// the numeric widths), keep the binding typed; a method of another
// face widens it, inside a function and through a closure too.
var s = '{"v":3}';
let p = { x: 0, y: 0 };
p = { x: JSON.parse(s).v, y: 1 };
console.log(p.x + p.y, typeof p.x);

function find(k: string): string | null {
  return k.length > 1 ? k : null;
}
let r = { key: find("a"), n: 0 };
console.log(r.key, r.n);
r = { key: "k", n: 1 };
console.log(r.key, r.n);
r = { key: find("bb"), n: 2 };
console.log(r.key, r.n);

class Node {
  v: number;
  kids: Node[] = [];
  constructor(v: number) {
    this.v = v;
  }
}
const root = new Node(1);
root.kids.push(new Node(2), new Node(5));
function first(n: Node): Node | null {
  return n.kids.length > 0 ? n.kids[0] : null;
}
let best = { node: first(root), d: 0 };
for (const child of root.kids) {
  best = { node: child, d: best.d + 1 };
}
console.log(best.node === null ? "none" : best.node.v, best.d);

var anyv: any = JSON.parse("[1,2]");
let o = { a: anyv };
console.log(o.a.length);
o = { a: 1 };
console.log(o.a + 1);

let q = { x: 0, y: 2 };
q = { x: 1.5, y: q.y };
console.log(q.x + q.y);

var anyz: any = "z";
var m = { f() { return 1; } };
m = { f() { return anyz; } };
console.log(m.f());

let k = { cb: (x: number) => x + 1 };
console.log(k.cb(1));
k = { cb: () => 0 };
console.log(k.cb());

function run() {
  var st = { m() { return "a"; } };
  const swap = () => {
    st = { m() { throw new Error("b"); } };
  };
  console.log(st.m());
  swap();
  try {
    st.m();
  } catch (e) {
    console.log("caught", (e as Error).message);
  }
}
run();
