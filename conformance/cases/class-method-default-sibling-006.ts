// an omitted argument in a loop through a class-typed parameter
class P {
  r(a: number, k = 2): number {
    return a * k;
  }
}
class Q {
  r(a: number, k = 3): number {
    return a * k;
  }
}
function omit(p: P, n: number): number {
  let sum = 0;
  for (let i = 0; i < n; i++) sum += p.r(i);
  return sum;
}
function spell(p: P, n: number): number {
  let sum = 0;
  for (let i = 0; i < n; i++) sum += p.r(i, 2);
  return sum;
}
const n = Number(process.argv[2] ?? "1000");
console.log(omit(new P(), n), spell(new P(), n), new Q().r(1, 1));
