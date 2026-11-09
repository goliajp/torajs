// `(k as any)++` on a `string` or `boolean` parameter: tsc checks the
// operand at the asserted type, and §13.4.2.1 - §13.4.5.1 run ToNumeric
// on what `k` holds and store the number in the binding. The signature
// keeps its type; callers pass what they always passed.
function post(k: string): void {
  const r = (k as any)++;
  console.log(r, k, typeof k);
}
post("5");
post("x");
post("");

function pre(k: string): void {
  console.log(++(k as any), k);
  console.log(--(k as any), k);
  console.log((k as any)--, k);
}
pre("10");

function flag(b: boolean): void {
  (b as any)++;
  console.log(b, typeof b);
}
flag(true);
flag(false);

function mixed(label: string, k: string, n: number): string {
  for (let i = 0; i < 3; i++) {
    (k as any)++;
  }
  return label + ":" + k + ":" + (n + 1);
}
console.log(mixed("m", "7", 1));

function views(k: string): void {
  (k as unknown as number)++;
  console.log(k, typeof k);
}
views("2.5");

const s = "41";
post(s);
console.log(s);
