// `delete` on an `any[]` index: the index becomes absent, a later write
// re-creates it, heap values held by the deleted index are released, and
// an accessor index loses its accessor.
const e: any[] = ["x", { q: 1 }, "z"];
delete e[1];
console.log(1 in e, e.length, e[1], Object.keys(e).join());
e[1] = 9;
console.log(1 in e, JSON.stringify(e));

const h: any[] = [[1, 2], { w: 3 }, "s" + String(e.length)];
for (let i = 0; i < 3; i++) delete h[i];
console.log(h.length, 0 in h, 1 in h, 2 in h, JSON.stringify(h));
const fresh: any[] = [];
for (let i = 0; i < 8; i++) fresh.push({ i });
console.log(fresh.length, fresh[7].i);
h[0] = "back";
console.log(Object.keys(h).join(), h[0]);

let hits = 0;
const g: any[] = [1, 2, 3];
Object.defineProperty(g, 1, {
  get() {
    hits++;
    return "got";
  },
  configurable: true,
  enumerable: true,
});
console.log(g[1], hits);
delete g[1];
console.log(1 in g, g[1], hits, Object.getOwnPropertyDescriptor(g, 1));
g[1] = "plain";
console.log(g[1], hits, JSON.stringify(Object.getOwnPropertyDescriptor(g, 1)));

const ro: any[] = [1, 2];
Object.defineProperty(ro, 0, { value: 1, configurable: false, writable: true, enumerable: true });
console.log(delete ro[1], delete (ro as any)[5], 1 in ro);
try {
  delete ro[0];
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError, 0 in ro);
}

function ag(..._xs: any[]) {
  delete arguments[0];
  return [0 in arguments, arguments.length, arguments[1], arguments[0]];
}
console.log((ag as any)(1, 2).join());
function ag2(x: any) {
  delete arguments[0];
  arguments[0] = "n";
  return [x, arguments[0], 0 in arguments];
}
console.log((ag2 as any)(5).join());
