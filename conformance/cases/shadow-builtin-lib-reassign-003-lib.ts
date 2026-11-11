export function parseInt(s: any): any {
  return "lib(" + s + ")";
}
export function toFn() {
  parseInt = function (s: any): any {
    return "fn(" + s + ")";
  };
}
export function toText() {
  (parseInt as any) = "text";
}
export function use(s: any): any {
  return typeof parseInt === "function" ? parseInt(s) : parseInt;
}
