// Writes to an import-initialized binding in its dead zone, caught in
// a loop: each right-hand side (an object, a concatenated string, an
// array) is built before the store throws (§13.15.2), and the throw
// releases it since no binding holds it
export let caught = 0;
function spin(n: number): void {
  for (let i = 0; i < n; i++) {
    try { o = { a: i, b: "x" }; } catch (e: any) { caught++; }
    try { s = "s" + i; } catch (e: any) { caught++; }
    try { xs = [i, i + 1, i + 2]; } catch (e: any) { caught++; }
  }
}
spin(1000);
console.log("caught", caught);
export let o: { a: number; b: string } = { a: -1, b: "init" };
export let s: string = "init";
export let xs: number[] = [];
spin(3);
console.log(o.a, o.b, s, xs.length, xs[0], caught);
