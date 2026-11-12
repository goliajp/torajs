// An array literal of `undefined` / `null` alone carries no element
// type: later element stores of other values keep their own kinds.
let f = [undefined, undefined, undefined];
for (let x of [1, 2, 3]) {
  f[x - 1] = function () {
    return x * 10;
  };
}
console.log(f[0](), f[1](), f[2]());

const g = [null, null];
g[0] = 1;
g.push("two");
console.log(g.length, g[0], g[1], g[2]);

let h = [undefined];
h[1] = { k: "v" };
console.log(h[0], h[1].k);

const keep = [undefined, undefined];
keep[0] = undefined;
console.log(keep.length, keep[0], keep[1]);
