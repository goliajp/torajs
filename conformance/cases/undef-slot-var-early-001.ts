// A `var` read before its declaration runs reads undefined: at the top
// level, inside a function, and through a closure.
console.log(top === undefined, typeof top);
console.log(tops === undefined, typeof tops);
var top: number = 1;
var tops: string = "a";
function inner(): string {
  const r = `${x === undefined} ${typeof x} ${y === undefined} ${typeof y}`;
  var x: number = 2;
  var y: string = "b";
  return r;
}
console.log(inner());
function viaClosure(): string {
  const read = () => `${z === undefined} ${typeof z} ${w === undefined}`;
  const before = read();
  var z: number = 3;
  var w: string = "c";
  return before + " | " + read();
}
console.log(viaClosure());
