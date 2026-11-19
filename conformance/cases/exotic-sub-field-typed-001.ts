// Fields read and written through receivers typed by the class.
class C extends Map<number, number> {
  x = 1;
  title = "c";
  on = true;
  later!: number;
}

function rd(c: C): number {
  return c.x;
}
function wr(c: C, v: number) {
  c.x = v;
}
const c = new C([[1, 2]]);
let sum = 0;
for (let i = 0; i < 1000; i++) {
  wr(c, rd(c) + 1);
  sum += rd(c);
}
console.log(rd(c), sum);

function ops(c: C) {
  c.x++;
  ++c.x;
  c.x += 10;
  c.x -= 2;
  c.title += "!";
  c.on = !c.on;
  return [c.x, c.title, c.on].join(" ");
}
console.log(ops(c));

function shapes(c: C) {
  const { x, title } = c;
  const opt = (c as C | undefined)?.x;
  const spread = { ...c };
  const keys: string[] = [];
  for (const k in c) keys.push(k);
  return [
    x,
    title,
    opt,
    JSON.stringify(spread),
    keys.join(","),
    Object.keys(c).join(","),
    JSON.stringify(Object.values(c)),
    JSON.stringify(Object.entries(c)),
    JSON.stringify(c),
    JSON.stringify(Object.assign({}, c)),
    Object.getOwnPropertyNames(c).join(","),
    c.hasOwnProperty("x"),
    "x" in c,
    c instanceof Map,
    c.later,
  ].join(" | ");
}
console.log(shapes(c));

function del(c: C) {
  delete (c as any).title;
  return Object.keys(c).join(",");
}
console.log(del(c));

function narrow(v: unknown) {
  if (v instanceof C) return v.x + v.size;
  return -1;
}
console.log(narrow(c), narrow(1));

const m = new C();
console.log(m.x, (m as C).title);
(c as any).x = "s";
try {
  console.log(rd(c));
} catch (e) {
  console.log("throw", (e as any).constructor.name);
}
