// A typed array returned through an `any[]` return type, from a
// binding the literal lanes do not retype: the caller reads its
// elements, nested arrays included.
function e(): any[] {
  const r = [1, 2].map((x) => [x, x + 1]);
  return r;
}
function g(): any[] {
  const r = [1, 2].map((x) => "s" + x);
  return r;
}
function h(): any[] {
  const r = Object.keys({ a: 1, b: 2 });
  return r;
}
function v(): any[] {
  const r = Object.values({ a: 1, b: 2 });
  return r;
}
function w(): any[] {
  const r: any[] = Object.entries({ a: 1, b: 2 });
  return r;
}
function b(): any[] {
  return Object.entries({ a: 1, b: 2 });
}
console.log(g()[1]);
console.log(h()[1]);
console.log(v()[1]);
console.log(w()[1][0]);
console.log(b()[1][0], b()[1][1]);
const t = Object.entries({ a: 1, b: 2 });
const ta: any[] = t;
console.log(ta[1][0]);
console.log(e()[1][1]);
