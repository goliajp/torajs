// a default that assigns or increments an outer variable runs in the
// parameter scope: a `var` of the same name in the function body is a
// separate binding, which the default neither reads nor writes
let n = 1;
function f(k = n++) {
  var n = 10;
  n += k;
  return [k, n];
}
console.log(f().join(","), f().join(","), f(7).join(","), n);

let m = 3;
const g = (k = (m = m * 2)) => {
  var m = 0;
  return [k, m];
};
console.log(g().join(","), g().join(","), m);

let c = 0;
const h = function (a = c++, b = c++) {
  var c = 100;
  return [a, b, c];
};
console.log(h().join(","), h(5).join(","), c);
