// An element of an array some store handed a function of another face:
// `.call` / `.apply` hand it the explicit receiver; a plain call through
// the element hands it the array (§13.3.6.1).
class E {
  n = 1;
}
const e = new E();
type F = (x: number) => string;
const hs: F[] = [(x: number) => "arrow" + x];
function gd(this: any, x: any) {
  return (this instanceof E ? "E" : Array.isArray(this) ? "arr" : typeof this) + ":" + x;
}
const g: any = gd;
hs.push(g);
console.log(hs[0].call(e, 1));
console.log(hs[1].call(e, 2));
console.log(hs[1].apply(e, [3]));
console.log(hs[1](4));
console.log(hs.at(1)!.call(e, 5));
const k = 1;
console.log(hs[k].call(e, 6));
console.log(hs[1]?.call(e, 8));
