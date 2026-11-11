export function String(x: any): string {
  return "lib:" + x;
}
export function swap() {
  String = function (x: any): string {
    return "swapped:" + x;
  };
}
export function callIt(x: any) {
  return String(x);
}
