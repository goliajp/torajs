export function foo(x: any): string {
  return "lib:" + x;
}
export function swap() {
  foo = function (x: any): string {
    return "swapped:" + x;
  };
}
