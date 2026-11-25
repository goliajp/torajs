// `declare` is an ordinary identifier unless a declaration keyword
// follows it on the same line
let declare = 1;
declare;
declare = declare + 1;
console.log(declare);
function g(declare: number) {
  return declare * 2;
}
console.log(g(3));
const o = { declare: 1 };
console.log(o.declare);
declare++;
console.log(declare);
var r = declare
  * 3;
console.log(r);
console.log(declare in {}, declare ? 1 : 0);
declare
var after = 4;
declare
function later() {
  return 9;
}
declare
const y = 1
console.log(after, later(), y);
