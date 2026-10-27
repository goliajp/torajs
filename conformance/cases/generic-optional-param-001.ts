// A type variable reached through an optional or nullable parameter
// binds from the argument's own type.
function f<T>(x?: T): string {
  return x === undefined ? "none" : "got " + x;
}
console.log(f(5));
console.log(f("s"));
function g<T>(x: T | null, y: T): string {
  return x === null ? "null " + y : "x " + x + " y " + y;
}
console.log(g(5, 6));
console.log(g("a", "b"));
console.log(g(null, 3));
