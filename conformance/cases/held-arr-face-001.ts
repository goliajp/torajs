// an array pattern over an array binding that holds an `any` value:
// the elements keep the declared element type
const c: string[] = JSON.parse('["ab","cd","ef"]');
const [p, q] = c;
const s: string = p;
console.log(p.length, s, q);
const [h, ...r] = c;
console.log(r.length, h, r[1]);

const t0: any = [{ k: 1 }, "z"];
const d: string[] = t0;
const [x, y] = d;
console.log(typeof x, y);

function g(): void {
  const e: string[] = JSON.parse('["gh","ij"]');
  const [u, v] = e;
  const w: string = v;
  console.log(u.toUpperCase(), w.length);
}
g();
