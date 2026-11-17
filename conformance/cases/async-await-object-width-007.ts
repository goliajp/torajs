// the same adoption for an array and for an object nested in a field:
// the settled value, read through a typed parameter, keeps the
// fractional element and the fractional nested field
interface Box {
  o: { m: number };
}
function showArr(a: number[]): string {
  return "len" + a.length + "a" + a[0] + "b" + a[1];
}
function showBox(b: Box | undefined): string {
  return b === undefined ? "undef" : "m" + b.o.m;
}
function ma(): Promise<number[]> {
  return Promise.resolve([1, 2.5]);
}
function mb(): Promise<Box> {
  return Promise.resolve({ o: { m: 4.5 } });
}
async function fa(): Promise<number[]> {
  return ma();
}
async function fb(): Promise<Box> {
  return mb();
}
(async () => {
  console.log(showArr(await fa()), showBox(await fb()));
})();
