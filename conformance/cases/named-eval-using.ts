// a `using` binding names the anonymous function or class it holds
(Function.prototype as any)[Symbol.dispose] = function () {};
{
  using arrow = () => {};
  using fn = function () {};
  using cls = class {};
  using own = function inner() {};
  console.log((arrow as any).name, (fn as any).name, (cls as any).name, (own as any).name);
}
function scoped() {
  using h = () => 1;
  console.log((h as any).name);
}
scoped();
