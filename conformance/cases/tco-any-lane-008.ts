// In a function that has an owned copy, a tail call whose callee is a
// call's result but not a plain closure of that function (a bound
// function, a proxy) takes the ordinary owned call: the result stays
// right and the callee lives until the call returns.

let how = "plain";
let bottoms = 0;
const f = function (n: any): any {
  if (n === 0) {
    bottoms += 1;
    return "end " + how;
  }
  if (how === "plain") return getF()(n - 1);
  if (how === "bind") return getF().bind(null)(n - 1);
  if (how === "proxy") return asProxy()(n - 1);
  return getF().bind(null, n - 1)();
};
function getF(): any {
  return f;
}
let applies = 0;
function asProxy(): any {
  return new Proxy(getF(), {
    apply(target: any, self: any, args: any[]): any {
      applies += 1;
      return Reflect.apply(target, self, args);
    },
  });
}

console.log(f(100000));
how = "bind";
console.log(f(10000));
how = "proxy";
console.log(f(2000), applies);
how = "partial";
console.log(f(10000));
console.log("bottoms", bottoms);

// mixed: every round picks the next callee's shape
const mixed = function (n: any): any {
  if (n === 0) return "mixed end";
  const r = n % 3;
  if (r === 0) return pickMixed().bind(null)(n - 1);
  if (r === 1) return new Proxy(pickMixed(), {})(n - 1);
  return pickMixed()(n - 1);
};
function pickMixed(): any {
  return mixed;
}
console.log(mixed(3000));
