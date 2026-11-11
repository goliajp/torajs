const prefix = "lib:";
let count = 0;
export function String(x: any): string {
  count++;
  return prefix + x + "#" + count;
}
export function swap() {
  String = function (x: any): string {
    count += 10;
    return "swapped:" + prefix + x + "#" + count;
  };
}
export const keep = String;
