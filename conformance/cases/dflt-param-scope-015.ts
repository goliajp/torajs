// a parameter default's closure reads the binding outside the function,
// not the body's own `var` or `class` of the same name (§10.2.11: with
// parameter expressions the body's declarations get an environment of
// their own)
function outer() {
  let x = 1;
  const f = (k = () => x) => {
    var x = 2;
    return k();
  };
  const g = (k = () => x) => {
    class x {}
    return k();
  };
  const h = function (k = () => x) {
    var x = 3;
    return k();
  };
  console.log(f(), g(), h());
}
outer();

let y = 1;
const f2 = (k = () => y) => {
  var y = 2;
  return k();
};
const g2 = (k = () => y) => {
  class y {}
  return k();
};
console.log(f2(), g2());
