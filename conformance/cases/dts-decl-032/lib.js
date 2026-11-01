class B0 {
  b = 1;
}
class D extends B0 {
  e = 2;
}
export function twice(x) {
  return new D().e * 0 + x * 2;
}
