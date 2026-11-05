// An `any[]` walk whose callback takes a function hands each element
// over as it is: a callable Proxy or a class object is bound, held in a
// function slot, and released once the slot lets go of it. No other
// lane of this program brings an `any` value into a function slot.
type F = (x: number) => number;
const held: F[] = [];
class Box {
  cb: F = (x: number) => x;
}
const box = new Box();
let anys: any[] = [new Proxy((x: number) => x + 5, {}), class {}];
anys.forEach((cb: F) => {
  held.push(cb);
});
console.log("walk", held.length, held[0](1), typeof held[1]);
try {
  held[1](1);
} catch (e) {
  console.log("class call threw", e instanceof TypeError);
}
held.length = 0;
console.log("released", held.length);
anys.forEach((cb: F) => {
  box.cb = cb;
});
anys = [];
console.log("field", typeof box.cb);
box.cb = (x: number) => x * 2;
console.log("replaced", box.cb(4));
