// Array elements (literal, push, unshift, index write) of objects
// whose `b` is `any` only by the return type of the function that
// made them are admitted.
type P = { b: { k: number } };
function mkh(k: number): { b: any } {
  return { b: { k } };
}
const xs: P[] = [mkh(1)];
xs.push(mkh(2));
xs.unshift(mkh(3));
xs[1] = mkh(4);
console.log(xs.map((x) => x.b.k).join(","));
