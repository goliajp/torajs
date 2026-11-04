// An `any` value reaches a function parameter off a spread: a callable
// Proxy or a class object is bound as it is (§10.2.1.3), called from
// the callee, held in a function slot, and released once the slot lets
// go of it.
type F = (x: number) => number;
const held: F[] = [];
function keep(cb: F): void {
  held.push(cb);
}
function callIt(cb: F): number {
  return cb(1);
}
keep(...([new Proxy((x: number) => x + 1, {})] as any[]));
keep(...([class {}] as any[]));
console.log("spread", held.length, typeof held[0], typeof held[1]);
held.length = 0;
console.log("released", held.length);
console.log("called", callIt(...([new Proxy((x: number) => x * 3, {})] as any[])));
try {
  callIt(...([class {}] as any[]));
} catch (e) {
  console.log("class call threw", e instanceof TypeError);
}
