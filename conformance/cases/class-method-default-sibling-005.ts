// a parameter typed by one class calls a method an unrelated class also
// declares with another default; no instance crosses between the two
class P {
  m(b: number, c = 5): string {
    return "P:" + b + ":" + c;
  }
}
class Q {
  m(b: number, c = 9): string {
    return "Q:" + b + ":" + c;
  }
}
function f(p: P): string {
  return p.m(1);
}
console.log(f(new P()));
console.log(new Q().m(2, 3));
