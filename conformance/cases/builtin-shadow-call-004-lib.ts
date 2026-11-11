export function String(v: any): any {
  return "S" + v;
}
export const Number = (v: any): any => "N" + v;
export function Map(this: any, v: any) {
  this.v = "M" + v;
}
export const JSON = {
  parse: (s: any): any => "P" + s,
  stringify: (v: any): any => "T" + v,
};
