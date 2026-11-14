// Object.entries' result returned from a function as any[]: its
// elements are the [key, value] pairs.
function f(): any[] {
  const r = Object.entries({ a: 1, b: 2 });
  return r;
}
const es = f();
console.log(es.length, es[0][0], es[0][1], es[1][0], es[1][1]);
