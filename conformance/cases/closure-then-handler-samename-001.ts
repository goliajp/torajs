// A handler name reads the binding it names: a local function
// expression, not the top-level function of the same name.
function fmt(x: number): number { return x * 2; }
function user() {
  const fmt = function (x: number): string { return "s" + x; };
  return Promise.resolve(1).then(fmt).then((v) => typeof v + ":" + (v + 1));
}
user().then((r) => console.log(r, fmt(3)));
