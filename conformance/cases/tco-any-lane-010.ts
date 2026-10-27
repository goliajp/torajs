// Strict tail calls through a call's result in functions taking more
// than one parameter: a parameter passed on as it is rides the same
// owned copy as an immediate does, so 100k rounds keep one frame.
const DEPTH = 100000;

// two parameters, the second a heap value the first caller holds
const two = function (n: any, k: any): any {
  if (n === 0) return k.tag + ":" + k.list.length;
  return getTwo()(n - 1, k);
};
function getTwo(): any {
  return two;
}
console.log(two(DEPTH, { tag: "two", list: [1, 2, 3] }));

// three parameters, two of them passed on, one recomputed
const three = function (n: any, a: any, b: any): any {
  if (n === 0) return a + "|" + b.join(",");
  return getThree()(n - 1, a, b);
};
function getThree(): any {
  return three;
}
console.log(three(DEPTH, "s" + DEPTH, ["x", "y"]));

// a literal default: the slot holds the caller's value or the default
const dflt = function (n: any, k: any = 7, on: any = true): any {
  if (n === 0) return [k, on];
  return getDflt()(n - 1, k, on);
};
function getDflt(): any {
  return dflt;
}
console.log(dflt(DEPTH));
console.log(dflt(DEPTH, { v: "given" }));
console.log(dflt(DEPTH, undefined, null));

// a rest parameter, filled fresh every round
const rest = function (n: any, ...xs: any[]): any {
  if (n === 0) return xs.length + xs[0];
  return getRest()(n - 1, 1, 2, 3);
};
function getRest(): any {
  return rest;
}
console.log(rest(DEPTH));

// the parameters swap places every round
const swap = function (n: any, a: any, b: any): any {
  if (n === 0) return a.name + b.name;
  return getSwap()(n - 1, b, a);
};
function getSwap(): any {
  return swap;
}
console.log(swap(DEPTH, { name: "L" }, { name: "R" }));
console.log(swap(DEPTH + 1, { name: "L" }, { name: "R" }));

// a throw at the bottom passes up through every round
const deep = function (n: any, why: any): any {
  if (n === 0) throw new Error(why.msg);
  return getDeep()(n - 1, why);
};
function getDeep(): any {
  return deep;
}
try {
  deep(DEPTH, { msg: "bottom" });
} catch (e: any) {
  console.log("caught", e.message);
}

// shapes that keep the ordinary call; the depth stays small

// a parameter the body writes a heap value to
const rewrite = function (n: any, k: any): any {
  if (n === 0) return k.join("");
  if (n % 2 === 0) k = [k.length];
  return getRewrite()(n - 1, k);
};
function getRewrite(): any {
  return rewrite;
}
console.log(rewrite(1000, ["a"]));

// a non-literal default
const made = function (n: any, k: any = { hits: 0 }): any {
  if (n === 0) return k.hits;
  k.hits += 1;
  return getMade()(n - 1, k);
};
function getMade(): any {
  return made;
}
console.log(made(1000));

// a guard whose own condition writes a heap value to the parameter
const condw = function (n: any, k: any): any {
  if (n === 0) return k.a;
  if ((k = { a: n }) === null) k = 0;
  return getCondw()(n - 1, k);
};
function getCondw(): any {
  return condw;
}
console.log(condw(1000, null));
