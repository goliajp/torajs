// a class expression's own name is bound only in the class scope
// (§15.7.14 steps 3-4), so a read of the same name ahead of the class,
// or in a function its heritage calls, reads the outer binding, which
// is initialized; only the heritage's own read is in the dead zone
class Base {
  n: number = 3;
}
class K {
  tag: string = "outer";
}
const seen: string[] = [];
const get = () => K;
seen.push("ahead " + new (get())().tag);
const thunks: (() => any)[] = [];
function later(t: () => any): any {
  thunks.push(t);
  return Base;
}
const h = class K extends later(() => K) {};
seen.push("stored " + (thunks[0]() === h) + " " + new h().n);
function reads(): any {
  seen.push("callee " + new K().tag);
  return Base;
}
const g = class K extends reads() {};
seen.push("g " + new g().n + " " + (g !== K));
console.log(seen.join(", "));
