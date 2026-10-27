// A method value called bare has an undefined `this` in a class body
// (strict): reading a field off it throws once the default is bound.
class C {
  k = 5;
  u(x = 1) { return this.k + x; }
}
const m = new C().u;
try {
  console.log(m());
} catch (e) {
  console.log(e instanceof TypeError);
}
console.log(new C().u(), new C().u(2));
