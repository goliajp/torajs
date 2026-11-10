// a computed key that is itself an expression tree with its own side
// entries (a closure, a nested computed-key literal, a setter key, a
// parameter read), in a generic body specialized more than once

function viaClosure<T>(x: T): any {
  return { [(() => String(x))()]: 1 };
}
console.log("closure", Object.keys(viaClosure<number>(1)).join(","));
console.log("closure", Object.keys(viaClosure<string>("s")).join(","));
console.log("closure", Object.keys(viaClosure<boolean>(true)).join(","));

function nested<T>(x: T): any {
  return { [{ ["in" + String(x)]: "out" + String(x) }["in" + String(x)]]: x };
}
const n1 = nested<number>(2);
const n2 = nested<string>("z");
console.log("nested", Object.keys(n1).join(","), n1.out2);
console.log("nested", Object.keys(n2).join(","), n2.outz);

function setter<T>(x: T): any {
  let seen: any = "none";
  const o: any = {
    set ["s" + String(x)](v: any) {
      seen = v;
    },
  };
  o["s" + String(x)] = x;
  return seen;
}
console.log("setter", setter<number>(3), setter<string>("w"));

function param<T>(x: T): any {
  return { [String(x)]: 1, ["k" + String(x)]: 2 };
}
console.log("param", Object.keys(param<number>(7)).join(","));
console.log("param", Object.keys(param<string>("q")).join(","));

function untyped(x) {
  return { [x]: x, [(() => "u" + x)()]: 2 };
}
console.log("untyped", JSON.stringify(untyped(4)), JSON.stringify(untyped("v")));
