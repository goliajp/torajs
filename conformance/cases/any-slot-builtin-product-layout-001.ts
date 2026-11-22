// A builtin's fresh array that an `any` slot can reach is written from
// that side with values of another kind. Its typed aliases must read
// those writes back, so the product is born with the layout every
// alias of it is widened to.
const base: number[] = [1, 2, 3];
const so: { a: number; bb: number } = { a: 1, bb: 2 };

function check(label: string, n: any[], u: any) {
  u.push("s");
  u[1] = { k: 1 };
  console.log(label, JSON.stringify(n), typeof n[1], n.length, JSON.stringify(u));
}

function main() {
  const m: number[] = base.map((x) => x * 1.5);
  check("map", m, m);
  const mi: number[] = base.map((x) => x * 2);
  const ui: any = mi;
  check("mapi", mi, ui);
  const f: number[] = base.flatMap((x) => [x, x + 0.5]);
  const uf: any = f;
  check("flatMap", f, uf);
  const fs: number[] = base.flatMap((x) => x * 3);
  const ufs: any = fs;
  check("flatMap scalar", fs, ufs);
  let sp: number[] = [0];
  sp = [...base, 4];
  const usp: any = sp;
  check("spread", sp, usp);
  const v: number[] = Object.values(so);
  const uv: any = v;
  check("values", v, uv);
  const o: { f: number[] } = { f: [] };
  o.f = base.map((x) => x + 0.25);
  const uo: any = o.f;
  check("field", o.f, uo);
  const ks: string[] = Object.keys(so);
  const uk: any = ks;
  uk.push({ j: 2 });
  console.log("keys", JSON.stringify(ks), typeof ks[2], ks.length);
}
main();
