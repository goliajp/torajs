// Parameter defaults that would read their own or a later parameter
// compile in a program with no error handling, and a call that supplies
// the argument never evaluates the default (§10.2.11 evaluates an
// initializer only for an undefined argument).

function f(a = b, b = 1) {
  return a;
}
console.log(f(2));

class C {
  m(a = b, b = 1) {
    return a + b;
  }
}
console.log(new C().m(2));
console.log(new C().m(2, 3));

function h() {
  return 3;
}
const g = (f = () => b, c = h(), b = 7) => f() + c;
console.log(g());

const o = {
  m(a = (b = 2), b = 1) {
    return a;
  },
};
console.log(o.m(4));

function* gen(a = new b(), b = Object) {
  yield typeof a;
}
console.log(gen(5).next().value);

async function af(a = b, b = 1) {
  return a;
}
af(6).then((v) => console.log(v));
