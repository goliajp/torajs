// A generic function whose type parameter shares its name with a
// generator: inside the body `T()` still calls the generator, and the
// iterator it returns keeps its own type when the function is
// specialized for each argument type.
function* T(n: number): Generator<number> {
  for (let i = 0; i < n; i++) yield i * 10;
}
function tagged<T>(x: T, n: number): string {
  const it = T(n);
  let out = String(x) + ":";
  for (const v of it) out += " " + v;
  return out;
}
console.log(tagged(1, 3));
console.log(tagged("s", 2));
console.log(tagged(true, 1));
function pairs<T>(xs: T[]): string[] {
  const its = [T(2), T(1)];
  const out: string[] = [];
  for (const x of xs) {
    for (const it of its) {
      const r = it.next();
      out.push(String(x) + "=" + (r.done ? "done" : String(r.value)));
    }
  }
  return out;
}
console.log(pairs([7, 8]).join(","));
console.log(pairs(["a"]).join(","));
