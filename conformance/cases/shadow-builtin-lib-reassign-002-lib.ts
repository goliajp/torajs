export function Number(x: any): any {
  return "lib" + x;
}
export function clobber() {
  (Number as any) = 42;
}
export function peek(): any {
  return typeof Number === "function" ? "fn" : Number;
}
