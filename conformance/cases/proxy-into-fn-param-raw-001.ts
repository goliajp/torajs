// An `any` value reaches a function parameter off a spread, and through
// an `any[]` walk whose callback takes a function: a callable Proxy or a
// class object is bound as it is (§10.2.1.3), held in a function slot,
// and released once the slot lets go of it.
type F = (x: number) => number;
const held: F[] = [];
function keep(cb: F): void {
  held.push(cb);
}
keep(...([new Proxy((x: number) => x + 1, {})] as any[]));
keep(...([class {}] as any[]));
console.log("spread", held.length, typeof held[0], typeof held[1]);
held.length = 0;
console.log("released", held.length);
const anys: any[] = [new Proxy((x: number) => x + 5, {}), class {}];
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
